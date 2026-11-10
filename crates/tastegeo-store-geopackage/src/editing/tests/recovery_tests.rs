use super::*;
use sha2::{Digest, Sha256};
use tastegeo_datastore_api::{EditRecoveryCommand, EditRecoveryState};
use uuid::Uuid;

#[test]
fn legacy_migration_rejects_user_foreign_keys_without_cascading_or_changing_bytes() {
    let (_directory, path) = crate::tests::fixture();
    let db = Connection::open(&path).unwrap();
    db.execute_batch("CREATE TABLE tastegeo_edit_control(singleton INTEGER PRIMARY KEY CHECK(singleton=1),version INTEGER NOT NULL CHECK(version=1),generation TEXT NOT NULL,phase TEXT NOT NULL CHECK(phase IN ('normal','maintenance')));
        CREATE TABLE tastegeo_edit_receipts(key TEXT PRIMARY KEY NOT NULL,generation TEXT NOT NULL,scope TEXT NOT NULL,digest TEXT NOT NULL,result TEXT NOT NULL);
        CREATE TABLE user_link(parent INTEGER REFERENCES TASTEGEO_EDIT_CONTROL(singleton) ON DELETE CASCADE);").unwrap();
    db.execute(
        "INSERT INTO tastegeo_edit_control VALUES(1,1,?1,'normal')",
        [GENERATION],
    )
    .unwrap();
    db.execute("INSERT INTO user_link VALUES(1)", []).unwrap();
    drop(db);
    EditableGeoPackageStore::open(&path, GENERATION).unwrap();
    let before = std::fs::read(&path).unwrap();
    assert!(EditableGeoPackageStore::prepare(&path, GENERATION).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), before);
    let db = Connection::open(&path).unwrap();
    assert_eq!(
        db.query_row("SELECT count(*) FROM user_link", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );
}

fn command(action: &str, state: Option<&EditRecoveryState>) -> EditRecoveryCommand {
    EditRecoveryCommand {
        next_revision: Uuid::new_v4().to_string(),
        action: action.into(),
        revision: state.map_or_else(String::new, |s| s.revision.clone()),
        generation: Uuid::new_v4().to_string(),
        actor: "operator".into(),
        external_generation: GENERATION.into(),
        expected_manifest: String::new(),
        recovery_set: String::new(),
        trusted_set_digest: String::new(),
        observed_backup_digest: String::new(),
        restore_completed: false,
        catalog: serde_json::json!({"fingerprint":"a".repeat(64),"layers":["demo:roads"]})
            .to_string(),
        required_targets: vec![("main".into(), "roads".into())],
        catalog_error: None,
    }
}
async fn apply(
    store: &EditableGeoPackageStore,
    cmd: &EditRecoveryCommand,
) -> Result<EditRecoveryState, StoreError> {
    let mode = if cmd.action == "status" {
        TransactionMode::ReadOnly
    } else {
        TransactionMode::ReadWrite
    };
    let mut tx = store.begin_recovery(&context(), mode).await?;
    match tx.edit_recovery(cmd).await {
        Ok(state) => {
            if mode == TransactionMode::ReadOnly {
                tx.rollback().await?;
            } else {
                tx.commit().await?;
            }
            Ok(state)
        }
        Err(e) => {
            tx.rollback().await?;
            Err(e)
        }
    }
}
async fn captured(store: &EditableGeoPackageStore) -> EditRecoveryState {
    let initial = apply(store, &command("status", None)).await.unwrap();
    let begun = apply(store, &command("begin", Some(&initial)))
        .await
        .unwrap();
    assert!(
        store
            .begin(&context(), TransactionMode::ReadWrite)
            .await
            .is_err()
    );
    let result = apply(store, &command("capture", Some(&begun)))
        .await
        .unwrap();
    assert_eq!(result.check.as_deref(), Some("CAPTURED_KEEP_EXTERNALLY"));
    result
}
fn anchored(action: &str, state: &EditRecoveryState) -> EditRecoveryCommand {
    let mut cmd = command(action, Some(state));
    let manifest: serde_json::Value =
        serde_json::from_str(state.manifest.as_ref().unwrap()).unwrap();
    let set=serde_json::json!({"version":1,"setId":Uuid::new_v4().to_string(),"backupId":"owned-backup",
        "backupSha256":"b".repeat(64),"manifestSha256":state.manifest_digest,
        "catalogFingerprint":manifest["catalog"]["fingerprint"],"databaseIdentity":manifest["databaseIdentity"],
        "targets":manifest["targets"].as_array().unwrap().iter().map(|t|t["table"].clone()).collect::<Vec<_>>()}).to_string();
    cmd.trusted_set_digest = format!("{:x}", Sha256::digest(set.as_bytes()));
    cmd.recovery_set = set;
    cmd.observed_backup_digest = "b".repeat(64);
    cmd.restore_completed = true;
    cmd.expected_manifest = state.manifest_digest.clone().unwrap();
    cmd
}
async fn rotate(
    store: &EditableGeoPackageStore,
    state: &EditRecoveryState,
) -> (EditRecoveryState, EditRecoveryCommand) {
    let mut cmd = anchored("confirm_restore", state);
    let confirmed = apply(store, &cmd).await.unwrap();
    assert!(confirmed.restore_confirmed);
    cmd.action = "rotate".into();
    cmd.revision = confirmed.revision;
    cmd.next_revision = Uuid::new_v4().to_string();
    let next = apply(store, &cmd).await.unwrap();
    assert_eq!(next.phase, "needs_verification");
    cmd.external_generation = cmd.generation.clone();
    (next, cmd)
}

#[tokio::test]
async fn maintenance_capture_trusted_restore_rotation_verify_and_resume_are_transactional() {
    let (_directory, path, store) = prepared();
    let state = captured(&store).await;
    let baseline = std::fs::read(&path).unwrap();
    let mut tx = store
        .begin_recovery(&context(), TransactionMode::ReadWrite)
        .await
        .unwrap();
    assert!(
        tx.insert(
            &context(),
            "roads",
            vec![feature("no-control-channel-write")]
        )
        .await
        .is_err()
    );
    tx.rollback().await.unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), baseline);
    let (rotated, mut cmd) = rotate(&store, &state).await;
    // Status remains available in a live handler after rotating its old anchor.
    assert_eq!(
        apply(&store, &command("status", None))
            .await
            .unwrap()
            .generation,
        rotated.generation
    );
    cmd.action = "verify".into();
    cmd.revision = rotated.revision;
    cmd.next_revision = Uuid::new_v4().to_string();
    let verified = apply(&store, &cmd).await.unwrap();
    assert_eq!(verified.phase, "verified");
    assert_eq!(verified.check.as_deref(), Some("MATCH"));
    assert!(
        store
            .begin(&context(), TransactionMode::ReadWrite)
            .await
            .is_err()
    );
    cmd.action = "resume".into();
    cmd.revision = verified.revision;
    cmd.next_revision = Uuid::new_v4().to_string();
    assert_eq!(apply(&store, &cmd).await.unwrap().phase, "normal");
    assert!(
        store
            .begin(&context(), TransactionMode::ReadWrite)
            .await
            .is_err()
    );
    let reopened = EditableGeoPackageStore::open(&path, &cmd.generation).unwrap();
    let mut current = context();
    current.recovery_generation = Some(cmd.generation);
    reopened
        .begin(&current, TransactionMode::ReadWrite)
        .await
        .unwrap()
        .rollback()
        .await
        .unwrap();
}

