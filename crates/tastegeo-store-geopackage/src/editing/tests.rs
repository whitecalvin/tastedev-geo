use super::*;
mod crash_tests;
mod dimension_tests;
mod recovery_tests;
mod wal_tests;
use futures_util::TryStreamExt;
use tastegeo_datastore_api::Predicate;
use tastegeo_geometry::Coordinate;

const GENERATION: &str = "f628403a-5181-48d9-ab04-a28600000001";

#[tokio::test]
async fn concurrent_same_key_waits_for_commit_then_returns_the_original_result() {
    let (_directory, _path, store) = prepared();
    let context = context();
    let intent = intent();
    let mut first = store
        .begin(&context, TransactionMode::ReadWrite)
        .await
        .unwrap();
    assert!(first.claim_edit(&intent).await.unwrap().is_none());
    first
        .insert(&context, "roads", vec![feature("one-only")])
        .await
        .unwrap();
    let entered = Arc::new(tokio::sync::Notify::new());
    let started = entered.clone();
    let second_store = store.clone();
    let second_context = context.clone();
    let second_intent = intent.clone();
    let mut second = tokio::spawn(async move {
        started.notify_one();
        let mut transaction = second_store
            .begin(&second_context, TransactionMode::ReadWrite)
            .await
            .unwrap();
        let receipt = transaction
            .claim_edit(&second_intent)
            .await
            .unwrap()
            .unwrap();
        transaction.rollback().await.unwrap();
        receipt.result
    });
    entered.notified().await;
    assert!(
        tokio::time::timeout(Duration::from_millis(50), &mut second)
            .await
            .is_err()
    );
    first.record_edit(&intent, "one-result").await.unwrap();
    first.commit().await.unwrap();
    assert_eq!(second.await.unwrap(), "one-result");
    let rows: Vec<_> = store
        .query(&context, query(None))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(rows.len(), 33);
}

