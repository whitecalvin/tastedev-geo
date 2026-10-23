//! Normalized well-known mark contours, painted as fill followed by outline.
use super::{
    Coordinate, DrawCommand, Envelope, Geometry, RasterLimits, RenderError, StrokeLineCap,
    StrokeLineJoin, Viewport, fill_polygons, paint, scanline,
};

fn contour(name: &str) -> Vec<(f64, f64)> {
    let cross = || {
        vec![
            (0.5, 0.125),
            (0.125, 0.125),
            (0.125, 0.5),
            (-0.125, 0.5),
            (-0.125, 0.125),
            (-0.5, 0.125),
            (-0.5, -0.125),
            (-0.125, -0.125),
            (-0.125, -0.5),
            (0.125, -0.5),
            (0.125, -0.125),
            (0.5, -0.125),
        ]
    };
    match name {
        "triangle" => vec![(0.0, 0.25), (0.433, -0.5), (-0.433, -0.5)],
        "star" => vec![
            (-0.309, -0.5),
            (-0.25, -0.156),
            (-0.5, 0.088),
            (-0.154, 0.138),
            (0.0, 0.451),
            (0.154, 0.138),
            (0.5, 0.088),
            (0.25, -0.156),
            (0.309, -0.5),
            (0.0, -0.338),
        ],
        "cross" => cross(),
        "x" => cross()
            .into_iter()
            .map(|(x, y)| {
                (
                    (x - y) * std::f64::consts::FRAC_1_SQRT_2,
                    (x + y) * std::f64::consts::FRAC_1_SQRT_2,
                )
            })
            .collect(),
        _ => vec![(-0.5, -0.5), (-0.5, 0.5), (0.5, 0.5), (0.5, -0.5)],
    }
}

#[allow(clippy::cast_possible_truncation)]
pub(super) fn bounds(center: (f64, f64), size: f64, mark: &str) -> [f64; 4] {
    let (cx, cy) = (f64::from(center.0 as f32), f64::from(center.1 as f32));
    if matches!(mark, "star" | "cross" | "x" | "triangle") {
        // WellKnownMarkFactory uses an explicit (-.5, .5, 1, 1) box for
        // these marks. Its transformed obstacle differs from the ink bounds.
        return [
            cx - size / 2.0,
            cy - size * 1.5,
            cx + size / 2.0,
            cy - size / 2.0,
        ];
    }
    if mark == "circle" {
        return [
            cx - size / 2.0,
            cy - size / 2.0,
            cx + size / 2.0,
            cy + size / 2.0,
        ];
    }
    contour(mark).into_iter().fold(
        [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ],
        |b, (x, y)| {
            let x = cx + f64::from(x as f32) * size;
            let y = cy - f64::from(y as f32) * size;
            [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)]
        },
    )
}

#[allow(clippy::too_many_arguments, clippy::cast_possible_truncation)]
pub(super) fn draw(
    buffer: &mut [u8],
    viewport: Viewport,
    center: (f64, f64),
    size: f64,
    mark: &str,
    command: &DrawCommand,
    stroke: f64,
    fill: bool,
    limits: RasterLimits,
    operations: &mut u64,
) -> Result<(), RenderError> {
    // The reference's point path iterator supplies single-precision device positions.
    let (cx, cy) = (f64::from(center.0 as f32), f64::from(center.1 as f32));
    if mark == "circle" {
        return circle(
            buffer,
            viewport,
            (cx, cy),
            size / 2.0,
            command,
            stroke,
            fill,
            limits,
            operations,
        );
    }
    let mut ring: Vec<_> = contour(mark)
        .into_iter()
        .map(|(x, y)| {
            Coordinate::xy(
                cx + f64::from(x as f32) * size,
                f64::from(viewport.height) - cy + f64::from(y as f32) * size,
            )
        })
        .collect();
    ring.push(ring[0]);
    let geometry = Geometry::Polygon(vec![ring]);
    let world = Envelope::new(
        0.0,
        0.0,
        f64::from(viewport.width),
        f64::from(viewport.height),
    );
    if fill {
        fill_polygons(
            buffer,
            viewport,
            world,
            &geometry,
            paint(command, false),
            limits,
            operations,
        )?;
    }
    if stroke > 0.0 {
        // The factory paths repeat their first coordinate but do not emit
        // SEG_CLOSE. Keep their butt caps instead of adding a closing join.
        let stroke_geometry = if matches!(mark, "star" | "cross" | "x" | "triangle") {
            let Geometry::Polygon(rings) = &geometry else {
                return Err(RenderError::InvalidMark);
            };
            Geometry::LineString(rings[0].clone())
        } else {
            geometry.clone()
        };
        scanline::stroke(
            buffer,
            viewport,
            world,
            &stroke_geometry,
            paint(command, true),
            stroke / 2.0,
            StrokeLineCap::Butt,
            StrokeLineJoin::Miter,
            None,
            limits,
            operations,
        )?;
    }
    Ok(())
}

