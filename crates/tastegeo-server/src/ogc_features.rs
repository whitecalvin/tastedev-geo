//! OGC API – Features (Part 1 core, `GeoJSON`, Part 3 `cql2-text` filters) at `/ogc/features/v1`,
//! as `GeoServer` 3 serves it.
//!
//! Every answer is built from this server's own WFS 2.0, called with the caller's headers: the
//! collections are the WFS capabilities (already cut to what the caller may see) and the items are
//! a `GetFeature` (`COUNT`, `STARTINDEX`, `BBOX`, `CQL_FILTER`, `PROPERTYNAME`, `RESOURCEID`), so
//! layer grants, data rules and limits apply exactly as to WFS.

// Handlers answer early with a ready response, as the rest of the server does.
#![allow(clippy::result_large_err)]

use axum::extract::{Extension, Path as AxumPath, RawQuery, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use quick_xml::Reader;
use quick_xml::events::Event;
use serde_json::{Value, json};

use super::{AppState, ResolvedClientIp, dispatch_ows};

const PREFIX: &str = "/ogc/features/v1";
const CRS84: &str = "http://www.opengis.net/def/crs/OGC/1.3/CRS84";
const DEFAULT_LIMIT: u64 = 10;
const MAX_LIMIT: u64 = 10_000;

pub(crate) type ClientIp = Option<Extension<ResolvedClientIp>>;

/// The public address of the Features API.
fn base(state: &AppState, headers: &HeaderMap) -> String {
    format!("{}{PREFIX}", public_root(state, headers))
}

/// The public address of the server: the configured service address, else this request's host.
pub(crate) fn public_root(state: &AppState, headers: &HeaderMap) -> String {
    if let Some(configured) = state.wps_online_resource.as_deref() {
        let root = configured.trim_end_matches('/');
        return root.strip_suffix("/wps").unwrap_or(root).to_owned();
    }
    let host = headers
        .get(axum::http::header::HOST)
        .and_then(|value| value.to_str().ok())
        .filter(|host| {
            host.chars().all(|character| {
                character.is_ascii_alphanumeric()
                    || matches!(character, '.' | ':' | '-' | '[' | ']')
            })
        })
        .unwrap_or("localhost");
    let scheme = headers
        .get("x-forwarded-proto")
        .and_then(|value| value.to_str().ok())
        .filter(|scheme| matches!(*scheme, "http" | "https"))
        .unwrap_or("http");
    format!("{scheme}://{host}")
}

pub(crate) fn json_response(
    status: StatusCode,
    content_type: &'static str,
    body: &Value,
) -> Response {
    let mut response = (status, body.to_string()).into_response();
    response
        .headers_mut()
        .insert("content-type", HeaderValue::from_static(content_type));
    response
}

pub(crate) fn problem(status: StatusCode, code: &str, description: &str) -> Response {
    json_response(
        status,
        "application/json",
        &json!({ "code": code, "description": description }),
    )
}

pub(crate) fn link(href: impl Into<String>, rel: &str, kind: &str, title: &str) -> Value {
    let href = tastegeo_rest_api::web_address(href.into());
    json!({ "href": href, "rel": rel, "type": kind, "title": title })
}

/// One internal WFS 2.0 request as this caller; refusals pass through as they are.
async fn wfs(
    state: &AppState,
    client_ip: ClientIp,
    headers: &HeaderMap,
    pairs: &[(&str, &str)],
) -> Result<(StatusCode, Vec<u8>), Response> {
    let mut all = vec![("SERVICE", "WFS"), ("VERSION", "2.0.0")];
    all.extend_from_slice(pairs);
    internal(
        state,
        client_ip,
        headers,
        tastegeo_ogc_common::Service::Wfs,
        &all,
    )
    .await
    .map(|(status, _, body)| (status, body))
}

/// One internal OWS request as this caller (its headers, so its grants and data rules): the
/// status, content type and body. Refusals pass through as they are.
pub(crate) async fn internal(
    state: &AppState,
    client_ip: ClientIp,
    headers: &HeaderMap,
    service: tastegeo_ogc_common::Service,
    pairs: &[(&str, &str)],
) -> Result<(StatusCode, String, Vec<u8>), Response> {
    let query = {
        let mut query = form_urlencoded::Serializer::new(String::new());
        for (key, value) in pairs {
            query.append_pair(key, value);
        }
        query.finish()
    };
    let response = Box::pin(dispatch_ows(
        state.clone(),
        client_ip,
        headers.clone(),
        Some(query),
        axum::body::Bytes::new(),
        Some(service),
        None,
    ))
    .await;
    let status = response.status();
    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) {
        return Err(status.into_response());
    }
    if status == StatusCode::SERVICE_UNAVAILABLE {
        let mut refused = problem(
            status,
            tastegeo_ogc_common::STORE_UNAVAILABLE,
            "the data store is unavailable for now",
        );
        if let Some(wait) = response.headers().get("retry-after") {
            refused.headers_mut().insert("retry-after", wait.clone());
        }
        return Err(refused);
    }
    let body = axum::body::to_bytes(response.into_body(), state.limits.max_output_bytes)
        .await
        .map_err(|_| {
            problem(
                StatusCode::INTERNAL_SERVER_ERROR,
                "OutputLimit",
                "the answer is larger than this server returns",
            )
        })?;
    Ok((status, content_type, body.to_vec()))
}

