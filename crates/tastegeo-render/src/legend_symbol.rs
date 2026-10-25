use crate::{RasterImage, RasterLimits, RenderError, Viewport};
type Point = (f64, f64);

/// Draws `Java2D`'s analytic 1px transparency marker on a legend cell.
///
/// # Errors
/// Rejects invalid canvases and exhausted rendering budgets.
pub fn legend_transparency_cross(
    mut canvas: RasterImage,
    top: u32,
    limits: RasterLimits,
) -> Result<RasterImage, RenderError> {
    let viewport = Viewport {
        width: canvas.width,
        height: canvas.height,
        scale_denominator: 1.0,
    };
    if canvas.width == 0
        || canvas.height == 0
        || top >= canvas.height
        || canvas.rgba.len() != crate::canvas_byte_len(viewport)?
    {
        return Err(RenderError::InvalidBounds);
    }
    let mut work = 0u64;
    let right = f64::from(canvas.width - 1);
    let bottom = f64::from(canvas.height - 1);
    for (a, b) in [
        ((0.0, f64::from(top)), (right, bottom)),
        ((0.0, bottom), (right, f64::from(top))),
    ] {
        // PixelToParallelogramConverter normalizes AA endpoints to .499.
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length = (dx * dx + dy * dy).sqrt();
        let (ux, uy) = if length == 0.0 {
            (1.0, 0.0)
        } else {
            (dx / length, dy / length)
        };
        let p = (
            a.0 + 0.499 + uy / 2.0 - ux / 2.0,
            a.1 + 0.499 - ux / 2.0 - uy / 2.0,
        );
        let (v, w) = ((-uy, ux), (dx + ux, dy + uy));
        let polygon = [
            p,
            (p.0 + v.0, p.1 + v.1),
            (p.0 + v.0 + w.0, p.1 + v.1 + w.1),
            (p.0 + w.0, p.1 + w.1),
        ];
        for y in 0..canvas.height {
            for x in 0..canvas.width {
                work = work.saturating_add(1);
                if work > limits.max_pixel_operations {
                    return Err(RenderError::WorkLimit);
                }
                let area = pixel_area(&polygon, f64::from(x), f64::from(y));
                let alpha = coverage(area);
                crate::blend_coverage(
                    &mut canvas.rgba,
                    canvas.width,
                    i32::try_from(x).map_err(|_| RenderError::PixelLimit)?,
                    i32::try_from(y).map_err(|_| RenderError::PixelLimit)?,
                    ([255, 0, 0], 255),
                    alpha,
                );
            }
        }
    }
    Ok(canvas)
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn coverage(area: f64) -> u8 {
    (area.clamp(0.0, 1.0) * 255.9999) as u8
}

fn pixel_area(polygon: &[Point], x: f64, y: f64) -> f64 {
    let mut points = polygon.to_vec();
    for (axis, bound, greater) in [
        (0, x, true),
        (0, x + 1.0, false),
        (1, y, true),
        (1, y + 1.0, false),
    ] {
        let coordinate = |p: Point| if axis == 0 { p.0 } else { p.1 };
        let inside = |p| {
            if greater {
                coordinate(p) >= bound
            } else {
                coordinate(p) <= bound
            }
        };
        let mut output = Vec::new();
        for i in 0..points.len() {
            let (a, b) = (points[i], points[(i + 1) % points.len()]);
            if inside(a) {
                output.push(a);
            }
            if inside(a) != inside(b) {
                let fraction = (bound - coordinate(a)) / (coordinate(b) - coordinate(a));
                output.push((a.0 + (b.0 - a.0) * fraction, a.1 + (b.1 - a.1) * fraction));
            }
        }
        points = output;
    }
    points
        .iter()
        .enumerate()
        .map(|(i, a)| {
            let b = points[(i + 1) % points.len()];
            (a.0 - x) * (b.1 - y) - (b.0 - x) * (a.1 - y)
        })
        .sum::<f64>()
        .abs()
        / 2.0
}
