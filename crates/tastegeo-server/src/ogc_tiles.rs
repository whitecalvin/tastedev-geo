//! OGC API – Tiles (`/ogc/tiles/v1`) and OGC API – Styles (`/ogc/styles/v1`).
//!
//! Tiles are this server's WMTS tiles (Mapbox vector tiles, PNG or JPEG) in the two common tile
//! matrix sets, `WebMercatorQuad` (`GeoWebCache`'s `EPSG:900913`) and `WorldCRS84Quad`
//! (`EPSG:4326`), fetched through the WMTS as the caller. The collections are the feature types the
//! caller may read (see `ogc_features`).
//!
//! Styles are the SLD of the styles the caller's WMS capabilities list, as `GeoServer`'s styles
//! module serves them (`?f=sld10`).

#![allow(clippy::result_large_err)]

use axum::extract::{Path as AxumPath, RawQuery, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use quick_xml::Reader;
use quick_xml::events::Event;
use serde_json::{Value, json};

use super::AppState;
use super::ogc_features::{
    ClientIp, collections_of, internal, json_response, link, problem, public_root,
};

const TILES: &str = "/ogc/tiles/v1";
const STYLES: &str = "/ogc/styles/v1";
const MVT: &str = "application/vnd.mapbox-vector-tile";
const SLD10: &str = "application/vnd.ogc.sld+xml;version=1.0";

/// A tile matrix set of the API and the `GeoWebCache` gridset that serves it.
struct MatrixSet {
    id: &'static str,
    title: &'static str,
    uri: &'static str,
    crs: &'static str,
    gridset: &'static str,
    /// Top-left corner, in the set's CRS (x, y).
    origin: [f64; 2],
    /// Cell size and scale denominator of level 0; each level halves them.
    cell: f64,
    scale: f64,
    /// Tiles across at level 0 (one tile tall).
    columns: u64,
    levels: u32,
}

const SETS: &[MatrixSet] = &[
    MatrixSet {
        id: "WebMercatorQuad",
        title: "Google Maps compatible web mercator",
        uri: "http://www.opengis.net/def/tilematrixset/OGC/1.0/WebMercatorQuad",
        crs: "http://www.opengis.net/def/crs/EPSG/0/3857",
        gridset: "EPSG:900913",
        origin: [-20_037_508.342_789_244, 20_037_508.342_789_244],
        cell: 156_543.033_928_041,
        scale: 559_082_264.028_717_8,
        columns: 1,
        levels: 25,
    },
    MatrixSet {
        id: "WorldCRS84Quad",
        title: "CRS84 for the world",
        uri: "http://www.opengis.net/def/tilematrixset/OGC/1.0/WorldCRS84Quad",
        crs: "http://www.opengis.net/def/crs/OGC/1.3/CRS84",
        gridset: "EPSG:4326",
        origin: [-180.0, 90.0],
        cell: 0.703_125,
        scale: 279_541_132.014_358_8,
        columns: 2,
        levels: 22,
    },
];

fn matrix_set(id: &str) -> Option<&'static MatrixSet> {
    SETS.iter().find(|set| set.id == id || set.gridset == id)
}

fn tiles_base(state: &AppState, headers: &HeaderMap) -> String {
    format!("{}{TILES}", public_root(state, headers))
}

fn styles_base(state: &AppState, headers: &HeaderMap) -> String {
    format!("{}{STYLES}", public_root(state, headers))
}

pub(crate) async fn tiles_landing(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let base = tiles_base(&state, &headers);
    json_response(
        StatusCode::OK,
        "application/json",
        &json!({
            "title": "TASTEGEO OGC API - Tiles",
            "description": "Vector and map tiles of this server's layers.",
            "links": [
                link(base.clone(), "self", "application/json", "This document"),
                link(format!("{base}/conformance"), "conformance", "application/json", "Conformance classes"),
                link(format!("{base}/tileMatrixSets"), "http://www.opengis.net/def/rel/ogc/1.0/tiling-schemes", "application/json", "Tile matrix sets"),
                link(format!("{base}/collections"), "data", "application/json", "Collections"),
            ],
        }),
    )
}

