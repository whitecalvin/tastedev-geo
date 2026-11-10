//! Operator-only, transactional file recovery. No automatic adoption or repair.
mod snapshot;
use super::{
    Connection, EditableGeoPackageStore, GeoPackageStore, Path, StoreError, db_error,
    generation_matches, params, valid_token, verify_identity, writable_connection,
};
use sha2::{Digest, Sha256};
use tastegeo_datastore_api::{EditRecoveryCommand, EditRecoveryState};
use uuid::Uuid;

fn invalid<T>(_: T) -> StoreError {
    StoreError::InvalidQuery
}
fn uuid(value: &str) -> bool {
    value.len() == 36 && Uuid::parse_str(value).is_ok() && value == value.to_ascii_lowercase()
}
fn digest(value: &str) -> String {
    format!("{:x}", Sha256::digest(value.as_bytes()))
}
fn shadow(phase: &str) -> &str {
    if phase == "normal" {
        "normal"
    } else {
        "maintenance"
    }
}

pub(super) fn install(
    connection: &Connection,
    generation: &str,
    phase: &str,
) -> Result<(), StoreError> {
    if !uuid(generation) {
        return Err(StoreError::InvalidQuery);
    }
    let state = EditRecoveryState {
        generation: generation.into(),
        phase: phase.into(),
        revision: Uuid::new_v4().to_string(),
        manifest: None,
        manifest_digest: None,
        observed_manifest: None,
        check: None,
        recovery_set: None,
        restore_confirmed: false,
    };
    connection.execute_batch("CREATE TABLE tastegeo_edit_recovery(singleton INTEGER PRIMARY KEY CHECK(singleton=1),identity TEXT NOT NULL,state TEXT NOT NULL);
        CREATE TABLE tastegeo_edit_recovery_events(revision TEXT PRIMARY KEY NOT NULL,actor TEXT NOT NULL,action TEXT NOT NULL,generation TEXT NOT NULL,phase TEXT NOT NULL);") .map_err(db_error)?;
    connection
        .execute(
            "INSERT INTO tastegeo_edit_recovery VALUES(1,?1,?2)",
            params![
                Uuid::new_v4().to_string(),
                serde_json::to_string(&state).map_err(invalid)?
            ],
        )
        .map_err(db_error)?;
    event(connection, &state, "initialize", "initialize")
}

pub(super) fn prepare(path: &Path, generation: &str) -> Result<(), StoreError> {
    valid_token(generation)?;
    super::crash_recovery::recover(path, generation)?;
    let original = GeoPackageStore::open(path)?;
    let pinned = super::read_only(&original.path)?;
    let exists: bool = pinned
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='tastegeo_edit_control')",
            [],
            |r| r.get(0),
        )
        .map_err(db_error)?;
    if !exists {
        return EditableGeoPackageStore::initialize(path, generation);
    }
    // Reject an untrusted fence in the immutable copy, before opening the WAL source RW.
    generation_matches(&pinned, generation, false)?;
    drop(pinned);
    let identity = same_file::Handle::from_path(path).map_err(|_| StoreError::Backend)?;
    let connection = writable_connection(path)?;
    connection
        .execute_batch("BEGIN IMMEDIATE")
        .map_err(db_error)?;
    super::committed_snapshot::verify_under_lock(
        &connection,
        path,
        &original,
        &tokio_util::sync::CancellationToken::new(),
    )?;
    generation_matches(&connection, generation, false)?;
    let (version, phase): (i64, String) = connection
        .query_row(
            "SELECT version,phase FROM tastegeo_edit_control WHERE singleton=1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(db_error)?;
    if version == 1 {
        validate_legacy_dependencies(&connection)?;
        // The legacy CHECK(version=1) requires an atomic private-table replacement.
        // A v2 container missing its recovery metadata is never migrated or repaired.
        connection.execute_batch("DROP TABLE tastegeo_edit_control;
            CREATE TABLE tastegeo_edit_control(singleton INTEGER PRIMARY KEY CHECK(singleton=1),version INTEGER NOT NULL CHECK(version IN (1,2)),generation TEXT NOT NULL,phase TEXT NOT NULL CHECK(phase IN ('normal','maintenance')));").map_err(db_error)?;
        connection
            .execute(
                "INSERT INTO tastegeo_edit_control VALUES(1,2,?1,?2)",
                params![generation, phase],
            )
            .map_err(db_error)?;
        install(&connection, generation, &phase)?;
    } else {
        load(&connection)?;
    }
    verify_identity(path, &identity)?;
    connection.execute_batch("COMMIT").map_err(db_error)?;
    verify_identity(path, &identity)
}

fn validate_legacy_dependencies(connection: &Connection) -> Result<(), StoreError> {
    let referenced:bool=connection.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master AS m JOIN pragma_foreign_key_list(m.name) AS f WHERE m.type='table' AND f.\"table\"='tastegeo_edit_control' COLLATE NOCASE)",[],|r|r.get(0)).map_err(db_error)?;
    let custom:bool=connection.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE tbl_name='tastegeo_edit_control' COLLATE NOCASE AND (type='trigger' OR (type='index' AND sql IS NOT NULL)))",[],|r|r.get(0)).map_err(db_error)?;
    let mut columns = connection
        .prepare("SELECT name FROM pragma_table_info('tastegeo_edit_control') ORDER BY cid")
        .map_err(db_error)?;
    let names = columns
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    if referenced || custom || names != ["singleton", "version", "generation", "phase"] {
        return Err(StoreError::InvalidQuery);
    }
    Ok(())
}

