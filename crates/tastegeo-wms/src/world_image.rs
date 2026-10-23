//! `GeoTools` `WorldImage` nearest-neighbour read and warp policy.
//! The read is decimated independently by axis; a bounded linearized warp is
//! rebuilt over the union of the source ROI and destination image rectangles.
use tastegeo_crs::{
    TransformLimits, transform_coordinates_for_raster_sampling as transform_coordinates,
};
use tastegeo_datastore_api::{CoverageSchema, RasterQuery};
use tastegeo_geometry::Coordinate;

use super::WmsError;

const TOLERANCE: f64 = 0.333;
const MAX_PROBES: usize = 65_536;
// GeoTools' default image layout uses 512-pixel tiles. JAI starts a new
// single-precision scan at every destination tile, even inside one warp cell.
const TILE_WIDTH: u32 = 512;

struct Mapping<'a> {
    output: &'a RasterQuery,
    schema: &'a CoverageSchema,
    factors: [u32; 2],
    size: [u32; 2],
}

impl Mapping<'_> {
    fn grid(&self, points: &[Coordinate]) -> Result<Vec<Coordinate>, WmsError> {
        let bounds = self.output.envelope;
        let world: Vec<_> = points
            .iter()
            .map(|point| {
                Coordinate::xy(
                    bounds.min_x
                        + point.x / f64::from(self.output.width) * (bounds.max_x - bounds.min_x),
                    bounds.max_y
                        - point.y / f64::from(self.output.height) * (bounds.max_y - bounds.min_y),
                )
            })
            .collect();
        // WarpBuilder probes the union of source and destination rectangles,
        // which can extend past the displayed Web Mercator world. These are
        // finite inverse-projection probes, not user geometry coordinates.
        let source = if self.output.crs == tastegeo_crs::CrsId::Epsg(3857)
            && matches!(
                self.schema.crs,
                tastegeo_crs::CrsId::Epsg(4326) | tastegeo_crs::CrsId::Crs84
            ) {
            world
                .iter()
                .map(|point| {
                    Coordinate::xy(
                        (point.x / 6_378_137.0).to_degrees(),
                        (2.0 * (point.y / 6_378_137.0).exp().atan() - std::f64::consts::FRAC_PI_2)
                            .to_degrees(),
                    )
                })
                .collect()
        } else {
            transform_coordinates(
                &world,
                self.output.crs,
                self.schema.crs,
                TransformLimits {
                    max_coordinates: points.len(),
                },
            )
            .map_err(|_| WmsError::InvalidLayerInput)?
        };
        let bounds = self.schema.envelope;
        Ok(source
            .iter()
            .map(|point| {
                Coordinate::xy(
                    (point.x - bounds.min_x) / (bounds.max_x - bounds.min_x)
                        * f64::from(self.size[0]),
                    (bounds.max_y - point.y) / (bounds.max_y - bounds.min_y)
                        * f64::from(self.size[1]),
                )
            })
            .collect())
    }

    fn source_centers(&self, points: &mut [Coordinate]) {
        let bounds = self.schema.envelope;
        for point in points {
            point.x = bounds.min_x
                + (point.x.floor() * f64::from(self.factors[0]) + 0.5)
                    / f64::from(self.schema.width)
                    * (bounds.max_x - bounds.min_x);
            point.y = bounds.max_y
                - (point.y.floor() * f64::from(self.factors[1]) + 0.5)
                    / f64::from(self.schema.height)
                    * (bounds.max_y - bounds.min_y);
        }
    }
}

