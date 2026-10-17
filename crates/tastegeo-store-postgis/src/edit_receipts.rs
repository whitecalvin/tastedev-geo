//! Operator-installed receipt table; no runtime DDL or automatic pruning.
use tastegeo_datastore_api::{EditIntent, EditReceipt, StoreError};
use tokio_postgres::Client;

/// Mutation and audit record commit together; status never claims a write.
pub(super) async fn recovery(
    client: &Client,
    command: &tastegeo_datastore_api::EditRecoveryCommand,
) -> Result<tastegeo_datastore_api::EditRecoveryState, StoreError> {
    client
        .batch_execute("SET LOCAL lock_timeout='5s'; SET LOCAL statement_timeout='10s'")
        .await
        .map_err(|_| StoreError::TransactionFailed)?;
    let mut state = load_state(client, command.action == "status").await?;
    if command.action == "status" {
        return Ok(state);
    }
    if command.revision != state.revision {
        return Err(StoreError::InvalidQuery);
    }
    if command.action == "rotate"
        && client
            .query_opt(
                "SELECT 1 FROM tastegeo_edit.recovery_events WHERE generation=$1 LIMIT 1",
                &[&command.generation],
            )
            .await
            .map_err(|_| StoreError::TransactionFailed)?
            .is_some()
    {
        return Err(StoreError::InvalidQuery);
    }
    let mut next = transition(&state.phase, &state.generation, command)?;
    let set_error = crate::recovery_sets::prepare(client, &mut state, command).await?;
    if let Some(error) = set_error {
        next = if command.action == "resume" || command.action == "verify" {
            "needs_verification"
        } else {
            "maintenance"
        };
        state.check = Some(error.into());
        state.observed_manifest = None;
    } else if command.action == "capture"
        || command.action == "verify"
        || command.action == "resume"
    {
        let (manifest, digest, coverage) = tokio::time::timeout(
            std::time::Duration::from_secs(20),
            crate::recovery_manifest::snapshot(client, command),
        )
        .await
        .map_err(|_| StoreError::TransactionFailed)??;
        if command.action == "capture" && coverage == "MATCH" {
            state.manifest = Some(manifest);
            state.manifest_digest = Some(digest);
            state.observed_manifest = None;
            state.check = Some("CAPTURED_KEEP_EXTERNALLY".into());
        } else {
            state.observed_manifest = Some(manifest.clone());
            let mut result = consistency_check(
                state.manifest.as_deref(),
                state.manifest_digest.as_deref(),
                &command.expected_manifest,
                &manifest,
                &digest,
            );
            if coverage != "MATCH" {
                result = &coverage;
            } else if result == "CONTENT_MISMATCH" {
                let same: bool = client.query_one("SELECT ($1::text::jsonb->'catalog') IS NOT DISTINCT FROM ($2::text::jsonb->'catalog')", &[&state.manifest, &manifest]).await.map_err(|_| StoreError::TransactionFailed)?.get(0);
                if !same {
                    result = "CATALOG_CHANGED";
                }
            }
            state.check = Some(result.into());
            if result != "MATCH" {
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
    let generation = if command.action == "rotate" && set_error.is_none() {
        &command.generation
    } else {
        &state.generation
    };
    let revision = command.next_revision.clone();
    client.execute("UPDATE tastegeo_edit.recovery SET generation=$1,phase=$2,revision=$3,manifest=$4,manifest_digest=$5,observed_manifest=$6,check_result=$7,recovery_set=$8,restore_confirmed=$9 WHERE singleton=true", &[generation,&next,&revision,&state.manifest,&state.manifest_digest,&state.observed_manifest,&state.check,&state.recovery_set,&state.restore_confirmed]).await.map_err(|_| StoreError::TransactionFailed)?;
    client.execute("INSERT INTO tastegeo_edit.recovery_events(revision,actor,action,generation,phase) VALUES($1,$2,$3,$4,$5)", &[&revision,&command.actor,&command.action,generation,&next]).await.map_err(|_| StoreError::TransactionFailed)?;
    Ok(tastegeo_datastore_api::EditRecoveryState {
        generation: generation.clone(),
        phase: next.to_owned(),
        revision,
        manifest: state.manifest,
        manifest_digest: state.manifest_digest,
        observed_manifest: state.observed_manifest,
        check: state.check,
        recovery_set: state.recovery_set,
        restore_confirmed: state.restore_confirmed,
    })
}

async fn load_state(
    client: &Client,
    readonly: bool,
) -> Result<tastegeo_datastore_api::EditRecoveryState, StoreError> {
    let row = client.query_one(if readonly {
        "SELECT generation,phase,revision,manifest,manifest_digest,observed_manifest,check_result,recovery_set,restore_confirmed FROM tastegeo_edit.recovery WHERE singleton=true"
    } else {
        "SELECT generation,phase,revision,manifest,manifest_digest,observed_manifest,check_result,recovery_set,restore_confirmed FROM tastegeo_edit.recovery WHERE singleton=true FOR UPDATE"
    }, &[]).await.map_err(|_| StoreError::TransactionFailed)?;
    Ok(tastegeo_datastore_api::EditRecoveryState {
        generation: row.get(0),
        phase: row.get(1),
        revision: row.get(2),
        manifest: row.get(3),
        manifest_digest: row.get(4),
        observed_manifest: row.get(5),
        check: row.get(6),
        recovery_set: row.get(7),
        restore_confirmed: row.get(8),
    })
}

fn consistency_check(
    baseline: Option<&str>,
    captured: Option<&str>,
    expected: &str,
    observed: &str,
    digest: &str,
) -> &'static str {
    if baseline.is_none() || captured.is_none() {
        return "MISSING_MANIFEST";
    }
    if expected.len() != 64
        || !expected
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    {
        return "EXTERNAL_MANIFEST_REQUIRED";
    }
    if captured != Some(expected) {
        return "BASELINE_MISMATCH";
    }
    if expected != digest || baseline != Some(observed) {
        return "CONTENT_MISMATCH";
    }
    "MATCH"
}

fn transition<'a>(
    phase: &str,
    generation: &str,
    command: &'a tastegeo_datastore_api::EditRecoveryCommand,
) -> Result<&'a str, StoreError> {
    match command.action.as_str() {
        "begin" if phase == "normal" || phase == "verified" => Ok("maintenance"),
        "capture" | "confirm_restore" if phase == "maintenance" => Ok("maintenance"),
        "rotate" if phase == "maintenance" || phase == "needs_verification" => {
            if command.generation != generation
                && command.generation.len() == 36
                && command
                    .generation
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() || b == b'-')
            {
                Ok("needs_verification")
            } else {
                Err(StoreError::InvalidQuery)
            }
        }
        "verify" if phase == "needs_verification" && generation == command.external_generation => {
            Ok("verified")
        }
        "resume" if phase == "verified" && generation == command.external_generation => {
            Ok("normal")
        }
        _ => Err(StoreError::InvalidQuery),
    }
}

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
    generation(client, &intent.generation).await?;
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
    generation(client, &intent.generation).await?;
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

