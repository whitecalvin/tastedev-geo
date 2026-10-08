//! `GeoServer` YSLD (YAML) styles converted to SLD 1.0.
//!
//! Reads the YSLD tree — `feature-styles` › `rules` › `symbolizers`, or the `rules:` and
//! `symbolizers:` shortcuts — with `${...}` CQL filters, `scale` and `zoom` ranges, `<<` merges and
//! `x-` vendor options on text symbolizers.

use yaml_rust2::{Yaml, YamlLoader};

use crate::convert::{
    ColorEntry, ConvertError, ConvertedStyle, Graphic, LabelPart, Mark, Paint, Raster, RuleOut,
    Stroke, StyleDoc, Sym, Text, color_or, number_or, parse_cql, unquote, write_sld,
};

/// Scale denominator of `WebMercatorQuad` zoom level 0, for YSLD `zoom` ranges.
const ZOOM_ZERO_SCALE: f64 = 559_082_264.028_717_8;
const MAX_YSLD_BYTES: usize = 1024 * 1024;

/// Converts a YSLD document into SLD 1.0 named `name`.
///
/// # Errors
/// Returns a syntax error for malformed YAML or values, or an error when nothing drawable remains.
pub fn ysld_to_sld(name: &str, source: &str) -> Result<ConvertedStyle, ConvertError> {
    if source.len() > MAX_YSLD_BYTES {
        return Err(ConvertError::TooComplex(
            "YSLD document is larger than 1 MiB".into(),
        ));
    }
    let documents = YamlLoader::load_from_str(source)
        .map_err(|error| ConvertError::Syntax(error.to_string()))?;
    let root = documents
        .into_iter()
        .next()
        .ok_or_else(|| ConvertError::Syntax("empty YSLD document".into()))?;
    let mut converter = Converter::default();
    let doc = converter.document(name, &root)?;
    Ok(ConvertedStyle {
        sld: write_sld(&doc)?,
        warnings: converter.warnings,
    })
}

#[derive(Default)]
struct Converter {
    warnings: Vec<String>,
}

/// A mapping with `<<` merge keys applied, keys in document order.
fn entries(node: &Yaml) -> Vec<(String, Yaml)> {
    let Yaml::Hash(hash) = node else {
        return Vec::new();
    };
    let mut out = Vec::<(String, Yaml)>::new();
    let mut merged = Vec::new();
    for (key, value) in hash {
        let Some(key) = scalar(key) else { continue };
        if key == "<<" {
            match value {
                Yaml::Array(items) => merged.extend(items.iter().cloned()),
                other => merged.push(other.clone()),
            }
        } else {
            out.push((key, value.clone()));
        }
    }
    for base in merged {
        for (key, value) in entries(&base) {
            if !out.iter().any(|(existing, _)| *existing == key) {
                out.push((key, value));
            }
        }
    }
    out
}

fn scalar(node: &Yaml) -> Option<String> {
    match node {
        Yaml::String(text) | Yaml::Real(text) => Some(text.clone()),
        Yaml::Integer(number) => Some(number.to_string()),
        Yaml::Boolean(value) => Some(value.to_string()),
        _ => None,
    }
}

fn list(node: &Yaml) -> Vec<Yaml> {
    match node {
        Yaml::Array(items) => items.clone(),
        Yaml::Null | Yaml::BadValue => Vec::new(),
        other => vec![other.clone()],
    }
}

/// `${expression}` → the expression; plain text stays as it is.
fn expression(text: &str) -> &str {
    let trimmed = text.trim();
    trimmed
        .strip_prefix("${")
        .and_then(|rest| rest.strip_suffix('}'))
        .map_or(trimmed, str::trim)
}

impl Converter {
    fn warn(&mut self, message: impl Into<String>) {
        let message = message.into();
        if !self.warnings.contains(&message) {
            self.warnings.push(message);
        }
    }

    fn text(node: &Yaml, what: &str) -> Result<String, ConvertError> {
        scalar(node).ok_or_else(|| ConvertError::Syntax(format!("{what} must be a value")))
    }

