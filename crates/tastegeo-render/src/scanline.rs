//! Marlin-compatible straight-edge coverage without a 2048-point pixel loop.
use super::{
    DashPattern, Envelope, Geometry, RasterLimits, RenderError, StrokeJoinShape, StrokeLineCap,
    StrokeLineJoin, Viewport, blend_coverage, column_hits, project_float, visit_geometry_paths,
};

type Point = (f64, f64);
/// Subrow, left and right.
type Spans = Vec<(i32, f64, f64)>;

fn charge(operations: &mut u64, limits: RasterLimits) -> Result<(), RenderError> {
    *operations = operations.saturating_add(1);
    if *operations > limits.max_pixel_operations {
        Err(RenderError::WorkLimit)
    } else {
        Ok(())
    }
}

#[allow(clippy::cast_possible_truncation)]
fn polygon(
    points: &[Point],
    rows: u32,
    spans: &mut Spans,
    limits: RasterLimits,
    operations: &mut u64,
) -> Result<(), RenderError> {
    let min = points.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let max = points.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    let mut crossings = Vec::with_capacity(4);
    for row in ((min * 8.0 - 0.5).ceil() as i32).max(0)
        ..((max * 8.0 - 0.5).ceil() as i32).min(i32::try_from(rows * 8).unwrap_or(i32::MAX))
    {
        let y = (f64::from(row) + 0.5) / 8.0;
        crossings.clear();
        for i in 0..points.len() {
            charge(operations, limits)?;
            let (a, b) = (points[i], points[(i + 1) % points.len()]);
            if (a.1 > y) != (b.1 > y) {
                crossings.push(a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1));
            }
        }
        crossings.sort_by(f64::total_cmp);
        for pair in crossings.as_chunks::<2>().0 {
            spans.push((row, pair[0], pair[1]));
        }
    }
    Ok(())
}

// Split in device coordinates, keeping each painted run across vertices so
// joins apply inside a dash and caps apply only at its endpoints.
fn dashed_paths(
    points: &[Point],
    closed: bool,
    pattern: Option<&DashPattern<'_>>,
    limits: RasterLimits,
    operations: &mut u64,
) -> Result<Vec<Vec<Point>>, RenderError> {
    let Some(pattern) = pattern else {
        return Ok(vec![points.to_vec()]);
    };
    let mut paths = Vec::new();
    let mut path = Vec::new();
    let mut index = 0usize;
    let mut remaining = pattern.lengths[0];
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length = dx.hypot(dy);
        let mut distance = 0.0;
        while distance < length {
            charge(operations, limits)?;
            while remaining <= 0.0 {
                charge(operations, limits)?;
                index += 1;
                remaining = pattern.lengths[index % pattern.lengths.len()];
            }
            let count = remaining.min(length - distance);
            let position = |d: f64| (a.0 + dx * (d / length), a.1 + dy * (d / length));
            if index.is_multiple_of(2) {
                if path.is_empty() {
                    path.push(position(distance));
                }
                path.push(position(distance + count));
            }
            distance += count;
            remaining -= count;
            if remaining <= 0.0 {
                if path.len() > 1 {
                    paths.push(std::mem::take(&mut path));
                }
                index += 1;
                remaining = pattern.lengths[index % pattern.lengths.len()];
            }
        }
    }
    if path.len() > 1 {
        paths.push(path);
    }
    if closed
        && points.first() == points.last()
        && paths.len() > 1
        && paths.first().and_then(|p| p.first()) == points.first()
        && paths.last().and_then(|p| p.last()) == points.last()
    {
        let mut last = paths.pop().unwrap_or_default();
        last.extend_from_slice(&paths[0][1..]);
        paths[0] = last;
    }
    Ok(paths)
}

