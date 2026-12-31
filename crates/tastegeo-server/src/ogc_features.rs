//! OGC API – Features (Part 1 core, `GeoJSON`, `OpenAPI`; Part 2 CRS; Part 3 `cql2-text` filters and
//! queryables; `sortby`) at `/ogc/features/v1`, as `GeoServer` 3 serves it.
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
use chrono::{DateTime, NaiveDate, SecondsFormat, TimeDelta, Utc};
use quick_xml::Reader;
use quick_xml::events::Event;
use serde_json::{Value, json};
use tastegeo_crs::{AxisOrder, CrsId};

use super::{AppState, ResolvedClientIp, dispatch_ows};

const PREFIX: &str = "/ogc/features/v1";
const CRS84: &str = "http://www.opengis.net/def/crs/OGC/1.3/CRS84";
/// The EPSG codes this server transforms to, which every collection with a known CRS is given in.
const EPSG_CODES: [u32; 7] = [4326, 3857, 5179, 5186, 26713, 32615, 32633];
const QUERYABLES_REL: &str = "http://www.opengis.net/def/rel/ogc/1.0/queryables";
const SCHEMA_JSON: &str = "application/schema+json";
const OPENAPI_JSON: &str = "application/vnd.oai.openapi+json;version=3.0";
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

impl Collection {
    fn storage_crs(&self) -> Option<CrsId> {
        self.default_crs.as_deref()?.parse().ok()
    }

    /// The CRSs its items are given in: longitude and latitude first, then the CRS it is stored in.
    fn crs(&self) -> Vec<CrsId> {
        let mut list = vec![CrsId::Crs84];
        if let Some(stored) = self.storage_crs() {
            let known = EPSG_CODES.map(CrsId::Epsg).into_iter().filter(|crs| {
                tastegeo_crs::supports_transform(CrsId::Crs84, stored) && *crs != stored
            });
            if EPSG_CODES.map(CrsId::Epsg).contains(&stored) {
                list.push(stored);
            }
            list.extend(known);
        }
        list
    }
}

/// The address OGC API names a CRS by; its coordinates are in the order the CRS defines.
fn crs_uri(crs: CrsId) -> String {
    match crs {
        CrsId::Epsg(code) => format!("http://www.opengis.net/def/crs/EPSG/0/{code}"),
        _ => CRS84.to_owned(),
    }
}