    /// A literal value; `${...}` expressions are not drawn and are reported.
    fn literal(&mut self, node: &Yaml, what: &str) -> Result<Option<String>, ConvertError> {
        let value = Self::text(node, what)?;
        if value.contains("${") {
            self.warn(format!(
                "{what}: expressions are not supported and were left out"
            ));
            return Ok(None);
        }
        Ok(Some(value))
    }

    fn number(&mut self, node: &Yaml, what: &str) -> Result<Option<String>, ConvertError> {
        self.literal(node, what)?
            .map(|value| number_or(&value, what))
            .transpose()
    }

    fn color(&mut self, node: &Yaml, what: &str) -> Result<Option<String>, ConvertError> {
        if let Yaml::Integer(value) = node {
            // An unquoted 0xRRGGBB is read by YAML as a number.
            return Ok(Some(format!("#{:06x}", value & 0x00ff_ffff)));
        }
        self.literal(node, what)?
            .map(|value| color_or(&value, what))
            .transpose()
    }

    fn document(&mut self, name: &str, root: &Yaml) -> Result<StyleDoc, ConvertError> {
        let mut doc = StyleDoc {
            name: name.to_owned(),
            ..StyleDoc::default()
        };
        let mut feature_styles = Vec::new();
        for (key, value) in entries(root) {
            match key.as_str() {
                "name" => {}
                "title" => doc.title = scalar(&value),
                "abstract" => doc.abstract_text = scalar(&value),
                "feature-styles" => {
                    for feature_style in list(&value) {
                        feature_styles.push(self.feature_style(&feature_style)?);
                    }
                }
                "rules" => feature_styles.push(self.rules(&value)?),
                "symbolizers" => {
                    let rule = self.rule(&Yaml::Hash(
                        [(Yaml::String("symbolizers".into()), value.clone())]
                            .into_iter()
                            .collect(),
                    ))?;
                    feature_styles.push(vec![rule]);
                }
                key if key.starts_with("x-") => {}
                other => self.warn(format!("unknown YSLD key {other:?} was ignored")),
            }
        }
        if feature_styles.is_empty() {
            return Err(ConvertError::Syntax(
                "YSLD needs feature-styles, rules or symbolizers".into(),
            ));
        }
        doc.feature_styles = feature_styles;
        Ok(doc)
    }

    fn feature_style(&mut self, node: &Yaml) -> Result<Vec<RuleOut>, ConvertError> {
        let mut rules = Vec::new();
        for (key, value) in entries(node) {
            match key.as_str() {
                "name" | "title" | "abstract" => {}
                "rules" => rules = self.rules(&value)?,
                "transform" => {
                    self.warn("rendering transformations are not supported and were left out");
                }
                key if key.starts_with("x-") => {}
                other => self.warn(format!("unknown feature-style key {other:?} was ignored")),
            }
        }
        Ok(rules)
    }

    fn rules(&mut self, node: &Yaml) -> Result<Vec<RuleOut>, ConvertError> {
        list(node).iter().map(|rule| self.rule(rule)).collect()
    }

    fn scale_bound(node: &Yaml, unbounded: &str) -> Result<Option<f64>, ConvertError> {
        let value = Self::text(node, "scale")?;
        if value.trim().eq_ignore_ascii_case(unbounded) {
            return Ok(None);
        }
        crate::convert::scale_value(&value)
            .map(Some)
            .ok_or_else(|| ConvertError::Syntax(format!("scale bound {value:?}")))
    }

