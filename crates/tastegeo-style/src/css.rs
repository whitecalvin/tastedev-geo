//! `GeoServer` CSS styles converted to SLD 1.0.
//!
//! Selectors: type names, `*`, `[CQL]` filters, `[@scale < n]` / `[@sd > n]` scale ranges, `#fid`,
//! `:mark` / `:symbol` pseudo-classes, comma lists and nested rules. Like `GeoServer`, rules cascade:
//! for every scale range each combination of matching selectors becomes one SLD rule whose
//! properties are merged by specificity (combinations that cannot match, such as `a = 1` together
//! with `a = 2`, are dropped). `@mode 'Flat'` keeps every rule on its own instead.

use std::collections::BTreeMap;

use tastegeo_filter::{ComparisonOperator, Expression, LiteralValue};

use crate::convert::{
    ColorEntry, ConvertError, ConvertedStyle, Graphic, LabelPart, Mark, Paint, Raster, RuleOut,
    Stroke, StyleDoc, Sym, Text, attribute_name, color, number, parse_cql, scale_value, unquote,
    write_sld,
};

const MAX_CSS_BYTES: usize = 1024 * 1024;
/// Distinct filters that may overlap within one scale range.
const MAX_CASCADE_FILTERS: usize = 12;
/// SLD rules one CSS style may expand to.
const MAX_OUTPUT_RULES: usize = 500;

/// Converts a `GeoServer` CSS document into SLD 1.0 named `name`.
///
/// # Errors
/// Returns a syntax error for malformed CSS, filters or values, or an error when the cascade
/// would expand beyond the rule limits.
pub fn css_to_sld(name: &str, source: &str) -> Result<ConvertedStyle, ConvertError> {
    if source.len() > MAX_CSS_BYTES {
        return Err(ConvertError::TooComplex(
            "CSS document is larger than 1 MiB".into(),
        ));
    }
    let sheet = Sheet::parse(source)?;
    let mut converter = Converter::default();
    let entries = converter.entries(&sheet)?;
    let rules = if sheet.flat {
        converter.flat(&entries)?
    } else {
        converter.cascade(&entries)?
    };
    let doc = StyleDoc {
        name: name.to_owned(),
        title: sheet.title,
        abstract_text: sheet.abstract_text,
        feature_styles: vec![rules],
    };
    Ok(ConvertedStyle {
        sld: write_sld(&doc)?,
        warnings: converter.warnings,
    })
}

// ── Parsing ────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Default)]
struct Sheet {
    flat: bool,
    title: Option<String>,
    abstract_text: Option<String>,
    rules: Vec<CssRule>,
}

#[derive(Clone, Debug)]
struct CssRule {
    /// Comma-separated selector alternatives, nested selectors already combined with their parent.
    selectors: Vec<String>,
    properties: Vec<(String, String)>,
    title: Option<String>,
}

struct Cursor<'a> {
    text: &'a str,
    position: usize,
}

impl<'a> Cursor<'a> {
    fn rest(&self) -> &'a str {
        &self.text[self.position..]
    }

    /// Skips white space and comments; returns the text of the last comment skipped.
    fn skip_space(&mut self) -> Result<Option<String>, ConvertError> {
        let mut comment = None;
        loop {
            let rest = self.rest();
            let trimmed = rest.trim_start();
            self.position += rest.len() - trimmed.len();
            if let Some(body) = trimmed.strip_prefix("/*") {
                let end = body
                    .find("*/")
                    .ok_or_else(|| ConvertError::Syntax("unterminated comment".into()))?;
                comment = Some(body[..end].to_owned());
                self.position += 2 + end + 2;
            } else {
                return Ok(comment);
            }
        }
    }

    /// Text up to the first of `stops` outside quotes, brackets and parentheses.
    fn until(&mut self, stops: &[char]) -> Result<(String, Option<char>), ConvertError> {
        let start = self.position;
        let mut depth = 0usize;
        let mut quote: Option<char> = None;
        let mut iterator = self.rest().char_indices().peekable();
        while let Some((offset, character)) = iterator.next() {
            if let Some(open) = quote {
                if character == '\\' {
                    iterator.next();
                } else if character == open {
                    quote = None;
                }
                continue;
            }
            match character {
                '\'' | '"' => quote = Some(character),
                '[' | '(' => depth += 1,
                ']' | ')' => depth = depth.saturating_sub(1),
                '/' if depth == 0 && self.rest()[offset..].starts_with("/*") => {
                    // A comment inside a declaration or selector is dropped.
                    let end = self.rest()[offset + 2..]
                        .find("*/")
                        .ok_or_else(|| ConvertError::Syntax("unterminated comment".into()))?;
                    let mut text = self.text[start..self.position + offset].to_owned();
                    self.position += offset + 2 + end + 2;
                    let (more, stop) = self.until(stops)?;
                    text.push(' ');
                    text.push_str(&more);
                    return Ok((text, stop));
                }
                _ if depth == 0 && stops.contains(&character) => {
                    let text = self.text[start..start + offset].to_owned();
                    self.position = start + offset + character.len_utf8();
                    return Ok((text, Some(character)));
                }
                _ => {}
            }
        }
        if quote.is_some() {
            return Err(ConvertError::Syntax("unterminated string".into()));
        }
        self.position = self.text.len();
        Ok((self.text[start..].to_owned(), None))
    }
}

