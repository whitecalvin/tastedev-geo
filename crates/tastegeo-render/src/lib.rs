#![doc = "Bounded map rendering, label placement, compositing, and image encoding."]
#![forbid(unsafe_code)]

use font8x8::{BASIC_FONTS, UnicodeFonts};
use std::io::{self, Write};
use tastegeo_datastore_api::{
    CoverageSchema, Feature, FeatureType, RasterChunk, RasterDataType, RasterQuery,
};
use tastegeo_filter::evaluate;
use tastegeo_geometry::{Coordinate, Envelope, Geometry, GeometryLimits};
use tastegeo_style::{Color, GraphicPattern, StrokeLineCap, Style, StyleParameter, SymbolizerKind};
use thiserror::Error;

pub const COMPONENT: &str = "render";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub width: u32,
    pub height: u32,
    pub scale_denominator: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RenderLimits {
    pub max_pixels: u64,
    pub max_commands: usize,
}

impl Default for RenderLimits {
    fn default() -> Self {
        Self {
            max_pixels: 16_777_216,
            max_commands: 1_000_000,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RenderFeature {
    pub feature: Feature,
    pub geometry: Geometry,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DrawCommand {
    pub feature_id: String,
    pub geometry: Geometry,
    pub symbolizer: SymbolizerKind,
    pub parameters: Vec<StyleParameter>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RenderPlan {
    pub viewport: Viewport,
    pub commands: Vec<DrawCommand>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum RenderError {
    #[error("render viewport is invalid")]
    InvalidViewport,
    #[error("render viewport exceeds the pixel limit")]
    PixelLimit,
    #[error("render plan exceeds the command limit")]
    CommandLimit,
    #[error("style filter cannot be evaluated for the feature schema")]
    Filter,
    #[error("render world bounds are invalid")]
    InvalidBounds,
    #[error("symbolizer is not supported by the raster backend")]
    UnsupportedSymbolizer,
    #[error("encoded image exceeds its output byte limit")]
    OutputLimit,
    #[error("image encoding failed")]
    Encoding,
    #[error("raster operation limit exceeded")]
    WorkLimit,
    #[error("point symbol size or mark is unsupported")]
    InvalidMark,
    #[error("text label or deterministic metrics are invalid")]
    InvalidLabel,
    #[error("JPEG quality or dimensions are invalid")]
    InvalidJpeg,
    #[error("geometry reprojection failed or exceeded its coordinate limit")]
    Reprojection,
    #[error("geometry simplification failed or exceeded its work limit")]
    Simplification,
    #[error("raster coverage data is invalid or incomplete")]
    InvalidRaster,
}

/// Builds a deterministic, bounded render plan without coupling XML parsing to drawing.
///
/// # Errors
///
/// Returns [`RenderError`] when the viewport or generated command count exceeds its limits.
pub fn build_plan(
    style: &Style,
    schema: &FeatureType,
    features: impl IntoIterator<Item = RenderFeature>,
    viewport: Viewport,
    limits: RenderLimits,
) -> Result<RenderPlan, RenderError> {
    if viewport.width == 0
        || viewport.height == 0
        || !viewport.scale_denominator.is_finite()
        || viewport.scale_denominator < 0.0
    {
        return Err(RenderError::InvalidViewport);
    }
    let pixels = u64::from(viewport.width)
        .checked_mul(u64::from(viewport.height))
        .ok_or(RenderError::PixelLimit)?;
    if pixels > limits.max_pixels {
        return Err(RenderError::PixelLimit);
    }
    let active: Vec<_> = style
        .rules
        .iter()
        .filter(|rule| {
            rule.min_scale
                .is_none_or(|minimum| viewport.scale_denominator >= minimum)
                && rule
                    .max_scale
                    .is_none_or(|maximum| viewport.scale_denominator < maximum)
        })
        .collect();
    let mut commands = Vec::new();
    for feature in features {
        let mut previous_rule_matched = false;
        for rule in &active {
            if rule.else_filter && previous_rule_matched {
                continue;
            }
            if rule
                .geometry_dimension
                .is_some_and(|expected| geometry_dimension(&feature.geometry) != Some(expected))
            {
                continue;
            }
            if let Some(expression) = &rule.filter
                && !evaluate(expression, &feature.feature, schema)
                    .map_err(|_| RenderError::Filter)?
            {
                continue;
            }
            previous_rule_matched = true;
            for symbolizer in &rule.symbolizers {
                if commands.len() == limits.max_commands {
                    return Err(RenderError::CommandLimit);
                }
                let parameters: Vec<_> = symbolizer
                    .parameters
                    .iter()
                    .map(|parameter| {
                        if let StyleParameter::LabelProperty(name) = parameter {
                            StyleParameter::Label(match feature.feature.values.get(name) {
                                Some(
                                    tastegeo_datastore_api::Value::String(value)
                                    | tastegeo_datastore_api::Value::Date(value)
                                    | tastegeo_datastore_api::Value::DateTime(value),
                                ) => value.clone(),
                                Some(tastegeo_datastore_api::Value::Int32(value)) => {
                                    value.to_string()
                                }
                                Some(tastegeo_datastore_api::Value::Int64(value)) => {
                                    value.to_string()
                                }
                                Some(tastegeo_datastore_api::Value::Float64(value)) => {
                                    value.to_string()
                                }
                                Some(tastegeo_datastore_api::Value::Boolean(value)) => {
                                    value.to_string()
                                }
                                _ => String::new(),
                            })
                        } else {
                            parameter.clone()
                        }
                    })
                    .collect();
                if symbolizer.kind == SymbolizerKind::Text
                    && parameters
                        .iter()
                        .any(|p| matches!(p, StyleParameter::Label(text) if text.is_empty()))
                {
                    continue;
                }
                commands.push(DrawCommand {
                    feature_id: feature.feature.id.clone(),
                    geometry: feature.geometry.clone(),
                    symbolizer: symbolizer.kind,
                    parameters,
                });
            }
        }
    }
    Ok(RenderPlan { viewport, commands })
}

fn geometry_dimension(geometry: &Geometry) -> Option<u8> {
    match geometry {
        Geometry::Point(_) | Geometry::MultiPoint(_) => Some(0),
        Geometry::LineString(_) | Geometry::MultiLineString(_) => Some(1),
        Geometry::Polygon(_) | Geometry::MultiPolygon(_) => Some(2),
        Geometry::GeometryCollection(items) => items.iter().filter_map(geometry_dimension).max(),
    }
}

/// Reprojects a geometry through the bounded core CRS registry before clipping and rasterization.
///
/// # Errors
///
/// Returns [`RenderError::Reprojection`] for unsupported/domain-invalid transforms, excessive
/// coordinate counts, or a transformed geometry that is not structurally safe. Source topology
/// validity is deliberately preserved as data rather than promoted to a whole-map failure.
pub fn reproject_geometry(
    geometry: &Geometry,
    source: tastegeo_crs::CrsId,
    target: tastegeo_crs::CrsId,
    max_coordinates: usize,
) -> Result<Geometry, RenderError> {
    if geometry.coordinate_count() > max_coordinates {
        return Err(RenderError::Reprojection);
    }
    let output = reproject_inner(geometry, source, target, max_coordinates)?;
    output
        .validate_structure(GeometryLimits {
            max_coordinates,
            ..GeometryLimits::default()
        })
        .map_err(|_| RenderError::Reprojection)?;
    Ok(output)
}

/// Reprojects geometry for map visualization, clamping geographic latitude to
/// the finite Web Mercator domain while retaining strict longitude checks.
///
/// This map-only policy lets polar source features be clipped by the viewport
/// after projection. General CRS conversion remains strict through
/// [`reproject_geometry`].
///
/// # Errors
///
/// Returns [`RenderError::Reprojection`] for unsupported transforms, invalid
/// longitudes or non-finite coordinates, excessive coordinate counts, or an
/// unsafe transformed geometry.
pub fn reproject_geometry_for_map(
    geometry: &Geometry,
    source: tastegeo_crs::CrsId,
    target: tastegeo_crs::CrsId,
    max_coordinates: usize,
) -> Result<Geometry, RenderError> {
    if matches!(
        source,
        tastegeo_crs::CrsId::Epsg(4326) | tastegeo_crs::CrsId::Crs84
    ) && target == tastegeo_crs::CrsId::Epsg(3857)
    {
        const WEB_MERCATOR_LATITUDE_LIMIT: f64 = 85.051_128_779_806_6;
        let clamped = map_geometry_coordinates(geometry, &mut |coordinate| Coordinate {
            y: coordinate
                .y
                .clamp(-WEB_MERCATOR_LATITUDE_LIMIT, WEB_MERCATOR_LATITUDE_LIMIT),
            ..coordinate
        });
        return reproject_geometry(&clamped, source, target, max_coordinates);
    }
    reproject_geometry(geometry, source, target, max_coordinates)
}

fn map_geometry_coordinates(
    geometry: &Geometry,
    map: &mut impl FnMut(Coordinate) -> Coordinate,
) -> Geometry {
    let point = |value: &Option<Coordinate>, map: &mut _| value.map(map);
    let coordinates =
        |values: &[Coordinate], map: &mut _| values.iter().copied().map(map).collect::<Vec<_>>();
    match geometry {
        Geometry::Point(value) => Geometry::Point(point(value, map)),
        Geometry::LineString(values) => Geometry::LineString(coordinates(values, map)),
        Geometry::Polygon(rings) => {
            Geometry::Polygon(rings.iter().map(|ring| coordinates(ring, map)).collect())
        }
        Geometry::MultiPoint(values) => {
            Geometry::MultiPoint(values.iter().map(|value| point(value, map)).collect())
        }
        Geometry::MultiLineString(lines) => {
            Geometry::MultiLineString(lines.iter().map(|line| coordinates(line, map)).collect())
        }
        Geometry::MultiPolygon(polygons) => Geometry::MultiPolygon(
            polygons
                .iter()
                .map(|polygon| polygon.iter().map(|ring| coordinates(ring, map)).collect())
                .collect(),
        ),
        Geometry::GeometryCollection(items) => Geometry::GeometryCollection(
            items
                .iter()
                .map(|item| map_geometry_coordinates(item, map))
                .collect(),
        ),
    }
}

fn reproject_inner(
    geometry: &Geometry,
    source: tastegeo_crs::CrsId,
    target: tastegeo_crs::CrsId,
    maximum: usize,
) -> Result<Geometry, RenderError> {
    let transform = |coordinates: &[Coordinate]| {
        tastegeo_crs::transform_coordinates(
            coordinates,
            source,
            target,
            tastegeo_crs::TransformLimits {
                max_coordinates: maximum,
            },
        )
        .map_err(|_| RenderError::Reprojection)
    };
    Ok(match geometry {
        Geometry::Point(point) => Geometry::Point(
            point
                .map(|value| transform(&[value]).map(|values| values[0]))
                .transpose()?,
        ),
        Geometry::LineString(line) => Geometry::LineString(transform(line)?),
        Geometry::Polygon(rings) => Geometry::Polygon(
            rings
                .iter()
                .map(|ring| transform(ring))
                .collect::<Result<_, _>>()?,
        ),
        Geometry::MultiPoint(points) => Geometry::MultiPoint(
            points
                .iter()
                .map(|point| {
                    point
                        .map(|value| transform(&[value]).map(|values| values[0]))
                        .transpose()
                })
                .collect::<Result<_, _>>()?,
        ),
        Geometry::MultiLineString(lines) => Geometry::MultiLineString(
            lines
                .iter()
                .map(|line| transform(line))
                .collect::<Result<_, _>>()?,
        ),
        Geometry::MultiPolygon(polygons) => Geometry::MultiPolygon(
            polygons
                .iter()
                .map(|polygon| {
                    polygon
                        .iter()
                        .map(|ring| transform(ring))
                        .collect::<Result<_, _>>()
                })
                .collect::<Result<_, _>>()?,
        ),
        Geometry::GeometryCollection(items) => Geometry::GeometryCollection(
            items
                .iter()
                .map(|item| reproject_inner(item, source, target, maximum))
                .collect::<Result<_, _>>()?,
        ),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SimplifyLimits {
    pub max_coordinates: usize,
    pub max_operations: u64,
}

/// Simplifies XY vertices with deterministic Ramer-Douglas-Peucker selection. Valid input topology
/// is preserved; a structurally safe source geometry with invalid topology remains renderable and
/// is replaced only by a structurally safe result. If simplification invalidates a safe result,
/// the bounded original geometry is retained.
///
/// # Errors
///
/// Returns [`RenderError::Simplification`] for invalid tolerance, coordinate/work limits, or an
/// unsafe input/output structure.
pub fn simplify_geometry(
    geometry: &Geometry,
    tolerance: f64,
    limits: SimplifyLimits,
) -> Result<Geometry, RenderError> {
    if !tolerance.is_finite()
        || tolerance < 0.0
        || geometry.coordinate_count() > limits.max_coordinates
    {
        return Err(RenderError::Simplification);
    }
    let geometry_limits = GeometryLimits {
        max_coordinates: limits.max_coordinates,
        ..GeometryLimits::default()
    };
    geometry
        .validate_structure(geometry_limits)
        .map_err(|_| RenderError::Simplification)?;
    if tolerance == 0.0 {
        return Ok(geometry.clone());
    }
    let input_topology_valid = geometry.validate(geometry_limits).is_ok();
    let mut operations = 0_u64;
    let output = simplify_inner(
        geometry,
        tolerance * tolerance,
        limits.max_operations,
        &mut operations,
    )?;
    let output_safe = if input_topology_valid {
        output.validate(geometry_limits).is_ok()
    } else {
        output.validate_structure(geometry_limits).is_ok()
    };
    if output_safe {
        return Ok(output);
    }
    Ok(geometry.clone())
}

fn simplify_inner(
    geometry: &Geometry,
    tolerance_squared: f64,
    maximum_operations: u64,
    operations: &mut u64,
) -> Result<Geometry, RenderError> {
    Ok(match geometry {
        Geometry::Point(point) => Geometry::Point(*point),
        Geometry::LineString(line) => Geometry::LineString(simplify_line(
            line,
            tolerance_squared,
            maximum_operations,
            operations,
        )?),
        Geometry::Polygon(rings) => Geometry::Polygon(
            rings
                .iter()
                .map(|ring| simplify_ring(ring, tolerance_squared, maximum_operations, operations))
                .collect::<Result<_, _>>()?,
        ),
        Geometry::MultiPoint(points) => Geometry::MultiPoint(points.clone()),
        Geometry::MultiLineString(lines) => Geometry::MultiLineString(
            lines
                .iter()
                .map(|line| simplify_line(line, tolerance_squared, maximum_operations, operations))
                .collect::<Result<_, _>>()?,
        ),
        Geometry::MultiPolygon(polygons) => Geometry::MultiPolygon(
            polygons
                .iter()
                .map(|polygon| {
                    polygon
                        .iter()
                        .map(|ring| {
                            simplify_ring(ring, tolerance_squared, maximum_operations, operations)
                        })
                        .collect::<Result<_, _>>()
                })
                .collect::<Result<_, _>>()?,
        ),
        Geometry::GeometryCollection(items) => Geometry::GeometryCollection(
            items
                .iter()
                .map(|item| simplify_inner(item, tolerance_squared, maximum_operations, operations))
                .collect::<Result<_, _>>()?,
        ),
    })
}

fn simplify_line(
    line: &[Coordinate],
    tolerance_squared: f64,
    maximum_operations: u64,
    operations: &mut u64,
) -> Result<Vec<Coordinate>, RenderError> {
    if line.len() <= 2 {
        return Ok(line.to_vec());
    }
    let mut keep = vec![false; line.len()];
    keep[0] = true;
    keep[line.len() - 1] = true;
    let mut stack = vec![(0_usize, line.len() - 1)];
    while let Some((start, end)) = stack.pop() {
        let mut farthest = None;
        let mut farthest_distance = tolerance_squared;
        for index in start + 1..end {
            *operations += 1;
            if *operations > maximum_operations {
                return Err(RenderError::Simplification);
            }
            let distance = segment_distance_squared(line[index], line[start], line[end]);
            if distance > farthest_distance {
                farthest_distance = distance;
                farthest = Some(index);
            }
        }
        if let Some(index) = farthest {
            keep[index] = true;
            stack.push((start, index));
            stack.push((index, end));
        }
    }
    Ok(line
        .iter()
        .zip(keep)
        .filter_map(|(coordinate, keep)| keep.then_some(*coordinate))
        .collect())
}

fn simplify_ring(
    ring: &[Coordinate],
    tolerance_squared: f64,
    maximum_operations: u64,
    operations: &mut u64,
) -> Result<Vec<Coordinate>, RenderError> {
    if ring.len() < 5 || ring.first() != ring.last() {
        return Ok(ring.to_vec());
    }
    let first = ring[0];
    let mut pivot = 1;
    let mut distance = 0.0;
    for (index, coordinate) in ring.iter().enumerate().take(ring.len() - 1).skip(1) {
        *operations += 1;
        if *operations > maximum_operations {
            return Err(RenderError::Simplification);
        }
        let candidate = (coordinate.x - first.x).mul_add(
            coordinate.x - first.x,
            (coordinate.y - first.y) * (coordinate.y - first.y),
        );
        if candidate > distance {
            distance = candidate;
            pivot = index;
        }
    }
    let mut output = simplify_line(
        &ring[..=pivot],
        tolerance_squared,
        maximum_operations,
        operations,
    )?;
    output.extend(
        simplify_line(
            &ring[pivot..],
            tolerance_squared,
            maximum_operations,
            operations,
        )?
        .into_iter()
        .skip(1),
    );
    if output.len() < 4 {
        Ok(ring.to_vec())
    } else {
        Ok(output)
    }
}

fn segment_distance_squared(point: Coordinate, start: Coordinate, end: Coordinate) -> f64 {
    let (dx, dy) = (end.x - start.x, end.y - start.y);
    if dx == 0.0 && dy == 0.0 {
        return (point.x - start.x)
            .mul_add(point.x - start.x, (point.y - start.y) * (point.y - start.y));
    }
    let ratio = (((point.x - start.x) * dx + (point.y - start.y) * dy) / dx.mul_add(dx, dy))
        .clamp(0.0, 1.0);
    let projected_x = dx.mul_add(ratio, start.x);
    let projected_y = dy.mul_add(ratio, start.y);
    (point.x - projected_x).mul_add(
        point.x - projected_x,
        (point.y - projected_y) * (point.y - projected_y),
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RasterImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Alpha-composites `overlay` over `canvas` using deterministic integer source-over math.
///
/// # Errors
///
/// Returns an error for inconsistent image buffers, dimension mismatch, or a pixel work limit.
pub fn composite_image(
    canvas: &mut RasterImage,
    overlay: &RasterImage,
    max_pixel_operations: u64,
) -> Result<(), RenderError> {
    if canvas.width != overlay.width
        || canvas.height != overlay.height
        || canvas.rgba.len() != overlay.rgba.len()
        || !canvas.rgba.len().is_multiple_of(4)
    {
        return Err(RenderError::InvalidRaster);
    }
    let pixels = u64::from(canvas.width)
        .checked_mul(u64::from(canvas.height))
        .filter(|pixels| *pixels <= max_pixel_operations)
        .ok_or(RenderError::WorkLimit)?;
    if usize::try_from(pixels)
        .ok()
        .and_then(|pixels| pixels.checked_mul(4))
        != Some(canvas.rgba.len())
    {
        return Err(RenderError::InvalidRaster);
    }
    for (destination, source) in canvas
        .rgba
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(overlay.rgba.as_chunks::<4>().0.iter())
    {
        let source_alpha = u32::from(source[3]);
        let destination_alpha = u32::from(destination[3]);
        let inverse = 255 - source_alpha;
        let alpha_numerator = source_alpha * 255 + destination_alpha * inverse;
        if alpha_numerator == 0 {
            destination.copy_from_slice(&[0, 0, 0, 0]);
            continue;
        }
        for channel in 0..3 {
            let numerator = u32::from(source[channel]) * source_alpha * 255
                + u32::from(destination[channel]) * destination_alpha * inverse;
            destination[channel] =
                u8::try_from((numerator + alpha_numerator / 2) / alpha_numerator)
                    .map_err(|_| RenderError::InvalidRaster)?;
        }
        destination[3] =
            u8::try_from((alpha_numerator + 127) / 255).map_err(|_| RenderError::InvalidRaster)?;
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColorMapEntry {
    pub quantity: f64,
    pub color: Color,
    pub opacity: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum RasterColorModel {
    Gray {
        band: usize,
        minimum: f64,
        maximum: f64,
    },
    Rgb {
        red: usize,
        green: usize,
        blue: usize,
    },
    ColorMap {
        band: usize,
        entries: Vec<ColorMapEntry>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RasterContrastEnhancement {
    Normalize,
    Gamma(f64),
}

/// Converts validated raster chunks into a bounded RGBA image using core channel and color-map
/// symbolization. Multi-byte samples use the little-endian internal chunk contract.
///
/// # Errors
///
/// Returns an error for inconsistent chunks, missing bands, invalid ranges, non-finite samples,
/// opacity outside `[0,1]`, or work beyond `max_sample_operations`.
pub fn render_raster_chunks(
    schema: &CoverageSchema,
    query: &RasterQuery,
    chunks: &[RasterChunk],
    model: &RasterColorModel,
    opacity: f64,
    max_sample_operations: u64,
) -> Result<RasterImage, RenderError> {
    render_raster_chunks_with_contrast(
        schema,
        query,
        chunks,
        model,
        opacity,
        None,
        max_sample_operations,
    )
}

/// Renders raster chunks with an optional bounded contrast enhancement.
///
/// # Errors
///
/// Returns an error when the enhancement is invalid or incompatible with the color model.
pub fn render_raster_chunks_with_contrast(
    schema: &CoverageSchema,
    query: &RasterQuery,
    chunks: &[RasterChunk],
    model: &RasterColorModel,
    opacity: f64,
    contrast: Option<RasterContrastEnhancement>,
    max_sample_operations: u64,
) -> Result<RasterImage, RenderError> {
    if !opacity.is_finite() || !(0.0..=1.0).contains(&opacity) {
        return Err(RenderError::InvalidRaster);
    }
    if matches!(contrast, Some(RasterContrastEnhancement::Normalize))
        && !matches!(model, RasterColorModel::Gray { .. })
        || matches!(contrast, Some(RasterContrastEnhancement::Gamma(value)) if !value.is_finite() || value <= 0.0)
    {
        return Err(RenderError::InvalidRaster);
    }
    schema.validate().map_err(|_| RenderError::InvalidRaster)?;
    let pixels_u64 = u64::from(query.width)
        .checked_mul(u64::from(query.height))
        .ok_or(RenderError::PixelLimit)?;
    let pixels = usize::try_from(pixels_u64).map_err(|_| RenderError::PixelLimit)?;
    let required = raster_model_bands(model)?;
    if required
        .iter()
        .any(|band| *band >= schema.bands.len() || !query.bands.contains(band))
    {
        return Err(RenderError::InvalidRaster);
    }
    let work_bands = required
        .len()
        .checked_add(usize::from(matches!(
            contrast,
            Some(RasterContrastEnhancement::Normalize)
        )))
        .ok_or(RenderError::WorkLimit)?;
    let work = pixels_u64
        .checked_mul(u64::try_from(work_bands).map_err(|_| RenderError::WorkLimit)?)
        .filter(|work| *work <= max_sample_operations)
        .ok_or(RenderError::WorkLimit)?;
    let _ = work;
    let mut samples = required
        .iter()
        .map(|band| (*band, vec![None; pixels]))
        .collect::<std::collections::BTreeMap<_, _>>();
    for chunk in chunks {
        chunk
            .validate(query)
            .map_err(|_| RenderError::InvalidRaster)?;
        let Some(target) = samples.get_mut(&chunk.band) else {
            continue;
        };
        let width = usize::try_from(chunk.width).map_err(|_| RenderError::InvalidRaster)?;
        let height = usize::try_from(chunk.height).map_err(|_| RenderError::InvalidRaster)?;
        let origin_x = usize::try_from(chunk.x).map_err(|_| RenderError::InvalidRaster)?;
        let origin_y = usize::try_from(chunk.y).map_err(|_| RenderError::InvalidRaster)?;
        let query_width = usize::try_from(query.width).map_err(|_| RenderError::InvalidRaster)?;
        let stride = chunk.data_type.bytes_per_sample();
        for row in 0..height {
            for column in 0..width {
                let local = row
                    .checked_mul(width)
                    .and_then(|value| value.checked_add(column))
                    .ok_or(RenderError::InvalidRaster)?;
                let offset = local
                    .checked_mul(stride)
                    .ok_or(RenderError::InvalidRaster)?;
                let value = decode_raster_sample(
                    chunk.data_type,
                    chunk
                        .data
                        .get(offset..offset + stride)
                        .ok_or(RenderError::InvalidRaster)?,
                )?;
                let index = (origin_y + row)
                    .checked_mul(query_width)
                    .and_then(|value| value.checked_add(origin_x + column))
                    .ok_or(RenderError::InvalidRaster)?;
                if target[index].replace(value).is_some() {
                    return Err(RenderError::InvalidRaster);
                }
            }
        }
    }
    let effective_model = normalized_raster_model(schema, &samples, model, contrast)?;
    let mut rgba = Vec::with_capacity(pixels.checked_mul(4).ok_or(RenderError::PixelLimit)?);
    for pixel in 0..pixels {
        let color = raster_pixel(schema, &samples, &effective_model, pixel)?;
        match color {
            Some((color, alpha)) => {
                let color = apply_raster_contrast(color, contrast)?;
                rgba.extend_from_slice(&[
                    color.red,
                    color.green,
                    color.blue,
                    unit_to_byte(alpha * opacity)?,
                ]);
            }
            None => rgba.extend_from_slice(&[0, 0, 0, 0]),
        }
    }
    Ok(RasterImage {
        width: query.width,
        height: query.height,
        rgba,
    })
}

fn normalized_raster_model(
    schema: &CoverageSchema,
    samples: &std::collections::BTreeMap<usize, Vec<Option<f64>>>,
    model: &RasterColorModel,
    contrast: Option<RasterContrastEnhancement>,
) -> Result<RasterColorModel, RenderError> {
    if !matches!(contrast, Some(RasterContrastEnhancement::Normalize)) {
        return Ok(model.clone());
    }
    let RasterColorModel::Gray { band, .. } = model else {
        return Err(RenderError::InvalidRaster);
    };
    let values = samples.get(band).ok_or(RenderError::InvalidRaster)?;
    let mut minimum = f64::INFINITY;
    let mut maximum = f64::NEG_INFINITY;
    for value in values.iter().flatten().copied() {
        if !value.is_finite() {
            return Err(RenderError::InvalidRaster);
        }
        if schema.bands[*band].no_data != Some(value) {
            minimum = minimum.min(value);
            maximum = maximum.max(value);
        }
    }
    if !minimum.is_finite() || !maximum.is_finite() || minimum >= maximum {
        return Err(RenderError::InvalidRaster);
    }
    Ok(RasterColorModel::Gray {
        band: *band,
        minimum,
        maximum,
    })
}

fn apply_raster_contrast(
    color: Color,
    contrast: Option<RasterContrastEnhancement>,
) -> Result<Color, RenderError> {
    let Some(RasterContrastEnhancement::Gamma(gamma)) = contrast else {
        return Ok(color);
    };
    let channel = |value: u8| unit_to_byte((f64::from(value) / 255.0).powf(1.0 / gamma));
    Ok(Color {
        red: channel(color.red)?,
        green: channel(color.green)?,
        blue: channel(color.blue)?,
    })
}

fn raster_model_bands(model: &RasterColorModel) -> Result<Vec<usize>, RenderError> {
    let mut bands = match model {
        RasterColorModel::Gray {
            band,
            minimum,
            maximum,
        } => {
            if !minimum.is_finite() || !maximum.is_finite() || minimum >= maximum {
                return Err(RenderError::InvalidRaster);
            }
            vec![*band]
        }
        RasterColorModel::Rgb { red, green, blue } => vec![*red, *green, *blue],
        RasterColorModel::ColorMap { band, entries } => {
            if entries.is_empty()
                || entries.iter().any(|entry| {
                    !entry.quantity.is_finite()
                        || !entry.opacity.is_finite()
                        || !(0.0..=1.0).contains(&entry.opacity)
                })
                || entries
                    .windows(2)
                    .any(|pair| pair[0].quantity >= pair[1].quantity)
            {
                return Err(RenderError::InvalidRaster);
            }
            vec![*band]
        }
    };
    bands.sort_unstable();
    bands.dedup();
    Ok(bands)
}

fn raster_pixel(
    schema: &CoverageSchema,
    samples: &std::collections::BTreeMap<usize, Vec<Option<f64>>>,
    model: &RasterColorModel,
    pixel: usize,
) -> Result<Option<(Color, f64)>, RenderError> {
    let sample = |band: usize| -> Result<Option<f64>, RenderError> {
        let Some(value) = samples
            .get(&band)
            .and_then(|values| values.get(pixel))
            .copied()
            .flatten()
        else {
            return Ok(None);
        };
        if !value.is_finite() {
            return Err(RenderError::InvalidRaster);
        }
        Ok((schema.bands[band].no_data != Some(value)).then_some(value))
    };
    match model {
        RasterColorModel::Gray {
            band,
            minimum,
            maximum,
        } => {
            let Some(value) = sample(*band)? else {
                return Ok(None);
            };
            let gray = unit_to_byte(((value - minimum) / (maximum - minimum)).clamp(0.0, 1.0))?;
            Ok(Some((
                Color {
                    red: gray,
                    green: gray,
                    blue: gray,
                },
                1.0,
            )))
        }
        RasterColorModel::Rgb { red, green, blue } => {
            let (Some(red), Some(green), Some(blue)) =
                (sample(*red)?, sample(*green)?, sample(*blue)?)
            else {
                return Ok(None);
            };
            Ok(Some((
                Color {
                    red: sample_to_byte(red)?,
                    green: sample_to_byte(green)?,
                    blue: sample_to_byte(blue)?,
                },
                1.0,
            )))
        }
        RasterColorModel::ColorMap { band, entries } => {
            let Some(value) = sample(*band)? else {
                return Ok(None);
            };
            Ok(Some(interpolate_color_map(entries, value)?))
        }
    }
}

fn interpolate_color_map(
    entries: &[ColorMapEntry],
    value: f64,
) -> Result<(Color, f64), RenderError> {
    let first = entries.first().ok_or(RenderError::InvalidRaster)?;
    if value <= first.quantity {
        return Ok((first.color, first.opacity));
    }
    let last = entries.last().ok_or(RenderError::InvalidRaster)?;
    if value >= last.quantity {
        return Ok((last.color, last.opacity));
    }
    let [lower, upper] = entries
        .windows(2)
        .find(|pair| value <= pair[1].quantity)
        .ok_or(RenderError::InvalidRaster)?
    else {
        return Err(RenderError::InvalidRaster);
    };
    let fraction = (value - lower.quantity) / (upper.quantity - lower.quantity);
    let channel = |lower: u8, upper: u8| {
        sample_to_byte(f64::from(lower) + (f64::from(upper) - f64::from(lower)) * fraction)
    };
    Ok((
        Color {
            red: channel(lower.color.red, upper.color.red)?,
            green: channel(lower.color.green, upper.color.green)?,
            blue: channel(lower.color.blue, upper.color.blue)?,
        },
        lower.opacity + (upper.opacity - lower.opacity) * fraction,
    ))
}

fn decode_raster_sample(data_type: RasterDataType, bytes: &[u8]) -> Result<f64, RenderError> {
    let value = match data_type {
        RasterDataType::UInt8 => f64::from(bytes[0]),
        RasterDataType::UInt16 => f64::from(u16::from_le_bytes([bytes[0], bytes[1]])),
        RasterDataType::Int16 => f64::from(i16::from_le_bytes([bytes[0], bytes[1]])),
        RasterDataType::UInt32 => f64::from(u32::from_le_bytes(
            bytes.try_into().map_err(|_| RenderError::InvalidRaster)?,
        )),
        RasterDataType::Int32 => f64::from(i32::from_le_bytes(
            bytes.try_into().map_err(|_| RenderError::InvalidRaster)?,
        )),
        RasterDataType::Float32 => f64::from(f32::from_le_bytes(
            bytes.try_into().map_err(|_| RenderError::InvalidRaster)?,
        )),
        RasterDataType::Float64 => {
            f64::from_le_bytes(bytes.try_into().map_err(|_| RenderError::InvalidRaster)?)
        }
    };
    value
        .is_finite()
        .then_some(value)
        .ok_or(RenderError::InvalidRaster)
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn sample_to_byte(value: f64) -> Result<u8, RenderError> {
    if !value.is_finite() || !(0.0..=255.0).contains(&value) {
        return Err(RenderError::InvalidRaster);
    }
    Ok(value.round() as u8)
}

fn unit_to_byte(value: f64) -> Result<u8, RenderError> {
    sample_to_byte(value.clamp(0.0, 1.0) * 255.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RasterLimits {
    pub antialias: bool,
    pub max_pixel_operations: u64,
    pub max_symbol_size: u32,
    pub max_labels: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LabelMetrics {
    pub glyph_width: u32,
    pub glyph_height: u32,
    pub max_labels: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlacedLabel {
    pub feature_id: String,
    pub text: String,
    pub bounds: [i32; 4],
}

impl Default for RasterLimits {
    fn default() -> Self {
        Self {
            antialias: false,
            max_pixel_operations: 100_000_000,
            max_symbol_size: 1024,
            max_labels: 100_000,
        }
    }
}

/// Places literal text labels in command order using deterministic fixed metrics and collision rejection.
///
/// # Errors
///
/// Returns a limit or invalid-label error for unsafe metrics, text, or output cardinality.
pub fn place_labels(
    plan: &RenderPlan,
    world: Envelope,
    metrics: LabelMetrics,
) -> Result<Vec<PlacedLabel>, RenderError> {
    place_labels_avoiding(plan, world, metrics, &[])
}

fn place_labels_avoiding(
    plan: &RenderPlan,
    world: Envelope,
    metrics: LabelMetrics,
    occupied: &[[i32; 4]],
) -> Result<Vec<PlacedLabel>, RenderError> {
    if metrics.glyph_width == 0 || metrics.glyph_height == 0 {
        return Err(RenderError::InvalidLabel);
    }
    let mut placed = Vec::<PlacedLabel>::new();
    for command in &plan.commands {
        if command.symbolizer != SymbolizerKind::Text {
            continue;
        }
        let text = command
            .parameters
            .iter()
            .find_map(|parameter| match parameter {
                StyleParameter::Label(value) => Some(value.clone()),
                _ => None,
            })
            .ok_or(RenderError::InvalidLabel)?;
        if text.is_empty() || text.chars().count() > 1024 || text.chars().any(char::is_control) {
            return Err(RenderError::InvalidLabel);
        }
        let envelope = command
            .geometry
            .envelope()
            .ok_or(RenderError::InvalidLabel)?;
        let anchor = Coordinate::xy(
            f64::midpoint(envelope.min_x, envelope.max_x),
            f64::midpoint(envelope.min_y, envelope.max_y),
        );
        let Some((x, y)) = project(&anchor, plan.viewport, world) else {
            continue;
        };
        let characters =
            u32::try_from(text.chars().count()).map_err(|_| RenderError::InvalidLabel)?;
        let width = metrics
            .glyph_width
            .checked_mul(characters)
            .ok_or(RenderError::InvalidLabel)?;
        let half_width = i32::try_from(width / 2).map_err(|_| RenderError::InvalidLabel)?;
        let half_height =
            i32::try_from(metrics.glyph_height / 2).map_err(|_| RenderError::InvalidLabel)?;
        let bounds = [
            x - half_width,
            y - half_height,
            x + half_width,
            y + half_height,
        ];
        if occupied
            .iter()
            .any(|existing| rectangles_intersect(*existing, bounds))
            || placed
                .iter()
                .any(|label| rectangles_intersect(label.bounds, bounds))
        {
            continue;
        }
        if placed.len() == metrics.max_labels {
            return Err(RenderError::WorkLimit);
        }
        placed.push(PlacedLabel {
            feature_id: command.feature_id.clone(),
            text,
            bounds,
        });
    }
    Ok(placed)
}

fn rectangles_intersect(left: [i32; 4], right: [i32; 4]) -> bool {
    left[0] < right[2] && left[2] > right[0] && left[1] < right[3] && left[3] > right[1]
}

/// Executes point, line, and polygon-outline commands on a deterministic RGBA canvas.
///
/// # Errors
///
/// Returns an error for invalid world bounds or a symbolizer not yet implemented by this backend.
pub fn rasterize(
    plan: &RenderPlan,
    world: Envelope,
    background: [u8; 4],
    limits: RasterLimits,
) -> Result<RasterImage, RenderError> {
    rasterize_with_label_obstacles(plan, world, background, limits, &mut Vec::new())
}

/// Rasterizes a plan while preserving label collision bounds from earlier layer stages.
///
/// # Errors
///
/// Returns an error for invalid bounds, resource limits, invalid labels, or unsupported symbols.
pub fn rasterize_with_label_obstacles(
    plan: &RenderPlan,
    world: Envelope,
    background: [u8; 4],
    limits: RasterLimits,
    occupied_labels: &mut Vec<[i32; 4]>,
) -> Result<RasterImage, RenderError> {
    if ![world.min_x, world.min_y, world.max_x, world.max_y]
        .iter()
        .all(|value| value.is_finite())
        || world.min_x >= world.max_x
        || world.min_y >= world.max_y
    {
        return Err(RenderError::InvalidBounds);
    }
    let pixel_count =
        usize::try_from(u64::from(plan.viewport.width) * u64::from(plan.viewport.height))
            .map_err(|_| RenderError::PixelLimit)?;
    let mut rgba = Vec::with_capacity(pixel_count.checked_mul(4).ok_or(RenderError::PixelLimit)?);
    for _ in 0..pixel_count {
        rgba.extend_from_slice(&background);
    }
    let mut operations = 0_u64;
    for command in &plan.commands {
        match command.symbolizer {
            SymbolizerKind::Point => draw_points(
                &mut rgba,
                plan.viewport,
                world,
                command,
                limits,
                &mut operations,
            )?,
            SymbolizerKind::Line => {
                stroke_command(
                    &mut rgba,
                    plan.viewport,
                    world,
                    command,
                    limits,
                    &mut operations,
                )?;
            }
            SymbolizerKind::Polygon => {
                // A pattern replaces the flat fill; without a Fill element nothing is filled.
                if let Some(pattern) = graphic_fill(command) {
                    let tile = pattern_size(pattern);
                    let (stroke_paint, fill_paint) = pattern_paints(pattern);
                    fill_polygons_with(
                        &mut rgba,
                        plan.viewport,
                        world,
                        &command.geometry,
                        limits,
                        &mut operations,
                        |x, y| {
                            let local = |value: i32| {
                                f64::from(value.rem_euclid(tile)) + 0.5 - f64::from(tile) / 2.0
                            };
                            match pattern_hit(pattern, local(x), local(y), f64::from(tile)) {
                                Some(Hit::Stroke) => Some(stroke_paint),
                                Some(Hit::Fill) => Some(fill_paint),
                                None => None,
                            }
                        },
                    )?;
                } else if has_fill(command) {
                    fill_polygons(
                        &mut rgba,
                        plan.viewport,
                        world,
                        &command.geometry,
                        paint(command, false),
                        limits,
                        &mut operations,
                    )?;
                }
                if has_stroke(command) {
                    stroke_command(
                        &mut rgba,
                        plan.viewport,
                        world,
                        command,
                        limits,
                        &mut operations,
                    )?;
                }
            }
            SymbolizerKind::Text => {}
            SymbolizerKind::Raster => {
                return Err(RenderError::UnsupportedSymbolizer);
            }
        }
    }
    draw_labels(
        &mut rgba,
        plan,
        world,
        limits,
        &mut operations,
        occupied_labels,
    )?;
    Ok(RasterImage {
        width: plan.viewport.width,
        height: plan.viewport.height,
        rgba,
    })
}

fn draw_labels(
    buffer: &mut [u8],
    plan: &RenderPlan,
    world: Envelope,
    limits: RasterLimits,
    operations: &mut u64,
    occupied_labels: &mut Vec<[i32; 4]>,
) -> Result<(), RenderError> {
    if occupied_labels.len() > limits.max_labels {
        return Err(RenderError::WorkLimit);
    }
    let labels = place_labels_avoiding(
        plan,
        world,
        LabelMetrics {
            glyph_width: 8,
            glyph_height: 8,
            max_labels: limits.max_labels - occupied_labels.len(),
        },
        occupied_labels,
    )?;
    for label in &labels {
        let command = plan.commands.iter().find(|command| {
            command.symbolizer == SymbolizerKind::Text && command.feature_id == label.feature_id
                && command.parameters.iter().any(|parameter| matches!(parameter, StyleParameter::Label(text) if *text == label.text))
        }).ok_or(RenderError::InvalidLabel)?;
        let ink = paint(command, false);
        let mut cursor_x = label.bounds[0];
        for character in label.text.chars() {
            let glyph = BASIC_FONTS
                .get(character)
                .ok_or(RenderError::InvalidLabel)?;
            for (row, bits) in glyph.iter().enumerate() {
                for column in 0_u8..8 {
                    if bits & (1 << column) == 0 {
                        continue;
                    }
                    *operations += 1;
                    if *operations > limits.max_pixel_operations {
                        return Err(RenderError::WorkLimit);
                    }
                    blend(
                        buffer,
                        plan.viewport.width,
                        cursor_x + i32::from(column),
                        label.bounds[1] + i32::try_from(row).unwrap_or(0),
                        ink,
                    );
                }
            }
            cursor_x += 8;
        }
    }
    occupied_labels.extend(labels.iter().map(|label| label.bounds));
    Ok(())
}

/// Encodes an RGBA canvas as a deterministic PNG stream bounded by `max_bytes`.
///
/// # Errors
///
/// Returns an encoding or output-limit error.
pub fn encode_png(image: &RasterImage, max_bytes: usize) -> Result<Vec<u8>, RenderError> {
    let expected = usize::try_from(u64::from(image.width) * u64::from(image.height) * 4)
        .map_err(|_| RenderError::PixelLimit)?;
    if image.rgba.len() != expected {
        return Err(RenderError::Encoding);
    }
    let mut output = LimitedWriter::new(max_bytes);
    let result = (|| {
        let mut encoder = png::Encoder::new(&mut output, image.width, image.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        encoder.set_filter(png::FilterType::NoFilter);
        let mut writer = encoder.write_header().map_err(|_| RenderError::Encoding)?;
        writer
            .write_image_data(&image.rgba)
            .map_err(|_| RenderError::Encoding)
    })();
    if output.exceeded {
        return Err(RenderError::OutputLimit);
    }
    result?;
    Ok(output.data)
}

/// Flattens RGBA over an explicit background and encodes bounded deterministic baseline JPEG.
///
/// # Errors
///
/// Returns an error for invalid quality/dimensions, malformed RGBA, encoding failure, or output limit.
pub fn encode_jpeg(
    image: &RasterImage,
    quality: u8,
    background: [u8; 3],
    max_bytes: usize,
) -> Result<Vec<u8>, RenderError> {
    if !(1..=100).contains(&quality) {
        return Err(RenderError::InvalidJpeg);
    }
    let width = u16::try_from(image.width).map_err(|_| RenderError::InvalidJpeg)?;
    let height = u16::try_from(image.height).map_err(|_| RenderError::InvalidJpeg)?;
    let expected = usize::try_from(u64::from(image.width) * u64::from(image.height) * 4)
        .map_err(|_| RenderError::PixelLimit)?;
    if image.rgba.len() != expected {
        return Err(RenderError::Encoding);
    }
    let mut rgb = Vec::with_capacity(expected / 4 * 3);
    for pixel in image.rgba.as_chunks::<4>().0 {
        let alpha = u16::from(pixel[3]);
        let inverse = 255 - alpha;
        for (&source, &target) in pixel[..3].iter().zip(&background) {
            rgb.push(
                u8::try_from((u16::from(source) * alpha + u16::from(target) * inverse + 127) / 255)
                    .unwrap_or(255),
            );
        }
    }
    let mut output = LimitedWriter::new(max_bytes);
    let result = jpeg_encoder::Encoder::new(&mut output, quality)
        .encode(&rgb, width, height, jpeg_encoder::ColorType::Rgb)
        .map_err(|_| RenderError::Encoding);
    if output.exceeded {
        return Err(RenderError::OutputLimit);
    }
    result?;
    Ok(output.data)
}

struct LimitedWriter {
    data: Vec<u8>,
    limit: usize,
    exceeded: bool,
}

impl LimitedWriter {
    fn new(limit: usize) -> Self {
        Self {
            data: Vec::with_capacity(limit.min(64 * 1024)),
            limit,
            exceeded: false,
        }
    }
}

impl Write for LimitedWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() > self.limit.saturating_sub(self.data.len()) {
            self.exceeded = true;
            return Err(io::Error::new(
                io::ErrorKind::FileTooLarge,
                "image output limit",
            ));
        }
        self.data.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn paint(command: &DrawCommand, stroke: bool) -> ([u8; 3], u8) {
    // GeoServer's defaults: a black stroke and label, a grey fill of polygons and marks.
    let grey = if stroke || command.symbolizer == SymbolizerKind::Text {
        0
    } else {
        0x80
    };
    let mut color = Color {
        red: grey,
        green: grey,
        blue: grey,
    };
    let mut opacity = 1.0;
    for parameter in &command.parameters {
        match parameter {
            StyleParameter::StrokeColor(value) if stroke => color = *value,
            StyleParameter::FillColor(value) if !stroke => color = *value,
            StyleParameter::StrokeOpacity(value) if stroke => opacity = *value,
            StyleParameter::FillOpacity(value) | StyleParameter::SymbolOpacity(value)
                if !stroke =>
            {
                opacity = *value;
            }
            _ => {}
        }
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let alpha = (opacity * 255.0).round() as u8;
    ([color.red, color.green, color.blue], alpha)
}

fn draw_points(
    buffer: &mut [u8],
    viewport: Viewport,
    world: Envelope,
    command: &DrawCommand,
    limits: RasterLimits,
    operations: &mut u64,
) -> Result<(), RenderError> {
    let size = command
        .parameters
        .iter()
        .find_map(|parameter| match parameter {
            StyleParameter::Size(value) => Some(*value),
            _ => None,
        })
        .unwrap_or(1.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let size = size.round() as u32;
    if size == 0 || size > limits.max_symbol_size {
        return Err(RenderError::InvalidMark);
    }
    let mark = command
        .parameters
        .iter()
        .find_map(|parameter| match parameter {
            StyleParameter::WellKnownName(value) => Some(value.as_str()),
            _ => None,
        })
        .unwrap_or("circle")
        .to_ascii_lowercase();
    let mark = if mark.starts_with("${") {
        "circle"
    } else {
        mark.as_str()
    };
    if !matches!(
        mark,
        "circle" | "square" | "star" | "triangle" | "cross" | "x"
    ) {
        return Err(RenderError::InvalidMark);
    }
    let mut result = Ok(());
    visit_geometry_points(&command.geometry, &mut |coordinate| {
        if result.is_err() {
            return;
        }
        let (cx, cy) = project_float(coordinate, viewport, world);
        let radius = f64::from(size) / 2.0;
        let stroke = if has_stroke(command) {
            command
                .parameters
                .iter()
                .find_map(|parameter| match parameter {
                    StyleParameter::StrokeWidth(value) => Some(*value),
                    _ => None,
                })
                .unwrap_or(1.0)
        } else {
            0.0
        };
        let fill = has_fill(command) || !has_stroke(command);
        let reach = radius + stroke / 2.0;
        let columns = i32::try_from(viewport.width).unwrap_or(i32::MAX);
        let rows = i32::try_from(viewport.height).unwrap_or(i32::MAX);
        #[allow(clippy::cast_possible_truncation)]
        let bounds = (
            (cx - reach).floor() as i32,
            (cy - reach).floor() as i32,
            (cx + reach).ceil() as i32,
            (cy + reach).ceil() as i32,
        );
        let samples = if limits.antialias { 8 } else { 1 };
        for y in bounds.1.max(0)..bounds.3.min(rows) {
            for x in bounds.0.max(0)..bounds.2.min(columns) {
                let mut fill_hits = 0u32;
                let mut stroke_hits = 0u32;
                for sy in 0..samples {
                    for sx in 0..samples {
                        *operations += 1;
                        if *operations > limits.max_pixel_operations {
                            result = Err(RenderError::WorkLimit);
                            return;
                        }
                        let px = f64::from(x) + (f64::from(sx) + 0.5) / f64::from(samples) - cx;
                        let py = f64::from(y) + (f64::from(sy) + 0.5) / f64::from(samples) - cy;
                        if stroke > 0.0
                            && mark_contains(mark, px, py, reach)
                            && !mark_contains(mark, px, py, (radius - stroke / 2.0).max(0.0))
                        {
                            stroke_hits += 1;
                        } else if fill && mark_contains(mark, px, py, radius) {
                            fill_hits += 1;
                        }
                    }
                }
                let total = u32::try_from(samples * samples).unwrap_or(64);
                for (hits, ink) in [
                    (fill_hits, paint(command, false)),
                    (stroke_hits, paint(command, true)),
                ] {
                    if hits > 0 {
                        let alpha = u8::try_from((u32::from(ink.1) * hits + total / 2) / total)
                            .unwrap_or(255);
                        blend(buffer, viewport.width, x, y, (ink.0, alpha));
                    }
                }
            }
        }
    });
    result
}

fn fill_polygons(
    buffer: &mut [u8],
    viewport: Viewport,
    world: Envelope,
    geometry: &Geometry,
    paint: ([u8; 3], u8),
    limits: RasterLimits,
    operations: &mut u64,
) -> Result<(), RenderError> {
    fill_polygons_with(
        buffer,
        viewport,
        world,
        geometry,
        limits,
        operations,
        |_, _| Some(paint),
    )
}

/// Fills polygon interiors (even-odd), asking `shade` for each covered pixel's paint.
fn fill_polygons_with(
    buffer: &mut [u8],
    viewport: Viewport,
    world: Envelope,
    geometry: &Geometry,
    limits: RasterLimits,
    operations: &mut u64,
    mut shade: impl FnMut(i32, i32) -> Option<([u8; 3], u8)>,
) -> Result<(), RenderError> {
    let mut result = Ok(());
    visit_polygons(geometry, &mut |polygon| {
        if result.is_err() || polygon.is_empty() {
            return;
        }
        // Keep the same continuous world-to-device transform as the outline. Rounding
        // vertices before filling shifts the interior and destroys subpixel polygons.
        let rings: Vec<Vec<(f64, f64)>> = polygon
            .iter()
            .map(|ring| {
                ring.iter()
                    .map(|point| project_float(point, viewport, world))
                    .collect()
            })
            .collect();
        let samples = if limits.antialias { 8 } else { 1 };
        let columns = i32::try_from(viewport.width).unwrap_or(i32::MAX);
        let rows = i32::try_from(viewport.height).unwrap_or(i32::MAX);
        let mut hits = vec![0u32; usize::try_from(viewport.width).unwrap_or(0)];
        let minimum_y = rings
            .iter()
            .flatten()
            .map(|point| point.1)
            .fold(f64::INFINITY, f64::min);
        let maximum_y = rings
            .iter()
            .flatten()
            .map(|point| point.1)
            .fold(f64::NEG_INFINITY, f64::max);
        #[allow(clippy::cast_possible_truncation)]
        let (start_y, end_y) = (
            (minimum_y.floor() as i32).max(0),
            (maximum_y.ceil() as i32).min(rows),
        );
        for y in start_y..end_y {
            hits.fill(0);
            for sy in 0..samples {
                let py = f64::from(y) + (f64::from(sy) + 0.5) / f64::from(samples);
                let mut crossings = Vec::new();
                for ring in &rings {
                    for pair in ring.windows(2) {
                        *operations += 1;
                        if *operations > limits.max_pixel_operations {
                            result = Err(RenderError::WorkLimit);
                            return;
                        }
                        let ((ax, ay), (bx, by)) = (pair[0], pair[1]);
                        if (ay > py) != (by > py) {
                            crossings.push((bx - ax) * (py - ay) / (by - ay) + ax);
                        }
                    }
                }
                crossings.sort_by(f64::total_cmp);
                for pair in crossings.chunks_exact(2) {
                    #[allow(clippy::cast_possible_truncation)]
                    let (left, right) = (
                        (pair[0].floor() as i32).max(0),
                        (pair[1].ceil() as i32).min(columns),
                    );
                    for x in left..right {
                        for sx in 0..samples {
                            *operations += 1;
                            if *operations > limits.max_pixel_operations {
                                result = Err(RenderError::WorkLimit);
                                return;
                            }
                            let px = f64::from(x) + (f64::from(sx) + 0.5) / f64::from(samples);
                            if px >= pair[0] && px < pair[1] {
                                hits[usize::try_from(x).unwrap_or(0)] += 1;
                            }
                        }
                    }
                }
            }
            let total = u32::try_from(samples * samples).unwrap_or(64);
            for (x, &count) in hits.iter().enumerate() {
                if count > 0
                    && let Some(ink) = shade(i32::try_from(x).unwrap_or(0), y)
                {
                    let alpha =
                        u8::try_from((u32::from(ink.1) * count + total / 2) / total).unwrap_or(255);
                    blend(
                        buffer,
                        viewport.width,
                        i32::try_from(x).unwrap_or(0),
                        y,
                        (ink.0, alpha),
                    );
                }
            }
        }
    });
    result
}

// ── Fill · stroke presence, widths and graphic patterns ─────────────────────────────────────

fn has_fill(command: &DrawCommand) -> bool {
    command.parameters.iter().any(|parameter| {
        matches!(
            parameter,
            StyleParameter::HasFill | StyleParameter::FillColor(_) | StyleParameter::FillOpacity(_)
        )
    })
}

fn has_stroke(command: &DrawCommand) -> bool {
    command.parameters.iter().any(|parameter| {
        matches!(
            parameter,
            StyleParameter::HasStroke
                | StyleParameter::StrokeColor(_)
                | StyleParameter::StrokeWidth(_)
                | StyleParameter::StrokeOpacity(_)
                | StyleParameter::StrokeDashArray(_)
                | StyleParameter::GraphicStroke(_)
        )
    })
}

fn graphic_fill(command: &DrawCommand) -> Option<&GraphicPattern> {
    command
        .parameters
        .iter()
        .find_map(|parameter| match parameter {
            StyleParameter::GraphicFill(pattern) => Some(pattern),
            _ => None,
        })
}

fn graphic_stroke(command: &DrawCommand) -> Option<&GraphicPattern> {
    command
        .parameters
        .iter()
        .find_map(|parameter| match parameter {
            StyleParameter::GraphicStroke(pattern) => Some(pattern),
            _ => None,
        })
}

/// Pattern tile or mark size in pixels (`GeoServer` draws marks 16 pixels wide by default).
fn pattern_size(pattern: &GraphicPattern) -> i32 {
    #[allow(clippy::cast_possible_truncation)]
    let size = pattern.size.unwrap_or(16.0).round().clamp(2.0, 256.0) as i32;
    size
}

fn opacity_byte(value: f64) -> u8 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let alpha = (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    alpha
}

/// Stroke and fill paints of a pattern's mark: black stroke, grey fill by default.
fn pattern_paints(pattern: &GraphicPattern) -> (([u8; 3], u8), ([u8; 3], u8)) {
    let opacity = pattern.opacity.unwrap_or(1.0);
    let rgb = |color: Option<Color>, grey: u8| {
        color.map_or([grey, grey, grey], |color| {
            [color.red, color.green, color.blue]
        })
    };
    (
        (
            rgb(pattern.stroke, 0),
            opacity_byte(opacity * pattern.stroke_opacity.unwrap_or(1.0)),
        ),
        (
            rgb(pattern.fill, 0x80),
            opacity_byte(opacity * pattern.fill_opacity.unwrap_or(1.0)),
        ),
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hit {
    Stroke,
    Fill,
}

/// Whether a point `(x, y)` (pixels from the mark centre, y down) falls on a pattern's mark of
/// `size` pixels: `shape://` hatch marks are stroked lines, well-known marks are filled and
/// outlined.
fn pattern_hit(pattern: &GraphicPattern, x: f64, y: f64, size: f64) -> Option<Hit> {
    let half = size / 2.0;
    if x.abs() > half || y.abs() > half {
        return None;
    }
    let width = pattern.stroke_width.unwrap_or(1.0).max(0.5) / 2.0;
    let diagonal = |value: f64| value.abs() / std::f64::consts::SQRT_2 <= width;
    let mark = pattern
        .mark
        .as_deref()
        .unwrap_or("square")
        .trim()
        .to_ascii_lowercase();
    let line = |hit: bool| hit.then_some(Hit::Stroke);
    match mark.as_str() {
        "shape://slash" => line(diagonal(x + y)),
        "shape://backslash" => line(diagonal(x - y)),
        "shape://horline" => line(y.abs() <= width),
        "shape://vertline" => line(x.abs() <= width),
        "shape://plus" => line(x.abs() <= width || y.abs() <= width),
        "shape://times" => line(diagonal(x + y) || diagonal(x - y)),
        "shape://dot" => {
            (x * x + y * y <= width.max(1.0).powi(2) * 2.0).then_some(if pattern.fill.is_some() {
                Hit::Fill
            } else {
                Hit::Stroke
            })
        }
        name => {
            let inside = |radius: f64| mark_contains(name, x, y, radius);
            if !inside(half) {
                return None;
            }
            let outlined = pattern.stroke.is_some() || pattern.stroke_width.is_some();
            if outlined && !inside(half - width * 2.0) {
                return Some(Hit::Stroke);
            }
            (pattern.fill.is_some() || !outlined).then_some(Hit::Fill)
        }
    }
}

/// Well-known mark shapes in continuous coordinates around their centre.
fn mark_contains(mark: &str, x: f64, y: f64, radius: f64) -> bool {
    if radius <= 0.0 {
        return false;
    }
    let thin = (radius / 4.0).max(0.75);
    match mark {
        "circle" => x * x + y * y <= radius * radius,
        "triangle" => y.abs() <= radius && x.abs() <= f64::midpoint(y, radius),
        "cross" => (x.abs() <= thin && y.abs() <= radius) || (y.abs() <= thin && x.abs() <= radius),
        "x" => (x.abs() - y.abs()).abs() <= thin && x.abs() <= radius,
        "star" => {
            (x.abs() <= thin || y.abs() <= thin || (x.abs() - y.abs()).abs() <= thin)
                && x * x + y * y <= radius * radius
        }
        // square and anything this renderer does not draw.
        _ => x.abs() <= radius && y.abs() <= radius,
    }
}

/// A line's stroke: marks along it (`GraphicStroke`) or a flat line of `stroke-width` pixels.
fn stroke_command(
    buffer: &mut [u8],
    viewport: Viewport,
    world: Envelope,
    command: &DrawCommand,
    limits: RasterLimits,
    operations: &mut u64,
) -> Result<(), RenderError> {
    if let Some(pattern) = graphic_stroke(command) {
        return stroke_marks(
            buffer,
            viewport,
            world,
            &command.geometry,
            pattern,
            limits,
            operations,
        );
    }
    let width = command
        .parameters
        .iter()
        .find_map(|parameter| match parameter {
            StyleParameter::StrokeWidth(width) => Some(*width),
            _ => None,
        })
        .unwrap_or(1.0);
    let paint = paint(command, true);
    let dash = command
        .parameters
        .iter()
        .find_map(|parameter| match parameter {
            StyleParameter::StrokeDashArray(values) => Some(values.as_slice()),
            _ => None,
        });
    let dash = dash.map(DashPattern::new).transpose()?;
    let cap = command
        .parameters
        .iter()
        .find_map(|parameter| match parameter {
            StyleParameter::StrokeLineCap(cap) => Some(*cap),
            _ => None,
        })
        .unwrap_or(StrokeLineCap::Butt);
    if !limits.antialias && width <= 1.5 && dash.is_none() {
        return draw_lines(
            buffer,
            viewport,
            world,
            &command.geometry,
            paint,
            limits,
            operations,
        );
    }
    draw_wide_lines(
        buffer,
        viewport,
        world,
        &command.geometry,
        paint,
        width,
        dash.as_ref(),
        cap,
        limits,
        operations,
    )
}

/// Device-pixel dash lengths. Odd arrays repeat twice, alternating paint and gap.
struct DashPattern<'a> {
    lengths: &'a [f64],
    period: f64,
}

impl<'a> DashPattern<'a> {
    fn new(lengths: &'a [f64]) -> Result<Self, RenderError> {
        let sum: f64 = lengths.iter().sum();
        let period = sum
            * if lengths.len().is_multiple_of(2) {
                1.0
            } else {
                2.0
            };
        if lengths.is_empty()
            || lengths.len() > 32
            || lengths
                .iter()
                .any(|length| !length.is_finite() || *length < 0.0)
            || !period.is_finite()
            || period <= 0.0
        {
            return Err(RenderError::UnsupportedSymbolizer);
        }
        Ok(Self { lengths, period })
    }

    fn painted(&self, distance: f64) -> bool {
        let mut phase = distance.rem_euclid(self.period);
        for index in 0..self.lengths.len() * 2 {
            let length = self.lengths[index % self.lengths.len()];
            if phase < length {
                return index.is_multiple_of(2);
            }
            phase -= length;
        }
        false
    }

    fn gap_distance(&self, distance: f64) -> f64 {
        let mut phase = distance.rem_euclid(self.period);
        for index in 0..self.lengths.len() * 2 {
            let length = self.lengths[index % self.lengths.len()];
            if phase < length {
                return if index.is_multiple_of(2) {
                    0.0
                } else {
                    phase.min(length - phase)
                };
            }
            phase -= length;
        }
        self.period
    }
}

struct StrokeSegment {
    start: (f64, f64),
    delta: (f64, f64),
    length: f64,
    phase: f64,
}

impl StrokeSegment {
    fn covers(
        &self,
        point: (f64, f64),
        radius: f64,
        dash: Option<&DashPattern<'_>>,
        cap: StrokeLineCap,
    ) -> bool {
        if self.length == 0.0 {
            return false;
        }
        let offset = (point.0 - self.start.0, point.1 - self.start.1);
        let along = (offset.0 * self.delta.0 + offset.1 * self.delta.1) / self.length;
        let perpendicular = (offset.0 * self.delta.1 - offset.1 * self.delta.0).abs() / self.length;
        let nearest = along.clamp(0.0, self.length);
        let gap = dash.map_or(0.0, |pattern| pattern.gap_distance(self.phase + nearest));
        let outside = (along - nearest).abs();
        match cap {
            StrokeLineCap::Butt => {
                outside == 0.0
                    && dash.is_none_or(|pattern| pattern.painted(self.phase + nearest))
                    && perpendicular <= radius
            }
            StrokeLineCap::Square => outside + gap < radius && perpendicular <= radius,
            StrokeLineCap::Round => {
                (outside + gap).powi(2) + perpendicular.powi(2) <= radius * radius
            }
        }
    }
}

fn project_float(coordinate: &Coordinate, viewport: Viewport, world: Envelope) -> (f64, f64) {
    (
        (coordinate.x - world.min_x) / (world.max_x - world.min_x) * f64::from(viewport.width),
        (world.max_y - coordinate.y) / (world.max_y - world.min_y) * f64::from(viewport.height),
    )
}

/// Lines `width` pixels wide: a round brush along each segment, each pixel painted once so
/// translucent strokes do not darken where they overlap.
#[allow(
    clippy::too_many_arguments,
    clippy::cast_possible_truncation,
    clippy::too_many_lines
)]
fn draw_wide_lines(
    buffer: &mut [u8],
    viewport: Viewport,
    world: Envelope,
    geometry: &Geometry,
    paint: ([u8; 3], u8),
    width: f64,
    dash: Option<&DashPattern<'_>>,
    cap: StrokeLineCap,
    limits: RasterLimits,
    operations: &mut u64,
) -> Result<(), RenderError> {
    let radius = (width / 2.0)
        .max(0.0)
        .min(f64::from(limits.max_symbol_size));
    let (columns, rows) = (
        i32::try_from(viewport.width).unwrap_or(i32::MAX),
        i32::try_from(viewport.height).unwrap_or(i32::MAX),
    );
    let mut covered = vec![
        0u64;
        (usize::try_from(viewport.width).unwrap_or(0)
            * usize::try_from(viewport.height).unwrap_or(0))
        .div_ceil(64)
    ];
    let mut painted = Vec::<(i32, i32)>::new();
    let mut coverage = if limits.antialias {
        vec![
            0u8;
            usize::try_from(viewport.width).unwrap_or(0)
                * usize::try_from(viewport.height).unwrap_or(0)
        ]
    } else {
        Vec::new()
    };
    let mut result = Ok(());
    visit_geometry_lines(geometry, &mut |line| {
        if result.is_err() {
            return;
        }
        let mut distance = 0.0;
        for pair in line.windows(2) {
            let start = project_float(&pair[0], viewport, world);
            let end = project_float(&pair[1], viewport, world);
            let (dx, dy) = (end.0 - start.0, end.1 - start.1);
            let length = dx.hypot(dy);
            let segment_distance = distance;
            let segment = StrokeSegment {
                start,
                delta: (dx, dy),
                length,
                phase: segment_distance,
            };
            if let Some(dash) = dash {
                distance = (distance + length.rem_euclid(dash.period)).rem_euclid(dash.period);
            }
            let extent = if cap == StrokeLineCap::Square {
                radius * std::f64::consts::SQRT_2
            } else {
                radius
            };
            let (min_x, max_x) = (start.0.min(end.0) - extent, start.0.max(end.0) + extent);
            let (min_y, max_y) = (start.1.min(end.1) - extent, start.1.max(end.1) + extent);
            if max_x < 0.0 || max_y < 0.0 || min_x > f64::from(columns) || min_y > f64::from(rows) {
                continue;
            }
            for y in (min_y.floor() as i32).max(0)..=(max_y.ceil() as i32).min(rows - 1) {
                for x in (min_x.floor() as i32).max(0)..=(max_x.ceil() as i32).min(columns - 1) {
                    *operations += 1;
                    if *operations > limits.max_pixel_operations {
                        result = Err(RenderError::WorkLimit);
                        return;
                    }
                    let (px, py) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
                    if !limits.antialias && !segment.covers((px, py), radius, dash, cap) {
                        continue;
                    }
                    let amount = if limits.antialias {
                        let Some(next) = operations.checked_add(64) else {
                            result = Err(RenderError::WorkLimit);
                            return;
                        };
                        if next > limits.max_pixel_operations {
                            result = Err(RenderError::WorkLimit);
                            return;
                        }
                        *operations = next;
                        let mut hits = 0u32;
                        for sy in 0..8 {
                            for sx in 0..8 {
                                let (px, py) = (
                                    f64::from(x) + (f64::from(sx) + 0.5) / 8.0,
                                    f64::from(y) + (f64::from(sy) + 0.5) / 8.0,
                                );
                                if segment.covers((px, py), radius, dash, cap) {
                                    hits += 1;
                                }
                            }
                        }
                        u8::try_from((hits * 255 + 32) / 64).unwrap_or(255)
                    } else {
                        255
                    };
                    if amount == 0 {
                        continue;
                    }
                    let Ok(index) = usize::try_from(y * columns + x) else {
                        continue;
                    };
                    if limits.antialias {
                        coverage[index] = coverage[index].max(amount);
                    }
                    let (slot, mask) = (index / 64, 1u64 << (index % 64));
                    if covered[slot] & mask == 0 {
                        covered[slot] |= mask;
                        painted.push((x, y));
                    }
                }
            }
        }
    });
    result?;
    for (x, y) in painted {
        let alpha = if limits.antialias {
            let index = usize::try_from(y * columns + x).map_err(|_| RenderError::PixelLimit)?;
            u8::try_from((u32::from(paint.1) * u32::from(coverage[index]) + 127) / 255)
                .unwrap_or(255)
        } else {
            paint.1
        };
        blend(buffer, viewport.width, x, y, (paint.0, alpha));
    }
    Ok(())
}

/// Marks repeated along each line, `size + gap` pixels apart and turned with the line.
#[allow(clippy::cast_possible_truncation)]
fn stroke_marks(
    buffer: &mut [u8],
    viewport: Viewport,
    world: Envelope,
    geometry: &Geometry,
    pattern: &GraphicPattern,
    limits: RasterLimits,
    operations: &mut u64,
) -> Result<(), RenderError> {
    let size = f64::from(pattern_size(pattern));
    let step = size + pattern.gap.unwrap_or(0.0).max(0.0);
    let (stroke_paint, fill_paint) = pattern_paints(pattern);
    let reach = (size * std::f64::consts::FRAC_1_SQRT_2).ceil() as i32 + 1;
    let mut result = Ok(());
    visit_geometry_lines(geometry, &mut |line| {
        if result.is_err() {
            return;
        }
        let points = line
            .iter()
            .map(|point| project_float(point, viewport, world))
            .collect::<Vec<_>>();
        let mut next = size / 2.0;
        let mut travelled = 0.0;
        for pair in points.windows(2) {
            let (start, end) = (pair[0], pair[1]);
            let (dx, dy) = (end.0 - start.0, end.1 - start.1);
            let length = dx.hypot(dy);
            if length <= f64::EPSILON {
                continue;
            }
            let (cos, sin) = (dx / length, dy / length);
            while next <= travelled + length {
                let along = next - travelled;
                let (cx, cy) = (start.0 + cos * along, start.1 + sin * along);
                next += step;
                if cx < -size
                    || cy < -size
                    || cx > f64::from(viewport.width) + size
                    || cy > f64::from(viewport.height) + size
                {
                    continue;
                }
                let (ox, oy) = (cx.round() as i32, cy.round() as i32);
                for y in oy - reach..=oy + reach {
                    for x in ox - reach..=ox + reach {
                        *operations += 1;
                        if *operations > limits.max_pixel_operations {
                            result = Err(RenderError::WorkLimit);
                            return;
                        }
                        let (px, py) = (f64::from(x) + 0.5 - cx, f64::from(y) + 0.5 - cy);
                        // Into the mark's own frame: x along the line, y across it.
                        let (local_x, local_y) = (px * cos + py * sin, -px * sin + py * cos);
                        match pattern_hit(pattern, local_x, local_y, size) {
                            Some(Hit::Stroke) => blend(buffer, viewport.width, x, y, stroke_paint),
                            Some(Hit::Fill) => blend(buffer, viewport.width, x, y, fill_paint),
                            None => {}
                        }
                    }
                }
            }
            travelled += length;
        }
    });
    result
}

fn draw_lines(
    buffer: &mut [u8],
    viewport: Viewport,
    world: Envelope,
    geometry: &Geometry,
    paint: ([u8; 3], u8),
    limits: RasterLimits,
    operations: &mut u64,
) -> Result<(), RenderError> {
    let mut result = Ok(());
    visit_geometry_lines(geometry, &mut |line| {
        if result.is_err() {
            return;
        }
        for pair in line.windows(2) {
            let segment = clip_segment(
                project_unclipped(&pair[0], viewport, world),
                project_unclipped(&pair[1], viewport, world),
                viewport,
            );
            if let Some((start, end)) = segment {
                result = bresenham(
                    buffer,
                    viewport.width,
                    start,
                    end,
                    paint,
                    limits,
                    operations,
                );
                if result.is_err() {
                    return;
                }
            }
        }
    });
    result
}

#[allow(clippy::cast_possible_truncation)]
fn clip_segment(
    start: (i32, i32),
    end: (i32, i32),
    viewport: Viewport,
) -> Option<((i32, i32), (i32, i32))> {
    let (x0, y0, x1, y1) = (
        f64::from(start.0),
        f64::from(start.1),
        f64::from(end.0),
        f64::from(end.1),
    );
    let (dx, dy) = (x1 - x0, y1 - y0);
    let mut lower = 0.0_f64;
    let mut upper = 1.0_f64;
    let maximum_x = f64::from(viewport.width - 1);
    let maximum_y = f64::from(viewport.height - 1);
    for (p, q) in [
        (-dx, x0),
        (dx, maximum_x - x0),
        (-dy, y0),
        (dy, maximum_y - y0),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
            continue;
        }
        let ratio = q / p;
        if p < 0.0 {
            lower = lower.max(ratio);
        } else {
            upper = upper.min(ratio);
        }
        if lower > upper {
            return None;
        }
    }
    Some((
        (
            (x0 + lower * dx).round() as i32,
            (y0 + lower * dy).round() as i32,
        ),
        (
            (x0 + upper * dx).round() as i32,
            (y0 + upper * dy).round() as i32,
        ),
    ))
}

#[allow(clippy::cast_possible_truncation)]
fn project(coordinate: &Coordinate, viewport: Viewport, world: Envelope) -> Option<(i32, i32)> {
    if coordinate.x < world.min_x
        || coordinate.x > world.max_x
        || coordinate.y < world.min_y
        || coordinate.y > world.max_y
    {
        return None;
    }
    Some(project_unclipped(coordinate, viewport, world))
}

#[allow(clippy::cast_possible_truncation)]
fn project_unclipped(coordinate: &Coordinate, viewport: Viewport, world: Envelope) -> (i32, i32) {
    let x = ((coordinate.x - world.min_x) / (world.max_x - world.min_x)
        * f64::from(viewport.width - 1))
    .round() as i32;
    let y = ((world.max_y - coordinate.y) / (world.max_y - world.min_y)
        * f64::from(viewport.height - 1))
    .round() as i32;
    (x, y)
}

fn bresenham(
    buffer: &mut [u8],
    width: u32,
    start: (i32, i32),
    end: (i32, i32),
    paint: ([u8; 3], u8),
    limits: RasterLimits,
    operations: &mut u64,
) -> Result<(), RenderError> {
    let (mut x, mut y) = start;
    let dx = (end.0 - x).abs();
    let sx = if x < end.0 { 1 } else { -1 };
    let dy = -(end.1 - y).abs();
    let sy = if y < end.1 { 1 } else { -1 };
    let mut error = dx + dy;
    loop {
        *operations += 1;
        if *operations > limits.max_pixel_operations {
            return Err(RenderError::WorkLimit);
        }
        blend(buffer, width, x, y, paint);
        if (x, y) == end {
            break;
        }
        let twice = 2 * error;
        if twice >= dy {
            error += dy;
            x += sx;
        }
        if twice <= dx {
            error += dx;
            y += sy;
        }
    }
    Ok(())
}

fn blend(buffer: &mut [u8], width: u32, x: i32, y: i32, paint: ([u8; 3], u8)) {
    let (Ok(x), Ok(y)) = (u32::try_from(x), u32::try_from(y)) else {
        return;
    };
    if x >= width {
        return;
    }
    let Some(index) = usize::try_from((u64::from(y) * u64::from(width) + u64::from(x)) * 4).ok()
    else {
        return;
    };
    if index + 3 >= buffer.len() {
        return;
    }
    let alpha = u32::from(paint.1);
    let inverse = 255 - alpha;
    let destination_alpha = u32::from(buffer[index + 3]);
    let alpha_numerator = alpha * 255 + destination_alpha * inverse;
    if alpha_numerator == 0 {
        return;
    }
    for (target, source) in buffer[index..index + 3].iter_mut().zip(paint.0) {
        let numerator =
            u32::from(source) * alpha * 255 + u32::from(*target) * destination_alpha * inverse;
        *target = u8::try_from((numerator + alpha_numerator / 2) / alpha_numerator).unwrap_or(255);
    }
    buffer[index + 3] = u8::try_from((alpha_numerator + 127) / 255).unwrap_or(255);
}

fn visit_geometry_points(geometry: &Geometry, visitor: &mut impl FnMut(&Coordinate)) {
    match geometry {
        Geometry::Point(Some(point)) => visitor(point),
        Geometry::MultiPoint(points) => points.iter().flatten().for_each(visitor),
        Geometry::GeometryCollection(items) => items
            .iter()
            .for_each(|item| visit_geometry_points(item, visitor)),
        _ => {}
    }
}

fn visit_geometry_lines<'a>(geometry: &'a Geometry, visitor: &mut impl FnMut(&'a [Coordinate])) {
    match geometry {
        Geometry::LineString(line) => visitor(line),
        Geometry::Polygon(rings) => rings.iter().for_each(|line| visitor(line)),
        Geometry::MultiLineString(lines) => lines.iter().for_each(|line| visitor(line)),
        Geometry::MultiPolygon(polygons) => {
            polygons.iter().flatten().for_each(|line| visitor(line));
        }
        Geometry::GeometryCollection(items) => items
            .iter()
            .for_each(|item| visit_geometry_lines(item, visitor)),
        _ => {}
    }
}

fn visit_polygons<'a>(geometry: &'a Geometry, visitor: &mut impl FnMut(&'a [Vec<Coordinate>])) {
    match geometry {
        Geometry::Polygon(polygon) => visitor(polygon),
        Geometry::MultiPolygon(polygons) => polygons.iter().for_each(|polygon| visitor(polygon)),
        Geometry::GeometryCollection(items) => {
            for item in items {
                visit_polygons(item, visitor);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use tastegeo_datastore_api::{AttributeDescriptor, DataType, Value};
    use tastegeo_geometry::{Coordinate, Geometry};
    use tastegeo_style::{Rule, Symbolizer};

    #[test]
    fn component_identifier_is_stable() {
        assert_eq!(COMPONENT, "render");
    }

    #[test]
    fn imported_property_labels_resolve_values_without_reinterpreting_literals() {
        let style = tastegeo_style::parse_sld(br"<StyledLayerDescriptor xmlns:ogc='http://www.opengis.net/ogc'><NamedLayer><UserStyle><FeatureTypeStyle><Rule><TextSymbolizer><Label><ogc:PropertyName>class</ogc:PropertyName></Label></TextSymbolizer><TextSymbolizer><Label><ogc:Literal>class</ogc:Literal></Label></TextSymbolizer></Rule></FeatureTypeStyle></UserStyle></NamedLayer></StyledLayerDescriptor>", tastegeo_style::ParseLimits::default()).unwrap();
        let viewport = Viewport {
            width: 32,
            height: 32,
            scale_denominator: 1.0,
        };
        let plan = build_plan(
            &style,
            &schema(),
            [feature("WA")],
            viewport,
            RenderLimits::default(),
        )
        .unwrap();
        assert_eq!(
            plan.commands[0].parameters,
            [StyleParameter::Label("WA".into())]
        );
        assert_eq!(
            plan.commands[1].parameters,
            [StyleParameter::Label("class".into())]
        );
        let mut empty = feature("WA");
        empty.feature.values.insert("class".into(), Value::Null);
        let plan = build_plan(
            &style,
            &schema(),
            [empty],
            viewport,
            RenderLimits::default(),
        )
        .unwrap();
        assert_eq!(plan.commands.len(), 1);
        assert_eq!(
            plan.commands[0].parameters,
            [StyleParameter::Label("class".into())]
        );
    }

    #[test]
    fn transparent_paints_keep_straight_rgb_through_repeated_compositing() {
        let mut buffer = [0; 4];
        blend(&mut buffer, 1, 0, 0, ([255, 0, 0], 128));
        assert_eq!(buffer, [255, 0, 0, 128]);
        blend(&mut buffer, 1, 0, 0, ([0, 0, 255], 128));
        assert_eq!(buffer, [85, 0, 170, 192]);
        blend(&mut buffer, 1, 0, 0, ([0, 255, 0], 0));
        assert_eq!(buffer, [85, 0, 170, 192]);
    }

    #[test]
    fn applies_deterministic_gamma_contrast() {
        let source = Color {
            red: 128,
            green: 64,
            blue: 255,
        };
        assert_eq!(
            apply_raster_contrast(source, Some(RasterContrastEnhancement::Gamma(0.5))).unwrap(),
            Color {
                red: 64,
                green: 16,
                blue: 255,
            }
        );
        assert_eq!(
            apply_raster_contrast(source, Some(RasterContrastEnhancement::Normalize)).unwrap(),
            source
        );
    }

    fn feature(id: &str) -> RenderFeature {
        RenderFeature {
            feature: Feature {
                id: id.into(),
                values: BTreeMap::from([("class".into(), Value::String(id.into()))]),
            },
            geometry: Geometry::Point(Some(Coordinate::xy(1.0, 2.0))),
        }
    }

    fn schema() -> FeatureType {
        FeatureType {
            name: "items".into(),
            attributes: vec![AttributeDescriptor {
                name: "class".into(),
                data_type: DataType::String,
                nullable: false,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            }],
            geometry_attribute: None,
            crs: None,
        }
    }

    #[test]
    fn creates_feature_major_deterministic_commands_for_active_rules() {
        let style = Style {
            name: None,
            rules: vec![Rule {
                name: None,
                min_scale: Some(10.0),
                max_scale: Some(100.0),
                filter: None,
                geometry_dimension: None,
                else_filter: false,
                transformation: None,
                symbolizers: vec![
                    Symbolizer {
                        kind: SymbolizerKind::Polygon,
                        parameters: vec![],
                    },
                    Symbolizer {
                        kind: SymbolizerKind::Text,
                        parameters: vec![],
                    },
                ],
            }],
        };
        let plan = build_plan(
            &style,
            &schema(),
            [feature("a"), feature("b")],
            Viewport {
                width: 256,
                height: 256,
                scale_denominator: 50.0,
            },
            RenderLimits::default(),
        )
        .unwrap();
        assert_eq!(
            plan.commands
                .iter()
                .map(|command| (command.feature_id.as_str(), command.symbolizer))
                .collect::<Vec<_>>(),
            vec![
                ("a", SymbolizerKind::Polygon),
                ("a", SymbolizerKind::Text),
                ("b", SymbolizerKind::Polygon),
                ("b", SymbolizerKind::Text)
            ]
        );
    }

    #[test]
    fn enforces_scale_pixel_and_command_boundaries() {
        let style = Style {
            name: None,
            rules: vec![Rule {
                name: None,
                min_scale: None,
                max_scale: Some(10.0),
                filter: None,
                geometry_dimension: None,
                else_filter: false,
                transformation: None,
                symbolizers: vec![Symbolizer {
                    kind: SymbolizerKind::Point,
                    parameters: vec![],
                }],
            }],
        };
        let inactive = build_plan(
            &style,
            &schema(),
            [feature("a")],
            Viewport {
                width: 1,
                height: 1,
                scale_denominator: 10.0,
            },
            RenderLimits::default(),
        )
        .unwrap();
        assert_eq!(inactive.commands, [] as [DrawCommand; 0]);
        assert_eq!(
            build_plan(
                &style,
                &schema(),
                [],
                Viewport {
                    width: u32::MAX,
                    height: u32::MAX,
                    scale_denominator: 1.0
                },
                RenderLimits::default()
            ),
            Err(RenderError::PixelLimit)
        );
        assert_eq!(
            build_plan(
                &style,
                &schema(),
                [feature("a"), feature("b")],
                Viewport {
                    width: 1,
                    height: 1,
                    scale_denominator: 1.0
                },
                RenderLimits {
                    max_pixels: 1,
                    max_commands: 1
                }
            ),
            Err(RenderError::CommandLimit)
        );
    }

    #[test]
    fn evaluates_rule_filter_before_emitting_commands() {
        let style = Style {
            name: None,
            rules: vec![Rule {
                name: None,
                min_scale: None,
                max_scale: None,
                filter: Some(tastegeo_filter::Expression::Compare {
                    property: "class".into(),
                    operator: tastegeo_filter::ComparisonOperator::Equal,
                    literal: tastegeo_filter::LiteralValue::String("a".into()),
                }),
                geometry_dimension: None,
                else_filter: false,
                transformation: None,
                symbolizers: vec![Symbolizer {
                    kind: SymbolizerKind::Line,
                    parameters: vec![],
                }],
            }],
        };
        let plan = build_plan(
            &style,
            &schema(),
            [feature("a"), feature("b")],
            Viewport {
                width: 1,
                height: 1,
                scale_denominator: 1.0,
            },
            RenderLimits::default(),
        )
        .unwrap();
        assert_eq!(plan.commands.len(), 1);
        assert_eq!(plan.commands[0].feature_id, "a");
    }

    #[test]
    fn rasterizes_with_alpha_and_encodes_deterministic_png() {
        let plan = RenderPlan {
            viewport: Viewport {
                width: 3,
                height: 3,
                scale_denominator: 1.0,
            },
            commands: vec![DrawCommand {
                feature_id: "p".into(),
                geometry: Geometry::Point(Some(Coordinate::xy(5.0, 5.0))),
                symbolizer: SymbolizerKind::Point,
                parameters: vec![
                    StyleParameter::FillColor(Color {
                        red: 255,
                        green: 0,
                        blue: 0,
                    }),
                    StyleParameter::FillOpacity(0.5),
                ],
            }],
        };
        let image = rasterize(
            &plan,
            tastegeo_geometry::Envelope::new(0.0, 0.0, 10.0, 10.0),
            [0, 0, 255, 255],
            RasterLimits::default(),
        )
        .unwrap();
        assert_eq!(&image.rgba[16..20], &[128, 0, 127, 255]);
        let first = encode_png(&image, 4096).unwrap();
        let second = encode_png(&image, 4096).unwrap();
        assert_eq!(first, second);
        assert_eq!(&first[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(encode_png(&image, 8), Err(RenderError::OutputLimit));

        let jpeg_first = encode_jpeg(&image, 90, [255, 255, 255], 4096).unwrap();
        let jpeg_second = encode_jpeg(&image, 90, [255, 255, 255], 4096).unwrap();
        assert_eq!(jpeg_first, jpeg_second);
        assert_eq!(&jpeg_first[..2], &[0xff, 0xd8]);
        assert_eq!(&jpeg_first[jpeg_first.len() - 2..], &[0xff, 0xd9]);
        assert_eq!(
            encode_jpeg(&image, 0, [255; 3], 4096),
            Err(RenderError::InvalidJpeg)
        );
        assert_eq!(
            encode_jpeg(&image, 90, [255; 3], 8),
            Err(RenderError::OutputLimit)
        );
    }

    #[test]
    fn raster_backend_rejects_invalid_bounds_and_pending_raster_symbolizer() {
        let plan = RenderPlan {
            viewport: Viewport {
                width: 1,
                height: 1,
                scale_denominator: 1.0,
            },
            commands: vec![DrawCommand {
                feature_id: "x".into(),
                geometry: Geometry::Point(None),
                symbolizer: SymbolizerKind::Raster,
                parameters: vec![],
            }],
        };
        assert_eq!(
            rasterize(
                &plan,
                tastegeo_geometry::Envelope::new(0.0, 0.0, 0.0, 1.0),
                [0; 4],
                RasterLimits::default()
            ),
            Err(RenderError::InvalidBounds)
        );
        assert_eq!(
            rasterize(
                &plan,
                tastegeo_geometry::Envelope::new(0.0, 0.0, 1.0, 1.0),
                [0; 4],
                RasterLimits::default()
            ),
            Err(RenderError::UnsupportedSymbolizer)
        );
    }

    #[test]
    fn fills_polygon_with_hole_and_enforces_work_limit() {
        let ring =
            |points: &[(f64, f64)]| points.iter().map(|&(x, y)| Coordinate::xy(x, y)).collect();
        let plan = RenderPlan {
            viewport: Viewport {
                width: 5,
                height: 5,
                scale_denominator: 1.0,
            },
            commands: vec![DrawCommand {
                feature_id: "polygon".into(),
                geometry: Geometry::Polygon(vec![
                    ring(&[(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0), (0.0, 0.0)]),
                    ring(&[(1.0, 1.0), (3.0, 1.0), (3.0, 3.0), (1.0, 3.0), (1.0, 1.0)]),
                ]),
                symbolizer: SymbolizerKind::Polygon,
                parameters: vec![StyleParameter::FillColor(Color {
                    red: 255,
                    green: 0,
                    blue: 0,
                })],
            }],
        };
        let world = tastegeo_geometry::Envelope::new(0.0, 0.0, 4.0, 4.0);
        let image = rasterize(&plan, world, [255; 4], RasterLimits::default()).unwrap();
        assert_eq!(
            &image.rgba[(2 * 5 + 2) * 4..(2 * 5 + 2) * 4 + 4],
            &[255, 255, 255, 255]
        );
        assert_eq!(
            rasterize(
                &plan,
                world,
                [255; 4],
                RasterLimits {
                    max_pixel_operations: 1,
                    max_symbol_size: 10,
                    max_labels: 10,
                    antialias: false,
                }
            ),
            Err(RenderError::WorkLimit)
        );
    }

    #[test]
    fn clips_crossing_line_and_counts_line_pixel_work() {
        let plan = RenderPlan {
            viewport: Viewport {
                width: 5,
                height: 1,
                scale_denominator: 1.0,
            },
            commands: vec![DrawCommand {
                feature_id: "line".into(),
                geometry: Geometry::LineString(vec![
                    Coordinate::xy(-1.0, 0.5),
                    Coordinate::xy(5.0, 0.5),
                ]),
                symbolizer: SymbolizerKind::Line,
                parameters: vec![],
            }],
        };
        let world = tastegeo_geometry::Envelope::new(0.0, 0.0, 4.0, 1.0);
        let image = rasterize(&plan, world, [255; 4], RasterLimits::default()).unwrap();
        assert_eq!(
            image
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|pixel| **pixel == [0, 0, 0, 255])
                .count(),
            5
        );
        assert_eq!(
            rasterize(
                &plan,
                world,
                [255; 4],
                RasterLimits {
                    max_pixel_operations: 4,
                    ..RasterLimits::default()
                }
            ),
            Err(RenderError::WorkLimit)
        );
    }

    fn draw(
        geometry: Geometry,
        symbolizer: SymbolizerKind,
        parameters: Vec<StyleParameter>,
        size: u32,
    ) -> RasterImage {
        let plan = RenderPlan {
            viewport: Viewport {
                width: size,
                height: size,
                scale_denominator: 1.0,
            },
            commands: vec![DrawCommand {
                feature_id: "f".into(),
                geometry,
                symbolizer,
                parameters,
            }],
        };
        rasterize(
            &plan,
            tastegeo_geometry::Envelope::new(0.0, 0.0, f64::from(size), f64::from(size)),
            [255; 4],
            RasterLimits::default(),
        )
        .unwrap()
    }

    fn pixel(image: &RasterImage, x: u32, y: u32) -> [u8; 4] {
        let index = usize::try_from((y * image.width + x) * 4).unwrap();
        image.rgba[index..index + 4].try_into().unwrap()
    }

    fn square(size: f64) -> Geometry {
        Geometry::Polygon(vec![vec![
            Coordinate::xy(0.0, 0.0),
            Coordinate::xy(size, 0.0),
            Coordinate::xy(size, size),
            Coordinate::xy(0.0, size),
            Coordinate::xy(0.0, 0.0),
        ]])
    }

    const RED: Color = Color {
        red: 255,
        green: 0,
        blue: 0,
    };
    const BLUE: Color = Color {
        red: 0,
        green: 0,
        blue: 255,
    };

    #[test]
    fn polygons_fill_and_outline_only_what_the_style_asks_for() {
        let inner = Geometry::Polygon(vec![vec![
            Coordinate::xy(4.0, 4.0),
            Coordinate::xy(16.0, 4.0),
            Coordinate::xy(16.0, 16.0),
            Coordinate::xy(4.0, 16.0),
            Coordinate::xy(4.0, 4.0),
        ]]);
        // Stroke only: the inside stays empty.
        let outline = draw(
            inner.clone(),
            SymbolizerKind::Polygon,
            vec![StyleParameter::HasStroke, StyleParameter::StrokeColor(RED)],
            20,
        );
        assert_eq!(pixel(&outline, 10, 10), [255; 4]);
        assert_eq!(pixel(&outline, 4, 10), [255, 0, 0, 255]);
        // A Fill without colour is GeoServer grey, and without Stroke there is no outline.
        let filled = draw(
            inner.clone(),
            SymbolizerKind::Polygon,
            vec![StyleParameter::HasFill],
            20,
        );
        assert_eq!(pixel(&filled, 10, 10), [0x80, 0x80, 0x80, 255]);
        assert_eq!(pixel(&filled, 4, 10), [0x80, 0x80, 0x80, 255]);
        // Nothing asked, nothing drawn.
        let nothing = draw(inner, SymbolizerKind::Polygon, Vec::new(), 20);
        assert!(nothing.rgba.iter().all(|value| *value == 255));
    }

    #[test]
    fn graphic_fill_hatches_polygons_with_the_pattern_mark() {
        let hatch = draw(
            square(32.0),
            SymbolizerKind::Polygon,
            vec![
                StyleParameter::HasFill,
                StyleParameter::GraphicFill(GraphicPattern {
                    mark: Some("shape://slash".into()),
                    size: Some(8.0),
                    stroke: Some(BLUE),
                    ..GraphicPattern::default()
                }),
            ],
            32,
        );
        // Slashes run where (x mod 8) + (y mod 8) = 7; the rest shows the background.
        assert_eq!(pixel(&hatch, 7, 0), [0, 0, 255, 255]);
        assert_eq!(pixel(&hatch, 0, 7), [0, 0, 255, 255]);
        assert_eq!(pixel(&hatch, 15, 8), [0, 0, 255, 255]);
        assert_eq!(pixel(&hatch, 0, 0), [255; 4]);
        assert_eq!(pixel(&hatch, 3, 3), [255; 4]);
        let blue = hatch
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|value| **value == [0, 0, 255, 255])
            .count();
        assert!((100..400).contains(&blue), "{blue}");

        let dots = draw(
            square(32.0),
            SymbolizerKind::Polygon,
            vec![StyleParameter::GraphicFill(GraphicPattern {
                mark: Some("circle".into()),
                size: Some(8.0),
                fill: Some(RED),
                ..GraphicPattern::default()
            })],
            32,
        );
        assert_eq!(pixel(&dots, 4, 4), [255, 0, 0, 255]);
        assert_eq!(pixel(&dots, 0, 0), [255; 4]);
    }

    #[test]
    fn dashed_strokes_keep_gaps_and_phase_across_vertices_and_clipping() {
        let parameters = vec![
            StyleParameter::StrokeColor(RED),
            StyleParameter::StrokeWidth(1.0),
            StyleParameter::StrokeDashArray(vec![4.0, 2.0]),
        ];
        // Start five pixels offscreen; splitting the path must not restart its pattern.
        let line = Geometry::LineString(vec![
            Coordinate::xy(-5.0, 10.5),
            Coordinate::xy(3.0, 10.5),
            Coordinate::xy(20.0, 10.5),
        ]);
        let image = draw(line, SymbolizerKind::Line, parameters.clone(), 20);
        for x in 0..20 {
            let on = (f64::from(x) + 5.5) % 6.0 < 4.0;
            assert_eq!(
                pixel(&image, x, 9),
                if on { [255, 0, 0, 255] } else { [255; 4] },
                "x={x}"
            );
        }
        let unsplit = draw(
            Geometry::LineString(vec![Coordinate::xy(-5.0, 10.5), Coordinate::xy(20.0, 10.5)]),
            SymbolizerKind::Line,
            parameters,
            20,
        );
        assert_eq!(image, unsplit);
    }

    #[test]
    fn antialias_covers_fractional_line_edges_with_a_bounded_budget() {
        let plan = RenderPlan {
            viewport: Viewport {
                width: 20,
                height: 20,
                scale_denominator: 1.0,
            },
            commands: vec![DrawCommand {
                feature_id: "diagonal".into(),
                geometry: Geometry::LineString(vec![
                    Coordinate::xy(2.0, 3.0),
                    Coordinate::xy(18.0, 14.0),
                ]),
                symbolizer: SymbolizerKind::Line,
                parameters: vec![
                    StyleParameter::StrokeColor(RED),
                    StyleParameter::StrokeWidth(1.0),
                ],
            }],
        };
        let bounds = Envelope::new(0.0, 0.0, 20.0, 20.0);
        let limits = RasterLimits {
            antialias: true,
            ..RasterLimits::default()
        };
        let image = rasterize(&plan, bounds, [0; 4], limits).unwrap();
        assert!(
            image
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .any(|pixel| pixel[3] > 0 && pixel[3] < 255)
        );
        let solid = rasterize(&plan, bounds, [0; 4], RasterLimits::default()).unwrap();
        assert!(
            solid
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| pixel[3] == 0 || pixel[3] == 255)
        );
        assert_eq!(
            rasterize(
                &plan,
                bounds,
                [0; 4],
                RasterLimits {
                    max_pixel_operations: 100,
                    ..limits
                }
            ),
            Err(RenderError::WorkLimit)
        );
    }

    #[test]
    fn square_round_and_butt_caps_apply_to_line_and_dash_ends() {
        let line =
            Geometry::LineString(vec![Coordinate::xy(4.0, 10.0), Coordinate::xy(16.0, 10.0)]);
        let image = |cap, dashed| {
            draw(
                line.clone(),
                SymbolizerKind::Line,
                {
                    let mut parameters = vec![
                        StyleParameter::StrokeWidth(4.0),
                        StyleParameter::StrokeColor(RED),
                        StyleParameter::StrokeLineCap(cap),
                    ];
                    if dashed {
                        parameters.push(StyleParameter::StrokeDashArray(vec![4.0, 4.0]));
                    }
                    parameters
                },
                20,
            )
        };
        let square = image(StrokeLineCap::Square, false);
        let round = image(StrokeLineCap::Round, false);
        let butt = image(StrokeLineCap::Butt, false);
        assert_eq!(pixel(&square, 2, 8), [255, 0, 0, 255]);
        assert_eq!(pixel(&round, 2, 8), [255; 4]);
        assert_eq!(pixel(&butt, 2, 9), [255; 4]);
        assert_eq!(pixel(&round, 2, 9), [255, 0, 0, 255]);
        assert_eq!(
            pixel(&image(StrokeLineCap::Square, true), 8, 9),
            [255, 0, 0, 255]
        );
        assert_eq!(pixel(&image(StrokeLineCap::Butt, true), 8, 9), [255; 4]);
    }

    #[test]
    fn imported_boundary_sld_renders_dashes_at_each_scale() {
        let style = tastegeo_style::parse_sld(
            include_bytes!(
                "../../../packaging/sample-data/workspaces/ne/styles/boundary_lines.sld"
            ),
            tastegeo_style::ParseLimits::default(),
        )
        .unwrap();
        for (scale, expected) in [
            (80_000_000.0, vec![2.0, 1.0]),
            (50_000_000.0, vec![3.0, 1.5]),
            (25_000_000.0, vec![4.0, 2.0]),
            (10_000_000.0, vec![6.0, 3.0]),
        ] {
            let mut feature = feature("boundary");
            feature.geometry =
                Geometry::LineString(vec![Coordinate::xy(0.0, 10.5), Coordinate::xy(60.0, 10.5)]);
            let plan = build_plan(
                &style,
                &schema(),
                [feature],
                Viewport {
                    width: 60,
                    height: 20,
                    scale_denominator: scale,
                },
                RenderLimits::default(),
            )
            .unwrap();
            assert_eq!(plan.commands.len(), 1);
            assert!(
                plan.commands[0]
                    .parameters
                    .contains(&StyleParameter::StrokeDashArray(expected.clone()))
            );
            let image = rasterize(
                &plan,
                Envelope::new(0.0, 0.0, 60.0, 20.0),
                [255; 4],
                RasterLimits::default(),
            )
            .unwrap();
            for x in 0..60 {
                let on = (f64::from(x) + 0.5) % expected.iter().sum::<f64>() < expected[0];
                assert_eq!(pixel(&image, x, 9) != [255; 4], on, "scale={scale}, x={x}");
            }
            assert_eq!(
                rasterize(
                    &plan,
                    Envelope::new(0.0, 0.0, 60.0, 20.0),
                    [255; 4],
                    RasterLimits {
                        max_pixel_operations: 1,
                        ..RasterLimits::default()
                    }
                ),
                Err(RenderError::WorkLimit)
            );
        }
    }

    #[test]
    fn dashed_strokes_handle_odd_zero_fractional_and_invalid_arrays() {
        let odd = DashPattern::new(&[2.0, 1.0, 3.0]).unwrap();
        for (distance, on) in [
            (0.5, true),
            (2.5, false),
            (4.5, true),
            (6.5, false),
            (8.5, true),
            (10.5, false),
            (12.5, true),
        ] {
            assert_eq!(odd.painted(distance), on);
        }
        let zero = DashPattern::new(&[0.0, 2.0, 1.5, 0.0]).unwrap();
        assert!(!zero.painted(0.5));
        assert!(zero.painted(2.5));
        for invalid in [
            vec![],
            vec![0.0, 0.0],
            vec![-1.0, 2.0],
            vec![f64::NAN],
            vec![f64::INFINITY],
            vec![f64::MAX],
            vec![1.0; 33],
        ] {
            assert!(DashPattern::new(&invalid).is_err());
        }
    }

    #[test]
    fn dashed_strokes_restart_for_each_component_and_keep_wide_gaps() {
        let image = draw(
            Geometry::MultiLineString(vec![
                vec![Coordinate::xy(0.0, 15.5), Coordinate::xy(5.0, 15.5)],
                vec![Coordinate::xy(0.0, 5.5), Coordinate::xy(20.0, 5.5)],
            ]),
            SymbolizerKind::Line,
            vec![
                StyleParameter::StrokeColor(RED),
                StyleParameter::StrokeWidth(3.0),
                StyleParameter::StrokeDashArray(vec![4.0, 2.0]),
                StyleParameter::StrokeOpacity(0.5),
            ],
            20,
        );
        assert_eq!(pixel(&image, 0, 14), [255, 127, 127, 255]);
        assert_eq!(pixel(&image, 4, 14), [255; 4]);
        assert_eq!(pixel(&image, 6, 14), [255, 127, 127, 255]);
        assert_eq!(pixel(&image, 6, 12), [255; 4]);
    }

    #[test]
    fn strokes_follow_their_width_and_paint_overlaps_once() {
        let line =
            Geometry::LineString(vec![Coordinate::xy(0.0, 10.0), Coordinate::xy(20.0, 10.0)]);
        let wide = draw(
            line.clone(),
            SymbolizerKind::Line,
            vec![
                StyleParameter::StrokeColor(RED),
                StyleParameter::StrokeWidth(5.0),
            ],
            20,
        );
        for y in 8..=11 {
            assert_eq!(pixel(&wide, 10, y), [255, 0, 0, 255], "row {y}");
        }
        assert_eq!(pixel(&wide, 10, 5), [255; 4]);
        assert_eq!(pixel(&wide, 10, 14), [255; 4]);
        // A translucent wide line folding back on itself is painted once where it overlaps.
        let folded = Geometry::LineString(vec![
            Coordinate::xy(2.0, 10.0),
            Coordinate::xy(18.0, 10.0),
            Coordinate::xy(2.0, 10.0),
        ]);
        let translucent = draw(
            folded,
            SymbolizerKind::Line,
            vec![
                StyleParameter::StrokeColor(RED),
                StyleParameter::StrokeWidth(4.0),
                StyleParameter::StrokeOpacity(0.5),
            ],
            20,
        );
        let single = draw(
            line,
            SymbolizerKind::Line,
            vec![
                StyleParameter::StrokeColor(RED),
                StyleParameter::StrokeWidth(4.0),
                StyleParameter::StrokeOpacity(0.5),
            ],
            20,
        );
        assert_eq!(pixel(&translucent, 10, 10), pixel(&single, 10, 10));
    }

    #[test]
    fn graphic_stroke_repeats_marks_along_the_line() {
        let line =
            Geometry::LineString(vec![Coordinate::xy(0.0, 29.5), Coordinate::xy(40.0, 29.5)]);
        let marks = draw(
            line,
            SymbolizerKind::Line,
            vec![
                StyleParameter::HasStroke,
                StyleParameter::GraphicStroke(GraphicPattern {
                    mark: Some("circle".into()),
                    size: Some(4.0),
                    fill: Some(RED),
                    gap: Some(4.0),
                    ..GraphicPattern::default()
                }),
            ],
            40,
        );
        // World y 29.5 is pixel row 10.5 (y grows down). Centres at 2, 10, 18, 26, 34 pixels; nothing halfway.
        for x in [2, 10, 18, 26, 34] {
            assert_eq!(pixel(&marks, x, 10), [255, 0, 0, 255], "mark at {x}");
        }
        for x in [6, 14, 22] {
            assert_eq!(pixel(&marks, x, 10), [255; 4], "gap at {x}");
        }
    }

    #[test]
    fn applies_bounded_well_known_point_marks_and_rejects_unknown_mark() {
        let command = |mark: &str, size: f64| DrawCommand {
            feature_id: "point".into(),
            geometry: Geometry::Point(Some(Coordinate::xy(1.0, 1.0))),
            symbolizer: SymbolizerKind::Point,
            parameters: vec![
                StyleParameter::WellKnownName(mark.into()),
                StyleParameter::Size(size),
            ],
        };
        let mut plan = RenderPlan {
            viewport: Viewport {
                width: 3,
                height: 3,
                scale_denominator: 1.0,
            },
            commands: vec![command("square", 3.0)],
        };
        let image = rasterize(
            &plan,
            tastegeo_geometry::Envelope::new(0.0, 0.0, 2.0, 2.0),
            [255; 4],
            RasterLimits::default(),
        )
        .unwrap();
        assert_eq!(
            image
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|pixel| **pixel == [0x80, 0x80, 0x80, 255])
                .count(),
            9
        );
        for mark in [
            "triangle",
            "star",
            "cross",
            "x",
            "${if_then_else(true,'star','circle')}",
        ] {
            plan.commands[0] = command(mark, 3.0);
            let marked = rasterize(
                &plan,
                tastegeo_geometry::Envelope::new(0.0, 0.0, 2.0, 2.0),
                [0; 4],
                RasterLimits::default(),
            )
            .unwrap();
            assert!(
                marked
                    .rgba
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|pixel| pixel[3] != 0)
            );
        }
        plan.commands[0] = command("unknown", 3.0);
        assert_eq!(
            rasterize(
                &plan,
                tastegeo_geometry::Envelope::new(0.0, 0.0, 2.0, 2.0),
                [0; 4],
                RasterLimits::default()
            ),
            Err(RenderError::InvalidMark)
        );
    }

    #[test]
    fn places_labels_deterministically_and_rejects_collisions() {
        let label = |id: &str, x: f64, text: &str| DrawCommand {
            feature_id: id.into(),
            geometry: Geometry::Point(Some(Coordinate::xy(x, 5.0))),
            symbolizer: SymbolizerKind::Text,
            parameters: vec![StyleParameter::Label(text.into())],
        };
        let plan = RenderPlan {
            viewport: Viewport {
                width: 101,
                height: 101,
                scale_denominator: 1.0,
            },
            commands: vec![
                label("first", 5.0, "road"),
                label("collision", 5.1, "road"),
                label("second", 9.0, "B"),
            ],
        };
        let metrics = LabelMetrics {
            glyph_width: 6,
            glyph_height: 10,
            max_labels: 10,
        };
        let placed = place_labels(
            &plan,
            tastegeo_geometry::Envelope::new(0.0, 0.0, 10.0, 10.0),
            metrics,
        )
        .unwrap();
        assert_eq!(
            placed
                .iter()
                .map(|label| label.feature_id.as_str())
                .collect::<Vec<_>>(),
            vec!["first", "second"]
        );
        let image = rasterize(
            &plan,
            tastegeo_geometry::Envelope::new(0.0, 0.0, 10.0, 10.0),
            [255; 4],
            RasterLimits::default(),
        )
        .unwrap();
        assert!(image.rgba.as_chunks::<4>().0.contains(&[0, 0, 0, 255]));
        assert_eq!(
            place_labels(
                &plan,
                tastegeo_geometry::Envelope::new(0.0, 0.0, 10.0, 10.0),
                LabelMetrics {
                    max_labels: 1,
                    ..metrics
                }
            ),
            Err(RenderError::WorkLimit)
        );
        let unsupported = RenderPlan {
            viewport: plan.viewport,
            commands: vec![label("unicode", 5.0, "한")],
        };
        assert_eq!(
            rasterize(
                &unsupported,
                tastegeo_geometry::Envelope::new(0.0, 0.0, 10.0, 10.0),
                [255; 4],
                RasterLimits::default(),
            ),
            Err(RenderError::InvalidLabel)
        );
    }

    #[test]
    fn reprojects_geometry_with_global_coordinate_and_domain_limits() {
        let source = Geometry::Point(Some(Coordinate::xy(127.0, 37.0)));
        let projected = reproject_geometry(
            &source,
            tastegeo_crs::CrsId::Epsg(4326),
            tastegeo_crs::CrsId::Epsg(3857),
            1,
        )
        .unwrap();
        let Geometry::Point(Some(point)) = projected else {
            panic!("point expected");
        };
        assert!((point.x - 14_137_575.0).abs() < 2.0);
        assert!((point.y - 4_439_107.0).abs() < 2.0);
        assert_eq!(
            reproject_geometry(
                &source,
                tastegeo_crs::CrsId::Epsg(4326),
                tastegeo_crs::CrsId::Epsg(3857),
                0
            ),
            Err(RenderError::Reprojection)
        );
        assert_eq!(
            reproject_geometry(
                &Geometry::Point(Some(Coordinate::xy(181.0, 0.0))),
                tastegeo_crs::CrsId::Epsg(4326),
                tastegeo_crs::CrsId::Epsg(3857),
                1
            ),
            Err(RenderError::Reprojection)
        );
    }

    #[test]
    fn map_reprojection_clamps_polar_latitude_but_rejects_invalid_longitude() {
        let polar = Geometry::LineString(vec![
            Coordinate::xy(-10.0, -90.0),
            Coordinate::xy(10.0, -80.0),
        ]);
        let projected = reproject_geometry_for_map(
            &polar,
            tastegeo_crs::CrsId::Epsg(4326),
            tastegeo_crs::CrsId::Epsg(3857),
            2,
        )
        .unwrap();
        let Geometry::LineString(projected) = projected else {
            panic!("line expected");
        };
        assert!((projected[0].y + 20_037_508.342_789_244).abs() < 1.0e-6);
        assert_eq!(
            reproject_geometry_for_map(
                &Geometry::Point(Some(Coordinate::xy(181.0, 90.0))),
                tastegeo_crs::CrsId::Epsg(4326),
                tastegeo_crs::CrsId::Epsg(3857),
                1,
            ),
            Err(RenderError::Reprojection)
        );
    }

    #[test]
    fn simplifies_lines_and_closed_rings_with_bounded_work() {
        let line = Geometry::LineString(vec![
            Coordinate::xy(0.0, 0.0),
            Coordinate::xy(1.0, 0.01),
            Coordinate::xy(2.0, -0.01),
            Coordinate::xy(3.0, 0.0),
        ]);
        let limits = SimplifyLimits {
            max_coordinates: 100,
            max_operations: 1000,
        };
        let simplified = simplify_geometry(&line, 0.1, limits).unwrap();
        assert_eq!(simplified.coordinate_count(), 2);

        let polygon = Geometry::Polygon(vec![vec![
            Coordinate::xy(0.0, 0.0),
            Coordinate::xy(1.0, 0.0),
            Coordinate::xy(2.0, 0.0),
            Coordinate::xy(2.0, 2.0),
            Coordinate::xy(0.0, 2.0),
            Coordinate::xy(0.0, 0.0),
        ]]);
        let simplified = simplify_geometry(&polygon, 0.1, limits).unwrap();
        let Geometry::Polygon(rings) = simplified else {
            panic!("polygon expected");
        };
        assert_eq!(rings[0].first(), rings[0].last());
        assert_eq!(rings[0].len(), 5);
        assert_eq!(
            simplify_geometry(&line, f64::NAN, limits),
            Err(RenderError::Simplification)
        );
        assert_eq!(
            simplify_geometry(
                &line,
                0.1,
                SimplifyLimits {
                    max_operations: 0,
                    ..limits
                }
            ),
            Err(RenderError::Simplification)
        );
    }

    #[test]
    fn retains_valid_original_when_simplification_invalidates_topology() {
        let polygon = Geometry::Polygon(vec![
            vec![
                Coordinate::xy(0.0, 0.0),
                Coordinate::xy(10.0, 0.0),
                Coordinate::xy(10.0, 10.0),
                Coordinate::xy(20.0, 10.0),
                Coordinate::xy(20.0, 20.0),
                Coordinate::xy(10.0, 20.0),
                Coordinate::xy(10.0, 30.0),
                Coordinate::xy(0.0, 30.0),
                Coordinate::xy(0.0, 0.0),
            ],
            vec![
                Coordinate::xy(12.0, 12.0),
                Coordinate::xy(18.0, 12.0),
                Coordinate::xy(18.0, 18.0),
                Coordinate::xy(12.0, 18.0),
                Coordinate::xy(12.0, 12.0),
            ],
        ]);
        let limits = SimplifyLimits {
            max_coordinates: 100,
            max_operations: 10_000,
        };
        polygon.validate(GeometryLimits::default()).unwrap();

        assert_eq!(simplify_geometry(&polygon, 15.0, limits), Ok(polygon));

        let invalid_topology = Geometry::Polygon(vec![vec![
            Coordinate::xy(0.0, 0.0),
            Coordinate::xy(10.0, 10.0),
            Coordinate::xy(0.0, 10.0),
            Coordinate::xy(10.0, 0.0),
            Coordinate::xy(0.0, 0.0),
        ]]);
        assert!(
            invalid_topology
                .validate(GeometryLimits::default())
                .is_err()
        );
        simplify_geometry(&invalid_topology, 1.0, limits)
            .unwrap()
            .validate_structure(GeometryLimits::default())
            .unwrap();
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn renders_bounded_raster_gray_rgb_colormap_and_nodata() {
        use tastegeo_datastore_api::{RasterBand, ResamplingMethod};

        let schema = CoverageSchema {
            name: "coverage".into(),
            crs: tastegeo_crs::CrsId::Epsg(4326),
            envelope: Envelope::new(0.0, 0.0, 2.0, 1.0),
            width: 2,
            height: 1,
            bands: vec![
                RasterBand {
                    name: "red".into(),
                    data_type: RasterDataType::UInt8,
                    no_data: Some(255.0),
                },
                RasterBand {
                    name: "green".into(),
                    data_type: RasterDataType::UInt8,
                    no_data: None,
                },
                RasterBand {
                    name: "blue".into(),
                    data_type: RasterDataType::UInt8,
                    no_data: None,
                },
            ],
        };
        let query = RasterQuery {
            coverage_name: "coverage".into(),
            envelope: schema.envelope,
            crs: schema.crs,
            width: 2,
            height: 1,
            bands: vec![0, 1, 2],
            resampling: ResamplingMethod::Nearest,
        };
        let chunks = [
            RasterChunk {
                x: 0,
                y: 0,
                width: 2,
                height: 1,
                band: 0,
                data_type: RasterDataType::UInt8,
                data: vec![0, 255],
            },
            RasterChunk {
                x: 0,
                y: 0,
                width: 2,
                height: 1,
                band: 1,
                data_type: RasterDataType::UInt8,
                data: vec![64, 64],
            },
            RasterChunk {
                x: 0,
                y: 0,
                width: 2,
                height: 1,
                band: 2,
                data_type: RasterDataType::UInt8,
                data: vec![128, 128],
            },
        ];
        let rgb = render_raster_chunks(
            &schema,
            &query,
            &chunks,
            &RasterColorModel::Rgb {
                red: 0,
                green: 1,
                blue: 2,
            },
            0.5,
            6,
        )
        .unwrap();
        assert_eq!(&rgb.rgba[..4], &[0, 64, 128, 128]);
        assert_eq!(&rgb.rgba[4..], &[0, 0, 0, 0]);

        let gray = render_raster_chunks(
            &schema,
            &query,
            &chunks[..1],
            &RasterColorModel::Gray {
                band: 0,
                minimum: 0.0,
                maximum: 255.0,
            },
            1.0,
            2,
        )
        .unwrap();
        assert_eq!(&gray.rgba[..4], &[0, 0, 0, 255]);
        assert_eq!(&gray.rgba[4..], &[0, 0, 0, 0]);

        let sparse = render_raster_chunks(
            &schema,
            &query,
            &[RasterChunk {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
                band: 0,
                data_type: RasterDataType::UInt8,
                data: vec![64],
            }],
            &RasterColorModel::Gray {
                band: 0,
                minimum: 0.0,
                maximum: 255.0,
            },
            1.0,
            2,
        )
        .unwrap();
        assert_eq!(&sparse.rgba[..4], &[64, 64, 64, 255]);
        assert_eq!(&sparse.rgba[4..], &[0, 0, 0, 0]);

        let normalized_chunk = RasterChunk {
            data: vec![64, 192],
            ..chunks[1].clone()
        };
        let normalized = render_raster_chunks_with_contrast(
            &schema,
            &query,
            &[normalized_chunk],
            &RasterColorModel::Gray {
                band: 1,
                minimum: 0.0,
                maximum: 255.0,
            },
            1.0,
            Some(RasterContrastEnhancement::Normalize),
            4,
        )
        .unwrap();
        assert_eq!(normalized.rgba, vec![0, 0, 0, 255, 255, 255, 255, 255]);
        assert_eq!(
            render_raster_chunks_with_contrast(
                &schema,
                &query,
                &[chunks[1].clone()],
                &RasterColorModel::Gray {
                    band: 1,
                    minimum: 0.0,
                    maximum: 255.0,
                },
                1.0,
                Some(RasterContrastEnhancement::Normalize),
                4,
            ),
            Err(RenderError::InvalidRaster)
        );

        let mapped = render_raster_chunks(
            &schema,
            &query,
            &chunks[..1],
            &RasterColorModel::ColorMap {
                band: 0,
                entries: vec![
                    ColorMapEntry {
                        quantity: 0.0,
                        color: Color {
                            red: 1,
                            green: 2,
                            blue: 3,
                        },
                        opacity: 1.0,
                    },
                    ColorMapEntry {
                        quantity: 100.0,
                        color: Color {
                            red: 4,
                            green: 5,
                            blue: 6,
                        },
                        opacity: 0.5,
                    },
                ],
            },
            1.0,
            2,
        )
        .unwrap();
        assert_eq!(&mapped.rgba[..4], &[1, 2, 3, 255]);
        assert_eq!(
            interpolate_color_map(
                &[
                    ColorMapEntry {
                        quantity: 0.0,
                        color: Color {
                            red: 0,
                            green: 10,
                            blue: 20,
                        },
                        opacity: 0.0,
                    },
                    ColorMapEntry {
                        quantity: 100.0,
                        color: Color {
                            red: 100,
                            green: 110,
                            blue: 120,
                        },
                        opacity: 1.0,
                    },
                ],
                25.0,
            ),
            Ok((
                Color {
                    red: 25,
                    green: 35,
                    blue: 45,
                },
                0.25,
            ))
        );
        assert_eq!(
            render_raster_chunks(
                &schema,
                &query,
                &chunks,
                &RasterColorModel::Rgb {
                    red: 0,
                    green: 1,
                    blue: 2
                },
                1.0,
                5,
            ),
            Err(RenderError::WorkLimit)
        );
    }

    #[test]
    fn composites_rgba_layers_in_order_with_bounded_work() {
        let mut canvas = RasterImage {
            width: 2,
            height: 1,
            rgba: vec![0, 0, 255, 255, 0, 0, 0, 0],
        };
        let overlay = RasterImage {
            width: 2,
            height: 1,
            rgba: vec![255, 0, 0, 128, 0, 255, 0, 255],
        };
        composite_image(&mut canvas, &overlay, 2).unwrap();
        assert_eq!(canvas.rgba, vec![128, 0, 127, 255, 0, 255, 0, 255]);
        assert_eq!(
            composite_image(&mut canvas, &overlay, 1),
            Err(RenderError::WorkLimit)
        );
        let mismatched = RasterImage {
            width: 1,
            height: 1,
            rgba: vec![0; 4],
        };
        assert_eq!(
            composite_image(&mut canvas, &mismatched, 2),
            Err(RenderError::InvalidRaster)
        );
    }
}
