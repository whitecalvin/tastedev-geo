use super::*;
use crate::EditableShapefileStore;
use sha2::{Digest, Sha256};
use tastegeo_datastore_api::{
    EditRecoveryCommand, EditRecoveryState, QueryContext, TransactionMode, VectorStore,
};
fn command(action: &str, state: Option<&EditRecoveryState>) -> EditRecoveryCommand {
    EditRecoveryCommand {
        next_revision: uuid::Uuid::new_v4().to_string(),
        action: action.into(),
        revision: state.map_or_else(String::new, |s| s.revision.clone()),
        generation: uuid::Uuid::new_v4().to_string(),
        actor: "operator".into(),
        external_generation: intent().generation,
        expected_manifest: String::new(),
        recovery_set: String::new(),
        trusted_set_digest: String::new(),
        observed_backup_digest: String::new(),
        restore_completed: false,
        catalog: serde_json::json!({"fingerprint":"a".repeat(64),"layers":["demo:rows"]})
            .to_string(),
        required_targets: vec![("main".into(), "rows".into())],
        catalog_error: None,
    }
}
async fn apply(
    store: &EditableShapefileStore,
    c: &EditRecoveryCommand,
) -> Result<EditRecoveryState, StoreError> {
    let context = QueryContext::new("shape-recovery", 20);
    let mode = if c.action == "status" {
        TransactionMode::ReadOnly
    } else {
        TransactionMode::ReadWrite
    };
    let mut tx = store.begin_recovery(&context, mode).await?;
    match tx.edit_recovery(c).await {
        Ok(s) => {
            if mode == TransactionMode::ReadOnly {
                tx.rollback().await?;
            } else {
                tx.commit().await?;
            }
            Ok(s)
        }
        Err(e) => {
            tx.rollback().await?;
            Err(e)
        }
    }
}
fn bound(
    action: &str,
    state: &EditRecoveryState,
    base: &EditRecoveryState,
    anchor: &str,
    external: &str,
) -> EditRecoveryCommand {
    let mut c = command(action, Some(state));
    c.expected_manifest = base.manifest_digest.clone().unwrap();
    c.trusted_set_digest = anchor.into();
    c.external_generation = external.into();
    c
}
fn trusted_set(base: &EditRecoveryState) -> (String, String) {
    let manifest: serde_json::Value =
        serde_json::from_str(base.manifest.as_ref().unwrap()).unwrap();
    let set=serde_json::json!({"version":1,"backupSha256":"b".repeat(64),"manifestSha256":base.manifest_digest,"databaseIdentity":manifest["databaseIdentity"],"catalogFingerprint":manifest["catalog"]["fingerprint"],"targets":manifest["targets"].as_array().unwrap().iter().map(|t|t["table"].clone()).collect::<Vec<_>>()}).to_string();
    let anchor = format!("{:x}", Sha256::digest(set.as_bytes()));
    (set, anchor)
}

#[tokio::test]
async fn maintenance_capture_rotation_and_resume_preserve_set_anchor_and_block_old_fence() {
    let (dir, path) = fixture();
    let generation = intent().generation;
    EditableShapefileStore::prepare(dir.path(), &path, &generation).unwrap();
    let store = EditableShapefileStore::open_within(dir.path(), &path, &generation).unwrap();
    let initial = apply(&store, &command("status", None)).await.unwrap();
    assert_eq!(initial.phase, "normal");
    let begin = command("begin", Some(&initial));
    let maintenance = apply(&store, &begin).await.unwrap();
    assert!(apply(&store, &begin).await.is_err());
    let mut context = QueryContext::new("blocked-write", 20);
    context.recovery_generation = Some(generation.clone());
    assert!(
        store
            .begin(&context, TransactionMode::ReadWrite)
            .await
            .is_err()
    );
    let captured = apply(&store, &command("capture", Some(&maintenance)))
        .await
        .unwrap();
    assert_eq!(captured.check.as_deref(), Some("CAPTURED_KEEP_EXTERNALLY"));
    let (set, anchor) = trusted_set(&captured);
    let mut confirm = bound(
        "confirm_restore",
        &captured,
        &captured,
        &anchor,
        &generation,
    );
    confirm.recovery_set = set;
    confirm.restore_completed = true;
    confirm.observed_backup_digest = "b".repeat(64);
    let confirmed = apply(&store, &confirm).await.unwrap();
    let mut rotate = bound("rotate", &confirmed, &captured, &anchor, &generation);
    let next = rotate.generation.clone();
    let rotated = apply(&store, &rotate).await.unwrap();
    assert_eq!(rotated.phase, "needs_verification");
    assert!(
        store
            .begin(&context, TransactionMode::ReadWrite)
            .await
            .is_err()
    );
    rotate.revision.clone_from(&rotated.revision);
    rotate.next_revision = uuid::Uuid::new_v4().to_string();
    assert!(apply(&store, &rotate).await.is_err());
    let verified = apply(
        &store,
        &bound("verify", &rotated, &captured, &anchor, &next),
    )
    .await
    .unwrap();
    assert_eq!(verified.phase, "verified");
    assert_eq!(verified.check.as_deref(), Some("MATCH"));
    let resumed = apply(
        &store,
        &bound("resume", &verified, &captured, &anchor, &next),
    )
    .await
    .unwrap();
    assert_eq!(resumed.phase, "normal");
    assert!(
        store
            .begin(&context, TransactionMode::ReadWrite)
            .await
            .is_err()
    );
    let current = EditableShapefileStore::open_within(dir.path(), &path, &next).unwrap();
    context.recovery_generation = Some(next);
    current
        .begin(&context, TransactionMode::ReadWrite)
        .await
        .unwrap()
        .rollback()
        .await
        .unwrap();
}

