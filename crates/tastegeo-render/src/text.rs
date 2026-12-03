//! Bounded, embedded outline fonts for SLD text. No host font discovery or network reads.
use ab_glyph::{Font, FontRef, ScaleFont};
use geo::{Area, BoundingRect, Centroid, Contains};

use super::{
    DrawCommand, Envelope, RasterLimits, RenderError, RenderPlan, StyleParameter, SymbolizerKind,
    blend_coverage, paint, project_float, rectangles_intersect_float,
};

const SANS: &[u8] = include_bytes!("../../../resources/fonts/dejavu/DejaVuSans.ttf");
const SANS_BOLD: &[u8] = include_bytes!("../../../resources/fonts/dejavu/DejaVuSans-Bold.ttf");
const SERIF: &[u8] = include_bytes!("../../../resources/fonts/dejavu/DejaVuSerif.ttf");
const SERIF_BOLD: &[u8] = include_bytes!("../../../resources/fonts/dejavu/DejaVuSerif-Bold.ttf");
const NOTO_SANS: &[u8] =
    include_bytes!("../../../resources/fonts/noto-sans-cjk/NotoSansCJK-Regular.ttc");
const NOTO_SANS_BOLD: &[u8] =
    include_bytes!("../../../resources/fonts/noto-sans-cjk/NotoSansCJK-Bold.ttc");
const NOTO_SERIF: &[u8] =
    include_bytes!("../../../resources/fonts/noto-serif-cjk/NotoSerifCJK-Regular.ttc");
const NOTO_SERIF_BOLD: &[u8] =
    include_bytes!("../../../resources/fonts/noto-serif-cjk/NotoSerifCJK-Bold.ttc");

pub(super) fn uses_font(command: &DrawCommand) -> bool {
    // The built-in bitmap glyphs are ASCII only.
    if command.symbolizer == SymbolizerKind::Text
        && command
            .parameters
            .iter()
            .any(|parameter| matches!(parameter, StyleParameter::Label(text) if !text.is_ascii()))
    {
        return true;
    }
    if command.parameters.iter().any(
        |parameter| matches!(parameter,StyleParameter::FontFamily(name) if name=="font8x8 Basic"),
    ) {
        return false;
    }
    command.symbolizer == SymbolizerKind::Text
        && command.parameters.iter().any(|parameter| {
            matches!(
                parameter,
                StyleParameter::FontFamily(_) | StyleParameter::Size(_)
            )
        })
}

fn font_data(command: &DrawCommand) -> (&'static [u8], u32) {
    let mut serif = true;
    let mut dejavu = false;
    let mut bold = false;
    for parameter in &command.parameters {
        match parameter {
            StyleParameter::FontFamily(family) => {
                let family = family.to_ascii_lowercase();
                serif = !family.contains("sans") && family != "dialog";
                dejavu = family.contains("dejavu");
                bold = family.contains("bold");
            }
            StyleParameter::FontWeight(weight) => bold = weight.eq_ignore_ascii_case("bold"),
            _ => {}
        }
    }
    // Face 1 is KR in the pinned Noto CJK collection. The reference server's
    // logical Serif (including missing Arial) resolves to this physical face.
    let (bytes, index) = match (serif, dejavu, bold) {
        (false, true, false) => (SANS, 0),
        (false, true, true) => (SANS_BOLD, 0),
        (false, false, false) => (NOTO_SANS, 1),
        (false, false, true) => (NOTO_SANS_BOLD, 1),
        (true, true, false) => (SERIF, 0),
        (true, true, true) => (SERIF_BOLD, 0),
        (true, false, false) => (NOTO_SERIF, 1),
        (true, false, true) => (NOTO_SERIF_BOLD, 1),
    };
    (bytes, index)
}

fn font(command: &DrawCommand) -> Result<FontRef<'static>, RenderError> {
    let (bytes, index) = font_data(command);
    FontRef::try_from_slice_and_index(bytes, index).map_err(|_| RenderError::InvalidLabel)
}

