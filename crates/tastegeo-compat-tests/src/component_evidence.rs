use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

use crate::ReleaseGateDecision;

pub const COMPONENT_EVIDENCE_SCHEMA_VERSION: u8 = 1;
pub const COMPONENT_POLICY_REVISION: &str = "core-release-components-v1";

pub const REQUIRED_COMPONENT_CHECKS: [(&str, &[&str]); 9] = [
    (
        "license-review",
        &[
            "project-license",
            "dependency-licenses",
            "third-party-notices",
            "corresponding-source",
        ],
    ),
    (
        "ogc-conformance",
        &["ows-common", "wms", "wfs", "wmts", "wcs"],
    ),
    (
        "differential-compatibility",
        &[
            "same-identity",
            "postgis-results",
            "cancellation-timeout",
            "core-services",
            "known-differences",
        ],
    ),
    (
        "security",
        &[
            "attack-matrix",
            "hosted-fuzz",
            "vulnerability-scan",
            "native-ffi-audit",
            "distributed-controls",
        ],
    ),
    (
        "migration-backup-restore",
        &[
            "data-dir-migration",
            "backup",
            "restore",
            "rollback",
            "rto-rpo",
        ],
    ),
    (
        "oci-runtime",
        &[
            "immutable-image",
            "non-root",
            "read-only-root",
            "network-isolation",
            "production-mounts",
            "health-termination",
        ],
    ),
    (
        "rollout",
        &["shadow", "canary", "automatic-rollback", "state-integrity"],
    ),
    (
        "hosted-build",
        &[
            "clean-build",
            "workspace-tests",
            "sbom-provenance",
            "reproducibility",
        ],
    ),
    (
        "distributed-runtime",
        &[
            "node-independence",
            "identity-edge",
            "shared-state",
            "failure-partition",
            "automatic-rollback",
        ],
    ),
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ComponentEvidencePolicy {
    pub schema_version: u8,
    pub policy_revision: String,
    pub components: Vec<ComponentCheckPolicy>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ComponentCheckPolicy {
    pub id: String,
    pub required_checks: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ComponentEvidenceInput {
    pub schema_version: u8,
    pub component_id: String,
    pub source_revision: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub candidate_image_digest: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub candidate_binary_digest: Option<String>,
    pub checks: Vec<ComponentCheckEvidence>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ComponentCheckEvidence {
    pub id: String,
    pub decision: ReleaseGateDecision,
    pub evidence_digest: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ComponentEvidenceReport {
    pub schema_version: u8,
    pub component_id: String,
    pub decision: ReleaseGateDecision,
    pub source_revision: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub candidate_image_digest: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub candidate_binary_digest: Option<String>,
    pub policy_revision: String,
    pub policy_digest: String,
    pub check_count: usize,
    pub checks: Vec<ComponentCheckReport>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ComponentCheckReport {
    pub id: String,
    pub evidence_digest: String,
}

/// Evaluates one release component against the immutable core-profile check policy.
///
/// # Errors
/// Returns an error for schema, policy, identity, cardinality, or digest binding violations.
pub fn evaluate_component_evidence(
    policy: &ComponentEvidencePolicy,
    policy_digest: &str,
    input: &ComponentEvidenceInput,
) -> Result<ComponentEvidenceReport> {
    validate_component_evidence_policy(policy)?;
    validate_input_identity(input, policy_digest)?;
    let required = REQUIRED_COMPONENT_CHECKS
        .iter()
        .find_map(|(id, checks)| (*id == input.component_id).then_some(*checks))
        .ok_or_else(|| anyhow::anyhow!("unknown release component identity"))?;
    let mut observed = BTreeMap::new();
    let mut digests = BTreeSet::new();
    for check in &input.checks {
        if !valid_id(&check.id)
            || !is_sha256(&check.evidence_digest)
            || observed.insert(check.id.as_str(), check).is_some()
            || !digests.insert(check.evidence_digest.as_str())
        {
            bail!("invalid component check evidence");
        }
    }
    let observed_ids = observed.keys().copied().collect::<BTreeSet<_>>();
    let required_ids = required.iter().copied().collect::<BTreeSet<_>>();
    if observed_ids != required_ids {
        bail!("component check evidence set differs from required policy");
    }
    let decision = if observed
        .values()
        .any(|check| check.decision == ReleaseGateDecision::Fail)
    {
        ReleaseGateDecision::Fail
    } else if observed
        .values()
        .any(|check| check.decision == ReleaseGateDecision::Hold)
    {
        ReleaseGateDecision::Hold
    } else {
        ReleaseGateDecision::Pass
    };
    let checks = required
        .iter()
        .map(|id| ComponentCheckReport {
            id: (*id).to_owned(),
            evidence_digest: observed[*id].evidence_digest.clone(),
        })
        .collect::<Vec<_>>();
    Ok(ComponentEvidenceReport {
        schema_version: COMPONENT_EVIDENCE_SCHEMA_VERSION,
        component_id: input.component_id.clone(),
        decision,
        source_revision: input.source_revision.clone(),
        candidate_image_digest: input.candidate_image_digest.clone(),
        candidate_binary_digest: input.candidate_binary_digest.clone(),
        policy_revision: policy.policy_revision.clone(),
        policy_digest: policy_digest.to_owned(),
        check_count: checks.len(),
        checks,
    })
}

/// Validates the checked-in component policy against the compiled core release contract.
///
/// # Errors
/// Returns an error when the policy identity, component set, or required check set differs.
pub fn validate_component_evidence_policy(policy: &ComponentEvidencePolicy) -> Result<()> {
    if policy.schema_version != COMPONENT_EVIDENCE_SCHEMA_VERSION
        || policy.policy_revision != COMPONENT_POLICY_REVISION
        || policy.components.len() != REQUIRED_COMPONENT_CHECKS.len()
    {
        bail!("component evidence policy identity is invalid");
    }
    let observed = policy
        .components
        .iter()
        .map(|component| {
            if !valid_id(&component.id)
                || component.required_checks.is_empty()
                || component.required_checks.len() > 32
                || component.required_checks.iter().any(|id| !valid_id(id))
                || component
                    .required_checks
                    .iter()
                    .collect::<BTreeSet<_>>()
                    .len()
                    != component.required_checks.len()
            {
                bail!("component evidence policy contains an invalid check set");
            }
            Ok((component.id.as_str(), component.required_checks.as_slice()))
        })
        .collect::<Result<BTreeMap<_, _>>>()?;
    if observed.len() != REQUIRED_COMPONENT_CHECKS.len() {
        bail!("component evidence policy contains duplicate components");
    }
    for (id, checks) in REQUIRED_COMPONENT_CHECKS {
        let expected = checks.iter().copied().collect::<BTreeSet<_>>();
        let actual = observed
            .get(id)
            .ok_or_else(|| anyhow::anyhow!("component evidence policy is incomplete"))?
            .iter()
            .map(String::as_str)
            .collect::<BTreeSet<_>>();
        if actual != expected {
            bail!("component evidence policy differs from compiled requirements");
        }
    }
    Ok(())
}

/// Validates a materialized component report against its exact policy bytes and check set.
///
/// # Errors
/// Returns an error when identities, policy bindings, check cardinality, or digests differ.
pub fn validate_component_evidence_report(
    policy: &ComponentEvidencePolicy,
    policy_digest: &str,
    report: &ComponentEvidenceReport,
) -> Result<()> {
    validate_component_evidence_policy(policy)?;
    if report.schema_version != COMPONENT_EVIDENCE_SCHEMA_VERSION
        || report.policy_revision != policy.policy_revision
        || report.policy_digest != policy_digest
        || !is_sha256(policy_digest)
        || report.source_revision.len() != 40
        || !report
            .source_revision
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        || !has_exactly_one_candidate_digest(
            report.candidate_image_digest.as_deref(),
            report.candidate_binary_digest.as_deref(),
        )
    {
        bail!("component evidence report identity is invalid");
    }
    let required = REQUIRED_COMPONENT_CHECKS
        .iter()
        .find_map(|(id, checks)| (*id == report.component_id).then_some(*checks))
        .ok_or_else(|| anyhow::anyhow!("unknown component evidence report identity"))?;
    let mut ids = BTreeSet::new();
    let mut digests = BTreeSet::new();
    for check in &report.checks {
        if !valid_id(&check.id)
            || !is_sha256(&check.evidence_digest)
            || !ids.insert(check.id.as_str())
            || !digests.insert(check.evidence_digest.as_str())
        {
            bail!("component evidence report check binding is invalid");
        }
    }
    let expected = required.iter().copied().collect::<BTreeSet<_>>();
    if report.check_count != report.checks.len()
        || report.check_count != required.len()
        || ids != expected
    {
        bail!("component evidence report check set differs from required policy");
    }
    Ok(())
}

fn validate_input_identity(input: &ComponentEvidenceInput, policy_digest: &str) -> Result<()> {
    if input.schema_version != COMPONENT_EVIDENCE_SCHEMA_VERSION
        || !REQUIRED_COMPONENT_CHECKS
            .iter()
            .any(|(id, _)| *id == input.component_id)
        || input.source_revision.len() != 40
        || !input
            .source_revision
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        || !has_exactly_one_candidate_digest(
            input.candidate_image_digest.as_deref(),
            input.candidate_binary_digest.as_deref(),
        )
        || !is_sha256(policy_digest)
    {
        bail!("component evidence input identity is invalid");
    }
    Ok(())
}

fn has_exactly_one_candidate_digest(image: Option<&str>, binary: Option<&str>) -> bool {
    match (image, binary) {
        (Some(digest), None) | (None, Some(digest)) => is_sha256(digest),
        (Some(_), Some(_)) | (None, None) => false,
    }
}

fn valid_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 96
        && value.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'_')
        })
}

fn is_sha256(value: &str) -> bool {
    value.len() == 71
        && value.starts_with("sha256:")
        && value[7..]
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy() -> ComponentEvidencePolicy {
        ComponentEvidencePolicy {
            schema_version: 1,
            policy_revision: COMPONENT_POLICY_REVISION.to_owned(),
            components: REQUIRED_COMPONENT_CHECKS
                .iter()
                .map(|(id, checks)| ComponentCheckPolicy {
                    id: (*id).to_owned(),
                    required_checks: checks.iter().map(|check| (*check).to_owned()).collect(),
                })
                .collect(),
        }
    }

    #[test]
    fn checked_in_policy_matches_the_compiled_release_contract() {
        let checked_in: ComponentEvidencePolicy =
            serde_json::from_str(include_str!("../../../docs/release-component-policy.json"))
                .unwrap();
        assert_eq!(checked_in, policy());
        evaluate_component_evidence(&checked_in, &format!("sha256:{}", "c".repeat(64)), &input())
            .unwrap();
    }

    fn input() -> ComponentEvidenceInput {
        let checks = REQUIRED_COMPONENT_CHECKS[0]
            .1
            .iter()
            .enumerate()
            .map(|(index, id)| ComponentCheckEvidence {
                id: (*id).to_owned(),
                decision: ReleaseGateDecision::Pass,
                evidence_digest: format!("sha256:{:064x}", index + 1),
            })
            .collect();
        ComponentEvidenceInput {
            schema_version: 1,
            component_id: REQUIRED_COMPONENT_CHECKS[0].0.to_owned(),
            source_revision: "a".repeat(40),
            candidate_image_digest: Some(format!("sha256:{}", "b".repeat(64))),
            candidate_binary_digest: None,
            checks,
        }
    }

    #[test]
    fn accepts_one_native_binary_identity_and_rejects_ambiguous_identity() {
        let mut native = input();
        native.candidate_binary_digest = native.candidate_image_digest.take();
        let report =
            evaluate_component_evidence(&policy(), &format!("sha256:{}", "c".repeat(64)), &native)
                .unwrap();
        assert!(report.candidate_image_digest.is_none());
        assert_eq!(
            report.candidate_binary_digest,
            native.candidate_binary_digest
        );

        let mut ambiguous = input();
        ambiguous.candidate_binary_digest = Some(format!("sha256:{}", "d".repeat(64)));
        assert!(
            evaluate_component_evidence(
                &policy(),
                &format!("sha256:{}", "c".repeat(64)),
                &ambiguous,
            )
            .is_err()
        );

        let mut missing = input();
        missing.candidate_image_digest = None;
        assert!(
            evaluate_component_evidence(
                &policy(),
                &format!("sha256:{}", "c".repeat(64)),
                &missing,
            )
            .is_err()
        );
    }

    #[test]
    fn fixed_policy_passes_only_the_complete_component_check_set() {
        let report =
            evaluate_component_evidence(&policy(), &format!("sha256:{}", "c".repeat(64)), &input())
                .unwrap();
        assert_eq!(report.decision, ReleaseGateDecision::Pass);
        assert_eq!(report.check_count, REQUIRED_COMPONENT_CHECKS[0].1.len());

        let mut missing = input();
        missing.checks.pop();
        assert!(
            evaluate_component_evidence(
                &policy(),
                &format!("sha256:{}", "c".repeat(64)),
                &missing,
            )
            .is_err()
        );
    }

    #[test]
    fn hold_and_fail_propagate_without_weakening_policy() {
        let mut held = input();
        held.checks[0].decision = ReleaseGateDecision::Hold;
        assert_eq!(
            evaluate_component_evidence(&policy(), &format!("sha256:{}", "c".repeat(64)), &held,)
                .unwrap()
                .decision,
            ReleaseGateDecision::Hold
        );
        held.checks[1].decision = ReleaseGateDecision::Fail;
        assert_eq!(
            evaluate_component_evidence(&policy(), &format!("sha256:{}", "c".repeat(64)), &held,)
                .unwrap()
                .decision,
            ReleaseGateDecision::Fail
        );
    }

    #[test]
    fn rejects_policy_downgrade_and_reused_evidence() {
        let mut weak = policy();
        weak.components[0].required_checks.pop();
        assert!(
            evaluate_component_evidence(&weak, &format!("sha256:{}", "c".repeat(64)), &input(),)
                .is_err()
        );
        let mut reused = input();
        reused.checks[1].evidence_digest = reused.checks[0].evidence_digest.clone();
        assert!(
            evaluate_component_evidence(&policy(), &format!("sha256:{}", "c".repeat(64)), &reused,)
                .is_err()
        );
    }

    #[test]
    fn materialized_report_requires_the_exact_policy_bytes_and_check_set() {
        let digest = format!("sha256:{}", "c".repeat(64));
        let mut report = evaluate_component_evidence(&policy(), &digest, &input()).unwrap();
        validate_component_evidence_report(&policy(), &digest, &report).unwrap();

        report.policy_digest = format!("sha256:{}", "d".repeat(64));
        assert!(validate_component_evidence_report(&policy(), &digest, &report).is_err());
        report.policy_digest = digest.clone();
        report.checks.pop();
        assert!(validate_component_evidence_report(&policy(), &digest, &report).is_err());
    }
}
