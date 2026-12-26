#![doc = "Bounded read-only `GeoTIFF` and local `COG` raster data-store adapter."]
#![forbid(unsafe_code)]

mod affine;
mod geokeys;
mod http_range;
mod mosaic_index;
mod palette_reader;
mod window;
mod world;

pub use world::{open_arc_grid, open_raster_file, open_world_image};

pub use http_range::{CogAuthorization, CogHttpPolicy};

use std::sync::Arc;
use std::{
    collections::BTreeSet,
    fs,
    fs::File,
    io::{Read, Seek},
    path::{Path, PathBuf},
};

use async_trait::async_trait;
use futures_util::{TryStreamExt, stream};
use tastegeo_datastore_api::{
    Capabilities, Capability, CoverageSchema, QueryContext, RasterBand, RasterChunk,
    RasterDataType, RasterQuery, RasterStore, RasterStream, ResamplingMethod, StoreError,
};
use tastegeo_geometry::Envelope;
use tiff::{
    ColorType,
    decoder::{Decoder, DecodingResult, Limits},
    tags::Tag,
};

pub const COMPONENT: &str = "store_geotiff";

pub use tastegeo_datastore_api::local_source::MAX_PINNED_BYTES;

/// More than any TIFF compression reaches (deflate stops near 1 032:1).
const MAX_COMPRESSION_RATIO: u64 = 2_000;

#[derive(Clone, Debug)]
pub struct GeoTiffStore {
    source: Source,
    schema: CoverageSchema,
    band_count: usize,
    overviews: Vec<Overview>,
    max_source_bytes: usize,
    local_source: Option<tastegeo_datastore_api::local_source::LocalSourceSnapshot>,
    transform: Option<affine::Affine>,
    palette: Option<Vec<[u8; 4]>>,
}

#[derive(Clone, Debug)]
pub struct ImageMosaicStore {
    schema: CoverageSchema,
    tiles: Vec<GeoTiffStore>,
    /// Time and elevation of each tile, from the `GeoServer` indexer configuration.
    granules: Vec<Granule>,
    has_time: bool,
    has_elevation: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct Granule {
    time: Option<chrono::DateTime<chrono::Utc>>,
    elevation: Option<f64>,
}

/// A requested dimension value: the default, listed values, or an inclusive range.
enum Selection<T> {
    Default,
    Values(Vec<T>),
    Range(T, T),
}

fn selection<T>(
    requested: Option<&String>,
    parse: impl Fn(&str) -> Option<T>,
) -> Result<Selection<T>, StoreError> {
    let Some(text) = requested.map(|text| text.trim()) else {
        return Ok(Selection::Default);
    };
    if text.is_empty() || text.eq_ignore_ascii_case("current") {
        return Ok(Selection::Default);
    }
    if text.contains('/') {
        // start/end or start/end/period; the period is not needed to pick granules.
        let parts = text.split('/').collect::<Vec<_>>();
        if !(2..=3).contains(&parts.len()) {
            return Err(StoreError::InvalidQuery);
        }
        let start = parse(parts[0]).ok_or(StoreError::InvalidQuery)?;
        let end = parse(parts[1]).ok_or(StoreError::InvalidQuery)?;
        return Ok(Selection::Range(start, end));
    }
    text.split(',')
        .map(|part| parse(part).ok_or(StoreError::InvalidQuery))
        .collect::<Result<Vec<_>, _>>()
        .map(Selection::Values)
}

impl ImageMosaicStore {
    /// Opens a bounded directory of compatible georeferenced tiles: TIFF, or PNG / JPEG with world
    /// files. PNG and JPEG tiles are decoded in memory, `max_source_bytes` for all of them together.
    ///
    /// # Errors
    ///
    /// Returns a schema/backend error for an empty or oversized directory, unsafe entries,
    /// incompatible CRS/bands/resolution, or invalid tile metadata.
    #[allow(clippy::too_many_lines)]
    pub fn open(
        directory: impl Into<PathBuf>,
        coverage_name: impl Into<String>,
        max_source_bytes: usize,
        max_tiles: usize,
    ) -> Result<Self, StoreError> {
        if max_tiles == 0 {
            return Err(StoreError::InvalidSchema);
        }
        let directory = directory
            .into()
            .canonicalize()
            .map_err(|_| StoreError::Backend)?;
        if !directory.is_dir() {
            return Err(StoreError::InvalidSchema);
        }
        let paths = mosaic_granules(&directory).map_err(|_| StoreError::Backend)?;
        if paths.is_empty() || paths.len() > max_tiles {
            return Err(StoreError::InvalidSchema);
        }
        let coverage_name = coverage_name.into();
        let indexer = mosaic_index::read_indexer(&directory)?;
        let mut granules = Vec::with_capacity(paths.len());
        let mut kept = Vec::with_capacity(paths.len());
        for path in paths {
            let file_name = path
                .file_name()
                .and_then(std::ffi::OsStr::to_str)
                .ok_or(StoreError::InvalidSchema)?;
            let mut granule = Granule::default();
            if let Some(indexer) = &indexer {
                let Some((time, elevation)) = indexer.granule(file_name)? else {
                    continue;
                };
                granule.time = time;
                granule.elevation = elevation;
            }
            granules.push(granule);
            kept.push(path);
        }
        if kept.is_empty() {
            return Err(StoreError::InvalidSchema);
        }
        let paths = kept;
        let mut image_bytes = max_source_bytes;
        let mut tiles = paths
            .into_iter()
            .map(|path| {
                if has_extension(&path, &["tif", "tiff"]) {
                    return GeoTiffStore::open(path, coverage_name.clone(), max_source_bytes);
                }
                let tile = open_world_image(&path, coverage_name.clone(), image_bytes, None)?;
                let decoded = u64::from(tile.schema.width) * u64::from(tile.schema.height);
                image_bytes = usize::try_from(decoded)
                    .ok()
                    .and_then(|pixels| pixels.checked_mul(tile.schema.bands.len()))
                    .and_then(|bytes| image_bytes.checked_sub(bytes))
                    .ok_or(StoreError::RasterLimitExceeded)?;
                Ok(tile)
            })
            .collect::<Result<Vec<_>, _>>()?;
        // Older granules first, so where they overlap the newest is drawn last, on top.
        let mut order = (0..tiles.len()).collect::<Vec<_>>();
        order.sort_by_key(|index| granules[*index].time);
        let mut sorted_tiles = Vec::with_capacity(tiles.len());
        let mut sorted_granules = Vec::with_capacity(tiles.len());
        for index in order {
            sorted_tiles.push(tiles[index].clone());
            sorted_granules.push(granules[index]);
        }
        tiles = sorted_tiles;
        let granules = sorted_granules;
        let mut schema = tiles[0].schema.clone();
        let resolution_x = envelope_width(schema.envelope) / f64::from(schema.width);
        let resolution_y = envelope_height(schema.envelope) / f64::from(schema.height);
        for tile in tiles.iter().skip(1) {
            let tile_schema = &tile.schema;
            let tile_resolution_x =
                envelope_width(tile_schema.envelope) / f64::from(tile_schema.width);
            let tile_resolution_y =
                envelope_height(tile_schema.envelope) / f64::from(tile_schema.height);
            if tile_schema.crs != schema.crs
                || tile_schema.bands != schema.bands
                || !relative_eq(resolution_x, tile_resolution_x)
                || !relative_eq(resolution_y, tile_resolution_y)
            {
                return Err(StoreError::InvalidSchema);
            }
            schema.envelope.min_x = schema.envelope.min_x.min(tile_schema.envelope.min_x);
            schema.envelope.min_y = schema.envelope.min_y.min(tile_schema.envelope.min_y);
            schema.envelope.max_x = schema.envelope.max_x.max(tile_schema.envelope.max_x);
            schema.envelope.max_y = schema.envelope.max_y.max(tile_schema.envelope.max_y);
        }
        schema.width = rounded_dimension(envelope_width(schema.envelope), resolution_x)?;
        schema.height = rounded_dimension(envelope_height(schema.envelope), resolution_y)?;
        schema.validate()?;
        tiles.shrink_to_fit();
        let has_time = indexer
            .as_ref()
            .is_some_and(|indexer| indexer.time.is_some());
        let has_elevation = indexer
            .as_ref()
            .is_some_and(|indexer| indexer.elevation.is_some());
        Ok(Self {
            schema,
            tiles,
            granules,
            has_time,
            has_elevation,
        })
    }

    fn times(&self) -> Vec<chrono::DateTime<chrono::Utc>> {
        let mut times = self
            .granules
            .iter()
            .filter_map(|granule| granule.time)
            .collect::<Vec<_>>();
        times.sort();
        times.dedup();
        times
    }

    fn elevations(&self) -> Vec<f64> {
        let mut elevations = self
            .granules
            .iter()
            .filter_map(|granule| granule.elevation)
            .collect::<Vec<_>>();
        elevations.sort_by(f64::total_cmp);
        elevations.dedup();
        elevations
    }

    /// Indexes of the tiles the request's `TIME` and `ELEVATION` select; without them, the
    /// newest time and the lowest elevation, as `GeoServer` defaults.
    fn selected_tiles(&self, context: &QueryContext) -> Result<Vec<usize>, StoreError> {
        let time = if self.has_time {
            match selection(context.dimensions.get("TIME"), |text| {
                mosaic_index::parse_instant(text, None)
            })? {
                Selection::Default => self
                    .times()
                    .last()
                    .copied()
                    .map(|latest| Selection::Values(vec![latest])),
                other => Some(other),
            }
        } else {
            None
        };
        let elevation = if self.has_elevation {
            match selection(context.dimensions.get("ELEVATION"), |text| {
                text.trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|value| value.is_finite())
            })? {
                Selection::Default => self
                    .elevations()
                    .first()
                    .copied()
                    .map(|lowest| Selection::Values(vec![lowest])),
                other => Some(other),
            }
        } else {
            None
        };
        Ok((0..self.tiles.len())
            .filter(|index| {
                let granule = self.granules[*index];
                let time_matches = match (&time, granule.time) {
                    (None, _) | (Some(Selection::Default), Some(_)) => true,
                    (Some(_), None) => false,
                    (Some(Selection::Values(values)), Some(value)) => values.contains(&value),
                    (Some(Selection::Range(start, end)), Some(value)) => {
                        *start <= value && value <= *end
                    }
                };
                let elevation_matches = match (&elevation, granule.elevation) {
                    (None, _) | (Some(Selection::Default), Some(_)) => true,
                    (Some(_), None) => false,
                    (Some(Selection::Values(values)), Some(value)) => {
                        values.iter().any(|wanted| (wanted - value).abs() <= 1e-9)
                    }
                    (Some(Selection::Range(low, high)), Some(value)) => {
                        *low <= value && value <= *high
                    }
                };
                time_matches && elevation_matches
            })
            .collect())
    }
}

fn has_extension(path: &Path, extensions: &[&str]) -> bool {
    path.extension()
        .and_then(|value| value.to_str())
        .is_some_and(|value| extensions.iter().any(|one| value.eq_ignore_ascii_case(one)))
}

/// The granule files of a mosaic directory by name: its TIFF files or, when it has none, its PNG
/// and JPEG files. An image beside TIFF granules is a preview, not a granule.
///
/// # Errors
///
/// Returns the error of listing the directory.
pub fn mosaic_granules(directory: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut paths = fs::read_dir(directory)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()?;
    paths.sort();
    let (tiffs, others): (Vec<_>, Vec<_>) = paths
        .into_iter()
        .partition(|path| has_extension(path, &["tif", "tiff"]));
    if !tiffs.is_empty() {
        return Ok(tiffs);
    }
    Ok(others
        .into_iter()
        .filter(|path| has_extension(path, &["png", "jpg", "jpeg"]))
        .collect())
}

