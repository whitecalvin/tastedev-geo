//! `ras:Contour`: contour lines of a raster band, drawn with the style's line and text rules.
//!
//! The raster query of a map is aligned with its pixels, so the lines are traced (marching
//! squares) between pixel centres and returned in map coordinates as one feature per level, with
//! the attributes `GeoServer` gives them: `contour` (the lines) and `value` (the level).
//! Levels come from `levels` (a list) or `interval`; `band` picks the band (default 0).

use std::collections::BTreeMap;

use tastegeo_datastore_api::{
    AttributeDescriptor, AttributeWriteMode, CoverageSchema, DataType, Feature, FeatureType,
    RasterChunk, RasterDataType, Value,
};
use tastegeo_geometry::{Coordinate, Envelope, Geometry};
use tastegeo_render::RenderFeature;
use tastegeo_style::Transformation;

/// Most levels one map draws.
const MAX_LEVELS: usize = 512;

pub(crate) fn is_contour(transformation: &Transformation) -> bool {
    matches!(
        transformation.process.as_str(),
        "ras:Contour" | "gs:Contour"
    )
}

fn sample(data_type: RasterDataType, bytes: &[u8]) -> Option<f64> {
    let value = match data_type {
        RasterDataType::UInt8 => f64::from(*bytes.first()?),
        RasterDataType::UInt16 => f64::from(u16::from_le_bytes(bytes.try_into().ok()?)),
        RasterDataType::Int16 => f64::from(i16::from_le_bytes(bytes.try_into().ok()?)),
        RasterDataType::UInt32 => f64::from(u32::from_le_bytes(bytes.try_into().ok()?)),
        RasterDataType::Int32 => f64::from(i32::from_le_bytes(bytes.try_into().ok()?)),
        RasterDataType::Float32 => f64::from(f32::from_le_bytes(bytes.try_into().ok()?)),
        RasterDataType::Float64 => f64::from_le_bytes(bytes.try_into().ok()?),
    };
    value.is_finite().then_some(value)
}

/// The band's samples on the map grid (row-major, `NaN` where there is no data).
fn grid(
    schema: &CoverageSchema,
    chunks: &[RasterChunk],
    band: usize,
    width: usize,
    height: usize,
) -> Vec<f64> {
    let no_data = schema.bands.get(band).and_then(|band| band.no_data);
    let mut values = vec![f64::NAN; width * height];
    for chunk in chunks.iter().filter(|chunk| chunk.band == band) {
        let size = chunk.data_type.bytes_per_sample();
        let (chunk_width, chunk_height) = (
            usize::try_from(chunk.width).unwrap_or(0),
            usize::try_from(chunk.height).unwrap_or(0),
        );
        let (left, top) = (
            usize::try_from(chunk.x).unwrap_or(usize::MAX),
            usize::try_from(chunk.y).unwrap_or(usize::MAX),
        );
        for row in 0..chunk_height {
            for column in 0..chunk_width {
                let (x, y) = (left.saturating_add(column), top.saturating_add(row));
                if x >= width || y >= height {
                    continue;
                }
                let at = (row * chunk_width + column) * size;
                let Some(value) = chunk
                    .data
                    .get(at..at + size)
                    .and_then(|bytes| sample(chunk.data_type, bytes))
                else {
                    continue;
                };
                if no_data.is_some_and(|no_data| (value - no_data).abs() < f64::EPSILON) {
                    continue;
                }
                values[y * width + x] = value;
            }
        }
    }
    values
}

/// The levels to trace: the `levels` list, else every `interval` between the data's extremes.
fn levels(transformation: &Transformation, values: &[f64]) -> Vec<f64> {
    if let Some(list) = transformation.parameters.get("levels") {
        let mut levels = list
            .split([',', ' '])
            .filter_map(|value| value.trim().parse::<f64>().ok())
            .filter(|value| value.is_finite())
            .collect::<Vec<_>>();
        levels.sort_by(f64::total_cmp);
        levels.dedup();
        levels.truncate(MAX_LEVELS);
        return levels;
    }
    let Some(interval) = transformation
        .parameters
        .get("interval")
        .and_then(|value| value.trim().parse::<f64>().ok())
        .filter(|value| value.is_finite() && *value > 0.0)
    else {
        return Vec::new();
    };
    let finite = values.iter().copied().filter(|value| value.is_finite());
    let (low, high) = finite.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), value| {
        (low.min(value), high.max(value))
    });
    if !low.is_finite() {
        return Vec::new();
    }
    let mut level = (low / interval).ceil() * interval;
    let mut levels = Vec::new();
    while level <= high && levels.len() < MAX_LEVELS {
        levels.push(level);
        level += interval;
    }
    levels
}

