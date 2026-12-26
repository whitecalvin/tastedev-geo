//! Raster formats beyond `GeoTIFF` that `GeoServer` data directories commonly use: Esri `ArcGrid`
//! ASCII (`.asc`) and world-file images (`.png`, `.jpg` or a plain `.tif` beside a `.pgw` /
//! `.jgw` / `.tfw` / `.wld`, or a `.meta` naming its corners). Each opens by decoding the file once into an in-memory `GeoTIFF` with the same
//! georeferencing, so every read, band and resampling path is the `GeoTIFF` store's own.
//!
//! The CRS comes from a sibling `.prj` (its EPSG authority) or else from the coverage's declared
//! CRS.

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use tastegeo_datastore_api::StoreError;
use tiff::encoder::{TiffEncoder, colortype};
use tiff::tags::Tag;

use crate::GeoTiffStore;

/// Opens a raster file by its extension: `.asc` as `ArcGrid`, `.png` / `.jpg` as a world image, and a
/// `.tif` as `GeoTIFF` (or a world image when it has no `GeoTIFF` georeferencing but a world file).
///
/// # Errors
///
/// Returns a backend or schema error for unreadable, ungeoreferenced or over-limit sources.
pub fn open_raster_file(
    path: impl Into<PathBuf>,
    coverage_name: impl Into<String>,
    max_source_bytes: usize,
    declared_crs: Option<tastegeo_crs::CrsId>,
) -> Result<GeoTiffStore, StoreError> {
    let path = path.into();
    let coverage_name = coverage_name.into();
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    match extension.as_str() {
        "asc" | "arc" | "grd" => {
            open_arc_grid(&path, coverage_name, max_source_bytes, declared_crs)
        }
        "png" | "jpg" | "jpeg" => {
            open_world_image(&path, coverage_name, max_source_bytes, declared_crs)
        }
        _ => match GeoTiffStore::open_declared(
            &path,
            coverage_name.clone(),
            max_source_bytes,
            declared_crs,
        ) {
            Err(StoreError::InvalidSchema) if world_file(&path).is_some() => {
                open_world_image(&path, coverage_name, max_source_bytes, declared_crs)
            }
            other => other,
        },
    }
}

/// Opens an immutable `ArcGrid` bundle and rejects later source/PRJ changes.
/// # Errors
/// Returns the original decoding, source identity or size-limit error.
pub fn open_arc_grid(
    path: &Path,
    name: String,
    limit: usize,
    crs: Option<tastegeo_crs::CrsId>,
) -> Result<GeoTiffStore, StoreError> {
    pinned_image(path, name, limit, crs, open_arc_grid_unbound)
}
/// Opens an immutable image/world-file/PRJ bundle.
/// # Errors
/// Returns the original decoding, source identity or size-limit error.
pub fn open_world_image(
    path: &Path,
    name: String,
    limit: usize,
    crs: Option<tastegeo_crs::CrsId>,
) -> Result<GeoTiffStore, StoreError> {
    pinned_image(path, name, limit, crs, open_world_image_unbound)
}
type ImageOpener =
    fn(&Path, String, usize, Option<tastegeo_crs::CrsId>) -> Result<GeoTiffStore, StoreError>;
fn pinned_image(
    path: &Path,
    name: String,
    limit: usize,
    crs: Option<tastegeo_crs::CrsId>,
    open: ImageOpener,
) -> Result<GeoTiffStore, StoreError> {
    if fs::metadata(path).map_err(|_| StoreError::Backend)?.len()
        > u64::try_from(limit).map_err(|_| StoreError::RasterLimitExceeded)?
    {
        return Err(StoreError::RasterLimitExceeded);
    }
    let mut optional = vec![path.with_extension("prj"), path.with_extension("PRJ")];
    #[cfg(windows)]
    optional.truncate(1);
    if let Some(world) = world_file(path) {
        optional.push(world);
    }
    let snapshot = tastegeo_datastore_api::local_source::LocalSourceSnapshot::capture(
        &[path.to_path_buf()],
        &optional,
    )?;
    let mut store = open(&snapshot.reader_path(path)?, name, limit, crs)?;
    store.local_source = Some(snapshot);
    Ok(store)
}

