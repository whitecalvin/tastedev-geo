//! Shapefile maintenance uses the existing file-recovery state/set contract.
//! Transition, consistency and trusted-set policy mirror `GeoPackage` recovery.rs.
use super::ledger;
use rusqlite::types::ValueRef;
use rusqlite::{Connection, params};
use sha2::{Digest, Sha256};
use std::path::Path;
use tastegeo_datastore_api::{EditRecoveryCommand, EditRecoveryState, StoreError};
use uuid::Uuid;
fn invalid<T>(_: T) -> StoreError {
    StoreError::InvalidQuery
}
fn db_error<T>(_: T) -> StoreError {
    StoreError::TransactionFailed
}
fn uuid(v: &str) -> bool {
    v.len() == 36 && Uuid::parse_str(v).is_ok() && v == v.to_ascii_lowercase()
}
fn digest(v: &str) -> String {
    format!("{:x}", Sha256::digest(v.as_bytes()))
}
pub(super) fn install(c: &Connection, generation: &str, phase: &str) -> Result<(), StoreError> {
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
    c.execute_batch("CREATE TABLE tastegeo_shape_recovery(singleton INTEGER PRIMARY KEY CHECK(singleton=1),state TEXT NOT NULL);CREATE TABLE tastegeo_shape_recovery_events(revision TEXT PRIMARY KEY NOT NULL,actor TEXT NOT NULL,action TEXT NOT NULL,generation TEXT NOT NULL,phase TEXT NOT NULL);").map_err(db_error)?;
    c.execute(
        "INSERT INTO tastegeo_shape_recovery VALUES(1,?1)",
        [serde_json::to_string(&state).map_err(invalid)?],
    )
    .map_err(db_error)?;
    event(c, &state, "initialize", "initialize")
}
pub(super) fn load(
    c: &Connection,
    shape: &Path,
) -> Result<(String, EditRecoveryState), StoreError> {
    let version: i64 = c
        .query_row(
            "SELECT recovery_version FROM tastegeo_shape_control WHERE singleton=1",
            [],
            |r| r.get(0),
        )
        .map_err(db_error)?;
    if version != 1 {
        return Err(StoreError::TransactionFailed);
    }
    let control = ledger::state(c, shape)?;
    let raw:String=c.query_row("SELECT CASE WHEN length(CAST(state AS BLOB))<=1048576 THEN state ELSE NULL END FROM tastegeo_shape_recovery WHERE singleton=1",[],|r|r.get(0)).map_err(db_error)?;
    let state: EditRecoveryState = serde_json::from_str(&raw).map_err(invalid)?;
    if !uuid(&state.revision)
        || state.generation != control.generation
        || !matches!(
            state.phase.as_str(),
            "normal" | "maintenance" | "needs_verification" | "verified"
        )
    {
        return Err(StoreError::TransactionFailed);
    }
    Ok((control.identity, state))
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
    shape: &Path,
    command: &EditRecoveryCommand,
    token: &tokio_util::sync::CancellationToken,
) -> Result<EditRecoveryState, StoreError> {
    let (identity, mut state) = load(connection, shape)?;
    ledger::cancelled(token)?;
    if command.action == "status" {
        let control = ledger::state(connection, shape)?;
        state.check = if control.published {
            match ledger::manifest(shape, token) {
                Ok(actual) if actual != control.manifest => Some("CONTENT_MISMATCH".into()),
                Err(StoreError::Cancelled) => return Err(StoreError::Cancelled),
                Err(_) => Some("SOURCE_UNAVAILABLE".into()),
                _ => state.check,
            }
        } else {
            Some("PENDING_PUBLICATION".into())
        };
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
                "SELECT EXISTS(SELECT 1 FROM tastegeo_shape_recovery_events WHERE generation=?1)",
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
        let (manifest, coverage) = capture(connection, shape, command, &identity, token)?;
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
    if state.phase == "normal" && command.action == "resume" {
        ledger::publish(connection, shape, &state.generation)?;
    }
    state.revision.clone_from(&command.next_revision);
    connection
        .execute(
            "UPDATE tastegeo_shape_control SET generation=?1 WHERE singleton=1",
            params![state.generation],
        )
        .map_err(db_error)?;
    connection
        .execute(
            "UPDATE tastegeo_shape_recovery SET state=?1 WHERE singleton=1",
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
            "INSERT INTO tastegeo_shape_recovery_events VALUES(?1,?2,?3,?4,?5)",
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

fn capture(
    c: &Connection,
    shape: &Path,
    command: &EditRecoveryCommand,
    identity: &str,
    token: &tokio_util::sync::CancellationToken,
) -> Result<(String, String), StoreError> {
    let control = ledger::state(c, shape)?;
    ledger::cancelled(token)?;
    let actual = ledger::manifest(shape, token)?;
    let mut query = c
        .prepare("SELECT DISTINCT component FROM tastegeo_shape_images LIMIT 10")
        .map_err(db_error)?;
    let names = query
        .query_map([], |r| {
            let v = r.get_ref(0)?.as_str()?;
            if v.len() > 16 {
                return Err(rusqlite::Error::InvalidQuery);
            }
            Ok(v.to_owned())
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    if names
        .iter()
        .any(|n| control.manifest.get(n).is_none_or(Option::is_none))
    {
        return Err(StoreError::InvalidSchema);
    }
    let dir = tempfile::tempdir().map_err(db_error)?;
    let name = shape
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or(StoreError::InvalidSchema)?;
    let staged = ledger::stage_images(c, dir.path(), name, &control.manifest, token)?;
    if ledger::manifest(&staged, token)? != control.manifest {
        return Err(StoreError::InvalidSchema);
    }
    let name = shape
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or(StoreError::InvalidSchema)?;
    let quote = |v: &str| format!("\"{}\"", v.replace('"', "\"\""));
    let shape_table = format!("\"main\".{}", quote(name));
    let count = control
        .manifest
        .get("shx")
        .and_then(|v| v.as_ref())
        .ok_or(StoreError::InvalidSchema)?
        .bytes
        .checked_sub(100)
        .ok_or(StoreError::InvalidSchema)?
        / 8;
    let source_hash =
        digest(&serde_json::json!({"actual":actual,"canonical":control.manifest}).to_string());
    let (receipt_count, receipt_hash) = table_hash(c, "tastegeo_shape_receipts", &mut 0)?;
    let mut targets = vec![
        serde_json::json!({"table":shape_table,"rows":count,"sha256":source_hash}),
        serde_json::json!({"table":"\"main\".\"tastegeo_shape_receipts\"","rows":receipt_count,"sha256":receipt_hash}),
    ];
    targets.sort_by(|a, b| a["table"].as_str().cmp(&b["table"].as_str()));
    let missing: Vec<_> = command
        .required_targets
        .iter()
        .filter(|(schema, table)| schema != "main" || table != name)
        .map(|(schema, table)| format!("{}.{}", quote(schema), quote(table)))
        .collect();
    let coverage = command.catalog_error.clone().unwrap_or_else(|| {
        if !missing.is_empty() {
            "TARGETS_MISSING".into()
        } else if actual != control.manifest {
            "CONTENT_MISMATCH".into()
        } else {
            "MATCH".into()
        }
    });
    let catalog: serde_json::Value = serde_json::from_str(&command.catalog).map_err(invalid)?;
    let manifest=serde_json::json!({"version":3,"databaseIdentity":identity,"rowEncoding":"shapefile-bundle-v1","catalog":catalog,"coverageMissing":missing,"targets":targets}).to_string();
    if manifest.len() > 262_144 {
        return Err(StoreError::InvalidQuery);
    }
    Ok((manifest, coverage))
}
const MAX_ROWS: usize = 100_000;
const MAX_BYTES: usize = 16_777_216;
fn table_hash(
    connection: &Connection,
    table: &str,
    total: &mut usize,
) -> Result<(usize, String), StoreError> {
    let mut statement = connection
        .prepare(&format!(
            "SELECT * FROM {} LIMIT {}",
            format_args!("\"{}\"", table.replace('"', "\"\"")),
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
