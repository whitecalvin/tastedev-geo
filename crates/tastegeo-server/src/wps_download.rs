//! `gs:Download` (`GeoServer`'s WPS download process): a layer's features, filtered by CQL and a
//! region of interest and optionally reprojected, as a download file. The features are read
//! through this server's WFS with the caller's own headers, so layer grants and data rules apply.
//!
//! Run directly it answers with the file (`RawDataOutput`) or an `ExecuteResponse` holding it in
//! base64; stored (`storeExecuteResponse`) it runs in the background and the `ExecuteResponse`
//! references the file at `request=GetExecutionResult`.

use axum::Extension;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use tastegeo_wps::{DownloadFile, Execute, InputValue, OutputForm, WpsException};

use super::{AppState, ResolvedClientIp, dispatch_ows, wps_http_response};

/// The file a `gs:Download` produced.
#[derive(Debug)]
pub(crate) struct DownloadResult {
    pub bytes: Vec<u8>,
    pub content_type: String,
    pub filename: String,
}

/// Why a download did not produce a file.
pub(crate) enum DownloadFailure {
    /// The caller may not read the layer (401 or 403).
    Status(StatusCode),
    Exception(WpsException),
}

fn invalid(locator: &str, message: impl Into<String>) -> DownloadFailure {
    DownloadFailure::Exception(WpsException {
        code: "InvalidParameterValue",
        locator: Some(locator.to_owned()),
        message: message.into(),
    })
}

fn failed(message: impl Into<String>) -> DownloadFailure {
    DownloadFailure::Exception(WpsException {
        code: "NoApplicableCode",
        locator: None,
        message: message.into(),
    })
}

/// The text of an input (a literal, or the text of complex data).
fn input<'a>(execute: &'a Execute, name: &str) -> Option<&'a str> {
    execute
        .inputs
        .iter()
        .find(|(input, _)| input == name)
        .and_then(|(_, value)| match value {
            InputValue::Literal(text) | InputValue::Complex { text, .. } => Some(text.trim()),
            InputValue::Reference { .. } => None,
        })
        .filter(|text| !text.is_empty())
}

/// The EPSG code of `EPSG:n`, `urn:ogc:def:crs:EPSG::n` or a plain number.
fn epsg(text: &str) -> Option<u32> {
    text.rsplit(':').next()?.trim().parse().ok()
}

/// The text of an OWS exception report, else the start of the body.
fn exception_text(body: &[u8]) -> String {
    let text = String::from_utf8_lossy(body);
    text.split_once("ExceptionText>")
        .and_then(|(_, rest)| rest.split_once("</"))
        .map_or_else(
            || text.chars().take(300).collect(),
            |(message, _)| {
                message
                    .replace("&lt;", "<")
                    .replace("&gt;", ">")
                    .replace("&amp;", "&")
            },
        )
}

/// Sends a WFS request as the caller and returns the response status, headers and body.
async fn wfs(
    state: &AppState,
    client_ip: Option<Extension<ResolvedClientIp>>,
    headers: &HeaderMap,
    query: String,
) -> Result<(HeaderMap, Vec<u8>), DownloadFailure> {
    let response = Box::pin(dispatch_ows(
        state.clone(),
        client_ip,
        headers.clone(),
        Some(query),
        axum::body::Bytes::new(),
        Some(tastegeo_ogc_common::Service::Wfs),
        None,
    ))
    .await;
    let status = response.status();
    if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) {
        return Err(DownloadFailure::Status(status));
    }
    let response_headers = response.headers().clone();
    let body = axum::body::to_bytes(response.into_body(), state.limits.max_output_bytes)
        .await
        .map_err(|_| failed("the download is larger than this server returns"))?;
    if !status.is_success() {
        return Err(failed(exception_text(&body)));
    }
    Ok((response_headers, body.to_vec()))
}

/// The layer's geometry attribute, from its `DescribeFeatureType` schema.
async fn geometry_attribute(
    state: &AppState,
    client_ip: Option<Extension<ResolvedClientIp>>,
    headers: &HeaderMap,
    layer: &str,
) -> Result<String, DownloadFailure> {
    let query = form_urlencoded::Serializer::new(String::new())
        .append_pair("service", "WFS")
        .append_pair("version", "1.1.0")
        .append_pair("request", "DescribeFeatureType")
        .append_pair("typeName", layer)
        .finish();
    let (_, body) = wfs(state, client_ip, headers, query).await?;
    let schema = String::from_utf8_lossy(&body);
    schema
        .split('<')
        .filter(|element| {
            element.contains("element ")
                || element.starts_with("xsd:element")
                || element.starts_with("xs:element")
        })
        .find_map(|element| {
            let attribute = |name: &str| {
                element
                    .split_once(&format!("{name}=\""))
                    .and_then(|(_, rest)| rest.split_once('"'))
                    .map(|(value, _)| value)
            };
            attribute("type")
                .filter(|kind| kind.starts_with("gml:") && kind.ends_with("PropertyType"))
                .and(attribute("name"))
                .map(str::to_owned)
        })
        .ok_or_else(|| {
            invalid(
                "ROI",
                format!("{layer} has no geometry to compare the region with"),
            )
        })
}

