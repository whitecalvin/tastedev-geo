//! Integer-metric, monochrome legend labels, separate from map label placement.
use crate::{RasterImage, RenderError};

/// Paints a bounded default logical-font legend label.
///
/// # Errors
/// Returns an error for invalid text, font size or output limits.
pub fn legend_label(
    text: &str,
    size: u32,
    max_pixels: u64,
    antialias: bool,
) -> Result<RasterImage, RenderError> {
    if text.len() > 4096 || size == 0 || size > 256 {
        return Err(RenderError::InvalidLabel);
    }
    let library = freetype::Library::init().map_err(|_| RenderError::InvalidLabel)?;
    let face = library
        .new_memory_face2(
            include_bytes!("../../../resources/fonts/noto-sans-cjk/NotoSansCJK-Regular.ttc")
                .as_slice(),
            0,
        )
        .map_err(|_| RenderError::InvalidLabel)?;
    face.set_pixel_sizes(0, size)
        .map_err(|_| RenderError::InvalidLabel)?;
    let metrics = face.size_metrics().ok_or(RenderError::InvalidLabel)?;
    let ascent = i64::from((metrics.ascender + 63) / 64);
    let descent = i64::from((-metrics.descender + 63) / 64);
    let height = u32::try_from(ascent + descent).map_err(|_| RenderError::InvalidLabel)?;
    let flags = freetype::face::LoadFlag::NO_HINTING | freetype::face::LoadFlag::NO_BITMAP;
    let mut width = 0_i64;
    for ch in text.chars() {
        face.load_char(ch as usize, flags)
            .map_err(|_| RenderError::InvalidLabel)?;
        width += i64::from((face.glyph().advance().x + 32) / 64);
    }
    let width = u32::try_from(width.max(1)).map_err(|_| RenderError::PixelLimit)?;
    if u64::from(width) * u64::from(height) > max_pixels {
        return Err(RenderError::PixelLimit);
    }
    let mut rgba = vec![
        0;
        usize::try_from(u64::from(width) * u64::from(height) * 4)
            .map_err(|_| RenderError::PixelLimit)?
    ];
    let mut pen = 0_i64;
    for ch in text.chars() {
        face.load_char(ch as usize, flags)
            .map_err(|_| RenderError::InvalidLabel)?;
        let glyph = face.glyph();
        let advance = i64::from((glyph.advance().x + 32) / 64);
        face.load_char(
            ch as usize,
            if antialias {
                freetype::face::LoadFlag::DEFAULT
            } else {
                freetype::face::LoadFlag::DEFAULT | freetype::face::LoadFlag::TARGET_MONO
            },
        )
        .map_err(|_| RenderError::InvalidLabel)?;
        let glyph = face.glyph();
        glyph
            .render_glyph(if antialias {
                freetype::RenderMode::Normal
            } else {
                freetype::RenderMode::Mono
            })
            .map_err(|_| RenderError::InvalidLabel)?;
        let bitmap = glyph.bitmap();
        for y in 0..bitmap.rows() {
            for x in 0..bitmap.width() {
                let offset =
                    usize::try_from(y * bitmap.pitch().abs() + if antialias { x } else { x / 8 })
                        .map_err(|_| RenderError::InvalidLabel)?;
                let alpha = if antialias {
                    bitmap.buffer()[offset]
                } else if bitmap.buffer()[offset] & (0x80 >> (x % 8)) != 0 {
                    255
                } else {
                    0
                };
                if alpha == 0 {
                    continue;
                }
                let px = pen + i64::from(glyph.bitmap_left()) + i64::from(x);
                let py = ascent - i64::from(glyph.bitmap_top()) + i64::from(y);
                if px >= 0 && py >= 0 && px < i64::from(width) && py < i64::from(height) {
                    let i = usize::try_from((py * i64::from(width) + px) * 4)
                        .map_err(|_| RenderError::PixelLimit)?;
                    rgba[i + 3] = alpha;
                }
            }
        }
        pen += advance;
    }
    Ok(RasterImage {
        width,
        height,
        rgba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_font_metrics_and_antialias_modes() {
        let mono = legend_label("Countries", 12, 1000, false).unwrap();
        assert_eq!((mono.width, mono.height), (55, 18));
        assert!(
            mono.rgba
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| p[3] == 0 || p[3] == 255)
        );
        let gray = legend_label("values", 12, 1000, true).unwrap();
        assert_eq!((gray.width, gray.height), (36, 18));
        assert!(
            gray.rgba
                .as_chunks::<4>()
                .0
                .iter()
                .any(|p| p[3] > 0 && p[3] < 255)
        );
        assert!(legend_label("Countries", 12, 989, false).is_err());
        assert!(legend_label("label", 0, 1000, false).is_err());
        assert!(legend_label(&"x".repeat(4097), 12, 100_000, false).is_err());
    }
}