    fn rule(&mut self, node: &Yaml) -> Result<RuleOut, ConvertError> {
        let mut rule = RuleOut::default();
        for (key, value) in entries(node) {
            match key.as_str() {
                "name" => rule.name = scalar(&value),
                "title" => rule.title = scalar(&value),
                "abstract" | "legend" => {}
                "filter" => {
                    let text = Self::text(&value, "filter")?;
                    rule.filter = Some(parse_cql(expression(&text))?);
                }
                "else" => rule.else_filter = matches!(value, Yaml::Boolean(true)),
                "scale" => {
                    let bounds = list(&value);
                    let [low, high] = bounds.as_slice() else {
                        return Err(ConvertError::Syntax("scale needs [min, max]".into()));
                    };
                    rule.min_scale = Self::scale_bound(low, "min")?;
                    rule.max_scale = Self::scale_bound(high, "max")?;
                }
                "zoom" => {
                    let bounds = list(&value);
                    let [low, high] = bounds.as_slice() else {
                        return Err(ConvertError::Syntax("zoom needs [min, max]".into()));
                    };
                    let level = |node: &Yaml,
                                 unbounded: &str|
                     -> Result<Option<i32>, ConvertError> {
                        let value = scalar(node).unwrap_or_default();
                        if value.trim().eq_ignore_ascii_case(unbounded) {
                            return Ok(None);
                        }
                        value
                            .trim()
                            .parse::<i32>()
                            .ok()
                            .filter(|level| (0..=30).contains(level))
                            .map(Some)
                            .ok_or_else(|| ConvertError::Syntax(format!("zoom level {value:?}")))
                    };
                    // Zoom levels of WebMercatorQuad, bounded halfway between neighbouring levels.
                    let scale = |level: i32| ZOOM_ZERO_SCALE / 2f64.powi(level);
                    rule.max_scale =
                        level(low, "min")?.map(|level| scale(level) * std::f64::consts::SQRT_2);
                    rule.min_scale =
                        level(high, "max")?.map(|level| scale(level) / std::f64::consts::SQRT_2);
                }
                "symbolizers" => {
                    for symbolizer in list(&value) {
                        if let Some(symbolizer) = self.symbolizer(&symbolizer)? {
                            rule.symbolizers.push(symbolizer);
                        }
                    }
                }
                key if key.starts_with("x-") => {}
                other => self.warn(format!("unknown rule key {other:?} was ignored")),
            }
        }
        Ok(rule)
    }

    fn geometry(&mut self, value: &Yaml) -> Result<Option<String>, ConvertError> {
        let text = Self::text(value, "geometry")?;
        let name = crate::convert::attribute_name(expression(&text));
        if name.is_none() {
            self.warn("geometry expressions are not supported; the default geometry is used");
        }
        Ok(name)
    }

    fn symbolizer(&mut self, node: &Yaml) -> Result<Option<Sym>, ConvertError> {
        let fields = entries(node);
        let [(kind, body)] = fields.as_slice() else {
            return Err(ConvertError::Syntax(
                "each symbolizer is one of point, line, polygon, text or raster".into(),
            ));
        };
        Ok(match kind.as_str() {
            "line" => {
                let mut geometry = None;
                let mut stroke = Stroke::default();
                for (key, value) in entries(body) {
                    if !self.stroke_key(&mut stroke, &key, &value)? {
                        match key.as_str() {
                            "geometry" => geometry = self.geometry(&value)?,
                            "stroke-graphic" => {
                                stroke.graphic = self.graphic(&value, "stroke-graphic")?;
                            }
                            "uom" | "perpendicular-offset" | "offset" | "stroke-graphic-fill" => {
                                self.warn(format!("line {key} is not supported and was left out"));
                            }
                            key if key.starts_with("x-") => {}
                            other => self.warn(format!("unknown line key {other:?} was ignored")),
                        }
                    }
                }
                Some(Sym::Line { geometry, stroke })
            }
            "polygon" => {
                let mut geometry = None;
                let mut stroke = Stroke::default();
                let mut fill = Paint::default();
                for (key, value) in entries(body) {
                    if self.stroke_key(&mut stroke, &key, &value)?
                        || self.fill_key(&mut fill, &key, &value)?
                    {
                        continue;
                    }
                    match key.as_str() {
                        "geometry" => geometry = self.geometry(&value)?,
                        "fill-graphic" => fill.graphic = self.graphic(&value, "fill-graphic")?,
                        "stroke-graphic" => {
                            stroke.graphic = self.graphic(&value, "stroke-graphic")?;
                        }
                        "offset" | "displacement" | "uom" => {
                            self.warn(format!("polygon {key} is not supported and was left out"));
                        }
                        key if key.starts_with("x-") => {}
                        other => self.warn(format!("unknown polygon key {other:?} was ignored")),
                    }
                }
                Some(Sym::Polygon {
                    geometry,
                    fill: (fill != Paint::default()).then_some(fill),
                    stroke: (stroke != Stroke::default()).then_some(stroke),
                })
            }
            "point" => {
                let mut geometry = None;
                let mut graphic = Graphic::default();
                for (key, value) in entries(body) {
                    match key.as_str() {
                        "geometry" => geometry = self.geometry(&value)?,
                        "size" => graphic.size = self.number(&value, "point size")?,
                        "rotation" => graphic.rotation = self.number(&value, "point rotation")?,
                        "opacity" => graphic.opacity = self.number(&value, "point opacity")?,
                        "symbols" => self.symbols(&mut graphic, &value)?,
                        "anchor" | "displacement" | "uom" | "gap" | "initial-gap" => {
                            self.warn(format!("point {key} is not supported and was left out"));
                        }
                        key if key.starts_with("x-") => {}
                        other => self.warn(format!("unknown point key {other:?} was ignored")),
                    }
                }
                if graphic.marks.is_empty() && graphic.external.is_none() {
                    graphic.marks.push(Mark {
                        shape: "square".into(),
                        fill: None,
                        stroke: None,
                    });
                }
                Some(Sym::Point { geometry, graphic })
            }
            "text" => self.text_symbolizer(body)?,
            "raster" => Some(Sym::Raster(self.raster(body)?)),
            other => {
                self.warn(format!(
                    "{other} symbolizers are not supported and were left out"
                ));
                None
            }
        })
    }