/// Esri `ArcGrid` ASCII: a header (`ncols`, `nrows`, `xllcorner`/`xllcenter`,
/// `yllcorner`/`yllcenter`, `cellsize`, optional `NODATA_value`) and rows of numbers, north first.
///
/// # Errors
///
/// Returns a schema error for a malformed header or value count, or a backend error when the
/// file cannot be read.
fn open_arc_grid_unbound(
    path: &Path,
    coverage_name: String,
    max_source_bytes: usize,
    declared_crs: Option<tastegeo_crs::CrsId>,
) -> Result<GeoTiffStore, StoreError> {
    let metadata = fs::metadata(path).map_err(|_| StoreError::Backend)?;
    if usize::try_from(metadata.len()).map_or(true, |length| length > max_source_bytes) {
        return Err(StoreError::Backend);
    }
    let text = fs::read_to_string(path).map_err(|_| StoreError::Backend)?;
    let mut tokens = text.split_ascii_whitespace().peekable();
    let mut header = std::collections::BTreeMap::new();
    while let Some(key) = tokens.peek().copied() {
        if !key.starts_with(|character: char| character.is_ascii_alphabetic()) {
            break;
        }
        tokens.next();
        let value = tokens
            .next()
            .and_then(|value| value.parse::<f64>().ok())
            .filter(|value| value.is_finite())
            .ok_or(StoreError::InvalidSchema)?;
        header.insert(key.to_ascii_lowercase(), value);
    }
    let whole = |key: &str| {
        header
            .get(key)
            .copied()
            .filter(|value| *value >= 1.0 && value.fract() == 0.0 && *value <= f64::from(u32::MAX))
            .and_then(|value| format!("{value:.0}").parse::<u32>().ok())
    };
    let (Some(columns), Some(rows), Some(cell)) = (
        whole("ncols"),
        whole("nrows"),
        header.get("cellsize").copied(),
    ) else {
        return Err(StoreError::InvalidSchema);
    };
    if cell <= 0.0 {
        return Err(StoreError::InvalidSchema);
    }
    let (min_x, min_y) = match (
        header.get("xllcorner"),
        header.get("yllcorner"),
        header.get("xllcenter"),
        header.get("yllcenter"),
    ) {
        (Some(x), Some(y), _, _) => (*x, *y),
        (_, _, Some(x), Some(y)) => (x - cell / 2.0, y - cell / 2.0),
        _ => return Err(StoreError::InvalidSchema),
    };
    let count = usize::try_from(u64::from(columns) * u64::from(rows))
        .map_err(|_| StoreError::InvalidSchema)?;
    if count.saturating_mul(4) > max_source_bytes {
        return Err(StoreError::Backend);
    }
    let mut values = Vec::with_capacity(count);
    for token in tokens {
        let value = token
            .parse::<f32>()
            .map_err(|_| StoreError::InvalidSchema)?;
        values.push(value);
        if values.len() > count {
            return Err(StoreError::InvalidSchema);
        }
    }
    if values.len() != count {
        return Err(StoreError::InvalidSchema);
    }
    let crs = sibling_crs(path)
        .or(declared_crs)
        .ok_or(StoreError::InvalidSchema)?;
    let geo = Georeference {
        min_x,
        max_y: min_y + f64::from(rows) * cell,
        pixel_x: cell,
        pixel_y: cell,
        rotation_x: 0.0,
        rotation_y: 0.0,
        crs,
    };
    let no_data = header.get("nodata_value").copied();
    let bytes = encode::<colortype::Gray32Float>(columns, rows, &values, &geo, no_data)?;
    GeoTiffStore::open_memory(bytes, coverage_name, max_source_bytes)
}

