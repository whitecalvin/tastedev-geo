//! Bounded, operator-declared logical snapshot. No runtime DDL or data repair.
use tastegeo_datastore_api::StoreError;
use tokio_postgres::Client;

fn failed<T>(_: T) -> StoreError {
    StoreError::TransactionFailed
}

fn ident(value: &str) -> String {
    format!("\"{}\"", value.replace('"', "\"\""))
}

/// Lock in a deterministic order before reading any content. Requires SELECT only.
pub(super) async fn snapshot(
    client: &Client,
    command: &tastegeo_datastore_api::EditRecoveryCommand,
) -> Result<(String, String, String), StoreError> {
    client.batch_execute("SET LOCAL timezone='UTC'; SET LOCAL datestyle='ISO, YMD'; SET LOCAL extra_float_digits=3; SET LOCAL bytea_output='hex'").await.map_err(failed)?;
    // Registration and logical identity are immutable to the application role.
    client
        .query_one("SELECT tastegeo_edit.lock_recovery_targets()", &[])
        .await
        .map_err(failed)?;
    let identity: String = client
        .query_one(
            "SELECT identity FROM tastegeo_edit.recovery_spec WHERE singleton=true",
            &[],
        )
        .await
        .map_err(failed)?
        .get(0);
    let rows = client.query("SELECT schema_name,table_name FROM tastegeo_edit.recovery_targets ORDER BY schema_name COLLATE \"C\",table_name COLLATE \"C\" LIMIT 33", &[]).await.map_err(failed)?;
    if rows.len() < 2
        || rows.len() > 32
        || !rows.iter().any(|r| {
            r.get::<_, String>(0) == "tastegeo_edit" && r.get::<_, String>(1) == "operations"
        })
    {
        return Err(StoreError::InvalidQuery);
    }
    let names: Vec<String> = rows
        .iter()
        .map(|r| {
            format!(
                "{}.{}",
                ident(&r.get::<_, String>(0)),
                ident(&r.get::<_, String>(1))
            )
        })
        .collect();
    for table in &names {
        let valid: bool = client.query_one("SELECT relkind='r' AND relpersistence='p' AND NOT relrowsecurity AND NOT relhassubclass AND NOT EXISTS(SELECT 1 FROM pg_inherits WHERE inhrelid=pg_class.oid) FROM pg_class WHERE oid=$1::text::regclass", &[table]).await.map_err(failed)?.get(0);
        if !valid {
            return Err(StoreError::InvalidQuery);
        }
    }
    let missing: Vec<String> = command
        .required_targets
        .iter()
        .map(|(schema, table)| format!("{}.{}", ident(schema), ident(table)))
        .filter(|name| !names.contains(name))
        .collect();
    let coverage = command.catalog_error.clone().unwrap_or_else(|| {
        if missing.is_empty() {
            "MATCH".into()
        } else {
            "TARGETS_MISSING".into()
        }
    });
    let missing_json: String = client
        .query_one(
            "SELECT coalesce(jsonb_agg(v),'[]')::text FROM unnest($1::text[]) v",
            &[&missing],
        )
        .await
        .map_err(failed)?
        .get(0);
    let mut targets = Vec::new();
    for table in names {
        targets.push(table_snapshot(client, &table).await?);
    }
    let manifest: String = client.query_one("SELECT jsonb_build_object('version',3,'catalog',$3::text::jsonb,'coverageMissing',$4::text::jsonb,'rowEncoding','postgres-record-text-v2','databaseIdentity',$1::text,'targets',$2::text::jsonb)::text", &[&identity,&format!("[{}]",targets.join(",")),&command.catalog,&missing_json]).await.map_err(failed)?.get(0);
    if manifest.len() > 262_144 {
        return Err(StoreError::InvalidQuery);
    }
    let digest: String = client
        .query_one(
            "SELECT encode(sha256(convert_to($1::text,'UTF8')),'hex')",
            &[&manifest],
        )
        .await
        .map_err(failed)?
        .get(0);
    Ok((manifest, digest, coverage))
}