fn collection_json(base: &str, collection: &Collection) -> Value {
    let id = &collection.id;
    let crs = collection.crs();
    let mut value = json!({
        "id": id,
        "title": collection.title.clone().unwrap_or_else(|| id.clone()),
        "itemType": "feature",
        "crs": crs.iter().copied().map(crs_uri).collect::<Vec<_>>(),
        "links": [
            link(format!("{base}/collections/{id}"), "self", "application/json", "This collection"),
            link(format!("{base}/collections/{id}/items"), "items", "application/geo+json", "Items"),
            link(format!("{base}/collections/{id}/queryables"), QUERYABLES_REL, SCHEMA_JSON, "Queryables"),
        ],
    });
    if let Some(stored) = collection
        .storage_crs()
        .filter(|stored| crs.contains(stored))
    {
        value["storageCrs"] = Value::from(crs_uri(stored));
    }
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
                link(format!("{base}/api"), "service-desc", OPENAPI_JSON, "API definition"),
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
            "http://www.opengis.net/spec/ogcapi-features-1/1.0/conf/oas30",
            "http://www.opengis.net/spec/ogcapi-features-2/1.0/conf/crs",
            "http://www.opengis.net/spec/ogcapi-features-3/1.0/conf/queryables",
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

/// The collection of that name, or the answer that there is none.
async fn collection_of(
    state: &AppState,
    client_ip: ClientIp,
    headers: &HeaderMap,
    id: &str,
) -> Result<Collection, Response> {
    let list = collections_of(state, client_ip, headers).await?;
    match list.into_iter().find(|collection| collection.id == id) {
        Some(found) => Ok(found),
        None => Err(missing_collection(state, client_ip, headers, id).await),
    }
}

pub(crate) async fn collection(
    State(state): State<AppState>,
    client_ip: ClientIp,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let base = base(&state, &headers);
    match collection_of(&state, client_ip, &headers, &id).await {
        Ok(found) => json_response(
            StatusCode::OK,
            "application/json",
            &collection_json(&base, &found),
        ),
        Err(response) => response,
    }
}

/// The query of an items request, checked and mapped to `GetFeature` parameters.
#[derive(Debug, PartialEq)]
struct ItemsQuery {
    limit: u64,
    offset: u64,
    crs: CrsId,
    filter: Option<String>,
    datetime: Option<Interval>,
    /// A box across the antimeridian, as the arguments of a CQL `BBOX` on each side of it.
    crossing: Option<[String; 2]>,
    pairs: Vec<(&'static str, String)>,
}

fn bad(description: &str) -> Response {
    problem(
        StatusCode::BAD_REQUEST,
        "InvalidParameterValue",
        description,
    )
}

/// A CRS address of a request, which must be one the collection lists.
fn requested_crs(name: &str, value: &str, offered: &[CrsId]) -> Result<CrsId, Response> {
    offered
        .iter()
        .copied()
        .find(|crs| crs_uri(*crs) == value)
        .ok_or_else(|| bad(&format!("{name} must be one of the crs of the collection")))
}

fn items_query(raw: Option<&str>, offered: &[CrsId]) -> Result<ItemsQuery, Response> {
    let mut query = ItemsQuery {
        limit: DEFAULT_LIMIT,
        offset: 0,
        crs: CrsId::Crs84,
        filter: None,
        datetime: None,
        crossing: None,
        pairs: Vec::new(),
    };
    let (mut bbox, mut bbox_crs, mut filter_crs) = (None, CrsId::Crs84, CrsId::Crs84);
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
                    .ok()
                    .filter(|numbers| numbers.iter().all(|number| number.is_finite()))
                    .ok_or_else(|| bad("bbox is four or six numbers"))?;
                // Features are found on the plane, so heights are read and left out.
                bbox = Some(match numbers[..] {
                    [min_x, min_y, max_x, max_y] | [min_x, min_y, _, max_x, max_y, _] => {
                        [min_x, min_y, max_x, max_y]
                    }
                    _ => {
                        return Err(bad(
                            "bbox is four or six numbers: the minimums, then the maximums, in the order of bbox-crs",
                        ));
                    }
                });
            }
            "bbox-crs" => bbox_crs = requested_crs("bbox-crs", &value, offered)?,
            "filter" => query.filter = Some(value.into_owned()),
            "filter-crs" => filter_crs = requested_crs("filter-crs", &value, offered)?,
            "filter-lang" if !value.eq_ignore_ascii_case("cql2-text") => {
                return Err(bad("only cql2-text filters are accepted"));
            }
            "properties" => query.pairs.push(("PROPERTYNAME", value.into_owned())),
            "crs" => query.crs = requested_crs("crs", &value, offered)?,
            "datetime" => query.datetime = Some(interval(&value).ok_or_else(|| {
                bad("datetime is a date, an instant or an interval (start/end, with .. for an open end)")
            })?),
            "sortby" => query.pairs.push(("SORTBY", sort_by(&value)?)),
            "f" | "filter-lang" => {}
            _ => return Err(bad(&format!("{key} is not a parameter of this resource"))),
        }
    }
    if let Some([min_x, min_y, max_x, max_y]) = bbox {
        let crs = crs_uri(bbox_crs);
        // Longitude alone may run backwards, over the antimeridian.
        let sides = match bbox_crs {
            _ if min_x <= max_x && min_y <= max_y => None,
            CrsId::Crs84 if min_y <= max_y => Some([
                format!("{min_x},{min_y},180,{max_y}"),
                format!("-180,{min_y},{max_x},{max_y}"),
            ]),
            CrsId::Epsg(4326) if min_x <= max_x => Some([
                format!("{min_x},{min_y},{max_x},180"),
                format!("{min_x},-180,{max_x},{max_y}"),
            ]),
            _ => return Err(bad("bbox minimums must not exceed its maximums")),
        };
        match sides {
            Some(sides) => query.crossing = Some(sides.map(|side| format!("{side},'{crs}'"))),
            None => query
                .pairs
                .push(("BBOX", format!("{min_x},{min_y},{max_x},{max_y},{crs}"))),
        }
    }
    if query.filter.is_some() {
        query
            .pairs
            .push((tastegeo_wfs::CQL_CRS, crs_uri(filter_crs)));
    }
    Ok(query)
}