/// `@title text` and `@abstract text` inside a rule comment.
fn comment_field(comment: &str, field: &str) -> Option<String> {
    let start = comment.find(field)? + field.len();
    let rest = &comment[start..];
    let end = rest.find('@').unwrap_or(rest.len());
    let value = rest[..end].trim().trim_start_matches('*').trim();
    (!value.is_empty()).then(|| unquote(value).to_owned())
}

fn split_top(text: &str, separator: char) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    for character in text.chars() {
        if let Some(open) = quote {
            current.push(character);
            if character == open {
                quote = None;
            }
            continue;
        }
        match character {
            '\'' | '"' => quote = Some(character),
            '[' | '(' => depth += 1,
            ']' | ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        let split = if separator == ' ' {
            depth == 0 && character.is_whitespace()
        } else {
            depth == 0 && character == separator
        };
        if split {
            if !current.trim().is_empty() {
                parts.push(current.trim().to_owned());
            }
            current.clear();
        } else {
            current.push(character);
        }
    }
    if !current.trim().is_empty() {
        parts.push(current.trim().to_owned());
    }
    parts
}

impl Sheet {
    fn parse(source: &str) -> Result<Self, ConvertError> {
        let mut sheet = Self::default();
        let mut cursor = Cursor {
            text: source,
            position: 0,
        };
        loop {
            let comment = cursor.skip_space()?;
            if cursor.rest().is_empty() {
                return Ok(sheet);
            }
            if cursor.rest().starts_with('@') {
                let (directive, _) = cursor.until(&[';'])?;
                let directive = directive.trim();
                let (name, value) = directive
                    .split_once(char::is_whitespace)
                    .map_or((directive, ""), |(name, value)| (name, value.trim()));
                match name {
                    "@mode" => sheet.flat = unquote(value).eq_ignore_ascii_case("flat"),
                    "@styleTitle" | "@title" => sheet.title = Some(unquote(value).to_owned()),
                    "@styleAbstract" | "@abstract" => {
                        sheet.abstract_text = Some(unquote(value).to_owned());
                    }
                    _ => {}
                }
                continue;
            }
            let title = comment
                .as_deref()
                .and_then(|comment| comment_field(comment, "@title"));
            let (selector, stop) = cursor.until(&['{'])?;
            if stop != Some('{') {
                return Err(ConvertError::Syntax(format!(
                    "expected '{{' after {:?}",
                    selector.trim()
                )));
            }
            let parents = split_top(&selector, ',');
            Self::block(&mut cursor, &parents, title, &mut sheet.rules)?;
        }
    }

    fn block(
        cursor: &mut Cursor<'_>,
        selectors: &[String],
        title: Option<String>,
        rules: &mut Vec<CssRule>,
    ) -> Result<(), ConvertError> {
        let index = rules.len();
        rules.push(CssRule {
            selectors: selectors.to_vec(),
            properties: Vec::new(),
            title,
        });
        loop {
            let comment = cursor.skip_space()?;
            if let Some(rest) = cursor.rest().strip_prefix('}') {
                cursor.position = cursor.text.len() - rest.len();
                return Ok(());
            }
            if cursor.rest().is_empty() {
                return Err(ConvertError::Syntax("missing '}'".into()));
            }
            let (segment, stop) = cursor.until(&[';', '{', '}'])?;
            match stop {
                Some('{') => {
                    let children = split_top(&segment, ',');
                    let combined = selectors
                        .iter()
                        .flat_map(|parent| {
                            children
                                .iter()
                                .map(move |child| format!("{parent} {child}"))
                        })
                        .collect::<Vec<_>>();
                    let title = comment
                        .as_deref()
                        .and_then(|comment| comment_field(comment, "@title"));
                    Self::block(cursor, &combined, title, rules)?;
                }
                stop => {
                    if !segment.trim().is_empty() {
                        let (name, value) = segment.split_once(':').ok_or_else(|| {
                            ConvertError::Syntax(format!(
                                "expected property: value, found {:?}",
                                segment.trim()
                            ))
                        })?;
                        rules[index]
                            .properties
                            .push((name.trim().to_ascii_lowercase(), value.trim().to_owned()));
                    }
                    if stop == Some('}') {
                        return Ok(());
                    }
                    if stop.is_none() {
                        return Err(ConvertError::Syntax("missing '}'".into()));
                    }
                }
            }
        }
    }
}

