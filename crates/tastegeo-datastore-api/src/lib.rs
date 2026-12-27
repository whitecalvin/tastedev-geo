#![doc = "Capability-negotiated streaming vector and raster data-store interfaces."]
#![forbid(unsafe_code)]

mod decimal;
pub mod expression;
pub mod local_source;
mod route_visibility;
pub use decimal::Decimal;
pub use expression::ValueExpression;

use std::collections::{BTreeMap, BTreeSet};
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, NaiveDateTime};
use futures_core::Stream;
use futures_util::StreamExt;
use geo::{Buffer, Distance, Euclidean, MapCoords, Relate};
use serde::{Deserialize, Serialize};
use tastegeo_crs::CrsId;
use tastegeo_geometry::{Envelope, Geometry};
use thiserror::Error;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DataType {
    Boolean,
    Int32,
    Int64,
    Float64,
    Decimal,
    String,
    Date,
    DateTime,
    Binary,
    Geometry,
    Geography,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttributeDescriptor {
    pub name: String,
    pub data_type: DataType,
    pub nullable: bool,
    #[serde(default)]
    pub write_mode: AttributeWriteMode,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttributeWriteMode {
    #[default]
    Required,
    Defaulted,
    GeneratedAlways,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeatureType {
    pub name: String,
    pub attributes: Vec<AttributeDescriptor>,
    pub geometry_attribute: Option<String>,
    pub crs: Option<CrsId>,
}

impl FeatureType {
    /// Validates unique portable names and geometry metadata.
    ///
    /// # Errors
    ///
    /// Returns a schema error for invalid or inconsistent descriptors.
    pub fn validate(&self) -> Result<(), StoreError> {
        validate_name(&self.name)?;
        let mut names = BTreeSet::new();
        for attribute in &self.attributes {
            validate_name(&attribute.name)?;
            if !names.insert(attribute.name.as_str()) {
                return Err(StoreError::InvalidSchema);
            }
        }
        if let Some(geometry) = &self.geometry_attribute {
            let descriptor = self
                .attributes
                .iter()
                .find(|attribute| attribute.name == *geometry)
                .ok_or(StoreError::InvalidSchema)?;
            if !matches!(
                descriptor.data_type,
                DataType::Geometry | DataType::Geography
            ) || self.crs.is_none()
            {
                return Err(StoreError::InvalidSchema);
            }
        } else if self.crs.is_some() {
            return Err(StoreError::InvalidSchema);
        }
        Ok(())
    }
}

fn validate_name(name: &str) -> Result<(), StoreError> {
    if name.is_empty()
        || name.len() > 256
        || !name.chars().all(|character| {
            character.is_alphanumeric() || matches!(character, '_' | '-' | '.' | ':')
        })
    {
        Err(StoreError::InvalidSchema)
    } else {
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Value {
    Null,
    Boolean(bool),
    Int32(i32),
    Int64(i64),
    Float64(f64),
    Decimal(Decimal),
    String(String),
    Date(String),
    DateTime(String),
    Binary(Vec<u8>),
    Geometry(Geometry),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Feature {
    pub id: String,
    pub values: BTreeMap<String, Value>,
}

impl Feature {
    /// Validates identifiers, declared values, nullability, types, and geometry safety.
    ///
    /// # Errors
    ///
    /// Returns an error when the feature does not conform to the supplied schema.
    pub fn validate(
        &self,
        schema: &FeatureType,
        geometry_limits: tastegeo_geometry::GeometryLimits,
    ) -> Result<(), StoreError> {
        self.validate_with_geometry(schema, geometry_limits, true)
    }

    /// Validates identifiers, declared values, nullability, types, and bounded geometry structure.
    ///
    /// This variant accepts structurally safe geometries whose OGC topology is invalid so read-only
    /// renderers can preserve the source dataset instead of failing an entire map response.
    ///
    /// # Errors
    ///
    /// Returns an error when the feature does not conform to the schema or a geometry exceeds the
    /// finite-coordinate, dimension, depth, or coordinate-count boundary.
    pub fn validate_structure(
        &self,
        schema: &FeatureType,
        geometry_limits: tastegeo_geometry::GeometryLimits,
    ) -> Result<(), StoreError> {
        self.validate_with_geometry(schema, geometry_limits, false)
    }

    fn validate_with_geometry(
        &self,
        schema: &FeatureType,
        geometry_limits: tastegeo_geometry::GeometryLimits,
        require_valid_topology: bool,
    ) -> Result<(), StoreError> {
        if self.id.is_empty() || self.id.len() > 512 {
            return Err(StoreError::InvalidFeature);
        }
        for descriptor in &schema.attributes {
            match self.values.get(&descriptor.name) {
                None | Some(Value::Null) if !descriptor.nullable => {
                    return Err(StoreError::InvalidFeature);
                }
                None | Some(Value::Null) => {}
                Some(value) if value_matches(value, descriptor.data_type) => {
                    if let Value::Geometry(geometry) = value {
                        let result = if require_valid_topology {
                            geometry.validate(geometry_limits)
                        } else {
                            geometry.validate_structure(geometry_limits)
                        };
                        result.map_err(|_| StoreError::InvalidFeature)?;
                    }
                }
                Some(_) => return Err(StoreError::InvalidFeature),
            }
        }
        if self.values.keys().any(|name| {
            !schema
                .attributes
                .iter()
                .any(|attribute| attribute.name == *name)
        }) {
            return Err(StoreError::InvalidFeature);
        }
        Ok(())
    }

    /// Validates an insert payload while allowing database defaults and generated columns.
    ///
    /// # Errors
    ///
    /// Returns an error for missing required values, explicit generated values, or type/schema
    /// mismatches.
    pub fn validate_insert(
        &self,
        schema: &FeatureType,
        geometry_limits: tastegeo_geometry::GeometryLimits,
    ) -> Result<(), StoreError> {
        if self.id.is_empty() || self.id.len() > 512 {
            return Err(StoreError::InvalidFeature);
        }
        for descriptor in &schema.attributes {
            match self.values.get(&descriptor.name) {
                Some(_) if descriptor.write_mode == AttributeWriteMode::GeneratedAlways => {
                    return Err(StoreError::InvalidFeature);
                }
                None if !descriptor.nullable
                    && descriptor.write_mode == AttributeWriteMode::Required =>
                {
                    return Err(StoreError::InvalidFeature);
                }
                None | Some(Value::Null) if descriptor.nullable => {}
                Some(Value::Null) => return Err(StoreError::InvalidFeature),
                None => {}
                Some(value) if value_matches(value, descriptor.data_type) => {
                    if let Value::Geometry(geometry) = value {
                        geometry
                            .validate(geometry_limits)
                            .map_err(|_| StoreError::InvalidFeature)?;
                    }
                }
                Some(_) => return Err(StoreError::InvalidFeature),
            }
        }
        if self.values.keys().any(|name| {
            !schema
                .attributes
                .iter()
                .any(|attribute| attribute.name == *name)
        }) {
            return Err(StoreError::InvalidFeature);
        }
        Ok(())
    }
}

const fn value_matches(value: &Value, data_type: DataType) -> bool {
    matches!(
        (value, data_type),
        (Value::Boolean(_), DataType::Boolean)
            | (Value::Int32(_), DataType::Int32)
            | (Value::Int64(_), DataType::Int64)
            | (Value::Float64(_), DataType::Float64)
            | (Value::Decimal(_), DataType::Decimal)
            | (Value::String(_), DataType::String)
            | (Value::Date(_), DataType::Date)
            | (Value::DateTime(_), DataType::DateTime)
            | (Value::Binary(_), DataType::Binary)
            | (Value::Geometry(_), DataType::Geometry | DataType::Geography)
    )
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Literal {
    Boolean(bool),
    Int64(i64),
    Float64(f64),
    Decimal(Decimal),
    String(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Comparison {
    Equal,
    NotEqual,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Arithmetic {
    Add,
    Subtract,
    Multiply,
    Divide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpatialRelation {
    Intersects,
    Disjoint,
    Within,
    Contains,
    Touches,
    Crosses,
    Overlaps,
    Equals,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DistanceUnit {
    Crs,
    Degree,
    Metre,
    Kilometre,
    Foot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StringFunction {
    LowerCase,
    UpperCase,
    Length,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Predicate {
    ResourceId(String),
    Compare {
        property: String,
        operator: Comparison,
        literal: Literal,
    },
    ArithmeticCompare {
        property: String,
        arithmetic: Arithmetic,
        operand: Literal,
        comparison: Comparison,
        target: Literal,
    },
    FunctionCompare {
        property: String,
        function: StringFunction,
        comparison: Comparison,
        literal: Literal,
    },
    Bbox {
        property: String,
        envelope: Envelope,
        crs: CrsId,
    },
    Spatial {
        property: String,
        relation: SpatialRelation,
        geometry: Geometry,
        crs: CrsId,
    },
    Distance {
        property: String,
        within: bool,
        geometry: Geometry,
        crs: CrsId,
        distance: f64,
        unit: DistanceUnit,
    },
    Between {
        property: String,
        lower: Literal,
        upper: Literal,
    },
    Like {
        property: String,
        pattern: String,
        case_sensitive: bool,
    },
    IsNull {
        property: String,
    },
    /// A true or false expression that no simpler predicate states.
    Expression(ValueExpression),
    And(Vec<Self>),
    Or(Vec<Self>),
    Not(Box<Self>),
    Include,
    Exclude,
}

/// Evaluates a validated datastore predicate against a complete feature.
///
/// # Errors
/// Returns an invalid-query or invalid-feature error for schema/type mismatches.
pub fn evaluate_predicate(
    predicate: &Predicate,
    feature: &Feature,
    schema: &FeatureType,
) -> Result<bool, StoreError> {
    validate_predicate(predicate, schema)?;
    evaluate_predicate_inner(predicate, feature, schema)
}

#[allow(
    clippy::too_many_lines,
    reason = "keeping all predicate variants in one match makes fallback semantics auditable"
)]
fn evaluate_predicate_inner(
    predicate: &Predicate,
    feature: &Feature,
    schema: &FeatureType,
) -> Result<bool, StoreError> {
    match predicate {
        Predicate::ResourceId(resource_id) => Ok(feature.id == *resource_id),
        Predicate::Compare {
            property,
            operator,
            literal,
        } => compare_literal(feature_value(feature, property)?, literal, *operator),
        Predicate::ArithmeticCompare {
            property,
            arithmetic,
            operand,
            comparison,
            target,
        } => evaluate_arithmetic(
            feature_value(feature, property)?,
            *arithmetic,
            operand,
            *comparison,
            target,
        ),
        Predicate::FunctionCompare {
            property,
            function,
            comparison,
            literal,
        } => evaluate_string_function(
            feature_value(feature, property)?,
            *function,
            *comparison,
            literal,
        ),
        Predicate::Between {
            property,
            lower,
            upper,
        } => Ok(compare_literal(
            feature_value(feature, property)?,
            lower,
            Comparison::GreaterOrEqual,
        )? && compare_literal(
            feature_value(feature, property)?,
            upper,
            Comparison::LessOrEqual,
        )?),
        Predicate::Like {
            property,
            pattern,
            case_sensitive,
        } => match feature_value(feature, property)? {
            Value::Null => Ok(false),
            Value::String(value) | Value::Date(value) | Value::DateTime(value) => {
                Ok(sql_like_matches(value, pattern, *case_sensitive))
            }
            _ => Err(StoreError::InvalidFeature),
        },
        Predicate::IsNull { property } => {
            Ok(matches!(feature_value(feature, property)?, Value::Null))
        }
        Predicate::Expression(expression) => expression.holds(feature),
        Predicate::Bbox {
            property,
            envelope,
            crs,
        } => {
            if schema.crs != Some(*crs) {
                return Err(StoreError::InvalidQuery);
            }
            match feature_value(feature, property)? {
                Value::Null => Ok(false),
                Value::Geometry(geometry) => Ok(geometry
                    .envelope()
                    .is_some_and(|value| value.intersects(*envelope))),
                _ => Err(StoreError::InvalidFeature),
            }
        }
        Predicate::Spatial {
            property,
            relation,
            geometry,
            crs,
        } => {
            if schema.crs != Some(*crs) {
                return Err(StoreError::InvalidQuery);
            }
            let Value::Geometry(feature_geometry) = feature_value(feature, property)? else {
                return if matches!(feature_value(feature, property)?, Value::Null) {
                    Ok(false)
                } else {
                    Err(StoreError::InvalidFeature)
                };
            };
            evaluate_spatial(feature_geometry, geometry, *relation)
        }
        Predicate::Distance {
            property,
            within,
            geometry,
            crs,
            distance,
            unit,
        } => {
            if schema.crs != Some(*crs) {
                return Err(StoreError::InvalidQuery);
            }
            let Value::Geometry(feature_geometry) = feature_value(feature, property)? else {
                return if matches!(feature_value(feature, property)?, Value::Null) {
                    Ok(false)
                } else {
                    Err(StoreError::InvalidFeature)
                };
            };
            let data_type = schema
                .attributes
                .iter()
                .find(|attribute| attribute.name == *property)
                .map(|attribute| attribute.data_type)
                .ok_or(StoreError::InvalidQuery)?;
            if data_type == DataType::Geography {
                return Err(StoreError::UnsupportedCapability(Capability::Filter));
            }
            let (actual, threshold) =
                if let Some(metres) = ground_distance(*distance, *unit, *crs, data_type) {
                    (ground_distance_between(feature_geometry, geometry)?, metres)
                } else {
                    (
                        planar_distance(feature_geometry, geometry)?,
                        distance_in_native_units(*distance, *unit, *crs, data_type)?,
                    )
                };
            let Some(actual) = actual else {
                return Ok(!within);
            };
            Ok(if *within {
                actual <= threshold
            } else {
                actual > threshold
            })
        }
        Predicate::And(children) => {
            for child in children {
                if !evaluate_predicate_inner(child, feature, schema)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        Predicate::Or(children) => {
            for child in children {
                if evaluate_predicate_inner(child, feature, schema)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        Predicate::Not(child) => Ok(!evaluate_predicate_inner(child, feature, schema)?),
        Predicate::Include => Ok(true),
        Predicate::Exclude => Ok(false),
    }
}

fn literal_is_zero(literal: &Literal) -> bool {
    matches!(literal, Literal::Int64(0))
        || matches!(literal, Literal::Float64(value) if *value == 0.0)
        || matches!(literal, Literal::Decimal(value) if value.number() == &bigdecimal::BigDecimal::from(0))
}

fn evaluate_arithmetic(
    value: &Value,
    arithmetic: Arithmetic,
    operand: &Literal,
    comparison: Comparison,
    target: &Literal,
) -> Result<bool, StoreError> {
    if matches!(value, Value::Null) {
        return Ok(comparison == Comparison::NotEqual);
    }
    if let Value::Decimal(left) = value {
        let operand = decimal_literal(operand)?;
        let target = decimal_literal(target)?;
        let number = match arithmetic {
            Arithmetic::Add => left.number() + operand.number(),
            Arithmetic::Subtract => left.number() - operand.number(),
            Arithmetic::Multiply => left.number() * operand.number(),
            Arithmetic::Divide if operand.number() == &bigdecimal::BigDecimal::from(0) => {
                return Err(StoreError::InvalidQuery);
            }
            Arithmetic::Divide => {
                let quotient = left.number() / operand.number();
                // Native PostGIS performs database-defined division. A generic
                // fallback must not substitute a rounded match for an exact one.
                if &quotient * operand.number() != *left.number() {
                    return Err(StoreError::UnsupportedCapability(Capability::Filter));
                }
                quotient
            }
        };
        let result = Decimal::checked(number).map_err(|_| StoreError::InvalidQuery)?;
        let ordering = result.cmp(&target);
        return Ok(match comparison {
            Comparison::Equal => ordering.is_eq(),
            Comparison::NotEqual => !ordering.is_eq(),
            Comparison::Less => ordering.is_lt(),
            Comparison::LessOrEqual => !ordering.is_gt(),
            Comparison::Greater => ordering.is_gt(),
            Comparison::GreaterOrEqual => !ordering.is_lt(),
        });
    }
    let left = numeric_value(value)?;
    let operand = numeric_literal(operand)?;
    let target = numeric_literal(target)?;
    let result = match arithmetic {
        Arithmetic::Add => left + operand,
        Arithmetic::Subtract => left - operand,
        Arithmetic::Multiply => left * operand,
        Arithmetic::Divide if operand == 0.0 => return Err(StoreError::InvalidQuery),
        Arithmetic::Divide => left / operand,
    };
    if !result.is_finite() || !target.is_finite() {
        return Err(StoreError::InvalidQuery);
    }
    let ordering = result
        .partial_cmp(&target)
        .ok_or(StoreError::InvalidQuery)?;
    Ok(match comparison {
        Comparison::Equal => ordering.is_eq(),
        Comparison::NotEqual => !ordering.is_eq(),
        Comparison::Less => ordering.is_lt(),
        Comparison::LessOrEqual => !ordering.is_gt(),
        Comparison::Greater => ordering.is_gt(),
        Comparison::GreaterOrEqual => !ordering.is_lt(),
    })
}

fn evaluate_string_function(
    value: &Value,
    function: StringFunction,
    comparison: Comparison,
    literal: &Literal,
) -> Result<bool, StoreError> {
    let Value::String(value) = value else {
        return if matches!(value, Value::Null) {
            Ok(comparison == Comparison::NotEqual)
        } else {
            Err(StoreError::InvalidFeature)
        };
    };
    match function {
        StringFunction::LowerCase => {
            compare_literal(&Value::String(value.to_lowercase()), literal, comparison)
        }
        StringFunction::UpperCase => {
            compare_literal(&Value::String(value.to_uppercase()), literal, comparison)
        }
        StringFunction::Length => {
            let length =
                i64::try_from(value.chars().count()).map_err(|_| StoreError::InvalidFeature)?;
            compare_literal(&Value::Int64(length), literal, comparison)
        }
    }
}

// Arithmetic predicates intentionally follow the float64 semantics used by the
// PostGIS and SQLite lowering paths. Large integers can therefore be rounded.
#[allow(clippy::cast_precision_loss)]
fn numeric_value(value: &Value) -> Result<f64, StoreError> {
    match value {
        Value::Int32(value) => Ok(f64::from(*value)),
        Value::Int64(value) => Ok(*value as f64),
        Value::Float64(value) if value.is_finite() => Ok(*value),
        _ => Err(StoreError::InvalidFeature),
    }
}

#[allow(clippy::cast_precision_loss)]
fn numeric_literal(value: &Literal) -> Result<f64, StoreError> {
    match value {
        Literal::Int64(value) => Ok(*value as f64),
        Literal::Float64(value) if value.is_finite() => Ok(*value),
        Literal::Decimal(value) => value.to_f64().ok_or(StoreError::InvalidQuery),
        _ => Err(StoreError::InvalidQuery),
    }
}

fn decimal_literal(value: &Literal) -> Result<Decimal, StoreError> {
    match value {
        Literal::Decimal(value) => Ok(value.clone()),
        Literal::Int64(value) => value.to_string().parse(),
        Literal::Float64(value) if value.is_finite() => value.to_string().parse(),
        _ => Err(StoreError::InvalidQuery),
    }
}

fn feature_value<'a>(feature: &'a Feature, property: &str) -> Result<&'a Value, StoreError> {
    feature
        .values
        .get(property)
        .ok_or(StoreError::InvalidFeature)
}

fn compare_literal(
    value: &Value,
    literal: &Literal,
    operator: Comparison,
) -> Result<bool, StoreError> {
    // An absent value differs from every literal, as in GeoServer.
    if matches!(value, Value::Null) {
        return Ok(operator == Comparison::NotEqual);
    }
    let ordering = match (value, literal) {
        (Value::Boolean(left), Literal::Boolean(right)) => Some(left.cmp(right)),
        (Value::Int32(left), Literal::Int64(right)) => Some(i64::from(*left).cmp(right)),
        (Value::Int64(left), Literal::Int64(right)) => Some(left.cmp(right)),
        (Value::Decimal(left), right) => Some(left.cmp(&decimal_literal(right)?)),
        (Value::Float64(left), Literal::Float64(right)) => left.partial_cmp(right),
        (Value::Float64(left), Literal::Decimal(right)) => {
            right.to_f64().and_then(|right| left.partial_cmp(&right))
        }
        (Value::Float64(left), Literal::Int64(right)) => {
            exact_f64_from_i64(*right).and_then(|right| left.partial_cmp(&right))
        }
        (Value::String(left), Literal::String(right)) => Some(left.cmp(right)),
        (Value::Date(left), Literal::String(right)) => {
            Some(parse_date(left)?.cmp(&parse_date(right)?))
        }
        (Value::DateTime(left), Literal::String(right)) => {
            Some(parse_datetime(left)?.cmp(&parse_read_datetime(right)?))
        }
        _ => return Err(StoreError::InvalidFeature),
    }
    .ok_or(StoreError::InvalidFeature)?;
    Ok(match operator {
        Comparison::Equal => ordering.is_eq(),
        Comparison::NotEqual => !ordering.is_eq(),
        Comparison::Less => ordering.is_lt(),
        Comparison::LessOrEqual => !ordering.is_gt(),
        Comparison::Greater => ordering.is_gt(),
        Comparison::GreaterOrEqual => !ordering.is_lt(),
    })
}

/// Whether text matches an SQL `LIKE` pattern (`%`, `_`, `\` to escape).
#[must_use]
pub fn sql_like_matches(value: &str, pattern: &str, case_sensitive: bool) -> bool {
    let value = if case_sensitive {
        value.chars().collect::<Vec<_>>()
    } else {
        value.to_lowercase().chars().collect::<Vec<_>>()
    };
    let pattern = if case_sensitive {
        pattern.to_owned()
    } else {
        pattern.to_lowercase()
    };
    let mut tokens = Vec::new();
    let mut escaped = false;
    for character in pattern.chars() {
        if escaped {
            tokens.push(Some(character));
            escaped = false;
        } else if character == '\\' {
            escaped = true;
        } else if character == '%' {
            tokens.push(None);
        } else if character == '_' {
            tokens.push(Some('\0'));
        } else {
            tokens.push(Some(character));
        }
    }
    if escaped {
        tokens.push(Some('\\'));
    }
    let mut previous = vec![false; value.len() + 1];
    // 토큰마다 재할당하지 않고 두 행을 교환한다. 모든 칸은 매번 덮어쓴다.
    let mut current = vec![false; value.len() + 1];
    previous[0] = true;
    for token in tokens {
        current[0] = token.is_none() && previous[0];
        if let Some(expected) = token {
            for index in 1..=value.len() {
                current[index] =
                    previous[index - 1] && (expected == '\0' || expected == value[index - 1]);
            }
        } else {
            current[0] = previous[0];
            for index in 1..=value.len() {
                current[index] = previous[index] || current[index - 1];
            }
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[value.len()]
}

/// Whether `left` stands in `relation` to `right` (`Within`: left lies within right). Both are in
/// the same reference system; an empty geometry is only disjoint.
///
/// # Errors
/// Returns an error for a geometry that cannot be evaluated.
pub fn evaluate_spatial(
    left: &Geometry,
    right: &Geometry,
    relation: SpatialRelation,
) -> Result<bool, StoreError> {
    if left.envelope().is_none() || right.envelope().is_none() {
        return Ok(matches!(relation, SpatialRelation::Disjoint));
    }
    let left = to_geo_geometry(left)?;
    let right = to_geo_geometry(right)?;
    let matrix = left.relate(&right);
    Ok(match relation {
        SpatialRelation::Intersects => matrix.is_intersects(),
        SpatialRelation::Disjoint => matrix.is_disjoint(),
        SpatialRelation::Within => matrix.is_within(),
        SpatialRelation::Contains => matrix.is_contains(),
        SpatialRelation::Touches => matrix.is_touches(),
        SpatialRelation::Crosses => matrix.is_crosses(),
        SpatialRelation::Overlaps => matrix.is_overlaps(),
        SpatialRelation::Equals => matrix.is_equal_topo(),
    })
}

/// The planar distance between two geometries in the units of their common reference system, or
/// `None` when either is empty.
///
/// # Errors
/// Returns an error for a geometry that cannot be evaluated.
pub fn planar_distance(left: &Geometry, right: &Geometry) -> Result<Option<f64>, StoreError> {
    if left.envelope().is_none() || right.envelope().is_none() {
        return Ok(None);
    }
    Ok(Some(Euclidean.distance(
        &to_geo_geometry(left)?,
        &to_geo_geometry(right)?,
    )))
}

/// The metres of a filter distance that is measured over the ground between longitudes and
/// latitudes, or `None` when the distance is in the units of the column.
#[must_use]
pub fn ground_distance(
    distance: f64,
    unit: DistanceUnit,
    crs: CrsId,
    data_type: DataType,
) -> Option<f64> {
    if data_type != DataType::Geometry
        || crs.coordinate_unit() != Some(tastegeo_crs::CoordinateUnit::Degree)
        || !distance.is_finite()
        || distance < 0.0
    {
        return None;
    }
    match unit {
        DistanceUnit::Metre => Some(distance),
        DistanceUnit::Kilometre => Some(distance * 1000.0),
        DistanceUnit::Foot => Some(distance * 0.3048),
        DistanceUnit::Crs | DistanceUnit::Degree => None,
    }
}

/// The metres between two geometries in longitude and latitude, or `None` when either is empty.
///
/// shortcut: a flat map around the middle latitude of `right`, exact to about a percent within a
/// few hundred kilometres; use a geodesic once stores without one must answer for continents.
///
/// # Errors
/// Returns an error for a geometry that cannot be evaluated.
fn ground_distance_between(left: &Geometry, right: &Geometry) -> Result<Option<f64>, StoreError> {
    let Some(extent) = right.envelope() else {
        return Ok(None);
    };
    let latitude = f64::midpoint(extent.min_y, extent.max_y).to_radians();
    let east = 111_412.84 * latitude.cos() - 93.5 * (3.0 * latitude).cos();
    let north = 111_132.92 - 559.82 * (2.0 * latitude).cos();
    if left.envelope().is_none() {
        return Ok(None);
    }
    let flat = |geometry: &Geometry| {
        to_geo_geometry(geometry).map(|geometry| {
            geometry.map_coords(|point| geo::Coord {
                x: point.x * east,
                y: point.y * north,
            })
        })
    };
    Ok(Some(Euclidean.distance(&flat(left)?, &flat(right)?)))
}

/// The area within a distance of a geometry, in the units of its reference system.
///
/// # Errors
/// Returns an error for a geometry that cannot be evaluated.
pub fn buffer(geometry: &Geometry, distance: f64) -> Result<Geometry, StoreError> {
    let ring = |line: &geo::LineString<f64>| {
        line.0
            .iter()
            .map(|point| tastegeo_geometry::Coordinate::xy(point.x, point.y))
            .collect::<Vec<_>>()
    };
    let area = to_geo_geometry(geometry)?.buffer(distance);
    Ok(Geometry::MultiPolygon(
        area.iter()
            .map(|polygon| {
                std::iter::once(polygon.exterior())
                    .chain(polygon.interiors())
                    .map(ring)
                    .collect()
            })
            .collect(),
    ))
}

/// Converts a validated filter distance to the units used by a native geometry/geography column.
///
/// # Errors
/// Returns an invalid-query error when the CRS, column kind, or requested unit cannot be combined
/// without changing distance semantics.
pub fn distance_in_native_units(
    distance: f64,
    unit: DistanceUnit,
    crs: CrsId,
    data_type: DataType,
) -> Result<f64, StoreError> {
    if !distance.is_finite() || distance < 0.0 {
        return Err(StoreError::InvalidQuery);
    }
    if data_type == DataType::Geography {
        if crs != CrsId::Epsg(4326) {
            return Err(StoreError::InvalidQuery);
        }
        return match unit {
            DistanceUnit::Crs | DistanceUnit::Metre => Ok(distance),
            DistanceUnit::Kilometre => Ok(distance * 1000.0),
            DistanceUnit::Foot => Ok(distance * 0.3048),
            DistanceUnit::Degree => Err(StoreError::InvalidQuery),
        };
    }
    match crs.coordinate_unit() {
        Some(tastegeo_crs::CoordinateUnit::Degree) => match unit {
            DistanceUnit::Crs | DistanceUnit::Degree => Ok(distance),
            DistanceUnit::Metre | DistanceUnit::Kilometre | DistanceUnit::Foot => {
                Err(StoreError::InvalidQuery)
            }
        },
        Some(tastegeo_crs::CoordinateUnit::Metre) => match unit {
            DistanceUnit::Crs | DistanceUnit::Metre => Ok(distance),
            DistanceUnit::Kilometre => Ok(distance * 1000.0),
            DistanceUnit::Foot => Ok(distance * 0.3048),
            DistanceUnit::Degree => Err(StoreError::InvalidQuery),
        },
        None => Err(StoreError::InvalidQuery),
    }
}

fn to_geo_geometry(value: &Geometry) -> Result<geo::Geometry<f64>, StoreError> {
    Ok(match value {
        Geometry::Point(Some(value)) => geo::Point::new(value.x, value.y).into(),
        Geometry::Point(None) => {
            geo::Geometry::GeometryCollection(geo::GeometryCollection::empty())
        }
        Geometry::LineString(value) => geo::LineString::new(to_geo_coords(value)).into(),
        Geometry::Polygon(value) => to_geo_polygon(value).into(),
        Geometry::MultiPoint(value) => geo::MultiPoint::new(
            value
                .iter()
                .flatten()
                .map(|value| geo::Point::new(value.x, value.y))
                .collect(),
        )
        .into(),
        Geometry::MultiLineString(value) => geo::MultiLineString::new(
            value
                .iter()
                .map(|line| geo::LineString::new(to_geo_coords(line)))
                .collect(),
        )
        .into(),
        Geometry::MultiPolygon(value) => {
            geo::MultiPolygon::new(value.iter().map(to_geo_polygon).collect()).into()
        }
        Geometry::GeometryCollection(value) => {
            geo::Geometry::GeometryCollection(geo::GeometryCollection::new_from(
                value
                    .iter()
                    .map(to_geo_geometry)
                    .collect::<Result<Vec<_>, _>>()?,
            ))
        }
    })
}

fn to_geo_coords(value: &[tastegeo_geometry::Coordinate]) -> Vec<geo::Coord<f64>> {
    value
        .iter()
        .map(|value| geo::Coord {
            x: value.x,
            y: value.y,
        })
        .collect()
}

fn to_geo_polygon(value: &tastegeo_geometry::Polygon) -> geo::Polygon<f64> {
    let mut rings = value.iter();
    let exterior = rings.next().map_or_else(geo::LineString::empty, |ring| {
        geo::LineString::new(to_geo_coords(ring))
    });
    geo::Polygon::new(
        exterior,
        rings
            .map(|ring| geo::LineString::new(to_geo_coords(ring)))
            .collect(),
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SortDirection {
    Ascending,
    Descending,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SortBy {
    pub property: String,
    pub direction: SortDirection,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Query {
    pub type_name: String,
    pub properties: Option<Vec<String>>,
    pub predicate: Option<Predicate>,
    pub bbox: Option<(Envelope, CrsId)>,
    pub sort: Vec<SortBy>,
    pub offset: u64,
    pub limit: Option<u64>,
}

/// One public type participating in a datastore-native join.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JoinSource {
    pub type_name: String,
    pub alias: String,
    pub properties: Option<Vec<String>>,
}

/// A property reference qualified by a unique join-source alias.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct JoinProperty {
    pub source: String,
    pub property: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TemporalRelation {
    Before,
    After,
    Equals,
    During,
    Contains,
    Overlaps,
}

/// Bounded property-to-property conditions supported by native join backends.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum JoinPredicate {
    Compare {
        left: JoinProperty,
        operator: Comparison,
        right: JoinProperty,
    },
    CompareLiteral {
        property: JoinProperty,
        operator: Comparison,
        literal: Literal,
    },
    Spatial {
        left: JoinProperty,
        relation: SpatialRelation,
        right: JoinProperty,
    },
    SpatialLiteral {
        property: JoinProperty,
        relation: SpatialRelation,
        geometry: Geometry,
        crs: CrsId,
    },
    Temporal {
        left: JoinProperty,
        relation: TemporalRelation,
        right: JoinProperty,
    },
    And(Vec<Self>),
    Or(Vec<Self>),
    Not(Box<Self>),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JoinSortBy {
    pub property: JoinProperty,
    pub direction: SortDirection,
}

/// A datastore-neutral, bounded join request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JoinQuery {
    pub sources: Vec<JoinSource>,
    pub predicate: JoinPredicate,
    pub sort: Vec<JoinSortBy>,
    pub offset: u64,
    pub limit: Option<u64>,
}

impl JoinQuery {
    #[must_use]
    pub fn required_capabilities(&self) -> BTreeSet<Capability> {
        let mut required = BTreeSet::from([Capability::Streaming, Capability::StandardJoins]);
        collect_join_capabilities(&self.predicate, &mut required);
        if !self.sort.is_empty() {
            required.insert(Capability::Sort);
        }
        if self.offset > 0 || self.limit.is_some() {
            required.insert(Capability::Paging);
        }
        if self
            .sources
            .iter()
            .any(|source| source.properties.is_some())
        {
            required.insert(Capability::Projection);
        }
        required
    }

    /// Negotiates every behavior used by this join before execution.
    ///
    /// # Errors
    /// Returns the first capability missing from the backend.
    pub fn negotiate(&self, capabilities: &Capabilities) -> Result<(), StoreError> {
        for capability in self.required_capabilities() {
            if !capabilities.supports(capability) {
                return Err(StoreError::UnsupportedCapability(capability));
            }
        }
        Ok(())
    }

    /// Validates source aliases, projections, property types and predicate bounds.
    ///
    /// Schemas must be supplied in exactly the same order as `sources`.
    ///
    /// # Errors
    /// Rejects cross products, mismatched schemas, unsafe aliases, unknown properties,
    /// incompatible operand types, or predicates above the fixed depth/node ceilings.
    pub fn validate(&self, schemas: &[FeatureType]) -> Result<(), StoreError> {
        if !(2..=8).contains(&self.sources.len()) || schemas.len() != self.sources.len() {
            return Err(StoreError::InvalidQuery);
        }
        let mut aliases = BTreeSet::new();
        for (source, schema) in self.sources.iter().zip(schemas) {
            if !safe_join_name(&source.alias)
                || !aliases.insert(source.alias.as_str())
                || source.type_name != schema.name
            {
                return Err(StoreError::InvalidQuery);
            }
            schema.validate()?;
            validate_join_projection(source, schema)?;
        }
        let mut nodes = 0_usize;
        let mut edges = BTreeSet::<(String, String)>::new();
        validate_join_predicate(
            &self.predicate,
            &self.sources,
            schemas,
            1,
            &mut nodes,
            &mut edges,
        )?;
        if !join_graph_is_connected(&self.sources, &edges) {
            return Err(StoreError::InvalidQuery);
        }
        if self.sort.len() > 64 {
            return Err(StoreError::InvalidQuery);
        }
        let mut sort = BTreeSet::new();
        for item in &self.sort {
            resolve_join_property(&item.property, &self.sources, schemas)?;
            if !sort.insert(&item.property) {
                return Err(StoreError::InvalidQuery);
            }
        }
        Ok(())
    }
}

fn collect_join_capabilities(predicate: &JoinPredicate, required: &mut BTreeSet<Capability>) {
    match predicate {
        JoinPredicate::Spatial { .. } | JoinPredicate::SpatialLiteral { .. } => {
            required.insert(Capability::SpatialJoins);
        }
        JoinPredicate::Temporal { .. } => {
            required.insert(Capability::TemporalJoins);
        }
        JoinPredicate::And(children) | JoinPredicate::Or(children) => {
            for child in children {
                collect_join_capabilities(child, required);
            }
        }
        JoinPredicate::Not(child) => collect_join_capabilities(child, required),
        JoinPredicate::Compare { .. } | JoinPredicate::CompareLiteral { .. } => {}
    }
}

fn safe_join_name(name: &str) -> bool {
    let mut characters = name.chars();
    let mut colon_count = 0_usize;
    name.len() <= 128
        && !name.contains("..")
        && characters
            .next()
            .is_some_and(|character| character == '_' || character.is_alphabetic())
        && characters.all(|character| {
            if character == ':' {
                colon_count += 1;
                colon_count == 1
            } else {
                character.is_alphanumeric() || matches!(character, '_' | '-' | '.')
            }
        })
}

fn validate_join_projection(source: &JoinSource, schema: &FeatureType) -> Result<(), StoreError> {
    let Some(properties) = &source.properties else {
        return Ok(());
    };
    if properties.len() > 1_024 {
        return Err(StoreError::InvalidQuery);
    }
    let mut unique = BTreeSet::new();
    if properties.iter().any(|property| {
        !unique.insert(property)
            || !schema
                .attributes
                .iter()
                .any(|attribute| attribute.name == *property)
    }) {
        return Err(StoreError::InvalidQuery);
    }
    Ok(())
}

fn resolve_join_property<'a>(
    property: &JoinProperty,
    sources: &[JoinSource],
    schemas: &'a [FeatureType],
) -> Result<(&'a AttributeDescriptor, &'a FeatureType), StoreError> {
    let index = sources
        .iter()
        .position(|source| source.alias == property.source)
        .ok_or(StoreError::InvalidQuery)?;
    let schema = schemas.get(index).ok_or(StoreError::InvalidQuery)?;
    let descriptor = schema
        .attributes
        .iter()
        .find(|attribute| attribute.name == property.property)
        .ok_or(StoreError::InvalidQuery)?;
    Ok((descriptor, schema))
}

fn validate_join_predicate(
    predicate: &JoinPredicate,
    sources: &[JoinSource],
    schemas: &[FeatureType],
    depth: usize,
    nodes: &mut usize,
    edges: &mut BTreeSet<(String, String)>,
) -> Result<(), StoreError> {
    *nodes = nodes.checked_add(1).ok_or(StoreError::InvalidQuery)?;
    if depth > 16 || *nodes > 128 {
        return Err(StoreError::InvalidQuery);
    }
    match predicate {
        JoinPredicate::Compare { left, right, .. } => {
            add_join_edge(edges, &left.source, &right.source);
            let (left, _) = resolve_join_property(left, sources, schemas)?;
            let (right, _) = resolve_join_property(right, sources, schemas)?;
            if !join_types_comparable(left.data_type, right.data_type) {
                return Err(StoreError::InvalidQuery);
            }
        }
        JoinPredicate::CompareLiteral {
            property, literal, ..
        } => {
            let (property, _) = resolve_join_property(property, sources, schemas)?;
            if !literal_matches(literal, property.data_type) {
                return Err(StoreError::InvalidQuery);
            }
        }
        JoinPredicate::Spatial { left, right, .. } => {
            add_join_edge(edges, &left.source, &right.source);
            let (left, left_schema) = resolve_join_property(left, sources, schemas)?;
            let (right, right_schema) = resolve_join_property(right, sources, schemas)?;
            if !matches!(left.data_type, DataType::Geometry | DataType::Geography)
                || !matches!(right.data_type, DataType::Geometry | DataType::Geography)
                || left_schema.crs.is_none()
                || left_schema.crs != right_schema.crs
            {
                return Err(StoreError::InvalidQuery);
            }
        }
        JoinPredicate::SpatialLiteral {
            property,
            geometry,
            crs,
            ..
        } => {
            let (property, schema) = resolve_join_property(property, sources, schemas)?;
            if !matches!(property.data_type, DataType::Geometry | DataType::Geography)
                || schema.crs != Some(*crs)
                || (property.data_type == DataType::Geography && *crs != CrsId::Epsg(4326))
            {
                return Err(StoreError::InvalidQuery);
            }
            geometry
                .validate_structure(tastegeo_geometry::GeometryLimits::default())
                .map_err(|_| StoreError::InvalidQuery)?;
        }
        JoinPredicate::Temporal {
            left,
            relation,
            right,
        } => {
            add_join_edge(edges, &left.source, &right.source);
            let (left, _) = resolve_join_property(left, sources, schemas)?;
            let (right, _) = resolve_join_property(right, sources, schemas)?;
            if left.data_type != right.data_type
                || !matches!(left.data_type, DataType::Date | DataType::DateTime)
                || !matches!(
                    relation,
                    TemporalRelation::Before | TemporalRelation::After | TemporalRelation::Equals
                )
            {
                return Err(StoreError::InvalidQuery);
            }
        }
        JoinPredicate::And(children) | JoinPredicate::Or(children) => {
            if children.len() < 2 || children.len() > 64 {
                return Err(StoreError::InvalidQuery);
            }
            for child in children {
                validate_join_predicate(child, sources, schemas, depth + 1, nodes, edges)?;
            }
        }
        JoinPredicate::Not(child) => {
            validate_join_predicate(child, sources, schemas, depth + 1, nodes, edges)?;
        }
    }
    Ok(())
}

fn add_join_edge(edges: &mut BTreeSet<(String, String)>, left: &str, right: &str) {
    if left != right {
        let edge = if left < right {
            (left.to_owned(), right.to_owned())
        } else {
            (right.to_owned(), left.to_owned())
        };
        edges.insert(edge);
    }
}

fn join_graph_is_connected(sources: &[JoinSource], edges: &BTreeSet<(String, String)>) -> bool {
    let Some(first) = sources.first() else {
        return false;
    };
    let mut connected = BTreeSet::from([first.alias.as_str()]);
    loop {
        let previous = connected.len();
        for (left, right) in edges {
            if connected.contains(left.as_str()) {
                connected.insert(right);
            }
            if connected.contains(right.as_str()) {
                connected.insert(left);
            }
        }
        if connected.len() == previous {
            return connected.len() == sources.len();
        }
    }
}

fn join_types_comparable(left: DataType, right: DataType) -> bool {
    left == right
        || (matches!(left, DataType::Int32 | DataType::Int64 | DataType::Float64)
            && matches!(right, DataType::Int32 | DataType::Int64 | DataType::Float64))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JoinedFeatureMember {
    pub source: String,
    pub type_name: String,
    pub feature: Feature,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JoinedFeature {
    pub members: Vec<JoinedFeatureMember>,
}

impl JoinedFeature {
    /// Validates one tuple against the ordered join sources and schemas.
    ///
    /// # Errors
    /// Rejects missing, repeated, reordered or mistyped members and invalid features.
    pub fn validate(
        &self,
        sources: &[JoinSource],
        schemas: &[FeatureType],
        geometry_limits: tastegeo_geometry::GeometryLimits,
    ) -> Result<(), StoreError> {
        if self.members.len() != sources.len() || schemas.len() != sources.len() {
            return Err(StoreError::InvalidFeature);
        }
        for ((member, source), schema) in self.members.iter().zip(sources).zip(schemas) {
            if member.source != source.alias
                || member.type_name != source.type_name
                || schema.name != source.type_name
            {
                return Err(StoreError::InvalidFeature);
            }
            let output_schema = join_output_schema(source, schema)?;
            member.feature.validate(&output_schema, geometry_limits)?;
        }
        Ok(())
    }
}

fn join_output_schema(
    source: &JoinSource,
    schema: &FeatureType,
) -> Result<FeatureType, StoreError> {
    let Some(properties) = &source.properties else {
        return Ok(schema.clone());
    };
    validate_join_projection(source, schema)?;
    let attributes = properties
        .iter()
        .map(|property| {
            schema
                .attributes
                .iter()
                .find(|attribute| attribute.name == *property)
                .cloned()
                .ok_or(StoreError::InvalidQuery)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let geometry_attribute = schema
        .geometry_attribute
        .as_ref()
        .filter(|geometry| properties.contains(geometry))
        .cloned();
    let crs = if geometry_attribute.is_some() {
        schema.crs
    } else {
        None
    };
    Ok(FeatureType {
        name: schema.name.clone(),
        attributes,
        crs,
        geometry_attribute,
    })
}

pub type JoinStream = Pin<Box<dyn Stream<Item = Result<JoinedFeature, StoreError>> + Send>>;

impl Query {
    #[must_use]
    pub fn required_capabilities(&self) -> BTreeSet<Capability> {
        let mut required = BTreeSet::from([Capability::Streaming]);
        if self.properties.is_some() {
            required.insert(Capability::Projection);
        }
        if self.predicate.is_some() {
            required.insert(Capability::Filter);
        }
        if self.bbox.is_some() {
            required.insert(Capability::Bbox);
        }
        if !self.sort.is_empty() {
            required.insert(Capability::Sort);
        }
        if self.offset > 0 || self.limit.is_some() {
            required.insert(Capability::Paging);
        }
        required
    }

    /// Checks that the store advertises every behavior used by the query.
    ///
    /// # Errors
    ///
    /// Returns the first missing capability.
    pub fn negotiate(&self, capabilities: &Capabilities) -> Result<(), StoreError> {
        for capability in self.required_capabilities() {
            if !capabilities.supports(capability) {
                return Err(StoreError::UnsupportedCapability(capability));
            }
        }
        Ok(())
    }

    /// Validates every query property against a discovered schema.
    ///
    /// # Errors
    ///
    /// Returns an invalid-query error for a mismatched type or unknown/duplicate property.
    pub fn validate(&self, schema: &FeatureType) -> Result<(), StoreError> {
        if self.type_name != schema.name {
            return Err(StoreError::InvalidQuery);
        }
        let exists = |name: &str| {
            schema
                .attributes
                .iter()
                .any(|attribute| attribute.name == name)
        };
        if let Some(properties) = &self.properties {
            let unique: BTreeSet<_> = properties.iter().collect();
            if unique.len() != properties.len() || properties.iter().any(|name| !exists(name)) {
                return Err(StoreError::InvalidQuery);
            }
        }
        if self.sort.iter().any(|sort| !exists(&sort.property)) {
            return Err(StoreError::InvalidQuery);
        }
        if let Some(predicate) = &self.predicate {
            validate_predicate(predicate, schema)?;
        }
        if let Some((envelope, _)) = self.bbox {
            validate_envelope(envelope)?;
            if schema
                .geometry_attribute
                .as_deref()
                .is_none_or(|name| !exists(name))
            {
                return Err(StoreError::InvalidQuery);
            }
        }
        Ok(())
    }
}

#[allow(clippy::too_many_lines)]
fn validate_predicate(predicate: &Predicate, schema: &FeatureType) -> Result<(), StoreError> {
    match predicate {
        Predicate::ResourceId(resource_id) => {
            if valid_resource_id(resource_id) {
                Ok(())
            } else {
                Err(StoreError::InvalidQuery)
            }
        }
        Predicate::Compare {
            property, literal, ..
        } => {
            let data_type = schema
                .attributes
                .iter()
                .find(|attribute| attribute.name == *property)
                .map(|attribute| attribute.data_type)
                .ok_or(StoreError::InvalidQuery)?;
            if literal_matches(literal, data_type) {
                Ok(())
            } else {
                Err(StoreError::InvalidQuery)
            }
        }
        Predicate::ArithmeticCompare {
            property,
            arithmetic,
            operand,
            target,
            ..
        } => {
            let data_type = schema
                .attributes
                .iter()
                .find(|attribute| attribute.name == *property)
                .map(|attribute| attribute.data_type)
                .ok_or(StoreError::InvalidQuery)?;
            if matches!(
                data_type,
                DataType::Int32 | DataType::Int64 | DataType::Float64 | DataType::Decimal
            ) && matches!(
                operand,
                Literal::Int64(_) | Literal::Float64(_) | Literal::Decimal(_)
            ) && matches!(
                target,
                Literal::Int64(_) | Literal::Float64(_) | Literal::Decimal(_)
            ) && !(*arithmetic == Arithmetic::Divide && literal_is_zero(operand))
            {
                Ok(())
            } else {
                Err(StoreError::InvalidQuery)
            }
        }
        Predicate::FunctionCompare {
            property,
            function,
            literal,
            ..
        } => {
            let data_type = schema
                .attributes
                .iter()
                .find(|attribute| attribute.name == *property)
                .map(|attribute| attribute.data_type)
                .ok_or(StoreError::InvalidQuery)?;
            let literal_valid = match function {
                StringFunction::LowerCase | StringFunction::UpperCase => {
                    matches!(literal, Literal::String(_))
                }
                StringFunction::Length => matches!(literal, Literal::Int64(_)),
            };
            if data_type == DataType::String && literal_valid {
                Ok(())
            } else {
                Err(StoreError::InvalidQuery)
            }
        }
        Predicate::Bbox {
            property, envelope, ..
        } => {
            validate_envelope(*envelope)?;
            if schema.attributes.iter().any(|attribute| {
                attribute.name == *property
                    && matches!(
                        attribute.data_type,
                        DataType::Geometry | DataType::Geography
                    )
            }) {
                Ok(())
            } else {
                Err(StoreError::InvalidQuery)
            }
        }
        Predicate::Spatial {
            property,
            geometry,
            crs,
            ..
        } => {
            geometry
                .validate_structure(tastegeo_geometry::GeometryLimits::default())
                .map_err(|_| StoreError::InvalidQuery)?;
            if schema.crs == Some(*crs)
                && schema.attributes.iter().any(|attribute| {
                    attribute.name == *property
                        && matches!(
                            attribute.data_type,
                            DataType::Geometry | DataType::Geography
                        )
                })
            {
                Ok(())
            } else {
                Err(StoreError::InvalidQuery)
            }
        }
        Predicate::Distance {
            property,
            geometry,
            crs,
            distance,
            unit,
            ..
        } => {
            geometry
                .validate_structure(tastegeo_geometry::GeometryLimits::default())
                .map_err(|_| StoreError::InvalidQuery)?;
            let data_type = schema
                .attributes
                .iter()
                .find(|attribute| attribute.name == *property)
                .map(|attribute| attribute.data_type)
                .ok_or(StoreError::InvalidQuery)?;
            if ground_distance(*distance, *unit, *crs, data_type).is_none() {
                distance_in_native_units(*distance, *unit, *crs, data_type)?;
            }
            if schema.crs == Some(*crs)
                && matches!(data_type, DataType::Geometry | DataType::Geography)
            {
                Ok(())
            } else {
                Err(StoreError::InvalidQuery)
            }
        }
        Predicate::Between {
            property,
            lower,
            upper,
        } => {
            let data_type = schema
                .attributes
                .iter()
                .find(|attribute| attribute.name == *property)
                .map(|attribute| attribute.data_type)
                .ok_or(StoreError::InvalidQuery)?;
            if literal_matches(lower, data_type) && literal_matches(upper, data_type) {
                Ok(())
            } else {
                Err(StoreError::InvalidQuery)
            }
        }
        Predicate::Like { property, .. } => {
            let data_type = schema
                .attributes
                .iter()
                .find(|attribute| attribute.name == *property)
                .map(|attribute| attribute.data_type)
                .ok_or(StoreError::InvalidQuery)?;
            if matches!(
                data_type,
                DataType::String | DataType::Date | DataType::DateTime
            ) {
                Ok(())
            } else {
                Err(StoreError::InvalidQuery)
            }
        }
        Predicate::IsNull { property } => {
            if schema
                .attributes
                .iter()
                .any(|attribute| attribute.name == *property)
            {
                Ok(())
            } else {
                Err(StoreError::InvalidQuery)
            }
        }
        Predicate::And(children) | Predicate::Or(children) => {
            if children.is_empty() {
                return Err(StoreError::InvalidQuery);
            }
            for child in children {
                validate_predicate(child, schema)?;
            }
            Ok(())
        }
        Predicate::Not(child) => validate_predicate(child, schema),
        Predicate::Expression(expression) => match expression.kind(schema)? {
            expression::ValueKind::Boolean => Ok(()),
            _ => Err(StoreError::InvalidQuery),
        },
        Predicate::Include | Predicate::Exclude => Ok(()),
    }
}

/// Literal FID envelope. Never URL-decode an identifier a second time.
/// Percent/plus aliases are rejected because `GeoTools`' codec can resolve them
/// to a different row. XML/URI escaping belongs to each transport, not this ID.
#[must_use]
pub fn valid_resource_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 512
        && !value.contains("./")
        && !value.starts_with('/')
        && !value.split('/').any(|part| matches!(part, "." | ".."))
        && value.chars().all(|character| {
            !character.is_control()
                && !matches!(character, '+' | '%' | '\\' | '\u{fffe}' | '\u{ffff}')
        })
}

impl Literal {
    /// Whether a column of the type can be compared with the literal as it is.
    #[must_use]
    pub fn fits(&self, data_type: DataType) -> bool {
        literal_matches(self, data_type)
    }
}

fn literal_matches(literal: &Literal, data_type: DataType) -> bool {
    match (literal, data_type) {
        (Literal::Boolean(_), DataType::Boolean)
        | (Literal::Int64(_), DataType::Int64)
        | (Literal::Decimal(_) | Literal::Int64(_), DataType::Decimal)
        | (Literal::String(_), DataType::String) => true,
        (Literal::String(value), DataType::Date) => is_valid_date_literal(value),
        (Literal::String(value), DataType::DateTime) => parse_read_datetime(value).is_ok(),
        (Literal::Int64(value), DataType::Int32) => i32::try_from(*value).is_ok(),
        (Literal::Int64(value), DataType::Float64) => exact_f64_from_i64(*value).is_some(),
        (Literal::Float64(value), DataType::Float64 | DataType::Decimal) => value.is_finite(),
        (Literal::Decimal(value), DataType::Float64) => value.to_f64().is_some(),
        _ => false,
    }
}

#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "the round trip is the explicit exact-representation guard"
)]
fn exact_f64_from_i64(value: i64) -> Option<f64> {
    let widened = value as f64;
    (widened.is_finite() && widened as i128 == i128::from(value)).then_some(widened)
}

/// Returns whether a literal is an XML Schema calendar date with an optional timezone.
#[must_use]
pub fn is_valid_date_literal(value: &str) -> bool {
    parse_date(value).is_ok()
}

/// Returns whether a literal is an ISO/RFC 3339 date-time with an explicit offset, or a
/// timezone-free ISO local date-time. Offset-bearing values compare on the UTC timeline; local
/// values are interpreted as UTC so every backend has a deterministic fallback policy.
#[must_use]
pub fn is_valid_datetime_literal(value: &str) -> bool {
    parse_datetime(value).is_ok()
}

fn parse_date(value: &str) -> Result<NaiveDate, StoreError> {
    let date = match value.as_bytes() {
        bytes if bytes.len() == 10 => value,
        bytes if bytes.len() == 11 && bytes[10] == b'Z' => &value[..10],
        bytes if bytes.len() == 16 && matches!(bytes[10], b'+' | b'-') && bytes[13] == b':' => {
            let hour = value[11..13]
                .parse::<u8>()
                .map_err(|_| StoreError::InvalidQuery)?;
            let minute = value[14..16]
                .parse::<u8>()
                .map_err(|_| StoreError::InvalidQuery)?;
            if hour > 14 || minute > 59 || (hour == 14 && minute != 0) {
                return Err(StoreError::InvalidQuery);
            }
            &value[..10]
        }
        _ => return Err(StoreError::InvalidQuery),
    };
    NaiveDate::parse_from_str(date, "%Y-%m-%d").map_err(|_| StoreError::InvalidQuery)
}

// GeoServer comparison literals may contain a date without a time. Keep
// feature/write datetime validation strict and coerce only predicate literals.
fn parse_read_datetime(value: &str) -> Result<i64, StoreError> {
    parse_datetime(value).or_else(|error| {
        if value.len() != 10 {
            return Err(error);
        }
        NaiveDate::parse_from_str(value, "%Y-%m-%d")
            .ok()
            .and_then(|date| date.and_hms_opt(0, 0, 0))
            .map(|date| date.and_utc().timestamp_micros())
            .ok_or(error)
    })
}

fn parse_datetime(value: &str) -> Result<i64, StoreError> {
    if let Ok(value) = DateTime::parse_from_rfc3339(value) {
        return Ok(value.timestamp_micros());
    }
    for format in ["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%d %H:%M:%S%.f"] {
        if let Ok(value) = NaiveDateTime::parse_from_str(value, format) {
            return Ok(value.and_utc().timestamp_micros());
        }
    }
    Err(StoreError::InvalidQuery)
}

fn validate_envelope(envelope: Envelope) -> Result<(), StoreError> {
    if [
        envelope.min_x,
        envelope.min_y,
        envelope.max_x,
        envelope.max_y,
    ]
    .into_iter()
    .all(f64::is_finite)
        && envelope.min_x <= envelope.max_x
        && envelope.min_y <= envelope.max_y
    {
        Ok(())
    } else {
        Err(StoreError::InvalidQuery)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Capability {
    SchemaDiscovery,
    Projection,
    Filter,
    Bbox,
    Sort,
    Paging,
    Streaming,
    Cancellation,
    StandardJoins,
    SpatialJoins,
    TemporalJoins,
    Transactions,
    Insert,
    Update,
    Delete,
    RasterWindow,
    BandSelection,
    Resampling,
    RasterFeatureInfo,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Capabilities(BTreeSet<Capability>);

impl Capabilities {
    #[must_use]
    pub fn new(capabilities: impl IntoIterator<Item = Capability>) -> Self {
        Self(capabilities.into_iter().collect())
    }

    #[must_use]
    pub fn supports(&self, capability: Capability) -> bool {
        self.0.contains(&capability)
    }

    #[must_use]
    pub fn values(&self) -> &BTreeSet<Capability> {
        &self.0
    }
}

/// Per-insert identity policy. Direct store callers retain the historic attribute
/// contract; OGC requests explicitly select generation or a supplied native FID.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum InsertIdentity {
    #[default]
    ProvidedAttributes,
    GenerateNew,
    UseExisting,
}

#[derive(Debug, Clone)]
pub struct QueryContext {
    pub insert_identity: InsertIdentity,
    /// Native-configured recovery fence also covers direct WFS writes.
    pub recovery_generation: Option<String>,
    /// Optional, authenticated edit intent bound to one database transaction.
    pub edit_intent: Option<EditIntent>,
    /// The broker verified the explicit v2 key namespace against the current catalog.
    pub edit_target_bound: bool,
    pub request_id: String,
    pub cancellation: CancellationToken,
    pub max_features: u64,
    pub max_scan_features: u64,
    pub max_pixels: u64,
    /// Requested raster dimension values by upper-case name (`TIME`, `ELEVATION`), as sent.
    pub dimensions: BTreeMap<String, String>,
    /// The request's `VIEWPARAMS` for SQL view layers, by parameter name.
    pub view_parameters: BTreeMap<String, String>,
}

impl QueryContext {
    #[must_use]
    pub fn new(request_id: impl Into<String>, max_features: u64) -> Self {
        Self {
            insert_identity: InsertIdentity::ProvidedAttributes,
            request_id: request_id.into(),
            edit_intent: None,
            edit_target_bound: false,
            recovery_generation: None,
            cancellation: CancellationToken::new(),
            max_features,
            max_scan_features: max_features.max(max_features.saturating_mul(100).min(1_000_000)),
            max_pixels: 100_000_000,
            dimensions: BTreeMap::new(),
            view_parameters: BTreeMap::new(),
        }
    }

    /// Fills SQL view placeholders (`%name%`) with the request's `VIEWPARAMS`.
    #[must_use]
    pub fn with_view_parameters(mut self, parameters: BTreeMap<String, String>) -> Self {
        self.view_parameters = parameters;
        self
    }

    /// Selects a raster dimension value (`TIME`, `ELEVATION`) for the coverages that have it.
    #[must_use]
    pub fn with_dimension(mut self, name: &str, value: impl Into<String>) -> Self {
        self.dimensions
            .insert(name.to_ascii_uppercase(), value.into());
        self
    }

    #[must_use]
    pub const fn with_max_scan_features(mut self, max_scan_features: u64) -> Self {
        self.max_scan_features = max_scan_features;
        self
    }

    #[must_use]
    pub const fn with_max_pixels(mut self, max_pixels: u64) -> Self {
        self.max_pixels = max_pixels;
        self
    }
}

pub type FeatureStream = Pin<Box<dyn Stream<Item = Result<Feature, StoreError>> + Send>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RasterDataType {
    UInt8,
    UInt16,
    Int16,
    UInt32,
    Int32,
    Float32,
    Float64,
}

impl RasterDataType {
    #[must_use]
    pub const fn bytes_per_sample(self) -> usize {
        match self {
            Self::UInt8 => 1,
            Self::UInt16 | Self::Int16 => 2,
            Self::UInt32 | Self::Int32 | Self::Float32 => 4,
            Self::Float64 => 8,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RasterBand {
    pub name: String,
    pub data_type: RasterDataType,
    pub no_data: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoverageSchema {
    pub name: String,
    pub crs: CrsId,
    pub envelope: Envelope,
    pub width: u32,
    pub height: u32,
    pub bands: Vec<RasterBand>,
}

impl CoverageSchema {
    /// Validates dimensions, envelope, unique band names, and finite no-data values.
    ///
    /// # Errors
    ///
    /// Returns an invalid-schema error for an inconsistent coverage description.
    pub fn validate(&self) -> Result<(), StoreError> {
        validate_envelope(self.envelope)?;
        let names = self
            .bands
            .iter()
            .map(|band| band.name.as_str())
            .collect::<BTreeSet<_>>();
        if self.name.is_empty()
            || self.width == 0
            || self.height == 0
            || self.bands.is_empty()
            || names.len() != self.bands.len()
            || self.bands.iter().any(|band| {
                band.name.is_empty() || band.no_data.is_some_and(|value| !value.is_finite())
            })
        {
            Err(StoreError::InvalidSchema)
        } else {
            Ok(())
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResamplingMethod {
    Nearest,
    NearestGrid,
    NearestWarp,
    Bilinear,
    Cubic,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RasterQuery {
    pub coverage_name: String,
    pub envelope: Envelope,
    pub crs: CrsId,
    pub width: u32,
    pub height: u32,
    pub bands: Vec<usize>,
    pub resampling: ResamplingMethod,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RasterFeatureInfoFormat {
    Text,
    Html,
    Json,
    Gml,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RasterFeatureInfoQuery {
    pub coverage_name: String,
    pub envelope: Envelope,
    pub crs: CrsId,
    pub width: u32,
    pub height: u32,
    pub pixel_x: u32,
    pub pixel_y: u32,
    pub feature_count: usize,
    pub buffer: u32,
    pub format: RasterFeatureInfoFormat,
    pub property_names: Vec<String>,
    pub max_output_bytes: usize,
}

impl RasterFeatureInfoQuery {
    /// Validates one bounded raster identification request against a coverage schema and context.
    ///
    /// # Errors
    ///
    /// Returns an invalid-query, feature-limit, raster-limit, or output-limit error.
    pub fn validate(
        &self,
        schema: &CoverageSchema,
        context: &QueryContext,
    ) -> Result<(), StoreError> {
        validate_envelope(self.envelope)?;
        let pixels = u64::from(self.width)
            .checked_mul(u64::from(self.height))
            .ok_or(StoreError::RasterLimitExceeded)?;
        if self.coverage_name != schema.name
            || self.crs != schema.crs
            || self.width == 0
            || self.height == 0
            || self.pixel_x >= self.width
            || self.pixel_y >= self.height
            || self.buffer > 1_024
            || self.property_names.len() > 256
            || self
                .property_names
                .iter()
                .any(|property| !safe_type_name(property))
        {
            return Err(StoreError::InvalidQuery);
        }
        if pixels > context.max_pixels {
            return Err(StoreError::RasterLimitExceeded);
        }
        if self.feature_count == 0
            || u64::try_from(self.feature_count).map_or(true, |count| count > context.max_features)
        {
            return Err(StoreError::FeatureLimitExceeded);
        }
        if self.max_output_bytes == 0 || self.max_output_bytes > 16 * 1024 * 1024 {
            return Err(StoreError::RasterLimitExceeded);
        }
        Ok(())
    }
}

impl RasterQuery {
    /// Validates a bounded raster window against its coverage schema and request limits.
    ///
    /// # Errors
    ///
    /// Returns an invalid query or pixel-limit error.
    pub fn validate(
        &self,
        schema: &CoverageSchema,
        context: &QueryContext,
    ) -> Result<(), StoreError> {
        validate_envelope(self.envelope)?;
        let pixels = u64::from(self.width)
            .checked_mul(u64::from(self.height))
            .ok_or(StoreError::RasterLimitExceeded)?;
        let unique = self.bands.iter().collect::<BTreeSet<_>>();
        if self.coverage_name != schema.name
            || self.crs != schema.crs
            || self.width == 0
            || self.height == 0
            || self.bands.is_empty()
            || unique.len() != self.bands.len()
            || self.bands.iter().any(|band| *band >= schema.bands.len())
        {
            Err(StoreError::InvalidQuery)
        } else if pixels > context.max_pixels {
            Err(StoreError::RasterLimitExceeded)
        } else {
            Ok(())
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RasterChunk {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub band: usize,
    pub data_type: RasterDataType,
    /// Row-major samples. Multi-byte scalar values use little-endian byte order.
    pub data: Vec<u8>,
}

impl RasterChunk {
    /// Validates chunk bounds and exact byte length.
    ///
    /// # Errors
    ///
    /// Returns an invalid raster chunk error.
    pub fn validate(&self, query: &RasterQuery) -> Result<(), StoreError> {
        let end_x = self
            .x
            .checked_add(self.width)
            .ok_or(StoreError::InvalidRasterChunk)?;
        let end_y = self
            .y
            .checked_add(self.height)
            .ok_or(StoreError::InvalidRasterChunk)?;
        let samples = usize::try_from(self.width)
            .ok()
            .and_then(|width| {
                usize::try_from(self.height)
                    .ok()
                    .and_then(|height| width.checked_mul(height))
            })
            .and_then(|pixels| pixels.checked_mul(self.data_type.bytes_per_sample()))
            .ok_or(StoreError::InvalidRasterChunk)?;
        if self.width == 0
            || self.height == 0
            || end_x > query.width
            || end_y > query.height
            || !query.bands.contains(&self.band)
            || self.data.len() != samples
        {
            Err(StoreError::InvalidRasterChunk)
        } else {
            Ok(())
        }
    }
}

pub type RasterStream = Pin<Box<dyn Stream<Item = Result<RasterChunk, StoreError>> + Send>>;

pub struct BoundedFeatureStream {
    inner: FeatureStream,
    cancellation: CancellationToken,
    remaining: u64,
    terminal: bool,
}

impl BoundedFeatureStream {
    #[must_use]
    pub fn new(inner: FeatureStream, context: &QueryContext) -> Self {
        Self {
            inner,
            cancellation: context.cancellation.clone(),
            remaining: context.max_features,
            terminal: false,
        }
    }
}

impl Stream for BoundedFeatureStream {
    type Item = Result<Feature, StoreError>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        if self.terminal {
            return Poll::Ready(None);
        }
        if self.cancellation.is_cancelled() {
            self.terminal = true;
            return Poll::Ready(Some(Err(StoreError::Cancelled)));
        }
        match self.inner.as_mut().poll_next(context) {
            Poll::Ready(Some(Ok(_))) if self.remaining == 0 => {
                self.terminal = true;
                Poll::Ready(Some(Err(StoreError::FeatureLimitExceeded)))
            }
            Poll::Ready(Some(Ok(feature))) => {
                self.remaining -= 1;
                Poll::Ready(Some(Ok(feature)))
            }
            Poll::Ready(Some(Err(error))) => {
                self.terminal = true;
                Poll::Ready(Some(Err(error)))
            }
            Poll::Ready(None) => {
                self.terminal = true;
                Poll::Ready(None)
            }
            Poll::Pending => Poll::Pending,
        }
    }
}

impl Drop for BoundedFeatureStream {
    fn drop(&mut self) {
        if !self.terminal {
            self.cancellation.cancel();
        }
    }
}

pub struct BoundedRasterStream {
    inner: RasterStream,
    cancellation: CancellationToken,
    query: RasterQuery,
    remaining_pixels: u64,
    terminal: bool,
}

impl BoundedRasterStream {
    #[must_use]
    pub fn new(inner: RasterStream, context: &QueryContext, query: RasterQuery) -> Self {
        Self {
            inner,
            cancellation: context.cancellation.clone(),
            query,
            remaining_pixels: context.max_pixels,
            terminal: false,
        }
    }
}

impl Stream for BoundedRasterStream {
    type Item = Result<RasterChunk, StoreError>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        if self.terminal {
            return Poll::Ready(None);
        }
        if self.cancellation.is_cancelled() {
            self.terminal = true;
            return Poll::Ready(Some(Err(StoreError::Cancelled)));
        }
        match self.inner.as_mut().poll_next(context) {
            Poll::Ready(Some(Ok(chunk))) => {
                if let Err(error) = chunk.validate(&self.query) {
                    self.terminal = true;
                    return Poll::Ready(Some(Err(error)));
                }
                let pixels = u64::from(chunk.width) * u64::from(chunk.height);
                if pixels > self.remaining_pixels {
                    self.terminal = true;
                    Poll::Ready(Some(Err(StoreError::RasterLimitExceeded)))
                } else {
                    self.remaining_pixels -= pixels;
                    Poll::Ready(Some(Ok(chunk)))
                }
            }
            Poll::Ready(Some(Err(error))) => {
                self.terminal = true;
                Poll::Ready(Some(Err(error)))
            }
            Poll::Ready(None) => {
                self.terminal = true;
                Poll::Ready(None)
            }
            Poll::Pending => Poll::Pending,
        }
    }
}

impl Drop for BoundedRasterStream {
    fn drop(&mut self) {
        if !self.terminal {
            self.cancellation.cancel();
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransactionMode {
    ReadOnly,
    ReadWrite,
}

/// Optional physical-schema information needed by protocol serializers when the portable
/// [`DataType`] intentionally has a broader representation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchemaTypeHint {
    Integer8,
    Integer16,
    Integer64,
    Point,
    MultiPoint,
    Curve,
    MultiCurve,
    Surface,
    MultiSurface,
}

pub type SchemaTypeHints = BTreeMap<String, SchemaTypeHint>;

#[async_trait]
#[expect(
    clippy::double_must_use,
    reason = "async-trait generates must_use on boxed Future methods"
)]
pub trait VectorStore: Send + Sync {
    fn capabilities(&self) -> Capabilities;

    /// Capabilities of one explicit atomic target set. Independent stores must fail closed.
    /// Empty targets are control operations and must identify a unique writable backend.
    ///
    /// # Errors
    /// Rejects unknown targets or targets that cannot share one atomic transaction.
    fn transaction_capabilities(&self, _types: &[String]) -> Result<Capabilities, StoreError> {
        Ok(self.capabilities())
    }

    /// Whether at least one published type supports the complete bounded write profile.
    fn supports_targeted_transactions(&self) -> bool {
        complete_transactions(&self.capabilities())
    }

    /// Begins one transaction for the selected types, never a distributed partial commit.
    ///
    /// # Errors
    /// Rejects ambiguous, unsupported, or unavailable atomic backends before mutation.
    async fn begin_for_types(
        &self,
        context: &QueryContext,
        mode: TransactionMode,
        _types: &[String],
    ) -> Result<Box<dyn Transaction>, StoreError> {
        self.begin(context, mode).await
    }

    /// Opens the operator recovery control channel. This must only be called after
    /// operator authorization; it is not a user-selectable feature-write mode.
    ///
    /// # Errors
    /// Rejects unavailable or ambiguous recovery backends.
    async fn begin_recovery(
        &self,
        context: &QueryContext,
        mode: TransactionMode,
    ) -> Result<Box<dyn Transaction>, StoreError> {
        self.begin_for_types(context, mode, &[]).await
    }

    /// Selects one recovery backend without opening its feature-data read channel.
    ///
    /// # Errors
    /// Rejects unknown or mixed targets, including while the database is in maintenance.
    async fn begin_recovery_for_types(
        &self,
        context: &QueryContext,
        mode: TransactionMode,
        _types: &[String],
    ) -> Result<Box<dyn Transaction>, StoreError> {
        self.begin_recovery(context, mode).await
    }

    /// Backend identity column, distinct from public feature attributes.
    fn identifier_attribute(&self, _type_name: &str) -> Option<String> {
        None
    }

    /// True for opaque backend keys, even when they resemble a public `type.id`.
    /// Protocol adapters must prefix these without guessing from their contents.
    fn feature_ids_are_native(&self, _type_name: &str) -> bool {
        false
    }

    /// Identifier columns that clients may provide on insert but must not modify on update.
    fn identifier_attributes(&self, _type_name: &str) -> Vec<String> {
        Vec::new()
    }

    async fn feature_types(&self, context: &QueryContext) -> Result<Vec<FeatureType>, StoreError>;

    async fn schema(
        &self,
        context: &QueryContext,
        type_name: &str,
    ) -> Result<FeatureType, StoreError>;

    async fn schema_type_hints(
        &self,
        _context: &QueryContext,
        _type_name: &str,
    ) -> Result<SchemaTypeHints, StoreError> {
        Ok(SchemaTypeHints::new())
    }

    async fn query(
        &self,
        context: &QueryContext,
        query: Query,
    ) -> Result<FeatureStream, StoreError>;

    /// Optional service-visible total before paging for this exact query and source snapshot.
    /// A backend may include physical tombstones in its compatibility count. This must not
    /// authorize rows or replace feature validation, scan ceilings, or actual returned counts.
    /// `None` requests the normal bounded enumeration count. Unsupported filters must use `None`.
    ///
    /// # Errors
    /// Implementations returning a count must reject invalid targets, projections, or changed
    /// sources as `query` does. Cancellation is honored even when this hook is unsupported.
    async fn reported_feature_count(
        &self,
        context: &QueryContext,
        _query: Query,
    ) -> Result<Option<u64>, StoreError> {
        if context.cancellation.is_cancelled() {
            return Err(StoreError::Cancelled);
        }
        Ok(None)
    }

    /// Returns a snapshot-backed total without enumerating feature rows.
    /// Only explicitly supported query profiles may return a count. Targets,
    /// projections, filters, source identity and cancellation must be validated
    /// just as for `query`. A physical compatibility total need not equal the
    /// live row count and cannot validate an individual identifier or feature.
    /// The metadata number consumes no row-scan/output allowance; actual reads
    /// must still enforce those allowances and validate every returned feature.
    ///
    /// # Errors
    /// Returns the same validation/source/cancellation errors as `query`.
    async fn metadata_feature_count(
        &self,
        context: &QueryContext,
        _query: Query,
    ) -> Result<Option<u64>, StoreError> {
        if context.cancellation.is_cancelled() {
            return Err(StoreError::Cancelled);
        }
        Ok(None)
    }

    /// The extent of every feature in the native CRS, `None` without any geometry.
    /// Reads the geometries unless the store knows a shorter way.
    ///
    /// # Errors
    /// Returns the same validation/source/cancellation errors as `query`.
    async fn native_extent(
        &self,
        context: &QueryContext,
        type_name: &str,
    ) -> Result<Option<Envelope>, StoreError> {
        let geometry = self
            .schema(context, type_name)
            .await?
            .geometry_attribute
            .ok_or(StoreError::InvalidSchema)?;
        let query = Query {
            type_name: type_name.to_owned(),
            properties: Some(vec![geometry.clone()]),
            predicate: None,
            bbox: None,
            sort: Vec::new(),
            offset: 0,
            limit: None,
        };
        let mut features = BoundedFeatureStream::new(self.query(context, query).await?, context);
        let mut extent = None::<Envelope>;
        while let Some(feature) = features.next().await {
            if let Some(Value::Geometry(value)) = feature?.values.get(&geometry)
                && let Some(part) = value.envelope()
            {
                extent = Some(extent.map_or(part, |all| {
                    all.expand(part.min_x, part.min_y)
                        .expand(part.max_x, part.max_y)
                }));
            }
        }
        Ok(extent)
    }

    async fn join(
        &self,
        _context: &QueryContext,
        _query: JoinQuery,
    ) -> Result<JoinStream, StoreError> {
        Err(StoreError::UnsupportedCapability(Capability::StandardJoins))
    }

    async fn begin(
        &self,
        context: &QueryContext,
        mode: TransactionMode,
    ) -> Result<Box<dyn Transaction>, StoreError>;
}

#[derive(Clone)]
struct VectorRoute {
    native_type: String,
    store: Arc<dyn VectorStore>,
    hide_identifiers: bool,
}

/// Routes public catalog type names to independently constructed backend stores.
///
/// Capabilities are the read-only intersection across routes, so callers never
/// receive a capability that one published type cannot honor. Transactions are
/// intentionally withheld until a cross-route atomic coordinator is configured.
#[derive(Clone, Default)]
pub struct RoutedVectorStore {
    routes: BTreeMap<String, VectorRoute>,
    transaction_backend: Option<Arc<dyn VectorStore>>,
}

/// What all of `stores` support. A store behind many layers is asked once: asking again for every
/// layer took most of the time of each request of a large catalog.
fn shared_capabilities<'a, S: ?Sized + 'a>(
    stores: impl Iterator<Item = &'a Arc<S>>,
    capabilities: impl Fn(&S) -> Capabilities,
) -> std::collections::BTreeSet<Capability> {
    let mut asked = std::collections::BTreeSet::new();
    let mut shared: Option<std::collections::BTreeSet<Capability>> = None;
    for store in stores {
        if !asked.insert(Arc::as_ptr(store).cast::<()>()) {
            continue;
        }
        let supported = capabilities(store);
        match &mut shared {
            None => shared = Some(supported.values().clone()),
            Some(shared) => shared.retain(|capability| supported.supports(*capability)),
        }
    }
    shared.unwrap_or_default()
}

impl RoutedVectorStore {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds one unique public-to-native type route.
    ///
    /// # Errors
    ///
    /// Rejects empty, duplicate, or path-like names.
    pub fn add_route(
        &mut self,
        public_type: impl Into<String>,
        native_type: impl Into<String>,
        store: Arc<dyn VectorStore>,
    ) -> Result<(), StoreError> {
        let public_type = public_type.into();
        let native_type = native_type.into();
        if !safe_type_name(&public_type)
            || !safe_type_name(&native_type)
            || self.routes.contains_key(&public_type)
        {
            return Err(StoreError::InvalidQuery);
        }
        self.routes.insert(
            public_type,
            VectorRoute {
                native_type,
                store,
                hide_identifiers: false,
            },
        );
        self.transaction_backend = None;
        Ok(())
    }

    // Route identity is deliberately conservative: equal connection strings do not prove
    // a shared transaction. Nested routers receive native target names and revalidate too.
    fn transaction_routes(
        &self,
        types: &[String],
    ) -> Result<Vec<(&String, &VectorRoute)>, StoreError> {
        if types.len() > 1024 {
            return Err(StoreError::InvalidQuery);
        }
        let routes = if types.is_empty() {
            self.routes
                .iter()
                .filter(|(_, route)| {
                    route
                        .store
                        .transaction_capabilities(std::slice::from_ref(&route.native_type))
                        .is_ok_and(|capabilities| complete_transactions(&capabilities))
                })
                .collect::<Vec<_>>()
        } else {
            types
                .iter()
                .map(|name| {
                    self.routes
                        .get_key_value(name)
                        .ok_or(StoreError::TypeNotFound)
                })
                .collect::<Result<Vec<_>, _>>()?
        };
        let first = routes.first().ok_or(StoreError::TransactionFailed)?;
        if routes
            .iter()
            .any(|(_, route)| !Arc::ptr_eq(&first.1.store, &route.store))
        {
            return Err(StoreError::TransactionFailed);
        }
        Ok(routes)
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.routes.is_empty()
    }

    /// Enables transaction delegation when every route shares one complete atomic backend.
    ///
    /// A routed store cannot claim atomic writes across independent backends. This method is
    /// therefore deliberately fail-closed for zero routes, mixed backend identities, and partial
    /// capability sets. Adding any route disables delegation until this invariant is rechecked.
    #[must_use]
    pub fn try_enable_shared_backend_transactions(&mut self) -> bool {
        let mut routes = self.routes.values();
        let Some(first) = routes.next() else {
            return false;
        };
        if routes.any(|route| !Arc::ptr_eq(&first.store, &route.store)) {
            return false;
        }
        let capabilities = first.store.capabilities();
        let complete = [
            Capability::Transactions,
            Capability::Insert,
            Capability::Update,
            Capability::Delete,
        ]
        .into_iter()
        .all(|capability| capabilities.supports(capability));
        self.transaction_backend = complete.then(|| Arc::clone(&first.store));
        complete
    }
}

fn complete_transactions(capabilities: &Capabilities) -> bool {
    [
        Capability::Transactions,
        Capability::Insert,
        Capability::Update,
        Capability::Delete,
    ]
    .into_iter()
    .all(|capability| capabilities.supports(capability))
}

fn safe_type_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 256
        && !name.contains("..")
        && name.chars().all(|character| {
            character.is_alphanumeric() || matches!(character, '_' | '-' | '.' | ':')
        })
}

#[async_trait]
impl VectorStore for RoutedVectorStore {
    async fn begin_recovery_for_types(
        &self,
        context: &QueryContext,
        mode: TransactionMode,
        types: &[String],
    ) -> Result<Box<dyn Transaction>, StoreError> {
        let routes = self.transaction_routes(types)?;
        let native = routes
            .iter()
            .map(|(_, route)| route.native_type.clone())
            .collect::<Vec<_>>();
        routes[0]
            .1
            .store
            .begin_recovery_for_types(context, mode, &native)
            .await
    }
    async fn begin_recovery(
        &self,
        context: &QueryContext,
        mode: TransactionMode,
    ) -> Result<Box<dyn Transaction>, StoreError> {
        self.transaction_backend
            .as_ref()
            .ok_or(StoreError::TransactionFailed)?
            .begin_recovery(context, mode)
            .await
    }
    fn transaction_capabilities(&self, types: &[String]) -> Result<Capabilities, StoreError> {
        let routes = self.transaction_routes(types)?;
        let native = routes
            .iter()
            .map(|(_, route)| route.native_type.clone())
            .collect::<Vec<_>>();
        routes[0].1.store.transaction_capabilities(&native)
    }

    fn supports_targeted_transactions(&self) -> bool {
        self.routes.values().any(|route| {
            route
                .store
                .transaction_capabilities(std::slice::from_ref(&route.native_type))
                .is_ok_and(|capabilities| complete_transactions(&capabilities))
        })
    }

    async fn begin_for_types(
        &self,
        context: &QueryContext,
        mode: TransactionMode,
        types: &[String],
    ) -> Result<Box<dyn Transaction>, StoreError> {
        let routes = self.transaction_routes(types)?;
        let native = routes
            .iter()
            .map(|(_, route)| route.native_type.clone())
            .collect::<Vec<_>>();
        let backend = &routes[0].1.store;
        if !complete_transactions(&backend.transaction_capabilities(&native)?) {
            return Err(StoreError::TransactionFailed);
        }
        let public_schemas = Self::visibility_schemas(context, &routes).await?;
        let inner = backend.begin_for_types(context, mode, &native).await?;
        Ok(Box::new(RoutedTransaction {
            routes: routes
                .iter()
                .map(|(public, route)| ((*public).clone(), route.native_type.clone()))
                .collect(),
            inner,
            public_schemas,
        }))
    }

    fn identifier_attribute(&self, type_name: &str) -> Option<String> {
        let route = self.routes.get(type_name)?;
        route.store.identifier_attribute(&route.native_type)
    }
    fn feature_ids_are_native(&self, type_name: &str) -> bool {
        self.routes
            .get(type_name)
            .is_some_and(|route| route.store.feature_ids_are_native(&route.native_type))
    }
    fn identifier_attributes(&self, type_name: &str) -> Vec<String> {
        self.routes.get(type_name).map_or_else(Vec::new, |route| {
            route.store.identifier_attributes(&route.native_type)
        })
    }
    fn capabilities(&self) -> Capabilities {
        let mut shared = shared_capabilities(self.routes.values().map(|route| &route.store), |s| {
            s.capabilities()
        });
        if self.transaction_backend.is_none() {
            for capability in [
                Capability::Transactions,
                Capability::Insert,
                Capability::Update,
                Capability::Delete,
            ] {
                shared.remove(&capability);
            }
        }
        let mut routes = self.routes.values();
        let shared_join_backend = routes
            .next()
            .is_some_and(|first| routes.all(|route| Arc::ptr_eq(&first.store, &route.store)));
        if !shared_join_backend {
            for capability in [
                Capability::StandardJoins,
                Capability::SpatialJoins,
                Capability::TemporalJoins,
            ] {
                shared.remove(&capability);
            }
        }
        Capabilities::new(shared)
    }

    async fn feature_types(&self, context: &QueryContext) -> Result<Vec<FeatureType>, StoreError> {
        let mut schemas = Vec::with_capacity(self.routes.len());
        for (public_type, route) in &self.routes {
            let mut schema = route.store.schema(context, &route.native_type).await?;
            schema = route.public_schema(schema);
            schema.name.clone_from(public_type);
            schemas.push(schema);
        }
        Ok(schemas)
    }

    async fn schema(
        &self,
        context: &QueryContext,
        type_name: &str,
    ) -> Result<FeatureType, StoreError> {
        let route = self.routes.get(type_name).ok_or(StoreError::TypeNotFound)?;
        let mut schema = route.store.schema(context, &route.native_type).await?;
        schema = route.public_schema(schema);
        type_name.clone_into(&mut schema.name);
        Ok(schema)
    }

    async fn schema_type_hints(
        &self,
        context: &QueryContext,
        type_name: &str,
    ) -> Result<SchemaTypeHints, StoreError> {
        let route = self.routes.get(type_name).ok_or(StoreError::TypeNotFound)?;
        route
            .store
            .schema_type_hints(context, &route.native_type)
            .await
    }

    async fn reported_feature_count(
        &self,
        context: &QueryContext,
        mut query: Query,
    ) -> Result<Option<u64>, StoreError> {
        if context.cancellation.is_cancelled() {
            return Err(StoreError::Cancelled);
        }
        let route = self
            .routes
            .get(&query.type_name)
            .ok_or(StoreError::TypeNotFound)?;
        route.prepare_query(context, &mut query).await?;
        query.type_name.clone_from(&route.native_type);
        route.store.reported_feature_count(context, query).await
    }

    async fn metadata_feature_count(
        &self,
        context: &QueryContext,
        mut query: Query,
    ) -> Result<Option<u64>, StoreError> {
        if context.cancellation.is_cancelled() {
            return Err(StoreError::Cancelled);
        }
        let route = self
            .routes
            .get(&query.type_name)
            .ok_or(StoreError::TypeNotFound)?;
        route.prepare_query(context, &mut query).await?;
        query.type_name.clone_from(&route.native_type);
        route.store.metadata_feature_count(context, query).await
    }

    async fn native_extent(
        &self,
        context: &QueryContext,
        type_name: &str,
    ) -> Result<Option<Envelope>, StoreError> {
        let route = self.routes.get(type_name).ok_or(StoreError::TypeNotFound)?;
        route.store.native_extent(context, &route.native_type).await
    }

    async fn query(
        &self,
        context: &QueryContext,
        mut query: Query,
    ) -> Result<FeatureStream, StoreError> {
        let route = self
            .routes
            .get(&query.type_name)
            .ok_or(StoreError::TypeNotFound)?;
        route.prepare_query(context, &mut query).await?;
        let properties = route
            .hide_identifiers
            .then(|| query.properties.clone().unwrap_or_default());
        query.type_name.clone_from(&route.native_type);
        let stream = route.store.query(context, query).await?;
        Ok(route_visibility::project_stream(stream, properties))
    }

    async fn join(
        &self,
        context: &QueryContext,
        mut query: JoinQuery,
    ) -> Result<JoinStream, StoreError> {
        let public_projections = self.prepare_visible_join(context, &mut query).await?;
        let mut backend: Option<&Arc<dyn VectorStore>> = None;
        let mut public_types = BTreeMap::<String, String>::new();
        for source in &mut query.sources {
            let route = self
                .routes
                .get(&source.type_name)
                .ok_or(StoreError::TypeNotFound)?;
            if backend.is_some_and(|backend| !Arc::ptr_eq(backend, &route.store)) {
                return Err(StoreError::UnsupportedCapability(Capability::StandardJoins));
            }
            backend = Some(&route.store);
            public_types.insert(source.alias.clone(), source.type_name.clone());
            source.type_name.clone_from(&route.native_type);
        }
        let backend = backend.ok_or(StoreError::InvalidQuery)?;
        let stream = backend.join(context, query).await?;
        Ok(Box::pin(stream.map(move |result| {
            let mut tuple = result?;
            for member in &mut tuple.members {
                if let Some(properties) = public_projections.get(&member.source) {
                    member
                        .feature
                        .values
                        .retain(|name, _| properties.contains(name));
                }
                member.type_name = public_types
                    .get(&member.source)
                    .cloned()
                    .ok_or(StoreError::InvalidFeature)?;
            }
            Ok(tuple)
        })))
    }

    async fn begin(
        &self,
        context: &QueryContext,
        mode: TransactionMode,
    ) -> Result<Box<dyn Transaction>, StoreError> {
        let backend = self
            .transaction_backend
            .as_ref()
            .ok_or(StoreError::TransactionFailed)?;
        let public_schemas =
            Self::visibility_schemas(context, &self.routes.iter().collect::<Vec<_>>()).await?;
        let inner = backend.begin(context, mode).await?;
        Ok(Box::new(RoutedTransaction {
            routes: self
                .routes
                .iter()
                .map(|(public, route)| (public.clone(), route.native_type.clone()))
                .collect(),
            inner,
            public_schemas,
        }))
    }
}

struct RoutedTransaction {
    routes: BTreeMap<String, String>,
    inner: Box<dyn Transaction>,
    public_schemas: BTreeMap<String, FeatureType>,
}

impl RoutedTransaction {
    fn native_query(&self, mut query: Query) -> Result<Query, StoreError> {
        if let Some(schema) = self.public_schemas.get(&query.type_name) {
            query.validate(schema)?;
        }
        let native_type = self
            .routes
            .get(&query.type_name)
            .ok_or(StoreError::TypeNotFound)?;
        query.type_name.clone_from(native_type);
        Ok(query)
    }
}

#[async_trait]
impl Transaction for RoutedTransaction {
    async fn edit_recovery(
        &mut self,
        command: &EditRecoveryCommand,
    ) -> Result<EditRecoveryState, StoreError> {
        self.inner.edit_recovery(command).await
    }

    async fn edit_generation(&mut self, expected: &str) -> Result<(), StoreError> {
        self.inner.edit_generation(expected).await
    }
    async fn edit_receipt(&mut self, key: &str) -> Result<Option<EditReceipt>, StoreError> {
        self.inner.edit_receipt(key).await
    }
    async fn claim_edit(&mut self, intent: &EditIntent) -> Result<Option<EditReceipt>, StoreError> {
        self.inner.claim_edit(intent).await
    }
    async fn record_edit(&mut self, intent: &EditIntent, result: &str) -> Result<(), StoreError> {
        self.inner.record_edit(intent, result).await
    }

    async fn query(
        &mut self,
        context: &QueryContext,
        mut query: Query,
    ) -> Result<FeatureStream, StoreError> {
        let hidden = self.public_schemas.contains_key(&query.type_name);
        if let Some(schema) = self.public_schemas.get(&query.type_name) {
            route_visibility::prepare_query(schema, &mut query)?;
        }
        let query = self.native_query(query)?;
        let properties = hidden.then(|| query.properties.clone().unwrap_or_default());
        let stream = self.inner.query(context, query).await?;
        Ok(route_visibility::project_stream(stream, properties))
    }

    async fn insert(
        &mut self,
        context: &QueryContext,
        type_name: &str,
        features: Vec<Feature>,
    ) -> Result<Vec<String>, StoreError> {
        if let Some(schema) = self.public_schemas.get(type_name) {
            for feature in &features {
                feature.validate_insert(schema, tastegeo_geometry::GeometryLimits::default())?;
            }
        }
        let native_type = self.routes.get(type_name).ok_or(StoreError::TypeNotFound)?;
        self.inner.insert(context, native_type, features).await
    }

    async fn update(
        &mut self,
        context: &QueryContext,
        query: Query,
        values: BTreeMap<String, Value>,
    ) -> Result<u64, StoreError> {
        if let Some(schema) = self.public_schemas.get(&query.type_name)
            && values.keys().any(|name| {
                !schema
                    .attributes
                    .iter()
                    .any(|attribute| attribute.name == *name)
            })
        {
            return Err(StoreError::InvalidFeature);
        }
        let query = self.native_query(query)?;
        self.inner.update(context, query, values).await
    }

    async fn delete(&mut self, context: &QueryContext, query: Query) -> Result<u64, StoreError> {
        let query = self.native_query(query)?;
        self.inner.delete(context, query).await
    }

    async fn commit(self: Box<Self>) -> Result<(), StoreError> {
        self.inner.commit().await
    }

    async fn rollback(self: Box<Self>) -> Result<(), StoreError> {
        self.inner.rollback().await
    }
}

#[async_trait]
#[expect(
    clippy::double_must_use,
    reason = "async-trait generates must_use on boxed Future methods"
)]
pub trait RasterStore: Send + Sync {
    /// Axis-aligned grid shortcuts must not be used for a rotated source grid.
    fn axis_aligned_grid(&self, _coverage_name: &str) -> bool {
        true
    }
    /// Bounding rectangle of the actual source cell at a world position.
    fn native_cell_bounds(&self, _coverage_name: &str, _x: f64, _y: f64) -> Option<Envelope> {
        None
    }
    /// Native indexed TIFF colors; samples remain original indices for value queries.
    fn indexed_palette(&self, _coverage_name: &str) -> Option<Vec<[u8; 4]>> {
        None
    }
    /// Embedded reduced image dimensions, coarsest selection remains a reader policy.
    /// Empty means the reader exposes only the original grid.
    async fn coverage_overviews(
        &self,
        _context: &QueryContext,
        _name: &str,
    ) -> Result<Vec<[u32; 2]>, StoreError> {
        Ok(Vec::new())
    }
    /// Opaque coverage mask synthesized by an RGB image mosaic for valid samples.
    fn generated_alpha_band(&self, _coverage_name: &str) -> Option<String> {
        None
    }
    fn capabilities(&self) -> Capabilities;

    /// The time and elevation dimensions of a coverage (an indexed mosaic); none by default.
    async fn coverage_dimensions(
        &self,
        _context: &QueryContext,
        _name: &str,
    ) -> Result<Vec<RasterDimension>, StoreError> {
        Ok(Vec::new())
    }

    async fn coverage_types(
        &self,
        context: &QueryContext,
    ) -> Result<Vec<CoverageSchema>, StoreError>;

    async fn coverage_schema(
        &self,
        context: &QueryContext,
        name: &str,
    ) -> Result<CoverageSchema, StoreError>;

    async fn query_raster(
        &self,
        context: &QueryContext,
        query: RasterQuery,
    ) -> Result<RasterStream, StoreError>;

    async fn query_feature_info(
        &self,
        _context: &QueryContext,
        _query: RasterFeatureInfoQuery,
    ) -> Result<Vec<u8>, StoreError> {
        Err(StoreError::UnsupportedCapability(
            Capability::RasterFeatureInfo,
        ))
    }

    async fn query_feature_info_batch(
        &self,
        context: &QueryContext,
        mut queries: Vec<RasterFeatureInfoQuery>,
    ) -> Result<Vec<u8>, StoreError> {
        if queries.len() != 1 {
            return Err(StoreError::UnsupportedCapability(
                Capability::RasterFeatureInfo,
            ));
        }
        let query = queries.pop().ok_or(StoreError::InvalidQuery)?;
        self.query_feature_info(context, query).await
    }
}

#[derive(Clone)]
struct RasterRoute {
    native_coverage: String,
    store: Arc<dyn RasterStore>,
}

/// Routes public catalog coverage names to bounded raster backends.
/// A WMS-style raster dimension: its values (ISO 8601 instants for `time`, numbers for
/// `elevation`) and the value used when a request names none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RasterDimension {
    pub name: String,
    pub units: String,
    pub unit_symbol: Option<String>,
    pub default_value: String,
    pub values: Vec<String>,
}

#[derive(Clone, Default)]
pub struct RoutedRasterStore {
    routes: BTreeMap<String, RasterRoute>,
}

impl RoutedRasterStore {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds one unique public-to-native coverage route.
    ///
    /// # Errors
    ///
    /// Rejects empty, duplicate, or path-like names.
    pub fn add_route(
        &mut self,
        public_coverage: impl Into<String>,
        native_coverage: impl Into<String>,
        store: Arc<dyn RasterStore>,
    ) -> Result<(), StoreError> {
        let public_coverage = public_coverage.into();
        let native_coverage = native_coverage.into();
        if !safe_type_name(&public_coverage)
            || !safe_type_name(&native_coverage)
            || self.routes.contains_key(&public_coverage)
        {
            return Err(StoreError::InvalidQuery);
        }
        self.routes.insert(
            public_coverage,
            RasterRoute {
                native_coverage,
                store,
            },
        );
        Ok(())
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.routes.is_empty()
    }
}

#[async_trait]
impl RasterStore for RoutedRasterStore {
    fn axis_aligned_grid(&self, name: &str) -> bool {
        self.routes
            .get(name)
            .is_none_or(|r| r.store.axis_aligned_grid(&r.native_coverage))
    }
    fn native_cell_bounds(&self, name: &str, x: f64, y: f64) -> Option<Envelope> {
        let r = self.routes.get(name)?;
        r.store.native_cell_bounds(&r.native_coverage, x, y)
    }
    fn indexed_palette(&self, name: &str) -> Option<Vec<[u8; 4]>> {
        let route = self.routes.get(name)?;
        route.store.indexed_palette(&route.native_coverage)
    }
    fn generated_alpha_band(&self, coverage_name: &str) -> Option<String> {
        let route = self.routes.get(coverage_name)?;
        route.store.generated_alpha_band(&route.native_coverage)
    }
    fn capabilities(&self) -> Capabilities {
        let shared = shared_capabilities(self.routes.values().map(|route| &route.store), |s| {
            s.capabilities()
        });
        Capabilities::new(shared)
    }

    async fn coverage_types(
        &self,
        context: &QueryContext,
    ) -> Result<Vec<CoverageSchema>, StoreError> {
        let mut schemas = Vec::with_capacity(self.routes.len());
        for (public_name, route) in &self.routes {
            let mut schema = route
                .store
                .coverage_schema(context, &route.native_coverage)
                .await?;
            schema.name.clone_from(public_name);
            schemas.push(schema);
        }
        Ok(schemas)
    }

    async fn coverage_schema(
        &self,
        context: &QueryContext,
        name: &str,
    ) -> Result<CoverageSchema, StoreError> {
        let route = self.routes.get(name).ok_or(StoreError::TypeNotFound)?;
        let mut schema = route
            .store
            .coverage_schema(context, &route.native_coverage)
            .await?;
        name.clone_into(&mut schema.name);
        Ok(schema)
    }

    async fn coverage_dimensions(
        &self,
        context: &QueryContext,
        name: &str,
    ) -> Result<Vec<RasterDimension>, StoreError> {
        let route = self.routes.get(name).ok_or(StoreError::TypeNotFound)?;
        route
            .store
            .coverage_dimensions(context, &route.native_coverage)
            .await
    }

    async fn coverage_overviews(
        &self,
        context: &QueryContext,
        name: &str,
    ) -> Result<Vec<[u32; 2]>, StoreError> {
        let route = self.routes.get(name).ok_or(StoreError::TypeNotFound)?;
        route
            .store
            .coverage_overviews(context, &route.native_coverage)
            .await
    }

    async fn query_raster(
        &self,
        context: &QueryContext,
        mut query: RasterQuery,
    ) -> Result<RasterStream, StoreError> {
        let route = self
            .routes
            .get(&query.coverage_name)
            .ok_or(StoreError::TypeNotFound)?;
        query.coverage_name.clone_from(&route.native_coverage);
        route.store.query_raster(context, query).await
    }

    async fn query_feature_info(
        &self,
        context: &QueryContext,
        mut query: RasterFeatureInfoQuery,
    ) -> Result<Vec<u8>, StoreError> {
        let route = self
            .routes
            .get(&query.coverage_name)
            .ok_or(StoreError::TypeNotFound)?;
        query.coverage_name.clone_from(&route.native_coverage);
        route.store.query_feature_info(context, query).await
    }

    async fn query_feature_info_batch(
        &self,
        context: &QueryContext,
        mut queries: Vec<RasterFeatureInfoQuery>,
    ) -> Result<Vec<u8>, StoreError> {
        if queries.is_empty() {
            return Err(StoreError::InvalidQuery);
        }
        let mut backend: Option<Arc<dyn RasterStore>> = None;
        for query in &mut queries {
            let route = self
                .routes
                .get(&query.coverage_name)
                .ok_or(StoreError::TypeNotFound)?;
            if backend
                .as_ref()
                .is_some_and(|store| !Arc::ptr_eq(store, &route.store))
            {
                return Err(StoreError::UnsupportedCapability(
                    Capability::RasterFeatureInfo,
                ));
            }
            query.coverage_name.clone_from(&route.native_coverage);
            backend.get_or_insert_with(|| Arc::clone(&route.store));
        }
        let backend = backend.ok_or(StoreError::InvalidQuery)?;
        backend.query_feature_info_batch(context, queries).await
    }
}

/// Authenticated identity and content fingerprint for a recoverable edit.
#[derive(Clone, Debug)]
pub struct EditIntent {
    pub generation: String,
    pub key: String,
    pub scope: String,
    pub digest: String,
}

/// Durable database maintenance state with a compare-and-swap revision.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EditRecoveryState {
    pub generation: String,
    pub phase: String,
    pub revision: String,
    pub manifest: Option<String>,
    pub manifest_digest: Option<String>,
    pub observed_manifest: Option<String>,
    pub check: Option<String>,
    pub recovery_set: Option<String>,
    pub restore_confirmed: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EditRecoveryCommand {
    pub next_revision: String,
    pub action: String,
    pub revision: String,
    pub generation: String,
    pub actor: String,
    pub external_generation: String,
    pub expected_manifest: String,
    pub recovery_set: String,
    /// Trusted operator setting outside the restored database.
    pub trusted_set_digest: String,
    pub observed_backup_digest: String,
    pub restore_completed: bool,
    /// Server-derived catalog only; never accepted from HTTP headers.
    pub catalog: String,
    pub required_targets: Vec<(String, String)>,
    pub catalog_error: Option<String>,
}

/// Private result stored alongside feature writes. Scope is never returned to a client.
#[derive(Clone, Debug)]
pub struct EditReceipt {
    pub scope: String,
    pub digest: String,
    pub result: String,
}

#[async_trait]
#[expect(
    clippy::double_must_use,
    reason = "async-trait generates must_use on boxed Future methods"
)]
pub trait Transaction: Send {
    /// Validates the operator-installed recovery fence in this transaction.
    async fn edit_recovery(
        &mut self,
        _command: &EditRecoveryCommand,
    ) -> Result<EditRecoveryState, StoreError> {
        Err(StoreError::TransactionFailed)
    }
    async fn edit_generation(&mut self, _expected: &str) -> Result<(), StoreError> {
        Err(StoreError::TransactionFailed)
    }
    /// Reads a committed result without acquiring a mutation claim.
    async fn edit_receipt(&mut self, _key: &str) -> Result<Option<EditReceipt>, StoreError> {
        Err(StoreError::TransactionFailed)
    }
    /// Serializes one key until commit or rollback and reads its prior receipt.
    async fn claim_edit(
        &mut self,
        _intent: &EditIntent,
    ) -> Result<Option<EditReceipt>, StoreError> {
        Err(StoreError::TransactionFailed)
    }
    /// Stages a result in the same transaction as feature writes.
    async fn record_edit(&mut self, _intent: &EditIntent, _result: &str) -> Result<(), StoreError> {
        Err(StoreError::TransactionFailed)
    }

    async fn query(
        &mut self,
        context: &QueryContext,
        query: Query,
    ) -> Result<FeatureStream, StoreError>;

    async fn insert(
        &mut self,
        context: &QueryContext,
        type_name: &str,
        features: Vec<Feature>,
    ) -> Result<Vec<String>, StoreError>;

    async fn update(
        &mut self,
        context: &QueryContext,
        query: Query,
        values: BTreeMap<String, Value>,
    ) -> Result<u64, StoreError>;

    async fn delete(&mut self, context: &QueryContext, query: Query) -> Result<u64, StoreError>;

    async fn commit(self: Box<Self>) -> Result<(), StoreError>;

    async fn rollback(self: Box<Self>) -> Result<(), StoreError>;
}

#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum StoreError {
    #[error("data-store schema is invalid")]
    InvalidSchema,
    #[error("data-store capability is unsupported: {0:?}")]
    UnsupportedCapability(Capability),
    #[error("requested feature type was not found")]
    TypeNotFound,
    #[error("data-store query is invalid")]
    InvalidQuery,
    #[error("feature does not conform to the data-store schema")]
    InvalidFeature,
    #[error("data-store operation was cancelled")]
    Cancelled,
    #[error("feature output exceeds the configured limit")]
    FeatureLimitExceeded,
    #[error("feature scan exceeds the configured limit")]
    ScanLimitExceeded,
    #[error("raster output exceeds the configured pixel limit")]
    RasterLimitExceeded,
    #[error("raster chunk is inconsistent with the requested window")]
    InvalidRasterChunk,
    #[error("data-store transaction failed")]
    TransactionFailed,
    #[error("data-store transaction conflicted and may be retried")]
    TransactionConflict,
    #[error("data-store backend failed")]
    Backend,
    /// The database is away for now. Nothing was changed, so the request can be sent again.
    #[error("data store is unavailable for now")]
    Unavailable,
    #[error("data-store index references an unavailable feature record")]
    UnavailableFeatureRecord,
}

#[cfg(test)]
mod tests {
    mod reported_count_profiles {
        include!("reported_count_tests.rs");
    }
    use std::sync::{Arc, Mutex};

    use futures_util::{StreamExt, TryStreamExt, stream};

    use super::*;

    #[test]
    fn a_store_behind_many_layers_is_asked_for_its_capabilities_once() {
        let (one, two) = (Arc::new(1_u8), Arc::new(2_u8));
        let asked = std::cell::Cell::new(0);
        let shared = shared_capabilities([&one, &one, &two, &one, &two].into_iter(), |store| {
            asked.set(asked.get() + 1);
            if *store == 1 {
                Capabilities::new([Capability::Streaming, Capability::Transactions])
            } else {
                Capabilities::new([Capability::Streaming, Capability::Insert])
            }
        });
        assert_eq!(asked.get(), 2);
        assert_eq!(shared, BTreeSet::from([Capability::Streaming]));
        assert!(shared_capabilities(std::iter::empty::<&Arc<u8>>(), |_| unreachable!()).is_empty());
    }

    #[test]
    fn like_reused_rows_preserve_empty_wildcard_and_escape_boundaries() {
        for (value, pattern, expected) in [
            ("", "", true),
            ("", "%", true),
            ("", "%_", false),
            ("abc", "%b%", true),
            ("abc", "%d%", false),
            ("abc", "a%%_", true),
            ("abc", "a%_d", false),
            ("a%b", r"a\%b", true),
            ("a_b", r"a\_b", true),
            ("a\\", "a\\", true),
            ("한글", "_글", true),
            ("İ", "_", true),
            ("İ", "__", false),
        ] {
            assert_eq!(
                sql_like_matches(value, pattern, true),
                expected,
                "{value:?} {pattern:?}"
            );
        }
        assert!(sql_like_matches("ABC", "a%c", false));
        // 소문자 변환으로 늘어난 Unicode 코드포인트도 기존 LIKE 의미를 유지한다.
        assert!(sql_like_matches("İ", "__", false));
        assert!(!sql_like_matches("İ", "_", false));
    }

    #[derive(Clone)]
    struct MockStore {
        schema: FeatureType,
        committed: Arc<Mutex<Vec<Feature>>>,
    }

    #[async_trait]
    impl VectorStore for MockStore {
        fn capabilities(&self) -> Capabilities {
            Capabilities::new([
                Capability::SchemaDiscovery,
                Capability::Streaming,
                Capability::Cancellation,
                Capability::Transactions,
                Capability::Insert,
                Capability::Update,
                Capability::Delete,
            ])
        }

        async fn feature_types(
            &self,
            context: &QueryContext,
        ) -> Result<Vec<FeatureType>, StoreError> {
            cancelled(context)?;
            Ok(vec![self.schema.clone()])
        }

        async fn schema(
            &self,
            context: &QueryContext,
            type_name: &str,
        ) -> Result<FeatureType, StoreError> {
            cancelled(context)?;
            if type_name == self.schema.name {
                Ok(self.schema.clone())
            } else {
                Err(StoreError::TypeNotFound)
            }
        }

        async fn query(
            &self,
            context: &QueryContext,
            query: Query,
        ) -> Result<FeatureStream, StoreError> {
            cancelled(context)?;
            query.validate(&self.schema)?;
            let features = self.committed.lock().unwrap().clone();
            Ok(Box::pin(stream::iter(features.into_iter().map(Ok))))
        }

        async fn begin(
            &self,
            context: &QueryContext,
            mode: TransactionMode,
        ) -> Result<Box<dyn Transaction>, StoreError> {
            cancelled(context)?;
            Ok(Box::new(MockTransaction {
                schema: self.schema.clone(),
                committed: Arc::clone(&self.committed),
                staged: self.committed.lock().unwrap().clone(),
                mode,
            }))
        }
    }

    #[derive(Clone)]
    struct JoinMockStore {
        schemas: BTreeMap<String, FeatureType>,
        tuple: JoinedFeature,
    }

    #[async_trait]
    impl VectorStore for JoinMockStore {
        fn capabilities(&self) -> Capabilities {
            Capabilities::new([
                Capability::SchemaDiscovery,
                Capability::Streaming,
                Capability::StandardJoins,
            ])
        }

        async fn feature_types(
            &self,
            context: &QueryContext,
        ) -> Result<Vec<FeatureType>, StoreError> {
            cancelled(context)?;
            Ok(self.schemas.values().cloned().collect())
        }

        async fn schema(
            &self,
            context: &QueryContext,
            type_name: &str,
        ) -> Result<FeatureType, StoreError> {
            cancelled(context)?;
            self.schemas
                .get(type_name)
                .cloned()
                .ok_or(StoreError::TypeNotFound)
        }

        async fn query(
            &self,
            _context: &QueryContext,
            _query: Query,
        ) -> Result<FeatureStream, StoreError> {
            Err(StoreError::UnsupportedCapability(Capability::Filter))
        }

        async fn join(
            &self,
            context: &QueryContext,
            query: JoinQuery,
        ) -> Result<JoinStream, StoreError> {
            cancelled(context)?;
            let schemas = query
                .sources
                .iter()
                .map(|source| {
                    self.schemas
                        .get(&source.type_name)
                        .cloned()
                        .ok_or(StoreError::TypeNotFound)
                })
                .collect::<Result<Vec<_>, _>>()?;
            query.validate(&schemas)?;
            Ok(Box::pin(stream::iter([Ok(self.tuple.clone())])))
        }

        async fn begin(
            &self,
            _context: &QueryContext,
            _mode: TransactionMode,
        ) -> Result<Box<dyn Transaction>, StoreError> {
            Err(StoreError::TransactionFailed)
        }
    }

    struct MockTransaction {
        schema: FeatureType,
        committed: Arc<Mutex<Vec<Feature>>>,
        staged: Vec<Feature>,
        mode: TransactionMode,
    }

    #[async_trait]
    impl Transaction for MockTransaction {
        async fn query(
            &mut self,
            context: &QueryContext,
            query: Query,
        ) -> Result<FeatureStream, StoreError> {
            cancelled(context)?;
            query.validate(&self.schema)?;
            Ok(Box::pin(stream::iter(
                self.staged.clone().into_iter().map(Ok),
            )))
        }

        async fn insert(
            &mut self,
            context: &QueryContext,
            type_name: &str,
            features: Vec<Feature>,
        ) -> Result<Vec<String>, StoreError> {
            cancelled(context)?;
            self.require_write()?;
            if type_name != self.schema.name {
                return Err(StoreError::TypeNotFound);
            }
            for feature in &features {
                feature.validate(&self.schema, tastegeo_geometry::GeometryLimits::default())?;
            }
            let ids = features.iter().map(|feature| feature.id.clone()).collect();
            self.staged.extend(features);
            Ok(ids)
        }

        async fn update(
            &mut self,
            context: &QueryContext,
            query: Query,
            values: BTreeMap<String, Value>,
        ) -> Result<u64, StoreError> {
            cancelled(context)?;
            self.require_write()?;
            query.validate(&self.schema)?;
            for feature in &mut self.staged {
                feature.values.extend(values.clone());
            }
            u64::try_from(self.staged.len()).map_err(|_| StoreError::TransactionFailed)
        }

        async fn delete(
            &mut self,
            context: &QueryContext,
            query: Query,
        ) -> Result<u64, StoreError> {
            cancelled(context)?;
            self.require_write()?;
            query.validate(&self.schema)?;
            let count =
                u64::try_from(self.staged.len()).map_err(|_| StoreError::TransactionFailed)?;
            self.staged.clear();
            Ok(count)
        }

        async fn commit(self: Box<Self>) -> Result<(), StoreError> {
            *self.committed.lock().unwrap() = self.staged;
            Ok(())
        }

        async fn rollback(self: Box<Self>) -> Result<(), StoreError> {
            Ok(())
        }
    }

    impl MockTransaction {
        fn require_write(&self) -> Result<(), StoreError> {
            if self.mode == TransactionMode::ReadWrite {
                Ok(())
            } else {
                Err(StoreError::UnsupportedCapability(Capability::Transactions))
            }
        }
    }

    fn cancelled(context: &QueryContext) -> Result<(), StoreError> {
        if context.cancellation.is_cancelled() {
            Err(StoreError::Cancelled)
        } else {
            Ok(())
        }
    }

    fn feature(id: &str) -> Feature {
        Feature {
            id: id.to_owned(),
            values: BTreeMap::new(),
        }
    }

    fn query() -> Query {
        Query {
            type_name: "roads".to_owned(),
            properties: Some(vec!["name".to_owned()]),
            predicate: None,
            bbox: Some((Envelope::new(0.0, 0.0, 1.0, 1.0), CrsId::Epsg(4326))),
            sort: vec![SortBy {
                property: "name".to_owned(),
                direction: SortDirection::Ascending,
            }],
            offset: 1,
            limit: Some(10),
        }
    }

    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "scalar, spatial, temporal, graph and tuple invariants share one join contract fixture"
    )]
    fn join_contract_negotiates_validates_and_rejects_disconnected_products() {
        let joined_schema = |name: &str| FeatureType {
            name: name.to_owned(),
            attributes: vec![
                AttributeDescriptor {
                    name: "code".into(),
                    data_type: DataType::String,
                    nullable: false,
                    write_mode: AttributeWriteMode::Required,
                },
                AttributeDescriptor {
                    name: "observed".into(),
                    data_type: DataType::DateTime,
                    nullable: false,
                    write_mode: AttributeWriteMode::Required,
                },
                AttributeDescriptor {
                    name: "geom".into(),
                    data_type: DataType::Geometry,
                    nullable: false,
                    write_mode: AttributeWriteMode::Required,
                },
            ],
            geometry_attribute: Some("geom".into()),
            crs: Some(CrsId::Epsg(4326)),
        };
        let schemas = vec![joined_schema("roads"), joined_schema("lakes")];
        let property = |source: &str, property: &str| JoinProperty {
            source: source.to_owned(),
            property: property.to_owned(),
        };
        let sources = vec![
            JoinSource {
                type_name: "roads".into(),
                alias: "r".into(),
                properties: Some(vec!["code".into(), "geom".into()]),
            },
            JoinSource {
                type_name: "lakes".into(),
                alias: "l".into(),
                properties: None,
            },
        ];
        let query = JoinQuery {
            sources: sources.clone(),
            predicate: JoinPredicate::And(vec![
                JoinPredicate::Compare {
                    left: property("r", "code"),
                    operator: Comparison::Equal,
                    right: property("l", "code"),
                },
                JoinPredicate::Spatial {
                    left: property("r", "geom"),
                    relation: SpatialRelation::Intersects,
                    right: property("l", "geom"),
                },
                JoinPredicate::Temporal {
                    left: property("r", "observed"),
                    relation: TemporalRelation::Before,
                    right: property("l", "observed"),
                },
                JoinPredicate::CompareLiteral {
                    property: property("r", "code"),
                    operator: Comparison::Equal,
                    literal: Literal::String("A".into()),
                },
                JoinPredicate::SpatialLiteral {
                    property: property("l", "geom"),
                    relation: SpatialRelation::Intersects,
                    geometry: Geometry::Point(Some(tastegeo_geometry::Coordinate::xy(0.0, 0.0))),
                    crs: CrsId::Epsg(4326),
                },
            ]),
            sort: vec![JoinSortBy {
                property: property("r", "code"),
                direction: SortDirection::Ascending,
            }],
            offset: 1,
            limit: Some(10),
        };
        query.validate(&schemas).unwrap();
        let required = query.required_capabilities();
        for capability in [
            Capability::StandardJoins,
            Capability::SpatialJoins,
            Capability::TemporalJoins,
            Capability::Projection,
            Capability::Sort,
            Capability::Paging,
            Capability::Streaming,
        ] {
            assert!(required.contains(&capability));
        }
        assert!(
            query
                .negotiate(&Capabilities::new(required.iter().copied()))
                .is_ok()
        );
        let mut incomplete = required.clone();
        incomplete.remove(&Capability::SpatialJoins);
        assert_eq!(
            query.negotiate(&Capabilities::new(incomplete)),
            Err(StoreError::UnsupportedCapability(Capability::SpatialJoins))
        );

        let disconnected = JoinQuery {
            predicate: JoinPredicate::Compare {
                left: property("r", "code"),
                operator: Comparison::Equal,
                right: property("r", "code"),
            },
            sort: Vec::new(),
            offset: 0,
            limit: None,
            sources,
        };
        assert_eq!(
            disconnected.validate(&schemas),
            Err(StoreError::InvalidQuery)
        );

        let tuple = JoinedFeature {
            members: vec![
                JoinedFeatureMember {
                    source: "r".into(),
                    type_name: "roads".into(),
                    feature: Feature {
                        id: "roads.1".into(),
                        values: BTreeMap::from([
                            ("code".into(), Value::String("A".into())),
                            (
                                "geom".into(),
                                Value::Geometry(Geometry::Point(Some(
                                    tastegeo_geometry::Coordinate::xy(0.0, 0.0),
                                ))),
                            ),
                        ]),
                    },
                },
                JoinedFeatureMember {
                    source: "l".into(),
                    type_name: "lakes".into(),
                    feature: Feature {
                        id: "lakes.2".into(),
                        values: BTreeMap::from([
                            ("code".into(), Value::String("A".into())),
                            (
                                "observed".into(),
                                Value::DateTime("2026-01-02T00:00:00Z".into()),
                            ),
                            (
                                "geom".into(),
                                Value::Geometry(Geometry::Point(Some(
                                    tastegeo_geometry::Coordinate::xy(0.0, 0.0),
                                ))),
                            ),
                        ]),
                    },
                },
            ],
        };
        tuple
            .validate(
                &query.sources,
                &schemas,
                tastegeo_geometry::GeometryLimits::default(),
            )
            .unwrap();
    }

    #[tokio::test]
    async fn routed_join_requires_one_backend_and_restores_public_member_types() {
        let schema = |name: &str| FeatureType {
            name: name.to_owned(),
            attributes: vec![AttributeDescriptor {
                name: "code".into(),
                data_type: DataType::String,
                nullable: false,
                write_mode: AttributeWriteMode::Required,
            }],
            geometry_attribute: None,
            crs: None,
        };
        let schemas = BTreeMap::from([
            ("native_roads".into(), schema("native_roads")),
            ("native_lakes".into(), schema("native_lakes")),
        ]);
        let tuple = JoinedFeature {
            members: vec![
                JoinedFeatureMember {
                    source: "r".into(),
                    type_name: "native_roads".into(),
                    feature: Feature {
                        id: "1".into(),
                        values: BTreeMap::from([("code".into(), Value::String("A".into()))]),
                    },
                },
                JoinedFeatureMember {
                    source: "l".into(),
                    type_name: "native_lakes".into(),
                    feature: Feature {
                        id: "2".into(),
                        values: BTreeMap::from([("code".into(), Value::String("A".into()))]),
                    },
                },
            ],
        };
        let backend: Arc<dyn VectorStore> = Arc::new(JoinMockStore {
            schemas: schemas.clone(),
            tuple: tuple.clone(),
        });
        let mut routed = RoutedVectorStore::new();
        routed
            .add_route("demo:roads", "native_roads", Arc::clone(&backend))
            .unwrap();
        routed
            .add_route("water:lakes", "native_lakes", Arc::clone(&backend))
            .unwrap();
        assert!(routed.capabilities().supports(Capability::StandardJoins));
        let query = JoinQuery {
            sources: vec![
                JoinSource {
                    type_name: "demo:roads".into(),
                    alias: "r".into(),
                    properties: None,
                },
                JoinSource {
                    type_name: "water:lakes".into(),
                    alias: "l".into(),
                    properties: None,
                },
            ],
            predicate: JoinPredicate::Compare {
                left: JoinProperty {
                    source: "r".into(),
                    property: "code".into(),
                },
                operator: Comparison::Equal,
                right: JoinProperty {
                    source: "l".into(),
                    property: "code".into(),
                },
            },
            sort: Vec::new(),
            offset: 0,
            limit: None,
        };
        let result = routed
            .join(&QueryContext::new("routed-join", 10), query.clone())
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(result[0].members[0].type_name, "demo:roads");
        assert_eq!(result[0].members[1].type_name, "water:lakes");

        let other: Arc<dyn VectorStore> = Arc::new(JoinMockStore { schemas, tuple });
        let mut split = RoutedVectorStore::new();
        split
            .add_route("demo:roads", "native_roads", backend)
            .unwrap();
        split
            .add_route("water:lakes", "native_lakes", other)
            .unwrap();
        assert!(!split.capabilities().supports(Capability::StandardJoins));
        assert!(matches!(
            split
                .join(&QueryContext::new("split-join", 10), query)
                .await,
            Err(StoreError::UnsupportedCapability(Capability::StandardJoins))
        ));
    }

    #[tokio::test]
    async fn routed_store_aliases_types_and_gates_shared_backend_transactions() {
        let native_schema = FeatureType {
            name: "native_roads".into(),
            attributes: vec![
                AttributeDescriptor {
                    name: "name".into(),
                    data_type: DataType::String,
                    nullable: false,
                    write_mode: AttributeWriteMode::Required,
                },
                AttributeDescriptor {
                    name: "geom".into(),
                    data_type: DataType::Geometry,
                    nullable: true,
                    write_mode: AttributeWriteMode::Required,
                },
            ],
            geometry_attribute: Some("geom".into()),
            crs: Some(CrsId::Epsg(4326)),
        };
        let backend: Arc<dyn VectorStore> = Arc::new(MockStore {
            schema: native_schema,
            committed: Arc::new(Mutex::new(Vec::new())),
        });
        let mut routed = RoutedVectorStore::new();
        routed
            .add_route("demo:roads", "native_roads", Arc::clone(&backend))
            .unwrap();
        let context = QueryContext::new("route", 100);
        let schema = routed.schema(&context, "demo:roads").await.unwrap();
        assert_eq!(schema.name, "demo:roads");
        let mut routed_query = query();
        routed_query.type_name = "demo:roads".into();
        assert!(routed.query(&context, routed_query).await.is_ok());
        assert!(!routed.capabilities().supports(Capability::Transactions));
        assert!(matches!(
            routed.begin(&context, TransactionMode::ReadOnly).await,
            Err(StoreError::TransactionFailed)
        ));
        assert!(routed.try_enable_shared_backend_transactions());
        assert!(routed.capabilities().supports(Capability::Transactions));
        let mut transaction = routed
            .begin(&context, TransactionMode::ReadOnly)
            .await
            .unwrap();
        let mut public_query = transaction_query();
        public_query.type_name = "demo:roads".to_owned();
        assert!(transaction.query(&context, public_query).await.is_ok());
        transaction.rollback().await.unwrap();
        routed
            .add_route("demo:roads_alias", "native_roads", backend)
            .unwrap();
        assert!(routed.try_enable_shared_backend_transactions());
        let mut transaction = routed
            .begin(&context, TransactionMode::ReadOnly)
            .await
            .unwrap();
        let mut alias_query = transaction_query();
        alias_query.type_name = "demo:roads_alias".to_owned();
        assert!(transaction.query(&context, alias_query).await.is_ok());
        transaction.rollback().await.unwrap();
        assert_eq!(
            routed.add_route(
                "demo:roads",
                "other",
                Arc::new(MockStore {
                    schema: schema.clone(),
                    committed: Arc::new(Mutex::new(Vec::new())),
                })
            ),
            Err(StoreError::InvalidQuery)
        );
        let mut second_schema = schema;
        second_schema.name = "native_rivers".to_owned();
        routed
            .add_route(
                "demo:rivers",
                "native_rivers",
                Arc::new(MockStore {
                    schema: second_schema,
                    committed: Arc::new(Mutex::new(Vec::new())),
                }),
            )
            .unwrap();
        assert!(!routed.try_enable_shared_backend_transactions());
        assert!(!routed.capabilities().supports(Capability::Transactions));
        assert!(matches!(
            routed.begin(&context, TransactionMode::ReadWrite).await,
            Err(StoreError::TransactionFailed)
        ));
    }

    fn targeted_mixed_store(first: &MockStore) -> RoutedVectorStore {
        let mut mixed = RoutedVectorStore::new();
        let backend: Arc<dyn VectorStore> = Arc::new(first.clone());
        mixed
            .add_route("qa:a", "roads", Arc::clone(&backend))
            .unwrap();
        mixed.add_route("qa:alias", "roads", backend).unwrap();
        mixed
            .add_route(
                "qa:readonly",
                "roads",
                Arc::new(JoinMockStore {
                    schemas: BTreeMap::from([("roads".into(), first.schema.clone())]),
                    tuple: JoinedFeature {
                        members: Vec::new(),
                    },
                }),
            )
            .unwrap();
        mixed
    }

    #[tokio::test]
    async fn targeted_transactions_isolate_routes_and_reject_distributed_or_ambiguous_control() {
        let first = mock_store();
        let second = mock_store();
        let mut mixed = targeted_mixed_store(&first);
        let context = QueryContext::new("targeted", 100);
        assert!(!mixed.capabilities().supports(Capability::Transactions));
        assert!(mixed.supports_targeted_transactions());
        assert!(
            mixed
                .begin_for_types(
                    &context,
                    TransactionMode::ReadWrite,
                    &["qa:readonly".into()]
                )
                .await
                .is_err()
        );
        mixed
            .begin_for_types(&context, TransactionMode::ReadOnly, &[])
            .await
            .unwrap()
            .rollback()
            .await
            .unwrap();
        let mut transaction = mixed
            .begin_for_types(
                &context,
                TransactionMode::ReadWrite,
                &["qa:a".into(), "qa:alias".into()],
            )
            .await
            .unwrap();
        let feature = Feature {
            id: "new".into(),
            values: BTreeMap::from([("name".into(), Value::String("new".into()))]),
        };
        transaction
            .insert(&context, "qa:alias", vec![feature.clone()])
            .await
            .unwrap();
        assert!(
            transaction
                .insert(&context, "qa:readonly", vec![feature.clone()])
                .await
                .is_err()
        );
        transaction.commit().await.unwrap();
        assert_eq!(first.committed.lock().unwrap().len(), 2);
        mixed
            .add_route("qa:b", "roads", Arc::new(second.clone()))
            .unwrap();
        assert!(
            mixed
                .begin_for_types(
                    &context,
                    TransactionMode::ReadWrite,
                    &["qa:a".into(), "qa:b".into()]
                )
                .await
                .is_err()
        );
        assert!(
            mixed
                .begin_for_types(&context, TransactionMode::ReadOnly, &[])
                .await
                .is_err()
        );
        let mut transaction = mixed
            .begin_for_types(&context, TransactionMode::ReadWrite, &["qa:b".into()])
            .await
            .unwrap();
        assert!(
            transaction
                .insert(&context, "qa:a", vec![feature.clone()])
                .await
                .is_err()
        );
        transaction
            .insert(&context, "qa:b", vec![feature])
            .await
            .unwrap();
        transaction.rollback().await.unwrap();
        assert_eq!(first.committed.lock().unwrap().len(), 2);
        assert_eq!(second.committed.lock().unwrap().len(), 1);
        verify_nested_targets(mixed, &context).await;
    }

    async fn verify_nested_targets(mixed: RoutedVectorStore, context: &QueryContext) {
        let inner: Arc<dyn VectorStore> = Arc::new(mixed);
        let mut nested = RoutedVectorStore::new();
        nested
            .add_route("out:a", "qa:a", Arc::clone(&inner))
            .unwrap();
        nested.add_route("out:b", "qa:b", inner).unwrap();
        nested
            .begin_for_types(context, TransactionMode::ReadOnly, &["out:b".into()])
            .await
            .unwrap()
            .rollback()
            .await
            .unwrap();
        assert!(
            nested
                .begin_for_types(
                    context,
                    TransactionMode::ReadWrite,
                    &["out:a".into(), "out:b".into()]
                )
                .await
                .is_err()
        );
    }

    fn transaction_query() -> Query {
        Query {
            type_name: "roads".to_owned(),
            properties: None,
            predicate: None,
            bbox: None,
            sort: Vec::new(),
            offset: 0,
            limit: None,
        }
    }

    fn mock_store() -> MockStore {
        MockStore {
            schema: FeatureType {
                name: "roads".to_owned(),
                attributes: vec![AttributeDescriptor {
                    name: "name".to_owned(),
                    data_type: DataType::String,
                    nullable: false,
                    write_mode: AttributeWriteMode::Required,
                }],
                geometry_attribute: None,
                crs: None,
            },
            committed: Arc::new(Mutex::new(vec![Feature {
                id: "roads.1".to_owned(),
                values: BTreeMap::from([("name".to_owned(), Value::String("first".to_owned()))]),
            }])),
        }
    }

    #[test]
    fn validates_geometry_schema_reference_and_duplicate_names() {
        let valid = FeatureType {
            name: "roads".to_owned(),
            attributes: vec![AttributeDescriptor {
                name: "geom".to_owned(),
                data_type: DataType::Geometry,
                nullable: false,
                write_mode: AttributeWriteMode::Required,
            }],
            geometry_attribute: Some("geom".to_owned()),
            crs: Some(CrsId::Epsg(4326)),
        };
        assert_eq!(valid.validate(), Ok(()));
        let mut invalid = valid;
        invalid.geometry_attribute = Some("missing".to_owned());
        assert_eq!(invalid.validate(), Err(StoreError::InvalidSchema));
    }

    #[test]
    fn query_negotiation_reports_missing_capability() {
        let capabilities = Capabilities::new([
            Capability::Streaming,
            Capability::Projection,
            Capability::Bbox,
            Capability::Paging,
        ]);
        assert_eq!(
            query().negotiate(&capabilities),
            Err(StoreError::UnsupportedCapability(Capability::Sort))
        );
    }

    #[test]
    fn query_and_feature_validation_reject_unknown_or_mistyped_values() {
        let schema = FeatureType {
            name: "roads".to_owned(),
            attributes: vec![
                AttributeDescriptor {
                    name: "name".to_owned(),
                    data_type: DataType::String,
                    nullable: false,
                    write_mode: AttributeWriteMode::Required,
                },
                AttributeDescriptor {
                    name: "geom".to_owned(),
                    data_type: DataType::Geometry,
                    nullable: true,
                    write_mode: AttributeWriteMode::Required,
                },
            ],
            geometry_attribute: Some("geom".to_owned()),
            crs: Some(CrsId::Epsg(4326)),
        };
        assert_eq!(query().validate(&schema), Ok(()));
        let mut invalid_query = query();
        invalid_query.properties = Some(vec!["missing".to_owned()]);
        assert_eq!(
            invalid_query.validate(&schema),
            Err(StoreError::InvalidQuery)
        );

        let mut invalid_bbox = query();
        invalid_bbox.bbox = Some((Envelope::new(2.0, 0.0, 1.0, 1.0), CrsId::Epsg(4326)));
        assert_eq!(
            invalid_bbox.validate(&schema),
            Err(StoreError::InvalidQuery)
        );

        let mut invalid_predicate = query();
        invalid_predicate.predicate = Some(Predicate::Compare {
            property: "name".to_owned(),
            operator: Comparison::Equal,
            literal: Literal::Float64(f64::NAN),
        });
        assert_eq!(
            invalid_predicate.validate(&schema),
            Err(StoreError::InvalidQuery)
        );

        let valid = Feature {
            id: "roads.1".to_owned(),
            values: BTreeMap::from([
                ("name".to_owned(), Value::String("Main".to_owned())),
                ("geom".to_owned(), Value::Null),
            ]),
        };
        assert_eq!(
            valid.validate(&schema, tastegeo_geometry::GeometryLimits::default()),
            Ok(())
        );
        let invalid = Feature {
            id: "roads.2".to_owned(),
            values: BTreeMap::from([("name".to_owned(), Value::Int64(1))]),
        };
        assert_eq!(
            invalid.validate(&schema, tastegeo_geometry::GeometryLimits::default()),
            Err(StoreError::InvalidFeature)
        );
        let invalid_topology = Feature {
            id: "roads.3".to_owned(),
            values: BTreeMap::from([
                ("name".to_owned(), Value::String("Bow tie".to_owned())),
                (
                    "geom".to_owned(),
                    Value::Geometry(tastegeo_geometry::Geometry::Polygon(vec![vec![
                        tastegeo_geometry::Coordinate::xy(0.0, 0.0),
                        tastegeo_geometry::Coordinate::xy(1.0, 1.0),
                        tastegeo_geometry::Coordinate::xy(0.0, 1.0),
                        tastegeo_geometry::Coordinate::xy(1.0, 0.0),
                        tastegeo_geometry::Coordinate::xy(0.0, 0.0),
                    ]])),
                ),
            ]),
        };
        assert_eq!(
            invalid_topology.validate(&schema, tastegeo_geometry::GeometryLimits::default()),
            Err(StoreError::InvalidFeature)
        );
        assert_eq!(
            invalid_topology
                .validate_structure(&schema, tastegeo_geometry::GeometryLimits::default()),
            Ok(())
        );
    }

    #[test]
    fn float_comparison_accepts_only_exact_integer_literals() {
        let schema = FeatureType {
            name: "samples".to_owned(),
            attributes: vec![AttributeDescriptor {
                name: "value".to_owned(),
                data_type: DataType::Float64,
                nullable: false,
                write_mode: AttributeWriteMode::Required,
            }],
            geometry_attribute: None,
            crs: None,
        };
        let predicate = Predicate::Compare {
            property: "value".to_owned(),
            operator: Comparison::Equal,
            literal: Literal::Int64(2),
        };
        let query = Query {
            type_name: "samples".to_owned(),
            properties: None,
            predicate: Some(predicate.clone()),
            bbox: None,
            sort: Vec::new(),
            offset: 0,
            limit: None,
        };
        assert_eq!(query.validate(&schema), Ok(()));
        let feature = Feature {
            id: "samples.1".to_owned(),
            values: BTreeMap::from([("value".to_owned(), Value::Float64(2.0))]),
        };
        assert_eq!(evaluate_predicate(&predicate, &feature, &schema), Ok(true));

        let mut inexact = query;
        inexact.predicate = Some(Predicate::Compare {
            property: "value".to_owned(),
            operator: Comparison::Equal,
            literal: Literal::Int64(9_007_199_254_740_993),
        });
        assert_eq!(inexact.validate(&schema), Err(StoreError::InvalidQuery));
    }

    #[test]
    fn date_comparison_accepts_xsd_timezone_lexical_forms() {
        let schema = FeatureType {
            name: "events".to_owned(),
            attributes: vec![AttributeDescriptor {
                name: "event_date".to_owned(),
                data_type: DataType::Date,
                nullable: false,
                write_mode: AttributeWriteMode::Required,
            }],
            geometry_attribute: None,
            crs: None,
        };
        let feature = Feature {
            id: "events.1".to_owned(),
            values: BTreeMap::from([(
                "event_date".to_owned(),
                Value::Date("2002-12-03".to_owned()),
            )]),
        };
        for lexical in ["2002-12-02Z", "2002-12-02+09:00", "2002-12-02-05:30"] {
            let predicate = Predicate::Compare {
                property: "event_date".to_owned(),
                operator: Comparison::Greater,
                literal: Literal::String(lexical.to_owned()),
            };
            assert_eq!(
                evaluate_predicate(&predicate, &feature, &schema),
                Ok(true),
                "valid xsd:date lexical form: {lexical}"
            );
        }
        for invalid in [
            "2002-12-02+14:01",
            "2002-12-02+15:00",
            "2002-12-02+0900",
            "2002-12-02junk",
        ] {
            assert!(!is_valid_date_literal(invalid), "invalid form: {invalid}");
        }
    }

    #[tokio::test]
    async fn bounded_stream_stops_at_limit_and_then_terminates() {
        let context = QueryContext::new("request-1", 1);
        let inner: FeatureStream =
            Box::pin(stream::iter(vec![Ok(feature("one")), Ok(feature("two"))]));
        let mut bounded = BoundedFeatureStream::new(inner, &context);
        assert_eq!(bounded.next().await, Some(Ok(feature("one"))));
        assert_eq!(
            bounded.next().await,
            Some(Err(StoreError::FeatureLimitExceeded))
        );
        assert_eq!(bounded.next().await, None);
    }

    #[tokio::test]
    async fn million_feature_lazy_stream_terminates_at_bound_without_materializing_input() {
        let context = QueryContext::new("large-stream", 10_000);
        let inner: FeatureStream = Box::pin(stream::iter((0_u64..1_000_000).map(|index| {
            Ok(Feature {
                id: index.to_string(),
                values: BTreeMap::new(),
            })
        })));
        let mut bounded = BoundedFeatureStream::new(inner, &context);
        let mut delivered = 0_u64;
        while let Some(item) = bounded.next().await {
            match item {
                Ok(_) => delivered += 1,
                Err(error) => {
                    assert_eq!(error, StoreError::FeatureLimitExceeded);
                    break;
                }
            }
        }
        assert_eq!(delivered, 10_000);
        assert!(bounded.next().await.is_none());
    }

    fn raster_schema() -> CoverageSchema {
        CoverageSchema {
            name: "elevation".to_owned(),
            crs: CrsId::Epsg(4326),
            envelope: Envelope::new(0.0, 0.0, 10.0, 10.0),
            width: 10,
            height: 10,
            bands: vec![RasterBand {
                name: "height".to_owned(),
                data_type: RasterDataType::UInt16,
                no_data: Some(65_535.0),
            }],
        }
    }

    fn raster_query() -> RasterQuery {
        RasterQuery {
            coverage_name: "elevation".to_owned(),
            envelope: Envelope::new(0.0, 0.0, 10.0, 10.0),
            crs: CrsId::Epsg(4326),
            width: 2,
            height: 2,
            bands: vec![0],
            resampling: ResamplingMethod::Nearest,
        }
    }

    fn raster_feature_info_query(name: &str) -> RasterFeatureInfoQuery {
        RasterFeatureInfoQuery {
            coverage_name: name.to_owned(),
            envelope: Envelope::new(0.0, 0.0, 10.0, 10.0),
            crs: CrsId::Epsg(4326),
            width: 2,
            height: 2,
            pixel_x: 1,
            pixel_y: 1,
            feature_count: 1,
            buffer: 0,
            format: RasterFeatureInfoFormat::Text,
            property_names: Vec::new(),
            max_output_bytes: 64,
        }
    }

    #[derive(Clone)]
    struct MockRasterStore {
        name: String,
        value: u8,
    }

    #[async_trait]
    impl RasterStore for MockRasterStore {
        async fn coverage_overviews(
            &self,
            _context: &QueryContext,
            name: &str,
        ) -> Result<Vec<[u32; 2]>, StoreError> {
            if name != self.name {
                return Err(StoreError::TypeNotFound);
            }
            Ok(vec![[1, 1]])
        }
        fn capabilities(&self) -> Capabilities {
            Capabilities::new([
                Capability::Streaming,
                Capability::Bbox,
                Capability::RasterFeatureInfo,
            ])
        }

        async fn coverage_types(
            &self,
            _context: &QueryContext,
        ) -> Result<Vec<CoverageSchema>, StoreError> {
            Ok(vec![self.coverage_schema(_context, &self.name).await?])
        }

        async fn coverage_schema(
            &self,
            _context: &QueryContext,
            name: &str,
        ) -> Result<CoverageSchema, StoreError> {
            if name != self.name {
                return Err(StoreError::TypeNotFound);
            }
            let mut schema = raster_schema();
            schema.name.clone_from(&self.name);
            Ok(schema)
        }

        async fn query_raster(
            &self,
            _context: &QueryContext,
            query: RasterQuery,
        ) -> Result<RasterStream, StoreError> {
            if query.coverage_name != self.name {
                return Err(StoreError::TypeNotFound);
            }
            Ok(Box::pin(stream::iter([Ok(RasterChunk {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
                band: 0,
                data_type: RasterDataType::UInt8,
                data: vec![self.value],
            })])))
        }

        async fn query_feature_info(
            &self,
            _context: &QueryContext,
            query: RasterFeatureInfoQuery,
        ) -> Result<Vec<u8>, StoreError> {
            if query.coverage_name != self.name {
                return Err(StoreError::TypeNotFound);
            }
            Ok(self.name.as_bytes().to_vec())
        }

        async fn query_feature_info_batch(
            &self,
            _context: &QueryContext,
            queries: Vec<RasterFeatureInfoQuery>,
        ) -> Result<Vec<u8>, StoreError> {
            if queries.is_empty() || queries.iter().any(|query| query.coverage_name != self.name) {
                return Err(StoreError::TypeNotFound);
            }
            Ok(vec![
                u8::try_from(queries.len()).map_err(|_| StoreError::InvalidQuery)?,
            ])
        }
    }

    #[tokio::test]
    async fn routed_raster_store_aliases_public_coverages() {
        let mut routed = RoutedRasterStore::new();
        routed
            .add_route(
                "demo:first",
                "native_a",
                Arc::new(MockRasterStore {
                    name: "native_a".into(),
                    value: 7,
                }),
            )
            .unwrap();
        routed
            .add_route(
                "demo:second",
                "native_b",
                Arc::new(MockRasterStore {
                    name: "native_b".into(),
                    value: 9,
                }),
            )
            .unwrap();
        let context = QueryContext::new("raster-route", 1).with_max_pixels(4);
        let schemas = routed.coverage_types(&context).await.unwrap();
        assert_eq!(schemas[0].name, "demo:first");
        assert_eq!(schemas[1].name, "demo:second");
        assert_eq!(
            routed
                .coverage_overviews(&context, "demo:second")
                .await
                .unwrap(),
            vec![[1, 1]]
        );
        assert_eq!(
            routed.coverage_overviews(&context, "missing").await,
            Err(StoreError::TypeNotFound)
        );
        let mut query = raster_query();
        query.coverage_name = "demo:second".into();
        let mut stream = routed.query_raster(&context, query).await.unwrap();
        assert_eq!(stream.next().await.unwrap().unwrap().data, vec![9]);
        let feature_info = routed
            .query_feature_info(&context, raster_feature_info_query("demo:second"))
            .await
            .unwrap();
        assert_eq!(feature_info, b"native_b");
        assert_eq!(
            routed
                .query_feature_info_batch(
                    &context,
                    vec![
                        raster_feature_info_query("demo:first"),
                        raster_feature_info_query("demo:second"),
                    ],
                )
                .await,
            Err(StoreError::UnsupportedCapability(
                Capability::RasterFeatureInfo
            ))
        );

        let shared: Arc<dyn RasterStore> = Arc::new(MockRasterStore {
            name: "native_shared".into(),
            value: 3,
        });
        let mut grouped = RoutedRasterStore::new();
        grouped
            .add_route("demo:one", "native_shared", Arc::clone(&shared))
            .unwrap();
        grouped
            .add_route("demo:two", "native_shared", shared)
            .unwrap();
        assert_eq!(
            grouped
                .query_feature_info_batch(
                    &context,
                    vec![
                        raster_feature_info_query("demo:one"),
                        raster_feature_info_query("demo:two"),
                    ],
                )
                .await
                .unwrap(),
            vec![2]
        );
    }

    #[tokio::test]
    async fn raster_contract_validates_schema_chunks_limits_and_cancellation() {
        let schema = raster_schema();
        assert_eq!(schema.validate(), Ok(()));
        let context = QueryContext::new("raster", 0).with_max_pixels(4);
        let query = raster_query();
        assert_eq!(query.validate(&schema, &context), Ok(()));
        let chunk = RasterChunk {
            x: 0,
            y: 0,
            width: 2,
            height: 2,
            band: 0,
            data_type: RasterDataType::UInt16,
            data: vec![0; 8],
        };
        let inner: RasterStream = Box::pin(stream::iter([Ok(chunk.clone())]));
        let mut bounded = BoundedRasterStream::new(inner, &context, query.clone());
        assert_eq!(bounded.next().await, Some(Ok(chunk)));
        assert_eq!(bounded.next().await, None);

        let oversized = QueryContext::new("raster-limit", 0).with_max_pixels(3);
        assert_eq!(
            query.validate(&schema, &oversized),
            Err(StoreError::RasterLimitExceeded)
        );
        let invalid = RasterChunk {
            x: 0,
            y: 0,
            width: 2,
            height: 2,
            band: 0,
            data_type: RasterDataType::UInt16,
            data: vec![0; 7],
        };
        assert_eq!(
            invalid.validate(&query),
            Err(StoreError::InvalidRasterChunk)
        );

        let cancelled = QueryContext::new("raster-cancel", 0).with_max_pixels(4);
        let inner: RasterStream = Box::pin(stream::pending());
        let mut bounded = BoundedRasterStream::new(inner, &cancelled, query);
        cancelled.cancellation.cancel();
        assert_eq!(bounded.next().await, Some(Err(StoreError::Cancelled)));
        assert_eq!(bounded.next().await, None);
    }

    #[tokio::test]
    async fn bounded_stream_propagates_cancellation_once() {
        let context = QueryContext::new("request-1", 10);
        let inner: FeatureStream = Box::pin(stream::pending());
        let mut bounded = BoundedFeatureStream::new(inner, &context);
        context.cancellation.cancel();
        assert_eq!(bounded.next().await, Some(Err(StoreError::Cancelled)));
        assert_eq!(bounded.next().await, None);
    }

    #[test]
    fn dropping_unfinished_feature_and_raster_streams_cancels_backends() {
        let feature_context = QueryContext::new("feature-client-drop", 10);
        let feature_stream: FeatureStream = Box::pin(stream::pending());
        let bounded = BoundedFeatureStream::new(feature_stream, &feature_context);
        drop(bounded);
        assert!(feature_context.cancellation.is_cancelled());

        let raster_context = QueryContext::new("raster-client-drop", 0).with_max_pixels(4);
        let raster_query = RasterQuery {
            coverage_name: "coverage".to_owned(),
            envelope: Envelope::new(0.0, 0.0, 1.0, 1.0),
            crs: CrsId::Epsg(4326),
            width: 1,
            height: 1,
            bands: vec![0],
            resampling: ResamplingMethod::Nearest,
        };
        let raster_stream: RasterStream = Box::pin(stream::pending());
        let bounded = BoundedRasterStream::new(raster_stream, &raster_context, raster_query);
        drop(bounded);
        assert!(raster_context.cancellation.is_cancelled());
    }

    #[tokio::test]
    async fn transaction_rollback_discards_and_commit_atomically_publishes() {
        let store = mock_store();
        let context = QueryContext::new("request-transaction", 100);
        let inserted = Feature {
            id: "roads.2".to_owned(),
            values: BTreeMap::from([("name".to_owned(), Value::String("second".to_owned()))]),
        };

        let mut transaction = store
            .begin(&context, TransactionMode::ReadWrite)
            .await
            .unwrap();
        transaction
            .insert(&context, "roads", vec![inserted.clone()])
            .await
            .unwrap();
        assert_eq!(
            transaction
                .query(&context, transaction_query())
                .await
                .unwrap()
                .collect::<Vec<_>>()
                .await
                .len(),
            2
        );
        transaction.rollback().await.unwrap();
        assert_eq!(
            store
                .query(&context, transaction_query())
                .await
                .unwrap()
                .collect::<Vec<_>>()
                .await
                .len(),
            1
        );

        let mut transaction = store
            .begin(&context, TransactionMode::ReadWrite)
            .await
            .unwrap();
        transaction
            .insert(&context, "roads", vec![inserted])
            .await
            .unwrap();
        transaction.commit().await.unwrap();
        assert_eq!(
            store
                .query(&context, transaction_query())
                .await
                .unwrap()
                .try_collect::<Vec<_>>()
                .await
                .unwrap()
                .len(),
            2
        );
    }

    #[tokio::test]
    async fn read_only_transaction_rejects_writes_and_cancellation_reaches_store() {
        let store = mock_store();
        let context = QueryContext::new("request-read-only", 100);
        let mut transaction = store
            .begin(&context, TransactionMode::ReadOnly)
            .await
            .unwrap();
        assert_eq!(
            transaction.delete(&context, transaction_query()).await,
            Err(StoreError::UnsupportedCapability(Capability::Transactions))
        );
        transaction.rollback().await.unwrap();

        context.cancellation.cancel();
        assert!(matches!(
            store.schema(&context, "roads").await,
            Err(StoreError::Cancelled)
        ));
    }
}