pub(super) fn load(connection: &Connection) -> Result<(String, EditRecoveryState), StoreError> {
    let (version, generation, phase): (i64, String, String) = connection
        .query_row(
            "SELECT version,generation,phase FROM tastegeo_edit_control WHERE singleton=1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map_err(db_error)?;
    if version != 2 {
        return Err(StoreError::TransactionFailed);
    }
    let (identity,raw):(String,String)=connection.query_row("SELECT identity,CASE WHEN length(CAST(state AS BLOB))<=1048576 THEN state ELSE NULL END FROM tastegeo_edit_recovery WHERE singleton=1",[],|r|Ok((r.get(0)?,r.get(1)?))).map_err(db_error)?;
    let state: EditRecoveryState = serde_json::from_str(&raw).map_err(invalid)?;
    if !uuid(&identity)
        || !uuid(&state.revision)
        || !uuid(&state.generation)
        || state.generation != generation
        || shadow(&state.phase) != phase
        || !matches!(
            state.phase.as_str(),
            "normal" | "maintenance" | "needs_verification" | "verified"
        )
    {
        return Err(StoreError::TransactionFailed);
    }
    Ok((identity, state))
}

fn transition(
    state: &EditRecoveryState,
    command: &EditRecoveryCommand,
) -> Result<&'static str, StoreError> {
    match command.action.as_str() {
        "begin" if matches!(state.phase.as_str(), "normal" | "verified") => Ok("maintenance"),
        "capture" | "confirm_restore" if state.phase == "maintenance" => Ok("maintenance"),
        "rotate"
            if matches!(state.phase.as_str(), "maintenance" | "needs_verification")
                && uuid(&command.generation)
                && command.generation != state.generation =>
        {
            Ok("needs_verification")
        }
        "verify"
            if state.phase == "needs_verification"
                && state.generation == command.external_generation =>
        {
            Ok("verified")
        }
        "resume"
            if state.phase == "verified" && state.generation == command.external_generation =>
        {
            Ok("normal")
        }
        _ => Err(StoreError::InvalidQuery),
    }
}

pub(super) fn apply(
    connection: &Connection,
    command: &EditRecoveryCommand,
) -> Result<EditRecoveryState, StoreError> {
    let (identity, mut state) = load(connection)?;
    if command.action == "status" {
        return Ok(state);
    }
    if state.revision != command.revision
        || !uuid(&command.next_revision)
        || command.actor.len() > 128
    {
        return Err(StoreError::InvalidQuery);
    }
    let mut next = transition(&state, command)?;
    if command.action == "rotate"
        && connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM tastegeo_edit_recovery_events WHERE generation=?1)",
                [&command.generation],
                |r| r.get::<_, bool>(0),
            )
            .map_err(db_error)?
    {
        return Err(StoreError::InvalidQuery);
    }
    let set_error = prepare_set(&mut state, command)?;
    if let Some(error) = set_error {
        next = if matches!(command.action.as_str(), "verify" | "resume") {
            "needs_verification"
        } else {
            "maintenance"
        };
        state.check = Some(error.into());
        state.observed_manifest = None;
    } else if matches!(command.action.as_str(), "capture" | "verify" | "resume") {
        let (manifest, coverage) = snapshot::capture(connection, command, &identity)?;
        let hash = digest(&manifest);
        if command.action == "capture" && coverage == "MATCH" {
            state.manifest = Some(manifest);
            state.manifest_digest = Some(hash);
            state.observed_manifest = None;
            state.check = Some("CAPTURED_KEEP_EXTERNALLY".into());
        } else {
            let check = consistency(&state, command, &manifest, &hash, &coverage);
            state.observed_manifest = Some(manifest);
            state.check = Some(check.into());
            if check != "MATCH" {
                next = if command.action == "capture" {
                    "maintenance"
                } else {
                    "needs_verification"
                };
            }
        }
    } else {
        state.observed_manifest = None;
        state.check = (command.action == "confirm_restore").then(|| "BACKUP_CONFIRMED".into());
    }
    if command.action == "rotate" && set_error.is_none() {
        state.generation.clone_from(&command.generation);
    }
    state.phase = next.into();
    state.revision.clone_from(&command.next_revision);
    connection
        .execute(
            "UPDATE tastegeo_edit_control SET generation=?1,phase=?2 WHERE singleton=1",
            params![state.generation, shadow(&state.phase)],
        )
        .map_err(db_error)?;
    connection
        .execute(
            "UPDATE tastegeo_edit_recovery SET state=?1 WHERE singleton=1",
            [serde_json::to_string(&state).map_err(invalid)?],
        )
        .map_err(db_error)?;
    event(connection, &state, &command.actor, &command.action)?;
    Ok(state)
}