pub(crate) async fn tiles_conformance() -> Response {
    json_response(
        StatusCode::OK,
        "application/json",
        &json!({ "conformsTo": [
            "http://www.opengis.net/spec/ogcapi-tiles-1/1.0/conf/core",
            "http://www.opengis.net/spec/ogcapi-tiles-1/1.0/conf/tileset",
            "http://www.opengis.net/spec/ogcapi-tiles-1/1.0/conf/tilesets-list",
            "http://www.opengis.net/spec/ogcapi-tiles-1/1.0/conf/geodata-tilesets",
            "http://www.opengis.net/spec/ogcapi-tiles-1/1.0/conf/mvt",
            "http://www.opengis.net/spec/ogcapi-tiles-1/1.0/conf/png",
            "http://www.opengis.net/spec/ogcapi-tiles-1/1.0/conf/jpeg",
            "http://www.opengis.net/spec/tms/2.0/conf/json-tilematrixset",
        ] }),
    )
}

pub(crate) async fn tile_matrix_sets(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Response {
    let base = tiles_base(&state, &headers);
    json_response(
        StatusCode::OK,
        "application/json",
        &json!({ "tileMatrixSets": SETS.iter().map(|set| json!({
            "id": set.id,
            "title": set.title,
            "uri": set.uri,
            "links": [link(format!("{base}/tileMatrixSets/{}", set.id), "self", "application/json", set.title)],
        })).collect::<Vec<_>>() }),
    )
}

fn matrix_set_json(set: &MatrixSet) -> Value {
    let matrices = (0..set.levels)
        .map(|level| {
            let factor = f64::from(2_u32.pow(level.min(30)));
            json!({
                "id": level.to_string(),
                "scaleDenominator": set.scale / factor,
                "cellSize": set.cell / factor,
                "cornerOfOrigin": "topLeft",
                "pointOfOrigin": set.origin,
                "tileWidth": 256,
                "tileHeight": 256,
                "matrixWidth": set.columns << level,
                "matrixHeight": 1_u64 << level,
            })
        })
        .collect::<Vec<_>>();
    json!({ "id": set.id, "title": set.title, "uri": set.uri, "crs": set.crs, "orderedAxes": if set.columns == 2 { ["Lon", "Lat"] } else { ["X", "Y"] }, "tileMatrices": matrices })
}

pub(crate) async fn tile_matrix_set(AxumPath(id): AxumPath<String>) -> Response {
    match matrix_set(&id) {
        Some(set) if set.id == id => {
            json_response(StatusCode::OK, "application/json", &matrix_set_json(set))
        }
        _ => problem(StatusCode::NOT_FOUND, "NotFound", "no such tile matrix set"),
    }
}

fn tileset_json(base: &str, collection: &str, set: &MatrixSet) -> Value {
    let template = tastegeo_rest_api::web_address(format!(
        "{base}/collections/{collection}/tiles/{}/{{tileMatrix}}/{{tileRow}}/{{tileCol}}",
        set.id
    ));
    json!({
        "title": format!("{collection} in {}", set.id),
        "tileMatrixSetURI": set.uri,
        "crs": set.crs,
        "dataType": "vector",
        "links": [
            link(format!("{base}/collections/{collection}/tiles/{}", set.id), "self", "application/json", "This tileset"),
            link(format!("{base}/tileMatrixSets/{}", set.id), "http://www.opengis.net/def/rel/ogc/1.0/tiling-scheme", "application/json", set.title),
            json!({ "href": format!("{template}?f=mvt"), "rel": "item", "type": MVT, "templated": true, "title": "Vector tiles" }),
            json!({ "href": format!("{template}?f=png"), "rel": "item", "type": "image/png", "templated": true, "title": "Map tiles" }),
        ],
    })
}

pub(crate) async fn tiles_collections(
    State(state): State<AppState>,
    client_ip: ClientIp,
    headers: HeaderMap,
) -> Response {
    let base = tiles_base(&state, &headers);
    match collections_of(&state, client_ip, &headers).await {
        Ok(list) => json_response(
            StatusCode::OK,
            "application/json",
            &json!({
                "links": [link(format!("{base}/collections"), "self", "application/json", "Collections")],
                "collections": list.iter().map(|collection| json!({
                    "id": collection.id,
                    "title": collection.title.clone().unwrap_or_else(|| collection.id.clone()),
                    "links": [link(format!("{base}/collections/{}/tiles", collection.id), "http://www.opengis.net/def/rel/ogc/1.0/tilesets-vector", "application/json", "Tilesets")],
                })).collect::<Vec<_>>(),
            }),
        ),
        Err(response) => response,
    }
}

async fn known_collection(
    state: &AppState,
    client_ip: ClientIp,
    headers: &HeaderMap,
    id: &str,
) -> Result<(), Response> {
    let list = collections_of(state, client_ip, headers).await?;
    if list.iter().any(|collection| collection.id == id) {
        Ok(())
    } else {
        Err(problem(
            StatusCode::NOT_FOUND,
            "NotFound",
            "no such collection",
        ))
    }
}

pub(crate) async fn tilesets(
    State(state): State<AppState>,
    client_ip: ClientIp,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
) -> Response {
    if let Err(response) = known_collection(&state, client_ip, &headers, &id).await {
        return response;
    }
    let base = tiles_base(&state, &headers);
    json_response(
        StatusCode::OK,
        "application/json",
        &json!({ "tilesets": SETS.iter().map(|set| tileset_json(&base, &id, set)).collect::<Vec<_>>() }),
    )
}

pub(crate) async fn tileset(
    State(state): State<AppState>,
    client_ip: ClientIp,
    headers: HeaderMap,
    AxumPath((id, set)): AxumPath<(String, String)>,
) -> Response {
    let Some(found) = matrix_set(&set).filter(|found| found.id == set) else {
        return problem(StatusCode::NOT_FOUND, "NotFound", "no such tile matrix set");
    };
    if let Err(response) = known_collection(&state, client_ip, &headers, &id).await {
        return response;
    }
    let base = tiles_base(&state, &headers);
    json_response(
        StatusCode::OK,
        "application/json",
        &tileset_json(&base, &id, found),
    )
}

/// The WMTS `FORMAT` of a tile request's `f` (vector tiles when absent).
fn tile_format(raw: Option<&str>) -> Option<&'static str> {
    let format = form_urlencoded::parse(raw.unwrap_or_default().as_bytes())
        .find(|(key, _)| key == "f")
        .map(|(_, value)| value.into_owned());
    match format.as_deref() {
        None | Some("mvt") => Some(MVT),
        Some("png") => Some("image/png"),
        Some("jpeg" | "jpg") => Some("image/jpeg"),
        Some(_) => None,
    }
}