// ── Selectors ──────────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Default)]
struct Selector {
    filters: Vec<Expression>,
    ids: Vec<String>,
    type_names: Vec<String>,
    min_scale: Option<f64>,
    max_scale: Option<f64>,
    scale_conditions: usize,
    pseudo: Option<String>,
}

#[derive(Clone, Debug)]
struct Entry {
    selector: Selector,
    properties: Vec<(String, String)>,
    title: Option<String>,
    order: usize,
}

impl Entry {
    fn specificity(&self) -> (usize, usize, usize, usize) {
        (
            self.selector.ids.len(),
            self.selector.filters.len()
                + self.selector.scale_conditions
                + usize::from(self.selector.pseudo.is_some()),
            self.selector.type_names.len(),
            self.order,
        )
    }

    /// The attribute condition of this entry, if any (filters and ids).
    fn condition(&self) -> Option<Expression> {
        let mut parts = self.selector.filters.clone();
        match self.selector.ids.as_slice() {
            [] => {}
            [id] => parts.push(Expression::ResourceId(id.clone())),
            ids => parts.push(Expression::Or(
                ids.iter().cloned().map(Expression::ResourceId).collect(),
            )),
        }
        match parts.len() {
            0 => None,
            1 => parts.pop(),
            _ => Some(Expression::And(parts)),
        }
    }

    fn covers(&self, low: Option<f64>, high: Option<f64>) -> bool {
        let starts = match (self.selector.min_scale, low) {
            (None, _) => true,
            (Some(_), None) => false,
            (Some(minimum), Some(low)) => low >= minimum,
        };
        let ends = match (self.selector.max_scale, high) {
            (None, _) => true,
            (Some(_), None) => false,
            (Some(maximum), Some(high)) => high <= maximum,
        };
        starts && ends
    }
}

