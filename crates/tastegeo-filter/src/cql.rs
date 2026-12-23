//! The CQL grammar over tokens, and the pieces it shares with the XML filter reader.

use chrono::{DateTime, Months, SecondsFormat, TimeDelta, Utc};
use tastegeo_crs::{AxisOrder, CrsId};
use tastegeo_datastore_api::{Literal, ValueExpression, expression::Function};
use tastegeo_geometry::{Coordinate, Envelope, Geometry, GeometryLimits};

use crate::{
    ArithmeticOperator, ComparisonOperator, DistanceOperator, Expression, FilterError,
    FilterLimits, LiteralValue, SpatialOperator, StringFunctionOperator, TemporalPosition,
    distance_unit, lower_comparison, parse_temporal_position, reverse_comparison_operator,
};

const PLACEHOLDER: &str = "__tastegeo_spatial_";
/// Words that stand in a condition and never in a value.
const CONDITION_WORDS: [&str; 14] = [
    "AND", "OR", "LIKE", "ILIKE", "IS", "BETWEEN", "IN", "INCLUDE", "EXCLUDE", "BBOX", "BEFORE",
    "AFTER", "DURING", "TEQUALS",
];

pub(super) fn spatial_operator(name: &str) -> Option<SpatialOperator> {
    [
        ("Intersects", SpatialOperator::Intersects),
        ("Disjoint", SpatialOperator::Disjoint),
        ("Within", SpatialOperator::Within),
        ("Contains", SpatialOperator::Contains),
        ("Touches", SpatialOperator::Touches),
        ("Crosses", SpatialOperator::Crosses),
        ("Overlaps", SpatialOperator::Overlaps),
        ("Equals", SpatialOperator::Equals),
    ]
    .into_iter()
    .find_map(|(known, operator)| known.eq_ignore_ascii_case(name).then_some(operator))
}

fn distance_operator(name: &str) -> Option<DistanceOperator> {
    if name.eq_ignore_ascii_case("DWITHIN") {
        Some(DistanceOperator::Within)
    } else if name.eq_ignore_ascii_case("BEYOND") {
        Some(DistanceOperator::Beyond)
    } else {
        None
    }
}

fn is_geometry_word(word: &str) -> bool {
    [
        "POINT",
        "LINESTRING",
        "POLYGON",
        "MULTIPOINT",
        "MULTILINESTRING",
        "MULTIPOLYGON",
        "GEOMETRYCOLLECTION",
        "ENVELOPE",
    ]
    .iter()
    .any(|known| known.eq_ignore_ascii_case(word))
}

/// Replaces each spatial predicate (`INTERSECTS(geom, POINT(1 1))`, …) and each geometry outside
/// quotes with a placeholder word (`__tastegeo_spatial_0__`) and returns them in order.
pub(super) fn extract_spatial(
    input: &str,
    limits: FilterLimits,
    order: AxisOrder,
) -> Result<(String, Vec<Expression>), FilterError> {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut held = Vec::new();
    let mut index = 0;
    let mut copied = 0;
    while index < bytes.len() {
        match bytes[index] {
            quote @ (b'\'' | b'"') => {
                index += 1;
                while index < bytes.len() {
                    if bytes[index] == quote {
                        // A doubled quote stays inside the string.
                        if bytes.get(index + 1) == Some(&quote) {
                            index += 2;
                            continue;
                        }
                        break;
                    }
                    index += 1;
                }
                index += 1;
            }
            byte if byte.is_ascii_alphabetic() && (index == 0 || !word_byte(bytes[index - 1])) => {
                let end = bytes[index..]
                    .iter()
                    .position(|byte| !word_byte(*byte))
                    .map_or(bytes.len(), |length| index + length);
                let word = &input[index..end];
                let open = end
                    + bytes[end..]
                        .iter()
                        .take_while(|byte| byte.is_ascii_whitespace())
                        .count();
                let predicate =
                    spatial_operator(word).is_some() || distance_operator(word).is_some();
                if (predicate || is_geometry_word(word)) && bytes.get(open) == Some(&b'(') {
                    let close = open + closing(&input[open..]).ok_or(FilterError::Syntax)?;
                    let text = &input[index..=close];
                    held.push(if predicate {
                        spatial_predicate(text, limits, order)?
                    } else {
                        let (geometry, _) = geometry(text, limits, order, 0)?;
                        Expression::Value(ValueExpression::Geometry(geometry))
                    });
                    out.push_str(&input[copied..index]);
                    out.push_str(PLACEHOLDER);
                    out.push_str(&(held.len() - 1).to_string());
                    out.push_str("__");
                    index = close + 1;
                    copied = index;
                } else {
                    index = end;
                }
            }
            _ => index += 1,
        }
    }
    out.push_str(&input[copied..]);
    Ok((out, held))
}

/// Where the parenthesis that opens a text is closed.
fn closing(text: &str) -> Option<usize> {
    let mut depth = 0_usize;
    for (offset, byte) in text.bytes().enumerate() {
        match byte {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(offset);
                }
            }
            _ => {}
        }
    }
    None
}

/// A byte of an unquoted word; every byte of a non-ASCII character belongs to it.
fn word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || !byte.is_ascii()
}