/// Coordinates of the decimated original cells selected by a `WorldImage` WMS read.
pub(super) fn coordinates(
    output: &RasterQuery,
    schema: &CoverageSchema,
) -> Result<Vec<Coordinate>, WmsError> {
    let factors = read_factors(output, schema);
    let mapping = Mapping {
        output,
        schema,
        factors,
        size: [
            schema.width.div_ceil(factors[0]),
            schema.height.div_ceil(factors[1]),
        ],
    };
    let points = || {
        (0..output.height)
            .flat_map(|y| {
                (0..output.width)
                    .map(move |x| Coordinate::xy(f64::from(x) + 0.5, f64::from(y) + 0.5))
            })
            .collect::<Vec<_>>()
    };
    let mut result = if output.crs == schema.crs {
        mapping.grid(&points())?
    } else {
        let domain = [
            mapping.size[0].max(output.width),
            mapping.size[1].max(output.height),
        ];
        // GeoTools falls back to the exact transform if a domain is too small,
        // crosses a projection singularity, or needs an excessively dense grid.
        match linearized(&mapping, domain) {
            Some(points) => points,
            None => mapping.grid(&points())?,
        }
    };
    mapping.source_centers(&mut result);
    Ok(result)
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(super) fn read_factors(output: &RasterQuery, schema: &CoverageSchema) -> [u32; 2] {
    let cell = [
        (schema.envelope.max_x - schema.envelope.min_x) / f64::from(schema.width),
        (schema.envelope.max_y - schema.envelope.min_y) / f64::from(schema.height),
    ];
    let mut resolution = [
        (output.envelope.max_x - output.envelope.min_x) / f64::from(output.width),
        (output.envelope.max_y - output.envelope.min_y) / f64::from(output.height),
    ];
    if output.crs != schema.crs {
        // The renderer pads a reprojected read by ten output pixels. Accurate
        // resolution is the shortest horizontal/vertical pixel at nine positions.
        let mut positions = Vec::new();
        for x in [
            -9.5,
            f64::from(output.width) / 2.0,
            f64::from(output.width) + 9.5,
        ] {
            for y in [
                -9.5,
                f64::from(output.height) / 2.0,
                f64::from(output.height) + 9.5,
            ] {
                positions.extend([
                    Coordinate::xy(x - 0.5, y),
                    Coordinate::xy(x + 0.5, y),
                    Coordinate::xy(x, y - 0.5),
                    Coordinate::xy(x, y + 0.5),
                ]);
            }
        }
        let mapping = Mapping {
            output,
            schema,
            factors: [1, 1],
            size: [schema.width, schema.height],
        };
        let Ok(points) = mapping.grid(&positions) else {
            return [1, 1];
        };
        let distance = points
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| {
                ((pair[1].x - pair[0].x) * cell[0]).hypot((pair[1].y - pair[0].y) * cell[1])
            })
            .fold(f64::INFINITY, f64::min);
        if !distance.is_finite() || distance <= 0.0 {
            return [1, 1];
        }
        resolution = [distance, distance];
    }
    std::array::from_fn(|axis| {
        (resolution[axis] / cell[axis]).round().clamp(
            1.0,
            f64::from(if axis == 0 {
                schema.width
            } else {
                schema.height
            }),
        ) as u32
    })
}

fn linearized(mapping: &Mapping<'_>, domain: [u32; 2]) -> Option<Vec<Coordinate>> {
    let mut probes = 0;
    let depths = depths(
        mapping,
        [0.0, 0.0, f64::from(domain[0]), f64::from(domain[1])],
        [0, 0],
        &mut probes,
    )?;
    let (sx, columns) = step(domain[0], depths[0])?;
    let (sy, rows) = step(domain[1], depths[1])?;
    let count = (u64::from(columns) + 1).checked_mul(u64::from(rows) + 1)?;
    if count > u64::try_from(MAX_PROBES).ok()? {
        return None;
    }
    let nodes: Vec<_> = (0..=rows)
        .flat_map(|y| {
            (0..=columns).map(move |x| {
                Coordinate::xy(
                    f64::from((x * sx).min(domain[0])),
                    f64::from((y * sy).min(domain[1])),
                )
            })
        })
        .collect();
    let nodes = mapping.grid(&nodes).ok()?;
    Some(scan_rows(
        mapping.output.width,
        mapping.output.height,
        sx,
        sy,
        columns,
        &nodes,
    ))
}

