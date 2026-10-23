//! Device-space outline paths from the pinned in-memory font face.
use super::{Coordinate, Geometry, RasterLimits, RenderError};
type Point = (f64, f64);
type Segment = Vec<Point>;
type Contour = Vec<Segment>;
pub(super) struct Outline {
    pub geometry: Geometry,
    pub(super) contours: Vec<Contour>,
}

pub(super) struct PositionedGlyph {
    pub id: u32,
    pub x: f32,
    pub y: f32,
}
pub(super) struct Layout {
    pub glyphs: Vec<PositionedGlyph>,
    pub width: f32,
    pub visual_min: f32,
    pub visual_max: f32,
    pub lines: Vec<[f32; 4]>,
}

/// Wrap at word boundaries in device pixels and center each line within the
/// common logical advance. Keep the single-line shaping path unchanged.
#[allow(
    clippy::too_many_arguments,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation
)]
pub(super) fn wrapped_layout(
    face: &freetype::Face<&'static [u8]>,
    bytes: &'static [u8],
    index: u32,
    size: f64,
    text: &str,
    spacing: f32,
    wrap: f64,
) -> Result<Layout, RenderError> {
    let whole = layout(face, bytes, index, size, text, spacing)?;
    if wrap <= 0.0 || f64::from(whole.width) <= wrap {
        return Ok(whole);
    }
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let candidate = if line.is_empty() {
            word.to_owned()
        } else {
            format!("{line} {word}")
        };
        let shaped = layout(face, bytes, index, size, &candidate, spacing)?;
        if !line.is_empty() && f64::from(shaped.width) > wrap {
            lines.push(layout(face, bytes, index, size, &line, spacing)?);
            word.clone_into(&mut line);
        } else {
            line = candidate;
        }
    }
    if !line.is_empty() {
        lines.push(layout(face, bytes, index, size, &line, spacing)?);
    }
    if lines.len() <= 1 {
        return Ok(whole);
    }
    let font = rustybuzz::Face::from_slice(bytes, index).ok_or(RenderError::InvalidLabel)?;
    let descent = (f64::from(-font.descender() + font.line_gap()) * size
        / f64::from(font.units_per_em())) as f32;
    let width = lines.iter().map(|line| line.width).fold(0.0_f32, f32::max);
    let mut result = Layout {
        glyphs: Vec::new(),
        width,
        visual_min: f32::INFINITY,
        visual_max: f32::NEG_INFINITY,
        lines: Vec::new(),
    };
    let mut baseline = 0.0;
    let mut bounds_y = 0.0;
    for (row, mut line) in lines.into_iter().enumerate() {
        let height = line.visual_max - line.visual_min;
        let offset_y = height + descent;
        if row == 0 {
            result.visual_min = line.visual_min;
            result.visual_max = line.visual_max;
            bounds_y = line.visual_min + offset_y;
        } else {
            baseline += offset_y;
            result.visual_min = result.visual_min.min(bounds_y);
            result.visual_max = result.visual_max.max(bounds_y + height);
            bounds_y += offset_y;
        }
        let offset = (width - line.width) / 2.0;
        for glyph in &mut line.glyphs {
            glyph.x += offset;
            glyph.y -= baseline;
        }
        result.lines.push([
            offset,
            line.visual_min + baseline,
            offset + line.width,
            line.visual_max + baseline,
        ]);
        result.glyphs.extend(line.glyphs);
    }
    Ok(result)
}
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
pub(super) fn layout(
    face: &freetype::Face<&'static [u8]>,
    bytes: &'static [u8],
    index: u32,
    size: f64,
    text: &str,
    spacing: f32,
) -> Result<Layout, RenderError> {
    let shaping = rustybuzz::Face::from_slice(bytes, index).ok_or(RenderError::InvalidLabel)?;
    let mut buffer = rustybuzz::UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.guess_segment_properties();
    let shaped = rustybuzz::shape(&shaping, &[], buffer);
    // The reference shaping engine reports GPOS advances and offsets in
    // 16.16 device units. Quantize the adjustment before accumulating glyph
    // positions; raw font-unit scaling can move an AA edge by one coverage step.
    let scale = size * 65_536.0 / f64::from(shaping.units_per_em());
    let positioned = |value: i32| ((f64::from(value) * scale).round() / 65_536.0) as f32;
    let mut visual_min = f32::INFINITY;
    let mut visual_max = f32::NEG_INFINITY;
    let mut cursor = (0.0_f32, 0.0_f32);
    let mut glyphs = Vec::with_capacity(shaped.len());
    for (info, position) in shaped.glyph_infos().iter().zip(shaped.glyph_positions()) {
        face.load_glyph(
            info.glyph_id,
            freetype::face::LoadFlag::NO_HINTING | freetype::face::LoadFlag::NO_BITMAP,
        )
        .map_err(|_| RenderError::InvalidLabel)?;
        glyphs.push(PositionedGlyph {
            id: info.glyph_id,
            x: cursor.0 + positioned(position.x_offset),
            y: cursor.1 + positioned(position.y_offset),
        });
        let metrics = face.glyph().metrics();
        if metrics.width > 0 && metrics.height > 0 {
            let glyph_y = cursor.1 + positioned(position.y_offset);
            visual_min = visual_min.min(-(metrics.horiBearingY as f32 / 64.0) - glyph_y);
            visual_max =
                visual_max.max((metrics.height - metrics.horiBearingY) as f32 / 64.0 - glyph_y);
        }
        let nominal = shaping
            .glyph_hor_advance(rustybuzz::ttf_parser::GlyphId(
                u16::try_from(info.glyph_id).map_err(|_| RenderError::InvalidLabel)?,
            ))
            .unwrap_or(0);
        cursor.0 += face.glyph().linear_hori_advance() as f32 / 65_536.0
            + positioned(position.x_advance - i32::from(nominal));
        cursor.0 += spacing;
        cursor.1 += positioned(position.y_advance);
    }
    Ok(Layout {
        glyphs,
        width: cursor.0,
        visual_min,
        visual_max,
        lines: vec![[0.0, visual_min, cursor.0, visual_max]],
    })
}