#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    clippy::cast_possible_truncation
)]
pub(super) fn stroke(
    buffer: &mut [u8],
    viewport: Viewport,
    world: Envelope,
    geometry: &Geometry,
    ink: ([u8; 3], u8),
    radius: f64,
    cap: StrokeLineCap,
    join: StrokeLineJoin,
    dash: Option<&DashPattern<'_>>,
    limits: RasterLimits,
    operations: &mut u64,
) -> Result<(), RenderError> {
    let mut spans = Spans::new();
    let mut result = Ok(());
    visit_geometry_paths(geometry, &mut |line, path_closed| {
        if result.is_err() || line.len() < 2 {
            return;
        }
        let mut points: Vec<_> = line
            .iter()
            .map(|p| project_float(p, viewport, world))
            .collect();
        points.dedup();
        result = (|| {
            for mut points in dashed_paths(&points, path_closed, dash, limits, operations)? {
                // Splitting at a segment endpoint can emit the same device
                // vertex twice after floating-point rounding. The stroker must
                // retain the preceding nonzero tangent across that vertex.
                points.dedup();
                let closed = path_closed && points.len() > 2 && points.first() == points.last();
                for (i, pair) in points.windows(2).enumerate() {
                    let (a, b) = (pair[0], pair[1]);
                    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                    let length = dx.hypot(dy);
                    if length <= f64::EPSILON {
                        continue;
                    }
                    let (u, v) = (dx / length * radius, dy / length * radius);
                    let first = if cap == StrokeLineCap::Square && !closed && i == 0 {
                        (-u, -v)
                    } else {
                        (0.0, 0.0)
                    };
                    let last = if cap == StrokeLineCap::Square && !closed && i + 2 == points.len() {
                        (u, v)
                    } else {
                        (0.0, 0.0)
                    };
                    polygon(
                        &[
                            (a.0 + first.0 - v, a.1 + first.1 + u),
                            (b.0 + last.0 - v, b.1 + last.1 + u),
                            (b.0 + last.0 + v, b.1 + last.1 - u),
                            (a.0 + first.0 + v, a.1 + first.1 - u),
                        ],
                        viewport.height,
                        &mut spans,
                        limits,
                        operations,
                    )?;
                    let prior = if i > 0 {
                        Some(points[i - 1])
                    } else if closed {
                        Some(points[points.len() - 2])
                    } else {
                        None
                    };
                    if let Some(prior) = prior
                        && let Some(shape) = StrokeJoinShape::new(prior, a, b, radius, join)
                    {
                        if shape.round {
                            let sector = super::curves::round_sector(
                                shape.vertex,
                                shape.points[1],
                                shape.points[3],
                                limits,
                                operations,
                            )?;
                            polygon(&sector, viewport.height, &mut spans, limits, operations)?;
                        } else {
                            polygon(
                                &shape.points,
                                viewport.height,
                                &mut spans,
                                limits,
                                operations,
                            )?;
                        }
                    }
                }
            }
            Ok(())
        })();
    });
    result?;
    let columns = i32::try_from(viewport.width).unwrap_or(i32::MAX);
    let (first_column, mut hits) = column_hits(
        spans.iter().flat_map(|span| [span.1, span.2]),
        viewport.width,
    );
    spans.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut previous_row = None;
    for intervals in spans.chunk_by(|a, b| a.0 == b.0) {
        let row = intervals[0].0 / 8;
        if let Some(previous) = previous_row
            && previous != row
        {
            paint_row(buffer, viewport.width, previous, first_column, &hits, ink);
            hits.fill(0);
        }
        previous_row = Some(row);
        let mut merged: Option<(f64, f64)> = None;
        let mut accumulate = |left: f64, right: f64| -> Result<(), RenderError> {
            let start = (left.floor() as i32).max(0);
            let end = (right.ceil() as i32).min(columns);
            for x in start..end {
                charge(operations, limits)?;
                let first = (((left - f64::from(x)) * 256.0 - 0.5).ceil() as i32).clamp(0, 256);
                let last = (((right - f64::from(x)) * 256.0 - 0.5).ceil() as i32).clamp(0, 256);
                hits[usize::try_from(x - first_column).unwrap_or(0)] +=
                    u32::try_from(last - first).unwrap_or(0);
            }
            Ok(())
        };
        for &(_, left, right) in intervals {
            if let Some((start, end)) = merged {
                if left <= end {
                    merged = Some((start, end.max(right)));
                } else {
                    accumulate(start, end)?;
                    merged = Some((left, right));
                }
            } else {
                merged = Some((left, right));
            }
        }
        if let Some((left, right)) = merged {
            accumulate(left, right)?;
        }
    }
    if let Some(row) = previous_row {
        paint_row(buffer, viewport.width, row, first_column, &hits, ink);
    }
    Ok(())
}

