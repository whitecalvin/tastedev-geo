use std::collections::BTreeSet;

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

use crate::ReleaseGateDecision;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ProductionDistributedPolicy {
    pub minimum_node_count: u16,
    pub minimum_failure_domain_count: u16,
    pub minimum_safe_reads_per_node: u32,
    pub minimum_identity_checks_per_node: u32,
    pub minimum_edge_limit_checks_per_node: u32,
    pub minimum_shared_state_operations: u32,
    pub maximum_control_recovery_milliseconds: u64,
    pub maximum_rollback_milliseconds: u64,
    pub expected_previous_image_digest: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ProductionNodeEvidence {
    pub node_id: String,
    pub environment_digest: String,
    pub failure_domain_digest: String,
    pub safe_read_count: u32,
    pub safe_read_error_count: u32,
    pub authorized_identity_check_count: u32,
    pub authorized_identity_error_count: u32,
    pub unauthorized_identity_check_count: u32,
    pub unauthorized_identity_bypass_count: u32,
    pub edge_limit_check_count: u32,
    pub edge_limit_bypass_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct SharedStateEvidence {
    pub observation: ObservationStatus,
    pub operation_count: u32,
    pub error_count: u32,
    pub cache_consistency_preserved: bool,
    pub lock_exclusion_preserved: bool,
    pub audit_consistency_preserved: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RecoveryOutcome {
    Recovered,
    NotInjected,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ControlOutcome {
    Preserved,
    Violated,
    NotObserved,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ObservationStatus {
    Observed,
    NotObserved,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct RecoveryEvidence {
    pub outcome: RecoveryOutcome,
    pub recovery_milliseconds: u64,
    pub readiness: ControlOutcome,
    pub state_integrity: ControlOutcome,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RollbackActivation {
    Automatic,
    Manual,
    NotTriggered,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct RollbackEvidence {
    pub activation: RollbackActivation,
    pub recovery_milliseconds: u64,
    pub restored_image_digest: String,
    pub readiness: ControlOutcome,
    pub state_integrity: ControlOutcome,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ProductionDistributedEvidence {
    pub source_revision: String,
    pub candidate_image_digest: String,
    pub deployment_manifest_digest: String,
    pub identity_policy_digest: String,
    pub edge_policy_digest: String,
    pub nodes: Vec<ProductionNodeEvidence>,
    pub identity_revocation: ControlOutcome,
    pub identity_revocation_milliseconds: u64,
    pub shared_state: SharedStateEvidence,
    pub node_failure: RecoveryEvidence,
    pub network_partition: RecoveryEvidence,
    pub rollback: RollbackEvidence,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProductionDistributedReport {
    pub schema_version: u8,
    pub decision: ReleaseGateDecision,
    pub reason: String,
    pub source_revision: String,
    pub candidate_image_digest: String,
    pub deployment_manifest_digest: String,
    pub identity_policy_digest: String,
    pub edge_policy_digest: String,
    pub previous_image_digest: String,
    pub node_count: usize,
    pub failure_domain_count: usize,
    pub safe_read_count: u64,
    pub identity_check_count: u64,
    pub edge_limit_check_count: u64,
    pub shared_state_operation_count: u32,
}

/// Evaluates production-equivalent distributed controls without changing deployment state.
///
/// # Errors
/// Returns an error when policy, identity, cardinality, or counter invariants are invalid.
pub fn evaluate_production_distributed(
    policy: &ProductionDistributedPolicy,
    evidence: &ProductionDistributedEvidence,
) -> Result<ProductionDistributedReport> {
    validate_policy(policy)?;
    validate_evidence(evidence)?;
    if evidence.candidate_image_digest == policy.expected_previous_image_digest {
        bail!("rollback image must differ from the candidate image");
    }

    let node_count = evidence.nodes.len();
    let failure_domain_count = evidence
        .nodes
        .iter()
        .map(|node| node.failure_domain_digest.as_str())
        .collect::<BTreeSet<_>>()
        .len();
    let safe_read_count = evidence
        .nodes
        .iter()
        .map(|node| u64::from(node.safe_read_count))
        .sum();
    let identity_check_count = evidence
        .nodes
        .iter()
        .map(|node| {
            u64::from(node.authorized_identity_check_count)
                + u64::from(node.unauthorized_identity_check_count)
        })
        .sum();
    let edge_limit_check_count = evidence
        .nodes
        .iter()
        .map(|node| u64::from(node.edge_limit_check_count))
        .sum();

    let regression = evidence.nodes.iter().any(|node| {
        node.safe_read_error_count > 0
            || node.authorized_identity_error_count > 0
            || node.unauthorized_identity_bypass_count > 0
            || node.edge_limit_bypass_count > 0
    }) || evidence.identity_revocation == ControlOutcome::Violated
        || (evidence.identity_revocation == ControlOutcome::Preserved
            && evidence.identity_revocation_milliseconds
                > policy.maximum_control_recovery_milliseconds)
        || (evidence.shared_state.observation == ObservationStatus::Observed
            && (evidence.shared_state.error_count > 0
                || !evidence.shared_state.cache_consistency_preserved
                || !evidence.shared_state.lock_exclusion_preserved
                || !evidence.shared_state.audit_consistency_preserved))
        || recovery_regressed(
            &evidence.node_failure,
            policy.maximum_control_recovery_milliseconds,
        )
        || recovery_regressed(
            &evidence.network_partition,
            policy.maximum_control_recovery_milliseconds,
        )
        || rollback_regressed(
            &evidence.rollback,
            policy.maximum_rollback_milliseconds,
            &policy.expected_previous_image_digest,
        );

    let incomplete = node_count < usize::from(policy.minimum_node_count)
        || failure_domain_count < usize::from(policy.minimum_failure_domain_count)
        || evidence.nodes.iter().any(|node| {
            node.safe_read_count < policy.minimum_safe_reads_per_node
                || node.authorized_identity_check_count < policy.minimum_identity_checks_per_node
                || node.unauthorized_identity_check_count < policy.minimum_identity_checks_per_node
                || node.edge_limit_check_count < policy.minimum_edge_limit_checks_per_node
        })
        || evidence.identity_revocation == ControlOutcome::NotObserved
        || evidence.shared_state.observation == ObservationStatus::NotObserved
        || evidence.shared_state.operation_count < policy.minimum_shared_state_operations
        || evidence.node_failure.outcome == RecoveryOutcome::NotInjected
        || evidence.network_partition.outcome == RecoveryOutcome::NotInjected
        || evidence.rollback.activation == RollbackActivation::NotTriggered;
    let (decision, reason) = if regression {
        (ReleaseGateDecision::Fail, "distributed-control-regression")
    } else if incomplete {
        (ReleaseGateDecision::Hold, "distributed-evidence-incomplete")
    } else {
        (
            ReleaseGateDecision::Pass,
            "production-distributed-gate-passed",
        )
    };
    Ok(ProductionDistributedReport {
        schema_version: 2,
        decision,
        reason: reason.to_owned(),
        source_revision: evidence.source_revision.clone(),
        candidate_image_digest: evidence.candidate_image_digest.clone(),
        deployment_manifest_digest: evidence.deployment_manifest_digest.clone(),
        identity_policy_digest: evidence.identity_policy_digest.clone(),
        edge_policy_digest: evidence.edge_policy_digest.clone(),
        previous_image_digest: policy.expected_previous_image_digest.clone(),
        node_count,
        failure_domain_count,
        safe_read_count,
        identity_check_count,
        edge_limit_check_count,
        shared_state_operation_count: evidence.shared_state.operation_count,
    })
}

fn validate_policy(policy: &ProductionDistributedPolicy) -> Result<()> {
    if !(2..=256).contains(&policy.minimum_node_count)
        || !(2..=policy.minimum_node_count).contains(&policy.minimum_failure_domain_count)
        || policy.minimum_safe_reads_per_node < 4
        || policy.minimum_identity_checks_per_node < 2
        || policy.minimum_edge_limit_checks_per_node < 10
        || policy.minimum_shared_state_operations < 10
        || policy.maximum_control_recovery_milliseconds == 0
        || policy.maximum_control_recovery_milliseconds > 86_400_000
        || policy.maximum_rollback_milliseconds == 0
        || policy.maximum_rollback_milliseconds > 86_400_000
        || !is_sha256(&policy.expected_previous_image_digest)
    {
        bail!("invalid production distributed policy");
    }
    Ok(())
}

fn validate_evidence(evidence: &ProductionDistributedEvidence) -> Result<()> {
    if evidence.source_revision.len() != 40
        || !evidence
            .source_revision
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
        || !is_sha256(&evidence.candidate_image_digest)
        || !is_sha256(&evidence.deployment_manifest_digest)
        || !is_sha256(&evidence.identity_policy_digest)
        || !is_sha256(&evidence.edge_policy_digest)
        || evidence.nodes.is_empty()
        || evidence.nodes.len() > 256
    {
        bail!("invalid production distributed evidence identity");
    }
    let mut node_ids = BTreeSet::new();
    let mut environments = BTreeSet::new();
    for node in &evidence.nodes {
        if !valid_id(&node.node_id)
            || !is_sha256(&node.environment_digest)
            || !is_sha256(&node.failure_domain_digest)
            || !node_ids.insert(node.node_id.as_str())
            || !environments.insert(node.environment_digest.as_str())
            || node.safe_read_error_count > node.safe_read_count
            || node.authorized_identity_error_count > node.authorized_identity_check_count
            || node.unauthorized_identity_bypass_count > node.unauthorized_identity_check_count
            || node.edge_limit_bypass_count > node.edge_limit_check_count
        {
            bail!("invalid production distributed node evidence");
        }
    }
    if evidence.shared_state.error_count > evidence.shared_state.operation_count
        || !is_sha256(&evidence.rollback.restored_image_digest)
    {
        bail!("invalid production distributed observation counters");
    }
    if evidence.identity_revocation == ControlOutcome::NotObserved
        && evidence.identity_revocation_milliseconds != 0
    {
        bail!("unobserved identity revocation contains claimed results");
    }
    if evidence.shared_state.observation == ObservationStatus::NotObserved
        && (evidence.shared_state.operation_count != 0
            || evidence.shared_state.error_count != 0
            || evidence.shared_state.cache_consistency_preserved
            || evidence.shared_state.lock_exclusion_preserved
            || evidence.shared_state.audit_consistency_preserved)
    {
        bail!("unobserved shared state contains claimed results");
    }
    validate_recovery(&evidence.node_failure)?;
    validate_recovery(&evidence.network_partition)?;
    validate_rollback(&evidence.rollback)?;
    Ok(())
}

fn validate_recovery(evidence: &RecoveryEvidence) -> Result<()> {
    if evidence.outcome == RecoveryOutcome::NotInjected
        && (evidence.recovery_milliseconds != 0
            || evidence.readiness != ControlOutcome::NotObserved
            || evidence.state_integrity != ControlOutcome::NotObserved)
    {
        bail!("uninjected recovery contains claimed observations");
    }
    if evidence.outcome != RecoveryOutcome::NotInjected
        && (evidence.readiness == ControlOutcome::NotObserved
            || evidence.state_integrity == ControlOutcome::NotObserved)
    {
        bail!("injected recovery omits control observations");
    }
    Ok(())
}

fn validate_rollback(evidence: &RollbackEvidence) -> Result<()> {
    if evidence.activation == RollbackActivation::NotTriggered
        && (evidence.recovery_milliseconds != 0
            || evidence.readiness != ControlOutcome::NotObserved
            || evidence.state_integrity != ControlOutcome::NotObserved)
    {
        bail!("untriggered rollback contains claimed observations");
    }
    if evidence.activation != RollbackActivation::NotTriggered
        && (evidence.readiness == ControlOutcome::NotObserved
            || evidence.state_integrity == ControlOutcome::NotObserved)
    {
        bail!("triggered rollback omits control observations");
    }
    Ok(())
}

fn recovery_regressed(evidence: &RecoveryEvidence, maximum_milliseconds: u64) -> bool {
    evidence.outcome == RecoveryOutcome::Failed
        || (evidence.outcome == RecoveryOutcome::Recovered
            && (evidence.recovery_milliseconds > maximum_milliseconds
                || evidence.readiness != ControlOutcome::Preserved
                || evidence.state_integrity != ControlOutcome::Preserved))
}

fn rollback_regressed(
    evidence: &RollbackEvidence,
    maximum_milliseconds: u64,
    expected_previous_image_digest: &str,
) -> bool {
    evidence.activation == RollbackActivation::Manual
        || (evidence.activation == RollbackActivation::Automatic
            && (evidence.recovery_milliseconds > maximum_milliseconds
                || evidence.restored_image_digest != expected_previous_image_digest
                || evidence.readiness != ControlOutcome::Preserved
                || evidence.state_integrity != ControlOutcome::Preserved))
}

fn is_sha256(value: &str) -> bool {
    value.len() == 71
        && value.starts_with("sha256:")
        && value[7..]
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
}

fn valid_id(value: &str) -> bool {
    let bytes = value.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 64
        && bytes
            .first()
            .is_some_and(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        && bytes
            .last()
            .is_some_and(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        && value.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'_' | b'.')
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn digest(character: char) -> String {
        format!("sha256:{}", character.to_string().repeat(64))
    }

    fn policy() -> ProductionDistributedPolicy {
        ProductionDistributedPolicy {
            minimum_node_count: 2,
            minimum_failure_domain_count: 2,
            minimum_safe_reads_per_node: 4,
            minimum_identity_checks_per_node: 2,
            minimum_edge_limit_checks_per_node: 10,
            minimum_shared_state_operations: 10,
            maximum_control_recovery_milliseconds: 30_000,
            maximum_rollback_milliseconds: 60_000,
            expected_previous_image_digest: digest('9'),
        }
    }

    fn recovery() -> RecoveryEvidence {
        RecoveryEvidence {
            outcome: RecoveryOutcome::Recovered,
            recovery_milliseconds: 1_000,
            readiness: ControlOutcome::Preserved,
            state_integrity: ControlOutcome::Preserved,
        }
    }

    fn node(id: &str, environment: char, failure_domain: char) -> ProductionNodeEvidence {
        ProductionNodeEvidence {
            node_id: id.to_owned(),
            environment_digest: digest(environment),
            failure_domain_digest: digest(failure_domain),
            safe_read_count: 4,
            safe_read_error_count: 0,
            authorized_identity_check_count: 2,
            authorized_identity_error_count: 0,
            unauthorized_identity_check_count: 2,
            unauthorized_identity_bypass_count: 0,
            edge_limit_check_count: 10,
            edge_limit_bypass_count: 0,
        }
    }

    fn evidence() -> ProductionDistributedEvidence {
        ProductionDistributedEvidence {
            source_revision: "1".repeat(40),
            candidate_image_digest: digest('2'),
            deployment_manifest_digest: digest('3'),
            identity_policy_digest: digest('4'),
            edge_policy_digest: digest('5'),
            nodes: vec![node("node-a", '6', '7'), node("node-b", '8', '9')],
            identity_revocation: ControlOutcome::Preserved,
            identity_revocation_milliseconds: 1_000,
            shared_state: SharedStateEvidence {
                observation: ObservationStatus::Observed,
                operation_count: 10,
                error_count: 0,
                cache_consistency_preserved: true,
                lock_exclusion_preserved: true,
                audit_consistency_preserved: true,
            },
            node_failure: recovery(),
            network_partition: recovery(),
            rollback: RollbackEvidence {
                activation: RollbackActivation::Automatic,
                recovery_milliseconds: 2_000,
                restored_image_digest: digest('9'),
                readiness: ControlOutcome::Preserved,
                state_integrity: ControlOutcome::Preserved,
            },
        }
    }

    #[test]
    fn passes_complete_production_distributed_controls() {
        let report = evaluate_production_distributed(&policy(), &evidence()).unwrap();
        assert_eq!(report.decision, ReleaseGateDecision::Pass);
        assert_eq!(report.node_count, 2);
        assert_eq!(report.failure_domain_count, 2);
        assert_eq!(report.source_revision, "1".repeat(40));
        assert_eq!(report.candidate_image_digest, digest('2'));
        assert_eq!(report.previous_image_digest, digest('9'));
    }

    #[test]
    fn holds_incomplete_samples_but_fails_any_regression() {
        let mut incomplete = evidence();
        incomplete.nodes[0].safe_read_count = 3;
        assert_eq!(
            evaluate_production_distributed(&policy(), &incomplete)
                .unwrap()
                .decision,
            ReleaseGateDecision::Hold
        );

        incomplete.nodes[0].unauthorized_identity_bypass_count = 1;
        assert_eq!(
            evaluate_production_distributed(&policy(), &incomplete)
                .unwrap()
                .decision,
            ReleaseGateDecision::Fail
        );
    }

    #[test]
    fn rejects_duplicate_nodes_weak_policy_and_counter_drift() {
        let mut duplicate = evidence();
        duplicate.nodes[1].environment_digest = duplicate.nodes[0].environment_digest.clone();
        assert!(evaluate_production_distributed(&policy(), &duplicate).is_err());

        let mut weak = policy();
        weak.minimum_edge_limit_checks_per_node = 1;
        assert!(evaluate_production_distributed(&weak, &evidence()).is_err());

        let mut counters = evidence();
        counters.nodes[0].safe_read_error_count = 5;
        assert!(evaluate_production_distributed(&policy(), &counters).is_err());
    }

    #[test]
    fn production_distributed_gate_contract_is_fail_closed() {
        assert_eq!(
            evaluate_production_distributed(&policy(), &evidence())
                .unwrap()
                .decision,
            ReleaseGateDecision::Pass
        );
        let mut incomplete = evidence();
        incomplete.shared_state.operation_count = 9;
        assert_eq!(
            evaluate_production_distributed(&policy(), &incomplete)
                .unwrap()
                .decision,
            ReleaseGateDecision::Hold
        );
        incomplete.shared_state.lock_exclusion_preserved = false;
        assert_eq!(
            evaluate_production_distributed(&policy(), &incomplete)
                .unwrap()
                .decision,
            ReleaseGateDecision::Fail
        );
        let mut spliced = evidence();
        spliced.nodes[1].environment_digest = spliced.nodes[0].environment_digest.clone();
        assert!(evaluate_production_distributed(&policy(), &spliced).is_err());
    }

    #[test]
    fn holds_unobserved_controls_without_claiming_success() {
        let mut unobserved = evidence();
        for node in &mut unobserved.nodes {
            node.safe_read_count = 0;
            node.authorized_identity_check_count = 0;
            node.unauthorized_identity_check_count = 0;
            node.edge_limit_check_count = 0;
        }
        unobserved.identity_revocation = ControlOutcome::NotObserved;
        unobserved.identity_revocation_milliseconds = 0;
        unobserved.shared_state = SharedStateEvidence {
            observation: ObservationStatus::NotObserved,
            operation_count: 0,
            error_count: 0,
            cache_consistency_preserved: false,
            lock_exclusion_preserved: false,
            audit_consistency_preserved: false,
        };
        unobserved.node_failure = RecoveryEvidence {
            outcome: RecoveryOutcome::NotInjected,
            recovery_milliseconds: 0,
            readiness: ControlOutcome::NotObserved,
            state_integrity: ControlOutcome::NotObserved,
        };
        unobserved.network_partition = unobserved.node_failure.clone();
        unobserved.rollback = RollbackEvidence {
            activation: RollbackActivation::NotTriggered,
            recovery_milliseconds: 0,
            restored_image_digest: policy().expected_previous_image_digest,
            readiness: ControlOutcome::NotObserved,
            state_integrity: ControlOutcome::NotObserved,
        };
        let report = evaluate_production_distributed(&policy(), &unobserved).unwrap();
        assert_eq!(report.decision, ReleaseGateDecision::Hold);
        assert_eq!(report.schema_version, 2);

        unobserved.shared_state.cache_consistency_preserved = true;
        assert!(evaluate_production_distributed(&policy(), &unobserved).is_err());
    }
}