/// `-name,+age` as the WFS writes it: `name D,age A` (an unescaped `+` arrives as a space).
fn sort_by(value: &str) -> Result<String, Response> {
    let fields = value
        .split(',')
        .map(|field| {
            let field = field.trim();
            let (name, order) = match field.strip_prefix('-') {
                Some(name) => (name, "D"),
                None => (field.strip_prefix('+').unwrap_or(field), "A"),
            };
            (!name.is_empty() && !name.contains(char::is_whitespace))
                .then(|| format!("{name} {order}"))
        })
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| bad("sortby is property names between commas, each after + or -"))?;
    Ok(fields.join(","))
}

/// The first and last instant of a `datetime`; none where it is open.
type Interval = (Option<DateTime<Utc>>, Option<DateTime<Utc>>);

fn interval(value: &str) -> Option<Interval> {
    // A date alone is the whole day.
    let edge = |text: &str, end: bool| -> Option<DateTime<Utc>> {
        if let Ok(date) = text.parse::<NaiveDate>() {
            let day = date.and_hms_opt(0, 0, 0)?.and_utc();
            return Some(if end {
                day + TimeDelta::days(1) - TimeDelta::milliseconds(1)
            } else {
                day
            });
        }
        // An unescaped `+` of the offset arrives as a space.
        DateTime::parse_from_rfc3339(&text.replace(' ', "+"))
            .ok()
            .map(|time| time.to_utc())
    };
    let Some((begin, end)) = value.split_once('/') else {
        return Some((Some(edge(value, false)?), Some(edge(value, true)?)));
    };
    let open = |text: &str| matches!(text, "" | "..");
    let begin = (!open(begin)).then(|| edge(begin, false).ok_or(()));
    let end = (!open(end)).then(|| edge(end, true).ok_or(()));
    let interval = (begin.transpose().ok()?, end.transpose().ok()?);
    let ordered = match interval {
        (None, None) => false,
        (Some(begin), Some(end)) => begin <= end,
        _ => true,
    };
    ordered.then_some(interval)
}

/// The condition that a feature's time meets the interval.
fn time_condition(time: &TimeProperty, (begin, end): Interval) -> String {
    let text = |instant: DateTime<Utc>| {
        if time.dates {
            instant.format("%Y-%m-%d").to_string()
        } else {
            instant.to_rfc3339_opts(SecondsFormat::Millis, true)
        }
    };
    let last = time.end.as_ref().unwrap_or(&time.start);
    begin
        .map(|begin| format!("\"{last}\" >= {}", text(begin)))
        .into_iter()
        .chain(end.map(|end| format!("\"{}\" <= {}", time.start, text(end))))
        .collect::<Vec<_>>()
        .join(" AND ")
}

/// The properties a feature's time is read from.
#[derive(Debug, PartialEq)]
struct TimeProperty {
    start: String,
    end: Option<String>,
    /// Whether they hold dates without a time of day.
    dates: bool,
}

