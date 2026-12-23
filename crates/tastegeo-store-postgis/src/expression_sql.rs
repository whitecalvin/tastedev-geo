//! Value expressions as SQL. Arguments stand once in the text, so nesting never multiplies it.

use tastegeo_crs::CrsId;
use tastegeo_datastore_api::{
    Comparison, DataType, FeatureType, Literal, StoreError, ValueExpression,
    expression::{Function, TimeSyntax, ValueKind, time_pattern},
};
use tastegeo_geometry::GeometryLimits;

use super::{SqlParameter, comparison_sql, property_data_type, quote, valid_spatial_literal_sql};

/// A text that reads as a number, for `substring`, which yields NULL for any other text.
const NUMBER: &str = r"'^[+-]?(?:[0-9]+\.?[0-9]*|\.[0-9]+)(?:[eE][+-]?[0-9]{1,2})?$'";

pub(super) fn expression_sql(
    expression: &ValueExpression,
    schema: &FeatureType,
    parameters: &mut Vec<SqlParameter>,
) -> Result<String, StoreError> {
    let mut parameter = |value: SqlParameter, cast: &str| {
        parameters.push(value);
        format!("${}{cast}", parameters.len())
    };
    let (function, arguments) = match expression {
        ValueExpression::Property(name) => {
            let column = quote(name);
            return Ok(match property_data_type(name, schema)? {
                DataType::Date => format!("({column}::date::timestamp AT TIME ZONE 'UTC')"),
                DataType::DateTime => format!("{column}::timestamptz"),
                DataType::Boolean => column,
                DataType::Geometry | DataType::Geography => format!("{column}::geometry"),
                DataType::String => format!("{column}::text"),
                _ => format!("{column}::float8"),
            });
        }
        ValueExpression::Literal(literal) => {
            return Ok(match literal {
                Literal::Boolean(value) => parameter(SqlParameter::Boolean(*value), "::bool"),
                Literal::String(value) => parameter(SqlParameter::String(value.clone()), "::text"),
                #[allow(clippy::cast_precision_loss, reason = "expressions use float8")]
                Literal::Int64(value) => {
                    parameter(SqlParameter::Float64(*value as f64), "::float8")
                }
                Literal::Float64(value) => parameter(SqlParameter::Float64(*value), "::float8"),
                Literal::Decimal(value) => parameter(
                    SqlParameter::Float64(value.to_f64().ok_or(StoreError::InvalidQuery)?),
                    "::float8",
                ),
            });
        }
        ValueExpression::Time(value) => {
            return Ok(parameter(
                SqlParameter::String(value.clone()),
                "::text::timestamptz",
            ));
        }
        ValueExpression::Geometry(geometry) => {
            let Some(CrsId::Epsg(srid)) = schema.crs else {
                return Err(StoreError::InvalidQuery);
            };
            let bytes = tastegeo_geometry::to_wkb_structural(
                geometry,
                tastegeo_geometry::WkbOptions::default(),
                GeometryLimits::default(),
            )
            .map_err(|_| StoreError::InvalidQuery)?;
            parameters.push(SqlParameter::Binary(bytes));
            parameters.push(SqlParameter::Int32(
                i32::try_from(srid).map_err(|_| StoreError::InvalidQuery)?,
            ));
            return Ok(valid_spatial_literal_sql(
                parameters.len() - 1,
                parameters.len(),
                false,
            ));
        }
        ValueExpression::Call(function, arguments) => (*function, arguments),
    };
    let text = |index: usize| match arguments.get(index) {
        Some(ValueExpression::Literal(Literal::String(text))) => Ok(text),
        _ => Err(StoreError::InvalidQuery),
    };
    // Patterns are written in the syntax of the database.
    let pattern = match function {
        Function::Matches => Some((1, format!("^(?:{})$", text(1)?))),
        Function::FormatTime => Some((
            0,
            time_pattern(text(0)?, TimeSyntax::PostgreSql).ok_or(StoreError::InvalidQuery)?,
        )),
        _ => None,
    };
    let values = arguments
        .iter()
        .enumerate()
        .map(|(index, argument)| match &pattern {
            Some((place, pattern)) if *place == index => {
                parameters.push(SqlParameter::String(pattern.clone()));
                Ok(format!("${}::text", parameters.len()))
            }
            _ => expression_sql(argument, schema, parameters),
        })
        .collect::<Result<Vec<_>, _>>()?;
    call_sql(function, arguments, &values, schema)
}

