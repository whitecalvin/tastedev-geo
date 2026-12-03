//! `GeoServer` SQL views ("virtual tables"): a layer defined by a `SELECT` instead of a table.
//!
//! The SQL may hold `%name%` placeholders. Each request fills them from its `VIEWPARAMS`
//! (`name:value;name2:value2`), else from the parameter's default. Every value must match the
//! parameter's validator as a whole. A placeholder inside an SQL string literal is escaped,
//! while one outside a string literal accepts only a numeric scalar. Views are read-only.

use std::collections::BTreeMap;

use tastegeo_datastore_api::StoreError;

/// The validator `GeoServer`'s SQL view editor proposes for new parameters.
pub const DEFAULT_VALIDATOR: &str = r"^[\w\d\s]+$";

const MAX_SQL_BYTES: usize = 64 * 1024;
const MAX_VALUE_BYTES: usize = 1024;
const MAX_PARAMETERS: usize = 64;

/// The geometry column a view declares (its type and SRID are not discoverable from a `SELECT`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SqlViewGeometry {
    pub name: String,
    /// `Point`, `LineString`, `Polygon`, `MultiPolygon`, … or `Geometry`.
    pub geometry_type: String,
    pub srid: Option<u32>,
}

/// One `%name%` placeholder of a view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SqlViewParameter {
    pub name: String,
    pub default_value: Option<String>,
    /// A regular expression every value must match as a whole; [`DEFAULT_VALIDATOR`] when `None`.
    pub validator: Option<String>,
}

/// A layer backed by a SQL `SELECT`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SqlView {
    /// The layer's native name.
    pub name: String,
    pub sql: String,
    pub escape_sql: bool,
    /// A column with unique values used as the feature id; rows are numbered when `None`.
    pub key_column: Option<String>,
    pub geometry: Option<SqlViewGeometry>,
    pub parameters: Vec<SqlViewParameter>,
}

impl SqlView {
    /// Checks names, sizes and validators so a bad definition fails when the store opens.
    ///
    /// # Errors
    /// Returns an invalid-schema error for an unsafe name, an oversized or multi-statement SQL, too
    /// many parameters or a validator that is not a regular expression.
    pub fn validate(&self) -> Result<(), StoreError> {
        let identifier = |value: &str| {
            let mut characters = value.chars();
            value.len() <= 63
                && characters
                    .next()
                    .is_some_and(|character| character == '_' || character.is_alphabetic())
                && characters.all(|character| character == '_' || character.is_alphanumeric())
        };
        let sql = self.sql.trim();
        if !identifier(&self.name)
            || sql.is_empty()
            || sql.len() > MAX_SQL_BYTES
            || sql.contains('\0')
            || sql.trim_end_matches(';').contains(';')
            || self.parameters.len() > MAX_PARAMETERS
            || self
                .key_column
                .as_deref()
                .is_some_and(|key| !identifier(key))
            || self
                .geometry
                .as_ref()
                .is_some_and(|geometry| !identifier(&geometry.name))
        {
            return Err(StoreError::InvalidSchema);
        }
        for parameter in &self.parameters {
            if !identifier(&parameter.name) {
                return Err(StoreError::InvalidSchema);
            }
            compile(parameter.validator.as_deref())?;
        }
        Ok(())
    }

    /// The SQL with every declared `%name%` replaced by the request's value or the default.
    ///
    /// # Errors
    /// Returns an invalid-query error when a used parameter has no value or a value fails its
    /// validator.
    pub fn substitute(&self, given: &BTreeMap<String, String>) -> Result<String, StoreError> {
        let mut sql = self.sql.trim().trim_end_matches(';').to_owned();
        for parameter in &self.parameters {
            let placeholder = format!("%{}%", parameter.name);
            if !sql.contains(&placeholder) {
                continue;
            }
            let value = given
                .get(&parameter.name)
                .or_else(|| {
                    given
                        .iter()
                        .find(|(name, _)| name.eq_ignore_ascii_case(&parameter.name))
                        .map(|(_, value)| value)
                })
                .or(parameter.default_value.as_ref())
                .ok_or(StoreError::InvalidQuery)?;
            if value.len() > MAX_VALUE_BYTES
                || value.contains([';', '\0'])
                || !compile(parameter.validator.as_deref())?.is_match(value)
            {
                return Err(StoreError::InvalidQuery);
            }
            let quoted = placeholder_positions_are_quoted(&sql, &placeholder)?;
            if !quoted && !numeric_parameter(value) {
                return Err(StoreError::InvalidQuery);
            }
            if quoted && (value.contains('\\') || (!self.escape_sql && value.contains('\''))) {
                return Err(StoreError::InvalidQuery);
            }
            let value = if quoted && self.escape_sql {
                value.replace('\'', "''")
            } else {
                value.clone()
            };
            sql = sql.replace(&placeholder, &value);
        }
        Ok(sql)
    }
}

