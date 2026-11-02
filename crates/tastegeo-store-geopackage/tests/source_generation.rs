use rusqlite::Connection;
use tastegeo_datastore_api::{QueryContext, VectorStore};
use tastegeo_store_geopackage::GeoPackageStore;

#[tokio::test]
async fn committed_wal_is_pinned_and_checkpoint_requires_reopen() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("source.gpkg");
    let sample = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packaging/sample-data/data/ne/natural_earth.gpkg");
    std::fs::copy(sample, &path).unwrap();
    let writer = Connection::open(&path).unwrap();
    writer
        .execute_batch(
            "PRAGMA journal_mode=WAL; ALTER TABLE populated_places ADD COLUMN guard_wal TEXT;",
        )
        .unwrap();
    let store = GeoPackageStore::open(&path).unwrap();
    let context = QueryContext::new("committed-wal", 1);
    assert!(
        store
            .schema(&context, "populated_places")
            .await
            .unwrap()
            .attributes
            .iter()
            .any(|a| a.name == "guard_wal")
    );
    writer
        .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
        .unwrap();
    assert!(store.schema(&context, "populated_places").await.is_err());
    let reopened = GeoPackageStore::open(&path).unwrap();
    assert!(
        reopened
            .schema(&context, "populated_places")
            .await
            .unwrap()
            .attributes
            .iter()
            .any(|a| a.name == "guard_wal")
    );
}