/// A world-file image: an 8-bit PNG (palette and 16-bit samples are reduced to 8 bits), a JPEG or a
/// plain TIFF, georeferenced by the six lines of its world file (including rotation) or by the
/// corners in its `.meta`.
///
/// # Errors
///
/// Returns a schema error without a usable world file or CRS, or a backend error for an
/// unreadable or over-limit image.
fn open_world_image_unbound(
    path: &Path,
    coverage_name: String,
    max_source_bytes: usize,
    declared_crs: Option<tastegeo_crs::CrsId>,
) -> Result<GeoTiffStore, StoreError> {
    let world = world_file(path).ok_or(StoreError::InvalidSchema)?;
    let metadata = fs::metadata(path).map_err(|_| StoreError::Backend)?;
    if usize::try_from(metadata.len()).map_or(true, |length| length > max_source_bytes) {
        return Err(StoreError::Backend);
    }
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let (width, height, samples, data) = match extension.as_str() {
        "png" => decode_png(path, max_source_bytes)?,
        "jpg" | "jpeg" => decode_jpeg(path, max_source_bytes)?,
        _ => decode_plain_tiff(path, max_source_bytes)?,
    };
    let text = fs::read_to_string(&world).map_err(|_| StoreError::Backend)?;
    let lines = if crate::has_extension(&world, &["meta"]) {
        meta_lines(&text, width, height)
            .ok_or(StoreError::InvalidSchema)?
            .to_vec()
    } else {
        text.split_ascii_whitespace()
            .map(str::parse::<f64>)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| StoreError::InvalidSchema)?
    };
    // Lines: x pixel size, y rotation, x rotation, y pixel size, x and y of the upper-left centre.
    let [size_x, rotation_y, rotation_x, size_y, centre_x, centre_y] = lines[..] else {
        return Err(StoreError::InvalidSchema);
    };
    if lines.iter().any(|value| !value.is_finite())
        || size_x * size_y - rotation_x * rotation_y == 0.0
    {
        return Err(StoreError::InvalidSchema);
    }
    let crs = sibling_crs(path)
        .or(declared_crs)
        .ok_or(StoreError::InvalidSchema)?;
    // The world file names the centre of the upper-left pixel.
    let geo = Georeference {
        min_x: centre_x - size_x.midpoint(rotation_x),
        max_y: centre_y - size_y.midpoint(rotation_y),
        pixel_x: size_x,
        pixel_y: -size_y,
        rotation_x,
        rotation_y,
        crs,
    };
    let bytes = match samples {
        1 => encode::<colortype::Gray8>(width, height, &data, &geo, None)?,
        3 => encode::<colortype::RGB8>(width, height, &data, &geo, None)?,
        4 => encode::<colortype::RGBA8>(width, height, &data, &geo, None)?,
        _ => return Err(StoreError::InvalidSchema),
    };
    GeoTiffStore::open_memory(bytes, coverage_name, max_source_bytes)
}

struct Georeference {
    min_x: f64,
    max_y: f64,
    pixel_x: f64,
    pixel_y: f64,
    rotation_x: f64,
    rotation_y: f64,
    crs: tastegeo_crs::CrsId,
}

