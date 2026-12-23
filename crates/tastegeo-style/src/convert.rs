//! `GeoServer` CSS and YSLD styles converted to SLD 1.0, so imported styles keep drawing through the
//! one SLD path (parser, renderer, REST, export).
//!
//! Both converters build the small model below and write it with [`write_sld`]. Features the
//! renderer does not draw (rendering transformations, z-index, external images, ...) are skipped and
//! reported as warnings rather than failing the whole style.

use std::fmt::Write as _;

use tastegeo_filter::{ComparisonOperator, Expression, FilterLimits, LiteralValue};
use thiserror::Error;

/// A converted style: SLD 1.0 text and what could not be carried over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConvertedStyle {
    pub sld: String,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum ConvertError {
    #[error("style syntax error: {0}")]
    Syntax(String),
    #[error("unsupported style: {0}")]
    Unsupported(String),
    #[error("style is too complex to convert: {0}")]
    TooComplex(String),
    #[error("converted style is not valid SLD: {0}")]
    Invalid(String),
}

#[derive(Clone, Debug, Default)]
pub(crate) struct StyleDoc {
    pub name: String,
    pub title: Option<String>,
    pub abstract_text: Option<String>,
    pub feature_styles: Vec<Vec<RuleOut>>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct RuleOut {
    pub name: Option<String>,
    pub title: Option<String>,
    pub filter: Option<Expression>,
    pub else_filter: bool,
    pub min_scale: Option<f64>,
    pub max_scale: Option<f64>,
    pub symbolizers: Vec<Sym>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Paint {
    pub color: Option<String>,
    pub opacity: Option<String>,
    /// A `GraphicFill` pattern instead of the flat colour.
    pub graphic: Option<Graphic>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Stroke {
    pub color: Option<String>,
    pub width: Option<String>,
    pub opacity: Option<String>,
    pub linejoin: Option<String>,
    pub linecap: Option<String>,
    pub dasharray: Option<String>,
    pub dashoffset: Option<String>,
    /// Marks repeated along the line (`GraphicStroke`) instead of the flat line, and the space
    /// between them.
    pub graphic: Option<Graphic>,
    pub gap: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Mark {
    pub shape: String,
    pub fill: Option<Paint>,
    pub stroke: Option<Stroke>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Graphic {
    pub marks: Vec<Mark>,
    /// `(url, format)` of an external image.
    pub external: Option<(String, String)>,
    pub opacity: Option<String>,
    pub size: Option<String>,
    pub rotation: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum LabelPart {
    Text(String),
    Property(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Text {
    pub label: Vec<LabelPart>,
    pub font: Vec<(&'static str, String)>,
    pub fill: Option<Paint>,
    pub halo_radius: Option<String>,
    pub halo_fill: Option<Paint>,
    pub line_placement: bool,
    pub anchor: Option<(String, String)>,
    pub displacement: Option<(String, String)>,
    pub rotation: Option<String>,
    pub offset: Option<String>,
    pub priority: Option<String>,
    pub vendor: Vec<(String, String)>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ColorEntry {
    pub color: String,
    pub quantity: String,
    pub opacity: Option<String>,
    pub label: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Raster {
    pub opacity: Option<String>,
    /// One gray channel or red, green and blue channels (band names).
    pub channels: Vec<String>,
    pub color_map_type: Option<String>,
    pub color_map: Vec<ColorEntry>,
    pub normalize: bool,
    pub gamma: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Sym {
    Polygon {
        geometry: Option<String>,
        fill: Option<Paint>,
        stroke: Option<Stroke>,
    },
    Line {
        geometry: Option<String>,
        stroke: Stroke,
    },
    Point {
        geometry: Option<String>,
        graphic: Graphic,
    },
    Text {
        geometry: Option<String>,
        text: Box<Text>,
    },
    Raster(Raster),
}

// ── Values ─────────────────────────────────────────────────────────────────────────────────────

/// A finite number written back in plain form (CSS `px` units dropped).
pub(crate) fn number(value: &str) -> Option<String> {
    let trimmed = value.trim();
    let trimmed = trimmed.strip_suffix("px").unwrap_or(trimmed).trim();
    trimmed
        .parse::<f64>()
        .ok()
        .filter(|number| number.is_finite())
        .map(|_| trimmed.to_owned())
}

pub(crate) fn number_or(value: &str, what: &str) -> Result<String, ConvertError> {
    number(value)
        .ok_or_else(|| ConvertError::Syntax(format!("{what} must be a number, not {value:?}")))
}

/// A scale denominator with `GeoServer`'s `k` and `M` suffixes.
pub(crate) fn scale_value(value: &str) -> Option<f64> {
    let trimmed = value.trim();
    let (digits, factor) = if let Some(digits) = trimmed.strip_suffix('M') {
        (digits, 1_000_000.0)
    } else if let Some(digits) = trimmed.strip_suffix('k') {
        (digits, 1_000.0)
    } else {
        (trimmed, 1.0)
    };
    digits
        .trim()
        .parse::<f64>()
        .ok()
        .map(|number| number * factor)
        .filter(|number| number.is_finite() && *number >= 0.0)
}

const NAMED_COLORS: &[(&str, &str)] = &[
    ("aqua", "#00ffff"),
    ("beige", "#f5f5dc"),
    ("black", "#000000"),
    ("blue", "#0000ff"),
    ("brown", "#a52a2a"),
    ("chocolate", "#d2691e"),
    ("coral", "#ff7f50"),
    ("crimson", "#dc143c"),
    ("cyan", "#00ffff"),
    ("darkblue", "#00008b"),
    ("darkgray", "#a9a9a9"),
    ("darkgreen", "#006400"),
    ("darkgrey", "#a9a9a9"),
    ("darkred", "#8b0000"),
    ("forestgreen", "#228b22"),
    ("fuchsia", "#ff00ff"),
    ("gold", "#ffd700"),
    ("gray", "#808080"),
    ("green", "#008000"),
    ("grey", "#808080"),
    ("indigo", "#4b0082"),
    ("ivory", "#fffff0"),
    ("khaki", "#f0e68c"),
    ("lightblue", "#add8e6"),
    ("lightgray", "#d3d3d3"),
    ("lightgreen", "#90ee90"),
    ("lightgrey", "#d3d3d3"),
    ("lightyellow", "#ffffe0"),
    ("lime", "#00ff00"),
    ("magenta", "#ff00ff"),
    ("maroon", "#800000"),
    ("navy", "#000080"),
    ("olive", "#808000"),
    ("orange", "#ffa500"),
    ("orchid", "#da70d6"),
    ("pink", "#ffc0cb"),
    ("purple", "#800080"),
    ("red", "#ff0000"),
    ("salmon", "#fa8072"),
    ("seagreen", "#2e8b57"),
    ("sienna", "#a0522d"),
    ("silver", "#c0c0c0"),
    ("skyblue", "#87ceeb"),
    ("steelblue", "#4682b4"),
    ("tan", "#d2b48c"),
    ("teal", "#008080"),
    ("tomato", "#ff6347"),
    ("violet", "#ee82ee"),
    ("wheat", "#f5deb3"),
    ("white", "#ffffff"),
    ("yellow", "#ffff00"),
];

/// `#rgb`, `#rrggbb`, `0xrrggbb`, `rgb(r, g, b)` or a CSS colour name as `#rrggbb`.
pub(crate) fn color(value: &str) -> Option<String> {
    let trimmed = unquote(value.trim());
    let lower = trimmed.to_ascii_lowercase();
    if let Some(hex) = lower.strip_prefix('#').or_else(|| lower.strip_prefix("0x")) {
        if !hex.chars().all(|character| character.is_ascii_hexdigit()) {
            return None;
        }
        return match hex.len() {
            6 => Some(format!("#{hex}")),
            3 => Some(format!(
                "#{}",
                hex.chars()
                    .flat_map(|character| [character, character])
                    .collect::<String>()
            )),
            _ => None,
        };
    }
    if let Some(inner) = lower
        .strip_prefix("rgb(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        let parts = inner
            .split(',')
            .map(|part| part.trim().parse::<u8>().ok())
            .collect::<Option<Vec<_>>>()?;
        if let [red, green, blue] = parts[..] {
            return Some(format!("#{red:02x}{green:02x}{blue:02x}"));
        }
        return None;
    }
    NAMED_COLORS
        .iter()
        .find(|(name, _)| *name == lower)
        .map(|(_, hex)| (*hex).to_owned())
}

pub(crate) fn color_or(value: &str, what: &str) -> Result<String, ConvertError> {
    color(value).ok_or_else(|| ConvertError::Syntax(format!("{what} is not a colour: {value:?}")))
}

pub(crate) fn unquote(value: &str) -> &str {
    let trimmed = value.trim();
    for quote in ['\'', '"'] {
        if trimmed.len() >= 2 && trimmed.starts_with(quote) && trimmed.ends_with(quote) {
            return &trimmed[1..trimmed.len() - 1];
        }
    }
    trimmed
}

/// A plain attribute name usable as an SLD `PropertyName`.
pub(crate) fn attribute_name(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()
        && trimmed.len() <= 256
        && trimmed.chars().all(|character| {
            character.is_alphanumeric() || matches!(character, '_' | '-' | '.' | ':')
        }))
    .then(|| trimmed.to_owned())
}

pub(crate) fn parse_cql(text: &str) -> Result<Expression, ConvertError> {
    tastegeo_filter::parse_cql(text, FilterLimits::default())
        .map_err(|error| ConvertError::Syntax(format!("filter {text:?}: {error}")))
}

// ── SLD writer ─────────────────────────────────────────────────────────────────────────────────

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(character),
        }
    }
    out
}

fn element(out: &mut String, name: &str, text: &str) {
    let _ = write!(out, "<{name}>{}</{name}>", escape(text));
}

fn css(out: &mut String, name: &str, value: Option<&String>) {
    if let Some(value) = value {
        let _ = write!(
            out,
            "<CssParameter name=\"{name}\">{}</CssParameter>",
            escape(value)
        );
    }
}

fn write_fill(out: &mut String, fill: &Paint) {
    out.push_str("<Fill>");
    if let Some(graphic) = &fill.graphic {
        out.push_str("<GraphicFill>");
        write_graphic(out, graphic);
        out.push_str("</GraphicFill>");
    }
    css(out, "fill", fill.color.as_ref());
    css(out, "fill-opacity", fill.opacity.as_ref());
    out.push_str("</Fill>");
}

fn write_stroke(out: &mut String, stroke: &Stroke) {
    out.push_str("<Stroke>");
    if let Some(graphic) = &stroke.graphic {
        out.push_str("<GraphicStroke>");
        write_graphic(out, graphic);
        if let Some(gap) = &stroke.gap {
            element(out, "Gap", gap);
        }
        out.push_str("</GraphicStroke>");
    }
    css(out, "stroke", stroke.color.as_ref());
    css(out, "stroke-width", stroke.width.as_ref());
    css(out, "stroke-opacity", stroke.opacity.as_ref());
    css(out, "stroke-linejoin", stroke.linejoin.as_ref());
    css(out, "stroke-linecap", stroke.linecap.as_ref());
    css(out, "stroke-dasharray", stroke.dasharray.as_ref());
    css(out, "stroke-dashoffset", stroke.dashoffset.as_ref());
    out.push_str("</Stroke>");
}

fn write_geometry(out: &mut String, geometry: Option<&String>) {
    if let Some(geometry) = geometry {
        out.push_str("<Geometry>");
        element(out, "ogc:PropertyName", geometry);
        out.push_str("</Geometry>");
    }
}

fn write_symbolizer(out: &mut String, symbolizer: &Sym) {
    match symbolizer {
        Sym::Polygon {
            geometry,
            fill,
            stroke,
        } => {
            out.push_str("<PolygonSymbolizer>");
            write_geometry(out, geometry.as_ref());
            if let Some(fill) = fill {
                write_fill(out, fill);
            }
            if let Some(stroke) = stroke {
                write_stroke(out, stroke);
            }
            out.push_str("</PolygonSymbolizer>");
        }
        Sym::Line { geometry, stroke } => {
            out.push_str("<LineSymbolizer>");
            write_geometry(out, geometry.as_ref());
            write_stroke(out, stroke);
            out.push_str("</LineSymbolizer>");
        }
        Sym::Point { geometry, graphic } => {
            out.push_str("<PointSymbolizer>");
            write_geometry(out, geometry.as_ref());
            write_graphic(out, graphic);
            out.push_str("</PointSymbolizer>");
        }
        Sym::Text { geometry, text } => write_text(out, geometry.as_ref(), text),
        Sym::Raster(raster) => write_raster(out, raster),
    }
}

/// A `Graphic`: external image, marks, opacity, size and rotation.
fn write_graphic(out: &mut String, graphic: &Graphic) {
    out.push_str("<Graphic>");
    if let Some((url, format)) = &graphic.external {
        let _ = write!(
            out,
            "<ExternalGraphic><OnlineResource xlink:type=\"simple\" xlink:href=\"{}\"/>",
            escape(url)
        );
        element(out, "Format", format);
        out.push_str("</ExternalGraphic>");
    }
    for mark in &graphic.marks {
        out.push_str("<Mark>");
        element(out, "WellKnownName", &mark.shape);
        if let Some(fill) = &mark.fill {
            write_fill(out, fill);
        }
        if let Some(stroke) = &mark.stroke {
            write_stroke(out, stroke);
        }
        out.push_str("</Mark>");
    }
    for (name, value) in [
        ("Opacity", &graphic.opacity),
        ("Size", &graphic.size),
        ("Rotation", &graphic.rotation),
    ] {
        if let Some(value) = value {
            element(out, name, value);
        }
    }
    out.push_str("</Graphic>");
}

fn write_text(out: &mut String, geometry: Option<&String>, text: &Text) {
    out.push_str("<TextSymbolizer>");
    write_geometry(out, geometry);
    out.push_str("<Label>");
    for part in &text.label {
        match part {
            LabelPart::Text(literal) => out.push_str(&escape(literal)),
            LabelPart::Property(name) => element(out, "ogc:PropertyName", name),
        }
    }
    out.push_str("</Label>");
    if !text.font.is_empty() {
        out.push_str("<Font>");
        for (name, value) in &text.font {
            css(out, name, Some(value));
        }
        out.push_str("</Font>");
    }
    if text.line_placement {
        out.push_str("<LabelPlacement><LinePlacement>");
        if let Some(offset) = &text.offset {
            element(out, "PerpendicularOffset", offset);
        }
        out.push_str("</LinePlacement></LabelPlacement>");
    } else if text.anchor.is_some() || text.displacement.is_some() || text.rotation.is_some() {
        out.push_str("<LabelPlacement><PointPlacement>");
        if let Some((x, y)) = &text.anchor {
            out.push_str("<AnchorPoint>");
            element(out, "AnchorPointX", x);
            element(out, "AnchorPointY", y);
            out.push_str("</AnchorPoint>");
        }
        if let Some((x, y)) = &text.displacement {
            out.push_str("<Displacement>");
            element(out, "DisplacementX", x);
            element(out, "DisplacementY", y);
            out.push_str("</Displacement>");
        }
        if let Some(rotation) = &text.rotation {
            element(out, "Rotation", rotation);
        }
        out.push_str("</PointPlacement></LabelPlacement>");
    }
    if text.halo_radius.is_some() || text.halo_fill.is_some() {
        out.push_str("<Halo>");
        if let Some(radius) = &text.halo_radius {
            element(out, "Radius", radius);
        }
        if let Some(fill) = &text.halo_fill {
            write_fill(out, fill);
        }
        out.push_str("</Halo>");
    }
    if let Some(fill) = &text.fill {
        write_fill(out, fill);
    }
    if let Some(priority) = &text.priority {
        out.push_str("<Priority>");
        element(out, "ogc:PropertyName", priority);
        out.push_str("</Priority>");
    }
    for (name, value) in &text.vendor {
        let _ = write!(
            out,
            "<VendorOption name=\"{}\">{}</VendorOption>",
            escape(name),
            escape(value)
        );
    }
    out.push_str("</TextSymbolizer>");
}

fn write_raster(out: &mut String, raster: &Raster) {
    out.push_str("<RasterSymbolizer>");
    if let Some(opacity) = &raster.opacity {
        element(out, "Opacity", opacity);
    }
    match raster.channels.as_slice() {
        [gray] => {
            out.push_str("<ChannelSelection><GrayChannel>");
            element(out, "SourceChannelName", gray);
            out.push_str("</GrayChannel></ChannelSelection>");
        }
        [red, green, blue] => {
            out.push_str("<ChannelSelection>");
            for (name, band) in [
                ("RedChannel", red),
                ("GreenChannel", green),
                ("BlueChannel", blue),
            ] {
                let _ = write!(out, "<{name}>");
                element(out, "SourceChannelName", band);
                let _ = write!(out, "</{name}>");
            }
            out.push_str("</ChannelSelection>");
        }
        _ => {}
    }
    if !raster.color_map.is_empty() {
        match &raster.color_map_type {
            Some(kind) => {
                let _ = write!(out, "<ColorMap type=\"{}\">", escape(kind));
            }
            None => out.push_str("<ColorMap>"),
        }
        for entry in &raster.color_map {
            let _ = write!(
                out,
                "<ColorMapEntry color=\"{}\" quantity=\"{}\"",
                escape(&entry.color),
                escape(&entry.quantity)
            );
            if let Some(opacity) = &entry.opacity {
                let _ = write!(out, " opacity=\"{}\"", escape(opacity));
            }
            if let Some(label) = &entry.label {
                let _ = write!(out, " label=\"{}\"", escape(label));
            }
            out.push_str("/>");
        }
        out.push_str("</ColorMap>");
    }
    if raster.normalize || raster.gamma.is_some() {
        out.push_str("<ContrastEnhancement>");
        if raster.normalize {
            out.push_str("<Normalize/>");
        }
        if let Some(gamma) = &raster.gamma {
            element(out, "GammaValue", gamma);
        }
        out.push_str("</ContrastEnhancement>");
    }
    out.push_str("</RasterSymbolizer>");
}

fn literal_text(literal: &LiteralValue) -> String {
    match literal {
        LiteralValue::Boolean(value) => value.to_string(),
        LiteralValue::Int64(value) => value.to_string(),
        LiteralValue::Float64(value) => value.to_string(),
        LiteralValue::Decimal(value) => value.to_string(),
        LiteralValue::String(value) | LiteralValue::Temporal(value) => value.clone(),
    }
}

fn comparison_element(operator: ComparisonOperator) -> &'static str {
    match operator {
        ComparisonOperator::Equal => "ogc:PropertyIsEqualTo",
        ComparisonOperator::NotEqual => "ogc:PropertyIsNotEqualTo",
        ComparisonOperator::Less => "ogc:PropertyIsLessThan",
        ComparisonOperator::LessOrEqual => "ogc:PropertyIsLessThanOrEqualTo",
        ComparisonOperator::Greater => "ogc:PropertyIsGreaterThan",
        ComparisonOperator::GreaterOrEqual => "ogc:PropertyIsGreaterThanOrEqualTo",
    }
}

/// An OGC 1.0 filter body for the expressions a style rule needs.
pub(crate) fn write_filter(out: &mut String, expression: &Expression) -> Result<(), ConvertError> {
    match expression {
        Expression::Compare {
            property,
            operator,
            literal,
        } => {
            let name = comparison_element(*operator);
            let _ = write!(out, "<{name}>");
            element(out, "ogc:PropertyName", property);
            element(out, "ogc:Literal", &literal_text(literal));
            let _ = write!(out, "</{name}>");
        }
        Expression::PropertyCompare {
            left,
            operator,
            right,
        } => {
            let name = comparison_element(*operator);
            let _ = write!(out, "<{name}>");
            element(out, "ogc:PropertyName", left);
            element(out, "ogc:PropertyName", right);
            let _ = write!(out, "</{name}>");
        }
        Expression::Between {
            property,
            lower,
            upper,
        } => {
            out.push_str("<ogc:PropertyIsBetween>");
            element(out, "ogc:PropertyName", property);
            out.push_str("<ogc:LowerBoundary>");
            element(out, "ogc:Literal", &literal_text(lower));
            out.push_str("</ogc:LowerBoundary><ogc:UpperBoundary>");
            element(out, "ogc:Literal", &literal_text(upper));
            out.push_str("</ogc:UpperBoundary></ogc:PropertyIsBetween>");
        }
        Expression::Like {
            property,
            pattern,
            case_sensitive,
        } => {
            let _ = write!(
                out,
                "<ogc:PropertyIsLike wildCard=\"%\" singleChar=\"_\" escape=\"\\\" matchCase=\"{case_sensitive}\">"
            );
            element(out, "ogc:PropertyName", property);
            element(out, "ogc:Literal", pattern);
            out.push_str("</ogc:PropertyIsLike>");
        }
        Expression::IsNull { property } => {
            out.push_str("<ogc:PropertyIsNull>");
            element(out, "ogc:PropertyName", property);
            out.push_str("</ogc:PropertyIsNull>");
        }
        Expression::In { property, values } => {
            out.push_str("<ogc:Or>");
            for value in values {
                out.push_str("<ogc:PropertyIsEqualTo>");
                element(out, "ogc:PropertyName", property);
                element(out, "ogc:Literal", &literal_text(value));
                out.push_str("</ogc:PropertyIsEqualTo>");
            }
            out.push_str("</ogc:Or>");
        }
        Expression::ResourceId(id) => {
            let _ = write!(out, "<ogc:FeatureId fid=\"{}\"/>", escape(id));
        }
        Expression::And(parts) | Expression::Or(parts) => {
            let name = if matches!(expression, Expression::And(_)) {
                "ogc:And"
            } else {
                "ogc:Or"
            };
            let _ = write!(out, "<{name}>");
            for part in parts {
                write_filter(out, part)?;
            }
            let _ = write!(out, "</{name}>");
        }
        Expression::Not(inner) => {
            out.push_str("<ogc:Not>");
            write_filter(out, inner)?;
            out.push_str("</ogc:Not>");
        }
        Expression::Value(value) => value.write_filter_xml(out, "ogc").map_err(|_| {
            ConvertError::Unsupported("a filter with a geometry or a pattern function".into())
        })?,
        other => {
            return Err(ConvertError::Unsupported(format!(
                "filter {}",
                format!("{other:?}")
                    .split(['(', ' ', '{'])
                    .next()
                    .unwrap_or("expression")
            )));
        }
    }
    Ok(())
}

/// Writes `doc` as SLD 1.0 and checks it parses back.
pub(crate) fn write_sld(doc: &StyleDoc) -> Result<String, ConvertError> {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<StyledLayerDescriptor version=\"1.0.0\" \
         xmlns=\"http://www.opengis.net/sld\" xmlns:ogc=\"http://www.opengis.net/ogc\" \
         xmlns:xlink=\"http://www.w3.org/1999/xlink\" \
         xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\">",
    );
    out.push_str("<NamedLayer>");
    element(&mut out, "Name", &doc.name);
    out.push_str("<UserStyle>");
    element(&mut out, "Name", &doc.name);
    if let Some(title) = &doc.title {
        element(&mut out, "Title", title);
    }
    if let Some(abstract_text) = &doc.abstract_text {
        element(&mut out, "Abstract", abstract_text);
    }
    let mut rules = 0;
    for feature_style in &doc.feature_styles {
        if feature_style.is_empty() {
            continue;
        }
        out.push_str("<FeatureTypeStyle>");
        for rule in feature_style {
            rules += 1;
            out.push_str("<Rule>");
            if let Some(name) = &rule.name {
                element(&mut out, "Name", name);
            }
            if let Some(title) = &rule.title {
                element(&mut out, "Title", title);
            }
            if rule.else_filter {
                out.push_str("<ElseFilter/>");
            } else if let Some(filter) = &rule.filter {
                out.push_str("<ogc:Filter>");
                write_filter(&mut out, filter)?;
                out.push_str("</ogc:Filter>");
            }
            if let Some(scale) = rule.min_scale {
                element(&mut out, "MinScaleDenominator", &scale.to_string());
            }
            if let Some(scale) = rule.max_scale {
                element(&mut out, "MaxScaleDenominator", &scale.to_string());
            }
            for symbolizer in &rule.symbolizers {
                write_symbolizer(&mut out, symbolizer);
            }
            out.push_str("</Rule>");
        }
        out.push_str("</FeatureTypeStyle>");
    }
    if rules == 0 {
        return Err(ConvertError::Unsupported(
            "the style has no drawable rule".into(),
        ));
    }
    out.push_str("</UserStyle></NamedLayer></StyledLayerDescriptor>\n");
    crate::parse_sld(out.as_bytes(), crate::ParseLimits::default())
        .map_err(|error| ConvertError::Invalid(error.to_string()))?;
    Ok(out)
}