#[allow(
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss
)]
pub(super) fn draw(
    buffer: &mut [u8],
    plan: &RenderPlan,
    world: Envelope,
    limits: RasterLimits,
    operations: &mut u64,
    occupied: &mut Vec<[f64; 4]>,
) -> Result<(), RenderError> {
    let columns = i32::try_from(plan.viewport.width).map_err(|_| RenderError::PixelLimit)?;
    let rows = i32::try_from(plan.viewport.height).map_err(|_| RenderError::PixelLimit)?;
    let library = freetype::Library::init().map_err(|_| RenderError::InvalidLabel)?;
    // GeoTools sorts default-priority labels stably, then reverses the list.
    // Resolve their collisions in reverse insertion order as well.
    let mut placed_labels = occupied.len();
    for command in plan
        .commands
        .iter()
        .rev()
        .filter(|command| uses_font(command))
    {
        let mut text = None;
        let mut goodness = 0.5;
        let mut spacing = 0.0;
        let mut space_around = 0.0;
        let mut wrap = 0.0;
        let mut max_displacement = 0.0;
        let (mut size, mut ax, mut ay, mut dx, mut dy, mut halo) = (10.0, 0.0, 0.5, 0.0, 0.0, 0.0);
        let mut halo_ink = ([255, 255, 255], 255);
        for parameter in &command.parameters {
            match parameter {
                StyleParameter::Label(value) => text = Some(value),
                StyleParameter::LabelGoodnessOfFit(value) => goodness = *value,
                StyleParameter::LabelCharSpacing(value) => spacing = *value,
                StyleParameter::LabelSpaceAround(value) => space_around = *value,
                StyleParameter::LabelAutoWrap(value) => wrap = *value,
                StyleParameter::LabelMaxDisplacement(value) => max_displacement = *value,
                StyleParameter::Size(value) => size = *value,
                StyleParameter::TextAnchorX(value) => ax = *value,
                StyleParameter::TextAnchorY(value) => ay = *value,
                StyleParameter::TextDisplacementX(value) => dx = *value,
                StyleParameter::TextDisplacementY(value) => dy = *value,
                StyleParameter::HaloRadius(value) => halo = *value,
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                StyleParameter::HaloOpacity(value) => {
                    halo_ink.1 = (value.clamp(0.0, 1.0) * 255.0).round() as u8;
                }
                StyleParameter::HaloColor(color) => {
                    halo_ink.0 = [color.red, color.green, color.blue];
                }
                _ => {}
            }
        }
        let text = text.ok_or(RenderError::InvalidLabel)?;
        if text.is_empty()
            || text.chars().count() > 1024
            || text.chars().any(char::is_control)
            || !size.is_finite()
            || size <= 0.0
            || size > f64::from(limits.max_symbol_size)
            || ![ax, ay, dx, dy, halo, spacing, space_around]
                .iter()
                .all(|value| value.is_finite())
            || !(-64.0..=64.0).contains(&spacing)
            || !(-1.0..=1024.0).contains(&space_around)
            || !(0.0..=64.0).contains(&halo)
            || !wrap.is_finite()
            || !(0.0..=16_384.0).contains(&wrap)
        {
            return Err(RenderError::InvalidLabel);
        }
        let (bytes, face_index) = font_data(command);
        let face = library
            .new_memory_face2(
                bytes,
                isize::try_from(face_index).map_err(|_| RenderError::InvalidLabel)?,
            )
            .map_err(|_| RenderError::InvalidLabel)?;
        face.set_char_size(0, (size * 64.0).round() as isize, 72, 72)
            .map_err(|_| RenderError::InvalidLabel)?;
        let layout = super::font_outline::wrapped_layout(
            &face,
            bytes,
            face_index,
            size,
            text,
            spacing as f32,
            wrap,
        )?;
        let font = font(command)?;
        let em = font.units_per_em().ok_or(RenderError::InvalidLabel)?;
        let scaled = font.as_scaled(size as f32 * font.height_unscaled() / em);
        let mut visual_min = layout.visual_min;
        let mut visual_max = layout.visual_max;
        let envelope = command
            .geometry
            .envelope()
            .ok_or(RenderError::InvalidLabel)?;
        let polygon = if super::geometry_dimension(&command.geometry) == Some(2) {
            *operations = operations.saturating_add(
                u64::try_from(command.geometry.coordinate_count())
                    .unwrap_or(u64::MAX)
                    .saturating_mul(12),
            );
            if *operations > limits.max_pixel_operations {
                return Err(RenderError::WorkLimit);
            }
            if plan.viewport.width < 2 || plan.viewport.height < 2 {
                continue;
            }
            // The reference label cache reserves the final display pixel and
            // anchors polygon labels on the largest visible component.
            let pixel_x = (world.max_x - world.min_x) / f64::from(plan.viewport.width);
            let pixel_y = (world.max_y - world.min_y) / f64::from(plan.viewport.height);
            let visible = super::draw_clip::clip(
                &command.geometry,
                Envelope::new(
                    world.min_x,
                    world.min_y + pixel_y,
                    world.max_x - pixel_x,
                    world.max_y,
                ),
            );
            if visible.envelope().is_none() {
                continue;
            }
            Some(tastegeo_geometry::to_geo(&visible))
        } else {
            None
        };
        let center = tastegeo_geometry::Coordinate::xy(
            f64::midpoint(envelope.min_x, envelope.max_x),
            f64::midpoint(envelope.min_y, envelope.max_y),
        );
        let center = if let Some(polygon) = polygon.as_ref().and_then(label_polygon) {
            let step = (world.max_x - world.min_x) / f64::from(plan.viewport.width) * 5.0;
            let Some(point) = label_anchor(polygon, step, operations, limits.max_pixel_operations)?
            else {
                continue;
            };
            tastegeo_geometry::Coordinate::xy(point.x(), point.y())
        } else {
            center
        };
        let (cx, cy) = project_float(&center, plan.viewport, world);
        let width = layout.width;
        if !visual_min.is_finite() || !visual_max.is_finite() {
            visual_min = -scaled.ascent();
            visual_max = -scaled.descent();
        }
        // GeoTools uses logical horizontal advance but the glyphs' visual
        // vertical bounds for anchoring, fit checks, and collision rectangles.
        let height = visual_max - visual_min;
        // GeoTools 33.1 LineInfo reports no positive ascent here; its label
        // search consequently uses the minimum two-device-pixel radius step.
        let candidates =
            placement_candidates([ax, ay, dx, dy], max_displacement, 2.0, polygon.is_some());
        *operations = operations.saturating_add(candidates.len() as u64 * 16);
        if *operations > limits.max_pixel_operations {
            return Err(RenderError::WorkLimit);
        }
        for [ax, ay, dx, dy] in candidates {
            let x = cx + dx - ax * f64::from(width);
            let anchor_height = if ay <= 0.0 {
                layout
                    .lines
                    .last()
                    .map(|line| f64::from(line[3] - line[1]))
                    .unwrap_or_default()
            } else if ay >= 1.0 {
                layout
                    .lines
                    .first()
                    .map(|line| f64::from(line[3] - line[1]))
                    .unwrap_or_default()
            } else {
                #[allow(clippy::cast_precision_loss)]
                {
                    layout
                        .lines
                        .iter()
                        .map(|line| f64::from(line[3] - line[1]))
                        .sum::<f64>()
                        / layout.lines.len() as f64
                }
            };
            let baseline = cy - dy
                + ay * f64::from(height)
                + if layout.lines.len() > 1 {
                    anchor_height - f64::from(height)
                } else {
                    0.0
                };
            let exact_bounds = [
                x - halo.round(),
                (baseline + f64::from(visual_min)) - halo.round(),
                (x + f64::from(width)) + halo.round(),
                (baseline + f64::from(visual_max)) + halo.round(),
            ];
            let obstacle_bounds = [
                exact_bounds[0] - space_around.max(0.0),
                exact_bounds[1] - space_around.max(0.0),
                exact_bounds[2] + space_around.max(0.0),
                exact_bounds[3] + space_around.max(0.0),
            ];
            let bounds = [
                (x - halo).floor() as i32,
                ((baseline + f64::from(visual_min)) - halo).floor() as i32,
                ((x + f64::from(width)) + halo).ceil() as i32,
                ((baseline + f64::from(visual_max)) + halo).ceil() as i32,
            ];
            // The reference label cache disables partial labels by default.
            // Reject the whole candidate before reserving a collision rectangle.
            if exact_bounds[0] < 0.0
                || exact_bounds[1] < 0.0
                || exact_bounds[2] > f64::from(columns - 1)
                || exact_bounds[3] > f64::from(rows - 1)
            {
                continue;
            }
            if bounds[2] <= 0
                || bounds[3] <= 0
                || bounds[0] >= columns
                || bounds[1] >= rows
                || (space_around >= 0.0
                    && occupied
                        .iter()
                        .any(|existing| rectangles_intersect_float(*existing, obstacle_bounds)))
            {
                continue;
            }
            if let Some(polygon) = polygon.as_ref().and_then(label_polygon) {
                // Sample a common label rectangle, including spaces between lines.
                let hits = (1..=layout.lines.len())
                    .map(|row| {
                        #[allow(clippy::cast_precision_loss)]
                        let fraction = row as f64 / (layout.lines.len() + 1) as f64;
                        let py = baseline + f64::from(visual_min) - halo.round()
                            + (f64::from(height) + 2.0 * halo.round()) * fraction;
                        (1..=10)
                            .filter(|sample| {
                                let px = x - halo.round()
                                    + (f64::from(width) + 2.0 * halo.round()) * f64::from(*sample)
                                        / 11.0;
                                polygon.contains(&geo::Point::new(
                                    world.min_x
                                        + px / f64::from(plan.viewport.width)
                                            * (world.max_x - world.min_x),
                                    world.max_y
                                        - py / f64::from(plan.viewport.height)
                                            * (world.max_y - world.min_y),
                                ))
                            })
                            .count()
                    })
                    .sum::<usize>();
                #[allow(clippy::cast_precision_loss)]
                if (hits as f64) / (10.0 * layout.lines.len() as f64) < goodness {
                    continue;
                }
            }
            if placed_labels >= limits.max_labels {
                return Err(RenderError::WorkLimit);
            }
            // Clip masks to the label, not the whole viewport. Memory and work grow
            // with glyph area; many small country labels must not exhaust a map budget.
            let left = bounds[0].max(0);
            let top = bounds[1].max(0);
            let right = bounds[2].min(columns);
            let bottom = bounds[3].min(rows);
            let frame = TextFrame {
                left,
                top,
                width: usize::try_from(right - left).map_err(|_| RenderError::PixelLimit)?,
                height: usize::try_from(bottom - top).map_err(|_| RenderError::PixelLimit)?,
            };
            let width = frame.width;
            let pixels = width
                .checked_mul(frame.height)
                .ok_or(RenderError::PixelLimit)?;
            let mask_work = u64::try_from(pixels)
                .map_err(|_| RenderError::PixelLimit)?
                .saturating_mul(if halo > 0.0 { 4 } else { 2 });
            *operations = operations.saturating_add(mask_work);
            if *operations > limits.max_pixel_operations {
                return Err(RenderError::WorkLimit);
            }
            let mut coverage = vec![0u8; pixels];
            let outline = frame.outline_coverage(
                &face,
                &layout.glyphs,
                (x, baseline),
                &mut coverage,
                limits,
                operations,
            )?;
            if halo > 0.0 {
                let viewport = super::Viewport {
                    width: u32::try_from(frame.width).map_err(|_| RenderError::PixelLimit)?,
                    height: u32::try_from(frame.height).map_err(|_| RenderError::PixelLimit)?,
                    scale_denominator: 1.0,
                };
                let world = Envelope::new(
                    0.0,
                    -f64::from(viewport.height),
                    f64::from(viewport.width),
                    0.0,
                );
                let mut stroke = vec![0; pixels.checked_mul(4).ok_or(RenderError::PixelLimit)?];
                let halo_geometry =
                    super::font_stroke::geometry(&outline, halo, limits, operations)?;
                super::fill_polygons_with(
                    &mut stroke,
                    viewport,
                    world,
                    &halo_geometry,
                    limits,
                    operations,
                    |_, _| Some(([255; 3], 255)),
                )?;
                let mask = stroke
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|pixel| pixel[3])
                    .collect::<Vec<_>>();
                frame.paint(buffer, plan.viewport.width, &mask, halo_ink);
            }
            frame.paint(
                buffer,
                plan.viewport.width,
                &coverage,
                paint(command, false),
            );
            placed_labels += 1;
            // The query adds this label's clearance once. Stored labels retain
            // their actual bounds, including labels that skip their own check.
            occupied.push(exact_bounds);
            break;
        }
    }
    Ok(())
}