// Evaluate the cubic directly rather than accumulating forward differences.
// Device-space dyadic chord lengths follow the reference quality profile:
// second-difference bounds 1.0 (refine) and 0.2 (coarsen).
fn ellipse(
    center: (f64, f64),
    radius: f64,
    viewport: Viewport,
    limits: RasterLimits,
    operations: &mut u64,
) -> Result<Vec<Coordinate>, RenderError> {
    const K: f64 = 0.552_284_749_830_793_3;
    let mut ring = Vec::new();
    for quadrant in 0..4 {
        let evaluate = |t: f64| {
            let u = 1.0 - t;
            let x = radius * (u * u * u + 3.0 * u * u * t + 3.0 * K * u * t * t);
            let y = radius * (3.0 * K * u * u * t + 3.0 * u * t * t + t * t * t);
            match quadrant {
                0 => (x, y),
                1 => (-y, x),
                2 => (-x, -y),
                _ => (y, -x),
            }
        };
        let mut t = 0.0;
        let mut step = 0.25;
        let mut count = 0usize;
        while t < 1.0 {
            *operations = operations.saturating_add(12);
            count += 1;
            if *operations > limits.max_pixel_operations || count > 4096 {
                return Err(RenderError::WorkLimit);
            }
            let error = |h: f64| {
                let (a, b, c) = (evaluate(t), evaluate(t + h), evaluate(t + 2.0 * h));
                (c.0 - 2.0 * b.0 + a.0).abs() + (c.1 - 2.0 * b.1 + a.1).abs()
            };
            while step < 1.0
                && ((1.0 - t) / step).rem_euclid(2.0) <= f64::EPSILON
                && error(step) <= 0.2
            {
                step *= 2.0;
            }
            while error(step) >= 1.0 {
                step *= 0.5;
                *operations = operations.saturating_add(12);
                if *operations > limits.max_pixel_operations || step < 1.0 / 4096.0 {
                    return Err(RenderError::WorkLimit);
                }
            }
            let point = evaluate(t);
            ring.push(Coordinate::xy(
                center.0 + point.0,
                f64::from(viewport.height) - center.1 - point.1,
            ));
            t = (t + step).min(1.0);
        }
    }
    ring.push(ring[0]);
    Ok(ring)
}

