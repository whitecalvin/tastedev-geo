//! Restore confirmation is durable; the set SHA trust anchor lives outside backups.
use tastegeo_datastore_api::{EditRecoveryCommand, EditRecoveryState, StoreError};
use tokio_postgres::Client;

pub(super) async fn prepare(
    client: &Client,
    state: &mut EditRecoveryState,
    command: &EditRecoveryCommand,
) -> Result<Option<&'static str>, StoreError> {
    if command.action == "begin" || command.action == "capture" {
        state.recovery_set = None;
        state.restore_confirmed = false;
        return Ok(
            (command.action == "capture" && !command.trusted_set_digest.is_empty())
                .then_some("SOURCE_CAPTURE_FORBIDDEN"),
        );
    }
    if command.action == "confirm_restore" {
        state.restore_confirmed = false;
        state.recovery_set = None;
    }
    if command.trusted_set_digest.is_empty() {
        return Ok(Some("RECOVERY_SET_ANCHOR_REQUIRED"));
    }
    let supplied = if command.action == "confirm_restore" {
        Some(command.recovery_set.as_str()).filter(|s| !s.is_empty())
    } else {
        state.recovery_set.as_deref()
    };
    let Some(raw) = supplied else {
        return Ok(Some("RECOVERY_SET_REQUIRED"));
    };
    // Hash exact UTF-8 bytes, not jsonb's whitespace/key-order representation.
    let matched: bool = client
        .query_one(
            "SELECT encode(sha256(convert_to($1::text,'UTF8')),'hex')=$2::text",
            &[&raw, &command.trusted_set_digest],
        )
        .await
        .map_err(|_| StoreError::TransactionFailed)?
        .get(0);
    if !matched {
        return Ok(Some("RECOVERY_SET_UNTRUSTED"));
    }
    let bound: bool = client.query_one("SELECT ($1::text::jsonb->>'manifestSha256')=$2::text AND ($1::text::jsonb->>'catalogFingerprint')=($3::text::jsonb->'catalog'->>'fingerprint') AND ($1::text::jsonb->>'databaseIdentity')=($3::text::jsonb->>'databaseIdentity') AND ($3::text::jsonb->>'version')='3' AND ($1::text::jsonb->'targets')=(SELECT jsonb_agg(t->>'table' ORDER BY t->>'table' COLLATE \"C\") FROM jsonb_array_elements($3::text::jsonb->'targets') t)", &[&raw,&state.manifest_digest,&state.manifest]).await.map_err(|_| StoreError::TransactionFailed)?.get::<_,Option<bool>>(0).unwrap_or(false);
    if !bound {
        return Ok(Some("RECOVERY_SET_BASELINE_MISMATCH"));
    }
    if command.action == "confirm_restore" {
        let backup_matches: bool = client
            .query_one(
                "SELECT ($1::text::jsonb->>'backupSha256')=$2::text",
                &[&raw, &command.observed_backup_digest],
            )
            .await
            .map_err(|_| StoreError::TransactionFailed)?
            .get(0);
        if !backup_matches || !command.restore_completed {
            return Ok(Some("BACKUP_CONFIRMATION_REQUIRED"));
        }
        state.recovery_set = Some(raw.to_owned());
        state.restore_confirmed = true;
    } else if !state.restore_confirmed {
        return Ok(Some("BACKUP_CONFIRMATION_REQUIRED"));
    }
    Ok(None)
}
