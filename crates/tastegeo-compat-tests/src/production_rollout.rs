use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

use crate::ReleaseGateDecision;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ProductionRolloutInput {
    pub schema_version: u8,
    pub policy: ProductionRolloutPolicy,
    pub evidence: ProductionRolloutEvidence,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ProductionRolloutPolicy {
    pub expected_source_revision: String,
    pub expected_candidate_image_digest: String,
    pub expected_previous_image_digest: String,
    pub minimum_shadow_samples: u64,
    pub minimum_canary_samples: u64,
    pub minimum_post_rollback_reads: u64,
    pub maximum_mismatch_basis_points: u16,
    pub maximum_candidate_error_basis_points: u16,
    pub maximum_rollback_milliseconds: u64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ObservationStatus {
    Observed,
    NotObserved,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ControlStatus {
    Preserved,
    Violated,
    NotObserved,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RollbackActivation {
    Automatic,
    Manual,
    NotTriggered,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct StageEvidence {
    pub observation: ObservationStatus,
    pub sample_count: u64,
    pub mismatch_count: u64,
    pub candidate_error_count: u64,
    pub security_regression_count: u64,
    pub observation_digest: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct AutomaticRollbackEvidence {
    pub activation: RollbackActivation,
    pub trigger_observation_digest: String,
    pub restored_image_digest: String,
    pub recovery_milliseconds: u64,
    pub readiness: ControlStatus,
    pub state_integrity: ControlStatus,
    pub post_rollback_read_count: u64,
    pub post_rollback_error_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ProductionRolloutEvidence {
    pub source_revision: String,
    pub candidate_image_digest: String,
    pub previous_image_digest: String,
    pub deployment_environment_digest: String,
    pub traffic_policy_digest: String,
    pub state_before_digest: String,
    pub state_after_rollback_digest: String,
    pub shadow: StageEvidence,
    pub canary: StageEvidence,
    pub rollback: AutomaticRollbackEvidence,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProductionRolloutReport {
    pub schema_version: u8,
    pub decision: ReleaseGateDecision,
    pub reason: String,
    pub source_revision: String,
    pub candidate_image_digest: String,
    pub previous_image_digest: String,
    pub deployment_environment_digest: String,
    pub traffic_policy_digest: String,
    pub state_digest: String,
    pub shadow_sample_count: u64,
    pub canary_sample_count: u64,
    pub post_rollback_read_count: u64,
    pub rollback_milliseconds: u64,
}

/// Evaluates production shadow, canary, automatic rollback, and state-integrity evidence.
///
/// # Errors
/// Returns an error for malformed policy/identity, impossible counters, or claims on unobserved
/// stages.
pub fn evaluate_production_rollout_input(
    input: &ProductionRolloutInput,
) -> Result<ProductionRolloutReport> {
    if input.schema_version != 1 {
        bail!("unsupported production rollout schema");
    }
    validate_policy(&input.policy)?;
    validate_evidence(&input.evidence)?;
    let policy = &input.policy;
    let evidence = &input.evidence;
    if evidence.source_revision != policy.expected_source_revision
        || evidence.candidate_image_digest != policy.expected_candidate_image_digest
        || evidence.previous_image_digest != policy.expected_previous_image_digest
    {
        bail!("production rollout identity differs from policy");
    }
    if evidence.candidate_image_digest == evidence.previous_image_digest {
        bail!("rollback image must differ from candidate");
    }
    let stage_regression =
        stage_regressed(&evidence.shadow, policy) || stage_regressed(&evidence.canary, policy);
    let rollback_regression = evidence.rollback.activation == RollbackActivation::Automatic
        && (evidence.rollback.restored_image_digest != evidence.previous_image_digest
            || evidence.rollback.recovery_milliseconds > policy.maximum_rollback_milliseconds
            || evidence.rollback.readiness == ControlStatus::Violated
            || evidence.rollback.state_integrity == ControlStatus::Violated
            || evidence.rollback.post_rollback_error_count > 0
            || evidence.state_before_digest != evidence.state_after_rollback_digest);
    let incomplete = evidence.shadow.observation == ObservationStatus::NotObserved
        || evidence.canary.observation == ObservationStatus::NotObserved
        || evidence.shadow.sample_count < policy.minimum_shadow_samples
        || evidence.canary.sample_count < policy.minimum_canary_samples
        || evidence.rollback.activation != RollbackActivation::Automatic
        || evidence.rollback.readiness == ControlStatus::NotObserved
        || evidence.rollback.state_integrity == ControlStatus::NotObserved
        || evidence.rollback.post_rollback_read_count < policy.minimum_post_rollback_reads;
    let (decision, reason) = if stage_regression || rollback_regression {
        (ReleaseGateDecision::Fail, "production-rollout-regression")
    } else if incomplete {
        (ReleaseGateDecision::Hold, "production-rollout-incomplete")
    } else {
        (ReleaseGateDecision::Pass, "production-rollout-passed")
    };
    Ok(ProductionRolloutReport {
        schema_version: 1,
        decision,
        reason: reason.to_owned(),
        source_revision: evidence.source_revision.clone(),
        candidate_image_digest: evidence.candidate_image_digest.clone(),
        previous_image_digest: evidence.previous_image_digest.clone(),
        deployment_environment_digest: evidence.deployment_environment_digest.clone(),
        traffic_policy_digest: evidence.traffic_policy_digest.clone(),
        state_digest: evidence.state_after_rollback_digest.clone(),
        shadow_sample_count: evidence.shadow.sample_count,
        canary_sample_count: evidence.canary.sample_count,
        post_rollback_read_count: evidence.rollback.post_rollback_read_count,
        rollback_milliseconds: evidence.rollback.recovery_milliseconds,
    })
}

fn stage_regressed(stage: &StageEvidence, policy: &ProductionRolloutPolicy) -> bool {
    stage.observation == ObservationStatus::Observed
        && (stage.security_regression_count > 0
            || exceeds(
                stage.mismatch_count,
                stage.sample_count,
                policy.maximum_mismatch_basis_points,
            )
            || exceeds(
                stage.candidate_error_count,
                stage.sample_count,
                policy.maximum_candidate_error_basis_points,
            ))
}
fn exceeds(count: u64, total: u64, maximum: u16) -> bool {
    total > 0 && u128::from(count) * 10_000 > u128::from(total) * u128::from(maximum)
}

fn validate_policy(policy: &ProductionRolloutPolicy) -> Result<()> {
    if !is_revision(&policy.expected_source_revision)
        || !is_digest(&policy.expected_candidate_image_digest)
        || !is_digest(&policy.expected_previous_image_digest)
        || policy.expected_candidate_image_digest == policy.expected_previous_image_digest
        || policy.minimum_shadow_samples == 0
        || policy.minimum_canary_samples == 0
        || policy.minimum_post_rollback_reads == 0
        || policy.maximum_mismatch_basis_points > 10_000
        || policy.maximum_candidate_error_basis_points > 10_000
        || policy.maximum_rollback_milliseconds == 0
    {
        bail!("production rollout policy is invalid")
    }
    Ok(())
}
fn validate_evidence(evidence: &ProductionRolloutEvidence) -> Result<()> {
    if !is_revision(&evidence.source_revision) {
        bail!("production rollout source revision is invalid")
    }
    for digest in [
        &evidence.candidate_image_digest,
        &evidence.previous_image_digest,
        &evidence.deployment_environment_digest,
        &evidence.traffic_policy_digest,
        &evidence.state_before_digest,
        &evidence.state_after_rollback_digest,
        &evidence.shadow.observation_digest,
        &evidence.canary.observation_digest,
        &evidence.rollback.trigger_observation_digest,
        &evidence.rollback.restored_image_digest,
    ] {
        if !is_digest(digest) {
            bail!("production rollout digest is invalid")
        }
    }
    for stage in [&evidence.shadow, &evidence.canary] {
        if stage.mismatch_count > stage.sample_count
            || stage.candidate_error_count > stage.sample_count
            || stage.security_regression_count > stage.sample_count
        {
            bail!("production rollout counters are invalid")
        }
        if stage.observation == ObservationStatus::NotObserved
            && (stage.sample_count != 0
                || stage.mismatch_count != 0
                || stage.candidate_error_count != 0
                || stage.security_regression_count != 0)
        {
            bail!("unobserved rollout stage contains claims")
        }
    }
    if evidence.rollback.activation == RollbackActivation::NotTriggered
        && (evidence.rollback.recovery_milliseconds != 0
            || evidence.rollback.readiness != ControlStatus::NotObserved
            || evidence.rollback.state_integrity != ControlStatus::NotObserved
            || evidence.rollback.post_rollback_read_count != 0
            || evidence.rollback.post_rollback_error_count != 0)
    {
        bail!("untriggered rollback contains claims")
    }
    Ok(())
}
fn is_revision(value: &str) -> bool {
    value.len() == 40
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn is_digest(value: &str) -> bool {
    value.len() == 71
        && value.starts_with("sha256:")
        && value[7..]
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn d(c: char) -> String {
        format!("sha256:{}", c.to_string().repeat(64))
    }
    fn stage(observed: bool) -> StageEvidence {
        StageEvidence {
            observation: if observed {
                ObservationStatus::Observed
            } else {
                ObservationStatus::NotObserved
            },
            sample_count: if observed { 10 } else { 0 },
            mismatch_count: 0,
            candidate_error_count: 0,
            security_regression_count: 0,
            observation_digest: d('9'),
        }
    }
    fn input(observed: bool) -> ProductionRolloutInput {
        ProductionRolloutInput {
            schema_version: 1,
            policy: ProductionRolloutPolicy {
                expected_source_revision: "a".repeat(40),
                expected_candidate_image_digest: d('b'),
                expected_previous_image_digest: d('c'),
                minimum_shadow_samples: 10,
                minimum_canary_samples: 10,
                minimum_post_rollback_reads: 2,
                maximum_mismatch_basis_points: 0,
                maximum_candidate_error_basis_points: 0,
                maximum_rollback_milliseconds: 100,
            },
            evidence: ProductionRolloutEvidence {
                source_revision: "a".repeat(40),
                candidate_image_digest: d('b'),
                previous_image_digest: d('c'),
                deployment_environment_digest: d('d'),
                traffic_policy_digest: d('e'),
                state_before_digest: d('f'),
                state_after_rollback_digest: d('f'),
                shadow: stage(observed),
                canary: stage(observed),
                rollback: AutomaticRollbackEvidence {
                    activation: if observed {
                        RollbackActivation::Automatic
                    } else {
                        RollbackActivation::NotTriggered
                    },
                    trigger_observation_digest: d('1'),
                    restored_image_digest: d('c'),
                    recovery_milliseconds: u64::from(observed),
                    readiness: if observed {
                        ControlStatus::Preserved
                    } else {
                        ControlStatus::NotObserved
                    },
                    state_integrity: if observed {
                        ControlStatus::Preserved
                    } else {
                        ControlStatus::NotObserved
                    },
                    post_rollback_read_count: if observed { 2 } else { 0 },
                    post_rollback_error_count: 0,
                },
            },
        }
    }
    #[test]
    fn passes_complete_rollout() {
        assert_eq!(
            evaluate_production_rollout_input(&input(true))
                .unwrap()
                .decision,
            ReleaseGateDecision::Pass
        );
    }
    #[test]
    fn holds_incomplete_and_fails_regression() {
        assert_eq!(
            evaluate_production_rollout_input(&input(false))
                .unwrap()
                .decision,
            ReleaseGateDecision::Hold
        );
        let mut failed = input(true);
        failed.evidence.canary.candidate_error_count = 1;
        assert_eq!(
            evaluate_production_rollout_input(&failed).unwrap().decision,
            ReleaseGateDecision::Fail
        );
    }
    #[test]
    fn rejects_splice_weak_policy_and_unobserved_claims() {
        let mut splice = input(true);
        splice.evidence.source_revision = "0".repeat(40);
        assert!(evaluate_production_rollout_input(&splice).is_err());
        let mut weak = input(true);
        weak.policy.minimum_shadow_samples = 0;
        assert!(evaluate_production_rollout_input(&weak).is_err());
        let mut claim = input(false);
        claim.evidence.shadow.sample_count = 1;
        assert!(evaluate_production_rollout_input(&claim).is_err());
    }
}
