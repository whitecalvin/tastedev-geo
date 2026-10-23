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
// The WMS destination layout limits square tiles to the viewport's short edge.
// JAI restarts its float scan at each tile, even inside one warp grid cell.
fn tile_width(width: u32, height: u32) -> u32 {
    width.min(height).clamp(1, 512)
}

struct Mapping<'a> {
    tile_width: u32,
    output: &'a RasterQuery,
    schema: &'a CoverageSchema,
    factors: [u32; 2],
    size: [u32; 2],
    tolerance: f64,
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
            if matches!(
                self.schema.crs,
                tastegeo_crs::CrsId::Epsg(4326) | tastegeo_crs::CrsId::Crs84
            ) && bounds.max_x - bounds.min_x >= 359.999
                && (point.x < 0.0 || point.x >= f64::from(self.size[0]))
            {
                point.x = point.x.rem_euclid(f64::from(self.size[0]));
            }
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
#[cfg(test)]
pub(super) fn coordinates(
    output: &RasterQuery,
    schema: &CoverageSchema,
) -> Result<Vec<Coordinate>, WmsError> {
    coordinates_impl(output, schema, false, None, false, None)
}

#[cfg(test)]
pub(super) fn coordinates_for_window(
    output: &RasterQuery,
    schema: &CoverageSchema,
    window: &RasterQuery,
) -> Result<Vec<Coordinate>, WmsError> {
    coordinates_for_window_with_tile(output, schema, window, None)
}

pub(super) fn coordinates_for_window_with_tile(
    output: &RasterQuery,
    schema: &CoverageSchema,
    window: &RasterQuery,
    tile: Option<u32>,
) -> Result<Vec<Coordinate>, WmsError> {
    let factors = read_factors(output, schema);
    let oversampling = output.width > window.width.div_ceil(factors[0])
        || output.height > window.height.div_ceil(factors[1]);
    coordinates_impl(output, schema, oversampling, Some(window), false, tile)
}

#[cfg(test)]
pub(super) fn logical_coordinates_for_window(
    output: &RasterQuery,
    schema: &CoverageSchema,
    window: &RasterQuery,
) -> Result<Vec<Coordinate>, WmsError> {
    logical_coordinates_for_window_with_tile(output, schema, window, None)
}

pub(super) fn logical_coordinates_for_window_with_tile(
    output: &RasterQuery,
    schema: &CoverageSchema,
    window: &RasterQuery,
    tile: Option<u32>,
) -> Result<Vec<Coordinate>, WmsError> {
    let oversampling = output.width > window.width || output.height > window.height;
    coordinates_impl(output, schema, oversampling, Some(window), true, tile)
}

#[allow(clippy::cast_possible_truncation)]
fn coordinates_impl(
    output: &RasterQuery,
    schema: &CoverageSchema,
    exact: bool,
    window: Option<&RasterQuery>,
    logical: bool,
    tile: Option<u32>,
) -> Result<Vec<Coordinate>, WmsError> {
    let factors = read_factors(output, schema);
    let mut mapping = Mapping {
        tile_width: tile
            .unwrap_or_else(|| tile_width(output.width, output.height))
            .max(1),
        output,
        schema,
        factors,
        tolerance: TOLERANCE,
        size: [
            schema.width.div_ceil(factors[0]),
            schema.height.div_ceil(factors[1]),
        ],
    };
    if logical {
        let resolution = read_resolution(output, schema);
        let b = schema.envelope;
        let cell = [
            (b.max_x - b.min_x) / f64::from(mapping.size[0]),
            (b.max_y - b.min_y) / f64::from(mapping.size[1]),
        ];
        let scale = resolution
            .into_iter()
            .zip(cell)
            .map(|(r, c)| r / c)
            .fold(1.0, f64::min);
        mapping.tolerance *= scale;
    }
    let points = || {
        (0..output.height)
            .flat_map(|y| {
                (0..output.width)
                    .map(move |x| Coordinate::xy(f64::from(x) + 0.5, f64::from(y) + 0.5))
            })
            .collect::<Vec<_>>()
    };
    let mut result = if output.crs == schema.crs || exact {
        mapping.grid(&points())?
    } else {
        let domain = window
            .and_then(|window| warp_domain(&mapping, window))
            .unwrap_or([
                0,
                0,
                i32::try_from(mapping.size[0].max(output.width)).unwrap_or(i32::MAX),
                i32::try_from(mapping.size[1].max(output.height)).unwrap_or(i32::MAX),
            ]);
        // GeoTools falls back to the exact transform if a domain is too small,
        // crosses a projection singularity, or needs an excessively dense grid.
        match linearized(&mapping, domain) {
            Some(points) => points,
            None => mapping.grid(&points())?,
        }
    };
    if logical {
        let b = schema.envelope;
        for p in &mut result {
            p.x = f64::from((p.x as f32 - 0.5) + 0.5);
            p.y = f64::from((p.y as f32 - 0.5) + 0.5);
            p.x = b.min_x + (p.x.floor() + 0.5) / f64::from(mapping.size[0]) * (b.max_x - b.min_x);
            p.y = b.max_y - (p.y.floor() + 0.5) / f64::from(mapping.size[1]) * (b.max_y - b.min_y);
        }
    } else {
        mapping.source_centers(&mut result);
    }
    Ok(result)
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(super) fn read_factors(output: &RasterQuery, schema: &CoverageSchema) -> [u32; 2] {
    let cell = [
        (schema.envelope.max_x - schema.envelope.min_x) / f64::from(schema.width),
        (schema.envelope.max_y - schema.envelope.min_y) / f64::from(schema.height),
    ];
    let resolution = read_resolution(output, schema);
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

pub(super) fn read_resolution(output: &RasterQuery, schema: &CoverageSchema) -> [f64; 2] {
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
            tile_width: tile_width(output.width, output.height),
            output,
            schema,
            factors: [1, 1],
            tolerance: TOLERANCE,
            size: [schema.width, schema.height],
        };
        let Ok(points) = mapping.grid(&positions) else {
            return cell;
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
            return cell;
        }
        resolution = [distance, distance];
    }
    resolution
}