/// The time dimension of the layer if it has one, else its first date or time property.
fn time_property(
    state: &AppState,
    id: &str,
    properties: &[(String, String)],
) -> Option<TimeProperty> {
    let kind = |name: &str| {
        properties
            .iter()
            .find(|(known, kind)| known == name && matches!(kind.as_str(), "date" | "dateTime"))
            .map(|(_, kind)| kind == "date")
    };
    let configured = state
        .rest_catalog
        .as_ref()
        .and_then(|runtime| runtime.catalog_snapshot())
        .and_then(|(_, catalog)| {
            let resource = &catalog.layers.get(id)?.resource;
            catalog
                .resource_metadata
                .get(resource)?
                .vector_dimensions
                .iter()
                .find(|dimension| dimension.name == "time")
                .cloned()
        });
    // Only what the caller may read: a hidden property is not in the described schema.
    if let Some(dimension) = configured
        && let Some(dates) = kind(&dimension.attribute)
        && dimension
            .end_attribute
            .as_deref()
            .is_none_or(|end| kind(end).is_some())
    {
        return Some(TimeProperty {
            start: dimension.attribute,
            end: dimension.end_attribute,
            dates,
        });
    }
    properties
        .iter()
        .find_map(|(name, _)| Some((name, kind(name)?)))
        .map(|(name, dates)| TimeProperty {
            start: name.clone(),
            end: None,
            dates,
        })
}

/// The names and XML types (without prefix) of a collection's properties, as the caller sees them.
async fn properties_of(
    state: &AppState,
    client_ip: ClientIp,
    headers: &HeaderMap,
    id: &str,
) -> Result<Vec<(String, String)>, Response> {
    let pairs = [("REQUEST", "DescribeFeatureType"), ("TYPENAMES", id)];
    let (status, body) = wfs(state, client_ip, headers, &pairs).await?;
    if !status.is_success() {
        return Err(failed_items(status, &body));
    }
    Ok(parse_properties(&body))
}

fn parse_properties(xsd: &[u8]) -> Vec<(String, String)> {
    let mut reader = Reader::from_reader(xsd);
    let mut properties = Vec::new();
    let mut inside = false;
    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) if element.local_name().as_ref() == b"sequence" => {
                inside = true;
            }
            Ok(Event::End(element)) if element.local_name().as_ref() == b"sequence" => {
                inside = false;
            }
            Ok(Event::Start(element) | Event::Empty(element))
                if inside && element.local_name().as_ref() == b"element" =>
            {
                let attribute = |name: &str| {
                    let value = element.try_get_attribute(name).ok()??;
                    Some(
                        value
                            .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                            .ok()?
                            .into_owned(),
                    )
                };
                if let (Some(name), Some(kind)) = (attribute("name"), attribute("type")) {
                    let kind = kind.rsplit(':').next().unwrap_or_default().to_owned();
                    properties.push((name, kind));
                }
            }
            Ok(Event::Eof) | Err(_) => return properties,
            Ok(_) => {}
        }
    }
}

/// The JSON Schema of the properties a filter may name.
fn queryables_schema(
    address: &str,
    title: &str,
    properties: &[(String, String)],
    time: Option<&TimeProperty>,
) -> Value {
    let mut geometry = false;
    let described = properties
        .iter()
        .map(|(name, kind)| {
            let mut value = match kind.as_str() {
                "boolean" => json!({ "type": "boolean" }),
                "byte" | "short" | "int" | "long" | "integer" => json!({ "type": "integer" }),
                "float" | "double" | "decimal" => json!({ "type": "number" }),
                "date" => json!({ "type": "string", "format": "date" }),
                "dateTime" => json!({ "type": "string", "format": "date-time" }),
                other => match other.strip_suffix("PropertyType") {
                    Some(shape) => {
                        let mut value = json!({ "format": match shape {
                            "Point" => "geometry-point",
                            "MultiPoint" => "geometry-multipoint",
                            "Curve" | "LineString" => "geometry-linestring",
                            "MultiCurve" | "MultiLineString" => "geometry-multilinestring",
                            "Surface" | "Polygon" => "geometry-polygon",
                            "MultiSurface" | "MultiPolygon" => "geometry-multipolygon",
                            _ => "geometry-any",
                        } });
                        if !std::mem::replace(&mut geometry, true) {
                            value["x-ogc-role"] = "primary-geometry".into();
                        }
                        value
                    }
                    None => json!({ "type": "string" }),
                },
            };
            value["title"] = name.clone().into();
            if let Some(time) = time {
                if *name == time.start {
                    let role = if time.end.is_some() {
                        "primary-interval-start"
                    } else {
                        "primary-instant"
                    };
                    value["x-ogc-role"] = role.into();
                } else if Some(name) == time.end.as_ref() {
                    value["x-ogc-role"] = "primary-interval-end".into();
                }
            }
            (name.clone(), value)
        })
        .collect::<serde_json::Map<_, _>>();
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": tastegeo_rest_api::web_address(address.to_owned()),
        "type": "object",
        "title": title,
        "properties": described,
        "additionalProperties": false,
    })
}