// JAI advances each cell's scanline in single precision. Independent double
// interpolation selects a different original column near integer boundaries.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
fn scan_rows(
    width: u32,
    height: u32,
    sx: u32,
    sy: u32,
    columns: u32,
    nodes: &[Coordinate],
) -> Vec<Coordinate> {
    let mut result = Vec::new();
    for y in 0..height {
        let cell_y = y / sy;
        let fy = (y as f32 + 0.5 - (cell_y * sy) as f32) / sy as f32;
        let reciprocal = 1.0 / sx as f32;
        let increment = [(1.0 - fy) * reciprocal, fy * reciprocal];
        let mut x = 0;
        while x < width {
            let cell_x = x / sx;
            let fx = (x as f32 + 0.5 - (cell_x * sx) as f32) / sx as f32;
            let index = (cell_y * (columns + 1) + cell_x) as usize;
            let corners = [
                nodes[index],
                nodes[index + 1],
                nodes[index + (columns + 1) as usize],
                nodes[index + (columns + 2) as usize],
            ];
            let axis = |values: [f64; 4]| {
                let [top_left, top_right, bottom_left, bottom_right] =
                    values.map(|value| value as f32);
                let top = top_left + (top_right - top_left) * fx;
                let bottom = bottom_left + (bottom_right - bottom_left) * fx;
                (
                    top + (bottom - top) * fy,
                    (top_right - top_left) * increment[0]
                        + (bottom_right - bottom_left) * increment[1],
                )
            };
            let (mut px, dx) = axis(corners.map(|point| point.x));
            let (mut py, dy) = axis(corners.map(|point| point.y));
            let end = ((cell_x + 1) * sx)
                .min((x / TILE_WIDTH + 1) * TILE_WIDTH)
                .min(width);
            while x < end {
                result.push(Coordinate::xy(
                    f64::from((px - 0.5) + 0.5),
                    f64::from((py - 0.5) + 0.5),
                ));
                px += dx;
                py += dy;
                x += 1;
            }
        }
    }
    result
}

fn step(size: u32, depth: u32) -> Option<(u32, u32)> {
    let mut step = size.checked_shr(depth)?;
    if step == 0 {
        return None;
    }
    let mut cells = size / step;
    if cells * step < size {
        if (cells + 1) * step < cells * (step + 1) {
            cells += 1;
        } else {
            step += 1;
        }
    }
    Some((step, cells))
}

fn depths(
    mapping: &Mapping<'_>,
    bounds: [f64; 4],
    depth: [u32; 2],
    probes: &mut usize,
) -> Option<[u32; 2]> {
    let [x0, y0, x1, y1] = bounds;
    if x1 - x0 < 4.0 || y1 - y0 < 4.0 || depth.iter().sum::<u32>() > 20 || *probes > MAX_PROBES {
        return None;
    }
    let (mx, my) = (f64::midpoint(x0, x1), f64::midpoint(y0, y1));
    let vertical =
        within(mapping, [x0, y0, x0, y1], probes)? && within(mapping, [x1, y0, x1, y1], probes)?;
    let horizontal =
        within(mapping, [x0, y0, x1, y0], probes)? && within(mapping, [x0, y1, x1, y1], probes)?;
    if vertical
        && horizontal
        && within(mapping, [x0, y0, x1, y1], probes)?
        && within(mapping, [x0, y1, x1, y0], probes)?
    {
        return Some(depth);
    }
    let split_x = !horizontal || vertical;
    let split_y = !vertical || horizontal;
    let next = [depth[0] + u32::from(split_x), depth[1] + u32::from(split_y)];
    let xs = if split_x {
        vec![(x0, mx), (mx, x1)]
    } else {
        vec![(x0, x1)]
    };
    let ys = if split_y {
        vec![(y0, my), (my, y1)]
    } else {
        vec![(y0, y1)]
    };
    let mut result = next;
    for (xa, xb) in xs {
        for &(ya, yb) in &ys {
            let found = depths(mapping, [xa, ya, xb, yb], next, probes)?;
            result = [result[0].max(found[0]), result[1].max(found[1])];
        }
    }
    Some(result)
}

