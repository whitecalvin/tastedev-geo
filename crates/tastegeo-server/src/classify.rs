//! `GeoServer`'s sldService over REST: classifies one attribute of a layer into a thematic style.
//!
//!   GET /rest/sldservice/{layer}/classify.json   {attribute, method, geometry, rules:[…], sld}
//!   GET /rest/sldservice/{layer}/classify.xml    `<Rules>`, or the whole SLD with `fullSLD=true`
//!
//! Parameters: `attribute` (required), `method` (`equalInterval` · `quantile` · `jenks` ·
//! `standardDeviation` · `uniqueInterval`), `intervals` (classes, default 5), `ramp` (`red` · `blue`
//! · `green` · `gray` · `jet` · `random` · `custom` with `startColor` / `endColor` / `midColor`),
//! `reverse`. The layer's features are read through the WFS with the caller's own headers, so
//! layer grants and data rules apply as to any WFS request.

use axum::Extension;
use axum::extract::{Path as AxumPath, RawQuery, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use tastegeo_style::classify::{
    ClassMethod, ClassValue, ClassifyOptions, GeometryKind, MAX_CLASSES, Ramp, classify, rules_xml,
};

use super::{
    Action, AppState, ResolvedClientIp, authorize_rest_collection, bounded_json, dispatch_ows,
    emit_rest_success, rest_denial,
};

/// Most features a classification reads.
const MAX_FEATURES: usize = 100_000;

fn msg(message: impl Into<String>) -> String {
    message.into()
}

fn bad(message: impl Into<String>) -> Response {
    (StatusCode::BAD_REQUEST, message.into()).into_response()
}

struct Request {
    attribute: String,
    method: ClassMethod,
    intervals: usize,
    ramp: Ramp,
    reverse: bool,
    full_sld: bool,
}

fn parse(query: Option<&str>) -> Result<Request, String> {
    let pairs = form_urlencoded::parse(query.unwrap_or_default().as_bytes())
        .map(|(key, value)| (key.to_ascii_lowercase(), value.into_owned()))
        .collect::<Vec<_>>();
    let get = |key: &str| {
        pairs
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
    };
    let flag = |key: &str| get(key).is_some_and(|value| value.eq_ignore_ascii_case("true"));
    let attribute = get("attribute")
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| msg("attribute is required"))?
        .trim()
        .to_owned();
    let method = match get("method") {
        None => ClassMethod::EqualInterval,
        Some(value) => ClassMethod::parse(value).ok_or_else(|| msg("unknown method"))?,
    };
    let intervals = match get("intervals") {
        None => 5,
        Some(value) => value
            .parse::<usize>()
            .ok()
            .filter(|count| (1..=MAX_CLASSES).contains(count))
            .ok_or_else(|| msg(format!("intervals must be 1 to {MAX_CLASSES}")))?,
    };
    let ramp = match get("ramp").unwrap_or("red") {
        custom if custom.eq_ignore_ascii_case("custom") => Ramp::Custom {
            start: get("startcolor")
                .ok_or_else(|| msg("startColor is required for a custom ramp"))?
                .to_owned(),
            end: get("endcolor")
                .ok_or_else(|| msg("endColor is required for a custom ramp"))?
                .to_owned(),
            mid: get("midcolor").map(str::to_owned),
        },
        named => Ramp::named(named).ok_or_else(|| msg("unknown ramp"))?,
    };
    Ok(Request {
        attribute,
        method,
        intervals,
        ramp,
        reverse: flag("reverse"),
        full_sld: flag("fullsld"),
    })
}

/// The attribute values and geometry kind of the layer's features, from a `GeoJSON` collection.
fn values_of(body: &[u8], attribute: &str) -> Result<(Vec<ClassValue>, GeometryKind), String> {
    let document: serde_json::Value =
        serde_json::from_slice(body).map_err(|_| "the layer's features could not be read")?;
    let features = document
        .get("features")
        .and_then(serde_json::Value::as_array)
        .ok_or("the layer's features could not be read")?;
    let mut geometry = None;
    let mut found = false;
    let mut values = Vec::with_capacity(features.len());
    for feature in features {
        if geometry.is_none() {
            geometry = feature
                .pointer("/geometry/type")
                .and_then(serde_json::Value::as_str)
                .and_then(GeometryKind::of_geojson);
        }
        let Some(value) = feature
            .get("properties")
            .and_then(|properties| properties.get(attribute))
        else {
            continue;
        };
        found = true;
        match value {
            serde_json::Value::Number(number) => {
                if let Some(number) = number.as_f64() {
                    values.push(ClassValue::Number(number));
                }
            }
            serde_json::Value::String(text) => values.push(
                text.trim()
                    .parse::<f64>()
                    .map_or_else(|_| ClassValue::Text(text.clone()), ClassValue::Number),
            ),
            serde_json::Value::Bool(flag) => values.push(ClassValue::Text(flag.to_string())),
            _ => {}
        }
    }
    if !found && !features.is_empty() {
        return Err(format!("the layer has no attribute {attribute}"));
    }
    Ok((values, geometry.unwrap_or(GeometryKind::Polygon)))
}