pub(crate) async fn queryables(
    State(state): State<AppState>,
    client_ip: ClientIp,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let found = match collection_of(&state, client_ip, &headers, &id).await {
        Ok(found) => found,
        Err(response) => return response,
    };
    let properties = match properties_of(&state, client_ip, &headers, &id).await {
        Ok(properties) => properties,
        Err(response) => return response,
    };
    let time = time_property(&state, &id, &properties);
    let address = format!("{}/collections/{id}/queryables", base(&state, &headers));
    json_response(
        StatusCode::OK,
        SCHEMA_JSON,
        &queryables_schema(
            &address,
            found.title.as_deref().unwrap_or(&id),
            &properties,
            time.as_ref(),
        ),
    )
}

/// The `OpenAPI` document of these paths.
pub(crate) async fn api(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let text = |name: &str, description: &str| {
        json!({ "name": name, "in": "query", "required": false, "description": description,
            "style": "form", "explode": false, "schema": { "type": "string" } })
    };
    let uri = |name: &str, description: &str| {
        json!({ "name": name, "in": "query", "required": false, "description": description,
            "schema": { "type": "string", "format": "uri", "default": CRS84 } })
    };
    let path = |name: &str| json!({ "name": name, "in": "path", "required": true, "schema": { "type": "string" } });
    let get = |id: &str, summary: &str, media: &str, parameters: Vec<Value>| {
        let mut responses = json!({
            "200": { "description": summary, "content": { media: { "schema": { "type": "object" } } } },
        });
        let refusals = [
            ("400", "A parameter is not valid."),
            ("401", "Sign-in is needed."),
            ("403", "The caller may not read this."),
            ("404", "There is no such resource."),
            ("503", "The data store is unavailable for now."),
        ];
        for (status, description) in refusals {
            responses[status] = json!({ "description": description });
        }
        json!({ "get": { "operationId": id, "summary": summary, "parameters": parameters,
            "responses": responses } })
    };
    let json_media = "application/json";
    let features = "application/geo+json";
    let items = vec![
        path("collectionId"),
        json!({ "name": "limit", "in": "query", "required": false, "style": "form", "explode": false,
            "description": "How many features a page holds at most.",
            "schema": { "type": "integer", "minimum": 1, "maximum": MAX_LIMIT, "default": DEFAULT_LIMIT } }),
        json!({ "name": "offset", "in": "query", "required": false,
            "description": "How many features to skip.",
            "schema": { "type": "integer", "minimum": 0, "default": 0 } }),
        json!({ "name": "bbox", "in": "query", "required": false, "style": "form", "explode": false,
            "description": "Only features that meet this box, in bbox-crs. Heights are left out.",
            "schema": { "type": "array", "items": { "type": "number" }, "minItems": 4, "maxItems": 6 } }),
        uri("bbox-crs", "The CRS of bbox, one the collection lists."),
        text(
            "datetime",
            "A date, an instant or an interval such as 2026-01-01/.. that a feature's time meets.",
        ),
        uri(
            "crs",
            "The CRS of the answer, one the collection lists. Coordinates follow its axis order.",
        ),
        text("filter", "A cql2-text condition on the queryables."),
        json!({ "name": "filter-lang", "in": "query", "required": false,
            "schema": { "type": "string", "enum": ["cql2-text"], "default": "cql2-text" } }),
        uri(
            "filter-crs",
            "The CRS of the geometries of filter, one the collection lists.",
        ),
        text(
            "sortby",
            "Property names between commas, each after + (ascending) or - (descending).",
        ),
        text(
            "properties",
            "The property names to return, between commas.",
        ),
        text("f", "The format of the answer; it is always GeoJSON."),
    ];
    let crs = uri(
        "crs",
        "The CRS of the answer, one the collection lists. Coordinates follow its axis order.",
    );
    json_response(
        StatusCode::OK,
        OPENAPI_JSON,
        &json!({
            "openapi": "3.0.3",
            "info": { "title": "TASTEGEO OGC API - Features", "version": env!("CARGO_PKG_VERSION") },
            "servers": [{ "url": base(&state, &headers) }],
            "paths": {
                "/": get("getLandingPage", "Landing page", json_media, vec![]),
                "/api": get("getApi", "This API definition", "application/vnd.oai.openapi+json", vec![]),
                "/conformance": get("getConformance", "Conformance classes", json_media, vec![]),
                "/collections": get("getCollections", "Collections", json_media, vec![]),
                "/collections/{collectionId}": get("getCollection", "A collection", json_media, vec![path("collectionId")]),
                "/collections/{collectionId}/queryables": get("getQueryables", "The properties a filter may name", SCHEMA_JSON, vec![path("collectionId")]),
                "/collections/{collectionId}/items": get("getFeatures", "Features", features, items),
                "/collections/{collectionId}/items/{featureId}": get("getFeature", "A feature", features, vec![path("collectionId"), path("featureId"), crs]),
            },
        }),
    )
}