#[tokio::test]
async fn changed_bundle_after_verification_blocks_resume_without_adopting_new_baseline() {
    let (dir, path) = fixture();
    let generation = intent().generation;
    EditableShapefileStore::prepare(dir.path(), &path, &generation).unwrap();
    let store = EditableShapefileStore::open_within(dir.path(), &path, &generation).unwrap();
    let initial = apply(&store, &command("status", None)).await.unwrap();
    let maintenance = apply(&store, &command("begin", Some(&initial)))
        .await
        .unwrap();
    let captured = apply(&store, &command("capture", Some(&maintenance)))
        .await
        .unwrap();
    let (set, anchor) = trusted_set(&captured);
    let mut confirm = bound(
        "confirm_restore",
        &captured,
        &captured,
        &anchor,
        &generation,
    );
    confirm.recovery_set = set;
    confirm.restore_completed = true;
    confirm.observed_backup_digest = "b".repeat(64);
    let confirmed = apply(&store, &confirm).await.unwrap();
    let rotate = bound("rotate", &confirmed, &captured, &anchor, &generation);
    let next = rotate.generation.clone();
    let rotated = apply(&store, &rotate).await.unwrap();
    let verified = apply(
        &store,
        &bound("verify", &rotated, &captured, &anchor, &next),
    )
    .await
    .unwrap();
    let dbf = path.with_extension("dbf");
    let original = std::fs::read(&dbf).unwrap();
    let mut changed = original.clone();
    let header = usize::from(u16::from_le_bytes([changed[8], changed[9]]));
    changed[header + 1] = b'X';
    std::fs::write(&dbf, &changed).unwrap();
    let rejected = apply(
        &store,
        &bound("resume", &verified, &captured, &anchor, &next),
    )
    .await
    .unwrap();
    assert_eq!(rejected.phase, "needs_verification");
    assert_eq!(rejected.check.as_deref(), Some("CONTENT_MISMATCH"));
    assert_eq!(rejected.manifest, captured.manifest);
    assert_eq!(std::fs::read(&dbf).unwrap(), changed);
    std::fs::write(&dbf, original).unwrap();
    let verified = apply(
        &store,
        &bound("verify", &rejected, &captured, &anchor, &next),
    )
    .await
    .unwrap();
    assert_eq!(verified.check.as_deref(), Some("MATCH"));
    let mut catalog_changed = bound("resume", &verified, &captured, &anchor, &next);
    catalog_changed.catalog = serde_json::json!({"fingerprint":"c".repeat(64)}).to_string();
    let blocked = apply(&store, &catalog_changed).await.unwrap();
    assert_eq!(blocked.phase, "needs_verification");
    assert_eq!(blocked.check.as_deref(), Some("CATALOG_CHANGED"));
}

#[test]
fn only_explicit_prepare_migrates_legacy_and_current_metadata_loss_is_not_repaired() {
    let (dir, path) = fixture();
    let generation = intent().generation;
    EditableShapefileStore::prepare(dir.path(), &path, &generation).unwrap();
    let before = ledger::manifest(&path, &CancellationToken::new()).unwrap();
    let c = ledger::connection(&ledger::path(&path), true).unwrap();
    c.execute_batch("DROP TABLE tastegeo_shape_recovery;DROP TABLE tastegeo_shape_recovery_events;ALTER TABLE tastegeo_shape_control DROP COLUMN recovery_version").unwrap();
    drop(c);
    assert!(EditableShapefileStore::open_within(dir.path(), &path, &generation).is_err());
    EditableShapefileStore::prepare(dir.path(), &path, &generation).unwrap();
    EditableShapefileStore::open_within(dir.path(), &path, &generation).unwrap();
    assert_eq!(
        ledger::manifest(&path, &CancellationToken::new()).unwrap(),
        before
    );
    let read = ledger::connection(&ledger::path(&path), false).unwrap();
    assert_eq!(
        crate::editing::recovery::load(&read, &path)
            .unwrap()
            .1
            .phase,
        "maintenance"
    );
    drop(read);
    let c = ledger::connection(&ledger::path(&path), true).unwrap();
    c.execute_batch("DROP TABLE tastegeo_shape_recovery")
        .unwrap();
    drop(c);
    let bytes = std::fs::read(ledger::path(&path)).unwrap();
    assert!(EditableShapefileStore::prepare(dir.path(), &path, &generation).is_err());
    assert_eq!(std::fs::read(ledger::path(&path)).unwrap(), bytes);
}

