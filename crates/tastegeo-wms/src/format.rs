//! The picture formats of maps, legends and exception images.

use super::{GetMapPlan, RequestContext, WmsError, required_parameter};
use tastegeo_render::{RasterImage, RenderError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapFormat {
    Png,
    Png8,
    Jpeg,
    Gif,
    Tiff,
    Tiff8,
    GeoTiff,
    GeoTiff8,
    /// JPEG where the picture is opaque, PNG where it is not.
    JpegPng,
    JpegPng8,
}

/// The names in the capabilities, in the order they are listed.
pub(super) const NAMES: [(&str, MapFormat); 10] = [
    ("image/png", MapFormat::Png),
    ("image/jpeg", MapFormat::Jpeg),
    ("image/png; mode=8bit", MapFormat::Png8),
    ("image/gif", MapFormat::Gif),
    ("image/tiff", MapFormat::Tiff),
    ("image/tiff8", MapFormat::Tiff8),
    ("image/geotiff", MapFormat::GeoTiff),
    ("image/geotiff8", MapFormat::GeoTiff8),
    ("image/vnd.jpeg-png", MapFormat::JpegPng),
    ("image/vnd.jpeg-png8", MapFormat::JpegPng8),
];

pub(super) fn parse(context: &RequestContext) -> Result<MapFormat, WmsError> {
    let wanted = required_parameter(context, "FORMAT")?
        .to_ascii_lowercase()
        .replace(' ', "");
    match wanted.as_str() {
        "image/jpg" => Ok(MapFormat::Jpeg),
        "image/png8" => Ok(MapFormat::Png8),
        _ => NAMES
            .iter()
            .find(|(name, _)| name.replace(' ', "") == wanted)
            .map(|(_, format)| *format)
            .ok_or(WmsError::InvalidParameter("FORMAT")),
    }
}

impl MapFormat {
    /// Encodes the picture; `map` gives the place of a `GeoTIFF`.
    pub(super) fn encode(
        self,
        image: &RasterImage,
        map: Option<&GetMapPlan>,
        quality: u8,
        background: [u8; 3],
        max_bytes: usize,
    ) -> Result<(&'static str, Vec<u8>), RenderError> {
        let transparent = || image.rgba.as_chunks::<4>().0.iter().any(|one| one[3] < 255);
        let place = map.map(|plan| (plan.bbox, plan.crs));
        match self {
            Self::JpegPng if transparent() => Self::Png,
            Self::JpegPng8 if transparent() => Self::Png8,
            Self::JpegPng | Self::JpegPng8 => Self::Jpeg,
            format => format,
        }
        .encode_simple(image, place, quality, background, max_bytes)
    }

    fn encode_simple(
        self,
        image: &RasterImage,
        place: Option<(tastegeo_geometry::Envelope, tastegeo_crs::CrsId)>,
        quality: u8,
        background: [u8; 3],
        max_bytes: usize,
    ) -> Result<(&'static str, Vec<u8>), RenderError> {
        use tastegeo_render::{encode_gif, encode_jpeg, encode_png, encode_png8, encode_tiff};
        Ok(match self {
            Self::Png => ("image/png", encode_png(image, max_bytes)?),
            Self::Png8 => ("image/png; mode=8bit", encode_png8(image, max_bytes)?),
            Self::Gif => ("image/gif", encode_gif(image, max_bytes)?),
            Self::Tiff => ("image/tiff", encode_tiff(image, false, None, max_bytes)?),
            Self::Tiff8 => ("image/tiff8", encode_tiff(image, true, None, max_bytes)?),
            Self::GeoTiff => (
                "image/geotiff",
                encode_tiff(image, false, place, max_bytes)?,
            ),
            Self::GeoTiff8 => (
                "image/geotiff8",
                encode_tiff(image, true, place, max_bytes)?,
            ),
            Self::Jpeg | Self::JpegPng | Self::JpegPng8 => (
                "image/jpeg",
                encode_jpeg(image, quality, background, max_bytes)?,
            ),
        })
    }
}
