use super::*;

fn enable_wal(path: &Path) -> Connection {
    let db = Connection::open(path).unwrap();
    db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0;")
        .unwrap();
    db
}
fn bundle(path: &Path) -> Vec<Option<Vec<u8>>> {
    ["", "-wal"]
        .iter()
        .map(|suffix| std::fs::read(format!("{}{suffix}", path.display())).ok())
        .collect()
}
async fn count(store: &EditableGeoPackageStore) -> usize {
    store
        .query(&context(), query(None))
        .await
        .unwrap()
        .try_collect::<Vec<_>>()
        .await
        .unwrap()
        .len()
}

#[tokio::test]
async fn wal_preparation_crud_receipts_and_reopen_keep_the_configured_mode() {
    let (_dir, path) = crate::tests::fixture();
    drop(enable_wal(&path)); // Start with no sidecar: opening RW creates it under our lock.
    EditableGeoPackageStore::prepare(&path, GENERATION).unwrap();
    let store = EditableGeoPackageStore::open(&path, GENERATION).unwrap();
    let ctx = context();
    let intent = intent();
    let mut tx = store.begin(&ctx, TransactionMode::ReadWrite).await.unwrap();
    assert!(tx.claim_edit(&intent).await.unwrap().is_none());
    assert_eq!(
        tx.insert(&ctx, "roads", vec![feature("wal")])
            .await
            .unwrap(),
        ["33"]
    );
    tx.record_edit(&intent, "wal-result").await.unwrap();
    tx.commit().await.unwrap();
    let store = EditableGeoPackageStore::open(&path, GENERATION).unwrap();
    assert_eq!(count(&store).await, 33);
    let mut tx = store.begin(&ctx, TransactionMode::ReadWrite).await.unwrap();
    assert_eq!(
        tx.claim_edit(&intent).await.unwrap().unwrap().result,
        "wal-result"
    );
    tx.rollback().await.unwrap();
    let mut tx = store.begin(&ctx, TransactionMode::ReadWrite).await.unwrap();
    assert_eq!(
        tx.update(
            &ctx,
            query(Some("33")),
            BTreeMap::from([("name".into(), Value::String("updated".into()))])
        )
        .await
        .unwrap(),
        1
    );
    tx.commit().await.unwrap();
    let mut tx = store.begin(&ctx, TransactionMode::ReadWrite).await.unwrap();
    assert_eq!(tx.delete(&ctx, query(Some("33"))).await.unwrap(), 1);
    tx.commit().await.unwrap();
    assert_eq!(count(&store).await, 32);
    let mode: String = Connection::open(&path)
        .unwrap()
        .query_row("PRAGMA journal_mode", [], |r| r.get(0))
        .unwrap();
    assert_eq!(mode, "wal");
}

#[tokio::test]
async fn wal_spill_rollback_includes_receipts_without_exposing_uncommitted_rows() {
    let (_dir, path) = crate::tests::fixture();
    let keeper = enable_wal(&path);
    EditableGeoPackageStore::initialize(&path, GENERATION).unwrap();
    let store = EditableGeoPackageStore::open(&path, GENERATION).unwrap();
    let before = store.snapshot().unwrap();
    let ctx = context();
    let intent = intent();
    let mut tx = store.begin(&ctx, TransactionMode::ReadWrite).await.unwrap();
    tx.claim_edit(&intent).await.unwrap();
    let mut large = feature("uncommitted");
    large
        .values
        .insert("payload".into(), Value::Binary(vec![9; 3 * 1024 * 1024]));
    tx.insert(&ctx, "roads", vec![large]).await.unwrap();
    tx.record_edit(&intent, "must-rollback").await.unwrap();
    // Concurrent pinned readers may fail closed while the source bundle changes; never see it.
    if let Ok(stream) = store.query(&ctx, query(None)).await
        && let Ok(rows) = stream.try_collect::<Vec<_>>().await
    {
        assert_eq!(rows.len(), 32);
    }
    tx.rollback().await.unwrap();
    assert_eq!(count(&store).await, 32);
    committed_snapshot::equal(&before, &store.snapshot().unwrap()).unwrap();
    let mut tx = store.begin(&ctx, TransactionMode::ReadOnly).await.unwrap();
    assert!(tx.edit_receipt(&intent.key).await.unwrap().is_none());
    tx.rollback().await.unwrap();
    drop(keeper);
}

