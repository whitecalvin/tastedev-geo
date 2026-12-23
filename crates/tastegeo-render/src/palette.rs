//! Map images with at most 256 colours (PNG, GIF, TIFF) and TIFF images placed on the earth.

use super::{LimitedWriter, RasterImage, RenderError};
use std::collections::HashMap;
use std::io::{Cursor, Write as _};
use tastegeo_crs::CrsId;
use tastegeo_geometry::Envelope;
use tiff::encoder::{Compression, TiffEncoder, colortype};
use tiff::tags::{ExtraSamples, PhotometricInterpretation, SampleFormat, Tag};

type Rgba = [u8; 4];

/// At most 256 colours and, for every pixel, the index of its colour. Few colours are kept
/// exactly; otherwise the colours are divided at the median of the widest channel.
fn quantize(pixels: &[Rgba]) -> (Vec<Rgba>, Vec<u8>) {
    let shown = |pixel: &Rgba| if pixel[3] == 0 { [0; 4] } else { *pixel };
    let mut counts = HashMap::<Rgba, u64>::new();
    for pixel in pixels {
        *counts.entry(shown(pixel)).or_default() += 1;
    }
    let mut colours = counts.into_iter().collect::<Vec<_>>();
    colours.sort_unstable();
    let widest = |group: &[(Rgba, u64)]| {
        (0..4)
            .map(|channel| {
                let values = || group.iter().map(|(colour, _)| colour[channel]);
                let range = values().max().unwrap_or(0) - values().min().unwrap_or(0);
                (range, channel)
            })
            .max()
            .unwrap_or_default()
    };
    let mut groups = if colours.len() <= 256 {
        colours.into_iter().map(|one| vec![one]).collect()
    } else {
        vec![colours]
    };
    while groups.len() < 256 {
        let Some((index, (_, channel))) = groups
            .iter()
            .enumerate()
            .filter(|(_, group)| group.len() > 1)
            .map(|(index, group)| (index, widest(group)))
            .max_by_key(|(index, (range, _))| {
                (u64::from(*range) * groups[*index].len() as u64, *index)
            })
        else {
            break;
        };
        let mut group = groups.swap_remove(index);
        group.sort_unstable_by_key(|(colour, _)| (colour[channel], *colour));
        let half = group.iter().map(|(_, count)| count).sum::<u64>() / 2;
        let mut seen = 0;
        let middle = group
            .iter()
            .position(|(_, count)| {
                seen += count;
                seen > half
            })
            .unwrap_or(0)
            .clamp(1, group.len() - 1);
        let upper = group.split_off(middle);
        groups.push(group);
        groups.push(upper);
    }
    let mut palette = Vec::with_capacity(groups.len());
    let mut indices = HashMap::new();
    for group in &groups {
        let total = group.iter().map(|(_, count)| count).sum::<u64>().max(1);
        let average = |channel: usize| {
            let sum = group
                .iter()
                .map(|(colour, count)| u64::from(colour[channel]) * count)
                .sum::<u64>();
            u8::try_from((sum + total / 2) / total).unwrap_or(255)
        };
        let index = u8::try_from(palette.len()).unwrap_or(255);
        palette.push([average(0), average(1), average(2), average(3)]);
        indices.extend(group.iter().map(|(colour, _)| (*colour, index)));
    }
    let data = pixels.iter().map(|pixel| indices[&shown(pixel)]).collect();
    (palette, data)
}

fn checked_pixels(image: &RasterImage) -> Result<&[Rgba], RenderError> {
    let (pixels, rest) = image.rgba.as_chunks::<4>();
    if !rest.is_empty() || pixels.len() as u64 != u64::from(image.width) * u64::from(image.height) {
        return Err(RenderError::Encoding);
    }
    Ok(pixels)
}

/// A PNG with a palette of at most 256 colours.
///
/// # Errors
///
/// Returns an encoding or output-limit error.
pub fn encode_png8(image: &RasterImage, max_bytes: usize) -> Result<Vec<u8>, RenderError> {
    let (palette, data) = quantize(checked_pixels(image)?);
    let mut output = LimitedWriter::new(max_bytes);
    let result = (|| {
        let mut encoder = png::Encoder::new(&mut output, image.width, image.height);
        encoder.set_color(png::ColorType::Indexed);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_palette(
            palette
                .iter()
                .flat_map(|colour| [colour[0], colour[1], colour[2]])
                .collect::<Vec<_>>(),
        );
        encoder.set_trns(palette.iter().map(|colour| colour[3]).collect::<Vec<_>>());
        encoder.write_header()?.write_image_data(&data)
    })();
    if output.exceeded {
        return Err(RenderError::OutputLimit);
    }
    result.map_err(|_| RenderError::Encoding)?;
    Ok(output.data)
}

