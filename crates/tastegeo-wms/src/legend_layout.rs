use super::{LegendLimits, LegendPlan, WmsError};
use tastegeo_geometry::Envelope;

pub(super) fn vector_image(
    plan: &LegendPlan,
    rules: &[&tastegeo_style::Rule],
    limits: LegendLimits,
) -> Result<tastegeo_render::RasterImage, WmsError> {
    let labels = vector_labels(plan, rules, limits)?;
    let row_height = labels
        .iter()
        .flatten()
        .map(|l| l.height)
        .max()
        .unwrap_or(0)
        .max(plan.height);
    let width = labels
        .iter()
        .flatten()
        .map(|l| plan.width + 3 + l.width)
        .max()
        .unwrap_or(plan.width)
        + if rules.len() > 1 { 2 } else { 0 };
    let height = row_height
        .checked_mul(u32::try_from(rules.len().max(1)).map_err(|_| WmsError::ImageLimit)?)
        .ok_or(WmsError::ImageLimit)?;
    if width > limits.max_width
        || height > limits.max_height
        || u64::from(width) * u64::from(height) > limits.max_pixels
    {
        return Err(WmsError::ImageLimit);
    }
    let mut commands = Vec::new();
    for (index, rule) in rules.iter().enumerate() {
        let row = u32::try_from(index).map_err(|_| WmsError::ImageLimit)?;
        let offset = row * row_height + (row_height - plan.height) / 2;
        for s in &rule.symbolizers {
            if s.parameters
                .contains(&tastegeo_style::StyleParameter::MapOnly)
                || matches!(
                    s.kind,
                    tastegeo_style::SymbolizerKind::Raster | tastegeo_style::SymbolizerKind::Text
                )
            {
                continue;
            }
            if commands.len() >= limits.max_commands {
                return Err(WmsError::RenderFailure);
            }
            commands.push(symbol_command(s, plan, index, offset, height));
        }
    }
    let mut image = tastegeo_render::rasterize(
        &tastegeo_render::RenderPlan {
            viewport: tastegeo_render::Viewport {
                width,
                height,
                scale_denominator: plan.scale,
            },
            commands,
        },
        Envelope::new(0.0, 0.0, f64::from(width), f64::from(height)),
        [255, 255, 255, if plan.transparent { 0 } else { 255 }],
        limits.raster,
    )
    .map_err(WmsError::RasterFailure)?;
    for (row, label) in labels.into_iter().enumerate() {
        if let Some(label) = label {
            let y = u32::try_from(row).map_err(|_| WmsError::ImageLimit)? * row_height
                + (row_height - label.height).div_ceil(2);
            for ly in 0..label.height {
                for lx in 0..label.width {
                    let si = usize::try_from(
                        (u64::from(ly) * u64::from(label.width) + u64::from(lx)) * 4,
                    )
                    .map_err(|_| WmsError::ImageLimit)?;
                    if label.rgba[si + 3] == 0 {
                        continue;
                    }
                    let di = usize::try_from(
                        (u64::from(y + ly) * u64::from(width) + u64::from(plan.width + 3 + lx)) * 4,
                    )
                    .map_err(|_| WmsError::ImageLimit)?;
                    image.rgba[di..di + 4].copy_from_slice(&label.rgba[si..si + 4]);
                }
            }
        }
    }
    if !plan.transparent && rules.len() > 1 {
        image = remove_empty_rows(image, row_height)?;
    }
    Ok(image)
}

fn vector_labels(
    plan: &LegendPlan,
    rules: &[&tastegeo_style::Rule],
    limits: LegendLimits,
) -> Result<Vec<Option<tastegeo_render::RasterImage>>, WmsError> {
    let budget = label_budget(rules.len(), plan.height, limits)?;
    if rules.len() > 1 && plan.rule.is_none() {
        rules
            .iter()
            .map(|r| {
                r.title
                    .as_ref()
                    .or(r.name.as_ref())
                    .filter(|s| !s.is_empty())
                    .map(|s| tastegeo_render::legend_label(s, 12, budget, false))
                    .transpose()
            })
            .collect::<Result<Vec<_>, _>>()
            .map_err(WmsError::RasterFailure)
    } else {
        Ok(vec![None; rules.len()])
    }
}