#[allow(clippy::too_many_lines, reason = "one arm per function")]
fn call_sql(
    function: Function,
    arguments: &[ValueExpression],
    values: &[String],
    schema: &FeatureType,
) -> Result<String, StoreError> {
    if function == Function::Concatenate {
        return Ok(format!("concat({})", values.join(", ")));
    }
    if function == Function::OneOf {
        let (value, list) = values.split_first().ok_or(StoreError::InvalidQuery)?;
        return Ok(format!("(({value} IN ({})) IS TRUE)", list.join(", ")));
    }
    if let [condition, first, second] = values {
        return match function {
            Function::If => Ok(format!(
                "(CASE WHEN {condition} THEN {first} ELSE {second} END)"
            )),
            Function::Between => Ok(format!("({condition} BETWEEN {first} AND {second})")),
            Function::Substring => Ok(format!(
                "substr(left({condition}, {}), {} + 1)",
                position(second),
                position(first)
            )),
            _ => Err(StoreError::InvalidQuery),
        };
    }
    if let [a, b] = values {
        // Names both arguments, for the formulas that read one of them twice.
        let named =
            |formula: &str| format!("(SELECT {formula} FROM (SELECT {a} AS x, {b} AS y) v)");
        return Ok(match function {
            Function::Add => format!("({a} + {b})"),
            Function::Subtract => format!("({a} - {b})"),
            Function::Multiply => format!("({a} * {b})"),
            Function::Divide => format!("({a} / NULLIF({b}, 0))"),
            Function::Compare(Comparison::NotEqual) => format!("({a} IS DISTINCT FROM {b})"),
            Function::Compare(comparison) => format!("({a} {} {b})", comparison_sql(comparison)),
            Function::Like { case_sensitive } => {
                format!(
                    "({a} {} {b})",
                    if case_sensitive { "LIKE" } else { "ILIKE" }
                )
            }
            Function::SubstringStart => format!("substr({a}, {} + 1)", position(b)),
            Function::StartsWith => format!("starts_with({a}, {b})"),
            Function::EndsWith => format!("starts_with(reverse({a}), reverse({b}))"),
            Function::IndexOf => format!("(strpos({a}, {b}) - 1)::float8"),
            Function::LastIndexOf => named(
                "(CASE WHEN strpos(x, y) = 0 THEN -1 ELSE char_length(x) - char_length(y) + 1 \
                 - strpos(reverse(x), reverse(y)) END)::float8",
            ),
            Function::Matches => format!("({a} ~ {b})"),
            Function::EqualsIgnoreCase => format!("(lower({a}) = lower({b}))"),
            Function::Power => named(
                "CASE WHEN x > 0 OR (x = 0 AND y >= 0) OR (x < 0 AND y = trunc(y)) \
                 THEN power(x, y) END",
            ),
            Function::ArcTangent2 => format!("atan2({a}, {b})"),
            Function::Remainder => named("x - y * round(x / NULLIF(y, 0))"),
            Function::Maximum => named("CASE WHEN x >= y THEN x WHEN x < y THEN y END"),
            Function::Minimum => named("CASE WHEN x <= y THEN x WHEN x > y THEN y END"),
            Function::FormatTime => format!("to_char({b} AT TIME ZONE 'UTC', {a})"),
            Function::Distance => format!("ST_Distance({a}, {b})"),
            _ => return Err(StoreError::InvalidQuery),
        });
    }
    let ([value], [argument]) = (values, arguments) else {
        return Err(StoreError::InvalidQuery);
    };
    // Values outside the domain of a function have no result instead of failing the query.
    let named = |formula: &str| format!("(SELECT {formula} FROM (SELECT {value} AS x) v)");
    Ok(match function {
        Function::IsNull => format!("({value} IS NULL)"),
        Function::Not => format!("({value} IS NOT TRUE)"),
        Function::ToText if argument.kind(schema)? == ValueKind::Time => {
            format!("to_char({value} AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')")
        }
        Function::ToText => format!("({value})::text"),
        Function::ParseNumber => format!("substring(btrim({value}) from {NUMBER})::float8"),
        Function::ParseInteger => {
            format!("trunc(substring(btrim({value}) from {NUMBER})::float8)")
        }
        Function::LowerCase => format!("lower({value})"),
        Function::UpperCase => format!("upper({value})"),
        Function::Capitalize => format!("initcap({value})"),
        Function::Length => format!("char_length({value})::float8"),
        Function::Trim => format!("btrim({value}, E' \\t\\r\\n')"),
        Function::AbsoluteInteger => format!("trunc(abs({value}))"),
        Function::Absolute => format!("abs({value})"),
        Function::Round => format!("floor({value} + 0.5)"),
        Function::RoundHalfEven => format!("round({value})"),
        Function::Floor => format!("floor({value})"),
        Function::Ceiling => format!("ceil({value})"),
        Function::SquareRoot => named("CASE WHEN x >= 0 THEN sqrt(x) END"),
        Function::Exponential => named("CASE WHEN x <= 709 THEN exp(x) END"),
        Function::Logarithm => named("CASE WHEN x > 0 THEN ln(x) END"),
        Function::Sine => format!("sin({value})"),
        Function::Cosine => format!("cos({value})"),
        Function::Tangent => format!("tan({value})"),
        Function::ArcSine => named("CASE WHEN x BETWEEN -1 AND 1 THEN asin(x) END"),
        Function::ArcCosine => named("CASE WHEN x BETWEEN -1 AND 1 THEN acos(x) END"),
        Function::ArcTangent => format!("atan({value})"),
        Function::ToDegrees => format!("degrees({value})"),
        Function::ToRadians => format!("radians({value})"),
        Function::Area => format!("ST_Area({value})"),
        Function::GeometryLength => {
            format!("(SELECT ST_Length(x) + ST_Perimeter(x) FROM (SELECT {value} AS x) v)")
        }
        Function::X => format!("ST_X(ST_Centroid({value}))"),
        Function::Y => format!("ST_Y(ST_Centroid({value}))"),
        Function::GeometryType => format!("replace(ST_GeometryType({value}), 'ST_', '')"),
        Function::PointCount => format!("ST_NPoints({value})::float8"),
        Function::Dimension => format!("ST_Dimension({value})::float8"),
        Function::IsValid => format!("ST_IsValid({value})"),
        _ => return Err(StoreError::InvalidQuery),
    })
}

/// A number as a character position that `substr` and `left` accept.
fn position(value: &str) -> String {
    format!(
        "(SELECT CASE WHEN x < 0 THEN 0 WHEN x > 1000000000 THEN 1000000000 \
         ELSE trunc(x)::int4 END FROM (SELECT {value} AS x) v)"
    )
}