fn event(
    connection: &Connection,
    state: &EditRecoveryState,
    actor: &str,
    action: &str,
) -> Result<(), StoreError> {
    connection
        .execute(
            "INSERT INTO tastegeo_edit_recovery_events VALUES(?1,?2,?3,?4,?5)",
            params![state.revision, actor, action, state.generation, state.phase],
        )
        .map_err(db_error)?;
    Ok(())
}

fn consistency<'a>(
    state: &EditRecoveryState,
    command: &EditRecoveryCommand,
    manifest: &str,
    hash: &str,
    coverage: &'a str,
) -> &'a str {
    if coverage != "MATCH" {
        return coverage;
    }
    let (Some(baseline), Some(captured)) = (&state.manifest, &state.manifest_digest) else {
        return "MISSING_MANIFEST";
    };
    if command.expected_manifest.len() != 64 {
        return "EXTERNAL_MANIFEST_REQUIRED";
    }
    if captured != &command.expected_manifest {
        return "BASELINE_MISMATCH";
    }
    if hash != captured || baseline != manifest {
        let old: serde_json::Value = serde_json::from_str(baseline).unwrap_or_default();
        let new: serde_json::Value = serde_json::from_str(manifest).unwrap_or_default();
        return if old.get("catalog") == new.get("catalog") {
            "CONTENT_MISMATCH"
        } else {
            "CATALOG_CHANGED"
        };
    }
    "MATCH"
}

fn prepare_set(
    state: &mut EditRecoveryState,
    command: &EditRecoveryCommand,
) -> Result<Option<&'static str>, StoreError> {
    if matches!(command.action.as_str(), "begin" | "capture") {
        state.recovery_set = None;
        state.restore_confirmed = false;
        return Ok(
            (command.action == "capture" && !command.trusted_set_digest.is_empty())
                .then_some("SOURCE_CAPTURE_FORBIDDEN"),
        );
    }
    if command.action == "confirm_restore" {
        state.recovery_set = None;
        state.restore_confirmed = false;
    }
    if command.trusted_set_digest.is_empty() {
        return Ok(Some("RECOVERY_SET_ANCHOR_REQUIRED"));
    }
    let raw = if command.action == "confirm_restore" {
        Some(command.recovery_set.as_str()).filter(|s| !s.is_empty())
    } else {
        state.recovery_set.as_deref()
    };
    let Some(raw) = raw else {
        return Ok(Some("RECOVERY_SET_REQUIRED"));
    };
    if raw.len() > 16384 || digest(raw) != command.trusted_set_digest {
        return Ok(Some("RECOVERY_SET_UNTRUSTED"));
    }
    let set: serde_json::Value = serde_json::from_str(raw).map_err(invalid)?;
    let manifest: serde_json::Value =
        serde_json::from_str(state.manifest.as_deref().unwrap_or("{}")).map_err(invalid)?;
    let targets = manifest["targets"]
        .as_array()
        .map(|v| v.iter().map(|t| t["table"].clone()).collect::<Vec<_>>());
    if set["version"] != 1
        || manifest["version"] != 3
        || set["manifestSha256"].as_str() != state.manifest_digest.as_deref()
        || set["catalogFingerprint"] != manifest["catalog"]["fingerprint"]
        || set["databaseIdentity"] != manifest["databaseIdentity"]
        || targets.is_none()
        || set["targets"] != serde_json::json!(targets.unwrap_or_default())
        || state
            .manifest
            .as_deref()
            .is_none_or(|m| Some(digest(m)) != state.manifest_digest)
    {
        return Ok(Some("RECOVERY_SET_BASELINE_MISMATCH"));
    }
    if command.action == "confirm_restore" {
        if !command.restore_completed
            || set["backupSha256"].as_str() != Some(command.observed_backup_digest.as_str())
        {
            return Ok(Some("BACKUP_CONFIRMATION_REQUIRED"));
        }
        state.recovery_set = Some(raw.into());
        state.restore_confirmed = true;
    } else if !state.restore_confirmed {
        return Ok(Some("BACKUP_CONFIRMATION_REQUIRED"));
    }
    Ok(None)
}