pub(super) fn color_map_image(
    plan: &LegendPlan,
    entries: &[&tastegeo_style::RasterColorMapEntry],
    limits: LegendLimits,
) -> Result<tastegeo_render::RasterImage, WmsError> {
    let row_height = plan
        .height
        .checked_mul(3)
        .ok_or(WmsError::ImageLimit)?
        .div_ceil(2)
        .max(18);
    let budget = label_budget(entries.len(), row_height, limits)?;
    let has_labels = entries.iter().any(|e| e.label.is_some());
    let labels = entries
        .iter()
        .map(|e| {
            let text = e.label.clone().unwrap_or_default();
            tastegeo_render::legend_label(&text, 12, budget, true)
        })
        .collect::<Result<Vec<_>, _>>()
        .map_err(WmsError::RasterFailure)?;
    let label_width = if has_labels {
        labels.iter().map(|l| l.width).max().unwrap_or(0)
    } else {
        0
    };
    let content_width = plan.width + label_width;
    let margin_millis = content_width.max(row_height) * 15;
    let inset = (margin_millis + 500) / 1000;
    let width = content_width + (2 * margin_millis + 300).div_ceil(1000);
    let height = row_height
        .checked_mul(u32::try_from(entries.len()).map_err(|_| WmsError::ImageLimit)?)
        .and_then(|v| v.checked_add((2 * margin_millis).div_ceil(1000)))
        .ok_or(WmsError::ImageLimit)?;
    if width > limits.max_width
        || height > limits.max_height
        || u64::from(width) * u64::from(height) > limits.max_pixels
    {
        return Err(WmsError::ImageLimit);
    }
    let mut image = tastegeo_render::RasterImage {
        width,
        height,
        rgba: vec![
            255;
            usize::try_from(u64::from(width) * u64::from(height) * 4)
                .map_err(|_| WmsError::ImageLimit)?
        ],
    };
    for pixel in image.rgba.as_chunks_mut::<4>().0 {
        pixel[3] = 0;
    }
    for (i, entry) in entries.iter().enumerate() {
        let y = inset + u32::try_from(i).map_err(|_| WmsError::ImageLimit)? * row_height;
        for row in 0..row_height {
            let mut color = entry.color;
            if i > 0 && row < row_height / 2 {
                let start = entries[i - 1].color;
                let t = row * 256 / (row_height / 2);
                let blend = |a: u8, b: u8| {
                    u8::try_from((u32::from(a) * (256 - t) + u32::from(b) * t) / 256).unwrap_or(255)
                };
                color = tastegeo_style::Color {
                    red: blend(start.red, color.red),
                    green: blend(start.green, color.green),
                    blue: blend(start.blue, color.blue),
                };
            }
            for x in inset..inset + plan.width {
                let offset =
                    usize::try_from((u64::from(y + row) * u64::from(width) + u64::from(x)) * 4)
                        .map_err(|_| WmsError::ImageLimit)?;
                image.rgba[offset..offset + 4].copy_from_slice(&[
                    color.red,
                    color.green,
                    color.blue,
                    255,
                ]);
            }
        }
        if !has_labels {
            continue;
        }
        let label = &labels[i];
        let ly = y + row_height - 18;
        for row in 0..label.height {
            for x in 0..label.width {
                let from =
                    usize::try_from((u64::from(row) * u64::from(label.width) + u64::from(x)) * 4)
                        .map_err(|_| WmsError::ImageLimit)?;
                if label.rgba[from + 3] == 0 {
                    continue;
                }
                let to = usize::try_from(
                    (u64::from(ly + row) * u64::from(width) + u64::from(inset + plan.width + x))
                        * 4,
                )
                .map_err(|_| WmsError::ImageLimit)?;
                image.rgba[to..to + 4].copy_from_slice(&label.rgba[from..from + 4]);
            }
        }
    }
    Ok(image)
}

fn symbol_command(
    s: &tastegeo_style::Symbolizer,
    plan: &LegendPlan,
    index: usize,
    offset: u32,
    height: u32,
) -> tastegeo_render::DrawCommand {
    let stroke = s
        .parameters
        .iter()
        .find_map(|p| {
            if let tastegeo_style::StyleParameter::StrokeWidth(w) = p {
                Some(*w)
            } else {
                None
            }
        })
        .unwrap_or(0.0);
    let shrink = if s.kind == tastegeo_style::SymbolizerKind::Polygon {
        stroke.ceil()
    } else {
        0.0
    };
    let px = f64::from(plan.width) * 0.15 + shrink / 2.0;
    let py = f64::from(plan.height) * 0.15 + shrink / 2.0;
    let coord = |x: f64, y: f64| {
        tastegeo_geometry::Coordinate::xy(x, f64::from(height) - f64::from(offset) - y)
    };
    let geometry = match s.kind {
        tastegeo_style::SymbolizerKind::Polygon => {
            tastegeo_geometry::Geometry::Polygon(vec![vec![
                coord(px, py),
                coord(px, f64::from(plan.height) - py - 1.0),
                coord(
                    f64::from(plan.width) - px - 1.0,
                    f64::from(plan.height) - py - 1.0,
                ),
                coord(f64::from(plan.width) - px - 1.0, py),
                coord(px, py),
            ]])
        }
        tastegeo_style::SymbolizerKind::Line => tastegeo_geometry::Geometry::LineString(vec![
            coord(px, f64::from(plan.height) - py - 1.0),
            coord(f64::from(plan.width) - px - 1.0, py),
        ]),
        _ => tastegeo_geometry::Geometry::Point(Some(coord(
            f64::from(plan.width) / 2.0,
            f64::from(plan.height) / 2.0,
        ))),
    };
    tastegeo_render::DrawCommand {
        feature_id: format!("legend-{index}"),
        geometry,
        symbolizer: s.kind,
        parameters: s
            .parameters
            .iter()
            .map(|p| {
                if let tastegeo_style::StyleParameter::StrokeWidth(w) = p {
                    tastegeo_style::StyleParameter::StrokeWidth(
                        w * (f64::from(plan.width) - shrink) / f64::from(plan.width),
                    )
                } else {
                    p.clone()
                }
            })
            .collect(),
    }
}