pub(crate) async fn tile(
    State(state): State<AppState>,
    client_ip: ClientIp,
    headers: HeaderMap,
    AxumPath((id, set, level, row, column)): AxumPath<(String, String, u32, u64, u64)>,
    RawQuery(raw): RawQuery,
) -> Response {
    let Some(found) = matrix_set(&set) else {
        return problem(StatusCode::NOT_FOUND, "NotFound", "no such tile matrix set");
    };
    let Some(format) = tile_format(raw.as_deref()) else {
        return problem(
            StatusCode::BAD_REQUEST,
            "InvalidParameterValue",
            "f is mvt, png or jpeg",
        );
    };
    if level >= found.levels || row >= 1_u64 << level || column >= found.columns << level {
        return problem(
            StatusCode::NOT_FOUND,
            "NotFound",
            "the tile is outside the tile matrix set",
        );
    }
    let (matrix, row, column) = (
        format!("{}:{level}", found.gridset),
        row.to_string(),
        column.to_string(),
    );
    let pairs = [
        ("SERVICE", "WMTS"),
        ("VERSION", "1.0.0"),
        ("REQUEST", "GetTile"),
        ("LAYER", id.as_str()),
        ("STYLE", ""),
        ("FORMAT", format),
        ("TILEMATRIXSET", found.gridset),
        ("TILEMATRIX", matrix.as_str()),
        ("TILEROW", row.as_str()),
        ("TILECOL", column.as_str()),
    ];
    match internal(
        &state,
        client_ip,
        &headers,
        tastegeo_ogc_common::Service::Wmts,
        &pairs,
    )
    .await
    {
        Ok((status, kind, body)) if status.is_success() && !kind.contains("xml") => {
            let mut response = (StatusCode::OK, body).into_response();
            if let Ok(value) = HeaderValue::from_str(if kind.is_empty() { format } else { &kind }) {
                response.headers_mut().insert("content-type", value);
            }
            response
        }
        Ok((_, _, body)) => {
            let text = String::from_utf8_lossy(&body);
            if text.contains("LayerNotDefined") || text.contains("TileOutOfRange") {
                problem(StatusCode::NOT_FOUND, "NotFound", "no such tile")
            } else {
                problem(
                    StatusCode::BAD_REQUEST,
                    "InvalidParameterValue",
                    "the tile could not be made",
                )
            }
        }
        Err(response) => response,
    }
}

