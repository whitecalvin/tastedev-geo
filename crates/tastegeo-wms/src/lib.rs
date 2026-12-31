#![doc = "`WMS` protocol contracts and execution planning."]
#![forbid(unsafe_code)]

#[cfg(test)]
mod colormap_contract;
mod format;
mod legend_layout;
mod options;
pub use format::MapFormat;
pub use options::MapOptions;
mod raster_legend;

use font8x8::{BASIC_FONTS, UnicodeFonts};
use futures_util::{StreamExt as _, TryStreamExt as _};
use tastegeo_catalog::Catalog;
use tastegeo_crs::{AxisOrder, CrsId, OgcProtocol, ProtocolVersion, TransformLimits};
mod contour;
pub mod dimension;
mod reader_grid;
mod transform;
mod vector_hint;
mod world_image;

use tastegeo_datastore_api::{
    BoundedFeatureStream, BoundedRasterStream, Capability, CoverageSchema, Feature, FeatureType,
    Query, QueryContext, RasterChunk, RasterDataType, RasterFeatureInfoFormat,
    RasterFeatureInfoQuery, RasterQuery, RasterStore, ResamplingMethod, StoreError, Value,
    VectorStore,
};
use tastegeo_filter::{
    Expression, FilterLimits, lower, normalize_resource_ids, parse_cql, parse_filter_xml,
};
use tastegeo_geometry::{Coordinate, Envelope};
use tastegeo_ogc_common::{OgcException, RequestContext, Service, Version};
use thiserror::Error;

pub const COMPONENT: &str = "wms";

const V111: Version = Version {
    major: 1,
    minor: 1,
    patch: 1,
};
const V130: Version = Version {
    major: 1,
    minor: 3,
    patch: 0,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceMetadata {
    pub title: String,
    pub abstract_text: String,
    pub keywords: Vec<String>,
    pub contact: Option<ServiceContact>,
    pub online_resource: String,
    pub update_sequence: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceContact {
    pub person: String,
    pub organization: String,
    pub position: String,
    pub address: String,
    pub city: String,
    pub administrative_area: String,
    pub postal_code: String,
    pub country: String,
    pub voice: String,
    pub facsimile: String,
    pub email: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapabilitiesResponse {
    pub version: Version,
    pub content_type: &'static str,
    pub body: Vec<u8>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum WmsError {
    #[error("request is not WMS GetCapabilities")]
    InvalidOperation,
    #[error("update sequence is current")]
    CurrentUpdateSequence,
    #[error("update sequence is invalid")]
    InvalidUpdateSequence,
    #[error("capabilities response exceeds output limit")]
    OutputLimit,
    #[error("required parameter is missing: {0}")]
    MissingParameter(&'static str),
    #[error("parameter is invalid: {0}")]
    InvalidParameter(&'static str),
    #[error("layer is not defined: {0}")]
    LayerNotDefined(String),
    #[error("style is not defined: {0}")]
    StyleNotDefined(String),
    #[error("requested image exceeds configured limits")]
    ImageLimit,
    #[error("GetMap layer input is missing or inconsistent")]
    InvalidLayerInput,
    #[error("GetMap feature data is invalid")]
    InvalidFeatureData,
    #[error("WMS query exceeds the configured resource limit")]
    ResourceLimit,
    #[error("WMS data service failed")]
    StoreFailure,
    #[error("The data store is unavailable for now")]
    StoreUnavailable,
    #[error("GetMap rendering failed")]
    RenderFailure,
    #[error("GetMap rendering failed")]
    RasterFailure(tastegeo_render::RenderError),
    #[error("GetFeatureInfo format is unsupported")]
    UnsupportedInfoFormat,
}

impl WmsError {
    #[must_use]
    pub fn to_ogc_exception(&self) -> OgcException {
        match self {
            Self::InvalidOperation => OgcException {
                code: "OperationNotSupported",
                locator: Some("REQUEST".into()),
                message: self.to_string(),
            },
            Self::CurrentUpdateSequence => OgcException {
                code: "CurrentUpdateSequence",
                locator: Some("UPDATESEQUENCE".into()),
                message: self.to_string(),
            },
            Self::InvalidUpdateSequence => OgcException {
                code: "InvalidUpdateSequence",
                locator: Some("UPDATESEQUENCE".into()),
                message: self.to_string(),
            },
            Self::OutputLimit
            | Self::InvalidFeatureData
            | Self::StoreFailure
            | Self::RenderFailure
            | Self::RasterFailure(_) => OgcException {
                code: "NoApplicableCode",
                locator: None,
                message: self.to_string(),
            },
            Self::StoreUnavailable => OgcException {
                code: tastegeo_ogc_common::STORE_UNAVAILABLE,
                locator: None,
                message: self.to_string(),
            },
            Self::ResourceLimit => OgcException {
                code: "MaxMemoryExceeded",
                locator: None,
                message: self.to_string(),
            },
            Self::MissingParameter(parameter) => OgcException {
                code: "MissingParameterValue",
                locator: Some((*parameter).into()),
                message: self.to_string(),
            },
            Self::InvalidParameter("WIDTH" | "HEIGHT") => OgcException {
                code: "MissingOrInvalidParameter",
                locator: None,
                message: "Missing or invalid requested map size".to_owned(),
            },
            Self::InvalidParameter("CRS" | "SRS") => OgcException {
                code: "InvalidCRS",
                locator: None,
                message: self.to_string(),
            },
            Self::InvalidParameter("FORMAT") => OgcException {
                code: "InvalidFormat",
                locator: None,
                message: self.to_string(),
            },
            Self::InvalidParameter("I" | "J" | "X" | "Y" | "I/J or X/Y") => OgcException {
                code: "InvalidPoint",
                locator: None,
                message: self.to_string(),
            },
            Self::InvalidParameter(parameter) => OgcException {
                code: "InvalidParameterValue",
                locator: Some((*parameter).into()),
                message: self.to_string(),
            },
            Self::LayerNotDefined(layer) => OgcException {
                code: "LayerNotDefined",
                locator: Some("LAYERS".into()),
                message: format!("layer is not defined: {}", safe_identifier(layer)),
            },
            Self::StyleNotDefined(style) => OgcException {
                code: "StyleNotDefined",
                locator: Some("STYLES".into()),
                message: format!("style is not defined: {}", safe_identifier(style)),
            },
            Self::ImageLimit => OgcException {
                code: "MaxMemoryExceeded",
                locator: None,
                message: "Rendering request would exceed the maximum memory allowed".to_owned(),
            },
            Self::InvalidLayerInput => OgcException {
                code: "LayerNotDefined",
                locator: Some("LAYERS".into()),
                message: self.to_string(),
            },
            Self::UnsupportedInfoFormat => OgcException {
                code: "InvalidFormat",
                locator: Some("INFO_FORMAT".into()),
                message: self.to_string(),
            },
        }
    }
}

fn store_error(error: &StoreError) -> WmsError {
    match error {
        StoreError::FeatureLimitExceeded
        | StoreError::ScanLimitExceeded
        | StoreError::RasterLimitExceeded => WmsError::ResourceLimit,
        StoreError::TypeNotFound
        | StoreError::UnsupportedCapability(_)
        | StoreError::InvalidQuery => WmsError::InvalidLayerInput,
        StoreError::InvalidFeature | StoreError::InvalidRasterChunk => WmsError::InvalidFeatureData,
        StoreError::Unavailable => WmsError::StoreUnavailable,
        StoreError::InvalidSchema
        | StoreError::Cancelled
        | StoreError::TransactionFailed
        | StoreError::TransactionConflict
        | StoreError::Backend
        | StoreError::UnavailableFeatureRecord => WmsError::StoreFailure,
    }
}

fn safe_identifier(value: &str) -> String {
    value
        .chars()
        .take(128)
        .map(|character| {
            if character.is_alphanumeric() || matches!(character, '_' | '-' | ':' | '.') {
                character
            } else {
                '?'
            }
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct MapLayer {
    pub name: String,
    pub style: String,
    pub filter: Option<MapFilter>,
    pub sort: Vec<tastegeo_datastore_api::SortBy>,
    /// A style sent with the request (`SLD_BODY`), drawn in place of `style`.
    pub sld: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MapFilter {
    pub expression: Expression,
    pub parameter: &'static str,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GetMapPlan {
    pub antialias: bool,
    pub version: Version,
    pub layers: Vec<MapLayer>,
    pub crs: CrsId,
    pub bbox: Envelope,
    pub width: u32,
    pub height: u32,
    pub format: MapFormat,
    pub transparent: bool,
    pub background: [u8; 3],
    pub dpi: u16,
    /// Optional request locale used by SLD label `language()`. Missing stays null.
    pub language: Option<String>,
    /// The request's `ENV` values, filled into the styles' `env()` functions.
    pub env: std::collections::BTreeMap<String, String>,
    pub options: MapOptions,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GetMapLimits {
    pub max_width: u32,
    pub max_height: u32,
    pub max_pixels: u64,
    pub max_layers: usize,
    pub max_dpi: u16,
}

#[derive(Clone, Debug)]
pub struct LayerRenderInput {
    pub identifier_attribute: Option<String>,
    pub layer_name: String,
    pub style_name: String,
    pub schema: FeatureType,
    pub features: Vec<Feature>,
    pub style: tastegeo_style::Style,
    pub source_crs: CrsId,
    /// A heat map or stacked points read in batches; `features` is empty then.
    gathered: Option<transform::Gathered>,
}

impl LayerRenderInput {
    fn transformation(&self) -> Option<&tastegeo_style::Transformation> {
        self.style
            .rules
            .iter()
            .find_map(|rule| rule.transformation.as_ref())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapExecutionLimits {
    pub max_features_per_layer: usize,
    pub render: tastegeo_render::RenderLimits,
    pub raster: tastegeo_render::RasterLimits,
    pub simplify: tastegeo_render::SimplifyLimits,
    pub max_output_bytes: usize,
    pub jpeg_quality: u8,
}

fn map_raster_limits(
    plan: &GetMapPlan,
    limits: tastegeo_render::RasterLimits,
) -> tastegeo_render::RasterLimits {
    tastegeo_render::RasterLimits {
        antialias: plan.antialias,
        ..limits
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapResponse {
    pub content_type: &'static str,
    pub body: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct RasterRenderInput {
    pub layer_name: String,
    pub style_name: String,
    pub schema: CoverageSchema,
    pub query: RasterQuery,
    pub chunks: Vec<RasterChunk>,
    pub style: tastegeo_style::Style,
}

/// Executes a single-coverage `GetMap` through the typed raster chunk and `RasterSymbolizer` path.
///
/// Mixed vector/raster layer composition remains a separate orchestration step; this function
/// provides the bounded vertical coverage path without silently treating raster data as features.
///
/// # Errors
///
/// Returns a stable input, style, raster validation, work-limit, or encoding error.
pub fn execute_raster_get_map(
    plan: &GetMapPlan,
    input: &RasterRenderInput,
    limits: MapExecutionLimits,
) -> Result<MapResponse, WmsError> {
    let mut image = render_raster_map_image(plan, input, limits)?;
    let cut = plan.options.angle != 0.0 || plan.options.clip.is_some();
    if (cut || palette_layer(input)) && (!plan.transparent || plan.format == MapFormat::Jpeg) {
        flatten_palette(&mut image, plan.background);
    }

    encode_map_image(plan, &image, limits)
}

fn render_raster_map_image(
    plan: &GetMapPlan,
    input: &RasterRenderInput,
    limits: MapExecutionLimits,
) -> Result<tastegeo_render::RasterImage, WmsError> {
    if plan.options.angle != 0.0 {
        return render_raster_map_image(&plan.straight(), input, limits)
            .map(|image| plan.turn_image(&image));
    }
    if plan.options.clip.is_some() {
        let mut whole = plan.clone();
        whole.options.clip = None;
        let mut image = render_raster_map_image(&whole, input, limits)?;
        plan.clip_image(&mut image)?;
        return Ok(image);
    }
    draw_raster_map_image(plan, input, limits)
}

fn draw_raster_map_image(
    plan: &GetMapPlan,
    input: &RasterRenderInput,
    limits: MapExecutionLimits,
) -> Result<tastegeo_render::RasterImage, WmsError> {
    let [requested] = plan.layers.as_slice() else {
        return Err(WmsError::InvalidLayerInput);
    };
    if requested.name != input.layer_name
        || requested.style != input.style_name
        || input.query.width != plan.width
        || input.query.height != plan.height
        || input.query.crs != plan.crs
        || input.query.envelope != plan.bbox
    {
        return Err(WmsError::InvalidLayerInput);
    }
    // A rendering transformation turns the raster into features the rules draw (contours).
    if let Some(transformation) = input
        .style
        .rules
        .iter()
        .find_map(|rule| rule.transformation.as_ref())
    {
        if !contour::is_contour(transformation) {
            return Err(WmsError::RenderFailure);
        }
        let (schema, features) = contour::contour(
            transformation,
            &input.schema,
            &input.chunks,
            plan.bbox,
            plan.width,
            plan.height,
        );
        let viewport = tastegeo_render::Viewport {
            width: plan.width,
            height: plan.height,
            scale_denominator: scale_denominator(plan)?,
        };
        let request_style = request_label_style(&input.style, plan.language.as_deref());
        let render_plan =
            tastegeo_render::build_plan(&request_style, &schema, features, viewport, limits.render)
                .map_err(|_| WmsError::RenderFailure)?;
        return tastegeo_render::rasterize_with_label_obstacles(
            &render_plan,
            plan.bbox,
            [0, 0, 0, 0],
            map_raster_limits(plan, limits.raster),
            &mut Vec::new(),
        )
        .map_err(|_| WmsError::RenderFailure);
    }
    if input.chunks.is_empty() {
        let pixels = usize::try_from(u64::from(plan.width) * u64::from(plan.height))
            .map_err(|_| WmsError::ImageLimit)?;
        return Ok(tastegeo_render::RasterImage {
            width: plan.width,
            height: plan.height,
            rgba: if palette_layer(input) {
                map_background(plan).repeat(pixels)
            } else {
                vec![0; pixels.checked_mul(4).ok_or(WmsError::ImageLimit)?]
            },
        });
    }
    let scale = scale_denominator(plan)?;
    let symbolizer = input
        .style
        .rules
        .iter()
        .filter(|rule| {
            rule.min_scale.is_none_or(|minimum| scale >= minimum)
                && rule.max_scale.is_none_or(|maximum| scale <= maximum)
        })
        .flat_map(|rule| &rule.symbolizers)
        .find(|symbolizer| symbolizer.kind == tastegeo_style::SymbolizerKind::Raster)
        .ok_or(WmsError::RenderFailure)?;
    let (model, opacity, contrast) =
        raster_symbolizer_model(symbolizer, &input.schema, &input.query)?;
    let max_work = limits
        .raster
        .max_pixel_operations
        .min(limits.render.max_pixels.saturating_mul(4));
    let mut image = tastegeo_render::render_raster_chunks_with_contrast(
        &input.schema,
        &input.query,
        &input.chunks,
        &model,
        opacity,
        contrast,
        max_work,
    )
    .map_err(|error| match error {
        tastegeo_render::RenderError::PixelLimit | tastegeo_render::RenderError::WorkLimit => {
            WmsError::ImageLimit
        }
        error => WmsError::RasterFailure(error),
    })?;
    apply_raster_transparent_color(&mut image, symbolizer);
    Ok(image)
}

fn apply_raster_transparent_color(
    image: &mut tastegeo_render::RasterImage,
    symbolizer: &tastegeo_style::Symbolizer,
) {
    if let Some(color) = symbolizer
        .parameters
        .iter()
        .find_map(|parameter| match parameter {
            tastegeo_style::StyleParameter::RasterTransparentColor(color) => Some(color),
            _ => None,
        })
    {
        for pixel in image.rgba.as_chunks_mut::<4>().0 {
            if pixel[..3] == *color {
                pixel[3] = 0;
            }
        }
    }
}

/// Acquires one coverage through the capability-negotiated bounded store stream and renders it.
///
/// # Errors
///
/// Returns a stable WMS error when store metadata/querying, cancellation, stream validation, or
/// raster rendering fails.
pub async fn execute_raster_get_map_from_store<S: RasterStore>(
    plan: &GetMapPlan,
    store: &S,
    coverage_name: &str,
    style: tastegeo_style::Style,
    context: &QueryContext,
    limits: MapExecutionLimits,
) -> Result<MapResponse, WmsError> {
    let [requested] = plan.layers.as_slice() else {
        return Err(WmsError::InvalidLayerInput);
    };
    let input =
        load_raster_layer(plan, requested, store, coverage_name, style, context, None).await?;
    execute_raster_get_map(plan, &input, limits)
}

#[allow(clippy::too_many_lines)]
/// A coverage published over REST has no native format, but may be a single `GeoTIFF` file.
fn native_format<'a>(
    catalog: &'a Catalog,
    resource: &tastegeo_catalog::Resource,
) -> Option<&'a str> {
    if let Some(format) = catalog
        .resource_metadata
        .get(&resource.name)
        .and_then(|metadata| metadata.coverage_native_format.as_deref())
    {
        return Some(format);
    }
    match &catalog.stores.get(&resource.store)?.endpoint {
        tastegeo_catalog::StoreEndpoint::File { root } => std::path::Path::new(root)
            .extension()
            .is_some_and(|extension| {
                extension.eq_ignore_ascii_case("tif") || extension.eq_ignore_ascii_case("tiff")
            })
            .then_some("GeoTIFF"),
        _ => None,
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "one read path whose sampling choices depend on each other"
)]
async fn load_raster_layer<S: RasterStore + ?Sized>(
    plan: &GetMapPlan,
    requested: &MapLayer,
    store: &S,
    coverage_name: &str,
    mut style: tastegeo_style::Style,
    context: &QueryContext,
    native_format: Option<&str>,
) -> Result<RasterRenderInput, WmsError> {
    let plan = &plan.straight();
    let schema = store
        .coverage_schema(context, coverage_name)
        .await
        .map_err(|error| store_error(&error))?;
    if let Some(palette) = store.indexed_palette(coverage_name) {
        for symbolizer in style.rules.iter_mut().flat_map(|r| &mut r.symbolizers) {
            if symbolizer.kind == tastegeo_style::SymbolizerKind::Raster
                && !symbolizer
                    .parameters
                    .iter()
                    .any(|p| matches!(p, tastegeo_style::StyleParameter::ColorMapEntry(_)))
            {
                symbolizer
                    .parameters
                    .push(tastegeo_style::StyleParameter::RasterColorMapType(
                        tastegeo_style::RasterColorMapType::Values,
                    ));
                for (index, [red, green, blue, alpha]) in palette.iter().copied().enumerate() {
                    symbolizer
                        .parameters
                        .push(tastegeo_style::StyleParameter::ColorMapEntry(
                            tastegeo_style::RasterColorMapEntry {
                                quantity: f64::from(
                                    u32::try_from(index)
                                        .map_err(|_| WmsError::InvalidLayerInput)?,
                                ),
                                color: tastegeo_style::Color { red, green, blue },
                                opacity: f64::from(alpha) / 255.0,
                                label: None,
                            },
                        ));
                }
            }
        }
    }
    let image_reader = native_format.is_some_and(|format| {
        format.eq_ignore_ascii_case("WorldImage") || format.eq_ignore_ascii_case("ArcGrid")
    });
    let world_image = image_reader
        && matches!(schema.crs, CrsId::Epsg(4326) | CrsId::Crs84)
        && u64::from(schema.width) * u64::from(schema.height) <= context.max_pixels;
    let exact_reader = store.axis_aligned_grid(coverage_name)
        && (native_format.is_some_and(|format| format.eq_ignore_ascii_case("GeoTIFF"))
            || (image_reader && !world_image));
    let output_query = RasterQuery {
        coverage_name: coverage_name.into(),
        envelope: plan.bbox,
        crs: plan.crs,
        width: plan.width,
        height: plan.height,
        bands: (0..schema.bands.len()).collect(),
        resampling: ResamplingMethod::Nearest,
    };
    let Some(mut source_query) = raster_source_query(&output_query, &schema)? else {
        return Ok(RasterRenderInput {
            layer_name: requested.name.clone(),
            style_name: requested.style.clone(),
            schema,
            query: output_query,
            chunks: Vec::new(),
            style,
        });
    };
    let sampling_window = source_query.clone();
    // WorldImage readers retain the full image extent when decimating. The
    // aligned original samples remain bounded by the normal raster query limits.
    if world_image {
        source_query.envelope = schema.envelope;
        source_query.width = schema.width;
        source_query.height = schema.height;
    }
    let read_schema = if exact_reader {
        let overviews = store
            .coverage_overviews(context, coverage_name)
            .await
            .map_err(|error| store_error(&error))?;
        reader_grid::overview_schema(&output_query, &schema, &overviews)?
    } else {
        schema.clone()
    };
    let (read_query, source_query) = if exact_reader {
        reader_grid::decimated_window(&source_query, &output_query, &read_schema)?
    } else {
        source_query = within_pixel_limit(source_query, &output_query, context.max_pixels)?;
        (source_query.clone(), source_query)
    };
    read_query
        .validate(&schema, context)
        .map_err(|error| store_error(&error))?;
    let stream = store
        .query_raster(context, read_query.clone())
        .await
        .map_err(|error| store_error(&error))?;
    let source_chunks = BoundedRasterStream::new(stream, context, read_query)
        .try_collect::<Vec<_>>()
        .await
        .map_err(|error| store_error(&error))?;
    // The streaming mixed-layer renderer bases its layout on the decoded
    // coverage window; the single-raster fast path uses the map viewport.
    let tile =
        (plan.layers.len() > 1).then(|| source_query.width.min(source_query.height).clamp(1, 512));
    let chunks = if world_image {
        let coordinates = world_image::coordinates_for_window_with_tile(
            &output_query,
            &schema,
            &sampling_window,
            tile,
        )?;
        reproject_raster_coordinates(&source_query, &output_query, &source_chunks, &coordinates)?
    } else if exact_reader {
        let coordinates =
            reader_grid::window_coordinates(&output_query, &read_schema, &source_query, tile)?;
        reproject_raster_coordinates(&source_query, &output_query, &source_chunks, &coordinates)?
    } else if source_query == output_query {
        source_chunks
    } else {
        reproject_raster_chunks(&source_query, &output_query, &source_chunks)?
    };
    Ok(RasterRenderInput {
        layer_name: requested.name.clone(),
        style_name: requested.style.clone(),
        schema,
        query: output_query,
        chunks,
        style,
    })
}

fn raster_source_envelope(
    output: &RasterQuery,
    schema: &CoverageSchema,
) -> Result<Option<Envelope>, WmsError> {
    let transformed_envelope = if output.crs == schema.crs {
        output.envelope
    } else {
        let gutter_x =
            (output.envelope.max_x - output.envelope.min_x) / f64::from(output.width) * 10.0;
        let gutter_y =
            (output.envelope.max_y - output.envelope.min_y) / f64::from(output.height) * 10.0;
        let corners = [
            Coordinate::xy(
                output.envelope.min_x - gutter_x,
                output.envelope.min_y - gutter_y,
            ),
            Coordinate::xy(
                output.envelope.min_x - gutter_x,
                output.envelope.max_y + gutter_y,
            ),
            Coordinate::xy(
                output.envelope.max_x + gutter_x,
                output.envelope.min_y - gutter_y,
            ),
            Coordinate::xy(
                output.envelope.max_x + gutter_x,
                output.envelope.max_y + gutter_y,
            ),
        ];
        let transformed = if output.crs == CrsId::Epsg(3857)
            && matches!(schema.crs, CrsId::Epsg(4326) | CrsId::Crs84)
        {
            corners
                .iter()
                .map(|p| {
                    Coordinate::xy(
                        (p.x / 6_378_137.0).to_degrees(),
                        (2.0 * (p.y / 6_378_137.0).exp().atan() - std::f64::consts::FRAC_PI_2)
                            .to_degrees(),
                    )
                })
                .collect()
        } else {
            match tastegeo_crs::transform_coordinates(
                &corners,
                output.crs,
                schema.crs,
                TransformLimits {
                    max_coordinates: corners.len(),
                },
            ) {
                Ok(value) => value,
                Err(tastegeo_crs::CrsError::CoordinateOutsideDomain) => return Ok(None),
                Err(_) => return Err(WmsError::InvalidLayerInput),
            }
        };
        let bounds = transformed.iter().skip(1).fold(
            Envelope::new(
                transformed[0].x,
                transformed[0].y,
                transformed[0].x,
                transformed[0].y,
            ),
            |envelope, coordinate| envelope.expand(coordinate.x, coordinate.y),
        );
        if matches!(schema.crs, CrsId::Epsg(4326) | CrsId::Crs84)
            && schema.envelope.max_x - schema.envelope.min_x >= 359.999
            && (bounds.min_x < schema.envelope.min_x || bounds.max_x > schema.envelope.max_x)
        {
            Envelope::new(
                schema.envelope.min_x,
                bounds.min_y,
                schema.envelope.max_x,
                bounds.max_y,
            )
        } else {
            bounds
        }
    };
    let transformed_envelope =
        world_image::padded_read_bounds(output, schema, transformed_envelope);
    let envelope = Envelope::new(
        transformed_envelope.min_x.max(schema.envelope.min_x),
        transformed_envelope.min_y.max(schema.envelope.min_y),
        transformed_envelope.max_x.min(schema.envelope.max_x),
        transformed_envelope.max_y.min(schema.envelope.max_y),
    );
    if envelope.min_x >= envelope.max_x || envelope.min_y >= envelope.max_y {
        return Ok(None);
    }
    Ok(Some(envelope))
}

fn raster_source_query(
    output: &RasterQuery,
    schema: &CoverageSchema,
) -> Result<Option<RasterQuery>, WmsError> {
    let Some(envelope) = raster_source_envelope(output, schema)? else {
        return Ok(None);
    };
    // Read a source-cell-aligned window before projecting. Resizing this window to
    // the destination dimensions first performs two nearest-neighbour selections,
    // losing source cells and changing texture when the CRSs or extents differ.
    let cell_x = (schema.envelope.max_x - schema.envelope.min_x) / f64::from(schema.width);
    let cell_y = (schema.envelope.max_y - schema.envelope.min_y) / f64::from(schema.height);
    let first_x = ((envelope.min_x - schema.envelope.min_x) / cell_x)
        .floor()
        .max(0.0);
    let last_x = ((envelope.max_x - schema.envelope.min_x) / cell_x)
        .ceil()
        .min(f64::from(schema.width));
    let first_y = ((schema.envelope.max_y - envelope.max_y) / cell_y)
        .floor()
        .max(0.0);
    let last_y = ((schema.envelope.max_y - envelope.min_y) / cell_y)
        .ceil()
        .min(f64::from(schema.height));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (width, height) = ((last_x - first_x) as u32, (last_y - first_y) as u32);
    Ok(Some(RasterQuery {
        envelope: Envelope::new(
            schema.envelope.min_x + first_x * cell_x,
            schema.envelope.max_y - last_y * cell_y,
            schema.envelope.min_x + last_x * cell_x,
            schema.envelope.max_y - first_y * cell_y,
        ),
        width,
        height,
        crs: schema.crs,
        ..output.clone()
    }))
}

/// A window of more cells than one request may read is sampled by the store, at no less than twice
/// the output resolution while the limit allows. Half of the limit is left for overlapping tiles.
fn within_pixel_limit(
    mut window: RasterQuery,
    output: &RasterQuery,
    max_pixels: u64,
) -> Result<RasterQuery, WmsError> {
    let cells = u64::from(window.width) * u64::from(window.height);
    if cells > max_pixels {
        let wanted = u64::from(output.width) * u64::from(output.height) * 4;
        let mut step = 2;
        while cells / (step * step) > wanted.min(max_pixels / 2) {
            step += 1;
        }
        let step = u32::try_from(step).map_err(|_| WmsError::InvalidLayerInput)?;
        window.width = window.width.div_ceil(step);
        window.height = window.height.div_ceil(step);
    }
    Ok(window)
}

fn reproject_raster_chunks(
    source: &RasterQuery,
    output: &RasterQuery,
    chunks: &[RasterChunk],
) -> Result<Vec<RasterChunk>, WmsError> {
    let pixel_count = usize::try_from(u64::from(output.width) * u64::from(output.height))
        .map_err(|_| WmsError::InvalidLayerInput)?;
    let coordinates = (0..output.height)
        .flat_map(|y| {
            (0..output.width).map(move |x| {
                Coordinate::xy(
                    output.envelope.min_x
                        + (f64::from(x) + 0.5) / f64::from(output.width)
                            * (output.envelope.max_x - output.envelope.min_x),
                    output.envelope.max_y
                        - (f64::from(y) + 0.5) / f64::from(output.height)
                            * (output.envelope.max_y - output.envelope.min_y),
                )
            })
        })
        .collect::<Vec<_>>();
    let transformed = tastegeo_crs::transform_coordinates(
        &coordinates,
        output.crs,
        source.crs,
        TransformLimits {
            max_coordinates: pixel_count,
        },
    )
    .map_err(|_| WmsError::InvalidLayerInput)?;
    reproject_raster_coordinates(source, output, chunks, &transformed)
}

fn reproject_raster_coordinates(
    source: &RasterQuery,
    output: &RasterQuery,
    chunks: &[RasterChunk],
    transformed: &[Coordinate],
) -> Result<Vec<RasterChunk>, WmsError> {
    source
        .bands
        .iter()
        .try_fold(Vec::new(), |mut result, &band| {
            result.extend(reproject_raster_band(
                source,
                output,
                chunks,
                band,
                transformed,
            )?);
            Ok(result)
        })
}

fn reproject_raster_band(
    source: &RasterQuery,
    output: &RasterQuery,
    chunks: &[RasterChunk],
    band: usize,
    coordinates: &[Coordinate],
) -> Result<Vec<RasterChunk>, WmsError> {
    let data_type = chunks
        .iter()
        .find(|chunk| chunk.band == band)
        .map(|chunk| chunk.data_type)
        .ok_or(WmsError::InvalidLayerInput)?;
    let stride = data_type.bytes_per_sample();
    let source_pixels = usize::try_from(u64::from(source.width) * u64::from(source.height))
        .map_err(|_| WmsError::InvalidLayerInput)?;
    let mut samples = vec![None; source_pixels];
    for chunk in chunks.iter().filter(|chunk| chunk.band == band) {
        if chunk.data_type != data_type {
            return Err(WmsError::InvalidLayerInput);
        }
        for y in 0..chunk.height {
            for x in 0..chunk.width {
                let source_index = usize::try_from(
                    u64::from(chunk.y + y) * u64::from(source.width) + u64::from(chunk.x + x),
                )
                .map_err(|_| WmsError::InvalidLayerInput)?;
                let chunk_index =
                    usize::try_from(u64::from(y) * u64::from(chunk.width) + u64::from(x))
                        .map_err(|_| WmsError::InvalidLayerInput)?;
                let offset = chunk_index
                    .checked_mul(stride)
                    .ok_or(WmsError::InvalidLayerInput)?;
                let sample = chunk
                    .data
                    .get(offset..offset + stride)
                    .ok_or(WmsError::InvalidLayerInput)?;
                if samples[source_index].replace(sample).is_some() {
                    return Err(WmsError::InvalidLayerInput);
                }
            }
        }
    }
    let mut result = Vec::new();
    let output_width = usize::try_from(output.width).map_err(|_| WmsError::InvalidLayerInput)?;
    for output_y in 0..output.height {
        // Advanced Mercator handling clips geographic coverages at 85 degrees,
        // while finite inverse-projection probes remain useful outside it.
        let world_y = output.envelope.max_y
            - (f64::from(output_y) + 0.5) / f64::from(output.height)
                * (output.envelope.max_y - output.envelope.min_y);
        if output.crs == CrsId::Epsg(3857)
            && matches!(source.crs, CrsId::Epsg(4326) | CrsId::Crs84)
            && world_y.abs() > 19_971_868.880_408_563
        {
            continue;
        }
        let row_start = usize::try_from(u64::from(output_y) * u64::from(output.width))
            .map_err(|_| WmsError::InvalidLayerInput)?;
        let mut run_start = None;
        let mut data = Vec::new();
        for (output_x, coordinate) in coordinates[row_start..row_start + output_width]
            .iter()
            .enumerate()
        {
            let inside = coordinate.x >= source.envelope.min_x
                && coordinate.x <= source.envelope.max_x
                && coordinate.y >= source.envelope.min_y
                && coordinate.y <= source.envelope.max_y;
            if inside {
                let x = raster_grid_index(
                    coordinate.x,
                    source.envelope.min_x,
                    source.envelope.max_x,
                    source.width,
                )?;
                let y = raster_grid_index(
                    source.envelope.max_y - coordinate.y,
                    0.0,
                    source.envelope.max_y - source.envelope.min_y,
                    source.height,
                )?;
                let index = usize::try_from(u64::from(y) * u64::from(source.width) + u64::from(x))
                    .map_err(|_| WmsError::InvalidLayerInput)?;
                data.extend_from_slice(samples[index].ok_or(WmsError::InvalidLayerInput)?);
                run_start.get_or_insert(output_x);
            } else if let Some(start) = run_start.take() {
                result.push(raster_row_chunk(
                    output_y,
                    start,
                    output_x,
                    band,
                    data_type,
                    std::mem::take(&mut data),
                )?);
            }
        }
        if let Some(start) = run_start {
            result.push(raster_row_chunk(
                output_y,
                start,
                output_width,
                band,
                data_type,
                data,
            )?);
        }
    }
    Ok(result)
}

fn raster_row_chunk(
    y: u32,
    start: usize,
    end: usize,
    band: usize,
    data_type: RasterDataType,
    data: Vec<u8>,
) -> Result<RasterChunk, WmsError> {
    Ok(RasterChunk {
        x: u32::try_from(start).map_err(|_| WmsError::InvalidLayerInput)?,
        y,
        width: u32::try_from(end.checked_sub(start).ok_or(WmsError::InvalidLayerInput)?)
            .map_err(|_| WmsError::InvalidLayerInput)?,
        height: 1,
        band,
        data_type,
        data,
    })
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn raster_grid_index(
    value: f64,
    minimum: f64,
    maximum: f64,
    dimension: u32,
) -> Result<u32, WmsError> {
    let normalized = (value - minimum) / (maximum - minimum);
    if !normalized.is_finite() || normalized < 0.0 || dimension == 0 {
        return Err(WmsError::InvalidLayerInput);
    }
    Ok((normalized * f64::from(dimension)).floor() as u32).map(|index| index.min(dimension - 1))
}

#[allow(clippy::too_many_lines)]
fn raster_symbolizer_model(
    symbolizer: &tastegeo_style::Symbolizer,
    schema: &CoverageSchema,
    query: &RasterQuery,
) -> Result<
    (
        tastegeo_render::RasterColorModel,
        f64,
        Option<tastegeo_render::RasterContrastEnhancement>,
    ),
    WmsError,
> {
    let mut opacity = 1.0;
    let mut entries = Vec::new();
    let mut red = None;
    let mut green = None;
    let mut blue = None;
    let mut gray = None;
    let mut contrast = None;
    for parameter in &symbolizer.parameters {
        match parameter {
            tastegeo_style::StyleParameter::SymbolOpacity(value) => opacity = *value,
            tastegeo_style::StyleParameter::ColorMapEntry(entry) => {
                entries.push(tastegeo_render::ColorMapEntry {
                    quantity: entry.quantity,
                    color: entry.color,
                    opacity: entry.opacity,
                });
            }
            tastegeo_style::StyleParameter::RasterChannel { channel, band } => {
                let zero_based = band.checked_sub(1).ok_or(WmsError::InvalidLayerInput)?;
                let target = match channel {
                    tastegeo_style::RasterChannel::Red => &mut red,
                    tastegeo_style::RasterChannel::Green => &mut green,
                    tastegeo_style::RasterChannel::Blue => &mut blue,
                    tastegeo_style::RasterChannel::Gray => &mut gray,
                };
                if target.replace(zero_based).is_some() {
                    return Err(WmsError::InvalidLayerInput);
                }
            }
            tastegeo_style::StyleParameter::RasterContrastEnhancement(enhancement) => {
                if contrast.is_some() {
                    return Err(WmsError::InvalidLayerInput);
                }
                contrast = Some(match enhancement {
                    tastegeo_style::RasterContrastEnhancement::Normalize => {
                        tastegeo_render::RasterContrastEnhancement::Normalize
                    }
                    tastegeo_style::RasterContrastEnhancement::Gamma(value) => {
                        tastegeo_render::RasterContrastEnhancement::Gamma(*value)
                    }
                });
            }
            _ => {}
        }
    }
    if gray.is_some() && (red.is_some() || green.is_some() || blue.is_some()) {
        return Err(WmsError::InvalidLayerInput);
    }
    if !entries.is_empty() {
        if contrast.is_some() {
            return Err(WmsError::InvalidLayerInput);
        }
        entries.sort_by(|left, right| left.quantity.total_cmp(&right.quantity));
        let band = gray
            .or_else(|| query.bands.first().copied())
            .ok_or(WmsError::InvalidLayerInput)?;
        return Ok((
            tastegeo_render::RasterColorModel::ColorMap {
                band,
                map_type: symbolizer
                    .parameters
                    .iter()
                    .find_map(|p| {
                        if let tastegeo_style::StyleParameter::RasterColorMapType(t) = p {
                            Some(*t)
                        } else {
                            None
                        }
                    })
                    .unwrap_or_default(),
                palette_steps: Some(
                    ((if symbolizer.parameters.iter().any(|parameter| {
                        matches!(
                            parameter,
                            tastegeo_style::StyleParameter::RasterExtendedColors(true)
                        )
                    }) || entries.len() >= 256
                    {
                        65_536u32
                    } else {
                        256u32
                    }) - 2)
                        .checked_div(
                            u32::try_from(entries.len().saturating_sub(1))
                                .map_err(|_| WmsError::InvalidLayerInput)?,
                        )
                        .unwrap_or(2)
                        .saturating_sub(1)
                        .max(1),
                ),
                entries,
            },
            opacity,
            None,
        ));
    }
    if red.is_some() || green.is_some() || blue.is_some() {
        let (Some(red), Some(green), Some(blue)) = (red, green, blue) else {
            return Err(WmsError::InvalidLayerInput);
        };
        if matches!(
            contrast,
            Some(tastegeo_render::RasterContrastEnhancement::Normalize)
        ) {
            return Err(WmsError::InvalidLayerInput);
        }
        return Ok((
            tastegeo_render::RasterColorModel::Rgb { red, green, blue },
            opacity,
            contrast,
        ));
    }
    if let Some(band) = gray {
        let maximum = raster_band_maximum(schema, band)?;
        return Ok((
            tastegeo_render::RasterColorModel::Gray {
                band,
                minimum: 0.0,
                maximum,
            },
            opacity,
            contrast,
        ));
    }
    if query.bands.len() >= 3 {
        if matches!(
            contrast,
            Some(tastegeo_render::RasterContrastEnhancement::Normalize)
        ) {
            return Err(WmsError::InvalidLayerInput);
        }
        return Ok((
            tastegeo_render::RasterColorModel::Rgb {
                red: query.bands[0],
                green: query.bands[1],
                blue: query.bands[2],
            },
            opacity,
            contrast,
        ));
    }
    let band = *query.bands.first().ok_or(WmsError::InvalidLayerInput)?;
    let maximum = raster_band_maximum(schema, band)?;
    // Real numbers have no range of their own: like GeoServer, spread what the map shows.
    if matches!(
        schema.bands[band].data_type,
        RasterDataType::Float32 | RasterDataType::Float64
    ) {
        contrast = contrast.or(Some(tastegeo_render::RasterContrastEnhancement::Normalize));
    }
    Ok((
        tastegeo_render::RasterColorModel::Gray {
            band,
            minimum: 0.0,
            maximum,
        },
        opacity,
        contrast,
    ))
}

fn raster_band_maximum(schema: &CoverageSchema, band: usize) -> Result<f64, WmsError> {
    Ok(
        match schema
            .bands
            .get(band)
            .ok_or(WmsError::InvalidLayerInput)?
            .data_type
        {
            RasterDataType::UInt8 => 255.0,
            RasterDataType::UInt16 => 65_535.0,
            RasterDataType::Int16 => f64::from(i16::MAX),
            RasterDataType::UInt32 => f64::from(u32::MAX),
            RasterDataType::Int32 => f64::from(i32::MAX),
            RasterDataType::Float32 | RasterDataType::Float64 => 1.0,
        },
    )
}

/// Executes a validated `GetMap` plan over already-authorized bounded layer inputs.
///
/// Data-store acquisition remains outside this pure service stage so cancellation, authorization,
/// and store capability negotiation can be enforced before materialized features enter rendering.
///
/// # Errors
///
/// Returns a stable WMS error for inconsistent inputs, invalid features, reprojection/rendering,
/// or output limits.
#[allow(clippy::too_many_lines)]
pub fn execute_get_map(
    plan: &GetMapPlan,
    inputs: &[LayerRenderInput],
    limits: MapExecutionLimits,
) -> Result<MapResponse, WmsError> {
    let background = map_background(plan);
    let inputs = inputs.iter().collect::<Vec<_>>();
    let image = render_vector_map_image(
        plan,
        &inputs,
        limits,
        background,
        None,
        &mut Vec::new(),
        None,
    )?;
    encode_map_image(plan, &image, limits)
}

/// Acquires catalog-resolved vector layers through one bounded store and executes `GetMap`.
///
/// # Errors
///
/// Returns a stable WMS error for broken catalog references, unsupported store capabilities,
/// invalid styles/schemas/features, cancellation, limits, or rendering failures.
pub async fn execute_vector_get_map_from_store<S: VectorStore + ?Sized>(
    plan: &GetMapPlan,
    catalog: &Catalog,
    store: &S,
    context: &QueryContext,
    limits: MapExecutionLimits,
) -> Result<MapResponse, WmsError> {
    let mut inputs = Vec::with_capacity(plan.layers.len());
    for requested in &plan.layers {
        inputs.push(
            load_vector_layer(
                plan,
                requested,
                catalog,
                store,
                context,
                limits.max_features_per_layer,
                limits.simplify,
            )
            .await?,
        );
    }
    vector_hint::apply(&mut inputs, plan, catalog, limits.simplify)?;
    execute_get_map(plan, &inputs, limits)
}

/// Routes each requested vector layer through the store named by its catalog resource.
///
/// # Errors
///
/// Returns a stable WMS error when a catalog store is absent or any bounded layer
/// acquisition or rendering contract fails.
pub async fn execute_vector_get_map_from_stores(
    plan: &GetMapPlan,
    catalog: &Catalog,
    stores: &std::collections::BTreeMap<String, std::sync::Arc<dyn VectorStore>>,
    context: &QueryContext,
    limits: MapExecutionLimits,
) -> Result<MapResponse, WmsError> {
    let mut inputs = Vec::with_capacity(plan.layers.len());
    for requested in &plan.layers {
        let layer = catalog
            .layers
            .get(&requested.name)
            .ok_or_else(|| WmsError::LayerNotDefined(requested.name.clone()))?;
        let resource = catalog
            .resources
            .get(&layer.resource)
            .ok_or(WmsError::InvalidLayerInput)?;
        let store = stores
            .get(&resource.store)
            .ok_or(WmsError::InvalidLayerInput)?;
        inputs.push(
            load_vector_layer(
                plan,
                requested,
                catalog,
                store.as_ref(),
                context,
                limits.max_features_per_layer,
                limits.simplify,
            )
            .await?,
        );
    }
    vector_hint::apply(&mut inputs, plan, catalog, limits.simplify)?;
    execute_get_map(plan, &inputs, limits)
}

/// Acquires vector and raster layers from catalog-named registries and renders
/// them in the exact request order.
///
/// The catalog resource kind selects the authoritative registry. Vector and
/// raster stores may share a public catalog key without making the route
/// ambiguous; a missing binding for the declared kind is rejected.
///
/// # Errors
///
/// A layer with more features than `max_features_per_layer` is drawn in batches of that many.
/// The second value names the layers of which some features are still left out.
///
/// Returns a stable WMS error for missing stores, invalid styles,
/// bounded acquisition failures, or mixed rendering limits.
#[allow(
    clippy::too_many_lines,
    reason = "acquisition and the choice of the drawing path read together"
)]
pub async fn execute_get_map_from_store_registries(
    plan: &GetMapPlan,
    catalog: &Catalog,
    vector_stores: &std::collections::BTreeMap<String, std::sync::Arc<dyn VectorStore>>,
    raster_stores: &std::collections::BTreeMap<String, std::sync::Arc<dyn RasterStore>>,
    context: &QueryContext,
    limits: MapExecutionLimits,
) -> Result<(MapResponse, Vec<String>), WmsError> {
    let mut vector_inputs = Vec::new();
    let mut raster_inputs = Vec::new();
    let mut incomplete = Vec::new();
    let mut batches = false;
    let mut order = Vec::with_capacity(plan.layers.len());
    for requested in &plan.layers {
        let layer = catalog
            .layers
            .get(&requested.name)
            .ok_or_else(|| WmsError::LayerNotDefined(requested.name.clone()))?;
        let resource = catalog
            .resources
            .get(&layer.resource)
            .ok_or(WmsError::InvalidLayerInput)?;
        match resource.kind {
            tastegeo_catalog::ResourceKind::Feature => {
                let store = vector_stores
                    .get(&resource.store)
                    .ok_or(WmsError::InvalidLayerInput)?;
                // A layer left unfinished cancels its own reading only.
                let context = QueryContext {
                    cancellation: context.cancellation.child_token(),
                    ..context.clone()
                };
                let mut opened =
                    open_vector_layer(plan, requested, catalog, store.as_ref(), &context, None)
                        .await?;
                // A heat map or point stacker is drawn once, from every feature.
                let more = if opened.input.transformation().is_some() {
                    let complete = opened
                        .gather(
                            plan,
                            limits.max_features_per_layer,
                            limits.simplify,
                            &context,
                        )
                        .await?;
                    if !complete {
                        incomplete.push(requested.name.clone());
                    }
                    false
                } else {
                    opened.fill(limits.max_features_per_layer, &context).await?
                };
                batches |= more;
                order.push(LayerSlot::Vector(vector_inputs.len()));
                vector_inputs.push((opened, more, context));
            }
            tastegeo_catalog::ResourceKind::Coverage => {
                let store = raster_stores
                    .get(&resource.store)
                    .ok_or(WmsError::InvalidLayerInput)?;
                let style_source = layer_style(requested, catalog)?;
                let mut parsed_style = tastegeo_style::parse_sld(
                    tastegeo_style::apply_env(style_source, &plan.env).as_bytes(),
                    tastegeo_style::ParseLimits::default(),
                )
                .map_err(|_| WmsError::RenderFailure)?;
                if let Some(color) = catalog
                    .resource_metadata
                    .get(&resource.name)
                    .and_then(|metadata| metadata.coverage_output_transparent_color)
                {
                    for symbolizer in parsed_style
                        .rules
                        .iter_mut()
                        .flat_map(|rule| &mut rule.symbolizers)
                        .filter(|symbolizer| {
                            symbolizer.kind == tastegeo_style::SymbolizerKind::Raster
                        })
                    {
                        symbolizer.parameters.push(
                            tastegeo_style::StyleParameter::RasterTransparentColor(color),
                        );
                    }
                }
                raster_inputs.push(
                    load_raster_layer(
                        plan,
                        requested,
                        store.as_ref(),
                        &resource.name,
                        parsed_style,
                        context,
                        native_format(catalog, resource),
                    )
                    .await?,
                );
                order.push(LayerSlot::Raster(raster_inputs.len() - 1));
            }
        }
    }
    for (opened, _, _) in &mut vector_inputs {
        opened
            .screen
            .apply(&mut opened.input, plan, catalog, limits.simplify)?;
    }
    if batches {
        let image = draw_batches(
            plan,
            catalog,
            &order,
            &mut vector_inputs,
            &raster_inputs,
            limits,
            &mut incomplete,
        )
        .await?;
        return Ok((encode_map_image(plan, &image, limits)?, incomplete));
    }
    let inputs = order
        .iter()
        .map(|slot| match slot {
            LayerSlot::Vector(index) => MixedLayerInput::Vector(&vector_inputs[*index].0.input),
            LayerSlot::Raster(index) => MixedLayerInput::Raster(&raster_inputs[*index]),
        })
        .collect::<Vec<_>>();
    Ok((execute_mixed_get_map(plan, &inputs, limits)?, incomplete))
}

enum LayerSlot {
    Vector(usize),
    Raster(usize),
}

/// Further batches of one map are read for this long; what is left then stays out. Ends well
/// before the server's 30 second request limit, so the client still gets what was drawn.
pub const BATCH_TIME: std::time::Duration = std::time::Duration::from_secs(20);

/// Draws the layers one after the other onto one canvas, and a large layer batch by batch, so
/// no more than one batch of it is in memory. The renderer draws feature by feature and places
/// the labels last, so the picture is the same as one drawn at once.
async fn draw_batches(
    plan: &GetMapPlan,
    catalog: &Catalog,
    order: &[LayerSlot],
    vectors: &mut [(OpenLayer<'_>, bool, QueryContext)],
    rasters: &[RasterRenderInput],
    limits: MapExecutionLimits,
    incomplete: &mut Vec<String>,
) -> Result<tastegeo_render::RasterImage, WmsError> {
    let started = std::time::Instant::now();
    let mut canvas = background_canvas(plan)?;
    let mut occupied = Vec::new();
    let mut labels = Vec::new();
    for (requested, slot) in plan.layers.iter().zip(order) {
        match slot {
            LayerSlot::Raster(index) => {
                let input = MixedLayerInput::Raster(&rasters[*index]);
                canvas = draw_layer(plan, requested, &input, limits, canvas, &mut occupied, None)?;
            }
            LayerSlot::Vector(index) => {
                let (opened, more, context) = &mut vectors[*index];
                let first = labels.len();
                loop {
                    let input = MixedLayerInput::Vector(&opened.input);
                    canvas = draw_layer(
                        plan,
                        requested,
                        &input,
                        limits,
                        canvas,
                        &mut occupied,
                        Some(&mut labels),
                    )?;
                    if !*more {
                        break;
                    }
                    if started.elapsed() >= BATCH_TIME || labels.len() >= limits.render.max_commands
                    {
                        incomplete.push(requested.name.clone());
                        break;
                    }
                    // What was read before a failure is still drawn.
                    let next = opened.fill(limits.max_features_per_layer, context).await;
                    // Except when the store went away: the whole map can be drawn a moment later,
                    // and part of it would stay in the tile cache.
                    if next == Err(WmsError::StoreUnavailable) {
                        return Err(WmsError::StoreUnavailable);
                    }
                    if next.is_err() {
                        incomplete.push(requested.name.clone());
                    }
                    *more = next.unwrap_or(false);
                    opened
                        .screen
                        .apply(&mut opened.input, plan, catalog, limits.simplify)?;
                }
                let layer_labels = labels.split_off(first);
                labels.extend(tastegeo_render::merge_label_groups(layer_labels));
            }
        }
    }
    let labels = tastegeo_render::RenderPlan {
        viewport: tastegeo_render::Viewport {
            width: plan.width,
            height: plan.height,
            scale_denominator: scale_denominator(plan)?,
        },
        commands: labels,
    };
    render_vector_stage(
        &labels,
        plan.bbox,
        [0; 4],
        Some(canvas),
        map_raster_limits(plan, limits.raster),
        &mut occupied,
    )
}

fn background_canvas(plan: &GetMapPlan) -> Result<tastegeo_render::RasterImage, WmsError> {
    let pixels = u64::from(plan.width) * u64::from(plan.height);
    Ok(tastegeo_render::RasterImage {
        width: plan.width,
        height: plan.height,
        rgba: map_background(plan)
            .repeat(usize::try_from(pixels).map_err(|_| WmsError::ImageLimit)?),
    })
}

/// Draws one layer over what `canvas` holds.
fn draw_layer(
    plan: &GetMapPlan,
    requested: &MapLayer,
    input: &MixedLayerInput<'_>,
    limits: MapExecutionLimits,
    mut canvas: tastegeo_render::RasterImage,
    occupied_labels: &mut Vec<[f64; 4]>,
    held_labels: Option<&mut Vec<tastegeo_render::DrawCommand>>,
) -> Result<tastegeo_render::RasterImage, WmsError> {
    let single_plan = GetMapPlan {
        layers: vec![requested.clone()],
        ..plan.clone()
    };
    match input {
        MixedLayerInput::Vector(input) => {
            if input.layer_name != requested.name || input.style_name != requested.style {
                return Err(WmsError::InvalidLayerInput);
            }
            render_vector_map_image(
                &single_plan,
                &[*input],
                limits,
                [0; 4],
                Some(canvas),
                occupied_labels,
                held_labels,
            )
        }
        MixedLayerInput::Raster(input) => {
            if input.layer_name != requested.name || input.style_name != requested.style {
                return Err(WmsError::InvalidLayerInput);
            }
            let overlay = render_raster_map_image(&single_plan, input, limits)?;
            tastegeo_render::composite_image(
                &mut canvas,
                &overlay,
                limits.raster.max_pixel_operations,
            )
            .map_err(|_| WmsError::RenderFailure)?;
            Ok(canvas)
        }
    }
}

async fn load_vector_layer<S: VectorStore + ?Sized>(
    plan: &GetMapPlan,
    requested: &MapLayer,
    catalog: &Catalog,
    store: &S,
    context: &QueryContext,
    max_features_per_layer: usize,
    simplify: tastegeo_render::SimplifyLimits,
) -> Result<LayerRenderInput, WmsError> {
    let limit = u64::try_from(max_features_per_layer).map_err(|_| WmsError::InvalidLayerInput)?;
    let mut opened =
        open_vector_layer(plan, requested, catalog, store, context, Some(limit)).await?;
    if opened.input.transformation().is_some() {
        opened
            .gather(plan, max_features_per_layer, simplify, context)
            .await?;
    } else {
        opened.fill(usize::MAX, context).await?;
    }
    Ok(opened.input)
}

/// A layer whose features are read in batches: `input` holds the batch read last.
struct OpenLayer<'a> {
    input: LayerRenderInput,
    stream: std::pin::Pin<Box<futures_util::stream::Peekable<BoundedFeatureStream>>>,
    dimensions: Option<&'a tastegeo_catalog::ResourceMetadata>,
    clip: Option<geo::MultiPolygon<f64>>,
    screen: vector_hint::Screen,
}

impl OpenLayer<'_> {
    /// Reads the whole layer in batches of `max` into what its transformation keeps of them;
    /// false when the time or a limit ended the reading early.
    async fn gather(
        &mut self,
        plan: &GetMapPlan,
        max: usize,
        simplify: tastegeo_render::SimplifyLimits,
        context: &QueryContext,
    ) -> Result<bool, WmsError> {
        let transformation = self
            .input
            .transformation()
            .filter(|transformation| transform::supported(transformation))
            .cloned()
            .ok_or(WmsError::RenderFailure)?;
        let started = std::time::Instant::now();
        let frame = map_frame(plan);
        let mut gathered = transform::Gathered::new(&transformation, frame);
        let mut more = self.fill(max, context).await?;
        let mut complete = true;
        loop {
            let features = project_features(plan, &self.input, simplify)?;
            gathered.add(&transformation, &features, frame);
            if !more {
                break;
            }
            if started.elapsed() >= BATCH_TIME {
                complete = false;
                break;
            }
            // What was read before a failure still counts.
            let next = self.fill(max, context).await;
            if next == Err(WmsError::StoreUnavailable) {
                return Err(WmsError::StoreUnavailable);
            }
            complete &= next.is_ok();
            more = next.unwrap_or(false);
        }
        self.input.features = Vec::new();
        self.input.gathered = Some(gathered);
        Ok(complete)
    }

    /// Replaces the batch with the next `max` features; true when more follow.
    async fn fill(&mut self, max: usize, context: &QueryContext) -> Result<bool, WmsError> {
        let mut features = Vec::new();
        let mut result = Ok(true);
        while features.len() < max {
            match self.stream.next().await {
                Some(Ok(feature)) => features.push(feature),
                Some(Err(error)) => {
                    result = Err(store_error(&error));
                    break;
                }
                None => {
                    result = Ok(false);
                    break;
                }
            }
        }
        if matches!(result, Ok(true)) {
            result = Ok(self.stream.as_mut().peek().await.is_some());
        }
        // Time and elevation of the feature type: only the requested (or default) values are drawn.
        self.input.features = match self.dimensions {
            Some(metadata) => dimension::filter_features(
                features,
                &metadata.vector_dimensions,
                &metadata.dimensions,
                &context.dimensions,
            ),
            None => features,
        };
        if let (Some(area), Some(attribute)) = (&self.clip, &self.input.schema.geometry_attribute) {
            self.input
                .features
                .retain_mut(|feature| match feature.values.get_mut(attribute) {
                    Some(Value::Geometry(geometry)) => tastegeo_geometry::clip(geometry, area)
                        .is_some_and(|part| {
                            *geometry = part;
                            true
                        }),
                    _ => false,
                });
        }
        result
    }
}

#[allow(clippy::too_many_lines, reason = "one query put together in order")]
async fn open_vector_layer<'a, S: VectorStore + ?Sized>(
    plan: &GetMapPlan,
    requested: &MapLayer,
    catalog: &'a Catalog,
    store: &S,
    context: &QueryContext,
    limit: Option<u64>,
) -> Result<OpenLayer<'a>, WmsError> {
    let layer = catalog
        .layers
        .get(&requested.name)
        .ok_or_else(|| WmsError::LayerNotDefined(requested.name.clone()))?;
    let resource = catalog
        .resources
        .get(&layer.resource)
        .ok_or(WmsError::InvalidLayerInput)?;
    let style_source = layer_style(requested, catalog)?;
    let mut parsed_style = tastegeo_style::parse_sld(
        tastegeo_style::apply_env(style_source, &plan.env).as_bytes(),
        tastegeo_style::ParseLimits::default(),
    )
    .map_err(|_| WmsError::RenderFailure)?;
    if let Some(factor) = plan.options.symbol_scale {
        parsed_style.rescale(factor);
    }
    // GeoServer's global `generic` style deliberately contains both raster
    // and vector rules. A vector request must not turn the raster branch into
    // an unsupported draw command merely because the SLD parser preserves it.
    // A heat map's raster rule colours the surface made from the features.
    for rule in &mut parsed_style.rules {
        if rule.transformation.is_none() {
            rule.symbolizers
                .retain(|symbolizer| symbolizer.kind != tastegeo_style::SymbolizerKind::Raster);
        }
    }
    parsed_style
        .rules
        .retain(|rule| !rule.symbolizers.is_empty());
    let mut schema = store
        .schema(context, &resource.name)
        .await
        .map_err(|error| store_error(&error))?;
    let source_crs = vector_source_crs(schema.crs, resource.native_crs.as_deref())?;
    schema.crs = Some(source_crs);
    if !tastegeo_crs::supports_transform(plan.crs, source_crs) {
        return Err(WmsError::InvalidLayerInput);
    }
    // A valid map envelope can cross the finite domain of a local projected
    // CRS (for example, a world Web Mercator tile over a UTM layer). In that
    // case no transformed BBOX can represent the request safely. Omit the
    // pushdown and rely on the bounded feature/scan limits; rendering still
    // reprojects every returned geometry into the requested map CRS.
    let padding = vector_hint::rendering_buffer(&parsed_style, scale_denominator(plan)?);
    let dx = (plan.bbox.max_x - plan.bbox.min_x) / f64::from(plan.width) * padding;
    let dy = (plan.bbox.max_y - plan.bbox.min_y) / f64::from(plan.height) * padding;
    let shown = plan.straight().bbox;
    let query_area = Envelope::new(
        shown.min_x - dx,
        shown.min_y - dy,
        shown.max_x + dx,
        shown.max_y + dy,
    );
    let query_bbox = transform_query_envelope(query_area, plan.crs, source_crs)
        .ok()
        .map(|mut bbox| {
            if let Some(wrapped) = wrapped_query_envelope(query_area, plan.crs, source_crs) {
                bbox.min_x = bbox.min_x.min(wrapped.min_x);
                bbox.max_x = bbox.max_x.max(wrapped.max_x);
            }
            bbox
        });
    let predicate = lower_map_filter(requested, &schema)?;
    let transformed = parsed_style
        .rules
        .iter()
        .any(|rule| rule.transformation.is_some());
    if requested.sort.iter().any(|sort| {
        !schema
            .attributes
            .iter()
            .any(|attribute| attribute.name == sort.property)
    }) {
        return Err(WmsError::InvalidParameter("SORTBY"));
    }
    let clip = options::clip_area(plan, source_crs)?;
    let query = Query {
        type_name: resource.name.clone(),
        properties: None,
        predicate,
        bbox: query_bbox.map(|bbox| (bbox, source_crs)),
        sort: requested.sort.clone(),
        offset: plan.options.start_index,
        limit: limit
            .filter(|_| !transformed)
            .into_iter()
            .chain(plan.options.max_features)
            .min(),
    };
    if !query
        .required_capabilities()
        .iter()
        .all(|capability| store.capabilities().supports(*capability))
    {
        return Err(WmsError::InvalidLayerInput);
    }
    let stream = store
        .query(context, query)
        .await
        .map_err(|error| store_error(&error))?;
    Ok(OpenLayer {
        input: LayerRenderInput {
            identifier_attribute: store.identifier_attribute(&resource.name),
            layer_name: requested.name.clone(),
            style_name: requested.style.clone(),
            schema,
            features: Vec::new(),
            style: parsed_style,
            source_crs,
            gathered: None,
        },
        stream: Box::pin(BoundedFeatureStream::new(stream, context).peekable()),
        dimensions: catalog
            .resource_metadata
            .get(&layer.resource)
            .filter(|metadata| !metadata.vector_dimensions.is_empty()),
        clip,
        screen: vector_hint::Screen::default(),
    })
}

fn layer_style<'a>(requested: &'a MapLayer, catalog: &'a Catalog) -> Result<&'a str, WmsError> {
    if let Some(sld) = &requested.sld {
        return Ok(sld);
    }
    catalog
        .styles
        .get(&requested.style)
        .map(|style| style.source.as_str())
        .ok_or_else(|| WmsError::StyleNotDefined(requested.style.clone()))
}

fn lower_map_filter(
    requested: &MapLayer,
    schema: &FeatureType,
) -> Result<Option<tastegeo_datastore_api::Predicate>, WmsError> {
    requested
        .filter
        .as_ref()
        .map(|filter| {
            let expression = normalize_resource_ids(&filter.expression, &requested.name);
            lower(&expression, schema).map_err(|_| WmsError::InvalidParameter(filter.parameter))
        })
        .transpose()
}

/// Features of one published vector layer inside `bbox` (given in `crs`), for vector tiles.
/// Geometries stay in the layer's source CRS, recorded in the returned schema's `crs`.
///
/// # Errors
/// Returns an error for unknown or non-vector layers, missing stores, CRS pairs the built-in
/// transforms cannot handle, or store failures and limits.
pub async fn query_layer_features(
    catalog: &Catalog,
    vector_stores: &std::collections::BTreeMap<String, std::sync::Arc<dyn VectorStore>>,
    layer_name: &str,
    bbox: Envelope,
    crs: CrsId,
    context: &QueryContext,
) -> Result<(FeatureType, BoundedFeatureStream), WmsError> {
    let layer = catalog
        .layers
        .get(layer_name)
        .ok_or_else(|| WmsError::LayerNotDefined(layer_name.to_owned()))?;
    let resource = catalog
        .resources
        .get(&layer.resource)
        .ok_or(WmsError::InvalidLayerInput)?;
    if resource.kind != tastegeo_catalog::ResourceKind::Feature {
        return Err(WmsError::InvalidLayerInput);
    }
    let store = vector_stores
        .get(&resource.store)
        .ok_or(WmsError::InvalidLayerInput)?;
    let mut schema = store
        .schema(context, &resource.name)
        .await
        .map_err(|error| store_error(&error))?;
    let source_crs = vector_source_crs(schema.crs, resource.native_crs.as_deref())?;
    schema.crs = Some(source_crs);
    if !tastegeo_crs::supports_transform(crs, source_crs) {
        return Err(WmsError::InvalidLayerInput);
    }
    let query = Query {
        type_name: resource.name.clone(),
        properties: None,
        predicate: None,
        bbox: transform_query_envelope(bbox, crs, source_crs)
            .ok()
            .map(|bbox| (bbox, source_crs)),
        sort: Vec::new(),
        offset: 0,
        limit: None,
    };
    if !query
        .required_capabilities()
        .iter()
        .all(|capability| store.capabilities().supports(*capability))
    {
        return Err(WmsError::InvalidLayerInput);
    }
    let stream = store
        .query(context, query)
        .await
        .map_err(|error| store_error(&error))?;
    Ok((schema, BoundedFeatureStream::new(stream, context)))
}

fn vector_source_crs(
    schema_crs: Option<CrsId>,
    catalog_native_crs: Option<&str>,
) -> Result<CrsId, WmsError> {
    schema_crs
        .or_else(|| catalog_native_crs.and_then(|value| value.parse().ok()))
        .ok_or(WmsError::InvalidLayerInput)
}

/// Projects an envelope by its edges, so curved projected edges stay inside.
///
/// # Errors
/// Returns an error when an edge lies outside the domain of a CRS.
pub fn transform_query_envelope(
    mut envelope: Envelope,
    source: CrsId,
    target: CrsId,
) -> Result<Envelope, WmsError> {
    const SEGMENTS: u32 = 16;
    if source == target {
        return Ok(envelope);
    }
    if source == CrsId::Epsg(3857) {
        const LIMIT: f64 = 20_037_508.342_789_244;
        envelope.min_x = envelope.min_x.clamp(-LIMIT, LIMIT);
        envelope.max_x = envelope.max_x.clamp(-LIMIT, LIMIT);
        envelope.min_y = envelope.min_y.clamp(-LIMIT, LIMIT);
        envelope.max_y = envelope.max_y.clamp(-LIMIT, LIMIT);
    }
    let mut boundary = Vec::with_capacity(68);
    for index in 0..=SEGMENTS {
        let fraction = f64::from(index) / f64::from(SEGMENTS);
        let x = envelope.min_x + (envelope.max_x - envelope.min_x) * fraction;
        let y = envelope.min_y + (envelope.max_y - envelope.min_y) * fraction;
        boundary.push(Coordinate::xy(x, envelope.min_y));
        boundary.push(Coordinate::xy(x, envelope.max_y));
        boundary.push(Coordinate::xy(envelope.min_x, y));
        boundary.push(Coordinate::xy(envelope.max_x, y));
    }
    let transformed = tastegeo_crs::transform_coordinates(
        &boundary,
        source,
        target,
        TransformLimits {
            max_coordinates: boundary.len(),
        },
    )
    .map_err(|_| WmsError::InvalidLayerInput)?;
    let first = transformed.first().ok_or(WmsError::InvalidLayerInput)?;
    let mut output = Envelope::new(first.x, first.y, first.x, first.y);
    for coordinate in &transformed[1..] {
        output.min_x = output.min_x.min(coordinate.x);
        output.min_y = output.min_y.min(coordinate.y);
        output.max_x = output.max_x.max(coordinate.x);
        output.max_y = output.max_y.max(coordinate.y);
    }
    Ok(output)
}

fn parse_label_language(value: Option<&str>) -> Result<Option<String>, WmsError> {
    let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    if value.len() > 64
        || !value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b','))
    {
        return Err(WmsError::InvalidParameter("LANGUAGE"));
    }
    Ok(Some(value.to_owned()))
}

fn request_label_style<'a>(
    style: &'a tastegeo_style::Style,
    language: Option<&str>,
) -> std::borrow::Cow<'a, tastegeo_style::Style> {
    use tastegeo_style::{LabelExpression, LabelFunction, StyleParameter};
    fn bind(expression: &mut LabelExpression, language: &str) {
        if let LabelExpression::Function(function, args) = expression {
            if *function == LabelFunction::Language {
                *expression = LabelExpression::Literal(language.to_owned());
            } else {
                for arg in args {
                    bind(arg, language);
                }
            }
        }
    }
    let Some(language) = language else {
        return std::borrow::Cow::Borrowed(style);
    };
    let mut style = style.clone();
    for parameter in style
        .rules
        .iter_mut()
        .flat_map(|r| &mut r.symbolizers)
        .flat_map(|s| &mut s.parameters)
    {
        if let StyleParameter::LabelExpression(expression) = parameter {
            bind(expression, language);
        }
    }
    std::borrow::Cow::Owned(style)
}

fn map_generalization_spans(plan: &GetMapPlan, source: CrsId) -> [f64; 2] {
    map_spans_with_padding(plan, source, 0.0)
}

fn map_spans_with_padding(plan: &GetMapPlan, source: CrsId, padding: f64) -> [f64; 2] {
    // Use the inverse affine coefficients before evaluating each probe. Moving
    // division after the probe multiplication changes threshold ties for tiny rings.
    let pixel_x = (plan.bbox.max_x - plan.bbox.min_x) / f64::from(plan.width);
    let pixel_y = (plan.bbox.max_y - plan.bbox.min_y) / f64::from(plan.height);
    let mut positions = Vec::new();
    for x in [-padding, f64::from(plan.width) / 2.0] {
        for y in [-padding, f64::from(plan.height) / 2.0] {
            for delta in [-0.5, 0.5] {
                positions.push(Coordinate::xy(
                    plan.bbox.min_x + (x + delta) * pixel_x,
                    plan.bbox.max_y - (y + delta) * pixel_y,
                ));
            }
        }
    }
    // Derivative probes extend half a screen pixel beyond the viewport.
    // GeoTools extrapolates inverse Mercator there; strict data-coordinate
    // validation must not accidentally disable generalization at +/-180 degrees.
    let transformed =
        if plan.crs == CrsId::Epsg(3857) && matches!(source, CrsId::Epsg(4326) | CrsId::Crs84) {
            Ok(positions
                .iter()
                .map(|point| {
                    Coordinate::xy(
                        (point.x / 6_378_137.0).to_degrees(),
                        (2.0 * (point.y / 6_378_137.0).exp().atan() - std::f64::consts::FRAC_PI_2)
                            .to_degrees(),
                    )
                })
                .collect::<Vec<_>>())
        } else {
            tastegeo_crs::transform_coordinates(
                &positions,
                plan.crs,
                source,
                tastegeo_crs::TransformLimits {
                    max_coordinates: positions.len(),
                },
            )
        };
    let Ok(points) = transformed else {
        return [0.0; 2];
    };
    let mut spans = [f64::INFINITY; 2];
    for pair in points.as_chunks::<2>().0 {
        spans[0] = spans[0].min((pair[0].x - pair[1].x).abs());
        spans[1] = spans[1].min((pair[0].y - pair[1].y).abs());
    }
    spans.map(|span| if span.is_finite() { span * 0.8 } else { 0.0 })
}

fn map_frame(plan: &GetMapPlan) -> transform::MapFrame {
    transform::MapFrame {
        bbox: plan.bbox,
        width: plan.width,
        height: plan.height,
    }
}

/// The features of one layer, generalized and in the CRS of the map.
fn project_features(
    plan: &GetMapPlan,
    input: &LayerRenderInput,
    simplify: tastegeo_render::SimplifyLimits,
) -> Result<Vec<tastegeo_render::RenderFeature>, WmsError> {
    let geometry_attribute = input
        .schema
        .geometry_attribute
        .as_ref()
        .ok_or(WmsError::InvalidLayerInput)?;
    let geometry_nullable = input
        .schema
        .attributes
        .iter()
        .find(|attribute| attribute.name == *geometry_attribute)
        .ok_or(WmsError::InvalidLayerInput)?
        .nullable;
    let mut render_features = Vec::with_capacity(input.features.len());
    let scale = scale_denominator(plan)?;
    let spans = map_generalization_spans(plan, input.source_crs);
    let shown = plan.straight().bbox;
    for feature in &input.features {
        feature
            .validate_structure(
                &input.schema,
                tastegeo_geometry::GeometryLimits {
                    max_coordinates: simplify.max_coordinates,
                    ..tastegeo_geometry::GeometryLimits::default()
                },
            )
            .map_err(|_| WmsError::InvalidFeatureData)?;
        let geometry = match feature.values.get(geometry_attribute) {
            Some(Value::Geometry(geometry)) => geometry,
            None | Some(Value::Null) if geometry_nullable => continue,
            None | Some(_) => return Err(WmsError::InvalidFeatureData),
        };
        let clipped = tastegeo_render::clip_geometry_for_map(
            geometry,
            input.source_crs,
            plan.crs,
            simplify.max_coordinates,
        )
        .map_err(|_| WmsError::RenderFailure)?;
        if clipped.envelope().is_none() {
            continue;
        }
        let generalized = tastegeo_render::generalize_geometry(&clipped, spans, simplify)
            .map_err(|_| WmsError::RenderFailure)?;
        let projected = tastegeo_render::reproject_geometry_for_map(
            &generalized,
            input.source_crs,
            plan.crs,
            simplify.max_coordinates,
        )
        .map_err(|_| WmsError::RenderFailure)?;
        let padding = vector_hint::rendering_buffer(&input.style, scale);
        let dx = (plan.bbox.max_x - plan.bbox.min_x) / f64::from(plan.width) * padding;
        let dy = (plan.bbox.max_y - plan.bbox.min_y) / f64::from(plan.height) * padding;
        let projected = tastegeo_render::wrap_geometry_for_map(
            &projected,
            plan.crs,
            Envelope::new(
                shown.min_x - dx,
                shown.min_y - dy,
                shown.max_x + dx,
                shown.max_y + dy,
            ),
            simplify.max_coordinates,
        )
        .map_err(|_| WmsError::RenderFailure)?;
        render_features.push(tastegeo_render::RenderFeature {
            feature: feature.clone(),
            geometry: plan.turn_geometry(projected),
        });
    }
    Ok(render_features)
}

#[allow(clippy::too_many_lines)]
fn render_vector_map_image(
    plan: &GetMapPlan,
    inputs: &[&LayerRenderInput],
    limits: MapExecutionLimits,
    background: [u8; 4],
    initial_canvas: Option<tastegeo_render::RasterImage>,
    occupied_labels: &mut Vec<[f64; 4]>,
    held_labels: Option<&mut Vec<tastegeo_render::DrawCommand>>,
) -> Result<tastegeo_render::RasterImage, WmsError> {
    let viewport = tastegeo_render::Viewport {
        width: plan.width,
        height: plan.height,
        scale_denominator: scale_denominator(plan)?,
    };
    let mut commands = Vec::new();
    // What earlier layers drew, when a heat map had to be composited between them.
    let mut base = initial_canvas;
    for requested in &plan.layers {
        let input = inputs
            .iter()
            .find(|input| input.layer_name == requested.name && input.style_name == requested.style)
            .ok_or(WmsError::InvalidLayerInput)?;
        if input.features.len() > limits.max_features_per_layer
            || input.schema.crs != Some(input.source_crs)
        {
            return Err(WmsError::InvalidLayerInput);
        }
        let render_features = project_features(plan, input, limits.simplify)?;
        let request_style = request_label_style(&input.style, plan.language.as_deref());
        let frame = map_frame(plan);
        let gathered = |transformation| {
            if let Some(gathered) = &input.gathered {
                return std::borrow::Cow::Borrowed(gathered);
            }
            let mut gathered = transform::Gathered::new(transformation, frame);
            gathered.add(transformation, &render_features, frame);
            std::borrow::Cow::Owned(gathered)
        };
        let mut layer_plan = match input.transformation() {
            Some(transformation) if !transform::supported(transformation) => {
                return Err(WmsError::RenderFailure);
            }
            // A heat map is a picture: draw what came before it, then the surface over it.
            Some(transformation) if transform::is_heatmap(transformation) => {
                let surface = transform::heatmap(transformation, &gathered(transformation), frame);
                let heat = heatmap_image(plan, &request_style, &surface, limits)?;
                let mut below = render_vector_stage(
                    &tastegeo_render::RenderPlan {
                        viewport,
                        commands: std::mem::take(&mut commands),
                    },
                    plan.bbox,
                    background,
                    base.take(),
                    map_raster_limits(plan, limits.raster),
                    occupied_labels,
                )?;
                tastegeo_render::composite_image(
                    &mut below,
                    &heat,
                    limits.raster.max_pixel_operations,
                )
                .map_err(|_| WmsError::RenderFailure)?;
                base = Some(below);
                continue;
            }
            Some(transformation) => {
                let (schema, stacked) =
                    transform::point_stacker(transformation, &gathered(transformation));
                tastegeo_render::build_plan(
                    &request_style,
                    &schema,
                    stacked,
                    viewport,
                    limits.render,
                )
            }
            None => tastegeo_render::build_plan(
                &request_style,
                &input.schema,
                render_features,
                viewport,
                limits.render,
            ),
        }
        .map_err(|_| WmsError::RenderFailure)?;
        // Clip paint geometry before generating dashes. Labels keep the original
        // geometry so a viewport edge cannot move their placement anchors.
        let padding =
            vector_hint::rendering_buffer(&input.style, viewport.scale_denominator) + 10.0;
        let dx = (plan.bbox.max_x - plan.bbox.min_x) / f64::from(plan.width) * padding;
        let dy = (plan.bbox.max_y - plan.bbox.min_y) / f64::from(plan.height) * padding;
        let paint_bounds = Envelope::new(
            plan.bbox.min_x - dx,
            plan.bbox.min_y - dy,
            plan.bbox.max_x + dx,
            plan.bbox.max_y + dy,
        );
        for command in &mut layer_plan.commands {
            if command.symbolizer != tastegeo_style::SymbolizerKind::Text {
                command.geometry = tastegeo_render::clip_geometry_for_rendering(
                    &command.geometry,
                    paint_bounds,
                    limits.simplify.max_coordinates,
                )
                .map_err(|_| WmsError::RenderFailure)?;
            }
        }
        if commands.len().saturating_add(layer_plan.commands.len()) > limits.render.max_commands {
            return Err(WmsError::RenderFailure);
        }
        commands.extend(layer_plan.commands);
    }
    if let Some(held) = held_labels {
        held.extend(commands.extract_if(.., |command| {
            command.symbolizer == tastegeo_style::SymbolizerKind::Text
        }));
    }
    render_vector_stage(
        &tastegeo_render::RenderPlan { viewport, commands },
        plan.bbox,
        background,
        base,
        map_raster_limits(plan, limits.raster),
        occupied_labels,
    )
}

fn render_vector_stage(
    plan: &tastegeo_render::RenderPlan,
    world: Envelope,
    background: [u8; 4],
    canvas: Option<tastegeo_render::RasterImage>,
    limits: tastegeo_render::RasterLimits,
    occupied: &mut Vec<[f64; 4]>,
) -> Result<tastegeo_render::RasterImage, WmsError> {
    match canvas {
        Some(canvas) => tastegeo_render::rasterize_on_canvas(plan, world, canvas, limits, occupied),
        None => tastegeo_render::rasterize_with_label_obstacles(
            plan, world, background, limits, occupied,
        ),
    }
    .map_err(|_| WmsError::RenderFailure)
}

/// Colours a `vec:Heatmap` surface (0–1 per map pixel) with the style's `RasterSymbolizer`.
fn heatmap_image(
    plan: &GetMapPlan,
    style: &tastegeo_style::Style,
    surface: &[f32],
    limits: MapExecutionLimits,
) -> Result<tastegeo_render::RasterImage, WmsError> {
    let scale = scale_denominator(plan)?;
    let symbolizer = style
        .rules
        .iter()
        .filter(|rule| {
            rule.min_scale.is_none_or(|minimum| scale >= minimum)
                && rule.max_scale.is_none_or(|maximum| scale < maximum)
        })
        .flat_map(|rule| &rule.symbolizers)
        .find(|symbolizer| symbolizer.kind == tastegeo_style::SymbolizerKind::Raster)
        .ok_or(WmsError::RenderFailure)?;
    let schema = CoverageSchema {
        name: "heatmap".into(),
        crs: plan.crs,
        envelope: plan.bbox,
        width: plan.width,
        height: plan.height,
        bands: vec![tastegeo_datastore_api::RasterBand {
            name: "value".into(),
            data_type: tastegeo_datastore_api::RasterDataType::Float32,
            no_data: None,
        }],
    };
    let query = RasterQuery {
        coverage_name: "heatmap".into(),
        envelope: plan.bbox,
        crs: plan.crs,
        width: plan.width,
        height: plan.height,
        bands: vec![0],
        resampling: tastegeo_datastore_api::ResamplingMethod::Nearest,
    };
    let chunk = tastegeo_datastore_api::RasterChunk {
        x: 0,
        y: 0,
        width: plan.width,
        height: plan.height,
        band: 0,
        data_type: tastegeo_datastore_api::RasterDataType::Float32,
        data: surface
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect(),
    };
    let (model, opacity, contrast) = raster_symbolizer_model(symbolizer, &schema, &query)?;
    tastegeo_render::render_raster_chunks_with_contrast(
        &schema,
        &query,
        &[chunk],
        &model,
        opacity,
        contrast,
        limits.raster.max_pixel_operations,
    )
    .map_err(|error| match error {
        tastegeo_render::RenderError::PixelLimit | tastegeo_render::RenderError::WorkLimit => {
            WmsError::ImageLimit
        }
        error => WmsError::RasterFailure(error),
    })
}

fn map_background(plan: &GetMapPlan) -> [u8; 4] {
    [
        plan.background[0],
        plan.background[1],
        plan.background[2],
        if plan.transparent && plan.format != MapFormat::Jpeg {
            0
        } else {
            255
        },
    ]
}

fn encode_map_image(
    plan: &GetMapPlan,
    image: &tastegeo_render::RasterImage,
    limits: MapExecutionLimits,
) -> Result<MapResponse, WmsError> {
    let (content_type, body) = plan
        .format
        .encode(
            image,
            Some(plan),
            limits.jpeg_quality,
            plan.background,
            limits.max_output_bytes,
        )
        .map_err(|_| WmsError::RenderFailure)?;
    Ok(MapResponse { content_type, body })
}

#[derive(Clone, Copy, Debug)]
pub enum MixedLayerInput<'a> {
    Vector(&'a LayerRenderInput),
    Raster(&'a RasterRenderInput),
}

/// Renders vector and raster inputs in the exact requested WMS layer order and source-over
/// composites their transparent RGBA stages before one final PNG or JPEG encoding.
///
/// # Errors
///
/// Returns a stable input, rendering, aggregate work-limit, or encoding error.
pub fn execute_mixed_get_map(
    plan: &GetMapPlan,
    inputs: &[MixedLayerInput<'_>],
    limits: MapExecutionLimits,
) -> Result<MapResponse, WmsError> {
    if inputs.len() != plan.layers.len() || inputs.is_empty() {
        return Err(WmsError::InvalidLayerInput);
    }
    let layer_count = u64::try_from(inputs.len()).map_err(|_| WmsError::ImageLimit)?;
    let pixels = u64::from(plan.width)
        .checked_mul(u64::from(plan.height))
        .ok_or(WmsError::ImageLimit)?;
    pixels
        .checked_mul(layer_count)
        .filter(|work| *work <= limits.raster.max_pixel_operations)
        .ok_or(WmsError::RenderFailure)?;
    let command_layers = usize::try_from(layer_count).map_err(|_| WmsError::RenderFailure)?;
    if command_layers > limits.render.max_commands {
        return Err(WmsError::RenderFailure);
    }
    if inputs
        .iter()
        .all(|input| matches!(input, MixedLayerInput::Vector(_)))
    {
        let vectors = inputs
            .iter()
            .map(|input| match input {
                MixedLayerInput::Vector(input) => Ok(*input),
                MixedLayerInput::Raster(_) => Err(WmsError::InvalidLayerInput),
            })
            .collect::<Result<Vec<_>, _>>()?;
        for (requested, input) in plan.layers.iter().zip(&vectors) {
            if input.layer_name != requested.name || input.style_name != requested.style {
                return Err(WmsError::InvalidLayerInput);
            }
        }
        let image = render_vector_map_image(
            plan,
            &vectors,
            limits,
            map_background(plan),
            None,
            &mut Vec::new(),
            None,
        )?;
        return encode_map_image(plan, &image, limits);
    }
    if let [MixedLayerInput::Raster(input)] = inputs
        && palette_layer(input)
    {
        return execute_raster_get_map(plan, input, limits);
    }
    let mut layer_limits = limits;
    layer_limits.raster.max_pixel_operations /= layer_count;
    layer_limits.render.max_commands /= command_layers;
    let mut canvas = background_canvas(plan)?;
    let mut occupied_labels = Vec::new();
    for (requested, input) in plan.layers.iter().zip(inputs) {
        canvas = draw_layer(
            plan,
            requested,
            input,
            layer_limits,
            canvas,
            &mut occupied_labels,
            None,
        )?;
    }
    encode_map_image(plan, &canvas, limits)
}

fn palette_layer(input: &RasterRenderInput) -> bool {
    input.style.rules.iter().all(|r| r.transformation.is_none())
        && input
            .style
            .rules
            .iter()
            .flat_map(|r| &r.symbolizers)
            .flat_map(|s| &s.parameters)
            .any(|p| matches!(p, tastegeo_style::StyleParameter::ColorMapEntry(_)))
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn flatten_palette(image: &mut tastegeo_render::RasterImage, background: [u8; 3]) {
    for pixel in image.rgba.as_chunks_mut::<4>().0 {
        let alpha = f32::from(pixel[3]) / 255.0;
        for (channel, bg) in pixel[..3].iter_mut().zip(background) {
            *channel = (f32::from(*channel) * alpha + f32::from(bg) * (1.0 - alpha)) as u8;
        }
        pixel[3] = 255;
    }
}

fn scale_denominator(plan: &GetMapPlan) -> Result<f64, WmsError> {
    // GeoTools' OGC scale uses the horizontal extent and image width even
    // when WMS requests non-square pixels. The larger axis selects different
    // scale-dependent symbols and stroke widths in tall or wide map requests.
    let resolution = (plan.bbox.max_x - plan.bbox.min_x) / f64::from(plan.width);
    let metres = match plan.crs.coordinate_unit() {
        Some(tastegeo_crs::CoordinateUnit::Metre) => resolution,
        Some(tastegeo_crs::CoordinateUnit::Degree) => resolution * 111_319.490_793_273_58,
        None => return Err(WmsError::InvalidParameter("CRS/SRS")),
    };
    let scale = metres / 0.000_28 * f64::from(plan.dpi) / 90.0;
    if scale.is_finite() && scale > 0.0 {
        Ok(scale)
    } else {
        Err(WmsError::InvalidParameter("BBOX"))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InfoFormat {
    Text,
    Html,
    Json,
    Gml,
    Gml311,
    TextXml,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FeatureInfoPlan {
    pub coverage_band_names: std::collections::BTreeMap<String, Vec<String>>,
    pub map: GetMapPlan,
    pub query_layers: Vec<String>,
    pub format: InfoFormat,
    pub pixel_x: u32,
    pub pixel_y: u32,
    pub feature_count: usize,
    pub buffer: u32,
    /// A missing or zero BUFFER uses the active style's estimated search radius.
    pub automatic_buffer: bool,
    pub property_names: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FeatureInfoLimits {
    pub map: GetMapLimits,
    pub max_feature_count: usize,
    pub max_features_per_layer: usize,
    pub max_buffer: u32,
    pub max_output_bytes: usize,
    pub max_coordinates: usize,
    pub max_render_pixel_operations: u64,
    pub render: tastegeo_render::RenderLimits,
    pub raster: tastegeo_render::RasterLimits,
}

impl FeatureInfoLimits {
    const fn simplify(self) -> tastegeo_render::SimplifyLimits {
        tastegeo_render::SimplifyLimits {
            max_coordinates: self.max_coordinates,
            max_operations: 20_000_000,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeatureInfoResponse {
    pub content_type: &'static str,
    pub body: Vec<u8>,
}

/// Parses the version-specific WMS `GetFeatureInfo` pixel and map context parameters.
///
/// # Errors
///
/// Returns a stable parameter, layer, format, or resource-limit error.
#[allow(
    clippy::too_many_lines,
    reason = "bounded WMS query and coverage metadata validation"
)]
pub fn plan_feature_info(
    context: &RequestContext,
    catalog: &Catalog,
    limits: FeatureInfoLimits,
) -> Result<FeatureInfoPlan, WmsError> {
    if context.service != Service::Wms || !context.operation.eq_ignore_ascii_case("GetFeatureInfo")
    {
        return Err(WmsError::InvalidOperation);
    }
    let map_context = RequestContext {
        workspace: context.workspace.clone(),
        request_id: context.request_id.clone(),
        service: context.service,
        operation: "GetMap".into(),
        version: context.version,
        parameters: context.parameters.clone(),
        encoding: context.encoding,
    };
    let map = plan_map(&map_context, catalog, limits.map, false)?;
    let requested_query_layers: Vec<&str> = required_parameter(context, "QUERY_LAYERS")?
        .split(',')
        .collect();
    if requested_query_layers.is_empty() {
        return Err(WmsError::InvalidParameter("QUERY_LAYERS"));
    }
    let mut query_layers = Vec::new();
    for name in requested_query_layers {
        if catalog.layers.contains_key(name) {
            query_layers.push(name.to_owned());
        } else if let Some(group) = catalog.layer_groups.get(name) {
            query_layers.extend(group.layers.iter().cloned());
        } else {
            return Err(WmsError::LayerNotDefined(name.into()));
        }
    }
    if query_layers.len() > limits.map.max_layers
        || query_layers
            .iter()
            .any(|name| !map.layers.iter().any(|layer| layer.name == *name))
    {
        return Err(WmsError::InvalidParameter("QUERY_LAYERS"));
    }
    if query_layers.iter().any(|name| {
        catalog
            .layers
            .get(name)
            .is_none_or(|layer| !layer.queryable)
    }) {
        return Err(WmsError::InvalidParameter("QUERY_LAYERS"));
    }
    let format = match optional_parameter(context, "INFO_FORMAT", "text/plain")?
        .to_ascii_lowercase()
        .replace(' ', "")
        .as_str()
    {
        "" | "text/plain" => InfoFormat::Text,
        "text/html" => InfoFormat::Html,
        "application/json" | "application/geo+json" => InfoFormat::Json,
        "application/vnd.ogc.gml" | "application/gml+xml" => InfoFormat::Gml,
        "application/vnd.ogc.gml/3.1.1" | "text/xml;subtype=gml/3.1.1" => InfoFormat::Gml311,
        "text/xml" => InfoFormat::TextXml,
        _ => return Err(WmsError::UnsupportedInfoFormat),
    };
    let (x_name, y_name) = if map.version == V111 {
        ("X", "Y")
    } else {
        ("I", "J")
    };
    let pixel_x = parse_dimension_zero(context, x_name)?;
    let pixel_y = parse_dimension_zero(context, y_name)?;
    if pixel_x >= map.width || pixel_y >= map.height {
        return Err(WmsError::InvalidParameter("I/J or X/Y"));
    }
    let feature_count = optional_parameter(context, "FEATURE_COUNT", "1")?
        .parse::<usize>()
        .ok()
        .map(|count| count.min(limits.max_feature_count))
        .ok_or(WmsError::InvalidParameter("FEATURE_COUNT"))?;
    let buffer = optional_parameter(context, "BUFFER", "0")?
        .parse::<u32>()
        .ok()
        .filter(|buffer| *buffer <= limits.max_buffer)
        .ok_or(WmsError::InvalidParameter("BUFFER"))?;
    let automatic_buffer = buffer == 0;
    let buffer = if automatic_buffer {
        3.min(limits.max_buffer)
    } else {
        buffer
    };
    let property_names = match optional_parameter(context, "PROPERTYNAME", "")? {
        "" => Vec::new(),
        value => {
            let names: Vec<String> = value
                .trim_matches(['(', ')'])
                .split(',')
                .map(str::to_owned)
                .collect();
            if names.iter().any(String::is_empty) || names.len() > 256 {
                return Err(WmsError::InvalidParameter("PROPERTYNAME"));
            }
            names
        }
    };
    Ok(FeatureInfoPlan {
        coverage_band_names: query_layers
            .iter()
            .filter_map(|name| {
                let layer = catalog.layers.get(name)?;
                let metadata = catalog.resource_metadata.get(&layer.resource)?;
                (!metadata.coverage_band_names.is_empty())
                    .then(|| (name.clone(), metadata.coverage_band_names.clone()))
            })
            .collect(),
        map,
        query_layers,
        format,
        pixel_x,
        pixel_y,
        feature_count,
        buffer,
        automatic_buffer,
        property_names,
    })
}

fn parse_dimension_zero(context: &RequestContext, name: &'static str) -> Result<u32, WmsError> {
    required_parameter(context, name)?
        .parse::<u32>()
        .map_err(|_| WmsError::InvalidParameter(name))
}

struct FeatureInfoHit {
    identifier_attribute: Option<String>,
    raster: bool,
    layer: String,
    feature: Feature,
    geometry: tastegeo_geometry::Geometry,
    geometry_attribute: String,
}

/// Selects bounded feature hits around the requested pixel and encodes text or `GeoJSON`.
///
/// # Errors
///
/// Returns an input, geometry, encoding, or output-limit error.
#[allow(clippy::too_many_lines)]
pub fn execute_feature_info(
    plan: &FeatureInfoPlan,
    inputs: &[LayerRenderInput],
    limits: FeatureInfoLimits,
) -> Result<FeatureInfoResponse, WmsError> {
    let hits = collect_vector_feature_info_hits(plan, inputs, limits)?;
    encode_feature_info_response(
        plan.format,
        plan.map.crs,
        &hits,
        &plan.property_names,
        limits.max_coordinates,
        limits.max_output_bytes,
    )
}

#[allow(
    clippy::too_many_lines,
    reason = "one bounded loop checks every layer's hits under shared limits"
)]
fn collect_vector_feature_info_hits(
    plan: &FeatureInfoPlan,
    inputs: &[LayerRenderInput],
    limits: FeatureInfoLimits,
) -> Result<Vec<FeatureInfoHit>, WmsError> {
    let viewport = tastegeo_render::Viewport {
        width: plan.map.width,
        height: plan.map.height,
        scale_denominator: scale_denominator(&plan.map)?,
    };
    let span_x = plan.map.bbox.max_x - plan.map.bbox.min_x;
    let span_y = plan.map.bbox.max_y - plan.map.bbox.min_y;
    let x = plan.map.bbox.min_x + f64::from(plan.pixel_x) / f64::from(plan.map.width) * span_x;
    let y = plan.map.bbox.max_y - f64::from(plan.pixel_y) / f64::from(plan.map.height) * span_y;
    let mut hits = Vec::new();
    let render_pixels = u64::from(plan.map.width) * u64::from(plan.map.height);
    let mut render_work = 0_u64;
    for layer in &plan.query_layers {
        if hits.len() >= plan.feature_count {
            break;
        }
        let input = inputs
            .iter()
            .find(|input| input.layer_name == *layer)
            .ok_or(WmsError::InvalidLayerInput)?;
        if input.features.len() > limits.max_features_per_layer
            || input.schema.crs != Some(input.source_crs)
        {
            return Err(WmsError::InvalidLayerInput);
        }
        // A transformed layer answers with what the map draws: stacked points, or the heat value.
        if let Some(transformation) = input.transformation() {
            hits.extend(transformed_feature_info_hits(
                plan,
                input,
                transformation,
                viewport,
                limits,
                &mut render_work,
                render_pixels,
            )?);
            continue;
        }
        let geometry_attribute = input
            .schema
            .geometry_attribute
            .as_ref()
            .ok_or(WmsError::InvalidLayerInput)?;
        // Label-only query rules acquire a default point symbol. Its extent
        // must also participate in the datastore prefilter, before rendering.
        let query_style = feature_info_style(
            &input.style,
            &tastegeo_geometry::Geometry::Point(Some(Coordinate::xy(0.0, 0.0))),
        );
        let symbol_radius =
            vector_hint::feature_info_radius(&input.style, viewport.scale_denominator)
                .max(vector_hint::feature_info_radius(
                    &query_style,
                    viewport.scale_denominator,
                ))
                .min(f64::from(limits.raster.max_symbol_size));
        let padding_x =
            (f64::from(plan.buffer) + symbol_radius) / f64::from(plan.map.width) * span_x;
        let padding_y =
            (f64::from(plan.buffer) + symbol_radius) / f64::from(plan.map.height) * span_y;
        let query = Envelope::new(x - padding_x, y - padding_y, x + padding_x, y + padding_y);
        if plan.property_names.iter().any(|requested| {
            !input
                .schema
                .attributes
                .iter()
                .any(|attribute| attribute.name == *requested)
        }) {
            return Err(WmsError::InvalidParameter("PROPERTYNAME"));
        }
        let source_query = transform_query_envelope(query, plan.map.crs, input.source_crs)?;
        let wrapped_query = wrapped_query_envelope(query, plan.map.crs, input.source_crs);
        // With an order, the feature drawn last is on top and comes first, as in GeoServer.
        let ordered = plan
            .map
            .layers
            .iter()
            .any(|requested| requested.name == *layer && !requested.sort.is_empty());
        let count = input.features.len();
        let features = (0..count)
            .map(|index| &input.features[if ordered { count - 1 - index } else { index }]);
        for feature in features {
            feature
                .validate_structure(
                    &input.schema,
                    tastegeo_geometry::GeometryLimits {
                        max_coordinates: limits.max_coordinates,
                        ..tastegeo_geometry::GeometryLimits::default()
                    },
                )
                .map_err(|_| WmsError::InvalidFeatureData)?;
            let Some(Value::Geometry(geometry)) = feature.values.get(geometry_attribute) else {
                return Err(WmsError::InvalidFeatureData);
            };
            if geometry.envelope().is_none_or(|envelope| {
                !envelope.intersects(source_query)
                    && wrapped_query.is_none_or(|wrapped| !envelope.intersects(wrapped))
            }) {
                continue;
            }
            let projected = tastegeo_render::reproject_geometry_for_map(
                geometry,
                input.source_crs,
                plan.map.crs,
                limits.max_coordinates,
            )
            .map_err(|_| WmsError::RenderFailure)?;
            let uses_painted_query = matches!(
                geometry,
                tastegeo_geometry::Geometry::Point(_)
                    | tastegeo_geometry::Geometry::MultiPoint(_)
                    | tastegeo_geometry::Geometry::LineString(_)
                    | tastegeo_geometry::Geometry::MultiLineString(_)
                    | tastegeo_geometry::Geometry::Polygon(_)
                    | tastegeo_geometry::Geometry::MultiPolygon(_)
            );
            let visible = if uses_painted_query {
                rendered_feature_hits(
                    input,
                    feature,
                    &projected,
                    viewport,
                    plan,
                    limits,
                    &mut render_work,
                    render_pixels,
                )?
            } else {
                let base_query = Envelope::new(
                    x - f64::from(plan.buffer) / f64::from(plan.map.width) * span_x,
                    y - f64::from(plan.buffer) / f64::from(plan.map.height) * span_y,
                    x + f64::from(plan.buffer) / f64::from(plan.map.width) * span_x,
                    y + f64::from(plan.buffer) / f64::from(plan.map.height) * span_y,
                );
                let source_query =
                    transform_query_envelope(base_query, plan.map.crs, input.source_crs)?;
                let intersects = feature_info_geometry_matches(input, feature, source_query)?
                    || match wrapped_query_envelope(base_query, plan.map.crs, input.source_crs) {
                        Some(wrapped) => feature_info_geometry_matches(input, feature, wrapped)?,
                        None => false,
                    };
                intersects
                    && active_feature_info_rule(
                        input,
                        feature,
                        &projected,
                        viewport,
                        limits,
                        &mut render_work,
                    )?
            };
            if visible {
                hits.push(FeatureInfoHit {
                    identifier_attribute: input.identifier_attribute.clone(),
                    raster: false,
                    layer: layer.clone(),
                    feature: feature.clone(),
                    geometry: tastegeo_render::reproject_geometry(
                        geometry,
                        input.source_crs,
                        plan.map.crs,
                        limits.max_coordinates,
                    )
                    .map_err(|_| WmsError::RenderFailure)?,
                    geometry_attribute: geometry_attribute.clone(),
                });
                if hits.len() >= plan.feature_count {
                    break;
                }
            }
        }
    }
    hits.truncate(plan.feature_count);
    Ok(hits)
}

fn wrapped_query_envelope(query: Envelope, crs: CrsId, target: CrsId) -> Option<Envelope> {
    let edge = match crs {
        CrsId::Epsg(3857) => 20_037_508.342_789_244,
        CrsId::Epsg(4326) | CrsId::Crs84 => 180.0,
        CrsId::Epsg(_) | CrsId::UserDefinedTm(_) => return None,
    };
    if query.max_x - query.min_x >= edge * 2.0 {
        // A shifted full-world view may start inside the canonical world and
        // end beyond its east seam. Clamping that one envelope loses western
        // features which must be repeated in the visible world copy.
        return transform_query_envelope(
            Envelope::new(-edge, query.min_y, edge, query.max_y),
            crs,
            target,
        )
        .ok();
    }
    let shift = if query.max_x > edge {
        -edge * 2.0
    } else if query.min_x < -edge {
        edge * 2.0
    } else {
        return None;
    };
    transform_query_envelope(
        Envelope::new(
            query.min_x + shift,
            query.min_y,
            query.max_x + shift,
            query.max_y,
        ),
        crs,
        target,
    )
    .ok()
}

fn feature_info_geometry_matches(
    input: &LayerRenderInput,
    feature: &Feature,
    query: Envelope,
) -> Result<bool, WmsError> {
    use tastegeo_datastore_api::{Predicate, SpatialRelation, evaluate_predicate};
    let geometry = tastegeo_geometry::Geometry::Polygon(vec![vec![
        Coordinate::xy(query.min_x, query.min_y),
        Coordinate::xy(query.max_x, query.min_y),
        Coordinate::xy(query.max_x, query.max_y),
        Coordinate::xy(query.min_x, query.max_y),
        Coordinate::xy(query.min_x, query.min_y),
    ]]);
    evaluate_predicate(
        &Predicate::Spatial {
            property: input
                .schema
                .geometry_attribute
                .clone()
                .ok_or(WmsError::InvalidLayerInput)?,
            relation: SpatialRelation::Intersects,
            geometry,
            crs: input.source_crs,
        },
        feature,
        &input.schema,
    )
    .map_err(|_| WmsError::InvalidFeatureData)
}

fn active_feature_info_rule(
    input: &LayerRenderInput,
    feature: &Feature,
    geometry: &tastegeo_geometry::Geometry,
    viewport: tastegeo_render::Viewport,
    limits: FeatureInfoLimits,
    work: &mut u64,
) -> Result<bool, WmsError> {
    *work = work
        .checked_add(u64::from(viewport.width) * u64::from(viewport.height))
        .filter(|work| *work <= limits.max_render_pixel_operations)
        .ok_or(WmsError::ImageLimit)?;
    // Preserve the bounded line fallback; points and polygons use the query
    // raster path above so thin outlines do not expand their hit geometry.
    let rendered = tastegeo_render::build_plan(
        &input.style,
        &input.schema,
        [tastegeo_render::RenderFeature {
            feature: feature.clone(),
            geometry: geometry.clone(),
        }],
        viewport,
        limits.render,
    )
    .map_err(|_| WmsError::RenderFailure)?;
    Ok(!rendered.commands.is_empty())
}

/// `GetFeatureInfo` on a layer drawn through a rendering transformation: the stacked point under
/// the click (with `count`), or the heat map's value (0–1) at the clicked pixel.
#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "the hit test's shared limits and work counters"
)]
fn transformed_feature_info_hits(
    plan: &FeatureInfoPlan,
    input: &LayerRenderInput,
    transformation: &tastegeo_style::Transformation,
    viewport: tastegeo_render::Viewport,
    limits: FeatureInfoLimits,
    render_work: &mut u64,
    render_pixels: u64,
) -> Result<Vec<FeatureInfoHit>, WmsError> {
    if !transform::supported(transformation) {
        return Err(WmsError::RenderFailure);
    }
    let frame = map_frame(&plan.map);
    let gathered = if let Some(gathered) = &input.gathered {
        std::borrow::Cow::Borrowed(gathered)
    } else {
        let mut gathered = transform::Gathered::new(transformation, frame);
        gathered.add(
            transformation,
            &project_features(&plan.map, input, limits.simplify())?,
            frame,
        );
        std::borrow::Cow::Owned(gathered)
    };
    if transform::is_heatmap(transformation) {
        let surface = transform::heatmap(transformation, &gathered, frame);
        let at = usize::try_from(plan.pixel_y)
            .ok()
            .zip(usize::try_from(plan.pixel_x).ok())
            .and_then(|(row, column)| {
                surface.get(row * usize::try_from(plan.map.width).ok()? + column)
            })
            .copied()
            .unwrap_or(0.0);
        if at <= 0.0 {
            return Ok(Vec::new());
        }
        let span_x = plan.map.bbox.max_x - plan.map.bbox.min_x;
        let span_y = plan.map.bbox.max_y - plan.map.bbox.min_y;
        let point = tastegeo_geometry::Geometry::Point(Some(tastegeo_geometry::Coordinate::xy(
            plan.map.bbox.min_x
                + (f64::from(plan.pixel_x) + 0.5) / f64::from(plan.map.width) * span_x,
            plan.map.bbox.max_y
                - (f64::from(plan.pixel_y) + 0.5) / f64::from(plan.map.height) * span_y,
        )));
        return Ok(vec![FeatureInfoHit {
            identifier_attribute: None,
            raster: false,
            layer: input.layer_name.clone(),
            feature: Feature {
                id: format!("{}.heatmap", input.layer_name),
                values: std::collections::BTreeMap::from([
                    ("geom".to_owned(), Value::Geometry(point.clone())),
                    ("value".to_owned(), Value::Float64(f64::from(at))),
                ]),
            },
            geometry: point,
            geometry_attribute: "geom".into(),
        }]);
    }
    let (mut schema, stacked) = transform::point_stacker(transformation, &gathered);
    schema.crs = Some(plan.map.crs);
    let stacked_input = LayerRenderInput {
        identifier_attribute: None,
        layer_name: input.layer_name.clone(),
        style_name: input.style_name.clone(),
        schema,
        features: Vec::new(),
        style: input.style.clone(),
        source_crs: plan.map.crs,
        gathered: None,
    };
    let mut hits = Vec::new();
    for stack in stacked {
        if rendered_feature_hits(
            &stacked_input,
            &stack.feature,
            &stack.geometry,
            viewport,
            plan,
            limits,
            render_work,
            render_pixels,
        )? {
            hits.push(FeatureInfoHit {
                identifier_attribute: None,
                raster: false,
                layer: input.layer_name.clone(),
                feature: stack.feature,
                geometry: stack.geometry,
                geometry_attribute: "geom".into(),
            });
            if hits.len() == plan.feature_count {
                break;
            }
        }
    }
    Ok(hits)
}

fn encode_feature_info_response(
    format: InfoFormat,
    crs: CrsId,
    hits: &[FeatureInfoHit],
    property_names: &[String],
    max_coordinates: usize,
    max_output_bytes: usize,
) -> Result<FeatureInfoResponse, WmsError> {
    let (content_type, body) = match format {
        InfoFormat::Text => ("text/plain", encode_feature_info_text(hits)),
        InfoFormat::Html => ("text/html", encode_feature_info_html(hits, property_names)),
        InfoFormat::Json => (
            "application/json",
            encode_feature_info_json(hits, property_names, max_coordinates, crs)?,
        ),
        InfoFormat::Gml => (
            "application/vnd.ogc.gml",
            encode_feature_info_gml(hits, property_names),
        ),
        InfoFormat::Gml311 => (
            "application/vnd.ogc.gml/3.1.1",
            encode_feature_info_gml_311(hits, property_names),
        ),
        InfoFormat::TextXml => ("text/xml", encode_feature_info_gml(hits, property_names)),
    };
    if body.len() > max_output_bytes {
        return Err(WmsError::OutputLimit);
    }
    Ok(FeatureInfoResponse { content_type, body })
}

/// Acquires queryable catalog layers through one bounded vector store and executes
/// `GetFeatureInfo` using the same style and rendered-hit semantics as `GetMap`.
///
/// # Errors
///
/// Returns a stable WMS error for catalog/store/style/schema/feature inconsistencies, missing
/// capabilities, cancellation, resource limits, or response encoding failures.
pub async fn execute_feature_info_from_store<S: VectorStore + ?Sized>(
    plan: &FeatureInfoPlan,
    catalog: &Catalog,
    store: &S,
    context: &QueryContext,
    limits: FeatureInfoLimits,
) -> Result<FeatureInfoResponse, WmsError> {
    let mut inputs = Vec::with_capacity(plan.query_layers.len());
    for layer_name in &plan.query_layers {
        let requested = plan
            .map
            .layers
            .iter()
            .find(|layer| layer.name == *layer_name)
            .ok_or(WmsError::InvalidLayerInput)?;
        inputs.push(
            load_vector_layer(
                &plan.map,
                requested,
                catalog,
                store,
                context,
                limits.max_features_per_layer,
                limits.simplify(),
            )
            .await?,
        );
    }
    vector_hint::feature_info(&mut inputs, &plan.map, catalog, limits.max_coordinates)?;
    execute_feature_info(plan, &inputs, limits)
}

/// Routes every query layer through its catalog-named vector store before hit testing.
///
/// # Errors
///
/// Returns a stable WMS error for missing stores or bounded query/render failures.
pub async fn execute_feature_info_from_stores(
    plan: &FeatureInfoPlan,
    catalog: &Catalog,
    stores: &std::collections::BTreeMap<String, std::sync::Arc<dyn VectorStore>>,
    context: &QueryContext,
    limits: FeatureInfoLimits,
) -> Result<FeatureInfoResponse, WmsError> {
    let mut inputs = Vec::with_capacity(plan.query_layers.len());
    for layer_name in &plan.query_layers {
        let requested = plan
            .map
            .layers
            .iter()
            .find(|layer| layer.name == *layer_name)
            .ok_or(WmsError::InvalidLayerInput)?;
        let layer = catalog
            .layers
            .get(layer_name)
            .ok_or_else(|| WmsError::LayerNotDefined(layer_name.clone()))?;
        let resource = catalog
            .resources
            .get(&layer.resource)
            .ok_or(WmsError::InvalidLayerInput)?;
        let store = stores
            .get(&resource.store)
            .ok_or(WmsError::InvalidLayerInput)?;
        inputs.push(
            load_vector_layer(
                &plan.map,
                requested,
                catalog,
                store.as_ref(),
                context,
                limits.max_features_per_layer,
                limits.simplify(),
            )
            .await?,
        );
    }
    vector_hint::feature_info(&mut inputs, &plan.map, catalog, limits.max_coordinates)?;
    execute_feature_info(plan, &inputs, limits)
}

/// Executes one normalized `GetFeatureInfo` response for a local vector/raster layer mixture.
///
/// Raster stores with an opaque feature-info protocol remain on the dedicated all-raster path;
/// this path combines only bounded raster-window samples with ordinary vector feature hits.
///
/// # Errors
///
/// Returns a stable WMS error for missing catalog/store routes, opaque raster delegates,
/// invalid schemas or styles, bounded query failures, or response limits.
pub async fn execute_mixed_feature_info_from_store_registries(
    plan: &FeatureInfoPlan,
    catalog: &Catalog,
    vector_stores: &std::collections::BTreeMap<String, std::sync::Arc<dyn VectorStore>>,
    raster_stores: &std::collections::BTreeMap<String, std::sync::Arc<dyn RasterStore>>,
    context: &QueryContext,
    limits: FeatureInfoLimits,
) -> Result<FeatureInfoResponse, WmsError> {
    let mut vector_inputs = Vec::new();
    let mut vector_layers = Vec::new();
    let mut hits = Vec::new();
    for layer_name in &plan.query_layers {
        let requested = plan
            .map
            .layers
            .iter()
            .find(|layer| layer.name == *layer_name)
            .ok_or(WmsError::InvalidLayerInput)?;
        let layer = catalog
            .layers
            .get(layer_name)
            .ok_or_else(|| WmsError::LayerNotDefined(layer_name.clone()))?;
        let resource = catalog
            .resources
            .get(&layer.resource)
            .ok_or(WmsError::InvalidLayerInput)?;
        match resource.kind {
            tastegeo_catalog::ResourceKind::Feature => {
                let store = vector_stores
                    .get(&resource.store)
                    .ok_or(WmsError::InvalidLayerInput)?;
                vector_inputs.push(
                    load_vector_layer(
                        &plan.map,
                        requested,
                        catalog,
                        store.as_ref(),
                        context,
                        limits.max_features_per_layer,
                        limits.simplify(),
                    )
                    .await?,
                );
                vector_layers.push(layer_name.clone());
            }
            tastegeo_catalog::ResourceKind::Coverage => {
                let store = raster_stores
                    .get(&resource.store)
                    .ok_or(WmsError::InvalidLayerInput)?;
                if store.capabilities().supports(Capability::RasterFeatureInfo) {
                    return Err(WmsError::InvalidLayerInput);
                }
                let mut raster_plan = plan.clone();
                raster_plan.query_layers = vec![layer_name.clone()];
                hits.extend(
                    collect_local_raster_feature_info_hits(
                        &raster_plan,
                        std::slice::from_ref(&resource.name),
                        store.as_ref(),
                        context,
                    )
                    .await?,
                );
            }
        }
    }
    if !vector_layers.is_empty() {
        vector_hint::feature_info(
            &mut vector_inputs,
            &plan.map,
            catalog,
            limits.max_coordinates,
        )?;
        let mut vector_plan = plan.clone();
        vector_plan.query_layers = vector_layers;
        hits.extend(collect_vector_feature_info_hits(
            &vector_plan,
            &vector_inputs,
            limits,
        )?);
    }
    hits.sort_by_key(|hit| {
        plan.query_layers
            .iter()
            .position(|layer| layer == &hit.layer)
            .unwrap_or(usize::MAX)
    });
    hits.truncate(plan.feature_count);
    encode_feature_info_response(
        plan.format,
        plan.map.crs,
        &hits,
        &plan.property_names,
        limits.max_coordinates,
        limits.max_output_bytes,
    )
}

/// Delegates one catalog coverage `GetFeatureInfo` request to a capable bounded raster backend.
///
/// # Errors
///
/// Returns a stable WMS error for multiple query layers, unsupported formats, missing
/// capabilities, invalid bounds, cancellation, upstream failures, or output limits.
pub async fn execute_raster_feature_info_from_store<S: RasterStore + ?Sized>(
    plan: &FeatureInfoPlan,
    coverage_name: &str,
    store: &S,
    context: &QueryContext,
    max_output_bytes: usize,
) -> Result<FeatureInfoResponse, WmsError> {
    if plan.query_layers.len() != 1 {
        return Err(WmsError::InvalidLayerInput);
    }
    execute_raster_feature_info_batch_from_store(
        plan,
        &[coverage_name.to_owned()],
        store,
        context,
        max_output_bytes,
    )
    .await
}

/// Delegates same-backend raster query layers as one upstream feature-info operation.
///
/// # Errors
///
/// Returns a stable WMS error when layer cardinality, backend capability, request context,
/// cancellation, upstream response, or aggregate output validation fails.
pub async fn execute_raster_feature_info_batch_from_store<S: RasterStore + ?Sized>(
    plan: &FeatureInfoPlan,
    coverage_names: &[String],
    store: &S,
    context: &QueryContext,
    max_output_bytes: usize,
) -> Result<FeatureInfoResponse, WmsError> {
    if coverage_names.is_empty() || plan.query_layers.len() != coverage_names.len() {
        return Err(WmsError::InvalidLayerInput);
    }
    if !store.capabilities().supports(Capability::RasterFeatureInfo) {
        return execute_local_raster_feature_info(
            plan,
            coverage_names,
            store,
            context,
            max_output_bytes,
        )
        .await;
    }
    let format = match plan.format {
        InfoFormat::Text => RasterFeatureInfoFormat::Text,
        InfoFormat::Html => RasterFeatureInfoFormat::Html,
        InfoFormat::Json => RasterFeatureInfoFormat::Json,
        InfoFormat::Gml | InfoFormat::Gml311 | InfoFormat::TextXml => RasterFeatureInfoFormat::Gml,
    };
    let queries = coverage_names
        .iter()
        .map(|coverage_name| RasterFeatureInfoQuery {
            coverage_name: coverage_name.clone(),
            envelope: plan.map.bbox,
            crs: plan.map.crs,
            width: plan.map.width,
            height: plan.map.height,
            pixel_x: plan.pixel_x,
            pixel_y: plan.pixel_y,
            feature_count: plan.feature_count,
            buffer: plan.buffer,
            format,
            property_names: plan.property_names.clone(),
            max_output_bytes,
        })
        .collect();
    let body = store
        .query_feature_info_batch(context, queries)
        .await
        .map_err(|error| store_error(&error))?;
    if body.len() > max_output_bytes {
        return Err(WmsError::OutputLimit);
    }
    let content_type = match plan.format {
        InfoFormat::Text => "text/plain",
        InfoFormat::Html => "text/html",
        InfoFormat::Json => "application/json",
        InfoFormat::Gml => "application/vnd.ogc.gml",
        InfoFormat::Gml311 => "application/vnd.ogc.gml/3.1.1",
        InfoFormat::TextXml => "text/xml",
    };
    Ok(FeatureInfoResponse { content_type, body })
}

async fn execute_local_raster_feature_info<S: RasterStore + ?Sized>(
    plan: &FeatureInfoPlan,
    coverage_names: &[String],
    store: &S,
    context: &QueryContext,
    max_output_bytes: usize,
) -> Result<FeatureInfoResponse, WmsError> {
    let hits = collect_local_raster_feature_info_hits(plan, coverage_names, store, context).await?;
    encode_feature_info_response(
        plan.format,
        plan.map.crs,
        &hits,
        &plan.property_names,
        1,
        max_output_bytes,
    )
}

#[allow(clippy::too_many_lines)]
async fn collect_local_raster_feature_info_hits<S: RasterStore + ?Sized>(
    plan: &FeatureInfoPlan,
    coverage_names: &[String],
    store: &S,
    context: &QueryContext,
) -> Result<Vec<FeatureInfoHit>, WmsError> {
    let capabilities = store.capabilities();
    if !capabilities.supports(Capability::RasterWindow)
        || !capabilities.supports(Capability::BandSelection)
    {
        return Err(WmsError::InvalidLayerInput);
    }
    let pixel_width = (plan.map.bbox.max_x - plan.map.bbox.min_x) / f64::from(plan.map.width);
    let pixel_height = (plan.map.bbox.max_y - plan.map.bbox.min_y) / f64::from(plan.map.height);
    let min_x = plan.map.bbox.min_x + f64::from(plan.pixel_x) * pixel_width;
    let max_y = plan.map.bbox.max_y - f64::from(plan.pixel_y) * pixel_height;
    // GeoServer maps the requested pixel index through its grid transform;
    // adding another half map pixel selects a different source cell when zoomed out.
    let point = Coordinate::xy(min_x, max_y);
    let mut hits = Vec::with_capacity(coverage_names.len());
    for (layer, coverage_name) in plan.query_layers.iter().zip(coverage_names) {
        let schema = store
            .coverage_schema(context, coverage_name)
            .await
            .map_err(|error| store_error(&error))?;
        schema.validate().map_err(|error| store_error(&error))?;
        let band_names: Vec<_> = schema
            .bands
            .iter()
            .enumerate()
            .map(|(index, band)| {
                plan.coverage_band_names
                    .get(layer)
                    .and_then(|names| names.get(index))
                    .cloned()
                    .unwrap_or_else(|| {
                        if schema.bands.len() == 1 && band.name == "band-1" {
                            "GRAY_INDEX".into()
                        } else {
                            band.name.clone()
                        }
                    })
            })
            .collect();
        let alpha_band = store.generated_alpha_band(coverage_name);
        if plan.property_names.iter().any(|requested| {
            !band_names.contains(requested) && alpha_band.as_ref() != Some(requested)
        }) {
            return Err(WmsError::InvalidParameter("PROPERTYNAME"));
        }
        let source_point = match tastegeo_crs::transform_coordinates(
            &[point],
            plan.map.crs,
            schema.crs,
            TransformLimits { max_coordinates: 1 },
        ) {
            Ok(points) => points[0],
            Err(tastegeo_crs::CrsError::CoordinateOutsideDomain) => continue,
            Err(_) => return Err(WmsError::InvalidLayerInput),
        };
        if source_point.x < schema.envelope.min_x
            || source_point.x > schema.envelope.max_x
            || source_point.y < schema.envelope.min_y
            || source_point.y > schema.envelope.max_y
        {
            continue;
        }
        let sample_bounds = if store.axis_aligned_grid(coverage_name) {
            let cell_width =
                (schema.envelope.max_x - schema.envelope.min_x) / f64::from(schema.width);
            let cell_height =
                (schema.envelope.max_y - schema.envelope.min_y) / f64::from(schema.height);
            let column = ((source_point.x - schema.envelope.min_x) / cell_width)
                .floor()
                .clamp(0.0, f64::from(schema.width - 1));
            let row = ((schema.envelope.max_y - source_point.y) / cell_height)
                .floor()
                .clamp(0.0, f64::from(schema.height - 1));
            let left = schema.envelope.min_x + column * cell_width;
            let top = schema.envelope.max_y - row * cell_height;
            Envelope::new(left, top - cell_height, left + cell_width, top)
        } else {
            let Some(bounds) =
                store.native_cell_bounds(coverage_name, source_point.x, source_point.y)
            else {
                continue;
            };
            bounds
        };
        let source_query = RasterQuery {
            coverage_name: coverage_name.clone(),
            envelope: sample_bounds,
            crs: schema.crs,
            width: 1,
            height: 1,
            bands: (0..schema.bands.len()).collect(),
            resampling: ResamplingMethod::Nearest,
        };
        let stream = store
            .query_raster(context, source_query.clone())
            .await
            .map_err(|error| store_error(&error))?;
        let source_chunks = BoundedRasterStream::new(stream, context, source_query.clone())
            .try_collect::<Vec<_>>()
            .await
            .map_err(|error| store_error(&error))?;
        let chunks = source_chunks;
        let mut bands = Vec::with_capacity(schema.bands.len());
        for (band_index, name) in band_names.iter().enumerate() {
            let Some(chunk) = chunks.iter().find(|chunk| {
                chunk.band == band_index
                    && chunk.x == 0
                    && chunk.y == 0
                    && chunk.width == 1
                    && chunk.height == 1
            }) else {
                continue;
            };
            let value = decode_raster_sample(chunk.data_type, &chunk.data)?;
            // Feature information returns the source sample, including numeric NoData.
            bands.push((name.clone(), value));
        }
        if !bands.is_empty() {
            let geometry_attribute = "geometry".to_owned();
            let geometry = tastegeo_geometry::Geometry::Point(Some(Coordinate::xy(
                min_x + pixel_width / 2.0,
                max_y - pixel_height / 2.0,
            )));
            let mut values = bands
                .into_iter()
                .filter(|(name, _)| {
                    plan.property_names.is_empty() || plan.property_names.contains(name)
                })
                .map(|(name, value)| (name, Value::Float64(value)))
                .collect::<std::collections::BTreeMap<_, _>>();
            if let Some(alpha) = alpha_band
                && (plan.property_names.is_empty() || plan.property_names.contains(&alpha))
            {
                values.insert(alpha, Value::Float64(255.0));
            }
            values.insert(
                geometry_attribute.clone(),
                Value::Geometry(geometry.clone()),
            );
            hits.push(FeatureInfoHit {
                identifier_attribute: None,
                raster: true,
                layer: layer.clone(),
                feature: Feature {
                    id: format!("{layer}.1"),
                    values,
                },
                geometry,
                geometry_attribute,
            });
        }
    }
    Ok(hits)
}

fn decode_raster_sample(data_type: RasterDataType, data: &[u8]) -> Result<f64, WmsError> {
    if data.len() != data_type.bytes_per_sample() {
        return Err(WmsError::InvalidLayerInput);
    }
    Ok(match data_type {
        RasterDataType::UInt8 => f64::from(data[0]),
        RasterDataType::UInt16 => f64::from(u16::from_le_bytes([data[0], data[1]])),
        RasterDataType::Int16 => f64::from(i16::from_le_bytes([data[0], data[1]])),
        RasterDataType::UInt32 => {
            f64::from(u32::from_le_bytes([data[0], data[1], data[2], data[3]]))
        }
        RasterDataType::Int32 => {
            f64::from(i32::from_le_bytes([data[0], data[1], data[2], data[3]]))
        }
        RasterDataType::Float32 => {
            f64::from(f32::from_le_bytes([data[0], data[1], data[2], data[3]]))
        }
        RasterDataType::Float64 => f64::from_le_bytes([
            data[0], data[1], data[2], data[3], data[4], data[5], data[6], data[7],
        ]),
    })
}

#[allow(clippy::too_many_arguments)]
fn rendered_feature_hits(
    input: &LayerRenderInput,
    feature: &Feature,
    geometry: &tastegeo_geometry::Geometry,
    viewport: tastegeo_render::Viewport,
    plan: &FeatureInfoPlan,
    limits: FeatureInfoLimits,
    render_work: &mut u64,
    _render_pixels: u64,
) -> Result<bool, WmsError> {
    let style = feature_info_style(&input.style, geometry);
    let radius = if plan.automatic_buffer {
        vector_hint::feature_info_radius(&style, viewport.scale_denominator)
            .min(f64::from(limits.max_buffer))
    } else {
        f64::from(plan.buffer)
    }
    .max(f64::from(plan.buffer));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let radius = radius.max(1.0) as u32;
    let size = radius.checked_mul(2).ok_or(WmsError::ImageLimit)?;
    let pixels = u64::from(size) * u64::from(size);
    *render_work = render_work
        .checked_add(pixels)
        .filter(|work| *work <= limits.max_render_pixel_operations)
        .ok_or(WmsError::ImageLimit)?;
    let step_x = (plan.map.bbox.max_x - plan.map.bbox.min_x) / f64::from(plan.map.width);
    let step_y = (plan.map.bbox.max_y - plan.map.bbox.min_y) / f64::from(plan.map.height);
    let x = plan.map.bbox.min_x + f64::from(plan.pixel_x) * step_x;
    let y = plan.map.bbox.max_y - f64::from(plan.pixel_y) * step_y;
    let mut local = plan.map.clone();
    local.bbox = Envelope::new(
        x - f64::from(radius) * step_x,
        y - f64::from(radius) * step_y,
        x + f64::from(radius) * step_x,
        y + f64::from(radius) * step_y,
    );
    local.width = size;
    local.height = size;
    local.antialias = false;
    let viewport = tastegeo_render::Viewport {
        width: size,
        height: size,
        ..viewport
    };
    let painted_geometry =
        feature_info_paint_geometry(input, feature, geometry, &local, limits, render_work)?;
    let painted_geometry = tastegeo_render::wrap_geometry_for_map(
        &painted_geometry,
        local.crs,
        local.bbox,
        limits.max_coordinates,
    )
    .map_err(|_| WmsError::RenderFailure)?;
    let render_plan = tastegeo_render::build_plan(
        &style,
        &input.schema,
        [tastegeo_render::RenderFeature {
            feature: feature.clone(),
            geometry: painted_geometry,
        }],
        viewport,
        limits.render,
    )
    .map_err(|_| WmsError::RenderFailure)?;
    let image = tastegeo_render::rasterize(
        &render_plan,
        local.bbox,
        [0, 0, 0, 0],
        map_raster_limits(&local, limits.raster),
    )
    .map_err(|_| WmsError::RenderFailure)?;
    let first = radius.saturating_sub(plan.buffer);
    let last = radius.saturating_add(plan.buffer).min(size - 1);
    for y in first..=last {
        for x in first..=last {
            let offset = (u64::from(y) * u64::from(size) + u64::from(x)) * 4 + 3;
            if usize::try_from(offset)
                .ok()
                .and_then(|i| image.rgba.get(i))
                .is_some_and(|a| *a > 0)
            {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

// Generalize an owned query-rendering copy at the small canvas resolution.
// The original feature geometry remains available for the returned response.
fn feature_info_paint_geometry(
    input: &LayerRenderInput,
    feature: &Feature,
    geometry: &tastegeo_geometry::Geometry,
    local: &GetMapPlan,
    limits: FeatureInfoLimits,
    render_work: &mut u64,
) -> Result<tastegeo_geometry::Geometry, WmsError> {
    Ok(
        if let Some(Value::Geometry(source)) = input
            .schema
            .geometry_attribute
            .as_ref()
            .and_then(|name| feature.values.get(name))
            && matches!(
                source,
                tastegeo_geometry::Geometry::LineString(_)
                    | tastegeo_geometry::Geometry::MultiLineString(_)
                    | tastegeo_geometry::Geometry::Polygon(_)
                    | tastegeo_geometry::Geometry::MultiPolygon(_)
            )
        {
            *render_work = render_work
                .checked_add(u64::try_from(source.coordinate_count()).unwrap_or(u64::MAX))
                .filter(|work| *work <= limits.max_render_pixel_operations)
                .ok_or(WmsError::ImageLimit)?;
            let clipped = tastegeo_render::clip_geometry_for_map(
                source,
                input.source_crs,
                local.crs,
                limits.max_coordinates,
            )
            .map_err(|_| WmsError::RenderFailure)?;
            let generalized = tastegeo_render::generalize_geometry(
                &clipped,
                map_generalization_spans(local, input.source_crs),
                tastegeo_render::SimplifyLimits {
                    max_coordinates: limits.max_coordinates,
                    max_operations: limits.max_render_pixel_operations,
                },
            )
            .map_err(|_| WmsError::RenderFailure)?;
            tastegeo_render::reproject_geometry_for_map(
                &generalized,
                input.source_crs,
                local.crs,
                limits.max_coordinates,
            )
            .map_err(|_| WmsError::RenderFailure)?
        } else {
            geometry.clone()
        },
    )
}

fn feature_info_style(
    style: &tastegeo_style::Style,
    geometry: &tastegeo_geometry::Geometry,
) -> tastegeo_style::Style {
    use tastegeo_geometry::Geometry as G;
    use tastegeo_style::{Color, StyleParameter as P, Symbolizer, SymbolizerKind as K};
    let black = Color {
        red: 0,
        green: 0,
        blue: 0,
    };
    let kind = match geometry {
        G::Point(_) | G::MultiPoint(_) => K::Point,
        G::Polygon(_) | G::MultiPolygon(_) => K::Polygon,
        _ => K::Line,
    };
    let mut result = style.clone();
    for rule in &mut result.rules {
        let text = rule.symbolizers.iter().any(|s| s.kind == K::Text);
        rule.symbolizers.retain(|s| s.kind != K::Text);
        if text && rule.symbolizers.is_empty() {
            let parameters = if kind == K::Point {
                vec![
                    P::Size(16.0),
                    P::WellKnownName("square".into()),
                    P::HasFill,
                    P::FillColor(black),
                    P::HasStroke,
                    P::StrokeColor(black),
                    P::StrokeWidth(1.0),
                ]
            } else {
                vec![
                    P::HasFill,
                    P::FillColor(black),
                    P::HasStroke,
                    P::StrokeColor(black),
                    P::StrokeWidth(1.0),
                ]
            };
            rule.symbolizers.push(Symbolizer { kind, parameters });
        }
        for s in &mut rule.symbolizers {
            if s.kind == K::Polygon {
                s.parameters
                    .retain(|p| !matches!(p, P::GraphicFill(_) | P::FillOpacity(_)));
                s.parameters.push(P::HasFill);
                s.parameters.push(P::FillColor(black));
                s.parameters.push(P::FillOpacity(1.0));
            }
            if s.kind == K::Line {
                s.parameters
                    .retain(|p| !matches!(p, P::StrokeDashArray(_) | P::GraphicStroke(_)));
                s.parameters.push(P::StrokeColor(black));
            }
        }
    }
    result
}

fn encode_feature_info_text(hits: &[FeatureInfoHit]) -> Vec<u8> {
    let mut output = String::new();
    for hit in hits {
        output.push_str(&safe_identifier(&hit.layer));
        output.push('.');
        output.push_str(&safe_identifier(&hit.feature.id));
        output.push('\n');
    }
    output.into_bytes()
}

fn encode_feature_info_json(
    hits: &[FeatureInfoHit],
    property_names: &[String],
    max_coordinates: usize,
    crs: CrsId,
) -> Result<Vec<u8>, WmsError> {
    let mut features = Vec::with_capacity(hits.len());
    for hit in hits {
        let geometry = tastegeo_geometry::to_geojson(
            &hit.geometry,
            tastegeo_geometry::GeometryLimits {
                max_coordinates,
                ..tastegeo_geometry::GeometryLimits::default()
            },
        )
        .map_err(|_| WmsError::RenderFailure)?;
        let mut geometry: serde_json::Value =
            serde_json::from_slice(&geometry).map_err(|_| WmsError::RenderFailure)?;
        feature_info_geometry_2d(&mut geometry);
        let mut properties = serde_json::Map::new();
        for (name, value) in &hit.feature.values {
            if name != &hit.geometry_attribute
                && hit.identifier_attribute.as_ref() != Some(name)
                && (property_names.is_empty() || property_names.contains(name))
            {
                properties.insert(name.clone(), value_json(value));
            }
        }
        let type_name = hit.layer.rsplit(':').next().unwrap_or(&hit.layer);
        let prefix = format!("{type_name}.");
        let id = if hit.raster {
            String::new()
        } else if hit.feature.id.starts_with(&prefix) {
            hit.feature.id.clone()
        } else {
            format!("{prefix}{}", hit.feature.id)
        };
        let mut document = serde_json::json!({"type":"Feature","id":id,"geometry":geometry,"properties":properties});
        if hit.raster
            || !property_names.is_empty() && !property_names.contains(&hit.geometry_attribute)
        {
            document["geometry"] = serde_json::Value::Null;
        }
        if !hit.raster {
            document["geometry_name"] = hit.geometry_attribute.clone().into();
        }
        features.push(document);
    }
    let number_returned = features.len();
    serde_json::to_vec(&serde_json::json!({
        "type":"FeatureCollection",
        "features":features,
        "totalFeatures":"unknown",
        "numberReturned":number_returned,
        "timeStamp":chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
        "crs": if hits.iter().any(|hit| !hit.raster) {
            let name = match crs {
                CrsId::Epsg(code) => format!("urn:ogc:def:crs:EPSG::{code}"),
                CrsId::Crs84 => "urn:ogc:def:crs:OGC:1.3:CRS84".to_owned(),
                CrsId::UserDefinedTm(_) => crs.canonical(),
            };
            serde_json::json!({"type":"name","properties":{"name":name}})
        } else { serde_json::Value::Null }
    }))
    .map_err(|_| WmsError::RenderFailure)
}

fn feature_info_geometry_2d(geometry: &mut serde_json::Value) {
    fn coordinates(value: &mut serde_json::Value) {
        if let Some(items) = value.as_array_mut() {
            if items.first().is_some_and(serde_json::Value::is_number) {
                items.truncate(2);
            } else {
                items.iter_mut().for_each(coordinates);
            }
        }
    }
    if let Some(value) = geometry.get_mut("coordinates") {
        coordinates(value);
    }
    if let Some(items) = geometry
        .get_mut("geometries")
        .and_then(serde_json::Value::as_array_mut)
    {
        items.iter_mut().for_each(feature_info_geometry_2d);
    }
}

fn encode_feature_info_html(hits: &[FeatureInfoHit], property_names: &[String]) -> Vec<u8> {
    let mut output = String::from("<!doctype html><html><body>");
    for hit in hits {
        output.push_str("<table><caption>");
        output.push_str(&escape_xml(&hit.layer));
        output.push_str("</caption><tbody>");
        for (name, value) in &hit.feature.values {
            if name != &hit.geometry_attribute
                && (property_names.is_empty() || property_names.contains(name))
            {
                output.push_str("<tr><th>");
                output.push_str(&escape_xml(name));
                output.push_str("</th><td>");
                output.push_str(&escape_xml(&value_text(value)));
                output.push_str("</td></tr>");
            }
        }
        output.push_str("</tbody></table>");
    }
    output.push_str("</body></html>");
    output.into_bytes()
}

fn encode_feature_info_gml(hits: &[FeatureInfoHit], property_names: &[String]) -> Vec<u8> {
    if hits.is_empty() {
        return br#"<?xml version="1.0" encoding="UTF-8"?><wfs:FeatureCollection xmlns="http://www.opengis.net/wfs" xmlns:gml="http://www.opengis.net/gml" xmlns:wfs="http://www.opengis.net/wfs" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:schemaLocation="http://www.opengis.net/wfs https://schemas.opengis.net/wfs/1.0.0/WFS-basic.xsd"><gml:boundedBy><gml:null>unknown</gml:null></gml:boundedBy></wfs:FeatureCollection>"#.to_vec();
    }
    let mut output = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><wms:FeatureCollection xmlns:wms=\"http://www.opengis.net/wms\">",
    );
    for hit in hits {
        output.push_str("<wms:feature layer=\"");
        output.push_str(&escape_xml(&hit.layer));
        output.push_str("\" fid=\"");
        output.push_str(&escape_xml(&hit.feature.id));
        output.push_str("\">");
        for (name, value) in &hit.feature.values {
            if name != &hit.geometry_attribute
                && (property_names.is_empty() || property_names.contains(name))
            {
                output.push_str("<wms:attribute name=\"");
                output.push_str(&escape_xml(name));
                output.push_str("\">");
                output.push_str(&escape_xml(&value_text(value)));
                output.push_str("</wms:attribute>");
            }
        }
        output.push_str("</wms:feature>");
    }
    output.push_str("</wms:FeatureCollection>");
    output.into_bytes()
}

fn encode_feature_info_gml_311(hits: &[FeatureInfoHit], property_names: &[String]) -> Vec<u8> {
    if hits.is_empty() {
        return br#"<?xml version="1.0" encoding="UTF-8"?><wfs:FeatureCollection xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:wfs="http://www.opengis.net/wfs" xmlns:gml="http://www.opengis.net/gml" xmlns:ogc="http://www.opengis.net/ogc" xmlns:ows="http://www.opengis.net/ows" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:schemaLocation="http://www.opengis.net/wfs https://schemas.opengis.net/wfs/1.1.0/wfs.xsd"/>"#.to_vec();
    }
    encode_feature_info_gml(hits, property_names)
}

fn value_text(value: &Value) -> String {
    match value {
        Value::Null | Value::Geometry(_) => String::new(),
        Value::Boolean(value) => value.to_string(),
        Value::Int32(value) => value.to_string(),
        Value::Int64(value) => value.to_string(),
        Value::Float64(value) => value.to_string(),
        Value::Decimal(value) => value.to_string(),
        Value::String(value) | Value::Date(value) | Value::DateTime(value) => value.clone(),
        Value::Binary(value) => hex(value),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DescribeLayerResponse {
    pub content_type: &'static str,
    pub body: Vec<u8>,
}

/// Describes published WMS layers as WFS-backed feature layers.
///
/// # Errors
///
/// Returns a stable operation, layer, parameter, or output-limit error.
pub fn describe_layer(
    context: &RequestContext,
    catalog: &Catalog,
    online_resource: &str,
    max_output_bytes: usize,
) -> Result<DescribeLayerResponse, WmsError> {
    if context.service != Service::Wms || !context.operation.eq_ignore_ascii_case("DescribeLayer") {
        return Err(WmsError::InvalidOperation);
    }
    let names = required_parameter(context, "LAYERS")?;
    let mut body = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><WMS_DescribeLayerResponse version=\"1.1.1\" xmlns=\"http://www.opengis.net/sld\" xmlns:xlink=\"http://www.w3.org/1999/xlink\">",
    );
    for name in names.split(',') {
        if name.is_empty() || !catalog.layers.contains_key(name) {
            return Err(WmsError::LayerNotDefined(name.into()));
        }
        body.push_str("<LayerDescription name=\"");
        body.push_str(&escape_xml(name));
        body.push_str("\" owsType=\"WFS\" owsURL=\"");
        body.push_str(&escape_xml(online_resource));
        body.push_str("\"><Query typeName=\"");
        body.push_str(&escape_xml(name));
        body.push_str("\"/></LayerDescription>");
    }
    body.push_str("</WMS_DescribeLayerResponse>");
    if body.len() > max_output_bytes {
        return Err(WmsError::OutputLimit);
    }
    Ok(DescribeLayerResponse {
        content_type: "application/vnd.ogc.wms_xml",
        body: body.into_bytes(),
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct LegendPlan {
    pub layer: String,
    pub style: String,
    pub source_styles: Vec<String>,
    pub format: MapFormat,
    pub width: u32,
    pub height: u32,
    pub scale: f64,
    pub transparent: bool,
    pub rule: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LegendLimits {
    pub max_width: u32,
    pub max_height: u32,
    pub max_pixels: u64,
    pub max_commands: usize,
    pub max_output_bytes: usize,
    pub raster: tastegeo_render::RasterLimits,
    pub jpeg_quality: u8,
}

impl Default for LegendLimits {
    fn default() -> Self {
        Self {
            max_width: 1024,
            max_height: 1024,
            max_pixels: 1_048_576,
            max_commands: 10_000,
            max_output_bytes: 8 * 1024 * 1024,
            raster: tastegeo_render::RasterLimits {
                antialias: true,
                ..tastegeo_render::RasterLimits::default()
            },
            jpeg_quality: 90,
        }
    }
}

/// Validates a bounded `GetLegendGraphic` request against one catalog snapshot.
///
/// # Errors
///
/// Returns a stable parameter, layer, style, format, or image-limit error.
pub fn plan_legend(
    context: &RequestContext,
    catalog: &Catalog,
    limits: LegendLimits,
) -> Result<LegendPlan, WmsError> {
    if context.service != Service::Wms
        || !context.operation.eq_ignore_ascii_case("GetLegendGraphic")
    {
        return Err(WmsError::InvalidOperation);
    }
    let layer_name = required_parameter(context, "LAYER")?;
    let requested_style = optional_parameter(context, "STYLE", "")?;
    let (style_name, source_styles) = resolve_legend_styles(catalog, layer_name, requested_style)?;
    let format = format::parse(context)?;
    let width = optional_parameter(context, "WIDTH", "20")?
        .parse::<u32>()
        .ok()
        .filter(|value| *value > 0)
        .ok_or(WmsError::InvalidParameter("WIDTH"))?;
    let height = optional_parameter(context, "HEIGHT", "20")?
        .parse::<u32>()
        .ok()
        .filter(|value| *value > 0)
        .ok_or(WmsError::InvalidParameter("HEIGHT"))?;
    let pixels = u64::from(width)
        .checked_mul(u64::from(height))
        .ok_or(WmsError::ImageLimit)?;
    if width > limits.max_width || height > limits.max_height || pixels > limits.max_pixels {
        return Err(WmsError::ImageLimit);
    }
    let scale_raw = optional_parameter(context, "SCALE", "")?;
    let scale = if scale_raw.is_empty() {
        -1.0
    } else {
        scale_raw
            .parse::<f64>()
            .ok()
            .filter(|value| value.is_finite() && *value >= 0.0)
            .ok_or(WmsError::InvalidParameter("SCALE"))?
    };
    let rule = match optional_parameter(context, "RULE", "")? {
        "" => None,
        value => Some(value.to_owned()),
    };
    let transparent = match optional_parameter(context, "TRANSPARENT", "false")?
        .to_ascii_lowercase()
        .as_str()
    {
        "true" => true,
        "false" => false,
        _ => return Err(WmsError::InvalidParameter("TRANSPARENT")),
    };
    Ok(LegendPlan {
        layer: layer_name.into(),
        style: style_name,
        source_styles,
        format,
        width,
        height,
        scale,
        rule,
        transparent,
    })
}

fn resolve_legend_styles(
    catalog: &Catalog,
    layer_name: &str,
    requested_style: &str,
) -> Result<(String, Vec<String>), WmsError> {
    if let Some(layer) = catalog.layers.get(layer_name) {
        let style_name = if requested_style.is_empty() {
            layer
                .default_style
                .as_deref()
                .ok_or(WmsError::InvalidParameter("STYLE"))?
                .to_owned()
        } else {
            resolve_requested_style(catalog, requested_style)
                .ok_or_else(|| WmsError::StyleNotDefined(requested_style.into()))?
        };
        if !catalog.styles.contains_key(&style_name) {
            return Err(WmsError::StyleNotDefined(style_name));
        }
        return Ok((style_name.clone(), vec![style_name]));
    }
    let group = catalog
        .layer_groups
        .get(layer_name)
        .ok_or_else(|| WmsError::LayerNotDefined(layer_name.into()))?;
    let synthetic = format!("default-style-{}", group.name);
    if !requested_style.is_empty() && requested_style != synthetic {
        return Err(WmsError::StyleNotDefined(requested_style.into()));
    }
    if group.layers.len() > 64 {
        return Err(WmsError::ImageLimit);
    }
    let mut styles = Vec::with_capacity(group.layers.len());
    for (index, member) in group.layers.iter().enumerate() {
        let layer = catalog
            .layers
            .get(member)
            .ok_or_else(|| WmsError::LayerNotDefined(member.clone()))?;
        let selected = group
            .styles
            .get(index)
            .and_then(Option::as_deref)
            .or(layer.default_style.as_deref())
            .ok_or(WmsError::InvalidParameter("STYLE"))?;
        if !catalog.styles.contains_key(selected) {
            return Err(WmsError::StyleNotDefined(selected.into()));
        }
        styles.push(selected.to_owned());
    }
    Ok((synthetic, styles))
}

/// Renders active style rules into a deterministic PNG or JPEG legend swatch.
///
/// # Errors
///
/// Returns a rendering or output-limit error, including an unknown selected rule.
#[allow(clippy::too_many_lines)]
pub fn execute_legend(
    plan: &LegendPlan,
    style: &tastegeo_style::Style,
    limits: LegendLimits,
) -> Result<MapResponse, WmsError> {
    let mut image = legend_image(plan, style, limits)?;
    legend_layout::background(&mut image, plan.transparent);
    let (content_type, body) = plan
        .format
        .encode(
            &image,
            None,
            limits.jpeg_quality,
            [255, 255, 255],
            limits.max_output_bytes,
        )
        .map_err(|_| WmsError::RenderFailure)?;
    Ok(MapResponse { content_type, body })
}

/// The size in pixels of the legend the capabilities of a layer or group link to: a row for each
/// rule, with its label. 20 by 20 when it cannot be drawn.
#[must_use]
pub fn legend_size(catalog: &Catalog, layer: &str, style: &str) -> (u32, u32) {
    /// Sizes by the hash of the styles drawn, so that a capabilities document costs one drawing.
    static KNOWN: std::sync::Mutex<std::collections::BTreeMap<u64, (u32, u32)>> =
        std::sync::Mutex::new(std::collections::BTreeMap::new());
    const SWATCH: (u32, u32) = (20, 20);
    let Ok((name, source_styles)) = resolve_legend_styles(catalog, layer, style) else {
        return SWATCH;
    };
    let sources = source_styles
        .iter()
        .filter_map(|name| catalog.styles.get(name))
        .map(|style| style.source.as_str())
        .collect::<Vec<_>>();
    let mut hasher = std::hash::DefaultHasher::new();
    std::hash::Hash::hash(&sources, &mut hasher);
    let key = std::hash::Hasher::finish(&hasher);
    let known = || {
        KNOWN
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    };
    if let Some(size) = known().get(&key) {
        return *size;
    }
    let mut style = tastegeo_style::Style {
        name: None,
        rules: Vec::new(),
    };
    for source in &sources {
        match tastegeo_style::parse_sld(source.as_bytes(), tastegeo_style::ParseLimits::default()) {
            Ok(parsed) => style.rules.extend(parsed.rules),
            Err(_) => return SWATCH,
        }
    }
    let plan = LegendPlan {
        layer: layer.to_owned(),
        style: name,
        source_styles: Vec::new(),
        format: format::MapFormat::Png,
        width: SWATCH.0,
        height: SWATCH.1,
        scale: -1.0,
        transparent: false,
        rule: None,
    };
    let size = legend_image(&plan, &style, LegendLimits::default())
        .map_or(SWATCH, |image| (image.width, image.height));
    let mut known = known();
    if known.len() >= 4096 {
        known.clear();
    }
    known.insert(key, size);
    size
}

fn legend_image(
    plan: &LegendPlan,
    style: &tastegeo_style::Style,
    limits: LegendLimits,
) -> Result<tastegeo_render::RasterImage, WmsError> {
    let active: Vec<_> = if let Some(name) = &plan.rule {
        style
            .rules
            .iter()
            .filter(|rule| {
                rule.name
                    .as_ref()
                    .is_some_and(|r| r.eq_ignore_ascii_case(name))
            })
            .take(1)
            .collect()
    } else {
        style
            .rules
            .iter()
            .filter(|rule| {
                plan.scale < 0.0
                    || (rule
                        .min_scale
                        .is_none_or(|minimum| plan.scale >= minimum - 1e-6)
                        && rule
                            .max_scale
                            .is_none_or(|maximum| plan.scale < maximum + 1e-6))
            })
            .collect()
    };
    if plan.rule.is_some() && active.is_empty() {
        return Err(WmsError::InvalidParameter("RULE"));
    }
    let raster_symbolizers = active
        .iter()
        .flat_map(|rule| &rule.symbolizers)
        .filter(|symbolizer| symbolizer.kind == tastegeo_style::SymbolizerKind::Raster)
        .collect::<Vec<_>>();
    let has_vector_symbolizers =
        active
            .iter()
            .flat_map(|rule| &rule.symbolizers)
            .any(|symbolizer| {
                !matches!(
                    symbolizer.kind,
                    tastegeo_style::SymbolizerKind::Raster | tastegeo_style::SymbolizerKind::Text
                )
            });
    // A mixed generic SLD is a dispatch style, not a request to composite a
    // raster legend behind vector swatches. Raster-only styles use their
    // color-map rows or the default checker icon.
    if !raster_symbolizers.is_empty() && !has_vector_symbolizers {
        return raster_legend_image(plan, &raster_symbolizers, limits);
    }
    legend_layout::vector_image(plan, &active, limits)
}

fn raster_legend_image(
    plan: &LegendPlan,
    symbolizers: &[&tastegeo_style::Symbolizer],
    limits: LegendLimits,
) -> Result<tastegeo_render::RasterImage, WmsError> {
    let mut entries = symbolizers
        .iter()
        .flat_map(|symbolizer| &symbolizer.parameters)
        .filter_map(|parameter| match parameter {
            tastegeo_style::StyleParameter::ColorMapEntry(entry) => Some(entry),
            _ => None,
        })
        .collect::<Vec<_>>();
    entries.sort_by(|left, right| left.quantity.total_cmp(&right.quantity));
    if !entries.is_empty() {
        let map_type = symbolizers
            .iter()
            .flat_map(|s| &s.parameters)
            .find_map(|p| {
                if let tastegeo_style::StyleParameter::RasterColorMapType(t) = p {
                    Some(*t)
                } else {
                    None
                }
            })
            .unwrap_or_default();
        return raster_legend::image(plan, &entries, map_type, limits);
    }
    let pixels = usize::try_from(
        u64::from(plan.width)
            .checked_mul(u64::from(plan.height))
            .ok_or(WmsError::ImageLimit)?,
    )
    .map_err(|_| WmsError::ImageLimit)?;
    let capacity = pixels.checked_mul(4).ok_or(WmsError::ImageLimit)?;
    let width = usize::try_from(plan.width).map_err(|_| WmsError::ImageLimit)?;
    let height = usize::try_from(plan.height).map_err(|_| WmsError::ImageLimit)?;
    let mut rgba = Vec::with_capacity(capacity);
    let dx = f64::from(plan.width) / f64::from(plan.width * plan.width + plan.height * plan.height);
    let dy =
        f64::from(plan.height) / f64::from(plan.width * plan.width + plan.height * plan.height);
    let mut row_relative = 0.0;
    for row in 0..height {
        let mut relative = row_relative;
        for column in 0..width {
            let position = relative;
            relative += dx;
            if row == 0 || column == 0 || row + 1 == height || column + 1 == width {
                rgba.extend_from_slice(&[0, 0, 255, 255]);
                continue;
            }
            let checker = (row / 2 + column / 2).is_multiple_of(2);
            let base = if checker {
                [0xa2_u16, 0xc0, 0xeb]
            } else {
                [0x5e_u16, 0x72, 0xbe]
            };
            // Java's non-cyclic gradient quantizes a bounded [0,1] position to 257 entries.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let alpha = (position.clamp(0.0, 1.0) * 256.0) as u16 * 100 / 256;
            let inverse = 255_u16 - alpha;
            let blend = |base: u16, overlay: u16| {
                u8::try_from((base * inverse + overlay * alpha + 127) / 255)
                    .map_err(|_| WmsError::RenderFailure)
            };
            rgba.extend_from_slice(&[
                blend(base[0], 0)?,
                blend(base[1], 0)?,
                blend(base[2], 255)?,
                255,
            ]);
        }
        row_relative += dy;
    }
    if rgba.len() != capacity {
        return Err(WmsError::ImageLimit);
    }
    Ok(tastegeo_render::RasterImage {
        width: plan.width,
        height: plan.height,
        rgba,
    })
}

fn value_json(value: &Value) -> serde_json::Value {
    match value {
        Value::Null | Value::Geometry(_) => serde_json::Value::Null,
        Value::Boolean(value) => (*value).into(),
        Value::Int32(value) => (*value).into(),
        Value::Int64(value) => (*value).into(),
        Value::Float64(value) => serde_json::Number::from_f64(*value)
            .map_or(serde_json::Value::Null, serde_json::Value::Number),
        Value::Decimal(value) => serde_json::Value::Number(
            value
                .to_string()
                .parse()
                .expect("finite bounded decimal is a JSON number"),
        ),
        Value::String(value) | Value::Date(value) | Value::DateTime(value) => value.clone().into(),
        Value::Binary(value) => hex(value).into(),
    }
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(char::from(DIGITS[usize::from(byte >> 4)]));
        output.push(char::from(DIGITS[usize::from(byte & 0x0f)]));
    }
    output
}

/// Parses and validates WMS `GetMap` KVP into a datastore/style/render-neutral execution plan.
///
/// # Errors
///
/// Returns a stable WMS parameter, catalog lookup, or resource-limit error.
pub fn plan_get_map(
    context: &RequestContext,
    catalog: &Catalog,
    limits: GetMapLimits,
) -> Result<GetMapPlan, WmsError> {
    plan_map(context, catalog, limits, true)
}

fn plan_map(
    context: &RequestContext,
    catalog: &Catalog,
    limits: GetMapLimits,
    picture: bool,
) -> Result<GetMapPlan, WmsError> {
    if context.service != Service::Wms || !context.operation.eq_ignore_ascii_case("GetMap") {
        return Err(WmsError::InvalidOperation);
    }
    // As in GeoServer, a map without VERSION is a 1.1.1 map, and SRS and CRS mean the same.
    let version = context
        .version
        .map_or(V111, |version| negotiate_version(Some(version)));
    let layers = resolve_map_layers(context, catalog, limits.max_layers)?;
    let (crs_parameter, other) = if version == V111 {
        ("SRS", "CRS")
    } else {
        ("CRS", "SRS")
    };
    let crs_parameter = if context.parameters.first(crs_parameter).is_none()
        && context.parameters.first(other).is_some()
    {
        other
    } else {
        crs_parameter
    };
    let crs: CrsId = required_parameter(context, crs_parameter)?
        .parse()
        .map_err(|_| WmsError::InvalidParameter(crs_parameter))?;
    let bbox = parse_bbox(required_parameter(context, "BBOX")?, version, crs)?;
    let width = parse_dimension(context, "WIDTH")?;
    let height = parse_dimension(context, "HEIGHT")?;
    let pixels = u64::from(width)
        .checked_mul(u64::from(height))
        .ok_or(WmsError::ImageLimit)?;
    if width > limits.max_width || height > limits.max_height || pixels > limits.max_pixels {
        return Err(WmsError::ImageLimit);
    }
    // As in GeoServer, a GetFeatureInfo answer has no picture, so its format may be left out.
    let format = if picture || !optional_parameter(context, "FORMAT", "")?.is_empty() {
        format::parse(context)?
    } else {
        MapFormat::Png
    };
    let transparent = optional_parameter(context, "TRANSPARENT", "FALSE")?
        .trim()
        .eq_ignore_ascii_case("TRUE");
    let background = parse_color(optional_parameter(context, "BGCOLOR", "0xFFFFFF")?)?;
    let format_options = |name: &str| {
        context
            .parameters
            .first("FORMAT_OPTIONS")
            .unwrap_or_default()
            .split(';')
            .filter_map(|option| option.split_once(':'))
            .find(|(key, _)| key.trim().eq_ignore_ascii_case(name))
            .map(|(_, value)| value.trim())
    };
    let dpi = format_options("dpi")
        .map_or_else(|| optional_parameter(context, "DPI", "90"), Ok)?
        .parse::<u16>()
        .ok()
        .filter(|dpi| *dpi > 0 && *dpi <= limits.max_dpi)
        .ok_or(WmsError::InvalidParameter("DPI"))?;
    Ok(GetMapPlan {
        antialias: !format_options("antialias").is_some_and(|value| {
            value.eq_ignore_ascii_case("none") || value.eq_ignore_ascii_case("text")
        }),
        version,
        layers,
        crs,
        bbox,
        width,
        height,
        format,
        transparent,
        background,
        dpi,
        language: parse_label_language(context.parameters.first("LANGUAGE"))?,
        env: parse_env(context.parameters.first("ENV").unwrap_or_default()),
        options: MapOptions {
            // The usual dot is 0.28 mm wide.
            symbol_scale: format_options("dpi").map(|_| f64::from(dpi) * 0.28 / 25.4),
            ..options::parse(context, crs)?
        },
    })
}

fn resolve_map_layers(
    context: &RequestContext,
    catalog: &Catalog,
    max_layers: usize,
) -> Result<Vec<MapLayer>, WmsError> {
    let layer_names: Vec<_> = required_parameter(context, "LAYERS")?.split(',').collect();
    if layer_names.is_empty()
        || layer_names.len() > max_layers
        || layer_names.iter().any(|name| name.is_empty())
    {
        return Err(WmsError::InvalidParameter("LAYERS"));
    }
    // As in GeoServer, a request without STYLES draws the default styles.
    let styles_raw = optional_parameter(context, "STYLES", "")?;
    let style_names: Vec<_> = if styles_raw.is_empty() {
        vec![""; layer_names.len()]
    } else {
        styles_raw.split(',').collect()
    };
    if style_names.len() != layer_names.len() {
        return Err(WmsError::InvalidParameter("STYLES"));
    }
    let filters = parse_map_filters(context, layer_names.len())?;
    let mut layers = Vec::with_capacity(layer_names.len());
    let sorts = options::sort(context, layer_names.len())?;
    let sent = match optional_parameter(context, "SLD_BODY", "")? {
        "" => Vec::new(),
        text => tastegeo_style::request_layers(text, tastegeo_style::ParseLimits::default())
            .map_err(|_| WmsError::InvalidParameter("SLD_BODY"))?,
    };
    for (((name, requested_style), filter), sort) in layer_names
        .into_iter()
        .zip(style_names)
        .zip(filters)
        .zip(sorts)
    {
        // A layer of SLD_BODY takes its style there: the one STYLES names, or the first.
        let sent = sent
            .iter()
            .find(|layer| layer.name == name || name.ends_with(&format!(":{}", layer.name)))
            .and_then(|layer| {
                layer
                    .styles
                    .iter()
                    .find(|style| !requested_style.is_empty() && style.name == requested_style)
                    .or_else(|| layer.styles.first().filter(|_| requested_style.is_empty()))
            });
        let sld = sent.and_then(|style| style.source.clone());
        let requested_style = match sent {
            Some(style) if sld.is_none() => style.name.as_str(),
            Some(_) => "",
            None => requested_style,
        };
        let style = if catalog.layers.contains_key(name) && !requested_style.is_empty() {
            resolve_requested_style(catalog, requested_style)
                .ok_or_else(|| WmsError::StyleNotDefined(requested_style.into()))?
        } else {
            requested_style.to_owned()
        };
        let start = layers.len();
        append_filtered_map_layers(
            &mut layers,
            catalog,
            name,
            &style,
            filter.as_ref(),
            max_layers,
        )?;
        for layer in &mut layers[start..] {
            layer.sort.clone_from(&sort);
            layer.sld.clone_from(&sld);
        }
    }
    if layers.len() > max_layers {
        return Err(WmsError::InvalidParameter("LAYERS"));
    }
    Ok(layers)
}

fn append_filtered_map_layers(
    output: &mut Vec<MapLayer>,
    catalog: &Catalog,
    name: &str,
    style: &str,
    filter: Option<&MapFilter>,
    max_layers: usize,
) -> Result<(), WmsError> {
    let start = output.len();
    append_map_layers(output, catalog, name, style, max_layers)?;
    for layer in &mut output[start..] {
        if filter.is_some()
            && catalog
                .layers
                .get(&layer.name)
                .and_then(|layer| catalog.resources.get(&layer.resource))
                .is_some_and(|resource| resource.kind != tastegeo_catalog::ResourceKind::Feature)
        {
            return Err(WmsError::InvalidParameter("FILTER"));
        }
        layer.filter = filter.cloned();
    }
    Ok(())
}

fn parse_map_filters(
    context: &RequestContext,
    layer_count: usize,
) -> Result<Vec<Option<MapFilter>>, WmsError> {
    let cql = optional_parameter(context, "CQL_FILTER", "")?;
    let xml = optional_parameter(context, "FILTER", "")?;
    if !context.parameters.values("CQL_FILTER").is_empty() && cql.trim().is_empty() {
        return Err(WmsError::InvalidParameter("CQL_FILTER"));
    }
    if !context.parameters.values("FILTER").is_empty() && xml.trim().is_empty() {
        return Err(WmsError::InvalidParameter("FILTER"));
    }
    if !cql.is_empty() && !xml.is_empty() {
        return Err(WmsError::InvalidParameter("FILTER"));
    }
    if let Some(filter) = options::feature_ids(context)? {
        return if cql.is_empty() && xml.is_empty() {
            Ok(vec![Some(filter); layer_count])
        } else {
            Err(WmsError::InvalidParameter("FEATUREID"))
        };
    }
    let (value, name) = if !cql.is_empty() {
        (cql, "CQL_FILTER")
    } else if !xml.is_empty() {
        (xml, "FILTER")
    } else {
        return Ok(vec![None; layer_count]);
    };
    // GeoServer associates each semicolon-delimited expression with one requested layer.
    let parts: Vec<_> = if layer_count == 1 {
        vec![value]
    } else {
        value.split(';').collect()
    };
    if parts.len() != layer_count {
        return Err(WmsError::InvalidParameter(name));
    }
    parts
        .into_iter()
        .map(|part| {
            if part.trim().is_empty() {
                return Err(WmsError::InvalidParameter(name));
            }
            if name == "CQL_FILTER" {
                parse_cql(part, FilterLimits::default())
            } else {
                let xml = part.trim();
                let xml = xml
                    .strip_prefix('(')
                    .and_then(|inner| inner.strip_suffix(')'))
                    .unwrap_or(xml);
                parse_filter_xml(xml.as_bytes(), FilterLimits::default())
            }
            .map(|expression| {
                Some(MapFilter {
                    expression,
                    parameter: name,
                })
            })
            .map_err(|_| WmsError::InvalidParameter(name))
        })
        .collect()
}

/// Whether a `GetMap` `FORMAT` asks for KML (`GeoServer`'s KML reflector).
#[must_use]
pub fn is_kml_format(format: &str) -> bool {
    matches!(
        format.trim().to_ascii_lowercase().as_str(),
        "application/vnd.google-earth.kml+xml" | "application/vnd.google-earth.kml xml" | "kml"
    )
}

/// A KML document that lays the PNG of the same map over the earth (a `GroundOverlay`), as
/// `GeoServer`'s KML reflector does for maps: the image is this request with `FORMAT=image/png`,
/// and its extent is the map's corners in longitude and latitude. `image` names a picture that is
/// packed with the document (KMZ) instead.
///
/// # Errors
///
/// Returns an error when the map's CRS cannot be turned into longitude and latitude.
pub fn kml_ground_overlay(
    plan: &GetMapPlan,
    online_resource: &str,
    parameters: &tastegeo_ogc_common::KvpParameters,
    image: Option<&str>,
) -> Result<MapResponse, WmsError> {
    let bbox = plan.bbox;
    let corners = [
        Coordinate::xy(bbox.min_x, bbox.min_y),
        Coordinate::xy(bbox.max_x, bbox.min_y),
        Coordinate::xy(bbox.max_x, bbox.max_y),
        Coordinate::xy(bbox.min_x, bbox.max_y),
    ];
    let corners = tastegeo_crs::transform_coordinates(
        &corners,
        plan.crs,
        CrsId::Crs84,
        tastegeo_crs::TransformLimits::default(),
    )
    .map_err(|_| WmsError::InvalidParameter("CRS"))?;
    let (west, east) = corners
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), point| {
            (low.min(point.x), high.max(point.x))
        });
    let (south, north) = corners
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), point| {
            (low.min(point.y), high.max(point.y))
        });
    let mut query = form_urlencoded::Serializer::new(String::new());
    for (name, values) in parameters.iter() {
        if matches!(name, "FORMAT" | "TRANSPARENT") {
            continue;
        }
        if let Some(value) = values.first() {
            query.append_pair(name, value);
        }
    }
    query
        .append_pair("FORMAT", "image/png")
        .append_pair("TRANSPARENT", "TRUE");
    let separator = if online_resource.contains('?') {
        '&'
    } else {
        '?'
    };
    let href = image.map_or_else(
        || format!("{online_resource}{separator}{}", query.finish()),
        str::to_owned,
    );
    let name = plan
        .layers
        .iter()
        .map(|layer| layer.name.as_str())
        .collect::<Vec<_>>()
        .join(",");
    let escape = |text: &str| {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let body = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><kml xmlns=\"http://www.opengis.net/kml/2.2\"><Document><name>{name}</name><GroundOverlay><name>{name}</name><Icon><href>{href}</href><viewRefreshMode>never</viewRefreshMode></Icon><LatLonBox><north>{north}</north><south>{south}</south><east>{east}</east><west>{west}</west></LatLonBox></GroundOverlay></Document></kml>",
        name = escape(&name),
        href = escape(&href),
    );
    Ok(MapResponse {
        content_type: "application/vnd.google-earth.kml+xml",
        body: body.into_bytes(),
    })
}

/// A request's `ENV`: `name:value` pairs joined by `;`, with `\` escaping `:`, `;` and `\`.
#[must_use]
pub fn parse_env(text: &str) -> std::collections::BTreeMap<String, String> {
    let mut values = std::collections::BTreeMap::new();
    let mut characters = text.chars();
    let (mut name, mut value) = (String::new(), None::<String>);
    while let Some(character) = characters.next() {
        match character {
            '\\' => {
                if let Some(next) = characters.next() {
                    value.as_mut().unwrap_or(&mut name).push(next);
                }
            }
            ':' if value.is_none() => value = Some(String::new()),
            ';' => {
                if let Some(value) = value.take()
                    && !name.trim().is_empty()
                {
                    values.insert(name.trim().to_owned(), value);
                }
                name.clear();
            }
            other => value.as_mut().unwrap_or(&mut name).push(other),
        }
        if values.len() > 64 {
            break;
        }
    }
    if let Some(value) = value
        && !name.trim().is_empty()
    {
        values.insert(name.trim().to_owned(), value);
    }
    values
}

// CatalogImpl checks the default workspace, then global styles, then local names.
// An explicitly qualified name never falls back to another workspace.
fn resolve_requested_style(catalog: &Catalog, requested: &str) -> Option<String> {
    if requested.contains(':') {
        return catalog
            .styles
            .contains_key(requested)
            .then(|| requested.to_owned());
    }
    if let Some(workspace) = &catalog.default_workspace {
        let qualified = format!("{workspace}:{requested}");
        if catalog.styles.contains_key(&qualified) {
            return Some(qualified);
        }
    }
    if catalog.styles.contains_key(requested) {
        return Some(requested.to_owned());
    }
    catalog
        .styles
        .keys()
        .find(|name| {
            name.split_once(':')
                .is_some_and(|(_, local)| local == requested)
        })
        .cloned()
}

fn append_map_layers(
    output: &mut Vec<MapLayer>,
    catalog: &Catalog,
    name: &str,
    requested_style: &str,
    max_layers: usize,
) -> Result<(), WmsError> {
    if let Some(layer) = catalog.layers.get(name) {
        let style = if requested_style.is_empty() {
            layer
                .default_style
                .as_deref()
                .ok_or(WmsError::InvalidParameter("STYLES"))?
                .to_owned()
        } else {
            // Stored group members already refer to exact catalog identities.
            if !catalog.styles.contains_key(requested_style) {
                return Err(WmsError::StyleNotDefined(requested_style.into()));
            }
            requested_style.to_owned()
        };
        output.push(MapLayer {
            name: name.into(),
            style,
            filter: None,
            sort: Vec::new(),
            sld: None,
        });
        return (output.len() <= max_layers)
            .then_some(())
            .ok_or(WmsError::InvalidParameter("LAYERS"));
    }
    let group = catalog
        .layer_groups
        .get(name)
        .ok_or_else(|| WmsError::LayerNotDefined(name.into()))?;
    let group_style = format!("default-style-{}", group.name);
    if !requested_style.is_empty() && requested_style != group_style {
        return Err(WmsError::StyleNotDefined(requested_style.into()));
    }
    for (index, member) in group.layers.iter().enumerate() {
        let style = group
            .styles
            .get(index)
            .and_then(Option::as_deref)
            .unwrap_or("");
        append_map_layers(output, catalog, member, style, max_layers)?;
    }
    Ok(())
}

fn required_parameter<'a>(
    context: &'a RequestContext,
    name: &'static str,
) -> Result<&'a str, WmsError> {
    let value = required_parameter_allow_empty(context, name)?;
    if value.is_empty() {
        Err(WmsError::MissingParameter(name))
    } else {
        Ok(value)
    }
}

fn required_parameter_allow_empty<'a>(
    context: &'a RequestContext,
    name: &'static str,
) -> Result<&'a str, WmsError> {
    match context.parameters.values(name) {
        [] => Err(WmsError::MissingParameter(name)),
        [value] => Ok(value),
        _ => Err(WmsError::InvalidParameter(name)),
    }
}

fn optional_parameter<'a>(
    context: &'a RequestContext,
    name: &'static str,
    default: &'a str,
) -> Result<&'a str, WmsError> {
    match context.parameters.values(name) {
        [] => Ok(default),
        [value] => Ok(value),
        _ => Err(WmsError::InvalidParameter(name)),
    }
}

fn parse_dimension(context: &RequestContext, name: &'static str) -> Result<u32, WmsError> {
    required_parameter(context, name)?
        .parse::<u32>()
        .ok()
        .filter(|value| *value > 0)
        .ok_or(WmsError::InvalidParameter(name))
}

fn parse_bbox(value: &str, version: Version, crs: CrsId) -> Result<Envelope, WmsError> {
    // As in GeoServer, a fifth value may repeat the CRS.
    let values: Vec<f64> = value
        .splitn(5, ',')
        .take(4)
        .map(|value| value.trim().parse::<f64>())
        .collect::<Result<_, _>>()
        .map_err(|_| WmsError::InvalidParameter("BBOX"))?;
    if values.len() != 4 || values.iter().any(|value| !value.is_finite()) {
        return Err(WmsError::InvalidParameter("BBOX"));
    }
    let order = if version == V111 {
        AxisOrder::EastNorth
    } else {
        tastegeo_crs::axis_order(OgcProtocol::Wms, ProtocolVersion(1, 3, 0), crs)
    };
    let minimum = order.decode(values[0], values[1]);
    let maximum = order.decode(values[2], values[3]);
    if minimum.x >= maximum.x || minimum.y >= maximum.y {
        return Err(WmsError::InvalidParameter("BBOX"));
    }
    Ok(Envelope::new(minimum.x, minimum.y, maximum.x, maximum.y))
}

fn parse_color(value: &str) -> Result<[u8; 3], WmsError> {
    let hex = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
        .or_else(|| value.strip_prefix('#'))
        .unwrap_or(value);
    if hex.len() != 6 || !hex.is_ascii() {
        return Err(WmsError::InvalidParameter("BGCOLOR"));
    }
    let component = |range| {
        u8::from_str_radix(&hex[range], 16).map_err(|_| WmsError::InvalidParameter("BGCOLOR"))
    };
    Ok([component(0..2)?, component(2..4)?, component(4..6)?])
}

/// Produces a bounded single-color WMS `BLANK` exception image from valid map dimensions.
///
/// # Errors
///
/// Returns a stable parameter, image-limit, encoding, or output-limit error. Callers may fall back
/// to the normal XML exception when the failed request does not contain a valid image envelope.
pub fn blank_exception_image(
    context: &RequestContext,
    limits: GetMapLimits,
    max_output_bytes: usize,
) -> Result<MapResponse, WmsError> {
    let width = parse_dimension(context, "WIDTH")?;
    let height = parse_dimension(context, "HEIGHT")?;
    let pixels = u64::from(width)
        .checked_mul(u64::from(height))
        .filter(|pixels| {
            width <= limits.max_width && height <= limits.max_height && *pixels <= limits.max_pixels
        })
        .ok_or(WmsError::ImageLimit)?;
    let format = format::parse(context)?;
    let background = parse_color(optional_parameter(context, "BGCOLOR", "0xFFFFFF")?)?;
    let transparent = optional_parameter(context, "TRANSPARENT", "FALSE")?;
    // WMS 1.1.1 requires its vendor BLANK exception to honor transparent PNG output. The configured
    // GeoServer WMS 1.3 BLANK profile instead paints the requested background opaquely.
    let alpha = if transparent.eq_ignore_ascii_case("TRUE")
        && (context.version == Some(V111) || context.parameters.values("BGCOLOR").is_empty())
    {
        0
    } else {
        255
    };
    let capacity = usize::try_from(pixels.checked_mul(4).ok_or(WmsError::ImageLimit)?)
        .map_err(|_| WmsError::ImageLimit)?;
    let mut rgba = Vec::with_capacity(capacity);
    for _ in 0..pixels {
        rgba.extend_from_slice(&[background[0], background[1], background[2], alpha]);
    }
    let image = tastegeo_render::RasterImage {
        width,
        height,
        rgba,
    };
    let (content_type, body) = format
        .encode(&image, None, 90, background, max_output_bytes)
        .map_err(WmsError::RasterFailure)?;
    Ok(MapResponse { content_type, body })
}

const MAX_INIMAGE_TEXT_CHARS: usize = 2_048;
const INIMAGE_ORIGIN_X: u32 = 35;
const INIMAGE_ORIGIN_Y: u32 = 5;
const INIMAGE_GLYPH_WIDTH: u32 = 8;
const INIMAGE_LINE_HEIGHT: u32 = 10;

/// Produces a bounded WMS `INIMAGE` exception using deterministic embedded glyphs.
///
/// The public exception code, locator, and already-sanitized message are truncated to a fixed
/// character ceiling. Unsupported glyphs become `?`; control characters other than line breaks
/// become spaces. Invalid image parameters fall back to the caller's XML exception path.
///
/// # Errors
///
/// Returns a stable parameter, image-limit, encoding, or output-limit error.
pub fn inimage_exception_image(
    context: &RequestContext,
    exception: &OgcException,
    limits: GetMapLimits,
    max_output_bytes: usize,
) -> Result<MapResponse, WmsError> {
    let width = parse_dimension(context, "WIDTH")?;
    let height = parse_dimension(context, "HEIGHT")?;
    let pixels = u64::from(width)
        .checked_mul(u64::from(height))
        .filter(|pixels| {
            width <= limits.max_width && height <= limits.max_height && *pixels <= limits.max_pixels
        })
        .ok_or(WmsError::ImageLimit)?;
    let format = format::parse(context)?;
    let background = parse_color(optional_parameter(context, "BGCOLOR", "0xFFFFFF")?)?;
    let capacity = usize::try_from(pixels.checked_mul(4).ok_or(WmsError::ImageLimit)?)
        .map_err(|_| WmsError::ImageLimit)?;
    let mut image = tastegeo_render::RasterImage {
        width,
        height,
        rgba: Vec::with_capacity(capacity),
    };
    for _ in 0..pixels {
        image
            .rgba
            .extend_from_slice(&[background[0], background[1], background[2], 255]);
    }
    let mut text = format!("code=\"{}\"", safe_identifier(exception.code));
    if let Some(locator) = &exception.locator {
        text.push_str(" locator=\"");
        text.push_str(&safe_identifier(locator));
        text.push('"');
    }
    if !exception.message.is_empty() {
        text.push(' ');
        text.push_str(&exception.message);
    }
    draw_inimage_text(&mut image, &text)?;
    let (content_type, body) = format
        .encode(&image, None, 90, background, max_output_bytes)
        .map_err(WmsError::RasterFailure)?;
    Ok(MapResponse { content_type, body })
}

fn draw_inimage_text(image: &mut tastegeo_render::RasterImage, text: &str) -> Result<(), WmsError> {
    let expected = usize::try_from(u64::from(image.width) * u64::from(image.height) * 4)
        .map_err(|_| WmsError::ImageLimit)?;
    if image.rgba.len() != expected {
        return Err(WmsError::InvalidFeatureData);
    }
    let columns = image
        .width
        .saturating_sub(INIMAGE_ORIGIN_X)
        .checked_div(INIMAGE_GLYPH_WIDTH)
        .unwrap_or(0);
    let rows = image
        .height
        .saturating_sub(INIMAGE_ORIGIN_Y)
        .checked_div(INIMAGE_LINE_HEIGHT)
        .unwrap_or(0);
    if columns == 0 || rows == 0 {
        return Ok(());
    }
    let mut column = 0_u32;
    let mut row = 0_u32;
    for character in text.chars().take(MAX_INIMAGE_TEXT_CHARS) {
        if character == '\n' || column == columns {
            row = row.saturating_add(1);
            column = 0;
            if row == rows {
                break;
            }
            if character == '\n' {
                continue;
            }
        }
        let character = if character.is_control() {
            ' '
        } else {
            character
        };
        let glyph = BASIC_FONTS
            .get(character)
            .or_else(|| BASIC_FONTS.get('?'))
            .ok_or(WmsError::InvalidFeatureData)?;
        let origin_x = INIMAGE_ORIGIN_X + column * INIMAGE_GLYPH_WIDTH;
        let origin_y = INIMAGE_ORIGIN_Y + row * INIMAGE_LINE_HEIGHT;
        for (glyph_row, bits) in glyph.iter().enumerate() {
            let pixel_y = origin_y + u32::try_from(glyph_row).unwrap_or(0);
            for glyph_column in 0_u8..8 {
                if bits & (1 << glyph_column) == 0 {
                    continue;
                }
                let pixel_x = origin_x + u32::from(glyph_column);
                let pixel = usize::try_from(
                    (u64::from(pixel_y) * u64::from(image.width) + u64::from(pixel_x)) * 4,
                )
                .map_err(|_| WmsError::ImageLimit)?;
                image.rgba[pixel..pixel + 4].copy_from_slice(&[0, 0, 0, 255]);
            }
        }
        column += 1;
    }
    Ok(())
}

/// Produces bounded WMS 1.1.1 or 1.3.0 capabilities from one immutable catalog snapshot.
///
/// # Errors
///
/// Returns a stable WMS error for an invalid operation/update sequence or oversized response.
pub fn get_capabilities(
    context: &RequestContext,
    catalog: &Catalog,
    metadata: &ServiceMetadata,
    max_bytes: usize,
) -> Result<CapabilitiesResponse, WmsError> {
    if context.service != Service::Wms
        || !(context.operation.eq_ignore_ascii_case("GetCapabilities")
            || context.operation.eq_ignore_ascii_case("capabilities"))
    {
        return Err(WmsError::InvalidOperation);
    }
    let version = negotiate_version(context.version);
    if let Some(sequence) = context.parameters.first("UPDATESEQUENCE") {
        let requested = sequence
            .parse::<u64>()
            .map_err(|_| WmsError::InvalidUpdateSequence)?;
        if requested == metadata.update_sequence {
            return Err(WmsError::CurrentUpdateSequence);
        }
        if requested > metadata.update_sequence {
            return Err(WmsError::InvalidUpdateSequence);
        }
    }
    let body = capabilities_xml(version, catalog, metadata);
    if body.len() > max_bytes {
        return Err(WmsError::OutputLimit);
    }
    Ok(CapabilitiesResponse {
        version,
        content_type: if version == V111 {
            "application/vnd.ogc.wms_xml"
        } else {
            "text/xml"
        },
        body: body.into_bytes(),
    })
}

fn negotiate_version(requested: Option<Version>) -> Version {
    match requested {
        None => V130,
        Some(version) if version >= V130 => V130,
        Some(version) if version >= V111 => V111,
        Some(_) => V111,
    }
}

fn capabilities_xml(version: Version, catalog: &Catalog, metadata: &ServiceMetadata) -> String {
    let (root, root_attributes, crs_element) = if version == V111 {
        (
            "WMT_MS_Capabilities",
            format!(
                "version=\"{version}\" updateSequence=\"{}\"",
                metadata.update_sequence
            ),
            "SRS",
        )
    } else {
        (
            "WMS_Capabilities",
            format!(
                "version=\"{version}\" updateSequence=\"{}\" xmlns=\"http://www.opengis.net/wms\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:schemaLocation=\"http://www.opengis.net/wms http://schemas.opengis.net/wms/1.3.0/capabilities_1_3_0.xsd\"",
                metadata.update_sequence
            ),
            "CRS",
        )
    };
    let online = escape_xml(&metadata.online_resource);
    let operation_online = escape_xml(&wms_operation_resource(&metadata.online_resource));
    let capabilities_format = if version == V111 {
        "application/vnd.ogc.wms_xml"
    } else {
        "text/xml"
    };
    let prefix = if version == V111 {
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><!DOCTYPE WMT_MS_Capabilities SYSTEM \"http://schemas.opengis.net/wms/1.1.1/WMS_MS_Capabilities.dtd\">"
    } else {
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>"
    };
    let service_name = if version == V111 { "OGC:WMS" } else { "WMS" };
    let mut xml = format!(
        "{prefix}<{root} {root_attributes}><Service><Name>{service_name}</Name><Title>{}</Title><Abstract>{}</Abstract>",
        escape_xml(&metadata.title),
        escape_xml(&metadata.abstract_text),
    );
    if !metadata.keywords.is_empty() {
        xml.push_str("<KeywordList>");
        for keyword in &metadata.keywords {
            xml.push_str("<Keyword>");
            xml.push_str(&escape_xml(keyword));
            xml.push_str("</Keyword>");
        }
        xml.push_str("</KeywordList>");
    }
    append_online_resource_start(&mut xml, version);
    xml.push_str(&online);
    xml.push_str("\"/>");
    if let Some(contact) = &metadata.contact {
        append_service_contact(&mut xml, contact);
    }
    xml.push_str("<Fees>NONE</Fees><AccessConstraints>NONE</AccessConstraints></Service><Capability><Request>");
    append_operations(&mut xml, version, capabilities_format, &operation_online);
    xml.push_str("</Request><Exception><Format>");
    xml.push_str(if version == V111 {
        "application/vnd.ogc.se_xml"
    } else {
        "XML"
    });
    if version == V111 {
        xml.push_str("</Format><Format>application/vnd.ogc.se_inimage</Format><Format>application/vnd.ogc.se_blank</Format><Format>application/json");
    } else {
        xml.push_str("</Format><Format>INIMAGE</Format><Format>BLANK</Format><Format>JSON");
    }
    xml.push_str("</Format></Exception><Layer><Title>");
    append_catalog_layers(&mut xml, version, catalog, metadata, crs_element);
    xml.push_str("</Layer></Capability></");
    xml.push_str(root);
    xml.push('>');
    xml
}

fn append_catalog_layers(
    xml: &mut String,
    version: Version,
    catalog: &Catalog,
    metadata: &ServiceMetadata,
    crs_element: &str,
) {
    xml.push_str(&escape_xml(&metadata.title));
    xml.push_str("</Title><Abstract>");
    xml.push_str(&escape_xml(&metadata.abstract_text));
    xml.push_str("</Abstract>");
    append_supported_crs(xml, crs_element);
    if let Some(bounds) = aggregate_geographic_bounds(catalog.layers.values().filter_map(|layer| {
        catalog
            .resource_metadata
            .get(&layer.resource)
            .and_then(|metadata| metadata.geographic_bounds.as_ref())
    })) {
        append_geographic_bounds(xml, version, &bounds);
    }
    let named_group_members = if version == V111 {
        std::collections::BTreeSet::new()
    } else {
        catalog
            .layer_groups
            .values()
            .filter(|group| group.mode == tastegeo_catalog::LayerGroupMode::Named)
            .flat_map(|group| group.layers.iter())
            .collect::<std::collections::BTreeSet<_>>()
    };
    for (published_name, layer) in &catalog.layers {
        if named_group_members.contains(published_name) {
            continue;
        }
        append_capability_layer(
            xml,
            catalog,
            published_name,
            layer,
            crs_element,
            version,
            &metadata.online_resource,
        );
    }
    for (published_name, group) in &catalog.layer_groups {
        append_capability_group(
            xml,
            catalog,
            published_name,
            group,
            crs_element,
            version,
            metadata,
        );
    }
}

fn append_capability_group(
    xml: &mut String,
    catalog: &Catalog,
    published_name: &str,
    group: &tastegeo_catalog::LayerGroup,
    crs_element: &str,
    version: Version,
    metadata: &ServiceMetadata,
) {
    let queryable = group.layers.iter().all(|member| {
        catalog
            .layers
            .get(member)
            .is_some_and(|layer| layer.queryable)
    });
    xml.push_str(if queryable {
        "<Layer queryable=\"1\">"
    } else {
        "<Layer queryable=\"0\">"
    });
    xml.push_str("<Name>");
    xml.push_str(&escape_xml(published_name));
    xml.push_str("</Name><Title>");
    xml.push_str(&escape_xml(group.title.as_deref().unwrap_or(&group.name)));
    xml.push_str("</Title>");
    if let Some(abstract_text) = &group.abstract_text {
        xml.push_str("<Abstract>");
        xml.push_str(&escape_xml(abstract_text));
        xml.push_str("</Abstract>");
    }
    xml.push_str("<KeywordList/>");
    let native_bounds = aggregate_group_native_bounds(catalog, group);
    append_crs(xml, crs_element, "CRS:84");
    if let Some((_, crs)) = &native_bounds
        && crs != "CRS:84"
    {
        append_crs(xml, crs_element, crs);
    }
    if let Some(bounds) = aggregate_geographic_bounds(group.layers.iter().filter_map(|member| {
        catalog.layers.get(member).and_then(|layer| {
            catalog
                .resource_metadata
                .get(&layer.resource)
                .and_then(|metadata| metadata.geographic_bounds.as_ref())
        })
    })) {
        append_geographic_bounds(xml, version, &bounds);
    }
    if let Some((bounds, crs)) = native_bounds {
        append_native_bounds(xml, crs_element, &bounds, Some(&crs));
    }
    append_group_metadata_urls(xml, catalog, group, version);
    append_group_styles(
        xml,
        catalog,
        published_name,
        group,
        &metadata.online_resource,
        version,
    );
    if group.mode == tastegeo_catalog::LayerGroupMode::Named && version != V111 {
        for member in &group.layers {
            if let Some(layer) = catalog.layers.get(member) {
                append_capability_layer(
                    xml,
                    catalog,
                    member,
                    layer,
                    crs_element,
                    version,
                    &metadata.online_resource,
                );
            }
        }
    }
    xml.push_str("</Layer>");
}

fn append_group_metadata_urls(
    xml: &mut String,
    catalog: &Catalog,
    group: &tastegeo_catalog::LayerGroup,
    version: Version,
) {
    let links = group.layers.iter().filter_map(|member| {
        catalog.layers.get(member).and_then(|layer| {
            catalog
                .resource_metadata
                .get(&layer.resource)
                .map(|metadata| metadata.metadata_links.as_slice())
        })
    });
    for metadata_link in links.flatten() {
        append_metadata_url(xml, metadata_link, version);
    }
}

fn append_legend_start(xml: &mut String, (width, height): (u32, u32)) {
    for part in [
        "<LegendURL width=\"",
        &width.to_string(),
        "\" height=\"",
        &height.to_string(),
        "\"><Format>image/png</Format>",
    ] {
        xml.push_str(part);
    }
}

fn append_group_styles(
    xml: &mut String,
    catalog: &Catalog,
    published_name: &str,
    group: &tastegeo_catalog::LayerGroup,
    online_resource: &str,
    version: Version,
) {
    let style_name = format!("default-style-{}", group.name);
    xml.push_str("<Style><Name>");
    xml.push_str(&escape_xml(&style_name));
    xml.push_str("</Name><Title>");
    xml.push_str(&escape_xml(&format!("{} style", group.name)));
    xml.push_str("</Title><Abstract>");
    xml.push_str(&escape_xml(&format!(
        "Default style for {} layer",
        group.name
    )));
    xml.push_str("</Abstract>");
    append_legend_start(xml, legend_size(catalog, published_name, &style_name));
    append_online_resource_start(xml, version);
    xml.push_str(&escape_xml(&legend_resource(
        online_resource,
        &group.name,
        &style_name,
    )));
    xml.push_str("\"/></LegendURL></Style>");
}

fn append_capability_layer(
    xml: &mut String,
    catalog: &Catalog,
    published_name: &str,
    layer: &tastegeo_catalog::Layer,
    crs_element: &str,
    version: Version,
    online_resource: &str,
) {
    xml.push_str(if layer.queryable {
        "<Layer queryable=\"1\"><Name>"
    } else {
        "<Layer queryable=\"0\"><Name>"
    });
    xml.push_str(&escape_xml(published_name));
    xml.push_str("</Name><Title>");
    let metadata = catalog.resource_metadata.get(&layer.resource);
    xml.push_str(&escape_xml(
        metadata.map_or(layer.name.as_str(), |metadata| metadata.title.as_str()),
    ));
    xml.push_str("</Title>");
    let resource = catalog.resources.get(&layer.resource);
    let abstract_text = metadata
        .and_then(|metadata| metadata.abstract_text.as_deref())
        .or_else(|| {
            resource
                .is_some_and(|resource| resource.kind == tastegeo_catalog::ResourceKind::Coverage)
                .then_some("")
        });
    if let Some(abstract_text) = abstract_text {
        xml.push_str("<Abstract>");
        xml.push_str(&escape_xml(abstract_text));
        xml.push_str("</Abstract>");
    }
    if let Some(metadata) = metadata
        && !metadata.keywords.is_empty()
    {
        xml.push_str("<KeywordList>");
        for keyword in &metadata.keywords {
            xml.push_str("<Keyword>");
            xml.push_str(&escape_xml(keyword));
            xml.push_str("</Keyword>");
        }
        xml.push_str("</KeywordList>");
    }
    if let Some(resource) = resource
        && let Some(crs) = &resource.native_crs
        && crs != "CRS:84"
    {
        append_crs(xml, crs_element, crs);
    }
    append_crs(xml, crs_element, "CRS:84");
    if let Some(bounds) = metadata.and_then(|metadata| metadata.geographic_bounds.as_ref()) {
        append_geographic_bounds(xml, version, bounds);
    }
    if let Some(bounds) = metadata.and_then(|metadata| metadata.native_bounds.as_ref()) {
        let declared_crs = resource.and_then(|resource| resource.native_crs.as_deref());
        append_native_bounds(xml, crs_element, bounds, declared_crs);
    }
    if let Some(metadata) = metadata {
        append_dimensions(xml, &metadata.dimensions, version);
    }
    if let Some(metadata) = metadata {
        for metadata_link in &metadata.metadata_links {
            append_metadata_url(xml, metadata_link, version);
        }
    }
    let mut styles = Vec::new();
    if let Some(style_name) = &layer.default_style {
        styles.push(style_name.as_str());
    }
    if let Some(alternate_styles) = catalog.layer_styles.get(published_name) {
        for style_name in alternate_styles {
            if !styles.contains(&style_name.as_str()) {
                styles.push(style_name);
            }
        }
    }
    for style_name in styles {
        append_layer_style(
            xml,
            catalog,
            online_resource,
            published_name,
            style_name,
            version,
        );
    }
    xml.push_str("</Layer>");
}

/// WMS 1.3 `Dimension` elements with their values, or WMS 1.1 `Dimension` and `Extent` pairs.
fn append_dimensions(
    xml: &mut String,
    dimensions: &[tastegeo_catalog::ResourceDimension],
    version: Version,
) {
    let legacy = version.major == 1 && version.minor < 3;
    for dimension in dimensions {
        let name = escape_xml(&dimension.name);
        let values = escape_xml(&dimension.values.join(","));
        let default_value = escape_xml(&dimension.default_value);
        xml.push_str("<Dimension name=\"");
        xml.push_str(&name);
        xml.push_str("\" units=\"");
        xml.push_str(&escape_xml(&dimension.units));
        xml.push('"');
        if let Some(symbol) = &dimension.unit_symbol {
            xml.push_str(" unitSymbol=\"");
            xml.push_str(&escape_xml(symbol));
            xml.push('"');
        }
        if legacy {
            xml.push_str("/><Extent name=\"");
            xml.push_str(&name);
            xml.push_str("\" default=\"");
            xml.push_str(&default_value);
            xml.push_str("\">");
            xml.push_str(&values);
            xml.push_str("</Extent>");
        } else {
            xml.push_str(" default=\"");
            xml.push_str(&default_value);
            xml.push_str("\">");
            xml.push_str(&values);
            xml.push_str("</Dimension>");
        }
    }
}

fn append_layer_style(
    xml: &mut String,
    catalog: &Catalog,
    online_resource: &str,
    published_name: &str,
    style_name: &str,
    version: Version,
) {
    let style = catalog.styles.get(style_name);
    xml.push_str("<Style><Name>");
    xml.push_str(&escape_xml(style_name));
    xml.push_str("</Name><Title>");
    xml.push_str(&escape_xml(
        style
            .and_then(|style| style.title.as_deref())
            .unwrap_or(style_name),
    ));
    if let Some(abstract_text) = style.and_then(|style| style.abstract_text.as_deref()) {
        xml.push_str("</Title><Abstract>");
        xml.push_str(&escape_xml(abstract_text));
        xml.push_str("</Abstract>");
    } else {
        xml.push_str("</Title>");
    }
    append_legend_start(xml, legend_size(catalog, published_name, style_name));
    append_online_resource_start(xml, version);
    xml.push_str(&escape_xml(&legend_resource(
        online_resource,
        published_name,
        style_name,
    )));
    xml.push_str("\"/></LegendURL></Style>");
}

fn append_metadata_url(
    xml: &mut String,
    metadata_link: &tastegeo_catalog::MetadataLink,
    version: Version,
) {
    if version == V111 && !matches!(metadata_link.metadata_type.as_str(), "TC211" | "FGDC") {
        return;
    }
    xml.push_str("<MetadataURL type=\"");
    xml.push_str(&escape_xml(&metadata_link.metadata_type));
    xml.push_str("\"><Format>");
    xml.push_str(&escape_xml(&metadata_link.mime_type));
    xml.push_str("</Format>");
    append_online_resource_start(xml, version);
    xml.push_str(&escape_xml(&metadata_link.location));
    xml.push_str("\"/></MetadataURL>");
}

fn legend_resource(base: &str, layer: &str, style: &str) -> String {
    let mut query = url::form_urlencoded::Serializer::new(String::new());
    query
        .append_pair("REQUEST", "GetLegendGraphic")
        .append_pair("VERSION", "1.0.0")
        .append_pair("FORMAT", "image/png")
        .append_pair("WIDTH", "20")
        .append_pair("HEIGHT", "20")
        .append_pair("LAYER", layer)
        .append_pair("STYLE", style);
    format!("{}{}", wms_operation_resource(base), query.finish())
}

fn append_geographic_bounds(
    xml: &mut String,
    version: Version,
    bounds: &tastegeo_catalog::CatalogBounds,
) {
    let bounds = non_degenerate_bounds(bounds);
    let bounds = bounds.as_ref();
    if version == V111 {
        xml.push_str("<LatLonBoundingBox minx=\"");
        append_bounds_attributes(xml, bounds);
        xml.push_str("/>");
        return;
    }
    xml.push_str("<EX_GeographicBoundingBox><westBoundLongitude>");
    xml.push_str(&escape_xml(&bounds.min_x));
    xml.push_str("</westBoundLongitude><eastBoundLongitude>");
    xml.push_str(&escape_xml(&bounds.max_x));
    xml.push_str("</eastBoundLongitude><southBoundLatitude>");
    xml.push_str(&escape_xml(&bounds.min_y));
    xml.push_str("</southBoundLatitude><northBoundLatitude>");
    xml.push_str(&escape_xml(&bounds.max_y));
    xml.push_str("</northBoundLatitude></EX_GeographicBoundingBox>");
    append_native_bounds(xml, "CRS", bounds, Some("CRS:84"));
}

fn append_native_bounds(
    xml: &mut String,
    crs_element: &str,
    bounds: &tastegeo_catalog::CatalogBounds,
    preferred_crs: Option<&str>,
) {
    let bounds = non_degenerate_bounds(bounds);
    let bounds = bounds.as_ref();
    let Some(crs) = preferred_crs.or(bounds.crs.as_deref()) else {
        return;
    };
    xml.push_str("<BoundingBox ");
    xml.push_str(crs_element);
    xml.push_str("=\"");
    xml.push_str(&escape_xml(crs));
    xml.push_str("\" minx=\"");
    if crs_element == "CRS" && crs.eq_ignore_ascii_case("EPSG:4326") {
        append_axis_swapped_bounds_attributes(xml, bounds);
    } else {
        append_bounds_attributes(xml, bounds);
    }
    xml.push_str("/>");
}

fn non_degenerate_bounds(
    bounds: &tastegeo_catalog::CatalogBounds,
) -> std::borrow::Cow<'_, tastegeo_catalog::CatalogBounds> {
    let Ok(mut min_x) = bounds.min_x.parse::<f64>() else {
        return std::borrow::Cow::Borrowed(bounds);
    };
    let Ok(mut min_y) = bounds.min_y.parse::<f64>() else {
        return std::borrow::Cow::Borrowed(bounds);
    };
    let Ok(mut max_x) = bounds.max_x.parse::<f64>() else {
        return std::borrow::Cow::Borrowed(bounds);
    };
    let Ok(mut max_y) = bounds.max_y.parse::<f64>() else {
        return std::borrow::Cow::Borrowed(bounds);
    };
    let mut changed = false;
    if min_x.total_cmp(&max_x).is_eq() {
        let padding = min_x.abs().max(1.0) * 1.0e-9;
        min_x -= padding;
        max_x += padding;
        changed = true;
    }
    if min_y.total_cmp(&max_y).is_eq() {
        let padding = min_y.abs().max(1.0) * 1.0e-9;
        min_y -= padding;
        max_y += padding;
        changed = true;
    }
    if !changed {
        return std::borrow::Cow::Borrowed(bounds);
    }
    std::borrow::Cow::Owned(tastegeo_catalog::CatalogBounds {
        min_x: min_x.to_string(),
        min_y: min_y.to_string(),
        max_x: max_x.to_string(),
        max_y: max_y.to_string(),
        crs: bounds.crs.clone(),
    })
}

fn aggregate_group_native_bounds(
    catalog: &Catalog,
    group: &tastegeo_catalog::LayerGroup,
) -> Option<(tastegeo_catalog::CatalogBounds, String)> {
    let mut crs = None::<String>;
    let mut member_bounds = Vec::with_capacity(group.layers.len());
    for member in &group.layers {
        let layer = catalog.layers.get(member)?;
        let resource = catalog.resources.get(&layer.resource)?;
        let member_crs = resource.native_crs.as_ref()?;
        if let Some(expected) = crs.as_deref() {
            if expected != member_crs {
                return None;
            }
        } else {
            crs = Some(member_crs.clone());
        }
        member_bounds.push(
            catalog
                .resource_metadata
                .get(&layer.resource)?
                .native_bounds
                .as_ref()?,
        );
    }
    let bounds = aggregate_geographic_bounds(member_bounds.into_iter())?;
    Some((bounds, crs?))
}

fn append_bounds_attributes(xml: &mut String, bounds: &tastegeo_catalog::CatalogBounds) {
    xml.push_str(&escape_xml(&bounds.min_x));
    xml.push_str("\" miny=\"");
    xml.push_str(&escape_xml(&bounds.min_y));
    xml.push_str("\" maxx=\"");
    xml.push_str(&escape_xml(&bounds.max_x));
    xml.push_str("\" maxy=\"");
    xml.push_str(&escape_xml(&bounds.max_y));
    xml.push('"');
}

fn append_axis_swapped_bounds_attributes(
    xml: &mut String,
    bounds: &tastegeo_catalog::CatalogBounds,
) {
    xml.push_str(&escape_xml(&bounds.min_y));
    xml.push_str("\" miny=\"");
    xml.push_str(&escape_xml(&bounds.min_x));
    xml.push_str("\" maxx=\"");
    xml.push_str(&escape_xml(&bounds.max_y));
    xml.push_str("\" maxy=\"");
    xml.push_str(&escape_xml(&bounds.max_x));
    xml.push('"');
}

fn aggregate_geographic_bounds<'a>(
    bounds: impl Iterator<Item = &'a tastegeo_catalog::CatalogBounds>,
) -> Option<tastegeo_catalog::CatalogBounds> {
    let mut aggregate = None::<[f64; 4]>;
    for bounds in bounds {
        let values = [
            bounds.min_x.parse::<f64>().ok()?,
            bounds.min_y.parse::<f64>().ok()?,
            bounds.max_x.parse::<f64>().ok()?,
            bounds.max_y.parse::<f64>().ok()?,
        ];
        aggregate = Some(aggregate.map_or(values, |current| {
            [
                current[0].min(values[0]),
                current[1].min(values[1]),
                current[2].max(values[2]),
                current[3].max(values[3]),
            ]
        }));
    }
    aggregate.map(|values| tastegeo_catalog::CatalogBounds {
        min_x: values[0].to_string(),
        min_y: values[1].to_string(),
        max_x: values[2].to_string(),
        max_y: values[3].to_string(),
        crs: Some("EPSG:4326".to_owned()),
    })
}

fn append_supported_crs(xml: &mut String, element: &str) {
    for crs in ["EPSG:4326", "EPSG:3857", "EPSG:5179", "EPSG:5186", "CRS:84"] {
        append_crs(xml, element, crs);
    }
}

fn append_crs(xml: &mut String, element: &str, crs: &str) {
    xml.push('<');
    xml.push_str(element);
    xml.push('>');
    xml.push_str(&escape_xml(crs));
    xml.push_str("</");
    xml.push_str(element);
    xml.push('>');
}

fn append_service_contact(xml: &mut String, contact: &ServiceContact) {
    xml.push_str("<ContactInformation><ContactPersonPrimary><ContactPerson>");
    xml.push_str(&escape_xml(&contact.person));
    xml.push_str("</ContactPerson><ContactOrganization>");
    xml.push_str(&escape_xml(&contact.organization));
    xml.push_str("</ContactOrganization></ContactPersonPrimary><ContactPosition>");
    xml.push_str(&escape_xml(&contact.position));
    xml.push_str("</ContactPosition><ContactAddress><AddressType>postal</AddressType><Address>");
    xml.push_str(&escape_xml(&contact.address));
    xml.push_str("</Address><City>");
    xml.push_str(&escape_xml(&contact.city));
    xml.push_str("</City><StateOrProvince>");
    xml.push_str(&escape_xml(&contact.administrative_area));
    xml.push_str("</StateOrProvince><PostCode>");
    xml.push_str(&escape_xml(&contact.postal_code));
    xml.push_str("</PostCode><Country>");
    xml.push_str(&escape_xml(&contact.country));
    xml.push_str("</Country></ContactAddress><ContactVoiceTelephone>");
    xml.push_str(&escape_xml(&contact.voice));
    xml.push_str("</ContactVoiceTelephone><ContactFacsimileTelephone>");
    xml.push_str(&escape_xml(&contact.facsimile));
    xml.push_str("</ContactFacsimileTelephone><ContactElectronicMailAddress>");
    xml.push_str(&escape_xml(&contact.email));
    xml.push_str("</ContactElectronicMailAddress></ContactInformation>");
}

fn wms_operation_resource(base: &str) -> String {
    let base = base.trim_end_matches(['?', '&']);
    let separator = if base.contains('?') { "&" } else { "?" };
    format!("{base}{separator}SERVICE=WMS&")
}

fn append_operations(xml: &mut String, version: Version, capabilities_format: &str, online: &str) {
    append_operation(
        xml,
        version,
        "GetCapabilities",
        &[capabilities_format],
        online,
        true,
    );
    append_operation(
        xml,
        version,
        "GetMap",
        &[
            &format::NAMES.map(|(name, _)| name)[..],
            // Made by the server from the PNG of the map.
            &[
                "application/vnd.google-earth.kml+xml",
                "application/vnd.google-earth.kmz",
                "application/pdf",
            ],
        ]
        .concat(),
        online,
        false,
    );
    append_operation(
        xml,
        version,
        "GetFeatureInfo",
        &[
            "text/plain",
            "text/html",
            "application/json",
            "application/vnd.ogc.gml",
        ],
        online,
        false,
    );
    if version == V111 {
        append_operation(
            xml,
            version,
            "DescribeLayer",
            &["application/vnd.ogc.wms_xml"],
            online,
            false,
        );
    }
    if version == V111 {
        append_operation(
            xml,
            version,
            "GetLegendGraphic",
            &["image/png", "image/jpeg", "image/gif"],
            online,
            false,
        );
    }
}

fn append_operation(
    xml: &mut String,
    version: Version,
    name: &str,
    formats: &[&str],
    online: &str,
    allow_post: bool,
) {
    xml.push('<');
    xml.push_str(name);
    xml.push('>');
    for format in formats {
        xml.push_str("<Format>");
        xml.push_str(format);
        xml.push_str("</Format>");
    }
    xml.push_str("<DCPType><HTTP><Get>");
    append_online_resource_start(xml, version);
    xml.push_str(online);
    xml.push_str("\"/></Get>");
    if allow_post {
        xml.push_str("<Post>");
        append_online_resource_start(xml, version);
        xml.push_str(online);
        xml.push_str("\"/></Post>");
    }
    xml.push_str("</HTTP></DCPType></");
    xml.push_str(name);
    xml.push('>');
}

fn append_online_resource_start(xml: &mut String, version: Version) {
    if version == V111 {
        xml.push_str("<OnlineResource xmlns:xlink=\"http://www.w3.org/1999/xlink\" xlink:type=\"simple\" xlink:href=\"");
    } else {
        xml.push_str("<OnlineResource xlink:type=\"simple\" xlink:href=\"");
    }
}

fn escape_xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use futures_util::stream;
    use std::collections::BTreeMap;
    use tastegeo_catalog::{
        CatalogBounds, Layer, LayerGroup, Resource, ResourceMetadata, Style as CatalogStyle,
    };
    use tastegeo_datastore_api::{
        AttributeDescriptor, Capabilities, Capability, DataType, FeatureStream, StoreError,
        Transaction, TransactionMode,
    };
    use tastegeo_geometry::{Coordinate, Geometry};

    #[test]
    fn component_identifier_is_stable() {
        assert_eq!(COMPONENT, "wms");
    }

    struct MockVectorStore {
        schema: FeatureType,
        feature: Feature,
    }

    struct FeatureInfoRasterStore;

    #[async_trait]
    impl RasterStore for FeatureInfoRasterStore {
        fn capabilities(&self) -> Capabilities {
            Capabilities::new([Capability::RasterFeatureInfo])
        }

        async fn coverage_types(
            &self,
            _context: &QueryContext,
        ) -> Result<Vec<CoverageSchema>, StoreError> {
            Ok(Vec::new())
        }

        async fn coverage_schema(
            &self,
            _context: &QueryContext,
            _name: &str,
        ) -> Result<CoverageSchema, StoreError> {
            Err(StoreError::TypeNotFound)
        }

        async fn query_raster(
            &self,
            _context: &QueryContext,
            _query: RasterQuery,
        ) -> Result<tastegeo_datastore_api::RasterStream, StoreError> {
            Err(StoreError::UnsupportedCapability(Capability::RasterWindow))
        }

        async fn query_feature_info(
            &self,
            _context: &QueryContext,
            query: RasterFeatureInfoQuery,
        ) -> Result<Vec<u8>, StoreError> {
            assert_eq!(query.coverage_name, "remote:coverage");
            assert_eq!(query.pixel_x, 5);
            assert_eq!(query.format, RasterFeatureInfoFormat::Json);
            Ok(br#"{"type":"FeatureCollection","features":[]}"#.to_vec())
        }

        async fn query_feature_info_batch(
            &self,
            _context: &QueryContext,
            queries: Vec<RasterFeatureInfoQuery>,
        ) -> Result<Vec<u8>, StoreError> {
            let names = queries
                .iter()
                .map(|query| query.coverage_name.as_str())
                .collect::<Vec<_>>();
            if !matches!(
                names.as_slice(),
                ["remote:coverage"] | ["remote:first", "remote:second"]
            ) || queries
                .iter()
                .any(|query| query.pixel_x != 5 || query.format != RasterFeatureInfoFormat::Json)
            {
                return Err(StoreError::InvalidQuery);
            }
            Ok(br#"{"type":"FeatureCollection","features":[]}"#.to_vec())
        }
    }

    #[async_trait]
    impl VectorStore for MockVectorStore {
        fn capabilities(&self) -> Capabilities {
            Capabilities::new([Capability::Streaming, Capability::Bbox, Capability::Paging])
        }

        async fn feature_types(
            &self,
            _context: &QueryContext,
        ) -> Result<Vec<FeatureType>, StoreError> {
            Ok(vec![self.schema.clone()])
        }

        async fn schema(
            &self,
            _context: &QueryContext,
            name: &str,
        ) -> Result<FeatureType, StoreError> {
            (name == self.schema.name)
                .then(|| self.schema.clone())
                .ok_or(StoreError::TypeNotFound)
        }

        async fn query(
            &self,
            _context: &QueryContext,
            _query: Query,
        ) -> Result<FeatureStream, StoreError> {
            Ok(Box::pin(stream::iter([Ok(self.feature.clone())])))
        }

        async fn begin(
            &self,
            _context: &QueryContext,
            _mode: TransactionMode,
        ) -> Result<Box<dyn Transaction>, StoreError> {
            Err(StoreError::TransactionFailed)
        }
    }

    fn context(query: &[u8]) -> RequestContext {
        RequestContext::from_query("request".into(), query).unwrap()
    }

    fn catalog() -> Catalog {
        let mut catalog = Catalog::default();
        catalog.resources.insert(
            "roads-resource".into(),
            Resource {
                name: "roads-resource".into(),
                store: "store".into(),
                native_crs: Some("EPSG:4326".into()),
                kind: tastegeo_catalog::ResourceKind::Feature,
                native_name: None,
            },
        );
        catalog.styles.insert(
            "default".into(),
            CatalogStyle {
                name: "default".into(),
                title: None,
                abstract_text: None,
                source: "style.sld".into(),
            },
        );
        catalog.layers.insert(
            "roads".into(),
            Layer {
                name: "roads & routes".into(),
                resource: "roads-resource".into(),
                default_style: Some("default".into()),
                queryable: true,
            },
        );
        catalog.layer_groups.insert(
            "transport".into(),
            LayerGroup {
                name: "transport".into(),
                title: Some("Transport group".into()),
                abstract_text: Some("Roads & routes".into()),
                mode: tastegeo_catalog::LayerGroupMode::Named,
                layers: vec!["roads".into()],
                styles: vec![Some("default".into())],
            },
        );
        catalog
    }

    fn metadata() -> ServiceMetadata {
        ServiceMetadata {
            title: "Maps <core>".into(),
            abstract_text: "safe & bounded".into(),
            keywords: vec!["maps & data".into()],
            contact: Some(ServiceContact {
                person: "Map <Operator>".into(),
                organization: "OSGeo & Friends".into(),
                position: "Maintainer".into(),
                address: "1 Map Way".into(),
                city: "Example".into(),
                administrative_area: "State".into(),
                postal_code: "00000".into(),
                country: "Earth".into(),
                voice: "+0".into(),
                facsimile: "+1".into(),
                email: "maps@example.invalid".into(),
            }),
            online_resource: "https://example.invalid/wms?a=1&b=2".into(),
            update_sequence: 7,
        }
    }

    fn map_limits() -> GetMapLimits {
        GetMapLimits {
            max_width: 4096,
            max_height: 4096,
            max_pixels: 16_777_216,
            max_layers: 16,
            max_dpi: 600,
        }
    }

    #[test]
    fn map_filters_parse_and_reject_invalid_input() {
        let base = "SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS=roads&STYLES=&CRS=EPSG:4326&BBOX=0,0,10,10&WIDTH=16&HEIGHT=16&FORMAT=image/png";
        assert!(plan_get_map(&context(base.as_bytes()), &catalog(), map_limits()).is_ok());
        for parameter in [
            "CQL_FILTER=name%3D%27one%27",
            "FILTER=%3CFilter%3E%3CPropertyIsEqualTo%3E%3CPropertyName%3Ename%3C%2FPropertyName%3E%3CLiteral%3Eone%3C%2FLiteral%3E%3C%2FPropertyIsEqualTo%3E%3C%2FFilter%3E",
        ] {
            let request = format!("{base}&{parameter}");
            let plan =
                plan_get_map(&context(request.as_bytes()), &catalog(), map_limits()).unwrap();
            assert!(plan.layers[0].filter.is_some());
            assert_eq!(
                plan.layers[0].filter.as_ref().unwrap().parameter,
                if parameter.starts_with("CQL_FILTER") {
                    "CQL_FILTER"
                } else {
                    "FILTER"
                }
            );
        }
        let invalid_property = format!("{base}&CQL_FILTER=missing%3D%27one%27");
        let plan = plan_get_map(
            &context(invalid_property.as_bytes()),
            &catalog(),
            map_limits(),
        )
        .unwrap();
        assert_eq!(
            lower_map_filter(&plan.layers[0], &layer_input().schema),
            Err(WmsError::InvalidParameter("CQL_FILTER"))
        );
        for parameter in [
            "CQL_FILTER=name%3D%27one%27%20OR%201%3D1%20--",
            "CQL_FILTER=name%3D%27one%27&CQL_FILTER=name%3D%27two%27",
            "CQL_FILTER=name%3D%27one%27&FILTER=%3CFilter%2F%3E",
            "FILTER=%3CFilter%2F%3E",
        ] {
            let request = format!("{base}&{parameter}");
            assert!(matches!(
                plan_get_map(&context(request.as_bytes()), &catalog(), map_limits()),
                Err(WmsError::InvalidParameter(_))
            ));
        }
    }

    fn execution_limits() -> MapExecutionLimits {
        MapExecutionLimits {
            max_features_per_layer: 100,
            render: tastegeo_render::RenderLimits {
                max_pixels: 65_536,
                max_commands: 1000,
            },
            raster: tastegeo_render::RasterLimits {
                antialias: false,
                max_pixel_operations: 1_000_000,
                max_symbol_size: 64,
                max_labels: 100,
            },
            simplify: tastegeo_render::SimplifyLimits {
                max_coordinates: 10_000,
                max_operations: 100_000,
            },
            max_output_bytes: 64 * 1024,
            jpeg_quality: 90,
        }
    }

    pub(super) fn legend_limits() -> LegendLimits {
        LegendLimits {
            max_width: 256,
            max_height: 256,
            max_pixels: 65_536,
            max_commands: 100,
            max_output_bytes: 64 * 1024,
            raster: execution_limits().raster,
            jpeg_quality: 90,
        }
    }

    fn layer_input() -> LayerRenderInput {
        let schema = FeatureType {
            name: "roads".into(),
            attributes: vec![
                AttributeDescriptor {
                    name: "geom".into(),
                    data_type: DataType::Geometry,
                    nullable: false,
                    write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
                },
                AttributeDescriptor {
                    name: "name".into(),
                    data_type: DataType::String,
                    nullable: true,
                    write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
                },
            ],
            geometry_attribute: Some("geom".into()),
            crs: Some(CrsId::Epsg(4326)),
        };
        let feature = Feature {
            id: "roads.1".into(),
            values: BTreeMap::from([
                (
                    "geom".into(),
                    Value::Geometry(Geometry::Point(Some(Coordinate::xy(5.0, 5.0)))),
                ),
                ("name".into(), Value::String("Main & First".into())),
            ]),
        };
        let style = tastegeo_style::Style {
            name: Some("default".into()),
            rules: vec![tastegeo_style::Rule {
                title: None,
                name: None,
                min_scale: None,
                max_scale: None,
                filter: None,
                geometry_dimension: None,
                else_filter: false,
                transformation: None,
                symbolizers: vec![tastegeo_style::Symbolizer {
                    kind: tastegeo_style::SymbolizerKind::Point,
                    parameters: vec![
                        tastegeo_style::StyleParameter::FillColor(tastegeo_style::Color {
                            red: 255,
                            green: 0,
                            blue: 0,
                        }),
                        tastegeo_style::StyleParameter::Size(3.0),
                    ],
                }],
            }],
        };
        LayerRenderInput {
            identifier_attribute: None,
            layer_name: "roads".into(),
            style_name: "default".into(),
            schema,
            features: vec![feature],
            style,
            source_crs: CrsId::Epsg(4326),
            gathered: None,
        }
    }

    #[test]
    fn invisible_points_do_not_claim_a_visible_city_screen_cell() {
        let mut catalog = catalog();
        catalog.stores.insert(
            "store".into(),
            tastegeo_catalog::Store {
                name: "store".into(),
                workspace: "test".into(),
                endpoint: tastegeo_catalog::StoreEndpoint::File {
                    root: "isolated.gpkg".into(),
                },
                kind: tastegeo_catalog::StoreKind::Vector,
                native_schema: None,
                expose_primary_keys: None,
            },
        );
        let plan=plan_get_map(&context(b"SERVICE=WMS&REQUEST=GetMap&VERSION=1.1.1&LAYERS=roads&STYLES=&SRS=EPSG:4326&BBOX=0,0,10,10&WIDTH=10&HEIGHT=10&FORMAT=image/png"),&catalog,map_limits()).unwrap();
        let mut input = layer_input();
        input.schema.attributes.push(AttributeDescriptor {
            name: "min_zoom".into(),
            data_type: DataType::Float64,
            nullable: false,
            write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
        });
        input.style=tastegeo_style::parse_sld(br"<StyledLayerDescriptor><Rule><Filter><PropertyIsLessThan><PropertyName>min_zoom</PropertyName><Literal>2</Literal></PropertyIsLessThan></Filter><PointSymbolizer><Graphic><Size>3</Size></Graphic></PointSymbolizer></Rule></StyledLayerDescriptor>",tastegeo_style::ParseLimits::default()).unwrap();
        let mut invisible = input.features[0].clone();
        invisible.id = "invisible".into();
        invisible.values.insert(
            "geom".into(),
            Value::Geometry(Geometry::Point(Some(Coordinate::xy(2.1, 2.1)))),
        );
        invisible
            .values
            .insert("min_zoom".into(), Value::Float64(5.6));
        let mut visible = invisible.clone();
        visible.id = "city".into();
        visible
            .values
            .insert("min_zoom".into(), Value::Float64(1.7));
        visible.values.insert(
            "geom".into(),
            Value::Geometry(Geometry::Point(Some(Coordinate::xy(2.2, 2.2)))),
        );
        input.features = vec![invisible, visible];
        let mut inputs = vec![input];
        vector_hint::apply(&mut inputs, &plan, &catalog, execution_limits().simplify).unwrap();
        assert_eq!(inputs[0].features.len(), 1);
        assert_eq!(inputs[0].features[0].id, "city");
    }

    #[test]
    fn shapefile_screen_occupancy_does_not_expand_anisotropic_reader_features() {
        let mut catalog = catalog();
        catalog.stores.insert(
            "store".into(),
            tastegeo_catalog::Store {
                name: "store".into(),
                workspace: "test".into(),
                endpoint: tastegeo_catalog::StoreEndpoint::File {
                    root: "isolated.shp".into(),
                },
                kind: tastegeo_catalog::StoreKind::Vector,
                native_schema: None,
                expose_primary_keys: None,
            },
        );
        let plan = plan_get_map(&context(b"SERVICE=WMS&REQUEST=GetMap&VERSION=1.1.1&LAYERS=roads&STYLES=&SRS=EPSG:4326&BBOX=0,0,10,20&WIDTH=16&HEIGHT=16&FORMAT=image/png"), &catalog, map_limits()).unwrap();
        let mut input = layer_input();
        let original = Geometry::LineString(vec![
            Coordinate::xy(5.0, 10.0),
            Coordinate::xy(5.2, 10.6),
            Coordinate::xy(5.3, 10.1),
        ]);
        input.features[0]
            .values
            .insert("geom".into(), Value::Geometry(original.clone()));
        let mut duplicate = input.features[0].clone();
        duplicate.id = "roads.2".into();
        input.features.push(duplicate);
        let mut inputs = vec![input];
        vector_hint::apply(&mut inputs, &plan, &catalog, execution_limits().simplify).unwrap();
        assert_eq!(inputs[0].features.len(), 2);
        assert_eq!(
            inputs[0].features[0].values["geom"],
            Value::Geometry(original)
        );
    }

    #[test]
    fn map_reader_hints_isolate_query_features_and_keep_transparent_overlaps() {
        let mut catalog = catalog();
        catalog.stores.insert(
            "store".into(),
            tastegeo_catalog::Store {
                name: "store".into(),
                workspace: "test".into(),
                endpoint: tastegeo_catalog::StoreEndpoint::File {
                    root: "isolated.gpkg".into(),
                },
                kind: tastegeo_catalog::StoreKind::Vector,
                native_schema: None,
                expose_primary_keys: None,
            },
        );
        let plan = plan_get_map(&context(b"SERVICE=WMS&REQUEST=GetMap&VERSION=1.1.1&LAYERS=roads&STYLES=&SRS=EPSG:4326&BBOX=0,0,10,10&WIDTH=16&HEIGHT=16&FORMAT=image/png"), &catalog, map_limits()).unwrap();
        let mut original = layer_input();
        let mut second = original.features[0].clone();
        second.id = "roads.2".into();
        second.values.insert(
            "geom".into(),
            Value::Geometry(Geometry::Point(Some(Coordinate::xy(5.01, 4.99)))),
        );
        original.features.push(second);
        let mut prepared = vec![original.clone()];
        vector_hint::apply(&mut prepared, &plan, &catalog, execution_limits().simplify).unwrap();
        assert_eq!(prepared[0].features.len(), 1);
        assert_eq!(prepared[0].features[0].id, "roads.1");
        assert_eq!(original.features.len(), 2);
        assert_eq!(
            original.features[1].values["geom"],
            Value::Geometry(Geometry::Point(Some(Coordinate::xy(5.01, 4.99))))
        );
        original.style.rules[0].symbolizers[0]
            .parameters
            .push(tastegeo_style::StyleParameter::FillOpacity(0.75));
        let mut transparent = vec![original.clone()];
        vector_hint::apply(
            &mut transparent,
            &plan,
            &catalog,
            execution_limits().simplify,
        )
        .unwrap();
        assert_eq!(transparent[0].features, original.features);
        let mut separate_request = vec![original];
        separate_request[0].style.rules[0].symbolizers[0]
            .parameters
            .pop();
        vector_hint::apply(
            &mut separate_request,
            &plan,
            &catalog,
            execution_limits().simplify,
        )
        .unwrap();
        assert_eq!(separate_request[0].features.len(), 1);
        let mut edge = layer_input();
        edge.features[0].values.insert(
            "geom".into(),
            Value::Geometry(Geometry::Point(Some(Coordinate::xy(179.99, 5.0)))),
        );
        let mut edge_inputs = vec![edge.clone()];
        vector_hint::apply(
            &mut edge_inputs,
            &plan,
            &catalog,
            execution_limits().simplify,
        )
        .unwrap();
        assert_eq!(edge_inputs[0].features, edge.features);
    }

    #[test]
    fn negotiates_versions_and_serializes_catalog_without_xml_injection() {
        let mut catalog = catalog();
        catalog.styles.insert(
            "alternate".into(),
            CatalogStyle {
                name: "alternate".into(),
                title: Some("Alternate & overview".into()),
                abstract_text: Some("Alternative roads & paths".into()),
                source: "alternate.sld".into(),
            },
        );
        catalog
            .layer_styles
            .insert("roads".into(), vec!["alternate".into()]);
        let response = get_capabilities(
            &context(b"SERVICE=WMS&REQUEST=GetCapabilities"),
            &catalog,
            &metadata(),
            64 * 1024,
        )
        .unwrap();
        assert_eq!(response.version, V130);
        assert_eq!(response.content_type, "text/xml");
        let xml = String::from_utf8(response.body).unwrap();
        assert!(xml.contains("<WMS_Capabilities version=\"1.3.0\""));
        assert!(xml.contains("updateSequence=\"7\""));
        assert!(xml.contains("xsi:schemaLocation=\"http://www.opengis.net/wms http://schemas.opengis.net/wms/1.3.0/capabilities_1_3_0.xsd\""));
        assert!(xml.contains("<GetFeatureInfo><Format>text/plain</Format>"));
        assert!(xml.contains(
            "<Exception><Format>XML</Format><Format>INIMAGE</Format><Format>BLANK</Format><Format>JSON</Format></Exception>"
        ));
        assert!(xml.contains("<KeywordList><Keyword>maps &amp; data</Keyword></KeywordList>"));
        assert!(xml.contains("<ContactPerson>Map &lt;Operator&gt;</ContactPerson>"));
        assert!(xml.contains("<ContactOrganization>OSGeo &amp; Friends</ContactOrganization>"));
        assert!(xml.contains("<Fees>NONE</Fees><AccessConstraints>NONE</AccessConstraints>"));
        assert!(xml.contains("<GetCapabilities><Format>text/xml</Format><DCPType><HTTP><Get>"));
        assert!(xml.contains("</Get><Post><OnlineResource"));
        assert_eq!(
            wms_operation_resource("https://example.invalid/ows"),
            "https://example.invalid/ows?SERVICE=WMS&"
        );
        assert_eq!(
            wms_operation_resource("https://example.invalid/ows?a=1&b=2"),
            "https://example.invalid/ows?a=1&b=2&SERVICE=WMS&"
        );
        assert!(xml.contains(
            "<Layer><Title>Maps &lt;core&gt;</Title><Abstract>safe &amp; bounded</Abstract>"
        ));
        assert!(xml.contains("a=1&amp;b=2&amp;SERVICE=WMS&amp;\"/></Get>"));
        assert!(xml.contains("<Name>roads</Name><Title>roads &amp; routes</Title>"));
        assert!(xml.contains("<Style><Name>default</Name><Title>default</Title><LegendURL"));
        assert!(xml.contains(
            "<Style><Name>alternate</Name><Title>Alternate &amp; overview</Title><Abstract>Alternative roads &amp; paths</Abstract><LegendURL"
        ));
        assert_eq!(
            xml.matches("<LegendURL width=\"20\" height=\"20\">")
                .count(),
            3
        );
        assert!(xml.contains("REQUEST=GetLegendGraphic"));
        assert!(xml.contains("<Name>transport</Name><Title>Transport group</Title>"));
        assert!(xml.contains("<Abstract>Roads &amp; routes</Abstract>"));
        assert_eq!(xml.matches("<Name>roads</Name>").count(), 1);
        assert!(xml.contains("<Layer queryable=\"1\">"));
        assert!(xml.contains("<CRS>EPSG:4326</CRS>"));
        assert!(xml.contains("<CRS>EPSG:3857</CRS>"));
        assert!(xml.contains("<CRS>EPSG:5179</CRS>"));
        assert!(xml.contains("<CRS>EPSG:5186</CRS>"));
        assert!(!xml.contains("<GetLegendGraphic>"));
        assert!(xml.contains("roads &amp; routes"));
        assert!(!xml.contains("Maps <core>"));

        let response = get_capabilities(
            &context(b"SERVICE=WMS&REQUEST=GetCapabilities&VERSION=1.2.0"),
            &catalog,
            &metadata(),
            64 * 1024,
        )
        .unwrap();
        assert_eq!(response.version, V111);
        assert_eq!(response.content_type, "application/vnd.ogc.wms_xml");
        let xml = String::from_utf8(response.body).unwrap();
        assert!(xml.contains("<SRS>EPSG:4326</SRS>"));
        assert!(xml.contains("<SRS>EPSG:3857</SRS>"));
        assert!(xml.contains("<Exception><Format>application/vnd.ogc.se_xml</Format><Format>application/vnd.ogc.se_inimage</Format><Format>application/vnd.ogc.se_blank</Format><Format>application/json</Format></Exception>"));
        assert!(xml.contains("<GetLegendGraphic>"));
    }

    #[test]
    fn declares_crs84_where_capabilities_publish_crs84_bounds() {
        let mut catalog = catalog();
        catalog.resource_metadata.insert(
            "roads-resource".into(),
            ResourceMetadata {
                title: "roads".into(),
                abstract_text: None,
                keywords: Vec::new(),
                native_bounds: None,
                geographic_bounds: Some(CatalogBounds {
                    min_x: "-1".into(),
                    min_y: "-2".into(),
                    max_x: "3".into(),
                    max_y: "4".into(),
                    crs: Some("EPSG:4326".into()),
                }),
                metadata_links: Vec::new(),
                declared_attributes: Vec::new(),
                coverage_band_names: Vec::new(),
                coverage_output_transparent_color: None,
                coverage_native_format: None,
                dimensions: Vec::new(),
                virtual_table: None,
                vector_dimensions: Vec::new(),
            },
        );
        let response = get_capabilities(
            &context(b"SERVICE=WMS&REQUEST=GetCapabilities&VERSION=1.3.0"),
            &catalog,
            &metadata(),
            64 * 1024,
        )
        .unwrap();
        let xml = String::from_utf8(response.body).unwrap();
        assert_eq!(
            xml.matches("<CRS>CRS:84</CRS>").count(),
            xml.matches("<BoundingBox CRS=\"CRS:84\"").count()
        );
    }

    #[test]
    fn expands_only_degenerate_capability_bounds() {
        let point = CatalogBounds {
            min_x: "-92.99954926766114".into(),
            min_y: "4.52401492058674".into(),
            max_x: "-92.99954926766114".into(),
            max_y: "4.52401492058674".into(),
            crs: Some("CRS:84".into()),
        };
        let expanded = non_degenerate_bounds(&point);
        assert!(expanded.min_x.parse::<f64>().unwrap() < expanded.max_x.parse().unwrap());
        assert!(expanded.min_y.parse::<f64>().unwrap() < expanded.max_y.parse().unwrap());

        let area = CatalogBounds {
            min_x: "1".into(),
            min_y: "2".into(),
            max_x: "3".into(),
            max_y: "4".into(),
            crs: Some("CRS:84".into()),
        };
        assert!(matches!(
            non_degenerate_bounds(&area),
            std::borrow::Cow::Borrowed(_)
        ));
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn capabilities_publish_bounded_resource_metadata_for_both_versions() {
        let mut catalog = catalog();
        catalog.resource_metadata.insert(
            "roads-resource".into(),
            ResourceMetadata {
                title: "Roads <public>".into(),
                abstract_text: Some("Routes & streets".into()),
                keywords: vec!["road & rail".into()],
                native_bounds: Some(CatalogBounds {
                    min_x: "1".into(),
                    min_y: "2".into(),
                    max_x: "3".into(),
                    max_y: "4".into(),
                    crs: Some("EPSG:4326".into()),
                }),
                geographic_bounds: Some(CatalogBounds {
                    min_x: "-1".into(),
                    min_y: "-2".into(),
                    max_x: "5".into(),
                    max_y: "6".into(),
                    crs: Some("EPSG:4326".into()),
                }),
                metadata_links: vec![tastegeo_catalog::MetadataLink {
                    mime_type: "text/html".into(),
                    metadata_type: "Other".into(),
                    location: "https://example.invalid/roads?kind=metadata&safe=true".into(),
                }],
                declared_attributes: Vec::new(),
                coverage_band_names: Vec::new(),
                coverage_output_transparent_color: None,
                coverage_native_format: None,
                dimensions: Vec::new(),
                virtual_table: None,
                vector_dimensions: Vec::new(),
            },
        );
        catalog.resource_metadata.insert(
            "coverage-resource".into(),
            ResourceMetadata {
                title: "coverage".into(),
                dimensions: vec![tastegeo_catalog::ResourceDimension {
                    name: "time".into(),
                    units: "ISO8601".into(),
                    unit_symbol: None,
                    default_value: "2008-11-01T00:00:00.000Z".into(),
                    values: vec![
                        "2008-10-31T00:00:00.000Z".into(),
                        "2008-11-01T00:00:00.000Z".into(),
                    ],
                }],
                ..ResourceMetadata::default()
            },
        );
        catalog.resources.insert(
            "coverage-resource".into(),
            Resource {
                name: "coverage-resource".into(),
                store: "raster-store".into(),
                native_crs: Some("EPSG:4326".into()),
                kind: tastegeo_catalog::ResourceKind::Coverage,
                native_name: None,
            },
        );
        catalog.layers.insert(
            "coverage".into(),
            Layer {
                name: "coverage".into(),
                resource: "coverage-resource".into(),
                default_style: Some("default".into()),
                queryable: false,
            },
        );
        let response = get_capabilities(
            &context(b"SERVICE=WMS&REQUEST=GetCapabilities&VERSION=1.3.0"),
            &catalog,
            &metadata(),
            64 * 1024,
        )
        .unwrap();
        let xml = String::from_utf8(response.body).unwrap();
        assert!(xml.contains("<Title>Roads &lt;public&gt;</Title>"));
        assert!(xml.contains("<Abstract>Routes &amp; streets</Abstract>"));
        assert!(xml.contains("<Keyword>road &amp; rail</Keyword>"));
        assert_eq!(xml.matches("<EX_GeographicBoundingBox>").count(), 3);
        assert_eq!(xml.matches("<BoundingBox ").count(), 5);
        assert!(xml.contains(
            "<BoundingBox CRS=\"EPSG:4326\" minx=\"2\" miny=\"1\" maxx=\"4\" maxy=\"3\"/>"
        ));
        assert!(xml.contains("<MetadataURL type=\"Other\"><Format>text/html</Format><OnlineResource xlink:type=\"simple\" xlink:href=\"https://example.invalid/roads?kind=metadata&amp;safe=true\"/></MetadataURL>"));
        assert!(xml.contains("<Name>coverage</Name><Title>coverage</Title><Abstract></Abstract>"));
        assert!(xml.contains("<Dimension name=\"time\" units=\"ISO8601\" default=\"2008-11-01T00:00:00.000Z\">2008-10-31T00:00:00.000Z,2008-11-01T00:00:00.000Z</Dimension>"));

        let response = get_capabilities(
            &context(b"SERVICE=WMS&REQUEST=GetCapabilities&VERSION=1.1.1"),
            &catalog,
            &metadata(),
            64 * 1024,
        )
        .unwrap();
        let xml = String::from_utf8(response.body).unwrap();
        assert_eq!(xml.matches("<LatLonBoundingBox ").count(), 3);
        assert!(xml.contains("<Dimension name=\"time\" units=\"ISO8601\"/><Extent name=\"time\" default=\"2008-11-01T00:00:00.000Z\">2008-10-31T00:00:00.000Z,2008-11-01T00:00:00.000Z</Extent>"));
        assert!(xml.contains(
            "<BoundingBox SRS=\"EPSG:4326\" minx=\"1\" miny=\"2\" maxx=\"3\" maxy=\"4\"/>"
        ));
    }

    #[test]
    fn named_layer_group_expands_bounded_map_and_feature_info_members() {
        let catalog = catalog();
        let plan = plan_get_map(
            &context(b"SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS=transport&STYLES=&CRS=EPSG:4326&BBOX=0,0,1,1&WIDTH=16&HEIGHT=16&FORMAT=image/png"),
            &catalog,
            map_limits(),
        )
        .unwrap();
        assert_eq!(
            plan.layers,
            vec![MapLayer {
                name: "roads".into(),
                style: "default".into(),
                filter: None,
                sort: Vec::new(),
                sld: None,
            }]
        );

        let feature_info = plan_feature_info(
            &context(b"SERVICE=WMS&REQUEST=GetFeatureInfo&VERSION=1.3.0&LAYERS=transport&STYLES=&QUERY_LAYERS=transport&CRS=EPSG:4326&BBOX=0,0,1,1&WIDTH=16&HEIGHT=16&FORMAT=image/png&I=1&J=1&INFO_FORMAT=text/plain"),
            &catalog,
            FeatureInfoLimits {
                map: map_limits(),
                max_feature_count: 10,
                max_features_per_layer: 100,
                max_buffer: 32,
                max_output_bytes: 64 * 1024,
                max_coordinates: 10_000,
                max_render_pixel_operations: 1_000_000,
                render: execution_limits().render,
                raster: execution_limits().raster,
            },
        )
        .unwrap();
        assert_eq!(feature_info.query_layers, vec!["roads"]);
    }

    #[test]
    fn single_layer_group_is_a_flat_requestable_capability_layer() {
        let mut catalog = catalog();
        catalog.layer_groups.insert(
            "all".into(),
            LayerGroup {
                name: "all".into(),
                title: None,
                abstract_text: None,
                mode: tastegeo_catalog::LayerGroupMode::Single,
                layers: vec!["roads".into()],
                styles: vec![None],
            },
        );
        let response = get_capabilities(
            &context(b"SERVICE=WMS&REQUEST=GetCapabilities&VERSION=1.3.0"),
            &catalog,
            &metadata(),
            64 * 1024,
        )
        .unwrap();
        let xml = String::from_utf8(response.body).unwrap();
        assert!(xml.contains("<Title>all</Title>"));
        assert!(xml.contains("<Name>all</Name>"));
        assert!(xml.contains("<Name>all</Name><Title>all</Title><KeywordList/>"));
        assert!(
            xml.contains("<Style><Name>default-style-all</Name><Title>all style</Title><Abstract>Default style for all layer</Abstract><LegendURL")
        );
        let map = plan_get_map(
                &context(b"SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS=all&STYLES=&CRS=EPSG:4326&BBOX=0,0,1,1&WIDTH=16&HEIGHT=16&FORMAT=image/png"),
                &catalog,
                map_limits(),
            )
            .unwrap();
        assert_eq!(
            map.layers,
            vec![MapLayer {
                name: "roads".into(),
                style: "default".into(),
                filter: None,
                sort: Vec::new(),
                sld: None,
            }]
        );
        assert!(plan_get_map(
            &context(b"SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS=all&STYLES=default-style-all&CRS=EPSG:4326&BBOX=0,0,1,1&WIDTH=16&HEIGHT=16&FORMAT=image/png"),
            &catalog,
            map_limits(),
        )
        .is_ok());
        let all_start = xml.find("<Name>all</Name>").unwrap();
        let all_end = all_start + xml[all_start..].find("</Layer>").unwrap();
        assert!(!xml[all_start..all_end].contains("<Name>roads</Name>"));
    }

    #[test]
    fn named_group_members_are_nested_but_not_duplicated_at_root() {
        let response = get_capabilities(
            &context(b"SERVICE=WMS&REQUEST=GetCapabilities&VERSION=1.3.0"),
            &catalog(),
            &metadata(),
            64 * 1024,
        )
        .unwrap();
        let xml = String::from_utf8(response.body).unwrap();
        assert_eq!(xml.matches("<Name>roads</Name>").count(), 1);
        assert!(xml.contains("<Name>transport</Name>"));
    }

    #[test]
    fn capabilities_matches_reference_structural_contract() {
        let reference =
            include_str!("../../../tests/fixtures/reference/wms-130-capabilities/body.normalized");
        let response = get_capabilities(
            &context(b"SERVICE=WMS&REQUEST=GetCapabilities&VERSION=1.3.0"),
            &catalog(),
            &metadata(),
            64 * 1024,
        )
        .unwrap();
        let actual = String::from_utf8(response.body).unwrap();
        for marker in [
            "<WMS_Capabilities",
            "xmlns=\"http://www.opengis.net/wms\"",
            "xmlns:xlink=\"http://www.w3.org/1999/xlink\"",
            "xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"",
            "xsi:schemaLocation=",
            "<KeywordList>",
            "<ContactInformation>",
            "<Fees>",
            "<AccessConstraints>",
            "<GetCapabilities>",
            "<GetMap>",
            "<GetFeatureInfo>",
            "<Exception>",
            "<Format>JSON</Format>",
            "<Layer queryable=\"1\">",
        ] {
            assert!(reference.contains(marker), "reference lacks {marker}");
            assert!(actual.contains(marker), "implementation lacks {marker}");
        }
    }

    #[test]
    fn blank_exception_image_uses_versioned_transparency_contracts() {
        let request_130 = context(b"SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&WIDTH=2&HEIGHT=1&FORMAT=image/png&TRANSPARENT=TRUE&BGCOLOR=0x123456");
        let response = blank_exception_image(&request_130, map_limits(), 4096).unwrap();
        assert_eq!(response.content_type, "image/png");
        let decoder = png::Decoder::new(response.body.as_slice());
        let mut reader = decoder.read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut pixels).unwrap();
        assert_eq!((info.width, info.height), (2, 1));
        assert_eq!(
            &pixels[..info.buffer_size()],
            &[0x12, 0x34, 0x56, 255, 0x12, 0x34, 0x56, 255]
        );

        let request_111 = context(b"SERVICE=WMS&REQUEST=GetMap&VERSION=1.1.1&WIDTH=2&HEIGHT=1&FORMAT=image/png&TRANSPARENT=TRUE&BGCOLOR=0x123456");
        let response = blank_exception_image(&request_111, map_limits(), 4096).unwrap();
        let decoder = png::Decoder::new(response.body.as_slice());
        let mut reader = decoder.read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut pixels).unwrap();
        assert_eq!(
            &pixels[..info.buffer_size()],
            &[0x12, 0x34, 0x56, 0, 0x12, 0x34, 0x56, 0]
        );

        let request_130_without_background = context(b"SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&WIDTH=2&HEIGHT=1&FORMAT=image/png&TRANSPARENT=TRUE");
        let response =
            blank_exception_image(&request_130_without_background, map_limits(), 4096).unwrap();
        let decoder = png::Decoder::new(response.body.as_slice());
        let mut reader = decoder.read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut pixels).unwrap();
        assert!(
            pixels[..info.buffer_size()]
                .as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| pixel[3] == 0)
        );

        let oversized = context(b"SERVICE=WMS&REQUEST=GetMap&WIDTH=5000&HEIGHT=1&FORMAT=image/png");
        assert_eq!(
            blank_exception_image(&oversized, map_limits(), 4096),
            Err(WmsError::ImageLimit)
        );
    }

    #[test]
    fn inimage_exception_is_bounded_deterministic_and_contains_visible_ink() {
        let request = context(
            b"SERVICE=WMS&REQUEST=GetMap&WIDTH=256&HEIGHT=40&FORMAT=image/png&BGCOLOR=0xFFFFFF",
        );
        let exception = OgcException {
            code: "LayerNotDefined",
            locator: Some("LAYERS".to_owned()),
            message: "layer is not defined".to_owned(),
        };
        let response =
            inimage_exception_image(&request, &exception, map_limits(), 64 * 1024).unwrap();
        assert_eq!(response.content_type, "image/png");
        let repeated =
            inimage_exception_image(&request, &exception, map_limits(), 64 * 1024).unwrap();
        assert_eq!(response.body, repeated.body);
        let decoder = png::Decoder::new(response.body.as_slice());
        let mut reader = decoder.read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut pixels).unwrap();
        assert_eq!((info.width, info.height), (256, 40));
        let pixels = &pixels[..info.buffer_size()];
        assert!(pixels.as_chunks::<4>().0.contains(&[0, 0, 0, 255]));
        assert!(pixels.as_chunks::<4>().0.contains(&[255, 255, 255, 255]));
        assert!(
            pixels
                .as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| pixel[3] == 255)
        );

        assert!(matches!(
            inimage_exception_image(&request, &exception, map_limits(), 8),
            Err(WmsError::RasterFailure(
                tastegeo_render::RenderError::OutputLimit
            ))
        ));
        let oversized = context(b"SERVICE=WMS&REQUEST=GetMap&WIDTH=5000&HEIGHT=1&FORMAT=image/png");
        assert_eq!(
            inimage_exception_image(&oversized, &exception, map_limits(), 64 * 1024),
            Err(WmsError::ImageLimit)
        );
    }

    #[test]
    fn capabilities_state_the_size_of_the_legend_they_link_to() {
        let rule = |name: &str| {
            format!(
                "<Rule><Name>{name}</Name><LineSymbolizer><Stroke><CssParameter name=\"stroke\">#112233</CssParameter></Stroke></LineSymbolizer></Rule>"
            )
        };
        let mut catalog = catalog();
        catalog.styles.get_mut("default").unwrap().source = format!(
            "<StyledLayerDescriptor version=\"1.0.0\" xmlns=\"http://www.opengis.net/sld\"><NamedLayer><Name>a</Name><UserStyle><FeatureTypeStyle>{}{}{}</FeatureTypeStyle></UserStyle></NamedLayer></StyledLayerDescriptor>",
            rule("motorway"),
            rule("road"),
            rule("path"),
        );
        let (width, height) = legend_size(&catalog, "roads", "default");
        assert!(width > 20 && height == 60, "{width}x{height}");
        let request = context(b"SERVICE=WMS&REQUEST=GetLegendGraphic&VERSION=1.1.1&LAYER=roads&STYLE=default&FORMAT=image/png&WIDTH=20&HEIGHT=20");
        let plan = plan_legend(&request, &catalog, LegendLimits::default()).unwrap();
        let source = &catalog.styles["default"].source;
        let style =
            tastegeo_style::parse_sld(source.as_bytes(), tastegeo_style::ParseLimits::default());
        let png = execute_legend(&plan, &style.unwrap(), LegendLimits::default())
            .unwrap()
            .body;
        // The size in the header of the PNG.
        assert_eq!(png[16..20], width.to_be_bytes());
        assert_eq!(png[20..24], height.to_be_bytes());
        assert_eq!(legend_size(&catalog, "transport", ""), (width, height));
        assert_eq!(legend_size(&catalog, "missing", ""), (20, 20));
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn describes_layers_and_renders_bounded_legends() {
        let described = describe_layer(
            &context(b"SERVICE=WMS&REQUEST=DescribeLayer&VERSION=1.1.1&LAYERS=roads"),
            &catalog(),
            "https://example.invalid/wfs?a=1&b=2",
            4096,
        )
        .unwrap();
        assert_eq!(described.content_type, "application/vnd.ogc.wms_xml");
        let xml = String::from_utf8(described.body).unwrap();
        assert!(xml.contains("LayerDescription name=\"roads\""));
        assert!(xml.contains("owsType=\"WFS\""));
        assert!(xml.contains("a=1&amp;b=2"));

        let legend_context = context(b"SERVICE=WMS&REQUEST=GetLegendGraphic&VERSION=1.1.1&LAYER=roads&FORMAT=image/png&WIDTH=32&HEIGHT=24&SCALE=1000");
        let plan = plan_legend(&legend_context, &catalog(), legend_limits()).unwrap();
        assert_eq!(
            (plan.width, plan.height, plan.style.as_str()),
            (32, 24, "default")
        );
        let mut style = layer_input().style;
        style.rules[0].name = Some("main".into());
        let png = execute_legend(&plan, &style, legend_limits()).unwrap();
        assert_eq!(png.content_type, "image/png");
        assert_eq!(&png.body[..8], b"\x89PNG\r\n\x1a\n");

        let mut generic_style = style.clone();
        generic_style.rules.insert(
            0,
            tastegeo_style::Rule {
                name: Some("raster-dispatch".into()),
                symbolizers: vec![tastegeo_style::Symbolizer {
                    kind: tastegeo_style::SymbolizerKind::Raster,
                    parameters: Vec::new(),
                }],
                ..tastegeo_style::Rule::default()
            },
        );
        let generic = execute_legend(&plan, &generic_style, legend_limits()).unwrap();
        assert_eq!(generic.content_type, "image/png");
        assert_eq!(&generic.body[..8], b"\x89PNG\r\n\x1a\n");

        let group_context = context(b"SERVICE=WMS&REQUEST=GetLegendGraphic&VERSION=1.1.1&LAYER=transport&STYLE=default-style-transport&FORMAT=image/png");
        let group = plan_legend(&group_context, &catalog(), legend_limits()).unwrap();
        assert_eq!(group.style, "default-style-transport");
        assert_eq!(group.source_styles, ["default"]);
        let group_png = execute_legend(&group, &style, legend_limits()).unwrap();
        assert_eq!(&group_png.body[..8], b"\x89PNG\r\n\x1a\n");

        let raster_style = tastegeo_style::Style {
            name: Some("raster".into()),
            rules: vec![tastegeo_style::Rule {
                symbolizers: vec![tastegeo_style::Symbolizer {
                    kind: tastegeo_style::SymbolizerKind::Raster,
                    parameters: vec![
                        tastegeo_style::StyleParameter::ColorMapEntry(
                            tastegeo_style::RasterColorMapEntry {
                                quantity: 0.0,
                                color: tastegeo_style::Color {
                                    red: 0,
                                    green: 0,
                                    blue: 255,
                                },
                                opacity: 1.0,
                                label: None,
                            },
                        ),
                        tastegeo_style::StyleParameter::ColorMapEntry(
                            tastegeo_style::RasterColorMapEntry {
                                quantity: 1.0,
                                color: tastegeo_style::Color {
                                    red: 255,
                                    green: 0,
                                    blue: 0,
                                },
                                opacity: 1.0,
                                label: None,
                            },
                        ),
                    ],
                }],
                ..tastegeo_style::Rule::default()
            }],
        };
        let raster_legend = execute_legend(&plan, &raster_style, legend_limits()).unwrap();
        assert_eq!(raster_legend.content_type, "image/png");
        assert_eq!(&raster_legend.body[..8], b"\x89PNG\r\n\x1a\n");
        let decoder = png::Decoder::new(raster_legend.body.as_slice());
        let reader = decoder.read_info().unwrap();
        assert_eq!(reader.info().width, 34);
        assert_eq!(reader.info().height, 74);
        let fixed_plan = LegendPlan {
            width: 20,
            height: 20,
            ..plan.clone()
        };
        let fixed = execute_legend(&fixed_plan, &raster_style, legend_limits()).unwrap();
        let decoder = png::Decoder::new(fixed.body.as_slice());
        let reader = decoder.read_info().unwrap();
        assert_eq!((reader.info().width, reader.info().height), (22, 61));
        assert_eq!(
            execute_legend(
                &plan,
                &raster_style,
                LegendLimits {
                    max_height: 23,
                    ..legend_limits()
                }
            ),
            Err(WmsError::ImageLimit)
        );

        let rule_context = context(b"SERVICE=WMS&REQUEST=GetLegendGraphic&VERSION=1.1.1&LAYER=roads&FORMAT=image/jpeg&RULE=main");
        let jpeg_plan = plan_legend(&rule_context, &catalog(), legend_limits()).unwrap();
        let jpeg = execute_legend(&jpeg_plan, &style, legend_limits()).unwrap();
        assert_eq!(jpeg.content_type, "image/jpeg");
        assert_eq!(&jpeg.body[..2], &[0xff, 0xd8]);

        let unknown_rule = LegendPlan {
            rule: Some("missing".into()),
            ..plan
        };
        assert_eq!(
            execute_legend(&unknown_rule, &style, legend_limits()),
            Err(WmsError::InvalidParameter("RULE"))
        );
        assert!(matches!(
            describe_layer(
                &context(b"SERVICE=WMS&REQUEST=DescribeLayer&LAYERS=missing"),
                &catalog(),
                "https://example.invalid/wfs",
                4096,
            ),
            Err(WmsError::LayerNotDefined(_))
        ));
    }

    #[test]
    fn raster_icon_matches_geoserver_gradient_checker_contract() {
        let plan = LegendPlan {
            layer: "demo:raster".into(),
            style: "raster".into(),
            source_styles: vec!["raster".into()],
            format: MapFormat::Png,
            width: 32,
            height: 24,
            scale: 1.0,
            transparent: true,
            rule: None,
        };
        let raster_style = tastegeo_style::Style {
            name: Some("raster".into()),
            rules: vec![tastegeo_style::Rule {
                symbolizers: vec![tastegeo_style::Symbolizer {
                    kind: tastegeo_style::SymbolizerKind::Raster,
                    parameters: Vec::new(),
                }],
                ..tastegeo_style::Rule::default()
            }],
        };
        let response = execute_legend(&plan, &raster_style, legend_limits()).unwrap();
        let decoder = png::Decoder::new(response.body.as_slice());
        let mut reader = decoder.read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size()];
        let output = reader.next_frame(&mut pixels).unwrap();
        let pixels = &pixels[..output.buffer_size()];
        assert_eq!(&pixels[0..4], &[0, 0, 255, 255]);
        let pixel = |x: usize, y: usize| &pixels[(y * 32 + x) * 4..(y * 32 + x + 1) * 4];
        assert_eq!(pixel(1, 1), &[160, 190, 235, 255]);
        assert_eq!(pixel(2, 1), &[92, 112, 191, 255]);
        assert_eq!(pixel(31, 23), &[0, 0, 255, 255]);
    }

    #[test]
    fn enforces_update_sequence_operation_and_output_limits() {
        assert_eq!(
            get_capabilities(
                &context(b"SERVICE=WMS&REQUEST=GetCapabilities&UPDATESEQUENCE=7"),
                &catalog(),
                &metadata(),
                64 * 1024
            ),
            Err(WmsError::CurrentUpdateSequence)
        );
        assert_eq!(
            get_capabilities(
                &context(b"SERVICE=WMS&REQUEST=GetCapabilities&UPDATESEQUENCE=8"),
                &catalog(),
                &metadata(),
                64 * 1024
            ),
            Err(WmsError::InvalidUpdateSequence)
        );
        assert_eq!(
            get_capabilities(
                &context(b"SERVICE=WMS&REQUEST=GetMap"),
                &catalog(),
                &metadata(),
                64 * 1024
            ),
            Err(WmsError::InvalidOperation)
        );
        assert_eq!(
            get_capabilities(
                &context(b"SERVICE=WMS&REQUEST=GetCapabilities"),
                &catalog(),
                &metadata(),
                16
            ),
            Err(WmsError::OutputLimit)
        );
        assert_eq!(
            WmsError::CurrentUpdateSequence.to_ogc_exception().code,
            "CurrentUpdateSequence"
        );
        let invalid_size = WmsError::InvalidParameter("WIDTH").to_ogc_exception();
        assert_eq!(invalid_size.code, "MissingOrInvalidParameter");
        assert_eq!(invalid_size.locator, None);
        let image_limit = WmsError::ImageLimit.to_ogc_exception();
        assert_eq!(image_limit.code, "MaxMemoryExceeded");
        assert_eq!(image_limit.locator, None);
        for (parameter, code) in [
            ("CRS", "InvalidCRS"),
            ("FORMAT", "InvalidFormat"),
            ("I", "InvalidPoint"),
        ] {
            assert_eq!(
                WmsError::InvalidParameter(parameter)
                    .to_ogc_exception()
                    .code,
                code
            );
        }
    }

    #[test]
    fn request_language_distinguishes_null_from_empty_and_never_changes_shared_styles() {
        let mut input = layer_input();
        input.style=tastegeo_style::parse_sld(br#"<StyledLayerDescriptor><Rule><TextSymbolizer><Label><Function name="Recode"><Function name="language"/><Literal/><Literal>Wrong default</Literal><Literal>en</Literal><Literal>English</Literal><Literal>fr</Literal><Literal>Francais</Literal></Function></Label><Font><CssParameter name="font-family">SansSerif</CssParameter><CssParameter name="font-size">10</CssParameter></Font><LabelPlacement><PointPlacement><AnchorPoint><AnchorPointX>0.5</AnchorPointX></AnchorPoint></PointPlacement></LabelPlacement></TextSymbolizer></Rule></StyledLayerDescriptor>"#,tastegeo_style::ParseLimits::default()).unwrap();
        let original = input.style.clone();
        let base = "SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS=roads&STYLES=&CRS=EPSG:4326&BBOX=0,0,10,10&WIDTH=64&HEIGHT=64&FORMAT=image/png&TRANSPARENT=true";
        let mut images = Vec::new();
        for (language, visible) in [
            ("", false),
            ("en", true),
            ("fr", true),
            ("de", false),
            ("", false),
        ] {
            let query = if language.is_empty() {
                base.to_owned()
            } else {
                format!("{base}&LANGUAGE={language}")
            };
            let plan = plan_get_map(&context(query.as_bytes()), &catalog(), map_limits()).unwrap();
            let response =
                execute_get_map(&plan, std::slice::from_ref(&input), execution_limits()).unwrap();
            let mut reader = png::Decoder::new(response.body.as_slice())
                .read_info()
                .unwrap();
            let mut pixels = vec![0; reader.output_buffer_size()];
            reader.next_frame(&mut pixels).unwrap();
            assert_eq!(
                pixels.as_chunks::<4>().0.iter().any(|p| p[3] > 0),
                visible,
                "language={language}"
            );
            assert_eq!(input.style, original);
            images.push(pixels);
        }
        assert_ne!(images[1], images[2]);
        assert_eq!(images[0], images[4]);
        let invalid = format!("{base}&LANGUAGE={}", "e".repeat(65));
        assert_eq!(
            plan_get_map(&context(invalid.as_bytes()), &catalog(), map_limits()),
            Err(WmsError::InvalidParameter("LANGUAGE"))
        );
    }

    #[test]
    fn world_edge_derivatives_do_not_disable_map_generalization() {
        let mut plan=plan_get_map(&context(b"SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS=roads&STYLES=&CRS=EPSG:3857&BBOX=0,0,1,1&WIDTH=20&HEIGHT=20&FORMAT=image/png"),&catalog(),map_limits()).unwrap();
        plan.width = 320;
        plan.height = 240;
        plan.bbox = Envelope::new(
            -20_037_508.342_789_244,
            -19_971_868.880_408_563,
            20_037_508.391_971_34,
            18_440_002.895_114_224,
        );
        let spans = map_generalization_spans(&plan, CrsId::Epsg(4326));
        assert!((spans[0] - 0.900_000_001_104_5).abs() < 1e-9, "{spans:?}");
        assert!(
            (spans[1] - 0.127_314_350_839_788).abs() < 1e-10,
            "{spans:?}"
        );
        let style = tastegeo_style::parse_sld(br#"<StyledLayerDescriptor><Rule><LineSymbolizer><Stroke><CssParameter name="stroke-width">0.5</CssParameter></Stroke></LineSymbolizer></Rule></StyledLayerDescriptor>"#, tastegeo_style::ParseLimits::default()).unwrap();
        let padding = vector_hint::rendering_buffer(&style, scale_denominator(&plan).unwrap());
        assert!((padding - 2.0).abs() < f64::EPSILON);
        let reader_spans = map_spans_with_padding(&plan, CrsId::Epsg(4326), padding);
        assert!((reader_spans[0] - 0.900_000_001_104_513).abs() < 1e-12);
        assert!((reader_spans[1] - 0.121_118_068_306_771).abs() < 1e-12);
        assert!(
            tastegeo_crs::transform_coordinates(
                &[Coordinate::xy(plan.bbox.min_x - 1.0, 0.0)],
                plan.crs,
                CrsId::Epsg(4326),
                TransformLimits { max_coordinates: 1 }
            )
            .is_err()
        );
    }

    #[test]
    fn plans_get_map_with_version_axis_style_and_image_semantics() {
        let plan = plan_get_map(
            &context(b"SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS=roads&STYLES=&CRS=EPSG:4326&BBOX=37,126,38,127&WIDTH=256&HEIGHT=128&FORMAT=image/png&TRANSPARENT=TRUE&BGCOLOR=0x1122AA&DPI=180"),
            &catalog(), map_limits(),
        ).unwrap();
        assert_eq!(
            plan.layers,
            vec![MapLayer {
                name: "roads".into(),
                style: "default".into(),
                filter: None,
                sort: Vec::new(),
                sld: None,
            }]
        );
        assert_eq!(plan.bbox, Envelope::new(126.0, 37.0, 127.0, 38.0));
        assert_eq!(plan.crs, CrsId::Epsg(4326));
        assert_eq!(plan.format, MapFormat::Png);
        assert!(plan.transparent);
        assert_eq!(plan.background, [0x11, 0x22, 0xaa]);
        assert_eq!(plan.dpi, 180);
        assert_eq!(
            vector_source_crs(None, Some("EPSG:26713")),
            Ok(CrsId::Epsg(26713))
        );
        assert_eq!(
            vector_source_crs(None, Some("invalid")),
            Err(WmsError::InvalidLayerInput)
        );

        let multiple = plan_get_map(
            &context(b"SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS=roads,roads&STYLES=&CRS=EPSG:4326&BBOX=0,0,1,1&WIDTH=1&HEIGHT=1&FORMAT=image/png"),
            &catalog(),
            map_limits(),
        )
        .unwrap();
        assert_eq!(multiple.layers.len(), 2);

        // Without VERSION the map is a 1.1.1 one: its extent is longitude first.
        let plan = plan_get_map(
            &context(b"SERVICE=WMS&REQUEST=GetMap&LAYERS=roads&STYLES=&CRS=EPSG:4326&BBOX=0,0,2,1&WIDTH=1&HEIGHT=1&FORMAT=image/png"),
            &catalog(),
            map_limits(),
        )
        .unwrap();
        assert_eq!(plan.version, V111);
        assert_eq!(plan.bbox, Envelope::new(0.0, 0.0, 2.0, 1.0));

        let plan = plan_get_map(
            &context(b"SERVICE=WMS&REQUEST=GetMap&VERSION=1.1.1&LAYERS=roads&STYLES=default&SRS=EPSG:4326&BBOX=126,37,127,38&WIDTH=1&HEIGHT=1&FORMAT=image/jpeg"),
            &catalog(), map_limits(),
        ).unwrap();
        assert_eq!(plan.bbox, Envelope::new(126.0, 37.0, 127.0, 38.0));
        assert!(!plan.transparent);
        assert_eq!(plan.dpi, 90);
    }

    #[test]
    fn plans_the_extra_map_parameters() {
        let plan = |extra: &str| {
            let query = format!(
                "SERVICE=WMS&REQUEST=GetMap&VERSION=1.1.1&STYLES=&SRS=EPSG:4326&BBOX=0,0,10,10&WIDTH=10&HEIGHT=10&LAYERS=roads,roads&{extra}"
            );
            plan_get_map(&context(query.as_bytes()), &catalog(), map_limits())
        };
        let full = plan("FORMAT=image/geotiff8&ANGLE=-90&MAXFEATURES=5&STARTINDEX=2&SORTBY=(name%20D,id)(id)&FEATUREID=roads.1,2&TRANSPARENT=yes&FORMAT_OPTIONS=antialias:none;dpi:180").unwrap();
        assert_eq!(full.format, MapFormat::GeoTiff8);
        assert!((full.options.angle - 270.0).abs() < f64::EPSILON);
        assert_eq!(full.options.max_features, Some(5));
        assert_eq!(full.options.start_index, 2);
        assert_eq!(full.layers[0].sort.len(), 2);
        assert_eq!(full.layers[1].sort.len(), 1);
        assert_eq!(
            full.layers[1].filter.as_ref().unwrap().parameter,
            "FEATUREID"
        );
        assert_eq!(
            (full.dpi, full.antialias, full.transparent),
            (180, false, false)
        );
        assert!((full.options.symbol_scale.unwrap() - 1.984).abs() < 0.001);
        for (wrong, name) in [
            ("FORMAT=image/png&SORTBY=name", "SORTBY"),
            ("FORMAT=image/png&ANGLE=x", "ANGLE"),
            ("FORMAT=image/png&CLIP=POINT(1%201)", "CLIP"),
            (
                "FORMAT=image/png&FEATUREID=1&CQL_FILTER=INCLUDE",
                "FEATUREID",
            ),
            ("FORMAT=image/png&SLD_BODY=bad", "SLD_BODY"),
        ] {
            assert_eq!(
                plan(wrong),
                Err(WmsError::InvalidParameter(name)),
                "{wrong}"
            );
        }
    }

    #[test]
    fn turns_a_map_clockwise_and_cuts_it_to_the_clip_polygon() {
        let plan = |extra: &str| {
            let query = format!(
                "SERVICE=WMS&REQUEST=GetMap&VERSION=1.1.1&STYLES=&SRS=EPSG:4326&BBOX=0,0,10,10&WIDTH=10&HEIGHT=10&LAYERS=roads&FORMAT=image/png&{extra}"
            );
            plan_get_map(&context(query.as_bytes()), &catalog(), map_limits()).unwrap()
        };
        let turned = plan("ANGLE=90");
        let Geometry::Point(Some(top)) =
            turned.turn_geometry(Geometry::Point(Some(Coordinate::xy(5.0, 9.0))))
        else {
            panic!("a point stays a point");
        };
        assert!((top.x - 9.0).abs() < 1e-9 && (top.y - 5.0).abs() < 1e-9);

        // A picture turns the same way: its top row becomes its right column.
        let straight = turned.straight();
        let red = [255, 0, 0, 255];
        let image = tastegeo_render::RasterImage {
            width: straight.width,
            height: straight.height,
            rgba: (0..straight.height)
                .flat_map(|row| {
                    let y = straight.bbox.max_y - f64::from(row) - 0.5;
                    (0..straight.width).flat_map(move |_| if y > 9.0 { red } else { [0; 4] })
                })
                .collect(),
        };
        let image = turned.turn_image(&image);
        for (index, pixel) in image.rgba.as_chunks::<4>().0.iter().enumerate() {
            assert_eq!(*pixel == red, index % 10 == 9, "{index}");
        }

        let clipped = plan("CLIP=SRID=4326;POLYGON((2%202,6%202,6%208,2%208,2%202))");
        let mut image = tastegeo_render::RasterImage {
            width: 10,
            height: 10,
            rgba: vec![255; 400],
        };
        clipped.clip_image(&mut image).unwrap();
        let left = image.rgba.as_chunks::<4>().0;
        assert_eq!(left.iter().filter(|pixel| pixel[3] == 255).count(), 24);
        assert_eq!((left[22][3], left[21][3], left[12][3]), (255, 0, 0));
        let area = options::clip_area(&clipped, CrsId::Epsg(4326))
            .unwrap()
            .unwrap();
        let line = Geometry::LineString(vec![Coordinate::xy(0.0, 5.0), Coordinate::xy(10.0, 5.0)]);
        assert_eq!(
            tastegeo_geometry::clip(&line, &area)
                .unwrap()
                .envelope()
                .unwrap(),
            Envelope::new(2.0, 5.0, 6.0, 5.0)
        );
        let outside = Geometry::Point(Some(Coordinate::xy(9.0, 9.0)));
        assert_eq!(tastegeo_geometry::clip(&outside, &area), None);
    }

    #[test]
    fn resolves_wms_styles_by_default_workspace_then_global_and_local_fallback() {
        let mut catalog = catalog();
        catalog.default_workspace = Some("ne".into());
        for name in ["scope", "ne:scope", "sf:scope", "ne:local", "sf:other"] {
            let mut style = catalog.styles["default"].clone();
            style.name = name.into();
            catalog.styles.insert(name.into(), style);
        }
        for (requested, expected) in [
            ("scope", "ne:scope"),
            ("sf:scope", "sf:scope"),
            ("local", "ne:local"),
            ("other", "sf:other"),
            ("default", "default"),
            ("", "default"),
        ] {
            let query = format!(
                "SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS=roads&STYLES={requested}&CRS=EPSG:3857&BBOX=0,0,1,1&WIDTH=20&HEIGHT=20&FORMAT=image/png"
            );
            assert_eq!(
                plan_get_map(&context(query.as_bytes()), &catalog, map_limits())
                    .unwrap()
                    .layers[0]
                    .style,
                expected
            );
            let query = format!(
                "SERVICE=WMS&REQUEST=GetLegendGraphic&LAYER=roads&STYLE={requested}&FORMAT=image/png"
            );
            assert_eq!(
                plan_legend(&context(query.as_bytes()), &catalog, legend_limits())
                    .unwrap()
                    .source_styles,
                [expected]
            );
        }
        catalog.default_workspace = Some("sf".into());
        assert_eq!(
            resolve_requested_style(&catalog, "scope").as_deref(),
            Some("sf:scope")
        );
        catalog.default_workspace = None;
        assert_eq!(
            resolve_requested_style(&catalog, "scope").as_deref(),
            Some("scope")
        );
        assert_eq!(resolve_requested_style(&catalog, "missing:scope"), None);
        assert_eq!(resolve_requested_style(&catalog, "missing"), None);
    }

    #[test]
    fn catalog_group_style_references_do_not_rebind_to_default_workspace() {
        let mut catalog = catalog();
        catalog.default_workspace = Some("ne".into());
        for name in ["scope", "ne:scope"] {
            let mut style = catalog.styles["default"].clone();
            style.name = name.into();
            catalog.styles.insert(name.into(), style);
        }
        catalog.layer_groups.get_mut("transport").unwrap().styles = vec![Some("scope".into())];
        let query = context(b"SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS=transport&STYLES=&CRS=EPSG:3857&BBOX=0,0,1,1&WIDTH=20&HEIGHT=20&FORMAT=image/png");
        assert_eq!(
            plan_get_map(&query, &catalog, map_limits()).unwrap().layers[0].style,
            "scope"
        );
        let query = context(
            b"SERVICE=WMS&REQUEST=GetLegendGraphic&LAYER=transport&STYLE=&FORMAT=image/png",
        );
        assert_eq!(
            plan_legend(&query, &catalog, legend_limits())
                .unwrap()
                .source_styles,
            ["scope"]
        );
    }

    #[test]
    fn rejects_get_map_catalog_parameter_and_resource_limit_errors() {
        let prefix = "SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0";
        let request = |suffix: &str| context(format!("{prefix}&{suffix}").as_bytes());
        assert!(
            plan_get_map(
                &request(
                    "LAYERS=roads&CRS=EPSG:4326&BBOX=0,0,1,1&WIDTH=1&HEIGHT=1&FORMAT=image/png"
                ),
                &catalog(),
                map_limits()
            )
            .is_ok()
        );
        assert!(matches!(
            plan_get_map(
                &request(
                    "LAYERS=missing&STYLES=&CRS=EPSG:4326&BBOX=0,0,1,1&WIDTH=1&HEIGHT=1&FORMAT=image/png"
                ),
                &catalog(),
                map_limits()
            ),
            Err(WmsError::LayerNotDefined(_))
        ));
        assert!(matches!(
            plan_get_map(
                &request(
                    "LAYERS=roads&STYLES=missing&CRS=EPSG:4326&BBOX=0,0,1,1&WIDTH=1&HEIGHT=1&FORMAT=image/png"
                ),
                &catalog(),
                map_limits()
            ),
            Err(WmsError::StyleNotDefined(_))
        ));
        assert_eq!(
            plan_get_map(
                &request(
                    "LAYERS=roads&STYLES=&CRS=EPSG:4326&BBOX=0,0,1,1&WIDTH=5000&HEIGHT=1&FORMAT=image/png"
                ),
                &catalog(),
                map_limits()
            ),
            Err(WmsError::ImageLimit)
        );
        let jpeg = plan_get_map(
            &request("LAYERS=roads&STYLES=&CRS=EPSG:4326&BBOX=0,0,1,1&WIDTH=1&HEIGHT=1&FORMAT=image/jpeg&TRANSPARENT=TRUE&BGCOLOR=000000"),
            &catalog(), map_limits(),
        ).unwrap();
        assert!(jpeg.transparent);
        assert_eq!(jpeg.background, [0, 0, 0]);
        assert_eq!(
            plan_get_map(
                &request(
                    "LAYERS=roads&STYLES=&CRS=EPSG:4326&BBOX=1,1,0,0&WIDTH=1&HEIGHT=1&FORMAT=image/png"
                ),
                &catalog(),
                map_limits()
            ),
            Err(WmsError::InvalidParameter("BBOX"))
        );
    }

    /// `ras:Contour` draws the levels of a raster band with the style's line rule.
    #[test]
    fn draws_contours_of_a_raster_band() {
        let plan = plan_get_map(
            &context(b"SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS=roads&STYLES=&CRS=CRS:84&BBOX=0,0,32,32&WIDTH=32&HEIGHT=32&FORMAT=image/png&TRANSPARENT=TRUE&FORMAT_OPTIONS=antialias:none"),
            &catalog(), map_limits(),
        ).unwrap();
        let schema = CoverageSchema {
            name: "dem".into(),
            crs: plan.crs,
            envelope: plan.bbox,
            width: 32,
            height: 32,
            bands: vec![tastegeo_datastore_api::RasterBand {
                name: "height".into(),
                data_type: RasterDataType::Float32,
                no_data: None,
            }],
        };
        let query = RasterQuery {
            coverage_name: "dem".into(),
            envelope: plan.bbox,
            crs: plan.crs,
            width: 32,
            height: 32,
            bands: vec![0],
            resampling: ResamplingMethod::Nearest,
        };
        // Heights rise by one per column.
        let mut data = Vec::new();
        for _ in 0..32 {
            for x in 0..32_u8 {
                data.extend_from_slice(&f32::from(x).to_le_bytes());
            }
        }
        let sld = r#"<StyledLayerDescriptor xmlns:ogc="http://www.opengis.net/ogc"><NamedLayer><UserStyle><FeatureTypeStyle>
<Transformation><ogc:Function name="ras:Contour"><ogc:Function name="parameter"><ogc:Literal>data</ogc:Literal></ogc:Function><ogc:Function name="parameter"><ogc:Literal>levels</ogc:Literal><ogc:Literal>10</ogc:Literal><ogc:Literal>20</ogc:Literal></ogc:Function></ogc:Function></Transformation>
<Rule><LineSymbolizer><Stroke><CssParameter name="stroke">#FF0000</CssParameter><CssParameter name="stroke-width">1</CssParameter></Stroke></LineSymbolizer></Rule>
</FeatureTypeStyle></UserStyle></NamedLayer></StyledLayerDescriptor>"#;
        let input = RasterRenderInput {
            layer_name: "roads".into(),
            style_name: "default".into(),
            schema,
            query,
            chunks: vec![RasterChunk {
                x: 0,
                y: 0,
                width: 32,
                height: 32,
                band: 0,
                data_type: RasterDataType::Float32,
                data,
            }],
            style: tastegeo_style::parse_sld(
                sld.as_bytes(),
                tastegeo_style::ParseLimits::default(),
            )
            .unwrap(),
        };
        let png = execute_raster_get_map(&plan, &input, execution_limits()).unwrap();
        let mut reader = png::Decoder::new(png.body.as_slice()).read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size()];
        reader.next_frame(&mut pixels).unwrap();
        let alpha = |x: usize, y: usize| pixels[(y * 32 + x) * 4 + 3];
        let red = |x: usize, y: usize| pixels[(y * 32 + x) * 4];
        // The 10 and 20 lines run down the columns whose centres hold those heights.
        for x in [10, 20] {
            assert!(alpha(x, 16) > 0 && red(x, 16) == 255, "column {x}");
        }
        for x in [5, 15, 25] {
            assert_eq!(alpha(x, 16), 0, "column {x}");
        }
    }

    /// `vec:Heatmap` colours the density with the rule's colour map and `vec:PointStacker` draws one
    /// point per cell, styled by its `count`.
    #[test]
    #[allow(clippy::too_many_lines)]
    fn draws_heatmap_and_point_stacker_transformations() {
        let point = |id: &str, x: f64, y: f64| Feature {
            id: id.into(),
            values: BTreeMap::from([(
                "geom".into(),
                Value::Geometry(Geometry::Point(Some(Coordinate::xy(x, y)))),
            )]),
        };
        let input = |sld: &str| {
            let mut input = layer_input();
            input.features = vec![
                point("a", 5.0, 5.0),
                point("b", 5.1, 5.1),
                point("c", 1.0, 1.0),
            ];
            input.style =
                tastegeo_style::parse_sld(sld.as_bytes(), tastegeo_style::ParseLimits::default())
                    .unwrap();
            input
        };
        let plan = plan_get_map(
            &context(b"SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS=roads&STYLES=&CRS=CRS:84&BBOX=0,0,10,10&WIDTH=32&HEIGHT=32&FORMAT=image/png&TRANSPARENT=TRUE"),
            &catalog(), map_limits(),
        ).unwrap();
        let pixels = |response: MapResponse| {
            let mut reader = png::Decoder::new(response.body.as_slice())
                .read_info()
                .unwrap();
            let mut pixels = vec![0; reader.output_buffer_size()];
            let info = reader.next_frame(&mut pixels).unwrap();
            assert_eq!(info.color_type, png::ColorType::Rgba);
            move |x: usize, y: usize| -> [u8; 4] {
                let at = (y * 32 + x) * 4;
                [pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3]]
            }
        };

        let heat = r##"<StyledLayerDescriptor xmlns:ogc="http://www.opengis.net/ogc"><NamedLayer><UserStyle><FeatureTypeStyle>
<Transformation><ogc:Function name="vec:Heatmap"><ogc:Function name="parameter"><ogc:Literal>data</ogc:Literal></ogc:Function><ogc:Function name="parameter"><ogc:Literal>radiusPixels</ogc:Literal><ogc:Function name="env"><ogc:Literal>radius</ogc:Literal><ogc:Literal>6</ogc:Literal></ogc:Function></ogc:Function></ogc:Function></Transformation>
<Rule><RasterSymbolizer><ColorMap type="ramp"><ColorMapEntry color="#FFFFFF" quantity="0" opacity="0"/><ColorMapEntry color="#FF0000" quantity="1" opacity="1"/></ColorMap></RasterSymbolizer></Rule>
</FeatureTypeStyle></UserStyle></NamedLayer></StyledLayerDescriptor>"##;
        let at = pixels(execute_get_map(&plan, &[input(heat)], execution_limits()).unwrap());
        let hot = at(16, 16);
        assert!(hot[0] > 200 && hot[1] < 80 && hot[3] > 200, "{hot:?}");
        assert!(
            at(3, 28)[3] > 0 && at(3, 28)[3] < hot[3],
            "the single point is cooler"
        );
        assert_eq!(at(31, 0)[3], 0, "far from every point stays clear");

        let stacked = r#"<StyledLayerDescriptor xmlns:ogc="http://www.opengis.net/ogc"><NamedLayer><UserStyle><FeatureTypeStyle>
<Transformation><ogc:Function name="vec:PointStacker"><ogc:Function name="parameter"><ogc:Literal>data</ogc:Literal></ogc:Function><ogc:Function name="parameter"><ogc:Literal>cellSize</ogc:Literal><ogc:Literal>10</ogc:Literal></ogc:Function></ogc:Function></Transformation>
<Rule><ogc:Filter><ogc:PropertyIsGreaterThan><ogc:PropertyName>count</ogc:PropertyName><ogc:Literal>1</ogc:Literal></ogc:PropertyIsGreaterThan></ogc:Filter><PointSymbolizer><Graphic><Mark><WellKnownName>square</WellKnownName><Fill><CssParameter name="fill">#FF0000</CssParameter></Fill></Mark><Size>8</Size></Graphic></PointSymbolizer></Rule>
<Rule><ogc:Filter><ogc:PropertyIsEqualTo><ogc:PropertyName>count</ogc:PropertyName><ogc:Literal>1</ogc:Literal></ogc:PropertyIsEqualTo></ogc:Filter><PointSymbolizer><Graphic><Mark><WellKnownName>square</WellKnownName><Fill><CssParameter name="fill">#0000FF</CssParameter></Fill></Mark><Size>8</Size></Graphic></PointSymbolizer></Rule>
</FeatureTypeStyle></UserStyle></NamedLayer></StyledLayerDescriptor>"#;
        let at = pixels(execute_get_map(&plan, &[input(stacked)], execution_limits()).unwrap());
        assert_eq!(
            at(16, 16),
            [255, 0, 0, 255],
            "two points stacked into one red mark"
        );
        assert_eq!(at(3, 28), [0, 0, 255, 255], "the lone point is blue");
        assert_eq!(at(31, 0)[3], 0);

        // GetFeatureInfo answers with what the map shows: the heat value, or the stacked point.
        let limits = FeatureInfoLimits {
            map: map_limits(),
            max_feature_count: 10,
            max_features_per_layer: 100,
            max_buffer: 16,
            max_output_bytes: 64 * 1024,
            max_coordinates: 10_000,
            max_render_pixel_operations: 1_000_000,
            render: execution_limits().render,
            raster: execution_limits().raster,
        };
        let info = |sld: &str, i: u32, j: u32| {
            let query = format!(
                "SERVICE=WMS&REQUEST=GetFeatureInfo&VERSION=1.3.0&LAYERS=roads&STYLES=&QUERY_LAYERS=roads&CRS=CRS:84&BBOX=0,0,10,10&WIDTH=32&HEIGHT=32&FORMAT=image/png&INFO_FORMAT=application/json&I={i}&J={j}&FEATURE_COUNT=5"
            );
            let plan = plan_feature_info(&context(query.as_bytes()), &catalog(), limits).unwrap();
            let response = execute_feature_info(&plan, &[input(sld)], limits).unwrap();
            serde_json::from_slice::<serde_json::Value>(&response.body).unwrap()
        };
        let hot = info(heat, 16, 16);
        assert!(
            hot["features"][0]["properties"]["value"].as_f64().unwrap() > 0.9,
            "{hot}"
        );
        assert_eq!(info(heat, 31, 0)["features"].as_array().unwrap().len(), 0);
        let stack = info(stacked, 16, 16);
        assert_eq!(stack["features"].as_array().unwrap().len(), 1, "{stack}");
        assert_eq!(stack["features"][0]["properties"]["count"], 2);
        assert_eq!(
            info(stacked, 3, 28)["features"][0]["properties"]["count"],
            1
        );

        // The heat map's legend is its colour map; the stacker's legend shows its marks.
        let legend_plan = plan_legend(
            &context(b"SERVICE=WMS&REQUEST=GetLegendGraphic&VERSION=1.1.1&LAYER=roads&FORMAT=image/png&WIDTH=32&HEIGHT=24&SCALE=1000"),
            &catalog(),
            legend_limits(),
        )
        .unwrap();
        for sld in [heat, stacked] {
            let legend = execute_legend(&legend_plan, &input(sld).style, legend_limits()).unwrap();
            let mut reader = png::Decoder::new(legend.body.as_slice())
                .read_info()
                .unwrap();
            let mut pixels = vec![0; reader.output_buffer_size()];
            let frame = reader.next_frame(&mut pixels).unwrap();
            let pixels = &pixels[..frame.buffer_size()];
            let channels = pixels.len() / (32 * 24);
            assert!(
                pixels
                    .chunks(channels)
                    .any(|pixel| pixel[0] > 200 && pixel[1] < 60),
                "a red swatch in the legend"
            );
        }

        // A transformation this server does not run fails the map instead of drawing raw data.
        let contour = stacked.replace("vec:PointStacker", "ras:Contour");
        assert_eq!(
            execute_get_map(&plan, &[input(&contour)], execution_limits()),
            Err(WmsError::RenderFailure)
        );
    }

    #[test]
    fn env_values_restyle_the_map_and_kml_lays_the_map_over_the_earth() {
        assert_eq!(
            parse_env("color:FF0000;size:4;note:a\\:b"),
            std::collections::BTreeMap::from([
                ("color".to_owned(), "FF0000".to_owned()),
                ("note".to_owned(), "a:b".to_owned()),
                ("size".to_owned(), "4".to_owned()),
            ])
        );
        let sld = r#"<StyledLayerDescriptor xmlns:ogc="http://www.opengis.net/ogc"><NamedLayer><UserStyle><FeatureTypeStyle><Rule><PointSymbolizer><Graphic><Mark><WellKnownName>square</WellKnownName><Fill><CssParameter name="fill"><ogc:Function name="env"><ogc:Literal>color</ogc:Literal><ogc:Literal>#0000FF</ogc:Literal></ogc:Function></CssParameter></Fill></Mark><Size>6</Size></Graphic></PointSymbolizer></Rule></FeatureTypeStyle></UserStyle></NamedLayer></StyledLayerDescriptor>"#;
        let mut input = layer_input();
        let mut pixel = |query: &[u8]| {
            let plan = plan_get_map(&context(query), &catalog(), map_limits()).unwrap();
            input.style = tastegeo_style::parse_sld(
                tastegeo_style::apply_env(sld, &plan.env).as_bytes(),
                tastegeo_style::ParseLimits::default(),
            )
            .unwrap();
            let png =
                execute_get_map(&plan, std::slice::from_ref(&input), execution_limits()).unwrap();
            let mut reader = png::Decoder::new(png.body.as_slice()).read_info().unwrap();
            let mut pixels = vec![0; reader.output_buffer_size()];
            reader.next_frame(&mut pixels).unwrap();
            let at = (16 * 32 + 16) * 4;
            [pixels[at], pixels[at + 1], pixels[at + 2]]
        };
        let base = "SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS=roads&STYLES=&CRS=CRS:84&BBOX=0,0,10,10&WIDTH=32&HEIGHT=32&FORMAT=image/png&TRANSPARENT=TRUE";
        assert_eq!(pixel(base.as_bytes()), [0, 0, 255], "the env default");
        assert_eq!(
            pixel(format!("{base}&ENV=color:%23FF0000").as_bytes()),
            [255, 0, 0]
        );

        assert!(is_kml_format("application/vnd.google-earth.kml+xml") && is_kml_format("KML"));
        let request = context(b"SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS=roads&STYLES=&CRS=EPSG:3857&BBOX=0,0,1113194.9,1118890&WIDTH=256&HEIGHT=256&FORMAT=image/png");
        let plan = plan_get_map(&request, &catalog(), map_limits()).unwrap();
        let kml = kml_ground_overlay(&plan, "https://maps.example/ows", &request.parameters, None)
            .unwrap();
        assert_eq!(kml.content_type, "application/vnd.google-earth.kml+xml");
        let text = String::from_utf8(kml.body).unwrap();
        assert!(text.contains("<href>https://maps.example/ows?BBOX=0%2C0%2C1113194.9%2C1118890&amp;CRS=EPSG%3A3857"), "{text}");
        assert!(
            text.contains("FORMAT=image%2Fpng&amp;TRANSPARENT=TRUE</href>"),
            "{text}"
        );
        let number = |tag: &str| -> f64 {
            text.split(&format!("<{tag}>"))
                .nth(1)
                .unwrap()
                .split('<')
                .next()
                .unwrap()
                .parse()
                .unwrap()
        };
        assert!((number("east") - 10.0).abs() < 1e-3 && number("west").abs() < 1e-9);
        assert!((number("north") - 10.0).abs() < 1e-2 && number("south").abs() < 1e-9);
    }

    #[test]
    fn executes_get_map_through_feature_style_render_and_image_encoders() {
        let png_plan = plan_get_map(
            &context(b"SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS=roads&STYLES=&CRS=EPSG:4326&BBOX=0,0,10,10&WIDTH=32&HEIGHT=32&FORMAT=image/png&TRANSPARENT=TRUE"),
            &catalog(), map_limits(),
        ).unwrap();
        let first = execute_get_map(&png_plan, &[layer_input()], execution_limits()).unwrap();
        let second = execute_get_map(&png_plan, &[layer_input()], execution_limits()).unwrap();
        assert_eq!(first, second);
        assert_eq!(first.content_type, "image/png");
        assert_eq!(&first.body[..8], b"\x89PNG\r\n\x1a\n");

        let jpeg_plan = plan_get_map(
            &context(b"SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS=roads&STYLES=&CRS=EPSG:4326&BBOX=0,0,10,10&WIDTH=32&HEIGHT=32&FORMAT=image/jpeg&TRANSPARENT=TRUE&BGCOLOR=FFFFFF"),
            &catalog(), map_limits(),
        ).unwrap();
        let jpeg = execute_get_map(&jpeg_plan, &[layer_input()], execution_limits()).unwrap();
        assert_eq!(jpeg.content_type, "image/jpeg");
        assert_eq!(&jpeg.body[..2], &[0xff, 0xd8]);
        assert_eq!(&jpeg.body[jpeg.body.len() - 2..], &[0xff, 0xd9]);

        assert_eq!(
            execute_get_map(&png_plan, &[], execution_limits()),
            Err(WmsError::InvalidLayerInput)
        );
    }

    #[tokio::test]
    #[allow(clippy::items_after_statements, clippy::too_many_lines)]
    async fn executes_raster_get_map_with_typed_colormap_and_limits() {
        use async_trait::async_trait;
        use futures_util::stream;
        use tastegeo_datastore_api::{
            Capabilities, Capability, RasterStream, ResamplingMethod, StoreError,
        };

        let context = context(b"SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS=roads&STYLES=&CRS=EPSG:4326&BBOX=0,0,1,2&WIDTH=2&HEIGHT=1&FORMAT=image/png&TRANSPARENT=TRUE");
        let plan = plan_get_map(&context, &catalog(), map_limits()).unwrap();
        let schema = CoverageSchema {
            name: "coverage".into(),
            crs: CrsId::Epsg(4326),
            envelope: plan.bbox,
            width: 2,
            height: 1,
            bands: vec![tastegeo_datastore_api::RasterBand {
                name: "value".into(),
                data_type: RasterDataType::UInt8,
                no_data: None,
            }],
        };
        let query = RasterQuery {
            coverage_name: "coverage".into(),
            envelope: plan.bbox,
            crs: plan.crs,
            width: 2,
            height: 1,
            bands: vec![0],
            resampling: ResamplingMethod::Nearest,
        };
        let channel_schema = CoverageSchema {
            bands: vec![
                schema.bands[0].clone(),
                schema.bands[0].clone(),
                schema.bands[0].clone(),
            ],
            ..schema.clone()
        };
        let channel_query = RasterQuery {
            bands: vec![0, 1, 2],
            ..query.clone()
        };
        let channel_symbolizer = tastegeo_style::Symbolizer {
            kind: tastegeo_style::SymbolizerKind::Raster,
            parameters: vec![
                tastegeo_style::StyleParameter::RasterChannel {
                    channel: tastegeo_style::RasterChannel::Red,
                    band: 3,
                },
                tastegeo_style::StyleParameter::RasterChannel {
                    channel: tastegeo_style::RasterChannel::Green,
                    band: 2,
                },
                tastegeo_style::StyleParameter::RasterChannel {
                    channel: tastegeo_style::RasterChannel::Blue,
                    band: 1,
                },
            ],
        };
        assert_eq!(
            raster_symbolizer_model(&channel_symbolizer, &channel_schema, &channel_query)
                .unwrap()
                .0,
            tastegeo_render::RasterColorModel::Rgb {
                red: 2,
                green: 1,
                blue: 0,
            }
        );
        let style = tastegeo_style::Style {
            name: Some("default".into()),
            rules: vec![tastegeo_style::Rule {
                symbolizers: vec![tastegeo_style::Symbolizer {
                    kind: tastegeo_style::SymbolizerKind::Raster,
                    parameters: vec![
                        tastegeo_style::StyleParameter::SymbolOpacity(0.5),
                        tastegeo_style::StyleParameter::ColorMapEntry(
                            tastegeo_style::RasterColorMapEntry {
                                quantity: 0.0,
                                color: tastegeo_style::Color {
                                    red: 0,
                                    green: 0,
                                    blue: 255,
                                },
                                opacity: 1.0,
                                label: None,
                            },
                        ),
                        tastegeo_style::StyleParameter::ColorMapEntry(
                            tastegeo_style::RasterColorMapEntry {
                                quantity: 10.0,
                                color: tastegeo_style::Color {
                                    red: 255,
                                    green: 0,
                                    blue: 0,
                                },
                                opacity: 1.0,
                                label: None,
                            },
                        ),
                    ],
                }],
                ..tastegeo_style::Rule::default()
            }],
        };
        let input = RasterRenderInput {
            layer_name: "roads".into(),
            style_name: "default".into(),
            schema,
            query,
            chunks: vec![RasterChunk {
                x: 0,
                y: 0,
                width: 2,
                height: 1,
                band: 0,
                data_type: RasterDataType::UInt8,
                data: vec![0, 10],
            }],
            style,
        };
        let png = execute_raster_get_map(&plan, &input, execution_limits()).unwrap();
        assert_eq!(png.content_type, "image/png");
        assert_eq!(&png.body[..8], b"\x89PNG\r\n\x1a\n");

        #[derive(Clone)]
        struct MockRasterStore {
            schema: CoverageSchema,
            chunks: Vec<RasterChunk>,
        }
        #[async_trait]
        impl RasterStore for MockRasterStore {
            fn capabilities(&self) -> Capabilities {
                Capabilities::new([Capability::RasterWindow, Capability::BandSelection])
            }

            async fn coverage_types(
                &self,
                _context: &QueryContext,
            ) -> Result<Vec<CoverageSchema>, StoreError> {
                Ok(vec![self.schema.clone()])
            }

            async fn coverage_schema(
                &self,
                _context: &QueryContext,
                name: &str,
            ) -> Result<CoverageSchema, StoreError> {
                (name == self.schema.name)
                    .then(|| self.schema.clone())
                    .ok_or(StoreError::TypeNotFound)
            }

            async fn query_raster(
                &self,
                _context: &QueryContext,
                _query: RasterQuery,
            ) -> Result<RasterStream, StoreError> {
                Ok(Box::pin(stream::iter(
                    self.chunks.clone().into_iter().map(Ok),
                )))
            }
        }
        let store = MockRasterStore {
            schema: input.schema.clone(),
            chunks: input.chunks.clone(),
        };
        let query_context = QueryContext::new("raster-map", 0).with_max_pixels(2);
        let streamed = execute_raster_get_map_from_store(
            &plan,
            &store,
            "coverage",
            input.style.clone(),
            &query_context,
            execution_limits(),
        )
        .await
        .unwrap();
        assert_eq!(streamed.body, png.body);

        let outside_plan = GetMapPlan {
            bbox: Envelope::new(10.0, 10.0, 11.0, 11.0),
            ..plan.clone()
        };
        let outside = execute_raster_get_map_from_store(
            &outside_plan,
            &store,
            "coverage",
            input.style.clone(),
            &query_context,
            execution_limits(),
        )
        .await
        .unwrap();
        let decoder = png::Decoder::new(outside.body.as_slice());
        let mut reader = decoder.read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size()];
        let frame = reader.next_frame(&mut pixels).unwrap();
        assert!(
            pixels[..frame.buffer_size()]
                .as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| pixel[3] == 0)
        );

        let mut vector = layer_input();
        vector.features[0].values.insert(
            "geom".into(),
            Value::Geometry(Geometry::Point(Some(Coordinate::xy(0.5, 0.5)))),
        );
        vector.style.rules[0].symbolizers[0].parameters = vec![
            tastegeo_style::StyleParameter::FillColor(tastegeo_style::Color {
                red: 0,
                green: 255,
                blue: 0,
            }),
            tastegeo_style::StyleParameter::Size(3.0),
        ];
        let mixed_plan = GetMapPlan {
            layers: vec![plan.layers[0].clone(), plan.layers[0].clone()],
            ..plan.clone()
        };
        let raster_then_vector = execute_mixed_get_map(
            &mixed_plan,
            &[
                MixedLayerInput::Raster(&input),
                MixedLayerInput::Vector(&vector),
            ],
            execution_limits(),
        )
        .unwrap();
        let vector_then_raster = execute_mixed_get_map(
            &mixed_plan,
            &[
                MixedLayerInput::Vector(&vector),
                MixedLayerInput::Raster(&input),
            ],
            execution_limits(),
        )
        .unwrap();
        assert_eq!(&raster_then_vector.body[..8], b"\x89PNG\r\n\x1a\n");
        assert_ne!(raster_then_vector.body, vector_then_raster.body);
        assert_eq!(
            execute_mixed_get_map(
                &mixed_plan,
                &[MixedLayerInput::Raster(&input)],
                execution_limits(),
            ),
            Err(WmsError::InvalidLayerInput)
        );

        let mut invalid = input;
        invalid.query.width = 1;
        assert_eq!(
            execute_raster_get_map(&plan, &invalid, execution_limits()),
            Err(WmsError::InvalidLayerInput)
        );
    }

    #[test]
    fn reprojects_native_raster_window_and_leaves_outside_pixels_sparse() {
        let source = RasterQuery {
            coverage_name: "coverage".into(),
            envelope: Envelope::new(-130.0, -10.0, -60.0, 10.0),
            crs: CrsId::Epsg(4326),
            width: 8,
            height: 1,
            bands: vec![0],
            resampling: ResamplingMethod::Nearest,
        };
        let output = RasterQuery {
            coverage_name: "coverage".into(),
            envelope: Envelope::new(
                -20_037_508.342_789_244,
                -1_118_889.974_857_959_4,
                20_037_508.342_789_244,
                1_118_889.974_857_959_4,
            ),
            crs: CrsId::Epsg(3857),
            width: 8,
            height: 1,
            bands: vec![0],
            resampling: ResamplingMethod::Nearest,
        };
        let chunks = reproject_raster_chunks(
            &source,
            &output,
            &[RasterChunk {
                x: 0,
                y: 0,
                width: 8,
                height: 1,
                band: 0,
                data_type: RasterDataType::UInt8,
                data: (0..8).collect(),
            }],
        )
        .unwrap();
        assert_eq!(chunks.len(), 1);
        assert!(chunks[0].x > 0);
        assert!(chunks[0].width < output.width);
        assert_eq!(chunks[0].data.len(), chunks[0].width as usize);
    }

    #[test]
    fn reprojected_reader_gutters_match_public_coverage_crops() {
        type Case = ([f64; 4], [u32; 2], u32, [f64; 4], [u32; 4], [i32; 4]);
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../resources/guides/map-interaction-20261023/raster-grid-goldens.json"
        ))
        .unwrap();
        let cases: Vec<Case> = serde_json::from_value(fixture["cases"].clone()).unwrap();
        for (bounds, size, epsg, view, expected, domain) in cases {
            let schema = CoverageSchema {
                name: "sample".into(),
                crs: CrsId::Epsg(epsg),
                envelope: Envelope::new(bounds[0], bounds[1], bounds[2], bounds[3]),
                width: size[0],
                height: size[1],
                bands: vec![tastegeo_datastore_api::RasterBand {
                    name: "gray".into(),
                    data_type: RasterDataType::UInt8,
                    no_data: None,
                }],
            };
            let output = RasterQuery {
                coverage_name: schema.name.clone(),
                crs: CrsId::Epsg(3857),
                envelope: Envelope::new(view[0], view[1], view[2], view[3]),
                width: 320,
                height: 240,
                bands: vec![0],
                resampling: ResamplingMethod::Nearest,
            };
            let query = raster_source_query(&output, &schema).unwrap().unwrap();
            let x = ((query.envelope.min_x - bounds[0]) / (bounds[2] - bounds[0])
                * f64::from(size[0]))
            .round();
            let y = ((bounds[3] - query.envelope.max_y) / (bounds[3] - bounds[1])
                * f64::from(size[1]))
            .round();
            assert_eq!(
                [x, y, f64::from(query.width), f64::from(query.height)],
                expected.map(f64::from)
            );
            assert_eq!(
                world_image::warp_domain_for_query(&output, &schema, &query),
                Some(domain)
            );
            if size[0] == 720 {
                let points = world_image::coordinates_for_window(&output, &schema, &query).unwrap();
                for (x, y, column, row) in [
                    (0, 0, 180, 47),
                    (319, 0, 539, 47),
                    (0, 239, 180, 312),
                    (319, 239, 539, 312),
                    (160, 120, 360, 180),
                    (73, 145, 262, 217),
                ] {
                    let point = points[y * 320 + x];
                    assert!(
                        (point.x - f64::from(column).mul_add(0.5, -179.75)).abs() < 1e-9,
                        "{x},{y} {point:?}"
                    );
                    assert!(
                        (point.y - f64::from(row).mul_add(-0.5, 89.75)).abs() < 1e-9,
                        "{x},{y} {point:?}"
                    );
                }
            }
            if size[0] == 545 {
                let cells: Vec<[u32; 4]> =
                    serde_json::from_value(fixture["pkNearestCells"].clone()).unwrap();
                let points =
                    world_image::logical_coordinates_for_window(&output, &schema, &query).unwrap();
                for [x, y, column, row] in cells {
                    let p = points[usize::try_from(y * 320 + x).unwrap()];
                    let px = (p.x - bounds[0]) / (bounds[2] - bounds[0]) * f64::from(size[0]) - 0.5;
                    let py = (bounds[3] - p.y) / (bounds[3] - bounds[1]) * f64::from(size[1]) - 0.5;
                    assert!(
                        (px - f64::from(column)).abs() < 1e-6 && (py - f64::from(row)).abs() < 1e-6,
                        "{x},{y} {px},{py} expected {column},{row}"
                    );
                }
            }
        }
    }

    #[test]
    fn raster_boundary_cells_match_actual_reference_warp() {
        let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
            "../../../resources/guides/map-remainder-20261023/raster-boundary-cells.json"
        ))
        .unwrap();
        for case in cases {
            let bounds: [f64; 4] = serde_json::from_value(case["bounds"].clone()).unwrap();
            let size: [u32; 2] = serde_json::from_value(case["size"].clone()).unwrap();
            let view: [f64; 4] = serde_json::from_value(case["view"].clone()).unwrap();
            let output_size: [u32; 2] = serde_json::from_value(case["output"].clone()).unwrap();
            let schema = CoverageSchema {
                name: "boundary".into(),
                crs: CrsId::Epsg(case["epsg"].as_u64().unwrap().try_into().unwrap()),
                envelope: Envelope::new(bounds[0], bounds[1], bounds[2], bounds[3]),
                width: size[0],
                height: size[1],
                bands: vec![tastegeo_datastore_api::RasterBand {
                    name: "gray".into(),
                    data_type: RasterDataType::UInt8,
                    no_data: None,
                }],
            };
            let output = RasterQuery {
                coverage_name: schema.name.clone(),
                crs: CrsId::Epsg(3857),
                envelope: Envelope::new(view[0], view[1], view[2], view[3]),
                width: output_size[0],
                height: output_size[1],
                bands: vec![0],
                resampling: ResamplingMethod::Nearest,
            };
            let query = raster_source_query(&output, &schema).unwrap().unwrap();
            let query = if schema.crs == CrsId::Epsg(4326) {
                query
            } else {
                reader_grid::decimated_window(&query, &output, &schema)
                    .unwrap()
                    .1
            };
            let tile = case["tileWidth"]
                .as_u64()
                .map(|v| u32::try_from(v).unwrap());
            let points = if schema.crs == CrsId::Epsg(4326) {
                world_image::coordinates_for_window_with_tile(&output, &schema, &query, tile)
                    .unwrap()
            } else {
                world_image::logical_coordinates_for_window_with_tile(
                    &output, &schema, &query, tile,
                )
                .unwrap()
            };
            let cells: Vec<[u32; 4]> = serde_json::from_value(case["cells"].clone()).unwrap();
            let mut mismatches = Vec::new();
            for [x, y, col, row] in cells {
                let p = points[usize::try_from(y * output.width + x).unwrap()];
                let px = (p.x - bounds[0]) / (bounds[2] - bounds[0]) * f64::from(size[0]) - 0.5;
                let py = (bounds[3] - p.y) / (bounds[3] - bounds[1]) * f64::from(size[1]) - 0.5;
                if (px - f64::from(col)).abs() > 1e-6 || (py - f64::from(row)).abs() > 1e-6 {
                    mismatches.push((x, y, px, py, col, row));
                }
            }
            assert!(
                mismatches.is_empty(),
                "{}: {} mismatches, first {:?}; window {:?}",
                case["id"],
                mismatches.len(),
                &mismatches[..mismatches.len().min(12)],
                query
            );
        }
    }

    #[test]
    fn non_square_pixels_retain_the_horizontal_ogc_style_scale() {
        let plan=plan_get_map(&context(b"SERVICE=WMS&REQUEST=GetMap&VERSION=1.1.1&LAYERS=roads&STYLES=&SRS=EPSG:3857&BBOX=0,0,8960,1000000&WIDTH=320&HEIGHT=240&FORMAT=image/png"),&catalog(),map_limits()).unwrap();
        assert!((scale_denominator(&plan).unwrap() - 100_000.0).abs() < 1e-6);
        let mut taller = plan.clone();
        taller.height = 480;
        assert_eq!(
            scale_denominator(&plan).unwrap(),
            scale_denominator(&taller).unwrap()
        );
    }

    #[test]
    fn generalization_probes_use_reference_inverse_affine_rounding() {
        let plan=plan_get_map(&context(b"SERVICE=WMS&REQUEST=GetMap&VERSION=1.1.1&LAYERS=roads&STYLES=&SRS=EPSG:3857&BBOX=-13104530.456184167,-25234295.313655183,26970486.22939432,13177576.4618676&WIDTH=640&HEIGHT=360&FORMAT=image/png"),&catalog(),map_limits()).unwrap();
        for padding in [0.0, 1.0] {
            let spans = map_spans_with_padding(&plan, CrsId::Epsg(4326), padding);
            assert_eq!(spans[0].to_bits(), 0.449_999_999_999_971_6_f64.to_bits());
        }
    }

    #[test]
    fn shifted_full_world_queries_include_the_wrapped_western_features() {
        let query = Envelope::new(
            -13_104_530.447_675_664,
            -25_234_295.313_655_183,
            26_970_486.287_084_92,
            13_177_576.461_867_6,
        );
        let bbox = wrapped_query_envelope(query, CrsId::Epsg(3857), CrsId::Epsg(4326)).unwrap();
        assert!(bbox.min_x <= -179.999 && bbox.max_x >= 179.999);
        let shifted = Envelope::new(
            query.min_x - 40_075_016.685_578_49,
            query.min_y,
            query.max_x - 40_075_016.685_578_49,
            query.max_y,
        );
        assert_eq!(
            wrapped_query_envelope(shifted, CrsId::Epsg(3857), CrsId::Epsg(4326)).unwrap(),
            bbox
        );
    }

    #[test]
    fn raster_map_reads_source_cells_before_resampling_the_output() {
        let schema = CoverageSchema {
            name: "coverage".into(),
            crs: CrsId::Epsg(4326),
            envelope: Envelope::new(0.0, 0.0, 12.0, 6.0),
            width: 12,
            height: 6,
            bands: vec![tastegeo_datastore_api::RasterBand {
                name: "gray".into(),
                data_type: RasterDataType::UInt8,
                no_data: None,
            }],
        };
        let output = RasterQuery {
            coverage_name: "coverage".into(),
            crs: schema.crs,
            envelope: Envelope::new(1.2, 1.2, 10.8, 4.8),
            width: 3,
            height: 2,
            bands: vec![0],
            resampling: ResamplingMethod::Nearest,
        };
        let source = raster_source_query(&output, &schema).unwrap().unwrap();
        assert_eq!((source.width, source.height), (10, 4));
        assert_eq!(source.envelope, Envelope::new(1.0, 1.0, 11.0, 5.0));
        let data = (0u8..40).collect();
        let chunks = reproject_raster_chunks(
            &source,
            &output,
            &[RasterChunk {
                x: 0,
                y: 0,
                width: 10,
                height: 4,
                band: 0,
                data_type: RasterDataType::UInt8,
                data,
            }],
        )
        .unwrap();
        assert_eq!(
            chunks
                .iter()
                .flat_map(|c| c.data.iter().copied())
                .collect::<Vec<_>>(),
            vec![11, 15, 18, 21, 25, 28]
        );
        assert_eq!(
            within_pixel_limit(source.clone(), &output, 40).unwrap(),
            source
        );
        let large = RasterQuery {
            width: 25_000,
            height: 16_000,
            ..source.clone()
        };
        let small = within_pixel_limit(large, &output, 1_000_000).unwrap();
        assert_eq!(small.envelope, source.envelope);
        assert!((3..=10).contains(&small.width) && (2..=10).contains(&small.height));
    }

    #[test]
    fn geographic_raster_clips_at_the_reference_mercator_latitude_limit() {
        let source = RasterQuery {
            coverage_name: "world".into(),
            crs: CrsId::Epsg(4326),
            envelope: Envelope::new(-180.0, -90.0, 180.0, 90.0),
            width: 1,
            height: 1,
            bands: vec![0],
            resampling: ResamplingMethod::Nearest,
        };
        let mut output = RasterQuery {
            crs: CrsId::Epsg(3857),
            envelope: Envelope::new(-1.0, -30_000_000.0, 1.0, 30_000_000.0),
            height: 3,
            ..source.clone()
        };
        let chunks = vec![RasterChunk {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
            band: 0,
            data_type: RasterDataType::UInt8,
            data: vec![42],
        }];
        let centers = vec![Coordinate::xy(0.0, 0.0); 3];
        let clipped = reproject_raster_coordinates(&source, &output, &chunks, &centers).unwrap();
        assert_eq!(clipped.len(), 1);
        assert_eq!((clipped[0].x, clipped[0].y, clipped[0].height), (0, 1, 1));
        assert_eq!(clipped[0].data, vec![42]);
        output.envelope = Envelope::new(-1.0, -29_000_000.0, 1.0, 29_000_000.0);
        assert_eq!(
            reproject_raster_coordinates(&source, &output, &chunks, &centers)
                .unwrap()
                .len(),
            3
        );
    }

    #[tokio::test]
    async fn executes_catalog_resolved_vector_get_map_from_store() {
        let mut catalog = catalog();
        catalog.styles.get_mut("default").unwrap().source =
            "<StyledLayerDescriptor><Rule><PointSymbolizer><Graphic><Mark><WellKnownName>circle</WellKnownName><Fill><CssParameter name=\"fill\">#ff0000</CssParameter></Fill></Mark><Size>3</Size></Graphic></PointSymbolizer></Rule></StyledLayerDescriptor>".into();
        let input = layer_input();
        let store = MockVectorStore {
            schema: FeatureType {
                name: "roads-resource".into(),
                ..input.schema
            },
            feature: input.features[0].clone(),
        };
        let request = context(b"SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS=roads&STYLES=&CRS=EPSG:4326&BBOX=0,0,10,10&WIDTH=32&HEIGHT=32&FORMAT=image/png&TRANSPARENT=TRUE");
        let plan = plan_get_map(&request, &catalog, map_limits()).unwrap();
        let query_context = QueryContext::new("store-map", 100);
        let response = execute_vector_get_map_from_store(
            &plan,
            &catalog,
            &store,
            &query_context,
            execution_limits(),
        )
        .await
        .unwrap();
        assert_eq!(response.content_type, "image/png");
        assert_eq!(&response.body[..8], b"\x89PNG\r\n\x1a\n");

        let mut nullable = layer_input();
        nullable.schema.attributes[0].nullable = true;
        nullable.features[0]
            .values
            .insert("geom".into(), Value::Null);
        let nullable_store = MockVectorStore {
            schema: FeatureType {
                name: "roads-resource".into(),
                ..nullable.schema
            },
            feature: nullable.features[0].clone(),
        };
        let blank = execute_vector_get_map_from_store(
            &plan,
            &catalog,
            &nullable_store,
            &query_context,
            execution_limits(),
        )
        .await
        .unwrap();
        assert_eq!(&blank.body[..8], b"\x89PNG\r\n\x1a\n");

        let mut required = layer_input();
        required.features[0]
            .values
            .insert("geom".into(), Value::Null);
        let required_store = MockVectorStore {
            schema: FeatureType {
                name: "roads-resource".into(),
                ..required.schema
            },
            feature: required.features[0].clone(),
        };
        assert_eq!(
            execute_vector_get_map_from_store(
                &plan,
                &catalog,
                &required_store,
                &query_context,
                execution_limits(),
            )
            .await,
            Err(WmsError::InvalidFeatureData)
        );
    }

    #[tokio::test]
    async fn routes_vector_layers_to_catalog_named_stores() {
        let mut catalog = catalog();
        catalog.styles.get_mut("default").unwrap().source =
            "<StyledLayerDescriptor><Rule><PointSymbolizer><Graphic><Mark><WellKnownName>circle</WellKnownName><Fill><CssParameter name=\"fill\">#ff0000</CssParameter></Fill></Mark><Size>3</Size></Graphic></PointSymbolizer></Rule></StyledLayerDescriptor>".into();
        catalog.resources.insert(
            "lakes-resource".into(),
            Resource {
                name: "lakes-resource".into(),
                store: "secondary".into(),
                native_crs: Some("EPSG:4326".into()),
                kind: tastegeo_catalog::ResourceKind::Feature,
                native_name: None,
            },
        );
        catalog.layers.insert(
            "lakes".into(),
            Layer {
                name: "lakes".into(),
                resource: "lakes-resource".into(),
                default_style: Some("default".into()),
                queryable: true,
            },
        );
        let input = layer_input();
        let stores: BTreeMap<String, std::sync::Arc<dyn VectorStore>> = BTreeMap::from([
            (
                "store".into(),
                std::sync::Arc::new(MockVectorStore {
                    schema: FeatureType {
                        name: "roads-resource".into(),
                        ..input.schema.clone()
                    },
                    feature: input.features[0].clone(),
                }) as std::sync::Arc<dyn VectorStore>,
            ),
            (
                "secondary".into(),
                std::sync::Arc::new(MockVectorStore {
                    schema: FeatureType {
                        name: "lakes-resource".into(),
                        ..input.schema
                    },
                    feature: input.features[0].clone(),
                }) as std::sync::Arc<dyn VectorStore>,
            ),
        ]);
        let request = context(b"SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS=roads,lakes&STYLES=,&CRS=EPSG:4326&BBOX=0,0,10,10&WIDTH=32&HEIGHT=32&FORMAT=image/png&TRANSPARENT=TRUE");
        let plan = plan_get_map(&request, &catalog, map_limits()).unwrap();
        let query_context = QueryContext::new("multi-store-map", 100);
        let response = execute_vector_get_map_from_stores(
            &plan,
            &catalog,
            &stores,
            &query_context,
            execution_limits(),
        )
        .await
        .unwrap();
        assert_eq!(&response.body[..8], b"\x89PNG\r\n\x1a\n");
        let missing = BTreeMap::from([("store".into(), stores["store"].clone())]);
        assert_eq!(
            execute_vector_get_map_from_stores(
                &plan,
                &catalog,
                &missing,
                &query_context,
                execution_limits(),
            )
            .await,
            Err(WmsError::InvalidLayerInput)
        );
    }

    #[tokio::test]
    async fn renders_mixed_generic_vector_style_for_world_map_without_query_bbox() {
        let mut catalog = catalog();
        catalog.styles.get_mut("default").unwrap().source =
            "<StyledLayerDescriptor><Rule><RasterSymbolizer/></Rule><Rule><PointSymbolizer><Graphic><Mark><WellKnownName>circle</WellKnownName><Fill><CssParameter name=\"fill\">#ff0000</CssParameter></Fill></Mark><Size>3</Size></Graphic></PointSymbolizer></Rule></StyledLayerDescriptor>".into();
        catalog
            .resources
            .get_mut("roads-resource")
            .unwrap()
            .native_crs = Some("EPSG:26713".into());
        let input = layer_input();
        let store = MockVectorStore {
            schema: FeatureType {
                name: "roads-resource".into(),
                crs: Some(CrsId::Epsg(26713)),
                ..input.schema
            },
            feature: input.features[0].clone(),
        };
        let request = context(b"SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS=roads&STYLES=&CRS=EPSG:3857&BBOX=-20037508.342789244,-20037508.342789244,20037508.342789244,20037508.342789244&WIDTH=32&HEIGHT=32&FORMAT=image/png&TRANSPARENT=TRUE");
        let plan = plan_get_map(&request, &catalog, map_limits()).unwrap();
        let response = execute_vector_get_map_from_store(
            &plan,
            &catalog,
            &store,
            &QueryContext::new("world-local-projection", 100),
            execution_limits(),
        )
        .await
        .unwrap();

        assert_eq!(&response.body[..8], b"\x89PNG\r\n\x1a\n");
    }

    #[tokio::test]
    #[allow(clippy::too_many_lines)]
    async fn routes_and_composites_vector_and_raster_store_layers() {
        #[derive(Clone)]
        struct RegistryRasterStore {
            schema: CoverageSchema,
            chunk: RasterChunk,
        }
        #[async_trait]
        impl RasterStore for RegistryRasterStore {
            fn capabilities(&self) -> Capabilities {
                Capabilities::new([Capability::RasterWindow, Capability::BandSelection])
            }

            async fn coverage_types(
                &self,
                _context: &QueryContext,
            ) -> Result<Vec<CoverageSchema>, StoreError> {
                Ok(vec![self.schema.clone()])
            }

            async fn coverage_schema(
                &self,
                _context: &QueryContext,
                name: &str,
            ) -> Result<CoverageSchema, StoreError> {
                (name == self.schema.name)
                    .then(|| self.schema.clone())
                    .ok_or(StoreError::TypeNotFound)
            }

            async fn query_raster(
                &self,
                _context: &QueryContext,
                _query: RasterQuery,
            ) -> Result<tastegeo_datastore_api::RasterStream, StoreError> {
                Ok(Box::pin(stream::iter([Ok(self.chunk.clone())])))
            }
        }

        let mut catalog = catalog();
        catalog.styles.get_mut("default").unwrap().source =
            "<StyledLayerDescriptor><Rule><PointSymbolizer><Graphic><Mark><WellKnownName>circle</WellKnownName><Fill><CssParameter name=\"fill\">#00ff00</CssParameter></Fill></Mark><Size>1</Size></Graphic></PointSymbolizer></Rule></StyledLayerDescriptor>".into();
        catalog.styles.insert(
            "raster".into(),
            CatalogStyle {
                name: "raster".into(),
                title: None,
                abstract_text: None,
                source: "<StyledLayerDescriptor><Rule><RasterSymbolizer><ColorMap><ColorMapEntry color=\"#0000ff\" quantity=\"0\"/><ColorMapEntry color=\"#ff0000\" quantity=\"255\"/></ColorMap></RasterSymbolizer></Rule></StyledLayerDescriptor>".into(),
            },
        );
        catalog.resources.insert(
            "coverage".into(),
            Resource {
                name: "coverage".into(),
                store: "store".into(),
                native_crs: Some("EPSG:4326".into()),
                kind: tastegeo_catalog::ResourceKind::Coverage,
                native_name: None,
            },
        );
        catalog.layers.insert(
            "coverage".into(),
            Layer {
                name: "coverage".into(),
                resource: "coverage".into(),
                default_style: Some("raster".into()),
                queryable: false,
            },
        );
        let request = context(b"SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS=coverage,roads&STYLES=raster,&CRS=EPSG:4326&BBOX=0,0,10,10&WIDTH=2&HEIGHT=1&FORMAT=image/png&TRANSPARENT=TRUE");
        let plan = plan_get_map(&request, &catalog, map_limits()).unwrap();
        let vector = layer_input();
        let vector_stores: BTreeMap<String, std::sync::Arc<dyn VectorStore>> = BTreeMap::from([(
            "store".into(),
            std::sync::Arc::new(MockVectorStore {
                schema: FeatureType {
                    name: "roads-resource".into(),
                    ..vector.schema
                },
                feature: vector.features[0].clone(),
            }) as std::sync::Arc<dyn VectorStore>,
        )]);
        let raster_stores: BTreeMap<String, std::sync::Arc<dyn RasterStore>> = BTreeMap::from([(
            "store".into(),
            std::sync::Arc::new(RegistryRasterStore {
                schema: CoverageSchema {
                    name: "coverage".into(),
                    crs: CrsId::Epsg(4326),
                    envelope: plan.bbox,
                    width: 2,
                    height: 1,
                    bands: vec![tastegeo_datastore_api::RasterBand {
                        name: "value".into(),
                        data_type: RasterDataType::UInt8,
                        no_data: None,
                    }],
                },
                chunk: RasterChunk {
                    x: 0,
                    y: 0,
                    width: 2,
                    height: 1,
                    band: 0,
                    data_type: RasterDataType::UInt8,
                    data: vec![0, 255],
                },
            }) as std::sync::Arc<dyn RasterStore>,
        )]);
        let query_context = QueryContext::new("mixed-registry", 100).with_max_pixels(2);
        let response = execute_get_map_from_store_registries(
            &plan,
            &catalog,
            &vector_stores,
            &raster_stores,
            &query_context,
            execution_limits(),
        )
        .await
        .unwrap();
        assert_eq!(&response.0.body[..8], b"\x89PNG\r\n\x1a\n");

        let missing_vector_store = BTreeMap::new();
        assert_eq!(
            execute_get_map_from_store_registries(
                &plan,
                &catalog,
                &missing_vector_store,
                &raster_stores,
                &query_context,
                execution_limits(),
            )
            .await,
            Err(WmsError::InvalidLayerInput)
        );
    }

    #[test]
    fn vector_layers_share_the_paint_canvas_without_intermediate_alpha_rounding() {
        use tastegeo_style::{Color, StyleParameter as P};
        let request = context(b"SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS=roads,roads&STYLES=,&CRS=EPSG:4326&BBOX=0,0,10,10&WIDTH=64&HEIGHT=64&FORMAT=image/png&TRANSPARENT=TRUE");
        let mut plan = plan_get_map(&request, &catalog(), map_limits()).unwrap();
        plan.antialias = true;
        plan.layers[1].name = "second".into();
        let mut first = layer_input();
        first.features[0].values.insert(
            "geom".into(),
            Value::Geometry(Geometry::Point(Some(Coordinate::xy(4.93, 5.07)))),
        );
        first.style.rules[0].symbolizers[0].parameters = vec![
            P::Size(13.0),
            P::WellKnownName("circle".into()),
            P::FillColor(Color {
                red: 37,
                green: 125,
                blue: 197,
            }),
            P::FillOpacity(0.37),
        ];
        let mut second = first.clone();
        second.layer_name = "second".into();
        second.features[0].values.insert(
            "geom".into(),
            Value::Geometry(Geometry::Point(Some(Coordinate::xy(5.2, 5.13)))),
        );
        second.style.rules[0].symbolizers[0].parameters = vec![
            P::Size(13.0),
            P::WellKnownName("circle".into()),
            P::FillColor(Color {
                red: 219,
                green: 53,
                blue: 101,
            }),
            P::FillOpacity(0.61),
        ];
        let direct =
            execute_get_map(&plan, &[first.clone(), second.clone()], execution_limits()).unwrap();
        let staged = execute_mixed_get_map(
            &plan,
            &[
                MixedLayerInput::Vector(&first),
                MixedLayerInput::Vector(&second),
            ],
            execution_limits(),
        )
        .unwrap();
        assert_eq!(staged.body, direct.body);
    }

    #[test]
    fn mixed_layers_share_label_collision_state() {
        let mixed_context = context(b"SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS=roads,roads&STYLES=,&CRS=EPSG:4326&BBOX=0,0,10,10&WIDTH=64&HEIGHT=64&FORMAT=image/png&TRANSPARENT=TRUE");
        let mixed_plan = plan_get_map(&mixed_context, &catalog(), map_limits()).unwrap();
        let mut labeled = layer_input();
        labeled.style.rules[0].symbolizers = vec![tastegeo_style::Symbolizer {
            kind: tastegeo_style::SymbolizerKind::Text,
            parameters: vec![
                tastegeo_style::StyleParameter::Label("A".into()),
                tastegeo_style::StyleParameter::FillColor(tastegeo_style::Color {
                    red: 255,
                    green: 0,
                    blue: 0,
                }),
                tastegeo_style::StyleParameter::FillOpacity(0.5),
            ],
        }];
        let mut blank = labeled.clone();
        blank.style.rules[0].symbolizers.clear();
        let once = execute_mixed_get_map(
            &mixed_plan,
            &[
                MixedLayerInput::Vector(&labeled),
                MixedLayerInput::Vector(&blank),
            ],
            execution_limits(),
        )
        .unwrap();
        let mixed = execute_mixed_get_map(
            &mixed_plan,
            &[
                MixedLayerInput::Vector(&labeled),
                MixedLayerInput::Vector(&labeled),
            ],
            execution_limits(),
        )
        .unwrap();
        assert_eq!(mixed.body, once.body);
    }

    #[tokio::test]
    #[allow(clippy::items_after_statements, clippy::too_many_lines)]
    async fn delegates_single_raster_feature_info_with_bounded_protocol_context() {
        let plan = FeatureInfoPlan {
            coverage_band_names: std::collections::BTreeMap::new(),
            map: GetMapPlan {
                options: MapOptions::default(),
                antialias: true,
                version: V130,
                layers: vec![MapLayer {
                    name: "coverage".to_owned(),
                    style: String::new(),
                    filter: None,
                    sort: Vec::new(),
                    sld: None,
                }],
                crs: CrsId::Epsg(4326),
                bbox: Envelope::new(127.0, 37.0, 128.0, 38.0),
                width: 10,
                height: 10,
                format: MapFormat::Png,
                transparent: true,
                background: [255, 255, 255],
                dpi: 90,
                language: None,
                env: std::collections::BTreeMap::new(),
            },
            query_layers: vec!["coverage".to_owned()],
            format: InfoFormat::Json,
            pixel_x: 5,
            pixel_y: 4,
            feature_count: 2,
            buffer: 1,
            automatic_buffer: false,
            property_names: vec!["name".to_owned()],
        };
        let response = execute_raster_feature_info_from_store(
            &plan,
            "remote:coverage",
            &FeatureInfoRasterStore,
            &QueryContext::new("raster-feature-info", 2).with_max_pixels(100),
            4_096,
        )
        .await
        .unwrap();
        assert_eq!(response.content_type, "application/json");
        assert_eq!(
            response.body,
            br#"{"type":"FeatureCollection","features":[]}"#
        );

        let mut batch_plan = plan;
        batch_plan.map.layers = vec![
            MapLayer {
                name: "first".to_owned(),
                style: String::new(),
                filter: None,
                sort: Vec::new(),
                sld: None,
            },
            MapLayer {
                name: "second".to_owned(),
                style: String::new(),
                filter: None,
                sort: Vec::new(),
                sld: None,
            },
        ];
        batch_plan.query_layers = vec!["first".to_owned(), "second".to_owned()];
        let response = execute_raster_feature_info_batch_from_store(
            &batch_plan,
            &["remote:first".to_owned(), "remote:second".to_owned()],
            &FeatureInfoRasterStore,
            &QueryContext::new("raster-feature-info-batch", 2).with_max_pixels(100),
            4_096,
        )
        .await
        .unwrap();
        assert_eq!(response.content_type, "application/json");

        #[derive(Clone)]
        struct WindowRasterStore {
            schema: CoverageSchema,
        }

        #[async_trait]
        impl RasterStore for WindowRasterStore {
            fn capabilities(&self) -> Capabilities {
                Capabilities::new([Capability::RasterWindow, Capability::BandSelection])
            }

            async fn coverage_types(
                &self,
                _context: &QueryContext,
            ) -> Result<Vec<CoverageSchema>, StoreError> {
                Ok(vec![self.schema.clone()])
            }

            async fn coverage_schema(
                &self,
                _context: &QueryContext,
                name: &str,
            ) -> Result<CoverageSchema, StoreError> {
                (name == self.schema.name)
                    .then(|| self.schema.clone())
                    .ok_or(StoreError::TypeNotFound)
            }

            async fn query_raster(
                &self,
                _context: &QueryContext,
                query: RasterQuery,
            ) -> Result<tastegeo_datastore_api::RasterStream, StoreError> {
                assert_eq!((query.width, query.height), (1, 1));
                Ok(Box::pin(stream::iter(vec![Ok(RasterChunk {
                    x: 0,
                    y: 0,
                    width: 1,
                    height: 1,
                    band: 0,
                    data_type: RasterDataType::Float32,
                    data: 42.5_f32.to_le_bytes().to_vec(),
                })])))
            }
        }

        let local_store = WindowRasterStore {
            schema: CoverageSchema {
                name: "local:coverage".into(),
                crs: CrsId::Epsg(4326),
                envelope: batch_plan.map.bbox,
                width: 100,
                height: 100,
                bands: vec![tastegeo_datastore_api::RasterBand {
                    name: "temperature".into(),
                    data_type: RasterDataType::Float32,
                    no_data: None,
                }],
            },
        };
        let mut local_plan = batch_plan;
        local_plan.map.layers.truncate(1);
        local_plan.query_layers = vec!["coverage".into()];
        local_plan.property_names.clear();
        let response = execute_raster_feature_info_from_store(
            &local_plan,
            "local:coverage",
            &local_store,
            &QueryContext::new("local-raster-feature-info", 2).with_max_pixels(100),
            4_096,
        )
        .await
        .unwrap();
        let body: serde_json::Value = serde_json::from_slice(&response.body).unwrap();
        assert_eq!(response.content_type, "application/json");
        assert_eq!(body["features"][0]["properties"]["temperature"], 42.5);
    }

    #[test]
    fn feature_info_uses_solid_query_styles_and_respects_point_symbol_extent() {
        let limits = FeatureInfoLimits {
            map: map_limits(),
            max_feature_count: 10,
            max_features_per_layer: 100,
            max_buffer: 64,
            max_output_bytes: 64 * 1024,
            max_coordinates: 10_000,
            max_render_pixel_operations: 100_000,
            render: execution_limits().render,
            raster: execution_limits().raster,
        };
        let request = |buffer: &str| {
            context(format!(
            "SERVICE=WMS&REQUEST=GetFeatureInfo&VERSION=1.1.1&LAYERS=roads&STYLES=&QUERY_LAYERS=roads&SRS=EPSG:4326&BBOX=0,0,10,10&WIDTH=100&HEIGHT=100&FORMAT=image/png&INFO_FORMAT=application/json&X=50&Y=50&FEATURE_COUNT=10{buffer}"
        ).as_bytes())
        };
        let mut input = layer_input();
        input.features[0].values.insert(
            "geom".into(),
            Value::Geometry(Geometry::Point(Some(Coordinate::xy(5.2, 5.2)))),
        );
        // The feature intersects the default three-pixel rectangle, although a
        // tiny point's painted pixels do not intersect the click itself.
        input.style.rules[0].symbolizers[0].parameters = vec![
            tastegeo_style::StyleParameter::Size(3.0),
            tastegeo_style::StyleParameter::HasFill,
            tastegeo_style::StyleParameter::FillColor(tastegeo_style::Color {
                red: 0,
                green: 0,
                blue: 0,
            }),
        ];
        for parameter in ["", "&BUFFER=0", "&BUFFER=5"] {
            let plan = plan_feature_info(&request(parameter), &catalog(), limits).unwrap();
            let response =
                execute_feature_info(&plan, std::slice::from_ref(&input), limits).unwrap();
            let body: serde_json::Value = serde_json::from_slice(&response.body).unwrap();
            assert_eq!(body["numberReturned"], 1, "{parameter}");
        }
        // An explicit buffer limits the hit window, while the symbol still has its size.
        input.style.rules[0].symbolizers[0].parameters = vec![
            tastegeo_style::StyleParameter::Size(30.0),
            tastegeo_style::StyleParameter::HasFill,
            tastegeo_style::StyleParameter::FillColor(tastegeo_style::Color {
                red: 0,
                green: 0,
                blue: 0,
            }),
        ];
        let plan = plan_feature_info(&request("&BUFFER=1"), &catalog(), limits).unwrap();
        let response = execute_feature_info(&plan, std::slice::from_ref(&input), limits).unwrap();
        let body: serde_json::Value = serde_json::from_slice(&response.body).unwrap();
        assert_eq!(body["numberReturned"], 1);
        // A label-only point can be hit through the query default square even
        // when its center lies outside the original text's prefilter extent.
        input.features[0].values.insert(
            "geom".into(),
            Value::Geometry(Geometry::Point(Some(Coordinate::xy(6.05, 5.0)))),
        );
        input.style.rules[0].symbolizers[0].kind = tastegeo_style::SymbolizerKind::Text;
        input.style.rules[0].symbolizers[0].parameters = vec![
            tastegeo_style::StyleParameter::Label("X".into()),
            tastegeo_style::StyleParameter::Size(10.0),
        ];
        let plan = plan_feature_info(&request(""), &catalog(), limits).unwrap();
        let response = execute_feature_info(&plan, &[input], limits).unwrap();
        let body: serde_json::Value = serde_json::from_slice(&response.body).unwrap();
        assert_eq!(body["numberReturned"], 1);
    }

    #[test]
    fn feature_info_paints_the_visible_world_copy_but_returns_original_geometry() {
        let limits = FeatureInfoLimits {
            map: map_limits(),
            max_feature_count: 10,
            max_features_per_layer: 100,
            max_buffer: 64,
            max_output_bytes: 64 * 1024,
            max_coordinates: 100_000,
            max_render_pixel_operations: 10_000_000,
            render: execution_limits().render,
            raster: execution_limits().raster,
        };
        let request = context(b"SERVICE=WMS&REQUEST=GetFeatureInfo&VERSION=1.3.0&LAYERS=roads&STYLES=&QUERY_LAYERS=roads&CRS=EPSG:3857&BBOX=20007508,-30000,20067508,30000&WIDTH=101&HEIGHT=101&FORMAT=image/png&INFO_FORMAT=application/json&I=50&J=50&FEATURE_COUNT=10");
        let plan = plan_feature_info(&request, &catalog(), limits).unwrap();
        let mut input = layer_input();
        input.source_crs = CrsId::Epsg(3857);
        input.schema.crs = Some(input.source_crs);
        input.style = tastegeo_style::parse_sld(br#"<StyledLayerDescriptor><Rule><LineSymbolizer><Stroke><CssParameter name="stroke">#000000</CssParameter></Stroke></LineSymbolizer></Rule></StyledLayerDescriptor>"#, tastegeo_style::ParseLimits::default()).unwrap();
        input.features.truncate(1);
        input.features[0].values.insert(
            "geom".into(),
            Value::Geometry(tastegeo_geometry::Geometry::LineString(vec![
                Coordinate::xy(-20_037_000.0, -10_000.0),
                Coordinate::xy(-20_037_000.0, 10_000.0),
            ])),
        );
        let response = execute_feature_info(&plan, &[input], limits).unwrap();
        let body: serde_json::Value = serde_json::from_slice(&response.body).unwrap();
        assert_eq!(body["numberReturned"], 1);
        assert_eq!(
            body["features"][0]["geometry"]["coordinates"][0][0],
            -20_037_000.0
        );
    }

    #[test]
    fn portrait_query_polygons_match_the_reference_stroke_pure_hits() {
        let limits = FeatureInfoLimits {
            map: map_limits(),
            max_feature_count: 10,
            max_features_per_layer: 100,
            max_buffer: 64,
            max_output_bytes: 64 * 1024,
            max_coordinates: 100_000,
            max_render_pixel_operations: 10_000_000,
            render: execution_limits().render,
            raster: execution_limits().raster,
        };
        let request = context(b"SERVICE=WMS&REQUEST=GetFeatureInfo&VERSION=1.3.0&LAYERS=roads&STYLES=&QUERY_LAYERS=roads&CRS=EPSG:3857&BBOX=-20037508.342789244,-19971868.880408563,20037508.342789244,19971868.88040853&WIDTH=151&HEIGHT=251&FORMAT=image/png&INFO_FORMAT=application/json&I=75&J=125&FEATURE_COUNT=10");
        let plan = plan_feature_info(&request, &catalog(), limits).unwrap();
        let mut input = layer_input();
        input.source_crs = CrsId::Epsg(3857);
        input.schema.crs = Some(input.source_crs);
        input.style = tastegeo_style::parse_sld(
            include_bytes!("../../../resources/guides/map-interaction-20261023/query-style.sld"),
            tastegeo_style::ParseLimits::default(),
        )
        .unwrap();
        let fixture: Vec<serde_json::Value> = serde_json::from_str(include_str!("../../../resources/guides/map-interaction-20261023/query-world-portrait-geometries.json")).unwrap();
        let mut hits = Vec::new();
        let mut work = 0;
        for row in fixture {
            let geometry = tastegeo_geometry::from_geojson(
                &serde_json::to_vec(&row["geometry"]).unwrap(),
                tastegeo_geometry::GeometryLimits::default(),
            )
            .unwrap();
            let mut feature = input.features[0].clone();
            feature.id = row["id"].as_str().unwrap().into();
            feature
                .values
                .insert("geom".into(), Value::Geometry(geometry.clone()));
            if rendered_feature_hits(
                &input,
                &feature,
                &geometry,
                tastegeo_render::Viewport {
                    width: 151,
                    height: 251,
                    scale_denominator: scale_denominator(&plan.map).unwrap(),
                },
                &plan,
                limits,
                &mut work,
                151 * 251,
            )
            .unwrap()
            {
                hits.push(feature.id);
            }
        }
        assert_eq!(hits, vec!["countries.190"]);
    }

    #[test]
    fn plans_and_executes_bounded_feature_info_json_and_text() {
        let limits = FeatureInfoLimits {
            map: map_limits(),
            max_feature_count: 10,
            max_features_per_layer: 100,
            max_buffer: 16,
            max_output_bytes: 64 * 1024,
            max_coordinates: 10_000,
            max_render_pixel_operations: 100_000,
            render: execution_limits().render,
            raster: execution_limits().raster,
        };
        let json_context = context(b"SERVICE=WMS&REQUEST=GetFeatureInfo&VERSION=1.3.0&LAYERS=roads&STYLES=&QUERY_LAYERS=roads&CRS=EPSG:4326&BBOX=0,0,10,10&WIDTH=10&HEIGHT=10&FORMAT=image/png&INFO_FORMAT=application/json&I=5&J=4&BUFFER=1&FEATURE_COUNT=2");
        let plan = plan_feature_info(&json_context, &catalog(), limits).unwrap();
        assert_eq!(
            (plan.pixel_x, plan.pixel_y, plan.feature_count, plan.buffer),
            (5, 4, 2, 1)
        );
        let response = execute_feature_info(&plan, &[layer_input()], limits).unwrap();
        assert_eq!(response.content_type, "application/json");
        let value: serde_json::Value = serde_json::from_slice(&response.body).unwrap();
        assert_eq!(value["type"], "FeatureCollection");
        assert_eq!(value["features"][0]["id"], "roads.1");
        assert_eq!(value["features"][0]["properties"]["name"], "Main & First");
        assert_eq!(value["features"][0]["geometry_name"], "geom");
        assert!(value["features"][0]["properties"].get("layer").is_none());
        assert_eq!(
            value["crs"]["properties"]["name"],
            "urn:ogc:def:crs:EPSG::4326"
        );
        for suffix in ["", "&BUFFER=0"] {
            let request = format!(
                "SERVICE=WMS&REQUEST=GetFeatureInfo&VERSION=1.3.0&LAYERS=roads&STYLES=&QUERY_LAYERS=roads&CRS=EPSG:4326&BBOX=0,0,10,10&WIDTH=10&HEIGHT=10&FORMAT=image/png&INFO_FORMAT=application/json&I=5&J=4{suffix}"
            );
            assert_eq!(
                plan_feature_info(&context(request.as_bytes()), &catalog(), limits)
                    .unwrap()
                    .buffer,
                3
            );
        }

        let mut scale_filtered = layer_input();
        scale_filtered.style.rules[0].min_scale = Some(1.0e20);
        let filtered = execute_feature_info(&plan, &[scale_filtered], limits).unwrap();
        let filtered: serde_json::Value = serde_json::from_slice(&filtered.body).unwrap();
        assert_eq!(filtered["features"].as_array().unwrap().len(), 0);

        let mut exhausted = limits;
        exhausted.max_render_pixel_operations = 3;
        assert_eq!(
            execute_feature_info(&plan, &[layer_input()], exhausted),
            Err(WmsError::ImageLimit)
        );

        let text_context = context(b"SERVICE=WMS&REQUEST=GetFeatureInfo&VERSION=1.1.1&LAYERS=roads&STYLES=&QUERY_LAYERS=roads&SRS=EPSG:4326&BBOX=0,0,10,10&WIDTH=10&HEIGHT=10&FORMAT=image/png&INFO_FORMAT=text/plain&X=5&Y=4&BUFFER=1");
        let text_plan = plan_feature_info(&text_context, &catalog(), limits).unwrap();
        let text = execute_feature_info(&text_plan, &[layer_input()], limits).unwrap();
        assert_eq!(text.content_type, "text/plain");
        assert_eq!(String::from_utf8(text.body).unwrap(), "roads.roads.1\n");
    }

    #[test]
    fn rejects_feature_info_version_pixel_layer_format_and_limits() {
        let limits = FeatureInfoLimits {
            map: map_limits(),
            max_feature_count: 2,
            max_features_per_layer: 100,
            max_buffer: 2,
            max_output_bytes: 1024,
            max_coordinates: 100,
            max_render_pixel_operations: 100_000,
            render: execution_limits().render,
            raster: execution_limits().raster,
        };
        let request = |extra: &str| {
            context(format!("SERVICE=WMS&REQUEST=GetFeatureInfo&VERSION=1.3.0&LAYERS=roads&STYLES=&QUERY_LAYERS=roads&CRS=EPSG:4326&BBOX=0,0,10,10&WIDTH=10&HEIGHT=10&FORMAT=image/png&INFO_FORMAT=application/json&I=5&J=4&{extra}").as_bytes())
        };
        assert_eq!(
            plan_feature_info(&request("FEATURE_COUNT=3"), &catalog(), limits)
                .map(|plan| plan.feature_count),
            Ok(2)
        );
        assert_eq!(
            plan_feature_info(&request("BUFFER=3"), &catalog(), limits),
            Err(WmsError::InvalidParameter("BUFFER"))
        );
        let outside = context(b"SERVICE=WMS&REQUEST=GetFeatureInfo&VERSION=1.3.0&LAYERS=roads&STYLES=&QUERY_LAYERS=roads&CRS=EPSG:4326&BBOX=0,0,10,10&WIDTH=10&HEIGHT=10&FORMAT=image/png&INFO_FORMAT=application/json&I=10&J=4");
        assert_eq!(
            plan_feature_info(&outside, &catalog(), limits),
            Err(WmsError::InvalidParameter("I/J or X/Y"))
        );
        let unsupported = context(b"SERVICE=WMS&REQUEST=GetFeatureInfo&VERSION=1.3.0&LAYERS=roads&STYLES=&QUERY_LAYERS=roads&CRS=EPSG:4326&BBOX=0,0,10,10&WIDTH=10&HEIGHT=10&FORMAT=image/png&INFO_FORMAT=text/csv&I=5&J=4");
        assert_eq!(
            plan_feature_info(&unsupported, &catalog(), limits),
            Err(WmsError::UnsupportedInfoFormat)
        );
        let mut non_queryable = catalog();
        non_queryable.layers.get_mut("roads").unwrap().queryable = false;
        assert_eq!(
            plan_feature_info(&request(""), &non_queryable, limits),
            Err(WmsError::InvalidParameter("QUERY_LAYERS"))
        );

        let duplicate_pixel = context(b"SERVICE=WMS&REQUEST=GetFeatureInfo&VERSION=1.3.0&LAYERS=roads&STYLES=&QUERY_LAYERS=roads&CRS=EPSG:4326&BBOX=0,0,10,10&WIDTH=10&HEIGHT=10&FORMAT=image/png&INFO_FORMAT=application/json&I=5&I=6&J=4");
        assert_eq!(
            plan_feature_info(&duplicate_pixel, &catalog(), limits),
            Err(WmsError::InvalidParameter("I"))
        );

        let duplicate_dpi = context(b"SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS=roads&STYLES=&CRS=EPSG:4326&BBOX=0,0,10,10&WIDTH=10&HEIGHT=10&FORMAT=image/png&DPI=90&DPI=180");
        assert_eq!(
            plan_get_map(&duplicate_dpi, &catalog(), map_limits()),
            Err(WmsError::InvalidParameter("DPI"))
        );
    }

    #[test]
    fn transforms_render_query_envelopes_to_the_store_native_crs() {
        let native = transform_query_envelope(
            Envelope::new(
                -20_037_508.342_789_244,
                -20_037_508.342_789_244,
                20_037_508.342_789_244,
                20_037_508.342_789_244,
            ),
            CrsId::Epsg(3857),
            CrsId::Epsg(4326),
        )
        .unwrap();
        assert!((native.min_x + 180.0).abs() < 1.0e-9);
        assert!((native.max_x - 180.0).abs() < 1.0e-9);
        assert!((native.min_y + 85.051_128_779_806_6).abs() < 1.0e-9);
        assert!((native.max_y - 85.051_128_779_806_6).abs() < 1.0e-9);
        assert_eq!(
            transform_query_envelope(
                Envelope::new(0.0, 0.0, 1.0, 1.0),
                CrsId::Epsg(3857),
                CrsId::Epsg(32652),
            ),
            Err(WmsError::InvalidLayerInput)
        );
    }

    #[test]
    fn encodes_feature_info_html_gml_and_property_projection() {
        let limits = FeatureInfoLimits {
            map: map_limits(),
            max_feature_count: 2,
            max_features_per_layer: 100,
            max_buffer: 2,
            max_output_bytes: 4096,
            max_coordinates: 100,
            max_render_pixel_operations: 100_000,
            render: execution_limits().render,
            raster: execution_limits().raster,
        };
        let request = |format: &str, property: &str| {
            context(format!("SERVICE=WMS&REQUEST=GetFeatureInfo&VERSION=1.3.0&LAYERS=roads&STYLES=&QUERY_LAYERS=roads&CRS=EPSG:4326&BBOX=0,0,10,10&WIDTH=10&HEIGHT=10&FORMAT=image/png&INFO_FORMAT={format}&I=5&J=4&BUFFER=1&PROPERTYNAME={property}").as_bytes())
        };
        let html_plan =
            plan_feature_info(&request("text/html", "name"), &catalog(), limits).unwrap();
        let html = execute_feature_info(&html_plan, &[layer_input()], limits).unwrap();
        assert_eq!(html.content_type, "text/html");
        let html = String::from_utf8(html.body).unwrap();
        assert!(html.contains("Main &amp; First"));

        let gml_plan = plan_feature_info(
            &request("application/vnd.ogc.gml", "name"),
            &catalog(),
            limits,
        )
        .unwrap();
        let gml = execute_feature_info(&gml_plan, &[layer_input()], limits).unwrap();
        assert_eq!(gml.content_type, "application/vnd.ogc.gml");
        let gml = String::from_utf8(gml.body).unwrap();
        assert!(gml.contains("Main &amp; First"));

        for (format, expected) in [
            (
                "application/vnd.ogc.gml/3.1.1",
                "application/vnd.ogc.gml/3.1.1",
            ),
            ("text/xml", "text/xml"),
        ] {
            let plan = plan_feature_info(&request(format, "name"), &catalog(), limits).unwrap();
            let response = execute_feature_info(&plan, &[layer_input()], limits).unwrap();
            assert_eq!(response.content_type, expected);
            assert!(
                String::from_utf8(response.body)
                    .unwrap()
                    .contains("Main &amp; First")
            );
        }

        let unknown =
            plan_feature_info(&request("text/html", "missing"), &catalog(), limits).unwrap();
        assert_eq!(
            execute_feature_info(&unknown, &[layer_input()], limits),
            Err(WmsError::InvalidParameter("PROPERTYNAME"))
        );
    }

    #[test]
    fn maps_store_scan_limit_to_bounded_ogc_exception() {
        assert_eq!(
            store_error(&StoreError::ScanLimitExceeded),
            WmsError::ResourceLimit
        );
        let exception = WmsError::ResourceLimit.to_ogc_exception();
        assert_eq!(exception.code, "MaxMemoryExceeded");
        assert_eq!(exception.locator, None);
        assert_eq!(
            store_error(&StoreError::InvalidQuery),
            WmsError::InvalidLayerInput
        );
        for error in [
            StoreError::InvalidSchema,
            StoreError::Cancelled,
            StoreError::Backend,
        ] {
            assert_eq!(store_error(&error), WmsError::StoreFailure);
        }
        let failure = WmsError::StoreFailure.to_ogc_exception();
        assert_eq!(failure.code, "NoApplicableCode");
        assert_eq!(failure.message, "WMS data service failed");
    }
}