/// Shared row lock fences concurrent operator generation transitions.
pub(super) async fn generation(client: &Client, expected: &str) -> Result<(), StoreError> {
    let readonly = client
        .query_one("SHOW transaction_read_only", &[])
        .await
        .map_err(|_| StoreError::TransactionFailed)?
        .get::<_, String>(0)
        == "on";
    let query = if readonly {
        "SELECT generation, phase FROM tastegeo_edit.recovery WHERE singleton=true"
    } else {
        "SELECT generation, phase FROM tastegeo_edit.recovery WHERE singleton=true FOR SHARE"
    };
    let row = client
        .query_opt(query, &[])
        .await
        .map_err(|_| StoreError::TransactionFailed)?;
    if row.is_some_and(|r| r.get::<_, String>(0) == expected && r.get::<_, String>(1) == "normal") {
        Ok(())
    } else {
        Err(StoreError::TransactionFailed)
    }
}

#[cfg(test)]
mod recovery_tests {
    use super::*;
    #[test]
    fn never_accepts_missing_untrusted_or_changed_snapshot() {
        let hash = "a".repeat(64);
        assert_eq!(
            consistency_check(None, None, &hash, "same", &hash),
            "MISSING_MANIFEST"
        );
        assert_eq!(
            consistency_check(Some("same"), Some(&hash), "", "same", &hash),
            "EXTERNAL_MANIFEST_REQUIRED"
        );
        assert_eq!(
            consistency_check(Some("same"), Some(&hash), &"b".repeat(64), "same", &hash),
            "BASELINE_MISMATCH"
        );
        assert_eq!(
            consistency_check(Some("old"), Some(&hash), &hash, "changed", &hash),
            "CONTENT_MISMATCH"
        );
        assert_eq!(
            consistency_check(Some("same"), Some(&hash), &hash, "same", &hash),
            "MATCH"
        );
    }
    #[test]
    fn requires_rotation_verification_and_external_generation() {
        let old = "11111111-1111-4111-8111-111111111111";
        let new = "22222222-2222-4222-8222-222222222222";
        let mut c = tastegeo_datastore_api::EditRecoveryCommand {
            action: "begin".into(),
            revision: String::new(),
            next_revision: String::new(),
            generation: new.into(),
            actor: "admin".into(),
            external_generation: old.into(),
            expected_manifest: String::new(),
            recovery_set: String::new(),
            trusted_set_digest: String::new(),
            observed_backup_digest: String::new(),
            restore_completed: false,
            catalog: "{}".into(),
            required_targets: Vec::new(),
            catalog_error: None,
        };
        assert_eq!(transition("normal", old, &c).unwrap(), "maintenance");
        c.action = "resume".into();
        assert!(transition("maintenance", old, &c).is_err());
        c.action = "verify".into();
        assert!(transition("maintenance", old, &c).is_err());
        c.action = "rotate".into();
        assert_eq!(
            transition("maintenance", old, &c).unwrap(),
            "needs_verification"
        );
        assert!(transition("normal", old, &c).is_err());
        assert!(transition("maintenance", new, &c).is_err());
        c.action = "verify".into();
        assert!(transition("needs_verification", new, &c).is_err());
        c.external_generation = new.into();
        assert_eq!(
            transition("needs_verification", new, &c).unwrap(),
            "verified"
        );
        c.action = "resume".into();
        assert_eq!(transition("verified", new, &c).unwrap(), "normal");
        c.action = "begin".into();
        assert_eq!(transition("verified", new, &c).unwrap(), "maintenance");
    }
}
