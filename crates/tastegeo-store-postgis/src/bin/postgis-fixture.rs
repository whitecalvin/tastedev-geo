#![doc = "Short-lived `PostGIS` relation fixture owned by the integration rehearsal."]
#![forbid(unsafe_code)]

use std::env;

fn identifier(value: &str) -> Result<&str, ()> {
    if value.is_empty()
        || value.len() > 63
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
        || !value.as_bytes()[0].is_ascii_lowercase()
    {
        return Err(());
    }
    Ok(value)
}

#[tokio::main]
async fn main() -> Result<(), &'static str> {
    let mut arguments = env::args().skip(1);
    let operation = arguments.next().ok_or("fixture operation is required")?;
    let schema_argument = arguments.next().ok_or("fixture schema is required")?;
    let table_argument = arguments.next().ok_or("fixture table is required")?;
    let schema = identifier(&schema_argument).map_err(|()| "invalid fixture schema")?;
    let table = identifier(&table_argument).map_err(|()| "invalid fixture table")?;
    if arguments.next().is_some() {
        return Err("unexpected fixture argument");
    }
    let connection = env::var("POSTGIS_URL").map_err(|_| "POSTGIS_URL is required")?;
    let (client, _) = tastegeo_postgis_transport::connect(&connection)
        .await
        .map_err(|_| "fixture connection failed")?;
    match operation.as_str() {
        "create" => {
            let statement = format!(
                "BEGIN; CREATE SCHEMA \"{schema}\"; CREATE TABLE \"{schema}\".\"{table}\" (id bigint PRIMARY KEY, name text NOT NULL, geom geometry(Point,4326) NOT NULL); INSERT INTO \"{schema}\".\"{table}\" VALUES (1, 'fixture', ST_SetSRID(ST_MakePoint(127.0,37.0),4326)); COMMIT"
            );
            client
                .batch_execute(&statement)
                .await
                .map_err(|_| "fixture creation failed")?;
            println!("POSTGIS_FIXTURE_CREATED=True");
        }
        "drop" => {
            client
                .batch_execute(&format!("DROP SCHEMA IF EXISTS \"{schema}\" CASCADE"))
                .await
                .map_err(|_| "fixture cleanup failed")?;
            println!("POSTGIS_FIXTURE_DROPPED=True");
        }
        _ => return Err("unsupported fixture operation"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixture_identifiers_are_strict_and_bounded() {
        assert_eq!(identifier("a_fixture_123"), Ok("a_fixture_123"));
        for value in ["", "1fixture", "Fixture", "fixture-name", "a.b"] {
            assert!(identifier(value).is_err());
        }
        assert!(identifier(&format!("a{}", "x".repeat(63))).is_err());
    }
}
