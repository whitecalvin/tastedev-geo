//! `GeoServer` rendering transformations run on a vector layer before its rules draw it.
//!
//! - `vec:PointStacker` gathers the features into square cells of the map (`cellSize` pixels) and
//!   draws one point per cell with `count`, `countunique` (and `normCount`, `normCountUnique` when
//!   `normalize` is true), so rules can filter and label on them.
//! - `vec:Heatmap` spreads each feature's weight (`weightAttr`, else 1) over `radiusPixels` and
//!   draws the surface, scaled to 0–1, with the rule's `RasterSymbolizer` colour map.
//!
//! Both work in the map's pixel space, as `GeoServer` does with its `env(wms_…)` arguments.

use std::collections::BTreeMap;

use tastegeo_datastore_api::{
    AttributeDescriptor, AttributeWriteMode, DataType, Feature, FeatureType, Value,
};
use tastegeo_geometry::{Coordinate, Envelope, Geometry};
use tastegeo_render::RenderFeature;
use tastegeo_style::Transformation;

/// Processes this module runs; others are refused rather than drawn untransformed.
pub(crate) fn supported(transformation: &Transformation) -> bool {
    matches!(
        transformation.process.as_str(),
        "vec:PointStacker" | "vec:Heatmap" | "gs:PointStacker" | "gs:Heatmap"
    )
}

pub(crate) fn is_heatmap(transformation: &Transformation) -> bool {
    matches!(
        transformation.process.as_str(),
        "vec:Heatmap" | "gs:Heatmap"
    )
}

/// Where the map is: its extent in map coordinates and size in pixels.
#[derive(Clone, Copy, Debug)]
pub(crate) struct MapFrame {
    pub bbox: Envelope,
    pub width: u32,
    pub height: u32,
}

impl MapFrame {
    fn pixel(self, coordinate: Coordinate) -> (f64, f64) {
        let x = (coordinate.x - self.bbox.min_x) / (self.bbox.max_x - self.bbox.min_x)
            * f64::from(self.width);
        let y = (self.bbox.max_y - coordinate.y) / (self.bbox.max_y - self.bbox.min_y)
            * f64::from(self.height);
        (x, y)
    }
}

/// The point a feature is stacked or weighed at: the point itself, else its envelope's centre.
fn anchor(geometry: &Geometry) -> Option<Coordinate> {
    match geometry {
        Geometry::Point(point) => *point,
        other => other.envelope().map(|envelope| Coordinate {
            x: f64::midpoint(envelope.min_x, envelope.max_x),
            y: f64::midpoint(envelope.min_y, envelope.max_y),
            z: None,
        }),
    }
}

fn number(
    parameters: &BTreeMap<String, String>,
    name: &str,
    default: f64,
    range: std::ops::RangeInclusive<f64>,
) -> f64 {
    parameters
        .get(name)
        .and_then(|value| value.trim().parse::<f64>().ok())
        .filter(|value| value.is_finite())
        .map_or(default, |value| value.clamp(*range.start(), *range.end()))
}

fn value_number(value: Option<&Value>) -> Option<f64> {
    match value? {
        Value::Int32(value) => Some(f64::from(*value)),
        #[allow(
            clippy::cast_precision_loss,
            reason = "weights only need float precision"
        )]
        Value::Int64(value) => Some(*value as f64),
        Value::Float64(value) => Some(*value),
        Value::Decimal(value) => value.to_f64(),
        Value::String(value) => value.trim().parse().ok(),
        Value::Boolean(value) => Some(if *value { 1.0 } else { 0.0 }),
        _ => None,
    }
    .filter(|value: &f64| value.is_finite())
}

/// Count, distinct locations, sum of x, sum of y and first location of one cell's features.
type Stack = (
    u64,
    std::collections::BTreeSet<(u64, u64)>,
    f64,
    f64,
    Coordinate,
);

/// What a transformation keeps of the features it has seen, so a layer can be read in batches.
#[derive(Clone, Debug)]
pub(crate) struct Gathered {
    cells: BTreeMap<(i64, i64), Stack>,
    grid: Vec<f64>,
}

impl Gathered {
    pub(crate) fn new(transformation: &Transformation, frame: MapFrame) -> Self {
        let cells = if is_heatmap(transformation) {
            let (_, width, height) = heat_grid(transformation, frame);
            width * height
        } else {
            0
        };
        Self {
            cells: BTreeMap::new(),
            grid: vec![0.0; cells],
        }
    }

