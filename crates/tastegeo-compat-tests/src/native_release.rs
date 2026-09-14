use std::collections::BTreeSet;

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

use crate::ReleaseGateDecision;

const PROFILE_ID: &str = "native-windows-v1";
const WINDOWS_TARGET: &str = "x86_64-pc-windows-msvc";
const REQUIRED_GATES: [(&str, u16); 9] = [
    ("NATIVE-BUILD", 10),
    ("OGC-CONFORMANCE", 20),
    ("DIFFERENTIAL-COMPATIBILITY", 30),
    ("NATIVE-SECURITY", 40),
    ("WINDOWS-NATIVE-RUNTIME", 50),
    ("NATIVE-ROLLOUT", 60),
    ("MIGRATION-BACKUP-RESTORE", 70),
    ("NATIVE-SUPPLY-CHAIN", 80),
    ("REVISION-4-ENDURANCE", 90),
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct NativeReleaseInput {
    pub schema_version: u8,
    pub profile_id: String,
    pub source_revision: String,
    pub artifact: NativeArtifactBinding,
    pub gates: Vec<NativeGateEvidence>,
    pub blocker_count: u32,
    pub high_count: u32,
    pub immutable_bundle_digest: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct NativeArtifactBinding {
    pub rust_target: String,
    pub candidate_binary_digest: String,
    pub package_manifest_digest: String,
    pub config_digest: String,
    pub cargo_lock_digest: String,
    pub sbom_digest: String,
    pub dependency_inventory_digest: String,
    pub independent_signature_verified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct NativeGateEvidence {
    pub id: String,
    pub order: u16,
    pub decision: ReleaseGateDecision,
    pub evidence_digest: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NativeReleaseReport {
    pub schema_version: u8,
    pub profile_id: String,
    pub decision: ReleaseGateDecision,
    pub reason: String,
    pub source_revision: String,
    pub rust_target: String,
    pub candidate_binary_digest: String,
    pub package_manifest_digest: String,
    pub required_gate_count: usize,
    pub passed_gate_count: usize,
    pub blocker_count: u32,
    pub high_count: u32,
    pub immutable_bundle_digest: String,
}

/// Evaluates the final native Windows profile without reusing a container image identity.
///
/// # Errors
/// Returns an error for malformed identities, an unknown profile, or a missing, duplicate, or
/// reordered required gate.
pub fn evaluate_native_release(input: &NativeReleaseInput) -> Result<NativeReleaseReport> {
    validate_shape(input)?;
    let failed = input
        .gates
        .iter()
        .any(|gate| gate.decision == ReleaseGateDecision::Fail);
    let passed = input
        .gates
        .iter()
        .filter(|gate| gate.decision == ReleaseGateDecision::Pass)
        .count();
    let artifact_digests = [
        &input.artifact.candidate_binary_digest,
        &input.artifact.package_manifest_digest,
        &input.artifact.config_digest,
        &input.artifact.cargo_lock_digest,
        &input.artifact.sbom_digest,
        &input.artifact.dependency_inventory_digest,
    ];
    let incomplete = passed != REQUIRED_GATES.len()
        || input
            .gates
            .iter()
            .any(|gate| is_zero_digest(&gate.evidence_digest))
        || artifact_digests.iter().any(|digest| is_zero_digest(digest))
        || !input.artifact.independent_signature_verified
        || is_zero_digest(&input.immutable_bundle_digest);
    let regression = failed || input.blocker_count > 0 || input.high_count > 0;
    let (decision, reason) = if regression {
        (ReleaseGateDecision::Fail, "native-release-regression")
    } else if incomplete {
        (ReleaseGateDecision::Hold, "native-release-incomplete")
    } else {
        (ReleaseGateDecision::Pass, "native-release-passed")
    };
    Ok(NativeReleaseReport {
        schema_version: 1,
        profile_id: input.profile_id.clone(),
        decision,
        reason: reason.to_owned(),
        source_revision: input.source_revision.clone(),
        rust_target: input.artifact.rust_target.clone(),
        candidate_binary_digest: input.artifact.candidate_binary_digest.clone(),
        package_manifest_digest: input.artifact.package_manifest_digest.clone(),
        required_gate_count: REQUIRED_GATES.len(),
        passed_gate_count: passed,
        blocker_count: input.blocker_count,
        high_count: input.high_count,
        immutable_bundle_digest: input.immutable_bundle_digest.clone(),
    })
}

fn validate_shape(input: &NativeReleaseInput) -> Result<()> {
    if input.schema_version != 1
        || input.profile_id != PROFILE_ID
        || !is_revision(&input.source_revision)
        || input.artifact.rust_target != WINDOWS_TARGET
    {
        bail!("native release identity is invalid");
    }
    for digest in [
        &input.artifact.candidate_binary_digest,
        &input.artifact.package_manifest_digest,
        &input.artifact.config_digest,
        &input.artifact.cargo_lock_digest,
        &input.artifact.sbom_digest,
        &input.artifact.dependency_inventory_digest,
        &input.immutable_bundle_digest,
    ] {
        if !is_digest(digest) {
            bail!("native release digest is invalid");
        }
    }
    if input.gates.len() != REQUIRED_GATES.len() {
        bail!("native release gate cardinality is invalid");
    }
    let mut ids = BTreeSet::new();
    for (gate, (expected_id, expected_order)) in input.gates.iter().zip(REQUIRED_GATES) {
        if gate.id != expected_id
            || gate.order != expected_order
            || !ids.insert(&gate.id)
            || !is_digest(&gate.evidence_digest)
        {
            bail!("native release gate identity is invalid");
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

fn is_zero_digest(value: &str) -> bool {
    value == format!("sha256:{}", "0".repeat(64))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn digest(character: char) -> String {
        format!("sha256:{}", character.to_string().repeat(64))
    }

    fn input(decision: ReleaseGateDecision) -> NativeReleaseInput {
        NativeReleaseInput {
            schema_version: 1,
            profile_id: PROFILE_ID.to_owned(),
            source_revision: "a".repeat(40),
            artifact: NativeArtifactBinding {
                rust_target: WINDOWS_TARGET.to_owned(),
                candidate_binary_digest: digest('1'),
                package_manifest_digest: digest('2'),
                config_digest: digest('3'),
                cargo_lock_digest: digest('4'),
                sbom_digest: digest('5'),
                dependency_inventory_digest: digest('6'),
                independent_signature_verified: true,
            },
            gates: REQUIRED_GATES
                .iter()
                .map(|(id, order)| NativeGateEvidence {
                    id: (*id).to_owned(),
                    order: *order,
                    decision,
                    evidence_digest: digest('7'),
                })
                .collect(),
            blocker_count: 0,
            high_count: 0,
            immutable_bundle_digest: digest('8'),
        }
    }

    #[test]
    fn passes_only_the_complete_native_profile() {
        let report = evaluate_native_release(&input(ReleaseGateDecision::Pass)).unwrap();
        assert_eq!(report.decision, ReleaseGateDecision::Pass);
        assert_eq!(report.passed_gate_count, 9);
    }

    #[test]
    fn holds_missing_signature_or_gate_and_fails_regressions() {
        let mut unsigned = input(ReleaseGateDecision::Pass);
        unsigned.artifact.independent_signature_verified = false;
        assert_eq!(
            evaluate_native_release(&unsigned).unwrap().decision,
            ReleaseGateDecision::Hold
        );
        let mut pending = input(ReleaseGateDecision::Pass);
        pending.gates[8].decision = ReleaseGateDecision::Hold;
        assert_eq!(
            evaluate_native_release(&pending).unwrap().decision,
            ReleaseGateDecision::Hold
        );
        let mut blocker = input(ReleaseGateDecision::Pass);
        blocker.blocker_count = 1;
        assert_eq!(
            evaluate_native_release(&blocker).unwrap().decision,
            ReleaseGateDecision::Fail
        );
    }

    #[test]
    fn rejects_container_identity_splice_and_gate_reordering() {
        let mut wrong_target = input(ReleaseGateDecision::Pass);
        wrong_target.artifact.rust_target = "x86_64-unknown-linux-gnu".to_owned();
        assert!(evaluate_native_release(&wrong_target).is_err());
        let mut reordered = input(ReleaseGateDecision::Pass);
        reordered.gates.swap(0, 1);
        assert!(evaluate_native_release(&reordered).is_err());
    }
}
