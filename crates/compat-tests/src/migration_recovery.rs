use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

use crate::ReleaseGateDecision;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct MigrationRecoveryInput {
    pub schema_version: u8,
    pub policy: MigrationRecoveryPolicy,
    pub evidence: MigrationRecoveryEvidence,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct MigrationRecoveryPolicy {
    pub expected_source_revision: String,
    pub expected_candidate_image_digest: String,
    pub minimum_item_count: u64,
    pub maximum_rto_milliseconds: u64,
    pub maximum_rpo_seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct OperationEvidence {
    pub observed: bool,
    pub item_count: u64,
    pub error_count: u64,
    pub integrity_preserved: bool,
    pub duration_milliseconds: u64,
    pub observation_digest: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct MigrationRecoveryEvidence {
    pub source_revision: String,
    pub candidate_image_digest: String,
    pub source_data_dir_digest: String,
    pub migration_plan_digest: String,
    pub backup_policy_digest: String,
    pub recovery_environment_digest: String,
    pub source_remained_read_only: bool,
    pub isolated_target_used: bool,
    pub migration: OperationEvidence,
    pub backup: OperationEvidence,
    pub restore: OperationEvidence,
    pub rollback: OperationEvidence,
    pub observed_rpo_seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MigrationRecoveryReport {
    pub schema_version: u8,
    pub decision: ReleaseGateDecision,
    pub reason: String,
    pub source_revision: String,
    pub candidate_image_digest: String,
    pub source_data_dir_digest: String,
    pub migration_plan_digest: String,
    pub backup_policy_digest: String,
    pub recovery_environment_digest: String,
    pub migrated_item_count: u64,
    pub backup_item_count: u64,
    pub restored_item_count: u64,
    pub rollback_item_count: u64,
    pub restore_milliseconds: u64,
    pub rollback_milliseconds: u64,
    pub observed_rpo_seconds: u64,
}

const OPERATIONS: [&str; 4] = ["migration", "backup", "restore", "rollback"];

/// Evaluates exact-source migration, backup, restore, rollback, RTO, and RPO evidence.
///
/// # Errors
/// Returns an error for unsupported schemas, malformed identities, or internally inconsistent
/// observations.
pub fn evaluate_migration_recovery_input(
    input: &MigrationRecoveryInput,
) -> Result<MigrationRecoveryReport> {
    if input.schema_version != 1 {
        bail!("unsupported migration/recovery evidence schema");
    }
    validate_policy(&input.policy)?;
    validate_evidence(&input.evidence)?;
    let policy = &input.policy;
    let evidence = &input.evidence;
    if evidence.source_revision != policy.expected_source_revision
        || evidence.candidate_image_digest != policy.expected_candidate_image_digest
    {
        bail!("migration/recovery evidence identity differs from policy");
    }
    let operations = [
        &evidence.migration,
        &evidence.backup,
        &evidence.restore,
        &evidence.rollback,
    ];
    let regression = operations.iter().any(|operation| {
        operation.error_count > 0 || (operation.observed && !operation.integrity_preserved)
    }) || (evidence.migration.observed
        && (!evidence.source_remained_read_only || !evidence.isolated_target_used))
        || (evidence.restore.observed
            && evidence.restore.duration_milliseconds > policy.maximum_rto_milliseconds)
        || (evidence.rollback.observed
            && evidence.rollback.duration_milliseconds > policy.maximum_rto_milliseconds)
        || evidence.observed_rpo_seconds > policy.maximum_rpo_seconds;
    let incomplete = operations
        .iter()
        .any(|operation| !operation.observed || operation.item_count < policy.minimum_item_count)
        || evidence.migration.item_count != evidence.backup.item_count
        || evidence.backup.item_count != evidence.restore.item_count
        || evidence.restore.item_count != evidence.rollback.item_count;
    let (decision, reason) = if regression {
        (ReleaseGateDecision::Fail, "migration-recovery-regression")
    } else if incomplete {
        (ReleaseGateDecision::Hold, "migration-recovery-incomplete")
    } else {
        (ReleaseGateDecision::Pass, "migration-recovery-passed")
    };
    Ok(MigrationRecoveryReport {
        schema_version: 1,
        decision,
        reason: reason.to_owned(),
        source_revision: evidence.source_revision.clone(),
        candidate_image_digest: evidence.candidate_image_digest.clone(),
        source_data_dir_digest: evidence.source_data_dir_digest.clone(),
        migration_plan_digest: evidence.migration_plan_digest.clone(),
        backup_policy_digest: evidence.backup_policy_digest.clone(),
        recovery_environment_digest: evidence.recovery_environment_digest.clone(),
        migrated_item_count: evidence.migration.item_count,
        backup_item_count: evidence.backup.item_count,
        restored_item_count: evidence.restore.item_count,
        rollback_item_count: evidence.rollback.item_count,
        restore_milliseconds: evidence.restore.duration_milliseconds,
        rollback_milliseconds: evidence.rollback.duration_milliseconds,
        observed_rpo_seconds: evidence.observed_rpo_seconds,
    })
}

fn validate_policy(policy: &MigrationRecoveryPolicy) -> Result<()> {
    if !is_revision(&policy.expected_source_revision)
        || !is_digest(&policy.expected_candidate_image_digest)
        || policy.minimum_item_count == 0
        || policy.maximum_rto_milliseconds == 0
    {
        bail!("migration/recovery policy is invalid");
    }
    Ok(())
}

fn validate_evidence(evidence: &MigrationRecoveryEvidence) -> Result<()> {
    if !is_revision(&evidence.source_revision)
        || !is_digest(&evidence.candidate_image_digest)
        || !is_digest(&evidence.source_data_dir_digest)
        || !is_digest(&evidence.migration_plan_digest)
        || !is_digest(&evidence.backup_policy_digest)
        || !is_digest(&evidence.recovery_environment_digest)
    {
        bail!("migration/recovery evidence identity is invalid");
    }
    for (name, operation) in OPERATIONS.iter().zip([
        &evidence.migration,
        &evidence.backup,
        &evidence.restore,
        &evidence.rollback,
    ]) {
        if !is_digest(&operation.observation_digest) {
            bail!("{name} observation digest is invalid");
        }
        if !operation.observed
            && (operation.item_count != 0
                || operation.error_count != 0
                || operation.integrity_preserved
                || operation.duration_milliseconds != 0)
        {
            bail!("unobserved {name} contains claimed results");
        }
    }
    Ok(())
}

fn is_revision(value: &str) -> bool {
    value.len() == 40
        && value
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
}

fn is_digest(value: &str) -> bool {
    value.len() == 71
        && value.starts_with("sha256:")
        && value[7..]
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn digest(character: char) -> String {
        format!("sha256:{}", character.to_string().repeat(64))
    }
    fn operation(observed: bool) -> OperationEvidence {
        OperationEvidence {
            observed,
            item_count: u64::from(observed),
            error_count: 0,
            integrity_preserved: observed,
            duration_milliseconds: u64::from(observed),
            observation_digest: digest('9'),
        }
    }
    fn input(observed: bool) -> MigrationRecoveryInput {
        MigrationRecoveryInput {
            schema_version: 1,
            policy: MigrationRecoveryPolicy {
                expected_source_revision: "a".repeat(40),
                expected_candidate_image_digest: digest('b'),
                minimum_item_count: 1,
                maximum_rto_milliseconds: 100,
                maximum_rpo_seconds: 0,
            },
            evidence: MigrationRecoveryEvidence {
                source_revision: "a".repeat(40),
                candidate_image_digest: digest('b'),
                source_data_dir_digest: digest('c'),
                migration_plan_digest: digest('d'),
                backup_policy_digest: digest('e'),
                recovery_environment_digest: digest('f'),
                source_remained_read_only: observed,
                isolated_target_used: observed,
                migration: operation(observed),
                backup: operation(observed),
                restore: operation(observed),
                rollback: operation(observed),
                observed_rpo_seconds: 0,
            },
        }
    }

    #[test]
    fn passes_complete_migration_backup_restore_and_rollback() {
        assert_eq!(
            evaluate_migration_recovery_input(&input(true))
                .unwrap()
                .decision,
            ReleaseGateDecision::Pass
        );
    }

    #[test]
    fn holds_unobserved_work_and_fails_regressions() {
        assert_eq!(
            evaluate_migration_recovery_input(&input(false))
                .unwrap()
                .decision,
            ReleaseGateDecision::Hold
        );
        let mut regression = input(true);
        regression.evidence.restore.error_count = 1;
        assert_eq!(
            evaluate_migration_recovery_input(&regression)
                .unwrap()
                .decision,
            ReleaseGateDecision::Fail
        );
    }

    #[test]
    fn rejects_identity_splice_and_unobserved_claims() {
        let mut splice = input(true);
        splice.evidence.source_revision = "0".repeat(40);
        assert!(evaluate_migration_recovery_input(&splice).is_err());
        let mut claim = input(false);
        claim.evidence.backup.item_count = 1;
        assert!(evaluate_migration_recovery_input(&claim).is_err());
    }
}