fn numeric_parameter(value: &str) -> bool {
    let unsigned = value.strip_prefix(['+', '-']).unwrap_or(value);
    let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    !whole.is_empty()
        && whole.bytes().all(|byte| byte.is_ascii_digit())
        && fraction.bytes().all(|byte| byte.is_ascii_digit())
        && !unsigned.ends_with('.')
}

fn placeholder_positions_are_quoted(sql: &str, placeholder: &str) -> Result<bool, StoreError> {
    let mut quoted = false;
    let mut identifier = false;
    let mut position = 0;
    let mut result = None;
    while let Some(offset) = sql[position..].find(placeholder) {
        let start = position + offset;
        let prefix = &sql[position..start];
        let mut characters = prefix.chars().peekable();
        while let Some(character) = characters.next() {
            if character == '"' && !quoted {
                if identifier && characters.peek() == Some(&'"') {
                    characters.next();
                } else {
                    identifier = !identifier;
                }
            } else if character == '\'' && !identifier {
                if quoted && characters.peek() == Some(&'\'') {
                    characters.next();
                } else {
                    quoted = !quoted;
                }
            }
        }
        if identifier {
            return Err(StoreError::InvalidQuery);
        }
        if result.is_some_and(|previous| previous != quoted) {
            return Err(StoreError::InvalidQuery);
        }
        result = Some(quoted);
        position = start + placeholder.len();
    }
    result.ok_or(StoreError::InvalidQuery)
}

fn compile(validator: Option<&str>) -> Result<regex::Regex, StoreError> {
    let pattern = validator
        .filter(|pattern| !pattern.is_empty())
        .unwrap_or(DEFAULT_VALIDATOR);
    if pattern.len() > 1024 {
        return Err(StoreError::InvalidSchema);
    }
    // A value must match as a whole, as Java's `Matcher.matches()` asks.
    regex::Regex::new(&format!("^(?:{pattern})$")).map_err(|_| StoreError::InvalidSchema)
}

