//! `GeoServer` `MBStyle` (Mapbox GL style JSON, version 8) converted to SLD 1.0.
//!
//! Each style layer becomes one `FeatureTypeStyle` with one rule, drawn in the layer order:
//! `fill` → polygon, `line` → line, `circle` → circle mark, `symbol` → text label and `raster` →
//! raster opacity. `filter` (the legacy form and the `["get", …]` expression form) becomes an OGC
//! filter and `minzoom` / `maxzoom` become scale denominators of `WebMercatorQuad` (256-pixel
//! tiles, as for YSLD). Every layer applies to the styled layer whatever its `source-layer`.
//!
//! Values that change with zoom (`stops`, `interpolate`) take their first value, data-driven
//! values and features the renderer does not draw (sprites, patterns, extrusions, backgrounds)
//! are skipped and reported as warnings.

use serde_json::Value;

use crate::convert::{
    ConvertError, ConvertedStyle, Graphic, LabelPart, Mark, Paint, Raster, RuleOut, Stroke,
    StyleDoc, Sym, Text, color, parse_cql, write_sld,
};

/// Scale denominator of `WebMercatorQuad` zoom level 0.
const ZOOM_ZERO_SCALE: f64 = 559_082_264.028_717_8;
const MAX_MBSTYLE_BYTES: usize = 1024 * 1024;
const MAX_LAYERS: usize = 1_000;
const MAX_FILTER_DEPTH: usize = 32;

/// Converts an `MBStyle` document into SLD 1.0 named `name`.
///
/// # Errors
/// Returns a syntax error for malformed JSON or values, or an error when nothing drawable remains.
pub fn mbstyle_to_sld(name: &str, source: &str) -> Result<ConvertedStyle, ConvertError> {
    if source.len() > MAX_MBSTYLE_BYTES {
        return Err(ConvertError::TooComplex(
            "MBStyle document is larger than 1 MiB".into(),
        ));
    }
    let root: Value = serde_json::from_str(source)
        .map_err(|error| ConvertError::Syntax(format!("MBStyle JSON: {error}")))?;
    let layers = root
        .get("layers")
        .and_then(Value::as_array)
        .ok_or_else(|| ConvertError::Syntax("MBStyle needs a \"layers\" list".into()))?;
    if layers.len() > MAX_LAYERS {
        return Err(ConvertError::TooComplex(format!(
            "more than {MAX_LAYERS} layers"
        )));
    }
    let mut converter = Converter::default();
    let mut doc = StyleDoc {
        name: name.to_owned(),
        title: root.get("name").and_then(Value::as_str).map(str::to_owned),
        ..StyleDoc::default()
    };
    for (index, layer) in layers.iter().enumerate() {
        if let Some(rule) = converter.layer(index, layer)? {
            doc.feature_styles.push(vec![rule]);
        }
    }
    Ok(ConvertedStyle {
        sld: write_sld(&doc)?,
        warnings: converter.warnings,
    })
}

#[derive(Default)]
struct Converter {
    warnings: Vec<String>,
}

/// A number written back in plain form (`2`, `0.5`).
fn plain(number: f64) -> String {
    format!("{number}")
}

