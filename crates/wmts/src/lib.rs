#![doc = "Bounded WMTS 1.0 protocol models and capabilities serialization."]
#![forbid(unsafe_code)]

use std::fmt::Write as _;

use ogc_common::{RequestContext, Service, ServiceProvider, Version};

/// Stable internal identifier used by workspace wiring.
pub const COMPONENT: &str = "wmts";

const MAX_TEXT_BYTES: usize = 4096;
const MAX_LAYERS: usize = 10_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceMetadata {
    pub title: String,
    pub abstract_text: String,
    pub keywords: Vec<String>,
    pub online_resource: String,
    pub provider: Option<ServiceProvider>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayerSummary {
    pub identifier: String,
    pub title: String,
    pub abstract_text: Option<String>,
    pub default_style: String,
    pub styles: Vec<String>,
    pub queryable: bool,
    pub geographic_bounds: Option<TileBounds>,
    pub web_mercator_bounds: Option<TileBounds>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TileBounds {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Capabilities {
    pub service: ServiceMetadata,
    pub layers: Vec<LayerSummary>,
    pub get_tile: bool,
    pub get_feature_info: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapabilitiesError;

#[derive(Debug, Clone, PartialEq)]
pub struct GetTilePlan {
    pub layer: String,
    pub style: String,
    pub matrix_set: String,
    pub matrix: String,
    pub level: u8,
    pub row: u32,
    pub column: u32,
    pub format: String,
    pub bbox: (f64, f64, f64, f64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GetTileError {
    InvalidRequest,
    MissingParameter(&'static str),
    InvalidParameter(&'static str),
    LayerNotDefined,
    TileOutOfRange(&'static str),
}

#[derive(Debug, Clone, PartialEq)]
pub struct GetFeatureInfoPlan {
    pub tile: GetTilePlan,
    pub pixel_x: u32,
    pub pixel_y: u32,
    pub info_format: String,
    pub feature_count: Option<u32>,
    pub buffer: Option<u32>,
}

/// Plans the bounded GeoServer/GWC Web Mercator KVP tile profile.
///
/// Accepted matrices use `EPSG:900913:<level>` with levels 0 through 30,
/// 256-pixel PNG or JPEG tiles, and the default style. The resulting BBOX is suitable
/// for the shared WMS 1.3 rendering pipeline.
///
/// # Errors
/// Returns a stable error for unsupported versions, duplicate/missing parameters,
/// unknown layers, formats/styles, or out-of-range matrix coordinates.
pub fn plan_get_tile(
    context: &RequestContext,
    layers: &[LayerSummary],
) -> Result<GetTilePlan, GetTileError> {
    plan_tile(context, layers, "GetTile")
}

fn plan_tile(
    context: &RequestContext,
    layers: &[LayerSummary],
    operation: &str,
) -> Result<GetTilePlan, GetTileError> {
    const WMTS_100: Version = Version {
        major: 1,
        minor: 0,
        patch: 0,
    };
    if context.service != Service::Wmts
        || !context.operation.eq_ignore_ascii_case(operation)
        || context.version != Some(WMTS_100)
    {
        return Err(GetTileError::InvalidRequest);
    }
    let layer = one(context, "LAYER")?;
    let selected_layer = layers
        .iter()
        .find(|candidate| candidate.identifier == layer)
        .ok_or(GetTileError::LayerNotDefined)?;
    let requested_style = one(context, "STYLE")?;
    let style = if requested_style.is_empty()
        || style_matches(requested_style, &selected_layer.default_style)
    {
        selected_layer.default_style.as_str()
    } else {
        selected_layer
            .styles
            .iter()
            .find(|style| style_matches(requested_style, style))
            .map(String::as_str)
            .ok_or(GetTileError::InvalidParameter("STYLE"))?
    };
    let format = one(context, "FORMAT")?;
    let format = if format.eq_ignore_ascii_case("image/png") {
        "image/png"
    } else if format.eq_ignore_ascii_case("image/jpeg") {
        "image/jpeg"
    } else {
        return Err(GetTileError::InvalidParameter("FORMAT"));
    };
    let matrix_set = one(context, "TILEMATRIXSET")?;
    if !matrix_set.eq_ignore_ascii_case("EPSG:900913") {
        return Err(GetTileError::InvalidParameter("TILEMATRIXSET"));
    }
    let matrix = one(context, "TILEMATRIX")?;
    let Some(level) = matrix.strip_prefix("EPSG:900913:") else {
        return Err(GetTileError::InvalidParameter("TILEMATRIX"));
    };
    let level = level
        .parse::<u8>()
        .ok()
        .filter(|level| *level <= 30)
        .ok_or(GetTileError::InvalidParameter("TILEMATRIX"))?;
    let row = parse_u32(one(context, "TILEROW")?, "TILEROW")?;
    let column = parse_u32(one(context, "TILECOL")?, "TILECOL")?;
    let matrix_width = 1_u32
        .checked_shl(u32::from(level))
        .ok_or(GetTileError::TileOutOfRange("TILEMATRIX"))?;
    if row >= matrix_width {
        return Err(GetTileError::TileOutOfRange("TILEROW"));
    }
    if column >= matrix_width {
        return Err(GetTileError::TileOutOfRange("TILECOL"));
    }
    if let Some(bounds) = selected_layer.web_mercator_bounds {
        let limits = tile_limits(bounds, level).ok_or(GetTileError::InvalidRequest)?;
        if column < limits.min_column || column > limits.max_column {
            return Err(GetTileError::TileOutOfRange("TILECOL"));
        }
        if row < limits.min_row || row > limits.max_row {
            return Err(GetTileError::TileOutOfRange("TILEROW"));
        }
    }
    let world = 20_037_508.342_789_244_f64;
    let span = (world * 2.0) / f64::from(matrix_width);
    let min_x = -world + f64::from(column) * span;
    let max_x = min_x + span;
    let max_y = world - f64::from(row) * span;
    let min_y = max_y - span;
    Ok(GetTilePlan {
        layer: layer.to_owned(),
        style: style.to_owned(),
        matrix_set: matrix_set.to_owned(),
        matrix: matrix.to_owned(),
        level,
        row,
        column,
        format: format.to_owned(),
        bbox: (min_x, min_y, max_x, max_y),
    })
}

fn style_matches(requested: &str, canonical: &str) -> bool {
    requested.eq_ignore_ascii_case(canonical)
        || canonical
            .rsplit_once(':')
            .is_some_and(|(_, local)| requested.eq_ignore_ascii_case(local))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TileLimits {
    min_row: u32,
    max_row: u32,
    min_column: u32,
    max_column: u32,
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "values are finite integer-valued coordinates clamped to 0..=2^30-1 before conversion"
)]
fn tile_limits(bounds: TileBounds, level: u8) -> Option<TileLimits> {
    let world = 20_037_508.342_789_244_f64;
    if level > 30
        || ![bounds.min_x, bounds.min_y, bounds.max_x, bounds.max_y]
            .into_iter()
            .all(f64::is_finite)
        || bounds.min_x >= bounds.max_x
        || bounds.min_y >= bounds.max_y
        || bounds.max_x < -world
        || bounds.min_x > world
        || bounds.max_y < -world
        || bounds.min_y > world
    {
        return None;
    }
    let width = 1_u32.checked_shl(u32::from(level))?;
    let span = (world * 2.0) / f64::from(width);
    let last = f64::from(width - 1);
    let min_column = ((bounds.min_x.max(-world) + world) / span)
        .floor()
        .clamp(0.0, last) as u32;
    let max_column =
        (((bounds.max_x.min(world) + world) / span).ceil() - 1.0).clamp(0.0, last) as u32;
    let min_row = ((world - bounds.max_y.min(world)) / span)
        .floor()
        .clamp(0.0, last) as u32;
    let max_row =
        (((world - bounds.min_y.max(-world)) / span).ceil() - 1.0).clamp(0.0, last) as u32;
    Some(TileLimits {
        min_row,
        max_row,
        min_column,
        max_column,
    })
}

/// Plans a WMTS feature-info request over the bounded Web Mercator tile profile.
///
/// # Errors
/// Returns a stable error for non-queryable layers, invalid pixels/formats/counts, or tile errors.
pub fn plan_get_feature_info(
    context: &RequestContext,
    layers: &[LayerSummary],
) -> Result<GetFeatureInfoPlan, GetTileError> {
    let tile = plan_tile(context, layers, "GetFeatureInfo")?;
    if !layers
        .iter()
        .any(|layer| layer.identifier == tile.layer && layer.queryable)
    {
        return Err(GetTileError::LayerNotDefined);
    }
    let pixel_x = parse_u32(one(context, "I")?, "I")?;
    let pixel_y = parse_u32(one(context, "J")?, "J")?;
    if pixel_x >= 256 || pixel_y >= 256 {
        return Err(GetTileError::InvalidParameter("I/J"));
    }
    let info_format = one(context, "INFOFORMAT")?.to_ascii_lowercase();
    if !matches!(
        info_format.as_str(),
        "text/plain"
            | "text/html"
            | "application/json"
            | "application/geo+json"
            | "application/vnd.ogc.gml"
            | "application/gml+xml"
            | "application/vnd.ogc.gml/3.1.1"
            | "text/xml"
    ) {
        return Err(GetTileError::InvalidParameter("INFOFORMAT"));
    }
    let feature_count = match context.parameters.values("FEATURE_COUNT") {
        [] => None,
        [value] => {
            let count = parse_u32(value, "FEATURE_COUNT")?;
            if count == 0 {
                return Err(GetTileError::InvalidParameter("FEATURE_COUNT"));
            }
            Some(count)
        }
        _ => return Err(GetTileError::InvalidParameter("FEATURE_COUNT")),
    };
    let buffer = match context.parameters.values("BUFFER") {
        [] => None,
        [value] => {
            let buffer = parse_u32(value, "BUFFER")?;
            if buffer > 16 {
                return Err(GetTileError::InvalidParameter("BUFFER"));
            }
            Some(buffer)
        }
        _ => return Err(GetTileError::InvalidParameter("BUFFER")),
    };
    Ok(GetFeatureInfoPlan {
        tile,
        pixel_x,
        pixel_y,
        info_format,
        feature_count,
        buffer,
    })
}

impl GetTilePlan {
    /// Builds the internal WMS `GetMap` query without concatenating untrusted values.
    #[must_use]
    pub fn wms_query(&self) -> String {
        form_urlencoded::Serializer::new(String::new())
            .append_pair("SERVICE", "WMS")
            .append_pair("REQUEST", "GetMap")
            .append_pair("VERSION", "1.3.0")
            .append_pair("LAYERS", &self.layer)
            .append_pair("STYLES", "")
            .append_pair("CRS", "EPSG:3857")
            .append_pair(
                "BBOX",
                &format!(
                    "{},{},{},{}",
                    self.bbox.0, self.bbox.1, self.bbox.2, self.bbox.3
                ),
            )
            .append_pair("WIDTH", "256")
            .append_pair("HEIGHT", "256")
            .append_pair("FORMAT", &self.format)
            .append_pair(
                "TRANSPARENT",
                if self.format == "image/png" {
                    "true"
                } else {
                    "false"
                },
            )
            .finish()
    }
}

impl GetFeatureInfoPlan {
    /// Builds the internal WMS 1.3 `GetFeatureInfo` query using encoded parameters.
    #[must_use]
    pub fn wms_query(&self) -> String {
        let mut serializer = form_urlencoded::Serializer::new(String::new());
        serializer
            .append_pair("SERVICE", "WMS")
            .append_pair("REQUEST", "GetFeatureInfo")
            .append_pair("VERSION", "1.3.0")
            .append_pair("LAYERS", &self.tile.layer)
            .append_pair("STYLES", "")
            .append_pair("QUERY_LAYERS", &self.tile.layer)
            .append_pair("CRS", "EPSG:3857")
            .append_pair(
                "BBOX",
                &format!(
                    "{},{},{},{}",
                    self.tile.bbox.0, self.tile.bbox.1, self.tile.bbox.2, self.tile.bbox.3
                ),
            )
            .append_pair("WIDTH", "256")
            .append_pair("HEIGHT", "256")
            .append_pair("FORMAT", &self.tile.format)
            .append_pair("INFO_FORMAT", &self.info_format)
            .append_pair("I", &self.pixel_x.to_string())
            .append_pair("J", &self.pixel_y.to_string());
        if let Some(count) = self.feature_count {
            serializer.append_pair("FEATURE_COUNT", &count.to_string());
        }
        if let Some(buffer) = self.buffer {
            serializer.append_pair("BUFFER", &buffer.to_string());
        }
        serializer.finish()
    }
}

fn one<'a>(context: &'a RequestContext, name: &'static str) -> Result<&'a str, GetTileError> {
    match context.parameters.values(name) {
        [value] => Ok(value),
        [] => Err(GetTileError::MissingParameter(name)),
        _ => Err(GetTileError::InvalidParameter(name)),
    }
}

fn parse_u32(value: &str, locator: &'static str) -> Result<u32, GetTileError> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(GetTileError::InvalidParameter(locator));
    }
    value
        .parse()
        .map_err(|_| GetTileError::InvalidParameter(locator))
}

impl Capabilities {
    /// Serializes the implemented WMTS 1.0 capabilities profile.
    ///
    /// # Errors
    /// Returns an error for empty, oversized, duplicate, or XML-invalid catalog text.
    pub fn to_xml(&self) -> Result<String, CapabilitiesError> {
        validate_capabilities(self)?;
        let endpoint = xml(&kvp_endpoint(&self.service.online_resource));
        let rest_endpoint = rest_endpoint(&self.service.online_resource);
        let legend_endpoint = wms_endpoint(&self.service.online_resource);
        let mut output = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Capabilities xmlns=\"http://www.opengis.net/wmts/1.0\" xmlns:ows=\"http://www.opengis.net/ows/1.1\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xmlns:gml=\"http://www.opengis.net/gml\" xsi:schemaLocation=\"http://www.opengis.net/wmts/1.0 http://schemas.opengis.net/wmts/1.0/wmtsGetCapabilities_response.xsd\" version=\"1.0.0\"><ows:ServiceIdentification><ows:Title>{}</ows:Title><ows:Abstract>{}</ows:Abstract><ows:ServiceType>OGC WMTS</ows:ServiceType><ows:ServiceTypeVersion>1.0.0</ows:ServiceTypeVersion><ows:Fees>NONE</ows:Fees><ows:AccessConstraints>NONE</ows:AccessConstraints></ows:ServiceIdentification><ows:OperationsMetadata><ows:Operation name=\"GetCapabilities\"><ows:DCP><ows:HTTP><ows:Get xlink:href=\"{endpoint}\"><ows:Constraint name=\"GetEncoding\"><ows:AllowedValues><ows:Value>KVP</ows:Value></ows:AllowedValues></ows:Constraint></ows:Get></ows:HTTP></ows:DCP></ows:Operation></ows:OperationsMetadata><Contents>",
            xml(&self.service.title),
            xml(&self.service.abstract_text),
        );
        write_service_provider(&mut output, self.service.provider.as_ref(), &endpoint);
        write_service_keywords(&mut output, &self.service.keywords)?;
        if self.get_tile {
            let operation = format!(
                "<ows:Operation name=\"GetTile\"><ows:DCP><ows:HTTP><ows:Get xlink:href=\"{endpoint}\"><ows:Constraint name=\"GetEncoding\"><ows:AllowedValues><ows:Value>KVP</ows:Value></ows:AllowedValues></ows:Constraint></ows:Get></ows:HTTP></ows:DCP></ows:Operation>"
            );
            output = output.replacen(
                "</ows:OperationsMetadata>",
                &format!("{operation}</ows:OperationsMetadata>"),
                1,
            );
        }
        if self.get_feature_info {
            let operation = format!(
                "<ows:Operation name=\"GetFeatureInfo\"><ows:DCP><ows:HTTP><ows:Get xlink:href=\"{endpoint}\"><ows:Constraint name=\"GetEncoding\"><ows:AllowedValues><ows:Value>KVP</ows:Value></ows:AllowedValues></ows:Constraint></ows:Get></ows:HTTP></ows:DCP></ows:Operation>"
            );
            output = output.replacen(
                "</ows:OperationsMetadata>",
                &format!("{operation}</ows:OperationsMetadata>"),
                1,
            );
        }
        let tile_profile = self.get_tile || self.get_feature_info;
        write_layers(
            &mut output,
            &self.layers,
            tile_profile,
            self.get_feature_info,
            &rest_endpoint,
            &legend_endpoint,
        )?;
        if tile_profile {
            output.push_str("<TileMatrixSet><ows:Identifier>EPSG:900913</ows:Identifier><ows:SupportedCRS>urn:ogc:def:crs:EPSG::3857</ows:SupportedCRS>");
            for level in 0_u8..=30 {
                let width = 1_u32 << level;
                let scale = 559_082_264.028_717_8_f64 / f64::from(width);
                write!(output, "<TileMatrix><ows:Identifier>EPSG:900913:{level}</ows:Identifier><ScaleDenominator>{scale}</ScaleDenominator><TopLeftCorner>-20037508.342789244 20037508.342789244</TopLeftCorner><TileWidth>256</TileWidth><TileHeight>256</TileHeight><MatrixWidth>{width}</MatrixWidth><MatrixHeight>{width}</MatrixHeight></TileMatrix>").expect("writing to a String cannot fail");
            }
            output.push_str("</TileMatrixSet>");
        }
        output.push_str("</Contents></Capabilities>");
        Ok(output)
    }
}

fn validate_capabilities(capabilities: &Capabilities) -> Result<(), CapabilitiesError> {
    validate_text(&capabilities.service.title)?;
    validate_text(&capabilities.service.abstract_text)?;
    if capabilities.service.keywords.len() > 64 {
        return Err(CapabilitiesError);
    }
    for keyword in &capabilities.service.keywords {
        validate_text(keyword)?;
    }
    validate_text(&capabilities.service.online_resource)?;
    if let Some(provider) = &capabilities.service.provider {
        validate_provider(provider)?;
    }
    if capabilities.layers.len() > MAX_LAYERS {
        return Err(CapabilitiesError);
    }
    let mut identifiers = std::collections::BTreeSet::new();
    for layer in &capabilities.layers {
        validate_text(&layer.identifier)?;
        validate_text(&layer.title)?;
        validate_text(&layer.default_style)?;
        if layer.styles.is_empty() || layer.styles.len() > 64 {
            return Err(CapabilitiesError);
        }
        let mut style_identifiers = std::collections::BTreeSet::new();
        for style in &layer.styles {
            validate_text(style)?;
            if !style_identifiers.insert(style.as_str()) {
                return Err(CapabilitiesError);
            }
        }
        if !style_identifiers.contains(layer.default_style.as_str()) {
            return Err(CapabilitiesError);
        }
        if let Some(abstract_text) = &layer.abstract_text {
            validate_text(abstract_text)?;
        }
        if !identifiers.insert(layer.identifier.as_str())
            || layer
                .web_mercator_bounds
                .is_some_and(|bounds| tile_limits(bounds, 0).is_none())
            || layer
                .geographic_bounds
                .is_some_and(|bounds| !valid_bounds(bounds))
        {
            return Err(CapabilitiesError);
        }
    }
    Ok(())
}

fn write_service_keywords(
    output: &mut String,
    keywords: &[String],
) -> Result<(), CapabilitiesError> {
    if keywords.is_empty() {
        return Ok(());
    }
    let mut fragment = String::from("<ows:Keywords>");
    for keyword in keywords {
        write!(fragment, "<ows:Keyword>{}</ows:Keyword>", xml(keyword))
            .expect("writing to a String cannot fail");
    }
    fragment.push_str("</ows:Keywords>");
    let service_type = output.find("<ows:ServiceType>").ok_or(CapabilitiesError)?;
    output.insert_str(service_type, &fragment);
    Ok(())
}

fn write_layers(
    output: &mut String,
    layers: &[LayerSummary],
    tile_profile: bool,
    get_feature_info: bool,
    rest_endpoint: &str,
    legend_endpoint: &str,
) -> Result<(), CapabilitiesError> {
    for layer in layers {
        let matrix_link = matrix_set_link(layer.web_mercator_bounds, tile_profile)?;
        write!(
            output,
            "<Layer><ows:Title>{}</ows:Title>",
            xml(&layer.title)
        )
        .expect("writing to a String cannot fail");
        if let Some(abstract_text) = &layer.abstract_text {
            write!(
                output,
                "<ows:Abstract>{}</ows:Abstract>",
                xml(abstract_text)
            )
            .expect("writing to a String cannot fail");
        }
        if let Some(bounds) = layer.geographic_bounds {
            write!(output, "<ows:WGS84BoundingBox><ows:LowerCorner>{} {}</ows:LowerCorner><ows:UpperCorner>{} {}</ows:UpperCorner></ows:WGS84BoundingBox>", bounds.min_x, bounds.min_y, bounds.max_x, bounds.max_y)
                .expect("writing to a String cannot fail");
        }
        let info_formats = if layer.queryable && get_feature_info {
            "<InfoFormat>application/json</InfoFormat><InfoFormat>application/vnd.ogc.gml</InfoFormat><InfoFormat>application/vnd.ogc.gml/3.1.1</InfoFormat><InfoFormat>text/html</InfoFormat><InfoFormat>text/plain</InfoFormat><InfoFormat>text/xml</InfoFormat>"
        } else {
            ""
        };
        write!(
            output,
            "<ows:Identifier>{}</ows:Identifier>",
            xml(&layer.identifier)
        )
        .expect("writing to a String cannot fail");
        for style in geoserver_style_order(layer) {
            write_style(
                output,
                &layer.identifier,
                style,
                style == layer.default_style.as_str(),
                legend_endpoint,
            );
        }
        let resource_urls = resource_urls(layer, tile_profile, get_feature_info, rest_endpoint);
        write!(output, "<Format>image/png</Format><Format>image/jpeg</Format>{info_formats}{matrix_link}{resource_urls}</Layer>")
            .expect("writing to a String cannot fail");
    }
    Ok(())
}

fn resource_urls(
    layer: &LayerSummary,
    tile_profile: bool,
    get_feature_info: bool,
    rest_endpoint: &str,
) -> String {
    if !tile_profile {
        return String::new();
    }
    let layer_segment =
        form_urlencoded::byte_serialize(layer.identifier.as_bytes()).collect::<String>();
    let tile_template = format!(
        "{}/{layer_segment}/{{style}}/{{TileMatrixSet}}/{{TileMatrix}}/{{TileRow}}/{{TileCol}}",
        rest_endpoint.trim_end_matches('/')
    );
    let mut output = String::new();
    for format in ["image/png", "image/jpeg"] {
        write!(
            output,
            "<ResourceURL format=\"{format}\" resourceType=\"tile\" template=\"{}?format={format}\"/>",
            xml(&tile_template)
        )
        .expect("writing to a String cannot fail");
    }
    if layer.queryable && get_feature_info {
        let feature_template = format!("{tile_template}/{{J}}/{{I}}");
        for format in [
            "text/plain",
            "text/html",
            "application/json",
            "application/vnd.ogc.gml",
            "text/xml",
            "application/vnd.ogc.gml/3.1.1",
        ] {
            write!(output, "<ResourceURL format=\"{format}\" resourceType=\"FeatureInfo\" template=\"{}?format={format}\"/>", xml(&feature_template))
                .expect("writing to a String cannot fail");
        }
    }
    output
}

fn geoserver_style_order(layer: &LayerSummary) -> Vec<&str> {
    let mut styles = layer
        .styles
        .iter()
        .filter(|style| *style != &layer.default_style)
        .map(String::as_str)
        .collect::<Vec<_>>();
    // GeoWebCache's automatic STYLES filter stores the layer's alternate styles in a
    // Java TreeSet<String>, whose ordering is lexicographic over UTF-16 code units.
    styles.sort_by(|left, right| left.encode_utf16().cmp(right.encode_utf16()));
    styles.push(&layer.default_style);
    styles
}

fn write_style(
    output: &mut String,
    layer: &str,
    style: &str,
    is_default: bool,
    legend_endpoint: &str,
) {
    let mut query = form_urlencoded::Serializer::new(String::new());
    query
        .append_pair("service", "WMS")
        .append_pair("request", "GetLegendGraphic")
        .append_pair("version", "1.1.1")
        .append_pair("format", "image/png")
        .append_pair("width", "20")
        .append_pair("height", "20")
        .append_pair("layer", layer);
    if !is_default {
        query.append_pair("style", style);
    }
    let href = format!(
        "{}?{}",
        legend_endpoint.trim_end_matches('?'),
        query.finish()
    );
    if is_default {
        output.push_str("<Style isDefault=\"true\">");
    } else {
        output.push_str("<Style>");
    }
    write!(output, "<ows:Identifier>{}</ows:Identifier><LegendURL format=\"image/png\" xlink:href=\"{}\" width=\"20\" height=\"20\"/></Style>", xml(style), xml(&href))
        .expect("writing to a String cannot fail");
}

fn matrix_set_link(
    bounds: Option<TileBounds>,
    tile_profile: bool,
) -> Result<String, CapabilitiesError> {
    if !tile_profile {
        return Ok(String::new());
    }
    let Some(bounds) = bounds else {
        return Ok(
            "<TileMatrixSetLink><TileMatrixSet>EPSG:900913</TileMatrixSet></TileMatrixSetLink>"
                .to_owned(),
        );
    };
    let mut limits_xml = String::new();
    for level in 0_u8..=30 {
        let limits = tile_limits(bounds, level).ok_or(CapabilitiesError)?;
        write!(limits_xml, "<TileMatrixLimits><TileMatrix>EPSG:900913:{level}</TileMatrix><MinTileRow>{}</MinTileRow><MaxTileRow>{}</MaxTileRow><MinTileCol>{}</MinTileCol><MaxTileCol>{}</MaxTileCol></TileMatrixLimits>", limits.min_row, limits.max_row, limits.min_column, limits.max_column)
            .expect("writing to a String cannot fail");
    }
    Ok(format!(
        "<TileMatrixSetLink><TileMatrixSet>EPSG:900913</TileMatrixSet><TileMatrixSetLimits>{limits_xml}</TileMatrixSetLimits></TileMatrixSetLink>"
    ))
}

fn valid_bounds(bounds: TileBounds) -> bool {
    bounds.min_x.is_finite()
        && bounds.min_y.is_finite()
        && bounds.max_x.is_finite()
        && bounds.max_y.is_finite()
        && bounds.min_x <= bounds.max_x
        && bounds.min_y <= bounds.max_y
}

fn validate_provider(provider: &ServiceProvider) -> Result<(), CapabilitiesError> {
    for value in [
        &provider.name,
        &provider.individual_name,
        &provider.position_name,
        &provider.city,
        &provider.country,
        &provider.email,
    ] {
        validate_text(value)?;
    }
    Ok(())
}

fn write_service_provider(output: &mut String, provider: Option<&ServiceProvider>, endpoint: &str) {
    let provider_xml = if let Some(provider) = provider {
        format!(
            "<ows:ServiceProvider><ows:ProviderName>{}</ows:ProviderName><ows:ProviderSite xlink:href=\"{}\"/><ows:ServiceContact><ows:IndividualName>{}</ows:IndividualName><ows:PositionName>{}</ows:PositionName><ows:ContactInfo><ows:Address><ows:City>{}</ows:City><ows:Country>{}</ows:Country><ows:ElectronicMailAddress>{}</ows:ElectronicMailAddress></ows:Address></ows:ContactInfo></ows:ServiceContact></ows:ServiceProvider>",
            xml(&provider.name),
            endpoint,
            xml(&provider.individual_name),
            xml(&provider.position_name),
            xml(&provider.city),
            xml(&provider.country),
            xml(&provider.email),
        )
    } else {
        "<ows:ServiceProvider><ows:ProviderName>TasteGeo</ows:ProviderName><ows:ServiceContact/></ows:ServiceProvider>".to_owned()
    };
    output.insert_str(
        output
            .find("<ows:OperationsMetadata>")
            .expect("capabilities template contains operations metadata"),
        &provider_xml,
    );
}

fn kvp_endpoint(base: &str) -> String {
    if base.contains('?') {
        if base.ends_with(['?', '&']) {
            base.to_owned()
        } else {
            format!("{base}&")
        }
    } else {
        format!("{base}?")
    }
}

fn rest_endpoint(base: &str) -> String {
    let base = base.split_once('?').map_or(base, |(path, _)| path);
    if let Some(root) = base.strip_suffix("/ows") {
        return format!("{root}/gwc/service/wmts/rest");
    }
    if let Some(root) = base.strip_suffix("/gwc/service/wmts") {
        return format!("{root}/gwc/service/wmts/rest");
    }
    format!("{}/rest", base.trim_end_matches('/'))
}

fn wms_endpoint(base: &str) -> String {
    let base = base.split_once('?').map_or(base, |(path, _)| path);
    if let Some(root) = base.strip_suffix("/ows") {
        return format!("{root}/wms");
    }
    if let Some(root) = base.strip_suffix("/gwc/service/wmts") {
        return format!("{root}/wms");
    }
    format!("{}/wms", base.trim_end_matches('/'))
}

fn validate_text(value: &str) -> Result<(), CapabilitiesError> {
    if value.is_empty()
        || value.len() > MAX_TEXT_BYTES
        || value
            .chars()
            .any(|character| character < '\u{20}' && !matches!(character, '\t' | '\n' | '\r'))
    {
        Err(CapabilitiesError)
    } else {
        Ok(())
    }
}

fn xml(value: &str) -> String {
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

    fn tile_context(query: &str) -> RequestContext {
        RequestContext::from_query_with_service_hint(
            "tile-1".to_owned(),
            query.as_bytes(),
            Some(Service::Wmts),
        )
        .unwrap()
    }

    fn layer() -> LayerSummary {
        LayerSummary {
            identifier: "demo:roads".to_owned(),
            title: "Roads".to_owned(),
            abstract_text: None,
            default_style: "default".to_owned(),
            styles: vec!["default".to_owned()],
            queryable: true,
            geographic_bounds: None,
            web_mercator_bounds: None,
        }
    }

    fn provider() -> ServiceProvider {
        ServiceProvider {
            name: "OSGeo & Friends".to_owned(),
            individual_name: "Map <Operator>".to_owned(),
            position_name: "Geographer".to_owned(),
            voice: String::new(),
            facsimile: String::new(),
            delivery_point: String::new(),
            city: "Alexandria".to_owned(),
            administrative_area: String::new(),
            postal_code: String::new(),
            country: "Egypt".to_owned(),
            email: "operator@example.invalid".to_owned(),
        }
    }

    #[test]
    fn capabilities_advertise_only_implemented_operation_and_escape_catalog_text() {
        let document = Capabilities {
            service: ServiceMetadata {
                title: "Tiles & maps".to_owned(),
                abstract_text: "Bounded <tiles>".to_owned(),
                keywords: vec!["tiles & maps".to_owned()],
                online_resource: "https://example.invalid/wmts".to_owned(),
                provider: Some(provider()),
            },
            layers: vec![LayerSummary {
                identifier: "demo:roads".to_owned(),
                title: "Roads & paths".to_owned(),
                abstract_text: Some("Public <roads>".to_owned()),
                default_style: "default".to_owned(),
                styles: vec!["alternate".to_owned(), "default".to_owned()],
                queryable: true,
                geographic_bounds: Some(TileBounds {
                    min_x: -1.0,
                    min_y: -2.0,
                    max_x: 3.0,
                    max_y: 4.0,
                }),
                web_mercator_bounds: None,
            }],
            get_tile: false,
            get_feature_info: false,
        }
        .to_xml()
        .unwrap();
        assert!(document.contains("version=\"1.0.0\""));
        assert!(document.contains("xmlns:gml=\"http://www.opengis.net/gml\""));
        assert!(document.contains("xlink:href=\"https://example.invalid/wmts?\""));
        assert_eq!(
            kvp_endpoint("https://example.invalid/wmts?a=1"),
            "https://example.invalid/wmts?a=1&"
        );
        assert_eq!(
            wms_endpoint("https://example.invalid/geoserver/ows?"),
            "https://example.invalid/geoserver/wms"
        );
        assert!(document.contains("Tiles &amp; maps"));
        assert!(document.contains("Roads &amp; paths"));
        assert!(document.contains("<ows:Keyword>tiles &amp; maps</ows:Keyword>"));
        assert!(document.contains("<ows:Abstract>Public &lt;roads&gt;</ows:Abstract>"));
        assert!(document.contains("<ows:WGS84BoundingBox>"));
        assert_eq!(document.matches("<Style").count(), 2);
        assert_eq!(
            document.matches("<LegendURL format=\"image/png\"").count(),
            2
        );
        assert!(document.contains("<Style><ows:Identifier>alternate</ows:Identifier>"));
        assert!(document.contains("&amp;style=alternate"));
        assert!(document.contains("<ows:ProviderName>OSGeo &amp; Friends</ows:ProviderName>"));
        assert!(document.contains("<ows:IndividualName>Map &lt;Operator&gt;</ows:IndividualName>"));
        assert!(
            document.contains("<ows:ProviderSite xlink:href=\"https://example.invalid/wmts?\"/>")
        );
        assert!(document.contains("name=\"GetCapabilities\""));
        assert!(!document.contains("name=\"GetTile\""));
    }

    #[test]
    fn capabilities_match_geowebcache_tree_set_style_order_with_default_last() {
        let mut styled = layer();
        styled.default_style = "demo:default".to_owned();
        styled.styles = vec![
            "demo:zulu".to_owned(),
            "demo:default".to_owned(),
            "demo:alpha".to_owned(),
            "demo:beta".to_owned(),
        ];
        let document = Capabilities {
            service: ServiceMetadata {
                title: "Tiles".to_owned(),
                abstract_text: "WMTS".to_owned(),
                keywords: Vec::new(),
                online_resource: "https://example.invalid/wmts".to_owned(),
                provider: None,
            },
            layers: vec![styled],
            get_tile: false,
            get_feature_info: false,
        }
        .to_xml()
        .unwrap();
        let alpha = document.find("demo:alpha</ows:Identifier>").unwrap();
        let beta = document.find("demo:beta</ows:Identifier>").unwrap();
        let zulu = document.find("demo:zulu</ows:Identifier>").unwrap();
        let default = document.find("demo:default</ows:Identifier>").unwrap();
        assert!(alpha < beta && beta < zulu && zulu < default);
        assert!(
            document.contains(
                "<Style isDefault=\"true\"><ows:Identifier>demo:default</ows:Identifier>"
            )
        );
        assert!(document.contains(
            "<ows:ServiceProvider><ows:ProviderName>TasteGeo</ows:ProviderName><ows:ServiceContact/></ows:ServiceProvider>"
        ));
    }

    #[test]
    fn geoserver_style_order_uses_java_utf16_lexicographic_semantics() {
        let layer = LayerSummary {
            identifier: "roads".to_owned(),
            title: "Roads".to_owned(),
            abstract_text: None,
            default_style: "default".to_owned(),
            styles: vec![
                "\u{e000}".to_owned(),
                "\u{1f600}".to_owned(),
                "default".to_owned(),
            ],
            queryable: false,
            geographic_bounds: None,
            web_mercator_bounds: None,
        };
        assert_eq!(
            geoserver_style_order(&layer),
            vec!["\u{1f600}", "\u{e000}", "default"]
        );
    }

    #[test]
    fn capabilities_reject_duplicates_invalid_xml_and_unbounded_text() {
        let service = ServiceMetadata {
            title: "Tiles".to_owned(),
            abstract_text: "WMTS".to_owned(),
            keywords: Vec::new(),
            online_resource: "https://example.invalid/wmts".to_owned(),
            provider: None,
        };
        let layer = LayerSummary {
            identifier: "roads".to_owned(),
            title: "Roads".to_owned(),
            abstract_text: None,
            default_style: "default".to_owned(),
            styles: vec!["default".to_owned()],
            queryable: true,
            geographic_bounds: None,
            web_mercator_bounds: None,
        };
        assert!(
            Capabilities {
                service: service.clone(),
                layers: vec![layer.clone(), layer],
                get_tile: false,
                get_feature_info: false,
            }
            .to_xml()
            .is_err()
        );
        assert!(
            Capabilities {
                service: ServiceMetadata {
                    title: "bad\u{1}".to_owned(),
                    ..service
                },
                layers: Vec::new(),
                get_tile: false,
                get_feature_info: false,
            }
            .to_xml()
            .is_err()
        );
    }

    #[test]
    fn capabilities_advertise_get_tile_with_complete_matrix_set_only_when_enabled() {
        let mut styled = layer();
        styled.default_style = "raster".to_owned();
        styled.styles = vec!["raster".to_owned()];
        let document = Capabilities {
            service: ServiceMetadata {
                title: "Tiles".to_owned(),
                abstract_text: "WMTS".to_owned(),
                keywords: Vec::new(),
                online_resource: "https://example.invalid/wmts".to_owned(),
                provider: None,
            },
            layers: vec![styled],
            get_tile: true,
            get_feature_info: false,
        }
        .to_xml()
        .unwrap();
        assert!(document.contains("name=\"GetTile\""));
        assert!(document.contains("<ows:Identifier>raster</ows:Identifier>"));
        assert!(document.contains("<TileMatrixSet>EPSG:900913</TileMatrixSet>"));
        assert!(document.contains("EPSG:900913:24"));
        assert!(document.contains("<MatrixWidth>16777216</MatrixWidth>"));
        assert_eq!(document.matches("<Format>image/png</Format>").count(), 1);
        assert_eq!(document.matches("<Format>image/jpeg</Format>").count(), 1);
        assert_eq!(document.matches("resourceType=\"tile\"").count(), 2);
        assert!(document.contains(
            "/rest/demo%3Aroads/{style}/{TileMatrixSet}/{TileMatrix}/{TileRow}/{TileCol}?format=image/png"
        ));
        assert!(!document.contains("resourceType=\"FeatureInfo\""));
    }

    #[test]
    fn capabilities_advertise_feature_info_only_for_queryable_layers() {
        let mut raster = layer();
        raster.identifier = "demo:raster".to_owned();
        raster.queryable = false;
        let document = Capabilities {
            service: ServiceMetadata {
                title: "Tiles".to_owned(),
                abstract_text: "WMTS".to_owned(),
                keywords: Vec::new(),
                online_resource: "https://example.invalid/wmts".to_owned(),
                provider: None,
            },
            layers: vec![layer(), raster],
            get_tile: false,
            get_feature_info: true,
        }
        .to_xml()
        .unwrap();
        assert!(document.contains("name=\"GetFeatureInfo\""));
        assert_eq!(
            document
                .matches("<InfoFormat>application/json</InfoFormat>")
                .count(),
            1
        );
        assert!(document.contains("EPSG:900913:24"));
        assert_eq!(document.matches("resourceType=\"tile\"").count(), 4);
        assert_eq!(document.matches("resourceType=\"FeatureInfo\"").count(), 6);
        assert!(document.contains("demo%3Aroads/{style}/{TileMatrixSet}/{TileMatrix}/{TileRow}/{TileCol}/{J}/{I}?format=application/json"));
    }

    #[test]
    fn plans_web_mercator_tile_and_parameterized_wms_render_query() {
        let context = tile_context(
            "SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=default&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A1&TILEROW=0&TILECOL=1",
        );
        let plan = plan_get_tile(&context, &[layer()]).unwrap();
        assert_eq!(plan.level, 1);
        assert_eq!(plan.row, 0);
        assert_eq!(plan.column, 1);
        assert!((plan.bbox.0 - 0.0).abs() < 1.0e-8);
        assert!((plan.bbox.1 - 0.0).abs() < 1.0e-8);
        assert!((plan.bbox.2 - 20_037_508.342_789_244).abs() < 1.0e-8);
        assert!((plan.bbox.3 - 20_037_508.342_789_244).abs() < 1.0e-8);
        let mut alternate = layer();
        alternate.styles.push("demo:night".to_owned());
        let alternate_context = tile_context(
            "SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=night&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A1&TILEROW=0&TILECOL=1",
        );
        assert_eq!(
            plan_get_tile(&alternate_context, &[alternate])
                .unwrap()
                .style,
            "demo:night"
        );
        let render = RequestContext::from_query_with_service_hint(
            "map-1".to_owned(),
            plan.wms_query().as_bytes(),
            Some(Service::Wms),
        )
        .unwrap();
        assert_eq!(render.parameters.first("LAYERS"), Some("demo:roads"));
        assert_eq!(render.parameters.first("WIDTH"), Some("256"));
        assert_eq!(render.parameters.first("CRS"), Some("EPSG:3857"));

        let jpeg_context = tile_context(
            "SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=default&FORMAT=IMAGE%2FJPEG&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A0&TILEROW=0&TILECOL=0",
        );
        let jpeg = plan_get_tile(&jpeg_context, &[layer()]).unwrap();
        assert_eq!(jpeg.format, "image/jpeg");
        let jpeg_render = RequestContext::from_query_with_service_hint(
            "map-jpeg".to_owned(),
            jpeg.wms_query().as_bytes(),
            Some(Service::Wms),
        )
        .unwrap();
        assert_eq!(jpeg_render.parameters.first("FORMAT"), Some("image/jpeg"));
        assert_eq!(jpeg_render.parameters.first("TRANSPARENT"), Some("false"));

        let mut styled = layer();
        styled.default_style = "raster".to_owned();
        let styled_context = tile_context(
            "SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=raster&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A0&TILEROW=0&TILECOL=0",
        );
        assert_eq!(
            plan_get_tile(&styled_context, &[styled]).unwrap().style,
            "raster"
        );
    }

    #[test]
    fn rejects_unknown_layer_duplicate_parameter_and_out_of_range_tile() {
        let unknown = tile_context(
            "SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=missing&STYLE=&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A0&TILEROW=0&TILECOL=0",
        );
        assert_eq!(
            plan_get_tile(&unknown, &[layer()]),
            Err(GetTileError::LayerNotDefined)
        );
        let duplicate = tile_context(
            "SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=demo%3Aroads&LAYER=demo%3Aroads&STYLE=&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A0&TILEROW=0&TILECOL=0",
        );
        assert_eq!(
            plan_get_tile(&duplicate, &[layer()]),
            Err(GetTileError::InvalidParameter("LAYER"))
        );
        let missing = tile_context("SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0");
        assert_eq!(
            plan_get_tile(&missing, &[layer()]),
            Err(GetTileError::MissingParameter("LAYER"))
        );
        let unsupported_format = tile_context(
            "SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=&FORMAT=image%2Fgif&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A0&TILEROW=0&TILECOL=0",
        );
        assert_eq!(
            plan_get_tile(&unsupported_format, &[layer()]),
            Err(GetTileError::InvalidParameter("FORMAT"))
        );
        let outside = tile_context(
            "SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A1&TILEROW=2&TILECOL=0",
        );
        assert_eq!(
            plan_get_tile(&outside, &[layer()]),
            Err(GetTileError::TileOutOfRange("TILEROW"))
        );
    }

    #[test]
    fn enforces_and_advertises_layer_specific_web_mercator_limits() {
        let world = 20_037_508.342_789_244_f64;
        let width = 1_u32 << 25;
        let span = (world * 2.0) / f64::from(width);
        let bounds = TileBounds {
            min_x: -world + (4_580_955.25 * span),
            max_x: -world + (10_997_893.75 * span),
            min_y: world - (14_803_922.75 * span),
            max_y: world - (10_755_594.25 * span),
        };
        assert_eq!(
            tile_limits(bounds, 25),
            Some(TileLimits {
                min_row: 10_755_594,
                max_row: 14_803_922,
                min_column: 4_580_955,
                max_column: 10_997_893,
            })
        );
        let mut bounded_layer = layer();
        bounded_layer.web_mercator_bounds = Some(bounds);
        let outside = tile_context(
            "SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A25&TILEROW=0&TILECOL=0",
        );
        assert_eq!(
            plan_get_tile(&outside, std::slice::from_ref(&bounded_layer)),
            Err(GetTileError::TileOutOfRange("TILECOL"))
        );
        let document = Capabilities {
            service: ServiceMetadata {
                title: "Tiles".into(),
                abstract_text: "bounded".into(),
                keywords: Vec::new(),
                online_resource: "https://example.invalid/wmts".into(),
                provider: None,
            },
            layers: vec![bounded_layer],
            get_tile: true,
            get_feature_info: false,
        }
        .to_xml()
        .unwrap();
        assert!(document.contains("EPSG:900913:30"));
        assert!(document.contains("<TileMatrixSetLimits>"));
        assert!(document.contains("<MinTileCol>4580955</MinTileCol>"));
    }

    #[test]
    fn plans_queryable_feature_info_and_lowers_to_wms_pixel_context() {
        let context = tile_context(
            "SERVICE=WMTS&REQUEST=GetFeatureInfo&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=default&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A1&TILEROW=0&TILECOL=1&I=17&J=23&INFOFORMAT=application%2Fjson&FEATURE_COUNT=3&BUFFER=2",
        );
        let plan = plan_get_feature_info(&context, &[layer()]).unwrap();
        assert_eq!((plan.pixel_x, plan.pixel_y), (17, 23));
        let query = plan.wms_query();
        let lowered = RequestContext::from_query_with_service_hint(
            "feature-info".to_owned(),
            query.as_bytes(),
            Some(Service::Wms),
        )
        .unwrap();
        assert_eq!(lowered.parameters.first("QUERY_LAYERS"), Some("demo:roads"));
        assert_eq!(
            lowered.parameters.first("INFO_FORMAT"),
            Some("application/json")
        );
        assert_eq!(lowered.parameters.first("FEATURE_COUNT"), Some("3"));
        assert_eq!(lowered.parameters.first("BUFFER"), Some("2"));
        assert_eq!(lowered.parameters.first("I"), Some("17"));

        let global = tile_context(
            "SERVICE=WMTS&REQUEST=GetFeatureInfo&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A0&TILEROW=0&TILECOL=0&I=128&J=128&INFOFORMAT=application%2Fjson",
        );
        let global = plan_get_feature_info(&global, &[layer()]).unwrap();
        let lowered = RequestContext::from_query_with_service_hint(
            "global-feature-info".to_owned(),
            global.wms_query().as_bytes(),
            Some(Service::Wms),
        )
        .unwrap();
        assert_eq!(
            lowered.parameters.first("BBOX"),
            Some("-20037508.342789244,-20037508.342789244,20037508.342789244,20037508.342789244")
        );

        let mut non_queryable = layer();
        non_queryable.queryable = false;
        assert_eq!(
            plan_get_feature_info(&context, &[non_queryable]),
            Err(GetTileError::LayerNotDefined)
        );
        let outside = tile_context(
            "SERVICE=WMTS&REQUEST=GetFeatureInfo&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A0&TILEROW=0&TILECOL=0&I=256&J=0&INFOFORMAT=text%2Fplain",
        );
        assert_eq!(
            plan_get_feature_info(&outside, &[layer()]),
            Err(GetTileError::InvalidParameter("I/J"))
        );
    }
}