#[tokio::test]
async fn restore_data_or_receipt_mismatch_blocks_verification_and_recapture_cannot_approve_it() {
    let (_directory, path, store) = prepared();
    let state = captured(&store).await;
    let (rotated, mut cmd) = rotate(&store, &state).await;
    let connection = Connection::open(&path).unwrap();
    connection
        .execute(
            "UPDATE roads SET name='changed-after-backup' WHERE fid=1",
            [],
        )
        .unwrap();
    drop(connection);
    let restored = EditableGeoPackageStore::open(&path, &rotated.generation).unwrap();
    cmd.action = "verify".into();
    cmd.revision = rotated.revision;
    cmd.next_revision = Uuid::new_v4().to_string();
    let checked = apply(&restored, &cmd).await.unwrap();
    assert_eq!(checked.phase, "needs_verification");
    assert_eq!(checked.check.as_deref(), Some("CONTENT_MISMATCH"));
    cmd.action = "resume".into();
    cmd.revision = checked.revision.clone();
    cmd.next_revision = Uuid::new_v4().to_string();
    assert!(apply(&restored, &cmd).await.is_err());
    cmd.action = "capture".into();
    assert!(apply(&restored, &cmd).await.is_err());
    let mut current = context();
    current.recovery_generation = Some(checked.generation);
    assert!(
        restored
            .begin(&current, TransactionMode::ReadWrite)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn revisions_missing_targets_and_untrusted_sets_fail_closed_without_losing_state() {
    let (_directory, _path, store) = prepared();
    let state = captured(&store).await;
    let mut forged = anchored("confirm_restore", &state);
    forged.trusted_set_digest = "f".repeat(64);
    let rejected = apply(&store, &forged).await.unwrap();
    assert_eq!(rejected.phase, "maintenance");
    assert_eq!(rejected.check.as_deref(), Some("RECOVERY_SET_UNTRUSTED"));
    assert!(apply(&store, &forged).await.is_err()); // stale CAS, no second transition
    let mut missing = command("capture", Some(&rejected));
    missing
        .required_targets
        .push(("main".into(), "missing".into()));
    let checked = apply(&store, &missing).await.unwrap();
    assert_eq!(checked.check.as_deref(), Some("TARGETS_MISSING"));
    assert_eq!(checked.manifest, state.manifest);
    let mut recapture = command("capture", Some(&checked));
    recapture.trusted_set_digest = "a".repeat(64);
    let denied = apply(&store, &recapture).await.unwrap();
    assert_eq!(denied.check.as_deref(), Some("SOURCE_CAPTURE_FORBIDDEN"));
    assert_eq!(denied.manifest, state.manifest);
}

#[test]
fn preparation_migrates_legacy_only_explicitly_and_never_repairs_missing_v2_metadata() {
    let (_directory, path) = crate::tests::fixture();
    let connection = Connection::open(&path).unwrap();
    connection.execute_batch("CREATE TABLE tastegeo_edit_control(singleton INTEGER PRIMARY KEY CHECK(singleton=1),version INTEGER NOT NULL CHECK(version=1),generation TEXT NOT NULL,phase TEXT NOT NULL CHECK(phase IN ('normal','maintenance')));
        CREATE TABLE tastegeo_edit_receipts(key TEXT PRIMARY KEY NOT NULL,generation TEXT NOT NULL,scope TEXT NOT NULL,digest TEXT NOT NULL,result TEXT NOT NULL);").unwrap();
    connection
        .execute(
            "INSERT INTO tastegeo_edit_control VALUES(1,1,?1,'normal')",
            [GENERATION],
        )
        .unwrap();
    drop(connection);
    let original = std::fs::read(&path).unwrap();
    EditableGeoPackageStore::open(&path, GENERATION).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), original);
    EditableGeoPackageStore::prepare(&path, GENERATION).unwrap();
    let connection = Connection::open(&path).unwrap();
    assert_eq!(
        connection
            .query_row("SELECT version FROM tastegeo_edit_control", [], |r| r
                .get::<_, i64>(0))
            .unwrap(),
        2
    );
    connection
        .execute_batch("DROP TABLE tastegeo_edit_recovery")
        .unwrap();
    drop(connection);
    let corrupted = std::fs::read(&path).unwrap();
    assert!(EditableGeoPackageStore::prepare(&path, GENERATION).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), corrupted);
}
