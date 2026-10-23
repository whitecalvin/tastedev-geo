//! Bounded parallel Bezier curves for outline halos.
// Single-letter symbols follow the polynomial and vector equations locally.
#![allow(clippy::many_single_char_names)]
use super::font_outline::Outline;
use super::{Coordinate, Geometry, RasterLimits, RenderError};
type Point = (f64, f64);
fn sub(a: Point, b: Point) -> Point {
    (a.0 - b.0, a.1 - b.1)
}
fn add(a: Point, b: Point) -> Point {
    (a.0 + b.0, a.1 + b.1)
}
fn mul(a: Point, s: f64) -> Point {
    (a.0 * s, a.1 * s)
}
fn cross(a: Point, b: Point) -> f64 {
    a.0 * b.1 - a.1 * b.0
}
fn unit(a: Point) -> Point {
    let n = a.0.hypot(a.1);
    if n == 0.0 {
        (0.0, 0.0)
    } else {
        mul(a, 1.0 / n)
    }
}
fn normal(a: Point) -> Point {
    (-a.1, a.0)
}
fn tangent(s: &[Point], end: bool) -> Point {
    if end {
        s[..s.len() - 1]
            .iter()
            .rev()
            .find_map(|&p| {
                let v = sub(s[s.len() - 1], p);
                (v != (0.0, 0.0)).then_some(unit(v))
            })
            .unwrap_or((0.0, 0.0))
    } else {
        s[1..]
            .iter()
            .find_map(|&p| {
                let v = sub(p, s[0]);
                (v != (0.0, 0.0)).then_some(unit(v))
            })
            .unwrap_or((0.0, 0.0))
    }
}
fn ring(mut path: Vec<Point>, rings: &mut Vec<Vec<Coordinate>>) {
    if path.len() < 3 {
        return;
    }
    if path.last() != path.first() {
        path.push(path[0]);
    }
    let area = path.windows(2).map(|p| cross(p[0], p[1])).sum::<f64>();
    if area < 0.0 {
        path.reverse();
    }
    rings.push(
        path.into_iter()
            .map(|(x, y)| Coordinate::xy(x, -y))
            .collect(),
    );
}
fn ribbon(
    s: &[Point],
    r: f64,
    depth: u32,
    rings: &mut Vec<Vec<Coordinate>>,
    limits: RasterLimits,
    operations: &mut u64,
) -> Result<(), RenderError> {
    *operations = operations.saturating_add(32);
    if *operations > limits.max_pixel_operations {
        return Err(RenderError::WorkLimit);
    }
    let u = tangent(s, false);
    let v = tangent(s, true);
    if s.len() == 2 {
        let n = mul(normal(u), r);
        ring(
            vec![add(s[0], n), add(s[1], n), sub(s[1], n), sub(s[0], n)],
            rings,
        );
        return Ok(());
    }
    let cubic = if s.len() == 3 {
        [
            s[0],
            add(s[0], mul(sub(s[1], s[0]), 2.0 / 3.0)),
            add(s[2], mul(sub(s[1], s[2]), 2.0 / 3.0)),
            s[2],
        ]
    } else {
        [s[0], s[1], s[2], s[3]]
    };
    let [p0, p1, p2, p3] = cubic;
    let mid = mul(add(add(p0, p3), mul(add(p1, p2), 3.0)), 0.125);
    let derivative = add(add(sub(p1, p0), mul(sub(p2, p1), 2.0)), sub(p3, p2));
    let w = unit(derivative);
    let denom = cross(u, v);
    if denom.abs() < 1.0e-10 && cross(u, sub(p2, p0)).abs() > 1.0e-9 && depth < 12 {
        let a = mul(add(p0, p1), 0.5);
        let b = mul(add(p1, p2), 0.5);
        let c = mul(add(p2, p3), 0.5);
        let d = mul(add(a, b), 0.5);
        let e = mul(add(b, c), 0.5);
        ribbon(&[p0, a, d, mid], r, depth + 1, rings, limits, operations)?;
        return ribbon(&[mid, e, c, p3], r, depth + 1, rings, limits, operations);
    }
    let offset = |sign: f64| {
        let a = add(p0, mul(normal(u), r * sign));
        let d = add(p3, mul(normal(v), r * sign));
        if denom.abs() < 1.0e-10 {
            return [
                a,
                add(p1, mul(normal(u), r * sign)),
                add(p2, mul(normal(v), r * sign)),
                d,
            ];
        }
        let m = add(mid, mul(normal(w), r * sign));
        let rhs = mul(sub(m, mul(add(a, d), 0.5)), 8.0 / 3.0);
        let h = cross(rhs, v) / denom;
        let k = -cross(u, rhs) / denom;
        if h * k < 0.0 {
            let offset_mid = mul(normal(w), r * sign);
            let intersect = |origin: Point, direction: Point, through: Point| {
                let determinant = cross(direction, w);
                if determinant.abs() < 1.0e-12 {
                    through
                } else {
                    add(
                        origin,
                        mul(direction, cross(sub(through, origin), w) / determinant),
                    )
                }
            };
            [
                a,
                intersect(a, u, add(p1, offset_mid)),
                intersect(d, v, add(p2, offset_mid)),
                d,
            ]
        } else {
            [a, add(a, mul(u, h)), sub(d, mul(v, k)), d]
        }
    };
    let left = offset(-1.0);
    let right = offset(1.0);
    let mut path = vec![left[0]];
    super::curves::flatten(&left, &mut path, limits, operations)?;
    path.push(right[3]);
    super::curves::flatten(
        &[right[3], right[2], right[1], right[0]],
        &mut path,
        limits,
        operations,
    )?;
    ring(path, rings);
    Ok(())
}
fn split_curve(p: &[Point], t: f64) -> (Vec<Point>, Vec<Point>) {
    let mut row = p.to_vec();
    let mut left = vec![row[0]];
    let mut right = vec![row[row.len() - 1]];
    while row.len() > 1 {
        row = row
            .windows(2)
            .map(|p| add(mul(p[0], 1.0 - t), mul(p[1], t)))
            .collect();
        left.push(row[0]);
        right.push(row[row.len() - 1]);
    }
    right.reverse();
    (left, right)
}
fn roots(a: f64, b: f64, c: f64, out: &mut Vec<f64>) {
    if a.abs() < 1.0e-14 {
        if b != 0.0 {
            out.push(-c / b);
        }
        return;
    }
    let d = b * b - 4.0 * a * c;
    if d < 0.0 {
        return;
    }
    let q = -0.5 * (b + d.sqrt().copysign(b));
    if q == 0.0 {
        out.push(-b / (2.0 * a));
    } else {
        out.push(q / a);
        out.push(c / q);
    }
}
#[allow(clippy::too_many_lines, clippy::float_cmp)] // Root brackets compare discrete signs.
fn subdivisions(s: &[Point], radius: f64) -> Vec<f64> {
    let mut ts = Vec::new();
    if s.len() == 4 {
        let a = mul(
            add(sub(s[3], mul(s[2], 3.0)), sub(mul(s[1], 3.0), s[0])),
            3.0,
        );
        let b = mul(add(sub(s[2], mul(s[1], 2.0)), s[0]), 6.0);
        let c = mul(sub(s[1], s[0]), 3.0);
        let axis = tangent(s, false);
        let vertical = normal(axis);
        let dot = |v: Point, basis: Point| v.0 * basis.0 + v.1 * basis.1;
        roots(dot(a, axis), dot(b, axis), dot(c, axis), &mut ts);
        roots(
            dot(a, vertical),
            dot(b, vertical),
            dot(c, vertical),
            &mut ts,
        );
        roots(cross(b, a), 2.0 * cross(c, a), cross(c, b), &mut ts);
    } else if s.len() == 3 {
        let a = add(sub(s[2], mul(s[1], 2.0)), s[0]);
        let b = sub(s[1], s[0]);
        if a.0 != 0.0 {
            ts.push(-b.0 / a.0);
        }
        if a.1 != 0.0 {
            ts.push(-b.1 / a.1);
        }
    }
    if s.len() == 4 {
        let curvature = |t: f64| {
            let u = 1.0 - t;
            let d = mul(
                add(
                    add(
                        mul(sub(s[1], s[0]), u * u),
                        mul(sub(s[2], s[1]), 2.0 * u * t),
                    ),
                    mul(sub(s[3], s[2]), t * t),
                ),
                3.0,
            );
            let dd = mul(
                add(
                    mul(add(sub(s[2], mul(s[1], 2.0)), s[0]), u),
                    mul(add(sub(s[3], mul(s[2], 2.0)), s[1]), t),
                ),
                6.0,
            );
            (d.0 * d.0 + d.1 * d.1).powi(3) - radius * radius * cross(d, dd).powi(2)
        };
        let a = mul(
            add(sub(s[3], mul(s[2], 3.0)), sub(mul(s[1], 3.0), s[0])),
            3.0,
        );
        let b = mul(add(sub(s[2], mul(s[1], 2.0)), s[0]), 6.0);
        let c = mul(sub(s[1], s[0]), 3.0);
        let dot = |a: Point, b: Point| a.0 * b.0 + a.1 * b.1;
        let coefficients = [
            2.0 * dot(a, a),
            3.0 * dot(a, b),
            dot(b, b) + 2.0 * dot(a, c),
            dot(b, c),
        ];
        let polynomial = |t: f64| {
            ((coefficients[0] * t + coefficients[1]) * t + coefficients[2]) * t + coefficients[3]
        };
        let mut extrema = vec![0.0, 1.0];
        roots(
            3.0 * coefficients[0],
            2.0 * coefficients[1],
            coefficients[2],
            &mut extrema,
        );
        extrema.retain(|t| *t >= 0.0 && *t <= 1.0);
        extrema.sort_by(f64::total_cmp);
        let mut intervals = vec![0.0, 1.0];
        for bounds in extrema.windows(2) {
            let (mut lo, mut hi) = (bounds[0], bounds[1]);
            let sign = polynomial(lo).signum();
            if sign == polynomial(hi).signum() {
                continue;
            }
            for _ in 0..48 {
                let m = f64::midpoint(lo, hi);
                if polynomial(m).signum() == sign {
                    lo = m;
                } else {
                    hi = m;
                }
            }
            intervals.push(f64::midpoint(lo, hi));
        }
        intervals.sort_by(f64::total_cmp);
        for bounds in intervals.windows(2) {
            let (mut lo, mut hi) = (bounds[0], bounds[1]);
            let sign = curvature(lo).signum();
            if sign == curvature(hi).signum() {
                continue;
            }
            for _ in 0..48 {
                let m = f64::midpoint(lo, hi);
                if curvature(m).signum() == sign {
                    lo = m;
                } else {
                    hi = m;
                }
            }
            ts.push(f64::midpoint(lo, hi));
        }
    }
    ts.retain(|t| *t > 0.0001 && *t < 0.9999);
    ts.sort_by(f64::total_cmp);
    ts.dedup_by(|a, b| (*a - *b).abs() < 1.0e-10);
    ts
}
pub(super) fn geometry(
    outline: &Outline,
    radius: f64,
    limits: RasterLimits,
    operations: &mut u64,
) -> Result<Geometry, RenderError> {
    let mut rings = Vec::new();
    for contour in &outline.contours {
        for (index, segment) in contour.iter().enumerate() {
            let mut remaining = segment.clone();
            let mut previous_t = 0.0;
            let splits = subdivisions(segment, radius);
            for t in splits {
                let (part, rest) = split_curve(&remaining, (t - previous_t) / (1.0 - previous_t));
                ribbon(&part, radius, 0, &mut rings, limits, operations)?;
                remaining = rest;
                previous_t = t;
            }
            ribbon(&remaining, radius, 0, &mut rings, limits, operations)?;
            let previous = &contour[(index + contour.len() - 1) % contour.len()];
            let incoming = tangent(previous, true);
            let outgoing = tangent(segment, false);
            let turn = cross(incoming, outgoing);
            if turn.abs() > 1.0e-12 {
                let center = segment[0];
                let side = -turn.signum();
                let a = add(center, mul(normal(incoming), radius * side));
                let b = add(center, mul(normal(outgoing), radius * side));
                // Marlin omits joins whose arc height is below one vertical
                // subpixel (1/8 pixel): the squared chord threshold is radius.
                let chord = sub(a, b);
                if chord.0 * chord.0 + chord.1 * chord.1 < radius {
                    ring(vec![center, a, b], &mut rings);
                    continue;
                }
                // The reverse stroke outline is emitted backwards. Adaptive
                // curve chords must be generated in that same direction.
                let (a, b) = if turn < 0.0 { (b, a) } else { (a, b) };
                ring(
                    super::curves::round_sector(center, a, b, limits, operations)?,
                    &mut rings,
                );
            }
        }
    }
    Ok(Geometry::GeometryCollection(vec![Geometry::Polygon(rings)]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serif_halo_matches_reference_subpixel_joins() {
        let bytes: &'static [u8] =
            include_bytes!("../../../resources/fonts/noto-serif-cjk/NotoSerifCJK-Bold.ttc");
        let library = freetype::Library::init().unwrap();
        let face = library.new_memory_face2(bytes, 1).unwrap();
        face.set_char_size(0, 14 * 64, 72, 72).unwrap();
        let layout =
            super::super::font_outline::layout(&face, bytes, 1, 14.0, "art stock", 0.0).unwrap();
        let limits = RasterLimits {
            antialias: true,
            ..RasterLimits::default()
        };
        let mut operations = 0;
        let outline = super::super::font_outline::geometry(
            &face,
            &layout.glyphs,
            (10.25, 30.125),
            limits,
            &mut operations,
        )
        .unwrap();
        let halo = geometry(&outline, 2.0, limits, &mut operations).unwrap();
        let plan = super::super::RenderPlan {
            viewport: super::super::Viewport {
                width: 128,
                height: 48,
                scale_denominator: 1.0,
            },
            commands: vec![super::super::DrawCommand {
                feature_id: "halo".into(),
                geometry: halo,
                symbolizer: tastegeo_style::SymbolizerKind::Polygon,
                parameters: vec![tastegeo_style::StyleParameter::FillColor(
                    tastegeo_style::Color {
                        red: 255,
                        green: 255,
                        blue: 255,
                    },
                )],
            }],
        };
        let image = super::super::rasterize(
            &plan,
            tastegeo_geometry::Envelope::new(0.0, -48.0, 128.0, 0.0),
            [0; 4],
            limits,
        )
        .unwrap();
        assert_eq!(
            image.rgba.as_slice(),
            include_bytes!(
                "../../../resources/guides/map-remainder-20261023/fixtures/halo-serif-art-stock.rgba"
            )
        );
    }
}
