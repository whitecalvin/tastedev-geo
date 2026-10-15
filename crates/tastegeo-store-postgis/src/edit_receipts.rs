//! Operator-installed receipt table; no runtime DDL or automatic pruning.
use tastegeo_datastore_api::{EditIntent, EditReceipt, StoreError};
use tokio_postgres::Client;

pub(super) async fn lookup(client: &Client, key: &str) -> Result<Option<EditReceipt>, StoreError> {
    client
        .query_opt(
            "SELECT scope, digest, result FROM tastegeo_edit.operations WHERE key=$1",
            &[&key],
        )
        .await
        .map(|row| {
            row.map(|r| EditReceipt {
                scope: r.get(0),
                digest: r.get(1),
                result: r.get(2),
            })
        })
        .map_err(|_| StoreError::TransactionFailed)
}
pub(super) async fn claim(
    client: &Client,
    intent: &EditIntent,
) -> Result<Option<EditReceipt>, StoreError> {
    client
        .query_one(
            "SELECT pg_advisory_xact_lock(hashtextextended('tastegeo.edit.' || $1::text, 0))",
            &[&intent.key],
        )
        .await
        .map_err(|_| StoreError::TransactionFailed)?;
    lookup(client, &intent.key).await
}
pub(super) async fn record(
    client: &Client,
    intent: &EditIntent,
    result: &str,
) -> Result<(), StoreError> {
    if result.len() > 1_048_576 {
        return Err(StoreError::TransactionFailed);
    }
    client
        .execute(
            "INSERT INTO tastegeo_edit.operations(key,scope,digest,result) VALUES($1,$2,$3,$4)",
            &[&intent.key, &intent.scope, &intent.digest, &result],
        )
        .await
        .map(|_| ())
        .map_err(|_| StoreError::TransactionFailed)
}