#[test]
fn wal_wrong_fence_prepare_and_open_preserve_main_and_committed_sidecar() {
    let (_dir, path) = crate::tests::fixture();
    let _keeper = enable_wal(&path);
    EditableGeoPackageStore::initialize(&path, GENERATION).unwrap();
    let before = bundle(&path);
    let wrong = "1d6e8c6c-8681-4bf4-a78d-099900000001";
    assert!(EditableGeoPackageStore::open(&path, wrong).is_err());
    assert_eq!(bundle(&path), before);
    assert!(EditableGeoPackageStore::prepare(&path, wrong).is_err());
    assert_eq!(bundle(&path), before);
    assert!(EditableGeoPackageStore::initialize(&path, wrong).is_err());
    assert_eq!(bundle(&path), before);
}

#[test]
fn wal_deferred_reader_keeps_the_view_validated_before_a_concurrent_commit() {
    let (_dir, path) = crate::tests::fixture();
    let writer = enable_wal(&path);
    EditableGeoPackageStore::initialize(&path, GENERATION).unwrap();
    let before = GeoPackageStore::open(&path).unwrap();
    let reader = writable_connection(&path).unwrap();
    reader.execute_batch("BEGIN").unwrap();
    committed_snapshot::verify_under_lock(
        &reader,
        &path,
        &before,
        &tokio_util::sync::CancellationToken::new(),
    )
    .unwrap();
    let original: String = read_only(&before.path)
        .unwrap()
        .query_row("SELECT name FROM roads WHERE fid=1", [], |r| r.get(0))
        .unwrap();
    writer
        .execute(
            "UPDATE roads SET name='concurrent-after-validation' WHERE fid=1",
            [],
        )
        .unwrap();
    let observed: String = reader
        .query_row("SELECT name FROM roads WHERE fid=1", [], |r| r.get(0))
        .unwrap();
    assert_eq!(observed, original);
    reader.execute_batch("ROLLBACK").unwrap();
}

#[tokio::test]
async fn wal_external_commit_and_checkpoint_do_not_refresh_a_stale_edit_target() {
    let (_dir, path) = crate::tests::fixture();
    let writer = enable_wal(&path);
    EditableGeoPackageStore::initialize(&path, GENERATION).unwrap();
    let store = EditableGeoPackageStore::open(&path, GENERATION).unwrap();
    writer
        .execute("UPDATE roads SET name='external' WHERE fid=1", [])
        .unwrap();
    assert!(
        store
            .begin(&context(), TransactionMode::ReadWrite)
            .await
            .is_err()
    );
    let store = EditableGeoPackageStore::open(&path, GENERATION).unwrap();
    writer
        .execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")
        .unwrap();
    assert!(
        store
            .begin(&context(), TransactionMode::ReadWrite)
            .await
            .is_err()
    );
    let fresh = EditableGeoPackageStore::open(&path, GENERATION).unwrap();
    let mut tx = fresh
        .begin(&context(), TransactionMode::ReadWrite)
        .await
        .unwrap();
    assert_eq!(tx.delete(&context(), query(Some("1"))).await.unwrap(), 1);
    tx.rollback().await.unwrap();
    assert_eq!(count(&fresh).await, 32);
}

