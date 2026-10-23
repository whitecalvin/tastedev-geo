//! Device-cell endpoints for thin, non-antialiased pure strokes.
type Point = (f64, f64);

/// Keep subpixel endpoints until the line leaves its first and last device
/// cells. Rounding every tiny source segment into a complete pixel creates
/// artificial ink along the edge of a feature-info canvas.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::float_cmp
)]
pub(super) fn endpoints(a: Point, b: Point, size: [u32; 2]) -> Option<((i32, i32), (i32, i32))> {
    let center_grid = |p: Point| (f64::from(p.0 as f32 - 0.5), f64::from(p.1 as f32 - 0.5));
    let (a, b) = (center_grid(a), center_grid(b));
    if ![a.0, a.1, b.0, b.1].iter().all(|v| v.is_finite()) {
        return None;
    }
    let delta = (b.0 - a.0, b.1 - a.1);
    let (mut enter, mut leave) = (0.0_f64, 1.0_f64);
    let maximum = [
        f64::from(size[0]) - 0.5 - 1.0 / 1024.0,
        f64::from(size[1]) - 0.5 - 1.0 / 1024.0,
    ];
    for (origin, direction, high) in [(a.0, delta.0, maximum[0]), (a.1, delta.1, maximum[1])] {
        if direction == 0.0 {
            if origin < -0.5 || origin > high {
                return None;
            }
        } else {
            let lo = (-0.5 - origin) / direction;
            let hi = (high - origin) / direction;
            enter = enter.max(lo.min(hi));
            leave = leave.min(lo.max(hi));
            if enter > leave {
                return None;
            }
        }
    }
    let quantize = |v: f64| ((v * 1024.0) as i64) as f64 / 1024.0;
    let at = |t: f64| (quantize(a.0 + t * delta.0), quantize(a.1 + t * delta.1));
    let (a, b) = (at(enter), at(leave));
    let cell = |p: Point| (p.0.floor(), p.1.floor());
    if cell(a) == cell(b) && a != b {
        return None;
    }
    let pixel = |p: Point| ((p.0 + 0.5).floor() as i32, (p.1 + 0.5).floor() as i32);
    if a.0 == b.0 || a.1 == b.1 {
        return Some((pixel(a), pixel(b)));
    }
    let first_boundary = |start: Point, end: Point| {
        if start.0.fract() == 0.0 || start.1.fract() == 0.0 {
            return pixel(start);
        }
        let direction = (end.0 - start.0, end.1 - start.1);
        let boundary = |origin: f64, d: f64| origin.floor() + if d > 0.0 { 1.0 } else { 0.0 };
        let tx = (boundary(start.0, direction.0) - start.0) / direction.0;
        let ty = (boundary(start.1, direction.1) - start.1) / direction.1;
        if tx <= ty {
            (
                boundary(start.0, direction.0) as i32,
                (start.1 + tx * direction.1 + 0.5).floor() as i32,
            )
        } else {
            (
                (start.0 + ty * direction.0 + 0.5).floor() as i32,
                boundary(start.1, direction.1) as i32,
            )
        }
    };
    Some((first_boundary(a, b), first_boundary(b, a)))
}