/// For a collection that is not listed: a layer whose store has not answered yet is not listed
/// either, and the WFS tells the two apart.
pub(crate) async fn missing_collection(
    state: &AppState,
    client_ip: ClientIp,
    headers: &HeaderMap,
    id: &str,
) -> Response {
    let pairs = [("REQUEST", "DescribeFeatureType"), ("TYPENAMES", id)];
    match wfs(state, client_ip, headers, &pairs).await {
        Err(response) if response.status() == StatusCode::SERVICE_UNAVAILABLE => response,
        _ => problem(StatusCode::NOT_FOUND, "NotFound", "no such collection"),
    }
}

/// A feature type the caller may read, from the WFS capabilities.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Collection {
    pub(crate) id: String,
    pub(crate) title: Option<String>,
    description: Option<String>,
    default_crs: Option<String>,
    bbox: Option<[f64; 4]>,
}

fn parse_collections(xml: &[u8]) -> Vec<Collection> {
    let mut reader = Reader::from_reader(xml);
    reader.config_mut().trim_text(true);
    let mut stack = Vec::<String>::new();
    let mut collections = Vec::new();
    let mut current: Option<Collection> = None;
    let (mut lower, mut upper) = (None::<(f64, f64)>, None::<(f64, f64)>);
    let corner = |text: &str| {
        let mut parts = text
            .split_whitespace()
            .filter_map(|part| part.parse::<f64>().ok());
        Some((parts.next()?, parts.next()?))
    };
    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) => {
                let name = String::from_utf8_lossy(element.local_name().as_ref()).into_owned();
                if name == "FeatureType" {
                    current = Some(Collection::default());
                    (lower, upper) = (None, None);
                }
                stack.push(name);
            }
            Ok(Event::Text(text)) => {
                let Some(collection) = current.as_mut() else {
                    continue;
                };
                let Ok(text) = text.decode() else {
                    continue;
                };
                let text = text.trim().to_owned();
                match (
                    stack.iter().rev().nth(1).map(String::as_str),
                    stack.last().map(String::as_str),
                ) {
                    (Some("FeatureType"), Some("Name")) => collection.id = text,
                    (Some("FeatureType"), Some("Title")) => collection.title = Some(text),
                    (Some("FeatureType"), Some("Abstract")) => collection.description = Some(text),
                    (Some("FeatureType"), Some("DefaultCRS" | "DefaultSRS")) => {
                        collection.default_crs = Some(text);
                    }
                    (Some("WGS84BoundingBox"), Some("LowerCorner")) => lower = corner(&text),
                    (Some("WGS84BoundingBox"), Some("UpperCorner")) => upper = corner(&text),
                    _ => {}
                }
            }
            Ok(Event::End(_)) => {
                if stack.pop().as_deref() == Some("FeatureType")
                    && let Some(mut collection) = current.take()
                {
                    if let (Some((min_x, min_y)), Some((max_x, max_y))) = (lower, upper) {
                        collection.bbox = Some([min_x, min_y, max_x, max_y]);
                    }
                    if !collection.id.is_empty() {
                        collections.push(collection);
                    }
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            Ok(_) => {}
        }
    }
    collections
}