pub(super) fn padded_read_bounds(
    output: &RasterQuery,
    schema: &CoverageSchema,
    bounds: super::Envelope,
) -> super::Envelope {
    if output.crs == schema.crs {
        return bounds;
    }
    let resolution = read_resolution(output, schema);
    let span = [bounds.max_x - bounds.min_x, bounds.max_y - bounds.min_y];
    let step: [f64; 2] =
        std::array::from_fn(|axis| span[axis] / (span[axis] / resolution[axis]).round().max(1.0));
    // GeoTools interprets the cell-center transform as a corner transform in
    // its second gutter. Preserve its asymmetric 9.5/10.5-cell read extent.
    super::Envelope::new(
        bounds.min_x - step[0] * 9.5,
        bounds.min_y - step[1] * 10.5,
        bounds.max_x + step[0] * 10.5,
        bounds.max_y + step[1] * 9.5,
    )
}

#[cfg(test)]
pub(super) fn warp_domain_for_query(
    output: &RasterQuery,
    schema: &CoverageSchema,
    window: &RasterQuery,
) -> Option<[i32; 4]> {
    let factors = read_factors(output, schema);
    warp_domain(
        &Mapping {
            tile_width: tile_width(output.width, output.height),
            output,
            schema,
            factors,
            tolerance: TOLERANCE,
            size: [
                schema.width.div_ceil(factors[0]),
                schema.height.div_ceil(factors[1]),
            ],
        },
        window,
    )
}