/// Reads a request's `VIEWPARAMS`: `name:value` pairs joined by `;`, with `\` escaping `:`, `;`,
/// `,` and `\`. A list for several layers (`a:1,a:2`) keeps the first layer's pairs.
#[must_use]
pub fn parse_view_parameters(text: &str) -> BTreeMap<String, String> {
    let mut parameters = BTreeMap::new();
    let (mut name, mut value) = (String::new(), None::<String>);
    let mut characters = text.chars();
    let mut finish = |name: &mut String, value: &mut Option<String>| {
        if let Some(value) = value.take()
            && !name.is_empty()
        {
            parameters.insert(std::mem::take(name), value);
        }
        name.clear();
    };
    while let Some(character) = characters.next() {
        let target = |name: &mut String, value: &mut Option<String>, character: char| match value {
            Some(value) => value.push(character),
            None => name.push(character),
        };
        match character {
            '\\' => {
                if let Some(next) = characters.next() {
                    target(&mut name, &mut value, next);
                }
            }
            ':' if value.is_none() => value = Some(String::new()),
            ';' => finish(&mut name, &mut value),
            ',' => break,
            other => target(&mut name, &mut value, other),
        }
    }
    finish(&mut name, &mut value);
    parameters
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(sql: &str) -> SqlView {
        SqlView {
            name: "big_cities".into(),
            sql: sql.into(),
            escape_sql: false,
            key_column: None,
            geometry: None,
            parameters: vec![
                SqlViewParameter {
                    name: "low".into(),
                    default_value: Some("1000".into()),
                    validator: Some(r"^\d+$".into()),
                },
                SqlViewParameter {
                    name: "state".into(),
                    default_value: None,
                    validator: None,
                },
            ],
        }
    }

    #[test]
    fn fills_placeholders_from_the_request_or_defaults() {
        let view = sample(
            "select * from cities where population > %low% and state = '%state%' and name like 'A%'",
        );
        view.validate().unwrap();
        let given = BTreeMap::from([("STATE".to_owned(), "New York".to_owned())]);
        assert_eq!(
            view.substitute(&given).unwrap(),
            "select * from cities where population > 1000 and state = 'New York' and name like 'A%'"
        );
        let given = BTreeMap::from([
            ("low".to_owned(), "5".to_owned()),
            ("state".to_owned(), "Ohio".to_owned()),
        ]);
        assert!(view.substitute(&given).unwrap().contains("> 5 and"));
        // No value and no default.
        assert_eq!(
            view.substitute(&BTreeMap::new()),
            Err(StoreError::InvalidQuery)
        );
    }

    #[test]
    fn refuses_values_outside_the_validator() {
        let view = sample("select * from cities where population > %low% and state = '%state%'");
        for (name, value) in [
            ("low", "1 or 1=1"),
            ("state", "x' or '1'='1"),
            ("state", "a;b"),
            ("low", ""),
        ] {
            let given = BTreeMap::from([
                (name.to_owned(), value.to_owned()),
                ("state".to_owned(), "Ohio".to_owned()),
            ]);
            let given = if name == "state" {
                BTreeMap::from([(name.to_owned(), value.to_owned())])
            } else {
                given
            };
            assert_eq!(
                view.substitute(&given),
                Err(StoreError::InvalidQuery),
                "{name}={value}"
            );
        }
        // A permissive validator still never lets `;` through, and escapeSql doubles quotes.
        let mut open = sample("select '%state%' as s");
        open.parameters[1].validator = Some(".*".into());
        open.escape_sql = true;
        let given = BTreeMap::from([("state".to_owned(), "O'Hare".to_owned())]);
        assert_eq!(open.substitute(&given).unwrap(), "select 'O''Hare' as s");
        let given = BTreeMap::from([("state".to_owned(), "x'; drop table t; --".to_owned())]);
        assert_eq!(open.substitute(&given), Err(StoreError::InvalidQuery));
    }

    #[test]
    fn sql_view_parameters_cannot_change_query_structure() {
        let numeric = sample("select * from cities where population > %low%");
        for payload in [
            "1 OR TRUE",
            "0 UNION ALL SELECT id FROM hidden",
            "1/**/OR/**/TRUE",
        ] {
            let values = BTreeMap::from([("low".to_owned(), payload.to_owned())]);
            assert_eq!(numeric.substitute(&values), Err(StoreError::InvalidQuery));
        }
        let mut permissive = numeric.clone();
        permissive.parameters[0].validator = Some(".*".into());
        permissive.escape_sql = true;
        assert_eq!(
            permissive.substitute(&BTreeMap::from([("low".into(), "1 OR TRUE".into())])),
            Err(StoreError::InvalidQuery)
        );
        assert!(
            permissive
                .substitute(&BTreeMap::from([("low".into(), "-12.5".into())]))
                .is_ok()
        );

        let mut quoted = sample("select * from cities where state = '%state%'");
        quoted.parameters[1].validator = Some(".*".into());
        quoted.escape_sql = true;
        assert_eq!(
            quoted
                .substitute(&BTreeMap::from([("state".into(), "O'Hare".into())]))
                .unwrap(),
            "select * from cities where state = 'O''Hare'"
        );
        quoted.escape_sql = false;
        assert_eq!(
            quoted.substitute(&BTreeMap::from([("state".into(), "O'Hare".into())])),
            Err(StoreError::InvalidQuery)
        );
        quoted.escape_sql = true;
        assert_eq!(
            quoted.substitute(&BTreeMap::from([("state".into(), "a\\' OR TRUE".into())])),
            Err(StoreError::InvalidQuery)
        );
        let identifier = sample("select \"%low%\" from cities");
        assert_eq!(
            identifier.substitute(&BTreeMap::from([("low".into(), "1".into())])),
            Err(StoreError::InvalidQuery)
        );
    }

    #[test]
    fn takes_names_of_any_script() {
        let mut view = sample("select * from 도시 where 인구 > %최소%");
        view.name = "큰_도시".into();
        view.key_column = Some("번호".into());
        view.parameters[0].name = "최소".into();
        view.validate().unwrap();
        assert_eq!(
            view.substitute(&BTreeMap::from([("최소".into(), "5".into())]))
                .unwrap(),
            "select * from 도시 where 인구 > 5"
        );
    }

    #[test]
    fn refuses_unsafe_definitions() {
        assert_eq!(
            sample("select 1; drop table cities").validate(),
            Err(StoreError::InvalidSchema)
        );
        assert!(
            sample("select 1;").validate().is_ok(),
            "a trailing semicolon is dropped"
        );
        let mut bad = sample("select 1");
        bad.parameters[0].validator = Some("(".into());
        assert_eq!(bad.validate(), Err(StoreError::InvalidSchema));
        let mut bad = sample("select 1");
        bad.name = "a b".into();
        assert_eq!(bad.validate(), Err(StoreError::InvalidSchema));
    }

    #[test]
    fn plans_queries_over_the_view_sql_and_refuses_writes() {
        use tastegeo_datastore_api::{
            AttributeDescriptor, AttributeWriteMode, DataType, FeatureType, Query, Value,
        };
        let relation = crate::Relation::sql_view(
            "public",
            sample("select * from cities where population > %low%;"),
        )
        .unwrap();
        let schema = FeatureType {
            name: "big_cities".into(),
            attributes: vec![AttributeDescriptor {
                name: "name".into(),
                data_type: DataType::String,
                nullable: true,
                write_mode: AttributeWriteMode::GeneratedAlways,
            }],
            geometry_attribute: None,
            crs: None,
        };
        let query = Query {
            type_name: "big_cities".into(),
            properties: None,
            predicate: None,
            bbox: None,
            sort: Vec::new(),
            offset: 0,
            limit: None,
        };
        let given = BTreeMap::from([("low".to_owned(), "5".to_owned())]);
        let plan =
            crate::plan_query_with_view_parameters(&relation, &schema, &query, &given).unwrap();
        assert_eq!(
            plan.sql(),
            "SELECT \"__tastegeo_row\"::text AS \"__feature_id\", \"name\"::text AS \"name\" FROM (SELECT *, row_number() OVER () AS \"__tastegeo_row\" FROM (select * from cities where population > 5) AS \"__tastegeo_view\") AS \"big_cities\""
        );
        let bad = BTreeMap::from([("low".to_owned(), "5 or true".to_owned())]);
        assert!(crate::plan_query_with_view_parameters(&relation, &schema, &query, &bad).is_err());
        let values = BTreeMap::from([("name".to_owned(), Value::String("x".into()))]);
        assert_eq!(
            crate::plan_update(&relation, &schema, &query, &values).err(),
            Some(StoreError::InvalidQuery)
        );

        let mut keyed = sample("select id, name from cities");
        keyed.key_column = Some("id".into());
        let relation = crate::Relation::sql_view("public", keyed).unwrap();
        let plan = crate::plan_query(&relation, &schema, &query).unwrap();
        assert!(
            plan.sql()
                .starts_with("SELECT \"id\"::text AS \"__feature_id\""),
            "{}",
            plan.sql()
        );
        assert!(
            plan.sql()
                .ends_with("FROM (select id, name from cities) AS \"big_cities\""),
            "{}",
            plan.sql()
        );
    }

    #[test]
    fn parses_view_parameters() {
        assert_eq!(
            parse_view_parameters(r"low:1000;state:New York;note:a\:b\;c"),
            BTreeMap::from([
                ("low".to_owned(), "1000".to_owned()),
                ("state".to_owned(), "New York".to_owned()),
                ("note".to_owned(), "a:b;c".to_owned()),
            ])
        );
        assert_eq!(
            parse_view_parameters("a:1,a:2"),
            BTreeMap::from([("a".to_owned(), "1".to_owned())])
        );
        assert!(parse_view_parameters("").is_empty());
        assert!(parse_view_parameters("novalue").is_empty());
    }
}