fn parse_selector(text: &str) -> Result<Selector, ConvertError> {
    let mut selector = Selector::default();
    let mut rest = text.trim();
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix('*') {
            rest = after.trim_start();
        } else if rest.starts_with('[') {
            let mut depth = 0usize;
            let mut quote: Option<char> = None;
            let mut end = None;
            for (offset, character) in rest.char_indices() {
                if let Some(open) = quote {
                    if character == open {
                        quote = None;
                    }
                    continue;
                }
                match character {
                    '\'' | '"' => quote = Some(character),
                    '[' => depth += 1,
                    ']' => {
                        depth -= 1;
                        if depth == 0 {
                            end = Some(offset);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            let end =
                end.ok_or_else(|| ConvertError::Syntax(format!("unclosed '[' in {text:?}")))?;
            add_condition(&mut selector, rest[1..end].trim())?;
            rest = rest[end + 1..].trim_start();
        } else if let Some(after) = rest.strip_prefix('#') {
            let end = after
                .find(|character: char| {
                    character.is_whitespace() || matches!(character, '[' | ':' | '#')
                })
                .unwrap_or(after.len());
            selector.ids.push(after[..end].to_owned());
            rest = after[end..].trim_start();
        } else if let Some(after) = rest.strip_prefix(':') {
            let end = after
                .find(|character: char| {
                    character.is_whitespace() || matches!(character, '[' | '#' | ':')
                })
                .unwrap_or(after.len());
            let pseudo = &after[..end];
            let base = pseudo.split('(').next().unwrap_or(pseudo);
            selector.pseudo = Some(match base {
                "mark" | "symbol" | "nth-mark" | "nth-symbol" => "mark".to_owned(),
                "fill" | "nth-fill" => "fill".to_owned(),
                "stroke" | "nth-stroke" => "stroke".to_owned(),
                other => other.to_owned(),
            });
            rest = after[end..].trim_start();
        } else {
            let end = rest
                .find(|character: char| {
                    character.is_whitespace() || matches!(character, '[' | '#' | ':' | '*')
                })
                .unwrap_or(rest.len());
            if end == 0 {
                return Err(ConvertError::Syntax(format!(
                    "unexpected selector text {rest:?}"
                )));
            }
            selector.type_names.push(rest[..end].to_owned());
            rest = rest[end..].trim_start();
        }
    }
    Ok(selector)
}

fn add_condition(selector: &mut Selector, condition: &str) -> Result<(), ConvertError> {
    let scale = condition
        .strip_prefix("@scale")
        .or_else(|| condition.strip_prefix("@sd"));
    let Some(scale) = scale else {
        selector.filters.push(parse_cql(condition)?);
        return Ok(());
    };
    let scale = scale.trim();
    let (operator, value) = ["<=", ">=", "<", ">"]
        .iter()
        .find_map(|operator| scale.strip_prefix(operator).map(|value| (*operator, value)))
        .ok_or_else(|| ConvertError::Syntax(format!("scale condition {condition:?}")))?;
    let value = scale_value(value)
        .ok_or_else(|| ConvertError::Syntax(format!("scale value in {condition:?}")))?;
    selector.scale_conditions += 1;
    if operator.starts_with('<') {
        selector.max_scale = Some(
            selector
                .max_scale
                .map_or(value, |current| current.min(value)),
        );
    } else {
        selector.min_scale = Some(
            selector
                .min_scale
                .map_or(value, |current| current.max(value)),
        );
    }
    Ok(())
}

// ── Conditions ─────────────────────────────────────────────────────────────────────────────────

/// Equality atoms of a condition (`a = 1`, `a <> 1`), when it is only a conjunction of them.
fn atoms(expression: &Expression) -> Option<Vec<(String, bool, LiteralValue)>> {
    match expression {
        Expression::Compare {
            property,
            operator: ComparisonOperator::Equal,
            literal,
        } => Some(vec![(property.clone(), true, literal.clone())]),
        Expression::Compare {
            property,
            operator: ComparisonOperator::NotEqual,
            literal,
        } => Some(vec![(property.clone(), false, literal.clone())]),
        Expression::And(parts) => {
            let mut out = Vec::new();
            for part in parts {
                out.extend(atoms(part)?);
            }
            Some(out)
        }
        _ => None,
    }
}

/// Whether the atom `(property, equal, literal)` is false whenever all of `known` hold.
fn refuted(known: &[(String, bool, LiteralValue)], atom: &(String, bool, LiteralValue)) -> bool {
    known.iter().any(|(property, equal, literal)| {
        property == &atom.0
            && match (equal, atom.1) {
                (true, true) => literal != &atom.2,
                (true, false) | (false, true) => literal == &atom.2,
                (false, false) => false,
            }
    })
}

// ── Conversion ─────────────────────────────────────────────────────────────────────────────────

#[derive(Default)]
struct Converter {
    warnings: Vec<String>,
}

impl Converter {
    fn warn(&mut self, message: impl Into<String>) {
        let message = message.into();
        if !self.warnings.contains(&message) {
            self.warnings.push(message);
        }
    }

    fn entries(&mut self, sheet: &Sheet) -> Result<Vec<Entry>, ConvertError> {
        let mut entries = Vec::new();
        let mut type_names = std::collections::BTreeSet::new();
        for rule in &sheet.rules {
            if rule.properties.is_empty() {
                continue;
            }
            for text in &rule.selectors {
                let selector = parse_selector(text)?;
                type_names.extend(selector.type_names.iter().cloned());
                if let Some(pseudo) = &selector.pseudo
                    && !matches!(pseudo.as_str(), "mark" | "fill" | "stroke")
                {
                    self.warn(format!(
                        ":{pseudo} styling is not supported and was left out"
                    ));
                    continue;
                }
                if let (Some(low), Some(high)) = (selector.min_scale, selector.max_scale)
                    && low >= high
                {
                    continue;
                }
                // `:mark` / `:symbol` → "mark:fill", `:fill` → "fill:fill", `:stroke` → "stroke:fill".
                let prefix = selector
                    .pseudo
                    .as_ref()
                    .map_or_else(String::new, |pseudo| format!("{pseudo}:"));
                entries.push(Entry {
                    properties: rule
                        .properties
                        .iter()
                        .map(|(name, value)| (format!("{prefix}{name}"), value.clone()))
                        .collect(),
                    selector,
                    title: rule.title.clone(),
                    order: entries.len(),
                });
            }
        }
        if type_names.len() > 1 {
            self.warn(
                "rules for several feature types are applied to every layer using this style",
            );
        }
        Ok(entries)
    }

    fn flat(&mut self, entries: &[Entry]) -> Result<Vec<RuleOut>, ConvertError> {
        let shared_marks = entries
            .iter()
            .filter(|entry| entry.selector.pseudo.is_some())
            .filter(|entry| {
                let plain = entry.condition().is_none()
                    && entry.selector.min_scale.is_none()
                    && entry.selector.max_scale.is_none();
                if !plain {
                    self.warnings.push(
                        "conditional :mark rules are not supported in flat mode and were left out"
                            .into(),
                    );
                }
                plain
            })
            .flat_map(|entry| entry.properties.clone())
            .collect::<Vec<_>>();
        let mut rules = Vec::new();
        for entry in entries
            .iter()
            .filter(|entry| entry.selector.pseudo.is_none())
        {
            let mut properties = BTreeMap::new();
            properties.extend(shared_marks.iter().cloned());
            properties.extend(entry.properties.iter().cloned());
            let symbolizers = self.symbolizers(&properties)?;
            if symbolizers.is_empty() {
                continue;
            }
            rules.push(RuleOut {
                title: entry.title.clone(),
                filter: entry.condition(),
                min_scale: entry.selector.min_scale,
                max_scale: entry.selector.max_scale,
                symbolizers,
                ..RuleOut::default()
            });
        }
        self.warnings.dedup();
        Ok(rules)
    }

    #[allow(clippy::too_many_lines)]
    fn cascade(&mut self, entries: &[Entry]) -> Result<Vec<RuleOut>, ConvertError> {
        let mut breakpoints = entries
            .iter()
            .flat_map(|entry| [entry.selector.min_scale, entry.selector.max_scale])
            .flatten()
            .collect::<Vec<_>>();
        breakpoints.sort_by(f64::total_cmp);
        breakpoints.dedup();
        let mut bounds = vec![None];
        bounds.extend(breakpoints.iter().copied().map(Some));
        bounds.push(None);
        // Rules of each scale interval, before merging neighbours with identical rules.
        let mut intervals: Vec<(Option<f64>, Option<f64>, Vec<RuleOut>)> = Vec::new();
        let mut total = 0usize;
        for window in bounds.windows(2) {
            let (low, high) = (window[0], window[1]);
            let active = entries
                .iter()
                .filter(|entry| entry.covers(low, high))
                .collect::<Vec<_>>();
            let mut groups: Vec<(String, Expression, Vec<&Entry>)> = Vec::new();
            let mut always = Vec::new();
            for entry in &active {
                match entry.condition() {
                    None => always.push(*entry),
                    Some(condition) => {
                        let key = format!("{condition:?}");
                        match groups.iter_mut().find(|(existing, ..)| *existing == key) {
                            Some((.., members)) => members.push(entry),
                            None => groups.push((key, condition, vec![entry])),
                        }
                    }
                }
            }
            if groups.len() > MAX_CASCADE_FILTERS {
                return Err(ConvertError::TooComplex(format!(
                    "more than {MAX_CASCADE_FILTERS} overlapping filters; use @mode 'Flat'"
                )));
            }
            let mut rules = Vec::new();
            for mask in 0u32..(1u32 << groups.len()) {
                let included = (0..groups.len())
                    .filter(|index| mask & (1 << index) != 0)
                    .collect::<Vec<_>>();
                let mut known = Vec::new();
                let mut opaque = false;
                for index in &included {
                    match atoms(&groups[*index].1) {
                        Some(found) => known.extend(found),
                        None => opaque = true,
                    }
                }
                let contradictory = known
                    .iter()
                    .enumerate()
                    .any(|(position, atom)| refuted(&known[..position], atom));
                if contradictory {
                    continue;
                }
                let mut negations = Vec::new();
                let mut impossible = false;
                for (index, (_, condition, _)) in groups.iter().enumerate() {
                    if mask & (1 << index) != 0 {
                        continue;
                    }
                    match atoms(condition) {
                        // Already false under the included conditions: no need to exclude it.
                        Some(excluded) if excluded.iter().any(|atom| refuted(&known, atom)) => {}
                        // Implied by the included conditions: this combination cannot occur.
                        Some(excluded)
                            if !opaque
                                && !excluded.is_empty()
                                && excluded.iter().all(|atom| known.contains(atom)) =>
                        {
                            impossible = true;
                        }
                        _ => negations.push(Expression::Not(Box::new(condition.clone()))),
                    }
                }
                if impossible {
                    continue;
                }
                let mut members = always.clone();
                for index in &included {
                    members.extend(groups[*index].2.iter().copied());
                }
                members.sort_by_key(|entry| entry.specificity());
                let mut properties = BTreeMap::new();
                for member in &members {
                    properties.extend(member.properties.iter().cloned());
                }
                let symbolizers = self.symbolizers(&properties)?;
                if symbolizers.is_empty() {
                    continue;
                }
                let mut parts = included
                    .iter()
                    .map(|index| groups[*index].1.clone())
                    .collect::<Vec<_>>();
                parts.extend(negations);
                let filter = match parts.len() {
                    0 => None,
                    1 => parts.pop(),
                    _ => Some(Expression::And(parts)),
                };
                total += 1;
                if total > MAX_OUTPUT_RULES {
                    return Err(ConvertError::TooComplex(format!(
                        "the cascade expands to more than {MAX_OUTPUT_RULES} rules; use @mode 'Flat'"
                    )));
                }
                rules.push(RuleOut {
                    title: members.iter().rev().find_map(|member| member.title.clone()),
                    filter,
                    symbolizers,
                    ..RuleOut::default()
                });
            }
            match intervals.last_mut() {
                Some((_, last_high, last_rules)) if *last_rules == rules => *last_high = high,
                _ => intervals.push((low, high, rules)),
            }
        }
        Ok(intervals
            .into_iter()
            .flat_map(|(low, high, rules)| {
                rules.into_iter().map(move |rule| RuleOut {
                    min_scale: low,
                    max_scale: high,
                    ..rule
                })
            })
            .collect())
    }

    // ── Properties → symbolizers ──

    fn values(properties: &BTreeMap<String, String>, key: &str) -> Vec<String> {
        properties
            .get(key)
            .map(|value| split_top(value, ','))
            .unwrap_or_default()
    }

    /// The `index`-th of a comma-separated property, repeating the last value.
    fn nth(properties: &BTreeMap<String, String>, key: &str, index: usize) -> Option<String> {
        let values = Self::values(properties, key);
        values.get(index).or_else(|| values.last()).cloned()
    }

    fn number_at(
        &mut self,
        properties: &BTreeMap<String, String>,
        key: &str,
        index: usize,
    ) -> Option<String> {
        let value = Self::nth(properties, key, index)?;
        let parsed = number(&value);
        if parsed.is_none() {
            self.warn(format!("{key}: {value:?} is not a number and was left out"));
        }
        parsed
    }

    fn color_at(
        &mut self,
        properties: &BTreeMap<String, String>,
        key: &str,
        index: usize,
    ) -> Option<String> {
        let value = Self::nth(properties, key, index)?;
        let parsed = color(&value);
        if parsed.is_none() {
            self.warn(format!("{key}: {value:?} is not a colour and was left out"));
        }
        parsed
    }

    fn stroke(
        &mut self,
        properties: &BTreeMap<String, String>,
        prefix: &str,
        index: usize,
    ) -> Stroke {
        let key = |name: &str| format!("{prefix}{name}");
        Stroke {
            color: self.color_at(properties, &key("stroke"), index),
            width: self.number_at(properties, &key("stroke-width"), index),
            opacity: self.number_at(properties, &key("stroke-opacity"), index),
            linejoin: Self::nth(properties, &key("stroke-linejoin"), index)
                .map(|value| unquote(&value).to_owned()),
            linecap: Self::nth(properties, &key("stroke-linecap"), index)
                .map(|value| unquote(&value).to_owned()),
            dasharray: Self::nth(properties, &key("stroke-dasharray"), index).and_then(|value| {
                split_top(&value, ' ')
                    .iter()
                    .map(|part| number(part))
                    .collect::<Option<Vec<_>>>()
                    .map(|parts| parts.join(" "))
            }),
            dashoffset: self.number_at(properties, &key("stroke-dashoffset"), index),
            graphic: None,
            gap: None,
        }
    }

    /// The graphic of `fill: symbol(...)` / `stroke: symbol(...)`: its size from `fill-size` /
    /// `stroke-size`, the mark's paint from `:fill` / `:stroke` rules, else from `:symbol` ones.
    fn symbol_graphic(
        &mut self,
        properties: &BTreeMap<String, String>,
        value: &str,
        kind: &str,
        index: usize,
    ) -> Option<Graphic> {
        let mut graphic = Graphic {
            size: self.number_at(properties, &format!("{kind}-size"), index),
            rotation: self.number_at(properties, &format!("{kind}-rotation"), index),
            ..Graphic::default()
        };
        if let Some(shape) = value
            .strip_prefix("symbol(")
            .and_then(|rest| rest.strip_suffix(')'))
        {
            let own = format!("{kind}:");
            let prefix = if properties.keys().any(|key| key.starts_with(&own)) {
                own
            } else {
                "mark:".to_owned()
            };
            let fill = Paint {
                color: self.color_at(properties, &format!("{prefix}fill"), index),
                opacity: self.number_at(properties, &format!("{prefix}fill-opacity"), index),
                graphic: None,
            };
            let stroke = self.stroke(properties, &prefix, index);
            graphic.marks.push(Mark {
                shape: unquote(shape).to_owned(),
                fill: (fill != Paint::default()).then_some(fill),
                stroke: (stroke != Stroke::default()).then_some(stroke),
            });
            return Some(graphic);
        }
        self.warn(format!(
            "{kind} images ({value}) are not drawn; use a symbol(...) mark instead"
        ));
        None
    }

    fn geometry(&mut self, properties: &BTreeMap<String, String>) -> Option<String> {
        let value = properties.get("geometry")?;
        let inner = value
            .trim()
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(']'));
        let name = inner.and_then(attribute_name);
        if name.is_none() {
            self.warn("geometry expressions are not supported; the default geometry is used");
        }
        name
    }

    #[allow(clippy::too_many_lines)]
    fn symbolizers(
        &mut self,
        properties: &BTreeMap<String, String>,
    ) -> Result<Vec<Sym>, ConvertError> {
        const KNOWN: &[&str] = &[
            "fill",
            "fill-opacity",
            "stroke",
            "stroke-width",
            "stroke-opacity",
            "stroke-linejoin",
            "stroke-linecap",
            "stroke-dasharray",
            "stroke-dashoffset",
            "mark",
            "mark-size",
            "mark-rotation",
            "mark-opacity",
            "mark-mime",
            "label",
            "font-family",
            "font-size",
            "font-style",
            "font-weight",
            "font-fill",
            "font-opacity",
            "halo-radius",
            "halo-color",
            "halo-opacity",
            "label-anchor",
            "label-offset",
            "label-rotation",
            "label-priority",
            "raster-channels",
            "raster-color-map",
            "raster-color-map-type",
            "raster-opacity",
            "raster-contrast-enhancement",
            "raster-gamma",
            "geometry",
            "z-index",
            "fill-size",
            "stroke-size",
            "fill-rotation",
            "stroke-rotation",
        ];
        const VENDOR: &[(&str, &str)] = &[
            ("label-follow-line", "followLine"),
            ("label-repeat", "repeat"),
            ("label-group", "group"),
            ("label-max-displacement", "maxDisplacement"),
            ("label-auto-wrap", "autoWrap"),
            ("label-padding", "spaceAround"),
            ("label-conflict-resolution", "conflictResolution"),
            ("label-max-angle-delta", "maxAngleDelta"),
            ("label-underline-text", "underlineText"),
            ("label-all-group", "allGroup"),
        ];
        for key in properties.keys() {
            let plain = ["mark:", "fill:", "stroke:"]
                .iter()
                .find_map(|prefix| key.strip_prefix(prefix))
                .unwrap_or(key);
            if !KNOWN.contains(&plain) && !VENDOR.iter().any(|(name, _)| *name == plain) {
                self.warn(format!(
                    "property {plain:?} is not supported and was left out"
                ));
            }
        }
        if properties.contains_key("z-index") {
            self.warn("z-index is not supported; symbolizers are drawn in fill, stroke, mark, label order");
        }
        let geometry = self.geometry(properties);
        let mut out = Vec::new();

        if properties.keys().any(|key| key.starts_with("raster-")) {
            let mut raster = Raster {
                opacity: self.number_at(properties, "raster-opacity", 0),
                color_map_type: properties
                    .get("raster-color-map-type")
                    .map(|value| unquote(value).to_owned()),
                gamma: self.number_at(properties, "raster-gamma", 0),
                ..Raster::default()
            };
            if let Some(channels) = properties.get("raster-channels") {
                let bands = split_top(channels, ' ')
                    .iter()
                    .map(|band| unquote(band).to_owned())
                    .collect::<Vec<_>>();
                match bands.as_slice() {
                    [auto] if auto.eq_ignore_ascii_case("auto") => {}
                    [_] | [_, _, _] => raster.channels = bands,
                    _ => self.warn("raster-channels needs one band or three bands"),
                }
            }
            if let Some(map) = properties.get("raster-color-map") {
                for function in split_top(map, ' ') {
                    let Some(arguments) = function
                        .strip_prefix("color-map-entry(")
                        .and_then(|rest| rest.strip_suffix(')'))
                    else {
                        return Err(ConvertError::Syntax(format!(
                            "raster-color-map entry {function:?}"
                        )));
                    };
                    let arguments = split_top(arguments, ',');
                    if arguments.len() < 2 {
                        return Err(ConvertError::Syntax(format!(
                            "raster-color-map entry {function:?}"
                        )));
                    }
                    raster.color_map.push(ColorEntry {
                        color: crate::convert::color_or(&arguments[0], "raster-color-map")?,
                        quantity: crate::convert::number_or(
                            &arguments[1],
                            "raster-color-map quantity",
                        )?,
                        opacity: arguments.get(2).and_then(|value| number(value)),
                        label: arguments.get(3).map(|value| unquote(value).to_owned()),
                    });
                }
            }
            match properties
                .get("raster-contrast-enhancement")
                .map(|value| unquote(value).to_ascii_lowercase())
            {
                Some(mode) if mode == "normalize" => raster.normalize = true,
                Some(mode) if mode == "none" => {}
                Some(mode) => self.warn(format!(
                    "raster contrast {mode:?} is not supported and was left out"
                )),
                None => {}
            }
            out.push(Sym::Raster(raster));
        }

        for (index, value) in Self::values(properties, "fill").iter().enumerate() {
            let fill = if value.starts_with("symbol(") || value.starts_with("url(") {
                let Some(graphic) = self.symbol_graphic(properties, value, "fill", index) else {
                    continue;
                };
                Paint {
                    graphic: Some(graphic),
                    ..Paint::default()
                }
            } else {
                Paint {
                    color: self.color_at(properties, "fill", index),
                    opacity: self.number_at(properties, "fill-opacity", index),
                    graphic: None,
                }
            };
            out.push(Sym::Polygon {
                geometry: geometry.clone(),
                fill: Some(fill),
                stroke: None,
            });
        }
        for (index, value) in Self::values(properties, "stroke").iter().enumerate() {
            let stroke = if value.starts_with("symbol(") || value.starts_with("url(") {
                let Some(graphic) = self.symbol_graphic(properties, value, "stroke", index) else {
                    continue;
                };
                Stroke {
                    graphic: Some(graphic),
                    ..Stroke::default()
                }
            } else {
                self.stroke(properties, "", index)
            };
            out.push(Sym::Line {
                geometry: geometry.clone(),
                stroke,
            });
        }
        for (index, value) in Self::values(properties, "mark").iter().enumerate() {
            let mut graphic = Graphic {
                size: self.number_at(properties, "mark-size", index),
                rotation: self.number_at(properties, "mark-rotation", index),
                opacity: self.number_at(properties, "mark-opacity", index),
                ..Graphic::default()
            };
            if let Some(shape) = value
                .strip_prefix("symbol(")
                .and_then(|rest| rest.strip_suffix(')'))
            {
                let fill = Paint {
                    color: self.color_at(properties, "mark:fill", index),
                    opacity: self.number_at(properties, "mark:fill-opacity", index),
                    graphic: None,
                };
                let stroke = self.stroke(properties, "mark:", index);
                graphic.marks.push(Mark {
                    shape: unquote(shape).to_owned(),
                    fill: (fill != Paint::default()).then_some(fill),
                    stroke: (stroke != Stroke::default()).then_some(stroke),
                });
            } else if let Some(url) = value
                .strip_prefix("url(")
                .and_then(|rest| rest.strip_suffix(')'))
            {
                let format = Self::nth(properties, "mark-mime", index)
                    .map_or_else(|| "image/png".to_owned(), |mime| unquote(&mime).to_owned());
                graphic.external = Some((unquote(url).to_owned(), format));
            } else {
                self.warn(format!("mark {value:?} is not supported and was left out"));
                continue;
            }
            out.push(Sym::Point {
                geometry: geometry.clone(),
                graphic,
            });
        }
        if let Some(label) = properties.get("label") {
            let mut parts = Vec::new();
            for token in split_top(label, ' ') {
                if let Some(inner) = token
                    .strip_prefix('[')
                    .and_then(|rest| rest.strip_suffix(']'))
                {
                    match attribute_name(inner) {
                        Some(name) => parts.push(LabelPart::Property(name)),
                        None => self.warn(format!(
                            "label expression {inner:?} is not supported and was left out"
                        )),
                    }
                } else {
                    parts.push(LabelPart::Text(unquote(&token).to_owned()));
                }
            }
            if !parts.is_empty() {
                let mut text = Text {
                    label: parts,
                    ..Text::default()
                };
                if let Some(family) = Self::values(properties, "font-family").first() {
                    text.font.push(("font-family", unquote(family).to_owned()));
                }
                if let Some(size) = self.number_at(properties, "font-size", 0) {
                    text.font.push(("font-size", size));
                }
                for key in ["font-style", "font-weight"] {
                    if let Some(value) = properties.get(key) {
                        text.font.push((key, unquote(value).to_owned()));
                    }
                }
                let fill = Paint {
                    color: self.color_at(properties, "font-fill", 0),
                    opacity: self.number_at(properties, "font-opacity", 0),
                    graphic: None,
                };
                text.fill = (fill != Paint::default()).then_some(fill);
                text.halo_radius = self.number_at(properties, "halo-radius", 0);
                let halo = Paint {
                    color: self.color_at(properties, "halo-color", 0),
                    opacity: self.number_at(properties, "halo-opacity", 0),
                    graphic: None,
                };
                text.halo_fill = (halo != Paint::default()).then_some(halo);
                let pair = |value: Option<&String>| {
                    let parts = split_top(value?, ' ');
                    match parts.as_slice() {
                        [x, y] => number(x).zip(number(y)),
                        _ => None,
                    }
                };
                text.anchor = pair(properties.get("label-anchor"));
                if let Some(offset) = properties.get("label-offset") {
                    match split_top(offset, ' ').as_slice() {
                        [single] => {
                            text.line_placement = true;
                            text.offset = number(single);
                        }
                        _ => text.displacement = pair(Some(offset)),
                    }
                }
                text.rotation = self.number_at(properties, "label-rotation", 0);
                text.priority = properties.get("label-priority").and_then(|value| {
                    value
                        .trim()
                        .strip_prefix('[')?
                        .strip_suffix(']')
                        .and_then(attribute_name)
                });
                for (property, option) in VENDOR {
                    if let Some(value) = properties.get(*property) {
                        text.vendor
                            .push(((*option).to_owned(), unquote(value).to_owned()));
                    }
                }
                out.push(Sym::Text {
                    geometry,
                    text: Box::new(text),
                });
            }
        }
        Ok(out)
    }
}