// ── Styles ─────────────────────────────────────────────────────────────────────────────────────

/// The style names a WMS capabilities document lists for its layers.
fn style_names(xml: &[u8]) -> Vec<String> {
    let mut reader = Reader::from_reader(xml);
    reader.config_mut().trim_text(true);
    let mut stack = Vec::<String>::new();
    let mut names = Vec::<String>::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) => {
                stack.push(String::from_utf8_lossy(element.local_name().as_ref()).into_owned());
            }
            Ok(Event::Text(text)) => {
                if stack.len() >= 2
                    && stack[stack.len() - 1] == "Name"
                    && stack[stack.len() - 2] == "Style"
                    && let Ok(text) = text.decode()
                    && !names.iter().any(|name| *name == text)
                {
                    names.push(text.into_owned());
                }
            }
            Ok(Event::End(_)) => {
                stack.pop();
            }
            Ok(Event::Eof) | Err(_) => break,
            Ok(_) => {}
        }
    }
    names
}

async fn visible_styles(
    state: &AppState,
    client_ip: ClientIp,
    headers: &HeaderMap,
) -> Result<Vec<String>, Response> {
    let pairs = [
        ("SERVICE", "WMS"),
        ("VERSION", "1.3.0"),
        ("REQUEST", "GetCapabilities"),
    ];
    let (status, _, body) = internal(
        state,
        client_ip,
        headers,
        tastegeo_ogc_common::Service::Wms,
        &pairs,
    )
    .await?;
    if !status.is_success() {
        return Err(problem(
            StatusCode::SERVICE_UNAVAILABLE,
            "Unavailable",
            "the map service is not available",
        ));
    }
    Ok(style_names(&body))
}

pub(crate) async fn styles_landing(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let base = styles_base(&state, &headers);
    json_response(
        StatusCode::OK,
        "application/json",
        &json!({
            "title": "TASTEGEO OGC API - Styles",
            "links": [
                link(base.clone(), "self", "application/json", "This document"),
                link(format!("{base}/conformance"), "conformance", "application/json", "Conformance classes"),
                link(format!("{base}/styles"), "http://www.opengis.net/def/rel/ogc/1.0/styles", "application/json", "Styles"),
            ],
        }),
    )
}

pub(crate) async fn styles_conformance() -> Response {
    json_response(
        StatusCode::OK,
        "application/json",
        &json!({ "conformsTo": [
            "http://www.opengis.net/spec/ogcapi-styles-1/1.0/conf/core",
            "http://www.opengis.net/spec/ogcapi-styles-1/1.0/conf/sld-10",
        ] }),
    )
}