pub(crate) async fn collections_of(
    state: &AppState,
    client_ip: ClientIp,
    headers: &HeaderMap,
) -> Result<Vec<Collection>, Response> {
    let (status, body) = wfs(state, client_ip, headers, &[("REQUEST", "GetCapabilities")]).await?;
    if !status.is_success() {
        return Err(problem(
            StatusCode::SERVICE_UNAVAILABLE,
            "Unavailable",
            "the feature service is not available",
        ));
    }
    Ok(parse_collections(&body))
}

fn collection_json(base: &str, collection: &Collection) -> Value {
    let id = &collection.id;
    let mut crs = vec![Value::from(CRS84)];
    if let Some(code) = collection
        .default_crs
        .as_deref()
        .and_then(|crs| crs.rsplit([':', '/']).next())
        .filter(|code| code.chars().all(|character| character.is_ascii_digit()))
    {
        crs.push(Value::from(format!(
            "http://www.opengis.net/def/crs/EPSG/0/{code}"
        )));
    }
    let mut value = json!({
        "id": id,
        "title": collection.title.clone().unwrap_or_else(|| id.clone()),
        "itemType": "feature",
        "crs": crs,
        "links": [
            link(format!("{base}/collections/{id}"), "self", "application/json", "This collection"),
            link(format!("{base}/collections/{id}/items"), "items", "application/geo+json", "Items"),
        ],
    });
    if let Some(description) = &collection.description {
        value["description"] = Value::from(description.clone());
    }
    if let Some(bbox) = collection.bbox {
        value["extent"] = json!({ "spatial": { "bbox": [bbox], "crs": CRS84 } });
    }
    value
}

pub(crate) async fn landing(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let base = base(&state, &headers);
    json_response(
        StatusCode::OK,
        "application/json",
        &json!({
            "title": "TASTEGEO OGC API - Features",
            "description": "The feature types of this server, as OGC API - Features.",
            "links": [
                link(base.clone(), "self", "application/json", "This document"),
                link(format!("{base}/conformance"), "conformance", "application/json", "Conformance classes"),
                link(format!("{base}/collections"), "data", "application/json", "Collections"),
            ],
        }),
    )
}

pub(crate) async fn conformance() -> Response {
    json_response(
        StatusCode::OK,
        "application/json",
        &json!({ "conformsTo": [
            "http://www.opengis.net/spec/ogcapi-features-1/1.0/conf/core",
            "http://www.opengis.net/spec/ogcapi-features-1/1.0/conf/geojson",
            "http://www.opengis.net/spec/ogcapi-features-3/1.0/conf/filter",
            "http://www.opengis.net/spec/ogcapi-features-3/1.0/conf/features-filter",
            "http://www.opengis.net/spec/cql2/1.0/conf/cql2-text",
            "http://www.opengis.net/spec/cql2/1.0/conf/basic-cql2",
        ] }),
    )
}

pub(crate) async fn collections(
    State(state): State<AppState>,
    client_ip: ClientIp,
    headers: HeaderMap,
) -> Response {
    let base = base(&state, &headers);
    match collections_of(&state, client_ip, &headers).await {
        Ok(list) => json_response(
            StatusCode::OK,
            "application/json",
            &json!({
                "links": [link(format!("{base}/collections"), "self", "application/json", "Collections")],
                "collections": list.iter().map(|collection| collection_json(&base, collection)).collect::<Vec<_>>(),
            }),
        ),
        Err(response) => response,
    }
}