/// `#rgb`, `#rrggbb`, `#rrggbbaa`, `rgb()`, `rgba()`, `hsl()`, `hsla()` or a colour name as
/// `#rrggbb` and its alpha.
fn mb_color(text: &str) -> Option<(String, Option<f64>)> {
    let lower = text.trim().to_ascii_lowercase();
    if let Some(hex) = lower.strip_prefix('#')
        && hex.len() == 8
        && hex.chars().all(|character| character.is_ascii_hexdigit())
    {
        let alpha = u8::from_str_radix(&hex[6..], 16).ok()?;
        return Some((format!("#{}", &hex[..6]), Some(f64::from(alpha) / 255.0)));
    }
    let function = |prefix: &str| {
        lower
            .strip_prefix(prefix)
            .and_then(|rest| rest.strip_suffix(')'))
            .map(|inner| {
                inner
                    .split(',')
                    .map(|part| part.trim().trim_end_matches('%').parse::<f64>().ok())
                    .collect::<Option<Vec<_>>>()
            })
    };
    let channel = |value: f64| {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped to 0..=255 first"
        )]
        let byte = value.round().clamp(0.0, 255.0) as u8;
        byte
    };
    if let Some(parts) = function("rgba(").or_else(|| function("rgb(")) {
        let parts = parts?;
        let (red, green, blue, alpha) = match parts[..] {
            [red, green, blue] => (red, green, blue, None),
            [red, green, blue, alpha] => (red, green, blue, Some(alpha.clamp(0.0, 1.0))),
            _ => return None,
        };
        return Some((
            format!(
                "#{:02x}{:02x}{:02x}",
                channel(red),
                channel(green),
                channel(blue)
            ),
            alpha,
        ));
    }
    if let Some(parts) = function("hsla(").or_else(|| function("hsl(")) {
        let parts = parts?;
        let (hue, saturation, lightness, alpha) = match parts[..] {
            [hue, saturation, lightness] => (hue, saturation, lightness, None),
            [hue, saturation, lightness, alpha] => {
                (hue, saturation, lightness, Some(alpha.clamp(0.0, 1.0)))
            }
            _ => return None,
        };
        let (saturation, lightness) = (
            (saturation / 100.0).clamp(0.0, 1.0),
            (lightness / 100.0).clamp(0.0, 1.0),
        );
        let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
        let sector = hue.rem_euclid(360.0) / 60.0;
        let second = chroma * (1.0 - (sector % 2.0 - 1.0).abs());
        let (red, green, blue) = match sector {
            sector if sector < 1.0 => (chroma, second, 0.0),
            sector if sector < 2.0 => (second, chroma, 0.0),
            sector if sector < 3.0 => (0.0, chroma, second),
            sector if sector < 4.0 => (0.0, second, chroma),
            sector if sector < 5.0 => (second, 0.0, chroma),
            _ => (chroma, 0.0, second),
        };
        let base = lightness - chroma / 2.0;
        return Some((
            format!(
                "#{:02x}{:02x}{:02x}",
                channel((red + base) * 255.0),
                channel((green + base) * 255.0),
                channel((blue + base) * 255.0)
            ),
            alpha,
        ));
    }
    color(&lower).map(|hex| (hex, None))
}

/// A CQL attribute name in double quotes.
fn attribute(name: &str) -> Result<String, ConvertError> {
    if name.is_empty()
        || name.len() > 256
        || name.contains('"')
        || name.chars().any(char::is_control)
    {
        return Err(ConvertError::Syntax(format!(
            "unusable attribute name {name:?}"
        )));
    }
    Ok(format!("\"{name}\""))
}

/// A CQL literal.
fn literal(value: &Value) -> Result<String, ConvertError> {
    match value {
        Value::String(text) => Ok(format!("'{}'", text.replace('\'', "''"))),
        Value::Number(number) => Ok(number.to_string()),
        Value::Bool(flag) => Ok(if *flag { "TRUE" } else { "FALSE" }.to_owned()),
        Value::Array(items) if items.first().and_then(Value::as_str) == Some("literal") => {
            items.get(1).map_or_else(
                || Err(ConvertError::Syntax("empty literal".into())),
                literal,
            )
        }
        other => Err(ConvertError::Unsupported(format!(
            "filter value {other} is not a plain value"
        ))),
    }
}

impl Converter {
    fn warn(&mut self, layer: &str, message: impl Into<String>) {
        let message = message.into();
        self.warnings.push(format!("layer {layer:?}: {message}"));
    }