/// Marching squares over pixel centres: the segments of one level, in pixel coordinates.
fn segments(values: &[f64], width: usize, height: usize, level: f64) -> Vec<[(f64, f64); 2]> {
    let mut out = Vec::new();
    #[allow(clippy::cast_precision_loss, reason = "pixel positions")]
    let centre = |x: usize, y: usize| (x as f64 + 0.5, y as f64 + 0.5);
    let cross = |a: (f64, f64), va: f64, b: (f64, f64), vb: f64| {
        let t = if (vb - va).abs() < f64::EPSILON {
            0.5
        } else {
            (level - va) / (vb - va)
        };
        (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
    };
    for y in 0..height.saturating_sub(1) {
        for x in 0..width.saturating_sub(1) {
            let corners = [(x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)];
            let samples = corners.map(|(cx, cy)| values[cy * width + cx]);
            if samples.iter().any(|value| value.is_nan()) {
                continue;
            }
            let points = corners.map(|(cx, cy)| centre(cx, cy));
            // Edges: top, right, bottom, left — each crossed when its ends lie on both sides.
            let mut crossings = Vec::with_capacity(4);
            for edge in 0..4 {
                let (a, b) = (edge, (edge + 1) % 4);
                if (samples[a] >= level) != (samples[b] >= level) {
                    crossings.push(cross(points[a], samples[a], points[b], samples[b]));
                }
            }
            match crossings.as_slice() {
                [start, end] => out.push([*start, *end]),
                // A saddle: pair the crossings by the cell's mean value.
                [top, right, bottom, left] => {
                    let mean = samples.iter().sum::<f64>() / 4.0;
                    if (mean >= level) == (samples[0] >= level) {
                        out.push([*top, *right]);
                        out.push([*bottom, *left]);
                    } else {
                        out.push([*top, *left]);
                        out.push([*right, *bottom]);
                    }
                }
                _ => {}
            }
        }
    }
    out
}

/// Joins segments that share ends into longer lines (labels follow lines, not dashes).
fn chain(segments: &[[(f64, f64); 2]]) -> Vec<Vec<(f64, f64)>> {
    #[allow(clippy::cast_possible_truncation, reason = "rounded pixel positions")]
    let key = |point: (f64, f64)| {
        (
            (point.0 * 1e6).round() as i64,
            (point.1 * 1e6).round() as i64,
        )
    };
    let mut ends: BTreeMap<(i64, i64), Vec<usize>> = BTreeMap::new();
    for (index, segment) in segments.iter().enumerate() {
        for point in segment {
            ends.entry(key(*point)).or_default().push(index);
        }
    }
    let mut used = vec![false; segments.len()];
    let mut lines = Vec::new();
    for start in 0..segments.len() {
        if used[start] {
            continue;
        }
        used[start] = true;
        let mut line = std::collections::VecDeque::from(segments[start].to_vec());
        // Grow the line at its back, then at its front.
        for front in [false, true] {
            loop {
                let tip = if front { line[0] } else { line[line.len() - 1] };
                let Some(next) = ends.get(&key(tip)).and_then(|candidates| {
                    candidates
                        .iter()
                        .copied()
                        .find(|candidate| !used[*candidate])
                }) else {
                    break;
                };
                used[next] = true;
                let [a, b] = segments[next];
                let other = if key(a) == key(tip) { b } else { a };
                if front {
                    line.push_front(other);
                } else {
                    line.push_back(other);
                }
            }
        }
        lines.push(line.into_iter().collect());
    }
    lines
}

/// The contour features of a raster on a `width` × `height` map covering `bbox`.
pub(crate) fn contour(
    transformation: &Transformation,
    schema: &CoverageSchema,
    chunks: &[RasterChunk],
    bbox: Envelope,
    width: u32,
    height: u32,
) -> (FeatureType, Vec<RenderFeature>) {
    let band = transformation
        .parameters
        .get("band")
        .and_then(|value| value.trim().parse::<usize>().ok())
        .unwrap_or(0);
    let (columns, rows) = (
        usize::try_from(width).unwrap_or(0),
        usize::try_from(height).unwrap_or(0),
    );
    let values = grid(schema, chunks, band, columns, rows);
    let world = |(x, y): (f64, f64)| Coordinate {
        x: bbox.min_x + x / f64::from(width) * (bbox.max_x - bbox.min_x),
        y: bbox.max_y - y / f64::from(height) * (bbox.max_y - bbox.min_y),
        z: None,
    };
    let feature_type = FeatureType {
        name: "contours".into(),
        attributes: vec![
            AttributeDescriptor {
                name: "contour".into(),
                data_type: DataType::Geometry,
                nullable: false,
                write_mode: AttributeWriteMode::GeneratedAlways,
            },
            AttributeDescriptor {
                name: "value".into(),
                data_type: DataType::Float64,
                nullable: false,
                write_mode: AttributeWriteMode::GeneratedAlways,
            },
        ],
        geometry_attribute: Some("contour".into()),
        crs: None,
    };
    let features = levels(transformation, &values)
        .into_iter()
        .enumerate()
        .filter_map(|(index, level)| {
            let lines = chain(&segments(&values, columns, rows, level));
            if lines.is_empty() {
                return None;
            }
            let geometry = Geometry::MultiLineString(
                lines
                    .into_iter()
                    .map(|line| line.into_iter().map(world).collect())
                    .collect(),
            );
            Some(RenderFeature {
                feature: Feature {
                    id: format!("contour.{index}"),
                    values: BTreeMap::from([
                        ("contour".to_owned(), Value::Geometry(geometry.clone())),
                        ("value".to_owned(), Value::Float64(level)),
                    ]),
                },
                geometry,
            })
        })
        .collect();
    (feature_type, features)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tastegeo_datastore_api::RasterBand;

    /// A 6 × 6 grid rising from 0 on the left to 50 on the right.
    fn ramp() -> (CoverageSchema, Vec<RasterChunk>) {
        let schema = CoverageSchema {
            name: "dem".into(),
            crs: tastegeo_crs::CrsId::Epsg(4326),
            envelope: Envelope::new(0.0, 0.0, 6.0, 6.0),
            width: 6,
            height: 6,
            bands: vec![RasterBand {
                name: "height".into(),
                data_type: RasterDataType::Float32,
                no_data: Some(-1.0),
            }],
        };
        let mut data = Vec::new();
        for _ in 0..6 {
            for x in 0..6_u8 {
                data.extend_from_slice(&(f32::from(x) * 10.0).to_le_bytes());
            }
        }
        let chunk = RasterChunk {
            x: 0,
            y: 0,
            width: 6,
            height: 6,
            band: 0,
            data_type: RasterDataType::Float32,
            data,
        };
        (schema, vec![chunk])
    }

    fn transformation(parameters: &[(&str, &str)]) -> Transformation {
        Transformation {
            process: "ras:Contour".into(),
            parameters: parameters
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect(),
        }
    }

    #[test]
    fn traces_vertical_lines_across_a_ramp_at_each_level() {
        let (schema, chunks) = ramp();
        let (feature_type, features) = contour(
            &transformation(&[("levels", "15,35")]),
            &schema,
            &chunks,
            Envelope::new(0.0, 0.0, 6.0, 6.0),
            6,
            6,
        );
        assert_eq!(feature_type.geometry_attribute.as_deref(), Some("contour"));
        assert_eq!(features.len(), 2);
        let Geometry::MultiLineString(lines) = &features[0].geometry else {
            panic!("{:?}", features[0].geometry);
        };
        // One joined line from the top centre row to the bottom one, at x = 2 (between 10 and 20).
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].len(), 6);
        assert!(
            lines[0].iter().all(|point| (point.x - 2.0).abs() < 1e-9),
            "{lines:?}"
        );
        assert_eq!(features[1].feature.values["value"], Value::Float64(35.0));
    }

    #[test]
    fn steps_by_interval_and_skips_missing_data() {
        let (schema, mut chunks) = ramp();
        assert_eq!(
            levels(
                &transformation(&[("interval", "20")]),
                &[3.0, 41.0, f64::NAN]
            ),
            [20.0, 40.0]
        );
        // A no-data column breaks the lines that would cross it.
        for row in 0..6 {
            let at = (row * 6 + 2) * 4;
            chunks[0].data[at..at + 4].copy_from_slice(&(-1.0_f32).to_le_bytes());
        }
        let (_, features) = contour(
            &transformation(&[("levels", "15")]),
            &schema,
            &chunks,
            Envelope::new(0.0, 0.0, 6.0, 6.0),
            6,
            6,
        );
        assert_eq!(features.len(), 0);
        assert_eq!(
            contour(
                &transformation(&[]),
                &schema,
                &chunks,
                Envelope::new(0.0, 0.0, 6.0, 6.0),
                6,
                6
            )
            .1
            .len(),
            0
        );
    }
}