    fn stroke_key(
        &mut self,
        stroke: &mut Stroke,
        key: &str,
        value: &Yaml,
    ) -> Result<bool, ConvertError> {
        match key {
            "stroke-color" => stroke.color = self.color(value, key)?,
            "stroke-width" => stroke.width = self.number(value, key)?,
            "stroke-opacity" => stroke.opacity = self.number(value, key)?,
            "stroke-linejoin" => stroke.linejoin = self.literal(value, key)?,
            "stroke-linecap" => stroke.linecap = self.literal(value, key)?,
            "stroke-dasharray" => {
                stroke.dasharray = match value {
                    Yaml::Array(items) => Some(
                        items
                            .iter()
                            .map(|item| scalar(item).and_then(|text| crate::convert::number(&text)))
                            .collect::<Option<Vec<_>>>()
                            .ok_or_else(|| ConvertError::Syntax("stroke-dasharray".into()))?
                            .join(" "),
                    ),
                    other => self.literal(other, key)?,
                };
            }
            "stroke-dashoffset" => stroke.dashoffset = self.number(value, key)?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn fill_key(
        &mut self,
        fill: &mut Paint,
        key: &str,
        value: &Yaml,
    ) -> Result<bool, ConvertError> {
        match key {
            "fill-color" => fill.color = self.color(value, key)?,
            "fill-opacity" => fill.opacity = self.number(value, key)?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// A `fill-graphic` / `stroke-graphic`: `size`, `symbols` and, for strokes, `gap`. One without
    /// a drawable symbol is left out.
    fn graphic(&mut self, node: &Yaml, what: &str) -> Result<Option<Graphic>, ConvertError> {
        let mut graphic = Graphic::default();
        for (key, value) in entries(node) {
            match key.as_str() {
                "size" => graphic.size = self.number(&value, what)?,
                "rotation" => graphic.rotation = self.number(&value, what)?,
                "opacity" => graphic.opacity = self.number(&value, what)?,
                "symbols" => self.symbols(&mut graphic, &value)?,
                "gap" => {}
                key if key.starts_with("x-") => {}
                other => self.warn(format!("unknown {what} key {other:?} was ignored")),
            }
        }
        if graphic.marks.is_empty() {
            self.warn(format!("{what} without a mark symbol was left out"));
            return Ok(None);
        }
        Ok(Some(graphic))
    }

    fn symbols(&mut self, graphic: &mut Graphic, value: &Yaml) -> Result<(), ConvertError> {
        for symbol in list(value) {
            for (kind, body) in entries(&symbol) {
                match kind.as_str() {
                    "mark" => {
                        let mut shape = "square".to_owned();
                        let mut fill = Paint::default();
                        let mut stroke = Stroke::default();
                        for (key, value) in entries(&body) {
                            if self.stroke_key(&mut stroke, &key, &value)?
                                || self.fill_key(&mut fill, &key, &value)?
                            {
                                continue;
                            }
                            match key.as_str() {
                                "shape" => {
                                    unquote(&Self::text(&value, "shape")?).clone_into(&mut shape);
                                }
                                key if key.starts_with("x-") => {}
                                other => {
                                    self.warn(format!("unknown mark key {other:?} was ignored"));
                                }
                            }
                        }
                        graphic.marks.push(Mark {
                            shape,
                            fill: (fill != Paint::default()).then_some(fill),
                            stroke: (stroke != Stroke::default()).then_some(stroke),
                        });
                    }
                    "external" => {
                        let fields = entries(&body);
                        let field = |name: &str| {
                            fields
                                .iter()
                                .find(|(key, _)| key == name)
                                .and_then(|(_, value)| scalar(value))
                        };
                        let url = field("url").ok_or_else(|| {
                            ConvertError::Syntax("external symbol needs url".into())
                        })?;
                        let format = field("format").unwrap_or_else(|| "image/png".into());
                        graphic.external = Some((url, format));
                    }
                    other => self.warn(format!(
                        "{other} symbols are not supported and were left out"
                    )),
                }
            }
        }
        Ok(())
    }

    fn label(&mut self, text: &str) -> Vec<LabelPart> {
        let mut parts = Vec::new();
        let mut rest = text;
        while let Some(start) = rest.find("${") {
            if start > 0 {
                parts.push(LabelPart::Text(rest[..start].to_owned()));
            }
            let Some(end) = rest[start..].find('}') else {
                parts.push(LabelPart::Text(rest[start..].to_owned()));
                return parts;
            };
            let inner = rest[start + 2..start + end].trim();
            match crate::convert::attribute_name(inner) {
                Some(name) => parts.push(LabelPart::Property(name)),
                None => self.warn(format!(
                    "label expression {inner:?} is not supported and was left out"
                )),
            }
            rest = &rest[start + end + 1..];
        }
        if !rest.is_empty() {
            parts.push(LabelPart::Text(rest.to_owned()));
        }
        parts
    }

    fn pair(&mut self, value: &Yaml, what: &str) -> Result<Option<(String, String)>, ConvertError> {
        let items = list(value);
        let [x, y] = items.as_slice() else {
            return Err(ConvertError::Syntax(format!("{what} needs [x, y]")));
        };
        Ok(self.number(x, what)?.zip(self.number(y, what)?))
    }

    fn text_symbolizer(&mut self, body: &Yaml) -> Result<Option<Sym>, ConvertError> {
        let mut geometry = None;
        let mut text = Text::default();
        let mut fill = Paint::default();
        for (key, value) in entries(body) {
            if self.fill_key(&mut fill, &key, &value)? {
                continue;
            }
            match key.as_str() {
                "geometry" => geometry = self.geometry(&value)?,
                "label" => {
                    let label = Self::text(&value, "label")?;
                    text.label = self.label(&label);
                }
                "font-family" => text.font.push((
                    "font-family",
                    unquote(&Self::text(&value, &key)?).to_owned(),
                )),
                "font-size" => {
                    if let Some(size) = self.number(&value, &key)? {
                        text.font.push(("font-size", size));
                    }
                }
                "font-style" => text.font.push(("font-style", Self::text(&value, &key)?)),
                "font-weight" => text.font.push(("font-weight", Self::text(&value, &key)?)),
                "halo" => {
                    let mut halo = Paint::default();
                    for (key, value) in entries(&value) {
                        if self.fill_key(&mut halo, &key, &value)? {
                            continue;
                        }
                        match key.as_str() {
                            "radius" => text.halo_radius = self.number(&value, "halo radius")?,
                            other => self.warn(format!("unknown halo key {other:?} was ignored")),
                        }
                    }
                    text.halo_fill = (halo != Paint::default()).then_some(halo);
                }
                "placement" => {
                    for (key, value) in entries(&value) {
                        match key.as_str() {
                            "type" => {
                                text.line_placement =
                                    scalar(&value).is_some_and(|kind| kind == "line");
                            }
                            "anchor" => text.anchor = self.pair(&value, "anchor")?,
                            "displacement" => {
                                text.displacement = self.pair(&value, "displacement")?;
                            }
                            "rotation" => text.rotation = self.number(&value, "rotation")?,
                            "offset" => text.offset = self.number(&value, "offset")?,
                            other => {
                                self.warn(format!("unknown placement key {other:?} was ignored"));
                            }
                        }
                    }
                }
                "priority" => {
                    let priority = Self::text(&value, "priority")?;
                    text.priority = crate::convert::attribute_name(expression(&priority));
                }
                key if key.starts_with("x-") => {
                    if let Some(option) = scalar(&value) {
                        text.vendor.push((key[2..].to_owned(), option));
                    }
                }
                "uom" | "graphic" => {
                    self.warn(format!("text {key} is not supported and was left out"));
                }
                other => self.warn(format!("unknown text key {other:?} was ignored")),
            }
        }
        if text.label.is_empty() {
            self.warn("a text symbolizer without label was left out");
            return Ok(None);
        }
        text.fill = (fill != Paint::default()).then_some(fill);
        Ok(Some(Sym::Text {
            geometry,
            text: Box::new(text),
        }))
    }

    fn raster(&mut self, body: &Yaml) -> Result<Raster, ConvertError> {
        let mut raster = Raster::default();
        for (key, value) in entries(body) {
            match key.as_str() {
                "opacity" => raster.opacity = self.number(&value, "raster opacity")?,
                "channels" => {
                    let fields = entries(&value);
                    let band = |name: &str| -> Option<String> {
                        let (_, channel) = fields.iter().find(|(key, _)| key == name)?;
                        entries(channel)
                            .into_iter()
                            .find(|(key, _)| key == "name")
                            .and_then(|(_, value)| scalar(&value))
                    };
                    raster.channels = match (band("gray"), band("red"), band("green"), band("blue"))
                    {
                        (Some(gray), ..) => vec![gray],
                        (None, Some(red), Some(green), Some(blue)) => vec![red, green, blue],
                        _ => {
                            return Err(ConvertError::Syntax(
                                "channels needs gray or red, green and blue".into(),
                            ));
                        }
                    };
                }
                "color-map" => {
                    for (key, value) in entries(&value) {
                        match key.as_str() {
                            "type" => raster.color_map_type = scalar(&value),
                            "entries" => {
                                for entry in list(&value) {
                                    raster.color_map.push(self.color_entry(&entry)?);
                                }
                            }
                            other => {
                                self.warn(format!("unknown color-map key {other:?} was ignored"));
                            }
                        }
                    }
                }
                "contrast-enhancement" => {
                    for (key, value) in entries(&value) {
                        match (key.as_str(), scalar(&value).unwrap_or_default().as_str()) {
                            ("mode", "normalize") => raster.normalize = true,
                            ("mode", "none") => {}
                            ("mode", other) => self.warn(format!(
                                "contrast mode {other:?} is not supported and was left out"
                            )),
                            ("gamma", _) => raster.gamma = self.number(&value, "gamma")?,
                            (other, _) => self.warn(format!(
                                "unknown contrast-enhancement key {other:?} was ignored"
                            )),
                        }
                    }
                }
                key if key.starts_with("x-") => {}
                other => self.warn(format!("unknown raster key {other:?} was ignored")),
            }
        }
        Ok(raster)
    }

    /// `[color, opacity, quantity, label]`, as a YAML list or one comma-separated string.
    fn color_entry(&mut self, node: &Yaml) -> Result<ColorEntry, ConvertError> {
        let items: Vec<Yaml> = match node {
            Yaml::String(text) => text
                .split(',')
                .map(|part| Yaml::String(part.trim().to_owned()))
                .collect(),
            other => list(other),
        };
        if items.len() < 3 {
            return Err(ConvertError::Syntax(
                "color-map entry needs [color, opacity, quantity, label]".into(),
            ));
        }
        Ok(ColorEntry {
            color: self
                .color(&items[0], "color-map entry")?
                .ok_or_else(|| ConvertError::Syntax("color-map entry colour".into()))?,
            opacity: match &items[1] {
                Yaml::Null => None,
                other => self.number(other, "color-map opacity")?,
            },
            quantity: self
                .number(&items[2], "color-map quantity")?
                .ok_or_else(|| ConvertError::Syntax("color-map entry quantity".into()))?,
            label: items
                .get(3)
                .and_then(scalar)
                .map(|label| unquote(&label).to_owned()),
        })
    }
}