#[allow(
    clippy::too_many_lines,
    reason = "one handler reads the request, the features and writes either form"
)]
pub(crate) async fn rest_classify(
    State(state): State<AppState>,
    client_ip: Option<Extension<ResolvedClientIp>>,
    AxumPath((layer, file)): AxumPath<(String, String)>,
    RawQuery(query): RawQuery,
    headers: HeaderMap,
) -> Response {
    let xml = match file.as_str() {
        "classify.json" | "classify" => false,
        "classify.xml" => true,
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    let principal = match authorize_rest_collection(&state, &headers, Action::Read, "styles") {
        Ok(principal) => principal,
        Err(denial) => return rest_denial(&state, &headers, Action::Read, denial),
    };
    if layer.is_empty()
        || layer.len() > 320
        || layer
            .chars()
            .any(|character| character.is_control() || character == '/')
    {
        return bad("invalid layer");
    }
    let request = match parse(query.as_deref()) {
        Ok(request) => request,
        Err(message) => return bad(message),
    };
    let wfs_query = {
        let mut serializer = form_urlencoded::Serializer::new(String::new());
        serializer
            .append_pair("service", "WFS")
            .append_pair("version", "1.1.0")
            .append_pair("request", "GetFeature")
            .append_pair("typeName", &layer)
            .append_pair("outputFormat", "application/json")
            .append_pair("maxFeatures", &MAX_FEATURES.to_string());
        serializer.finish()
    };
    let response = Box::pin(dispatch_ows(
        state.clone(),
        client_ip,
        headers.clone(),
        Some(wfs_query),
        axum::body::Bytes::new(),
        Some(tastegeo_ogc_common::Service::Wfs),
        None,
    ))
    .await;
    let status = response.status();
    let json_response = response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .is_some_and(|v| matches!(v.trim(), "application/json" | "application/geo+json"));
    if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) {
        return status.into_response();
    }
    let Ok(body) = axum::body::to_bytes(response.into_body(), state.limits.max_output_bytes).await
    else {
        return (
            StatusCode::PAYLOAD_TOO_LARGE,
            "the layer's features are too large",
        )
            .into_response();
    };
    if !status.is_success() || !json_response {
        return (
            StatusCode::NOT_FOUND,
            "the layer's features could not be read",
        )
            .into_response();
    }
    let (values, geometry) = match values_of(&body, &request.attribute) {
        Ok(found) => found,
        Err(message) => return bad(message),
    };
    let name = layer.rsplit(':').next().unwrap_or(&layer);
    let options = ClassifyOptions {
        name: format!("{name}_{}", request.attribute),
        attribute: request.attribute.clone(),
        method: request.method,
        intervals: request.intervals,
        ramp: request.ramp,
        reverse: request.reverse,
        geometry,
    };
    let classification =
        match tokio::task::spawn_blocking(move || classify(&values, &options)).await {
            Ok(Ok(classification)) => classification,
            Ok(Err(error)) => return bad(error.to_string()),
            Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        };
    emit_rest_success(
        &state,
        &headers,
        &principal,
        Action::Read,
        "sldservice-classify",
    );
    if xml {
        let body = if request.full_sld {
            classification.sld
        } else {
            rules_xml(&classification)
        };
        return (
            StatusCode::OK,
            [(axum::http::header::CONTENT_TYPE, "application/xml")],
            body,
        )
            .into_response();
    }
    let rules = classification
        .rules
        .iter()
        .map(|rule| {
            serde_json::json!({
                "title": rule.title,
                "filter": rule.filter,
                "color": rule.color,
                "count": rule.count,
                "low": rule.low,
                "high": rule.high,
                "value": rule.value,
            })
        })
        .collect::<Vec<_>>();
    bounded_json(
        &serde_json::json!({
            "attribute": request.attribute,
            "method": request.method.name(),
            "geometry": geometry.name(),
            "rules": rules,
            "sld": classification.sld,
        }),
        state.limits.max_output_bytes,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_values_and_geometry_from_geojson() {
        let body = br#"{"type":"FeatureCollection","features":[{"type":"Feature","geometry":{"type":"MultiLineString","coordinates":[]},"properties":{"lanes":2,"kind":"road"}},{"type":"Feature","geometry":null,"properties":{"lanes":"4","kind":"rail"}},{"type":"Feature","properties":{"lanes":null}}]}"#;
        let (values, geometry) = values_of(body, "lanes").unwrap();
        assert_eq!(values, [ClassValue::Number(2.0), ClassValue::Number(4.0)]);
        assert_eq!(geometry, GeometryKind::Line);
        assert!(values_of(body, "missing").is_err());
        assert!(
            parse(Some("method=quantile")).is_err(),
            "attribute is required"
        );
        assert!(parse(Some("attribute=a&intervals=0")).is_err());
        assert!(parse(Some("attribute=a&ramp=custom&startColor=%23000000")).is_err());
        let request = parse(Some(
            "attribute=a&method=jenks&intervals=7&ramp=blue&reverse=true&fullSLD=true",
        ))
        .unwrap();
        assert_eq!(
            (
                request.method,
                request.intervals,
                request.reverse,
                request.full_sld
            ),
            (ClassMethod::NaturalBreaks, 7, true, true)
        );
    }
}