#[allow(clippy::cast_possible_truncation)]
fn placement_candidates(base: [f64; 4], maximum: f64, step: f64, polygon: bool) -> Vec<[f64; 4]> {
    let mut result = vec![base];
    if !maximum.is_finite() || maximum <= 0.0 {
        return result;
    }
    let step = step.max(2.0);
    let maximum = maximum.min(1024.0);
    let start = ((base[3].atan2(base[2]).to_degrees() / 45.0).round() as i32) * 45;
    let mut radius = if polygon {
        step
    } else {
        base[2].hypot(base[3])
    };
    if polygon {
        result[0] = [0.5, 0.5, 0.0, 0.0];
    }
    while if polygon {
        radius < maximum
    } else {
        radius <= maximum
    } {
        let mut angle = start;
        for offset in (45..=360).step_by(45) {
            let candidate_angle = if polygon { offset - 45 } else { angle };
            let radians = f64::from(candidate_angle).to_radians();
            let (dx, dy) = (radius * radians.cos(), radius * radians.sin());
            if polygon {
                result.push([0.5, 0.5, dx, dy]);
            } else {
                let anchors = match candidate_angle.rem_euclid(360) {
                    0..=89 | 271..=359 => [(0.0, 0.5), (0.0, 0.0), (0.0, 1.0)],
                    91..=269 => [(1.0, 0.5), (1.0, 0.0), (1.0, 1.0)],
                    _ => [(0.5, 0.5), (0.0, 0.5), (1.0, 0.5)],
                };
                result.extend(anchors.map(|(ax, ay)| [ax, ay, dx, dy]));
            }
            // Alternate clockwise and counterclockwise around the starting angle.
            if angle <= start {
                angle += offset;
            } else {
                angle -= offset;
            }
        }
        radius += step;
    }
    result
}

