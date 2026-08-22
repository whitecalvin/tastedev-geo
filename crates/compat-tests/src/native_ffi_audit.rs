use std::collections::BTreeSet;

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

use crate::ReleaseGateDecision;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct NativeFfiAuditInput {
    pub schema_version: u8,
    pub policy: NativeFfiAuditPolicy,
    pub evidence: NativeFfiAuditEvidence,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct NativeFfiAuditPolicy {
    pub expected_source_revision: String,
    pub expected_candidate_image_digest: String,
    pub expected_cargo_lock_digest: String,
    pub expected_unsafe_ffi_inventory_digest: String,
    pub expected_native_source_inventory_digest: String,
    pub expected_auditor_identity_digest: String,
    pub expected_auditor_trust_root_digest: String,
    pub maximum_unresolved_low_medium_findings: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AuditSignatureVerification {
    Verified,
    NotVerified,
    Failed,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum NativeFfiAuditScope {
    NativeDependencySource,
    BuildScriptsAndTools,
    BinaryLinkage,
    DecoderDatabaseFfi,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct NativeFfiScopeEvidence {
    pub scope: NativeFfiAuditScope,
    pub reviewed: bool,
    pub reviewed_item_count: u32,
    pub finding_count: u32,
    pub unresolved_low_medium_count: u32,
    pub unresolved_high_critical_count: u32,
    pub observation_digest: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct NativeFfiAuditEvidence {
    pub source_revision: String,
    pub candidate_image_digest: String,
    pub cargo_lock_digest: String,
    pub unsafe_ffi_inventory_digest: String,
    pub native_source_inventory_digest: String,
    pub auditor_identity_digest: String,
    pub builder_identity_digest: String,
    pub audit_statement_digest: String,
    pub auditor_signature_digest: String,
    pub auditor_signature_verification: AuditSignatureVerification,
    pub auditor_verifier_digest: String,
    pub auditor_trust_root_digest: String,
    pub scopes: Vec<NativeFfiScopeEvidence>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NativeFfiAuditReport {
    pub schema_version: u8,
    pub decision: ReleaseGateDecision,
    pub reason: String,
    pub source_revision: String,
    pub candidate_image_digest: String,
    pub cargo_lock_digest: String,
    pub unsafe_ffi_inventory_digest: String,
    pub native_source_inventory_digest: String,
    pub auditor_identity_digest: String,
    pub builder_identity_digest: String,
    pub audit_statement_digest: String,
    pub auditor_signature_digest: String,
    pub auditor_signature_verification: AuditSignatureVerification,
    pub auditor_verifier_digest: String,
    pub auditor_trust_root_digest: String,
    pub scopes: Vec<NativeFfiScopeEvidence>,
    pub reviewed_scope_count: usize,
    pub reviewed_item_count: u64,
    pub finding_count: u64,
    pub unresolved_low_medium_count: u64,
    pub unresolved_high_critical_count: u64,
}

const REQUIRED_SCOPES: [NativeFfiAuditScope; 4] = [
    NativeFfiAuditScope::NativeDependencySource,
    NativeFfiAuditScope::BuildScriptsAndTools,
    NativeFfiAuditScope::BinaryLinkage,
    NativeFfiAuditScope::DecoderDatabaseFfi,
];

/// Evaluates independently produced native and FFI semantic-audit evidence.
///
/// # Errors
/// Returns an error when identities, digests, or observation counters are malformed.
pub fn evaluate_native_ffi_audit(
    policy: &NativeFfiAuditPolicy,
    evidence: &NativeFfiAuditEvidence,
) -> Result<NativeFfiAuditReport> {
    validate_policy(policy)?;
    validate_evidence(evidence)?;

    if evidence.source_revision != policy.expected_source_revision
        || evidence.candidate_image_digest != policy.expected_candidate_image_digest
        || evidence.cargo_lock_digest != policy.expected_cargo_lock_digest
        || evidence.unsafe_ffi_inventory_digest != policy.expected_unsafe_ffi_inventory_digest
        || evidence.native_source_inventory_digest != policy.expected_native_source_inventory_digest
        || evidence.auditor_identity_digest != policy.expected_auditor_identity_digest
        || evidence.auditor_trust_root_digest != policy.expected_auditor_trust_root_digest
    {
        bail!("native/FFI audit binding differs from policy");
    }

    let observed_scopes = evidence
        .scopes
        .iter()
        .map(|scope| scope.scope)
        .collect::<BTreeSet<_>>();
    let reviewed_scope_count = evidence
        .scopes
        .iter()
        .filter(|scope| scope.reviewed)
        .count();
    let reviewed_item_count = evidence
        .scopes
        .iter()
        .map(|scope| u64::from(scope.reviewed_item_count))
        .sum();
    let finding_count = evidence
        .scopes
        .iter()
        .map(|scope| u64::from(scope.finding_count))
        .sum();
    let unresolved_low_medium_count = evidence
        .scopes
        .iter()
        .map(|scope| u64::from(scope.unresolved_low_medium_count))
        .sum();
    let unresolved_high_critical_count = evidence
        .scopes
        .iter()
        .map(|scope| u64::from(scope.unresolved_high_critical_count))
        .sum();

    let regression = evidence.auditor_identity_digest == evidence.builder_identity_digest
        || evidence.auditor_signature_verification == AuditSignatureVerification::Failed
        || unresolved_high_critical_count > 0
        || unresolved_low_medium_count > u64::from(policy.maximum_unresolved_low_medium_findings);
    let incomplete = REQUIRED_SCOPES
        .iter()
        .any(|scope| !observed_scopes.contains(scope))
        || evidence
            .scopes
            .iter()
            .any(|scope| !scope.reviewed || scope.reviewed_item_count == 0)
        || evidence.auditor_signature_verification == AuditSignatureVerification::NotVerified;
    let (decision, reason) = if regression {
        (ReleaseGateDecision::Fail, "native-ffi-audit-regression")
    } else if incomplete {
        (ReleaseGateDecision::Hold, "native-ffi-audit-incomplete")
    } else {
        (ReleaseGateDecision::Pass, "native-ffi-audit-passed")
    };

    Ok(NativeFfiAuditReport {
        schema_version: 2,
        decision,
        reason: reason.to_owned(),
        source_revision: evidence.source_revision.clone(),
        candidate_image_digest: evidence.candidate_image_digest.clone(),
        cargo_lock_digest: evidence.cargo_lock_digest.clone(),
        unsafe_ffi_inventory_digest: evidence.unsafe_ffi_inventory_digest.clone(),
        native_source_inventory_digest: evidence.native_source_inventory_digest.clone(),
        auditor_identity_digest: evidence.auditor_identity_digest.clone(),
        builder_identity_digest: evidence.builder_identity_digest.clone(),
        audit_statement_digest: evidence.audit_statement_digest.clone(),
        auditor_signature_digest: evidence.auditor_signature_digest.clone(),
        auditor_signature_verification: evidence.auditor_signature_verification,
        auditor_verifier_digest: evidence.auditor_verifier_digest.clone(),
        auditor_trust_root_digest: evidence.auditor_trust_root_digest.clone(),
        scopes: evidence.scopes.clone(),
        reviewed_scope_count,
        reviewed_item_count,
        finding_count,
        unresolved_low_medium_count,
        unresolved_high_critical_count,
    })
}

/// Evaluates a versioned native/FFI audit input document.
///
/// # Errors
/// Returns an error for an unsupported schema or invalid policy/evidence.
pub fn evaluate_native_ffi_audit_input(
    input: &NativeFfiAuditInput,
) -> Result<NativeFfiAuditReport> {
    if input.schema_version != 2 {
        bail!("unsupported native/FFI audit input schema");
    }
    evaluate_native_ffi_audit(&input.policy, &input.evidence)
}

fn validate_policy(policy: &NativeFfiAuditPolicy) -> Result<()> {
    if !is_revision(&policy.expected_source_revision)
        || !is_sha256(&policy.expected_candidate_image_digest)
        || !is_sha256(&policy.expected_cargo_lock_digest)
        || !is_sha256(&policy.expected_unsafe_ffi_inventory_digest)
        || !is_sha256(&policy.expected_native_source_inventory_digest)
        || !is_sha256(&policy.expected_auditor_identity_digest)
        || !is_sha256(&policy.expected_auditor_trust_root_digest)
    {
        bail!("invalid native/FFI audit policy");
    }
    Ok(())
}

fn validate_evidence(evidence: &NativeFfiAuditEvidence) -> Result<()> {
    if !is_revision(&evidence.source_revision)
        || !is_sha256(&evidence.candidate_image_digest)
        || !is_sha256(&evidence.cargo_lock_digest)
        || !is_sha256(&evidence.unsafe_ffi_inventory_digest)
        || !is_sha256(&evidence.native_source_inventory_digest)
        || !is_sha256(&evidence.auditor_identity_digest)
        || !is_sha256(&evidence.builder_identity_digest)
        || !is_sha256(&evidence.audit_statement_digest)
        || !is_sha256(&evidence.auditor_signature_digest)
        || !is_sha256(&evidence.auditor_verifier_digest)
        || !is_sha256(&evidence.auditor_trust_root_digest)
        || evidence.scopes.is_empty()
        || evidence.scopes.len() > REQUIRED_SCOPES.len()
    {
        bail!("invalid native/FFI audit evidence identity");
    }
    let mut scopes = BTreeSet::new();
    for scope in &evidence.scopes {
        if !scopes.insert(scope.scope)
            || scope.unresolved_low_medium_count > scope.finding_count
            || scope.unresolved_high_critical_count > scope.finding_count
            || scope
                .unresolved_low_medium_count
                .saturating_add(scope.unresolved_high_critical_count)
                > scope.finding_count
            || !is_sha256(&scope.observation_digest)
        {
            bail!("invalid native/FFI audit scope evidence");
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

fn is_sha256(value: &str) -> bool {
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

    fn policy() -> NativeFfiAuditPolicy {
        NativeFfiAuditPolicy {
            expected_source_revision: "a".repeat(40),
            expected_candidate_image_digest: digest('b'),
            expected_cargo_lock_digest: digest('c'),
            expected_unsafe_ffi_inventory_digest: digest('d'),
            expected_native_source_inventory_digest: digest('0'),
            expected_auditor_identity_digest: digest('e'),
            expected_auditor_trust_root_digest: digest('3'),
            maximum_unresolved_low_medium_findings: 0,
        }
    }

    fn scope(scope: NativeFfiAuditScope) -> NativeFfiScopeEvidence {
        NativeFfiScopeEvidence {
            scope,
            reviewed: true,
            reviewed_item_count: 1,
            finding_count: 0,
            unresolved_low_medium_count: 0,
            unresolved_high_critical_count: 0,
            observation_digest: digest('e'),
        }
    }

    fn evidence() -> NativeFfiAuditEvidence {
        NativeFfiAuditEvidence {
            source_revision: "a".repeat(40),
            candidate_image_digest: digest('b'),
            cargo_lock_digest: digest('c'),
            unsafe_ffi_inventory_digest: digest('d'),
            native_source_inventory_digest: digest('0'),
            auditor_identity_digest: digest('e'),
            builder_identity_digest: digest('f'),
            audit_statement_digest: digest('1'),
            auditor_signature_digest: digest('2'),
            auditor_signature_verification: AuditSignatureVerification::Verified,
            auditor_verifier_digest: digest('4'),
            auditor_trust_root_digest: digest('3'),
            scopes: REQUIRED_SCOPES.into_iter().map(scope).collect(),
        }
    }

    #[test]
    fn passes_complete_independent_audit() {
        let report = evaluate_native_ffi_audit(&policy(), &evidence()).unwrap();
        assert_eq!(report.decision, ReleaseGateDecision::Pass);
        assert_eq!(report.reviewed_scope_count, 4);
        assert_eq!(report.reviewed_item_count, 4);
        assert_eq!(report.builder_identity_digest, digest('f'));
        assert_eq!(
            report.auditor_signature_verification,
            AuditSignatureVerification::Verified
        );
        assert_eq!(report.scopes, evidence().scopes);
    }

    #[test]
    fn holds_incomplete_scope_coverage() {
        let mut evidence = evidence();
        evidence.scopes.pop();
        let report = evaluate_native_ffi_audit(&policy(), &evidence).unwrap();
        assert_eq!(report.decision, ReleaseGateDecision::Hold);
    }

    #[test]
    fn fails_builder_self_review_or_unresolved_high_finding() {
        let mut self_review = evidence();
        self_review.builder_identity_digest = self_review.auditor_identity_digest.clone();
        assert_eq!(
            evaluate_native_ffi_audit(&policy(), &self_review)
                .unwrap()
                .decision,
            ReleaseGateDecision::Fail
        );

        let mut high = evidence();
        high.scopes[0].finding_count = 1;
        high.scopes[0].unresolved_high_critical_count = 1;
        assert_eq!(
            evaluate_native_ffi_audit(&policy(), &high)
                .unwrap()
                .decision,
            ReleaseGateDecision::Fail
        );

        let mut failed_signature = evidence();
        failed_signature.auditor_signature_verification = AuditSignatureVerification::Failed;
        assert_eq!(
            evaluate_native_ffi_audit(&policy(), &failed_signature)
                .unwrap()
                .decision,
            ReleaseGateDecision::Fail
        );
    }

    #[test]
    fn rejects_duplicate_scope_and_policy_binding_drift() {
        let mut duplicate = evidence();
        duplicate.scopes[1].scope = duplicate.scopes[0].scope;
        assert!(evaluate_native_ffi_audit(&policy(), &duplicate).is_err());

        let mut drifted = evidence();
        drifted.unsafe_ffi_inventory_digest = digest('9');
        assert!(evaluate_native_ffi_audit(&policy(), &drifted).is_err());

        let mut native_source_drifted = evidence();
        native_source_drifted.native_source_inventory_digest = digest('9');
        assert!(evaluate_native_ffi_audit(&policy(), &native_source_drifted).is_err());
    }

    #[test]
    fn checked_in_operator_template_is_structurally_valid_and_hold() {
        let input: NativeFfiAuditInput = serde_json::from_str(include_str!(
            "../../../docs/native-ffi-audit-input.template.json"
        ))
        .unwrap();
        let report = evaluate_native_ffi_audit_input(&input).unwrap();
        assert_eq!(report.decision, ReleaseGateDecision::Hold);
    }

    #[test]
    fn native_ffi_audit_gate_contract_is_fail_closed() {
        assert_eq!(
            evaluate_native_ffi_audit(&policy(), &evidence())
                .unwrap()
                .decision,
            ReleaseGateDecision::Pass
        );

        let mut incomplete = evidence();
        incomplete.auditor_signature_verification = AuditSignatureVerification::NotVerified;
        assert_eq!(
            evaluate_native_ffi_audit(&policy(), &incomplete)
                .unwrap()
                .decision,
            ReleaseGateDecision::Hold
        );

        let mut self_review = evidence();
        self_review.builder_identity_digest = self_review.auditor_identity_digest.clone();
        assert_eq!(
            evaluate_native_ffi_audit(&policy(), &self_review)
                .unwrap()
                .decision,
            ReleaseGateDecision::Fail
        );

        let mut duplicate = evidence();
        duplicate.scopes[1].scope = duplicate.scopes[0].scope;
        assert!(evaluate_native_ffi_audit(&policy(), &duplicate).is_err());
    }
}