/// A GIF. Its pixels are opaque or, below half opacity, transparent.
///
/// # Errors
///
/// Returns an encoding or output-limit error.
pub fn encode_gif(image: &RasterImage, max_bytes: usize) -> Result<Vec<u8>, RenderError> {
    let side = |value: u32| u16::try_from(value).map_err(|_| RenderError::Encoding);
    let (width, height) = (side(image.width)?, side(image.height)?);
    let pixels = checked_pixels(image)?
        .iter()
        .map(|pixel| match pixel[3] {
            0..128 => [0; 4],
            _ => [pixel[0], pixel[1], pixel[2], 255],
        })
        .collect::<Vec<_>>();
    let (palette, data) = quantize(&pixels);
    let bits = (1..8_u8)
        .find(|bits| palette.len() <= 1 << bits)
        .unwrap_or(8);
    let mut out = b"GIF89a".to_vec();
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes());
    out.extend_from_slice(&[0xF0 | (bits - 1), 0, 0]);
    for index in 0..1_usize << bits {
        out.extend_from_slice(&palette.get(index).copied().unwrap_or_default()[..3]);
    }
    if let Some(index) = palette.iter().position(|colour| colour[3] == 0) {
        let index = u8::try_from(index).map_err(|_| RenderError::Encoding)?;
        out.extend_from_slice(&[0x21, 0xF9, 4, 1, 0, 0, index, 0]);
    }
    out.extend_from_slice(&[0x2C, 0, 0, 0, 0]);
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes());
    let code_size = bits.max(2);
    out.extend_from_slice(&[0, code_size]);
    let packed = weezl::encode::Encoder::new(weezl::BitOrder::Lsb, code_size)
        .encode(&data)
        .map_err(|_| RenderError::Encoding)?;
    for block in packed.chunks(255) {
        out.push(u8::try_from(block.len()).map_err(|_| RenderError::Encoding)?);
        out.extend_from_slice(block);
    }
    out.extend_from_slice(&[0, 0x3B]);
    bounded(out, max_bytes)
}

fn bounded(out: Vec<u8>, max_bytes: usize) -> Result<Vec<u8>, RenderError> {
    if out.len() > max_bytes {
        return Err(RenderError::OutputLimit);
    }
    Ok(out)
}

struct Indexed8;
impl colortype::ColorType for Indexed8 {
    type Inner = u8;
    const TIFF_VALUE: PhotometricInterpretation = PhotometricInterpretation::RGBPalette;
    const BITS_PER_SAMPLE: &'static [u16] = &[8];
    const SAMPLE_FORMAT: &'static [SampleFormat] = &[SampleFormat::Uint];

    fn horizontal_predict(row: &[u8], result: &mut Vec<u8>) {
        colortype::Gray8::horizontal_predict(row, result);
    }
}

/// A TIFF, with a palette of at most 256 colours when `indexed`, and with the tags that place
/// it on the earth when `place` gives the extent and CRS of the map.
///
/// # Errors
///
/// Returns an encoding or output-limit error.
pub fn encode_tiff(
    image: &RasterImage,
    indexed: bool,
    place: Option<(Envelope, CrsId)>,
    max_bytes: usize,
) -> Result<Vec<u8>, RenderError> {
    let pixels = checked_pixels(image)?;
    let mut output = Cursor::new(Vec::new());
    write_tiff(&mut output, image, pixels, indexed, place).map_err(|_| RenderError::Encoding)?;
    output.flush().map_err(|_| RenderError::Encoding)?;
    bounded(output.into_inner(), max_bytes)
}