    /// One style layer as a rule; `None` when it draws nothing here.
    fn layer(&mut self, index: usize, layer: &Value) -> Result<Option<RuleOut>, ConvertError> {
        let id = layer
            .get("id")
            .and_then(Value::as_str)
            .map_or_else(|| format!("layer-{index}"), str::to_owned);
        let kind = layer
            .get("type")
            .and_then(Value::as_str)
            .ok_or_else(|| ConvertError::Syntax(format!("layer {id:?} has no type")))?;
        let empty = Value::Object(serde_json::Map::new());
        let paint = layer.get("paint").unwrap_or(&empty);
        let layout = layer.get("layout").unwrap_or(&empty);
        if layout.get("visibility").and_then(Value::as_str) == Some("none") {
            return Ok(None);
        }
        let symbolizer = match kind {
            "fill" => Some(self.fill(&id, paint)),
            "line" => Some(self.line(&id, paint, layout)),
            "circle" => Some(self.circle(&id, paint)),
            "symbol" => self.symbol(&id, paint, layout),
            "raster" => Some(Sym::Raster(Raster {
                opacity: self.number(&id, paint, "raster-opacity").map(plain),
                ..Raster::default()
            })),
            other => {
                self.warn(&id, format!("{other} layers are not drawn"));
                None
            }
        };
        let Some(symbolizer) = symbolizer else {
            return Ok(None);
        };
        let filter = match layer.get("filter") {
            None | Some(Value::Null) => None,
            Some(filter) => self
                .filter(&id, filter, 0)?
                .map(|text| parse_cql(&text))
                .transpose()?,
        };
        let zoom = |key: &str| {
            layer
                .get(key)
                .and_then(Value::as_f64)
                .filter(|zoom| zoom.is_finite() && (0.0..=30.0).contains(zoom))
                .map(|zoom| ZOOM_ZERO_SCALE / 2_f64.powf(zoom))
        };
        Ok(Some(RuleOut {
            name: Some(id),
            filter,
            // A layer shows from `minzoom` (up to that scale) until `maxzoom` (from that scale).
            max_scale: zoom("minzoom"),
            min_scale: zoom("maxzoom"),
            symbolizers: vec![symbolizer],
            ..RuleOut::default()
        }))
    }