fn within(mapping: &Mapping<'_>, [x0, y0, x1, y1]: [f64; 4], probes: &mut usize) -> Option<bool> {
    *probes += 5;
    let points: Vec<_> = [0.0, 0.25, 0.5, 0.75, 1.0]
        .map(|t| Coordinate::xy(x0 + t * (x1 - x0), y0 + t * (y1 - y0)))
        .into();
    let transformed = mapping.grid(&points).ok()?;
    Some((1..4).all(|i| {
        let fraction = [0.0, 0.25, 0.5, 0.75][i];
        let dx = if (x1 - x0).abs() > 1e-6 {
            transformed[i].x - transformed[0].x - fraction * (transformed[4].x - transformed[0].x)
        } else {
            0.0
        };
        let dy = if (y1 - y0).abs() > 1e-6 {
            transformed[i].y - transformed[0].y - fraction * (transformed[4].y - transformed[0].y)
        } else {
            0.0
        };
        dx * dx + dy * dy < TOLERANCE * TOLERANCE
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tastegeo_crs::CrsId;
    use tastegeo_datastore_api::ResamplingMethod;
    use tastegeo_geometry::Envelope;

    fn fixture() -> (RasterQuery, CoverageSchema) {
        let schema = CoverageSchema {
            name: "image".into(),
            crs: CrsId::Epsg(4326),
            envelope: Envelope::new(-130.85168, 20.7052, -62.0054, 54.1141),
            width: 983,
            height: 598,
            bands: Vec::new(),
        };
        let query = RasterQuery {
            coverage_name: "image".into(),
            crs: CrsId::Epsg(3857),
            envelope: Envelope::new(
                -14_566_342.387_044_378,
                2_356_761.351_015_428_5,
                -6_902_409.554_433_245,
                7_191_795.151_634_122,
            ),
            width: 320,
            height: 240,
            bands: Vec::new(),
            resampling: ResamplingMethod::Nearest,
        };
        (query, schema)
    }

    #[test]
    fn world_image_read_decimation_and_roi_union_warp_select_reference_cells() {
        let (query, schema) = fixture();
        assert_eq!(read_factors(&query, &schema), [1, 2]);
        let mapping = Mapping {
            output: &query,
            schema: &schema,
            factors: [1, 2],
            size: [983, 299],
        };
        let mut probes = 0;
        let depth = depths(&mapping, [0.0, 0.0, 983.0, 299.0], [0, 0], &mut probes).unwrap();
        assert_eq!(step(299, depth[1]), Some((19, 16)));
        let points = coordinates(&query, &schema).unwrap();
        let cell_y = (schema.envelope.max_y - schema.envelope.min_y) / f64::from(schema.height);
        for (row, expected) in [
            (0, 0),
            (45, 90),
            (60, 124),
            (75, 156),
            (120, 264),
            (225, 554),
        ] {
            let actual = (schema.envelope.max_y - points[row * 320 + 100].y) / cell_y;
            assert!((actual - (f64::from(expected) + 0.5)).abs() < 1e-8);
        }
    }

    #[test]
    fn geographic_ascii_projection_matches_reference_roi_grid() {
        let (mut query, mut schema) = fixture();
        schema.width = 720;
        schema.height = 360;
        schema.envelope = Envelope::new(-180.0, -90.0, 180.0, 90.0);
        query.envelope = Envelope::new(
            -20_037_508.342_789_244,
            -19_971_868.880_408_563,
            20_037_508.342_789_244,
            19_971_868.880_408_53,
        );
        assert_eq!(read_factors(&query, &schema), [1, 1]);
        let points = coordinates(&query, &schema).unwrap();
        for (x, y, column, row) in [
            (30, 15, 68, 14),
            (90, 60, 203, 47),
            (160, 120, 361, 181),
            (240, 185, 541, 318),
            (300, 225, 676, 345),
            (160, 22, 361, 18),
            (160, 130, 361, 210),
        ] {
            let point = points[y * 320 + x];
            assert!(((point.x + 180.0) * 2.0 - (f64::from(column) + 0.5)).abs() < 1e-8);
            assert!(((90.0 - point.y) * 2.0 - (f64::from(row) + 0.5)).abs() < 1e-8);
        }
    }

    #[test]
    fn geographic_reads_and_higher_resolution_do_not_reuse_old_decimation() {
        let (mut query, schema) = fixture();
        query.width = 640;
        query.height = 480;
        assert_eq!(read_factors(&query, &schema), [1, 1]);
        let points = coordinates(&query, &schema).unwrap();
        let source_x = (points[396].x - schema.envelope.min_x)
            / (schema.envelope.max_x - schema.envelope.min_x)
            * f64::from(schema.width);
        // Actual JAI WarpGrid scanline: the 397th column rounds to original column 609.
        assert!((source_x - 609.5).abs() < 1e-8);
        let source_x = (points[549].x - schema.envelope.min_x)
            / (schema.envelope.max_x - schema.envelope.min_x)
            * f64::from(schema.width);
        // A new JAI destination tile starts at x=512; carrying the previous
        // tile's rounding error across that boundary incorrectly selects 844.
        assert!((source_x - 843.5).abs() < 1e-8);

        query.crs = schema.crs;
        query.envelope = schema.envelope;
        query.width = 320;
        query.height = 240;
        assert_eq!(read_factors(&query, &schema), [3, 2]);
        let points = coordinates(&query, &schema).unwrap();
        assert!(
            points
                .iter()
                .all(|point| point.x.is_finite() && point.y.is_finite())
        );
    }
}