pub(super) fn background(image: &mut tastegeo_render::RasterImage, transparent: bool) {
    if transparent {
        return;
    }
    for pixel in image.rgba.as_chunks_mut::<4>().0 {
        let alpha = u16::from(pixel[3]);
        for channel in &mut pixel[..3] {
            *channel =
                u8::try_from((u16::from(*channel) * alpha + 255 * (255 - alpha) + 127) / 255)
                    .unwrap_or(255);
        }
        pixel[3] = 255;
    }
}

fn remove_empty_rows(
    mut image: tastegeo_render::RasterImage,
    row_height: u32,
) -> Result<tastegeo_render::RasterImage, WmsError> {
    let row_bytes = usize::try_from(u64::from(image.width) * u64::from(row_height) * 4)
        .map_err(|_| WmsError::ImageLimit)?;
    let mut rgba = Vec::with_capacity(image.rgba.len());
    for row in image.rgba.chunks(row_bytes) {
        if row
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[..3] != [255, 255, 255])
        {
            rgba.extend_from_slice(row);
        }
    }
    if !rgba.is_empty() {
        image.height =
            u32::try_from(rgba.len() / row_bytes).map_err(|_| WmsError::ImageLimit)? * row_height;
        image.rgba = rgba;
    }
    Ok(image)
}

fn label_budget(rows: usize, height: u32, limits: LegendLimits) -> Result<u64, WmsError> {
    let count = u64::try_from(rows.max(1)).map_err(|_| WmsError::ImageLimit)?;
    if rows > limits.max_commands || count * u64::from(height) > u64::from(limits.max_height) {
        return Err(WmsError::ImageLimit);
    }
    Ok((limits.max_pixels / count).min(u64::from(limits.max_width) * 18))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_rows_titles_and_map_only_symbolizers_match_reference_layout() {
        let style=tastegeo_style::parse_sld(br#"<StyledLayerDescriptor><Rule><Name>internal</Name><Title>Countries</Title><PolygonSymbolizer><Fill><CssParameter name="fill">#ff0000</CssParameter></Fill></PolygonSymbolizer></Rule><Rule><PolygonSymbolizer><VendorOption name="inclusion">mapOnly</VendorOption></PolygonSymbolizer></Rule></StyledLayerDescriptor>"#,tastegeo_style::ParseLimits::default()).unwrap();
        let plan = LegendPlan {
            layer: "roads".into(),
            style: "default".into(),
            source_styles: vec!["default".into()],
            format: crate::MapFormat::Png,
            width: 20,
            height: 20,
            scale: -1.0,
            transparent: true,
            rule: None,
        };
        let image = vector_image(
            &plan,
            &style.rules.iter().collect::<Vec<_>>(),
            crate::tests::legend_limits(),
        )
        .unwrap();
        assert_eq!((image.width, image.height), (80, 40));
        let opaque = vector_image(
            &LegendPlan {
                transparent: false,
                ..plan.clone()
            },
            &style.rules.iter().collect::<Vec<_>>(),
            crate::tests::legend_limits(),
        )
        .unwrap();
        assert_eq!((opaque.width, opaque.height), (80, 20));
        assert_eq!(&opaque.rgba[..4], &[255, 255, 255, 255]);
        assert_eq!(
            &image.rgba[(10 * 80 + 10) * 4..(10 * 80 + 10) * 4 + 4],
            &[255, 0, 0, 255]
        );
        assert_eq!(
            &image.rgba[(30 * 80 + 10) * 4..(30 * 80 + 10) * 4 + 4],
            &[255, 255, 255, 0]
        );
        assert!(matches!(
            vector_image(
                &plan,
                &style.rules.iter().collect::<Vec<_>>(),
                LegendLimits {
                    max_width: 79,
                    ..crate::tests::legend_limits()
                }
            ),
            Err(WmsError::ImageLimit)
        ));
    }
}