#[allow(clippy::cast_possible_truncation)] // Finite integer bounds are checked below.
fn warp_domain(mapping: &Mapping<'_>, window: &RasterQuery) -> Option<[i32; 4]> {
    let schema = mapping.schema.envelope;
    let mut b = window.envelope;
    if mapping.output.crs == tastegeo_crs::CrsId::Epsg(3857)
        && matches!(
            mapping.schema.crs,
            tastegeo_crs::CrsId::Epsg(4326) | tastegeo_crs::CrsId::Crs84
        )
    {
        b.min_y = b.min_y.max(-85.0);
        b.max_y = b.max_y.min(85.0);
    }
    if b.min_y >= b.max_y {
        return None;
    }
    let source = [
        ((b.min_x - schema.min_x) / (schema.max_x - schema.min_x) * f64::from(mapping.size[0])),
        ((schema.max_y - b.max_y) / (schema.max_y - schema.min_y) * f64::from(mapping.size[1])),
        ((b.max_x - schema.min_x) / (schema.max_x - schema.min_x) * f64::from(mapping.size[0])),
        ((schema.max_y - b.min_y) / (schema.max_y - schema.min_y) * f64::from(mapping.size[1])),
    ]
    .map(|v| {
        if (v - v.round()).abs() <= v.abs().max(1.0) * f64::EPSILON * 32.0 {
            v.round()
        } else {
            v
        }
    });
    let source = [
        source[0].floor(),
        source[1].floor(),
        source[2].ceil(),
        source[3].ceil(),
    ];
    let corners = transform_coordinates(
        &[
            Coordinate::xy(b.min_x, b.min_y),
            Coordinate::xy(b.min_x, b.max_y),
            Coordinate::xy(b.max_x, b.min_y),
            Coordinate::xy(b.max_x, b.max_y),
        ],
        mapping.schema.crs,
        mapping.output.crs,
        TransformLimits { max_coordinates: 4 },
    )
    .ok()?;
    let out = mapping.output;
    let screen = |p: Coordinate| {
        Coordinate::xy(
            (p.x - out.envelope.min_x) / (out.envelope.max_x - out.envelope.min_x)
                * f64::from(out.width),
            (out.envelope.max_y - p.y) / (out.envelope.max_y - out.envelope.min_y)
                * f64::from(out.height),
        )
    };
    let screen = corners.into_iter().map(screen).collect::<Vec<_>>();
    let min_x = screen.iter().map(|p| p.x).fold(f64::INFINITY, f64::min);
    let max_x = screen.iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max);
    let min_y = screen.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
    let max_y = screen.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max);
    let bounds = [
        source[0].min((min_x - 0.5).ceil()),
        source[1].min((min_y - 0.5).ceil()),
        source[2].max((max_x - 0.5).ceil()),
        source[3].max((max_y - 0.5).ceil()),
    ];
    if bounds
        .iter()
        .any(|n| !n.is_finite() || n.abs() > 1_000_000.0)
    {
        return None;
    }
    Some(bounds.map(|n| n as i32))
}

fn linearized(mapping: &Mapping<'_>, domain: [i32; 4]) -> Option<Vec<Coordinate>> {
    let mut probes = 0;
    let depths = depths(mapping, domain.map(f64::from), [0, 0], &mut probes)?;
    let width = u32::try_from(domain[2].checked_sub(domain[0])?).ok()?;
    let height = u32::try_from(domain[3].checked_sub(domain[1])?).ok()?;
    if depths == [0, 0] {
        return affine_scan(mapping, domain);
    }
    let (sx, columns) = step(width, depths[0], domain[0])?;
    let (sy, rows) = step(height, depths[1], domain[1])?;
    let count = (u64::from(columns) + 1).checked_mul(u64::from(rows) + 1)?;
    if count > u64::try_from(MAX_PROBES).ok()? {
        return None;
    }
    let nodes: Vec<_> = (0..=rows)
        .flat_map(|y| {
            (0..=columns).map(move |x| {
                Coordinate::xy(
                    f64::from(domain[0]) + f64::from((x * sx).min(width)),
                    f64::from(domain[1]) + f64::from((y * sy).min(height)),
                )
            })
        })
        .collect();
    let nodes = mapping.grid(&nodes).ok()?;
    scan_rows(
        mapping.output.width,
        mapping.output.height,
        sx,
        sy,
        columns,
        rows,
        [domain[0], domain[1]],
        &nodes,
        mapping,
    )
}

#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
fn affine_scan(mapping: &Mapping<'_>, bounds: [i32; 4]) -> Option<Vec<Coordinate>> {
    let tile_width = mapping.tile_width;
    let [x0, y0, x1, y1] = bounds.map(f64::from);
    let anchors = mapping
        .grid(&[
            Coordinate::xy(x0, y0),
            Coordinate::xy(x1, y0),
            Coordinate::xy(x0, y1),
        ])
        .ok()?;
    let coefficients = |axis: fn(&Coordinate) -> f64| {
        let dx = (axis(&anchors[1]) - axis(&anchors[0])) / (x1 - x0);
        let dy = (axis(&anchors[2]) - axis(&anchors[0])) / (y1 - y0);
        [
            (axis(&anchors[0]) - dx * x0 - dy * y0) as f32,
            dx as f32,
            dy as f32,
        ]
    };
    let a = coefficients(|p| p.x);
    let b = coefficients(|p| p.y);
    let mut result = Vec::new();
    for y in 0..mapping.output.height {
        let cy = y as f32 + 0.5;
        let mut x = 0;
        while x < mapping.output.width {
            let cx = x as f32 + 0.5;
            // WarpAffine rounds each multiply/add to float, including the
            // initial scanline coordinate; casting a double sum only at the
            // end can select the neighbouring row at a half-cell boundary.
            let mut px = a[0] + a[1] * cx + a[2] * cy - 0.5;
            let mut py = b[0] + b[1] * cx + b[2] * cy - 0.5;
            let end = ((x / tile_width + 1) * tile_width).min(mapping.output.width);
            while x < end {
                result.push(Coordinate::xy(f64::from(px + 0.5), f64::from(py + 0.5)));
                px += a[1];
                py += b[1];
                x += 1;
            }
        }
    }
    Some(result)
}