pub(crate) async fn collection(
    State(state): State<AppState>,
    client_ip: ClientIp,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let base = base(&state, &headers);
    match collections_of(&state, client_ip, &headers).await {
        Ok(list) => match list.iter().find(|collection| collection.id == id) {
            Some(found) => json_response(
                StatusCode::OK,
                "application/json",
                &collection_json(&base, found),
            ),
            None => missing_collection(&state, client_ip, &headers, &id).await,
        },
        Err(response) => response,
    }
}

/// The query of an items request, checked and mapped to `GetFeature` parameters.
#[derive(Debug, PartialEq)]
struct ItemsQuery {
    limit: u64,
    offset: u64,
    pairs: Vec<(&'static str, String)>,
}

fn items_query(raw: Option<&str>) -> Result<ItemsQuery, Response> {
    let bad = |description: &str| {
        problem(
            StatusCode::BAD_REQUEST,
            "InvalidParameterValue",
            description,
        )
    };
    let mut query = ItemsQuery {
        limit: DEFAULT_LIMIT,
        offset: 0,
        pairs: Vec::new(),
    };
    for (key, value) in form_urlencoded::parse(raw.unwrap_or_default().as_bytes()) {
        match key.as_ref() {
            "limit" => {
                query.limit = value
                    .parse::<u64>()
                    .ok()
                    .filter(|limit| *limit >= 1)
                    .ok_or_else(|| bad("limit must be a positive whole number"))?
                    .min(MAX_LIMIT);
            }
            "offset" => {
                query.offset = value
                    .parse()
                    .map_err(|_| bad("offset must be a whole number"))?;
            }
            "bbox" => {
                let numbers = value
                    .split(',')
                    .map(|part| part.trim().parse::<f64>())
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|_| bad("bbox is four numbers"))?;
                let [min_x, min_y, max_x, max_y] = numbers[..] else {
                    return Err(bad(
                        "bbox is four numbers: minimum longitude, latitude, maximum longitude, latitude",
                    ));
                };
                if !(min_x <= max_x && min_y <= max_y) {
                    return Err(bad("bbox minimums must not exceed its maximums"));
                }
                query.pairs.push((
                    "BBOX",
                    format!("{min_x},{min_y},{max_x},{max_y},urn:ogc:def:crs:OGC:1.3:CRS84"),
                ));
            }
            "bbox-crs" if value != CRS84 => {
                return Err(bad("only CRS84 bounding boxes are accepted"));
            }
            "filter" => query.pairs.push(("CQL_FILTER", value.into_owned())),
            "filter-lang" if !value.eq_ignore_ascii_case("cql2-text") => {
                return Err(bad("only cql2-text filters are accepted"));
            }
            "properties" => query.pairs.push(("PROPERTYNAME", value.into_owned())),
            "crs" if value != CRS84 => return Err(bad("items are given in CRS84 only")),
            _ => {}
        }
    }
    Ok(query)
}

/// `GeoJSON` from the WFS with the API's links and numbers.
fn items_document(
    body: &[u8],
    base: &str,
    id: &str,
    query: &ItemsQuery,
    raw: Option<&str>,
) -> Result<Value, Response> {
    let mut document: Value = serde_json::from_slice(body).map_err(|_| {
        problem(
            StatusCode::INTERNAL_SERVER_ERROR,
            "InvalidOutput",
            "the features could not be read",
        )
    })?;
    let returned = document["features"].as_array().map_or(0, Vec::len) as u64;
    let matched = document["numberMatched"].as_u64();
    let others = form_urlencoded::parse(raw.unwrap_or_default().as_bytes())
        .filter(|(key, _)| key != "offset" && key != "limit")
        .fold(
            form_urlencoded::Serializer::new(String::new()),
            |mut serializer, (key, value)| {
                serializer.append_pair(&key, &value);
                serializer
            },
        )
        .finish();
    let link_to = |offset: u64| {
        format!(
            "{base}/collections/{id}/items?{}",
            page_query(&others, query.limit, offset)
        )
    };
    let mut links = vec![
        link(
            link_to(query.offset),
            "self",
            "application/geo+json",
            "This page",
        ),
        link(
            format!("{base}/collections/{id}"),
            "collection",
            "application/json",
            "The collection",
        ),
    ];
    let more = matched.map_or(returned == query.limit, |matched| {
        query.offset + returned < matched
    });
    if more && returned > 0 {
        links.push(link(
            link_to(query.offset + returned),
            "next",
            "application/geo+json",
            "Next page",
        ));
    }
    if query.offset > 0 {
        links.push(link(
            link_to(query.offset.saturating_sub(query.limit)),
            "prev",
            "application/geo+json",
            "Previous page",
        ));
    }
    let object = document.as_object_mut().ok_or_else(|| {
        problem(
            StatusCode::INTERNAL_SERVER_ERROR,
            "InvalidOutput",
            "the features could not be read",
        )
    })?;
    object.remove("totalFeatures");
    object.remove("crs");
    object.insert("numberReturned".into(), Value::from(returned));
    object.insert(
        "timeStamp".into(),
        Value::from(chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)),
    );
    object.insert("links".into(), Value::Array(links));
    Ok(document)
}

