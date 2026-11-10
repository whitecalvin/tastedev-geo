//! Bounded logical snapshot, independent of SQLite page order or journal layout.
use super::super::quote;
use super::{Connection, EditRecoveryCommand, StoreError, db_error, invalid};
use rusqlite::types::ValueRef;
use sha2::{Digest, Sha256};

const MAX_ROWS: usize = 100_000;
const MAX_BYTES: usize = 16_777_216;
fn private(name: &str) -> bool {
    matches!(
        name,
        "tastegeo_edit_control" | "tastegeo_edit_recovery" | "tastegeo_edit_recovery_events"
    )
}

pub(super) fn capture(
    connection: &Connection,
    command: &EditRecoveryCommand,
    identity: &str,
) -> Result<(String, String), StoreError> {
    let mut statement=connection.prepare("SELECT type,name,tbl_name,sql,coalesce(length(CAST(sql AS BLOB)),0)+length(CAST(name AS BLOB))+length(CAST(tbl_name AS BLOB)) FROM sqlite_master ORDER BY name COLLATE BINARY LIMIT 513").map_err(db_error)?;
    let mut rows = statement.query([]).map_err(db_error)?;
    let mut tables = Vec::new();
    let mut schema = Vec::new();
    let mut schema_bytes = 0usize;
    let mut objects = 0usize;
    while let Some(row) = rows.next().map_err(db_error)? {
        objects += 1;
        if objects > 512 {
            return Err(StoreError::InvalidQuery);
        }
        let size: i64 = row.get(4).map_err(db_error)?;
        if !(0..=262_144).contains(&size) {
            return Err(StoreError::InvalidQuery);
        }
        let kind: String = row.get(0).map_err(db_error)?;
        let name: String = row.get(1).map_err(db_error)?;
        let table: String = row.get(2).map_err(db_error)?;
        if private(&table) {
            continue;
        }
        let sql: Option<String> = row.get(3).map_err(db_error)?;
        schema_bytes = schema_bytes
            .saturating_add(name.len() + table.len() + sql.as_ref().map_or(0, String::len));
        if schema_bytes > 262_144 || schema.len() >= 512 {
            return Err(StoreError::InvalidQuery);
        }
        if kind == "table" {
            tables.push(name.clone());
        }
        schema.push(serde_json::json!([kind, name, table, sql]));
    }
    if tables.is_empty() || tables.len() > 32 {
        return Err(StoreError::InvalidQuery);
    }
    // Include every physical table, including receipts, gpkg metadata and sequences.
    // Recovery state/events themselves are excluded to avoid self-invalidating checks.
    let mut targets = Vec::new();
    let mut bytes = 0usize;
    for table in &tables {
        let (count, hash) = table_hash(connection, table, &mut bytes)?;
        targets.push(serde_json::json!({"table":format!("\"main\".{}",quote(table)),"rows":count,"sha256":hash}));
    }
    targets.sort_by(|a, b| a["table"].as_str().cmp(&b["table"].as_str()));
    let missing: Vec<_> = command
        .required_targets
        .iter()
        .filter(|(schema, table)| schema != "main" || !tables.contains(table))
        .map(|(schema, table)| format!("{}.{}", quote(schema), quote(table)))
        .collect();
    let coverage = command.catalog_error.clone().unwrap_or_else(|| {
        if missing.is_empty() {
            "MATCH".into()
        } else {
            "TARGETS_MISSING".into()
        }
    });
    let catalog: serde_json::Value = serde_json::from_str(&command.catalog).map_err(invalid)?;
    let manifest=serde_json::json!({"version":3,"databaseIdentity":identity,"rowEncoding":"sqlite-value-bytes-v1",
        "catalog":catalog,"coverageMissing":missing,"schema":schema,"targets":targets}).to_string();
    if manifest.len() > 262_144 {
        return Err(StoreError::InvalidQuery);
    }
    Ok((manifest, coverage))
}

fn table_hash(
    connection: &Connection,
    table: &str,
    total: &mut usize,
) -> Result<(usize, String), StoreError> {
    let mut statement = connection
        .prepare(&format!(
            "SELECT * FROM {} LIMIT {}",
            quote(table),
            MAX_ROWS + 1
        ))
        .map_err(db_error)?;
    let columns = statement.column_count();
    let mut rows = statement.query([]).map_err(db_error)?;
    let mut hashes = Vec::new();
    while let Some(row) = rows.next().map_err(db_error)? {
        if hashes.len() >= MAX_ROWS {
            return Err(StoreError::InvalidQuery);
        }
        let mut hash = Sha256::new();
        hash.update(u64::try_from(columns).map_err(invalid)?.to_le_bytes());
        for column in 0..columns {
            match row.get_ref(column).map_err(db_error)? {
                ValueRef::Null => {
                    hash.update([0]);
                    *total = total.saturating_add(1);
                }
                ValueRef::Integer(v) => {
                    hash.update([1]);
                    hash.update(v.to_le_bytes());
                    *total = total.saturating_add(9);
                }
                ValueRef::Real(v) => {
                    hash.update([2]);
                    hash.update(v.to_bits().to_le_bytes());
                    *total = total.saturating_add(9);
                }
                ValueRef::Text(v) | ValueRef::Blob(v) => {
                    *total = total.saturating_add(v.len() + 9);
                    if *total > MAX_BYTES {
                        return Err(StoreError::InvalidQuery);
                    }
                    hash.update([
                        if matches!(row.get_ref(column).map_err(db_error)?, ValueRef::Text(_)) {
                            3
                        } else {
                            4
                        },
                    ]);
                    hash.update(u64::try_from(v.len()).map_err(invalid)?.to_le_bytes());
                    hash.update(v);
                }
            }
            if *total > MAX_BYTES {
                return Err(StoreError::InvalidQuery);
            }
        }
        hashes.push(<[u8; 32]>::from(hash.finalize()));
    }
    hashes.sort_unstable();
    let mut aggregate = Sha256::new();
    for hash in &hashes {
        aggregate.update(hash);
    }
    Ok((hashes.len(), format!("{:x}", aggregate.finalize())))
}