fn paint_row(
    buffer: &mut [u8],
    width: u32,
    row: i32,
    first: i32,
    hits: &[u32],
    ink: ([u8; 3], u8),
) {
    for (x, &count) in (first..).zip(hits).filter(|(_, count)| **count > 0) {
        let coverage = (255 * count + 512) / 2048;
        blend_coverage(
            buffer,
            width,
            x,
            row,
            ink,
            u8::try_from(coverage).unwrap_or(255),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tastegeo_geometry::Coordinate;

    #[test]
    fn subpixel_coastline_join_uses_the_reference_protrusion_threshold() {
        let points = [
            (207.160_155_995_762_55, 85.679_107_398_467_41),
            (207.208_506_690_147_66, 85.889_070_498_580_11),
            (207.127_603_912_469_17, 85.665_857_712_881_8),
            (207.160_155_995_762_55, 85.679_107_398_467_41),
        ]
        .map(|(x, y)| Coordinate::xy(x - 175.0, 64.0 - (y - 54.0)))
        .to_vec();
        for closed in [false, true] {
            let geometry = if closed {
                Geometry::Polygon(vec![points.clone()])
            } else {
                Geometry::LineString(points.clone())
            };
            let mut buffer = vec![0; 64 * 64 * 4];
            stroke(
                &mut buffer,
                Viewport {
                    width: 64,
                    height: 64,
                    scale_denominator: 1.0,
                },
                Envelope::new(0.0, 0.0, 64.0, 64.0),
                &geometry,
                ([0; 3], 255),
                0.5,
                StrokeLineCap::Butt,
                StrokeLineJoin::Miter,
                None,
                RasterLimits {
                    antialias: true,
                    ..RasterLimits::default()
                },
                &mut 0,
            )
            .unwrap();
            let expected: &[u8] = if closed {
                include_bytes!(
                    "../../../resources/guides/render-parity-20261023/fixtures/small-join-alpha.bin"
                )
            } else {
                include_bytes!(
                    "../../../resources/guides/render-parity-20261023/fixtures/small-open-join-alpha.bin"
                )
            };
            let differences: Vec<_> = buffer
                .as_chunks::<4>()
                .0
                .iter()
                .zip(expected)
                .enumerate()
                .filter(|(_, (p, a))| p[3] != **a)
                .map(|(i, (p, a))| (i % 64, i / 64, p[3], *a))
                .collect();
            assert!(differences.is_empty(), "{differences:?}");
        }
    }

    #[test]
    fn translucent_fill_premultiplies_opacity_before_edge_coverage() {
        let viewport = Viewport {
            width: 64,
            height: 64,
            scale_denominator: 1.0,
        };
        let points = [
            (3.12, 5.71),
            (53.67, 11.43),
            (47.89, 55.34),
            (8.21, 45.17),
            (3.12, 5.71),
        ]
        .map(|(x, y)| Coordinate::xy(x, 64.0 - y))
        .to_vec();
        let mut buffer = vec![0; 64 * 64 * 4];
        super::super::fill_polygons(
            &mut buffer,
            viewport,
            Envelope::new(0.0, 0.0, 64.0, 64.0),
            &Geometry::Polygon(vec![points]),
            ([204; 3], 191),
            RasterLimits {
                antialias: true,
                ..RasterLimits::default()
            },
            &mut 0,
        )
        .unwrap();
        let expected = include_bytes!(
            "../../../resources/guides/render-parity-20261023/fixtures/opacity-java.rgba"
        );
        assert_eq!(
            buffer
                .as_chunks::<4>()
                .0
                .iter()
                .zip(expected.as_chunks::<4>().0)
                .filter(|(a, b)| a != b)
                .count(),
            0
        );
    }

    #[test]
    fn multipolygon_parts_are_composited_separately_like_the_style_painter() {
        let rectangle = |left, right, top, bottom| {
            vec![
                Coordinate::xy(left, 64.0 - top),
                Coordinate::xy(right, 64.0 - top),
                Coordinate::xy(right, 64.0 - bottom),
                Coordinate::xy(left, 64.0 - bottom),
                Coordinate::xy(left, 64.0 - top),
            ]
        };
        let geometry = Geometry::MultiPolygon(vec![
            vec![rectangle(3.12, 22.40, 4.71, 48.35)],
            vec![rectangle(22.60, 53.67, 3.43, 55.34)],
        ]);
        let mut buffer = vec![0; 64 * 64 * 4];
        super::super::fill_polygons(
            &mut buffer,
            Viewport {
                width: 64,
                height: 64,
                scale_denominator: 1.0,
            },
            Envelope::new(0.0, 0.0, 64.0, 64.0),
            &geometry,
            ([204; 3], 191),
            RasterLimits {
                antialias: true,
                ..RasterLimits::default()
            },
            &mut 0,
        )
        .unwrap();
        let expected = include_bytes!(
            "../../../resources/guides/render-parity-20261023/fixtures/separate-polygons-java.rgba"
        );
        assert_eq!(
            buffer
                .as_chunks::<4>()
                .0
                .iter()
                .zip(expected.as_chunks::<4>().0)
                .filter(|(a, b)| a != b)
                .count(),
            0
        );
    }

    #[test]
    fn sharp_miters_use_the_geotools_limit_instead_of_java_default() {
        let geometry = Geometry::LineString(
            [(6.12, 20.71), (50.67, 11.43), (8.21, 24.17)]
                .map(|(x, y)| Coordinate::xy(x, 64.0 - y))
                .to_vec(),
        );
        let viewport = Viewport {
            width: 64,
            height: 64,
            scale_denominator: 1.0,
        };
        for dashed in [false, true] {
            let lengths = [4.0, 2.0, 1.0, 2.0];
            let pattern = dashed.then(|| DashPattern::new(&lengths).unwrap());
            let mut rgba = vec![0; 64 * 64 * 4];
            stroke(
                &mut rgba,
                viewport,
                Envelope::new(0.0, 0.0, 64.0, 64.0),
                &geometry,
                ([0; 3], 255),
                0.75,
                StrokeLineCap::Square,
                StrokeLineJoin::Miter,
                pattern.as_ref(),
                RasterLimits {
                    antialias: true,
                    ..RasterLimits::default()
                },
                &mut 0,
            )
            .unwrap();
            let expected: &[u8] = if dashed {
                include_bytes!(
                    "../../../resources/guides/render-parity-continuation-20261022/fixtures/dash-java-alpha.bin"
                )
            } else {
                include_bytes!(
                    "../../../resources/guides/render-parity-continuation-20261022/fixtures/sharp-java-alpha.bin"
                )
            };
            let different = rgba
                .as_chunks::<4>()
                .0
                .iter()
                .zip(expected)
                .filter(|(pixel, alpha)| pixel[3] != **alpha)
                .count();
            let details: Vec<_> = rgba
                .as_chunks::<4>()
                .0
                .iter()
                .zip(expected)
                .enumerate()
                .filter(|(_, (pixel, alpha))| pixel[3] != **alpha)
                .map(|(i, (pixel, alpha))| (i % 64, i / 64, pixel[3], *alpha))
                .collect();
            assert_eq!(different, 0, "{details:?}");
        }
    }

    #[test]
    fn straight_fill_and_closed_miter_match_java_marlin_alpha() {
        let points = [
            (3.12, 5.71),
            (53.67, 11.43),
            (47.89, 55.34),
            (8.21, 45.17),
            (3.12, 5.71),
        ]
        .map(|(x, y)| Coordinate::xy(x, 64.0 - y))
        .to_vec();
        let viewport = Viewport {
            width: 64,
            height: 64,
            scale_denominator: 1.0,
        };
        let world = Envelope::new(0.0, 0.0, 64.0, 64.0);
        let limits = RasterLimits {
            antialias: true,
            ..RasterLimits::default()
        };
        for stroke in [false, true] {
            let mut rgba = vec![0; 64 * 64 * 4];
            let mut operations = 0;
            let expected: &[u8] = if stroke {
                super::stroke(
                    &mut rgba,
                    viewport,
                    world,
                    &Geometry::Polygon(vec![points.clone()]),
                    ([0; 3], 255),
                    0.75,
                    StrokeLineCap::Butt,
                    StrokeLineJoin::Miter,
                    None,
                    limits,
                    &mut operations,
                )
                .unwrap();
                include_bytes!(
                    "../../../resources/guides/render-parity-continuation-20261022/fixtures/stroke-java-alpha.bin"
                )
            } else {
                super::super::fill_polygons(
                    &mut rgba,
                    viewport,
                    world,
                    &Geometry::Polygon(vec![points.clone()]),
                    ([0; 3], 255),
                    limits,
                    &mut operations,
                )
                .unwrap();
                include_bytes!(
                    "../../../resources/guides/render-parity-continuation-20261022/fixtures/polygon-java-alpha.bin"
                )
            };
            let alpha: Vec<_> = rgba
                .as_chunks::<4>()
                .0
                .iter()
                .map(|pixel| pixel[3])
                .collect();
            assert_eq!(
                alpha.iter().zip(expected).filter(|(a, b)| a != b).count(),
                0,
                "stroke={stroke}"
            );
        }
    }
}