#[tokio::test]
async fn wal_same_key_waits_for_commit_and_cancelled_waiter_does_not_write() {
    let (_dir, path) = crate::tests::fixture();
    let _keeper = enable_wal(&path);
    EditableGeoPackageStore::initialize(&path, GENERATION).unwrap();
    let store = EditableGeoPackageStore::open(&path, GENERATION).unwrap();
    let ctx = context();
    let intent = intent();
    let mut first = store.begin(&ctx, TransactionMode::ReadWrite).await.unwrap();
    first.claim_edit(&intent).await.unwrap();
    first
        .insert(&ctx, "roads", vec![feature("one")])
        .await
        .unwrap();
    let pending_store = store.clone();
    let pending_ctx = ctx.clone();
    let pending_intent = intent.clone();
    let mut pending = tokio::spawn(async move {
        let mut tx = pending_store
            .begin(&pending_ctx, TransactionMode::ReadWrite)
            .await
            .unwrap();
        let result = tx
            .claim_edit(&pending_intent)
            .await
            .unwrap()
            .unwrap()
            .result;
        tx.rollback().await.unwrap();
        result
    });
    assert!(
        tokio::time::timeout(Duration::from_millis(50), &mut pending)
            .await
            .is_err()
    );
    let mut cancelled = ctx.clone();
    cancelled.cancellation = tokio_util::sync::CancellationToken::new();
    cancelled.cancellation.cancel();
    assert!(matches!(
        store.begin(&cancelled, TransactionMode::ReadWrite).await,
        Err(StoreError::Cancelled)
    ));
    first.record_edit(&intent, "one-result").await.unwrap();
    first.commit().await.unwrap();
    assert_eq!(pending.await.unwrap(), "one-result");
    assert_eq!(count(&store).await, 33);
}

fn crashed_wal(path: &Path) {
    #[cfg(windows)]
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    let ready = path.with_extension("ready");
    let mut cmd = Command::new(std::env::current_exe().unwrap());
    cmd.args([
        "--ignored",
        "--exact",
        "editing::tests::crash_tests::hot_journal_worker",
    ])
    .env("TASTEGEO_GPKG_CRASH_PATH", path)
    .env("TASTEGEO_GPKG_CRASH_READY", &ready)
    .env("TASTEGEO_GPKG_CRASH_WAL", "true")
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    let mut child = cmd.spawn().unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    while !ready.exists()
        && std::time::Instant::now() < deadline
        && child.try_wait().unwrap().is_none()
    {
        std::thread::sleep(Duration::from_millis(10));
    }
    let observed = ready.exists();
    let _ = child.kill();
    child.wait().unwrap();
    assert!(observed, "WAL worker did not reach its uncommitted spill");
    let wal = std::fs::read(format!("{}-wal", path.display())).unwrap();
    assert!(wal.len() > 2 * 1024 * 1024);
    assert!(matches!(&wal[..4], [0x37, 0x7f, 0x06, 0x82 | 0x83]));
}

#[tokio::test]
async fn wal_crash_keeps_only_committed_rows_and_receipts_and_can_write_again() {
    let (_dir, path) = crate::tests::fixture();
    let keeper = enable_wal(&path);
    keeper
        .execute_batch("CREATE TABLE crash_spill(id INTEGER PRIMARY KEY,payload BLOB)")
        .unwrap();
    EditableGeoPackageStore::initialize(&path, GENERATION).unwrap();
    let before = GeoPackageStore::open(&path).unwrap();
    crashed_wal(&path);
    let crashed = bundle(&path);
    assert!(
        EditableGeoPackageStore::prepare(&path, "1d6e8c6c-8681-4bf4-a78d-099900000001").is_err()
    );
    assert_eq!(bundle(&path), crashed);
    let store = EditableGeoPackageStore::open(&path, GENERATION).unwrap();
    committed_snapshot::equal(&before, &store.snapshot().unwrap()).unwrap();
    assert_eq!(count(&store).await, 32);
    let ctx = context();
    let mut tx = store.begin(&ctx, TransactionMode::ReadWrite).await.unwrap();
    assert!(tx.edit_receipt("wal-crash").await.unwrap().is_none());
    tx.insert(&ctx, "roads", vec![feature("after-crash")])
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(count(&store).await, 33);
}