#[test]
fn restored_private_trigger_is_rejected_before_preparation_changes_anything() {
    let (dir, path) = fixture();
    let generation = intent().generation;
    EditableShapefileStore::prepare(dir.path(), &path, &generation).unwrap();
    let c = ledger::connection(&ledger::path(&path), true).unwrap();
    c.execute_batch("CREATE TRIGGER sqliteXunexpected AFTER UPDATE ON tastegeo_shape_control BEGIN DELETE FROM tastegeo_shape_receipts; END").unwrap();
    drop(c);
    let db = std::fs::read(ledger::path(&path)).unwrap();
    let raw = std::fs::read(&path).unwrap();
    assert!(EditableShapefileStore::prepare(dir.path(), &path, &generation).is_err());
    assert_eq!(std::fs::read(ledger::path(&path)).unwrap(), db);
    assert_eq!(std::fs::read(&path).unwrap(), raw);
}

#[tokio::test]
async fn reopened_mismatched_restore_keeps_operator_entry_and_denies_features() {
    let (dir, path) = fixture();
    let generation = intent().generation;
    EditableShapefileStore::prepare(dir.path(), &path, &generation).unwrap();
    let store = EditableShapefileStore::open_within(dir.path(), &path, &generation).unwrap();
    let status = apply(&store, &command("status", None)).await.unwrap();
    let maintenance = apply(&store, &command("begin", Some(&status)))
        .await
        .unwrap();
    let captured = apply(&store, &command("capture", Some(&maintenance)))
        .await
        .unwrap();
    let (set, anchor) = trusted_set(&captured);
    let mut confirm = bound(
        "confirm_restore",
        &captured,
        &captured,
        &anchor,
        &generation,
    );
    confirm.recovery_set = set;
    confirm.restore_completed = true;
    confirm.observed_backup_digest = "b".repeat(64);
    let confirmed = apply(&store, &confirm).await.unwrap();
    let rotate = bound("rotate", &confirmed, &captured, &anchor, &generation);
    let next = rotate.generation.clone();
    let rotated = apply(&store, &rotate).await.unwrap();
    drop(store);
    let dbf = path.with_extension("dbf");
    let original = std::fs::read(&dbf).unwrap();
    let mut changed = original.clone();
    let header = usize::from(u16::from_le_bytes([changed[8], changed[9]]));
    changed[header + 1] = b'X';
    std::fs::write(&dbf, changed).unwrap();
    let restarted = EditableShapefileStore::open_within(dir.path(), &path, &next).unwrap();
    let mut context = QueryContext::new("reopened-mismatch", 20);
    context.recovery_generation = Some(next.clone());
    assert_eq!(restarted.feature_types(&context).await.unwrap().len(), 1);
    assert!(
        restarted
            .begin(&context, TransactionMode::ReadWrite)
            .await
            .is_err()
    );
    let q = tastegeo_datastore_api::Query {
        type_name: "rows".into(),
        properties: None,
        predicate: None,
        bbox: None,
        sort: vec![],
        offset: 0,
        limit: None,
    };
    assert!(restarted.query(&context, q).await.is_err());
    let visible = apply(&restarted, &command("status", None)).await.unwrap();
    assert_eq!(visible.check.as_deref(), Some("CONTENT_MISMATCH"));
    assert_eq!(visible.revision, rotated.revision);
    let rejected = apply(
        &restarted,
        &bound("verify", &rotated, &captured, &anchor, &next),
    )
    .await
    .unwrap();
    assert_eq!(rejected.check.as_deref(), Some("CONTENT_MISMATCH"));
    drop(restarted);
    std::fs::write(&dbf, original).unwrap();
    let restarted = EditableShapefileStore::open_within(dir.path(), &path, &next).unwrap();
    let verified = apply(
        &restarted,
        &bound("verify", &rejected, &captured, &anchor, &next),
    )
    .await
    .unwrap();
    let resumed = apply(
        &restarted,
        &bound("resume", &verified, &captured, &anchor, &next),
    )
    .await
    .unwrap();
    assert_eq!(resumed.phase, "normal");
    restarted
        .begin(&context, TransactionMode::ReadWrite)
        .await
        .unwrap()
        .rollback()
        .await
        .unwrap();
}

#[tokio::test]
async fn missing_shp_at_reopen_retains_schema_and_source_unavailable_diagnosis() {
    let (dir, path) = fixture();
    let generation = intent().generation;
    EditableShapefileStore::prepare(dir.path(), &path, &generation).unwrap();
    std::fs::remove_file(&path).unwrap();
    let store = EditableShapefileStore::open_within(dir.path(), &path, &generation).unwrap();
    let context = QueryContext::new("missing-component", 20);
    assert_eq!(store.feature_types(&context).await.unwrap().len(), 1);
    let status = apply(&store, &command("status", None)).await.unwrap();
    assert_eq!(status.check.as_deref(), Some("SOURCE_UNAVAILABLE"));
    let maintained = apply(&store, &command("begin", Some(&status)))
        .await
        .unwrap();
    assert_eq!(maintained.phase, "maintenance");
    assert!(!path.exists());
}