fn relative_eq(left: f64, right: f64) -> bool {
    (left - right).abs() <= left.abs().max(right.abs()).max(1.0) * 1e-9
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn rounded_dimension(span: f64, resolution: f64) -> Result<u32, StoreError> {
    if !span.is_finite() || !resolution.is_finite() || span <= 0.0 || resolution <= 0.0 {
        return Err(StoreError::InvalidSchema);
    }
    let value = (span / resolution).round();
    if value < 1.0 || value > f64::from(u32::MAX) {
        return Err(StoreError::InvalidSchema);
    }
    Ok(value as u32)
}

fn envelope_width(envelope: Envelope) -> f64 {
    envelope.max_x - envelope.min_x
}

fn envelope_height(envelope: Envelope) -> f64 {
    envelope.max_y - envelope.min_y
}

#[derive(Clone, Debug)]
enum Source {
    Local(PathBuf),
    /// A `GeoTIFF` built in memory from another raster format (see `world`).
    Memory(Arc<[u8]>),
    Http {
        url: String,
        allowed_hosts: BTreeSet<String>,
        policy: CogHttpPolicy,
        allow_test_http_and_private: bool,
        identity: http_range::IdentityBinding,
    },
}

#[derive(Clone, Debug)]
struct MemoryBytes(Arc<[u8]>);

impl AsRef<[u8]> for MemoryBytes {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

trait ReadSeek: Read + Seek {}
impl<T: Read + Seek> ReadSeek for T {}

impl Source {
    fn open(&self, context: Option<QueryContext>) -> Result<Box<dyn ReadSeek + Send>, StoreError> {
        match self {
            Self::Local(path) => Ok(Box::new(File::open(path).map_err(|_| StoreError::Backend)?)),
            Self::Memory(bytes) => Ok(Box::new(std::io::Cursor::new(MemoryBytes(bytes.clone())))),
            Self::Http {
                url,
                allowed_hosts,
                policy,
                allow_test_http_and_private,
                identity,
            } => {
                #[cfg(test)]
                if *allow_test_http_and_private {
                    return Ok(Box::new(
                        http_range::HttpRangeReader::open_bound_for_test(
                            url,
                            allowed_hosts,
                            policy.clone(),
                            identity.clone(),
                            context,
                        )
                        .map_err(|_| StoreError::Backend)?,
                    ));
                }
                let _ = allow_test_http_and_private;
                Ok(Box::new(
                    http_range::HttpRangeReader::open(
                        url,
                        allowed_hosts,
                        policy.clone(),
                        identity.clone(),
                        context,
                    )
                    .map_err(|_| StoreError::Backend)?,
                ))
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Overview {
    image_index: usize,
    width: u32,
    height: u32,
}

impl GeoTiffStore {
    /// Opens one georeferenced TIFF and validates its core metadata without retaining a decoder.
    ///
    /// # Errors
    ///
    /// Returns a backend or schema error for unreadable, unsupported, ungeoreferenced, or
    /// over-limit source data.
    pub fn open(
        path: impl Into<PathBuf>,
        coverage_name: impl Into<String>,
        max_source_bytes: usize,
    ) -> Result<Self, StoreError> {
        Self::open_declared(path, coverage_name, max_source_bytes, None)
    }

    /// [`Self::open`] with the CRS the coverage declares, for a file whose own keys name none.
    pub(crate) fn open_declared(
        path: impl Into<PathBuf>,
        coverage_name: impl Into<String>,
        max_source_bytes: usize,
        declared: Option<tastegeo_crs::CrsId>,
    ) -> Result<Self, StoreError> {
        use tastegeo_datastore_api::local_source::LocalSourceSnapshot;
        let path = path.into();
        let length = fs::metadata(&path).map_err(|_| StoreError::Backend)?.len();
        let snapshot = LocalSourceSnapshot::for_reading(std::slice::from_ref(&path), &[])?;
        let mut store = Self::open_source(
            Source::Local(snapshot.reader_path(&path)?),
            coverage_name.into(),
            max_source_bytes,
            length.saturating_mul(MAX_COMPRESSION_RATIO),
            declared,
        )?;
        store.local_source = Some(snapshot);
        Ok(store)
    }

    /// Opens a `GeoTIFF` held in memory (built from `ArcGrid` or a world-file image).
    ///
    /// # Errors
    ///
    /// Returns a backend or schema error for unreadable or over-limit data.
    pub fn open_memory(
        bytes: Vec<u8>,
        coverage_name: impl Into<String>,
        max_source_bytes: usize,
    ) -> Result<Self, StoreError> {
        if bytes.len() > max_source_bytes {
            return Err(StoreError::Backend);
        }
        Self::open_source(
            Source::Memory(Arc::from(bytes)),
            coverage_name.into(),
            max_source_bytes,
            0,
            None,
        )
    }

    /// Opens an allowlisted HTTPS Cloud Optimized `GeoTIFF` through strict byte-range requests.
    /// Requires a strong `ETag`; metadata, later queries and clones retain that immutable revision.
    /// A changed source must be explicitly reopened instead of silently updating its schema.
    ///
    /// # Errors
    ///
    /// Returns a backend/schema error for unsafe URLs, forbidden DNS results, redirects,
    /// inconsistent ranges, unsupported TIFF metadata, or configured resource limits.
    pub fn open_cog(
        url: impl Into<String>,
        allowed_hosts: impl IntoIterator<Item = String>,
        coverage_name: impl Into<String>,
        max_source_bytes: usize,
        policy: CogHttpPolicy,
    ) -> Result<Self, StoreError> {
        let url = url.into();
        let url = url.strip_prefix("cog://").unwrap_or(&url).to_owned();
        Self::open_source(
            Source::Http {
                url,
                allowed_hosts: allowed_hosts
                    .into_iter()
                    .map(|host| host.to_ascii_lowercase())
                    .collect(),
                policy,
                allow_test_http_and_private: false,
                identity: http_range::IdentityBinding::default(),
            },
            coverage_name.into(),
            max_source_bytes,
            0,
            None,
        )
    }

    #[cfg(test)]
    fn open_cog_for_test(
        url: String,
        coverage_name: String,
        max_source_bytes: usize,
        policy: CogHttpPolicy,
    ) -> Result<Self, StoreError> {
        let host = reqwest::Url::parse(&url)
            .ok()
            .and_then(|url| url.host_str().map(str::to_owned))
            .ok_or(StoreError::Backend)?;
        Self::open_source(
            Source::Http {
                url,
                allowed_hosts: BTreeSet::from([host]),
                policy,
                allow_test_http_and_private: true,
                identity: http_range::IdentityBinding::default(),
            },
            coverage_name,
            max_source_bytes,
            0,
            None,
        )
    }

    #[allow(clippy::too_many_lines)]
    fn open_source(
        source: Source,
        coverage_name: String,
        max_source_bytes: usize,
        max_local_pixels: u64,
        declared: Option<tastegeo_crs::CrsId>,
    ) -> Result<Self, StoreError> {
        let mut decoder = Decoder::new(source.open(None)?)
            .map_err(|_| StoreError::Backend)?
            .with_limits(decoder_limits(max_source_bytes));
        let (width, height) = decoder.dimensions().map_err(|_| StoreError::Backend)?;
        let color_type = if decoder.get_tag_u32(Tag::PhotometricInterpretation).ok() == Some(3) {
            let bits = decoder
                .get_tag_u16_vec(Tag::BitsPerSample)
                .map_err(|_| StoreError::InvalidSchema)?;
            ColorType::Palette(
                u8::try_from(*bits.first().ok_or(StoreError::InvalidSchema)?)
                    .map_err(|_| StoreError::InvalidSchema)?,
            )
        } else {
            decoder.colortype().map_err(|_| StoreError::Backend)?
        };
        let sample_format = decoder
            .get_tag_u16_vec(Tag::SampleFormat)
            .ok()
            .and_then(|formats| formats.first().copied())
            .unwrap_or(1);
        let (band_count, data_type) = color_layout(color_type, sample_format)?;
        let keys = decoder
            .get_tag_u16_vec(Tag::GeoKeyDirectoryTag)
            .map_err(|_| StoreError::InvalidSchema)?;
        let crs = geokeys::crs(&mut decoder, &keys, declared)?;
        let anchor = geotiff_pixel_anchor(&keys)?;
        let transform = if let Ok(matrix) = decoder.get_tag_f64_vec(Tag::ModelTransformationTag) {
            Some(affine::Affine::from_matrix(&matrix, anchor)?)
        } else {
            None
        };
        let envelope = if let Some(transform) = transform {
            transform.envelope(width, height)
        } else {
            let scale = decoder
                .get_tag_f64_vec(Tag::ModelPixelScaleTag)
                .map_err(|_| StoreError::InvalidSchema)?;
            let tie = decoder
                .get_tag_f64_vec(Tag::ModelTiepointTag)
                .map_err(|_| StoreError::InvalidSchema)?;
            if scale.len() < 2
                || tie.len() < 6
                || scale[..2].iter().any(|v| !v.is_finite() || *v <= 0.0)
                || tie[..6].iter().any(|v| !v.is_finite())
            {
                return Err(StoreError::InvalidSchema);
            }
            let minimum_x = tie[3] - (tie[0] + anchor) * scale[0];
            let maximum_y = tie[4] + (tie[1] + anchor) * scale[1];
            Envelope::new(
                minimum_x,
                maximum_y - f64::from(height) * scale[1],
                minimum_x + f64::from(width) * scale[0],
                maximum_y,
            )
        };
        let palette = if let ColorType::Palette(bits) = color_type {
            let count = 1usize
                .checked_shl(u32::from(bits))
                .ok_or(StoreError::InvalidSchema)?;
            if count > 65536 {
                return Err(StoreError::InvalidSchema);
            }
            let colors = decoder
                .get_tag_u16_vec(Tag::ColorMap)
                .map_err(|_| StoreError::InvalidSchema)?;
            if colors.len() != count * 3 {
                return Err(StoreError::InvalidSchema);
            }
            Some(
                (0..count)
                    .map(|i| {
                        [
                            colors[i].to_be_bytes()[0],
                            colors[i + count].to_be_bytes()[0],
                            colors[i + 2 * count].to_be_bytes()[0],
                            255,
                        ]
                    })
                    .collect(),
            )
        } else {
            None
        };
        let no_data = decoder
            .get_tag_ascii_string(Tag::Unknown(42113))
            .ok()
            .and_then(|value| value.trim_matches(char::from(0)).parse::<f64>().ok())
            .filter(|value| value.is_finite());
        let schema = CoverageSchema {
            name: coverage_name,
            crs,
            envelope,
            width,
            height,
            bands: (0..band_count)
                .map(|index| RasterBand {
                    name: format!("band-{}", index + 1),
                    data_type,
                    no_data,
                })
                .collect(),
        };
        schema.validate()?;
        // Only the pixels a request needs are decoded, so a local image may be larger than the
        // decoding budget; one its file could never hold is a forged header.
        let pixel_bytes = u64::try_from(band_count * data_type.bytes_per_sample())
            .map_err(|_| StoreError::RasterLimitExceeded)?;
        let allowed = u64::try_from(max_source_bytes)
            .map_err(|_| StoreError::RasterLimitExceeded)?
            .max(max_local_pixels);
        if (u64::from(width) * u64::from(height))
            .checked_mul(pixel_bytes)
            .is_none_or(|bytes| bytes > allowed)
        {
            return Err(StoreError::RasterLimitExceeded);
        }
        let overviews = discover_overviews(&mut decoder, width, height, band_count, data_type)?;
        Ok(Self {
            source,
            schema,
            band_count,
            overviews,
            max_source_bytes,
            local_source: None,
            transform,
            palette,
        })
    }

    async fn validate_remote(&self, context: &QueryContext) -> Result<(), StoreError> {
        if let Some(source) = &self.local_source {
            source.verify_async(&context.cancellation).await?;
        }
        if matches!(self.source, Source::Http { .. }) {
            let source = self.source.clone();
            let owned_context = context.clone();
            let result =
                tokio::task::spawn_blocking(move || source.open(Some(owned_context)).map(drop))
                    .await
                    .map_err(|_| StoreError::Backend)?;
            cancelled(context)?;
            result?;
        }
        Ok(())
    }

    fn decode(
        &self,
        image_index: usize,
        context: &QueryContext,
        region: window::Region,
        requested: &[usize],
    ) -> Result<DecodingResult, StoreError> {
        let reader = self.source.open(Some(context.clone()))?;
        let reader: Box<dyn ReadSeek + Send> = if self.palette.is_some() {
            Box::new(palette_reader::IndexedReader::new(reader).map_err(|_| StoreError::Backend)?)
        } else {
            reader
        };
        let mut decoder = Decoder::new(reader)
            .map_err(|_| StoreError::Backend)?
            .with_limits(decoder_limits(self.max_source_bytes));
        decoder
            .seek_to_image(image_index)
            .map_err(|_| StoreError::Backend)?;
        window::decode(
            &mut decoder,
            region,
            self.band_count,
            requested,
            context,
            self.max_source_bytes,
        )
    }

    #[allow(clippy::too_many_lines)]
    fn window_chunks(
        &self,
        context: &QueryContext,
        query: &RasterQuery,
    ) -> Result<Vec<RasterChunk>, StoreError> {
        let overview = self.select_overview(query)?;
        if let Some(transform) = self.transform {
            return self.transformed_chunks(context, query, overview, transform);
        }
        let grid = if query.resampling == ResamplingMethod::NearestWarp {
            self.warp_grid_dimensions()
        } else {
            (overview.width, overview.height)
        };
        let region = window::Region::for_query(&self.schema, query, overview, grid)
            .fitting(self.pixel_bytes(), self.max_source_bytes);
        let (columns, rows) = region.kept();
        let step = f64::from(region.step);
        let decoded = self.decode(overview.image_index, context, region, &query.bands)?;
        let mut chunks = Vec::with_capacity(query.bands.len());
        for &band in &query.bands {
            let mut data = Vec::with_capacity(
                usize::try_from(u64::from(query.width) * u64::from(query.height))
                    .map_err(|_| StoreError::RasterLimitExceeded)?
                    * self.schema.bands[band].data_type.bytes_per_sample(),
            );
            let pixel_offset = if matches!(
                query.resampling,
                ResamplingMethod::NearestGrid | ResamplingMethod::NearestWarp
            ) {
                0.0
            } else {
                0.5
            };
            let (grid_width, grid_height) = grid;
            for output_y in 0..query.height {
                cancelled(context)?;
                for output_x in 0..query.width {
                    let world_x = query.envelope.min_x
                        + (f64::from(output_x) + pixel_offset) / f64::from(query.width)
                            * (query.envelope.max_x - query.envelope.min_x);
                    let world_y = query.envelope.max_y
                        - (f64::from(output_y) + pixel_offset) / f64::from(query.height)
                            * (query.envelope.max_y - query.envelope.min_y);
                    let grid_x = (world_x - self.schema.envelope.min_x)
                        / (self.schema.envelope.max_x - self.schema.envelope.min_x)
                        * f64::from(grid_width);
                    let grid_y = (self.schema.envelope.max_y - world_y)
                        / (self.schema.envelope.max_y - self.schema.envelope.min_y)
                        * f64::from(grid_height);
                    if matches!(
                        query.resampling,
                        ResamplingMethod::Bilinear | ResamplingMethod::Cubic
                    ) {
                        append_interpolated_sample(
                            &decoded,
                            columns,
                            rows,
                            self.band_count,
                            band,
                            (grid_x - f64::from(region.x) - 0.5) / step,
                            (grid_y - f64::from(region.y) - 0.5) / step,
                            self.schema.bands[band].no_data,
                            query.resampling,
                            &mut data,
                        )?;
                        continue;
                    }
                    let source_x = if query.resampling == ResamplingMethod::NearestWarp {
                        source_grid_index(grid_x, overview.width)?
                    } else {
                        source_index(grid_x, overview.width)?
                    };
                    let source_y = if query.resampling == ResamplingMethod::NearestWarp {
                        source_grid_index(grid_y, overview.height)?
                    } else {
                        source_index(grid_y, overview.height)?
                    };
                    let pixel = usize::try_from(
                        u64::from((source_y - region.y) / region.step) * u64::from(columns)
                            + u64::from((source_x - region.x) / region.step),
                    )
                    .map_err(|_| StoreError::RasterLimitExceeded)?;
                    let sample = pixel
                        .checked_mul(self.band_count)
                        .and_then(|offset| offset.checked_add(band))
                        .ok_or(StoreError::RasterLimitExceeded)?;
                    append_sample(&decoded, sample, &mut data)?;
                }
            }
            chunks.push(RasterChunk {
                x: 0,
                y: 0,
                width: query.width,
                height: query.height,
                band,
                data_type: self.schema.bands[band].data_type,
                data,
            });
        }
        Ok(chunks)
    }

    #[allow(
        clippy::too_many_lines,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    fn transformed_chunks(
        &self,
        context: &QueryContext,
        query: &RasterQuery,
        overview: Overview,
        transform: affine::Affine,
    ) -> Result<Vec<RasterChunk>, StoreError> {
        let sx = f64::from(overview.width) / f64::from(self.schema.width);
        let sy = f64::from(overview.height) / f64::from(self.schema.height);
        let q = query.envelope;
        let points = [
            [q.min_x, q.min_y],
            [q.min_x, q.max_y],
            [q.max_x, q.min_y],
            [q.max_x, q.max_y],
        ]
        .map(|[x, y]| {
            let p = transform.inverse(x, y);
            [p[0] * sx, p[1] * sy]
        });
        let x0 = (points
            .iter()
            .map(|p| p[0])
            .fold(f64::INFINITY, f64::min)
            .floor()
            - 3.0)
            .clamp(0.0, f64::from(overview.width - 1)) as u32;
        let y0 = (points
            .iter()
            .map(|p| p[1])
            .fold(f64::INFINITY, f64::min)
            .floor()
            - 3.0)
            .clamp(0.0, f64::from(overview.height - 1)) as u32;
        let x1 = (points
            .iter()
            .map(|p| p[0])
            .fold(f64::NEG_INFINITY, f64::max)
            .ceil()
            + 3.0)
            .clamp(f64::from(x0 + 1), f64::from(overview.width)) as u32;
        let y1 = (points
            .iter()
            .map(|p| p[1])
            .fold(f64::NEG_INFINITY, f64::max)
            .ceil()
            + 3.0)
            .clamp(f64::from(y0 + 1), f64::from(overview.height)) as u32;
        let region = window::Region {
            x: x0,
            y: y0,
            width: x1 - x0,
            height: y1 - y0,
            step: 1,
        }
        .fitting(self.pixel_bytes(), self.max_source_bytes);
        let (columns, rows) = region.kept();
        let step = f64::from(region.step);
        let decoded = self.decode(overview.image_index, context, region, &query.bands)?;
        let mut chunks = Vec::new();
        for &band in &query.bands {
            let dt = self.schema.bands[band].data_type;
            for y in 0..query.height {
                cancelled(context)?;
                let mut data = Vec::new();
                let mut run = 0;
                for x in 0..=query.width {
                    let offset = if matches!(
                        query.resampling,
                        ResamplingMethod::NearestGrid | ResamplingMethod::NearestWarp
                    ) {
                        0.0
                    } else {
                        0.5
                    };
                    let wx = q.min_x
                        + (f64::from(x) + offset) / f64::from(query.width) * (q.max_x - q.min_x);
                    let wy = q.max_y
                        - (f64::from(y) + offset) / f64::from(query.height) * (q.max_y - q.min_y);
                    let p = transform.inverse(wx, wy);
                    let (gx, gy) = (p[0] * sx, p[1] * sy);
                    let inside = x < query.width
                        && gx >= 0.0
                        && gy >= 0.0
                        && gx < f64::from(overview.width)
                        && gy < f64::from(overview.height);
                    if inside {
                        if data.is_empty() {
                            run = x;
                        }
                        if matches!(
                            query.resampling,
                            ResamplingMethod::Bilinear | ResamplingMethod::Cubic
                        ) {
                            append_interpolated_sample(
                                &decoded,
                                columns,
                                rows,
                                self.band_count,
                                band,
                                (gx - f64::from(region.x) - 0.5) / step,
                                (gy - f64::from(region.y) - 0.5) / step,
                                self.schema.bands[band].no_data,
                                query.resampling,
                                &mut data,
                            )?;
                        } else {
                            let pixel = usize::try_from(
                                u64::from((gy.floor() as u32 - region.y) / region.step)
                                    * u64::from(columns)
                                    + u64::from((gx.floor() as u32 - region.x) / region.step),
                            )
                            .map_err(|_| StoreError::RasterLimitExceeded)?;
                            append_sample(&decoded, pixel * self.band_count + band, &mut data)?;
                        }
                    } else if !data.is_empty() {
                        let width = x - run;
                        if let Some(previous) = chunks.last_mut().filter(|c: &&mut RasterChunk| {
                            c.band == band && c.x == run && c.width == width && c.y + c.height == y
                        }) {
                            previous.height += 1;
                            previous.data.append(&mut data);
                        } else {
                            chunks.push(RasterChunk {
                                x: run,
                                y,
                                width: x - run,
                                height: 1,
                                band,
                                data_type: dt,
                                data: std::mem::take(&mut data),
                            });
                        }
                    }
                }
            }
        }
        Ok(chunks)
    }

    fn pixel_bytes(&self) -> usize {
        self.band_count * self.schema.bands[0].data_type.bytes_per_sample()
    }

    fn select_overview(&self, query: &RasterQuery) -> Result<Overview, StoreError> {
        let fraction_x = (query.envelope.max_x - query.envelope.min_x)
            / (self.schema.envelope.max_x - self.schema.envelope.min_x);
        let fraction_y = (query.envelope.max_y - query.envelope.min_y)
            / (self.schema.envelope.max_y - self.schema.envelope.min_y);
        if !fraction_x.is_finite()
            || !fraction_y.is_finite()
            || fraction_x <= 0.0
            || fraction_y <= 0.0
        {
            return Err(StoreError::InvalidQuery);
        }
        if query.resampling == ResamplingMethod::NearestWarp {
            return Ok(self.overviews[0]);
        }
        Ok(self
            .overviews
            .iter()
            .rev()
            .copied()
            .find(|overview| {
                f64::from(overview.width) * fraction_x + 1.0e-9 >= f64::from(query.width)
                    && f64::from(overview.height) * fraction_y + 1.0e-9 >= f64::from(query.height)
            })
            .unwrap_or(self.overviews[0]))
    }

    fn warp_grid_dimensions(&self) -> (u32, u32) {
        let coarsest = self.overviews[self.overviews.len() - 1];
        let mut width = u64::from(coarsest.width);
        let mut height = u64::from(coarsest.height);
        for _ in 1..self.overviews.len() {
            width = width.saturating_mul(2);
            height = height.saturating_mul(2);
        }
        (
            u32::try_from(width)
                .unwrap_or(u32::MAX)
                .max(self.schema.width),
            u32::try_from(height)
                .unwrap_or(u32::MAX)
                .max(self.schema.height),
        )
    }
}

fn discover_overviews<R: Read + Seek>(
    decoder: &mut Decoder<R>,
    width: u32,
    height: u32,
    band_count: usize,
    data_type: RasterDataType,
) -> Result<Vec<Overview>, StoreError> {
    let mut overviews = vec![Overview {
        image_index: 0,
        width,
        height,
    }];
    while decoder.more_images() {
        if overviews.len() >= 64 {
            return Err(StoreError::RasterLimitExceeded);
        }
        decoder.next_image().map_err(|_| StoreError::Backend)?;
        let (overview_width, overview_height) =
            decoder.dimensions().map_err(|_| StoreError::Backend)?;
        let overview_format = decoder
            .get_tag_u16_vec(Tag::SampleFormat)
            .ok()
            .and_then(|formats| formats.first().copied())
            .unwrap_or(1);
        let (overview_bands, overview_type) = color_layout(
            decoder.colortype().map_err(|_| StoreError::Backend)?,
            overview_format,
        )?;
        if overview_width >= width
            || overview_height >= height
            || overview_width == 0
            || overview_height == 0
            || overview_bands != band_count
            || overview_type != data_type
            || overviews.last().is_some_and(|previous| {
                overview_width >= previous.width || overview_height >= previous.height
            })
        {
            return Err(StoreError::InvalidSchema);
        }
        overviews.push(Overview {
            image_index: overviews.len(),
            width: overview_width,
            height: overview_height,
        });
    }
    Ok(overviews)
}

#[async_trait]
impl RasterStore for GeoTiffStore {
    fn axis_aligned_grid(&self, _name: &str) -> bool {
        self.transform.is_none()
    }
    fn native_cell_bounds(&self, name: &str, x: f64, y: f64) -> Option<Envelope> {
        if name != self.schema.name {
            return None;
        }
        let transform = self.transform?;
        let p = transform.inverse(x, y);
        if p[0] < 0.0
            || p[1] < 0.0
            || p[0] >= f64::from(self.schema.width)
            || p[1] >= f64::from(self.schema.height)
        {
            return None;
        }
        let [gx, gy] = [p[0].floor(), p[1].floor()];
        let points = [
            [gx, gy],
            [gx + 1.0, gy],
            [gx, gy + 1.0],
            [gx + 1.0, gy + 1.0],
        ]
        .map(|p| transform.forward(p[0], p[1]));
        Some(Envelope::new(
            points.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min),
            points.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min),
            points
                .iter()
                .map(|p| p[0])
                .fold(f64::NEG_INFINITY, f64::max),
            points
                .iter()
                .map(|p| p[1])
                .fold(f64::NEG_INFINITY, f64::max),
        ))
    }
    fn indexed_palette(&self, name: &str) -> Option<Vec<[u8; 4]>> {
        (name == self.schema.name)
            .then(|| self.palette.clone())
            .flatten()
    }
    async fn coverage_overviews(
        &self,
        context: &QueryContext,
        name: &str,
    ) -> Result<Vec<[u32; 2]>, StoreError> {
        cancelled(context)?;
        self.validate_remote(context).await?;
        if name != self.schema.name {
            return Err(StoreError::TypeNotFound);
        }
        Ok(self
            .overviews
            .iter()
            .skip(1)
            .map(|o| [o.width, o.height])
            .collect())
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities::new([
            Capability::RasterWindow,
            Capability::BandSelection,
            Capability::Streaming,
            Capability::Cancellation,
        ])
    }

    async fn coverage_types(
        &self,
        context: &QueryContext,
    ) -> Result<Vec<CoverageSchema>, StoreError> {
        cancelled(context)?;
        self.validate_remote(context).await?;
        Ok(vec![self.schema.clone()])
    }

    async fn coverage_schema(
        &self,
        context: &QueryContext,
        name: &str,
    ) -> Result<CoverageSchema, StoreError> {
        cancelled(context)?;
        self.validate_remote(context).await?;
        (name == self.schema.name)
            .then(|| self.schema.clone())
            .ok_or(StoreError::TypeNotFound)
    }

    async fn query_raster(
        &self,
        context: &QueryContext,
        query: RasterQuery,
    ) -> Result<RasterStream, StoreError> {
        cancelled(context)?;
        self.validate_remote(context).await?;
        query.validate(&self.schema, context)?;
        if !matches!(
            query.resampling,
            ResamplingMethod::Nearest
                | ResamplingMethod::NearestGrid
                | ResamplingMethod::NearestWarp
                | ResamplingMethod::Bilinear
                | ResamplingMethod::Cubic
        ) || !raster_window_is_inside(&query, &self.schema)
        {
            return Err(StoreError::InvalidQuery);
        }
        // Reading and decoding block; they must not hold a thread that serves other requests.
        let store = self.clone();
        let owned_context = context.clone();
        let chunks =
            tokio::task::spawn_blocking(move || store.window_chunks(&owned_context, &query))
                .await
                .map_err(|_| StoreError::Backend)?
                .map_err(|error| {
                    if context.cancellation.is_cancelled() {
                        StoreError::Cancelled
                    } else {
                        error
                    }
                })?;
        cancelled(context)?;
        if let Some(source) = &self.local_source {
            source.verify_fast(&context.cancellation)?;
        }
        Ok(Box::pin(stream::iter(chunks.into_iter().map(Ok))))
    }
}

// Upper-left sampling can have a padded final cell edge with every sampled
// point still inside the TIFF (odd dimensions after integer decimation).
// Validate sampled points in that mode; other sampling modes retain the
// strict envelope boundary contract.
fn raster_window_is_inside(query: &RasterQuery, schema: &CoverageSchema) -> bool {
    let bounds = query.envelope;
    let source = schema.envelope;
    if query.resampling == ResamplingMethod::NearestGrid {
        let last_x = bounds.min_x
            + f64::from(query.width - 1) / f64::from(query.width) * (bounds.max_x - bounds.min_x);
        let last_y = bounds.max_y
            - f64::from(query.height - 1) / f64::from(query.height) * (bounds.max_y - bounds.min_y);
        bounds.min_x >= source.min_x
            && bounds.max_y <= source.max_y
            && last_x < source.max_x
            && last_y > source.min_y
    } else {
        bounds.min_x >= source.min_x
            && bounds.min_y >= source.min_y
            && bounds.max_x <= source.max_x
            && bounds.max_y <= source.max_y
    }
}

#[async_trait]
impl RasterStore for ImageMosaicStore {
    fn generated_alpha_band(&self, _coverage_name: &str) -> Option<String> {
        (self.schema.bands.len() == 3).then(|| "ALPHA_BAND".to_owned())
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities::new([
            Capability::RasterWindow,
            Capability::BandSelection,
            Capability::Streaming,
            Capability::Cancellation,
        ])
    }

    async fn coverage_types(
        &self,
        context: &QueryContext,
    ) -> Result<Vec<CoverageSchema>, StoreError> {
        cancelled(context)?;
        for tile in &self.tiles {
            tile.validate_remote(context).await?;
        }
        Ok(vec![self.schema.clone()])
    }

    async fn coverage_schema(
        &self,
        context: &QueryContext,
        name: &str,
    ) -> Result<CoverageSchema, StoreError> {
        cancelled(context)?;
        for tile in &self.tiles {
            tile.validate_remote(context).await?;
        }
        (name == self.schema.name)
            .then(|| self.schema.clone())
            .ok_or(StoreError::TypeNotFound)
    }

    async fn coverage_dimensions(
        &self,
        context: &QueryContext,
        name: &str,
    ) -> Result<Vec<tastegeo_datastore_api::RasterDimension>, StoreError> {
        cancelled(context)?;
        if name != self.schema.name {
            return Err(StoreError::TypeNotFound);
        }
        let mut dimensions = Vec::new();
        let times = self.times();
        if let Some(latest) = times.last() {
            dimensions.push(tastegeo_datastore_api::RasterDimension {
                name: "time".into(),
                units: "ISO8601".into(),
                unit_symbol: None,
                default_value: mosaic_index::format_instant(*latest),
                values: times
                    .iter()
                    .copied()
                    .map(mosaic_index::format_instant)
                    .collect(),
            });
        }
        let elevations = self.elevations();
        if let Some(lowest) = elevations.first() {
            dimensions.push(tastegeo_datastore_api::RasterDimension {
                name: "elevation".into(),
                units: "EPSG:5030".into(),
                unit_symbol: Some("m".into()),
                default_value: lowest.to_string(),
                values: elevations.iter().map(f64::to_string).collect(),
            });
        }
        Ok(dimensions)
    }

    async fn query_raster(
        &self,
        context: &QueryContext,
        query: RasterQuery,
    ) -> Result<RasterStream, StoreError> {
        cancelled(context)?;
        query.validate(&self.schema, context)?;
        let selected = self.selected_tiles(context)?;
        let pixel_width = envelope_width(query.envelope) / f64::from(query.width);
        let pixel_height = envelope_height(query.envelope) / f64::from(query.height);
        let mut chunks = Vec::new();
        let mut remaining_pixels = context.max_pixels;
        for tile in selected.iter().map(|index| &self.tiles[*index]) {
            let Some(intersection) = intersect_envelopes(query.envelope, tile.schema.envelope)
            else {
                continue;
            };
            // Each output pixel belongs to the tile holding its centre, so neighbouring tiles whose
            // edges fall inside a pixel neither overlap nor leave a gap.
            let x0 = pixel_edge(
                intersection.min_x - query.envelope.min_x,
                pixel_width,
                query.width,
            );
            let x1 = pixel_edge(
                intersection.max_x - query.envelope.min_x,
                pixel_width,
                query.width,
            );
            let y0 = pixel_edge(
                query.envelope.max_y - intersection.max_y,
                pixel_height,
                query.height,
            );
            let y1 = pixel_edge(
                query.envelope.max_y - intersection.min_y,
                pixel_height,
                query.height,
            );
            if x1 <= x0 || y1 <= y0 {
                continue;
            }
            // Bound retained output and aggregate decoding work across overlapping granules,
            // before allocating the next tile's output (the stream guard runs too late).
            remaining_pixels = remaining_pixels
                .checked_sub(u64::from(x1 - x0) * u64::from(y1 - y0))
                .ok_or(StoreError::RasterLimitExceeded)?;
            let subquery = RasterQuery {
                coverage_name: query.coverage_name.clone(),
                envelope: intersection,
                crs: query.crs,
                width: x1 - x0,
                height: y1 - y0,
                bands: query.bands.clone(),
                resampling: query.resampling,
            };
            let mut tile_chunks = tile
                .query_raster(context, subquery)
                .await?
                .try_collect::<Vec<_>>()
                .await?;
            for chunk in &mut tile_chunks {
                chunk.x = chunk
                    .x
                    .checked_add(x0)
                    .ok_or(StoreError::InvalidRasterChunk)?;
                chunk.y = chunk
                    .y
                    .checked_add(y0)
                    .ok_or(StoreError::InvalidRasterChunk)?;
                chunk.validate(&query)?;
            }
            chunks.extend(tile_chunks);
        }
        cancelled(context)?;
        Ok(Box::pin(stream::iter(chunks.into_iter().map(Ok))))
    }
}

fn intersect_envelopes(left: Envelope, right: Envelope) -> Option<Envelope> {
    let envelope = Envelope {
        min_x: left.min_x.max(right.min_x),
        min_y: left.min_y.max(right.min_y),
        max_x: left.max_x.min(right.max_x),
        max_y: left.max_y.min(right.max_y),
    };
    (envelope.min_x < envelope.max_x && envelope.min_y < envelope.max_y).then_some(envelope)
}

/// First output pixel whose centre lies at or after `offset` (a tile edge measured from the
/// query origin).
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn pixel_edge(offset: f64, resolution: f64, limit: u32) -> u32 {
    (offset / resolution - 0.5)
        .ceil()
        .clamp(0.0, f64::from(limit)) as u32
}

fn decoder_limits(max_source_bytes: usize) -> Limits {
    let mut limits = Limits::default();
    limits.decoding_buffer_size = max_source_bytes;
    limits.intermediate_buffer_size = max_source_bytes.min(128 * 1024 * 1024);
    limits.ifd_value_size = 1024 * 1024;
    limits
}

fn cancelled(context: &QueryContext) -> Result<(), StoreError> {
    if context.cancellation.is_cancelled() {
        Err(StoreError::Cancelled)
    } else {
        Ok(())
    }
}

fn color_layout(
    color: ColorType,
    sample_format: u16,
) -> Result<(usize, RasterDataType), StoreError> {
    let (samples, bits) = match color {
        ColorType::Gray(bits) | ColorType::Palette(bits) => (1, bits),
        ColorType::GrayA(bits) => (2, bits),
        ColorType::RGB(bits) | ColorType::YCbCr(bits) | ColorType::Lab(bits) => (3, bits),
        ColorType::RGBA(bits) | ColorType::CMYK(bits) => (4, bits),
        ColorType::CMYKA(bits) => (5, bits),
        ColorType::Multiband {
            bit_depth,
            num_samples,
        } => (usize::from(num_samples), bit_depth),
        _ => return Err(StoreError::UnsupportedCapability(Capability::RasterWindow)),
    };
    let data_type = match (bits, sample_format) {
        (8, 1) => RasterDataType::UInt8,
        (16, 1) => RasterDataType::UInt16,
        (16, 2) => RasterDataType::Int16,
        (32, 1) => RasterDataType::UInt32,
        (32, 2) => RasterDataType::Int32,
        (32, 3) => RasterDataType::Float32,
        (64, 3) => RasterDataType::Float64,
        _ => return Err(StoreError::UnsupportedCapability(Capability::RasterWindow)),
    };
    Ok((samples, data_type))
}

fn geotiff_crs(keys: &[u16]) -> Result<tastegeo_crs::CrsId, StoreError> {
    if keys.len() < 4 || keys[0] != 1 || keys[1] != 1 || keys.len() < 4 + usize::from(keys[3]) * 4 {
        return Err(StoreError::InvalidSchema);
    }
    for wanted in [3072, 2048] {
        for key in keys[4..]
            .as_chunks::<4>()
            .0
            .iter()
            .take(usize::from(keys[3]))
        {
            if key[0] == wanted && key[1] == 0 && key[2] == 1 {
                return Ok(tastegeo_crs::CrsId::Epsg(u32::from(key[3])));
            }
        }
    }
    Err(StoreError::InvalidSchema)
}

/// Called after the directory header and entry count have been validated by `geotiff_crs`.
fn geotiff_pixel_anchor(keys: &[u16]) -> Result<f64, StoreError> {
    for key in keys[4..]
        .as_chunks::<4>()
        .0
        .iter()
        .take(usize::from(keys[3]))
    {
        if key[0] == 1025 {
            return match (key[1], key[2], key[3]) {
                (0, 1, 1) => Ok(0.0),
                (0, 1, 2) => Ok(0.5),
                _ => Err(StoreError::InvalidSchema),
            };
        }
    }
    // GeoTIFF's default raster interpretation is PixelIsArea.
    Ok(0.0)
}

fn append_sample(
    decoded: &DecodingResult,
    index: usize,
    output: &mut Vec<u8>,
) -> Result<(), StoreError> {
    match decoded {
        DecodingResult::U8(values) => output.push(*values.get(index).ok_or(StoreError::Backend)?),
        DecodingResult::U16(values) => {
            output.extend_from_slice(&values.get(index).ok_or(StoreError::Backend)?.to_le_bytes());
        }
        DecodingResult::U32(values) => {
            output.extend_from_slice(&values.get(index).ok_or(StoreError::Backend)?.to_le_bytes());
        }
        DecodingResult::I16(values) => {
            output.extend_from_slice(&values.get(index).ok_or(StoreError::Backend)?.to_le_bytes());
        }
        DecodingResult::I32(values) => {
            output.extend_from_slice(&values.get(index).ok_or(StoreError::Backend)?.to_le_bytes());
        }
        DecodingResult::F32(values) => {
            output.extend_from_slice(&values.get(index).ok_or(StoreError::Backend)?.to_le_bytes());
        }
        DecodingResult::F64(values) => {
            output.extend_from_slice(&values.get(index).ok_or(StoreError::Backend)?.to_le_bytes());
        }
        _ => return Err(StoreError::UnsupportedCapability(Capability::RasterWindow)),
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn append_bilinear_sample(
    decoded: &DecodingResult,
    width: u32,
    height: u32,
    band_count: usize,
    band: usize,
    source_x: f64,
    source_y: f64,
    no_data: Option<f64>,
    output: &mut Vec<u8>,
) -> Result<(), StoreError> {
    let (x0, x1, x_weight) = bilinear_axis(source_x, width)?;
    let (y0, y1, y_weight) = bilinear_axis(source_y, height)?;
    let samples = [
        (x0, y0, (1.0 - x_weight) * (1.0 - y_weight)),
        (x1, y0, x_weight * (1.0 - y_weight)),
        (x0, y1, (1.0 - x_weight) * y_weight),
        (x1, y1, x_weight * y_weight),
    ];
    let mut weighted = 0.0;
    let mut total_weight = 0.0;
    for (x, y, weight) in samples {
        let index = usize::try_from(y)
            .ok()
            .and_then(|y| {
                usize::try_from(width)
                    .ok()
                    .and_then(|width| y.checked_mul(width))
            })
            .and_then(|offset| usize::try_from(x).ok().and_then(|x| offset.checked_add(x)))
            .and_then(|pixel| pixel.checked_mul(band_count))
            .and_then(|offset| offset.checked_add(band))
            .ok_or(StoreError::RasterLimitExceeded)?;
        let value = sample_as_f64(decoded, index)?;
        let is_no_data = no_data.is_some_and(|no_data| sample_matches_no_data(value, no_data));
        if value.is_finite() && !is_no_data && weight > 0.0 {
            weighted += value * weight;
            total_weight += weight;
        }
    }
    let value = if total_weight > 0.0 {
        weighted / total_weight
    } else {
        no_data.ok_or(StoreError::Backend)?
    };
    append_f64_as_decoded_type(decoded, value, output)
}

#[allow(clippy::too_many_arguments)]
fn append_interpolated_sample(
    decoded: &DecodingResult,
    width: u32,
    height: u32,
    band_count: usize,
    band: usize,
    source_x: f64,
    source_y: f64,
    no_data: Option<f64>,
    method: ResamplingMethod,
    output: &mut Vec<u8>,
) -> Result<(), StoreError> {
    match method {
        ResamplingMethod::Bilinear => append_bilinear_sample(
            decoded, width, height, band_count, band, source_x, source_y, no_data, output,
        ),
        ResamplingMethod::Cubic => append_cubic_sample(
            decoded, width, height, band_count, band, source_x, source_y, no_data, output,
        ),
        _ => Err(StoreError::InvalidQuery),
    }
}

#[allow(clippy::too_many_arguments)]
fn append_cubic_sample(
    decoded: &DecodingResult,
    width: u32,
    height: u32,
    band_count: usize,
    band: usize,
    source_x: f64,
    source_y: f64,
    no_data: Option<f64>,
    output: &mut Vec<u8>,
) -> Result<(), StoreError> {
    if !source_x.is_finite() || !source_y.is_finite() || width == 0 || height == 0 {
        return Err(StoreError::InvalidQuery);
    }
    let base_x = source_x.floor();
    let base_y = source_y.floor();
    let mut weighted = 0.0;
    let mut total_weight = 0.0;
    for y_offset in -1_i32..=2 {
        for x_offset in -1_i32..=2 {
            let unbounded_x = base_x + f64::from(x_offset);
            let unbounded_y = base_y + f64::from(y_offset);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let x = unbounded_x.clamp(0.0, f64::from(width - 1)) as u32;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let y = unbounded_y.clamp(0.0, f64::from(height - 1)) as u32;
            let weight =
                bicubic2_kernel(source_x - unbounded_x) * bicubic2_kernel(source_y - unbounded_y);
            let index = usize::try_from(y)
                .ok()
                .and_then(|y| {
                    usize::try_from(width)
                        .ok()
                        .and_then(|width| y.checked_mul(width))
                })
                .and_then(|offset| usize::try_from(x).ok().and_then(|x| offset.checked_add(x)))
                .and_then(|pixel| pixel.checked_mul(band_count))
                .and_then(|offset| offset.checked_add(band))
                .ok_or(StoreError::RasterLimitExceeded)?;
            let value = sample_as_f64(decoded, index)?;
            let is_no_data =
                no_data.is_some_and(|sentinel| sample_matches_no_data(value, sentinel));
            if value.is_finite() && !is_no_data {
                weighted += value * weight;
                total_weight += weight;
            }
        }
    }
    let value = if total_weight.abs() > f64::EPSILON {
        weighted / total_weight
    } else {
        no_data.ok_or(StoreError::Backend)?
    };
    append_f64_as_decoded_type(decoded, value, output)
}

fn bicubic2_kernel(value: f64) -> f64 {
    let value = value.abs();
    if value < 1.0 {
        ((value - 2.0) * value) * value + 1.0
    } else if value < 2.0 {
        ((-value + 5.0) * value - 8.0) * value + 4.0
    } else {
        0.0
    }
}

#[allow(clippy::float_cmp)]
fn sample_matches_no_data(value: f64, no_data: f64) -> bool {
    (no_data.is_nan() && value.is_nan()) || (!no_data.is_nan() && value == no_data)
}

fn bilinear_axis(value: f64, dimension: u32) -> Result<(u32, u32, f64), StoreError> {
    if !value.is_finite() || dimension == 0 {
        return Err(StoreError::InvalidQuery);
    }
    let maximum = f64::from(dimension - 1);
    let bounded = value.clamp(0.0, maximum);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let lower = bounded.floor() as u32;
    let upper = lower.saturating_add(1).min(dimension - 1);
    Ok((lower, upper, bounded - f64::from(lower)))
}

fn sample_as_f64(decoded: &DecodingResult, index: usize) -> Result<f64, StoreError> {
    match decoded {
        DecodingResult::U8(values) => values.get(index).copied().map(f64::from),
        DecodingResult::U16(values) => values.get(index).copied().map(f64::from),
        DecodingResult::U32(values) => values.get(index).copied().map(f64::from),
        DecodingResult::I16(values) => values.get(index).copied().map(f64::from),
        DecodingResult::I32(values) => values.get(index).copied().map(f64::from),
        DecodingResult::F32(values) => values.get(index).copied().map(f64::from),
        DecodingResult::F64(values) => values.get(index).copied(),
        _ => return Err(StoreError::UnsupportedCapability(Capability::RasterWindow)),
    }
    .ok_or(StoreError::Backend)
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn append_f64_as_decoded_type(
    decoded: &DecodingResult,
    value: f64,
    output: &mut Vec<u8>,
) -> Result<(), StoreError> {
    match decoded {
        DecodingResult::U8(_) => output.push(value.round().clamp(0.0, f64::from(u8::MAX)) as u8),
        DecodingResult::U16(_) => output.extend_from_slice(
            &(value.round().clamp(0.0, f64::from(u16::MAX)) as u16).to_le_bytes(),
        ),
        DecodingResult::U32(_) => output.extend_from_slice(
            &(value.round().clamp(0.0, f64::from(u32::MAX)) as u32).to_le_bytes(),
        ),
        DecodingResult::I16(_) => output.extend_from_slice(
            &(value
                .round()
                .clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16)
                .to_le_bytes(),
        ),
        DecodingResult::I32(_) => output.extend_from_slice(
            &(value
                .round()
                .clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32)
                .to_le_bytes(),
        ),
        DecodingResult::F32(_) => output.extend_from_slice(&(value as f32).to_le_bytes()),
        DecodingResult::F64(_) => output.extend_from_slice(&value.to_le_bytes()),
        _ => return Err(StoreError::UnsupportedCapability(Capability::RasterWindow)),
    }
    Ok(())
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn source_index(value: f64, dimension: u32) -> Result<u32, StoreError> {
    if !value.is_finite() || value < 0.0 || dimension == 0 {
        return Err(StoreError::InvalidQuery);
    }
    let nearest = value.round();
    let stable = if (value - nearest).abs() <= 1.0e-9 {
        nearest
    } else {
        value.floor()
    };
    Ok((stable as u32).min(dimension - 1))
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn source_grid_index(value: f64, dimension: u32) -> Result<u32, StoreError> {
    if !value.is_finite() || value < 0.0 || dimension == 0 {
        return Err(StoreError::InvalidQuery);
    }
    let nearest = value.round();
    let stable = if (value - nearest).abs() <= 1.0e-9 {
        nearest
    } else {
        value.ceil()
    };
    Ok((stable as u32).min(dimension - 1))
}

#[cfg(test)]
mod tests {
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
        thread,
        time::Duration,
    };

    use futures_util::{FutureExt, TryStreamExt};
    use tempfile::tempdir;
    use tiff::{
        encoder::{
            TiffEncoder,
            colortype::{Gray32Float, RGB8},
        },
        tags::Tag,
    };

    use super::*;

    #[test]
    fn component_identifier_is_stable() {
        assert_eq!(COMPONENT, "store_geotiff");
    }

    fn write_rgb_tile(path: &std::path::Path, min_x: f64, color: [u8; 3]) {
        let file = File::create(path).unwrap();
        let mut encoder = TiffEncoder::new(file).unwrap();
        let mut image = encoder.new_image::<RGB8>(1, 1).unwrap();
        image
            .encoder()
            .write_tag(Tag::ModelPixelScaleTag, &[1.0_f64, 1.0, 0.0][..])
            .unwrap();
        image
            .encoder()
            .write_tag(
                Tag::ModelTiepointTag,
                &[0.0_f64, 0.0, 0.0, min_x, 1.0, 0.0][..],
            )
            .unwrap();
        image
            .encoder()
            .write_tag(
                Tag::GeoKeyDirectoryTag,
                &[1_u16, 1, 0, 1, 2048, 0, 1, 4326][..],
            )
            .unwrap();
        image.write_data(&color).unwrap();
    }

    /// `GeoServer` `ImageMosaic` time and elevation from file names select the granules drawn.
    #[tokio::test]
    #[allow(clippy::too_many_lines)]
    async fn image_mosaic_time_and_elevation_select_granules() {
        let directory = tempdir().unwrap();
        let root = directory.path();
        for (name, color) in [
            ("sst_20081031T000000_0.tif", [10, 0, 0]),
            ("sst_20081101T000000_0.tif", [20, 0, 0]),
            ("sst_20081101T000000_100.tif", [30, 0, 0]),
        ] {
            write_rgb_tile(&root.join(name), 0.0, color);
        }
        std::fs::write(
            root.join("indexer.properties"),
            "# GeoServer indexer\nTimeAttribute=ingestion\nElevationAttribute=elevation\nSchema=*the_geom:Polygon,location:String,ingestion:java.util.Date,elevation:Double\nPropertyCollectors=TimestampFileNameExtractorSPI[timeregex](ingestion),DoubleFileNameExtractorSPI[elevationregex](elevation)\n",
        )
        .unwrap();
        std::fs::write(
            root.join("timeregex.properties"),
            "regex=[0-9]{8}T[0-9]{6},format=yyyyMMdd'T'HHmmss\n",
        )
        .unwrap();
        // A look-behind, as GeoServer examples write it.
        std::fs::write(
            root.join("elevationregex.properties"),
            "regex=(?<=T[0-9]{6}_)[0-9]+\n",
        )
        .unwrap();
        let store = ImageMosaicStore::open(root, "sst", 4096, 8).unwrap();
        let context = QueryContext::new("sst", 0).with_max_pixels(4);
        let dimensions = store.coverage_dimensions(&context, "sst").await.unwrap();
        assert_eq!(dimensions.len(), 2);
        assert_eq!(dimensions[0].name, "time");
        assert_eq!(
            dimensions[0].values,
            ["2008-10-31T00:00:00.000Z", "2008-11-01T00:00:00.000Z"]
        );
        assert_eq!(dimensions[0].default_value, "2008-11-01T00:00:00.000Z");
        assert_eq!(dimensions[1].name, "elevation");
        assert_eq!(dimensions[1].values, ["0", "100"]);
        assert_eq!(dimensions[1].default_value, "0");

        let red = |context: QueryContext| {
            let store = store.clone();
            async move {
                let query = RasterQuery {
                    coverage_name: "sst".into(),
                    envelope: store.schema.envelope,
                    crs: store.schema.crs,
                    width: 1,
                    height: 1,
                    bands: vec![0],
                    resampling: ResamplingMethod::Nearest,
                };
                store
                    .query_raster(&context, query)
                    .await
                    .map(TryStreamExt::try_collect::<Vec<_>>)
            }
        };
        let values = |context: QueryContext| {
            let red = &red;
            async move {
                red(context)
                    .await
                    .unwrap()
                    .await
                    .unwrap()
                    .iter()
                    .map(|chunk| chunk.data[0])
                    .collect::<Vec<_>>()
            }
        };
        // No TIME and ELEVATION: the newest time at the lowest elevation.
        assert_eq!(values(context.clone()).await, [20]);
        assert_eq!(
            values(context.clone().with_dimension("time", "2008-10-31")).await,
            [10]
        );
        assert_eq!(
            values(
                context
                    .clone()
                    .with_dimension("TIME", "2008-11-01T00:00:00.000Z")
                    .with_dimension("ELEVATION", "100")
            )
            .await,
            [30]
        );
        // A range keeps both times, older first so the newest is drawn on top.
        assert_eq!(
            values(
                context
                    .clone()
                    .with_dimension("TIME", "2008-10-01/2008-12-01/P1D")
            )
            .await,
            [10, 20]
        );
        assert_eq!(
            values(context.clone().with_dimension("TIME", "1999-01-01")).await,
            Vec::<u8>::new()
        );
        assert!(matches!(
            red(context.clone().with_dimension("TIME", "not a time")).await,
            Err(StoreError::InvalidQuery)
        ));

        // Without an indexer the mosaic has no dimensions and draws every granule.
        std::fs::remove_file(root.join("indexer.properties")).unwrap();
        let plain = ImageMosaicStore::open(root, "sst", 4096, 8).unwrap();
        assert_eq!(
            plain.coverage_dimensions(&context, "sst").await.unwrap(),
            Vec::new()
        );
    }

    /// A dBASE table with text, date and number columns, as `GeoServer` writes a mosaic index.
    fn write_dbf(path: &std::path::Path, fields: &[(&str, u8, u8)], rows: &[&[&str]]) {
        let record = 1 + fields
            .iter()
            .map(|field| usize::from(field.2))
            .sum::<usize>();
        let header = 32 + 32 * fields.len() + 1;
        let mut bytes = vec![3u8, 126, 10, 9];
        bytes.extend(u32::try_from(rows.len()).unwrap().to_le_bytes());
        bytes.extend(u16::try_from(header).unwrap().to_le_bytes());
        bytes.extend(u16::try_from(record).unwrap().to_le_bytes());
        bytes.resize(32, 0);
        for (name, kind, length) in fields {
            let mut descriptor = [0u8; 32];
            descriptor[..name.len()].copy_from_slice(name.as_bytes());
            descriptor[11] = *kind;
            descriptor[16] = *length;
            bytes.extend(descriptor);
        }
        bytes.push(0x0d);
        for row in rows {
            bytes.push(b' ');
            for ((_, _, length), value) in fields.iter().zip(row.iter()) {
                let mut cell = value.as_bytes().to_vec();
                cell.resize(usize::from(*length), b' ');
                bytes.extend(cell);
            }
        }
        bytes.push(0x1a);
        std::fs::write(path, bytes).unwrap();
    }

    /// Times and elevations kept in the mosaic's index table instead of file names.
    #[tokio::test]
    async fn image_mosaic_reads_time_and_elevation_from_its_index_table() {
        let directory = tempdir().unwrap();
        let root = directory.path();
        write_rgb_tile(&root.join("a.tif"), 0.0, [10, 0, 0]);
        write_rgb_tile(&root.join("b.tif"), 0.0, [20, 0, 0]);
        write_rgb_tile(&root.join("stray.tif"), 0.0, [99, 0, 0]);
        std::fs::write(
            root.join("indexer.properties"),
            "TimeAttribute=ingestion\nElevationAttribute=elevation\nSchema=*the_geom:Polygon,location:String,ingestion:java.util.Date,elevation:Double\n",
        )
        .unwrap();
        write_dbf(
            &root.join("sst.dbf"),
            &[
                ("location", b'C', 40),
                ("ingestion", b'D', 8),
                ("elevation", b'N', 10),
            ],
            &[
                &["a.tif", "20081031", "0"],
                &["sub/b.tif", "20081101", "100"],
            ],
        );
        let store = ImageMosaicStore::open(root, "sst", 4096, 8).unwrap();
        // The granule missing from the index is not part of the mosaic.
        assert_eq!(store.tiles.len(), 2);
        let context = QueryContext::new("sst", 0).with_max_pixels(4);
        let dimensions = store.coverage_dimensions(&context, "sst").await.unwrap();
        assert_eq!(
            dimensions[0].values,
            ["2008-10-31T00:00:00.000Z", "2008-11-01T00:00:00.000Z"]
        );
        assert_eq!(dimensions[1].values, ["0", "100"]);
        let query = RasterQuery {
            coverage_name: "sst".into(),
            envelope: store.schema.envelope,
            crs: store.schema.crs,
            width: 1,
            height: 1,
            bands: vec![0],
            resampling: ResamplingMethod::Nearest,
        };
        let red = |context: QueryContext| {
            let store = store.clone();
            let query = query.clone();
            async move {
                store
                    .query_raster(&context, query)
                    .await
                    .unwrap()
                    .try_collect::<Vec<_>>()
                    .await
                    .unwrap()
                    .iter()
                    .map(|chunk| chunk.data[0])
                    .collect::<Vec<_>>()
            }
        };
        assert_eq!(
            red(context.clone().with_dimension("TIME", "2008-10-31")).await,
            [10]
        );
        assert_eq!(
            red(context
                .clone()
                .with_dimension("TIME", "2008-11-01")
                .with_dimension("ELEVATION", "100"))
            .await,
            [20]
        );
    }

    #[tokio::test]
    async fn overlapping_mosaics_respect_aggregate_budget_and_concurrent_readers() {
        let directory = tempdir().unwrap();
        write_rgb_tile(&directory.path().join("a.tif"), 0.0, [255, 0, 0]);
        write_rgb_tile(&directory.path().join("b.tif"), 0.0, [0, 255, 0]);
        let store = Arc::new(ImageMosaicStore::open(directory.path(), "mosaic", 4096, 2).unwrap());
        let query = RasterQuery {
            coverage_name: "mosaic".into(),
            envelope: store.schema.envelope,
            crs: store.schema.crs,
            width: 1,
            height: 1,
            bands: vec![0],
            resampling: ResamplingMethod::Nearest,
        };
        assert!(matches!(
            store
                .query_raster(
                    &QueryContext::new("overlap-limit", 0).with_max_pixels(1),
                    query.clone()
                )
                .await,
            Err(StoreError::RasterLimitExceeded)
        ));
        let results = futures_util::future::join_all((0..4).map(|i| {
            let store = Arc::clone(&store);
            let query = query.clone();
            async move {
                store
                    .query_raster(
                        &QueryContext::new(format!("parallel-{i}"), 0).with_max_pixels(2),
                        query,
                    )
                    .await
                    .unwrap()
                    .try_collect::<Vec<_>>()
                    .await
                    .unwrap()
            }
        }))
        .await;
        for chunks in results {
            assert_eq!(
                chunks.iter().map(|c| c.data[0]).collect::<Vec<_>>(),
                vec![255, 0]
            );
        }
    }

    #[tokio::test]
    async fn image_mosaic_opens_bounded_tiles_and_offsets_query_chunks() {
        let directory = tempdir().unwrap();
        write_rgb_tile(&directory.path().join("a.tif"), 0.0, [255, 0, 0]);
        write_rgb_tile(&directory.path().join("b.tif"), 1.0, [0, 255, 0]);
        let store = ImageMosaicStore::open(directory.path(), "mosaic", 4096, 2).unwrap();
        assert_eq!(store.schema.envelope, Envelope::new(0.0, 0.0, 2.0, 1.0));
        assert_eq!((store.schema.width, store.schema.height), (2, 1));
        let query = RasterQuery {
            coverage_name: "mosaic".into(),
            envelope: store.schema.envelope,
            crs: store.schema.crs,
            width: 2,
            height: 1,
            bands: vec![0, 1, 2],
            resampling: ResamplingMethod::Nearest,
        };
        let chunks = store
            .query_raster(&QueryContext::new("mosaic", 0).with_max_pixels(2), query)
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(chunks.len(), 6);
        assert_eq!(
            chunks.iter().map(|chunk| chunk.x).collect::<Vec<_>>(),
            [0, 0, 0, 1, 1, 1]
        );
        assert_eq!(
            chunks.iter().map(|chunk| chunk.data[0]).collect::<Vec<_>>(),
            [255, 0, 0, 0, 255, 0]
        );
        assert!(ImageMosaicStore::open(directory.path(), "mosaic", 4096, 1).is_err());

        // Three output pixels over two one-unit tiles: the tile edge falls inside the middle
        // pixel, whose centre (x = 1.0) belongs to the second tile only.
        let query = RasterQuery {
            coverage_name: "mosaic".into(),
            envelope: store.schema.envelope,
            crs: store.schema.crs,
            width: 3,
            height: 1,
            bands: vec![0],
            resampling: ResamplingMethod::Nearest,
        };
        let chunks = store
            .query_raster(&QueryContext::new("mosaic", 0).with_max_pixels(3), query)
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(
            chunks
                .iter()
                .map(|chunk| (chunk.x, chunk.width))
                .collect::<Vec<_>>(),
            [(0, 1), (1, 2)]
        );
    }

    #[test]
    fn bilinear_resampling_uses_pixel_centres_types_and_no_data_weights() {
        let decoded = DecodingResult::U8(vec![0, 100, 200, 255]);
        let mut output = Vec::new();
        append_bilinear_sample(&decoded, 2, 2, 1, 0, 0.5, 0.5, None, &mut output).unwrap();
        assert_eq!(output, vec![139]);

        output.clear();
        append_bilinear_sample(&decoded, 2, 2, 1, 0, 0.5, 0.5, Some(255.0), &mut output).unwrap();
        assert_eq!(output, vec![100]);

        let decoded = DecodingResult::F32(vec![0.0, 1.0, 2.0, 3.0]);
        output.clear();
        append_bilinear_sample(&decoded, 2, 2, 1, 0, 0.5, 0.5, None, &mut output).unwrap();
        assert!((f32::from_le_bytes(output.try_into().unwrap()) - 1.5).abs() < f32::EPSILON);
    }

    #[test]
    fn cubic_resampling_matches_imagen_bicubic2_four_tap_kernel() {
        assert!((bicubic2_kernel(0.5) - 0.625).abs() < f64::EPSILON);
        assert!((bicubic2_kernel(1.5) + 0.125).abs() < f64::EPSILON);
        assert!(bicubic2_kernel(2.0).abs() < f64::EPSILON);
        let mut values = vec![0_u8; 16];
        values[5] = 255;
        let decoded = DecodingResult::U8(values);
        let mut output = Vec::new();
        append_cubic_sample(&decoded, 4, 4, 1, 0, 1.5, 1.5, None, &mut output).unwrap();
        assert_eq!(output, vec![100]);
    }

    /// An image larger than the decoding budget and without overviews is drawn from sampled pixels
    /// at full extent and from its own pixels close up.
    #[tokio::test]
    async fn an_image_beyond_the_decoding_budget_is_sampled() {
        const LIMIT: usize = 1024;
        let value = |x: u32, y: u32| u8::try_from((x * 3 + y * 7) % 251).unwrap();
        let directory = tempdir().unwrap();
        let path = directory.path().join("large.tif");
        let mut encoder = TiffEncoder::new(File::create(&path).unwrap()).unwrap();
        let mut image = encoder
            .new_image::<tiff::encoder::colortype::Gray8>(64, 64)
            .unwrap();
        image
            .encoder()
            .write_tag(Tag::ModelPixelScaleTag, &[1.0_f64, 1.0, 0.0][..])
            .unwrap();
        image
            .encoder()
            .write_tag(
                Tag::ModelTiepointTag,
                &[0.0_f64, 0.0, 0.0, 0.0, 64.0, 0.0][..],
            )
            .unwrap();
        image
            .encoder()
            .write_tag(
                Tag::GeoKeyDirectoryTag,
                &[1_u16, 1, 0, 1, 2048, 0, 1, 4326][..],
            )
            .unwrap();
        image.rows_per_strip(8).unwrap();
        image
            .write_data(
                &(0..64 * 64)
                    .map(|at| value(at % 64, at / 64))
                    .collect::<Vec<_>>(),
            )
            .unwrap();
        drop(encoder);
        let store = GeoTiffStore::open(&path, "large", LIMIT).unwrap();
        for (envelope, size, scale) in [
            (Envelope::new(0.0, 0.0, 64.0, 64.0), 8_u32, 8_u32),
            (Envelope::new(0.0, 48.0, 16.0, 64.0), 16, 1),
        ] {
            let chunks = store
                .query_raster(
                    &QueryContext::new("large", 0),
                    RasterQuery {
                        coverage_name: "large".into(),
                        envelope,
                        crs: store.schema.crs,
                        width: size,
                        height: size,
                        bands: vec![0],
                        resampling: ResamplingMethod::Nearest,
                    },
                )
                .await
                .unwrap()
                .try_collect::<Vec<_>>()
                .await
                .unwrap();
            let expected = (0..size * size)
                .map(|at| value(at % size * scale + scale / 2, at / size * scale + scale / 2))
                .collect::<Vec<_>>();
            assert_eq!(chunks[0].data, expected, "scale {scale}");
        }
    }

    #[test]
    fn rejects_forged_dimension_bomb_before_sample_decode() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("dimension-bomb.tif");
        let file = File::create(&path).unwrap();
        let mut encoder = TiffEncoder::new(file).unwrap();
        let mut image = encoder.new_image::<RGB8>(1, 1).unwrap();
        image
            .encoder()
            .write_tag(Tag::ModelPixelScaleTag, &[1.0_f64, 1.0, 0.0][..])
            .unwrap();
        image
            .encoder()
            .write_tag(
                Tag::ModelTiepointTag,
                &[0.0_f64, 0.0, 0.0, 0.0, 1.0, 0.0][..],
            )
            .unwrap();
        image
            .encoder()
            .write_tag(
                Tag::GeoKeyDirectoryTag,
                &[1_u16, 1, 0, 1, 2048, 0, 1, 4326][..],
            )
            .unwrap();
        image.write_data(&[0_u8, 0, 0]).unwrap();
        drop(encoder);

        let mut bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[..2], b"II");
        let ifd_offset =
            usize::try_from(u32::from_le_bytes(bytes[4..8].try_into().unwrap())).unwrap();
        let entry_count = usize::from(u16::from_le_bytes(
            bytes[ifd_offset..ifd_offset + 2].try_into().unwrap(),
        ));
        let mut patched = 0;
        for index in 0..entry_count {
            let offset = ifd_offset + 2 + index * 12;
            let tag = u16::from_le_bytes(bytes[offset..offset + 2].try_into().unwrap());
            if matches!(tag, 256 | 257) {
                let field_type =
                    u16::from_le_bytes(bytes[offset + 2..offset + 4].try_into().unwrap());
                match field_type {
                    3 => bytes[offset + 8..offset + 10].copy_from_slice(&u16::MAX.to_le_bytes()),
                    4 => bytes[offset + 8..offset + 12]
                        .copy_from_slice(&u32::from(u16::MAX).to_le_bytes()),
                    _ => panic!("unexpected TIFF dimension field type"),
                }
                patched += 1;
            }
        }
        assert_eq!(patched, 2);
        std::fs::write(&path, bytes).unwrap();

        assert!(matches!(
            GeoTiffStore::open(&path, "bomb", 1024 * 1024),
            Err(StoreError::RasterLimitExceeded)
        ));
    }

    #[tokio::test]
    async fn deterministic_malformed_tiff_corpus_never_panics_or_bypasses_limits() {
        const CASES: usize = 1024;
        const LIMIT: usize = 1024 * 1024;
        let directory = tempdir().unwrap();
        let seed_path = directory.path().join("seed.tif");
        let file = File::create(&seed_path).unwrap();
        let mut encoder = TiffEncoder::new(file).unwrap();
        let mut image = encoder.new_image::<RGB8>(2, 2).unwrap();
        image
            .encoder()
            .write_tag(Tag::ModelPixelScaleTag, &[1.0_f64, 1.0, 0.0][..])
            .unwrap();
        image
            .encoder()
            .write_tag(
                Tag::ModelTiepointTag,
                &[0.0_f64, 0.0, 0.0, 10.0, 20.0, 0.0][..],
            )
            .unwrap();
        image
            .encoder()
            .write_tag(
                Tag::GeoKeyDirectoryTag,
                &[1_u16, 1, 0, 1, 2048, 0, 1, 4326][..],
            )
            .unwrap();
        image
            .write_data(&[0_u8, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11])
            .unwrap();
        drop(encoder);
        let seed = std::fs::read(&seed_path).unwrap();
        let case_path = directory.path().join("case.tif");

        for case in 0..CASES {
            let mut bytes = seed.clone();
            let mixed = case.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            match case % 3 {
                0 => {
                    let retained = 1 + mixed % bytes.len();
                    bytes.truncate(retained);
                }
                1 => {
                    let index = mixed % bytes.len();
                    bytes[index] ^= 1_u8 << (case % 8);
                }
                _ => {
                    let index = mixed % bytes.len();
                    let count = 1 + case % 8;
                    for offset in 0..count.min(bytes.len() - index) {
                        bytes[index + offset] = bytes[index + offset]
                            .wrapping_add(u8::try_from(case | 1).unwrap_or(u8::MAX));
                    }
                }
            }
            std::fs::write(&case_path, &bytes).unwrap();
            let opened =
                std::panic::catch_unwind(|| GeoTiffStore::open(&case_path, "fuzz-case", LIMIT));
            let result = opened.unwrap_or_else(|_| panic!("TIFF open panicked for case {case}"));
            let Ok(store) = result else {
                continue;
            };
            let decoded_bytes = u64::from(store.schema.width)
                * u64::from(store.schema.height)
                * u64::try_from(store.schema.bands.len()).unwrap()
                * u64::try_from(store.schema.bands[0].data_type.bytes_per_sample()).unwrap();
            assert!(decoded_bytes <= u64::try_from(LIMIT).unwrap());
            let context = QueryContext::new(format!("fuzz-{case}"), 0).with_max_pixels(1);
            let query = RasterQuery {
                coverage_name: "fuzz-case".into(),
                envelope: store.schema.envelope,
                crs: store.schema.crs,
                width: 1,
                height: 1,
                bands: vec![0],
                resampling: ResamplingMethod::Nearest,
            };
            let decoded = std::panic::AssertUnwindSafe(async {
                let stream = store.query_raster(&context, query).await?;
                stream.try_collect::<Vec<_>>().await
            })
            .catch_unwind()
            .await;
            assert!(decoded.is_ok(), "TIFF decode panicked for case {case}");
        }
    }

    #[tokio::test]
    #[allow(clippy::too_many_lines)]
    async fn decodes_real_geotiff_through_bounded_http_ranges() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("remote.tif");
        let file = File::create(&path).unwrap();
        let mut encoder = TiffEncoder::new(file).unwrap();
        let mut image = encoder.new_image::<RGB8>(2, 1).unwrap();
        image
            .encoder()
            .write_tag(Tag::ModelPixelScaleTag, &[1.0_f64, 1.0, 0.0][..])
            .unwrap();
        image
            .encoder()
            .write_tag(
                Tag::ModelTiepointTag,
                &[0.0_f64, 0.0, 0.0, 5.0, 6.0, 0.0][..],
            )
            .unwrap();
        image
            .encoder()
            .write_tag(
                Tag::GeoKeyDirectoryTag,
                &[1_u16, 1, 0, 1, 2048, 0, 1, 4326][..],
            )
            .unwrap();
        image.write_data(&[10, 20, 30, 40, 50, 60]).unwrap();
        drop(encoder);

        let payload = std::fs::read(path).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        let stopped = Arc::new(AtomicBool::new(false));
        let server_stopped = Arc::clone(&stopped);
        let server = thread::spawn(move || {
            while !server_stopped.load(Ordering::Relaxed) {
                let Ok((mut stream, _)) = listener.accept() else {
                    thread::sleep(Duration::from_millis(1));
                    continue;
                };
                stream.set_nonblocking(false).unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut range = None;
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line == "\r\n" || line.is_empty() {
                        break;
                    }
                    if let Some(value) = line.to_ascii_lowercase().strip_prefix("range: bytes=") {
                        range = Some(value.trim().to_owned());
                    }
                }
                let (start, requested_end) = range
                    .unwrap()
                    .split_once('-')
                    .map(|(start, end)| {
                        (
                            start.parse::<usize>().unwrap(),
                            end.parse::<usize>().unwrap(),
                        )
                    })
                    .unwrap();
                let end = requested_end.min(payload.len() - 1);
                let body = &payload[start..=end];
                write!(
                    stream,
                    "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {start}-{end}/{}\r\nContent-Length: {}\r\nETag: \"sample-v1\"\r\nConnection: close\r\n\r\n",
                    payload.len(),
                    body.len()
                )
                .unwrap();
                stream.write_all(body).unwrap();
            }
        });
        let policy = CogHttpPolicy {
            authorization: None,
            max_file_bytes: 16 * 1024,
            range_bytes: 64,
            max_requests: 128,
            max_cached_ranges: 8,
            timeout: Duration::from_secs(2),
        };
        let store = GeoTiffStore::open_cog_for_test(
            format!("http://{address}/remote.tif"),
            "remote".into(),
            4096,
            policy,
        )
        .unwrap();
        let context = QueryContext::new("remote", 0).with_max_pixels(2);
        let chunks = store
            .query_raster(
                &context,
                RasterQuery {
                    coverage_name: "remote".into(),
                    envelope: store.schema.envelope,
                    crs: store.schema.crs,
                    width: 2,
                    height: 1,
                    bands: vec![0, 1, 2],
                    resampling: ResamplingMethod::Nearest,
                },
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        stopped.store(true, Ordering::Relaxed);
        server.join().unwrap();
        assert_eq!(chunks[0].data, vec![10, 40]);
        assert_eq!(chunks[1].data, vec![20, 50]);
        assert_eq!(chunks[2].data, vec![30, 60]);
    }

    #[tokio::test]
    async fn opens_georeferenced_rgb_and_reads_bounded_nearest_window() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("tiny.tif");
        let file = File::create(&path).unwrap();
        let mut encoder = TiffEncoder::new(file).unwrap();
        let mut image = encoder.new_image::<RGB8>(2, 2).unwrap();
        image
            .encoder()
            .write_tag(Tag::ModelPixelScaleTag, &[1.0_f64, 1.0, 0.0][..])
            .unwrap();
        image
            .encoder()
            .write_tag(
                Tag::ModelTiepointTag,
                &[0.0_f64, 0.0, 0.0, 10.0, 20.0, 0.0][..],
            )
            .unwrap();
        image
            .encoder()
            .write_tag(
                Tag::GeoKeyDirectoryTag,
                &[1_u16, 1, 0, 1, 2048, 0, 1, 4326][..],
            )
            .unwrap();
        image
            .write_data(&[255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255])
            .unwrap();

        let store = GeoTiffStore::open(&path, "tiny", 1024).unwrap();
        assert_eq!(store.schema.envelope, Envelope::new(10.0, 18.0, 12.0, 20.0));
        let context = QueryContext::new("raster", 0).with_max_pixels(1);
        let query = RasterQuery {
            coverage_name: "tiny".into(),
            envelope: Envelope::new(10.0, 19.0, 11.0, 20.0),
            crs: tastegeo_crs::CrsId::Epsg(4326),
            width: 1,
            height: 1,
            bands: vec![0, 1, 2],
            resampling: ResamplingMethod::Nearest,
        };
        let chunks = store
            .query_raster(&context, query)
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(
            chunks.iter().map(|chunk| chunk.data[0]).collect::<Vec<_>>(),
            vec![255, 0, 0]
        );

        let bilinear = RasterQuery {
            coverage_name: "tiny".into(),
            envelope: store.schema.envelope,
            crs: store.schema.crs,
            width: 1,
            height: 1,
            bands: vec![0, 1, 2],
            resampling: ResamplingMethod::Bilinear,
        };
        let chunks = store
            .query_raster(&context, bilinear)
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(
            chunks.iter().map(|chunk| chunk.data[0]).collect::<Vec<_>>(),
            vec![128, 128, 128]
        );
        let cubic = RasterQuery {
            coverage_name: "tiny".into(),
            envelope: store.schema.envelope,
            crs: store.schema.crs,
            width: 1,
            height: 1,
            bands: vec![0, 1, 2],
            resampling: ResamplingMethod::Cubic,
        };
        let chunks = store
            .query_raster(&context, cubic)
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(
            chunks.iter().map(|chunk| chunk.data[0]).collect::<Vec<_>>(),
            vec![128, 128, 128]
        );
    }

    #[tokio::test]
    async fn preserves_float_samples_as_little_endian_chunks() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("float.tif");
        let file = File::create(&path).unwrap();
        let mut encoder = TiffEncoder::new(file).unwrap();
        let mut image = encoder.new_image::<Gray32Float>(1, 1).unwrap();
        image
            .encoder()
            .write_tag(Tag::ModelPixelScaleTag, &[1.0_f64, 1.0, 0.0][..])
            .unwrap();
        image
            .encoder()
            .write_tag(
                Tag::ModelTiepointTag,
                &[0.0_f64, 0.0, 0.0, 0.0, 1.0, 0.0][..],
            )
            .unwrap();
        image
            .encoder()
            .write_tag(
                Tag::GeoKeyDirectoryTag,
                &[1_u16, 1, 0, 1, 2048, 0, 1, 4326][..],
            )
            .unwrap();
        image.write_data(&[0.25_f32]).unwrap();

        let store = GeoTiffStore::open(&path, "float", 1024).unwrap();
        assert_eq!(store.schema.bands[0].data_type, RasterDataType::Float32);
        let context = QueryContext::new("float", 0).with_max_pixels(1);
        let query = RasterQuery {
            coverage_name: "float".into(),
            envelope: store.schema.envelope,
            crs: store.schema.crs,
            width: 1,
            height: 1,
            bands: vec![0],
            resampling: ResamplingMethod::Nearest,
        };
        let chunks = store
            .query_raster(&context, query)
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(chunks[0].data, 0.25_f32.to_le_bytes());
    }

    #[tokio::test]
    #[allow(clippy::too_many_lines)] // One multi-IFD fixture checks both reader policies.
    async fn selects_coarsest_overview_that_meets_requested_resolution() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("overview.tif");
        let file = File::create(&path).unwrap();
        let mut encoder = TiffEncoder::new(file).unwrap();
        {
            let mut base = encoder.new_image::<RGB8>(4, 4).unwrap();
            base.encoder()
                .write_tag(Tag::ModelPixelScaleTag, &[1.0_f64, 1.0, 0.0][..])
                .unwrap();
            base.encoder()
                .write_tag(
                    Tag::ModelTiepointTag,
                    &[0.0_f64, 0.0, 0.0, 0.0, 4.0, 0.0][..],
                )
                .unwrap();
            base.encoder()
                .write_tag(
                    Tag::GeoKeyDirectoryTag,
                    &[1_u16, 1, 0, 1, 2048, 0, 1, 4326][..],
                )
                .unwrap();
            let red = [255_u8, 0, 0].repeat(16);
            base.write_data(&red).unwrap();
        }
        {
            let overview = encoder.new_image::<RGB8>(2, 2).unwrap();
            let green = [0_u8, 255, 0].repeat(4);
            overview.write_data(&green).unwrap();
        }
        let store = GeoTiffStore::open(&path, "overview", 4096).unwrap();
        assert_eq!(store.overviews.len(), 2);
        // The grid-aligned read uses a real overview when its resolution is
        // sufficient. Re-decimating the full image loses precomputed colours.
        let overview_context = QueryContext::new("grid-overview", 0).with_max_pixels(4);
        assert_eq!(
            store
                .coverage_overviews(&overview_context, "overview")
                .await
                .unwrap(),
            vec![[2, 2]]
        );
        assert_eq!(
            store.coverage_overviews(&overview_context, "missing").await,
            Err(StoreError::TypeNotFound)
        );
        let grid_query = RasterQuery {
            coverage_name: "overview".into(),
            envelope: store.schema.envelope,
            crs: store.schema.crs,
            width: 2,
            height: 2,
            bands: vec![0, 1, 2],
            resampling: ResamplingMethod::NearestGrid,
        };
        let grid_chunks = store
            .query_raster(&overview_context, grid_query)
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(
            grid_chunks
                .iter()
                .map(|c| c.data.clone())
                .collect::<Vec<_>>(),
            vec![vec![0; 4], vec![255; 4], vec![0; 4]]
        );
        let context = QueryContext::new("overview", 0).with_max_pixels(1);
        let query = RasterQuery {
            coverage_name: "overview".into(),
            envelope: store.schema.envelope,
            crs: store.schema.crs,
            width: 1,
            height: 1,
            bands: vec![0, 1, 2],
            resampling: ResamplingMethod::Nearest,
        };
        let chunks = store
            .query_raster(&context, query)
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(
            chunks.iter().map(|chunk| chunk.data[0]).collect::<Vec<_>>(),
            vec![0, 255, 0]
        );

        // A source-cell inspection or magnified request must never fall back
        // to the thumbnail, including floating-point roundoff at one cell.
        for cell_width in [0.5, 1.0 - 1.0e-12] {
            let query = RasterQuery {
                coverage_name: "overview".into(),
                envelope: Envelope::new(0.0, 4.0 - cell_width, cell_width, 4.0),
                crs: store.schema.crs,
                width: 1,
                height: 1,
                bands: vec![0, 1, 2],
                resampling: ResamplingMethod::Nearest,
            };
            let chunks = store
                .query_raster(&context, query)
                .await
                .unwrap()
                .try_collect::<Vec<_>>()
                .await
                .unwrap();
            assert_eq!(
                chunks.iter().map(|chunk| chunk.data[0]).collect::<Vec<_>>(),
                vec![255, 0, 0]
            );
        }

        let grid_query = RasterQuery {
            coverage_name: "overview".into(),
            envelope: store.schema.envelope,
            crs: store.schema.crs,
            width: 1,
            height: 1,
            bands: vec![0, 1, 2],
            resampling: ResamplingMethod::NearestWarp,
        };
        let chunks = store
            .query_raster(&context, grid_query)
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(
            chunks.iter().map(|chunk| chunk.data[0]).collect::<Vec<_>>(),
            vec![255, 0, 0]
        );
        assert_eq!(source_grid_index(122.875, 983).unwrap(), 123);
        assert_eq!(source_grid_index(614.375, 983).unwrap(), 615);
        assert_eq!(source_grid_index(720.0, 720).unwrap(), 719);
    }
}

#[cfg(test)]
#[path = "cog_store_tests.rs"]
mod cog_store_tests;