/// `GeoJSON` geometry from the WFS, always x then y, in the axis order of its CRS.
fn in_axis_order(geometry: &mut Value, crs: CrsId) {
    fn swap(coordinates: &mut Value) {
        let Some(values) = coordinates.as_array_mut() else {
            return;
        };
        if values.len() >= 2 && values[0].is_number() {
            values.swap(0, 1);
        } else {
            values.iter_mut().for_each(swap);
        }
    }
    if crs.authority_axis_order() == AxisOrder::EastNorth {
        return;
    }
    if let Some(parts) = geometry.get_mut("geometries").and_then(Value::as_array_mut) {
        for part in parts {
            in_axis_order(part, crs);
        }
    } else if let Some(coordinates) = geometry.get_mut("coordinates") {
        swap(coordinates);
    }
}

fn features_response(document: &Value, crs: CrsId) -> Response {
    let mut response = json_response(StatusCode::OK, "application/geo+json", document);
    if let Ok(value) = HeaderValue::from_str(&format!("<{}>", crs_uri(crs))) {
        response.headers_mut().insert("content-crs", value);
    }
    response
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
    for feature in document["features"].as_array_mut().into_iter().flatten() {
        in_axis_order(&mut feature["geometry"], query.crs);
    }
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
        Value::from(Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true)),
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
    let found = match collection_of(&state, client_ip, &headers, &id).await {
        Ok(found) => found,
        Err(response) => return response,
    };
    let query = match items_query(raw.as_deref(), &found.crs()) {
        Ok(query) => query,
        Err(response) => return response,
    };
    let mut conditions = query.filter.clone().into_iter().collect::<Vec<_>>();
    if query.datetime.is_some() || query.crossing.is_some() {
        let properties = match properties_of(&state, client_ip, &headers, &id).await {
            Ok(properties) => properties,
            Err(response) => return response,
        };
        if let Some(interval) = query.datetime {
            let Some(time) = time_property(&state, &id, &properties) else {
                return bad("the collection has no date or time property for datetime");
            };
            conditions.push(time_condition(&time, interval));
        }
        if let Some([west, east]) = &query.crossing {
            let geometry = properties
                .iter()
                .find(|(_, kind)| kind.ends_with("PropertyType"));
            let Some((geometry, _)) = geometry else {
                return bad("the collection has no geometry for bbox");
            };
            conditions.push(format!(
                "BBOX(\"{geometry}\",{west}) OR BBOX(\"{geometry}\",{east})"
            ));
        }
    }
    let condition = match conditions.as_slice() {
        [] => None,
        [one] => Some(one.clone()),
        several => Some(format!("({})", several.join(") AND ("))),
    };
    let srs_name = crs_uri(query.crs);
    let (limit, offset) = (query.limit.to_string(), query.offset.to_string());
    let mut pairs = vec![
        ("REQUEST", "GetFeature"),
        ("TYPENAMES", id.as_str()),
        ("OUTPUTFORMAT", "application/json"),
        ("SRSNAME", srs_name.as_str()),
        ("COUNT", limit.as_str()),
        ("STARTINDEX", offset.as_str()),
    ];
    pairs.extend(
        query
            .pairs
            .iter()
            .map(|(key, value)| (*key, value.as_str())),
    );
    if let Some(condition) = &condition {
        pairs.push(("CQL_FILTER", condition));
    }
    let (status, body) = match wfs(&state, client_ip, &headers, &pairs).await {
        Ok(answer) => answer,
        Err(response) => return response,
    };
    if !status.is_success() || body.first() == Some(&b'<') {
        return failed_items(status, &body);
    }
    let base = base(&state, &headers);
    match items_document(&body, &base, &id, &query, raw.as_deref()) {
        Ok(document) => features_response(&document, query.crs),
        Err(response) => response,
    }
}