/// Runs a `gs:Download`.
#[allow(
    clippy::too_many_lines,
    reason = "reads every input, builds the filter and sends the request"
)]
pub(crate) async fn run_download(
    state: &AppState,
    client_ip: Option<Extension<ResolvedClientIp>>,
    headers: &HeaderMap,
    execute: &Execute,
) -> Result<DownloadResult, DownloadFailure> {
    tastegeo_wps::check_inputs(execute).map_err(DownloadFailure::Exception)?;
    let layer =
        input(execute, "layerName").ok_or_else(|| invalid("layerName", "layerName is required"))?;
    if layer.len() > 320
        || layer
            .chars()
            .any(|character| character.is_control() || character == '/')
    {
        return Err(invalid("layerName", "not a layer name"));
    }
    let requested = input(execute, "outputFormat").unwrap_or("application/zip");
    let (format, extension) = tastegeo_wps::download_format(requested).ok_or_else(|| {
        invalid(
            "outputFormat",
            format!("{requested} is not a download format"),
        )
    })?;
    let mut filters = Vec::new();
    if let Some(filter) = input(execute, "filter") {
        filters.push(format!("({filter})"));
    }
    if let Some(region) = input(execute, "ROI") {
        let limits = tastegeo_geometry::GeometryLimits::default();
        let (geometry, region_srid) = if region.starts_with('{') {
            tastegeo_geometry::from_geojson(region.as_bytes(), limits)
                .map(|geometry| (geometry, None))
        } else {
            tastegeo_geometry::from_wkt(region, limits)
                .map(|decoded| (decoded.geometry, decoded.srid))
        }
        .map_err(|_| invalid("ROI", "the region of interest is not WKT or GeoJSON"))?;
        let wkt =
            tastegeo_geometry::to_wkt(&geometry, tastegeo_geometry::WktOptions::default(), limits)
                .map_err(|_| invalid("ROI", "the region of interest is too large"))?;
        // roiCRS, else the SRID of an EWKT region, else EPSG:4326.
        let srid = match input(execute, "roiCRS") {
            None => region_srid.unwrap_or(4326),
            Some(crs) => {
                epsg(crs).ok_or_else(|| invalid("roiCRS", format!("{crs} is not an EPSG code")))?
            }
        };
        let attribute = geometry_attribute(state, client_ip, headers, layer).await?;
        let attribute = if attribute
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_')
        {
            attribute
        } else {
            format!("\"{}\"", attribute.replace('"', ""))
        };
        filters.push(format!("INTERSECTS({attribute}, SRID={srid};{wkt})"));
    }
    let target_crs = match input(execute, "targetCRS") {
        None => None,
        Some(crs) => Some(
            epsg(crs).ok_or_else(|| invalid("targetCRS", format!("{crs} is not an EPSG code")))?,
        ),
    };
    // The serializer is not `Send`; finish the query before awaiting.
    let query = {
        let mut query = form_urlencoded::Serializer::new(String::new());
        query
            .append_pair("service", "WFS")
            .append_pair("version", "1.1.0")
            .append_pair("request", "GetFeature")
            .append_pair("typeName", layer)
            .append_pair("outputFormat", format);
        if !filters.is_empty() {
            query.append_pair("CQL_FILTER", &filters.join(" AND "));
        }
        if let Some(code) = target_crs {
            query.append_pair("srsName", &format!("EPSG:{code}"));
        }
        query.finish()
    };
    let (response_headers, bytes) = wfs(state, client_ip, headers, query).await?;
    let content_type = response_headers
        .get(axum::http::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("application/octet-stream")
        .to_owned();
    let local = layer.rsplit(':').next().unwrap_or(layer);
    let filename = response_headers
        .get(axum::http::header::CONTENT_DISPOSITION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split_once("filename="))
        .map_or_else(
            || {
                let base = local.replace(
                    |character: char| {
                        !character.is_ascii_alphanumeric() && character != '_' && character != '-'
                    },
                    "_",
                );
                format!("{base}.{extension}")
            },
            |(_, name)| name.trim_matches('"').to_owned(),
        );
    Ok(DownloadResult {
        bytes,
        content_type,
        filename,
    })
}

/// The file as an HTTP download.
pub(crate) fn file_response(result: &DownloadResult) -> Response {
    let disposition = format!("attachment; filename={}", result.filename);
    (
        StatusCode::OK,
        [
            (
                axum::http::header::CONTENT_TYPE,
                result.content_type.clone(),
            ),
            (axum::http::header::CONTENT_DISPOSITION, disposition),
        ],
        result.bytes.clone(),
    )
        .into_response()
}

/// Runs a `gs:Download` and answers directly: the file, or an `ExecuteResponse` holding it.
pub(crate) async fn respond(
    state: &AppState,
    client_ip: Option<Extension<ResolvedClientIp>>,
    headers: &HeaderMap,
    execute: &Execute,
    online_resource: &str,
) -> Response {
    match run_download(state, client_ip, headers, execute).await {
        Ok(result) => match execute.output {
            OutputForm::Raw { .. } => file_response(&result),
            OutputForm::Document { .. } => wps_http_response(tastegeo_wps::download_document(
                online_resource,
                DownloadFile::Inline {
                    mime_type: &result.content_type,
                    bytes: &result.bytes,
                },
                None,
            )),
        },
        Err(DownloadFailure::Status(status)) => status.into_response(),
        Err(DownloadFailure::Exception(exception)) => wps_http_response(exception.response()),
    }
}