    pub(crate) fn add(
        &mut self,
        transformation: &Transformation,
        features: &[RenderFeature],
        frame: MapFrame,
    ) {
        if is_heatmap(transformation) {
            add_heat(&mut self.grid, transformation, features, frame);
        } else {
            add_stacks(&mut self.cells, transformation, features, frame);
        }
    }
}

fn add_stacks(
    cells: &mut BTreeMap<(i64, i64), Stack>,
    transformation: &Transformation,
    features: &[RenderFeature],
    frame: MapFrame,
) {
    let cell = number(&transformation.parameters, "cellSize", 20.0, 1.0..=1024.0);
    for feature in features {
        let Some(point) = anchor(&feature.geometry) else {
            continue;
        };
        let (x, y) = frame.pixel(point);
        #[allow(clippy::cast_possible_truncation, reason = "cells of a bounded map")]
        let key = ((x / cell).floor() as i64, (y / cell).floor() as i64);
        let entry = cells
            .entry(key)
            .or_insert_with(|| (0, std::collections::BTreeSet::new(), 0.0, 0.0, point));
        entry.0 += 1;
        entry.1.insert((point.x.to_bits(), point.y.to_bits()));
        entry.2 += point.x;
        entry.3 += point.y;
    }
}

fn stack_schema(normalize: bool) -> FeatureType {
    let mut attributes = vec![
        AttributeDescriptor {
            name: "geom".into(),
            data_type: DataType::Geometry,
            nullable: false,
            write_mode: AttributeWriteMode::GeneratedAlways,
        },
        AttributeDescriptor {
            name: "count".into(),
            data_type: DataType::Int64,
            nullable: false,
            write_mode: AttributeWriteMode::GeneratedAlways,
        },
        AttributeDescriptor {
            name: "countunique".into(),
            data_type: DataType::Int64,
            nullable: false,
            write_mode: AttributeWriteMode::GeneratedAlways,
        },
    ];
    if normalize {
        for name in ["normCount", "normCountUnique"] {
            attributes.push(AttributeDescriptor {
                name: name.into(),
                data_type: DataType::Float64,
                nullable: false,
                write_mode: AttributeWriteMode::GeneratedAlways,
            });
        }
    }
    FeatureType {
        name: "stacked".into(),
        attributes,
        geometry_attribute: Some("geom".into()),
        crs: None,
    }
}

/// `vec:PointStacker`: one feature per occupied cell, with the counts as attributes.
pub(crate) fn point_stacker(
    transformation: &Transformation,
    gathered: &Gathered,
) -> (FeatureType, Vec<RenderFeature>) {
    let cells = &gathered.cells;
    let normalize = transformation
        .parameters
        .get("normalize")
        .is_some_and(|value| value.eq_ignore_ascii_case("true"));
    let keep_single = transformation
        .parameters
        .get("preserveLocation")
        .is_some_and(|value| {
            value.eq_ignore_ascii_case("single") || value.eq_ignore_ascii_case("superimposed")
        });
    let most = cells.values().map(|cell| cell.0).max().unwrap_or(1).max(1);
    let most_unique = cells
        .values()
        .map(|cell| cell.1.len())
        .max()
        .unwrap_or(1)
        .max(1);
    let schema = stack_schema(normalize);
    let stacked = cells
        .values()
        .enumerate()
        .map(|(index, &(count, ref unique, sum_x, sum_y, first))| {
            #[allow(clippy::cast_precision_loss, reason = "counts of a bounded map")]
            let location = if keep_single && unique.len() == 1 {
                first
            } else {
                Coordinate {
                    x: sum_x / count as f64,
                    y: sum_y / count as f64,
                    z: None,
                }
            };
            let geometry = Geometry::Point(Some(location));
            let unique = u64::try_from(unique.len()).unwrap_or(u64::MAX);
            let mut values = BTreeMap::from([
                ("geom".to_owned(), Value::Geometry(geometry.clone())),
                (
                    "count".to_owned(),
                    Value::Int64(i64::try_from(count).unwrap_or(i64::MAX)),
                ),
                (
                    "countunique".to_owned(),
                    Value::Int64(i64::try_from(unique).unwrap_or(i64::MAX)),
                ),
            ]);
            if normalize {
                #[allow(clippy::cast_precision_loss, reason = "counts of a bounded map")]
                {
                    values.insert(
                        "normCount".into(),
                        Value::Float64(count as f64 / most as f64),
                    );
                    values.insert(
                        "normCountUnique".into(),
                        Value::Float64(unique as f64 / most_unique as f64),
                    );
                }
            }
            RenderFeature {
                feature: Feature {
                    id: format!("stacked.{index}"),
                    values,
                },
                geometry,
            }
        })
        .collect();
    (schema, stacked)
}