#[allow(clippy::too_many_arguments)]
fn circle(
    buffer: &mut [u8],
    viewport: Viewport,
    center: (f64, f64),
    radius: f64,
    command: &DrawCommand,
    stroke: f64,
    fill: bool,
    limits: RasterLimits,
    operations: &mut u64,
) -> Result<(), RenderError> {
    let reach = radius + stroke / 2.0;
    if center.0 + reach < 0.0
        || center.1 + reach < 0.0
        || center.0 - reach > f64::from(viewport.width)
        || center.1 - reach > f64::from(viewport.height)
    {
        return Ok(());
    }
    let world = Envelope::new(
        0.0,
        0.0,
        f64::from(viewport.width),
        f64::from(viewport.height),
    );
    if fill {
        let ring = ellipse(center, radius, viewport, limits, operations)?;
        fill_polygons(
            buffer,
            viewport,
            world,
            &Geometry::Polygon(vec![ring]),
            paint(command, false),
            limits,
            operations,
        )?;
    }
    if stroke > 0.0 {
        let mut rings = vec![ellipse(center, reach, viewport, limits, operations)?];
        if radius > stroke / 2.0 {
            rings.push(ellipse(
                center,
                radius - stroke / 2.0,
                viewport,
                limits,
                operations,
            )?);
        }
        fill_polygons(
            buffer,
            viewport,
            world,
            &Geometry::Polygon(rings),
            paint(command, true),
            limits,
            operations,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn small_star_miter_outline_matches_reference() {
        let viewport = super::Viewport {
            width: 64,
            height: 64,
            scale_denominator: 1.0,
        };
        let mut rgba = vec![0; 64 * 64 * 4];
        let command = super::DrawCommand {
            feature_id: "star".into(),
            geometry: super::Geometry::Point(None),
            symbolizer: tastegeo_style::SymbolizerKind::Point,
            parameters: vec![
                tastegeo_style::StyleParameter::FillColor(tastegeo_style::Color {
                    red: 153,
                    green: 153,
                    blue: 153,
                }),
                tastegeo_style::StyleParameter::StrokeColor(tastegeo_style::Color {
                    red: 102,
                    green: 102,
                    blue: 102,
                }),
            ],
        };
        super::draw(
            &mut rgba,
            viewport,
            (18.704_245_059_630_01, 30.632_446_289_062_5),
            8.0,
            "star",
            &command,
            1.5,
            true,
            super::RasterLimits {
                antialias: true,
                ..super::RasterLimits::default()
            },
            &mut 0,
        )
        .unwrap();
        let expected = include_bytes!(
            "../../../resources/guides/map-remainder-20261023/fixtures/small-star.rgba"
        );
        let bad: Vec<_> = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .zip(expected.as_chunks::<4>().0)
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .map(|(i, (a, b))| (i % 64, i / 64, a, b))
            .collect();
        assert!(
            bad.is_empty(),
            "{}: {:?}",
            bad.len(),
            bad.iter().take(10).collect::<Vec<_>>()
        );
    }
    #[test]
    fn obstacle_bounds_match_reference_explicit_mark_boxes() {
        assert_eq!(
            super::bounds((20.0, 30.0), 8.0, "star"),
            [16.0, 18.0, 24.0, 26.0]
        );
        assert_eq!(
            super::bounds((20.0, 30.0), 6.0, "circle"),
            [17.0, 27.0, 23.0, 33.0]
        );
    }
    use super::*;
    use crate::{StyleParameter, SymbolizerKind};
    use tastegeo_style::Color;

    const CIRCULAR_CASES: [(f64, f64, &[u8]); 4] = [
        (
            7.0,
            0.0,
            include_bytes!(
                "../../../resources/guides/render-parity-20261023/fixtures/circle7-alpha.bin"
            )
            .as_slice(),
        ),
        (
            11.0,
            0.0,
            include_bytes!(
                "../../../resources/guides/render-parity-20261023/fixtures/circle11-alpha.bin"
            )
            .as_slice(),
        ),
        (
            3.0,
            0.0,
            include_bytes!(
                "../../../resources/guides/render-parity-20261023/fixtures/circle3-alpha.bin"
            )
            .as_slice(),
        ),
        (
            6.0,
            2.0,
            include_bytes!(
                "../../../resources/guides/render-parity-20261023/fixtures/circle6-alpha.bin"
            )
            .as_slice(),
        ),
    ];

    #[test]
    fn circular_mark_chords_follow_reference_quality_coverage() {
        let viewport = Viewport {
            width: 64,
            height: 64,
            scale_denominator: 1.0,
        };
        let command = DrawCommand {
            feature_id: "circle".into(),
            geometry: Geometry::Point(Some(Coordinate::xy(0.0, 0.0))),
            symbolizer: SymbolizerKind::Point,
            parameters: vec![
                StyleParameter::FillColor(Color {
                    red: 255,
                    green: 255,
                    blue: 255,
                }),
                StyleParameter::StrokeColor(Color {
                    red: 0,
                    green: 0,
                    blue: 0,
                }),
            ],
        };
        let limits = RasterLimits {
            antialias: true,
            ..RasterLimits::default()
        };
        for (size, stroke, expected) in CIRCULAR_CASES {
            let mut rgba = vec![0; 64 * 64 * 4];
            draw(
                &mut rgba,
                viewport,
                (32.3, 31.2),
                size,
                "circle",
                &command,
                stroke,
                true,
                limits,
                &mut 0,
            )
            .unwrap();
            let differences: Vec<_> = rgba
                .as_chunks::<4>()
                .0
                .iter()
                .zip(expected)
                .enumerate()
                .filter(|(_, (p, a))| p[3] != **a)
                .map(|(i, (p, a))| (i % 64, i / 64, p[3], *a))
                .collect();
            assert!(differences.is_empty(), "size={size} {differences:?}");
        }
        let mut rgba = vec![0; 64 * 64 * 4];
        assert_eq!(
            draw(
                &mut rgba,
                viewport,
                (32.3, 31.2),
                6.0,
                "circle",
                &command,
                2.0,
                true,
                RasterLimits {
                    max_pixel_operations: 1,
                    ..limits
                },
                &mut 0
            ),
            Err(RenderError::WorkLimit)
        );
    }

    #[test]
    fn five_point_star_fill_and_outline_match_reference_shape() {
        let viewport = Viewport {
            width: 64,
            height: 64,
            scale_denominator: 1.0,
        };
        for outlined in [false, true] {
            let mut rgba = vec![0; 64 * 64 * 4];
            let command = DrawCommand {
                feature_id: "star".into(),
                geometry: Geometry::Point(Some(Coordinate::xy(0.0, 0.0))),
                symbolizer: SymbolizerKind::Point,
                parameters: vec![
                    StyleParameter::FillColor(Color {
                        red: 0,
                        green: 0,
                        blue: 0,
                    }),
                    StyleParameter::StrokeColor(Color {
                        red: 0,
                        green: 0,
                        blue: 0,
                    }),
                ],
            };
            draw(
                &mut rgba,
                viewport,
                (32.25, 31.75),
                30.0,
                "star",
                &command,
                if outlined { 1.0 } else { 0.0 },
                true,
                RasterLimits {
                    antialias: true,
                    ..RasterLimits::default()
                },
                &mut 0,
            )
            .unwrap();
            let expected: &[u8] = if outlined {
                include_bytes!(
                    "../../../resources/guides/map-remainder-20261023/fixtures/star-large-factory-alpha.bin"
                )
            } else {
                include_bytes!(
                    "../../../resources/guides/render-parity-continuation-20261022/fixtures/star-fill-java-alpha.bin"
                )
            };
            let mismatches: Vec<_> = rgba
                .as_chunks::<4>()
                .0
                .iter()
                .zip(expected)
                .enumerate()
                .filter(|(_, (p, a))| p[3] != **a)
                .map(|(i, (p, a))| (i % 64, i / 64, p[3], *a))
                .collect();
            assert!(mismatches.is_empty(), "{mismatches:?}");
        }
    }
}