fn encode<C>(
    width: u32,
    height: u32,
    data: &[C::Inner],
    geo: &Georeference,
    no_data: Option<f64>,
) -> Result<Vec<u8>, StoreError>
where
    C: colortype::ColorType,
    [C::Inner]: tiff::encoder::TiffValue,
{
    let tastegeo_crs::CrsId::Epsg(code) = geo.crs else {
        return Err(StoreError::InvalidSchema);
    };
    let code = u16::try_from(code).map_err(|_| StoreError::InvalidSchema)?;
    let mut buffer = Cursor::new(Vec::new());
    {
        let mut encoder = TiffEncoder::new(&mut buffer).map_err(|_| StoreError::Backend)?;
        let mut image = encoder
            .new_image::<C>(width, height)
            .map_err(|_| StoreError::Backend)?;
        let tags = image.encoder();
        if geo.rotation_x != 0.0
            || geo.rotation_y != 0.0
            || geo.pixel_x <= 0.0
            || geo.pixel_y <= 0.0
        {
            tags.write_tag(
                Tag::ModelTransformationTag,
                &[
                    geo.pixel_x,
                    geo.rotation_x,
                    0.0,
                    geo.min_x,
                    geo.rotation_y,
                    -geo.pixel_y,
                    0.0,
                    geo.max_y,
                    0.0,
                    0.0,
                    1.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    1.0,
                ][..],
            )
            .map_err(|_| StoreError::Backend)?;
        } else {
            tags.write_tag(
                Tag::ModelPixelScaleTag,
                &[geo.pixel_x, geo.pixel_y, 0.0][..],
            )
            .map_err(|_| StoreError::Backend)?;
            tags.write_tag(
                Tag::ModelTiepointTag,
                &[0.0, 0.0, 0.0, geo.min_x, geo.max_y, 0.0][..],
            )
            .map_err(|_| StoreError::Backend)?;
        }
        // GeoKeyDirectory: version 1.1.0, one key — the projected (3072) or geographic (2048) EPSG code.
        let key = if code == 4326 || (4000..5000).contains(&code) {
            2048
        } else {
            3072
        };
        tags.write_tag(
            Tag::GeoKeyDirectoryTag,
            &[1_u16, 1, 0, 1, key, 0, 1, code][..],
        )
        .map_err(|_| StoreError::Backend)?;
        if let Some(no_data) = no_data {
            tags.write_tag(Tag::Unknown(42113), no_data.to_string().as_str())
                .map_err(|_| StoreError::Backend)?;
        }
        image.write_data(data).map_err(|_| StoreError::Backend)?;
    }
    Ok(buffer.into_inner())
}

fn decode_png(
    path: &Path,
    max_source_bytes: usize,
) -> Result<(u32, u32, usize, Vec<u8>), StoreError> {
    let file = fs::File::open(path).map_err(|_| StoreError::Backend)?;
    let mut decoder = png::Decoder::new(std::io::BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|_| StoreError::Backend)?;
    let size = reader.output_buffer_size();
    if size > max_source_bytes {
        return Err(StoreError::Backend);
    }
    let mut buffer = vec![0; size];
    let frame = reader
        .next_frame(&mut buffer)
        .map_err(|_| StoreError::Backend)?;
    buffer.truncate(frame.buffer_size());
    let (samples, data) = match frame.color_type {
        png::ColorType::Grayscale => (1, buffer),
        png::ColorType::Rgb => (3, buffer),
        png::ColorType::Rgba => (4, buffer),
        // Gray + alpha becomes RGBA so the alpha band keeps its meaning.
        png::ColorType::GrayscaleAlpha => (
            4,
            buffer
                .as_chunks::<2>()
                .0
                .iter()
                .flat_map(|&[gray, alpha]| [gray, gray, gray, alpha])
                .collect(),
        ),
        png::ColorType::Indexed => return Err(StoreError::InvalidSchema),
    };
    Ok((frame.width, frame.height, samples, data))
}

