//! Value expressions of a filter: properties, literals, geometries and the functions over them.
//!
//! [`ValueExpression::typed`] resolves an expression against a schema and writes every implicit
//! conversion out, so a store translates or evaluates it without conversion rules of its own.

use std::{cmp::Ordering, fmt::Write as _};

use chrono::{DateTime, NaiveDate, NaiveDateTime, SecondsFormat, Utc};
use geo::{Area, Centroid};
use serde::{Deserialize, Serialize};
use tastegeo_geometry::{Coordinate, Geometry};

use crate::{
    Capability, Comparison, DataType, Feature, FeatureType, Literal, StoreError, Value,
    parse_read_datetime, planar_distance, sql_like_matches, to_geo_geometry,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ValueExpression {
    Property(String),
    Literal(Literal),
    /// An instant, as an RFC 3339 text.
    Time(String),
    Geometry(Geometry),
    Call(Function, Vec<Self>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Function {
    Add,
    Subtract,
    Multiply,
    Divide,
    Compare(Comparison),
    Like {
        case_sensitive: bool,
    },
    /// Whether the first value lies between the second and the third.
    Between,
    /// Whether the first value equals any of the others.
    OneOf,
    IsNull,
    Not,
    If,
    ToText,
    ParseNumber,
    ParseInteger,
    LowerCase,
    UpperCase,
    Capitalize,
    Length,
    Substring,
    SubstringStart,
    Concatenate,
    Trim,
    StartsWith,
    EndsWith,
    IndexOf,
    LastIndexOf,
    Matches,
    EqualsIgnoreCase,
    AbsoluteInteger,
    Absolute,
    Round,
    RoundHalfEven,
    Floor,
    Ceiling,
    SquareRoot,
    Exponential,
    Logarithm,
    Sine,
    Cosine,
    Tangent,
    ArcSine,
    ArcCosine,
    ArcTangent,
    ToDegrees,
    ToRadians,
    /// The angle of a point given as its y and x.
    ArcTangent2,
    Power,
    Remainder,
    Maximum,
    Minimum,
    FormatTime,
    Area,
    GeometryLength,
    X,
    Y,
    GeometryType,
    Distance,
    PointCount,
    Dimension,
    IsValid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueKind {
    Boolean,
    Number,
    Text,
    Time,
    Geometry,
}

/// The functions a filter may call: name, what it is, fewest and most arguments.
pub const FUNCTIONS: &[(&str, Function, usize, usize)] = &[
    ("strToLowerCase", Function::LowerCase, 1, 1),
    ("strToUpperCase", Function::UpperCase, 1, 1),
    ("strCapitalize", Function::Capitalize, 1, 1),
    ("strLength", Function::Length, 1, 1),
    ("strSubstring", Function::Substring, 3, 3),
    ("strSubstringStart", Function::SubstringStart, 2, 2),
    ("strConcat", Function::Concatenate, 2, 2),
    ("Concatenate", Function::Concatenate, 2, 64),
    ("strTrim", Function::Trim, 1, 1),
    ("strStartsWith", Function::StartsWith, 2, 2),
    ("strEndsWith", Function::EndsWith, 2, 2),
    ("strIndexOf", Function::IndexOf, 2, 2),
    ("strLastIndexOf", Function::LastIndexOf, 2, 2),
    ("strMatches", Function::Matches, 2, 2),
    ("isLike", Function::Matches, 2, 2),
    ("strEqualsIgnoreCase", Function::EqualsIgnoreCase, 2, 2),
    ("abs", Function::AbsoluteInteger, 1, 1),
    ("abs_2", Function::AbsoluteInteger, 1, 1),
    ("abs_3", Function::Absolute, 1, 1),
    ("abs_4", Function::Absolute, 1, 1),
    ("round", Function::Round, 1, 1),
    ("round_2", Function::Round, 1, 1),
    ("roundDouble", Function::Round, 1, 1),
    ("rint", Function::RoundHalfEven, 1, 1),
    ("floor", Function::Floor, 1, 1),
    ("ceil", Function::Ceiling, 1, 1),
    ("sqrt", Function::SquareRoot, 1, 1),
    ("exp", Function::Exponential, 1, 1),
    ("log", Function::Logarithm, 1, 1),
    ("sin", Function::Sine, 1, 1),
    ("cos", Function::Cosine, 1, 1),
    ("tan", Function::Tangent, 1, 1),
    ("asin", Function::ArcSine, 1, 1),
    ("acos", Function::ArcCosine, 1, 1),
    ("atan", Function::ArcTangent, 1, 1),
    ("toDegrees", Function::ToDegrees, 1, 1),
    ("toRadians", Function::ToRadians, 1, 1),
    ("atan2", Function::ArcTangent2, 2, 2),
    ("pow", Function::Power, 2, 2),
    ("IEEEremainder", Function::Remainder, 2, 2),
    ("max", Function::Maximum, 2, 2),
    ("max_2", Function::Maximum, 2, 2),
    ("max_3", Function::Maximum, 2, 2),
    ("max_4", Function::Maximum, 2, 2),
    ("min", Function::Minimum, 2, 2),
    ("min_2", Function::Minimum, 2, 2),
    ("min_3", Function::Minimum, 2, 2),
    ("min_4", Function::Minimum, 2, 2),
    ("parseInt", Function::ParseInteger, 1, 1),
    ("parseLong", Function::ParseInteger, 1, 1),
    ("parseDouble", Function::ParseNumber, 1, 1),
    ("dateFormat", Function::FormatTime, 2, 2),
    ("isNull", Function::IsNull, 1, 1),
    ("not", Function::Not, 1, 1),
    ("if_then_else", Function::If, 3, 3),
    ("equalTo", Function::Compare(Comparison::Equal), 2, 2),
    ("notEqualTo", Function::Compare(Comparison::NotEqual), 2, 2),
    ("lessThan", Function::Compare(Comparison::Less), 2, 2),
    (
        "lessEqualThan",
        Function::Compare(Comparison::LessOrEqual),
        2,
        2,
    ),
    ("greaterThan", Function::Compare(Comparison::Greater), 2, 2),
    (
        "greaterEqualThan",
        Function::Compare(Comparison::GreaterOrEqual),
        2,
        2,
    ),
    ("area", Function::Area, 1, 1),
    ("area2", Function::Area, 1, 1),
    ("geomLength", Function::GeometryLength, 1, 1),
    ("getX", Function::X, 1, 1),
    ("getY", Function::Y, 1, 1),
    ("geometryType", Function::GeometryType, 1, 1),
    ("distance", Function::Distance, 2, 2),
    ("numPoints", Function::PointCount, 1, 1),
    ("dimension", Function::Dimension, 1, 1),
    ("isValid", Function::IsValid, 1, 1),
];

impl Function {
    /// What the function gives; `If` gives what its arguments are and is listed as text.
    #[must_use]
    pub const fn returns(self) -> ValueKind {
        match self {
            Self::Compare(_)
            | Self::Like { .. }
            | Self::IsNull
            | Self::Not
            | Self::Between
            | Self::OneOf
            | Self::StartsWith
            | Self::EndsWith
            | Self::Matches
            | Self::EqualsIgnoreCase
            | Self::IsValid => ValueKind::Boolean,
            Self::If
            | Self::ToText
            | Self::LowerCase
            | Self::UpperCase
            | Self::Capitalize
            | Self::Substring
            | Self::SubstringStart
            | Self::Concatenate
            | Self::Trim
            | Self::FormatTime
            | Self::GeometryType => ValueKind::Text,
            _ => ValueKind::Number,
        }
    }
}

impl ValueExpression {
    /// A call of a function by the name a filter gives it, or `None` for a name or a number of
    /// arguments that no function has.
    #[must_use]
    pub fn call(name: &str, mut arguments: Vec<Self>) -> Option<Self> {
        let is = |wanted: &str| name.eq_ignore_ascii_case(wanted);
        if is("between") && arguments.len() == 3 {
            let (upper, lower, value) = (arguments.pop()?, arguments.pop()?, arguments.pop()?);
            return Some(Self::between(value, lower, upper));
        }
        if is("pi") && arguments.is_empty() {
            return Some(Self::Literal(Literal::Float64(std::f64::consts::PI)));
        }
        let listed = name
            .get(..2)
            .filter(|prefix| prefix.eq_ignore_ascii_case("in"))
            .and_then(|_| name[2..].parse::<usize>().ok());
        if is("in") || listed.is_some() {
            if arguments.len() < 2 || listed.is_some_and(|count| count + 1 != arguments.len()) {
                return None;
            }
            let value = arguments.remove(0);
            return Some(Self::one_of(value, arguments));
        }
        if is("dateParse") && arguments.len() == 2 {
            let [
                Self::Literal(Literal::String(pattern)),
                Self::Literal(Literal::String(text)),
            ] = arguments.as_slice()
            else {
                return None;
            };
            return parse_time(pattern, text).map(Self::Time);
        }
        let (_, function, ..) = FUNCTIONS.iter().find(|(known, _, fewest, most)| {
            is(known) && (*fewest..=*most).contains(&arguments.len())
        })?;
        Some(Self::Call(*function, arguments))
    }

    #[must_use]
    pub fn compare(left: Self, comparison: Comparison, right: Self) -> Self {
        Self::Call(Function::Compare(comparison), vec![left, right])
    }

    /// Whether a value lies between two others, both included.
    #[must_use]
    pub fn between(value: Self, lower: Self, upper: Self) -> Self {
        Self::Call(Function::Between, vec![value, lower, upper])
    }

    /// Whether a value equals any of a list.
    #[must_use]
    pub fn one_of(value: Self, mut list: Vec<Self>) -> Self {
        list.insert(0, value);
        Self::Call(Function::OneOf, list)
    }

    /// Visits the name of every property the expression reads.
    ///
    /// # Errors
    /// Returns the first error the visitor returns.
    pub fn properties_mut<E>(
        &mut self,
        visit: &mut impl FnMut(&mut String) -> Result<(), E>,
    ) -> Result<(), E> {
        match self {
            Self::Property(name) => visit(name),
            Self::Call(_, arguments) => arguments
                .iter_mut()
                .try_for_each(|argument| argument.properties_mut(visit)),
            Self::Literal(_) | Self::Time(_) | Self::Geometry(_) => Ok(()),
        }
    }

    /// Writes a true or false expression as an element of an OGC filter whose namespace prefix is
    /// `ogc` or `fes`.
    ///
    /// # Errors
    /// Returns an unsupported-capability error for a geometry, which has no place in it.
    pub fn write_filter_xml(&self, out: &mut String, prefix: &str) -> Result<(), StoreError> {
        let mut tagged = |open: String, close: &str, parts: &[(&str, &Self)]| {
            let _ = write!(out, "<{prefix}:{open}>");
            for (tag, value) in parts {
                if !tag.is_empty() {
                    let _ = write!(out, "<{prefix}:{tag}>");
                }
                value.write_value_xml(out, prefix)?;
                if !tag.is_empty() {
                    let _ = write!(out, "</{prefix}:{tag}>");
                }
            }
            let _ = write!(out, "</{prefix}:{close}>");
            Ok(())
        };
        match self {
            Self::Call(Function::Compare(comparison), arguments) if arguments.len() == 2 => {
                let name = match comparison {
                    Comparison::Equal => "PropertyIsEqualTo",
                    Comparison::NotEqual => "PropertyIsNotEqualTo",
                    Comparison::Less => "PropertyIsLessThan",
                    Comparison::LessOrEqual => "PropertyIsLessThanOrEqualTo",
                    Comparison::Greater => "PropertyIsGreaterThan",
                    Comparison::GreaterOrEqual => "PropertyIsGreaterThanOrEqualTo",
                };
                tagged(
                    name.into(),
                    name,
                    &[("", &arguments[0]), ("", &arguments[1])],
                )
            }
            Self::Call(Function::Like { case_sensitive }, arguments) if arguments.len() == 2 => {
                let escape = if prefix == "fes" {
                    "escapeChar"
                } else {
                    "escape"
                };
                tagged(
                    format!(
                        "PropertyIsLike wildCard=\"%\" singleChar=\"_\" {escape}=\"\\\" matchCase=\"{case_sensitive}\""
                    ),
                    "PropertyIsLike",
                    &[("", &arguments[0]), ("", &arguments[1])],
                )
            }
            Self::Call(Function::IsNull, arguments) if arguments.len() == 1 => tagged(
                "PropertyIsNull".into(),
                "PropertyIsNull",
                &[("", &arguments[0])],
            ),
            Self::Call(Function::Between, arguments) if arguments.len() == 3 => tagged(
                "PropertyIsBetween".into(),
                "PropertyIsBetween",
                &[
                    ("", &arguments[0]),
                    ("LowerBoundary", &arguments[1]),
                    ("UpperBoundary", &arguments[2]),
                ],
            ),
            _ => tagged(
                "PropertyIsEqualTo".into(),
                "PropertyIsEqualTo",
                &[("", self), ("", &Self::Literal(Literal::Boolean(true)))],
            ),
        }
    }

    fn write_value_xml(&self, out: &mut String, prefix: &str) -> Result<(), StoreError> {
        let unsupported = StoreError::UnsupportedCapability(Capability::Filter);
        let (tag, text) = match self {
            Self::Property(name) if prefix == "fes" => ("ValueReference", name.clone()),
            Self::Property(name) => ("PropertyName", name.clone()),
            Self::Literal(literal) => (
                "Literal",
                match literal {
                    Literal::Boolean(value) => value.to_string(),
                    Literal::Int64(value) => value.to_string(),
                    Literal::Float64(value) => value.to_string(),
                    Literal::Decimal(value) => value.to_string(),
                    Literal::String(value) => value.clone(),
                },
            ),
            Self::Time(value) => ("Literal", value.clone()),
            Self::Geometry(_) => return Err(unsupported),
            // The reader converts to text by itself.
            Self::Call(Function::ToText, arguments) => {
                return arguments
                    .iter()
                    .try_for_each(|argument| argument.write_value_xml(out, prefix));
            }
            Self::Call(function, arguments) => {
                let name = match function {
                    Function::Between => "between",
                    Function::OneOf => "in",
                    _ => FUNCTIONS
                        .iter()
                        .find_map(|(name, known, ..)| (known == function).then_some(*name))
                        .unwrap_or_default(),
                };
                let (open, close) = match function {
                    Function::Add => ("Add".to_owned(), "Add"),
                    Function::Subtract => ("Sub".to_owned(), "Sub"),
                    Function::Multiply => ("Mul".to_owned(), "Mul"),
                    Function::Divide => ("Div".to_owned(), "Div"),
                    _ if name.is_empty() => return Err(unsupported),
                    _ => (format!("Function name=\"{name}\""), "Function"),
                };
                let _ = write!(out, "<{prefix}:{open}>");
                for argument in arguments {
                    argument.write_value_xml(out, prefix)?;
                }
                let _ = write!(out, "</{prefix}:{close}>");
                return Ok(());
            }
        };
        let text = text
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        let _ = write!(out, "<{prefix}:{tag}>{text}</{prefix}:{tag}>");
        Ok(())
    }

    /// The expression with every implicit conversion written out.
    ///
    /// # Errors
    /// Returns an invalid-query error for an unknown property or for values that do not fit.
    pub fn typed(self, schema: &FeatureType) -> Result<Self, StoreError> {
        let Self::Call(function, arguments) = self else {
            self.shallow_kind(schema)?;
            return Ok(self);
        };
        let arguments = arguments
            .into_iter()
            .map(|argument| argument.typed(schema))
            .collect::<Result<Vec<_>, _>>()?;
        let mut kinds = arguments
            .iter()
            .map(|argument| argument.shallow_kind(schema))
            .collect::<Result<Vec<_>, _>>()?;
        match function {
            Function::Compare(_) | Function::Between | Function::OneOf => {
                let (Some(first), Some(kind)) = (arguments.first(), kinds.first()) else {
                    return Err(StoreError::InvalidQuery);
                };
                let shared = arguments
                    .iter()
                    .zip(&kinds)
                    .skip(1)
                    .map(|(other, other_kind)| common_kind((first, *kind), (other, *other_kind)))
                    .collect::<Result<Vec<_>, _>>()?;
                let kind = match shared.as_slice() {
                    [] => return Err(StoreError::InvalidQuery),
                    [kind, rest @ ..] if rest.iter().all(|other| other == kind) => *kind,
                    _ => ValueKind::Text,
                };
                kinds.fill(kind);
            }
            Function::If => {
                let &[_, first, second] = kinds.as_slice() else {
                    return Err(StoreError::InvalidQuery);
                };
                let branch = if first == second {
                    first
                } else {
                    ValueKind::Text
                };
                kinds = vec![ValueKind::Boolean, branch, branch];
            }
            Function::IsNull => {}
            _ => {
                for (index, kind) in kinds.iter_mut().enumerate() {
                    *kind = argument_kind(function, index);
                }
            }
        }
        let arguments = arguments
            .into_iter()
            .zip(kinds)
            .map(|(argument, kind)| argument.converted(kind, schema))
            .collect::<Result<Vec<_>, _>>()?;
        let typed = Self::Call(function, arguments);
        typed.kind(schema)?;
        Ok(typed)
    }

    fn converted(self, kind: ValueKind, schema: &FeatureType) -> Result<Self, StoreError> {
        let own = self.shallow_kind(schema)?;
        if own == kind {
            return Ok(self);
        }
        match (self, own, kind) {
            (Self::Literal(Literal::String(text)), _, ValueKind::Number) => number_literal(&text)
                .map(Self::Literal)
                .ok_or(StoreError::InvalidQuery),
            (Self::Literal(Literal::String(text)), _, ValueKind::Boolean) => {
                match text.to_ascii_lowercase().as_str() {
                    "true" => Ok(Self::Literal(Literal::Boolean(true))),
                    "false" => Ok(Self::Literal(Literal::Boolean(false))),
                    _ => Err(StoreError::InvalidQuery),
                }
            }
            (Self::Literal(Literal::String(text)), _, ValueKind::Time) => {
                instant(&text).map(|time| Self::Time(rfc3339(time)))
            }
            (value, ValueKind::Text, ValueKind::Number) => {
                Ok(Self::Call(Function::ParseNumber, vec![value]))
            }
            (value, own, ValueKind::Text) if own != ValueKind::Geometry => {
                Ok(Self::Call(Function::ToText, vec![value]))
            }
            _ => Err(StoreError::InvalidQuery),
        }
    }

    /// What the expression yields, once its conversions are written out.
    ///
    /// # Errors
    /// Returns an invalid-query error for an expression that [`Self::typed`] did not produce.
    pub fn kind(&self, schema: &FeatureType) -> Result<ValueKind, StoreError> {
        if let Self::Call(function, arguments) = self {
            let kinds = arguments
                .iter()
                .map(|argument| argument.kind(schema))
                .collect::<Result<Vec<_>, _>>()?;
            let count = kinds.len();
            let fits = match function {
                Function::Compare(_) | Function::Between | Function::OneOf => {
                    let enough = match function {
                        Function::Compare(_) => count == 2,
                        Function::Between => count == 3,
                        _ => count >= 2,
                    };
                    enough
                        && kinds[0] != ValueKind::Geometry
                        && kinds.iter().all(|kind| *kind == kinds[0])
                }
                Function::If => {
                    count == 3 && kinds[0] == ValueKind::Boolean && kinds[1] == kinds[2]
                }
                Function::IsNull => count == 1,
                Function::ToText => count == 1 && kinds[0] != ValueKind::Geometry,
                _ => {
                    count_fits(*function, count)
                        && kinds
                            .iter()
                            .enumerate()
                            .all(|(index, kind)| *kind == argument_kind(*function, index))
                }
            };
            if !fits {
                return Err(StoreError::InvalidQuery);
            }
            let text = |index: usize| match &arguments[index] {
                Self::Literal(Literal::String(text)) => Some(text.as_str()),
                _ => None,
            };
            // Patterns are read when the query is planned, so they are never taken from a feature.
            let readable = match function {
                Function::Matches => text(1).is_some_and(|text| whole_text_pattern(text).is_ok()),
                Function::FormatTime => {
                    text(0).is_some_and(|text| time_pattern(text, TimeSyntax::Chrono).is_some())
                }
                Function::Like { .. } => text(1).is_some(),
                _ => true,
            };
            if !readable {
                return Err(StoreError::InvalidQuery);
            }
        }
        self.shallow_kind(schema)
    }

    /// The kind of an expression whose arguments are known to fit.
    fn shallow_kind(&self, schema: &FeatureType) -> Result<ValueKind, StoreError> {
        Ok(match self {
            Self::Property(name) => match schema
                .attributes
                .iter()
                .find(|attribute| attribute.name == *name)
                .ok_or(StoreError::InvalidQuery)?
                .data_type
            {
                DataType::Boolean => ValueKind::Boolean,
                DataType::Int32 | DataType::Int64 | DataType::Float64 | DataType::Decimal => {
                    ValueKind::Number
                }
                DataType::String => ValueKind::Text,
                DataType::Date | DataType::DateTime => ValueKind::Time,
                DataType::Geometry | DataType::Geography => ValueKind::Geometry,
                DataType::Binary => return Err(StoreError::InvalidQuery),
            },
            Self::Literal(Literal::Boolean(_)) => ValueKind::Boolean,
            Self::Literal(Literal::String(_)) => ValueKind::Text,
            Self::Literal(Literal::Float64(value)) if !value.is_finite() => {
                return Err(StoreError::InvalidQuery);
            }
            Self::Literal(_) => ValueKind::Number,
            Self::Time(text) => {
                instant(text)?;
                ValueKind::Time
            }
            Self::Geometry(geometry) => {
                geometry
                    .validate_structure(tastegeo_geometry::GeometryLimits::default())
                    .map_err(|_| StoreError::InvalidQuery)?;
                ValueKind::Geometry
            }
            Self::Call(Function::If, arguments) => arguments
                .get(1)
                .ok_or(StoreError::InvalidQuery)?
                .shallow_kind(schema)?,
            Self::Call(function, _) => function.returns(),
        })
    }

    /// Whether the feature satisfies the expression; an unknown answer does not.
    pub(crate) fn holds(&self, feature: &Feature) -> Result<bool, StoreError> {
        Ok(matches!(self.evaluate(feature)?, Scalar::Boolean(true)))
    }

    fn evaluate(&self, feature: &Feature) -> Result<Scalar, StoreError> {
        let (function, arguments) = match self {
            Self::Property(name) => {
                return Scalar::of(feature.values.get(name).ok_or(StoreError::InvalidFeature)?);
            }
            Self::Literal(literal) => return Ok(Scalar::literal(literal)),
            Self::Time(text) => return instant(text).map(Scalar::Time),
            Self::Geometry(geometry) => return Ok(Scalar::Geometry(geometry.clone())),
            Self::Call(function, arguments) => (*function, arguments),
        };
        // Only the branch that applies is evaluated.
        if function == Function::If {
            let [condition, first, second] = arguments.as_slice() else {
                return Err(StoreError::InvalidQuery);
            };
            return if condition.holds(feature)? {
                first.evaluate(feature)
            } else {
                second.evaluate(feature)
            };
        }
        let values = arguments
            .iter()
            .map(|argument| argument.evaluate(feature))
            .collect::<Result<Vec<_>, _>>()?;
        apply(function, &values)
    }
}

fn count_fits(function: Function, count: usize) -> bool {
    match function {
        Function::Add
        | Function::Subtract
        | Function::Multiply
        | Function::Divide
        | Function::Like { .. } => count == 2,
        _ => FUNCTIONS.iter().any(|(_, known, fewest, most)| {
            *known == function && (*fewest..=*most).contains(&count)
        }),
    }
}

fn argument_kind(function: Function, index: usize) -> ValueKind {
    match function {
        Function::Not => ValueKind::Boolean,
        Function::Like { .. }
        | Function::LowerCase
        | Function::UpperCase
        | Function::Capitalize
        | Function::Length
        | Function::Concatenate
        | Function::Trim
        | Function::StartsWith
        | Function::EndsWith
        | Function::IndexOf
        | Function::LastIndexOf
        | Function::Matches
        | Function::EqualsIgnoreCase
        | Function::ParseNumber
        | Function::ParseInteger
        | Function::ToText => ValueKind::Text,
        Function::Substring | Function::SubstringStart if index == 0 => ValueKind::Text,
        Function::FormatTime => {
            if index == 0 {
                ValueKind::Text
            } else {
                ValueKind::Time
            }
        }
        Function::Area
        | Function::GeometryLength
        | Function::X
        | Function::Y
        | Function::GeometryType
        | Function::Distance
        | Function::PointCount
        | Function::Dimension
        | Function::IsValid => ValueKind::Geometry,
        _ => ValueKind::Number,
    }
}

/// The kind two compared values share: a literal follows the other side, and values that still
/// differ are compared as text.
fn common_kind(
    left: (&ValueExpression, ValueKind),
    right: (&ValueExpression, ValueKind),
) -> Result<ValueKind, StoreError> {
    if left.1 == right.1 {
        return if left.1 == ValueKind::Geometry {
            Err(StoreError::InvalidQuery)
        } else {
            Ok(left.1)
        };
    }
    for ((value, _), (_, other)) in [(left, right), (right, left)] {
        if let ValueExpression::Literal(Literal::String(text)) = value {
            match other {
                ValueKind::Number if number_literal(text).is_some() => return Ok(other),
                ValueKind::Boolean
                    if ["true", "false"].contains(&text.to_ascii_lowercase().as_str()) =>
                {
                    return Ok(other);
                }
                ValueKind::Time => return Ok(other),
                _ => {}
            }
        }
    }
    let either = |kind| left.1 == kind || right.1 == kind;
    if either(ValueKind::Geometry) || either(ValueKind::Time) {
        Err(StoreError::InvalidQuery)
    } else {
        Ok(ValueKind::Text)
    }
}

fn number_literal(text: &str) -> Option<Literal> {
    let text = text.trim();
    text.parse::<i64>().map(Literal::Int64).ok().or_else(|| {
        text.parse::<f64>()
            .ok()
            .filter(|value| value.is_finite())
            .map(Literal::Float64)
    })
}

fn instant(text: &str) -> Result<DateTime<Utc>, StoreError> {
    if let Ok(date) = NaiveDate::parse_from_str(text, "%Y-%m-%d") {
        return Ok(date.and_time(chrono::NaiveTime::MIN).and_utc());
    }
    DateTime::from_timestamp_micros(parse_read_datetime(text)?).ok_or(StoreError::InvalidQuery)
}

fn rfc3339(time: DateTime<Utc>) -> String {
    time.to_rfc3339_opts(SecondsFormat::AutoSi, true)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeSyntax {
    Chrono,
    PostgreSql,
}

/// Translates the numeric fields of a Java date pattern (`yyyy-MM-dd'T'HH:mm:ss`), or `None` when
/// the pattern uses a field without a translation.
#[must_use]
pub fn time_pattern(pattern: &str, syntax: TimeSyntax) -> Option<String> {
    let fields = [
        ("yyyy", "%Y", "YYYY"),
        ("yy", "%y", "YY"),
        ("MM", "%m", "MM"),
        ("dd", "%d", "DD"),
        ("HH", "%H", "HH24"),
        ("mm", "%M", "MI"),
        ("ss", "%S", "SS"),
    ];
    let mut rest = pattern;
    let mut out = String::new();
    let mut quoted = false;
    while let Some(first) = rest.chars().next() {
        if first == '\'' {
            quoted = !quoted;
            rest = &rest[1..];
        } else if let Some((java, chrono, postgresql)) = fields
            .iter()
            .find(|(java, ..)| !quoted && rest.starts_with(java))
        {
            out.push_str(match syntax {
                TimeSyntax::Chrono => chrono,
                TimeSyntax::PostgreSql => postgresql,
            });
            rest = &rest[java.len()..];
        } else if matches!(first, '%' | '"' | '\\') || (!quoted && first.is_ascii_alphabetic()) {
            return None;
        } else {
            match syntax {
                TimeSyntax::Chrono => out.push(first),
                TimeSyntax::PostgreSql => {
                    out.push('"');
                    out.push(first);
                    out.push('"');
                }
            }
            rest = &rest[first.len_utf8()..];
        }
    }
    (!quoted).then_some(out)
}

fn parse_time(pattern: &str, text: &str) -> Option<String> {
    let pattern = time_pattern(pattern, TimeSyntax::Chrono)?;
    let time = NaiveDateTime::parse_from_str(text, &pattern).or_else(|_| {
        NaiveDate::parse_from_str(text, &pattern).map(|date| date.and_time(chrono::NaiveTime::MIN))
    });
    time.ok().map(|time| rfc3339(time.and_utc()))
}

/// The regular expression that a text has to match from its first to its last character.
///
/// # Errors
/// Returns an invalid-query error for an unreadable pattern.
pub fn whole_text_pattern(pattern: &str) -> Result<regex::Regex, StoreError> {
    regex::Regex::new(&format!("^(?:{pattern})$")).map_err(|_| StoreError::InvalidQuery)
}

#[derive(Debug, Clone)]
enum Scalar {
    Null,
    Boolean(bool),
    Number(f64),
    Text(String),
    Time(DateTime<Utc>),
    Geometry(Geometry),
}

impl Scalar {
    #[allow(
        clippy::cast_precision_loss,
        reason = "expressions are evaluated in double precision, as in SQL"
    )]
    fn of(value: &Value) -> Result<Self, StoreError> {
        Ok(match value {
            Value::Null => Self::Null,
            Value::Boolean(value) => Self::Boolean(*value),
            Value::Int32(value) => Self::Number(f64::from(*value)),
            Value::Int64(value) => Self::Number(*value as f64),
            Value::Float64(value) => Self::Number(*value),
            Value::Decimal(value) => {
                Self::Number(value.to_f64().ok_or(StoreError::InvalidFeature)?)
            }
            Value::String(value) => Self::Text(value.clone()),
            Value::Date(value) | Value::DateTime(value) => Self::Time(instant(value)?),
            Value::Geometry(value) => Self::Geometry(value.clone()),
            Value::Binary(_) => return Err(StoreError::InvalidFeature),
        })
    }

    #[allow(clippy::cast_precision_loss)]
    fn literal(literal: &Literal) -> Self {
        match literal {
            Literal::Boolean(value) => Self::Boolean(*value),
            Literal::Int64(value) => Self::Number(*value as f64),
            Literal::Float64(value) => Self::Number(*value),
            Literal::Decimal(value) => value.to_f64().map_or(Self::Null, Self::Number),
            Literal::String(value) => Self::Text(value.clone()),
        }
    }

    fn cmp(&self, other: &Self) -> Option<Ordering> {
        match (self, other) {
            (Self::Boolean(left), Self::Boolean(right)) => Some(left.cmp(right)),
            (Self::Number(left), Self::Number(right)) => left.partial_cmp(right),
            (Self::Text(left), Self::Text(right)) => Some(left.cmp(right)),
            (Self::Time(left), Self::Time(right)) => Some(left.cmp(right)),
            _ => None,
        }
    }
}

fn number(value: f64) -> Scalar {
    if value.is_finite() {
        Scalar::Number(value)
    } else {
        Scalar::Null
    }
}

#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::too_many_lines,
    reason = "positions in a bounded text; one match keeps the functions comparable with their SQL"
)]
fn apply(function: Function, values: &[Scalar]) -> Result<Scalar, StoreError> {
    let truth = |value: &Scalar| matches!(value, Scalar::Boolean(true));
    // These read an absent value instead of passing it on.
    match (function, values) {
        (Function::IsNull, [value]) => {
            return Ok(Scalar::Boolean(matches!(value, Scalar::Null)));
        }
        (Function::Not, [value]) => return Ok(Scalar::Boolean(!truth(value))),
        (Function::OneOf, [value, list @ ..]) => {
            return Ok(Scalar::Boolean(
                list.iter()
                    .any(|other| value.cmp(other) == Some(Ordering::Equal)),
            ));
        }
        (Function::Compare(Comparison::NotEqual), [left, right]) => {
            return Ok(Scalar::Boolean(match (left, right) {
                (Scalar::Null, Scalar::Null) => false,
                (Scalar::Null, _) | (_, Scalar::Null) => true,
                _ => left.cmp(right) != Some(Ordering::Equal),
            }));
        }
        (Function::Concatenate, _) => {
            return Ok(Scalar::Text(
                values
                    .iter()
                    .filter_map(|value| match value {
                        Scalar::Text(text) => Some(text.as_str()),
                        _ => None,
                    })
                    .collect(),
            ));
        }
        _ if values.iter().any(|value| matches!(value, Scalar::Null)) => return Ok(Scalar::Null),
        _ => {}
    }
    Ok(match (function, values) {
        (Function::Compare(comparison), [left, right]) => {
            left.cmp(right).map_or(Scalar::Null, |order| {
                Scalar::Boolean(match comparison {
                    Comparison::Equal => order.is_eq(),
                    Comparison::NotEqual => order.is_ne(),
                    Comparison::Less => order.is_lt(),
                    Comparison::LessOrEqual => order.is_le(),
                    Comparison::Greater => order.is_gt(),
                    Comparison::GreaterOrEqual => order.is_ge(),
                })
            })
        }
        (Function::Between, [value, lower, upper]) => Scalar::Boolean(
            value.cmp(lower).is_some_and(Ordering::is_ge)
                && value.cmp(upper).is_some_and(Ordering::is_le),
        ),
        (Function::Add, [Scalar::Number(a), Scalar::Number(b)]) => number(a + b),
        (Function::Subtract, [Scalar::Number(a), Scalar::Number(b)]) => number(a - b),
        (Function::Multiply, [Scalar::Number(a), Scalar::Number(b)]) => number(a * b),
        (Function::Divide, [Scalar::Number(a), Scalar::Number(b)]) => number(a / b),
        (Function::Power, [Scalar::Number(a), Scalar::Number(b)]) => number(a.powf(*b)),
        (Function::Remainder, [Scalar::Number(a), Scalar::Number(b)]) => {
            number(a - b * (a / b).round_ties_even())
        }
        (Function::Maximum, [Scalar::Number(a), Scalar::Number(b)]) => number(a.max(*b)),
        (Function::Minimum, [Scalar::Number(a), Scalar::Number(b)]) => number(a.min(*b)),
        (Function::AbsoluteInteger, [Scalar::Number(a)]) => number(a.abs().trunc()),
        (Function::Absolute, [Scalar::Number(a)]) => number(a.abs()),
        (Function::Round, [Scalar::Number(a)]) => number((a + 0.5).floor()),
        (Function::RoundHalfEven, [Scalar::Number(a)]) => number(a.round_ties_even()),
        (Function::Floor, [Scalar::Number(a)]) => number(a.floor()),
        (Function::Ceiling, [Scalar::Number(a)]) => number(a.ceil()),
        (Function::SquareRoot, [Scalar::Number(a)]) => number(a.sqrt()),
        (Function::Exponential, [Scalar::Number(a)]) => number(a.exp()),
        (Function::Logarithm, [Scalar::Number(a)]) => number(a.ln()),
        (Function::Sine, [Scalar::Number(a)]) => number(a.sin()),
        (Function::Cosine, [Scalar::Number(a)]) => number(a.cos()),
        (Function::Tangent, [Scalar::Number(a)]) => number(a.tan()),
        (Function::ArcSine, [Scalar::Number(a)]) => number(a.asin()),
        (Function::ArcCosine, [Scalar::Number(a)]) => number(a.acos()),
        (Function::ArcTangent, [Scalar::Number(a)]) => number(a.atan()),
        (Function::ToDegrees, [Scalar::Number(a)]) => number(a.to_degrees()),
        (Function::ToRadians, [Scalar::Number(a)]) => number(a.to_radians()),
        (Function::ArcTangent2, [Scalar::Number(a), Scalar::Number(b)]) => number(a.atan2(*b)),
        (Function::ToText, [value]) => Scalar::Text(match value {
            Scalar::Boolean(value) => value.to_string(),
            Scalar::Number(value) => value.to_string(),
            Scalar::Text(value) => value.clone(),
            Scalar::Time(value) => value.format("%Y-%m-%dT%H:%M:%SZ").to_string(),
            Scalar::Null | Scalar::Geometry(_) => return Err(StoreError::InvalidQuery),
        }),
        (Function::ParseNumber | Function::ParseInteger, [Scalar::Text(text)]) => {
            match text.trim().parse::<f64>() {
                Ok(value) if function == Function::ParseInteger => number(value.trunc()),
                Ok(value) => number(value),
                Err(_) => Scalar::Null,
            }
        }
        (Function::LowerCase, [Scalar::Text(text)]) => Scalar::Text(text.to_lowercase()),
        (Function::UpperCase, [Scalar::Text(text)]) => Scalar::Text(text.to_uppercase()),
        (Function::Capitalize, [Scalar::Text(text)]) => {
            let mut inside = false;
            let mut out = String::with_capacity(text.len());
            for character in text.chars() {
                if inside {
                    out.extend(character.to_lowercase());
                } else {
                    out.extend(character.to_uppercase());
                }
                inside = character.is_alphanumeric();
            }
            Scalar::Text(out)
        }
        (Function::Length, [Scalar::Text(text)]) => Scalar::Number(text.chars().count() as f64),
        (Function::Substring, [Scalar::Text(text), Scalar::Number(from), Scalar::Number(to)]) => {
            let from = from.max(0.0);
            Scalar::Text(
                text.chars()
                    .skip(from as usize)
                    .take((to - from).max(0.0) as usize)
                    .collect(),
            )
        }
        (Function::SubstringStart, [Scalar::Text(text), Scalar::Number(from)]) => {
            Scalar::Text(text.chars().skip(from.max(0.0) as usize).collect())
        }
        (Function::Trim, [Scalar::Text(text)]) => Scalar::Text(text.trim().to_owned()),
        (Function::StartsWith, [Scalar::Text(text), Scalar::Text(part)]) => {
            Scalar::Boolean(text.starts_with(part.as_str()))
        }
        (Function::EndsWith, [Scalar::Text(text), Scalar::Text(part)]) => {
            Scalar::Boolean(text.ends_with(part.as_str()))
        }
        (Function::IndexOf | Function::LastIndexOf, [Scalar::Text(text), Scalar::Text(part)]) => {
            let found = if function == Function::IndexOf {
                text.find(part.as_str())
            } else {
                text.rfind(part.as_str())
            };
            Scalar::Number(found.map_or(-1.0, |index| text[..index].chars().count() as f64))
        }
        (Function::Matches, [Scalar::Text(text), Scalar::Text(pattern)]) => {
            Scalar::Boolean(whole_text_pattern(pattern)?.is_match(text))
        }
        (Function::EqualsIgnoreCase, [Scalar::Text(left), Scalar::Text(right)]) => {
            Scalar::Boolean(left.to_lowercase() == right.to_lowercase())
        }
        (Function::Like { case_sensitive }, [Scalar::Text(text), Scalar::Text(pattern)]) => {
            Scalar::Boolean(sql_like_matches(text, pattern, case_sensitive))
        }
        (Function::FormatTime, [Scalar::Text(pattern), Scalar::Time(time)]) => {
            let pattern =
                time_pattern(pattern, TimeSyntax::Chrono).ok_or(StoreError::InvalidQuery)?;
            Scalar::Text(time.format(&pattern).to_string())
        }
        (Function::Distance, [Scalar::Geometry(left), Scalar::Geometry(right)]) => {
            planar_distance(left, right)?.map_or(Scalar::Null, number)
        }
        (Function::Area, [Scalar::Geometry(value)]) => {
            number(to_geo_geometry(value)?.unsigned_area())
        }
        (Function::GeometryLength, [Scalar::Geometry(value)]) => number(length(value)),
        (Function::X | Function::Y, [Scalar::Geometry(value)]) => to_geo_geometry(value)?
            .centroid()
            .map_or(Scalar::Null, |point| {
                number(if function == Function::X {
                    point.x()
                } else {
                    point.y()
                })
            }),
        (Function::GeometryType, [Scalar::Geometry(value)]) => {
            Scalar::Text(geometry_name(value).to_owned())
        }
        (Function::PointCount, [Scalar::Geometry(value)]) => {
            Scalar::Number(value.coordinate_count() as f64)
        }
        (Function::Dimension, [Scalar::Geometry(value)]) => {
            Scalar::Number(f64::from(dimension(value)))
        }
        (Function::IsValid, [Scalar::Geometry(value)]) => Scalar::Boolean(
            value
                .validate(tastegeo_geometry::GeometryLimits::default())
                .is_ok(),
        ),
        _ => return Err(StoreError::InvalidQuery),
    })
}

const fn geometry_name(value: &Geometry) -> &'static str {
    match value {
        Geometry::Point(_) => "Point",
        Geometry::LineString(_) => "LineString",
        Geometry::Polygon(_) => "Polygon",
        Geometry::MultiPoint(_) => "MultiPoint",
        Geometry::MultiLineString(_) => "MultiLineString",
        Geometry::MultiPolygon(_) => "MultiPolygon",
        Geometry::GeometryCollection(_) => "GeometryCollection",
    }
}

fn dimension(value: &Geometry) -> u8 {
    match value {
        Geometry::Point(_) | Geometry::MultiPoint(_) => 0,
        Geometry::LineString(_) | Geometry::MultiLineString(_) => 1,
        Geometry::Polygon(_) | Geometry::MultiPolygon(_) => 2,
        Geometry::GeometryCollection(parts) => parts.iter().map(dimension).max().unwrap_or(0),
    }
}

/// The length of the lines and rings of a geometry.
fn length(value: &Geometry) -> f64 {
    let line = |line: &Vec<Coordinate>| {
        line.windows(2)
            .map(|pair| (pair[1].x - pair[0].x).hypot(pair[1].y - pair[0].y))
            .sum::<f64>()
    };
    match value {
        Geometry::Point(_) | Geometry::MultiPoint(_) => 0.0,
        Geometry::LineString(value) => line(value),
        Geometry::Polygon(lines) | Geometry::MultiLineString(lines) => lines.iter().map(line).sum(),
        Geometry::MultiPolygon(polygons) => polygons.iter().flatten().map(line).sum(),
        Geometry::GeometryCollection(parts) => parts.iter().map(length).sum(),
    }
}