fn heat_radius(transformation: &Transformation) -> f64 {
    number(
        &transformation.parameters,
        "radiusPixels",
        10.0,
        1.0..=256.0,
    )
}

/// Pixels per grid cell, and the grid's width and height in cells.
fn heat_grid(transformation: &Transformation, frame: MapFrame) -> (f64, usize, usize) {
    let per_cell = number(&transformation.parameters, "pixelsPerCell", 1.0, 1.0..=64.0);
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "bounded map sizes"
    )]
    let (grid_width, grid_height) = (
        (f64::from(frame.width) / per_cell).ceil().max(1.0) as usize,
        (f64::from(frame.height) / per_cell).ceil().max(1.0) as usize,
    );
    (per_cell, grid_width, grid_height)
}

fn add_heat(
    grid: &mut [f64],
    transformation: &Transformation,
    features: &[RenderFeature],
    frame: MapFrame,
) {
    let radius = heat_radius(transformation);
    let (per_cell, grid_width, grid_height) = heat_grid(transformation, frame);
    let weight = transformation.parameters.get("weightAttr");
    // Points just outside the map still warm its edge.
    let margin = radius / per_cell;
    for feature in features {
        let Some(point) = anchor(&feature.geometry) else {
            continue;
        };
        let amount = match weight {
            Some(name) => match value_number(feature.feature.values.get(name)) {
                Some(value) => value,
                None => continue,
            },
            None => 1.0,
        };
        let (x, y) = frame.pixel(point);
        let (gx, gy) = (x / per_cell, y / per_cell);
        #[allow(clippy::cast_precision_loss, reason = "bounded map sizes")]
        if gx < -margin
            || gy < -margin
            || gx >= grid_width as f64 + margin
            || gy >= grid_height as f64 + margin
        {
            continue;
        }
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss,
            reason = "clamped to the grid"
        )]
        let (cx, cy) = (
            gx.clamp(0.0, (grid_width - 1) as f64) as usize,
            gy.clamp(0.0, (grid_height - 1) as f64) as usize,
        );
        grid[cy * grid_width + cx] += amount;
    }
}