/// A baseline or progressive JPEG as 8-bit gray or RGB (CMYK and YCCK come out as RGB).
fn decode_jpeg(
    path: &Path,
    max_source_bytes: usize,
) -> Result<(u32, u32, usize, Vec<u8>), StoreError> {
    let bytes = fs::read(path).map_err(|_| StoreError::Backend)?;
    let mut decoder = zune_jpeg::JpegDecoder::new(Cursor::new(&bytes));
    decoder
        .decode_headers()
        .map_err(|_| StoreError::InvalidSchema)?;
    let info = decoder.info().ok_or(StoreError::InvalidSchema)?;
    let (width, height) = (usize::from(info.width), usize::from(info.height));
    if width == 0
        || height == 0
        || width.saturating_mul(height).saturating_mul(3) > max_source_bytes
    {
        return Err(StoreError::Backend);
    }
    let pixels = decoder.decode().map_err(|_| StoreError::InvalidSchema)?;
    let samples = pixels.len() / (width * height);
    if !matches!(samples, 1 | 3) || pixels.len() != samples * width * height {
        return Err(StoreError::InvalidSchema);
    }
    Ok((
        u32::from(info.width),
        u32::from(info.height),
        samples,
        pixels,
    ))
}

fn decode_plain_tiff(
    path: &Path,
    max_source_bytes: usize,
) -> Result<(u32, u32, usize, Vec<u8>), StoreError> {
    let file = fs::File::open(path).map_err(|_| StoreError::Backend)?;
    let mut decoder = tiff::decoder::Decoder::new(std::io::BufReader::new(file))
        .map_err(|_| StoreError::Backend)?
        .with_limits(crate::decoder_limits(max_source_bytes));
    let (width, height) = decoder.dimensions().map_err(|_| StoreError::Backend)?;
    let samples = match decoder.colortype().map_err(|_| StoreError::Backend)? {
        tiff::ColorType::Gray(8) => 1,
        tiff::ColorType::RGB(8) => 3,
        tiff::ColorType::RGBA(8) => 4,
        _ => return Err(StoreError::InvalidSchema),
    };
    let tiff::decoder::DecodingResult::U8(data) =
        decoder.read_image().map_err(|_| StoreError::Backend)?
    else {
        return Err(StoreError::InvalidSchema);
    };
    Ok((width, height, samples, data))
}

/// The world file lines equal to the lower-left (`Origin`) and upper-right (`Corner`) longitude and
/// latitude of a `.meta` file, which `GeoServer` reads for a world image too.
fn meta_lines(text: &str, width: u32, height: u32) -> Option<[f64; 6]> {
    let value = |key: &str| {
        text.lines()
            .filter_map(|line| line.split_once('='))
            .find(|(name, _)| name.trim().eq_ignore_ascii_case(key))
            .and_then(|(_, value)| value.trim().parse::<f64>().ok())
    };
    let (min_x, min_y) = (value("Origin Longitude")?, value("Origin Latitude")?);
    let (max_x, max_y) = (value("Corner Longitude")?, value("Corner Latitude")?);
    if min_x >= max_x || min_y >= max_y {
        return None;
    }
    let size_x = (max_x - min_x) / f64::from(width);
    let size_y = (max_y - min_y) / f64::from(height);
    Some([
        size_x,
        0.0,
        0.0,
        -size_y,
        min_x + size_x / 2.0,
        max_y - size_y / 2.0,
    ])
}

/// `name.pgw` / `name.pngw` / `name.jgw` / `name.jpgw` / `name.tfw` / `name.tifw` / `name.wld`, or
/// else `name.meta`, beside the image, any case.
fn world_file(path: &Path) -> Option<PathBuf> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    let candidates: &[&str] = match extension.as_str() {
        "png" => &["pgw", "pngw", "wld", "meta"],
        "jpg" | "jpeg" => &["jgw", "jpgw", "jpegw", "wld", "meta"],
        "tif" | "tiff" => &["tfw", "tifw", "tiffw", "wld", "meta"],
        _ => &["wld"],
    };
    candidates
        .iter()
        .flat_map(|candidate| [candidate.to_string(), candidate.to_ascii_uppercase()])
        .map(|candidate| path.with_extension(candidate))
        .find(|candidate| candidate.is_file())
}