fn page_query(others: &str, limit: u64, offset: u64) -> String {
    let mut query = form_urlencoded::Serializer::new(others.to_owned());
    query.append_pair("limit", &limit.to_string());
    if offset > 0 {
        query.append_pair("offset", &offset.to_string());
    }
    query.finish()
}

/// Maps a failed `GetFeature` to an API problem: a bad parameter is the caller's, else ours.
fn failed_items(status: StatusCode, body: &[u8]) -> Response {
    let text = String::from_utf8_lossy(body);
    if status == StatusCode::BAD_REQUEST
        || text.contains("InvalidParameterValue")
        || text.contains("OperationParsingFailed")
    {
        let detail = text
            .split("<ows:ExceptionText>")
            .nth(1)
            .and_then(|rest| rest.split("</ows:ExceptionText>").next())
            .unwrap_or("the query could not be run");
        problem(StatusCode::BAD_REQUEST, "InvalidParameterValue", detail)
    } else {
        problem(
            StatusCode::INTERNAL_SERVER_ERROR,
            "NoApplicableCode",
            "the features could not be read",
        )
    }
}

pub(crate) async fn items(
    State(state): State<AppState>,
    client_ip: ClientIp,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
    RawQuery(raw): RawQuery,
) -> Response {
    let query = match items_query(raw.as_deref()) {
        Ok(query) => query,
        Err(response) => return response,
    };
    match collections_of(&state, client_ip, &headers).await {
        Ok(list) if list.iter().any(|collection| collection.id == id) => {}
        Ok(_) => return missing_collection(&state, client_ip, &headers, &id).await,
        Err(response) => return response,
    }
    let (limit, offset) = (query.limit.to_string(), query.offset.to_string());
    let mut pairs = vec![
        ("REQUEST", "GetFeature"),
        ("TYPENAMES", id.as_str()),
        ("OUTPUTFORMAT", "application/json"),
        ("SRSNAME", "urn:ogc:def:crs:OGC:1.3:CRS84"),
        ("COUNT", limit.as_str()),
        ("STARTINDEX", offset.as_str()),
    ];
    pairs.extend(
        query
            .pairs
            .iter()
            .map(|(key, value)| (*key, value.as_str())),
    );
    let (status, body) = match wfs(&state, client_ip, &headers, &pairs).await {
        Ok(answer) => answer,
        Err(response) => return response,
    };
    if !status.is_success() || body.first() == Some(&b'<') {
        return failed_items(status, &body);
    }
    let base = base(&state, &headers);
    match items_document(&body, &base, &id, &query, raw.as_deref()) {
        Ok(document) => json_response(StatusCode::OK, "application/geo+json", &document),
        Err(response) => response,
    }
}

