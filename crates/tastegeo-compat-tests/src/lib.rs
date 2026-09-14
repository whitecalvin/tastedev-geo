#![forbid(unsafe_code)]

pub mod bounded_evidence_file;
pub mod component_evidence;
pub mod migration_recovery;
pub mod native_ffi_audit;
pub mod native_release;
pub mod oci_runtime;
pub mod production_distributed;
pub mod production_rollout;

use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use anyhow::{Context, Result, bail};
use image::{ImageReader, RgbaImage};
use roxmltree::{Document, Node, NodeType};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tiff::{decoder::DecodingResult, tags::Tag};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ComparisonReport {
    pub equal: bool,
    pub kind: String,
    pub differences: Vec<String>,
    pub metrics: serde_json::Map<String, Value>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RolloutStage {
    Shadow,
    Canary,
    Full,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct RolloutObservation {
    pub scope: ObservationScope,
    pub compatibility: CompatibilityOutcome,
    pub candidate: CandidateOutcome,
    pub security: SecurityOutcome,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ObservationScope {
    SafeRead,
    Unsafe,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CompatibilityOutcome {
    Equal,
    Mismatch,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CandidateOutcome {
    Success,
    Error,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SecurityOutcome {
    Preserved,
    Regression,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RolloutPolicy {
    pub minimum_samples: usize,
    pub maximum_mismatch_basis_points: u16,
    pub maximum_candidate_error_basis_points: u16,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RolloutAction {
    Hold,
    Advance,
    Rollback,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RolloutReport {
    pub schema_version: u8,
    pub stage: RolloutStage,
    pub action: RolloutAction,
    pub reason: String,
    pub sample_count: usize,
    pub mismatch_count: usize,
    pub candidate_error_count: usize,
    pub security_regression_count: usize,
}

/// Evaluates read-only shadow/canary observations without changing deployment state.
///
/// # Errors
/// Returns an error for an empty/invalid policy or non-finite fractions.
pub fn evaluate_rollout(
    stage: RolloutStage,
    policy: &RolloutPolicy,
    observations: &[RolloutObservation],
) -> Result<RolloutReport> {
    if policy.minimum_samples == 0
        || policy.maximum_mismatch_basis_points > 10_000
        || policy.maximum_candidate_error_basis_points > 10_000
    {
        bail!("invalid rollout policy");
    }
    let sample_count = observations.len();
    let mismatch_count = observations
        .iter()
        .filter(|row| row.compatibility == CompatibilityOutcome::Mismatch)
        .count();
    let candidate_error_count = observations
        .iter()
        .filter(|row| row.candidate == CandidateOutcome::Error)
        .count();
    let security_regression_count = observations
        .iter()
        .filter(|row| {
            row.security == SecurityOutcome::Regression || row.scope == ObservationScope::Unsafe
        })
        .count();
    let (action, reason) = if security_regression_count > 0 {
        (RolloutAction::Rollback, "security-or-scope-regression")
    } else if sample_count < policy.minimum_samples {
        (RolloutAction::Hold, "minimum-samples-not-reached")
    } else if exceeds_basis_points(
        candidate_error_count,
        sample_count,
        policy.maximum_candidate_error_basis_points,
    ) {
        (RolloutAction::Rollback, "candidate-error-threshold")
    } else if exceeds_basis_points(
        mismatch_count,
        sample_count,
        policy.maximum_mismatch_basis_points,
    ) {
        (RolloutAction::Rollback, "compatibility-threshold")
    } else if stage == RolloutStage::Full {
        (RolloutAction::Hold, "full-stage-stable")
    } else {
        (RolloutAction::Advance, "stage-gate-passed")
    };
    Ok(RolloutReport {
        schema_version: 1,
        stage,
        action,
        reason: reason.to_owned(),
        sample_count,
        mismatch_count,
        candidate_error_count,
        security_regression_count,
    })
}

fn exceeds_basis_points(count: usize, total: usize, maximum: u16) -> bool {
    if total == 0 {
        false
    } else {
        (count as u128) * 10_000 > (total as u128) * u128::from(maximum)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ReleaseEvidencePolicy {
    pub minimum_requests: usize,
    pub minimum_duration_seconds: u64,
    pub minimum_workload_count: usize,
    pub maximum_candidate_process_starts: usize,
    pub maximum_error_basis_points: u16,
    pub maximum_p95_latency_microseconds: u64,
    pub maximum_p99_latency_microseconds: u64,
    pub maximum_p95_latency_regression_basis_points: u32,
    pub maximum_p99_latency_regression_basis_points: u32,
    pub maximum_p95_ttfb_microseconds: u64,
    pub maximum_p99_ttfb_microseconds: u64,
    pub maximum_p95_ttfb_regression_basis_points: u32,
    pub maximum_p99_ttfb_regression_basis_points: u32,
    pub minimum_candidate_request_throughput_basis_points: u16,
    pub minimum_candidate_byte_throughput_basis_points: u16,
    pub maximum_peak_rss_bytes: u64,
    pub maximum_peak_rss_regression_basis_points: u32,
    pub maximum_rss_growth_bytes: u64,
    pub maximum_candidate_cpu_utilization_basis_points: u16,
    pub maximum_cpu_utilization_regression_basis_points: u32,
    pub maximum_candidate_startup_microseconds: u64,
    pub maximum_startup_regression_basis_points: u32,
    pub maximum_p95_reload_microseconds: u64,
    pub maximum_p99_reload_microseconds: u64,
    pub maximum_p95_reload_regression_basis_points: u32,
    pub maximum_p99_reload_regression_basis_points: u32,
    pub maximum_p95_database_query_microseconds: u64,
    pub maximum_p99_database_query_microseconds: u64,
    pub maximum_p95_database_query_regression_basis_points: u32,
    pub maximum_p99_database_query_regression_basis_points: u32,
    pub maximum_candidate_peak_database_connections: u32,
    pub maximum_peak_database_connection_regression_basis_points: u32,
    pub minimum_candidate_filter_pushdown_basis_points: u16,
    pub maximum_filter_pushdown_loss_basis_points: u16,
    pub maximum_p95_cache_hit_microseconds: u64,
    pub maximum_p99_cache_hit_microseconds: u64,
    pub maximum_p95_cache_hit_regression_basis_points: u32,
    pub maximum_p99_cache_hit_regression_basis_points: u32,
    pub maximum_p95_cache_miss_microseconds: u64,
    pub maximum_p99_cache_miss_microseconds: u64,
    pub maximum_p95_cache_miss_regression_basis_points: u32,
    pub maximum_p99_cache_miss_regression_basis_points: u32,
    pub maximum_cache_error_basis_points: u16,
    pub maximum_cache_write_error_basis_points: u16,
    pub minimum_candidate_cache_hit_basis_points: u16,
    pub maximum_cache_hit_loss_basis_points: u16,
    pub maximum_candidate_cache_eviction_basis_points: u16,
    pub maximum_cache_eviction_increase_basis_points: u16,
    pub maximum_candidate_cache_occupancy_bytes: u64,
    pub maximum_cache_occupancy_regression_basis_points: u32,
    pub required_fault_scenarios: Vec<String>,
    pub maximum_recovery_milliseconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FaultEvidence {
    pub id: String,
    pub recovered: bool,
    pub recovery_milliseconds: u64,
    pub readiness_restored: bool,
    pub integrity_preserved: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct WorkloadEvidence {
    pub id: String,
    pub reference_request_count: usize,
    pub reference_error_count: usize,
    pub candidate_request_count: usize,
    pub candidate_error_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct EvidenceProvenance {
    pub source_revision: String,
    pub toolchain: String,
    pub candidate_image_digest: String,
    pub fixture_manifest_revision: String,
    pub policy_revision: String,
    pub sbom_digest: String,
    pub hosted_build_attestation_digest: String,
    pub measurement_environment_digest: String,
    pub distributed_run_manifest_digest: String,
    pub independent_node_count: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct BoundEvidenceManifest {
    pub source_revision: String,
    pub candidate_image_digest: String,
    pub evidence_digest: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct DistributedNodeEvidence {
    pub node_id: String,
    pub environment_digest: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct DistributedEvidenceManifest {
    pub source_revision: String,
    pub candidate_image_digest: String,
    pub evidence_digest: String,
    pub nodes: Vec<DistributedNodeEvidence>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct AcceptanceEvidenceBinding {
    pub provenance: EvidenceProvenance,
    pub hosted_build: BoundEvidenceManifest,
    pub measurement_environment: BoundEvidenceManifest,
    pub distributed_run: DistributedEvidenceManifest,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AcceptanceEvidenceBindingReport {
    pub schema_version: u8,
    pub binding_validated: bool,
    pub independent_node_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ComponentGateEvidence {
    pub id: String,
    pub decision: ReleaseGateDecision,
    pub source_revision: String,
    pub candidate_image_digest: String,
    pub evidence_digest: String,
    pub signature_digest: String,
    pub signature_verification_digest: String,
    pub verifier_id: String,
    pub verifier_binary_digest: String,
    pub verification_policy_digest: String,
    pub trust_root_digest: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FinalAcceptanceBundle {
    pub binding: AcceptanceEvidenceBinding,
    pub acceptance_binding_digest: String,
    pub component_evidence_policy_digest: String,
    pub release_policy_digest: String,
    pub release_policy: ReleaseEvidencePolicy,
    pub release_evidence_digest: String,
    pub release_evidence: ReleaseEvidence,
    pub component_gates: Vec<ComponentGateEvidence>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FinalAcceptanceReport {
    pub schema_version: u8,
    pub decision: ReleaseGateDecision,
    pub reason: String,
    pub binding_validated: bool,
    pub release_evidence_decision: ReleaseGateDecision,
    pub required_component_count: usize,
    pub observed_component_count: usize,
    pub passed_component_count: usize,
    pub held_component_count: usize,
    pub failed_component_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ReleaseEvidence {
    pub provenance: EvidenceProvenance,
    pub duration_seconds: u64,
    pub candidate_process_starts: usize,
    pub workloads: Vec<WorkloadEvidence>,
    pub reference_latency_microseconds: Vec<u64>,
    pub reference_ttfb_microseconds: Vec<u64>,
    pub reference_error_count: usize,
    pub reference_sample_duration_microseconds: u64,
    pub reference_response_bytes: u64,
    pub reference_cpu_time_microseconds: u64,
    pub reference_logical_processors: u16,
    pub latency_microseconds: Vec<u64>,
    pub ttfb_microseconds: Vec<u64>,
    pub error_count: usize,
    pub candidate_sample_duration_microseconds: u64,
    pub candidate_response_bytes: u64,
    pub candidate_cpu_time_microseconds: u64,
    pub candidate_logical_processors: u16,
    pub reference_startup_microseconds: u64,
    pub candidate_startup_microseconds: u64,
    pub reference_reload_microseconds: Vec<u64>,
    pub candidate_reload_microseconds: Vec<u64>,
    pub reference_database_query_microseconds: Vec<u64>,
    pub candidate_database_query_microseconds: Vec<u64>,
    pub reference_peak_database_connections: u32,
    pub candidate_peak_database_connections: u32,
    pub reference_eligible_filter_count: u64,
    pub reference_pushed_filter_count: u64,
    pub candidate_eligible_filter_count: u64,
    pub candidate_pushed_filter_count: u64,
    pub reference_cache_hit_microseconds: Vec<u64>,
    pub candidate_cache_hit_microseconds: Vec<u64>,
    pub reference_cache_miss_microseconds: Vec<u64>,
    pub candidate_cache_miss_microseconds: Vec<u64>,
    pub reference_cache_lookup_count: u64,
    pub reference_cache_hit_count: u64,
    pub reference_cache_miss_count: u64,
    pub reference_cache_error_count: u64,
    pub reference_cache_write_count: u64,
    pub reference_cache_write_error_count: u64,
    pub reference_cache_eviction_count: u64,
    pub reference_peak_cache_occupancy_bytes: u64,
    pub candidate_cache_lookup_count: u64,
    pub candidate_cache_hit_count: u64,
    pub candidate_cache_miss_count: u64,
    pub candidate_cache_error_count: u64,
    pub candidate_cache_write_count: u64,
    pub candidate_cache_write_error_count: u64,
    pub candidate_cache_eviction_count: u64,
    pub candidate_peak_cache_occupancy_bytes: u64,
    pub reference_rss_start_bytes: u64,
    pub reference_rss_end_bytes: u64,
    pub reference_peak_rss_bytes: u64,
    pub rss_start_bytes: u64,
    pub rss_end_bytes: u64,
    pub peak_rss_bytes: u64,
    pub faults: Vec<FaultEvidence>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ReleaseGateDecision {
    Hold,
    Pass,
    Fail,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReleaseEvidenceReport {
    pub schema_version: u8,
    pub decision: ReleaseGateDecision,
    pub reason: String,
    pub provenance_validated: bool,
    pub request_count: usize,
    pub reference_request_count: usize,
    pub workload_count: usize,
    pub candidate_process_starts: usize,
    pub error_count: usize,
    pub reference_error_count: usize,
    pub reference_p95_latency_microseconds: u64,
    pub reference_p99_latency_microseconds: u64,
    pub reference_p95_ttfb_microseconds: u64,
    pub reference_p99_ttfb_microseconds: u64,
    pub p95_latency_microseconds: u64,
    pub p99_latency_microseconds: u64,
    pub p95_ttfb_microseconds: u64,
    pub p99_ttfb_microseconds: u64,
    pub p95_latency_regression_basis_points: u64,
    pub p99_latency_regression_basis_points: u64,
    pub p95_ttfb_regression_basis_points: u64,
    pub p99_ttfb_regression_basis_points: u64,
    pub reference_requests_per_second_milli: u64,
    pub candidate_requests_per_second_milli: u64,
    pub candidate_request_throughput_basis_points: u64,
    pub reference_bytes_per_second: u64,
    pub candidate_bytes_per_second: u64,
    pub candidate_byte_throughput_basis_points: u64,
    pub reference_rss_growth_bytes: u64,
    pub rss_growth_bytes: u64,
    pub reference_peak_rss_bytes: u64,
    pub peak_rss_bytes: u64,
    pub peak_rss_regression_basis_points: u64,
    pub reference_cpu_utilization_basis_points: u64,
    pub candidate_cpu_utilization_basis_points: u64,
    pub cpu_utilization_regression_basis_points: u64,
    pub reference_startup_microseconds: u64,
    pub candidate_startup_microseconds: u64,
    pub startup_regression_basis_points: u64,
    pub reference_p95_reload_microseconds: u64,
    pub reference_p99_reload_microseconds: u64,
    pub candidate_p95_reload_microseconds: u64,
    pub candidate_p99_reload_microseconds: u64,
    pub p95_reload_regression_basis_points: u64,
    pub p99_reload_regression_basis_points: u64,
    pub reference_p95_database_query_microseconds: u64,
    pub reference_p99_database_query_microseconds: u64,
    pub candidate_p95_database_query_microseconds: u64,
    pub candidate_p99_database_query_microseconds: u64,
    pub p95_database_query_regression_basis_points: u64,
    pub p99_database_query_regression_basis_points: u64,
    pub reference_peak_database_connections: u32,
    pub candidate_peak_database_connections: u32,
    pub peak_database_connection_regression_basis_points: u64,
    pub reference_filter_pushdown_basis_points: u64,
    pub candidate_filter_pushdown_basis_points: u64,
    pub filter_pushdown_loss_basis_points: u64,
    pub reference_p95_cache_hit_microseconds: u64,
    pub reference_p99_cache_hit_microseconds: u64,
    pub candidate_p95_cache_hit_microseconds: u64,
    pub candidate_p99_cache_hit_microseconds: u64,
    pub p95_cache_hit_regression_basis_points: u64,
    pub p99_cache_hit_regression_basis_points: u64,
    pub reference_p95_cache_miss_microseconds: u64,
    pub reference_p99_cache_miss_microseconds: u64,
    pub candidate_p95_cache_miss_microseconds: u64,
    pub candidate_p99_cache_miss_microseconds: u64,
    pub p95_cache_miss_regression_basis_points: u64,
    pub p99_cache_miss_regression_basis_points: u64,
    pub reference_cache_hit_basis_points: u64,
    pub candidate_cache_hit_basis_points: u64,
    pub cache_hit_loss_basis_points: u64,
    pub reference_cache_write_error_basis_points: u64,
    pub candidate_cache_write_error_basis_points: u64,
    pub reference_cache_eviction_basis_points: u64,
    pub candidate_cache_eviction_basis_points: u64,
    pub cache_eviction_increase_basis_points: u64,
    pub cache_occupancy_regression_basis_points: u64,
    pub fault_scenario_count: usize,
}

struct ReleaseMetrics {
    reference_p95: u64,
    reference_p99: u64,
    reference_ttfb_p95: u64,
    reference_ttfb_p99: u64,
    p95: u64,
    p99: u64,
    ttfb_p95: u64,
    ttfb_p99: u64,
    p95_regression: u64,
    p99_regression: u64,
    ttfb_p95_regression: u64,
    ttfb_p99_regression: u64,
    reference_rps_milli: u64,
    candidate_rps_milli: u64,
    request_throughput_ratio: u64,
    reference_bps: u64,
    candidate_bps: u64,
    byte_throughput_ratio: u64,
    reference_rss_growth: u64,
    rss_growth: u64,
    peak_rss_regression: u64,
    reference_cpu_utilization: u64,
    candidate_cpu_utilization: u64,
    cpu_utilization_regression: u64,
    reference_reload_p95: u64,
    reference_reload_p99: u64,
    candidate_reload_p95: u64,
    candidate_reload_p99: u64,
    startup_regression: u64,
    reload_p95_regression: u64,
    reload_p99_regression: u64,
    reference_database_query_p95: u64,
    reference_database_query_p99: u64,
    candidate_database_query_p95: u64,
    candidate_database_query_p99: u64,
    database_query_p95_regression: u64,
    database_query_p99_regression: u64,
    peak_database_connection_regression: u64,
    reference_filter_pushdown: u64,
    candidate_filter_pushdown: u64,
    filter_pushdown_loss: u64,
    cache: CacheMetrics,
    fault_failed: bool,
}

struct LifecycleMetrics {
    reference_reload_p95: u64,
    reference_reload_p99: u64,
    candidate_reload_p95: u64,
    candidate_reload_p99: u64,
    startup_regression: u64,
    reload_p95_regression: u64,
    reload_p99_regression: u64,
}

struct DatabaseMetrics {
    reference_query_p95: u64,
    reference_query_p99: u64,
    candidate_query_p95: u64,
    candidate_query_p99: u64,
    query_p95_regression: u64,
    query_p99_regression: u64,
    peak_connection_regression: u64,
    reference_filter_pushdown: u64,
    candidate_filter_pushdown: u64,
    filter_pushdown_loss: u64,
}

struct CacheMetrics {
    reference_hit_p95: u64,
    reference_hit_p99: u64,
    candidate_hit_p95: u64,
    candidate_hit_p99: u64,
    hit_p95_regression: u64,
    hit_p99_regression: u64,
    reference_miss_p95: u64,
    reference_miss_p99: u64,
    candidate_miss_p95: u64,
    candidate_miss_p99: u64,
    miss_p95_regression: u64,
    miss_p99_regression: u64,
    reference_hit_ratio: u64,
    candidate_hit_ratio: u64,
    hit_ratio_loss: u64,
    reference_write_error_ratio: u64,
    candidate_write_error_ratio: u64,
    reference_eviction_ratio: u64,
    candidate_eviction_ratio: u64,
    eviction_ratio_increase: u64,
    occupancy_regression: u64,
}

/// Evaluates bounded performance, endurance and recovery evidence.
///
/// The caller supplies raw per-request latency samples. Percentiles and all
/// threshold comparisons are computed here using integer arithmetic.
///
/// # Errors
/// Returns an error when the policy or evidence is structurally invalid.
pub fn evaluate_release_evidence(
    policy: &ReleaseEvidencePolicy,
    evidence: &ReleaseEvidence,
) -> Result<ReleaseEvidenceReport> {
    const MAXIMUM_SAMPLES: usize = 10_000_000;
    validate_release_policy(policy)?;
    validate_evidence_provenance(&evidence.provenance)?;
    let (reference_request_count, request_count) =
        validate_release_measurements(evidence, MAXIMUM_SAMPLES)?;
    let observed_faults = validate_fault_evidence(policy, evidence)?;
    let metrics = release_metrics(policy, evidence, reference_request_count, request_count);
    let (decision, reason) = release_decision(
        policy,
        evidence,
        &metrics,
        reference_request_count,
        request_count,
        &observed_faults,
    );
    Ok(ReleaseEvidenceReport {
        schema_version: 3,
        decision,
        reason: reason.to_owned(),
        provenance_validated: true,
        request_count,
        reference_request_count,
        workload_count: evidence.workloads.len(),
        candidate_process_starts: evidence.candidate_process_starts,
        error_count: evidence.error_count,
        reference_error_count: evidence.reference_error_count,
        reference_p95_latency_microseconds: metrics.reference_p95,
        reference_p99_latency_microseconds: metrics.reference_p99,
        reference_p95_ttfb_microseconds: metrics.reference_ttfb_p95,
        reference_p99_ttfb_microseconds: metrics.reference_ttfb_p99,
        p95_latency_microseconds: metrics.p95,
        p99_latency_microseconds: metrics.p99,
        p95_ttfb_microseconds: metrics.ttfb_p95,
        p99_ttfb_microseconds: metrics.ttfb_p99,
        p95_latency_regression_basis_points: metrics.p95_regression,
        p99_latency_regression_basis_points: metrics.p99_regression,
        p95_ttfb_regression_basis_points: metrics.ttfb_p95_regression,
        p99_ttfb_regression_basis_points: metrics.ttfb_p99_regression,
        reference_requests_per_second_milli: metrics.reference_rps_milli,
        candidate_requests_per_second_milli: metrics.candidate_rps_milli,
        candidate_request_throughput_basis_points: metrics.request_throughput_ratio,
        reference_bytes_per_second: metrics.reference_bps,
        candidate_bytes_per_second: metrics.candidate_bps,
        candidate_byte_throughput_basis_points: metrics.byte_throughput_ratio,
        reference_rss_growth_bytes: metrics.reference_rss_growth,
        rss_growth_bytes: metrics.rss_growth,
        reference_peak_rss_bytes: evidence.reference_peak_rss_bytes,
        peak_rss_bytes: evidence.peak_rss_bytes,
        peak_rss_regression_basis_points: metrics.peak_rss_regression,
        reference_cpu_utilization_basis_points: metrics.reference_cpu_utilization,
        candidate_cpu_utilization_basis_points: metrics.candidate_cpu_utilization,
        cpu_utilization_regression_basis_points: metrics.cpu_utilization_regression,
        reference_startup_microseconds: evidence.reference_startup_microseconds,
        candidate_startup_microseconds: evidence.candidate_startup_microseconds,
        startup_regression_basis_points: metrics.startup_regression,
        reference_p95_reload_microseconds: metrics.reference_reload_p95,
        reference_p99_reload_microseconds: metrics.reference_reload_p99,
        candidate_p95_reload_microseconds: metrics.candidate_reload_p95,
        candidate_p99_reload_microseconds: metrics.candidate_reload_p99,
        p95_reload_regression_basis_points: metrics.reload_p95_regression,
        p99_reload_regression_basis_points: metrics.reload_p99_regression,
        reference_p95_database_query_microseconds: metrics.reference_database_query_p95,
        reference_p99_database_query_microseconds: metrics.reference_database_query_p99,
        candidate_p95_database_query_microseconds: metrics.candidate_database_query_p95,
        candidate_p99_database_query_microseconds: metrics.candidate_database_query_p99,
        p95_database_query_regression_basis_points: metrics.database_query_p95_regression,
        p99_database_query_regression_basis_points: metrics.database_query_p99_regression,
        reference_peak_database_connections: evidence.reference_peak_database_connections,
        candidate_peak_database_connections: evidence.candidate_peak_database_connections,
        peak_database_connection_regression_basis_points: metrics
            .peak_database_connection_regression,
        reference_filter_pushdown_basis_points: metrics.reference_filter_pushdown,
        candidate_filter_pushdown_basis_points: metrics.candidate_filter_pushdown,
        filter_pushdown_loss_basis_points: metrics.filter_pushdown_loss,
        reference_p95_cache_hit_microseconds: metrics.cache.reference_hit_p95,
        reference_p99_cache_hit_microseconds: metrics.cache.reference_hit_p99,
        candidate_p95_cache_hit_microseconds: metrics.cache.candidate_hit_p95,
        candidate_p99_cache_hit_microseconds: metrics.cache.candidate_hit_p99,
        p95_cache_hit_regression_basis_points: metrics.cache.hit_p95_regression,
        p99_cache_hit_regression_basis_points: metrics.cache.hit_p99_regression,
        reference_p95_cache_miss_microseconds: metrics.cache.reference_miss_p95,
        reference_p99_cache_miss_microseconds: metrics.cache.reference_miss_p99,
        candidate_p95_cache_miss_microseconds: metrics.cache.candidate_miss_p95,
        candidate_p99_cache_miss_microseconds: metrics.cache.candidate_miss_p99,
        p95_cache_miss_regression_basis_points: metrics.cache.miss_p95_regression,
        p99_cache_miss_regression_basis_points: metrics.cache.miss_p99_regression,
        reference_cache_hit_basis_points: metrics.cache.reference_hit_ratio,
        candidate_cache_hit_basis_points: metrics.cache.candidate_hit_ratio,
        cache_hit_loss_basis_points: metrics.cache.hit_ratio_loss,
        reference_cache_write_error_basis_points: metrics.cache.reference_write_error_ratio,
        candidate_cache_write_error_basis_points: metrics.cache.candidate_write_error_ratio,
        reference_cache_eviction_basis_points: metrics.cache.reference_eviction_ratio,
        candidate_cache_eviction_basis_points: metrics.cache.candidate_eviction_ratio,
        cache_eviction_increase_basis_points: metrics.cache.eviction_ratio_increase,
        cache_occupancy_regression_basis_points: metrics.cache.occupancy_regression,
        fault_scenario_count: evidence.faults.len(),
    })
}

fn validate_release_measurements(
    evidence: &ReleaseEvidence,
    maximum_samples: usize,
) -> Result<(usize, usize)> {
    let request_count = evidence.latency_microseconds.len();
    let reference_request_count = evidence.reference_latency_microseconds.len();
    validate_release_cardinality(
        evidence,
        reference_request_count,
        request_count,
        maximum_samples,
    )?;
    validate_ttfb_evidence(evidence)?;
    validate_lifecycle_evidence(evidence, maximum_samples)?;
    validate_database_evidence(evidence, maximum_samples)?;
    validate_cache_evidence(evidence, maximum_samples)?;
    validate_workload_evidence(evidence, reference_request_count, request_count)?;
    Ok((reference_request_count, request_count))
}

fn release_decision(
    policy: &ReleaseEvidencePolicy,
    evidence: &ReleaseEvidence,
    metrics: &ReleaseMetrics,
    reference_request_count: usize,
    request_count: usize,
    observed_faults: &BTreeSet<&str>,
) -> (ReleaseGateDecision, &'static str) {
    if exceeds_basis_points(
        evidence.reference_error_count,
        reference_request_count,
        policy.maximum_error_basis_points,
    ) {
        (ReleaseGateDecision::Fail, "reference-error-threshold")
    } else if exceeds_basis_points(
        evidence.error_count,
        request_count,
        policy.maximum_error_basis_points,
    ) {
        (ReleaseGateDecision::Fail, "candidate-error-threshold")
    } else if metrics.p95 > policy.maximum_p95_latency_microseconds
        || metrics.p99 > policy.maximum_p99_latency_microseconds
    {
        (ReleaseGateDecision::Fail, "latency-threshold")
    } else if metrics.p95_regression > u64::from(policy.maximum_p95_latency_regression_basis_points)
        || metrics.p99_regression > u64::from(policy.maximum_p99_latency_regression_basis_points)
    {
        (ReleaseGateDecision::Fail, "latency-regression-threshold")
    } else if metrics.ttfb_p95 > policy.maximum_p95_ttfb_microseconds
        || metrics.ttfb_p99 > policy.maximum_p99_ttfb_microseconds
    {
        (ReleaseGateDecision::Fail, "ttfb-threshold")
    } else if metrics.ttfb_p95_regression
        > u64::from(policy.maximum_p95_ttfb_regression_basis_points)
        || metrics.ttfb_p99_regression > u64::from(policy.maximum_p99_ttfb_regression_basis_points)
    {
        (ReleaseGateDecision::Fail, "ttfb-regression-threshold")
    } else if metrics.request_throughput_ratio
        < u64::from(policy.minimum_candidate_request_throughput_basis_points)
        || metrics.byte_throughput_ratio
            < u64::from(policy.minimum_candidate_byte_throughput_basis_points)
    {
        (ReleaseGateDecision::Fail, "throughput-regression-threshold")
    } else if let Some(decision) = resource_regression_decision(policy, evidence, metrics) {
        decision
    } else if evidence.candidate_process_starts > policy.maximum_candidate_process_starts {
        (
            ReleaseGateDecision::Fail,
            "candidate-process-restart-threshold",
        )
    } else if metrics.fault_failed {
        (ReleaseGateDecision::Fail, "fault-recovery-regression")
    } else if request_count < policy.minimum_requests {
        (ReleaseGateDecision::Hold, "minimum-requests-not-reached")
    } else if evidence.duration_seconds < policy.minimum_duration_seconds {
        (ReleaseGateDecision::Hold, "minimum-duration-not-reached")
    } else if evidence.workloads.len() < policy.minimum_workload_count {
        (ReleaseGateDecision::Hold, "minimum-workloads-not-reached")
    } else if !policy
        .required_fault_scenarios
        .iter()
        .all(|required| observed_faults.contains(required.as_str()))
    {
        (
            ReleaseGateDecision::Hold,
            "required-fault-scenarios-not-observed",
        )
    } else {
        (ReleaseGateDecision::Pass, "release-evidence-gate-passed")
    }
}

fn resource_regression_decision(
    policy: &ReleaseEvidencePolicy,
    evidence: &ReleaseEvidence,
    metrics: &ReleaseMetrics,
) -> Option<(ReleaseGateDecision, &'static str)> {
    let reason = if evidence.peak_rss_bytes > policy.maximum_peak_rss_bytes {
        "peak-rss-threshold"
    } else if metrics.peak_rss_regression
        > u64::from(policy.maximum_peak_rss_regression_basis_points)
    {
        "peak-rss-regression-threshold"
    } else if metrics.rss_growth > policy.maximum_rss_growth_bytes {
        "rss-growth-threshold"
    } else if metrics.candidate_cpu_utilization
        > u64::from(policy.maximum_candidate_cpu_utilization_basis_points)
    {
        "cpu-utilization-threshold"
    } else if metrics.cpu_utilization_regression
        > u64::from(policy.maximum_cpu_utilization_regression_basis_points)
    {
        "cpu-utilization-regression-threshold"
    } else if evidence.candidate_startup_microseconds
        > policy.maximum_candidate_startup_microseconds
    {
        "startup-threshold"
    } else if metrics.startup_regression > u64::from(policy.maximum_startup_regression_basis_points)
    {
        "startup-regression-threshold"
    } else if metrics.candidate_reload_p95 > policy.maximum_p95_reload_microseconds
        || metrics.candidate_reload_p99 > policy.maximum_p99_reload_microseconds
    {
        "reload-threshold"
    } else if metrics.reload_p95_regression
        > u64::from(policy.maximum_p95_reload_regression_basis_points)
        || metrics.reload_p99_regression
            > u64::from(policy.maximum_p99_reload_regression_basis_points)
    {
        "reload-regression-threshold"
    } else if metrics.candidate_database_query_p95 > policy.maximum_p95_database_query_microseconds
        || metrics.candidate_database_query_p99 > policy.maximum_p99_database_query_microseconds
    {
        "database-query-threshold"
    } else if metrics.database_query_p95_regression
        > u64::from(policy.maximum_p95_database_query_regression_basis_points)
        || metrics.database_query_p99_regression
            > u64::from(policy.maximum_p99_database_query_regression_basis_points)
    {
        "database-query-regression-threshold"
    } else if evidence.candidate_peak_database_connections
        > policy.maximum_candidate_peak_database_connections
    {
        "database-connection-threshold"
    } else if metrics.peak_database_connection_regression
        > u64::from(policy.maximum_peak_database_connection_regression_basis_points)
    {
        "database-connection-regression-threshold"
    } else if metrics.candidate_filter_pushdown
        < u64::from(policy.minimum_candidate_filter_pushdown_basis_points)
        || metrics.filter_pushdown_loss
            > u64::from(policy.maximum_filter_pushdown_loss_basis_points)
    {
        "filter-pushdown-threshold"
    } else if let Some(reason) = cache_regression_reason(policy, evidence, &metrics.cache) {
        reason
    } else {
        return None;
    };
    Some((ReleaseGateDecision::Fail, reason))
}

fn cache_regression_reason(
    policy: &ReleaseEvidencePolicy,
    evidence: &ReleaseEvidence,
    metrics: &CacheMetrics,
) -> Option<&'static str> {
    if metrics.candidate_hit_p95 > policy.maximum_p95_cache_hit_microseconds
        || metrics.candidate_hit_p99 > policy.maximum_p99_cache_hit_microseconds
    {
        Some("cache-hit-latency-threshold")
    } else if metrics.hit_p95_regression
        > u64::from(policy.maximum_p95_cache_hit_regression_basis_points)
        || metrics.hit_p99_regression
            > u64::from(policy.maximum_p99_cache_hit_regression_basis_points)
    {
        Some("cache-hit-latency-regression-threshold")
    } else if metrics.candidate_miss_p95 > policy.maximum_p95_cache_miss_microseconds
        || metrics.candidate_miss_p99 > policy.maximum_p99_cache_miss_microseconds
    {
        Some("cache-miss-latency-threshold")
    } else if metrics.miss_p95_regression
        > u64::from(policy.maximum_p95_cache_miss_regression_basis_points)
        || metrics.miss_p99_regression
            > u64::from(policy.maximum_p99_cache_miss_regression_basis_points)
    {
        Some("cache-miss-latency-regression-threshold")
    } else if ratio_basis_points(
        evidence.reference_cache_error_count,
        evidence.reference_cache_lookup_count,
    ) > u64::from(policy.maximum_cache_error_basis_points)
        || ratio_basis_points(
            evidence.candidate_cache_error_count,
            evidence.candidate_cache_lookup_count,
        ) > u64::from(policy.maximum_cache_error_basis_points)
    {
        Some("cache-error-threshold")
    } else if metrics.reference_write_error_ratio
        > u64::from(policy.maximum_cache_write_error_basis_points)
        || metrics.candidate_write_error_ratio
            > u64::from(policy.maximum_cache_write_error_basis_points)
    {
        Some("cache-write-error-threshold")
    } else if metrics.candidate_hit_ratio
        < u64::from(policy.minimum_candidate_cache_hit_basis_points)
        || metrics.hit_ratio_loss > u64::from(policy.maximum_cache_hit_loss_basis_points)
    {
        Some("cache-hit-ratio-threshold")
    } else if metrics.candidate_eviction_ratio
        > u64::from(policy.maximum_candidate_cache_eviction_basis_points)
        || metrics.eviction_ratio_increase
            > u64::from(policy.maximum_cache_eviction_increase_basis_points)
    {
        Some("cache-eviction-threshold")
    } else if evidence.candidate_peak_cache_occupancy_bytes
        > policy.maximum_candidate_cache_occupancy_bytes
        || metrics.occupancy_regression
            > u64::from(policy.maximum_cache_occupancy_regression_basis_points)
    {
        Some("cache-occupancy-threshold")
    } else {
        None
    }
}

fn is_lower_hex(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
}

fn release_metrics(
    policy: &ReleaseEvidencePolicy,
    evidence: &ReleaseEvidence,
    reference_request_count: usize,
    candidate_request_count: usize,
) -> ReleaseMetrics {
    let (reference_p95, reference_p99, p95, p99) = paired_percentiles(
        &evidence.reference_latency_microseconds,
        &evidence.latency_microseconds,
    );
    let (reference_ttfb_p95, reference_ttfb_p99, ttfb_p95, ttfb_p99) = paired_percentiles(
        &evidence.reference_ttfb_microseconds,
        &evidence.ttfb_microseconds,
    );
    let lifecycle = lifecycle_metrics(evidence);
    let database = database_metrics(evidence);
    let (reference_cpu_utilization, candidate_cpu_utilization, cpu_utilization_regression) =
        paired_cpu_metrics(evidence);
    ReleaseMetrics {
        reference_p95,
        reference_p99,
        reference_ttfb_p95,
        reference_ttfb_p99,
        p95,
        p99,
        ttfb_p95,
        ttfb_p99,
        p95_regression: latency_regression_basis_points(reference_p95, p95),
        p99_regression: latency_regression_basis_points(reference_p99, p99),
        ttfb_p95_regression: latency_regression_basis_points(reference_ttfb_p95, ttfb_p95),
        ttfb_p99_regression: latency_regression_basis_points(reference_ttfb_p99, ttfb_p99),
        reference_rps_milli: rate_per_second(
            reference_request_count as u64,
            evidence.reference_sample_duration_microseconds,
            1_000,
        ),
        candidate_rps_milli: rate_per_second(
            candidate_request_count as u64,
            evidence.candidate_sample_duration_microseconds,
            1_000,
        ),
        request_throughput_ratio: throughput_basis_points(
            reference_request_count as u64,
            evidence.reference_sample_duration_microseconds,
            candidate_request_count as u64,
            evidence.candidate_sample_duration_microseconds,
        ),
        reference_bps: rate_per_second(
            evidence.reference_response_bytes,
            evidence.reference_sample_duration_microseconds,
            1,
        ),
        candidate_bps: rate_per_second(
            evidence.candidate_response_bytes,
            evidence.candidate_sample_duration_microseconds,
            1,
        ),
        byte_throughput_ratio: throughput_basis_points(
            evidence.reference_response_bytes,
            evidence.reference_sample_duration_microseconds,
            evidence.candidate_response_bytes,
            evidence.candidate_sample_duration_microseconds,
        ),
        reference_rss_growth: evidence
            .reference_rss_end_bytes
            .saturating_sub(evidence.reference_rss_start_bytes),
        rss_growth: evidence
            .rss_end_bytes
            .saturating_sub(evidence.rss_start_bytes),
        peak_rss_regression: latency_regression_basis_points(
            evidence.reference_peak_rss_bytes,
            evidence.peak_rss_bytes,
        ),
        reference_cpu_utilization,
        candidate_cpu_utilization,
        cpu_utilization_regression,
        reference_reload_p95: lifecycle.reference_reload_p95,
        reference_reload_p99: lifecycle.reference_reload_p99,
        candidate_reload_p95: lifecycle.candidate_reload_p95,
        candidate_reload_p99: lifecycle.candidate_reload_p99,
        startup_regression: lifecycle.startup_regression,
        reload_p95_regression: lifecycle.reload_p95_regression,
        reload_p99_regression: lifecycle.reload_p99_regression,
        reference_database_query_p95: database.reference_query_p95,
        reference_database_query_p99: database.reference_query_p99,
        candidate_database_query_p95: database.candidate_query_p95,
        candidate_database_query_p99: database.candidate_query_p99,
        database_query_p95_regression: database.query_p95_regression,
        database_query_p99_regression: database.query_p99_regression,
        peak_database_connection_regression: database.peak_connection_regression,
        reference_filter_pushdown: database.reference_filter_pushdown,
        candidate_filter_pushdown: database.candidate_filter_pushdown,
        filter_pushdown_loss: database.filter_pushdown_loss,
        cache: cache_metrics(evidence),
        fault_failed: evidence.faults.iter().any(|fault| {
            !fault.recovered
                || !fault.readiness_restored
                || !fault.integrity_preserved
                || fault.recovery_milliseconds > policy.maximum_recovery_milliseconds
        }),
    }
}

fn cache_metrics(evidence: &ReleaseEvidence) -> CacheMetrics {
    let (reference_hit_p95, reference_hit_p99, candidate_hit_p95, candidate_hit_p99) =
        paired_percentiles(
            &evidence.reference_cache_hit_microseconds,
            &evidence.candidate_cache_hit_microseconds,
        );
    let (reference_miss_p95, reference_miss_p99, candidate_miss_p95, candidate_miss_p99) =
        paired_percentiles(
            &evidence.reference_cache_miss_microseconds,
            &evidence.candidate_cache_miss_microseconds,
        );
    let reference_hit_ratio = ratio_basis_points(
        evidence.reference_cache_hit_count,
        evidence
            .reference_cache_hit_count
            .saturating_add(evidence.reference_cache_miss_count),
    );
    let candidate_hit_ratio = ratio_basis_points(
        evidence.candidate_cache_hit_count,
        evidence
            .candidate_cache_hit_count
            .saturating_add(evidence.candidate_cache_miss_count),
    );
    let reference_eviction_ratio = ratio_basis_points(
        evidence.reference_cache_eviction_count,
        evidence.reference_cache_write_count,
    );
    let candidate_eviction_ratio = ratio_basis_points(
        evidence.candidate_cache_eviction_count,
        evidence.candidate_cache_write_count,
    );
    CacheMetrics {
        reference_hit_p95,
        reference_hit_p99,
        candidate_hit_p95,
        candidate_hit_p99,
        hit_p95_regression: latency_regression_basis_points(reference_hit_p95, candidate_hit_p95),
        hit_p99_regression: latency_regression_basis_points(reference_hit_p99, candidate_hit_p99),
        reference_miss_p95,
        reference_miss_p99,
        candidate_miss_p95,
        candidate_miss_p99,
        miss_p95_regression: latency_regression_basis_points(
            reference_miss_p95,
            candidate_miss_p95,
        ),
        miss_p99_regression: latency_regression_basis_points(
            reference_miss_p99,
            candidate_miss_p99,
        ),
        reference_hit_ratio,
        candidate_hit_ratio,
        hit_ratio_loss: reference_hit_ratio.saturating_sub(candidate_hit_ratio),
        reference_write_error_ratio: ratio_basis_points(
            evidence.reference_cache_write_error_count,
            evidence
                .reference_cache_write_count
                .saturating_add(evidence.reference_cache_write_error_count),
        ),
        candidate_write_error_ratio: ratio_basis_points(
            evidence.candidate_cache_write_error_count,
            evidence
                .candidate_cache_write_count
                .saturating_add(evidence.candidate_cache_write_error_count),
        ),
        reference_eviction_ratio,
        candidate_eviction_ratio,
        eviction_ratio_increase: candidate_eviction_ratio.saturating_sub(reference_eviction_ratio),
        occupancy_regression: latency_regression_basis_points(
            evidence.reference_peak_cache_occupancy_bytes,
            evidence.candidate_peak_cache_occupancy_bytes,
        ),
    }
}

fn paired_cpu_metrics(evidence: &ReleaseEvidence) -> (u64, u64, u64) {
    let reference = cpu_utilization_basis_points(
        evidence.reference_cpu_time_microseconds,
        evidence.reference_sample_duration_microseconds,
        evidence.reference_logical_processors,
    );
    let candidate = cpu_utilization_basis_points(
        evidence.candidate_cpu_time_microseconds,
        evidence.candidate_sample_duration_microseconds,
        evidence.candidate_logical_processors,
    );
    (
        reference,
        candidate,
        latency_regression_basis_points(reference, candidate),
    )
}

fn database_metrics(evidence: &ReleaseEvidence) -> DatabaseMetrics {
    let (reference_query_p95, reference_query_p99, candidate_query_p95, candidate_query_p99) =
        paired_percentiles(
            &evidence.reference_database_query_microseconds,
            &evidence.candidate_database_query_microseconds,
        );
    let reference_filter_pushdown = ratio_basis_points(
        evidence.reference_pushed_filter_count,
        evidence.reference_eligible_filter_count,
    );
    let candidate_filter_pushdown = ratio_basis_points(
        evidence.candidate_pushed_filter_count,
        evidence.candidate_eligible_filter_count,
    );
    DatabaseMetrics {
        reference_query_p95,
        reference_query_p99,
        candidate_query_p95,
        candidate_query_p99,
        query_p95_regression: latency_regression_basis_points(
            reference_query_p95,
            candidate_query_p95,
        ),
        query_p99_regression: latency_regression_basis_points(
            reference_query_p99,
            candidate_query_p99,
        ),
        peak_connection_regression: latency_regression_basis_points(
            u64::from(evidence.reference_peak_database_connections),
            u64::from(evidence.candidate_peak_database_connections),
        ),
        reference_filter_pushdown,
        candidate_filter_pushdown,
        filter_pushdown_loss: reference_filter_pushdown.saturating_sub(candidate_filter_pushdown),
    }
}

fn paired_percentiles(reference: &[u64], candidate: &[u64]) -> (u64, u64, u64, u64) {
    let mut reference = reference.to_vec();
    let mut candidate = candidate.to_vec();
    reference.sort_unstable();
    candidate.sort_unstable();
    (
        nearest_rank(&reference, 95),
        nearest_rank(&reference, 99),
        nearest_rank(&candidate, 95),
        nearest_rank(&candidate, 99),
    )
}

fn lifecycle_metrics(evidence: &ReleaseEvidence) -> LifecycleMetrics {
    let mut reference_reload = evidence.reference_reload_microseconds.clone();
    let mut candidate_reload = evidence.candidate_reload_microseconds.clone();
    reference_reload.sort_unstable();
    candidate_reload.sort_unstable();
    let reference_reload_p95 = nearest_rank(&reference_reload, 95);
    let reference_reload_p99 = nearest_rank(&reference_reload, 99);
    let candidate_reload_p95 = nearest_rank(&candidate_reload, 95);
    let candidate_reload_p99 = nearest_rank(&candidate_reload, 99);
    LifecycleMetrics {
        reference_reload_p95,
        reference_reload_p99,
        candidate_reload_p95,
        candidate_reload_p99,
        startup_regression: latency_regression_basis_points(
            evidence.reference_startup_microseconds,
            evidence.candidate_startup_microseconds,
        ),
        reload_p95_regression: latency_regression_basis_points(
            reference_reload_p95,
            candidate_reload_p95,
        ),
        reload_p99_regression: latency_regression_basis_points(
            reference_reload_p99,
            candidate_reload_p99,
        ),
    }
}

fn is_sha256(value: &str) -> bool {
    value
        .strip_prefix("sha256:")
        .is_some_and(|digest| is_lower_hex(digest, 64))
}

fn validate_evidence_provenance(provenance: &EvidenceProvenance) -> Result<()> {
    let source_revision_valid = is_lower_hex(&provenance.source_revision, 40)
        || is_lower_hex(&provenance.source_revision, 64);
    if !source_revision_valid
        || !valid_evidence_id(&provenance.toolchain)
        || !is_sha256(&provenance.candidate_image_digest)
        || !is_lower_hex(&provenance.fixture_manifest_revision, 64)
        || !valid_evidence_id(&provenance.policy_revision)
        || !is_sha256(&provenance.sbom_digest)
        || !is_sha256(&provenance.hosted_build_attestation_digest)
        || !is_sha256(&provenance.measurement_environment_digest)
        || !is_sha256(&provenance.distributed_run_manifest_digest)
        || !(2..=256).contains(&provenance.independent_node_count)
    {
        bail!("invalid release evidence provenance");
    }
    Ok(())
}

/// Validates cross-manifest source, image, and evidence identity bindings.
///
/// # Errors
/// Returns an error when a manifest identity differs from the release provenance, when a digest
/// is malformed, or when the declared independent nodes are missing, duplicated, or inconsistent.
pub fn validate_acceptance_evidence_binding(
    binding: &AcceptanceEvidenceBinding,
) -> Result<AcceptanceEvidenceBindingReport> {
    validate_evidence_provenance(&binding.provenance)?;
    validate_bound_manifest(
        &binding.hosted_build,
        &binding.provenance,
        &binding.provenance.hosted_build_attestation_digest,
    )?;
    validate_bound_manifest(
        &binding.measurement_environment,
        &binding.provenance,
        &binding.provenance.measurement_environment_digest,
    )?;

    let distributed = &binding.distributed_run;
    if distributed.source_revision != binding.provenance.source_revision
        || distributed.candidate_image_digest != binding.provenance.candidate_image_digest
        || distributed.evidence_digest != binding.provenance.distributed_run_manifest_digest
        || !is_sha256(&distributed.evidence_digest)
        || distributed.nodes.len() != usize::from(binding.provenance.independent_node_count)
    {
        bail!("invalid distributed release evidence binding");
    }
    let mut node_ids = BTreeSet::new();
    let mut environment_digests = BTreeSet::new();
    for node in &distributed.nodes {
        if !valid_evidence_id(&node.node_id)
            || !is_sha256(&node.environment_digest)
            || !node_ids.insert(node.node_id.as_str())
            || !environment_digests.insert(node.environment_digest.as_str())
        {
            bail!("invalid independent release evidence node");
        }
    }

    Ok(AcceptanceEvidenceBindingReport {
        schema_version: 1,
        binding_validated: true,
        independent_node_count: distributed.nodes.len(),
    })
}

pub const REQUIRED_FINAL_COMPONENT_GATES: [&str; 9] = [
    "license-review",
    "ogc-conformance",
    "differential-compatibility",
    "security",
    "migration-backup-restore",
    "oci-runtime",
    "rollout",
    "hosted-build",
    "distributed-runtime",
];

/// Evaluates the complete core-profile release acceptance bundle.
///
/// # Errors
/// Returns an error when bindings, component identities, signatures, or cardinalities are
/// structurally invalid. Missing or held required component evidence returns `Hold`, while any
/// observed component or release-evidence failure returns `Fail`.
pub fn evaluate_final_acceptance(bundle: &FinalAcceptanceBundle) -> Result<FinalAcceptanceReport> {
    let binding_report = validate_acceptance_evidence_binding(&bundle.binding)?;
    if !is_sha256(&bundle.acceptance_binding_digest) {
        bail!("invalid final acceptance binding identity");
    }
    if !is_sha256(&bundle.component_evidence_policy_digest) {
        bail!("invalid final acceptance component evidence policy identity");
    }
    if !is_sha256(&bundle.release_policy_digest) {
        bail!("invalid final acceptance release policy identity");
    }
    if !is_sha256(&bundle.release_evidence_digest) {
        bail!("invalid final acceptance release evidence identity");
    }
    if bundle.binding.provenance != bundle.release_evidence.provenance {
        bail!("release evidence provenance differs from acceptance binding");
    }
    let release_report =
        evaluate_release_evidence(&bundle.release_policy, &bundle.release_evidence)?;
    let required = REQUIRED_FINAL_COMPONENT_GATES
        .iter()
        .copied()
        .collect::<BTreeSet<_>>();
    let mut observed = BTreeSet::new();
    let mut component_artifact_digests = BTreeSet::new();
    let mut passed = 0_usize;
    let mut held = 0_usize;
    let mut failed = 0_usize;
    for component in &bundle.component_gates {
        if !required.contains(component.id.as_str())
            || !observed.insert(component.id.as_str())
            || component.source_revision != bundle.binding.provenance.source_revision
            || component.candidate_image_digest != bundle.binding.provenance.candidate_image_digest
            || !is_sha256(&component.evidence_digest)
            || !is_sha256(&component.signature_digest)
            || !is_sha256(&component.signature_verification_digest)
            || !valid_evidence_id(&component.verifier_id)
            || !is_sha256(&component.verifier_binary_digest)
            || !is_sha256(&component.verification_policy_digest)
            || !is_sha256(&component.trust_root_digest)
            || !component_artifact_digests.insert(component.evidence_digest.as_str())
            || !component_artifact_digests.insert(component.signature_digest.as_str())
            || !component_artifact_digests.insert(component.signature_verification_digest.as_str())
        {
            bail!("invalid final acceptance component evidence");
        }
        match component.decision {
            ReleaseGateDecision::Pass => passed += 1,
            ReleaseGateDecision::Hold => held += 1,
            ReleaseGateDecision::Fail => failed += 1,
        }
    }

    let (decision, reason) = if release_report.decision == ReleaseGateDecision::Fail || failed > 0 {
        (ReleaseGateDecision::Fail, "required-gate-failed")
    } else if release_report.decision == ReleaseGateDecision::Hold {
        (ReleaseGateDecision::Hold, "release-evidence-incomplete")
    } else if observed.len() < required.len() {
        (ReleaseGateDecision::Hold, "required-components-incomplete")
    } else if held > 0 {
        (ReleaseGateDecision::Hold, "required-component-hold")
    } else {
        (ReleaseGateDecision::Pass, "all-required-gates-passed")
    };

    Ok(FinalAcceptanceReport {
        schema_version: 1,
        decision,
        reason: reason.to_owned(),
        binding_validated: binding_report.binding_validated,
        release_evidence_decision: release_report.decision,
        required_component_count: required.len(),
        observed_component_count: observed.len(),
        passed_component_count: passed,
        held_component_count: held,
        failed_component_count: failed,
    })
}

fn validate_bound_manifest(
    manifest: &BoundEvidenceManifest,
    provenance: &EvidenceProvenance,
    expected_digest: &str,
) -> Result<()> {
    if manifest.source_revision != provenance.source_revision
        || manifest.candidate_image_digest != provenance.candidate_image_digest
        || manifest.evidence_digest != expected_digest
        || !is_sha256(&manifest.evidence_digest)
    {
        bail!("invalid release evidence manifest binding");
    }
    Ok(())
}

fn validate_release_policy(policy: &ReleaseEvidencePolicy) -> Result<()> {
    if policy.minimum_requests == 0
        || policy.minimum_duration_seconds == 0
        || policy.minimum_workload_count == 0
        || policy.maximum_candidate_process_starts == 0
        || policy.maximum_error_basis_points > 10_000
        || policy.maximum_p95_latency_microseconds == 0
        || policy.maximum_p99_latency_microseconds < policy.maximum_p95_latency_microseconds
        || policy.maximum_p95_latency_regression_basis_points > 1_000_000
        || policy.maximum_p99_latency_regression_basis_points > 1_000_000
        || policy.maximum_p95_ttfb_microseconds == 0
        || policy.maximum_p99_ttfb_microseconds < policy.maximum_p95_ttfb_microseconds
        || policy.maximum_p95_ttfb_regression_basis_points > 1_000_000
        || policy.maximum_p99_ttfb_regression_basis_points > 1_000_000
        || policy.minimum_candidate_request_throughput_basis_points > 10_000
        || policy.minimum_candidate_byte_throughput_basis_points > 10_000
        || policy.maximum_peak_rss_bytes == 0
        || policy.maximum_peak_rss_regression_basis_points > 1_000_000
        || policy.maximum_candidate_cpu_utilization_basis_points > 10_000
        || policy.maximum_cpu_utilization_regression_basis_points > 1_000_000
        || policy.maximum_candidate_startup_microseconds == 0
        || policy.maximum_startup_regression_basis_points > 1_000_000
        || policy.maximum_p95_reload_microseconds == 0
        || policy.maximum_p99_reload_microseconds < policy.maximum_p95_reload_microseconds
        || policy.maximum_p95_reload_regression_basis_points > 1_000_000
        || policy.maximum_p99_reload_regression_basis_points > 1_000_000
        || policy.maximum_p95_database_query_microseconds == 0
        || policy.maximum_p99_database_query_microseconds
            < policy.maximum_p95_database_query_microseconds
        || policy.maximum_p95_database_query_regression_basis_points > 1_000_000
        || policy.maximum_p99_database_query_regression_basis_points > 1_000_000
        || policy.maximum_candidate_peak_database_connections == 0
        || policy.maximum_peak_database_connection_regression_basis_points > 1_000_000
        || policy.minimum_candidate_filter_pushdown_basis_points > 10_000
        || policy.maximum_filter_pushdown_loss_basis_points > 10_000
        || policy.maximum_p95_cache_hit_microseconds == 0
        || policy.maximum_p99_cache_hit_microseconds < policy.maximum_p95_cache_hit_microseconds
        || policy.maximum_p95_cache_hit_regression_basis_points > 1_000_000
        || policy.maximum_p99_cache_hit_regression_basis_points > 1_000_000
        || policy.maximum_p95_cache_miss_microseconds == 0
        || policy.maximum_p99_cache_miss_microseconds < policy.maximum_p95_cache_miss_microseconds
        || policy.maximum_p95_cache_miss_regression_basis_points > 1_000_000
        || policy.maximum_p99_cache_miss_regression_basis_points > 1_000_000
        || policy.maximum_cache_error_basis_points > 10_000
        || policy.maximum_cache_write_error_basis_points > 10_000
        || policy.minimum_candidate_cache_hit_basis_points > 10_000
        || policy.maximum_cache_hit_loss_basis_points > 10_000
        || policy.maximum_candidate_cache_eviction_basis_points > 10_000
        || policy.maximum_cache_eviction_increase_basis_points > 10_000
        || policy.maximum_candidate_cache_occupancy_bytes == 0
        || policy.maximum_cache_occupancy_regression_basis_points > 1_000_000
        || policy.required_fault_scenarios.is_empty()
        || policy.maximum_recovery_milliseconds == 0
    {
        bail!("invalid release evidence policy");
    }
    Ok(())
}

fn validate_release_cardinality(
    evidence: &ReleaseEvidence,
    reference_request_count: usize,
    candidate_request_count: usize,
    maximum_samples: usize,
) -> Result<()> {
    if candidate_request_count > maximum_samples
        || reference_request_count > maximum_samples
        || reference_request_count != candidate_request_count
        || evidence.error_count > candidate_request_count
        || evidence.reference_error_count > reference_request_count
        || evidence.candidate_process_starts == 0
        || evidence.reference_sample_duration_microseconds == 0
        || evidence.candidate_sample_duration_microseconds == 0
        || evidence.reference_response_bytes == 0
        || evidence.candidate_response_bytes == 0
        || evidence.reference_cpu_time_microseconds == 0
        || evidence.reference_logical_processors == 0
        || evidence.candidate_cpu_time_microseconds == 0
        || evidence.candidate_logical_processors == 0
        || u128::from(evidence.reference_cpu_time_microseconds)
            > u128::from(evidence.reference_sample_duration_microseconds)
                * u128::from(evidence.reference_logical_processors)
        || u128::from(evidence.candidate_cpu_time_microseconds)
            > u128::from(evidence.candidate_sample_duration_microseconds)
                * u128::from(evidence.candidate_logical_processors)
        || evidence.reference_rss_start_bytes == 0
        || evidence.reference_rss_end_bytes == 0
        || evidence.reference_peak_rss_bytes < evidence.reference_rss_start_bytes
        || evidence.reference_peak_rss_bytes < evidence.reference_rss_end_bytes
        || evidence.rss_start_bytes == 0
        || evidence.rss_end_bytes == 0
        || evidence.peak_rss_bytes < evidence.rss_start_bytes
        || evidence.peak_rss_bytes < evidence.rss_end_bytes
    {
        bail!("invalid release evidence");
    }
    Ok(())
}

fn validate_ttfb_evidence(evidence: &ReleaseEvidence) -> Result<()> {
    if evidence.reference_ttfb_microseconds.len() != evidence.reference_latency_microseconds.len()
        || evidence.ttfb_microseconds.len() != evidence.latency_microseconds.len()
        || evidence
            .reference_ttfb_microseconds
            .iter()
            .zip(&evidence.reference_latency_microseconds)
            .any(|(ttfb, total)| ttfb > total)
        || evidence
            .ttfb_microseconds
            .iter()
            .zip(&evidence.latency_microseconds)
            .any(|(ttfb, total)| ttfb > total)
    {
        bail!("invalid time-to-first-byte evidence");
    }
    Ok(())
}

fn validate_lifecycle_evidence(evidence: &ReleaseEvidence, maximum_samples: usize) -> Result<()> {
    if evidence.reference_startup_microseconds == 0
        || evidence.candidate_startup_microseconds == 0
        || evidence.reference_reload_microseconds.is_empty()
        || evidence.reference_reload_microseconds.len() > maximum_samples
        || evidence.reference_reload_microseconds.len()
            != evidence.candidate_reload_microseconds.len()
        || evidence
            .reference_reload_microseconds
            .iter()
            .chain(&evidence.candidate_reload_microseconds)
            .any(|sample| *sample == 0)
    {
        bail!("invalid startup or reload evidence");
    }
    Ok(())
}

fn validate_database_evidence(evidence: &ReleaseEvidence, maximum_samples: usize) -> Result<()> {
    if evidence.reference_database_query_microseconds.is_empty()
        || evidence.reference_database_query_microseconds.len() > maximum_samples
        || evidence.reference_database_query_microseconds.len()
            != evidence.candidate_database_query_microseconds.len()
        || evidence
            .reference_database_query_microseconds
            .iter()
            .chain(&evidence.candidate_database_query_microseconds)
            .any(|sample| *sample == 0)
        || evidence.reference_peak_database_connections == 0
        || evidence.candidate_peak_database_connections == 0
        || evidence.reference_eligible_filter_count == 0
        || evidence.candidate_eligible_filter_count == 0
        || evidence.reference_pushed_filter_count > evidence.reference_eligible_filter_count
        || evidence.candidate_pushed_filter_count > evidence.candidate_eligible_filter_count
    {
        bail!("invalid database performance evidence");
    }
    Ok(())
}

fn validate_cache_evidence(evidence: &ReleaseEvidence, maximum_samples: usize) -> Result<()> {
    let reference_outcomes = evidence
        .reference_cache_hit_count
        .saturating_add(evidence.reference_cache_miss_count)
        .saturating_add(evidence.reference_cache_error_count);
    let candidate_outcomes = evidence
        .candidate_cache_hit_count
        .saturating_add(evidence.candidate_cache_miss_count)
        .saturating_add(evidence.candidate_cache_error_count);
    if evidence.reference_cache_lookup_count == 0
        || evidence.reference_cache_lookup_count != evidence.candidate_cache_lookup_count
        || reference_outcomes != evidence.reference_cache_lookup_count
        || candidate_outcomes != evidence.candidate_cache_lookup_count
        || evidence.reference_cache_hit_count == 0
        || evidence.reference_cache_miss_count == 0
        || evidence.candidate_cache_hit_count == 0
        || evidence.candidate_cache_miss_count == 0
        || evidence.reference_cache_hit_microseconds.len() > maximum_samples
        || evidence.reference_cache_miss_microseconds.len() > maximum_samples
        || evidence.candidate_cache_hit_microseconds.len() > maximum_samples
        || evidence.candidate_cache_miss_microseconds.len() > maximum_samples
        || evidence.reference_cache_hit_microseconds.len() as u64
            != evidence.reference_cache_hit_count
        || evidence.reference_cache_miss_microseconds.len() as u64
            != evidence.reference_cache_miss_count
        || evidence.candidate_cache_hit_microseconds.len() as u64
            != evidence.candidate_cache_hit_count
        || evidence.candidate_cache_miss_microseconds.len() as u64
            != evidence.candidate_cache_miss_count
        || evidence
            .reference_cache_hit_microseconds
            .iter()
            .chain(&evidence.reference_cache_miss_microseconds)
            .chain(&evidence.candidate_cache_hit_microseconds)
            .chain(&evidence.candidate_cache_miss_microseconds)
            .any(|sample| *sample == 0)
        || evidence.reference_cache_write_count == 0
        || evidence.candidate_cache_write_count == 0
        || evidence.reference_cache_eviction_count > evidence.reference_cache_write_count
        || evidence.candidate_cache_eviction_count > evidence.candidate_cache_write_count
        || evidence.reference_peak_cache_occupancy_bytes == 0
        || evidence.candidate_peak_cache_occupancy_bytes == 0
    {
        bail!("invalid tile cache performance evidence");
    }
    Ok(())
}

fn valid_evidence_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

fn validate_fault_evidence<'a>(
    policy: &'a ReleaseEvidencePolicy,
    evidence: &'a ReleaseEvidence,
) -> Result<BTreeSet<&'a str>> {
    if evidence.faults.len() > 1_000 {
        bail!("invalid fault evidence");
    }
    let mut required = BTreeSet::new();
    for id in &policy.required_fault_scenarios {
        if !valid_evidence_id(id) || !required.insert(id.as_str()) {
            bail!("invalid required fault scenarios");
        }
    }
    let mut observed = BTreeSet::new();
    for fault in &evidence.faults {
        if !valid_evidence_id(&fault.id) || !observed.insert(fault.id.as_str()) {
            bail!("invalid fault evidence");
        }
    }
    Ok(observed)
}

fn validate_workload_evidence(
    evidence: &ReleaseEvidence,
    reference_request_count: usize,
    candidate_request_count: usize,
) -> Result<()> {
    let mut ids = BTreeSet::new();
    let mut reference_requests = 0_usize;
    let mut reference_errors = 0_usize;
    let mut candidate_requests = 0_usize;
    let mut candidate_errors = 0_usize;
    for workload in &evidence.workloads {
        let valid_id = valid_evidence_id(&workload.id);
        if !valid_id
            || workload.reference_request_count == 0
            || workload.candidate_request_count == 0
            || workload.reference_request_count != workload.candidate_request_count
            || workload.reference_error_count > workload.reference_request_count
            || workload.candidate_error_count > workload.candidate_request_count
            || !ids.insert(workload.id.as_str())
        {
            bail!("invalid workload evidence");
        }
        reference_requests = reference_requests
            .checked_add(workload.reference_request_count)
            .ok_or_else(|| anyhow::anyhow!("invalid workload evidence"))?;
        reference_errors = reference_errors
            .checked_add(workload.reference_error_count)
            .ok_or_else(|| anyhow::anyhow!("invalid workload evidence"))?;
        candidate_requests = candidate_requests
            .checked_add(workload.candidate_request_count)
            .ok_or_else(|| anyhow::anyhow!("invalid workload evidence"))?;
        candidate_errors = candidate_errors
            .checked_add(workload.candidate_error_count)
            .ok_or_else(|| anyhow::anyhow!("invalid workload evidence"))?;
    }
    if reference_requests != reference_request_count
        || reference_errors != evidence.reference_error_count
        || candidate_requests != candidate_request_count
        || candidate_errors != evidence.error_count
    {
        bail!("inconsistent workload evidence");
    }
    Ok(())
}

fn latency_regression_basis_points(reference: u64, candidate: u64) -> u64 {
    if candidate <= reference {
        0
    } else if reference == 0 {
        u64::MAX
    } else {
        let difference = u128::from(candidate - reference);
        u64::try_from(difference.saturating_mul(10_000) / u128::from(reference)).unwrap_or(u64::MAX)
    }
}

fn rate_per_second(units: u64, duration_microseconds: u64, scale: u64) -> u64 {
    let numerator = u128::from(units)
        .saturating_mul(1_000_000)
        .saturating_mul(u128::from(scale));
    u64::try_from(numerator / u128::from(duration_microseconds)).unwrap_or(u64::MAX)
}

fn cpu_utilization_basis_points(
    cpu_time_microseconds: u64,
    duration_microseconds: u64,
    logical_processors: u16,
) -> u64 {
    let denominator = u128::from(duration_microseconds) * u128::from(logical_processors);
    let value = u128::from(cpu_time_microseconds) * 10_000 / denominator;
    u64::try_from(value).unwrap_or(u64::MAX)
}

fn ratio_basis_points(count: u64, total: u64) -> u64 {
    u64::try_from(u128::from(count) * 10_000 / u128::from(total)).unwrap_or(u64::MAX)
}

fn throughput_basis_points(
    reference_units: u64,
    reference_duration_microseconds: u64,
    candidate_units: u64,
    candidate_duration_microseconds: u64,
) -> u64 {
    let numerator = u128::from(candidate_units)
        .saturating_mul(u128::from(reference_duration_microseconds))
        .saturating_mul(10_000);
    let denominator =
        u128::from(reference_units).saturating_mul(u128::from(candidate_duration_microseconds));
    u64::try_from(numerator / denominator).unwrap_or(u64::MAX)
}

fn nearest_rank(sorted: &[u64], percentile: usize) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let rank = sorted.len().saturating_mul(percentile).div_ceil(100);
    sorted[rank.saturating_sub(1)]
}

impl ComparisonReport {
    fn equal(kind: &str) -> Self {
        Self {
            equal: true,
            kind: kind.to_owned(),
            differences: Vec::new(),
            metrics: serde_json::Map::new(),
        }
    }

    fn different(kind: &str, differences: Vec<String>) -> Self {
        Self {
            equal: false,
            kind: kind.to_owned(),
            differences,
            metrics: serde_json::Map::new(),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct CapabilitiesSignature {
    service: &'static str,
    version: String,
    operations: BTreeSet<String>,
    resources: BTreeSet<String>,
}

/// Compares the executable core structure of two OGC capabilities documents.
///
/// The candidate must negotiate the same service version, publish the same catalog resource
/// identifiers, provide every operation in `TasteGeo`'s required core profile, and never advertise
/// an operation that the reference does not advertise. A reference may advertise additional
/// optional or write operations that are deliberately absent from the candidate profile.
/// Provider text, endpoint authorities, schema locations, and vendor-specific metadata do not
/// participate in this structural decision.
///
/// # Errors
///
/// Returns an error when either input is not well-formed XML or is not a recognized WMS, WFS,
/// WMTS, or WCS capabilities document with an explicit version.
pub fn compare_capabilities(reference: &str, candidate: &str) -> Result<ComparisonReport> {
    let reference = Document::parse(reference).context("invalid reference capabilities XML")?;
    let candidate = Document::parse(candidate).context("invalid candidate capabilities XML")?;
    let left = capabilities_signature(reference.root_element())
        .context("invalid reference capabilities document")?;
    let right = capabilities_signature(candidate.root_element())
        .context("invalid candidate capabilities document")?;

    let mut differences = Vec::new();
    if left.service != right.service {
        differences.push("capabilities service differs".to_owned());
    }
    if left.version != right.version {
        differences.push("negotiated capabilities version differs".to_owned());
    }
    if left.service == right.service {
        for operation in required_capabilities_operations(right.service) {
            if !right.operations.contains(*operation) {
                differences.push(format!(
                    "candidate is missing required operation {operation}"
                ));
            }
        }
    }
    for operation in right.operations.difference(&left.operations) {
        differences.push(format!(
            "candidate advertises operation absent from reference: {operation}"
        ));
    }
    for resource in left.resources.difference(&right.resources) {
        differences.push(format!(
            "candidate is missing reference resource identifier: {resource}"
        ));
    }
    for resource in right.resources.difference(&left.resources) {
        differences.push(format!(
            "candidate advertises resource identifier absent from reference: {resource}"
        ));
    }

    let mut report = if differences.is_empty() {
        ComparisonReport::equal("capabilities")
    } else {
        ComparisonReport::different("capabilities", differences)
    };
    report
        .metrics
        .insert("service".to_owned(), Value::from(right.service));
    report.metrics.insert(
        "reference_operation_count".to_owned(),
        Value::from(u64::try_from(left.operations.len()).unwrap_or(u64::MAX)),
    );
    report.metrics.insert(
        "candidate_operation_count".to_owned(),
        Value::from(u64::try_from(right.operations.len()).unwrap_or(u64::MAX)),
    );
    report.metrics.insert(
        "reference_resource_count".to_owned(),
        Value::from(u64::try_from(left.resources.len()).unwrap_or(u64::MAX)),
    );
    report.metrics.insert(
        "candidate_resource_count".to_owned(),
        Value::from(u64::try_from(right.resources.len()).unwrap_or(u64::MAX)),
    );
    Ok(report)
}

fn capabilities_signature(root: Node<'_, '_>) -> Result<CapabilitiesSignature> {
    let local_name = root.tag_name().name();
    let namespace = root.tag_name().namespace().unwrap_or("");
    let service = match (local_name, namespace) {
        ("WMS_Capabilities" | "WMT_MS_Capabilities", "" | "http://www.opengis.net/wms") => "WMS",
        ("WFS_Capabilities", "http://www.opengis.net/wfs" | "http://www.opengis.net/wfs/2.0") => {
            "WFS"
        }
        ("Capabilities", "http://www.opengis.net/wmts/1.0") => "WMTS",
        ("Capabilities", "http://www.opengis.net/wcs/2.0")
        | ("WCS_Capabilities", "http://www.opengis.net/wcs") => "WCS",
        _ => bail!("unrecognized capabilities root element"),
    };
    let version = root
        .attribute("version")
        .filter(|value| !value.trim().is_empty())
        .context("capabilities version is missing")?
        .to_owned();
    let operations = if service == "WMS" || local_name == "WCS_Capabilities" {
        root.descendants()
            .filter(Node::is_element)
            .filter(|node| {
                node.parent_element()
                    .is_some_and(|parent| parent.tag_name().name() == "Request")
            })
            .map(|node| node.tag_name().name().to_owned())
            .collect()
    } else {
        root.descendants()
            .filter(Node::is_element)
            .filter(|node| node.tag_name().name() == "Operation")
            .filter_map(|node| node.attribute("name"))
            .map(str::to_owned)
            .collect()
    };
    let (container, identifier) = match (service, local_name) {
        ("WMS", _) => ("Layer", "Name"),
        ("WFS", _) => ("FeatureType", "Name"),
        ("WMTS", _) => ("Layer", "Identifier"),
        ("WCS", "WCS_Capabilities") => ("CoverageOfferingBrief", "name"),
        ("WCS", _) => ("CoverageSummary", "CoverageId"),
        _ => unreachable!("service was recognized above"),
    };
    let resources = root
        .descendants()
        .filter(Node::is_element)
        .filter(|node| node.tag_name().name() == container)
        .filter_map(|node| direct_child_text(node, identifier))
        .collect();
    Ok(CapabilitiesSignature {
        service,
        version,
        operations,
        resources,
    })
}

fn direct_child_text(node: Node<'_, '_>, local_name: &str) -> Option<String> {
    node.children()
        .filter(Node::is_element)
        .find(|child| child.tag_name().name() == local_name)
        .and_then(|child| child.text())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

fn required_capabilities_operations(service: &str) -> &'static [&'static str] {
    match service {
        "WMS" => &["GetCapabilities", "GetMap", "GetFeatureInfo"],
        "WFS" => &["GetCapabilities", "DescribeFeatureType", "GetFeature"],
        "WMTS" => &["GetCapabilities", "GetTile"],
        "WCS" => &["GetCapabilities", "DescribeCoverage", "GetCoverage"],
        _ => &[],
    }
}

/// Compares XML by expanded names, sorted attributes, and normalized text.
///
/// # Errors
///
/// Returns an error when either input is not well-formed XML.
pub fn compare_xml(reference: &str, candidate: &str) -> Result<ComparisonReport> {
    let reference = Document::parse(reference).context("invalid reference XML")?;
    let candidate = Document::parse(candidate).context("invalid candidate XML")?;
    let left = canonical_node(reference.root_element());
    let right = canonical_node(candidate.root_element());
    let gml_coordinates_equal = || {
        canonical_node_with_gml_coordinate_mask(reference.root_element())
            == canonical_node_with_gml_coordinate_mask(candidate.root_element())
            && gml_coordinates(reference.root_element())
                .into_iter()
                .zip(gml_coordinates(candidate.root_element()))
                .all(|(left, right)| (left - right).abs() <= 1.000_01e-6)
            && gml_coordinates(reference.root_element()).len()
                == gml_coordinates(candidate.root_element()).len()
    };
    Ok(if left == right || gml_coordinates_equal() {
        ComparisonReport::equal("xml")
    } else {
        let left_shape = xml_shape(reference.root_element());
        let right_shape = xml_shape(candidate.root_element());
        let first_shape_difference = left_shape
            .iter()
            .zip(&right_shape)
            .position(|(left, right)| left != right)
            .map_or_else(
                || {
                    if left_shape.len() == right_shape.len() {
                        "canonical values differ after matching XML shape".to_owned()
                    } else {
                        "element cardinality differs".to_owned()
                    }
                },
                |index| format!("XML shape differs at preorder element {index}"),
            );
        let mut report = ComparisonReport::different("xml", vec![first_shape_difference]);
        report.metrics.insert(
            "reference_element_count".to_owned(),
            Value::from(u64::try_from(left_shape.len()).unwrap_or(u64::MAX)),
        );
        report.metrics.insert(
            "candidate_element_count".to_owned(),
            Value::from(u64::try_from(right_shape.len()).unwrap_or(u64::MAX)),
        );
        report
    })
}

#[derive(PartialEq, Eq)]
struct XmlShape {
    expanded_name: String,
    attribute_names: Vec<String>,
    child_elements: usize,
    has_text: bool,
}

fn xml_shape(root: Node<'_, '_>) -> Vec<XmlShape> {
    root.descendants()
        .filter(Node::is_element)
        .map(|node| {
            let mut attribute_names = node
                .attributes()
                .filter(|attribute| attribute.namespace() != Some("http://www.w3.org/2000/xmlns/"))
                .map(|attribute| {
                    format!(
                        "{}|{}",
                        attribute.namespace().unwrap_or(""),
                        attribute.name()
                    )
                })
                .collect::<Vec<_>>();
            attribute_names.sort_unstable();
            XmlShape {
                expanded_name: format!(
                    "{}|{}",
                    node.tag_name().namespace().unwrap_or(""),
                    node.tag_name().name()
                ),
                attribute_names,
                child_elements: node.children().filter(Node::is_element).count(),
                has_text: node.children().any(|child| {
                    child.is_text() && child.text().is_some_and(|text| !text.trim().is_empty())
                }),
            }
        })
        .collect()
}

fn canonical_node(node: Node<'_, '_>) -> String {
    canonical_node_with_options(node, false)
}

fn canonical_node_with_gml_coordinate_mask(node: Node<'_, '_>) -> String {
    canonical_node_with_options(node, true)
}

fn canonical_node_with_options(node: Node<'_, '_>, mask_gml_coordinates: bool) -> String {
    let mut output = String::new();
    if node.node_type() == NodeType::Element {
        let name = node.tag_name();
        let sort_schema_imports = name.name() == "schema"
            && node
                .children()
                .filter(Node::is_element)
                .all(|child| child.tag_name().name() == "import");
        let sort_wmts_layers = name.name() == "Contents"
            && name.namespace() == Some("http://www.opengis.net/wmts/1.0");
        output.push('<');
        output.push_str(name.namespace().unwrap_or(""));
        output.push('|');
        output.push_str(name.name());
        let mut attributes = node
            .attributes()
            .filter(|attribute| attribute.namespace() != Some("http://www.w3.org/2000/xmlns/"))
            .filter(|attribute| !(sort_schema_imports && attribute.name() == "targetNamespace"))
            .map(|attribute| {
                (
                    attribute.namespace().unwrap_or("").to_owned(),
                    attribute.name().to_owned(),
                    canonical_xml_attribute_value(node, attribute),
                )
            })
            .collect::<Vec<_>>();
        attributes.sort_unstable();
        for (namespace, name, value) in attributes {
            output.push('|');
            output.push_str(&namespace);
            output.push(':');
            output.push_str(&name);
            output.push('=');
            output.push_str(&value);
        }
        output.push('>');
        let mut element_children = Vec::new();
        let mut wmts_layers = Vec::new();
        let mut wmts_other_children = Vec::new();
        for child in node.children() {
            match child.node_type() {
                NodeType::Element if sort_schema_imports => {
                    element_children.push(canonical_node_with_options(child, mask_gml_coordinates));
                }
                NodeType::Element if sort_wmts_layers && child.tag_name().name() == "Layer" => {
                    wmts_layers.push(canonical_node_with_options(child, mask_gml_coordinates));
                }
                NodeType::Element if sort_wmts_layers => {
                    wmts_other_children
                        .push(canonical_node_with_options(child, mask_gml_coordinates));
                }
                NodeType::Element => {
                    output.push_str(&canonical_node_with_options(child, mask_gml_coordinates));
                }
                NodeType::Text => {
                    let normalized = if mask_gml_coordinates && is_gml_coordinate_element(node) {
                        "${GML_COORDINATES}".to_owned()
                    } else {
                        child
                            .text()
                            .unwrap_or("")
                            .split_whitespace()
                            .map(normalize_xml_token)
                            .collect::<Vec<_>>()
                            .join(" ")
                    };
                    if !normalized.is_empty() {
                        output.push_str(&normalized);
                    }
                }
                _ => {}
            }
        }
        if sort_schema_imports {
            element_children.sort_unstable();
            output.push_str(&element_children.concat());
        }
        if sort_wmts_layers {
            wmts_layers.sort_unstable();
            output.push_str(&wmts_layers.concat());
            output.push_str(&wmts_other_children.concat());
        }
        output.push_str("</>");
    }
    output
}

fn canonical_xml_attribute_value(
    node: Node<'_, '_>,
    attribute: roxmltree::Attribute<'_, '_>,
) -> String {
    match attribute.name() {
        "timeStamp" => "${TIMESTAMP}".to_owned(),
        "next" => normalize_xml_link(attribute.value()),
        "schemaLocation"
            if attribute.namespace() == Some("http://www.w3.org/2001/XMLSchema-instance") =>
        {
            "${SCHEMA_LOCATION}".to_owned()
        }
        "schemaLocation"
            if node.tag_name().namespace() == Some("http://www.w3.org/2001/XMLSchema")
                && node.tag_name().name() == "import" =>
        {
            normalize_xsd_import_location(attribute.value())
        }
        _ => attribute.value().to_owned(),
    }
}

fn is_gml_coordinate_element(node: Node<'_, '_>) -> bool {
    matches!(
        node.tag_name().namespace(),
        Some("http://www.opengis.net/gml" | "http://www.opengis.net/gml/3.2")
    ) && matches!(
        node.tag_name().name(),
        "pos" | "posList" | "coordinates" | "lowerCorner" | "upperCorner"
    )
}

fn gml_coordinates(root: Node<'_, '_>) -> Vec<f64> {
    root.descendants()
        .filter(Node::is_element)
        .filter(|node| is_gml_coordinate_element(*node))
        .flat_map(|node| {
            node.text()
                .unwrap_or("")
                .replace(',', " ")
                .split_whitespace()
                .filter_map(|token| token.parse::<f64>().ok())
                .collect::<Vec<_>>()
        })
        .collect()
}

fn normalize_xml_link(value: &str) -> String {
    let parsed = reqwest::Url::parse(value)
        .or_else(|_| reqwest::Url::parse("https://differential.invalid/")?.join(value));
    let Ok(parsed) = parsed else {
        return value.to_owned();
    };
    let endpoint = parsed
        .path_segments()
        .and_then(Iterator::last)
        .unwrap_or_default()
        .to_ascii_lowercase();
    let mut pairs = parsed
        .query_pairs()
        .map(|(key, value)| (key.to_ascii_uppercase(), value.into_owned()))
        .collect::<Vec<_>>();
    pairs.sort_unstable();
    format!("{endpoint}?{pairs:?}")
}

fn normalize_xsd_import_location(value: &str) -> String {
    let parsed = reqwest::Url::parse(value)
        .or_else(|_| reqwest::Url::parse("https://differential.invalid/")?.join(value));
    let Ok(parsed) = parsed else {
        return value.to_owned();
    };
    let path = parsed.path();
    let Some(schema_offset) = path.find("/schemas/") else {
        return value.to_owned();
    };
    let mut normalized = path[schema_offset..].to_owned();
    if let Some(query) = parsed.query() {
        normalized.push('?');
        normalized.push_str(query);
    }
    normalized
}

fn normalize_xml_token(token: &str) -> String {
    if let Ok(value) = token.parse::<i128>() {
        return value.to_string();
    }
    if let Ok(value) = token.parse::<u128>() {
        return value.to_string();
    }
    token
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
        .map_or_else(
            || token.to_owned(),
            |value| {
                if value == 0.0 {
                    "0".to_owned()
                } else {
                    value.to_string()
                }
            },
        )
}

/// Compares JSON recursively while allowing bounded numeric differences.
///
/// # Errors
///
/// Returns an error for malformed JSON or an invalid numeric tolerance.
pub fn compare_json(reference: &str, candidate: &str, tolerance: f64) -> Result<ComparisonReport> {
    if tolerance.is_sign_negative() || !tolerance.is_finite() {
        bail!("tolerance must be finite and non-negative");
    }
    let reference: Value = serde_json::from_str(reference).context("invalid reference JSON")?;
    let candidate: Value = serde_json::from_str(candidate).context("invalid candidate JSON")?;
    let mut differences = Vec::new();
    compare_json_value("$", &reference, &candidate, tolerance, &mut differences);
    Ok(if differences.is_empty() {
        ComparisonReport::equal("json")
    } else {
        ComparisonReport::different("json", differences)
    })
}

/// Compares `GeoJSON` after sorting features by stable identifiers.
///
/// Geometry coordinates use the supplied numeric tolerance while properties,
/// geometry types, feature identifiers, and collection structure remain exact.
///
/// # Errors
///
/// Returns an error for malformed `GeoJSON`, unsupported top-level values, or an invalid tolerance.
pub fn compare_geojson(
    reference: &str,
    candidate: &str,
    tolerance: f64,
) -> Result<ComparisonReport> {
    if tolerance.is_sign_negative() || !tolerance.is_finite() {
        bail!("tolerance must be finite and non-negative");
    }
    let mut left: Value = serde_json::from_str(reference).context("invalid reference GeoJSON")?;
    let mut right: Value = serde_json::from_str(candidate).context("invalid candidate GeoJSON")?;
    normalize_geojson(&mut left)?;
    normalize_geojson(&mut right)?;
    let mut differences = Vec::new();
    compare_json_value("$", &left, &right, tolerance, &mut differences);
    Ok(if differences.is_empty() {
        ComparisonReport::equal("geojson")
    } else {
        ComparisonReport::different("geojson", differences)
    })
}

fn normalize_geojson(value: &mut Value) -> Result<()> {
    let object = value
        .as_object_mut()
        .context("GeoJSON root must be an object")?;
    // WFS response timestamps are intentionally generated per request and are compared for
    // parseability by capture validation, not literal equality between sequential captures.
    object.remove("timeStamp");
    match object.get("type").and_then(Value::as_str) {
        Some("FeatureCollection") => {
            let features = object
                .get_mut("features")
                .and_then(Value::as_array_mut)
                .context("FeatureCollection must contain a features array")?;
            features.sort_by(stable_feature_order);
        }
        Some(
            "Feature" | "Point" | "MultiPoint" | "LineString" | "MultiLineString" | "Polygon"
            | "MultiPolygon" | "GeometryCollection",
        ) => {}
        _ => bail!("unsupported GeoJSON type"),
    }
    Ok(())
}

fn compare_json_value(
    path: &str,
    left: &Value,
    right: &Value,
    tolerance: f64,
    differences: &mut Vec<String>,
) {
    if differences.len() >= 100 {
        return;
    }
    match (left, right) {
        (Value::Number(a), Value::Number(b)) => match (a.as_f64(), b.as_f64()) {
            (Some(a), Some(b)) if (a - b).abs() <= tolerance => {}
            _ => differences.push(format!("{path}: numbers differ")),
        },
        (Value::Object(a), Value::Object(b)) => {
            let mut keys = a.keys().chain(b.keys()).collect::<Vec<_>>();
            keys.sort_unstable();
            keys.dedup();
            for key in keys {
                match (a.get(key), b.get(key)) {
                    (Some(a), Some(b)) => {
                        compare_json_value(&format!("{path}.{key}"), a, b, tolerance, differences);
                    }
                    _ => differences.push(format!("{path}.{key}: key missing")),
                }
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            if a.len() != b.len() {
                differences.push(format!("{path}: array lengths differ"));
            }
            for (index, (a, b)) in a.iter().zip(b).enumerate() {
                compare_json_value(&format!("{path}[{index}]"), a, b, tolerance, differences);
            }
        }
        _ if left == right => {}
        _ => differences.push(format!("{path}: values differ")),
    }
}

#[derive(Debug)]
struct DecodedGeoTiff {
    dimensions: (u32, u32),
    color_type: String,
    sample_type: &'static str,
    samples: Vec<f64>,
    pixel_scale: Option<Vec<f64>>,
    tiepoints: Option<Vec<f64>>,
    transformation: Option<Vec<f64>>,
    geo_keys: Option<Vec<u16>>,
}

/// Compares decoded `GeoTIFF` dimensions, sample type/values, and georeferencing tags without
/// depending on byte order, compression, strip layout, or metadata ordering.
///
/// # Errors
/// Returns an error for missing/oversized files, unsupported scalar sample types, malformed TIFF,
/// or an invalid numeric tolerance.
pub fn compare_geotiff(
    reference: &Path,
    candidate: &Path,
    numeric_tolerance: f64,
) -> Result<ComparisonReport> {
    if !numeric_tolerance.is_finite() || numeric_tolerance < 0.0 {
        bail!("invalid GeoTIFF numeric tolerance");
    }
    let reference = decode_geotiff(reference)?;
    let candidate = decode_geotiff(candidate)?;
    let mut differences = Vec::new();
    if reference.dimensions != candidate.dimensions {
        differences.push("raster dimensions differ".to_owned());
    }
    if reference.color_type != candidate.color_type {
        differences.push("raster color type differs".to_owned());
    }
    if reference.sample_type != candidate.sample_type {
        differences.push("raster sample type differs".to_owned());
    }
    if reference.samples.len() != candidate.samples.len() {
        differences.push("raster sample count differs".to_owned());
    }
    let (different_samples, max_sample_error) =
        numeric_difference(&reference.samples, &candidate.samples, numeric_tolerance);
    if different_samples > 0 {
        differences.push("raster sample values differ".to_owned());
    }
    let mut max_spatial_error = 0.0_f64;
    match (geotiff_affine(&reference), geotiff_affine(&candidate)) {
        (Some(left), Some(right)) => {
            let (count, error) = numeric_difference(&left, &right, numeric_tolerance);
            max_spatial_error = error;
            if count > 0 {
                differences.push("GeoTIFF affine transform differs".to_owned());
            }
        }
        (None, None) => {}
        _ => differences.push("GeoTIFF georeferencing is missing".to_owned()),
    }
    let reference_crs = geotiff_crs_code(reference.geo_keys.as_deref());
    let candidate_crs = geotiff_crs_code(candidate.geo_keys.as_deref());
    if reference_crs != candidate_crs || reference_crs.is_none() {
        differences.push("GeoTIFF CRS key differs or is unsupported".to_owned());
    }
    let mut metrics = serde_json::Map::new();
    metrics.insert("sample_count".into(), reference.samples.len().into());
    metrics.insert("different_samples".into(), different_samples.into());
    metrics.insert(
        "max_sample_absolute_error".into(),
        Value::from(max_sample_error),
    );
    metrics.insert(
        "max_spatial_absolute_error".into(),
        Value::from(max_spatial_error),
    );
    Ok(ComparisonReport {
        equal: differences.is_empty(),
        kind: "geotiff".into(),
        differences,
        metrics,
    })
}

fn geotiff_affine(value: &DecodedGeoTiff) -> Option<[f64; 6]> {
    if let Some(matrix) = value.transformation.as_deref()
        && matrix.len() >= 16
    {
        return Some([
            matrix[3], matrix[0], matrix[1], matrix[7], matrix[4], matrix[5],
        ]);
    }
    let scale = value.pixel_scale.as_deref()?;
    let tiepoint = value.tiepoints.as_deref()?;
    if scale.len() < 2 || tiepoint.len() < 6 {
        return None;
    }
    Some([
        tiepoint[3] - tiepoint[0] * scale[0],
        scale[0],
        0.0,
        tiepoint[4] + tiepoint[1] * scale[1],
        0.0,
        -scale[1],
    ])
}

fn geotiff_crs_code(keys: Option<&[u16]>) -> Option<(u16, u16)> {
    let keys = keys?;
    let count = usize::from(*keys.get(3)?);
    keys.get(4..)?
        .chunks_exact(4)
        .take(count)
        .find_map(|entry| {
            let key = entry[0];
            let inline = entry[1] == 0 && entry[2] == 1;
            (inline && matches!(key, 2048 | 3072)).then_some((key, entry[3]))
        })
}

fn decode_geotiff(path: &Path) -> Result<DecodedGeoTiff> {
    const MAX_TIFF_BYTES: u64 = 512 * 1024 * 1024;
    let metadata = std::fs::metadata(path).with_context(|| "read GeoTIFF metadata")?;
    if !metadata.is_file() || metadata.len() > MAX_TIFF_BYTES {
        bail!("GeoTIFF input is missing or exceeds the byte limit");
    }
    let mut decoder = tiff::decoder::Decoder::new(BufReader::new(File::open(path)?))
        .with_context(|| "decode GeoTIFF header")?
        .with_limits(tiff::decoder::Limits::default());
    let dimensions = decoder.dimensions()?;
    let color_type = format!("{:?}", decoder.colortype()?);
    let pixel_scale = decoder.get_tag_f64_vec(Tag::ModelPixelScaleTag).ok();
    let tiepoints = decoder.get_tag_f64_vec(Tag::ModelTiepointTag).ok();
    let transformation = decoder.get_tag_f64_vec(Tag::ModelTransformationTag).ok();
    let geo_keys = decoder.get_tag_u16_vec(Tag::GeoKeyDirectoryTag).ok();
    let (sample_type, samples) = match decoder.read_image()? {
        DecodingResult::U8(values) => ("u8", values.into_iter().map(f64::from).collect()),
        DecodingResult::U16(values) => ("u16", values.into_iter().map(f64::from).collect()),
        DecodingResult::U32(values) => ("u32", values.into_iter().map(f64::from).collect()),
        DecodingResult::I8(values) => ("i8", values.into_iter().map(f64::from).collect()),
        DecodingResult::I16(values) => ("i16", values.into_iter().map(f64::from).collect()),
        DecodingResult::I32(values) => ("i32", values.into_iter().map(f64::from).collect()),
        DecodingResult::F32(values) => ("f32", values.into_iter().map(f64::from).collect()),
        DecodingResult::F64(values) => ("f64", values),
        _ => bail!("GeoTIFF scalar sample type is unsupported"),
    };
    Ok(DecodedGeoTiff {
        dimensions,
        color_type,
        sample_type,
        samples,
        pixel_scale,
        tiepoints,
        transformation,
        geo_keys,
    })
}

fn numeric_difference(left: &[f64], right: &[f64], tolerance: f64) -> (usize, f64) {
    left.iter()
        .zip(right)
        .fold((0, 0.0_f64), |(count, maximum), (left, right)| {
            let error = (left - right).abs();
            (count + usize::from(error > tolerance), maximum.max(error))
        })
}

/// Acceptance thresholds for decoded RGBA image comparisons.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImageTolerance {
    pub max_changed_fraction: f64,
    pub max_mean_absolute_error: f64,
    pub min_ssim: f64,
}

impl Default for ImageTolerance {
    fn default() -> Self {
        Self {
            max_changed_fraction: 0.0,
            max_mean_absolute_error: 0.0,
            min_ssim: 1.0,
        }
    }
}

/// Compares images using the exact default policy.
///
/// # Errors
///
/// Returns an error when an image cannot be decoded.
pub fn compare_images(reference: &Path, candidate: &Path) -> Result<ComparisonReport> {
    compare_images_with_tolerance(reference, candidate, ImageTolerance::default())
}

/// Compares decoded RGBA pixels against an explicit, versioned tolerance policy.
///
/// # Errors
///
/// Returns an error for invalid policy values or undecodable images.
#[allow(clippy::cast_precision_loss)]
pub fn compare_images_with_tolerance(
    reference: &Path,
    candidate: &Path,
    tolerance: ImageTolerance,
) -> Result<ComparisonReport> {
    if !tolerance.max_changed_fraction.is_finite()
        || !(0.0..=1.0).contains(&tolerance.max_changed_fraction)
        || !tolerance.max_mean_absolute_error.is_finite()
        || tolerance.max_mean_absolute_error < 0.0
        || !tolerance.min_ssim.is_finite()
        || !(-1.0..=1.0).contains(&tolerance.min_ssim)
    {
        bail!("invalid image tolerance policy");
    }
    let left = ImageReader::open(reference)?
        .with_guessed_format()?
        .decode()?
        .to_rgba8();
    let right = ImageReader::open(candidate)?
        .with_guessed_format()?
        .decode()?
        .to_rgba8();
    if left.dimensions() != right.dimensions() {
        return Ok(ComparisonReport::different(
            "image",
            vec!["image dimensions differ".to_owned()],
        ));
    }
    let mut different_pixels = 0_u64;
    let mut absolute_error = 0_u64;
    for (a, b) in left.pixels().zip(right.pixels()) {
        if a != b {
            different_pixels += 1;
        }
        absolute_error +=
            a.0.iter()
                .zip(b.0)
                .map(|(x, y)| u64::from(x.abs_diff(y)))
                .sum::<u64>();
    }
    let pixels = u64::from(left.width()) * u64::from(left.height());
    let channels = pixels * 4;
    let changed_fraction = different_pixels as f64 / pixels.max(1) as f64;
    let mean_absolute_error = absolute_error as f64 / channels.max(1) as f64;
    let ssim = global_ssim(&left, &right);
    let accepted = changed_fraction <= tolerance.max_changed_fraction
        && mean_absolute_error <= tolerance.max_mean_absolute_error
        && ssim >= tolerance.min_ssim;
    let mut report = if accepted {
        ComparisonReport::equal("image")
    } else {
        ComparisonReport::different(
            "image",
            vec!["image metrics exceed configured tolerance".to_owned()],
        )
    };
    report
        .metrics
        .insert("different_pixels".to_owned(), different_pixels.into());
    report
        .metrics
        .insert("pixel_count".to_owned(), pixels.into());
    report.metrics.insert(
        "mean_absolute_error".to_owned(),
        Value::from(mean_absolute_error),
    );
    report
        .metrics
        .insert("changed_fraction".to_owned(), Value::from(changed_fraction));
    report.metrics.insert("ssim".to_owned(), Value::from(ssim));
    Ok(report)
}

#[allow(clippy::cast_precision_loss)] // Image statistics intentionally use f64 aggregates.
fn global_ssim(left: &RgbaImage, right: &RgbaImage) -> f64 {
    let luminance = |pixel: &image::Rgba<u8>| {
        0.2126 * f64::from(pixel[0]) + 0.7152 * f64::from(pixel[1]) + 0.0722 * f64::from(pixel[2])
    };
    let count = f64::from(left.width()) * f64::from(left.height());
    if count == 0.0 {
        return 1.0;
    }
    let mean_left = left.pixels().map(luminance).sum::<f64>() / count;
    let mean_right = right.pixels().map(luminance).sum::<f64>() / count;
    let divisor = (count - 1.0).max(1.0);
    let mut variance_left = 0.0;
    let mut variance_right = 0.0;
    let mut covariance = 0.0;
    for (left, right) in left.pixels().zip(right.pixels()) {
        let left_delta = luminance(left) - mean_left;
        let right_delta = luminance(right) - mean_right;
        variance_left += left_delta * left_delta;
        variance_right += right_delta * right_delta;
        covariance += left_delta * right_delta;
    }
    variance_left /= divisor;
    variance_right /= divisor;
    covariance /= divisor;
    let c1 = (0.01_f64 * 255.0).powi(2);
    let c2 = (0.03_f64 * 255.0).powi(2);
    ((2.0 * mean_left * mean_right + c1) * (2.0 * covariance + c2))
        / ((mean_left.powi(2) + mean_right.powi(2) + c1) * (variance_left + variance_right + c2))
}

/// Compares OGC exception code, locator, and stable message category.
///
/// # Errors
///
/// Returns an error when either document is malformed or contains no recognized exception element.
pub fn compare_ogc_exception(reference: &str, candidate: &str) -> Result<ComparisonReport> {
    let left = exception_signature(reference).context("invalid reference OGC exception")?;
    let right = exception_signature(candidate).context("invalid candidate OGC exception")?;
    let fields = [
        ("code", &left.0, &right.0),
        ("locator", &left.1, &right.1),
        ("message_category", &left.2, &right.2),
    ];
    let differences = fields
        .into_iter()
        .filter(|(_, left, right)| left != right)
        .map(|(field, _, _)| format!("{field} differs"))
        .collect::<Vec<_>>();
    Ok(if differences.is_empty() {
        ComparisonReport::equal("ogc-exception")
    } else {
        ComparisonReport::different("ogc-exception", differences)
    })
}

fn exception_signature(document: &str) -> Result<(String, String, String)> {
    let document = Document::parse(document)?;
    let exception = document
        .descendants()
        .find(|node| {
            node.is_element() && matches!(node.tag_name().name(), "Exception" | "ServiceException")
        })
        .context("exception element not found")?;
    let code = exception
        .attribute("exceptionCode")
        .or_else(|| exception.attribute("code"))
        .unwrap_or("")
        .to_owned();
    let locator = exception.attribute("locator").unwrap_or("").to_owned();
    let message = exception.text().unwrap_or("").to_ascii_lowercase();
    let category = [
        "missing",
        "invalid",
        "unsupported",
        "unknown",
        "denied",
        "timeout",
        "limit",
        "internal",
    ]
    .into_iter()
    .find(|keyword| message.contains(keyword))
    .unwrap_or("other")
    .to_owned();
    Ok((code, locator, category))
}

#[must_use]
pub fn render_markdown_report(title: &str, reports: &[ComparisonReport]) -> String {
    let mut output =
        format!("# {title}\n\n| Kind | Result | Differences | Metrics |\n|---|---|---|---|\n");
    for report in reports {
        let result = if report.equal { "PASS" } else { "FAIL" };
        let differences = if report.differences.is_empty() {
            "-".to_owned()
        } else {
            report.differences.join("; ")
        };
        let metrics = if report.metrics.is_empty() {
            "-".to_owned()
        } else {
            serde_json::to_string(&report.metrics).unwrap_or_else(|_| "unavailable".to_owned())
        };
        writeln!(
            output,
            "| {} | {result} | {} | {} |",
            escape_markdown(&report.kind),
            escape_markdown(&differences),
            escape_markdown(&metrics)
        )
        .expect("writing to String cannot fail");
    }
    output
}

fn escape_markdown(value: &str) -> String {
    value.replace('|', "\\|").replace('\n', " ")
}

/// Compares stable HTTP fixture metadata while ignoring capture-time metrics.
///
/// # Errors
///
/// Returns an error when either metadata document is malformed JSON.
pub fn compare_fixture_metadata(reference: &str, candidate: &str) -> Result<ComparisonReport> {
    let left: Value = serde_json::from_str(reference).context("invalid reference metadata")?;
    let right: Value = serde_json::from_str(candidate).context("invalid candidate metadata")?;
    let fields = ["status", "content_type", "body_kind"];
    let differences = fields
        .iter()
        .filter(|field| left.get(**field) != right.get(**field))
        .map(|field| format!("$.{field}: values differ"))
        .collect::<Vec<_>>();
    Ok(if differences.is_empty() {
        ComparisonReport::equal("metadata")
    } else {
        ComparisonReport::different("metadata", differences)
    })
}

pub fn stable_feature_order(left: &Value, right: &Value) -> Ordering {
    left.get("id")
        .and_then(Value::as_str)
        .cmp(&right.get("id").and_then(Value::as_str))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    #[test]
    fn capabilities_accept_reference_superset_with_exact_core_resources() {
        let reference = r#"<wfs:WFS_Capabilities xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:ows="http://www.opengis.net/ows/1.1" version="2.0.0"><ows:OperationsMetadata><ows:Operation name="Transaction"/><ows:Operation name="GetFeature"/><ows:Operation name="GetCapabilities"/><ows:Operation name="DescribeFeatureType"/></ows:OperationsMetadata><wfs:FeatureTypeList><wfs:FeatureType><wfs:Name>core:roads</wfs:Name></wfs:FeatureType><wfs:FeatureType><wfs:Name>core:lakes</wfs:Name></wfs:FeatureType></wfs:FeatureTypeList></wfs:WFS_Capabilities>"#;
        let candidate = r#"<wfs:WFS_Capabilities xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:ows="http://www.opengis.net/ows/1.1" version="2.0.0"><ows:OperationsMetadata><ows:Operation name="DescribeFeatureType"/><ows:Operation name="GetCapabilities"/><ows:Operation name="GetFeature"/></ows:OperationsMetadata><wfs:FeatureTypeList><wfs:FeatureType><wfs:Name>core:lakes</wfs:Name></wfs:FeatureType><wfs:FeatureType><wfs:Name>core:roads</wfs:Name></wfs:FeatureType></wfs:FeatureTypeList></wfs:WFS_Capabilities>"#;

        let report = compare_capabilities(reference, candidate).unwrap();
        assert!(report.equal);
        assert_eq!(report.kind, "capabilities");
        assert_eq!(report.metrics["service"], "WFS");
        assert_eq!(report.metrics["reference_operation_count"], 4);
        assert_eq!(report.metrics["candidate_operation_count"], 3);
        assert_eq!(report.metrics["candidate_resource_count"], 2);
    }

    #[test]
    fn capabilities_reject_missing_core_and_unmatched_advertisements() {
        let reference = r#"<wfs:WFS_Capabilities xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:ows="http://www.opengis.net/ows/1.1" version="2.0.0"><ows:OperationsMetadata><ows:Operation name="GetCapabilities"/><ows:Operation name="DescribeFeatureType"/><ows:Operation name="GetFeature"/></ows:OperationsMetadata><wfs:FeatureTypeList><wfs:FeatureType><wfs:Name>core:roads</wfs:Name></wfs:FeatureType></wfs:FeatureTypeList></wfs:WFS_Capabilities>"#;
        let candidate = r#"<wfs:WFS_Capabilities xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:ows="http://www.opengis.net/ows/1.1" version="2.0.0"><ows:OperationsMetadata><ows:Operation name="GetCapabilities"/><ows:Operation name="DescribeFeatureType"/><ows:Operation name="VendorWrite"/></ows:OperationsMetadata><wfs:FeatureTypeList><wfs:FeatureType><wfs:Name>core:buildings</wfs:Name></wfs:FeatureType></wfs:FeatureTypeList></wfs:WFS_Capabilities>"#;

        let report = compare_capabilities(reference, candidate).unwrap();
        assert!(!report.equal);
        assert!(
            report
                .differences
                .contains(&"candidate is missing required operation GetFeature".to_owned())
        );
        assert!(report.differences.contains(
            &"candidate advertises operation absent from reference: VendorWrite".to_owned()
        ));
        assert!(report.differences.contains(
            &"candidate is missing reference resource identifier: core:roads".to_owned()
        ));
        assert!(
            report.differences.contains(
                &"candidate advertises resource identifier absent from reference: core:buildings"
                    .to_owned()
            )
        );
    }

    #[test]
    fn capabilities_reject_different_negotiated_version_and_service() {
        let wms = r#"<WMS_Capabilities xmlns="http://www.opengis.net/wms" version="1.3.0"><Capability><Request><GetCapabilities/><GetMap/><GetFeatureInfo/></Request></Capability></WMS_Capabilities>"#;
        let old_wms = wms.replace("1.3.0", "1.1.1");
        let tile_capabilities = r#"<Capabilities xmlns="http://www.opengis.net/wmts/1.0" xmlns:ows="http://www.opengis.net/ows/1.1" version="1.0.0"><ows:OperationsMetadata><ows:Operation name="GetCapabilities"/><ows:Operation name="GetTile"/></ows:OperationsMetadata></Capabilities>"#;

        let version_report = compare_capabilities(wms, &old_wms).unwrap();
        assert!(!version_report.equal);
        assert_eq!(
            version_report.differences,
            ["negotiated capabilities version differs"]
        );
        let service_report = compare_capabilities(wms, tile_capabilities).unwrap();
        assert!(!service_report.equal);
        assert!(
            service_report
                .differences
                .contains(&"capabilities service differs".to_owned())
        );
    }

    #[test]
    fn capabilities_support_wcs_100_request_and_coverage_structure() {
        let reference = r#"<WCS_Capabilities xmlns="http://www.opengis.net/wcs" version="1.0.0"><Capability><Request><GetCapabilities/><DescribeCoverage/><GetCoverage/><VendorRead/></Request></Capability><ContentMetadata><CoverageOfferingBrief><name>core:elevation</name></CoverageOfferingBrief></ContentMetadata></WCS_Capabilities>"#;
        let candidate = r#"<WCS_Capabilities xmlns="http://www.opengis.net/wcs" version="1.0.0"><Capability><Request><GetCapabilities/><DescribeCoverage/><GetCoverage/></Request></Capability><ContentMetadata><CoverageOfferingBrief><name>core:elevation</name></CoverageOfferingBrief></ContentMetadata></WCS_Capabilities>"#;

        let report = compare_capabilities(reference, candidate).unwrap();
        assert!(report.equal);
        assert_eq!(report.metrics["service"], "WCS");
        assert_eq!(report.metrics["candidate_operation_count"], 3);
        assert_eq!(report.metrics["candidate_resource_count"], 1);
    }

    #[test]
    fn capabilities_support_wmts_100_operation_and_layer_structure() {
        let reference = r#"<Capabilities xmlns="http://www.opengis.net/wmts/1.0" xmlns:ows="http://www.opengis.net/ows/1.1" version="1.0.0"><ows:OperationsMetadata><ows:Operation name="GetCapabilities"/><ows:Operation name="GetTile"/><ows:Operation name="GetFeatureInfo"/></ows:OperationsMetadata><Contents><Layer><ows:Identifier>core:basemap</ows:Identifier></Layer></Contents></Capabilities>"#;
        let candidate = r#"<Capabilities xmlns="http://www.opengis.net/wmts/1.0" xmlns:ows="http://www.opengis.net/ows/1.1" version="1.0.0"><ows:OperationsMetadata><ows:Operation name="GetCapabilities"/><ows:Operation name="GetTile"/></ows:OperationsMetadata><Contents><Layer><ows:Identifier>core:basemap</ows:Identifier></Layer></Contents></Capabilities>"#;

        let report = compare_capabilities(reference, candidate).unwrap();
        assert!(report.equal);
        assert_eq!(report.metrics["service"], "WMTS");
        assert_eq!(report.metrics["candidate_operation_count"], 2);
        assert_eq!(report.metrics["candidate_resource_count"], 1);
    }

    #[test]
    fn xml_ignores_prefix_attribute_order_and_whitespace() {
        let a = r#"<a:r xmlns:a="urn:test" x="1" y="2"><a:v> one  two </a:v></a:r>"#;
        let b = r#"<b:r xmlns:b="urn:test" y="2" x="1"><b:v>one two</b:v></b:r>"#;
        assert!(compare_xml(a, b).unwrap().equal);
    }

    #[test]
    fn xml_ignores_unused_namespace_declarations_but_not_expanded_names() {
        let a = r#"<a:r xmlns:a="urn:test" xmlns:unused="urn:unused"><a:v/></a:r>"#;
        let b = r#"<b:r xmlns:b="urn:test"><b:v/></b:r>"#;
        assert!(compare_xml(a, b).unwrap().equal);
        assert!(
            !compare_xml(a, r#"<r xmlns="urn:other"><v/></r>"#)
                .unwrap()
                .equal
        );
    }

    #[test]
    fn xml_treats_wmts_contents_layer_order_as_nondeterministic() {
        let a = r#"<wmts:Contents xmlns:wmts="http://www.opengis.net/wmts/1.0"><wmts:Layer><wmts:Identifier>b</wmts:Identifier></wmts:Layer><wmts:Layer><wmts:Identifier>a</wmts:Identifier></wmts:Layer><wmts:TileMatrixSet><wmts:Identifier>grid</wmts:Identifier></wmts:TileMatrixSet></wmts:Contents>"#;
        let b = r#"<wmts:Contents xmlns:wmts="http://www.opengis.net/wmts/1.0"><wmts:Layer><wmts:Identifier>a</wmts:Identifier></wmts:Layer><wmts:Layer><wmts:Identifier>b</wmts:Identifier></wmts:Layer><wmts:TileMatrixSet><wmts:Identifier>grid</wmts:Identifier></wmts:TileMatrixSet></wmts:Contents>"#;
        assert!(compare_xml(a, b).unwrap().equal);
        let changed = b.replace(
            "<wmts:Identifier>b</wmts:Identifier>",
            "<wmts:Identifier>c</wmts:Identifier>",
        );
        assert!(!compare_xml(a, &changed).unwrap().equal);
    }

    #[test]
    fn xml_normalizes_timestamp_and_schema_location_values_but_not_presence() {
        let a = r#"<wfs:FeatureCollection xmlns:wfs="urn:wfs" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" timeStamp="2026-01-01T00:00:00Z" xsi:schemaLocation="urn:wfs https://reference.invalid/wfs.xsd"/>"#;
        let b = r#"<wfs:FeatureCollection xmlns:wfs="urn:wfs" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" timeStamp="2027-02-02T00:00:00Z" xsi:schemaLocation="urn:wfs https://candidate.invalid/wfs.xsd"/>"#;
        assert!(compare_xml(a, b).unwrap().equal);
        let missing =
            r#"<wfs:FeatureCollection xmlns:wfs="urn:wfs" timeStamp="2027-02-02T00:00:00Z"/>"#;
        assert!(!compare_xml(a, missing).unwrap().equal);
    }

    #[test]
    fn xml_normalizes_xsd_import_deployment_base_only() {
        let reference = r#"<xsd:schema xmlns:xsd="http://www.w3.org/2001/XMLSchema"><xsd:import namespace="http://www.opengis.net/gml/3.2" schemaLocation="https://reference.invalid/geoserver/schemas/gml/3.2.1/gml.xsd"/></xsd:schema>"#;
        let candidate = r#"<xsd:schema xmlns:xsd="http://www.w3.org/2001/XMLSchema"><xsd:import namespace="http://www.opengis.net/gml/3.2" schemaLocation="http://candidate.invalid/schemas/gml/3.2.1/gml.xsd"/></xsd:schema>"#;
        assert!(compare_xml(reference, candidate).unwrap().equal);

        let changed = candidate.replace("gml.xsd", "feature.xsd");
        assert!(!compare_xml(reference, &changed).unwrap().equal);
    }

    #[test]
    fn xml_normalizes_equivalent_numeric_lexical_forms_without_rounding_integers() {
        assert!(
            compare_xml("<n>1.0 -0.00 2e1</n>", "<n>1 0 20.0</n>")
                .unwrap()
                .equal
        );
        assert!(
            !compare_xml("<n>9007199254740993</n>", "<n>9007199254740992</n>")
                .unwrap()
                .equal
        );
    }

    #[test]
    fn xml_applies_tolerance_only_to_gml_coordinate_text() {
        let coordinate_a = r#"<gml:Point xmlns:gml="http://www.opengis.net/gml/3.2"><gml:pos>1.000000 2</gml:pos></gml:Point>"#;
        let coordinate_b = r#"<gml:Point xmlns:gml="http://www.opengis.net/gml/3.2"><gml:pos>1.000001 2</gml:pos></gml:Point>"#;
        assert!(compare_xml(coordinate_a, coordinate_b).unwrap().equal);

        let property_a = r#"<feature:value xmlns:feature="urn:test">1.000000</feature:value>"#;
        let property_b = r#"<feature:value xmlns:feature="urn:test">1.000001</feature:value>"#;
        assert!(!compare_xml(property_a, property_b).unwrap().equal);
    }

    #[test]
    fn xml_normalizes_link_authority_base_path_and_query_order_but_not_semantics() {
        let a = r#"<wfs:FeatureCollection xmlns:wfs="urn:wfs" next="http://reference.invalid/geoserver/wfs?SERVICE=WFS&amp;REQUEST=GetFeature"/>"#;
        let b = r#"<wfs:FeatureCollection xmlns:wfs="urn:wfs" next="https://candidate.invalid/wfs?REQUEST=GetFeature&amp;SERVICE=WFS"/>"#;
        assert!(compare_xml(a, b).unwrap().equal);
        let changed = r#"<wfs:FeatureCollection xmlns:wfs="urn:wfs" next="https://candidate.invalid/wfs?REQUEST=DescribeFeatureType&amp;SERVICE=WFS"/>"#;
        assert!(!compare_xml(a, changed).unwrap().equal);
    }

    #[test]
    fn xml_difference_reports_only_shape_position_and_element_counts() {
        let report = compare_xml("<a><b/></a>", "<a><c/><d/></a>").unwrap();
        assert!(!report.equal);
        assert_eq!(
            report.differences,
            ["XML shape differs at preorder element 0"]
        );
        assert_eq!(report.metrics["reference_element_count"], 2);
        assert_eq!(report.metrics["candidate_element_count"], 3);
    }

    #[test]
    fn json_uses_numeric_tolerance_and_ignores_key_order() {
        let report = compare_json(r#"{"a":1.0,"b":2}"#, r#"{"b":2,"a":1.0001}"#, 0.001).unwrap();
        assert!(report.equal);
    }

    #[test]
    fn metadata_ignores_variable_metrics_and_hashes() {
        let a = r#"{"status":200,"content_type":"text/xml","body_kind":"xml","variable_metrics":{"elapsed_ms":1}}"#;
        let b = r#"{"status":200,"content_type":"text/xml","body_kind":"xml","variable_metrics":{"elapsed_ms":999}}"#;
        assert!(compare_fixture_metadata(a, b).unwrap().equal);
    }

    #[test]
    fn image_comparison_reports_changed_pixels() {
        let directory = std::env::temp_dir().join(format!("compat-tests-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let reference = directory.join("reference.png");
        let candidate = directory.join("candidate.png");
        RgbaImage::from_pixel(2, 2, Rgba([0, 0, 0, 255]))
            .save(&reference)
            .unwrap();
        let mut changed = RgbaImage::from_pixel(2, 2, Rgba([0, 0, 0, 255]));
        changed.put_pixel(1, 1, Rgba([255, 0, 0, 255]));
        changed.save(&candidate).unwrap();
        let report = compare_images(&reference, &candidate).unwrap();
        assert!(!report.equal);
        assert_eq!(report.metrics["different_pixels"], 1);
        assert!(report.metrics["ssim"].as_f64().unwrap() < 1.0);
        let tolerant = compare_images_with_tolerance(
            &reference,
            &candidate,
            ImageTolerance {
                max_changed_fraction: 0.25,
                max_mean_absolute_error: 16.0,
                min_ssim: -1.0,
            },
        )
        .unwrap();
        assert!(tolerant.equal);
        assert!(
            compare_images_with_tolerance(
                &reference,
                &candidate,
                ImageTolerance {
                    max_changed_fraction: 2.0,
                    ..ImageTolerance::default()
                },
            )
            .is_err()
        );
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn geotiff_normalizes_scale_tiepoint_and_transformation_representations() {
        let base = DecodedGeoTiff {
            dimensions: (2, 1),
            color_type: "RGB(8)".into(),
            sample_type: "u8",
            samples: vec![1.0, 2.0],
            pixel_scale: None,
            tiepoints: None,
            transformation: None,
            geo_keys: None,
        };
        let scale = DecodedGeoTiff {
            pixel_scale: Some(vec![2.0, 3.0, 0.0]),
            tiepoints: Some(vec![0.0, 0.0, 0.0, 10.0, 20.0, 0.0]),
            ..base
        };
        assert_eq!(
            geotiff_affine(&scale),
            Some([10.0, 2.0, 0.0, 20.0, 0.0, -3.0])
        );
        let matrix = DecodedGeoTiff {
            transformation: Some(vec![
                2.0, 0.0, 0.0, 10.0, 0.0, -3.0, 0.0, 20.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
            ]),
            ..scale
        };
        assert_eq!(
            geotiff_affine(&matrix),
            Some([10.0, 2.0, 0.0, 20.0, 0.0, -3.0])
        );
        let keys = [1, 1, 0, 2, 1024, 0, 1, 2, 2048, 0, 1, 4326];
        assert_eq!(geotiff_crs_code(Some(&keys)), Some((2048, 4326)));
    }

    #[test]
    fn geojson_sorts_features_and_applies_coordinate_tolerance() {
        let left = r#"{"type":"FeatureCollection","timeStamp":"2026-01-01T00:00:00Z","features":[{"type":"Feature","id":"b","properties":{},"geometry":{"type":"Point","coordinates":[1.0,2.0]}},{"type":"Feature","id":"a","properties":{},"geometry":null}]}"#;
        let right = r#"{"type":"FeatureCollection","timeStamp":"2026-01-02T00:00:00Z","features":[{"type":"Feature","id":"a","properties":{},"geometry":null},{"type":"Feature","id":"b","properties":{},"geometry":{"type":"Point","coordinates":[1.0001,2.0]}}]}"#;
        assert!(compare_geojson(left, right, 0.001).unwrap().equal);
    }

    #[test]
    fn ogc_exception_compares_code_locator_and_message_category() {
        let left = r#"<ows:ExceptionReport xmlns:ows="urn:ows"><ows:Exception exceptionCode="InvalidParameterValue" locator="layers"><ows:ExceptionText>Invalid layer value</ows:ExceptionText></ows:Exception></ows:ExceptionReport>"#;
        let right = r#"<x:ExceptionReport xmlns:x="urn:ows"><x:Exception locator="layers" exceptionCode="InvalidParameterValue"><x:ExceptionText>Invalid parameter</x:ExceptionText></x:Exception></x:ExceptionReport>"#;
        assert!(compare_ogc_exception(left, right).unwrap().equal);
    }

    #[test]
    fn markdown_report_contains_pass_and_failure_rows() {
        let reports = [
            ComparisonReport::equal("xml"),
            ComparisonReport::different("json", vec!["$.a differs".to_owned()]),
        ];
        let markdown = render_markdown_report("Diff", &reports);
        assert!(markdown.contains("| xml | PASS |"));
        assert!(markdown.contains("| json | FAIL |"));
    }

    fn rollout_row() -> RolloutObservation {
        RolloutObservation {
            scope: ObservationScope::SafeRead,
            compatibility: CompatibilityOutcome::Equal,
            candidate: CandidateOutcome::Success,
            security: SecurityOutcome::Preserved,
        }
    }

    #[test]
    fn rollout_gate_holds_advances_and_rolls_back_fail_closed() {
        let policy = RolloutPolicy {
            minimum_samples: 2,
            maximum_mismatch_basis_points: 2_500,
            maximum_candidate_error_basis_points: 0,
        };
        assert_eq!(
            evaluate_rollout(RolloutStage::Shadow, &policy, &[rollout_row()])
                .unwrap()
                .action,
            RolloutAction::Hold
        );
        assert_eq!(
            evaluate_rollout(
                RolloutStage::Shadow,
                &policy,
                &[rollout_row(), rollout_row()]
            )
            .unwrap()
            .action,
            RolloutAction::Advance
        );
        let mut error = rollout_row();
        error.candidate = CandidateOutcome::Error;
        assert_eq!(
            evaluate_rollout(RolloutStage::Canary, &policy, &[rollout_row(), error])
                .unwrap()
                .reason,
            "candidate-error-threshold"
        );
        let mut unsafe_row = rollout_row();
        unsafe_row.scope = ObservationScope::Unsafe;
        assert_eq!(
            evaluate_rollout(RolloutStage::Shadow, &policy, &[unsafe_row])
                .unwrap()
                .action,
            RolloutAction::Rollback
        );
    }

    #[test]
    fn rollout_gate_rejects_invalid_policy_and_holds_full_stage() {
        let invalid = RolloutPolicy {
            minimum_samples: 0,
            maximum_mismatch_basis_points: 10_001,
            maximum_candidate_error_basis_points: 0,
        };
        assert!(evaluate_rollout(RolloutStage::Shadow, &invalid, &[]).is_err());
        let valid = RolloutPolicy {
            minimum_samples: 1,
            maximum_mismatch_basis_points: 0,
            maximum_candidate_error_basis_points: 0,
        };
        assert_eq!(
            evaluate_rollout(RolloutStage::Full, &valid, &[rollout_row()])
                .unwrap()
                .reason,
            "full-stage-stable"
        );
    }

    fn release_policy() -> ReleaseEvidencePolicy {
        ReleaseEvidencePolicy {
            minimum_requests: 4,
            minimum_duration_seconds: 60,
            minimum_workload_count: 4,
            maximum_candidate_process_starts: 1,
            maximum_error_basis_points: 0,
            maximum_p95_latency_microseconds: 200,
            maximum_p99_latency_microseconds: 300,
            maximum_p95_latency_regression_basis_points: 3_000,
            maximum_p99_latency_regression_basis_points: 3_000,
            maximum_p95_ttfb_microseconds: 100,
            maximum_p99_ttfb_microseconds: 150,
            maximum_p95_ttfb_regression_basis_points: 3_000,
            maximum_p99_ttfb_regression_basis_points: 3_000,
            minimum_candidate_request_throughput_basis_points: 9_000,
            minimum_candidate_byte_throughput_basis_points: 9_000,
            maximum_peak_rss_bytes: 13_000,
            maximum_peak_rss_regression_basis_points: 2_000,
            maximum_rss_growth_bytes: 1_024,
            maximum_candidate_cpu_utilization_basis_points: 2_000,
            maximum_cpu_utilization_regression_basis_points: 1_000,
            maximum_candidate_startup_microseconds: 1_300_000,
            maximum_startup_regression_basis_points: 2_000,
            maximum_p95_reload_microseconds: 200,
            maximum_p99_reload_microseconds: 300,
            maximum_p95_reload_regression_basis_points: 3_000,
            maximum_p99_reload_regression_basis_points: 3_000,
            maximum_p95_database_query_microseconds: 200,
            maximum_p99_database_query_microseconds: 300,
            maximum_p95_database_query_regression_basis_points: 3_000,
            maximum_p99_database_query_regression_basis_points: 3_000,
            maximum_candidate_peak_database_connections: 20,
            maximum_peak_database_connection_regression_basis_points: 2_000,
            minimum_candidate_filter_pushdown_basis_points: 7_000,
            maximum_filter_pushdown_loss_basis_points: 500,
            maximum_p95_cache_hit_microseconds: 100,
            maximum_p99_cache_hit_microseconds: 150,
            maximum_p95_cache_hit_regression_basis_points: 3_000,
            maximum_p99_cache_hit_regression_basis_points: 3_000,
            maximum_p95_cache_miss_microseconds: 200,
            maximum_p99_cache_miss_microseconds: 300,
            maximum_p95_cache_miss_regression_basis_points: 3_000,
            maximum_p99_cache_miss_regression_basis_points: 3_000,
            maximum_cache_error_basis_points: 0,
            maximum_cache_write_error_basis_points: 0,
            minimum_candidate_cache_hit_basis_points: 7_500,
            maximum_cache_hit_loss_basis_points: 0,
            maximum_candidate_cache_eviction_basis_points: 5_000,
            maximum_cache_eviction_increase_basis_points: 1_000,
            maximum_candidate_cache_occupancy_bytes: 1_300,
            maximum_cache_occupancy_regression_basis_points: 2_000,
            required_fault_scenarios: vec!["process-restart".to_owned()],
            maximum_recovery_milliseconds: 5_000,
        }
    }

    fn release_evidence() -> ReleaseEvidence {
        ReleaseEvidence {
            provenance: EvidenceProvenance {
                source_revision: "a".repeat(40),
                toolchain: "rust-1.92.0".to_owned(),
                candidate_image_digest: format!("sha256:{}", "b".repeat(64)),
                fixture_manifest_revision: "c".repeat(64),
                policy_revision: "release-policy-v1".to_owned(),
                sbom_digest: format!("sha256:{}", "d".repeat(64)),
                hosted_build_attestation_digest: format!("sha256:{}", "e".repeat(64)),
                measurement_environment_digest: format!("sha256:{}", "f".repeat(64)),
                distributed_run_manifest_digest: format!("sha256:{}", "1".repeat(64)),
                independent_node_count: 2,
            },
            duration_seconds: 60,
            candidate_process_starts: 1,
            workloads: ["wms", "wfs", "wmts", "wcs"]
                .map(|id| WorkloadEvidence {
                    id: id.to_owned(),
                    reference_request_count: 1,
                    reference_error_count: 0,
                    candidate_request_count: 1,
                    candidate_error_count: 0,
                })
                .to_vec(),
            reference_latency_microseconds: vec![100, 100, 100, 100],
            reference_ttfb_microseconds: vec![50, 50, 50, 50],
            reference_error_count: 0,
            reference_sample_duration_microseconds: 1_000_000,
            reference_response_bytes: 4_000,
            reference_cpu_time_microseconds: 100_000,
            reference_logical_processors: 1,
            latency_microseconds: vec![100, 110, 120, 130],
            ttfb_microseconds: vec![50, 55, 60, 65],
            error_count: 0,
            candidate_sample_duration_microseconds: 1_100_000,
            candidate_response_bytes: 4_000,
            candidate_cpu_time_microseconds: 110_000,
            candidate_logical_processors: 1,
            reference_startup_microseconds: 1_000_000,
            candidate_startup_microseconds: 1_200_000,
            reference_reload_microseconds: vec![100, 100, 100, 100],
            candidate_reload_microseconds: vec![100, 110, 120, 130],
            reference_database_query_microseconds: vec![100, 100, 100, 100],
            candidate_database_query_microseconds: vec![100, 110, 120, 130],
            reference_peak_database_connections: 10,
            candidate_peak_database_connections: 12,
            reference_eligible_filter_count: 10,
            reference_pushed_filter_count: 8,
            candidate_eligible_filter_count: 10,
            candidate_pushed_filter_count: 8,
            reference_cache_hit_microseconds: vec![50, 50, 50],
            candidate_cache_hit_microseconds: vec![50, 55, 60],
            reference_cache_miss_microseconds: vec![100],
            candidate_cache_miss_microseconds: vec![120],
            reference_cache_lookup_count: 4,
            reference_cache_hit_count: 3,
            reference_cache_miss_count: 1,
            reference_cache_error_count: 0,
            reference_cache_write_count: 2,
            reference_cache_write_error_count: 0,
            reference_cache_eviction_count: 0,
            reference_peak_cache_occupancy_bytes: 1_000,
            candidate_cache_lookup_count: 4,
            candidate_cache_hit_count: 3,
            candidate_cache_miss_count: 1,
            candidate_cache_error_count: 0,
            candidate_cache_write_count: 2,
            candidate_cache_write_error_count: 0,
            candidate_cache_eviction_count: 0,
            candidate_peak_cache_occupancy_bytes: 1_200,
            reference_rss_start_bytes: 10_000,
            reference_rss_end_bytes: 10_256,
            reference_peak_rss_bytes: 10_500,
            rss_start_bytes: 10_000,
            rss_end_bytes: 10_512,
            peak_rss_bytes: 12_600,
            faults: vec![FaultEvidence {
                id: "process-restart".to_owned(),
                recovered: true,
                recovery_milliseconds: 1_000,
                readiness_restored: true,
                integrity_preserved: true,
            }],
        }
    }

    fn acceptance_binding() -> AcceptanceEvidenceBinding {
        let provenance = release_evidence().provenance;
        AcceptanceEvidenceBinding {
            hosted_build: BoundEvidenceManifest {
                source_revision: provenance.source_revision.clone(),
                candidate_image_digest: provenance.candidate_image_digest.clone(),
                evidence_digest: provenance.hosted_build_attestation_digest.clone(),
            },
            measurement_environment: BoundEvidenceManifest {
                source_revision: provenance.source_revision.clone(),
                candidate_image_digest: provenance.candidate_image_digest.clone(),
                evidence_digest: provenance.measurement_environment_digest.clone(),
            },
            distributed_run: DistributedEvidenceManifest {
                source_revision: provenance.source_revision.clone(),
                candidate_image_digest: provenance.candidate_image_digest.clone(),
                evidence_digest: provenance.distributed_run_manifest_digest.clone(),
                nodes: vec![
                    DistributedNodeEvidence {
                        node_id: "node-a".to_owned(),
                        environment_digest: format!("sha256:{}", "2".repeat(64)),
                    },
                    DistributedNodeEvidence {
                        node_id: "node-b".to_owned(),
                        environment_digest: format!("sha256:{}", "3".repeat(64)),
                    },
                ],
            },
            provenance,
        }
    }

    #[test]
    fn acceptance_binding_requires_exact_source_image_manifests_and_independent_nodes() {
        let report = validate_acceptance_evidence_binding(&acceptance_binding()).unwrap();
        assert!(report.binding_validated);
        assert_eq!(report.independent_node_count, 2);

        let mut binding = acceptance_binding();
        binding.hosted_build.source_revision = "4".repeat(40);
        assert!(validate_acceptance_evidence_binding(&binding).is_err());

        binding = acceptance_binding();
        binding.measurement_environment.candidate_image_digest =
            format!("sha256:{}", "5".repeat(64));
        assert!(validate_acceptance_evidence_binding(&binding).is_err());

        binding = acceptance_binding();
        binding.distributed_run.evidence_digest = format!("sha256:{}", "6".repeat(64));
        assert!(validate_acceptance_evidence_binding(&binding).is_err());

        binding = acceptance_binding();
        binding.distributed_run.nodes.pop();
        assert!(validate_acceptance_evidence_binding(&binding).is_err());

        binding = acceptance_binding();
        binding.distributed_run.nodes[1].node_id = "node-a".to_owned();
        assert!(validate_acceptance_evidence_binding(&binding).is_err());

        binding = acceptance_binding();
        binding.distributed_run.nodes[1].environment_digest =
            binding.distributed_run.nodes[0].environment_digest.clone();
        assert!(validate_acceptance_evidence_binding(&binding).is_err());
    }

    fn final_acceptance_bundle() -> FinalAcceptanceBundle {
        let release_evidence = release_evidence();
        let source_revision = release_evidence.provenance.source_revision.clone();
        let candidate_image_digest = release_evidence.provenance.candidate_image_digest.clone();
        FinalAcceptanceBundle {
            binding: acceptance_binding(),
            acceptance_binding_digest: format!("sha256:{}", "9".repeat(64)),
            component_evidence_policy_digest: format!("sha256:{}", "c".repeat(64)),
            release_policy_digest: format!("sha256:{}", "a".repeat(64)),
            release_policy: release_policy(),
            release_evidence_digest: format!("sha256:{}", "b".repeat(64)),
            component_gates: REQUIRED_FINAL_COMPONENT_GATES
                .iter()
                .enumerate()
                .map(|(index, id)| ComponentGateEvidence {
                    id: (*id).to_owned(),
                    decision: ReleaseGateDecision::Pass,
                    source_revision: source_revision.clone(),
                    candidate_image_digest: candidate_image_digest.clone(),
                    evidence_digest: format!("sha256:{:064x}", index + 0x100),
                    signature_digest: format!("sha256:{:064x}", index + 0x200),
                    signature_verification_digest: format!("sha256:{:064x}", index + 0x300),
                    verifier_id: "component-verifier-v1".to_owned(),
                    verifier_binary_digest: format!("sha256:{}", "6".repeat(64)),
                    verification_policy_digest: format!("sha256:{}", "7".repeat(64)),
                    trust_root_digest: format!("sha256:{}", "8".repeat(64)),
                })
                .collect(),
            release_evidence,
        }
    }

    #[test]
    fn final_acceptance_requires_every_bound_passing_component() {
        let report = evaluate_final_acceptance(&final_acceptance_bundle()).unwrap();
        assert_eq!(report.decision, ReleaseGateDecision::Pass);
        assert_eq!(report.required_component_count, 9);
        assert_eq!(report.passed_component_count, 9);

        let mut bundle = final_acceptance_bundle();
        bundle.component_gates.pop();
        let report = evaluate_final_acceptance(&bundle).unwrap();
        assert_eq!(report.decision, ReleaseGateDecision::Hold);
        assert_eq!(report.reason, "required-components-incomplete");

        bundle = final_acceptance_bundle();
        bundle.component_gates[0].decision = ReleaseGateDecision::Hold;
        let report = evaluate_final_acceptance(&bundle).unwrap();
        assert_eq!(report.decision, ReleaseGateDecision::Hold);
        assert_eq!(report.reason, "required-component-hold");

        bundle.component_gates[0].decision = ReleaseGateDecision::Fail;
        bundle.component_gates.pop();
        let report = evaluate_final_acceptance(&bundle).unwrap();
        assert_eq!(report.decision, ReleaseGateDecision::Fail);
        assert_eq!(report.reason, "required-gate-failed");

        bundle = final_acceptance_bundle();
        bundle.release_policy.minimum_requests = 5;
        let report = evaluate_final_acceptance(&bundle).unwrap();
        assert_eq!(report.decision, ReleaseGateDecision::Hold);
        assert_eq!(report.reason, "release-evidence-incomplete");
    }

    #[test]
    fn final_acceptance_rejects_spliced_or_duplicate_component_evidence() {
        let mut bundle = final_acceptance_bundle();
        bundle.component_gates[0].source_revision = "7".repeat(40);
        assert!(evaluate_final_acceptance(&bundle).is_err());

        bundle = final_acceptance_bundle();
        bundle.component_gates[1].id = bundle.component_gates[0].id.clone();
        assert!(evaluate_final_acceptance(&bundle).is_err());

        bundle = final_acceptance_bundle();
        bundle.component_gates[1].evidence_digest =
            bundle.component_gates[0].evidence_digest.clone();
        assert!(evaluate_final_acceptance(&bundle).is_err());

        bundle = final_acceptance_bundle();
        bundle.component_gates[1].signature_digest =
            bundle.component_gates[0].signature_digest.clone();
        assert!(evaluate_final_acceptance(&bundle).is_err());

        bundle = final_acceptance_bundle();
        bundle.component_gates[1].signature_verification_digest =
            bundle.component_gates[0].evidence_digest.clone();
        assert!(evaluate_final_acceptance(&bundle).is_err());

        bundle = final_acceptance_bundle();
        bundle.release_evidence.provenance.policy_revision = "other-policy".to_owned();
        assert!(evaluate_final_acceptance(&bundle).is_err());

        bundle = final_acceptance_bundle();
        bundle.acceptance_binding_digest = "sha256:invalid".to_owned();
        assert!(evaluate_final_acceptance(&bundle).is_err());

        bundle = final_acceptance_bundle();
        bundle.component_evidence_policy_digest = "sha256:invalid".to_owned();
        assert!(evaluate_final_acceptance(&bundle).is_err());

        bundle = final_acceptance_bundle();
        bundle.release_policy_digest = "sha256:invalid".to_owned();
        assert!(evaluate_final_acceptance(&bundle).is_err());

        bundle = final_acceptance_bundle();
        bundle.release_evidence_digest = "sha256:invalid".to_owned();
        assert!(evaluate_final_acceptance(&bundle).is_err());

        bundle = final_acceptance_bundle();
        bundle.component_gates[0].verifier_id = "https://verifier.invalid".to_owned();
        assert!(evaluate_final_acceptance(&bundle).is_err());

        bundle = final_acceptance_bundle();
        bundle.component_gates[0].trust_root_digest = "sha256:invalid".to_owned();
        assert!(evaluate_final_acceptance(&bundle).is_err());
    }

    #[test]
    fn release_evidence_gate_passes_and_computes_percentiles() {
        let report = evaluate_release_evidence(&release_policy(), &release_evidence()).unwrap();
        assert_eq!(report.schema_version, 3);
        assert!(report.provenance_validated);
        assert_eq!(report.decision, ReleaseGateDecision::Pass);
        assert_eq!(report.p95_latency_microseconds, 130);
        assert_eq!(report.p99_latency_microseconds, 130);
        assert_eq!(report.reference_p95_latency_microseconds, 100);
        assert_eq!(report.reference_p99_latency_microseconds, 100);
        assert_eq!(report.p95_latency_regression_basis_points, 3_000);
        assert_eq!(report.p99_latency_regression_basis_points, 3_000);
        assert_eq!(report.reference_p95_ttfb_microseconds, 50);
        assert_eq!(report.p95_ttfb_microseconds, 65);
        assert_eq!(report.p95_ttfb_regression_basis_points, 3_000);
        assert_eq!(report.candidate_request_throughput_basis_points, 9_090);
        assert_eq!(report.candidate_byte_throughput_basis_points, 9_090);
        assert_eq!(report.reference_rss_growth_bytes, 256);
        assert_eq!(report.rss_growth_bytes, 512);
        assert_eq!(report.reference_peak_rss_bytes, 10_500);
        assert_eq!(report.peak_rss_bytes, 12_600);
        assert_eq!(report.peak_rss_regression_basis_points, 2_000);
        assert_eq!(report.reference_cpu_utilization_basis_points, 1_000);
        assert_eq!(report.candidate_cpu_utilization_basis_points, 1_000);
        assert_eq!(report.cpu_utilization_regression_basis_points, 0);
        assert_eq!(report.startup_regression_basis_points, 2_000);
        assert_eq!(report.reference_p95_reload_microseconds, 100);
        assert_eq!(report.candidate_p95_reload_microseconds, 130);
        assert_eq!(report.p95_reload_regression_basis_points, 3_000);
        assert_eq!(report.reference_p95_database_query_microseconds, 100);
        assert_eq!(report.candidate_p95_database_query_microseconds, 130);
        assert_eq!(report.p95_database_query_regression_basis_points, 3_000);
        assert_eq!(
            report.peak_database_connection_regression_basis_points,
            2_000
        );
        assert_eq!(report.reference_filter_pushdown_basis_points, 8_000);
        assert_eq!(report.candidate_filter_pushdown_basis_points, 8_000);
        assert_eq!(report.filter_pushdown_loss_basis_points, 0);
        assert_eq!(report.candidate_p95_cache_hit_microseconds, 60);
        assert_eq!(report.p95_cache_hit_regression_basis_points, 2_000);
        assert_eq!(report.candidate_p95_cache_miss_microseconds, 120);
        assert_eq!(report.p95_cache_miss_regression_basis_points, 2_000);
        assert_eq!(report.candidate_cache_hit_basis_points, 7_500);
        assert_eq!(report.candidate_cache_write_error_basis_points, 0);
        assert_eq!(report.candidate_cache_eviction_basis_points, 0);
        assert_eq!(report.cache_occupancy_regression_basis_points, 2_000);
        assert_eq!(report.workload_count, 4);
        assert_eq!(report.candidate_process_starts, 1);
    }

    #[test]
    fn release_evidence_gate_holds_incomplete_runs() {
        let mut evidence = release_evidence();
        evidence.latency_microseconds.truncate(3);
        evidence.reference_latency_microseconds.truncate(3);
        evidence.ttfb_microseconds.truncate(3);
        evidence.reference_ttfb_microseconds.truncate(3);
        evidence.workloads.truncate(3);
        assert_eq!(
            evaluate_release_evidence(&release_policy(), &evidence)
                .unwrap()
                .reason,
            "minimum-requests-not-reached"
        );
        evidence.latency_microseconds.push(130);
        evidence.reference_latency_microseconds.push(100);
        evidence.ttfb_microseconds.push(65);
        evidence.reference_ttfb_microseconds.push(50);
        evidence.workloads = vec![
            WorkloadEvidence {
                id: "wms".to_owned(),
                reference_request_count: 2,
                reference_error_count: 0,
                candidate_request_count: 2,
                candidate_error_count: 0,
            },
            WorkloadEvidence {
                id: "wfs".to_owned(),
                reference_request_count: 1,
                reference_error_count: 0,
                candidate_request_count: 1,
                candidate_error_count: 0,
            },
            WorkloadEvidence {
                id: "wcs".to_owned(),
                reference_request_count: 1,
                reference_error_count: 0,
                candidate_request_count: 1,
                candidate_error_count: 0,
            },
        ];
        assert_eq!(
            evaluate_release_evidence(&release_policy(), &evidence)
                .unwrap()
                .reason,
            "minimum-workloads-not-reached"
        );
        evidence = release_evidence();
        evidence.faults.clear();
        assert_eq!(
            evaluate_release_evidence(&release_policy(), &evidence)
                .unwrap()
                .reason,
            "required-fault-scenarios-not-observed"
        );
    }

    #[test]
    fn release_evidence_gate_fails_regressions_before_completeness() {
        let mut evidence = release_evidence();
        evidence.latency_microseconds = vec![500];
        evidence.reference_latency_microseconds = vec![100];
        evidence.ttfb_microseconds = vec![50];
        evidence.reference_ttfb_microseconds = vec![50];
        evidence.workloads = vec![WorkloadEvidence {
            id: "wms".to_owned(),
            reference_request_count: 1,
            reference_error_count: 0,
            candidate_request_count: 1,
            candidate_error_count: 0,
        }];
        assert_eq!(
            evaluate_release_evidence(&release_policy(), &evidence)
                .unwrap()
                .reason,
            "latency-threshold"
        );
        evidence = release_evidence();
        evidence.latency_microseconds = vec![100, 100, 100, 131];
        assert_eq!(
            evaluate_release_evidence(&release_policy(), &evidence)
                .unwrap()
                .reason,
            "latency-regression-threshold"
        );
        evidence = release_evidence();
        evidence.ttfb_microseconds = vec![50, 50, 50, 66];
        assert_eq!(
            evaluate_release_evidence(&release_policy(), &evidence)
                .unwrap()
                .reason,
            "ttfb-regression-threshold"
        );
        evidence = release_evidence();
        evidence.candidate_sample_duration_microseconds = 1_200_000;
        assert_eq!(
            evaluate_release_evidence(&release_policy(), &evidence)
                .unwrap()
                .reason,
            "throughput-regression-threshold"
        );
        evidence = release_evidence();
        evidence.peak_rss_bytes = 13_001;
        assert_eq!(
            evaluate_release_evidence(&release_policy(), &evidence)
                .unwrap()
                .reason,
            "peak-rss-threshold"
        );
        evidence = release_evidence();
        evidence.peak_rss_bytes = 12_602;
        assert_eq!(
            evaluate_release_evidence(&release_policy(), &evidence)
                .unwrap()
                .reason,
            "peak-rss-regression-threshold"
        );
        evidence = release_evidence();
        evidence.candidate_cpu_time_microseconds = 220_110;
        assert_eq!(
            evaluate_release_evidence(&release_policy(), &evidence)
                .unwrap()
                .reason,
            "cpu-utilization-threshold"
        );
        evidence = release_evidence();
        evidence.candidate_cpu_time_microseconds = 121_200;
        assert_eq!(
            evaluate_release_evidence(&release_policy(), &evidence)
                .unwrap()
                .reason,
            "cpu-utilization-regression-threshold"
        );
        evidence = release_evidence();
        evidence.candidate_process_starts = 2;
        assert_eq!(
            evaluate_release_evidence(&release_policy(), &evidence)
                .unwrap()
                .reason,
            "candidate-process-restart-threshold"
        );
        evidence = release_evidence();
        evidence.faults[0].integrity_preserved = false;
        assert_eq!(
            evaluate_release_evidence(&release_policy(), &evidence)
                .unwrap()
                .reason,
            "fault-recovery-regression"
        );
    }

    #[test]
    fn release_evidence_gate_fails_lifecycle_regressions() {
        for (evidence, expected) in [
            {
                let mut evidence = release_evidence();
                evidence.candidate_startup_microseconds = 1_300_001;
                (evidence, "startup-threshold")
            },
            {
                let mut evidence = release_evidence();
                evidence.candidate_startup_microseconds = 1_200_100;
                (evidence, "startup-regression-threshold")
            },
            {
                let mut evidence = release_evidence();
                evidence.candidate_reload_microseconds = vec![100, 100, 100, 301];
                (evidence, "reload-threshold")
            },
            {
                let mut evidence = release_evidence();
                evidence.candidate_reload_microseconds = vec![100, 100, 100, 131];
                (evidence, "reload-regression-threshold")
            },
        ] {
            assert_eq!(
                evaluate_release_evidence(&release_policy(), &evidence)
                    .unwrap()
                    .reason,
                expected
            );
        }
    }

    #[test]
    fn release_evidence_gate_fails_database_regressions() {
        for (evidence, expected) in [
            {
                let mut evidence = release_evidence();
                evidence.candidate_database_query_microseconds = vec![100, 100, 100, 301];
                (evidence, "database-query-threshold")
            },
            {
                let mut evidence = release_evidence();
                evidence.candidate_database_query_microseconds = vec![100, 100, 100, 131];
                (evidence, "database-query-regression-threshold")
            },
            {
                let mut evidence = release_evidence();
                evidence.candidate_peak_database_connections = 21;
                (evidence, "database-connection-threshold")
            },
            {
                let mut evidence = release_evidence();
                evidence.candidate_peak_database_connections = 13;
                (evidence, "database-connection-regression-threshold")
            },
            {
                let mut evidence = release_evidence();
                evidence.candidate_pushed_filter_count = 6;
                (evidence, "filter-pushdown-threshold")
            },
        ] {
            assert_eq!(
                evaluate_release_evidence(&release_policy(), &evidence)
                    .unwrap()
                    .reason,
                expected
            );
        }
    }

    #[test]
    fn release_evidence_gate_fails_cache_regressions() {
        for (evidence, expected) in [
            {
                let mut evidence = release_evidence();
                evidence.candidate_cache_hit_microseconds = vec![50, 50, 151];
                (evidence, "cache-hit-latency-threshold")
            },
            {
                let mut evidence = release_evidence();
                evidence.candidate_cache_miss_microseconds = vec![131];
                (evidence, "cache-miss-latency-regression-threshold")
            },
            {
                let mut evidence = release_evidence();
                evidence.candidate_cache_hit_count = 2;
                evidence.candidate_cache_error_count = 1;
                evidence.candidate_cache_hit_microseconds.pop();
                (evidence, "cache-error-threshold")
            },
            {
                let mut evidence = release_evidence();
                evidence.candidate_cache_write_error_count = 1;
                (evidence, "cache-write-error-threshold")
            },
            {
                let mut evidence = release_evidence();
                evidence.candidate_cache_hit_count = 2;
                evidence.candidate_cache_miss_count = 2;
                evidence.candidate_cache_hit_microseconds.pop();
                evidence.candidate_cache_miss_microseconds.push(120);
                (evidence, "cache-hit-ratio-threshold")
            },
            {
                let mut evidence = release_evidence();
                evidence.candidate_cache_eviction_count = 2;
                (evidence, "cache-eviction-threshold")
            },
            {
                let mut evidence = release_evidence();
                evidence.candidate_peak_cache_occupancy_bytes = 1_301;
                (evidence, "cache-occupancy-threshold")
            },
        ] {
            assert_eq!(
                evaluate_release_evidence(&release_policy(), &evidence)
                    .unwrap()
                    .reason,
                expected
            );
        }
    }

    #[test]
    fn release_evidence_gate_rejects_invalid_input() {
        let mut policy = release_policy();
        policy.maximum_p99_latency_microseconds = 100;
        assert!(evaluate_release_evidence(&policy, &release_evidence()).is_err());
        let mut evidence = release_evidence();
        evidence.error_count = evidence.latency_microseconds.len() + 1;
        assert!(evaluate_release_evidence(&release_policy(), &evidence).is_err());
        evidence = release_evidence();
        evidence.workloads[0].id = "https://endpoint.invalid".to_owned();
        assert!(evaluate_release_evidence(&release_policy(), &evidence).is_err());
        evidence = release_evidence();
        evidence.workloads[0].candidate_request_count = 2;
        assert!(evaluate_release_evidence(&release_policy(), &evidence).is_err());
        evidence = release_evidence();
        evidence.reference_latency_microseconds.pop();
        assert!(evaluate_release_evidence(&release_policy(), &evidence).is_err());
        evidence = release_evidence();
        evidence.ttfb_microseconds[0] = evidence.latency_microseconds[0] + 1;
        assert!(evaluate_release_evidence(&release_policy(), &evidence).is_err());
        evidence = release_evidence();
        evidence.reference_peak_rss_bytes = evidence.reference_rss_end_bytes - 1;
        assert!(evaluate_release_evidence(&release_policy(), &evidence).is_err());
        evidence = release_evidence();
        evidence.peak_rss_bytes = evidence.rss_end_bytes - 1;
        assert!(evaluate_release_evidence(&release_policy(), &evidence).is_err());
        evidence = release_evidence();
        evidence.candidate_cpu_time_microseconds =
            evidence.candidate_sample_duration_microseconds + 1;
        assert!(evaluate_release_evidence(&release_policy(), &evidence).is_err());
        evidence = release_evidence();
        evidence.reference_reload_microseconds.clear();
        assert!(evaluate_release_evidence(&release_policy(), &evidence).is_err());
        evidence = release_evidence();
        evidence.candidate_reload_microseconds.pop();
        assert!(evaluate_release_evidence(&release_policy(), &evidence).is_err());
        evidence = release_evidence();
        evidence.candidate_database_query_microseconds.pop();
        assert!(evaluate_release_evidence(&release_policy(), &evidence).is_err());
        evidence = release_evidence();
        evidence.candidate_pushed_filter_count = evidence.candidate_eligible_filter_count + 1;
        assert!(evaluate_release_evidence(&release_policy(), &evidence).is_err());
        evidence = release_evidence();
        evidence.candidate_cache_hit_microseconds.pop();
        assert!(evaluate_release_evidence(&release_policy(), &evidence).is_err());
        evidence = release_evidence();
        evidence.reference_cache_eviction_count = evidence.reference_cache_write_count + 1;
        assert!(evaluate_release_evidence(&release_policy(), &evidence).is_err());
        evidence = release_evidence();
        evidence.provenance.candidate_image_digest = "sha256:not-a-digest".to_owned();
        assert!(evaluate_release_evidence(&release_policy(), &evidence).is_err());
        evidence = release_evidence();
        evidence.provenance.hosted_build_attestation_digest = "sha256:not-a-digest".to_owned();
        assert!(evaluate_release_evidence(&release_policy(), &evidence).is_err());
        evidence = release_evidence();
        evidence.provenance.independent_node_count = 1;
        assert!(evaluate_release_evidence(&release_policy(), &evidence).is_err());
        evidence = release_evidence();
        evidence.faults.push(evidence.faults[0].clone());
        assert!(evaluate_release_evidence(&release_policy(), &evidence).is_err());
        let mut policy = release_policy();
        policy.required_fault_scenarios = vec!["https://fault.invalid".to_owned()];
        assert!(evaluate_release_evidence(&policy, &release_evidence()).is_err());
    }
}
