#![doc = "`SLD` and `SE` parsing, validation, and internal style representation."]
#![forbid(unsafe_code)]

use quick_xml::{
    Reader, Writer,
    events::{BytesStart, Event},
};
use tastegeo_filter::{Expression, FilterLimits, parse_filter_xml};
use thiserror::Error;

pub mod classify;
mod convert;
mod inline_expression;
mod label_expression;
pub use label_expression::{LabelExpression, LabelFunction};
mod css;
mod mbstyle;
mod request;
pub use request::{RequestLayer, RequestStyle, request_layers};
mod ysld;

pub use convert::{ConvertError, ConvertedStyle};
pub use css::css_to_sld;
pub use mbstyle::mbstyle_to_sld;
pub use ysld::ysld_to_sld;

pub const COMPONENT: &str = "style";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParseLimits {
    pub max_document_bytes: usize,
    pub max_depth: usize,
    pub max_elements: usize,
    pub max_text_bytes: usize,
}

impl Default for ParseLimits {
    fn default() -> Self {
        Self {
            max_document_bytes: 1_048_576,
            max_depth: 64,
            max_elements: 10_000,
            max_text_bytes: 65_536,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    pub name: Option<String>,
    pub rules: Vec<Rule>,
}

impl Style {
    /// Makes every symbol, line and text `factor` times as large, for a map with more dots per
    /// inch. Sizes a symbolizer leaves out are written down, so that they grow too.
    pub fn rescale(&mut self, factor: f64) {
        for symbolizer in self.rules.iter_mut().flat_map(|rule| &mut rule.symbolizers) {
            let has =
                |wanted: fn(&StyleParameter) -> bool| symbolizer.parameters.iter().any(wanted);
            let sized = has(|one| {
                matches!(
                    one,
                    StyleParameter::Size(_) | StyleParameter::ConditionalSize { .. }
                )
            });
            let stroked = symbolizer.kind == SymbolizerKind::Line
                || has(|one| *one == StyleParameter::HasStroke);
            let missing_width =
                stroked && !has(|one| matches!(one, StyleParameter::StrokeWidth(_)));
            match symbolizer.kind {
                SymbolizerKind::Point if !sized => {
                    symbolizer.parameters.push(StyleParameter::Size(6.0));
                }
                SymbolizerKind::Text if !sized => {
                    symbolizer.parameters.push(StyleParameter::Size(10.0));
                }
                _ => {}
            }
            if missing_width {
                symbolizer.parameters.push(StyleParameter::StrokeWidth(1.0));
            }
            for parameter in &mut symbolizer.parameters {
                match parameter {
                    StyleParameter::StrokeWidth(value)
                    | StyleParameter::Size(value)
                    | StyleParameter::LabelMaxDisplacement(value)
                    | StyleParameter::TextDisplacementX(value)
                    | StyleParameter::TextDisplacementY(value)
                    | StyleParameter::HaloRadius(value)
                    | StyleParameter::LabelCharSpacing(value)
                    | StyleParameter::LabelSpaceAround(value)
                    | StyleParameter::LabelAutoWrap(value) => *value *= factor,
                    StyleParameter::StrokeDashArray(values) => {
                        for value in values {
                            *value *= factor;
                        }
                    }
                    StyleParameter::ConditionalSize {
                        when_true,
                        when_false,
                        ..
                    } => {
                        *when_true *= factor;
                        *when_false *= factor;
                    }
                    StyleParameter::GraphicFill(pattern)
                    | StyleParameter::GraphicStroke(pattern) => {
                        for value in [
                            &mut pattern.size,
                            &mut pattern.stroke_width,
                            &mut pattern.gap,
                        ] {
                            *value = value.map(|value| value * factor);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rule {
    pub name: Option<String>,
    pub title: Option<String>,
    pub min_scale: Option<f64>,
    pub max_scale: Option<f64>,
    pub filter: Option<Expression>,
    /// `GeoServer`'s bounded `generic` style dispatch condition.
    ///
    /// This is intentionally narrower than arbitrary function execution: only
    /// `dimension(geometry()) = 0|1|2` is admitted by the parser.
    pub geometry_dimension: Option<u8>,
    pub else_filter: bool,
    pub symbolizers: Vec<Symbolizer>,
    /// The rendering transformation of the rule's `FeatureTypeStyle` (`vec:Heatmap`, …).
    pub transformation: Option<Transformation>,
}

/// A `GeoServer` rendering transformation: a process run on the layer's data before the rules
/// draw it. Parameters are the literal values of its `parameter(...)` arguments; `env(...)`
/// values (map size and extent) are filled by the renderer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Transformation {
    pub process: String,
    pub parameters: std::collections::BTreeMap<String, String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SymbolizerKind {
    Point,
    Line,
    Polygon,
    Text,
    Raster,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Symbolizer {
    pub kind: SymbolizerKind,
    pub parameters: Vec<StyleParameter>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrokeLineCap {
    Butt,
    Round,
    Square,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrokeLineJoin {
    Miter,
    Round,
    Bevel,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RasterColorMapType {
    #[default]
    Ramp,
    Intervals,
    Values,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RasterColorMapEntry {
    pub quantity: f64,
    pub color: Color,
    pub opacity: f64,
    pub label: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RasterChannel {
    Red,
    Green,
    Blue,
    Gray,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RasterContrastEnhancement {
    Normalize,
    Gamma(f64),
}

/// A repeated graphic: the `Mark` of a `GraphicFill` (pattern inside a polygon) or a
/// `GraphicStroke` (marks along a line). Absent values take `GeoServer`'s defaults when drawn.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GraphicPattern {
    /// Well-known name: `circle`, `square`, …, or `shape://slash`, `shape://horline`, ….
    pub mark: Option<String>,
    pub size: Option<f64>,
    pub fill: Option<Color>,
    pub fill_opacity: Option<f64>,
    pub stroke: Option<Color>,
    pub stroke_width: Option<f64>,
    pub stroke_opacity: Option<f64>,
    pub opacity: Option<f64>,
    /// Extra space between marks along a line (`GraphicStroke`).
    pub gap: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum StyleParameter {
    /// The symbolizer has a `Fill` element (drawn even without a colour, in `GeoServer` grey).
    HasFill,
    /// The symbolizer has a `Stroke` element.
    HasStroke,
    /// `Fill` › `GraphicFill`: a pattern instead of a flat colour.
    GraphicFill(GraphicPattern),
    /// `Stroke` › `GraphicStroke`: marks repeated along the line instead of a flat line.
    GraphicStroke(GraphicPattern),
    StrokeColor(Color),
    FillColor(Color),
    StrokeWidth(f64),
    StrokeLineCap(StrokeLineCap),
    StrokeLineJoin(StrokeLineJoin),
    StrokeDashArray(Vec<f64>),
    StrokeOpacity(f64),
    FillOpacity(f64),
    SymbolOpacity(f64),
    Size(f64),
    WellKnownName(String),
    WellKnownNameExpression(LabelExpression),
    Label(String),
    LabelProperty(String),
    LabelExpression(LabelExpression),
    LabelMaxDisplacement(f64),
    LabelObstacle(bool),
    FontFamily(String),
    FontWeight(String),
    TextAnchorX(f64),
    TextAnchorY(f64),
    TextDisplacementX(f64),
    TextDisplacementY(f64),
    HaloRadius(f64),
    HaloColor(Color),
    HaloOpacity(f64),
    LegendOnly,
    MapOnly,
    LabelGoodnessOfFit(f64),
    LabelCharSpacing(f64),
    LabelSpaceAround(f64),
    LabelAutoWrap(f64),
    LabelGroup(bool),
    RasterTransparentColor([u8; 3]),
    RasterExtendedColors(bool),
    RasterColorMapType(RasterColorMapType),
    FillRecode {
        property: String,
        entries: Vec<(String, Color)>,
    },
    ConditionalSize {
        property: String,
        equals: String,
        when_true: f64,
        when_false: f64,
    },
    ColorMapEntry(RasterColorMapEntry),
    RasterChannel {
        channel: RasterChannel,
        band: usize,
    },
    RasterContrastEnhancement(RasterContrastEnhancement),
}

#[derive(Debug, Error, PartialEq)]
pub enum StyleError {
    #[error("style document exceeds the configured byte limit")]
    DocumentLimit,
    #[error("style XML contains a forbidden declaration or entity")]
    ForbiddenXml,
    #[error("style XML exceeds a structural limit")]
    StructuralLimit,
    #[error("invalid style XML: {0}")]
    InvalidXml(String),
    #[error("unsupported style element at byte {position}: {element}")]
    Unsupported { element: String, position: u64 },
    #[error("invalid numeric style value for {element}")]
    InvalidNumber { element: String },
    #[error("invalid color style value for {element}")]
    InvalidColor { element: String },
    #[error("style contains no Rule")]
    MissingRule,
    #[error("style rule minimum scale exceeds maximum scale")]
    InvalidScaleRange,
    #[error("invalid rule filter: {0}")]
    InvalidFilter(String),
}

/// An SLD with every `env(name)` / `env(name, default)` function whose name is in `env` replaced by
/// a literal holding the request's value (`GeoServer`'s `ENV` request parameter). Other `env`
/// functions are kept, so their defaults still apply. Values are written XML-escaped.
///
/// # Panics
///
/// Never: the pattern is a fixed, valid regular expression.
#[must_use]
pub fn apply_env<'a>(
    sld: &'a str,
    env: &std::collections::BTreeMap<String, String>,
) -> std::borrow::Cow<'a, str> {
    static ENV: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    if env.is_empty() || !sld.contains("env") {
        return std::borrow::Cow::Borrowed(sld);
    }
    let pattern = ENV.get_or_init(|| {
        regex::Regex::new(concat!(
            r#"<(?:[A-Za-z_][\w.-]*:)?Function\s+name\s*=\s*["']env["']\s*>\s*"#,
            r"<(?P<prefix>[A-Za-z_][\w.-]*:)?Literal>\s*(?P<name>[^<]*?)\s*</(?:[A-Za-z_][\w.-]*:)?Literal>",
            r"(?:\s*<(?:[A-Za-z_][\w.-]*:)?Literal>[^<]*</(?:[A-Za-z_][\w.-]*:)?Literal>)?",
            r"\s*</(?:[A-Za-z_][\w.-]*:)?Function>",
        ))
        .expect("the env pattern is valid")
    });
    pattern.replace_all(sld, |captures: &regex::Captures<'_>| {
        let name = &captures["name"];
        let value = env.get(name).or_else(|| {
            env.iter()
                .find(|(key, _)| key.eq_ignore_ascii_case(name))
                .map(|(_, value)| value)
        });
        match value {
            Some(value) => {
                let prefix = captures.name("prefix").map_or("", |prefix| prefix.as_str());
                let escaped = value
                    .replace('&', "&amp;")
                    .replace('<', "&lt;")
                    .replace('>', "&gt;");
                format!("<{prefix}Literal>{escaped}</{prefix}Literal>")
            }
            None => captures[0].to_owned(),
        }
    })
}

/// Reads `<Transformation><Function name="vec:Heatmap"><Function name="parameter">…` into the
/// process name and its literal parameters (`parameter(name)` alone, as for `data`, is skipped;
/// `env(...)` arguments are left for the renderer).
fn parse_transformation(xml: &[u8]) -> Result<Transformation, StyleError> {
    let mut reader = Reader::from_reader(xml);
    reader.config_mut().trim_text(true);
    let mut functions = Vec::<String>::new();
    let mut transformation = Transformation::default();
    // The literals of the `parameter` function being read, and whether an `env` sits inside it.
    let mut literals = Vec::<String>::new();
    // The literals of an `env(name, default)` inside a parameter: its default becomes the value.
    let mut env_literals = Vec::<String>::new();
    let mut in_literal = false;
    loop {
        match reader.read_event() {
            Ok(Event::Start(event)) => {
                let name = local_name(event.name().as_ref());
                if name == "Function" {
                    let function = event
                        .attributes()
                        .flatten()
                        .find_map(|attribute| {
                            (local_name(attribute.key.as_ref()) == "name").then(|| {
                                String::from_utf8_lossy(attribute.value.as_ref()).into_owned()
                            })
                        })
                        .unwrap_or_default();
                    if functions.is_empty() {
                        transformation.process.clone_from(&function);
                    } else if function == "parameter" && functions.len() == 1 {
                        literals.clear();
                    } else if function == "env" && functions.len() == 2 {
                        env_literals.clear();
                    }
                    functions.push(function);
                    if functions.len() > 8 {
                        return Err(StyleError::StructuralLimit);
                    }
                } else if name == "Literal" {
                    in_literal = true;
                    if functions.len() == 2 && functions[1] == "parameter" {
                        literals.push(String::new());
                    } else if functions.len() == 3 && functions[2] == "env" {
                        env_literals.push(String::new());
                    }
                }
            }
            Ok(Event::Text(text)) => {
                let target = if functions.len() == 2 && functions[1] == "parameter" {
                    literals.last_mut()
                } else if functions.len() == 3 && functions[2] == "env" {
                    env_literals.last_mut()
                } else {
                    None
                };
                if in_literal && let Some(last) = target {
                    last.push_str(
                        &text
                            .decode()
                            .map_err(|error| StyleError::InvalidXml(error.to_string()))?,
                    );
                    if last.len() > 1024 {
                        return Err(StyleError::StructuralLimit);
                    }
                }
            }
            Ok(Event::End(event)) => {
                let name = local_name(event.name().as_ref());
                if name == "Literal" {
                    in_literal = false;
                } else if name == "Function" {
                    let function = functions.pop().unwrap_or_default();
                    if function == "env" && functions.len() == 2 {
                        if let [_, default, ..] = env_literals.as_slice() {
                            literals.push(default.clone());
                        }
                        env_literals.clear();
                    }
                    if function == "parameter" && functions.len() == 1 {
                        // Several values (as `levels`) are kept as a comma-separated list.
                        if let [key, values @ ..] = literals.as_slice()
                            && !values.is_empty()
                        {
                            if transformation.parameters.len() >= 32 {
                                return Err(StyleError::StructuralLimit);
                            }
                            transformation
                                .parameters
                                .insert(key.clone(), values.join(","));
                        }
                        literals.clear();
                    }
                }
            }
            Ok(Event::Eof) => break,
            Ok(Event::DocType(_)) => return Err(StyleError::ForbiddenXml),
            Ok(_) => {}
            Err(error) => return Err(StyleError::InvalidXml(error.to_string())),
        }
    }
    if transformation.process.is_empty() || transformation.process.len() > 128 {
        return Err(StyleError::Unsupported {
            element: "Transformation".into(),
            position: 0,
        });
    }
    Ok(transformation)
}

/// Parses a bounded SLD/SE document into the stable style IR.
///
/// # Errors
///
/// Returns [`StyleError`] for malformed, forbidden, unsupported, or over-limit input.
#[allow(clippy::too_many_lines)]
pub fn parse_sld(input: &[u8], limits: ParseLimits) -> Result<Style, StyleError> {
    if input.len() > limits.max_document_bytes {
        return Err(StyleError::DocumentLimit);
    }
    let lower = String::from_utf8_lossy(input).to_ascii_lowercase();
    if lower.contains("<!doctype") || lower.contains("<!entity") {
        return Err(StyleError::ForbiddenXml);
    }

    let mut reader = Reader::from_reader(input);
    reader.config_mut().trim_text(true);
    let mut depth = 0usize;
    let mut elements = 0usize;
    let mut style = Style {
        name: None,
        rules: Vec::new(),
    };
    let mut rule: Option<Rule> = None;
    let mut capture: Option<String> = None;
    let mut capture_text = String::new();
    let mut label_property = false;
    let mut label_region: Option<(usize, usize)> = None;
    let mut containers = Vec::<String>::new();
    let mut filter_region: Option<(usize, usize)> = None;
    // A `<Transformation>` is read whole when it closes and applies to the rules after it.
    let mut transformation_region: Option<(usize, usize)> = None;
    let mut transformation: Option<Transformation> = None;
    let mut namespaces = std::collections::BTreeMap::<String, String>::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(event)) => {
                depth += 1;
                elements += 1;
                if depth > limits.max_depth || elements > limits.max_elements {
                    return Err(StyleError::StructuralLimit);
                }
                let name = local_name(event.name().as_ref());
                if let Some((_, nested)) = filter_region
                    .as_mut()
                    .or(transformation_region.as_mut())
                    .or(label_region.as_mut())
                {
                    *nested += 1;
                    continue;
                }
                if name == "Label" {
                    let end = usize::try_from(reader.buffer_position())
                        .map_err(|_| StyleError::StructuralLimit)?;
                    let start = end
                        .checked_sub(event.as_ref().len() + 2)
                        .ok_or(StyleError::StructuralLimit)?;
                    label_region = Some((start, 1));
                    continue;
                }
                if name == "Transformation" {
                    let end = usize::try_from(reader.buffer_position())
                        .map_err(|_| StyleError::StructuralLimit)?;
                    let start = end.checked_sub(event.as_ref().len() + 2).ok_or_else(|| {
                        StyleError::InvalidXml("invalid transformation position".into())
                    })?;
                    transformation_region = Some((start, 1));
                    continue;
                }
                if name == "FeatureTypeStyle" {
                    transformation = None;
                }
                record_style_namespaces(&reader, &event, &mut namespaces)?;
                if name == "Literal"
                    && matches!(
                        capture.as_deref(),
                        Some(
                            "fill"
                                | "stroke"
                                | "size"
                                | "Size"
                                | "font-size"
                                | "recode-fill"
                                | "conditional-size"
                        )
                    )
                {
                    capture_text.push('\u{1f}');
                }
                if name == "Function" {
                    let function = event
                        .attributes()
                        .flatten()
                        .find_map(|attribute| {
                            (local_name(attribute.key.as_ref()) == "name").then(|| {
                                String::from_utf8_lossy(attribute.value.as_ref()).into_owned()
                            })
                        })
                        .unwrap_or_default();
                    if function.eq_ignore_ascii_case("Recode") && capture.as_deref() == Some("fill")
                    {
                        capture = Some("recode-fill".into());
                    } else if function.eq_ignore_ascii_case("if_then_else")
                        && matches!(capture.as_deref(), Some("size" | "Size"))
                    {
                        capture = Some("conditional-size".into());
                    } else if capture.as_deref() == Some("recode-fill")
                        || capture.as_deref() == Some("conditional-size")
                            && !function.eq_ignore_ascii_case("equalTo")
                    {
                        return Err(StyleError::Unsupported {
                            element: format!("nested style function {function}"),
                            position: reader.buffer_position(),
                        });
                    }
                }
                if name == "Filter" {
                    let end = usize::try_from(reader.buffer_position())
                        .map_err(|_| StyleError::StructuralLimit)?;
                    let start = end
                        .checked_sub(event.as_ref().len() + 2)
                        .ok_or_else(|| StyleError::InvalidXml("invalid filter position".into()))?;
                    filter_region = Some((start, 1));
                    continue;
                }
                if name == "PropertyName"
                    && capture.as_deref() == Some("Label")
                    && containers.last().is_some_and(|parent| parent == "Label")
                {
                    label_property = true;
                }
                if name == "Label" {
                    label_property = false;
                }
                containers.push(name.clone());
                note_container(&mut rule, &name, &containers[..containers.len() - 1]);
                match name.as_str() {
                    "Rule" => {
                        rule = Some(Rule {
                            transformation: transformation.clone(),
                            ..Rule::default()
                        });
                    }
                    "Name"
                    | "Title"
                    | "MinScaleDenominator"
                    | "MaxScaleDenominator"
                    | "WellKnownName"
                    | "Size"
                    | "Opacity"
                    | "Label"
                    | "SourceChannelName"
                    | "GammaValue"
                    | "Gap"
                    | "AnchorPointX"
                    | "AnchorPointY"
                    | "DisplacementX"
                    | "DisplacementY"
                    | "Radius" => {
                        capture = Some(name);
                        capture_text.clear();
                    }
                    "ColorMap" => {
                        if let Some(attribute) = event
                            .attributes()
                            .flatten()
                            .find(|a| local_name(a.key.as_ref()) == "type")
                        {
                            let kind = match attribute.value.as_ref() {
                                b"ramp" => RasterColorMapType::Ramp,
                                b"intervals" => RasterColorMapType::Intervals,
                                b"values" => RasterColorMapType::Values,
                                _ => {
                                    return Err(StyleError::Unsupported {
                                        element: "ColorMap type".into(),
                                        position: reader.buffer_position(),
                                    });
                                }
                            };
                            if let Some(symbolizer) =
                                rule.as_mut().and_then(|r| r.symbolizers.last_mut())
                            {
                                symbolizer
                                    .parameters
                                    .push(StyleParameter::RasterColorMapType(kind));
                            }
                        }

                        if let Some(attribute) = event
                            .attributes()
                            .flatten()
                            .find(|attribute| local_name(attribute.key.as_ref()) == "extended")
                        {
                            let extended = match attribute.value.as_ref() {
                                b"true" => true,
                                b"false" => false,
                                _ => {
                                    return Err(StyleError::InvalidNumber {
                                        element: "ColorMap extended".into(),
                                    });
                                }
                            };
                            if let Some(symbolizer) =
                                rule.as_mut().and_then(|rule| rule.symbolizers.last_mut())
                            {
                                symbolizer
                                    .parameters
                                    .push(StyleParameter::RasterExtendedColors(extended));
                            }
                        }
                    }
                    "VendorOption" => {
                        if event.attributes().flatten().any(|attribute| {
                            local_name(attribute.key.as_ref()) == "name"
                                && matches!(
                                    attribute.value.as_ref(),
                                    b"inclusion"
                                        | b"maxDisplacement"
                                        | b"labelObstacle"
                                        | b"goodnessOfFit"
                                        | b"charSpacing"
                                        | b"spaceAround"
                                        | b"autoWrap"
                                        | b"group"
                                )
                        }) {
                            capture = event.attributes().flatten().find_map(|attribute| {
                                (local_name(attribute.key.as_ref()) == "name").then(|| {
                                    String::from_utf8_lossy(attribute.value.as_ref()).into_owned()
                                })
                            });
                            capture_text.clear();
                        }
                    }
                    "CssParameter" | "SvgParameter" => {
                        let parameter = event.attributes().flatten().find_map(|attribute| {
                            (local_name(attribute.key.as_ref()) == "name").then(|| {
                                String::from_utf8_lossy(attribute.value.as_ref()).into_owned()
                            })
                        });
                        // GeoServer ignores a parameter it does not know.
                        capture = parameter.filter(|name| known_css_parameter(name));
                        capture_text.clear();
                    }
                    "PointSymbolizer" => {
                        push_symbolizer(
                            &mut rule,
                            SymbolizerKind::Point,
                            reader.buffer_position(),
                        )?;
                    }
                    "LineSymbolizer" => {
                        push_symbolizer(&mut rule, SymbolizerKind::Line, reader.buffer_position())?;
                    }
                    "PolygonSymbolizer" => {
                        push_symbolizer(
                            &mut rule,
                            SymbolizerKind::Polygon,
                            reader.buffer_position(),
                        )?;
                    }
                    "TextSymbolizer" => {
                        push_symbolizer(&mut rule, SymbolizerKind::Text, reader.buffer_position())?;
                    }
                    "RasterSymbolizer" => {
                        push_symbolizer(
                            &mut rule,
                            SymbolizerKind::Raster,
                            reader.buffer_position(),
                        )?;
                    }
                    // Symbolizer internals are retained for the next IR increment.
                    "StyledLayerDescriptor"
                    | "NamedLayer"
                    | "UserLayer"
                    | "UserStyle"
                    | "FeatureTypeStyle"
                    | "FeatureTypeName"
                    | "LayerFeatureConstraints"
                    | "FeatureTypeConstraint"
                    | "RemoteOWS"
                    | "Service"
                    | "Graphic"
                    | "GraphicFill"
                    | "GraphicStroke"
                    | "InitialGap"
                    | "ExternalGraphic"
                    | "OnlineResource"
                    | "Format"
                    | "Mark"
                    | "Fill"
                    | "Stroke"
                    | "Font"
                    | "LabelPlacement"
                    | "PointPlacement"
                    | "LinePlacement"
                    | "AnchorPoint"
                    | "Displacement"
                    | "PerpendicularOffset"
                    | "Rotation"
                    | "Halo"
                    | "ChannelSelection"
                    | "RedChannel"
                    | "GreenChannel"
                    | "BlueChannel"
                    | "GrayChannel"
                    | "ContrastEnhancement"
                    | "ColorMapEntry"
                    | "Abstract"
                    | "Description"
                    | "Geometry"
                    | "PropertyName"
                    | "Literal"
                    | "Function"
                    | "ElseFilter"
                    | "Priority"
                    | "Sub" => {}
                    "Normalize" => push_raster_contrast(
                        &mut rule,
                        RasterContrastEnhancement::Normalize,
                        reader.buffer_position(),
                    )?,
                    other => {
                        return Err(StyleError::Unsupported {
                            element: other.to_owned(),
                            position: reader.buffer_position(),
                        });
                    }
                }
            }
            Ok(Event::Empty(event)) => {
                elements += 1;
                if elements > limits.max_elements {
                    return Err(StyleError::StructuralLimit);
                }
                if filter_region.is_some()
                    || transformation_region.is_some()
                    || label_region.is_some()
                {
                    continue;
                }
                let name = local_name(event.name().as_ref());
                match name.as_str() {
                    "Rule" => style.rules.push(Rule {
                        transformation: transformation.clone(),
                        ..Rule::default()
                    }),
                    "PointSymbolizer" => {
                        push_symbolizer(
                            &mut rule,
                            SymbolizerKind::Point,
                            reader.buffer_position(),
                        )?;
                    }
                    "LineSymbolizer" => {
                        push_symbolizer(&mut rule, SymbolizerKind::Line, reader.buffer_position())?;
                    }
                    "PolygonSymbolizer" => {
                        push_symbolizer(
                            &mut rule,
                            SymbolizerKind::Polygon,
                            reader.buffer_position(),
                        )?;
                    }
                    "TextSymbolizer" => {
                        push_symbolizer(&mut rule, SymbolizerKind::Text, reader.buffer_position())?;
                    }
                    "RasterSymbolizer" => {
                        push_symbolizer(
                            &mut rule,
                            SymbolizerKind::Raster,
                            reader.buffer_position(),
                        )?;
                    }
                    "ColorMapEntry" => {
                        push_color_map_entry(&mut rule, &event, reader.buffer_position())?;
                    }
                    "Normalize" => push_raster_contrast(
                        &mut rule,
                        RasterContrastEnhancement::Normalize,
                        reader.buffer_position(),
                    )?,
                    "ElseFilter" => {
                        rule.as_mut()
                            .ok_or_else(|| StyleError::Unsupported {
                                element: "ElseFilter outside Rule".into(),
                                position: reader.buffer_position(),
                            })?
                            .else_filter = true;
                    }
                    "Stroke" | "Fill" => note_container(&mut rule, &name, &containers),
                    "Graphic"
                    | "GraphicFill"
                    | "GraphicStroke"
                    | "InitialGap"
                    | "ExternalGraphic"
                    | "OnlineResource"
                    | "Format"
                    | "Mark"
                    | "Label"
                    | "Halo"
                    | "Font"
                    | "LabelPlacement"
                    | "PointPlacement"
                    | "LinePlacement"
                    | "AnchorPoint"
                    | "AnchorPointX"
                    | "AnchorPointY"
                    | "Displacement"
                    | "DisplacementX"
                    | "DisplacementY"
                    | "PerpendicularOffset"
                    | "Rotation"
                    | "ColorMap"
                    | "ChannelSelection"
                    | "ContrastEnhancement"
                    | "Title"
                    | "Abstract"
                    | "Description"
                    | "Geometry"
                    | "PropertyName"
                    | "FeatureTypeName"
                    | "LayerFeatureConstraints"
                    | "FeatureTypeConstraint"
                    | "RemoteOWS"
                    | "Service"
                    | "Literal"
                    | "Function"
                    | "Priority"
                    | "Sub"
                    | "VendorOption"
                    | "Filter" => {}
                    other => {
                        return Err(StyleError::Unsupported {
                            element: other.to_owned(),
                            position: reader.buffer_position(),
                        });
                    }
                }
            }
            Ok(Event::Text(text)) => {
                if text.len() > limits.max_text_bytes {
                    return Err(StyleError::StructuralLimit);
                }
                if filter_region.is_some()
                    || transformation_region.is_some()
                    || label_region.is_some()
                {
                    continue;
                }
                if capture.is_some() {
                    let value = text
                        .decode()
                        .map_err(|e| StyleError::InvalidXml(e.to_string()))?
                        .into_owned();
                    if capture_text.len().saturating_add(value.len()) > limits.max_text_bytes {
                        return Err(StyleError::StructuralLimit);
                    }
                    capture_text.push_str(&value);
                }
            }
            Ok(Event::End(event)) => {
                let name = local_name(event.name().as_ref());
                if let Some((start, nested)) = label_region.as_mut() {
                    *nested = nested.saturating_sub(1);
                    if *nested == 0 {
                        let end = usize::try_from(reader.buffer_position())
                            .map_err(|_| StyleError::StructuralLimit)?;
                        let parameter = label_expression::parse(
                            input.get(*start..end).ok_or(StyleError::StructuralLimit)?,
                        )?;
                        let symbolizer = rule
                            .as_mut()
                            .and_then(|rule| rule.symbolizers.last_mut())
                            .filter(|symbolizer| symbolizer.kind == SymbolizerKind::Text)
                            .ok_or_else(|| StyleError::Unsupported {
                                element: "Label outside TextSymbolizer".into(),
                                position: reader.buffer_position(),
                            })?;
                        symbolizer.parameters.push(parameter);
                        label_region = None;
                    }
                    depth = depth.saturating_sub(1);
                    continue;
                }
                if let Some((start, nested)) = transformation_region.as_mut() {
                    *nested = nested.saturating_sub(1);
                    if *nested == 0 {
                        let start = *start;
                        let end = usize::try_from(reader.buffer_position())
                            .map_err(|_| StyleError::StructuralLimit)?;
                        transformation = Some(parse_transformation(&input[start..end])?);
                        transformation_region = None;
                    }
                    depth = depth.saturating_sub(1);
                    continue;
                }
                if let Some((start, nested)) = filter_region.as_mut() {
                    *nested = nested.saturating_sub(1);
                    if *nested == 0 {
                        let start = *start;
                        let end = usize::try_from(reader.buffer_position())
                            .map_err(|_| StyleError::StructuralLimit)?;
                        let filter = self_contained_filter(&input[start..end], &namespaces)?;
                        let target_rule = rule.as_mut().ok_or_else(|| StyleError::Unsupported {
                            element: "Filter outside Rule".into(),
                            position: reader.buffer_position(),
                        })?;
                        match parse_filter_xml(&filter, FilterLimits::default()) {
                            Ok(expression) => target_rule.filter = Some(expression),
                            Err(error) => match parse_geoserver_dispatch_filter(&filter) {
                                Some(GeoServerDispatchFilter::GeometryDimension(dimension)) => {
                                    target_rule.geometry_dimension = Some(dimension);
                                }
                                Some(GeoServerDispatchFilter::Coverage) => {}
                                None => {
                                    return Err(StyleError::InvalidFilter(error.to_string()));
                                }
                            },
                        }
                        filter_region = None;
                    }
                    depth = depth.saturating_sub(1);
                    continue;
                }
                if name == "Rule"
                    && let Some(value) = rule.take()
                {
                    style.rules.push(value);
                }
                let closes_capture = capture.as_deref() == Some(name.as_str())
                    || name == "Size" && capture.as_deref() == Some("conditional-size")
                    || matches!(
                        name.as_str(),
                        "CssParameter" | "SvgParameter" | "VendorOption"
                    );
                if closes_capture && let Some(field) = capture.take() {
                    assign_text(
                        &mut style,
                        rule.as_mut(),
                        if field == "Label" && label_property {
                            "label-property"
                        } else {
                            &field
                        },
                        std::mem::take(&mut capture_text),
                        &containers,
                    )?;
                }
                containers.pop();
                depth = depth.saturating_sub(1);
            }
            Ok(Event::DocType(_)) => return Err(StyleError::ForbiddenXml),
            Ok(Event::GeneralRef(reference)) => {
                let reference = reference
                    .decode()
                    .map_err(|error| StyleError::InvalidXml(error.to_string()))?;
                let value = match reference.as_ref() {
                    "amp" => "&",
                    "lt" => "<",
                    "gt" => ">",
                    "apos" => "'",
                    "quot" => "\"",
                    _ => return Err(StyleError::ForbiddenXml),
                };
                if capture.is_some() {
                    if capture_text.len().saturating_add(value.len()) > limits.max_text_bytes {
                        return Err(StyleError::StructuralLimit);
                    }
                    capture_text.push_str(value);
                }
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(error) => return Err(StyleError::InvalidXml(error.to_string())),
        }
    }
    if style.rules.is_empty() {
        return Err(StyleError::MissingRule);
    }
    if style.rules.iter().any(|rule| {
        matches!((rule.min_scale, rule.max_scale), (Some(minimum), Some(maximum)) if minimum > maximum)
    }) {
        return Err(StyleError::InvalidScaleRange);
    }
    Ok(style)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GeoServerDispatchFilter {
    GeometryDimension(u8),
    Coverage,
}

fn parse_geoserver_dispatch_filter(input: &[u8]) -> Option<GeoServerDispatchFilter> {
    let mut reader = Reader::from_reader(input);
    reader.config_mut().trim_text(true);
    let mut comparison_count = 0_u8;
    let mut functions = Vec::new();
    let mut literal = String::new();
    let mut in_literal = false;
    loop {
        match reader.read_event().ok()? {
            Event::Start(event) | Event::Empty(event) => {
                let name = local_name(event.name().as_ref());
                if !matches!(
                    name.as_str(),
                    "Filter" | "PropertyIsEqualTo" | "Function" | "Literal"
                ) {
                    return None;
                }
                if name == "PropertyIsEqualTo" {
                    comparison_count = comparison_count.checked_add(1)?;
                } else if name == "Function" {
                    let function = event.attributes().flatten().find_map(|attribute| {
                        (local_name(attribute.key.as_ref()) == "name")
                            .then(|| String::from_utf8_lossy(attribute.value.as_ref()).into_owned())
                    })?;
                    functions.push(function);
                } else if name == "Literal" {
                    in_literal = !event.is_empty();
                }
            }
            Event::Text(text) if in_literal => {
                literal.push_str(text.decode().ok()?.as_ref());
            }
            Event::End(event) => {
                if local_name(event.name().as_ref()) == "Literal" {
                    in_literal = false;
                }
            }
            Event::Eof => break,
            Event::Text(_) | Event::Decl(_) => {}
            _ => return None,
        }
    }
    if comparison_count != 1 {
        return None;
    }
    match functions.as_slice() {
        [dimension, geometry] if dimension == "dimension" && geometry == "geometry" => {
            let dimension = literal.trim().parse::<u8>().ok()?;
            (dimension <= 2).then_some(GeoServerDispatchFilter::GeometryDimension(dimension))
        }
        [coverage] if coverage == "isCoverage" && literal.trim().eq_ignore_ascii_case("true") => {
            Some(GeoServerDispatchFilter::Coverage)
        }
        _ => None,
    }
}

fn record_style_namespaces(
    reader: &Reader<&[u8]>,
    element: &BytesStart<'_>,
    namespaces: &mut std::collections::BTreeMap<String, String>,
) -> Result<(), StyleError> {
    for attribute in element.attributes() {
        let attribute = attribute.map_err(|error| StyleError::InvalidXml(error.to_string()))?;
        let key = std::str::from_utf8(attribute.key.as_ref())
            .map_err(|error| StyleError::InvalidXml(error.to_string()))?;
        let prefix = if key == "xmlns" {
            ""
        } else if let Some(prefix) = key.strip_prefix("xmlns:") {
            prefix
        } else {
            continue;
        };
        let value = attribute
            .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())
            .map_err(|error| StyleError::InvalidXml(error.to_string()))?
            .into_owned();
        if namespaces
            .insert(prefix.to_owned(), value.clone())
            .is_some_and(|existing| existing != value)
        {
            return Err(StyleError::InvalidXml(
                "conflicting namespace declaration".into(),
            ));
        }
    }
    Ok(())
}

fn self_contained_filter(
    input: &[u8],
    namespaces: &std::collections::BTreeMap<String, String>,
) -> Result<Vec<u8>, StyleError> {
    let mut reader = Reader::from_reader(input);
    let mut writer = Writer::new(Vec::new());
    let mut first = true;
    loop {
        let event = reader
            .read_event()
            .map_err(|error| StyleError::InvalidXml(error.to_string()))?
            .into_owned();
        match event {
            Event::Start(mut element) if first => {
                first = false;
                let declared = element
                    .attributes()
                    .map(|attribute| {
                        let attribute =
                            attribute.map_err(|error| StyleError::InvalidXml(error.to_string()))?;
                        std::str::from_utf8(attribute.key.as_ref())
                            .map(str::to_owned)
                            .map_err(|error| StyleError::InvalidXml(error.to_string()))
                    })
                    .collect::<Result<std::collections::BTreeSet<_>, _>>()?;
                for (prefix, namespace) in namespaces {
                    let key = if prefix.is_empty() {
                        "xmlns".to_owned()
                    } else {
                        format!("xmlns:{prefix}")
                    };
                    if !declared.contains(&key) {
                        element.push_attribute((key.as_str(), namespace.as_str()));
                    }
                }
                writer
                    .write_event(Event::Start(element))
                    .map_err(|error| StyleError::InvalidXml(error.to_string()))?;
            }
            Event::Eof => break,
            event => writer
                .write_event(event)
                .map_err(|error| StyleError::InvalidXml(error.to_string()))?,
        }
    }
    Ok(writer.into_inner())
}

fn local_name(name: &[u8]) -> String {
    let value = String::from_utf8_lossy(name);
    let local = value.rsplit(':').next().unwrap_or(&value);
    // GeoServer's long-standing CITE fixture contains these five SLD element
    // names in lower case. XML remains case-sensitive for every other name;
    // this is an explicit compatibility boundary rather than a general
    // case-insensitive parser.
    match local {
        "title" => "Title".to_owned(),
        "abstract" => "Abstract".to_owned(),
        "size" => "Size".to_owned(),
        "mark" => "Mark".to_owned(),
        "wellknownname" => "WellKnownName".to_owned(),
        _ => local.to_owned(),
    }
}

fn push_symbolizer(
    rule: &mut Option<Rule>,
    value: SymbolizerKind,
    position: u64,
) -> Result<(), StyleError> {
    rule.as_mut()
        .ok_or_else(|| StyleError::Unsupported {
            element: "symbolizer outside Rule".into(),
            position,
        })?
        .symbolizers
        .push(Symbolizer {
            kind: value,
            parameters: Vec::new(),
        });
    Ok(())
}

fn push_color_map_entry(
    rule: &mut Option<Rule>,
    event: &quick_xml::events::BytesStart<'_>,
    position: u64,
) -> Result<(), StyleError> {
    let symbolizer = rule
        .as_mut()
        .and_then(|rule| rule.symbolizers.last_mut())
        .filter(|symbolizer| symbolizer.kind == SymbolizerKind::Raster)
        .ok_or_else(|| StyleError::Unsupported {
            element: "ColorMapEntry outside RasterSymbolizer".into(),
            position,
        })?;
    let mut quantity = None;
    let mut color = None;
    let mut opacity = 1.0;
    let mut label = None;
    for attribute in event.attributes() {
        let attribute = attribute.map_err(|error| StyleError::InvalidXml(error.to_string()))?;
        let name = local_name(attribute.key.as_ref());
        let value = String::from_utf8_lossy(attribute.value.as_ref()).into_owned();
        match name.as_str() {
            // Signed: a no-data entry is often -9999 or the lowest float.
            "quantity" => {
                quantity = value
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|value| value.is_finite());
            }
            "color" => color = Some(parse_color("color", &value)?),
            "opacity" => opacity = parse_unit("opacity", &value)?,
            "label" => label = Some(value),
            other => {
                return Err(StyleError::Unsupported {
                    element: format!("ColorMapEntry attribute {other}"),
                    position,
                });
            }
        }
    }
    symbolizer
        .parameters
        .push(StyleParameter::ColorMapEntry(RasterColorMapEntry {
            quantity: quantity.ok_or_else(|| StyleError::InvalidNumber {
                element: "quantity".into(),
            })?,
            color: color.ok_or_else(|| StyleError::InvalidColor {
                element: "color".into(),
            })?,
            opacity,
            label,
        }));
    Ok(())
}

fn push_raster_contrast(
    rule: &mut Option<Rule>,
    enhancement: RasterContrastEnhancement,
    position: u64,
) -> Result<(), StyleError> {
    let symbolizer = rule
        .as_mut()
        .and_then(|rule| rule.symbolizers.last_mut())
        .filter(|symbolizer| symbolizer.kind == SymbolizerKind::Raster)
        .ok_or_else(|| StyleError::Unsupported {
            element: "ContrastEnhancement outside RasterSymbolizer".into(),
            position,
        })?;
    if symbolizer
        .parameters
        .iter()
        .any(|parameter| matches!(parameter, StyleParameter::RasterContrastEnhancement(_)))
    {
        return Err(StyleError::Unsupported {
            element: "duplicate ContrastEnhancement".into(),
            position,
        });
    }
    symbolizer
        .parameters
        .push(StyleParameter::RasterContrastEnhancement(enhancement));
    Ok(())
}

fn assign_text(
    style: &mut Style,
    rule: Option<&mut Rule>,
    field: &str,
    value: String,
    containers: &[String],
) -> Result<(), StyleError> {
    match (field, rule) {
        ("Name", Some(rule)) => rule.name = Some(value),
        ("Title", Some(rule)) => rule.title = Some(value),
        ("Name", None) if style.name.is_none() => style.name = Some(value),
        ("MinScaleDenominator", Some(rule)) => rule.min_scale = Some(parse_number(field, &value)?),
        ("MaxScaleDenominator", Some(rule)) => rule.max_scale = Some(parse_number(field, &value)?),
        (field, Some(rule)) => assign_parameter(rule, field, &value, containers)?,
        _ => {}
    }
    Ok(())
}

#[allow(clippy::too_many_lines)]
fn assign_parameter(
    rule: &mut Rule,
    field: &str,
    value: &str,
    containers: &[String],
) -> Result<(), StyleError> {
    let symbolizer = rule
        .symbolizers
        .last_mut()
        .ok_or_else(|| StyleError::Unsupported {
            element: format!("{field} outside symbolizer"),
            position: 0,
        })?;
    if containers
        .iter()
        .any(|value| value == "GraphicFill" || value == "GraphicStroke")
    {
        return assign_graphic(symbolizer, field, value, containers);
    }
    let in_stroke = containers.iter().any(|value| value == "Stroke");
    let in_fill = containers.iter().any(|value| value == "Fill");
    let in_font = containers.iter().any(|value| value == "Font");
    let parameter = match field.to_ascii_lowercase().as_str() {
        "group" => StyleParameter::LabelGroup(value.trim().parse().map_err(|_| {
            StyleError::Unsupported {
                element: "group".into(),
                position: 0,
            }
        })?),
        "goodnessoffit" => StyleParameter::LabelGoodnessOfFit(parse_unit(field, value)?),
        "labelobstacle" => StyleParameter::LabelObstacle(value.trim().parse().map_err(|_| {
            StyleError::Unsupported {
                element: "labelObstacle".into(),
                position: 0,
            }
        })?),
        "autowrap" | "maxdisplacement" => {
            let number = value
                .parse::<f64>()
                .map_err(|_| StyleError::InvalidNumber {
                    element: field.to_owned(),
                })?;
            if !number.is_finite() || !(0.0..=16_384.0).contains(&number) {
                return Err(StyleError::InvalidNumber {
                    element: field.to_owned(),
                });
            }
            if field.eq_ignore_ascii_case("maxdisplacement") {
                if number > 1024.0 {
                    return Err(StyleError::InvalidNumber {
                        element: field.to_owned(),
                    });
                }
                StyleParameter::LabelMaxDisplacement(number)
            } else {
                StyleParameter::LabelAutoWrap(number)
            }
        }
        "charspacing" | "spacearound" => {
            let number = value
                .parse::<f64>()
                .map_err(|_| StyleError::InvalidNumber {
                    element: field.to_owned(),
                })?;
            let range = if field.eq_ignore_ascii_case("charspacing") {
                -64.0..=64.0
            } else {
                -1.0..=1024.0
            };
            if !range.contains(&number) {
                return Err(StyleError::InvalidNumber {
                    element: field.to_owned(),
                });
            }
            if field.eq_ignore_ascii_case("charspacing") {
                StyleParameter::LabelCharSpacing(number)
            } else {
                StyleParameter::LabelSpaceAround(number)
            }
        }
        "inclusion" => match value.trim() {
            "legendOnly" => StyleParameter::LegendOnly,
            "mapOnly" => StyleParameter::MapOnly,
            "all" => return Ok(()),
            _ => {
                return Err(StyleError::Unsupported {
                    element: "inclusion".into(),
                    position: 0,
                });
            }
        },
        "recode-fill" => parse_recode(value)?,
        "conditional-size" => parse_conditional_size(value)?,
        "stroke" => StyleParameter::StrokeColor(parse_color_or_expression_fallback(field, value)?),
        "fill" if containers.iter().any(|container| container == "Halo") => {
            StyleParameter::HaloColor(parse_color_or_expression_fallback(field, value)?)
        }
        "radius" if containers.iter().any(|container| container == "Halo") => {
            let radius = parse_number(field, value)?;
            if !(0.0..=64.0).contains(&radius) {
                return Err(StyleError::InvalidNumber {
                    element: field.into(),
                });
            }
            StyleParameter::HaloRadius(radius)
        }
        "anchorpointx" => StyleParameter::TextAnchorX(parse_unit(field, value)?),
        "anchorpointy" => StyleParameter::TextAnchorY(parse_unit(field, value)?),
        "displacementx" => StyleParameter::TextDisplacementX(parse_displacement(field, value)?),
        "displacementy" => StyleParameter::TextDisplacementY(parse_displacement(field, value)?),
        "fill" => StyleParameter::FillColor(parse_color_or_expression_fallback(field, value)?),
        "stroke-width" => StyleParameter::StrokeWidth(parse_number(field, value)?),
        "stroke-linecap" => {
            StyleParameter::StrokeLineCap(match value.trim().to_ascii_lowercase().as_str() {
                "butt" => StrokeLineCap::Butt,
                "round" => StrokeLineCap::Round,
                "square" => StrokeLineCap::Square,
                _ => {
                    return Err(StyleError::Unsupported {
                        element: "style parameter stroke-linecap".into(),
                        position: 0,
                    });
                }
            })
        }
        "stroke-linejoin" => {
            StyleParameter::StrokeLineJoin(match value.trim().to_ascii_lowercase().as_str() {
                "miter" => StrokeLineJoin::Miter,
                "round" => StrokeLineJoin::Round,
                "bevel" => StrokeLineJoin::Bevel,
                _ => {
                    return Err(StyleError::Unsupported {
                        element: "style parameter stroke-linejoin".into(),
                        position: 0,
                    });
                }
            })
        }
        "stroke-dasharray" => StyleParameter::StrokeDashArray(parse_dash_array(field, value)?),
        "stroke-dashoffset" => {
            parse_number(field, value)?;
            return Ok(());
        }
        "stroke-opacity" => StyleParameter::StrokeOpacity(parse_unit(field, value)?),
        "fill-opacity" if containers.iter().any(|container| container == "Halo") => {
            StyleParameter::HaloOpacity(parse_unit(field, value)?)
        }
        "fill-opacity" => StyleParameter::FillOpacity(parse_unit(field, value)?),
        "opacity" if in_stroke => StyleParameter::StrokeOpacity(parse_unit(field, value)?),
        "opacity" if in_fill => StyleParameter::FillOpacity(parse_unit(field, value)?),
        "opacity" => StyleParameter::SymbolOpacity(parse_unit(field, value)?),
        "size" => StyleParameter::Size(parse_number_or_expression_fallback(field, value)?),
        "font-size" if in_font => {
            StyleParameter::Size(parse_number_or_expression_fallback(field, value)?)
        }
        "font-family" if in_font => StyleParameter::FontFamily(value.to_owned()),
        "font-weight" if in_font => StyleParameter::FontWeight(value.to_owned()),
        "font-style" if in_font => return Ok(()),
        "wellknownname" if value.starts_with("${") => StyleParameter::WellKnownNameExpression(
            inline_expression::parse(value).ok_or_else(|| StyleError::Unsupported {
                element: "mark expression".into(),
                position: 0,
            })?,
        ),
        "wellknownname" => StyleParameter::WellKnownName(value.to_owned()),
        "label" => StyleParameter::Label(value.to_owned()),
        "label-property" => StyleParameter::LabelProperty(value.to_owned()),
        "sourcechannelname" => {
            let channel = containers
                .iter()
                .rev()
                .find_map(|container| match container.as_str() {
                    "RedChannel" => Some(RasterChannel::Red),
                    "GreenChannel" => Some(RasterChannel::Green),
                    "BlueChannel" => Some(RasterChannel::Blue),
                    "GrayChannel" => Some(RasterChannel::Gray),
                    _ => None,
                })
                .ok_or_else(|| StyleError::Unsupported {
                    element: "SourceChannelName outside channel".into(),
                    position: 0,
                })?;
            let band = value
                .parse::<usize>()
                .ok()
                .filter(|band| *band > 0)
                .ok_or_else(|| StyleError::InvalidNumber {
                    element: "SourceChannelName".into(),
                })?;
            StyleParameter::RasterChannel { channel, band }
        }
        "gammavalue" => {
            let gamma = parse_number(field, value)?;
            if gamma <= 0.0 {
                return Err(StyleError::InvalidNumber {
                    element: field.to_owned(),
                });
            }
            StyleParameter::RasterContrastEnhancement(RasterContrastEnhancement::Gamma(gamma))
        }
        other => {
            return Err(StyleError::Unsupported {
                element: format!("style parameter {other}"),
                position: 0,
            });
        }
    };
    if matches!(parameter, StyleParameter::RasterContrastEnhancement(_))
        && symbolizer
            .parameters
            .iter()
            .any(|existing| matches!(existing, StyleParameter::RasterContrastEnhancement(_)))
    {
        return Err(StyleError::Unsupported {
            element: "duplicate ContrastEnhancement".into(),
            position: 0,
        });
    }
    symbolizer.parameters.push(parameter);
    Ok(())
}

fn known_css_parameter(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "stroke"
            | "stroke-width"
            | "stroke-opacity"
            | "stroke-linecap"
            | "stroke-linejoin"
            | "stroke-dasharray"
            | "stroke-dashoffset"
            | "fill"
            | "fill-opacity"
            | "opacity"
            | "size"
            | "font-family"
            | "font-size"
            | "font-style"
            | "font-weight"
    )
}

/// Records the `Fill` and `Stroke` of a symbolizer and opens a `GraphicFill` / `GraphicStroke`
/// pattern; those inside a graphic (mark, halo) belong to the graphic, not the symbolizer.
fn note_container(rule: &mut Option<Rule>, name: &str, parents: &[String]) {
    let Some(symbolizer) = rule.as_mut().and_then(|rule| rule.symbolizers.last_mut()) else {
        return;
    };
    let in_graphic = parents.iter().any(|parent| {
        matches!(
            parent.as_str(),
            "Graphic" | "Mark" | "Halo" | "GraphicFill" | "GraphicStroke" | "LegendGraphic"
        )
    });
    if in_graphic {
        return;
    }
    let parent = parents.last().map(String::as_str);
    let parameter = match (name, parent) {
        ("Fill", _) => StyleParameter::HasFill,
        ("Stroke", _) => StyleParameter::HasStroke,
        ("GraphicFill", Some("Fill")) => StyleParameter::GraphicFill(GraphicPattern::default()),
        ("GraphicStroke", Some("Stroke")) => {
            StyleParameter::GraphicStroke(GraphicPattern::default())
        }
        _ => return,
    };
    symbolizer.parameters.push(parameter);
}

/// A value inside a `GraphicFill` / `GraphicStroke` goes to that pattern (dropped when the pattern is
/// one this renderer does not draw, such as a graphic fill of a stroke).
fn assign_graphic(
    symbolizer: &mut Symbolizer,
    field: &str,
    value: &str,
    containers: &[String],
) -> Result<(), StyleError> {
    let stroke_kind = containers
        .iter()
        .rev()
        .find(|container| *container == "GraphicFill" || *container == "GraphicStroke")
        .is_some_and(|container| container == "GraphicStroke");
    let Some(pattern) =
        symbolizer
            .parameters
            .iter_mut()
            .rev()
            .find_map(|parameter| match parameter {
                StyleParameter::GraphicFill(pattern) if !stroke_kind => Some(pattern),
                StyleParameter::GraphicStroke(pattern) if stroke_kind => Some(pattern),
                _ => None,
            })
    else {
        return Ok(());
    };
    let in_mark = containers.iter().any(|container| container == "Mark");
    let in_stroke = in_mark
        && containers
            .iter()
            .rev()
            .take_while(|container| *container != "Mark")
            .any(|container| container == "Stroke");
    let in_fill = in_mark
        && containers
            .iter()
            .rev()
            .take_while(|container| *container != "Mark")
            .any(|container| container == "Fill");
    match field.to_ascii_lowercase().as_str() {
        "wellknownname" => pattern.mark = Some(value.trim().to_owned()),
        "size" => pattern.size = value.trim().parse::<f64>().ok().filter(|size| *size > 0.0),
        "gap" => pattern.gap = value.trim().parse::<f64>().ok().filter(|gap| *gap >= 0.0),
        "fill" => pattern.fill = Some(parse_color_or_expression_fallback(field, value)?),
        "stroke" => pattern.stroke = Some(parse_color_or_expression_fallback(field, value)?),
        "stroke-width" => pattern.stroke_width = Some(parse_number(field, value)?),
        "fill-opacity" => pattern.fill_opacity = Some(parse_unit(field, value)?),
        "stroke-opacity" => pattern.stroke_opacity = Some(parse_unit(field, value)?),
        "opacity" if in_stroke => pattern.stroke_opacity = Some(parse_unit(field, value)?),
        "opacity" if in_fill => pattern.fill_opacity = Some(parse_unit(field, value)?),
        "opacity" => pattern.opacity = Some(parse_unit(field, value)?),
        // Line joins, caps, dashes and rotation of a mark are not drawn.
        _ => {}
    }
    Ok(())
}

fn parse_unit(element: &str, value: &str) -> Result<f64, StyleError> {
    parse_number(element, value).and_then(|number| {
        (number <= 1.0)
            .then_some(number)
            .ok_or_else(|| StyleError::InvalidNumber {
                element: element.to_owned(),
            })
    })
}

fn parse_dash_array(element: &str, value: &str) -> Result<Vec<f64>, StyleError> {
    let values = value
        .split(|character: char| character.is_ascii_whitespace() || character == ',')
        .filter(|part| !part.is_empty())
        .map(|part| parse_number(element, part))
        .collect::<Result<Vec<_>, _>>()?;
    if values.is_empty() || values.len() > 32 || values.iter().all(|value| *value == 0.0) {
        return Err(StyleError::InvalidNumber {
            element: element.to_owned(),
        });
    }
    Ok(values)
}

fn parse_color(element: &str, value: &str) -> Result<Color, StyleError> {
    let hex = value
        .strip_prefix('#')
        .or_else(|| value.strip_prefix("0x"))
        .or_else(|| value.strip_prefix("0X"))
        .ok_or_else(|| StyleError::InvalidColor {
            element: element.to_owned(),
        })?;
    if hex.len() != 6 || !hex.is_ascii() {
        return Err(StyleError::InvalidColor {
            element: element.to_owned(),
        });
    }
    let component = |range: std::ops::Range<usize>| {
        u8::from_str_radix(&hex[range], 16).map_err(|_| StyleError::InvalidColor {
            element: element.to_owned(),
        })
    };
    Ok(Color {
        red: component(0..2)?,
        green: component(2..4)?,
        blue: component(4..6)?,
    })
}

fn parse_color_or_expression_fallback(element: &str, value: &str) -> Result<Color, StyleError> {
    parse_color(element, value.trim()).or_else(|_| {
        value
            .split('\u{1f}')
            .skip(1)
            .find_map(|literal| parse_color(element, literal.trim()).ok())
            .ok_or_else(|| StyleError::InvalidColor {
                element: element.to_owned(),
            })
    })
}

fn expression_arguments(value: &str) -> Result<Vec<&str>, StyleError> {
    let args: Vec<_> = value.split('\u{1f}').map(str::trim).collect();
    if args.len() > 257
        || args
            .first()
            .is_none_or(|name| name.is_empty() || name.len() > 256)
    {
        return Err(StyleError::StructuralLimit);
    }
    Ok(args)
}

fn parse_recode(value: &str) -> Result<StyleParameter, StyleError> {
    let args = expression_arguments(value)?;
    if args.len() < 3 || args.len().is_multiple_of(2) {
        return Err(StyleError::Unsupported {
            element: "Recode arguments".into(),
            position: 0,
        });
    }
    let entries = args[1..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| Ok((pair[0].to_owned(), parse_color("Recode", pair[1])?)))
        .collect::<Result<_, StyleError>>()?;
    Ok(StyleParameter::FillRecode {
        property: args[0].into(),
        entries,
    })
}

fn parse_conditional_size(value: &str) -> Result<StyleParameter, StyleError> {
    let args = expression_arguments(value)?;
    let [property, equals, when_true, when_false] = args.as_slice() else {
        return Err(StyleError::Unsupported {
            element: "if_then_else arguments".into(),
            position: 0,
        });
    };
    Ok(StyleParameter::ConditionalSize {
        property: (*property).into(),
        equals: (*equals).into(),
        when_true: parse_number("if_then_else", when_true)?,
        when_false: parse_number("if_then_else", when_false)?,
    })
}

fn parse_displacement(element: &str, value: &str) -> Result<f64, StyleError> {
    value
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite() && value.abs() <= 65_536.0)
        .ok_or_else(|| StyleError::InvalidNumber {
            element: element.into(),
        })
}

fn parse_number(element: &str, value: &str) -> Result<f64, StyleError> {
    value
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite() && *value >= 0.0)
        .ok_or_else(|| StyleError::InvalidNumber {
            element: element.to_owned(),
        })
}

fn parse_number_or_expression_fallback(element: &str, value: &str) -> Result<f64, StyleError> {
    parse_number(element, value.trim()).or_else(|_| {
        value
            .split('\u{1f}')
            .skip(1)
            .filter_map(|literal| parse_number(element, literal.trim()).ok())
            .last()
            .ok_or_else(|| StyleError::InvalidNumber {
                element: element.to_owned(),
            })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn color_map_quantities_may_be_negative_but_not_infinite() {
        let sld = |quantity: &str| {
            parse_sld(format!(r##"<StyledLayerDescriptor><Rule><RasterSymbolizer><ColorMap><ColorMapEntry color="#ffffff" quantity="{quantity}" opacity="0.0"/></ColorMap></RasterSymbolizer></Rule></StyledLayerDescriptor>"##).as_bytes(), ParseLimits::default())
        };
        for (text, value) in [("-9999", -9999.0), ("-3.40282e+38", -3.40282e38)] {
            assert!(matches!(
                &sld(text).unwrap().rules[0].symbolizers[0].parameters[0],
                StyleParameter::ColorMapEntry(entry) if (entry.quantity - value).abs() < 1.0
            ));
        }
        assert!(sld("-inf").is_err());
    }
    #[test]
    fn retains_font_placement_halo_and_join_without_changing_label_fill() {
        let style=parse_sld(br#"<StyledLayerDescriptor><Rule><TextSymbolizer><Label>A</Label><Font><CssParameter name="font-family">DejaVu Sans</CssParameter><CssParameter name="font-weight">bold</CssParameter><CssParameter name="font-size">14</CssParameter></Font><LabelPlacement><PointPlacement><Displacement><DisplacementY>-15</DisplacementY></Displacement></PointPlacement></LabelPlacement><Fill><CssParameter name="fill">#0000ff</CssParameter></Fill><Halo><Radius>2</Radius><Fill><CssParameter name="fill">#ffffff</CssParameter><CssParameter name="fill-opacity">0.5</CssParameter></Fill></Halo></TextSymbolizer><LineSymbolizer><Stroke><CssParameter name="stroke-linejoin">bevel</CssParameter></Stroke></LineSymbolizer></Rule></StyledLayerDescriptor>"#,ParseLimits::default()).unwrap();
        let parameters = &style.rules[0].symbolizers[0].parameters;
        assert!(parameters.contains(&StyleParameter::TextDisplacementY(-15.0)));
        assert!(parameters.contains(&StyleParameter::FontWeight("bold".into())));
        assert!(parameters.contains(&StyleParameter::HaloRadius(2.0)));
        assert!(parameters.contains(&StyleParameter::HaloOpacity(0.5)));
        assert_eq!(
            parameters
                .iter()
                .filter(|p| matches!(p, StyleParameter::FillColor(_)))
                .count(),
            1
        );
        assert!(
            style.rules[0].symbolizers[1]
                .parameters
                .contains(&StyleParameter::StrokeLineJoin(StrokeLineJoin::Bevel))
        );
    }

    #[test]
    fn fills_env_functions_from_the_request() {
        let sld = r#"<Fill><CssParameter name="fill"><ogc:Function name="env"><ogc:Literal>color</ogc:Literal><ogc:Literal>#0000FF</ogc:Literal></ogc:Function></CssParameter></Fill><Size><Function name="env"><Literal>size</Literal></Function></Size><X><ogc:Function name="env"><ogc:Literal>other</ogc:Literal><ogc:Literal>1</ogc:Literal></ogc:Function></X>"#;
        let env = std::collections::BTreeMap::from([
            ("color".to_owned(), "#FF0000".to_owned()),
            ("SIZE".to_owned(), "12".to_owned()),
        ]);
        let filled = apply_env(sld, &env);
        assert!(
            filled.contains(
                r#"<CssParameter name="fill"><ogc:Literal>#FF0000</ogc:Literal></CssParameter>"#
            ),
            "{filled}"
        );
        assert!(
            filled.contains("<Size><Literal>12</Literal></Size>"),
            "{filled}"
        );
        assert!(
            filled.contains(r#"<ogc:Function name="env"><ogc:Literal>other</ogc:Literal>"#),
            "names not given are kept"
        );
        let unsafe_value =
            std::collections::BTreeMap::from([("color".to_owned(), "</x><y>".to_owned())]);
        assert!(apply_env(sld, &unsafe_value).contains("&lt;/x&gt;&lt;y&gt;"));
        assert!(matches!(
            apply_env(sld, &std::collections::BTreeMap::new()),
            std::borrow::Cow::Borrowed(_)
        ));
    }

    #[test]
    fn reads_rendering_transformations_per_feature_type_style() {
        let xml = br#"<StyledLayerDescriptor xmlns:ogc="http://www.opengis.net/ogc"><NamedLayer><UserStyle>
<FeatureTypeStyle><Transformation><ogc:Function name="vec:Heatmap"><ogc:Function name="parameter"><ogc:Literal>data</ogc:Literal></ogc:Function><ogc:Function name="parameter"><ogc:Literal>weightAttr</ogc:Literal><ogc:Literal>pop2000</ogc:Literal></ogc:Function><ogc:Function name="parameter"><ogc:Literal>radiusPixels</ogc:Literal><ogc:Function name="env"><ogc:Literal>radius</ogc:Literal><ogc:Literal>100</ogc:Literal></ogc:Function></ogc:Function><ogc:Function name="parameter"><ogc:Literal>outputWidth</ogc:Literal><ogc:Function name="env"><ogc:Literal>wms_width</ogc:Literal></ogc:Function></ogc:Function></ogc:Function></Transformation>
<Rule><RasterSymbolizer><Opacity>0.6</Opacity></RasterSymbolizer></Rule></FeatureTypeStyle>
<FeatureTypeStyle><Rule><PointSymbolizer/></Rule></FeatureTypeStyle></UserStyle></NamedLayer></StyledLayerDescriptor>"#;
        let style = parse_sld(xml, ParseLimits::default()).unwrap();
        assert_eq!(style.rules.len(), 2);
        let transformation = style.rules[0].transformation.as_ref().unwrap();
        assert_eq!(transformation.process, "vec:Heatmap");
        // `data` alone and `env(...)` without a default are not parameters; an env default is.
        assert_eq!(
            transformation.parameters,
            std::collections::BTreeMap::from([
                ("radiusPixels".to_owned(), "100".to_owned()),
                ("weightAttr".to_owned(), "pop2000".to_owned()),
            ])
        );
        assert_eq!(
            style.rules[1].transformation, None,
            "the next FeatureTypeStyle has none"
        );
    }

    #[test]
    fn component_identifier_is_stable() {
        assert_eq!(COMPONENT, "style");
    }

    #[test]
    fn parses_bounded_raster_contrast_enhancement() {
        let normalized = parse_sld(
            br"<StyledLayerDescriptor><Rule><RasterSymbolizer><ContrastEnhancement><Normalize/></ContrastEnhancement></RasterSymbolizer></Rule></StyledLayerDescriptor>",
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(
            normalized.rules[0].symbolizers[0].parameters,
            vec![StyleParameter::RasterContrastEnhancement(
                RasterContrastEnhancement::Normalize
            )]
        );

        let gamma = parse_sld(
            br"<StyledLayerDescriptor><Rule><RasterSymbolizer><ContrastEnhancement><GammaValue>0.5</GammaValue></ContrastEnhancement></RasterSymbolizer></Rule></StyledLayerDescriptor>",
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(
            gamma.rules[0].symbolizers[0].parameters,
            vec![StyleParameter::RasterContrastEnhancement(
                RasterContrastEnhancement::Gamma(0.5)
            )]
        );

        for invalid in [
            br"<StyledLayerDescriptor><Rule><RasterSymbolizer><ContrastEnhancement><GammaValue>0</GammaValue></ContrastEnhancement></RasterSymbolizer></Rule></StyledLayerDescriptor>".as_slice(),
            br"<StyledLayerDescriptor><Rule><RasterSymbolizer><ContrastEnhancement><Normalize/><GammaValue>2</GammaValue></ContrastEnhancement></RasterSymbolizer></Rule></StyledLayerDescriptor>".as_slice(),
        ] {
            assert!(parse_sld(invalid, ParseLimits::default()).is_err());
        }
    }

    #[test]
    fn parses_namespaced_rules_scales_and_core_symbolizers() {
        let xml = br#"<sld:StyledLayerDescriptor xmlns:sld="http://www.opengis.net/sld"><sld:NamedLayer><sld:Name>roads</sld:Name><sld:UserStyle><sld:FeatureTypeStyle><sld:Rule><sld:Name>primary</sld:Name><sld:MinScaleDenominator>1000</sld:MinScaleDenominator><sld:LineSymbolizer><sld:Stroke/></sld:LineSymbolizer><sld:TextSymbolizer><sld:Label/></sld:TextSymbolizer></sld:Rule></sld:FeatureTypeStyle></sld:UserStyle></sld:NamedLayer></sld:StyledLayerDescriptor>"#;
        let style = parse_sld(xml, ParseLimits::default()).unwrap();
        assert_eq!(style.name.as_deref(), Some("roads"));
        assert_eq!(style.rules[0].name.as_deref(), Some("primary"));
        assert_eq!(style.rules[0].min_scale, Some(1000.0));
        assert_eq!(
            style.rules[0].symbolizers,
            vec![
                Symbolizer {
                    kind: SymbolizerKind::Line,
                    parameters: vec![StyleParameter::HasStroke]
                },
                Symbolizer {
                    kind: SymbolizerKind::Text,
                    parameters: vec![]
                }
            ]
        );
    }

    #[test]
    fn parses_typed_paint_and_symbol_parameters() {
        let xml = br#"<StyledLayerDescriptor><NamedLayer><UserStyle><FeatureTypeStyle><Rule><PolygonSymbolizer><Fill><CssParameter name="fill">#12aBef</CssParameter><CssParameter name="fill-opacity">0.5</CssParameter></Fill><Stroke><SvgParameter name="stroke">#000000</SvgParameter><SvgParameter name="stroke-width">2.5</SvgParameter></Stroke></PolygonSymbolizer></Rule></FeatureTypeStyle></UserStyle></NamedLayer></StyledLayerDescriptor>"#;
        let style = parse_sld(xml, ParseLimits::default()).unwrap();
        assert_eq!(
            style.rules[0].symbolizers[0].parameters,
            vec![
                StyleParameter::HasFill,
                StyleParameter::FillColor(Color {
                    red: 0x12,
                    green: 0xab,
                    blue: 0xef
                }),
                StyleParameter::FillOpacity(0.5),
                StyleParameter::HasStroke,
                StyleParameter::StrokeColor(Color {
                    red: 0,
                    green: 0,
                    blue: 0
                }),
                StyleParameter::StrokeWidth(2.5)
            ]
        );
    }

    #[test]
    fn accepts_explicit_legacy_lowercase_cite_elements() {
        let xml = br#"<StyledLayerDescriptor><NamedLayer><title>fixture</title><abstract>legacy</abstract><UserStyle><FeatureTypeStyle><Rule><PolygonSymbolizer><Fill><GraphicFill><Graphic><size>10</size><mark><wellknownname>circle</wellknownname><Fill><CssParameter name="fill">#FFFF00</CssParameter></Fill></mark></Graphic></GraphicFill></Fill></PolygonSymbolizer></Rule></FeatureTypeStyle></UserStyle></NamedLayer></StyledLayerDescriptor>"#;
        let style = parse_sld(xml, ParseLimits::default()).unwrap();
        assert_eq!(style.rules.len(), 1);
        assert_eq!(style.rules[0].symbolizers.len(), 1);
        // The mark of a graphic fill is the pattern's, not the polygon's own fill.
        assert_eq!(
            style.rules[0].symbolizers[0].parameters,
            vec![
                StyleParameter::HasFill,
                StyleParameter::GraphicFill(GraphicPattern {
                    mark: Some("circle".into()),
                    size: Some(10.0),
                    fill: Some(Color {
                        red: 0xff,
                        green: 0xff,
                        blue: 0
                    }),
                    ..GraphicPattern::default()
                })
            ]
        );
    }

    #[test]
    fn graphic_fills_and_strokes_keep_their_marks_apart_from_the_symbolizer() {
        // GeoServer's topp:states "pophatch": slashes in a polygon, outlined in grey.
        let xml = br#"<StyledLayerDescriptor><NamedLayer><UserStyle><FeatureTypeStyle><Rule><PolygonSymbolizer><Fill><GraphicFill><Graphic><Mark><WellKnownName>shape://slash</WellKnownName><Stroke><CssParameter name="stroke">#0000FF</CssParameter><CssParameter name="stroke-width">2</CssParameter></Stroke></Mark><Size>8</Size></Graphic></GraphicFill></Fill><Stroke><CssParameter name="stroke">#808080</CssParameter></Stroke></PolygonSymbolizer><LineSymbolizer><Stroke><GraphicStroke><Graphic><Mark><WellKnownName>circle</WellKnownName><Fill><CssParameter name="fill">#FF0000</CssParameter></Fill></Mark><Size>6</Size></Graphic><Gap>4</Gap></GraphicStroke></Stroke></LineSymbolizer></Rule></FeatureTypeStyle></UserStyle></NamedLayer></StyledLayerDescriptor>"#;
        let style = parse_sld(xml, ParseLimits::default()).unwrap();
        let symbolizers = &style.rules[0].symbolizers;
        assert_eq!(
            symbolizers[0].parameters,
            vec![
                StyleParameter::HasFill,
                StyleParameter::GraphicFill(GraphicPattern {
                    mark: Some("shape://slash".into()),
                    size: Some(8.0),
                    stroke: Some(Color {
                        red: 0,
                        green: 0,
                        blue: 0xff
                    }),
                    stroke_width: Some(2.0),
                    ..GraphicPattern::default()
                }),
                StyleParameter::HasStroke,
                StyleParameter::StrokeColor(Color {
                    red: 0x80,
                    green: 0x80,
                    blue: 0x80
                })
            ]
        );
        assert_eq!(
            symbolizers[1].parameters,
            vec![
                StyleParameter::HasStroke,
                StyleParameter::GraphicStroke(GraphicPattern {
                    mark: Some("circle".into()),
                    size: Some(6.0),
                    fill: Some(Color {
                        red: 0xff,
                        green: 0,
                        blue: 0
                    }),
                    gap: Some(4.0),
                    ..GraphicPattern::default()
                })
            ]
        );
    }

    #[test]
    fn preserves_catalog_expressions_and_line_join() {
        let xml = br#"<StyledLayerDescriptor xmlns:ogc="http://www.opengis.net/ogc"><NamedLayer><UserStyle><FeatureTypeStyle><Rule><PolygonSymbolizer><Fill><CssParameter name="fill"><ogc:Function name="Recode"><ogc:PropertyName>class</ogc:PropertyName><ogc:Literal>1</ogc:Literal><ogc:Literal>#8dd3c7</ogc:Literal><ogc:Literal>2</ogc:Literal><ogc:Literal>#ffffb3</ogc:Literal></ogc:Function></CssParameter></Fill><Stroke><CssParameter name="stroke">0xAAAAAA</CssParameter><CssParameter name="stroke-linejoin">round</CssParameter></Stroke></PolygonSymbolizer><PointSymbolizer><Graphic><Size><ogc:Function name="if_then_else"><ogc:Function name="equalTo"><ogc:PropertyName>class</ogc:PropertyName><ogc:Literal>capital</ogc:Literal></ogc:Function><ogc:Literal>8</ogc:Literal><ogc:Literal>6</ogc:Literal></ogc:Function></Size></Graphic></PointSymbolizer></Rule></FeatureTypeStyle></UserStyle></NamedLayer></StyledLayerDescriptor>"#;
        let style = parse_sld(xml, ParseLimits::default()).unwrap();
        assert!(
            style.rules[0].symbolizers[0]
                .parameters
                .iter().any(|parameter| matches!(parameter,StyleParameter::FillRecode {property,entries} if property=="class" && entries.len()==2))
        );
        assert!(
            style.rules[0].symbolizers[0]
                .parameters
                .contains(&StyleParameter::StrokeColor(Color {
                    red: 0xaa,
                    green: 0xaa,
                    blue: 0xaa,
                }))
        );
        assert!(style.rules[0].symbolizers[1].parameters.contains(
            &StyleParameter::ConditionalSize {
                property: "class".into(),
                equals: "capital".into(),
                when_true: 8.0,
                when_false: 6.0,
            }
        ));
    }

    #[test]
    fn parses_rule_filter_into_shared_bounded_ast() {
        let xml = br#"<StyledLayerDescriptor xmlns:ogc="http://www.opengis.net/ogc"><NamedLayer><UserStyle><FeatureTypeStyle><Rule><ogc:Filter><ogc:PropertyIsEqualTo><ogc:PropertyName>class</ogc:PropertyName><ogc:Literal>primary</ogc:Literal></ogc:PropertyIsEqualTo></ogc:Filter><LineSymbolizer/></Rule></FeatureTypeStyle></UserStyle></NamedLayer></StyledLayerDescriptor>"#;
        let style = parse_sld(xml, ParseLimits::default()).unwrap();
        assert_eq!(
            style.rules[0].filter,
            Some(Expression::Compare {
                property: "class".into(),
                operator: tastegeo_filter::ComparisonOperator::Equal,
                literal: tastegeo_filter::LiteralValue::String("primary".into()),
            })
        );

        let foreign = br#"<StyledLayerDescriptor xmlns:x="urn:foreign"><Rule><x:Filter><x:Include/></x:Filter><LineSymbolizer/></Rule></StyledLayerDescriptor>"#;
        assert!(matches!(
            parse_sld(foreign, ParseLimits::default()),
            Err(StyleError::InvalidFilter(_))
        ));
    }

    #[test]
    fn parses_only_bounded_geoserver_generic_dispatch_filters() {
        let xml = br#"<StyledLayerDescriptor xmlns:ogc="http://www.opengis.net/ogc"><NamedLayer><UserStyle><FeatureTypeStyle>
          <Rule><ogc:Filter><ogc:PropertyIsEqualTo><ogc:Function name="isCoverage"/><ogc:Literal>true</ogc:Literal></ogc:PropertyIsEqualTo></ogc:Filter><RasterSymbolizer/></Rule>
          <Rule><ogc:Filter><ogc:PropertyIsEqualTo><ogc:Function name="dimension"><ogc:Function name="geometry"/></ogc:Function><ogc:Literal>2</ogc:Literal></ogc:PropertyIsEqualTo></ogc:Filter><PolygonSymbolizer/></Rule>
        </FeatureTypeStyle></UserStyle></NamedLayer></StyledLayerDescriptor>"#;
        let parsed = parse_sld(xml, ParseLimits::default()).unwrap();
        assert_eq!(parsed.rules.len(), 2);
        assert_eq!(parsed.rules[0].geometry_dimension, None);
        assert_eq!(parsed.rules[1].geometry_dimension, Some(2));

        let unbounded = br#"<StyledLayerDescriptor xmlns:ogc="http://www.opengis.net/ogc"><Rule><ogc:Filter><ogc:PropertyIsEqualTo><ogc:Function name="env"/><ogc:Literal>true</ogc:Literal></ogc:PropertyIsEqualTo></ogc:Filter><PointSymbolizer/></Rule></StyledLayerDescriptor>"#;
        assert!(matches!(
            parse_sld(unbounded, ParseLimits::default()),
            Err(StyleError::InvalidFilter(_))
        ));
    }

    #[test]
    fn accepts_standard_text_label_placement_containers() {
        let xml = br#"<StyledLayerDescriptor xmlns:ogc="http://www.opengis.net/ogc"><NamedLayer><UserStyle><FeatureTypeStyle><Rule><Title>&lt; 4M &amp; active</Title><ogc:Filter><ogc:PropertyIsBetween><ogc:PropertyName>PERSONS</ogc:PropertyName><ogc:LowerBoundary><ogc:Literal>2000000</ogc:Literal></ogc:LowerBoundary><ogc:UpperBoundary><ogc:Literal>4000000</ogc:Literal></ogc:UpperBoundary></ogc:PropertyIsBetween></ogc:Filter><PolygonSymbolizer><Fill><CssParameter name="fill">#FF4D4D</CssParameter></Fill></PolygonSymbolizer></Rule><Rule><TextSymbolizer><Label><ogc:PropertyName>STATE_ABBR</ogc:PropertyName></Label><Font><CssParameter name="font-family">Times New Roman</CssParameter><CssParameter name="font-style">Normal</CssParameter><CssParameter name="font-size">14</CssParameter></Font><LabelPlacement><PointPlacement><AnchorPoint><AnchorPointX>0.5</AnchorPointX><AnchorPointY>0.5</AnchorPointY></AnchorPoint><Displacement><DisplacementX>0</DisplacementX><DisplacementY>0</DisplacementY></Displacement><Rotation>0</Rotation></PointPlacement></LabelPlacement></TextSymbolizer></Rule></FeatureTypeStyle></UserStyle></NamedLayer></StyledLayerDescriptor>"#;
        let style = parse_sld(xml, ParseLimits::default()).unwrap();
        assert_eq!(style.rules.len(), 2);
        assert!(style.rules[0].filter.is_some());
        assert_eq!(style.rules[1].symbolizers[0].kind, SymbolizerKind::Text);
        assert!(
            style.rules[1].symbolizers[0]
                .parameters
                .contains(&StyleParameter::Size(14.0))
        );
    }

    #[test]
    fn accepts_feature_type_name_and_bounded_vendor_options_from_catalog_styles() {
        let xml = br#"<StyledLayerDescriptor xmlns:ogc="http://www.opengis.net/ogc"><NamedLayer><UserStyle><FeatureTypeStyle><FeatureTypeName>tiger:poly_landmarks</FeatureTypeName><Rule><PolygonSymbolizer><Fill><CssParameter name="fill"><ogc:Literal>#808080</ogc:Literal></CssParameter></Fill></PolygonSymbolizer><TextSymbolizer><Label><ogc:PropertyName>LANDMARK</ogc:PropertyName></Label><VendorOption name="spaceAround">-1</VendorOption><VendorOption name="autoWrap">60</VendorOption></TextSymbolizer></Rule></FeatureTypeStyle></UserStyle></NamedLayer></StyledLayerDescriptor>"#;
        let style = parse_sld(xml, ParseLimits::default()).unwrap();
        assert_eq!(style.rules.len(), 1);
        assert_eq!(style.rules[0].symbolizers.len(), 2);
        assert_eq!(style.rules[0].symbolizers[1].kind, SymbolizerKind::Text);
        assert!(
            style.rules[0].symbolizers[1]
                .parameters
                .contains(&StyleParameter::LabelSpaceAround(-1.0))
        );
        assert!(
            style.rules[0].symbolizers[1]
                .parameters
                .contains(&StyleParameter::LabelAutoWrap(60.0))
        );
    }

    #[test]
    fn parses_standard_line_paint_and_safe_external_style_containers() {
        let xml = br#"<StyledLayerDescriptor xmlns:xlink="http://www.w3.org/1999/xlink"><UserLayer><RemoteOWS><Service>WMS</Service><OnlineResource xlink:href="urn:test"/></RemoteOWS><UserStyle><FeatureTypeStyle><Rule><LineSymbolizer><Stroke><CssParameter name="stroke">#010203</CssParameter><CssParameter name="stroke-width">3</CssParameter><CssParameter name="stroke-linecap">round</CssParameter><CssParameter name="stroke-dasharray">4 2</CssParameter><CssParameter name="stroke-dashoffset">1</CssParameter><GraphicFill><Graphic><ExternalGraphic><OnlineResource xlink:href="urn:test"/><Format>image/png</Format></ExternalGraphic></Graphic></GraphicFill></Stroke></LineSymbolizer><TextSymbolizer><Label><Function name="strConcat"><Literal>A</Literal><Literal>B</Literal></Function></Label><Priority><Literal>1</Literal></Priority></TextSymbolizer></Rule></FeatureTypeStyle></UserStyle></UserLayer></StyledLayerDescriptor>"#;
        let style = parse_sld(xml, ParseLimits::default()).unwrap();
        let parameters = &style.rules[0].symbolizers[0].parameters;
        assert!(parameters.contains(&StyleParameter::StrokeWidth(3.0)));
        assert!(parameters.contains(&StyleParameter::StrokeLineCap(StrokeLineCap::Round)));
        assert!(parameters.contains(&StyleParameter::StrokeDashArray(vec![4.0, 2.0])));
    }

    #[test]
    fn parses_raster_opacity_and_typed_color_map_entries() {
        let xml = br##"<StyledLayerDescriptor><Rule><RasterSymbolizer><Opacity>0.75</Opacity><ColorMap><ColorMapEntry quantity="0" color="#001122" opacity="0" label="no data"/><ColorMapEntry quantity="10.5" color="#aabbcc"/></ColorMap></RasterSymbolizer></Rule></StyledLayerDescriptor>"##;
        let style = parse_sld(xml, ParseLimits::default()).unwrap();
        assert_eq!(
            style.rules[0].symbolizers[0].parameters,
            vec![
                StyleParameter::SymbolOpacity(0.75),
                StyleParameter::ColorMapEntry(RasterColorMapEntry {
                    quantity: 0.0,
                    color: Color {
                        red: 0x00,
                        green: 0x11,
                        blue: 0x22,
                    },
                    opacity: 0.0,
                    label: Some("no data".into()),
                }),
                StyleParameter::ColorMapEntry(RasterColorMapEntry {
                    quantity: 10.5,
                    color: Color {
                        red: 0xaa,
                        green: 0xbb,
                        blue: 0xcc,
                    },
                    opacity: 1.0,
                    label: None,
                }),
            ]
        );
    }

    #[test]
    fn accepts_standard_sld_titles_and_abstracts_without_treating_them_as_parameters() {
        let xml = br"<StyledLayerDescriptor><NamedLayer><Name>raster</Name><UserStyle><Title>Opaque Raster</Title><Abstract>Coverage presentation metadata</Abstract><FeatureTypeStyle><Rule><Name>rule1</Name><Title>Raster rule</Title><Abstract>Rule metadata</Abstract><RasterSymbolizer><Opacity>1</Opacity></RasterSymbolizer></Rule></FeatureTypeStyle></UserStyle></NamedLayer></StyledLayerDescriptor>";
        let style = parse_sld(xml, ParseLimits::default()).unwrap();
        assert_eq!(style.name.as_deref(), Some("raster"));
        assert_eq!(style.rules.len(), 1);
        assert_eq!(style.rules[0].name.as_deref(), Some("rule1"));
        assert_eq!(style.rules[0].symbolizers[0].kind, SymbolizerKind::Raster);
        assert_eq!(
            style.rules[0].symbolizers[0].parameters,
            vec![StyleParameter::SymbolOpacity(1.0)]
        );
    }

    #[test]
    fn parses_one_based_raster_channel_selection() {
        let xml = br"<StyledLayerDescriptor><Rule><RasterSymbolizer><ChannelSelection><RedChannel><SourceChannelName>3</SourceChannelName></RedChannel><GreenChannel><SourceChannelName>2</SourceChannelName></GreenChannel><BlueChannel><SourceChannelName>1</SourceChannelName></BlueChannel></ChannelSelection></RasterSymbolizer></Rule></StyledLayerDescriptor>";
        let style = parse_sld(xml, ParseLimits::default()).unwrap();
        assert_eq!(
            style.rules[0].symbolizers[0].parameters,
            vec![
                StyleParameter::RasterChannel {
                    channel: RasterChannel::Red,
                    band: 3,
                },
                StyleParameter::RasterChannel {
                    channel: RasterChannel::Green,
                    band: 2,
                },
                StyleParameter::RasterChannel {
                    channel: RasterChannel::Blue,
                    band: 1,
                },
            ]
        );
        let invalid = br"<StyledLayerDescriptor><Rule><RasterSymbolizer><ChannelSelection><GrayChannel><SourceChannelName>0</SourceChannelName></GrayChannel></ChannelSelection></RasterSymbolizer></Rule></StyledLayerDescriptor>";
        assert!(matches!(
            parse_sld(invalid, ParseLimits::default()),
            Err(StyleError::InvalidNumber { .. })
        ));
    }

    #[test]
    fn descriptions_and_unknown_parameters_do_not_stop_a_style() {
        let style = parse_sld(
            br#"<StyledLayerDescriptor xmlns:se="http://www.opengis.net/se"><NamedLayer><UserStyle><se:Description><se:Title>Style</se:Title></se:Description><se:FeatureTypeStyle><se:Rule><se:Name>a</se:Name><se:Description><se:Title>Forest</se:Title><se:Abstract>Text</se:Abstract></se:Description><se:PolygonSymbolizer><se:Description/><se:Fill><se:SvgParameter name="fill">#112233</se:SvgParameter><se:SvgParameter name="stripe">wide</se:SvgParameter></se:Fill></se:PolygonSymbolizer></se:Rule></se:FeatureTypeStyle></UserStyle></NamedLayer></StyledLayerDescriptor>"#,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(style.rules[0].title.as_deref(), Some("Forest"));
        assert_eq!(
            style.rules[0].symbolizers[0]
                .parameters
                .iter()
                .filter(|parameter| matches!(parameter, StyleParameter::FillColor(_)))
                .count(),
            1
        );
    }

    #[test]
    fn rejects_entities_unknown_elements_and_limits() {
        assert_eq!(
            parse_sld(
                b"<!DOCTYPE x [<!ENTITY e SYSTEM 'file:///x'>]><Rule/>",
                ParseLimits::default()
            ),
            Err(StyleError::ForbiddenXml)
        );
        assert!(matches!(
            parse_sld(
                b"<StyledLayerDescriptor><Unknown/></StyledLayerDescriptor>",
                ParseLimits::default()
            ),
            Err(StyleError::Unsupported { .. })
        ));
        assert_eq!(
            parse_sld(
                b"<Rule/>",
                ParseLimits {
                    max_document_bytes: 2,
                    ..ParseLimits::default()
                }
            ),
            Err(StyleError::DocumentLimit)
        );
    }

    #[test]
    fn arbitrary_sld_corpus_never_panics_or_bypasses_limits() {
        let limits = ParseLimits {
            max_document_bytes: 256,
            max_depth: 16,
            max_elements: 64,
            max_text_bytes: 64,
        };
        let mut state = 0x51d0_5eed_u64;
        for length in 0..4096 {
            let mut input = Vec::with_capacity(length % 300);
            for _ in 0..(length % 300) {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                input.push(state.to_le_bytes()[0]);
            }
            let _ = parse_sld(&input, limits);
        }
    }

    #[test]
    fn validates_scale_and_typed_parameter_domains() {
        let bad_scale = b"<StyledLayerDescriptor><Rule><MinScaleDenominator>2</MinScaleDenominator><MaxScaleDenominator>1</MaxScaleDenominator></Rule></StyledLayerDescriptor>";
        assert_eq!(
            parse_sld(bad_scale, ParseLimits::default()),
            Err(StyleError::InvalidScaleRange)
        );
        let bad_opacity = b"<StyledLayerDescriptor><Rule><RasterSymbolizer><Opacity>1.1</Opacity></RasterSymbolizer></Rule></StyledLayerDescriptor>";
        assert!(matches!(
            parse_sld(bad_opacity, ParseLimits::default()),
            Err(StyleError::InvalidNumber { .. })
        ));
    }
}