pub(crate) async fn item(
    State(state): State<AppState>,
    client_ip: ClientIp,
    headers: HeaderMap,
    AxumPath((id, feature)): AxumPath<(String, String)>,
) -> Response {
    match collections_of(&state, client_ip, &headers).await {
        Ok(list) if list.iter().any(|collection| collection.id == id) => {}
        Ok(_) => return missing_collection(&state, client_ip, &headers, &id).await,
        Err(response) => return response,
    }
    let pairs = [
        ("REQUEST", "GetFeature"),
        ("TYPENAMES", id.as_str()),
        ("OUTPUTFORMAT", "application/json"),
        ("SRSNAME", "urn:ogc:def:crs:OGC:1.3:CRS84"),
        ("RESOURCEID", feature.as_str()),
    ];
    let (status, body) = match wfs(&state, client_ip, &headers, &pairs).await {
        Ok(answer) => answer,
        Err(response) => return response,
    };
    let found = status
        .is_success()
        .then(|| serde_json::from_slice::<Value>(&body).ok())
        .flatten()
        .and_then(|mut document| {
            document["features"]
                .as_array_mut()
                .and_then(std::vec::Vec::pop)
        });
    let Some(mut found) = found else {
        return problem(StatusCode::NOT_FOUND, "NotFound", "no such feature");
    };
    let base = base(&state, &headers);
    found["links"] = json!([
        link(
            format!("{base}/collections/{id}/items/{feature}"),
            "self",
            "application/geo+json",
            "This feature"
        ),
        link(
            format!("{base}/collections/{id}"),
            "collection",
            "application/json",
            "The collection"
        ),
    ]);
    json_response(StatusCode::OK, "application/geo+json", &found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_collections_from_wfs_capabilities() {
        let xml = br#"<wfs:WFS_Capabilities xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:ows="http://www.opengis.net/ows/1.1"><wfs:FeatureTypeList><wfs:FeatureType><wfs:Name>topp:states</wfs:Name><wfs:Title>USA Population</wfs:Title><wfs:Abstract>States</wfs:Abstract><wfs:DefaultCRS>urn:ogc:def:crs:EPSG::4326</wfs:DefaultCRS><ows:WGS84BoundingBox><ows:LowerCorner>-124.7 24.9</ows:LowerCorner><ows:UpperCorner>-66.9 49.3</ows:UpperCorner></ows:WGS84BoundingBox></wfs:FeatureType><wfs:FeatureType><wfs:Name>sf:roads</wfs:Name></wfs:FeatureType></wfs:FeatureTypeList></wfs:WFS_Capabilities>"#;
        let collections = parse_collections(xml);
        assert_eq!(collections.len(), 2);
        assert_eq!(collections[0].bbox, Some([-124.7, 24.9, -66.9, 49.3]));
        let value = collection_json("http://h/ogc/features/v1", &collections[0]);
        assert_eq!(
            value["crs"][1],
            "http://www.opengis.net/def/crs/EPSG/0/4326"
        );
        assert_eq!(
            value["links"][1]["href"],
            "http://h/ogc/features/v1/collections/topp:states/items"
        );
        assert_eq!(collections[1].title, None);
    }

    #[test]
    fn maps_items_parameters_to_get_feature() {
        let query = items_query(Some("limit=5&offset=10&bbox=-120,30,-100,40&filter=PERSONS%20%3E%201000&filter-lang=cql2-text&properties=STATE_NAME")).unwrap();
        assert_eq!((query.limit, query.offset), (5, 10));
        assert_eq!(
            query.pairs,
            [
                (
                    "BBOX",
                    "-120,30,-100,40,urn:ogc:def:crs:OGC:1.3:CRS84".to_owned()
                ),
                ("CQL_FILTER", "PERSONS > 1000".to_owned()),
                ("PROPERTYNAME", "STATE_NAME".to_owned()),
            ]
        );
        assert_eq!(items_query(Some("limit=999999")).unwrap().limit, MAX_LIMIT);
        for bad in [
            "limit=0",
            "bbox=1,2,3",
            "bbox=5,0,1,1",
            "filter-lang=cql2-json",
            "crs=EPSG:4326",
        ] {
            assert_eq!(
                items_query(Some(bad)).unwrap_err().status(),
                StatusCode::BAD_REQUEST,
                "{bad}"
            );
        }
    }
}
