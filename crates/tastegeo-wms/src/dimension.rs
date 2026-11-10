//! Time and elevation of feature types (`GeoServer`'s vector dimensions): a feature's attribute
//! (and optional end attribute) is matched against the request's `TIME` / `ELEVATION`, else the
//! dimension's default. Values are single instants or numbers, `start/end` ranges, or lists of
//! either separated by commas; a feature matches when its value (or range) meets one of them.

use std::collections::BTreeMap;

use chrono::{DateTime, NaiveDate, NaiveDateTime, SecondsFormat, Utc};
use tastegeo_catalog::{ResourceDimension, VectorDimension};
use tastegeo_datastore_api::{Feature, Value};

/// An instant from ISO 8601 text: a full timestamp (any offset, or none for UTC) or a date.
#[must_use]
pub fn instant(text: &str) -> Option<DateTime<Utc>> {
    let text = text.trim();
    if let Ok(value) = DateTime::parse_from_rfc3339(text) {
        return Some(value.with_timezone(&Utc));
    }
    for format in [
        "%Y-%m-%dT%H:%M:%S%.f",
        "%Y-%m-%d %H:%M:%S%.f",
        "%Y-%m-%dT%H:%M",
    ] {
        if let Ok(value) = NaiveDateTime::parse_from_str(text.trim_end_matches('Z'), format) {
            return Some(value.and_utc());
        }
    }
    // `2026-01-02`, or a dBase date (`20260102`).
    NaiveDate::parse_from_str(text, "%Y-%m-%d")
        .or_else(|_| NaiveDate::parse_from_str(text, "%Y%m%d"))
        .ok()
        .and_then(|date| date.and_hms_opt(0, 0, 0))
        .map(|value| value.and_utc())
}

/// A feature value as a dimension value: an instant written as `GeoServer` writes it
/// (`2026-01-02T00:00:00.000Z`), or a number.
#[must_use]
pub fn dimension_text(value: &Value, time: bool) -> Option<String> {
    let text = match value {
        Value::String(text) | Value::Date(text) | Value::DateTime(text) => text.clone(),
        Value::Int32(number) => number.to_string(),
        Value::Int64(number) => number.to_string(),
        Value::Float64(number) if number.is_finite() => number.to_string(),
        Value::Decimal(number) => number.to_string(),
        _ => return None,
    };
    if time {
        instant(&text).map(|value| value.to_rfc3339_opts(SecondsFormat::Millis, true))
    } else {
        text.trim()
            .parse::<f64>()
            .ok()
            .filter(|number| number.is_finite())
            .map(|number| number.to_string())
    }
}

/// One requested value or range, as comparable numbers (seconds for time).
fn ranges(text: &str, time: bool) -> Vec<(f64, f64)> {
    #[allow(
        clippy::cast_precision_loss,
        reason = "seconds since 1970 compare well as floats"
    )]
    let point = |text: &str| -> Option<f64> {
        if time {
            instant(text).map(|value| value.timestamp_millis() as f64 / 1000.0)
        } else {
            text.trim()
                .parse::<f64>()
                .ok()
                .filter(|number| number.is_finite())
        }
    };
    text.split(',')
        .filter_map(
            |item| match item.split('/').collect::<Vec<_>>().as_slice() {
                [single] => point(single).map(|value| (value, value)),
                // `start/end` or `start/end/period` (the period does not narrow a match).
                [start, end, ..] => Some((point(start)?, point(end)?)),
                [] => None,
            },
        )
        .collect()
}

fn feature_range(feature: &Feature, dimension: &VectorDimension, time: bool) -> Option<(f64, f64)> {
    let value = |name: &str| {
        feature
            .values
            .get(name)
            .and_then(|value| dimension_text(value, time))
            .and_then(|text| ranges(&text, time).first().copied())
            .map(|(start, _)| start)
    };
    let start = value(&dimension.attribute)?;
    let end = dimension
        .end_attribute
        .as_deref()
        .and_then(value)
        .unwrap_or(start);
    Some((start.min(end), start.max(end)))
}