pub(crate) async fn item(
    State(state): State<AppState>,
    client_ip: ClientIp,
    headers: HeaderMap,
    AxumPath((id, feature)): AxumPath<(String, String)>,
    RawQuery(raw): RawQuery,
) -> Response {
    let found = match collection_of(&state, client_ip, &headers, &id).await {
        Ok(found) => found,
        Err(response) => return response,
    };
    let crs = form_urlencoded::parse(raw.as_deref().unwrap_or_default().as_bytes())
        .find(|(key, _)| key == "crs")
        .map_or(Ok(CrsId::Crs84), |(_, value)| {
            requested_crs("crs", &value, &found.crs())
        });
    let crs = match crs {
        Ok(crs) => crs,
        Err(response) => return response,
    };
    let srs_name = crs_uri(crs);
    let pairs = [
        ("REQUEST", "GetFeature"),
        ("TYPENAMES", id.as_str()),
        ("OUTPUTFORMAT", "application/json"),
        ("SRSNAME", srs_name.as_str()),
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
    in_axis_order(&mut found["geometry"], crs);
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
    features_response(&found, crs)
}

#[cfg(test)]
mod tests {
    use super::*;

    const OFFERED: [CrsId; 2] = [CrsId::Crs84, CrsId::Epsg(5186)];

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
        let query = items_query(Some("limit=5&offset=10&bbox=-120,30,-100,40&filter=PERSONS%20%3E%201000&filter-lang=cql2-text&properties=STATE_NAME&sortby=-PERSONS,+STATE_NAME"), &OFFERED).unwrap();
        assert_eq!((query.limit, query.offset), (5, 10));
        assert_eq!(
            query.pairs,
            [
                ("PROPERTYNAME", "STATE_NAME".to_owned()),
                ("SORTBY", "PERSONS D,STATE_NAME A".to_owned()),
                ("BBOX", format!("-120,30,-100,40,{CRS84}")),
                ("CQL_CRS", CRS84.to_owned()),
            ]
        );
        assert_eq!(query.filter.as_deref(), Some("PERSONS > 1000"));
        let korean = "http://www.opengis.net/def/crs/EPSG/0/5186";
        let query = items_query(
            Some(&format!("bbox-crs={korean}&bbox=5,1,6,2&crs={korean}")),
            &OFFERED,
        )
        .unwrap();
        assert_eq!(query.crs, CrsId::Epsg(5186));
        assert_eq!(query.pairs, [("BBOX", format!("5,1,6,2,{korean}"))]);
        let query = items_query(Some("bbox=5,1,-9,6,2,9&f=json"), &OFFERED).unwrap();
        assert_eq!(query.pairs, [("BBOX", format!("5,1,6,2,{CRS84}"))]);
        let query = items_query(Some("bbox=177,65,-177,70"), &OFFERED).unwrap();
        assert_eq!(query.pairs, []);
        assert_eq!(
            query.crossing,
            Some([
                format!("177,65,180,70,'{CRS84}'"),
                format!("-180,65,-177,70,'{CRS84}'"),
            ])
        );
        let backwards = format!("bbox-crs={korean}&bbox=5,2,6,1");
        assert!(items_query(Some(&backwards), &OFFERED).is_err());
        assert_eq!(
            items_query(Some("limit=999999"), &OFFERED).unwrap().limit,
            MAX_LIMIT
        );
        for bad in [
            "limit=0",
            "unknown=1",
            "bbox=1,2,3",
            "bbox=1,2,3,4,5",
            "bbox=1,2,3,NaN",
            "bbox=0,5,1,1",
            "filter-lang=cql2-json",
            "crs=EPSG:4326",
            "bbox-crs=http://www.opengis.net/def/crs/EPSG/0/3857",
            "filter-crs=x",
            "sortby=-",
            "sortby=a%20b",
            "datetime=yesterday",
            "datetime=../..",
            "datetime=2026-02-01/2026-01-01",
        ] {
            assert_eq!(
                items_query(Some(bad), &OFFERED).unwrap_err().status(),
                StatusCode::BAD_REQUEST,
                "{bad}"
            );
        }
    }
    #[test]
    fn datetime_becomes_a_condition_on_the_time_of_the_feature() {
        let time = |end: Option<&str>, dates| TimeProperty {
            start: "from".into(),
            end: end.map(Into::into),
            dates,
        };
        for (value, instants, dates) in [
            (
                "2026-01-02",
                "\"from\" >= 2026-01-02T00:00:00.000Z AND \"from\" <= 2026-01-02T23:59:59.999Z",
                "\"from\" >= 2026-01-02 AND \"from\" <= 2026-01-02",
            ),
            (
                "2026-01-02T09:00:00+09:00/..",
                "\"from\" >= 2026-01-02T00:00:00.000Z",
                "\"from\" >= 2026-01-02",
            ),
            (
                "/2026-01-02T12:00:00Z",
                "\"from\" <= 2026-01-02T12:00:00.000Z",
                "\"from\" <= 2026-01-02",
            ),
        ] {
            let interval = interval(value).unwrap();
            assert_eq!(time_condition(&time(None, false), interval), instants);
            assert_eq!(time_condition(&time(None, true), interval), dates);
        }
        assert_eq!(
            time_condition(&time(Some("to"), true), interval("2026-01-02").unwrap()),
            "\"to\" >= 2026-01-02 AND \"from\" <= 2026-01-02"
        );
    }

    #[test]
    fn coordinates_follow_the_axis_order_of_the_crs() {
        let source = json!({ "type": "GeometryCollection", "geometries": [
            { "type": "Point", "coordinates": [1, 2, 9] },
            { "type": "Polygon", "coordinates": [[[1, 2], [3, 4]]] },
        ] });
        let mut geometry = source.clone();
        in_axis_order(&mut geometry, CrsId::Epsg(3857));
        assert_eq!(geometry, source);
        in_axis_order(&mut geometry, CrsId::Epsg(5186));
        assert_eq!(geometry["geometries"][0]["coordinates"], json!([2, 1, 9]));
        assert_eq!(
            geometry["geometries"][1]["coordinates"],
            json!([[[2, 1], [4, 3]]])
        );
        in_axis_order(&mut Value::Null, CrsId::Epsg(5186));
    }
}
