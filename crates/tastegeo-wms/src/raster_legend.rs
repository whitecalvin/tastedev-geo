use crate::{LegendLimits, LegendPlan, WmsError};
use tastegeo_render::RasterImage;
use tastegeo_style::{RasterColorMapEntry, RasterColorMapType};

struct Layout {
    width: u32,
    height: u32,
    row_height: u32,
    step: u32,
    inset: u32,
    ramp: bool,
}

pub(super) fn image(
    plan: &LegendPlan,
    entries: &[&RasterColorMapEntry],
    kind: RasterColorMapType,
    limits: LegendLimits,
) -> Result<RasterImage, WmsError> {
    let ramp = kind == RasterColorMapType::Ramp;
    let row_height = if ramp {
        plan.height
            .checked_mul(3)
            .ok_or(WmsError::ImageLimit)?
            .div_ceil(2)
    } else {
        plan.height
    }
    .max(18);
    let budget = crate::legend_layout::label_budget(entries.len(), row_height, limits)?;
    let has_labels = entries.iter().any(|e| e.label.is_some());
    let labels = entries
        .iter()
        .map(|e| tastegeo_render::legend_label(e.label.as_deref().unwrap_or(""), 12, budget, true))
        .collect::<Result<Vec<_>, _>>()
        .map_err(WmsError::RasterFailure)?;
    let label_width = if has_labels {
        labels.iter().map(|l| l.width).max().unwrap_or(0)
    } else {
        0
    };
    let layout = layout(plan, entries.len(), label_width, row_height, ramp, limits)?;
    let mut image = RasterImage {
        width: layout.width,
        height: layout.height,
        rgba: vec![
            255;
            usize::try_from(u64::from(layout.width) * u64::from(layout.height) * 4)
                .map_err(|_| WmsError::ImageLimit)?
        ],
    };
    for pixel in image.rgba.as_chunks_mut::<4>().0 {
        pixel[3] = 0;
    }
    for (index, entry) in entries.iter().enumerate() {
        let y =
            layout.inset + u32::try_from(index).map_err(|_| WmsError::ImageLimit)? * layout.step;
        let cell = color_cell(
            plan.width,
            layout.row_height,
            entry,
            index.checked_sub(1).map(|i| entries[i]),
            layout.ramp,
            limits,
        )?;
        blit(&mut image, &cell, layout.inset, y);
        if has_labels {
            blit(
                &mut image,
                &labels[index],
                layout.inset + plan.width,
                y + row_height - 18,
            );
        }
    }
    Ok(image)
}

fn layout(
    plan: &LegendPlan,
    count: usize,
    label_width: u32,
    row_height: u32,
    ramp: bool,
    limits: LegendLimits,
) -> Result<Layout, WmsError> {
    let count = u32::try_from(count).map_err(|_| WmsError::ImageLimit)?;
    let content_width = plan.width + label_width;
    let margin = content_width.max(row_height) * 15;
    let inset = if ramp {
        (margin + 500) / 1000
    } else {
        margin / 1000
    };
    let gap = if ramp { 0 } else { row_height * 15 / 100 };
    let width = content_width
        + if ramp {
            (2 * margin + 300).div_ceil(1000)
        } else {
            2 * inset + 2
        };
    let height = row_height
        .checked_mul(count)
        .and_then(|h| {
            h.checked_add(if ramp {
                (2 * margin).div_ceil(1000)
            } else {
                2 * inset + count.saturating_sub(1) * gap
            })
        })
        .ok_or(WmsError::ImageLimit)?;
    if width > limits.max_width
        || height > limits.max_height
        || u64::from(width) * u64::from(height) > limits.max_pixels
    {
        return Err(WmsError::ImageLimit);
    }
    Ok(Layout {
        width,
        height,
        row_height,
        step: row_height + gap,
        inset,
        ramp,
    })
}

fn color_cell(
    width: u32,
    height: u32,
    entry: &RasterColorMapEntry,
    previous: Option<&RasterColorMapEntry>,
    ramp: bool,
    limits: LegendLimits,
) -> Result<RasterImage, WmsError> {
    let mut image = RasterImage {
        width,
        height,
        rgba: vec![
            0;
            usize::try_from(u64::from(width) * u64::from(height) * 4)
                .map_err(|_| WmsError::ImageLimit)?
        ],
    };
    let gradient_height = if ramp && previous.is_some() {
        height / 2
    } else {
        0
    };
    for y in 0..height {
        let color = if y < gradient_height {
            gradient(
                previous.ok_or(WmsError::RenderFailure)?,
                entry,
                y,
                gradient_height,
            )
        } else {
            let c = entry.color;
            [c.red, c.green, c.blue, byte(entry.opacity * 255.0 + 0.5)]
        };
        let color = canonical_argb(color);
        for x in 0..width {
            let offset = usize::try_from((u64::from(y) * u64::from(width) + u64::from(x)) * 4)
                .map_err(|_| WmsError::ImageLimit)?;
            image.rgba[offset..offset + 4].copy_from_slice(&color);
        }
    }
    if entry.opacity == 0.0 {
        for y in gradient_height..height {
            for x in 0..width {
                let i = ((y * width + x) * 4) as usize;
                image.rgba[i..i + 4].copy_from_slice(&[255; 4]);
            }
        }
        image = tastegeo_render::legend_transparency_cross(image, gradient_height, limits.raster)
            .map_err(WmsError::RasterFailure)?;
    }
    Ok(image)
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn byte(v: f64) -> u8 {
    v.clamp(0.0, 255.0) as u8
}

fn gradient(
    previous: &RasterColorMapEntry,
    entry: &RasterColorMapEntry,
    y: u32,
    height: u32,
) -> [u8; 4] {
    let start = [
        previous.color.red,
        previous.color.green,
        previous.color.blue,
        byte(previous.opacity * 255.0 + 0.5),
    ];
    let end = [
        entry.color.red,
        entry.color.green,
        entry.color.blue,
        byte(entry.opacity * 255.0),
    ];
    let t = f64::from(y * 256 / height) / 256.0;
    std::array::from_fn(|i| {
        byte(f64::from(start[i]) + (f64::from(end[i]) - f64::from(start[i])) * t)
    })
}

fn canonical_argb(mut color: [u8; 4]) -> [u8; 4] {
    let alpha = u32::from(color[3]);
    if alpha == 0 {
        return [0; 4];
    }
    for c in &mut color[..3] {
        let premult = (u32::from(*c) * alpha + 127) / 255;
        *c = u8::try_from((premult * 255 + alpha / 2) / alpha).unwrap_or(255);
    }
    color
}

fn blit(destination: &mut RasterImage, source: &RasterImage, x: u32, y: u32) {
    for row in 0..source.height {
        for column in 0..source.width {
            let from = ((row * source.width + column) * 4) as usize;
            if source.rgba[from + 3] == 0 {
                continue;
            }
            let to = (((y + row) * destination.width + x + column) * 4) as usize;
            destination.rgba[to..to + 4].copy_from_slice(&source.rgba[from..from + 4]);
        }
    }
}