fn write_tiff(
    output: &mut Cursor<Vec<u8>>,
    image: &RasterImage,
    pixels: &[Rgba],
    indexed: bool,
    place: Option<(Envelope, CrsId)>,
) -> tiff::TiffResult<()> {
    let mut encoder = TiffEncoder::new(output)?.with_compression(Compression::Lzw);
    macro_rules! image {
        ($colour:ty) => {{
            let mut tiff = encoder.new_image::<$colour>(image.width, image.height)?;
            if let Some((extent, crs)) = place {
                let scale = [
                    (extent.max_x - extent.min_x) / f64::from(image.width),
                    (extent.max_y - extent.min_y) / f64::from(image.height),
                    0.0,
                ];
                let tags = tiff.encoder();
                tags.write_tag(Tag::ModelPixelScaleTag, &scale[..])?;
                tags.write_tag(
                    Tag::ModelTiepointTag,
                    &[0.0, 0.0, 0.0, extent.min_x, extent.max_y, 0.0][..],
                )?;
                if let Some(keys) = geo_keys(crs) {
                    tags.write_tag(Tag::GeoKeyDirectoryTag, &keys[..])?;
                }
            }
            tiff
        }};
    }
    if indexed {
        let (palette, data) = quantize(pixels);
        let mut colour_map = vec![0_u16; 768];
        for (index, colour) in palette.iter().enumerate() {
            for channel in 0..3 {
                colour_map[channel * 256 + index] = u16::from(colour[channel]) * 257;
            }
        }
        let mut tiff = image!(Indexed8);
        tiff.encoder().write_tag(Tag::ColorMap, &colour_map[..])?;
        tiff.write_data(&data)
    } else if pixels.iter().all(|pixel| pixel[3] == 255) {
        let data = pixels
            .iter()
            .flat_map(|pixel| [pixel[0], pixel[1], pixel[2]])
            .collect::<Vec<_>>();
        image!(colortype::RGB8).write_data(&data)
    } else {
        let mut tiff = image!(colortype::RGBA8);
        tiff.extra_samples(&[ExtraSamples::UnassociatedAlpha])?;
        tiff.write_data(&image.rgba)
    }
}

/// `GeoTIFF` keys: the model type, the pixel meaning, and the code of the CRS.
fn geo_keys(crs: CrsId) -> Option<[u16; 16]> {
    let code = match crs {
        CrsId::Crs84 => 4326,
        CrsId::Epsg(code) => u16::try_from(code).ok()?,
        CrsId::UserDefinedTm(_) => return None,
    };
    let (model, key) = if crs.coordinate_unit() == Some(tastegeo_crs::CoordinateUnit::Degree) {
        (2, 2048)
    } else {
        (1, 3072)
    };
    Some([
        1, 1, 0, 3, 1024, 0, 1, model, 1025, 0, 1, 1, key, 0, 1, code,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gradient(side: u8) -> RasterImage {
        RasterImage {
            width: u32::from(side),
            height: u32::from(side),
            rgba: (0..side)
                .flat_map(|y| (0..side).flat_map(move |x| [x * 2, y * 2, 40, 255]))
                .collect(),
        }
    }

    #[test]
    fn few_colours_stay_exact_and_many_become_256_close_ones() {
        let few = [[1, 2, 3, 255], [9, 9, 9, 0], [1, 2, 3, 255]];
        let (palette, data) = quantize(&few);
        assert_eq!(palette.len(), 2);
        assert_eq!(palette[usize::from(data[0])], few[0]);
        assert_eq!(palette[usize::from(data[1])], [0; 4]);

        let image = gradient(100);
        let pixels = image.rgba.as_chunks::<4>().0;
        let (palette, data) = quantize(pixels);
        assert_eq!(palette.len(), 256);
        for (pixel, index) in pixels.iter().zip(data) {
            for (wanted, got) in pixel.iter().zip(palette[usize::from(index)]) {
                assert!(wanted.abs_diff(got) <= 16);
            }
        }
    }

    #[test]
    fn encodes_png8_gif_and_tiff_within_the_output_limit() {
        let image = gradient(40);
        let png = encode_png8(&image, 1 << 20).unwrap();
        let mut reader = png::Decoder::new(Cursor::new(&png)).read_info().unwrap();
        assert_eq!(reader.info().color_type, png::ColorType::Indexed);
        let mut data = vec![0; reader.output_buffer_size()];
        reader.next_frame(&mut data).unwrap();

        let gif = encode_gif(&image, 1 << 20).unwrap();
        assert!(gif.starts_with(b"GIF89a\x28\x00\x28\x00") && gif.ends_with(&[0, 0x3B]));

        for indexed in [false, true] {
            let place = Some((Envelope::new(10.0, 20.0, 50.0, 60.0), CrsId::Epsg(3857)));
            let tiff = encode_tiff(&image, indexed, place, 1 << 20).unwrap();
            let mut decoder = tiff::decoder::Decoder::new(Cursor::new(tiff)).unwrap();
            assert_eq!(decoder.dimensions().unwrap(), (40, 40));
            assert_eq!(
                decoder.get_tag_f64_vec(Tag::ModelTiepointTag).unwrap()[3..5],
                [10.0, 60.0]
            );
            assert_eq!(
                decoder.get_tag_u16_vec(Tag::GeoKeyDirectoryTag).unwrap()[15],
                3857
            );
        }
        assert!(matches!(
            encode_gif(&image, 10),
            Err(RenderError::OutputLimit)
        ));
    }
}
