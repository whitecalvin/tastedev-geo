use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

use crate::ReleaseGateDecision;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct OciRuntimeInput {
    pub schema_version: u8,
    pub policy: OciRuntimePolicy,
    pub evidence: OciRuntimeEvidence,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct OciRuntimePolicy {
    pub expected_source_revision: String,
    pub expected_candidate_image_digest: String,
    pub expected_runtime_archive_digest: String,
    pub minimum_runtime_instances: u16,
    pub minimum_safe_read_count: u64,
    pub minimum_authorized_write_count: u64,
    pub maximum_graceful_shutdown_milliseconds: u64,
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct OciRuntimeEvidence {
    pub source_revision: String,
    pub candidate_image_digest: String,
    pub runtime_archive_digest: String,
    pub deployment_environment_digest: String,
    pub data_manifest_digest: String,
    pub cache_manifest_digest: String,
    pub state_manifest_digest: String,
    pub observation: ObservationStatus,
    pub runtime_instances: u16,
    pub safe_read_count: u64,
    pub authorized_write_count: u64,
    pub error_count: u64,
    pub immutable_image: ControlStatus,
    pub runtime_non_root: ControlStatus,
    pub root_read_only: ControlStatus,
    pub network_isolated: ControlStatus,
    pub capabilities_dropped: ControlStatus,
    pub no_new_privileges: ControlStatus,
    pub data_mount_read_only: ControlStatus,
    pub data_integrity_preserved: ControlStatus,
    pub cache_mount_writable: ControlStatus,
    pub cache_restart_stable: ControlStatus,
    pub state_mount_writable: ControlStatus,
    pub state_restart_stable: ControlStatus,
    pub health_passed: ControlStatus,
    pub graceful_shutdown_observed: ControlStatus,
    pub graceful_shutdown_exit_code: i32,
    pub graceful_shutdown_milliseconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OciRuntimeReport {
    pub schema_version: u8,
    pub decision: ReleaseGateDecision,
    pub reason: String,
    pub source_revision: String,
    pub candidate_image_digest: String,
    pub runtime_archive_digest: String,
    pub deployment_environment_digest: String,
    pub data_manifest_digest: String,
    pub cache_manifest_digest: String,
    pub state_manifest_digest: String,
    pub runtime_instances: u16,
    pub safe_read_count: u64,
    pub authorized_write_count: u64,
    pub graceful_shutdown_milliseconds: u64,
}

/// Evaluates production-equivalent OCI runtime and mount observations.
///
/// # Errors
/// Returns an error for malformed identities, unsupported schemas, or claims attached to an
/// explicitly unobserved run.
pub fn evaluate_oci_runtime_input(input: &OciRuntimeInput) -> Result<OciRuntimeReport> {
    if input.schema_version != 1 {
        bail!("unsupported OCI runtime evidence schema");
    }
    validate_policy(&input.policy)?;
    validate_evidence(&input.evidence)?;
    let policy = &input.policy;
    let evidence = &input.evidence;
    if evidence.source_revision != policy.expected_source_revision
        || evidence.candidate_image_digest != policy.expected_candidate_image_digest
        || evidence.runtime_archive_digest != policy.expected_runtime_archive_digest
    {
        bail!("OCI runtime evidence identity differs from policy");
    }
    let controls = [
        evidence.immutable_image,
        evidence.runtime_non_root,
        evidence.root_read_only,
        evidence.network_isolated,
        evidence.capabilities_dropped,
        evidence.no_new_privileges,
        evidence.data_mount_read_only,
        evidence.data_integrity_preserved,
        evidence.cache_mount_writable,
        evidence.cache_restart_stable,
        evidence.state_mount_writable,
        evidence.state_restart_stable,
        evidence.health_passed,
        evidence.graceful_shutdown_observed,
    ];
    let observed = evidence.observation == ObservationStatus::Observed;
    let regression = observed
        && (evidence.error_count > 0
            || controls.contains(&ControlStatus::Violated)
            || evidence.graceful_shutdown_exit_code != 0
            || evidence.graceful_shutdown_milliseconds
                > policy.maximum_graceful_shutdown_milliseconds);
    let incomplete = !observed
        || controls.contains(&ControlStatus::NotObserved)
        || evidence.runtime_instances < policy.minimum_runtime_instances
        || evidence.safe_read_count < policy.minimum_safe_read_count
        || evidence.authorized_write_count < policy.minimum_authorized_write_count;
    let (decision, reason) = if regression {
        (ReleaseGateDecision::Fail, "oci-runtime-regression")
    } else if incomplete {
        (ReleaseGateDecision::Hold, "oci-runtime-incomplete")
    } else {
        (ReleaseGateDecision::Pass, "oci-runtime-passed")
    };
    Ok(OciRuntimeReport {
        schema_version: 1,
        decision,
        reason: reason.to_owned(),
        source_revision: evidence.source_revision.clone(),
        candidate_image_digest: evidence.candidate_image_digest.clone(),
        runtime_archive_digest: evidence.runtime_archive_digest.clone(),
        deployment_environment_digest: evidence.deployment_environment_digest.clone(),
        data_manifest_digest: evidence.data_manifest_digest.clone(),
        cache_manifest_digest: evidence.cache_manifest_digest.clone(),
        state_manifest_digest: evidence.state_manifest_digest.clone(),
        runtime_instances: evidence.runtime_instances,
        safe_read_count: evidence.safe_read_count,
        authorized_write_count: evidence.authorized_write_count,
        graceful_shutdown_milliseconds: evidence.graceful_shutdown_milliseconds,
    })
}

fn validate_policy(policy: &OciRuntimePolicy) -> Result<()> {
    if !is_revision(&policy.expected_source_revision)
        || !is_digest(&policy.expected_candidate_image_digest)
        || !is_digest(&policy.expected_runtime_archive_digest)
        || policy.minimum_runtime_instances < 2
        || policy.minimum_safe_read_count == 0
        || policy.minimum_authorized_write_count == 0
        || policy.maximum_graceful_shutdown_milliseconds == 0
    {
        bail!("OCI runtime policy is invalid");
    }
    Ok(())
}

fn validate_evidence(evidence: &OciRuntimeEvidence) -> Result<()> {
    for value in [
        evidence.candidate_image_digest.as_str(),
        evidence.runtime_archive_digest.as_str(),
        evidence.deployment_environment_digest.as_str(),
        evidence.data_manifest_digest.as_str(),
        evidence.cache_manifest_digest.as_str(),
        evidence.state_manifest_digest.as_str(),
    ] {
        if !is_digest(value) {
            bail!("OCI runtime evidence digest is invalid");
        }
    }
    if !is_revision(&evidence.source_revision) {
        bail!("OCI runtime source revision is invalid");
    }
    if evidence.observation == ObservationStatus::NotObserved
        && (evidence.runtime_instances != 0
            || evidence.safe_read_count != 0
            || evidence.authorized_write_count != 0
            || evidence.error_count != 0
            || evidence.immutable_image != ControlStatus::NotObserved
            || evidence.runtime_non_root != ControlStatus::NotObserved
            || evidence.root_read_only != ControlStatus::NotObserved
            || evidence.network_isolated != ControlStatus::NotObserved
            || evidence.capabilities_dropped != ControlStatus::NotObserved
            || evidence.no_new_privileges != ControlStatus::NotObserved
            || evidence.data_mount_read_only != ControlStatus::NotObserved
            || evidence.data_integrity_preserved != ControlStatus::NotObserved
            || evidence.cache_mount_writable != ControlStatus::NotObserved
            || evidence.cache_restart_stable != ControlStatus::NotObserved
            || evidence.state_mount_writable != ControlStatus::NotObserved
            || evidence.state_restart_stable != ControlStatus::NotObserved
            || evidence.health_passed != ControlStatus::NotObserved
            || evidence.graceful_shutdown_observed != ControlStatus::NotObserved
            || evidence.graceful_shutdown_exit_code != 0
            || evidence.graceful_shutdown_milliseconds != 0)
    {
        bail!("unobserved OCI runtime contains claimed results");
    }
    Ok(())
}

fn is_revision(value: &str) -> bool {
    value.len() == 40
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn is_digest(value: &str) -> bool {
    value.len() == 71
        && value.starts_with("sha256:")
        && value[7..]
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn digest(value: char) -> String {
        format!("sha256:{}", value.to_string().repeat(64))
    }
    fn control(observed: bool) -> ControlStatus {
        if observed {
            ControlStatus::Preserved
        } else {
            ControlStatus::NotObserved
        }
    }
    fn input(observed: bool) -> OciRuntimeInput {
        OciRuntimeInput {
            schema_version: 1,
            policy: OciRuntimePolicy {
                expected_source_revision: "a".repeat(40),
                expected_candidate_image_digest: digest('b'),
                expected_runtime_archive_digest: digest('c'),
                minimum_runtime_instances: 2,
                minimum_safe_read_count: 2,
                minimum_authorized_write_count: 1,
                maximum_graceful_shutdown_milliseconds: 10_000,
            },
            evidence: OciRuntimeEvidence {
                source_revision: "a".repeat(40),
                candidate_image_digest: digest('b'),
                runtime_archive_digest: digest('c'),
                deployment_environment_digest: digest('d'),
                data_manifest_digest: digest('e'),
                cache_manifest_digest: digest('f'),
                state_manifest_digest: digest('1'),
                observation: if observed {
                    ObservationStatus::Observed
                } else {
                    ObservationStatus::NotObserved
                },
                runtime_instances: if observed { 2 } else { 0 },
                safe_read_count: if observed { 2 } else { 0 },
                authorized_write_count: u64::from(observed),
                error_count: 0,
                immutable_image: control(observed),
                runtime_non_root: control(observed),
                root_read_only: control(observed),
                network_isolated: control(observed),
                capabilities_dropped: control(observed),
                no_new_privileges: control(observed),
                data_mount_read_only: control(observed),
                data_integrity_preserved: control(observed),
                cache_mount_writable: control(observed),
                cache_restart_stable: control(observed),
                state_mount_writable: control(observed),
                state_restart_stable: control(observed),
                health_passed: control(observed),
                graceful_shutdown_observed: control(observed),
                graceful_shutdown_exit_code: 0,
                graceful_shutdown_milliseconds: u64::from(observed),
            },
        }
    }

    #[test]
    fn passes_complete_production_runtime_controls() {
        assert_eq!(
            evaluate_oci_runtime_input(&input(true)).unwrap().decision,
            ReleaseGateDecision::Pass
        );
    }

    #[test]
    fn holds_unobserved_and_fails_control_regression() {
        assert_eq!(
            evaluate_oci_runtime_input(&input(false)).unwrap().decision,
            ReleaseGateDecision::Hold
        );
        let mut failed = input(true);
        failed.evidence.root_read_only = ControlStatus::Violated;
        assert_eq!(
            evaluate_oci_runtime_input(&failed).unwrap().decision,
            ReleaseGateDecision::Fail
        );
    }

    #[test]
    fn rejects_splice_weak_policy_and_unobserved_claims() {
        let mut splice = input(true);
        splice.evidence.runtime_archive_digest = digest('9');
        assert!(evaluate_oci_runtime_input(&splice).is_err());
        let mut weak = input(true);
        weak.policy.minimum_runtime_instances = 1;
        assert!(evaluate_oci_runtime_input(&weak).is_err());
        let mut claim = input(false);
        claim.evidence.health_passed = ControlStatus::Preserved;
        assert!(evaluate_oci_runtime_input(&claim).is_err());
    }
}
