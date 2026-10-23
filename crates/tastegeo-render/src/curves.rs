//! Bounded device-space Bezier chords and circular join sectors.
use super::{RasterLimits, RenderError};
type Point = (f64, f64);

pub(super) fn flatten(
    points: &[Point],
    output: &mut Vec<Point>,
    limits: RasterLimits,
    operations: &mut u64,
) -> Result<(), RenderError> {
    let evaluate = |t: f64| {
        let u = 1.0 - t;
        if points.len() == 3 {
            (
                u * u * points[0].0 + 2.0 * u * t * points[1].0 + t * t * points[2].0,
                u * u * points[0].1 + 2.0 * u * t * points[1].1 + t * t * points[2].1,
            )
        } else {
            (
                u * u * u * points[0].0
                    + 3.0 * u * u * t * points[1].0
                    + 3.0 * u * t * t * points[2].0
                    + t * t * t * points[3].0,
                u * u * u * points[0].1
                    + 3.0 * u * u * t * points[1].1
                    + 3.0 * u * t * t * points[2].1
                    + t * t * t * points[3].1,
            )
        }
    };
    let mut t = 0.0;
    let mut step = if points.len() == 3 { 1.0 } else { 0.25 };
    while t < 1.0 {
        *operations = operations.saturating_add(24);
        if *operations > limits.max_pixel_operations {
            return Err(RenderError::WorkLimit);
        }
        let error = |h: f64| {
            let (a, b, c) = (evaluate(t), evaluate(t + h), evaluate(t + 2.0 * h));
            (c.0 - 2.0 * b.0 + a.0).abs() + (c.1 - 2.0 * b.1 + a.1).abs()
        };
        if points.len() == 4 {
            while step < 1.0
                && ((1.0 - t) / step).rem_euclid(2.0) <= f64::EPSILON
                && error(step) <= f64::from(0.2_f32)
            {
                step *= 2.0;
            }
        }
        while error(step) >= if points.len() == 3 { 0.5 } else { 1.0 } {
            step *= 0.5;
            if step < 1.0 / 4096.0 {
                return Err(RenderError::WorkLimit);
            }
        }
        t = (t + step).min(1.0);
        output.push(evaluate(t));
    }
    Ok(())
}

pub(super) fn round_sector(
    center: Point,
    start: Point,
    end: Point,
    limits: RasterLimits,
    operations: &mut u64,
) -> Result<Vec<Point>, RenderError> {
    let a = (start.0 - center.0, start.1 - center.1);
    let b = (end.0 - center.0, end.1 - center.1);
    let angle = (a.0 * b.1 - a.1 * b.0).atan2(a.0 * b.0 + a.1 * b.1);
    let mut result = vec![center, start];
    let pieces = if angle.abs() > std::f64::consts::FRAC_PI_2 {
        2
    } else {
        1
    };
    let mut previous = start;
    for piece in 1..=pieces {
        let theta = angle * f64::from(piece) / f64::from(pieces);
        let next = if piece == pieces {
            end
        } else {
            (
                center.0 + a.0 * theta.cos() - a.1 * theta.sin(),
                center.1 + a.0 * theta.sin() + a.1 * theta.cos(),
            )
        };
        let factor = 4.0 / 3.0 * (angle / f64::from(pieces) / 4.0).tan();
        let controls = [
            previous,
            (
                previous.0 - (previous.1 - center.1) * factor,
                previous.1 + (previous.0 - center.0) * factor,
            ),
            (
                next.0 + (next.1 - center.1) * factor,
                next.1 - (next.0 - center.0) * factor,
            ),
            next,
        ];
        flatten(&controls, &mut result, limits, operations)?;
        previous = next;
    }
    result.push(center);
    Ok(result)
}