    /// A paint or layout value that does not change per feature: zoom `stops` and
    /// `interpolate` / `step` take their first value.
    fn constant<'a>(&mut self, layer: &str, holder: &'a Value, key: &str) -> Option<&'a Value> {
        let value = holder.get(key)?;
        match value {
            Value::Object(object) => {
                if let Some(first) = object
                    .get("stops")
                    .and_then(Value::as_array)
                    .and_then(|stops| stops.first())
                    .and_then(Value::as_array)
                    .and_then(|stop| stop.get(1))
                {
                    self.warn(
                        layer,
                        format!("{key} changes with zoom; the first stop is used"),
                    );
                    return Some(first);
                }
                self.warn(layer, format!("{key} is data-driven and is skipped"));
                None
            }
            Value::Array(items) => match items.first().and_then(Value::as_str) {
                Some("literal") => items.get(1),
                Some("interpolate") if items.len() > 4 => {
                    self.warn(
                        layer,
                        format!("{key} changes with zoom; the first stop is used"),
                    );
                    items.get(4)
                }
                Some("step") if items.len() > 2 => {
                    self.warn(
                        layer,
                        format!("{key} changes with zoom; the first value is used"),
                    );
                    items.get(2)
                }
                Some(_) => {
                    self.warn(layer, format!("{key} is an expression and is skipped"));
                    None
                }
                // A plain array value (`line-dasharray`, `text-font`, `text-offset`).
                None => Some(value),
            },
            _ => Some(value),
        }
    }

    fn number(&mut self, layer: &str, holder: &Value, key: &str) -> Option<f64> {
        let value = self.constant(layer, holder, key)?;
        let number = value.as_f64().filter(|number| number.is_finite());
        if number.is_none() {
            self.warn(layer, format!("{key} is not a number"));
        }
        number
    }

    fn text(&mut self, layer: &str, holder: &Value, key: &str) -> Option<String> {
        self.constant(layer, holder, key)
            .and_then(Value::as_str)
            .map(str::to_owned)
    }

    /// A colour and its opacity (the colour's alpha times the `…-opacity` value).
    fn paint(&mut self, layer: &str, holder: &Value, key: &str, opacity: &str) -> Option<Paint> {
        let text = self.text(layer, holder, key)?;
        let Some((color, alpha)) = mb_color(&text) else {
            self.warn(layer, format!("{key} is not a colour: {text:?}"));
            return None;
        };
        let opacity = match (alpha, self.number(layer, holder, opacity)) {
            (None, None) => None,
            (alpha, opacity) => Some(alpha.unwrap_or(1.0) * opacity.unwrap_or(1.0)),
        };
        Some(Paint {
            color: Some(color),
            opacity: opacity.map(plain),
            graphic: None,
        })
    }

    fn fill(&mut self, layer: &str, paint: &Value) -> Sym {
        if paint.get("fill-pattern").is_some() {
            self.warn(layer, "fill-pattern is not drawn");
        }
        let fill = self
            .paint(layer, paint, "fill-color", "fill-opacity")
            .unwrap_or_else(|| Paint {
                color: Some("#000000".into()),
                opacity: self.number(layer, paint, "fill-opacity").map(plain),
                graphic: None,
            });
        let stroke = self
            .paint(layer, paint, "fill-outline-color", "fill-opacity")
            .map(|outline| Stroke {
                color: outline.color,
                opacity: outline.opacity,
                width: Some("1".into()),
                ..Stroke::default()
            });
        Sym::Polygon {
            geometry: None,
            fill: Some(fill),
            stroke,
        }
    }

    fn line(&mut self, layer: &str, paint: &Value, layout: &Value) -> Sym {
        for skipped in [
            "line-gap-width",
            "line-offset",
            "line-pattern",
            "line-gradient",
        ] {
            if paint.get(skipped).is_some() {
                self.warn(layer, format!("{skipped} is not drawn"));
            }
        }
        let color = self.paint(layer, paint, "line-color", "line-opacity");
        let width = self.number(layer, paint, "line-width").unwrap_or(1.0);
        // Dashes are in line widths.
        let dasharray = self
            .constant(layer, paint, "line-dasharray")
            .and_then(Value::as_array)
            .and_then(|dashes| {
                dashes
                    .iter()
                    .map(|dash| dash.as_f64().map(|dash| plain(dash * width)))
                    .collect::<Option<Vec<_>>>()
            })
            .filter(|dashes| !dashes.is_empty())
            .map(|dashes| dashes.join(" "));
        let opacity = match &color {
            Some(color) => color.opacity.clone(),
            None => self.number(layer, paint, "line-opacity").map(plain),
        };
        Sym::Line {
            geometry: None,
            stroke: Stroke {
                color: Some(
                    color
                        .and_then(|color| color.color)
                        .unwrap_or_else(|| "#000000".into()),
                ),
                width: Some(plain(width)),
                opacity,
                linejoin: self
                    .text(layer, layout, "line-join")
                    .filter(|join| matches!(join.as_str(), "bevel" | "round" | "miter")),
                linecap: self
                    .text(layer, layout, "line-cap")
                    .filter(|cap| matches!(cap.as_str(), "butt" | "round" | "square")),
                dasharray,
                ..Stroke::default()
            },
        }
    }

    fn circle(&mut self, layer: &str, paint: &Value) -> Sym {
        let radius = self.number(layer, paint, "circle-radius").unwrap_or(5.0);
        let fill = self
            .paint(layer, paint, "circle-color", "circle-opacity")
            .unwrap_or_else(|| Paint {
                color: Some("#000000".into()),
                opacity: self.number(layer, paint, "circle-opacity").map(plain),
                graphic: None,
            });
        let stroke_width = self
            .number(layer, paint, "circle-stroke-width")
            .unwrap_or(0.0);
        let stroke = (stroke_width > 0.0).then(|| {
            let color = self.paint(layer, paint, "circle-stroke-color", "circle-stroke-opacity");
            Stroke {
                color: Some(
                    color
                        .as_ref()
                        .and_then(|color| color.color.clone())
                        .unwrap_or_else(|| "#000000".into()),
                ),
                opacity: color.and_then(|color| color.opacity),
                width: Some(plain(stroke_width)),
                ..Stroke::default()
            }
        });
        Sym::Point {
            geometry: None,
            graphic: Graphic {
                marks: vec![Mark {
                    shape: "circle".into(),
                    fill: Some(fill),
                    stroke,
                }],
                // The mark size is the diameter, with the stroke outside the circle.
                size: Some(plain(2.0 * radius + stroke_width)),
                ..Graphic::default()
            },
        }
    }

    /// `text-field` as label parts: `"{name} m"` tokens, `["get", "name"]` or
    /// `["to-string", ["get", "name"]]`.
    fn label(&mut self, layer: &str, value: &Value) -> Option<Vec<LabelPart>> {
        match value {
            Value::String(text) => {
                let mut parts = Vec::new();
                let mut rest = text.as_str();
                while let Some(start) = rest.find('{') {
                    let Some(length) = rest[start..].find('}') else {
                        break;
                    };
                    if start > 0 {
                        parts.push(LabelPart::Text(rest[..start].to_owned()));
                    }
                    let name = rest[start + 1..start + length].trim();
                    if !name.is_empty() {
                        parts.push(LabelPart::Property(name.to_owned()));
                    }
                    rest = &rest[start + length + 1..];
                }
                if !rest.is_empty() {
                    parts.push(LabelPart::Text(rest.to_owned()));
                }
                (!parts.is_empty()).then_some(parts)
            }
            Value::Array(items) => match (items.first().and_then(Value::as_str), items.get(1)) {
                (Some("get"), Some(Value::String(name))) if items.len() == 2 => {
                    Some(vec![LabelPart::Property(name.clone())])
                }
                (Some("to-string"), Some(inner)) => self.label(layer, inner),
                _ => {
                    self.warn(layer, "text-field expression is not drawn");
                    None
                }
            },
            _ => None,
        }
    }

    fn symbol(&mut self, layer: &str, paint: &Value, layout: &Value) -> Option<Sym> {
        if layout.get("icon-image").is_some() {
            self.warn(layer, "icon-image (sprites) is not drawn");
        }
        let label = layout
            .get("text-field")
            .and_then(|field| self.label(layer, field))?;
        let size = self.number(layer, layout, "text-size").unwrap_or(16.0);
        let mut font = Vec::new();
        // A list of font names (or `["literal", [names]]`), not an expression.
        let fonts = match layout.get("text-font") {
            Some(Value::Array(items))
                if items.first().and_then(Value::as_str) == Some("literal") =>
            {
                items.get(1).and_then(Value::as_array)
            }
            Some(Value::Array(items)) => Some(items),
            _ => None,
        };
        if let Some(family) = fonts
            .and_then(|fonts| fonts.first())
            .and_then(Value::as_str)
        {
            font.push(("font-family", family.to_owned()));
            let lower = family.to_ascii_lowercase();
            if lower.contains("bold") {
                font.push(("font-weight", "bold".to_owned()));
            }
            if lower.contains("italic") {
                font.push(("font-style", "italic".to_owned()));
            }
        }
        font.push(("font-size", plain(size)));
        let line_placement = self
            .text(layer, layout, "symbol-placement")
            .is_some_and(|placement| placement.starts_with("line"));
        let anchor = self.text(layer, layout, "text-anchor").and_then(|anchor| {
            let (x, y) = match anchor.as_str() {
                "center" => (0.5, 0.5),
                "left" => (0.0, 0.5),
                "right" => (1.0, 0.5),
                "top" => (0.5, 1.0),
                "bottom" => (0.5, 0.0),
                "top-left" => (0.0, 1.0),
                "top-right" => (1.0, 1.0),
                "bottom-left" => (0.0, 0.0),
                "bottom-right" => (1.0, 0.0),
                _ => return None,
            };
            Some((plain(x), plain(y)))
        });
        // `text-offset` is in ems, downwards; SLD displacement is in pixels, upwards.
        let displacement = self
            .constant(layer, layout, "text-offset")
            .and_then(Value::as_array)
            .and_then(|offset| match offset.as_slice() {
                [x, y] => Some((x.as_f64()?, y.as_f64()?)),
                _ => None,
            })
            .map(|(x, y)| (plain(x * size), plain(-y * size)));
        let halo_fill = self.paint(layer, paint, "text-halo-color", "text-opacity");
        let halo_radius = self
            .number(layer, paint, "text-halo-width")
            .filter(|width| *width > 0.0)
            .map(plain);
        Some(Sym::Text {
            geometry: None,
            text: Box::new(Text {
                label,
                font,
                fill: self.paint(layer, paint, "text-color", "text-opacity"),
                halo_radius: halo_fill.as_ref().and(halo_radius),
                halo_fill: halo_fill.filter(|_| paint.get("text-halo-width").is_some()),
                line_placement,
                anchor: anchor.filter(|_| !line_placement),
                displacement: displacement.filter(|_| !line_placement),
                rotation: self
                    .number(layer, layout, "text-rotate")
                    .filter(|_| !line_placement)
                    .map(plain),
                ..Text::default()
            }),
        })
    }

    /// A filter as CQL; `None` for one that keeps everything.
    fn filter(
        &mut self,
        layer: &str,
        filter: &Value,
        depth: usize,
    ) -> Result<Option<String>, ConvertError> {
        if depth > MAX_FILTER_DEPTH {
            return Err(ConvertError::TooComplex("filter nesting".into()));
        }
        let Value::Array(items) = filter else {
            return match filter {
                Value::Bool(true) => Ok(None),
                Value::Bool(false) => Ok(Some("1 = 0".into())),
                _ => Err(ConvertError::Syntax(format!(
                    "filter {filter} is not a list"
                ))),
            };
        };
        let operator = items
            .first()
            .and_then(Value::as_str)
            .ok_or_else(|| ConvertError::Syntax(format!("filter {filter} has no operator")))?;
        let arguments = &items[1..];
        let joined = |this: &mut Self, separator: &str| -> Result<Option<String>, ConvertError> {
            let parts = arguments
                .iter()
                .map(|part| this.filter(layer, part, depth + 1))
                .collect::<Result<Vec<_>, _>>()?
                .into_iter()
                .flatten()
                .map(|part| format!("({part})"))
                .collect::<Vec<_>>();
            Ok((!parts.is_empty()).then(|| parts.join(separator)))
        };
        match operator {
            "all" => joined(self, " AND "),
            "any" => joined(self, " OR "),
            "none" => Ok(joined(self, " OR ")?.map(|any| format!("NOT ({any})"))),
            "!" => Ok(self
                .filter(layer, arguments.first().unwrap_or(&Value::Null), depth + 1)?
                .map(|inner| format!("NOT ({inner})"))),
            "has" | "!has" => {
                let name = self.key(layer, arguments.first())?;
                let Some(name) = name else { return Ok(None) };
                let negated = if operator == "has" { " NOT" } else { "" };
                Ok(Some(format!("{name} IS{negated} NULL")))
            }
            "in" | "!in" => {
                let Some(name) = self.key(layer, arguments.first())? else {
                    return Ok(None);
                };
                // Legacy `["in", key, a, b]` or expression `["in", ["get", key], ["literal", [a, b]]]`.
                let values = match arguments.get(1..) {
                    Some([Value::Array(literal)])
                        if literal.first().and_then(Value::as_str) == Some("literal") =>
                    {
                        literal
                            .get(1)
                            .and_then(Value::as_array)
                            .cloned()
                            .unwrap_or_default()
                    }
                    Some(values) => values.to_vec(),
                    None => Vec::new(),
                };
                if values.is_empty() {
                    return Ok(Some(
                        if operator == "in" { "1 = 0" } else { "1 = 1" }.into(),
                    ));
                }
                let list = values.iter().map(literal).collect::<Result<Vec<_>, _>>()?;
                let negated = if operator == "in" { "" } else { "NOT " };
                Ok(Some(format!("{name} {negated}IN ({})", list.join(", "))))
            }
            "==" | "!=" | "<" | "<=" | ">" | ">=" => {
                let [left, right] = arguments else {
                    return Err(ConvertError::Syntax(format!(
                        "filter {filter} needs two arguments"
                    )));
                };
                let Some(name) = self.key(layer, Some(left))? else {
                    return Ok(None);
                };
                if right.is_null() {
                    return Ok(match operator {
                        "==" => Some(format!("{name} IS NULL")),
                        "!=" => Some(format!("{name} IS NOT NULL")),
                        _ => None,
                    });
                }
                let cql = if operator == "!=" {
                    "<>"
                } else if operator == "==" {
                    "="
                } else {
                    operator
                };
                Ok(Some(format!("{name} {cql} {}", literal(right)?)))
            }
            other => Err(ConvertError::Unsupported(format!(
                "filter operator {other:?}"
            ))),
        }
    }

    /// The attribute of a filter: a legacy key (`"class"`) or `["get", "class"]`. `$type` and
    /// `$id` are skipped with a warning (`None`).
    fn key(&mut self, layer: &str, value: Option<&Value>) -> Result<Option<String>, ConvertError> {
        let name = match value {
            Some(Value::String(name)) => name.as_str(),
            Some(Value::Array(items)) if items.len() == 2 && items[0].as_str() == Some("get") => {
                items[1]
                    .as_str()
                    .ok_or_else(|| ConvertError::Syntax("get needs a name".into()))?
            }
            Some(Value::Array(items))
                if items.len() == 1
                    && matches!(items[0].as_str(), Some("geometry-type" | "id")) =>
            {
                self.warn(layer, "geometry type and id filters are skipped");
                return Ok(None);
            }
            other => {
                return Err(ConvertError::Unsupported(format!(
                    "filter attribute {other:?}"
                )));
            }
        };
        if name.starts_with('$') {
            self.warn(layer, format!("{name} filters are skipped"));
            return Ok(None);
        }
        attribute(name).map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_fill_line_circle_and_symbol_layers() {
        let source = r##"{
          "version": 8,
          "name": "Parks",
          "layers": [
            {"id": "water", "type": "background", "paint": {"background-color": "#00f"}},
            {"id": "parks", "type": "fill", "filter": ["==", "class", "park"],
             "paint": {"fill-color": "rgba(0, 128, 0, 0.5)", "fill-outline-color": "#004000"}},
            {"id": "roads", "type": "line", "minzoom": 10, "maxzoom": 16,
             "filter": ["all", ["in", "kind", "major", "minor"], [">=", ["get", "lanes"], 2]],
             "layout": {"line-cap": "round", "line-join": "round"},
             "paint": {"line-color": "hsl(0, 100%, 50%)", "line-width": {"stops": [[10, 2], [16, 6]]},
                       "line-dasharray": [2, 1]}},
            {"id": "poi", "type": "circle",
             "paint": {"circle-radius": 4, "circle-color": "#ff8800", "circle-stroke-width": 1,
                       "circle-stroke-color": "#ffffff"}},
            {"id": "labels", "type": "symbol", "filter": ["has", "name"],
             "layout": {"text-field": "{name} ({height} m)", "text-font": ["Noto Sans Bold"],
                        "text-size": 12, "text-anchor": "top", "text-offset": [0, 1]},
             "paint": {"text-color": "#333", "text-halo-color": "#fff", "text-halo-width": 2}},
            {"id": "hidden", "type": "fill", "layout": {"visibility": "none"}}
          ]
        }"##;
        let converted = mbstyle_to_sld("parks", source).unwrap();
        let sld = &converted.sld;
        assert!(sld.contains("<Title>Parks</Title>"), "{sld}");
        assert_eq!(sld.matches("<FeatureTypeStyle>").count(), 4, "{sld}");
        assert!(sld.contains("<PolygonSymbolizer><Fill><CssParameter name=\"fill\">#008000</CssParameter><CssParameter name=\"fill-opacity\">0.5</CssParameter></Fill><Stroke><CssParameter name=\"stroke\">#004000</CssParameter>"), "{sld}");
        assert!(sld.contains("<ogc:PropertyIsEqualTo><ogc:PropertyName>class</ogc:PropertyName><ogc:Literal>park</ogc:Literal></ogc:PropertyIsEqualTo>"), "{sld}");
        assert!(sld.contains("<CssParameter name=\"stroke\">#ff0000</CssParameter><CssParameter name=\"stroke-width\">2</CssParameter>"), "{sld}");
        assert!(
            sld.contains("<CssParameter name=\"stroke-dasharray\">4 2</CssParameter>"),
            "{sld}"
        );
        assert!(sld.contains("<MinScaleDenominator>8530.918"), "{sld}");
        assert!(sld.contains("<MaxScaleDenominator>545978.77"), "{sld}");
        assert!(
            sld.contains(
                "<ogc:PropertyIsGreaterThanOrEqualTo><ogc:PropertyName>lanes</ogc:PropertyName>"
            ),
            "{sld}"
        );
        assert!(sld.contains("<WellKnownName>circle</WellKnownName><Fill><CssParameter name=\"fill\">#ff8800</CssParameter></Fill><Stroke><CssParameter name=\"stroke\">#ffffff</CssParameter><CssParameter name=\"stroke-width\">1</CssParameter></Stroke></Mark><Size>9</Size>"), "{sld}");
        assert!(sld.contains("<Label><ogc:PropertyName>name</ogc:PropertyName> (<ogc:PropertyName>height</ogc:PropertyName> m)</Label>"), "{sld}");
        assert!(sld.contains("<CssParameter name=\"font-family\">Noto Sans Bold</CssParameter><CssParameter name=\"font-weight\">bold</CssParameter><CssParameter name=\"font-size\">12</CssParameter>"), "{sld}");
        assert!(sld.contains("<AnchorPointY>1</AnchorPointY></AnchorPoint><Displacement><DisplacementX>0</DisplacementX><DisplacementY>-12</DisplacementY>"), "{sld}");
        assert!(sld.contains("<Halo><Radius>2</Radius>"), "{sld}");
        assert!(sld.contains("<ogc:Not><ogc:PropertyIsNull>"), "{sld}");
        assert!(
            converted
                .warnings
                .iter()
                .any(|warning| warning.contains("background"))
        );
        assert!(
            converted
                .warnings
                .iter()
                .any(|warning| warning.contains("first stop"))
        );
    }

    #[test]
    fn reads_colours() {
        assert_eq!(
            mb_color("#11223380"),
            Some(("#112233".into(), Some(128.0 / 255.0)))
        );
        assert_eq!(mb_color("rgb(255, 0, 0)"), Some(("#ff0000".into(), None)));
        assert_eq!(
            mb_color("hsla(120, 100%, 25%, 0.4)"),
            Some(("#008000".into(), Some(0.4)))
        );
        assert_eq!(mb_color("navy"), Some(("#000080".into(), None)));
        assert_eq!(mb_color("nonsense"), None);
    }

    #[test]
    fn rejects_documents_without_layers_or_drawing() {
        assert!(matches!(
            mbstyle_to_sld("x", "{}"),
            Err(ConvertError::Syntax(_))
        ));
        assert!(matches!(
            mbstyle_to_sld("x", "not json"),
            Err(ConvertError::Syntax(_))
        ));
        assert!(matches!(
            mbstyle_to_sld("x", r#"{"layers":[{"id":"b","type":"background"}]}"#),
            Err(ConvertError::Unsupported(_))
        ));
        assert!(
            mbstyle_to_sld(
                "x",
                r#"{"layers":[{"id":"f","type":"fill","filter":["within", {}]}]}"#
            )
            .is_err()
        );
    }
}