#[allow(clippy::too_many_lines, clippy::cast_precision_loss)]
pub(super) fn geometry(
    face: &freetype::Face<&'static [u8]>,
    glyphs: &[PositionedGlyph],
    origin: Point,
    limits: RasterLimits,
    operations: &mut u64,
) -> Result<Outline, RenderError> {
    let mut rings = Vec::new();
    let mut contours = Vec::new();
    for positioned in glyphs {
        face.load_glyph(
            positioned.id,
            freetype::face::LoadFlag::NO_HINTING | freetype::face::LoadFlag::NO_BITMAP,
        )
        .map_err(|_| RenderError::InvalidLabel)?;
        let glyph = face.glyph();
        if let Some(outline) = glyph.outline() {
            let points = outline.points();
            let tags = outline.tags();
            let mut first = 0;
            for &last in outline.contours() {
                let end = usize::try_from(last).map_err(|_| RenderError::InvalidLabel)? + 1;
                let points = points.get(first..end).ok_or(RenderError::InvalidLabel)?;
                let tags = tags.get(first..end).ok_or(RenderError::InvalidLabel)?;
                if points.is_empty() {
                    return Err(RenderError::InvalidLabel);
                }
                let position = |index: usize| {
                    let p = points[index % points.len()];
                    (
                        origin.0 + f64::from(p.x as f32 / 64.0 + positioned.x),
                        origin.1 - f64::from(p.y as f32 / 64.0 + positioned.y),
                    )
                };
                let on = |index: usize| tags[index % tags.len()] & 1 != 0;
                let conic = |index: usize| tags[index % tags.len()].trailing_zeros() >= 2;
                let (start, mut index, stop) = if on(0) {
                    (position(0), 1, points.len())
                } else if on(points.len() - 1) {
                    (position(points.len() - 1), 0, points.len() - 1)
                } else if conic(0) && conic(points.len() - 1) {
                    let (a, b) = (position(0), position(points.len() - 1));
                    (
                        (f64::midpoint(a.0, b.0), f64::midpoint(a.1, b.1)),
                        0,
                        points.len(),
                    )
                } else {
                    return Err(RenderError::InvalidLabel);
                };
                let mut path = vec![start];
                let mut segments = Vec::new();
                while index < stop {
                    *operations = operations.saturating_add(1);
                    if *operations > limits.max_pixel_operations {
                        return Err(RenderError::WorkLimit);
                    }
                    let current = *path.last().ok_or(RenderError::InvalidLabel)?;
                    if on(index) {
                        segments.push(vec![current, position(index)]);
                        path.push(position(index));
                        index += 1;
                    } else if conic(index) {
                        let control = position(index);
                        let next = if index + 1 >= stop {
                            start
                        } else {
                            position(index + 1)
                        };
                        let endpoint = if index + 1 >= stop || on(index + 1) {
                            index += 2;
                            next
                        } else if conic(index + 1) {
                            index += 1;
                            (
                                f64::midpoint(control.0, next.0),
                                f64::midpoint(control.1, next.1),
                            )
                        } else {
                            return Err(RenderError::InvalidLabel);
                        };
                        segments.push(vec![current, control, endpoint]);
                        super::curves::flatten(
                            &[current, control, endpoint],
                            &mut path,
                            limits,
                            operations,
                        )?;
                    } else {
                        if index + 1 >= stop || tags[(index + 1) % tags.len()] & 3 != 2 {
                            return Err(RenderError::InvalidLabel);
                        }
                        let endpoint = if index + 2 >= stop {
                            start
                        } else if on(index + 2) {
                            position(index + 2)
                        } else {
                            return Err(RenderError::InvalidLabel);
                        };
                        segments.push(vec![
                            current,
                            position(index),
                            position(index + 1),
                            endpoint,
                        ]);
                        super::curves::flatten(
                            &[current, position(index), position(index + 1), endpoint],
                            &mut path,
                            limits,
                            operations,
                        )?;
                        index += 3;
                    }
                }
                if path.last() != Some(&start) {
                    segments.push(vec![*path.last().ok_or(RenderError::InvalidLabel)?, start]);
                    path.push(start);
                }
                if path.len() >= 4 {
                    rings.push(
                        path.into_iter()
                            .map(|(x, y)| Coordinate::xy(x, -y))
                            .collect(),
                    );
                }
                contours.push(segments);
                first = end;
            }
        }
    }
    // One nonzero-winding path, including counters and overlapping glyphs.
    Ok(Outline {
        geometry: Geometry::GeometryCollection(vec![Geometry::Polygon(rings)]),
        contours,
    })
}