fn label_polygon(geometry: &geo::Geometry) -> Option<&geo::Polygon> {
    match geometry {
        geo::Geometry::Polygon(polygon) => Some(polygon),
        geo::Geometry::MultiPolygon(polygons) => polygons
            .0
            .iter()
            .max_by(|a, b| a.unsigned_area().total_cmp(&b.unsigned_area())),
        geo::Geometry::GeometryCollection(items) => items
            .0
            .iter()
            .filter_map(label_polygon)
            .max_by(|a, b| a.unsigned_area().total_cmp(&b.unsigned_area())),
        _ => None,
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn label_anchor(
    polygon: &geo::Polygon,
    step: f64,
    operations: &mut u64,
    limit: u64,
) -> Result<Option<geo::Point>, RenderError> {
    let Some(center) = polygon.centroid() else {
        return Ok(None);
    };
    if polygon.contains(&center) {
        return Ok(Some(center));
    }
    let Some(bounds) = polygon.bounding_rect() else {
        return Ok(None);
    };
    if !step.is_finite() || step <= 0.0 {
        return Ok(None);
    }
    let samples = (bounds.width() / step).round();
    if !samples.is_finite() || samples > 16_384.0 {
        return Err(RenderError::WorkLimit);
    }
    let coordinates =
        polygon.exterior().0.len() + polygon.interiors().iter().map(|r| r.0.len()).sum::<usize>();
    *operations = operations.saturating_add(
        (samples as u64).saturating_mul(u64::try_from(coordinates).unwrap_or(u64::MAX)),
    );
    if *operations > limit {
        return Err(RenderError::WorkLimit);
    }
    let (mut run, mut best, mut end) = (0_u32, 0_u32, None);
    for index in 0..samples as u32 {
        let point = geo::Point::new(bounds.min().x + f64::from(index) * step, center.y());
        if polygon.contains(&point) {
            run += 1;
            if run > best {
                best = run;
                end = Some(index);
            }
        } else {
            run = 0;
        }
    }
    Ok(end.map(|end| {
        geo::Point::new(
            bounds.min().x + f64::from(end - best / 2) * step,
            center.y(),
        )
    }))
}

struct TextFrame {
    left: i32,
    top: i32,
    width: usize,
    height: usize,
}

impl TextFrame {
    #[allow(clippy::too_many_arguments)]
    fn outline_coverage(
        &self,
        face: &freetype::Face<&'static [u8]>,
        glyphs: &[super::font_outline::PositionedGlyph],
        position: (f64, f64),
        coverage: &mut [u8],
        limits: RasterLimits,
        operations: &mut u64,
    ) -> Result<super::font_outline::Outline, RenderError> {
        let geometry = super::font_outline::geometry(
            face,
            glyphs,
            (
                position.0 - f64::from(self.left),
                position.1 - f64::from(self.top),
            ),
            limits,
            operations,
        )?;
        let viewport = super::Viewport {
            width: u32::try_from(self.width).map_err(|_| RenderError::PixelLimit)?,
            height: u32::try_from(self.height).map_err(|_| RenderError::PixelLimit)?,
            scale_denominator: 1.0,
        };
        let world = Envelope::new(
            0.0,
            -f64::from(viewport.height),
            f64::from(viewport.width),
            0.0,
        );
        let mut pixels = vec![
            0;
            coverage
                .len()
                .checked_mul(4)
                .ok_or(RenderError::PixelLimit)?
        ];
        super::fill_polygons_with(
            &mut pixels,
            viewport,
            world,
            &geometry.geometry,
            limits,
            operations,
            |_, _| Some(([0; 3], 255)),
        )?;
        for (target, pixel) in coverage.iter_mut().zip(pixels.as_chunks::<4>().0) {
            *target = pixel[3];
        }
        Ok(geometry)
    }
    fn paint(&self, buffer: &mut [u8], width: u32, mask: &[u8], ink: ([u8; 3], u8)) {
        for (index, &amount) in mask.iter().enumerate().filter(|(_, amount)| **amount > 0) {
            blend_coverage(
                buffer,
                width,
                self.left + i32::try_from(index % self.width).unwrap_or(0),
                self.top + i32::try_from(index / self.width).unwrap_or(0),
                ink,
                amount,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RasterImage, Viewport, rasterize};
    use tastegeo_geometry::{Coordinate, Geometry};
    use tastegeo_style::Color;

    #[test]
    fn label_transform_retains_double_precision_at_subpixel_boundaries() {
        let plan = RenderPlan {
            viewport: Viewport {
                width: 128,
                height: 64,
                scale_denominator: 1.0,
            },
            commands: vec![DrawCommand {
                feature_id: "precision".into(),
                geometry: Geometry::Point(Some(Coordinate::xy(40.001_954_125, 32.0))),
                symbolizer: SymbolizerKind::Text,
                parameters: vec![
                    StyleParameter::Label("HH".into()),
                    StyleParameter::FontFamily("SansSerif".into()),
                    StyleParameter::FontWeight("Bold".into()),
                    StyleParameter::Size(14.0),
                ],
            }],
        };
        let image = rasterize(
            &plan,
            Envelope::new(0.0, 0.0, 128.0, 64.0),
            [0; 4],
            RasterLimits {
                antialias: true,
                ..RasterLimits::default()
            },
        )
        .unwrap();
        let expected = include_bytes!(
            "../../../resources/guides/render-parity-20261023/fixtures/font-precision-HH.alpha"
        );
        let different = image
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .zip(expected)
            .filter(|(p, a)| p[3] != **a)
            .count();
        assert_eq!(different, 0);
    }

    #[test]
    fn polygon_label_anchor_uses_the_visible_area_inside_the_last_pixel() {
        let source = tastegeo_geometry::from_wkb(
            include_bytes!(
                "../../../resources/guides/render-parity-20261023/fixtures/maine-device.wkb"
            ),
            super::super::GeometryLimits::default(),
        )
        .unwrap()
        .geometry;
        let geometry = super::super::map_geometry_coordinates(&source, &mut |p| {
            Coordinate::xy(p.x, 240.0 - p.y)
        });
        let plan = RenderPlan {
            viewport: Viewport {
                width: 320,
                height: 240,
                scale_denominator: 1.0,
            },
            commands: vec![DrawCommand {
                feature_id: "Maine".into(),
                geometry,
                symbolizer: SymbolizerKind::Text,
                parameters: vec![
                    StyleParameter::Label("ME".into()),
                    StyleParameter::FontFamily("Times New Roman".into()),
                    StyleParameter::Size(14.0),
                    StyleParameter::TextAnchorX(0.5),
                    StyleParameter::TextAnchorY(0.5),
                ],
            }],
        };
        let image = rasterize(
            &plan,
            Envelope::new(0.0, 0.0, 320.0, 240.0),
            [0; 4],
            RasterLimits {
                antialias: true,
                ..RasterLimits::default()
            },
        )
        .unwrap();
        let expected = include_bytes!(
            "../../../resources/guides/render-parity-20261023/fixtures/maine-label-319.alpha"
        );
        let different: Vec<_> = image
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .zip(expected)
            .enumerate()
            .filter(|(_, (p, a))| p[3] != **a)
            .map(|(i, (p, a))| (i % 320, i / 320, p[3], *a))
            .collect();
        assert!(
            different.is_empty(),
            "{} pixels {:?}",
            different.len(),
            different.iter().take(5).collect::<Vec<_>>()
        );
    }

    #[test]
    fn missouri_polygon_outline_matches_the_reference_centroid_and_coverage() {
        let source = tastegeo_geometry::from_wkb(
            include_bytes!(
                "../../../resources/guides/render-parity-20261023/fixtures/mo-device.wkb"
            ),
            super::super::GeometryLimits::default(),
        )
        .unwrap()
        .geometry;
        let geometry = super::super::map_geometry_coordinates(&source, &mut |p| {
            Coordinate::xy(p.x, 240.0 - p.y)
        });
        let plan = RenderPlan {
            viewport: Viewport {
                width: 320,
                height: 240,
                scale_denominator: 1.0,
            },
            commands: vec![DrawCommand {
                feature_id: "Missouri".into(),
                geometry,
                symbolizer: SymbolizerKind::Text,
                parameters: vec![
                    StyleParameter::Label("MO".into()),
                    StyleParameter::FontFamily("Times New Roman".into()),
                    StyleParameter::Size(14.0),
                    StyleParameter::TextAnchorX(0.5),
                    StyleParameter::TextAnchorY(0.5),
                ],
            }],
        };
        let image = rasterize(
            &plan,
            Envelope::new(0.0, 0.0, 320.0, 240.0),
            [0; 4],
            RasterLimits {
                antialias: true,
                ..RasterLimits::default()
            },
        )
        .unwrap();
        let expected = include_bytes!(
            "../../../resources/guides/render-parity-20261023/fixtures/mo-label-319.alpha"
        );
        let different: Vec<_> = image
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .zip(expected)
            .enumerate()
            .filter(|(_, (p, a))| p[3] != **a)
            .map(|(i, (p, a))| (i % 320, i / 320, p[3], *a))
            .collect();
        assert!(
            different.is_empty(),
            "{} pixels {:?}",
            different.len(),
            different.iter().take(5).collect::<Vec<_>>()
        );
    }

    #[test]
    fn fractional_label_gaps_do_not_turn_into_integer_obstacle_collisions() {
        let plan = RenderPlan {
            viewport: Viewport {
                width: 128,
                height: 64,
                scale_denominator: 1.0,
            },
            commands: [40.2, 61.8]
                .into_iter()
                .map(|x| DrawCommand {
                    feature_id: format!("label-{x}"),
                    geometry: Geometry::Point(Some(Coordinate::xy(x, 32.0))),
                    symbolizer: SymbolizerKind::Text,
                    parameters: vec![
                        StyleParameter::Label("HH".into()),
                        StyleParameter::FontFamily("SansSerif".into()),
                        StyleParameter::FontWeight("Bold".into()),
                        StyleParameter::Size(14.0),
                    ],
                })
                .collect(),
        };
        let mut occupied = Vec::new();
        super::super::rasterize_with_label_obstacles(
            &plan,
            Envelope::new(0.0, 0.0, 128.0, 64.0),
            [0; 4],
            RasterLimits {
                antialias: true,
                ..RasterLimits::default()
            },
            &mut occupied,
        )
        .unwrap();
        assert_eq!(occupied.len(), 2);
    }

    #[test]
    fn label_clearance_is_applied_once_against_stored_ink_bounds() {
        let plan = RenderPlan {
            viewport: Viewport {
                width: 128,
                height: 64,
                scale_denominator: 1.0,
            },
            commands: [40.2, 65.8]
                .into_iter()
                .map(|x| DrawCommand {
                    feature_id: format!("gap-{x}"),
                    geometry: Geometry::Point(Some(Coordinate::xy(x, 32.0))),
                    symbolizer: SymbolizerKind::Text,
                    parameters: vec![
                        StyleParameter::Label("HH".into()),
                        StyleParameter::FontFamily("SansSerif".into()),
                        StyleParameter::FontWeight("Bold".into()),
                        StyleParameter::Size(14.0),
                        StyleParameter::LabelSpaceAround(3.0),
                    ],
                })
                .collect(),
        };
        let mut occupied = Vec::new();
        super::super::rasterize_with_label_obstacles(
            &plan,
            Envelope::new(0.0, 0.0, 128.0, 64.0),
            [0; 4],
            RasterLimits {
                antialias: true,
                ..RasterLimits::default()
            },
            &mut occupied,
        )
        .unwrap();
        assert_eq!(occupied.len(), 2);
    }

    #[test]
    fn outline_halo_matches_live_reference_round_stroke() {
        let expected: [&[u8]; 2] = [
            include_bytes!(
                "../../../resources/guides/render-parity-20261023/fixtures/reference-halo-HH.rgba"
            ),
            include_bytes!(
                "../../../resources/guides/render-parity-20261023/fixtures/reference-halo-gy.rgba"
            ),
        ];
        for (label, expected) in ["HH", "gy"].into_iter().zip(expected) {
            let plan = RenderPlan {
                viewport: Viewport {
                    width: 320,
                    height: 240,
                    scale_denominator: 1.0,
                },
                commands: vec![DrawCommand {
                    feature_id: "halo".into(),
                    geometry: Geometry::Point(Some(Coordinate::xy(
                        -8_238_814.539_523_34,
                        4_969_570.370_209_92,
                    ))),
                    symbolizer: SymbolizerKind::Text,
                    parameters: vec![
                        StyleParameter::Label(label.into()),
                        StyleParameter::FontFamily("SansSerif".into()),
                        StyleParameter::FontWeight("Bold".into()),
                        StyleParameter::Size(14.0),
                        StyleParameter::HaloRadius(2.0),
                    ],
                }],
            };
            let image = rasterize(
                &plan,
                Envelope::new(
                    -8_238_959.403_861_315,
                    4_969_300.121_476_212_5,
                    -8_238_596.710_070_655,
                    4_969_946.108_526_936,
                ),
                [0; 4],
                RasterLimits {
                    antialias: true,
                    ..RasterLimits::default()
                },
            )
            .unwrap();
            let different: Vec<_> = image
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .zip(expected.as_chunks::<4>().0)
                .enumerate()
                .filter(|(_, (p, q))| p[3] != q[3] || ((p[3] > 0 || q[3] > 0) && p[..3] != q[..3]))
                .map(|(i, (p, q))| (i % 320, i / 320, *p, *q))
                .collect();
            assert!(
                different.is_empty(),
                "{label}: {} pixels {:?}",
                different.len(),
                different.iter().take(8).collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn point_label_outlines_match_live_reference_visual_anchor() {
        let expected: [&[u8]; 2] = [
            include_bytes!(
                "../../../resources/guides/render-parity-20261023/fixtures/reference-sans-HH.alpha"
            ),
            include_bytes!(
                "../../../resources/guides/render-parity-20261023/fixtures/reference-sans-gy.alpha"
            ),
        ];
        for (label, expected) in ["HH", "gy"].into_iter().zip(expected) {
            let plan = RenderPlan {
                viewport: Viewport {
                    width: 320,
                    height: 240,
                    scale_denominator: 1.0,
                },
                commands: vec![DrawCommand {
                    feature_id: "reference-point".into(),
                    geometry: Geometry::Point(Some(Coordinate::xy(
                        -8_238_814.539_523_34,
                        4_969_570.370_209_92,
                    ))),
                    symbolizer: SymbolizerKind::Text,
                    parameters: vec![
                        StyleParameter::Label(label.into()),
                        StyleParameter::FontFamily("SansSerif".into()),
                        StyleParameter::FontWeight("Bold".into()),
                        StyleParameter::Size(14.0),
                    ],
                }],
            };
            let image = rasterize(
                &plan,
                Envelope::new(
                    -8_238_959.403_861_315,
                    4_969_300.121_476_212_5,
                    -8_238_596.710_070_655,
                    4_969_946.108_526_936,
                ),
                [0; 4],
                RasterLimits {
                    antialias: true,
                    ..RasterLimits::default()
                },
            )
            .unwrap();
            let different: Vec<_> = image
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .zip(expected)
                .enumerate()
                .filter(|(_, (p, a))| p[3] != **a)
                .map(|(i, (p, a))| (i % 320, i / 320, p[3], *a))
                .collect();
            assert!(
                different.is_empty(),
                "{label} {} pixels; {:?}",
                different.len(),
                &different[..different.len().min(15)]
            );
        }
    }
    #[test]
    fn tracked_label_outlines_match_live_reference_glyph_positions() {
        let expected: [&[u8]; 2] = [
            include_bytes!(
                "../../../resources/guides/render-parity-20261023/fixtures/reference-tracking-HH.alpha"
            ),
            include_bytes!(
                "../../../resources/guides/render-parity-20261023/fixtures/reference-tracking-gy.alpha"
            ),
        ];
        for (label, expected) in ["HH", "gy"].into_iter().zip(expected) {
            let plan = RenderPlan {
                viewport: Viewport {
                    width: 320,
                    height: 240,
                    scale_denominator: 1.0,
                },
                commands: vec![DrawCommand {
                    feature_id: "reference-point".into(),
                    geometry: Geometry::Point(Some(Coordinate::xy(
                        -8_238_814.539_523_34,
                        4_969_570.370_209_92,
                    ))),
                    symbolizer: SymbolizerKind::Text,
                    parameters: vec![
                        StyleParameter::Label(label.into()),
                        StyleParameter::FontFamily("SansSerif".into()),
                        StyleParameter::FontWeight("Bold".into()),
                        StyleParameter::Size(14.0),
                        StyleParameter::LabelCharSpacing(1.0),
                    ],
                }],
            };
            let image = rasterize(
                &plan,
                Envelope::new(
                    -8_238_959.403_861_315,
                    4_969_300.121_476_212_5,
                    -8_238_596.710_070_655,
                    4_969_946.108_526_936,
                ),
                [0; 4],
                RasterLimits {
                    antialias: true,
                    ..RasterLimits::default()
                },
            )
            .unwrap();
            let different: Vec<_> = image
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .zip(expected)
                .enumerate()
                .filter(|(_, (p, a))| p[3] != **a)
                .map(|(i, (p, a))| (i % 320, i / 320, p[3], *a))
                .collect();
            assert!(
                different.is_empty(),
                "{label} {} pixels; {:?}",
                different.len(),
                &different[..different.len().min(15)]
            );
        }
    }
    #[test]
    fn plain_tracked_centered_labels_match_live_reference_world_font() {
        let expected: [&[u8]; 2] = [
            include_bytes!(
                "../../../resources/guides/render-parity-20261023/fixtures/reference-plain-tracking-China.alpha"
            ),
            include_bytes!(
                "../../../resources/guides/render-parity-20261023/fixtures/reference-plain-tracking-Russia.alpha"
            ),
        ];
        for (label, expected) in ["China", "Russia"].into_iter().zip(expected) {
            let plan = RenderPlan {
                viewport: Viewport {
                    width: 320,
                    height: 240,
                    scale_denominator: 1.0,
                },
                commands: vec![DrawCommand {
                    feature_id: "reference-point".into(),
                    geometry: Geometry::Point(Some(Coordinate::xy(
                        -8_238_814.539_523_34,
                        4_969_570.370_209_92,
                    ))),
                    symbolizer: SymbolizerKind::Text,
                    parameters: vec![
                        StyleParameter::Label(label.into()),
                        StyleParameter::FontFamily("SansSerif".into()),
                        StyleParameter::FontWeight("Normal".into()),
                        StyleParameter::Size(10.0),
                        StyleParameter::LabelCharSpacing(1.0),
                        StyleParameter::TextAnchorX(0.5),
                    ],
                }],
            };
            let image = rasterize(
                &plan,
                Envelope::new(
                    -8_238_959.403_861_315,
                    4_969_300.121_476_212_5,
                    -8_238_596.710_070_655,
                    4_969_946.108_526_936,
                ),
                [0; 4],
                RasterLimits {
                    antialias: true,
                    ..RasterLimits::default()
                },
            )
            .unwrap();
            let different: Vec<_> = image
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .zip(expected)
                .enumerate()
                .filter(|(_, (p, a))| p[3] != **a)
                .map(|(i, (p, a))| (i % 320, i / 320, p[3], *a))
                .collect();
            assert!(
                different.is_empty(),
                "{label} {} pixels; {:?}",
                different.len(),
                &different[..different.len().min(15)]
            );
        }
    }

    #[test]
    fn equal_priority_label_collisions_prefer_the_last_inserted_feature() {
        let command = |red| DrawCommand {
            feature_id: format!("label-{red}"),
            geometry: Geometry::Point(Some(Coordinate::xy(64.0, 32.0))),
            symbolizer: SymbolizerKind::Text,
            parameters: vec![
                StyleParameter::Label("AA".into()),
                StyleParameter::FontFamily("DejaVu Sans".into()),
                StyleParameter::Size(14.0),
                StyleParameter::FillColor(Color {
                    red,
                    green: 0,
                    blue: 0,
                }),
            ],
        };
        let image = rasterize(
            &RenderPlan {
                viewport: Viewport {
                    width: 128,
                    height: 64,
                    scale_denominator: 1.0,
                },
                commands: vec![command(0), command(255)],
            },
            Envelope::new(0.0, 0.0, 128.0, 64.0),
            [0; 4],
            RasterLimits::default(),
        )
        .unwrap();
        let visible: Vec<_> = image
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[3] > 0)
            .collect();
        assert_ne!(visible.len(), 0);
        assert!(
            visible
                .iter()
                .all(|p| p[0] == 255 && p[1] == 0 && p[2] == 0)
        );
        let mut first = command(0);
        first
            .parameters
            .push(StyleParameter::LabelSpaceAround(-1.0));
        let mut second = command(255);
        second
            .parameters
            .push(StyleParameter::LabelSpaceAround(-1.0));
        assert_eq!(
            rasterize(
                &RenderPlan {
                    viewport: Viewport {
                        width: 128,
                        height: 64,
                        scale_denominator: 1.0
                    },
                    commands: vec![first, second]
                },
                Envelope::new(0.0, 0.0, 128.0, 64.0),
                [0; 4],
                RasterLimits {
                    max_labels: 1,
                    ..RasterLimits::default()
                }
            ),
            Err(RenderError::WorkLimit)
        );
    }

    #[test]
    fn logical_sans_uses_reference_korean_face_and_keeps_explicit_dejavu() {
        let command = |family: &str| DrawCommand {
            feature_id: "font".into(),
            geometry: Geometry::Point(Some(Coordinate::xy(0.0, 0.0))),
            symbolizer: SymbolizerKind::Text,
            parameters: vec![StyleParameter::FontFamily(family.into())],
        };
        let fallback = font(&command("SansSerif")).unwrap();
        let named = font(&command("Noto Sans CJK KR")).unwrap();
        assert_eq!(fallback.glyph_id('한'), named.glyph_id('한'));
        assert_ne!(fallback.glyph_id('한').0, 0);
        assert_ne!(
            fallback.glyph_id('A'),
            font(&command("DejaVu Sans")).unwrap().glyph_id('A')
        );
        assert_eq!(
            font(&command("Dialog")).unwrap().glyph_id('A'),
            named.glyph_id('A')
        );
    }

    #[test]
    fn logical_serif_uses_reference_korean_face_and_keeps_explicit_dejavu() {
        let command = |family: &str| DrawCommand {
            feature_id: "font".into(),
            geometry: Geometry::Point(Some(Coordinate::xy(0.0, 0.0))),
            symbolizer: SymbolizerKind::Text,
            parameters: vec![StyleParameter::FontFamily(family.into())],
        };
        let fallback = font(&command("Arial")).unwrap();
        let named = font(&command("Noto Serif CJK KR")).unwrap();
        assert_eq!(fallback.glyph_id('한'), named.glyph_id('한'));
        assert_ne!(fallback.glyph_id('한').0, 0);
        assert_ne!(
            fallback.glyph_id('A'),
            font(&command("DejaVu Serif")).unwrap().glyph_id('A')
        );
        assert_eq!(
            image(
                18.0,
                vec![
                    StyleParameter::FontFamily("Arial".into()),
                    StyleParameter::Label("서울".into())
                ],
                RasterLimits::default()
            )
            .unwrap(),
            image(
                18.0,
                vec![
                    StyleParameter::FontFamily("Noto Serif CJK KR".into()),
                    StyleParameter::Label("서울".into())
                ],
                RasterLimits::default()
            )
            .unwrap()
        );
    }

    fn image(
        size: f64,
        extra: Vec<StyleParameter>,
        limits: RasterLimits,
    ) -> Result<RasterImage, RenderError> {
        let mut parameters = vec![
            StyleParameter::Label("WéΩ".into()),
            StyleParameter::FontFamily("DejaVu Sans".into()),
            StyleParameter::Size(size),
            StyleParameter::FillColor(Color {
                red: 0,
                green: 0,
                blue: 255,
            }),
        ];
        parameters.extend(extra);
        rasterize(
            &RenderPlan {
                viewport: Viewport {
                    width: 128,
                    height: 64,
                    scale_denominator: 1.0,
                },
                commands: vec![DrawCommand {
                    feature_id: "label".into(),
                    geometry: Geometry::Point(Some(Coordinate::xy(64.0, 32.0))),
                    symbolizer: SymbolizerKind::Text,
                    parameters,
                }],
            },
            Envelope::new(0.0, 0.0, 128.0, 64.0),
            [0; 4],
            limits,
        )
    }

    #[test]
    fn unspecified_point_anchor_starts_the_label_at_the_feature() {
        let image = image(
            14.0,
            vec![StyleParameter::Label("HH".into())],
            RasterLimits::default(),
        )
        .unwrap();
        let left = image
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
            .filter(|(_, pixel)| pixel[3] > 0)
            .map(|(index, _)| index % 128)
            .min()
            .unwrap();
        assert!((63..=66).contains(&left), "left={left}");
    }

    #[test]
    fn outline_labels_anchor_to_visual_height_instead_of_font_line_metrics() {
        let extent = |anchor| {
            let plan = RenderPlan {
                viewport: Viewport {
                    width: 128,
                    height: 64,
                    scale_denominator: 1.0,
                },
                commands: vec![DrawCommand {
                    feature_id: "anchor".into(),
                    geometry: Geometry::Point(Some(Coordinate::xy(64.0, 32.0))),
                    symbolizer: SymbolizerKind::Text,
                    parameters: vec![
                        StyleParameter::Label("HH".into()),
                        StyleParameter::FontFamily("DejaVu Sans".into()),
                        StyleParameter::Size(24.0),
                        StyleParameter::TextAnchorY(anchor),
                    ],
                }],
            };
            let image = rasterize(
                &plan,
                Envelope::new(0.0, 0.0, 128.0, 64.0),
                [0; 4],
                RasterLimits::default(),
            )
            .unwrap();
            let rows: Vec<_> = image
                .rgba
                .as_chunks::<{ 128 * 4 }>()
                .0
                .iter()
                .enumerate()
                .filter(|(_, row)| row.as_chunks::<4>().0.iter().any(|pixel| pixel[3] > 0))
                .map(|(index, _)| index)
                .collect();
            (*rows.first().unwrap(), *rows.last().unwrap())
        };
        let above = extent(0.0);
        let middle = extent(0.5);
        let below = extent(1.0);
        assert!((30..=32).contains(&above.1));
        assert!((62..=65).contains(&(middle.0 + middle.1)));
        assert!((31..=33).contains(&below.0));
    }

    #[test]
    fn wrapped_labels_fit_a_viewport_that_rejects_the_single_line() {
        let mut plan = RenderPlan {
            viewport: Viewport {
                width: 120,
                height: 80,
                scale_denominator: 1.0,
            },
            commands: vec![DrawCommand {
                feature_id: "wrapped".into(),
                geometry: Geometry::Point(Some(Coordinate::xy(60.0, 40.0))),
                symbolizer: SymbolizerKind::Text,
                parameters: vec![
                    StyleParameter::Label("Upper New York Bay".into()),
                    StyleParameter::FontFamily("DejaVu Sans".into()),
                    StyleParameter::Size(14.0),
                    StyleParameter::TextAnchorX(0.5),
                ],
            }],
        };
        let world = Envelope::new(0.0, 0.0, 120.0, 80.0);
        let unwrapped = rasterize(&plan, world, [0; 4], RasterLimits::default()).unwrap();
        assert!(unwrapped.rgba.iter().all(|value| *value == 0));
        plan.commands[0]
            .parameters
            .push(StyleParameter::LabelAutoWrap(100.0));
        let wrapped = rasterize(&plan, world, [0; 4], RasterLimits::default()).unwrap();
        let rows: Vec<_> = wrapped
            .rgba
            .as_chunks::<480>()
            .0
            .iter()
            .enumerate()
            .filter(|(_, row)| row.as_chunks::<4>().0.iter().any(|pixel| pixel[3] > 0))
            .map(|(row, _)| row)
            .collect();
        assert!(rows.last().unwrap() - rows.first().unwrap() > 20);
    }

    #[test]
    fn clipped_upper_bay_label_uses_the_reference_visible_anchor() {
        let full = tastegeo_geometry::from_wkb(
            include_bytes!("../../../resources/guides/map-interaction-20261023/upper-bay-full.wkb"),
            tastegeo_geometry::GeometryLimits::default(),
        )
        .unwrap()
        .geometry;
        let full = super::super::map_geometry_coordinates(&full, &mut |p| {
            tastegeo_geometry::Coordinate { y: -p.y, ..p }
        });
        let visible = super::super::draw_clip::clip(&full, Envelope::new(0.0, -359.0, 639.0, 0.0));
        let polygon = tastegeo_geometry::to_geo(&visible);
        let anchor = label_anchor(label_polygon(&polygon).unwrap(), 5.0, &mut 0, 1_000_000)
            .unwrap()
            .unwrap();
        assert!(
            (anchor.x() - 54.433_365_117_463_26).abs() < 1e-6,
            "{anchor:?}"
        );
        assert!(
            (anchor.y() + 282.588_709_453_197_5).abs() < 1e-6,
            "{anchor:?}"
        );
        let style = tastegeo_style::parse_sld(
            include_bytes!("../../../packaging/sample-data/styles/poly_landmarks.sld"),
            tastegeo_style::ParseLimits::default(),
        )
        .unwrap();
        let mut parameters = style
            .rules
            .iter()
            .flat_map(|r| &r.symbolizers)
            .find(|s| s.kind == SymbolizerKind::Text)
            .unwrap()
            .parameters
            .clone();
        parameters.retain(|p| {
            !matches!(
                p,
                StyleParameter::LabelProperty(_) | StyleParameter::LabelExpression(_)
            )
        });
        parameters.push(StyleParameter::Label("Upper New York Bay".into()));
        let plan = RenderPlan {
            viewport: Viewport {
                width: 640,
                height: 360,
                scale_denominator: 1.0,
            },
            commands: vec![DrawCommand {
                feature_id: "upper-bay".into(),
                geometry: full,
                symbolizer: SymbolizerKind::Text,
                parameters,
            }],
        };
        let image = rasterize(
            &plan,
            Envelope::new(0.0, -360.0, 640.0, 0.0),
            [0; 4],
            RasterLimits::default(),
        )
        .unwrap();
        assert!(image.rgba.as_chunks::<4>().0.iter().any(|p| p[3] > 0));
    }

    #[test]
    fn polygon_labels_use_an_inside_centroid_and_the_largest_component() {
        let triangle = geo::Polygon::new(
            geo::LineString::from(vec![(0.0, 0.0), (30.0, 0.0), (0.0, 30.0), (0.0, 0.0)]),
            Vec::new(),
        );
        let anchor = label_anchor(&triangle, 5.0, &mut 0, 100_000)
            .unwrap()
            .unwrap();
        assert!((anchor.x() - 10.0).abs() < 1e-9 && (anchor.y() - 10.0).abs() < 1e-9);
        let small = geo::Polygon::new(
            geo::LineString::from(vec![(80.0, 0.0), (90.0, 0.0), (80.0, 10.0), (80.0, 0.0)]),
            Vec::new(),
        );
        let multi = geo::Geometry::MultiPolygon(geo::MultiPolygon(vec![small, triangle.clone()]));
        assert_eq!(label_polygon(&multi), Some(&triangle));
        let hole = geo::Polygon::new(
            geo::LineString::from(vec![
                (0.0, 0.0),
                (30.0, 0.0),
                (30.0, 30.0),
                (0.0, 30.0),
                (0.0, 0.0),
            ]),
            vec![geo::LineString::from(vec![
                (10.0, 10.0),
                (20.0, 10.0),
                (20.0, 20.0),
                (10.0, 20.0),
                (10.0, 10.0),
            ])],
        );
        let anchor = label_anchor(&hole, 5.0, &mut 0, 100_000).unwrap().unwrap();
        assert!(hole.contains(&anchor));
    }

    #[test]
    fn many_small_labels_use_glyph_area_budget_and_polygon_labels_need_a_fit() {
        let command = |x| DrawCommand {
            feature_id: format!("label-{x}"),
            geometry: Geometry::Point(Some(Coordinate::xy(x, 32.0))),
            symbolizer: SymbolizerKind::Text,
            parameters: vec![
                StyleParameter::Label("Label".into()),
                StyleParameter::FontFamily("DejaVu Sans".into()),
                StyleParameter::Size(12.0),
            ],
        };
        let mut plan = RenderPlan {
            viewport: Viewport {
                width: 1280,
                height: 64,
                scale_denominator: 1.0,
            },
            commands: (0..20)
                .map(|i| command(f64::from(i) * 64.0 + 32.0))
                .collect(),
        };
        let limits = RasterLimits {
            max_pixel_operations: 100_000,
            ..RasterLimits::default()
        };
        let world = Envelope::new(0.0, 0.0, 1280.0, 64.0);
        assert!(rasterize(&plan, world, [0; 4], limits).is_ok());
        plan.commands = vec![command(64.0)];
        plan.commands[0].geometry = Geometry::Polygon(vec![vec![
            Coordinate::xy(62.0, 0.0),
            Coordinate::xy(66.0, 0.0),
            Coordinate::xy(66.0, 64.0),
            Coordinate::xy(62.0, 64.0),
            Coordinate::xy(62.0, 0.0),
        ]]);
        let hidden = rasterize(&plan, world, [0; 4], limits).unwrap();
        assert!(hidden.rgba.iter().all(|b| *b == 0));
        plan.commands[0]
            .parameters
            .push(StyleParameter::LabelGoodnessOfFit(0.0));
        let shown = rasterize(&plan, world, [0; 4], limits).unwrap();
        assert!(shown.rgba.as_chunks::<4>().0.iter().any(|p| p[3] > 0));
    }

    #[test]
    fn outline_labels_honor_size_unicode_and_a_bounded_budget() {
        let ink = |image: RasterImage| {
            image
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[3] > 0)
                .count()
        };
        let small = ink(image(12.0, vec![], RasterLimits::default()).unwrap());
        let large = ink(image(24.0, vec![], RasterLimits::default()).unwrap());
        assert!(small > 0 && large > small * 2);
        assert_eq!(
            image(
                12.0,
                vec![],
                RasterLimits {
                    max_pixel_operations: 100,
                    ..RasterLimits::default()
                }
            ),
            Err(RenderError::WorkLimit)
        );
    }

    #[test]
    fn halo_stays_behind_label_ink_and_displacement_moves_it_upward() {
        let baseline = image(18.0, vec![], RasterLimits::default()).unwrap();
        let halo = image(
            18.0,
            vec![
                StyleParameter::HaloRadius(2.0),
                StyleParameter::HaloColor(Color {
                    red: 255,
                    green: 0,
                    blue: 0,
                }),
                StyleParameter::TextDisplacementY(10.0),
            ],
            RasterLimits::default(),
        )
        .unwrap();
        let rows = |image: &RasterImage| {
            image
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .enumerate()
                .filter(|(_, p)| p[3] > 0)
                .map(|(i, _)| i / 128)
                .min()
                .unwrap()
        };
        assert!(rows(&halo) + 10 <= rows(&baseline));
        assert!(halo.rgba.as_chunks::<4>().0.contains(&[255, 0, 0, 255]));
        assert!(halo.rgba.as_chunks::<4>().0.contains(&[0, 0, 255, 255]));
    }
}