/// Splits `NAME(a, b)` into its name and the arguments between commas of the outermost level.
fn call_parts(text: &str, limits: FilterLimits) -> Result<(&str, Vec<&str>), FilterError> {
    let (name, arguments) = text
        .trim()
        .strip_suffix(')')
        .and_then(|text| text.split_once('('))
        .ok_or(FilterError::Syntax)?;
    let mut depth = 0_usize;
    let mut parts = Vec::new();
    let mut start = 0;
    for (index, character) in arguments.char_indices() {
        match character {
            '(' => {
                depth += 1;
                if depth > limits.max_depth {
                    return Err(FilterError::LimitExceeded);
                }
            }
            ')' => depth = depth.checked_sub(1).ok_or(FilterError::Syntax)?,
            ',' if depth == 0 => {
                parts.push(arguments[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    parts.push(arguments[start..].trim());
    Ok((name.trim(), parts))
}

fn finite(text: &str) -> Result<f64, FilterError> {
    text.parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
        .ok_or(FilterError::Syntax)
}

/// Well-known text, `ENVELOPE(west, east, south, north)` or `buffer(geometry, distance)`.
fn geometry(
    text: &str,
    limits: FilterLimits,
    order: AxisOrder,
    depth: usize,
) -> Result<(Geometry, Option<CrsId>), FilterError> {
    if depth > limits.max_depth {
        return Err(FilterError::LimitExceeded);
    }
    let name = text.split('(').next().unwrap_or_default().trim();
    if name.eq_ignore_ascii_case("ENVELOPE") {
        let (_, parts) = call_parts(text, limits)?;
        let [west, east, south, north] = parts.as_slice() else {
            return Err(FilterError::Syntax);
        };
        let [west, east, south, north] =
            [finite(west)?, finite(east)?, finite(south)?, finite(north)?];
        return Ok((
            Geometry::Polygon(vec![vec![
                Coordinate::xy(west, south),
                Coordinate::xy(east, south),
                Coordinate::xy(east, north),
                Coordinate::xy(west, north),
                Coordinate::xy(west, south),
            ]]),
            None,
        ));
    }
    if name.eq_ignore_ascii_case("buffer") {
        let (_, parts) = call_parts(text, limits)?;
        let [inner, distance] = parts.as_slice() else {
            return Err(FilterError::Syntax);
        };
        let (inner, crs) = geometry(inner, limits, order, depth + 1)?;
        let area = tastegeo_datastore_api::buffer(&inner, finite(distance)?)
            .map_err(FilterError::from_store)?;
        return Ok((area, crs));
    }
    let mut decoded = tastegeo_geometry::from_wkt(
        text,
        GeometryLimits {
            max_input_bytes: limits.max_input_bytes,
            max_coordinates: limits.max_nodes.saturating_mul(1024),
            max_collection_depth: limits.max_depth,
        },
    )
    .map_err(|_| FilterError::Syntax)?;
    if order == AxisOrder::NorthEast && decoded.srid.is_none() {
        tastegeo_geometry::swap_axes(&mut decoded.geometry);
    }
    Ok((decoded.geometry, decoded.srid.map(CrsId::Epsg)))
}

fn spatial_predicate(
    text: &str,
    limits: FilterLimits,
    order: AxisOrder,
) -> Result<Expression, FilterError> {
    let (name, parts) = call_parts(text, limits)?;
    let operator = spatial_operator(name);
    if parts.len() != if operator.is_some() { 2 } else { 4 } {
        return Err(FilterError::Syntax);
    }
    let property = parts[0];
    let property = property
        .strip_prefix('"')
        .and_then(|quoted| quoted.strip_suffix('"'))
        .unwrap_or(property);
    if property.is_empty()
        || property.len() > 256
        || !property
            .chars()
            .all(|value| value == '_' || value == ':' || value.is_alphanumeric())
    {
        return Err(FilterError::Syntax);
    }
    let property = property.to_owned();
    let (geometry, crs) = geometry(parts[1], limits, order, 0)?;
    if let Some(operator) = operator {
        return Ok(Expression::Spatial {
            property,
            operator,
            geometry,
            crs,
        });
    }
    let distance = finite(parts[2])?;
    if distance < 0.0 {
        return Err(FilterError::Syntax);
    }
    // Miles are written in two words, so they never reach a store as a unit of their own.
    let unit = parts[3]
        .split_ascii_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let (distance, unit) = if unit.eq_ignore_ascii_case("statute miles") {
        (
            distance * 1609.344,
            tastegeo_datastore_api::DistanceUnit::Metre,
        )
    } else if unit.eq_ignore_ascii_case("nautical miles") {
        (
            distance * 1852.0,
            tastegeo_datastore_api::DistanceUnit::Metre,
        )
    } else {
        (distance, distance_unit(&unit).ok_or(FilterError::Syntax)?)
    };
    Ok(Expression::Distance {
        property,
        operator: distance_operator(name).ok_or(FilterError::Syntax)?,
        geometry,
        crs,
        distance,
        unit,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Token {
    Word(String),
    String(String),
    Number(String),
    /// A date or an instant written without quotes.
    Time(String),
    Left,
    Right,
    Comma,
    Equal,
    NotEqual,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
    Plus,
    Minus,
    Star,
    Slash,
}

pub(super) fn tokenize(input: &str, limits: FilterLimits) -> Result<Vec<Token>, FilterError> {
    let bytes = input.as_bytes();
    let mut position = 0;
    let mut tokens = Vec::new();
    while position < bytes.len() {
        if tokens.len() >= limits.max_tokens {
            return Err(FilterError::LimitExceeded);
        }
        let byte = bytes[position];
        if byte.is_ascii_whitespace() {
            position += 1;
            continue;
        }
        let single = match byte {
            b'(' | b'[' => Some(Token::Left),
            b')' | b']' => Some(Token::Right),
            b',' => Some(Token::Comma),
            b'+' => Some(Token::Plus),
            b'-' => Some(Token::Minus),
            b'*' => Some(Token::Star),
            b'/' => Some(Token::Slash),
            _ => None,
        };
        if let Some(token) = single {
            tokens.push(token);
            position += 1;
            continue;
        }
        if matches!(byte, b'<' | b'>' | b'!' | b'=') {
            let (token, consumed) = match (byte, bytes.get(position + 1).copied()) {
                (b'=', Some(b'=')) => (Token::Equal, 2),
                (b'=', _) => (Token::Equal, 1),
                (b'<', Some(b'=')) => (Token::LessOrEqual, 2),
                (b'>', Some(b'=')) => (Token::GreaterOrEqual, 2),
                (b'<', Some(b'>')) | (b'!', Some(b'=')) => (Token::NotEqual, 2),
                (b'<', _) => (Token::Less, 1),
                (b'>', _) => (Token::Greater, 1),
                _ => return Err(FilterError::Syntax),
            };
            tokens.push(token);
            position += consumed;
            continue;
        }
        if byte == b'\'' {
            let (value, next) = quoted(input, position, b'\'', limits.max_literal_bytes)?;
            tokens.push(Token::String(value));
            position = next;
            continue;
        }
        if byte == b'"' {
            let (value, next) = quoted(input, position, b'"', 256)?;
            tokens.push(Token::Word(value));
            position = next;
            continue;
        }
        let rest = input.get(position..).ok_or(FilterError::Syntax)?;
        if rest.starts_with(|first: char| first == '_' || first.is_alphabetic()) {
            let length = rest
                .find(|next: char| !(next.is_alphanumeric() || matches!(next, '_' | '.' | ':')))
                .unwrap_or(rest.len());
            tokens.push(Token::Word(rest[..length].to_owned()));
            position += length;
            continue;
        }
        if let Some(length) = time_length(rest.as_bytes()) {
            let mut text = rest[..length].to_owned();
            // RFC 3339 separates the hours and minutes of an offset.
            if length > 5 && matches!(text.as_bytes()[length - 5], b'+' | b'-') && length > 10 {
                text.insert(length - 2, ':');
            }
            if parse_temporal_position(&text).is_none() {
                return Err(FilterError::Syntax);
            }
            tokens.push(Token::Time(text));
            position += length;
            continue;
        }
        if byte.is_ascii_digit() || byte == b'.' {
            let start = position;
            position += 1;
            let mut exponent = false;
            while position < bytes.len() {
                if bytes[position].is_ascii_digit() || bytes[position] == b'.' {
                    position += 1;
                } else if !exponent && matches!(bytes[position], b'e' | b'E') {
                    exponent = true;
                    position += 1;
                    if matches!(bytes.get(position), Some(b'+' | b'-')) {
                        position += 1;
                    }
                } else {
                    break;
                }
            }
            let number = input.get(start..position).ok_or(FilterError::Syntax)?;
            finite(number)?;
            tokens.push(Token::Number(number.to_owned()));
            continue;
        }
        return Err(FilterError::Syntax);
    }
    Ok(tokens)
}

/// How many bytes a date (`2020-01-31`), alone or with a time and an offset, takes at the start.
fn time_length(bytes: &[u8]) -> Option<usize> {
    let matches = |at: usize, pattern: &str| {
        bytes.len() >= at + pattern.len()
            && pattern.bytes().zip(&bytes[at..]).all(|(wanted, byte)| {
                if wanted == b'0' {
                    byte.is_ascii_digit()
                } else {
                    wanted == *byte
                }
            })
    };
    if !matches(0, "0000-00-00") {
        return None;
    }
    if !matches(10, "T00:00:00") {
        return Some(10);
    }
    let mut end = 19;
    if bytes.get(end) == Some(&b'.') {
        end += 1;
        while bytes.get(end).is_some_and(u8::is_ascii_digit) {
            end += 1;
        }
    }
    let offset = ["Z", "+00:00", "-00:00", "+0000", "-0000"]
        .into_iter()
        .find(|pattern| matches(end, pattern));
    Some(end + offset.map_or(0, str::len))
}

fn quoted(
    input: &str,
    start: usize,
    delimiter: u8,
    max_bytes: usize,
) -> Result<(String, usize), FilterError> {
    let bytes = input.as_bytes();
    let mut position = start + 1;
    let mut output = String::new();
    while position < bytes.len() {
        if bytes[position] == delimiter {
            if bytes.get(position + 1) == Some(&delimiter) {
                output.push(char::from(delimiter));
                position += 2;
            } else {
                return Ok((output, position + 1));
            }
        } else {
            let remainder = input.get(position..).ok_or(FilterError::Syntax)?;
            let character = remainder.chars().next().ok_or(FilterError::Syntax)?;
            output.push(character);
            position += character.len_utf8();
        }
        if output.len() > max_bytes {
            return Err(FilterError::LimitExceeded);
        }
    }
    Err(FilterError::Syntax)
}

pub(super) fn value_of(literal: LiteralValue) -> Result<ValueExpression, FilterError> {
    Ok(ValueExpression::Literal(match literal {
        LiteralValue::Boolean(value) => Literal::Boolean(value),
        LiteralValue::Int64(value) => Literal::Int64(value),
        LiteralValue::Float64(value) => Literal::Float64(value),
        LiteralValue::Decimal(value) => Literal::Decimal(value),
        LiteralValue::String(value) => Literal::String(value),
        LiteralValue::Temporal(value) => {
            return instant(&value).map(|time| ValueExpression::Time(rfc3339(time)));
        }
    }))
}

fn literal_of(value: &ValueExpression) -> Option<LiteralValue> {
    Some(match value {
        ValueExpression::Literal(Literal::Boolean(value)) => LiteralValue::Boolean(*value),
        ValueExpression::Literal(Literal::Int64(value)) => LiteralValue::Int64(*value),
        ValueExpression::Literal(Literal::Float64(value)) => LiteralValue::Float64(*value),
        ValueExpression::Literal(Literal::Decimal(value)) => LiteralValue::Decimal(value.clone()),
        ValueExpression::Literal(Literal::String(value)) => LiteralValue::String(value.clone()),
        ValueExpression::Time(value) => LiteralValue::Temporal(value.clone()),
        _ => return None,
    })
}

fn number_of(value: &ValueExpression) -> Option<LiteralValue> {
    literal_of(value).filter(|value| {
        matches!(
            value,
            LiteralValue::Int64(_) | LiteralValue::Float64(_) | LiteralValue::Decimal(_)
        )
    })
}

/// The simplest expression that states a comparison; stores search the simple ones by index.
pub(super) fn comparison(
    left: ValueExpression,
    operator: ComparisonOperator,
    right: ValueExpression,
) -> Expression {
    match (&left, &right) {
        (ValueExpression::Property(left), ValueExpression::Property(right)) => {
            return Expression::PropertyCompare {
                left: left.clone(),
                operator,
                right: right.clone(),
            };
        }
        (ValueExpression::Property(property), value) => {
            if let Some(literal) = literal_of(value) {
                return Expression::Compare {
                    property: property.clone(),
                    operator,
                    literal,
                };
            }
        }
        (value, ValueExpression::Property(property)) => {
            if let Some(literal) = literal_of(value) {
                return Expression::Compare {
                    property: property.clone(),
                    operator: reverse_comparison_operator(operator),
                    literal,
                };
            }
        }
        (ValueExpression::Call(function, arguments), value) => {
            if let [ValueExpression::Property(property)] = arguments.as_slice()
                && let Some(literal) = literal_of(value)
                && let Some(function) = match (function, &literal) {
                    (Function::LowerCase, LiteralValue::String(_)) => {
                        Some(StringFunctionOperator::LowerCase)
                    }
                    (Function::UpperCase, LiteralValue::String(_)) => {
                        Some(StringFunctionOperator::UpperCase)
                    }
                    (Function::Length, LiteralValue::Int64(_)) => {
                        Some(StringFunctionOperator::Length)
                    }
                    _ => None,
                }
            {
                return Expression::FunctionCompare {
                    property: property.clone(),
                    function,
                    comparison: operator,
                    literal,
                };
            }
            if let [ValueExpression::Property(property), operand] = arguments.as_slice()
                && let Some(operand) = number_of(operand)
                && let Some(target) = number_of(value)
                && let Some(arithmetic) = match function {
                    Function::Add => Some(ArithmeticOperator::Add),
                    Function::Subtract => Some(ArithmeticOperator::Subtract),
                    Function::Multiply => Some(ArithmeticOperator::Multiply),
                    Function::Divide => Some(ArithmeticOperator::Divide),
                    _ => None,
                }
            {
                return Expression::ArithmeticCompare {
                    property: property.clone(),
                    arithmetic,
                    operand,
                    comparison: operator,
                    target,
                };
            }
        }
        _ => {}
    }
    Expression::Value(ValueExpression::compare(
        left,
        lower_comparison(operator),
        right,
    ))
}

pub(super) fn between(
    value: ValueExpression,
    lower: ValueExpression,
    upper: ValueExpression,
) -> Expression {
    if let ValueExpression::Property(property) = &value
        && let (Some(lower), Some(upper)) = (literal_of(&lower), literal_of(&upper))
    {
        return Expression::Between {
            property: property.clone(),
            lower,
            upper,
        };
    }
    Expression::Value(ValueExpression::between(value, lower, upper))
}

pub(super) fn like(value: ValueExpression, pattern: String, case_sensitive: bool) -> Expression {
    if let ValueExpression::Property(property) = value {
        Expression::Like {
            property,
            pattern,
            case_sensitive,
        }
    } else {
        Expression::Value(ValueExpression::Call(
            Function::Like { case_sensitive },
            vec![value, ValueExpression::Literal(Literal::String(pattern))],
        ))
    }
}

pub(super) fn is_null(value: ValueExpression) -> Expression {
    if let ValueExpression::Property(property) = value {
        Expression::IsNull { property }
    } else {
        Expression::Value(ValueExpression::Call(Function::IsNull, vec![value]))
    }
}

fn instant(text: &str) -> Result<DateTime<Utc>, FilterError> {
    match parse_temporal_position(text).ok_or(FilterError::Syntax)? {
        TemporalPosition::Date(date) => Ok(date.and_time(chrono::NaiveTime::MIN).and_utc()),
        TemporalPosition::DateTime(micros) => {
            DateTime::from_timestamp_micros(micros).ok_or(FilterError::Syntax)
        }
    }
}

fn rfc3339(time: DateTime<Utc>) -> String {
    time.to_rfc3339_opts(SecondsFormat::AutoSi, true)
}

/// An ISO 8601 duration such as `P1Y2M10DT2H30M`, as calendar months and a length of time.
fn duration(text: &str) -> Option<(Months, TimeDelta)> {
    let text = text.to_ascii_uppercase();
    let (days, time) = match text.strip_prefix('P') {
        Some(rest) => rest.split_once('T').unwrap_or((rest, "")),
        None => ("", text.strip_prefix('T')?),
    };
    if days.is_empty() && time.is_empty() {
        return None;
    }
    let mut months = 0_u32;
    let mut length = TimeDelta::zero();
    for (part, in_time) in [(days, false), (time, true)] {
        for piece in part.split_inclusive(|unit: char| unit.is_ascii_alphabetic()) {
            let (count, unit) = piece.split_at(piece.len().checked_sub(1)?);
            let count = count.parse::<u32>().ok()?;
            let long = i64::from(count);
            match (unit, in_time) {
                ("Y", false) => months = months.checked_add(count.checked_mul(12)?)?,
                ("M", false) => months = months.checked_add(count)?,
                ("D", false) => length = length.checked_add(&TimeDelta::try_days(long)?)?,
                ("H", true) => length = length.checked_add(&TimeDelta::try_hours(long)?)?,
                ("M", true) => length = length.checked_add(&TimeDelta::try_minutes(long)?)?,
                ("S", true) => length = length.checked_add(&TimeDelta::try_seconds(long)?)?,
                _ => return None,
            }
        }
    }
    Some((Months::new(months), length))
}

pub(super) struct Parser<'a> {
    pub(super) tokens: &'a [Token],
    pub(super) position: usize,
    pub(super) nodes: usize,
    pub(super) depth: usize,
    pub(super) limits: FilterLimits,
    /// Spatial predicates and geometries standing in the tokens as placeholder words.
    pub(super) held: &'a [Expression],
}

impl Parser<'_> {
    pub(super) fn parse_or(&mut self) -> Result<Expression, FilterError> {
        let mut children = vec![self.parse_and()?];
        while self.consume_word("OR") {
            children.push(self.parse_and()?);
        }
        if children.len() == 1 {
            Ok(children.pop().expect("one child"))
        } else {
            self.node(Expression::Or(children))
        }
    }

    fn parse_and(&mut self) -> Result<Expression, FilterError> {
        let mut children = vec![self.parse_not()?];
        while self.consume_word("AND") {
            children.push(self.parse_not()?);
        }
        if children.len() == 1 {
            Ok(children.pop().expect("one child"))
        } else {
            self.node(Expression::And(children))
        }
    }

    fn parse_not(&mut self) -> Result<Expression, FilterError> {
        if self.consume_word("NOT") {
            self.enter()?;
            let child = self.parse_not()?;
            self.leave();
            self.node(Expression::Not(Box::new(child)))
        } else {
            self.parse_primary()
        }
    }

    fn parse_primary(&mut self) -> Result<Expression, FilterError> {
        if self.peek() == Some(&Token::Left) && self.group_is_condition() {
            self.position += 1;
            self.enter()?;
            let expression = self.parse_or()?;
            self.expect(&Token::Right)?;
            self.leave();
            return Ok(expression);
        }
        if self.consume_word("INCLUDE") {
            return self.node(Expression::Include);
        }
        if self.consume_word("EXCLUDE") {
            return self.node(Expression::Exclude);
        }
        if self.peek_word("BBOX") && self.tokens.get(self.position + 1) == Some(&Token::Left) {
            return self.parse_bbox();
        }
        if self.peek_word("IN") && self.tokens.get(self.position + 1) == Some(&Token::Left) {
            return self.parse_identifiers();
        }
        if let Some(expression) = self.held_here()
            && !matches!(expression, Expression::Value(_))
        {
            let expression = expression.clone();
            self.position += 1;
            return self.node(expression);
        }
        self.parse_predicate()
    }

    fn held_at(&self, position: usize) -> Option<&Expression> {
        let Some(Token::Word(word)) = self.tokens.get(position) else {
            return None;
        };
        let index = word.strip_prefix(PLACEHOLDER)?.strip_suffix("__")?;
        self.held.get(index.parse::<usize>().ok()?)
    }

    fn held_here(&self) -> Option<&Expression> {
        self.held_at(self.position)
    }

    /// Whether the parenthesis at the current token holds a condition, not a value to compare.
    fn group_is_condition(&self) -> bool {
        let mut depth = 0_usize;
        for (position, token) in self.tokens.iter().enumerate().skip(self.position) {
            match token {
                Token::Left => depth += 1,
                Token::Right => {
                    depth -= 1;
                    if depth == 0 {
                        return false;
                    }
                }
                Token::Equal
                | Token::NotEqual
                | Token::Less
                | Token::LessOrEqual
                | Token::Greater
                | Token::GreaterOrEqual => return true,
                Token::Word(word)
                    if CONDITION_WORDS
                        .iter()
                        .any(|known| known.eq_ignore_ascii_case(word))
                        || self
                            .held_at(position)
                            .is_some_and(|held| !matches!(held, Expression::Value(_))) =>
                {
                    return true;
                }
                _ => {}
            }
        }
        true
    }

    fn parse_bbox(&mut self) -> Result<Expression, FilterError> {
        self.position += 1;
        self.expect(&Token::Left)?;
        let property = self.property()?;
        self.expect(&Token::Comma)?;
        let min_x = self.number()?;
        self.expect(&Token::Comma)?;
        let min_y = self.number()?;
        self.expect(&Token::Comma)?;
        let max_x = self.number()?;
        self.expect(&Token::Comma)?;
        let max_y = self.number()?;
        let (crs, axis) = if self.consume(&Token::Comma) {
            let value = match self.next().ok_or(FilterError::Syntax)? {
                Token::String(value) | Token::Word(value) => value.clone(),
                _ => return Err(FilterError::Syntax),
            };
            let (crs, axis) = tastegeo_crs::parse_ogc_crs(&value).map_err(|_| FilterError::Type)?;
            (Some(crs), axis)
        } else {
            (None, AxisOrder::EastNorth)
        };
        self.expect(&Token::Right)?;
        self.node(Expression::Bbox {
            property,
            envelope: if axis == AxisOrder::NorthEast {
                Envelope::new(min_y, min_x, max_y, max_x)
            } else {
                Envelope::new(min_x, min_y, max_x, max_y)
            },
            crs,
        })
    }

    /// `IN ('roads.1', 'roads.2')`: the features with these identifiers.
    fn parse_identifiers(&mut self) -> Result<Expression, FilterError> {
        self.position += 1;
        let identifiers = self
            .value_list()?
            .into_iter()
            .map(|value| match value {
                ValueExpression::Literal(Literal::String(value)) => Ok(value),
                ValueExpression::Literal(Literal::Int64(value)) => Ok(value.to_string()),
                _ => Err(FilterError::Syntax),
            })
            .map(|value| value.map(Expression::ResourceId))
            .collect::<Result<Vec<_>, _>>()?;
        self.node(Expression::Or(identifiers))
    }

    fn value_list(&mut self) -> Result<Vec<ValueExpression>, FilterError> {
        self.expect(&Token::Left)?;
        let mut values = vec![self.value()?];
        while self.consume(&Token::Comma) {
            if values.len() >= self.limits.max_in_values {
                return Err(FilterError::LimitExceeded);
            }
            values.push(self.value()?);
        }
        self.expect(&Token::Right)?;
        Ok(values)
    }

    fn parse_predicate(&mut self) -> Result<Expression, FilterError> {
        let value = self.value()?;
        if self.consume_word("IS") {
            let negated = self.consume_word("NOT");
            self.expect_word("NULL")?;
            return self.negated_if(negated, is_null(value));
        }
        let negated = self.consume_word("NOT");
        if self.consume_word("BETWEEN") {
            let lower = self.value()?;
            self.expect_word("AND")?;
            let upper = self.value()?;
            return self.negated_if(negated, between(value, lower, upper));
        }
        let case_sensitive = self.peek_word("LIKE");
        if self.consume_word("LIKE") || self.consume_word("ILIKE") {
            let Token::String(pattern) = self.next().ok_or(FilterError::Syntax)? else {
                return Err(FilterError::Syntax);
            };
            let pattern = pattern.clone();
            return self.negated_if(negated, like(value, pattern, case_sensitive));
        }
        if self.consume_word("IN") {
            let values = self.value_list()?;
            let literals = values.iter().map(literal_of).collect::<Option<Vec<_>>>();
            let expression = match (&value, literals) {
                (ValueExpression::Property(property), Some(values)) => Expression::In {
                    property: property.clone(),
                    values,
                },
                _ => Expression::Value(ValueExpression::one_of(value, values)),
            };
            return self.negated_if(negated, expression);
        }
        if negated {
            return Err(FilterError::Syntax);
        }
        if let Some(expression) = self.parse_temporal(&value)? {
            return self.node(expression);
        }
        let operator = self.comparison_operator()?;
        let right = self.value()?;
        self.node(comparison(value, operator, right))
    }

    fn negated_if(
        &mut self,
        negated: bool,
        expression: Expression,
    ) -> Result<Expression, FilterError> {
        let expression = self.node(expression)?;
        if negated {
            self.node(Expression::Not(Box::new(expression)))
        } else {
            Ok(expression)
        }
    }

    /// `BEFORE`, `AFTER`, `TEQUALS` and `DURING`, the last with both ends of its period included.
    fn parse_temporal(
        &mut self,
        value: &ValueExpression,
    ) -> Result<Option<Expression>, FilterError> {
        use ComparisonOperator::{Equal, Greater, GreaterOrEqual, Less, LessOrEqual};
        let compare = |operator, time| {
            comparison(
                value.clone(),
                operator,
                ValueExpression::Time(rfc3339(time)),
            )
        };
        if self.consume_word("TEQUALS") {
            let Some(Token::Time(time)) = self.next() else {
                return Err(FilterError::Syntax);
            };
            return Ok(Some(compare(Equal, instant(time)?)));
        }
        let before = self.consume_word("BEFORE");
        let joined = before && self.consume_word("OR");
        if joined || (!before && self.peek_word("DURING")) {
            self.expect_word("DURING")?;
            let after = !joined && self.consume_word("OR");
            if after {
                self.expect_word("AFTER")?;
            }
            let (begin, end) = self.period()?;
            return Ok(Some(if joined {
                compare(LessOrEqual, end)
            } else if after {
                compare(GreaterOrEqual, begin)
            } else {
                Expression::And(vec![
                    compare(GreaterOrEqual, begin),
                    compare(LessOrEqual, end),
                ])
            }));
        }
        if before || self.consume_word("AFTER") {
            let single = matches!(self.peek(), Some(Token::Time(_)))
                && self.tokens.get(self.position + 1) != Some(&Token::Slash);
            let (begin, end) = if single {
                let Some(Token::Time(time)) = self.next() else {
                    return Err(FilterError::Syntax);
                };
                let time = instant(time)?;
                (time, time)
            } else {
                self.period()?
            };
            return Ok(Some(if before {
                compare(Less, begin)
            } else {
                compare(Greater, end)
            }));
        }
        Ok(None)
    }

    /// `begin/end`, `begin/duration` or `duration/end`.
    fn period(&mut self) -> Result<(DateTime<Utc>, DateTime<Utc>), FilterError> {
        let first = self.next().ok_or(FilterError::Syntax)?.clone();
        self.expect(&Token::Slash)?;
        let second = self.next().ok_or(FilterError::Syntax)?.clone();
        let (begin, end) = match (&first, &second) {
            (Token::Time(begin), Token::Time(end)) => (instant(begin)?, instant(end)?),
            (Token::Time(begin), Token::Word(length)) => {
                let begin = instant(begin)?;
                let (months, rest) = duration(length).ok_or(FilterError::Syntax)?;
                let end = begin
                    .checked_add_months(months)
                    .and_then(|time| time.checked_add_signed(rest));
                (begin, end.ok_or(FilterError::Syntax)?)
            }
            (Token::Word(length), Token::Time(end)) => {
                let end = instant(end)?;
                let (months, rest) = duration(length).ok_or(FilterError::Syntax)?;
                let begin = end
                    .checked_sub_months(months)
                    .and_then(|time| time.checked_sub_signed(rest));
                (begin.ok_or(FilterError::Syntax)?, end)
            }
            _ => return Err(FilterError::Syntax),
        };
        if begin > end {
            return Err(FilterError::Type);
        }
        Ok((begin, end))
    }

    fn value(&mut self) -> Result<ValueExpression, FilterError> {
        let mut left = self.product()?;
        loop {
            let function = match self.peek() {
                Some(Token::Plus) => Function::Add,
                Some(Token::Minus) => Function::Subtract,
                _ => return Ok(left),
            };
            self.position += 1;
            left = ValueExpression::Call(function, vec![left, self.product()?]);
        }
    }

    fn product(&mut self) -> Result<ValueExpression, FilterError> {
        let mut left = self.operand()?;
        loop {
            let function = match self.peek() {
                Some(Token::Star) => Function::Multiply,
                Some(Token::Slash) => Function::Divide,
                _ => return Ok(left),
            };
            self.position += 1;
            left = ValueExpression::Call(function, vec![left, self.operand()?]);
        }
    }

    fn operand(&mut self) -> Result<ValueExpression, FilterError> {
        self.count()?;
        if self.consume(&Token::Left) {
            self.enter()?;
            let value = self.value()?;
            self.expect(&Token::Right)?;
            self.leave();
            return Ok(value);
        }
        if let Some(Expression::Value(value)) = self.held_here() {
            let value = value.clone();
            self.position += 1;
            return Ok(value);
        }
        let next = self.tokens.get(self.position + 1);
        if let Some(Token::Word(word)) = self.peek() {
            let is = |known: &str| known.eq_ignore_ascii_case(word);
            if next == Some(&Token::Left) {
                let name = word.clone();
                self.position += 1;
                self.enter()?;
                let arguments = if self.tokens.get(self.position + 1) == Some(&Token::Right) {
                    self.position += 2;
                    Vec::new()
                } else {
                    self.value_list()?
                };
                self.leave();
                return ValueExpression::call(&name, arguments).ok_or(FilterError::Unsupported);
            }
            let literal = is("TRUE")
                || is("FALSE")
                || ((is("DATE") || is("TIMESTAMP")) && matches!(next, Some(Token::String(_))));
            if !literal {
                return self.property().map(ValueExpression::Property);
            }
        }
        value_of(self.literal()?)
    }

    fn literal(&mut self) -> Result<LiteralValue, FilterError> {
        let sign = if self.consume(&Token::Minus) {
            Some(true)
        } else if self.consume(&Token::Plus) {
            Some(false)
        } else {
            None
        };
        let negative = sign == Some(true);
        let token = self.next().ok_or(FilterError::Syntax)?.clone();
        match token {
            Token::String(value) if sign.is_none() => Ok(LiteralValue::String(value)),
            Token::Time(value) if sign.is_none() => Ok(LiteralValue::Temporal(value)),
            Token::Number(value) => {
                // ECQL in the fixed GeoServer runtime uses Double for decimal
                // lexemes and Long for integer lexemes. Preserve that parser
                // contract independently of exact database attribute values.
                if value.contains(['.', 'e', 'E']) {
                    let value = finite(&value)?;
                    Ok(LiteralValue::Float64(if negative { -value } else { value }))
                } else {
                    let value = value.parse::<i64>().map_err(|_| FilterError::Syntax)?;
                    Ok(LiteralValue::Int64(if negative {
                        value.checked_neg().ok_or(FilterError::Syntax)?
                    } else {
                        value
                    }))
                }
            }
            Token::Word(value) if sign.is_none() && value.eq_ignore_ascii_case("TRUE") => {
                Ok(LiteralValue::Boolean(true))
            }
            Token::Word(value) if sign.is_none() && value.eq_ignore_ascii_case("FALSE") => {
                Ok(LiteralValue::Boolean(false))
            }
            Token::Word(kind)
                if sign.is_none()
                    && (kind.eq_ignore_ascii_case("DATE")
                        || kind.eq_ignore_ascii_case("TIMESTAMP")) =>
            {
                let Token::String(value) = self.next().ok_or(FilterError::Syntax)? else {
                    return Err(FilterError::Syntax);
                };
                let valid = if kind.eq_ignore_ascii_case("DATE") {
                    tastegeo_datastore_api::is_valid_date_literal(value)
                } else {
                    tastegeo_datastore_api::is_valid_datetime_literal(value)
                };
                if valid {
                    Ok(LiteralValue::String(value.clone()))
                } else {
                    Err(FilterError::Syntax)
                }
            }
            _ => Err(FilterError::Syntax),
        }
    }

    fn property(&mut self) -> Result<String, FilterError> {
        let Token::Word(value) = self.next().ok_or(FilterError::Syntax)? else {
            return Err(FilterError::Syntax);
        };
        if value.len() > 256 {
            Err(FilterError::LimitExceeded)
        } else {
            Ok(value.clone())
        }
    }

    fn number(&mut self) -> Result<f64, FilterError> {
        let negative = if self.consume(&Token::Minus) {
            true
        } else {
            self.consume(&Token::Plus);
            false
        };
        let Token::Number(value) = self.next().ok_or(FilterError::Syntax)? else {
            return Err(FilterError::Syntax);
        };
        finite(value).map(|value| if negative { -value } else { value })
    }

    fn comparison_operator(&mut self) -> Result<ComparisonOperator, FilterError> {
        match self.next().ok_or(FilterError::Syntax)? {
            Token::Equal => Ok(ComparisonOperator::Equal),
            Token::NotEqual => Ok(ComparisonOperator::NotEqual),
            Token::Less => Ok(ComparisonOperator::Less),
            Token::LessOrEqual => Ok(ComparisonOperator::LessOrEqual),
            Token::Greater => Ok(ComparisonOperator::Greater),
            Token::GreaterOrEqual => Ok(ComparisonOperator::GreaterOrEqual),
            _ => Err(FilterError::Syntax),
        }
    }

    fn count(&mut self) -> Result<(), FilterError> {
        self.nodes += 1;
        if self.nodes > self.limits.max_nodes {
            Err(FilterError::LimitExceeded)
        } else {
            Ok(())
        }
    }

    fn node(&mut self, expression: Expression) -> Result<Expression, FilterError> {
        self.count().map(|()| expression)
    }

    fn enter(&mut self) -> Result<(), FilterError> {
        self.depth += 1;
        if self.depth > self.limits.max_depth {
            Err(FilterError::LimitExceeded)
        } else {
            Ok(())
        }
    }

    fn leave(&mut self) {
        self.depth -= 1;
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.position)
    }

    fn peek_word(&self, expected: &str) -> bool {
        matches!(self.peek(), Some(Token::Word(value)) if value.eq_ignore_ascii_case(expected))
    }

    fn consume_word(&mut self, expected: &str) -> bool {
        if self.peek_word(expected) {
            self.position += 1;
            true
        } else {
            false
        }
    }

    fn expect_word(&mut self, expected: &str) -> Result<(), FilterError> {
        if self.consume_word(expected) {
            Ok(())
        } else {
            Err(FilterError::Syntax)
        }
    }

    fn consume(&mut self, expected: &Token) -> bool {
        if self.peek() == Some(expected) {
            self.position += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, expected: &Token) -> Result<(), FilterError> {
        if self.consume(expected) {
            Ok(())
        } else {
            Err(FilterError::Syntax)
        }
    }

    fn next(&mut self) -> Option<&Token> {
        let token = self.tokens.get(self.position);
        self.position += usize::from(token.is_some());
        token
    }
}