/// EPSG code of a sibling `.prj` (the last `AUTHORITY["EPSG","…"]`, i.e. the outermost CRS).
fn sibling_crs(path: &Path) -> Option<tastegeo_crs::CrsId> {
    let text = ["prj", "PRJ"]
        .iter()
        .find_map(|extension| fs::read_to_string(path.with_extension(extension)).ok())?;
    let marker = "AUTHORITY[\"EPSG\",\"";
    let start = text.rfind(marker)? + marker.len();
    let code = text[start..].split('"').next()?.parse::<u32>().ok()?;
    Some(tastegeo_crs::CrsId::Epsg(code))
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::TryStreamExt;
    use tastegeo_datastore_api::{QueryContext, RasterQuery, RasterStore, ResamplingMethod};

    async fn read_all(store: &GeoTiffStore) -> Vec<u8> {
        let schema = store
            .coverage_schema(&QueryContext::new("t", 0), "grid")
            .await
            .unwrap();
        let query = RasterQuery {
            coverage_name: "grid".into(),
            envelope: schema.envelope,
            crs: schema.crs,
            width: schema.width,
            height: schema.height,
            bands: (0..schema.bands.len()).collect(),
            resampling: ResamplingMethod::Nearest,
        };
        store
            .query_raster(&QueryContext::new("t", 0).with_max_pixels(1_000_000), query)
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap()
            .into_iter()
            .flat_map(|chunk| chunk.data)
            .collect()
    }

    #[tokio::test]
    async fn arc_grid_opens_with_georeferencing_no_data_and_values() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("grid.asc");
        fs::write(
            &path,
            "ncols 3\nnrows 2\nxllcorner 100\nyllcorner 200\ncellsize 10\nNODATA_value -9999\n1 2 3\n4 -9999 6\n",
        )
        .unwrap();
        fs::write(directory.path().join("grid.prj"), "PROJCS[\"Korea 2000\",GEOGCS[\"GRS 80\",AUTHORITY[\"EPSG\",\"4737\"]],AUTHORITY[\"EPSG\",\"5186\"]]").unwrap();
        let store = open_raster_file(&path, "grid", 1 << 20, None).unwrap();
        let schema = store
            .coverage_schema(&QueryContext::new("t", 0), "grid")
            .await
            .unwrap();
        assert_eq!(
            schema.crs,
            tastegeo_crs::CrsId::Epsg(5186),
            "outermost .prj authority"
        );
        assert_eq!((schema.width, schema.height), (3, 2));
        assert_eq!(
            schema.envelope,
            tastegeo_geometry::Envelope::new(100.0, 200.0, 130.0, 220.0)
        );
        assert_eq!(schema.bands[0].no_data, Some(-9999.0));
        let values = read_all(&store)
            .await
            .as_chunks::<4>()
            .0
            .iter()
            .map(|bytes| f32::from_le_bytes(*bytes))
            .collect::<Vec<_>>();
        assert_eq!(values, [1.0, 2.0, 3.0, 4.0, -9999.0, 6.0]);

        fs::write(
            &path,
            "ncols 3\nnrows 2\nxllcenter 105\nyllcenter 205\ncellsize 10\n1 2 3 4 5\n",
        )
        .unwrap();
        assert!(
            open_raster_file(&path, "grid", 1 << 20, None).is_err(),
            "too few values"
        );
        fs::write(
            &path,
            "ncols 1\nnrows 1\nxllcenter 105\nyllcenter 205\ncellsize 10\n7\n",
        )
        .unwrap();
        fs::remove_file(directory.path().join("grid.prj")).unwrap();
        assert!(
            open_raster_file(&path, "grid", 1 << 20, None).is_err(),
            "no CRS"
        );
        let store = open_raster_file(
            &path,
            "grid",
            1 << 20,
            Some(tastegeo_crs::CrsId::Epsg(4326)),
        )
        .unwrap();
        let schema = store
            .coverage_schema(&QueryContext::new("t", 0), "grid")
            .await
            .unwrap();
        assert_eq!(
            schema.envelope,
            tastegeo_geometry::Envelope::new(100.0, 200.0, 110.0, 210.0),
            "cell centres"
        );
    }

    #[tokio::test]
    async fn world_image_png_opens_from_its_world_file() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("grid.png");
        {
            let file = fs::File::create(&path).unwrap();
            let mut encoder = png::Encoder::new(file, 2, 1);
            encoder.set_color(png::ColorType::Rgb);
            encoder.set_depth(png::BitDepth::Eight);
            encoder
                .write_header()
                .unwrap()
                .write_image_data(&[255, 0, 0, 0, 0, 255])
                .unwrap();
        }
        assert!(
            open_raster_file(
                &path,
                "grid",
                1 << 20,
                Some(tastegeo_crs::CrsId::Epsg(4326))
            )
            .is_err(),
            "no world file"
        );
        fs::write(
            directory.path().join("grid.pgw"),
            "0.5\n0\n0\n-0.5\n10.25\n20.75\n",
        )
        .unwrap();
        let store = open_raster_file(
            &path,
            "grid",
            1 << 20,
            Some(tastegeo_crs::CrsId::Epsg(4326)),
        )
        .unwrap();
        let schema = store
            .coverage_schema(&QueryContext::new("t", 0), "grid")
            .await
            .unwrap();
        assert_eq!(
            schema.envelope,
            tastegeo_geometry::Envelope::new(10.0, 20.5, 11.0, 21.0)
        );
        assert_eq!(schema.bands.len(), 3);
        let data = read_all(&store).await;
        assert_eq!(data.len(), 6);
        assert!(data.contains(&255));
        fs::write(
            directory.path().join("grid.pgw"),
            "0.5\n0.1\n0\n-0.5\n10.25\n20.75\n",
        )
        .unwrap();
        assert!(
            store
                .coverage_schema(&QueryContext::new("changed-world", 0), "grid")
                .await
                .is_err()
        );
        let rotated = open_raster_file(
            &path,
            "grid",
            1 << 20,
            Some(tastegeo_crs::CrsId::Epsg(4326)),
        )
        .unwrap();
        let schema = rotated
            .coverage_schema(&QueryContext::new("rotated-world", 0), "grid")
            .await
            .unwrap();
        assert!((schema.envelope.min_y - 20.45).abs() < 1.0e-12);
        assert!((schema.envelope.max_y - 21.15).abs() < 1.0e-12);
        assert_eq!(read_all(&rotated).await.len(), 6);
    }

    #[tokio::test]
    async fn mosaic_of_png_granules_opens_from_their_world_files() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        for (name, x, color) in [("m_0", 10.5, [255, 0, 0]), ("m_1", 12.5, [0, 255, 0])] {
            let file = fs::File::create(root.join(format!("{name}.png"))).unwrap();
            let mut encoder = png::Encoder::new(file, 2, 1);
            encoder.set_color(png::ColorType::Rgb);
            encoder.set_depth(png::BitDepth::Eight);
            encoder
                .write_header()
                .unwrap()
                .write_image_data(&color.repeat(2))
                .unwrap();
            let world = format!("1\n0\n0\n-1\n{x}\n20.5\n");
            fs::write(root.join(format!("{name}.pgw")), world).unwrap();
            fs::write(
                root.join(format!("{name}.prj")),
                "GEOGCS[\"WGS 84\",AUTHORITY[\"EPSG\",\"4326\"]]",
            )
            .unwrap();
        }
        let mosaic = crate::ImageMosaicStore::open(root, "grid", 4096, 2).unwrap();
        let context = QueryContext::new("t", 0).with_max_pixels(1_000);
        let schema = mosaic.coverage_schema(&context, "grid").await.unwrap();
        assert_eq!(
            schema.envelope,
            tastegeo_geometry::Envelope::new(10.0, 20.0, 14.0, 21.0)
        );
        assert_eq!((schema.width, schema.height, schema.bands.len()), (4, 1, 3));
        let query = RasterQuery {
            coverage_name: "grid".into(),
            envelope: schema.envelope,
            crs: schema.crs,
            width: 4,
            height: 1,
            bands: vec![0],
            resampling: ResamplingMethod::Nearest,
        };
        let mut red = [0_u8; 4];
        for chunk in mosaic
            .query_raster(&context, query)
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap()
        {
            let start = usize::try_from(chunk.x).unwrap();
            red[start..start + chunk.data.len()].copy_from_slice(&chunk.data);
        }
        assert_eq!(red, [255, 255, 0, 0]);

        assert_eq!(crate::mosaic_granules(root).unwrap().len(), 2);
        fs::write(root.join("only.tif"), b"tiff").unwrap();
        assert_eq!(
            crate::mosaic_granules(root).unwrap(),
            [root.join("only.tif")],
            "images beside TIFF granules are previews"
        );
    }

    #[tokio::test]
    async fn world_image_jpeg_opens_from_its_world_file() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("photo.JPG");
        let pixels = [200_u8, 30, 30].repeat(16 * 8);
        let mut bytes = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 95)
            .encode(&pixels, 16, 8, image::ExtendedColorType::Rgb8)
            .unwrap();
        fs::write(&path, &bytes).unwrap();
        fs::write(
            directory.path().join("photo.jgw"),
            "1
0
0
-1
100.5
49.5
",
        )
        .unwrap();
        fs::write(
            directory.path().join("photo.prj"),
            "GEOGCS[\"WGS 84\",AUTHORITY[\"EPSG\",\"4326\"]]",
        )
        .unwrap();
        let store = open_raster_file(&path, "grid", 1 << 20, None).unwrap();
        let schema = store
            .coverage_schema(&QueryContext::new("t", 0), "grid")
            .await
            .unwrap();
        assert_eq!(schema.crs, tastegeo_crs::CrsId::Epsg(4326));
        assert_eq!(
            (schema.width, schema.height, schema.bands.len()),
            (16, 8, 3)
        );
        assert_eq!(
            schema.envelope,
            tastegeo_geometry::Envelope::new(100.0, 42.0, 116.0, 50.0)
        );
        let data = read_all(&store).await;
        assert_eq!(data.len(), 16 * 8 * 3);
        // Band by band; lossy, but every sample stays close to the encoded red.
        let (red, rest) = data.split_at(16 * 8);
        assert!(red.iter().all(|value| *value > 180), "{red:?}");
        assert!(rest.iter().all(|value| *value < 60), "{rest:?}");
        assert!(
            open_raster_file(&path, "grid", 100, None).is_err(),
            "decoded size over the limit"
        );
        // Without a world file, the corners in a `.meta` file place the image.
        fs::remove_file(directory.path().join("photo.jgw")).unwrap();
        let meta = |corner: &str| {
            let text = format!(
                "Layer Name = Map\r\nOrigin Longitude = -130\r\nOrigin Latitude = 20\r\nCorner Longitude = {corner}\r\nCorner Latitude = 54\r\n"
            );
            fs::write(directory.path().join("photo.meta"), text).unwrap();
        };
        meta("-62");
        let store = open_raster_file(&path, "grid", 1 << 20, None).unwrap();
        let schema = store
            .coverage_schema(&QueryContext::new("meta", 0), "grid")
            .await
            .unwrap();
        assert_eq!(
            schema.envelope,
            tastegeo_geometry::Envelope::new(-130.0, 20.0, -62.0, 54.0)
        );
        meta("-140");
        assert!(
            open_raster_file(&path, "grid", 1 << 20, None).is_err(),
            "corners the wrong way round"
        );
        fs::write(&path, b"not a jpeg").unwrap();
        assert!(open_raster_file(&path, "grid", 1 << 20, None).is_err());
    }
}