/// The features shown for the request's dimension values (or the defaults).
#[must_use]
pub fn filter_features(
    mut features: Vec<Feature>,
    dimensions: &[VectorDimension],
    resolved: &[ResourceDimension],
    requested: &BTreeMap<String, String>,
) -> Vec<Feature> {
    for dimension in dimensions {
        let time = dimension.name == "time";
        let asked = requested
            .get(&dimension.name.to_ascii_uppercase())
            .map(String::as_str)
            .filter(|value| !value.trim().is_empty() && !value.eq_ignore_ascii_case("current"));
        let default = resolved
            .iter()
            .find(|one| one.name == dimension.name)
            .map(|one| one.default_value.as_str())
            .filter(|value| !value.is_empty());
        let Some(wanted) = asked.or(default) else {
            continue;
        };
        let wanted = ranges(wanted, time);
        if wanted.is_empty() {
            features.clear();
            continue;
        }
        // A second of slack for instants written with and without milliseconds.
        let slack = if time { 0.000_5 } else { 1e-9 };
        features.retain(|feature| {
            feature_range(feature, dimension, time).is_some_and(|(start, end)| {
                wanted
                    .iter()
                    .any(|(low, high)| start <= high + slack && end >= low - slack)
            })
        });
    }
    features
}

/// The distinct values of a feature type's dimension, sorted, with `GeoServer`'s defaults: the
/// latest time, the lowest elevation.
#[must_use]
pub fn resolve(dimension: &VectorDimension, features: &[Feature]) -> Option<ResourceDimension> {
    let time = dimension.name == "time";
    let mut values = Vec::<(f64, String)>::new();
    for feature in features {
        for name in
            std::iter::once(dimension.attribute.as_str()).chain(dimension.end_attribute.as_deref())
        {
            if let Some(text) = feature
                .values
                .get(name)
                .and_then(|value| dimension_text(value, time))
                && let Some((key, _)) = ranges(&text, time).first().copied()
            {
                values.push((key, text));
            }
        }
    }
    values.sort_by(|left, right| left.0.total_cmp(&right.0));
    values.dedup_by(|left, right| left.0.total_cmp(&right.0).is_eq());
    let default_value = if time { values.last() } else { values.first() }?.1.clone();
    Some(ResourceDimension {
        name: dimension.name.clone(),
        units: if time {
            "ISO8601".into()
        } else {
            "EPSG:5030".into()
        },
        unit_symbol: (!time).then(|| "m".to_owned()),
        default_value,
        values: values.into_iter().map(|(_, text)| text).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feature(id: &str, date: &str, depth: f64) -> Feature {
        Feature {
            id: id.into(),
            values: BTreeMap::from([
                ("obs".to_owned(), Value::DateTime(date.to_owned())),
                ("depth".to_owned(), Value::Float64(depth)),
            ]),
        }
    }

    fn time() -> VectorDimension {
        VectorDimension {
            name: "time".into(),
            attribute: "obs".into(),
            end_attribute: None,
        }
    }

    fn features() -> Vec<Feature> {
        vec![
            feature("a", "2026-01-01T00:00:00Z", 5.0),
            feature("b", "2026-01-02 12:00:00", 10.0),
            feature("c", "20260103", 5.0),
        ]
    }

    #[test]
    fn resolves_values_and_defaults() {
        let resolved = resolve(&time(), &features()).unwrap();
        assert_eq!(
            resolved.values,
            [
                "2026-01-01T00:00:00.000Z",
                "2026-01-02T12:00:00.000Z",
                "2026-01-03T00:00:00.000Z"
            ]
        );
        assert_eq!(resolved.default_value, "2026-01-03T00:00:00.000Z");
        let depth = VectorDimension {
            name: "elevation".into(),
            attribute: "depth".into(),
            end_attribute: None,
        };
        let resolved_depth = resolve(&depth, &features()).unwrap();
        assert_eq!(
            (
                resolved_depth.values.len(),
                resolved_depth.default_value.as_str()
            ),
            (2, "5")
        );
    }

    #[test]
    fn keeps_the_features_of_the_requested_or_default_values() {
        let dimensions = [time()];
        let resolved = [resolve(&time(), &features()).unwrap()];
        let ids = |requested: &[(&str, &str)]| {
            let requested = requested
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect();
            filter_features(features(), &dimensions, &resolved, &requested)
                .into_iter()
                .map(|feature| feature.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(&[]), ["c"], "the latest time by default");
        assert_eq!(ids(&[("TIME", "2026-01-02T12:00:00.000Z")]), ["b"]);
        assert_eq!(
            ids(&[("TIME", "2026-01-01/2026-01-02T23:59:59Z")]),
            ["a", "b"]
        );
        assert_eq!(ids(&[("TIME", "2026-01-01,2026-01-03")]), ["a", "c"]);
        assert_eq!(ids(&[("TIME", "current")]), ["c"]);
        assert_eq!(ids(&[("TIME", "not a time")]), Vec::<String>::new());
        // Without a default (no values) and no request, nothing is filtered.
        assert_eq!(
            filter_features(features(), &dimensions, &[], &BTreeMap::new()).len(),
            3
        );
    }
}
