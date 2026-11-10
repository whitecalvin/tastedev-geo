//! Finite, bounded decimal values; never reconstructed from binary floating point.

use std::fmt;
use std::str::FromStr;

use bigdecimal::{BigDecimal, ToPrimitive};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::StoreError;

// PostgreSQL's unconstrained numeric limits. Bound expansion before allocating a
// plain string, including when a persisted value contains an extreme exponent.
const MAX_INTEGER_DIGITS: i64 = 131_072;
const MAX_SCALE: i64 = 16_383;
const MAX_TEXT_BYTES: usize = 147_488;

/// An exact finite decimal within the supported database numeric bounds.
/// Persisted values use decimal text, while service serializers choose their
/// own numeric representation. Legacy Float64 values remain readable unchanged.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Decimal(BigDecimal);

impl Decimal {
    /// Lossy conversion for explicitly floating-point formats and visual transforms.
    /// Exact identifiers, filters and stored attributes must use the decimal value.
    #[must_use]
    pub fn to_f64(&self) -> Option<f64> {
        self.0.to_f64().filter(|value| value.is_finite())
    }

    pub(crate) fn number(&self) -> &BigDecimal {
        &self.0
    }

    pub(crate) fn checked(value: BigDecimal) -> Result<Self, StoreError> {
        let scale = value.fractional_digit_count();
        let digits = i64::try_from(value.digits()).map_err(|_| StoreError::InvalidFeature)?;
        if !(-MAX_INTEGER_DIGITS..=MAX_SCALE).contains(&scale)
            || digits > MAX_INTEGER_DIGITS + MAX_SCALE
            || digits - scale > MAX_INTEGER_DIGITS
        {
            return Err(StoreError::InvalidFeature);
        }
        Ok(Self(value))
    }
}

impl FromStr for Decimal {
    type Err = StoreError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if value.is_empty()
            || value.len() > MAX_TEXT_BYTES
            || value.bytes().any(|byte| {
                !byte.is_ascii_digit() && !matches!(byte, b'-' | b'+' | b'.' | b'e' | b'E')
            })
        {
            return Err(StoreError::InvalidFeature);
        }
        if let Some((_, exponent)) = value.split_once(['e', 'E']) {
            let exponent = exponent
                .parse::<i64>()
                .map_err(|_| StoreError::InvalidFeature)?;
            if !(-MAX_SCALE..=MAX_INTEGER_DIGITS).contains(&exponent) {
                return Err(StoreError::InvalidFeature);
            }
        }
        let number = BigDecimal::from_str(value).map_err(|_| StoreError::InvalidFeature)?;
        Self::checked(number)
    }
}

impl fmt::Display for Decimal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0.to_plain_string())
    }
}

impl Serialize for Decimal {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for Decimal {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse()
            .map_err(|_| serde::de::Error::custom("invalid decimal"))
    }
}

#[cfg(test)]
mod tests {
    use super::Decimal;

    #[test]
    fn preserves_values_beyond_double_and_integer_limits() {
        for text in [
            "9007199254740993",
            "123456789012345678901234567890.1234567890123456789",
            "-0.0000000000000000000000000001",
        ] {
            let number: Decimal = text.parse().unwrap();
            assert_eq!(number.to_string(), text);
        }
        assert_eq!("1.00".parse::<Decimal>().unwrap(), "1".parse().unwrap());
        assert!(
            "9007199254740993".parse::<Decimal>().unwrap() > "9007199254740992".parse().unwrap()
        );
    }

    #[test]
    fn rejects_nonfinite_invalid_and_unbounded_expansion() {
        for text in [
            "NaN",
            "Infinity",
            "",
            "1_000",
            "1;select",
            "1e9223372036854775807",
            "1e-9223372036854775807",
            "1e131072",
            "1e-16384",
        ] {
            assert!(text.parse::<Decimal>().is_err(), "{text}");
        }
    }

    #[test]
    fn persistence_preserves_exact_values_and_rejects_expansion() {
        let value =
            crate::Value::Decimal("18446744073709551617.1234567890123456789".parse().unwrap());
        let json = serde_json::to_string(&value).unwrap();
        assert_eq!(serde_json::from_str::<crate::Value>(&json).unwrap(), value);
        assert_eq!(
            serde_json::from_str::<crate::Value>(r#"{"Float64":1.25}"#).unwrap(),
            crate::Value::Float64(1.25)
        );
        assert!(
            serde_json::from_str::<crate::Value>(r#"{"Decimal":"1e9223372036854775807"}"#).is_err()
        );
    }

    #[test]
    fn comparisons_and_arithmetic_do_not_merge_adjacent_large_keys() {
        use crate::{
            Arithmetic, AttributeDescriptor, AttributeWriteMode, Comparison, DataType, Feature,
            FeatureType, Literal, Predicate, Value, evaluate_predicate,
        };
        let schema = FeatureType {
            name: "assets".into(),
            attributes: vec![AttributeDescriptor {
                name: "amount".into(),
                data_type: DataType::Decimal,
                nullable: false,
                write_mode: AttributeWriteMode::Required,
            }],
            geometry_attribute: None,
            crs: None,
        };
        let feature = Feature {
            id: "north.9007199254740993".into(),
            values: std::collections::BTreeMap::from([(
                "amount".into(),
                Value::Decimal("9007199254740993".parse().unwrap()),
            )]),
        };
        let predicate = |value| Predicate::Compare {
            property: "amount".into(),
            operator: Comparison::Equal,
            literal: Literal::Int64(value),
        };
        assert!(evaluate_predicate(&predicate(9_007_199_254_740_993), &feature, &schema).unwrap());
        assert!(!evaluate_predicate(&predicate(9_007_199_254_740_992), &feature, &schema).unwrap());
        let arithmetic = Predicate::ArithmeticCompare {
            property: "amount".into(),
            arithmetic: Arithmetic::Add,
            operand: Literal::Int64(1),
            comparison: Comparison::Equal,
            target: Literal::Decimal("9007199254740994".parse().unwrap()),
        };
        assert!(evaluate_predicate(&arithmetic, &feature, &schema).unwrap());
    }
}