async fn table_snapshot(client: &Client, table: &str) -> Result<String, StoreError> {
    let columns: String = client.query_one("SELECT coalesce(jsonb_agg(jsonb_build_array(a.attname,format_type(a.atttypid,a.atttypmod),a.attnotnull,a.attidentity,a.attgenerated,pg_get_expr(d.adbin,d.adrelid),co.collname) ORDER BY a.attnum),'[]')::text FROM pg_attribute a LEFT JOIN pg_attrdef d ON d.adrelid=a.attrelid AND d.adnum=a.attnum LEFT JOIN pg_collation co ON co.oid=a.attcollation WHERE a.attrelid=$1::text::regclass AND a.attnum>0 AND NOT a.attisdropped", &[&table]).await.map_err(failed)?.get(0);
    let constraints: String = client.query_one("SELECT coalesce(jsonb_agg(pg_get_constraintdef(oid) ORDER BY conname COLLATE \"C\"),'[]')::text FROM pg_constraint WHERE conrelid=$1::text::regclass", &[&table]).await.map_err(failed)?.get(0);
    let indexes: String = client.query_one("SELECT coalesce(jsonb_agg(pg_get_indexdef(indexrelid) ORDER BY pg_get_indexdef(indexrelid) COLLATE \"C\"),'[]')::text FROM pg_index WHERE indrelid=$1::text::regclass", &[&table]).await.map_err(failed)?.get(0);
    let sql = format!(
        "WITH bounded AS MATERIALIZED (SELECT t::text AS value FROM {table} t LIMIT 100001), stats AS (SELECT count(*) AS n,coalesce(sum(octet_length(value)),0)::bigint AS bytes FROM bounded) SELECT n,bytes,CASE WHEN n<=100000 AND bytes<=16777216 THEN (SELECT encode(sha256(convert_to(coalesce(string_agg(encode(sha256(convert_to(value,'UTF8')),'hex'),'' ORDER BY encode(sha256(convert_to(value,'UTF8')),'hex') COLLATE \"C\"),''),'UTF8')),'hex') FROM bounded) ELSE NULL END FROM stats"
    );
    let row = client.query_one(&sql, &[]).await.map_err(failed)?;
    let count: i64 = row.get(0);
    let Some(digest): Option<String> = row.get(2) else {
        return Err(StoreError::InvalidQuery);
    };
    let sequence_rows=client.query("SELECT a.attname, pg_get_serial_sequence($1::text,a.attname) FROM pg_attribute a WHERE a.attrelid=$1::text::regclass AND a.attnum>0 AND NOT a.attisdropped ORDER BY a.attnum",&[&table]).await.map_err(failed)?;
    let mut sequences = Vec::new();
    for r in sequence_rows {
        if let Some(sequence) = r.get::<_, Option<String>>(1) {
            // regclass-rendered names come from PostgreSQL, never request text.
            let row = client
                .query_one(&format!("SELECT last_value,is_called FROM {sequence}"), &[])
                .await
                .map_err(failed)?;
            let value: i64 = row.get(0);
            let called: bool = row.get(1);
            let column: String = r.get(0);
            let entry: String = client
                .query_one(
                    "SELECT jsonb_build_array($1::text,$2::bigint,$3::boolean)::text",
                    &[&column, &value, &called],
                )
                .await
                .map_err(failed)?
                .get(0);
            sequences.push(entry);
        }
    }
    client.query_one("SELECT jsonb_build_object('table',$1::text,'columns',$2::text::jsonb,'constraints',$3::text::jsonb,'indexes',$4::text::jsonb,'rows',$5::bigint,'sha256',$6::text,'sequences',$7::text::jsonb)::text",&[&table,&columns,&constraints,&indexes,&count,&digest,&format!("[{}]",sequences.join(","))]).await.map(|r|r.get(0)).map_err(failed)
}

#[cfg(test)]
mod tests {
    #[test]
    fn identifiers_are_quoted_without_changing_target() {
        assert_eq!(super::ident("odd\"name"), "\"odd\"\"name\"");
    }
}