// JAI advances each cell's scanline in single precision. Independent double
// interpolation selects a different original column near integer boundaries.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::too_many_arguments
)]
fn scan_rows(
    width: u32,
    height: u32,
    sx: u32,
    sy: u32,
    columns: u32,
    rows: u32,
    origin: [i32; 2],
    nodes: &[Coordinate],
    mapping: &Mapping<'_>,
) -> Option<Vec<Coordinate>> {
    let tile_width = mapping.tile_width;
    let positions = (0..height)
        .flat_map(|y| {
            (0..width).map(move |x| Coordinate::xy(f64::from(x) + 0.5, f64::from(y) + 0.5))
        })
        .collect::<Vec<_>>();
    let mut result = mapping.grid(&positions).ok()?;
    for y in 0..height {
        let gy = i64::from(y) - i64::from(origin[1]);
        if gy < 0 || gy >= i64::from(rows) * i64::from(sy) {
            continue;
        }
        let cell_y = gy as u32 / sy;
        let fy = (gy as f32 + 0.5 - (cell_y * sy) as f32) / sy as f32;
        let reciprocal = 1.0 / sx as f32;
        let increment = [(1.0 - fy) * reciprocal, fy * reciprocal];
        let mut x = origin[0].max(0) as u32;
        let end_x = (i64::from(origin[0]) + i64::from(columns) * i64::from(sx))
            .clamp(0, i64::from(width)) as u32;
        while x < end_x {
            let gx = (i64::from(x) - i64::from(origin[0])) as u32;
            let cell_x = gx / sx;
            let fx = (gx as f32 + 0.5 - (cell_x * sx) as f32) / sx as f32;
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
            let end = (i64::from(origin[0]) + i64::from((cell_x + 1) * sx))
                .clamp(0, i64::from(end_x)) as u32;
            let end = end.min((x / tile_width + 1) * tile_width);
            while x < end {
                result[(y * width + x) as usize] =
                    Coordinate::xy(f64::from((px - 0.5) + 0.5), f64::from((py - 0.5) + 0.5));
                px += dx;
                py += dy;
                x += 1;
            }
        }
    }
    Some(result)
}

fn step(size: u32, depth: u32, origin: i32) -> Option<(u32, u32)> {
    let mut step = size.checked_shr(depth)?;
    if step == 0 {
        return None;
    }
    let mut cells = size / step;
    if cells * step < size {
        if i64::from(origin) + i64::from((cells + 1) * step) < i64::from(cells * (step + 1)) {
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
        dx * dx + dy * dy < mapping.tolerance * mapping.tolerance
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
            tile_width: tile_width(query.width, query.height),
            output: &query,
            schema: &schema,
            factors: [1, 2],
            tolerance: TOLERANCE,
            size: [983, 299],
        };
        let mut probes = 0;
        let depth = depths(&mapping, [0.0, 0.0, 983.0, 299.0], [0, 0], &mut probes).unwrap();
        assert_eq!(step(299, depth[1], 0), Some((19, 16)));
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

    #[test]
    fn magnified_geographic_window_uses_exact_mercator_nearest_cells() {
        let (mut query, mut schema) = fixture();
        schema.width = 720;
        schema.height = 360;
        schema.envelope = Envelope::new(-180.0, -90.0, 180.0, 90.0);
        query.width = 824;
        query.height = 638;
        query.envelope = Envelope::new(
            13_631_253.109_544_119,
            4_128_231.407_632_460_4,
            14_638_998.890_455_881,
            4_908_500.592_367_539,
        );
        let window = RasterQuery {
            width: 20,
            height: 14,
            ..query.clone()
        };
        let points = coordinates_for_window(&query, &schema, &window).unwrap();
        for (x, y, column, row) in [
            (0, 0, 604, 99),
            (823, 637, 622, 110),
            (412, 319, 613, 104),
            (400, 77, 613, 100),
        ] {
            let point = points[y * 824 + x];
            assert!(((point.x + 180.0) * 2.0 - (f64::from(column) + 0.5)).abs() < 1e-8);
            assert!(((90.0 - point.y) * 2.0 - (f64::from(row) + 0.5)).abs() < 1e-8);
        }
    }
}