#[tokio::test]
async fn rtree_triggers_and_large_rollback_keep_index_and_current_reader_consistent() {
    let (_directory, path) = crate::tests::complete_rtree_fixture(false);
    EditableGeoPackageStore::initialize(&path, GENERATION).unwrap();
    let store = EditableGeoPackageStore::open(&path, GENERATION).unwrap();
    let context = context();
    let mut transaction = store
        .begin(&context, TransactionMode::ReadWrite)
        .await
        .unwrap();
    transaction
        .insert(&context, "roads", vec![feature("indexed")])
        .await
        .unwrap();
    transaction.commit().await.unwrap();
    let connection = Connection::open(&path).unwrap();
    let coordinate: f64 = connection
        .query_row("SELECT minx FROM rtree_roads_geom WHERE id=33", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(coordinate, 127.0);
    drop(connection);
    let mut transaction = store
        .begin(&context, TransactionMode::ReadWrite)
        .await
        .unwrap();
    let mut large = feature("rolled-back");
    large
        .values
        .insert("payload".into(), Value::Binary(vec![7; 3 * 1024 * 1024]));
    transaction
        .insert(&context, "roads", vec![large])
        .await
        .unwrap();
    transaction.rollback().await.unwrap();
    let rows: Vec<_> = store
        .query(&context, query(None))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(rows.len(), 33);
    let connection = Connection::open(&path).unwrap();
    assert_eq!(
        connection
            .query_row("SELECT count(*) FROM rtree_roads_geom", [], |row| row
                .get::<_, i64>(0))
            .unwrap(),
        33
    );
}
fn context() -> QueryContext {
    let mut context = QueryContext::new("gpkg-owned-edit", 100);
    context.recovery_generation = Some(GENERATION.into());
    context
}
fn query(id: Option<&str>) -> Query {
    Query {
        type_name: "roads".into(),
        properties: None,
        predicate: id.map(|id| Predicate::ResourceId(id.into())),
        bbox: None,
        sort: vec![],
        offset: 0,
        limit: None,
    }
}
fn feature(name: &str) -> Feature {
    Feature {
        id: "new-1".into(),
        values: BTreeMap::from([
            ("name".into(), Value::String(name.into())),
            ("lanes".into(), Value::Int64(3)),
            (
                "observed_at".into(),
                Value::DateTime("2026-11-10T00:00:00.000Z".into()),
            ),
            (
                "geom".into(),
                Value::Geometry(Geometry::Point(Some(Coordinate::xy(127.0, 37.0)))),
            ),
        ]),
    }
}
fn intent() -> EditIntent {
    EditIntent {
        generation: GENERATION.into(),
        key: "owned-edit-1".into(),
        scope: "account-A.connection-A.roads".into(),
        digest: "a".repeat(64),
    }
}
fn prepared() -> (tempfile::TempDir, PathBuf, EditableGeoPackageStore) {
    let (directory, path) = crate::tests::fixture();
    EditableGeoPackageStore::initialize(&path, GENERATION).unwrap();
    let store = EditableGeoPackageStore::open(&path, GENERATION).unwrap();
    (directory, path, store)
}

#[tokio::test]
async fn explicit_preparation_preserves_readonly_default_and_rejects_wrong_generation() {
    let (_directory, path) = crate::tests::fixture();
    let original = std::fs::read(&path).unwrap();
    let store = GeoPackageStore::open(&path).unwrap();
    assert!(
        store
            .begin(&context(), TransactionMode::ReadWrite)
            .await
            .is_err()
    );
    assert!(EditableGeoPackageStore::open(&path, GENERATION).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), original);
    EditableGeoPackageStore::initialize(&path, GENERATION).unwrap();
    let prepared = std::fs::read(&path).unwrap();
    assert!(EditableGeoPackageStore::initialize(&path, "different-generation").is_err());
    assert!(EditableGeoPackageStore::open(&path, "different-generation").is_err());
    assert_eq!(std::fs::read(&path).unwrap(), prepared);
    assert_eq!(
        GeoPackageStore::open(&path)
            .unwrap()
            .feature_types(&context())
            .await
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test]
async fn committed_insert_update_delete_refresh_readers_and_keep_sqlite_identity() {
    let (_directory, path, store) = prepared();
    let context = context();
    let mut transaction = store
        .begin(&context, TransactionMode::ReadWrite)
        .await
        .unwrap();
    let ids = transaction
        .insert(&context, "roads", vec![feature("created")])
        .await
        .unwrap();
    assert_eq!(ids, ["33"]);
    let inserted: Vec<_> = transaction
        .query(&context, query(Some("33")))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(inserted[0].values["name"], Value::String("created".into()));
    assert_eq!(
        transaction
            .update(
                &context,
                query(Some("33")),
                BTreeMap::from([("name".into(), Value::String("updated".into()))])
            )
            .await
            .unwrap(),
        1
    );
    transaction.commit().await.unwrap();
    let rows: Vec<_> = store
        .query(&context, query(Some("33")))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(rows[0].values["name"], Value::String("updated".into()));
    assert_eq!(rows[0].values["fid"], Value::Int64(33));
    let metadata = Connection::open(&path).unwrap();
    let bounds: (f64, f64) = metadata
        .query_row(
            "SELECT max_x,max_y FROM gpkg_contents WHERE table_name='roads'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(bounds, (127.0, 37.0));
    drop(metadata);
    let mut transaction = store
        .begin(&context, TransactionMode::ReadWrite)
        .await
        .unwrap();
    assert_eq!(
        transaction
            .delete(&context, query(Some("33")))
            .await
            .unwrap(),
        1
    );
    transaction.commit().await.unwrap();
    let rows: Vec<_> = store
        .query(&context, query(Some("33")))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(rows, [] as [Feature; 0]);
}

#[tokio::test]
async fn edit_result_and_data_are_atomic_and_replay_cannot_mutate_or_cross_accounts() {
    let (_directory, path, store) = prepared();
    let context = context();
    let intent = intent();
    let mut transaction = store
        .begin(&context, TransactionMode::ReadWrite)
        .await
        .unwrap();
    assert!(transaction.claim_edit(&intent).await.unwrap().is_none());
    transaction
        .insert(&context, "roads", vec![feature("must-rollback")])
        .await
        .unwrap();
    assert!(transaction.commit().await.is_err());
    let reopened = EditableGeoPackageStore::open(&path, GENERATION).unwrap();
    let mut transaction = reopened
        .begin(&context, TransactionMode::ReadWrite)
        .await
        .unwrap();
    assert!(transaction.claim_edit(&intent).await.unwrap().is_none());
    assert_eq!(
        transaction
            .insert(&context, "roads", vec![feature("committed")])
            .await
            .unwrap(),
        ["33"]
    );
    transaction
        .record_edit(&intent, "{\"inserted\":1}")
        .await
        .unwrap();
    transaction.commit().await.unwrap();
    let reopened = EditableGeoPackageStore::open(&path, GENERATION).unwrap();
    let mut replay = reopened
        .begin(&context, TransactionMode::ReadWrite)
        .await
        .unwrap();
    assert_eq!(
        replay.claim_edit(&intent).await.unwrap().unwrap().result,
        "{\"inserted\":1}"
    );
    assert!(
        replay
            .insert(&context, "roads", vec![feature("duplicate")])
            .await
            .is_err()
    );
    replay.rollback().await.unwrap();
    let mut other = intent.clone();
    other.scope = "account-B.connection-A.roads".into();
    let mut transaction = reopened
        .begin(&context, TransactionMode::ReadWrite)
        .await
        .unwrap();
    assert!(transaction.claim_edit(&other).await.is_err());
    transaction.rollback().await.unwrap();
    let rows: Vec<_> = reopened
        .query(&context, query(None))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(rows.len(), 33);
}

#[tokio::test]
async fn failed_batch_rolls_back_every_row_and_receipt_even_if_commit_is_attempted() {
    let (_directory, path, store) = prepared();
    let context = context();
    let intent = intent();
    let mut transaction = store
        .begin(&context, TransactionMode::ReadWrite)
        .await
        .unwrap();
    transaction.claim_edit(&intent).await.unwrap();
    let mut invalid = feature("invalid");
    invalid
        .values
        .insert("active".into(), Value::String("wrong type".into()));
    assert!(
        transaction
            .insert(&context, "roads", vec![feature("staged"), invalid])
            .await
            .is_err()
    );
    assert!(transaction.record_edit(&intent, "success").await.is_err());
    assert!(transaction.commit().await.is_err());
    let reopened = EditableGeoPackageStore::open(&path, GENERATION).unwrap();
    let mut transaction = reopened
        .begin(&context, TransactionMode::ReadOnly)
        .await
        .unwrap();
    assert!(
        transaction
            .edit_receipt(&intent.key)
            .await
            .unwrap()
            .is_none()
    );
    let rows: Vec<_> = transaction
        .query(&context, query(None))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(rows.len(), 32);
    transaction.rollback().await.unwrap();
}

#[tokio::test]
async fn key_changes_cancelled_waiters_and_replaced_sources_fail_closed() {
    let (_directory, path, store) = prepared();
    let context = context();
    let transaction = store
        .begin(&context, TransactionMode::ReadWrite)
        .await
        .unwrap();
    let mut cancelled = context.clone();
    cancelled.cancellation = tokio_util::sync::CancellationToken::new();
    let token = cancelled.cancellation.clone();
    let cloned = store.clone();
    let pending =
        tokio::spawn(async move { cloned.begin(&cancelled, TransactionMode::ReadWrite).await });
    token.cancel();
    assert!(matches!(pending.await.unwrap(), Err(StoreError::Cancelled)));
    transaction.rollback().await.unwrap();
    let mut transaction = store
        .begin(&context, TransactionMode::ReadWrite)
        .await
        .unwrap();
    assert!(
        transaction
            .update(
                &context,
                query(Some("1")),
                BTreeMap::from([("fid".into(), Value::Int64(99))])
            )
            .await
            .is_err()
    );
    transaction.rollback().await.unwrap();
    let mut wrong = context.clone();
    wrong.recovery_generation = Some("old-generation".into());
    assert!(
        store
            .begin(&wrong, TransactionMode::ReadWrite)
            .await
            .is_err()
    );
    let replacement = path.with_file_name("replacement.gpkg");
    std::fs::copy(&path, &replacement).unwrap();
    std::fs::remove_file(&path).unwrap();
    std::fs::rename(&replacement, &path).unwrap();
    assert!(
        store
            .begin(&context, TransactionMode::ReadWrite)
            .await
            .is_err()
    );
}