pub(crate) async fn styles(
    State(state): State<AppState>,
    client_ip: ClientIp,
    headers: HeaderMap,
) -> Response {
    let base = styles_base(&state, &headers);
    match visible_styles(&state, client_ip, &headers).await {
        Ok(names) => json_response(
            StatusCode::OK,
            "application/json",
            &json!({
                "styles": names.iter().map(|name| json!({
                    "id": name,
                    "title": name,
                    "links": [link(format!("{base}/styles/{name}?f=sld10"), "stylesheet", SLD10, "SLD 1.0")],
                })).collect::<Vec<_>>(),
                "links": [link(format!("{base}/styles"), "self", "application/json", "Styles")],
            }),
        ),
        Err(response) => response,
    }
}

pub(crate) async fn style(
    State(state): State<AppState>,
    client_ip: ClientIp,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
    RawQuery(raw): RawQuery,
) -> Response {
    let format = form_urlencoded::parse(raw.unwrap_or_default().as_bytes())
        .find(|(key, _)| key == "f")
        .map(|(_, value)| value.into_owned());
    if format.as_deref().is_some_and(|format| format != "sld10") {
        return problem(
            StatusCode::BAD_REQUEST,
            "InvalidParameterValue",
            "styles are given as sld10",
        );
    }
    match visible_styles(&state, client_ip, &headers).await {
        Ok(names) if names.contains(&id) => {}
        Ok(_) => return problem(StatusCode::NOT_FOUND, "NotFound", "no such style"),
        Err(response) => return response,
    }
    let Some((_, catalog)) = state
        .rest_catalog
        .as_ref()
        .and_then(|runtime| runtime.catalog_snapshot())
    else {
        return problem(
            StatusCode::SERVICE_UNAVAILABLE,
            "Unavailable",
            "the catalog is not available",
        );
    };
    // Capabilities name workspace styles with or without their workspace.
    let found = catalog.styles.get(&id).or_else(|| {
        catalog
            .styles
            .iter()
            .find(|(name, _)| name.rsplit(':').next() == Some(id.as_str()))
            .map(|(_, style)| style)
    });
    let Some(found) = found else {
        return problem(StatusCode::NOT_FOUND, "NotFound", "no such style");
    };
    let mut response = (StatusCode::OK, found.source.clone()).into_response();
    response
        .headers_mut()
        .insert("content-type", HeaderValue::from_static(SLD10));
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn describes_the_two_tile_matrix_sets() {
        let mercator = matrix_set_json(matrix_set("WebMercatorQuad").unwrap());
        assert_eq!(mercator["tileMatrices"][0]["matrixWidth"], 1);
        assert_eq!(mercator["tileMatrices"][3]["matrixHeight"], 8);
        let level_one = mercator["tileMatrices"][1]["cellSize"].as_f64().unwrap();
        assert!((level_one - 78_271.516_964_020_5).abs() < 1e-6);
        let world = matrix_set_json(matrix_set("WorldCRS84Quad").unwrap());
        assert_eq!(world["tileMatrices"][0]["matrixWidth"], 2);
        assert_eq!(world["tileMatrices"].as_array().unwrap().len(), 22);
        assert_eq!(matrix_set("EPSG:900913").unwrap().id, "WebMercatorQuad");
        assert_eq!(tile_format(Some("f=png")), Some("image/png"));
        assert_eq!(tile_format(None), Some(MVT));
        assert_eq!(tile_format(Some("f=gif")), None);
    }

    #[test]
    fn reads_style_names_from_wms_capabilities() {
        let xml = br"<WMS_Capabilities><Capability><Layer><Layer><Name>topp:states</Name><Style><Name>population</Name><Title>Population</Title></Style><Style><Name>polygon</Name></Style></Layer><Layer><Name>sf:roads</Name><Style><Name>polygon</Name></Style></Layer></Layer></Capability></WMS_Capabilities>";
        assert_eq!(style_names(xml), ["population", "polygon"]);
    }
}