/// `vec:Heatmap`: the weighted density at every map pixel, scaled so the densest is 1.
pub(crate) fn heatmap(
    transformation: &Transformation,
    gathered: &Gathered,
    frame: MapFrame,
) -> Vec<f32> {
    let radius = heat_radius(transformation);
    let (per_cell, grid_width, grid_height) = heat_grid(transformation, frame);
    // A separable Gaussian whose radius covers about three standard deviations.
    let reach = (radius / per_cell).ceil().max(1.0);
    let sigma = (reach / 3.0).max(0.5);
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "bounded radius"
    )]
    let reach = reach as usize;
    #[allow(clippy::cast_precision_loss, reason = "small offsets")]
    let kernel = (0..=2 * reach)
        .map(|index| {
            let distance = index as f64 - reach as f64;
            (-(distance * distance) / (2.0 * sigma * sigma)).exp()
        })
        .collect::<Vec<_>>();
    let blur = |source: &[f64], horizontal: bool| {
        let mut out = vec![0.0; source.len()];
        for y in 0..grid_height {
            for x in 0..grid_width {
                let value = source[y * grid_width + x];
                if value == 0.0 {
                    continue;
                }
                for (index, factor) in kernel.iter().enumerate() {
                    let offset = index.wrapping_sub(reach);
                    let (tx, ty) = if horizontal {
                        (x.wrapping_add(offset), y)
                    } else {
                        (x, y.wrapping_add(offset))
                    };
                    if tx < grid_width && ty < grid_height {
                        out[ty * grid_width + tx] += value * factor;
                    }
                }
            }
        }
        out
    };
    let grid = blur(&blur(&gathered.grid, true), false);
    let most = grid.iter().copied().fold(0.0_f64, f64::max);
    let width = usize::try_from(frame.width).unwrap_or(0);
    let height = usize::try_from(frame.height).unwrap_or(0);
    let mut surface = vec![0.0_f32; width * height];
    if most > 0.0 {
        for y in 0..height {
            for x in 0..width {
                #[allow(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    clippy::cast_precision_loss,
                    reason = "pixel to cell"
                )]
                let (cx, cy) = (
                    ((x as f64) / per_cell) as usize,
                    ((y as f64) / per_cell) as usize,
                );
                #[allow(clippy::cast_possible_truncation, reason = "a 0–1 ratio")]
                let value = (grid[cy.min(grid_height - 1) * grid_width + cx.min(grid_width - 1)]
                    / most) as f32;
                surface[y * width + x] = value;
            }
        }
    }
    surface
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(x: f64, y: f64, weight: i32) -> RenderFeature {
        let geometry = Geometry::Point(Some(Coordinate { x, y, z: None }));
        RenderFeature {
            feature: Feature {
                id: format!("p.{x}.{y}"),
                values: BTreeMap::from([
                    ("w".to_owned(), Value::Int32(weight)),
                    ("geom".to_owned(), Value::Geometry(geometry.clone())),
                ]),
            },
            geometry,
        }
    }

    fn frame() -> MapFrame {
        MapFrame {
            bbox: Envelope::new(0.0, 0.0, 100.0, 100.0),
            width: 100,
            height: 100,
        }
    }

    fn transformation(process: &str, parameters: &[(&str, &str)]) -> Transformation {
        Transformation {
            process: process.into(),
            parameters: parameters
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect(),
        }
    }

    /// One feature at a time, as a layer read in batches.
    fn gathered(transformation: &Transformation, features: &[RenderFeature]) -> Gathered {
        let mut gathered = Gathered::new(transformation, frame());
        for feature in features {
            gathered.add(transformation, std::slice::from_ref(feature), frame());
        }
        gathered
    }

    #[test]
    fn stacks_points_into_cells_with_counts() {
        let features = [
            point(1.0, 99.0, 1),
            point(2.0, 98.0, 1),
            point(2.0, 98.0, 1),
            point(80.0, 20.0, 1),
        ];
        let transformation = transformation(
            "vec:PointStacker",
            &[("cellSize", "10"), ("normalize", "true")],
        );
        let (schema, stacked) =
            point_stacker(&transformation, &gathered(&transformation, &features));
        assert_eq!(schema.geometry_attribute.as_deref(), Some("geom"));
        assert_eq!(stacked.len(), 2);
        let counts = stacked
            .iter()
            .map(|one| {
                (
                    one.feature.values["count"].clone(),
                    one.feature.values["countunique"].clone(),
                )
            })
            .collect::<Vec<_>>();
        assert!(counts.contains(&(Value::Int64(3), Value::Int64(2))));
        assert!(counts.contains(&(Value::Int64(1), Value::Int64(1))));
        let full = stacked
            .iter()
            .find(|one| one.feature.values["count"] == Value::Int64(3))
            .unwrap();
        assert_eq!(full.feature.values["normCount"], Value::Float64(1.0));
        // The stacked point sits at the mean of its members.
        assert_eq!(
            full.geometry,
            Geometry::Point(Some(Coordinate {
                x: 5.0 / 3.0,
                y: 295.0 / 3.0,
                z: None
            }))
        );
    }

    #[test]
    fn heatmap_peaks_at_the_heaviest_point_and_fades_with_distance() {
        let features = [point(50.0, 50.0, 3), point(20.0, 80.0, 1)];
        let weighted = transformation(
            "vec:Heatmap",
            &[("weightAttr", "w"), ("radiusPixels", "12")],
        );
        let surface = heatmap(&weighted, &gathered(&weighted, &features), frame());
        assert_eq!(surface.len(), 100 * 100);
        let at = |x: usize, y: usize| surface[y * 100 + x];
        assert!((at(50, 50) - 1.0).abs() < 1e-6, "{}", at(50, 50));
        assert!(at(20, 20) > 0.2 && at(20, 20) < at(50, 50));
        assert!(at(56, 50) < at(52, 50));
        assert!(at(90, 10) < 1e-6);
        // Unknown processes are not run.
        assert!(!supported(&transformation("ras:Contour", &[])));
    }
}
