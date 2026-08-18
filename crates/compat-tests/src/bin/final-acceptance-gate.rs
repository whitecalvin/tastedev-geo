#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

use anyhow::{Result, anyhow, bail};
use clap::Parser;
use compat_tests::component_evidence::{
    ComponentEvidencePolicy, ComponentEvidenceReport, validate_component_evidence_policy,
    validate_component_evidence_report,
};
use compat_tests::{
    AcceptanceEvidenceBinding, ComponentGateEvidence, FinalAcceptanceBundle, ReleaseEvidence,
    ReleaseEvidencePolicy, ReleaseGateDecision, evaluate_final_acceptance,
};
use serde::{Deserialize, Deserializer, Serialize, de::Error as _};
use sha2::{Digest, Sha256};

const FINAL_ACCEPTANCE_SCHEMA_VERSION: u8 = 4;
const MAXIMUM_ARTIFACT_BYTES: u64 = 512 * 1024 * 1024;
const MAXIMUM_ARTIFACT_BINDINGS: usize = 512;
const MAXIMUM_ARTIFACT_TREE_ENTRIES: usize = 4096;
const MAXIMUM_STRUCTURED_ARTIFACT_BYTES: u64 = 1024 * 1024;
const MAXIMUM_RELEASE_EVIDENCE_BYTES: u64 = 128 * 1024 * 1024;
const MAXIMUM_FINAL_INPUT_BYTES: u64 = 192 * 1024 * 1024;

#[derive(Debug, Parser)]
struct Arguments {
    #[arg(long)]
    input: PathBuf,
    #[arg(long)]
    artifact_root: PathBuf,
    #[arg(long)]
    output: Option<PathBuf>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FinalAcceptanceInput {
    #[serde(deserialize_with = "deserialize_schema_version")]
    schema_version: u8,
    bundle: FinalAcceptanceBundle,
    artifacts: Vec<ArtifactBinding>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ArtifactBinding {
    id: String,
    relative_path: PathBuf,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ComponentSignatureVerificationResult {
    schema_version: u8,
    component_id: String,
    verified: bool,
    decision: ReleaseGateDecision,
    source_revision: String,
    candidate_image_digest: String,
    evidence_digest: String,
    signature_digest: String,
    acceptance_binding_digest: String,
    release_policy_digest: String,
    release_evidence_digest: String,
    verifier_id: String,
    verifier_binary_digest: String,
    verification_policy_digest: String,
    trust_root_digest: String,
}

#[derive(Debug, Serialize)]
#[serde(deny_unknown_fields)]
struct FinalAcceptanceGateReport {
    schema_version: u8,
    artifacts_validated: bool,
    artifact_count: usize,
    acceptance: compat_tests::FinalAcceptanceReport,
}

fn deserialize_schema_version<'de, D>(deserializer: D) -> Result<u8, D::Error>
where
    D: Deserializer<'de>,
{
    let version = u8::deserialize(deserializer)?;
    if version != FINAL_ACCEPTANCE_SCHEMA_VERSION {
        return Err(D::Error::custom(
            "unsupported final acceptance input schema",
        ));
    }
    Ok(version)
}

fn main() -> Result<()> {
    let arguments = Arguments::parse();
    let input_bytes = read_bounded_regular_file(&arguments.input, MAXIMUM_FINAL_INPUT_BYTES)?;
    let input: FinalAcceptanceInput = serde_json::from_slice(&input_bytes)?;
    if input.schema_version != FINAL_ACCEPTANCE_SCHEMA_VERSION {
        bail!("unsupported final acceptance input schema");
    }
    let report = evaluate_final_acceptance(&input.bundle)?;
    let verification_results = verify_artifacts(
        &arguments.artifact_root,
        &expected_artifact_digests(&input.bundle)?,
        &input.artifacts,
    )?;
    verify_acceptance_binding(&input.bundle.binding, &verification_results)?;
    verify_release_policy(&input.bundle.release_policy, &verification_results)?;
    verify_release_evidence(&input.bundle.release_evidence, &verification_results)?;
    verify_component_evidence_reports(
        &input.bundle.component_gates,
        &input.bundle.component_evidence_policy_digest,
        &verification_results,
    )?;
    verify_component_signature_results(
        &input.bundle.component_gates,
        &input.bundle.acceptance_binding_digest,
        &input.bundle.release_policy_digest,
        &input.bundle.release_evidence_digest,
        &verification_results,
    )?;
    let decision = report.decision;
    let gate_report = FinalAcceptanceGateReport {
        schema_version: FINAL_ACCEPTANCE_SCHEMA_VERSION,
        artifacts_validated: true,
        artifact_count: input.artifacts.len(),
        acceptance: report,
    };
    let body = serde_json::to_vec_pretty(&gate_report)?;
    if let Some(output) = arguments.output {
        write_passing_output(
            decision,
            &arguments.artifact_root,
            &arguments.input,
            &output,
            &body,
        )?;
    }
    println!("{}", String::from_utf8(body)?);
    match decision {
        ReleaseGateDecision::Pass => Ok(()),
        ReleaseGateDecision::Fail => std::process::exit(2),
        ReleaseGateDecision::Hold => std::process::exit(3),
    }
}

fn write_passing_output(
    decision: ReleaseGateDecision,
    root: &Path,
    input: &Path,
    output: &Path,
    body: &[u8],
) -> Result<()> {
    if !matches!(decision, ReleaseGateDecision::Pass) {
        return Ok(());
    }
    validate_output_path(root, input, output)?;
    write_new_output(output, body)
}

fn validate_output_path(root: &Path, input: &Path, output: &Path) -> Result<()> {
    let canonical_root = fs::canonicalize(root)
        .map_err(|_| anyhow!("final acceptance artifact root is unavailable"))?;
    let canonical_input =
        fs::canonicalize(input).map_err(|_| anyhow!("final acceptance input is unavailable"))?;
    if output.exists() {
        bail!("final acceptance output already exists");
    }
    let parent = output
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let canonical_parent = fs::canonicalize(parent)
        .map_err(|_| anyhow!("final acceptance output parent is unavailable"))?;
    let Some(name) = output.file_name() else {
        bail!("final acceptance output path is invalid");
    };
    if !valid_path_segment(name) {
        bail!("final acceptance output path is invalid");
    }
    let canonical_output = canonical_parent.join(name);
    if canonical_output == canonical_input || canonical_output.starts_with(canonical_root) {
        bail!("final acceptance output overlaps immutable input evidence");
    }
    Ok(())
}

fn write_new_output(path: &Path, body: &[u8]) -> Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|_| anyhow!("final acceptance output could not be created"))?;
    file.write_all(body)
        .map_err(|_| anyhow!("final acceptance output could not be written"))?;
    file.sync_all()
        .map_err(|_| anyhow!("final acceptance output could not be persisted"))?;
    Ok(())
}

fn read_bounded_regular_file(path: &Path, maximum_bytes: u64) -> Result<Vec<u8>> {
    let path_metadata =
        fs::symlink_metadata(path).map_err(|_| anyhow!("final acceptance input is unavailable"))?;
    if path_metadata.file_type().is_symlink()
        || !path_metadata.is_file()
        || path_metadata.len() == 0
        || path_metadata.len() > maximum_bytes
    {
        bail!("final acceptance input is invalid");
    }
    let file = File::open(path).map_err(|_| anyhow!("final acceptance input is unavailable"))?;
    let metadata = file
        .metadata()
        .map_err(|_| anyhow!("final acceptance input is unavailable"))?;
    if !metadata.is_file() || metadata.len() != path_metadata.len() {
        bail!("final acceptance input changed before reading");
    }
    let capacity = usize::try_from(metadata.len())
        .map_err(|_| anyhow!("final acceptance input is too large"))?;
    let mut body = Vec::with_capacity(capacity);
    let read_ceiling = maximum_bytes
        .checked_add(1)
        .ok_or_else(|| anyhow!("final acceptance input limit is invalid"))?;
    file.take(read_ceiling)
        .read_to_end(&mut body)
        .map_err(|_| anyhow!("final acceptance input is unreadable"))?;
    let body_len =
        u64::try_from(body.len()).map_err(|_| anyhow!("final acceptance input is too large"))?;
    if body_len != metadata.len() || body_len > maximum_bytes {
        bail!("final acceptance input changed during reading");
    }
    Ok(body)
}

fn expected_artifact_digests(bundle: &FinalAcceptanceBundle) -> Result<BTreeMap<String, String>> {
    let provenance = &bundle.binding.provenance;
    let mut expected = BTreeMap::new();
    insert_expected(
        &mut expected,
        "acceptance-binding",
        &bundle.acceptance_binding_digest,
    )?;
    insert_expected(
        &mut expected,
        "component-evidence-policy",
        &bundle.component_evidence_policy_digest,
    )?;
    insert_expected(
        &mut expected,
        "release-policy",
        &bundle.release_policy_digest,
    )?;
    insert_expected(
        &mut expected,
        "release-evidence",
        &bundle.release_evidence_digest,
    )?;
    insert_expected(&mut expected, "sbom", &provenance.sbom_digest)?;
    insert_expected(
        &mut expected,
        "hosted-build-attestation",
        &provenance.hosted_build_attestation_digest,
    )?;
    insert_expected(
        &mut expected,
        "measurement-environment",
        &provenance.measurement_environment_digest,
    )?;
    insert_expected(
        &mut expected,
        "distributed-run-manifest",
        &provenance.distributed_run_manifest_digest,
    )?;
    insert_expected(
        &mut expected,
        "hosted-build-evidence",
        &bundle.binding.hosted_build.evidence_digest,
    )?;
    insert_expected(
        &mut expected,
        "measurement-environment-evidence",
        &bundle.binding.measurement_environment.evidence_digest,
    )?;
    insert_expected(
        &mut expected,
        "distributed-run-evidence",
        &bundle.binding.distributed_run.evidence_digest,
    )?;
    for (index, node) in bundle.binding.distributed_run.nodes.iter().enumerate() {
        insert_expected(
            &mut expected,
            &format!("distributed-node:{index}:environment"),
            &node.environment_digest,
        )?;
    }
    for component in &bundle.component_gates {
        let prefix = format!("component:{}", component.id);
        insert_expected(
            &mut expected,
            &format!("{prefix}:evidence"),
            &component.evidence_digest,
        )?;
        insert_expected(
            &mut expected,
            &format!("{prefix}:signature"),
            &component.signature_digest,
        )?;
        insert_expected(
            &mut expected,
            &format!("{prefix}:signature-verification"),
            &component.signature_verification_digest,
        )?;
        insert_expected(
            &mut expected,
            &format!("{prefix}:verifier-binary"),
            &component.verifier_binary_digest,
        )?;
        insert_expected(
            &mut expected,
            &format!("{prefix}:verification-policy"),
            &component.verification_policy_digest,
        )?;
        insert_expected(
            &mut expected,
            &format!("{prefix}:trust-root"),
            &component.trust_root_digest,
        )?;
    }
    if expected.len() > MAXIMUM_ARTIFACT_BINDINGS {
        bail!("final acceptance artifact set exceeds its limit");
    }
    Ok(expected)
}

fn insert_expected(expected: &mut BTreeMap<String, String>, id: &str, digest: &str) -> Result<()> {
    if !valid_artifact_id(id) || expected.insert(id.to_owned(), digest.to_owned()).is_some() {
        bail!("invalid final acceptance artifact identity");
    }
    Ok(())
}

fn valid_artifact_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 160
        && id.bytes().all(|byte| {
            byte.is_ascii_lowercase()
                || byte.is_ascii_digit()
                || matches!(byte, b'-' | b'_' | b'.' | b':')
        })
}

fn verify_artifacts(
    root: &Path,
    expected: &BTreeMap<String, String>,
    bindings: &[ArtifactBinding],
) -> Result<BTreeMap<String, Vec<u8>>> {
    if bindings.len() > MAXIMUM_ARTIFACT_BINDINGS || bindings.len() != expected.len() {
        bail!("final acceptance artifact set is incomplete");
    }
    let canonical_root = fs::canonicalize(root)
        .map_err(|_| anyhow!("final acceptance artifact root is unavailable"))?;
    let root_metadata = fs::symlink_metadata(&canonical_root)
        .map_err(|_| anyhow!("final acceptance artifact root is unavailable"))?;
    if root_metadata.file_type().is_symlink() || !root_metadata.is_dir() {
        bail!("final acceptance artifact root is invalid");
    }
    let mut observed = BTreeSet::new();
    let mut observed_paths = BTreeSet::new();
    let mut expected_paths = BTreeMap::new();
    let mut verification_results = BTreeMap::new();
    for binding in bindings {
        if !valid_artifact_id(&binding.id) || !observed.insert(binding.id.as_str()) {
            bail!("invalid final acceptance artifact binding");
        }
        let Some(expected_digest) = expected.get(&binding.id) else {
            bail!("unexpected final acceptance artifact binding");
        };
        let portable_path = portable_relative_identity(&binding.relative_path)?;
        if !observed_paths.insert(portable_path.clone()) {
            bail!("duplicate final acceptance artifact path");
        }
        expected_paths.insert(portable_path, expected_digest.clone());
        let path = confined_regular_file(&canonical_root, &binding.relative_path)?;
        let capture_limit = if binding.id == "release-evidence" {
            Some(MAXIMUM_RELEASE_EVIDENCE_BYTES)
        } else if binding.id == "acceptance-binding"
            || binding.id == "component-evidence-policy"
            || binding.id == "release-policy"
            || binding.id.starts_with("component:") && binding.id.ends_with(":evidence")
            || binding.id.ends_with(":signature-verification")
        {
            Some(MAXIMUM_STRUCTURED_ARTIFACT_BYTES)
        } else {
            None
        };
        let (actual_digest, captured) = digest_file(&path, capture_limit)?;
        if actual_digest != *expected_digest {
            bail!("final acceptance artifact digest differs from the bundle");
        }
        if let Some(bytes) = captured {
            verification_results.insert(binding.id.clone(), bytes);
        }
    }
    if observed.len() != expected.len() {
        bail!("final acceptance artifact set is incomplete");
    }
    let expected_inventory = expected_artifact_inventory(expected_paths)?;
    if inventory_artifact_digests(&canonical_root)? != expected_inventory {
        bail!("final acceptance artifact root differs after verification");
    }
    Ok(verification_results)
}

fn verify_component_evidence_reports(
    components: &[ComponentGateEvidence],
    component_policy_digest: &str,
    artifacts: &BTreeMap<String, Vec<u8>>,
) -> Result<()> {
    let policy_bytes = artifacts
        .get("component-evidence-policy")
        .ok_or_else(|| anyhow!("final acceptance component evidence policy is missing"))?;
    let policy: ComponentEvidencePolicy = serde_json::from_slice(policy_bytes)
        .map_err(|_| anyhow!("final acceptance component evidence policy is invalid"))?;
    validate_component_evidence_policy(&policy)?;
    if artifacts
        .keys()
        .filter(|id| id.starts_with("component:") && id.ends_with(":evidence"))
        .count()
        != components.len()
    {
        bail!("final acceptance component evidence report set is incomplete");
    }
    for component in components {
        let id = format!("component:{}:evidence", component.id);
        let bytes = artifacts
            .get(&id)
            .ok_or_else(|| anyhow!("final acceptance component evidence report is missing"))?;
        let report: ComponentEvidenceReport = serde_json::from_slice(bytes)
            .map_err(|_| anyhow!("final acceptance component evidence report is invalid"))?;
        validate_component_evidence_report(&policy, component_policy_digest, &report)?;
        if report.component_id != component.id
            || report.decision != component.decision
            || report.source_revision != component.source_revision
            || report.candidate_image_digest != component.candidate_image_digest
        {
            bail!("final acceptance component evidence report differs from the component");
        }
    }
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
struct ArtifactInventory {
    files: BTreeMap<String, String>,
    directories: BTreeSet<String>,
}

fn expected_artifact_inventory(files: BTreeMap<String, String>) -> Result<ArtifactInventory> {
    let mut directories = BTreeSet::new();
    for path in files.keys() {
        let components = path.split('/').collect::<Vec<_>>();
        for end in 1..components.len() {
            directories.insert(components[..end].join("/"));
        }
    }
    if files.keys().any(|path| directories.contains(path)) {
        bail!("final acceptance artifact paths contain a file/directory alias");
    }
    Ok(ArtifactInventory { files, directories })
}

fn inventory_artifact_digests(root: &Path) -> Result<ArtifactInventory> {
    let mut pending = vec![(root.to_path_buf(), Vec::<String>::new())];
    let mut files = BTreeMap::new();
    let mut directories = BTreeSet::new();
    let mut identities = BTreeSet::new();
    let mut entry_count = 0_usize;
    while let Some((directory, components)) = pending.pop() {
        let entries = fs::read_dir(&directory)
            .map_err(|_| anyhow!("final acceptance artifact root is unreadable"))?;
        for entry in entries {
            let entry =
                entry.map_err(|_| anyhow!("final acceptance artifact root is unreadable"))?;
            entry_count = entry_count
                .checked_add(1)
                .ok_or_else(|| anyhow!("final acceptance artifact tree is too large"))?;
            if entry_count > MAXIMUM_ARTIFACT_TREE_ENTRIES {
                bail!("final acceptance artifact tree is too large");
            }
            let name = entry.file_name();
            if !valid_path_segment(&name) {
                bail!("final acceptance artifact tree contains an invalid path");
            }
            let name = name
                .to_str()
                .ok_or_else(|| anyhow!("final acceptance artifact tree contains an invalid path"))?
                .to_ascii_lowercase();
            let mut child_components = components.clone();
            child_components.push(name);
            if child_components.len() > 32 {
                bail!("final acceptance artifact tree is too deep");
            }
            let metadata = fs::symlink_metadata(entry.path())
                .map_err(|_| anyhow!("final acceptance artifact tree is unreadable"))?;
            if metadata.file_type().is_symlink() {
                bail!("final acceptance artifact tree contains a symlink");
            }
            let identity = child_components.join("/");
            if !identities.insert(identity.clone()) {
                bail!("final acceptance artifact tree contains a portable path alias");
            }
            if metadata.is_dir() {
                directories.insert(identity);
                pending.push((entry.path(), child_components));
            } else if metadata.is_file() {
                let (digest, captured) = digest_file(&entry.path(), None)?;
                debug_assert!(captured.is_none());
                files.insert(identity, digest);
            } else {
                bail!("final acceptance artifact tree contains an unsupported entry");
            }
        }
    }
    Ok(ArtifactInventory { files, directories })
}

fn verify_component_signature_results(
    components: &[ComponentGateEvidence],
    acceptance_binding_digest: &str,
    release_policy_digest: &str,
    release_evidence_digest: &str,
    artifacts: &BTreeMap<String, Vec<u8>>,
) -> Result<()> {
    if artifacts
        .keys()
        .filter(|id| id.ends_with(":signature-verification"))
        .count()
        != components.len()
    {
        bail!("final acceptance signature verification set is incomplete");
    }
    for component in components {
        let id = format!("component:{}:signature-verification", component.id);
        let bytes = artifacts
            .get(&id)
            .ok_or_else(|| anyhow!("final acceptance signature verification is missing"))?;
        let result: ComponentSignatureVerificationResult = serde_json::from_slice(bytes)
            .map_err(|_| anyhow!("final acceptance signature verification is invalid"))?;
        if result.schema_version != 1
            || result.component_id != component.id
            || !result.verified
            || result.decision != component.decision
            || result.source_revision != component.source_revision
            || result.candidate_image_digest != component.candidate_image_digest
            || result.evidence_digest != component.evidence_digest
            || result.signature_digest != component.signature_digest
            || result.acceptance_binding_digest != acceptance_binding_digest
            || result.release_policy_digest != release_policy_digest
            || result.release_evidence_digest != release_evidence_digest
            || result.verifier_id != component.verifier_id
            || result.verifier_binary_digest != component.verifier_binary_digest
            || result.verification_policy_digest != component.verification_policy_digest
            || result.trust_root_digest != component.trust_root_digest
        {
            bail!("final acceptance signature verification differs from the component");
        }
    }
    Ok(())
}

fn verify_acceptance_binding(
    expected: &AcceptanceEvidenceBinding,
    artifacts: &BTreeMap<String, Vec<u8>>,
) -> Result<()> {
    let bytes = artifacts
        .get("acceptance-binding")
        .ok_or_else(|| anyhow!("final acceptance binding artifact is missing"))?;
    let actual: AcceptanceEvidenceBinding = serde_json::from_slice(bytes)
        .map_err(|_| anyhow!("final acceptance binding artifact is invalid"))?;
    if actual != *expected {
        bail!("final acceptance binding artifact differs from the bundle");
    }
    Ok(())
}

fn verify_release_policy(
    expected: &ReleaseEvidencePolicy,
    artifacts: &BTreeMap<String, Vec<u8>>,
) -> Result<()> {
    let bytes = artifacts
        .get("release-policy")
        .ok_or_else(|| anyhow!("final acceptance release policy is missing"))?;
    let actual: ReleaseEvidencePolicy = serde_json::from_slice(bytes)
        .map_err(|_| anyhow!("final acceptance release policy is invalid"))?;
    if actual != *expected {
        bail!("final acceptance release policy differs from the bundle");
    }
    Ok(())
}

fn verify_release_evidence(
    expected: &ReleaseEvidence,
    artifacts: &BTreeMap<String, Vec<u8>>,
) -> Result<()> {
    let bytes = artifacts
        .get("release-evidence")
        .ok_or_else(|| anyhow!("final acceptance release evidence is missing"))?;
    let actual: ReleaseEvidence = serde_json::from_slice(bytes)
        .map_err(|_| anyhow!("final acceptance release evidence is invalid"))?;
    if actual != *expected {
        bail!("final acceptance release evidence differs from the bundle");
    }
    Ok(())
}

fn confined_regular_file(root: &Path, relative: &Path) -> Result<PathBuf> {
    let components = relative.components().collect::<Vec<_>>();
    if components.is_empty()
        || components.len() > 32
        || components
            .iter()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        bail!("final acceptance artifact path is invalid");
    }
    let mut current = root.to_path_buf();
    for (index, component) in components.iter().enumerate() {
        let Component::Normal(segment) = component else {
            bail!("final acceptance artifact path is invalid");
        };
        if !valid_path_segment(segment) {
            bail!("final acceptance artifact path is invalid");
        }
        current.push(segment);
        let metadata = fs::symlink_metadata(&current)
            .map_err(|_| anyhow!("final acceptance artifact is unavailable"))?;
        if metadata.file_type().is_symlink() {
            bail!("final acceptance artifact path is invalid");
        }
        if index + 1 == components.len() {
            if !metadata.is_file() || metadata.len() == 0 || metadata.len() > MAXIMUM_ARTIFACT_BYTES
            {
                bail!("final acceptance artifact is invalid");
            }
        } else if !metadata.is_dir() {
            bail!("final acceptance artifact path is invalid");
        }
    }
    Ok(current)
}

fn portable_relative_identity(relative: &Path) -> Result<String> {
    let components = relative.components().collect::<Vec<_>>();
    if components.is_empty() || components.len() > 32 {
        bail!("final acceptance artifact path is invalid");
    }
    let mut identity = String::new();
    for component in components {
        let Component::Normal(segment) = component else {
            bail!("final acceptance artifact path is invalid");
        };
        if !valid_path_segment(segment) {
            bail!("final acceptance artifact path is invalid");
        }
        if !identity.is_empty() {
            identity.push('/');
        }
        identity.push_str(
            segment
                .to_str()
                .ok_or_else(|| anyhow!("final acceptance artifact path is invalid"))?,
        );
    }
    Ok(identity.to_ascii_lowercase())
}

fn valid_path_segment(segment: &std::ffi::OsStr) -> bool {
    let Some(value) = segment.to_str() else {
        return false;
    };
    if value.is_empty()
        || value.len() > 255
        || matches!(value, "." | "..")
        || value.ends_with('.')
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    {
        return false;
    }
    let stem = value.split('.').next().unwrap_or_default();
    !matches!(
        stem.to_ascii_uppercase().as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

fn digest_file(path: &Path, capture_limit: Option<u64>) -> Result<(String, Option<Vec<u8>>)> {
    let mut file =
        File::open(path).map_err(|_| anyhow!("final acceptance artifact is unavailable"))?;
    let metadata = file
        .metadata()
        .map_err(|_| anyhow!("final acceptance artifact is unavailable"))?;
    if !metadata.is_file() || metadata.len() == 0 || metadata.len() > MAXIMUM_ARTIFACT_BYTES {
        bail!("final acceptance artifact is invalid");
    }
    if capture_limit.is_some_and(|limit| metadata.len() > limit) {
        bail!("final acceptance structured artifact is too large");
    }
    let mut digest = Sha256::new();
    let mut captured = if capture_limit.is_some() {
        Some(Vec::with_capacity(
            usize::try_from(metadata.len())
                .map_err(|_| anyhow!("final acceptance structured artifact is too large"))?,
        ))
    } else {
        None
    };
    let mut buffer = vec![0_u8; 64 * 1024].into_boxed_slice();
    let mut bytes_read = 0_u64;
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|_| anyhow!("final acceptance artifact is unreadable"))?;
        if count == 0 {
            break;
        }
        bytes_read = bytes_read
            .checked_add(count as u64)
            .ok_or_else(|| anyhow!("final acceptance artifact is too large"))?;
        if bytes_read > MAXIMUM_ARTIFACT_BYTES {
            bail!("final acceptance artifact is too large");
        }
        digest.update(&buffer[..count]);
        if let Some(bytes) = &mut captured {
            bytes.extend_from_slice(&buffer[..count]);
        }
    }
    if bytes_read != metadata.len() {
        bail!("final acceptance artifact changed during verification");
    }
    Ok((format!("sha256:{:x}", digest.finalize()), captured))
}

#[cfg(test)]
mod tests {
    use super::*;
    use compat_tests::component_evidence::{
        COMPONENT_POLICY_REVISION, ComponentCheckPolicy, ComponentCheckReport,
        REQUIRED_COMPONENT_CHECKS,
    };

    #[test]
    fn rejects_previous_missing_and_duplicate_schema() {
        let previous =
            serde_json::from_str::<FinalAcceptanceInput>(r#"{"schema_version":1}"#).unwrap_err();
        assert!(
            previous
                .to_string()
                .contains("unsupported final acceptance input schema")
        );
        assert!(serde_json::from_str::<FinalAcceptanceInput>(r#"{"schema_version":2}"#).is_err());
        assert!(serde_json::from_str::<FinalAcceptanceInput>(r#"{"schema_version":3}"#).is_err());
        assert!(
            serde_json::from_str::<FinalAcceptanceInput>(
                r#"{"schema_version":4,"schema_version":4}"#
            )
            .is_err()
        );
    }

    #[test]
    fn verifies_exact_confined_artifact_bytes() {
        let root = std::env::temp_dir().join(format!(
            "geoserver-rs-final-artifacts-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir(&root).unwrap();
        fs::write(root.join("evidence.json"), b"abc").unwrap();
        assert_eq!(
            read_bounded_regular_file(&root.join("evidence.json"), 3).unwrap(),
            b"abc"
        );
        assert!(read_bounded_regular_file(&root.join("evidence.json"), 2).is_err());
        assert_eq!(
            portable_relative_identity(Path::new("Evidence.JSON")).unwrap(),
            portable_relative_identity(Path::new("evidence.json")).unwrap()
        );
        let expected = BTreeMap::from([(
            "component:security:evidence".to_owned(),
            "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".to_owned(),
        )]);
        let binding = ArtifactBinding {
            id: "component:security:evidence".to_owned(),
            relative_path: PathBuf::from("evidence.json"),
        };
        verify_artifacts(&root, &expected, &[binding]).unwrap();
        assert_eq!(
            inventory_artifact_digests(&root).unwrap().files["evidence.json"],
            expected["component:security:evidence"]
        );
        fs::write(root.join("unexpected.bin"), b"extra").unwrap();
        let exact_binding = ArtifactBinding {
            id: "component:security:evidence".to_owned(),
            relative_path: PathBuf::from("evidence.json"),
        };
        assert!(verify_artifacts(&root, &expected, &[exact_binding]).is_err());
        fs::remove_file(root.join("unexpected.bin")).unwrap();
        let duplicate_expected = BTreeMap::from([
            (
                "component:security:evidence".to_owned(),
                expected["component:security:evidence"].clone(),
            ),
            (
                "component:security:signature".to_owned(),
                expected["component:security:evidence"].clone(),
            ),
        ]);
        let duplicate_bindings = [
            ArtifactBinding {
                id: "component:security:evidence".to_owned(),
                relative_path: PathBuf::from("evidence.json"),
            },
            ArtifactBinding {
                id: "component:security:signature".to_owned(),
                relative_path: PathBuf::from("evidence.json"),
            },
        ];
        assert!(verify_artifacts(&root, &duplicate_expected, &duplicate_bindings).is_err());

        let traversal = ArtifactBinding {
            id: "component:security:evidence".to_owned(),
            relative_path: PathBuf::from("..").join("evidence.json"),
        };
        assert!(verify_artifacts(&root, &expected, &[traversal]).is_err());
        for unsafe_name in ["evidence.json:stream", "CON", "name with space.json"] {
            let unsafe_binding = ArtifactBinding {
                id: "component:security:evidence".to_owned(),
                relative_path: PathBuf::from(unsafe_name),
            };
            assert!(verify_artifacts(&root, &expected, &[unsafe_binding]).is_err());
        }
        fs::write(root.join("evidence.json"), b"changed").unwrap();
        let changed = ArtifactBinding {
            id: "component:security:evidence".to_owned(),
            relative_path: PathBuf::from("evidence.json"),
        };
        assert!(verify_artifacts(&root, &expected, &[changed]).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn persists_only_passing_report() {
        let root =
            std::env::temp_dir().join(format!("geoserver-rs-final-output-{}", std::process::id()));
        let output = root.with_extension("report.json");
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_file(&output);
        fs::create_dir(&root).unwrap();
        let input = root.join("evidence.json");
        fs::write(&input, b"input").unwrap();
        assert!(validate_output_path(&root, &input, &root.join("report.json")).is_err());
        assert!(validate_output_path(&root, &input, &root.parent().unwrap().join("CON")).is_err());

        for decision in [ReleaseGateDecision::Hold, ReleaseGateDecision::Fail] {
            write_passing_output(decision, &root, &input, &output, b"not-pass").unwrap();
            assert!(!output.exists());
        }
        write_passing_output(ReleaseGateDecision::Pass, &root, &input, &output, b"report").unwrap();
        assert!(write_new_output(&output, b"replacement").is_err());

        fs::remove_file(output).unwrap();
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_unbound_directories_and_file_directory_aliases() {
        let digest = "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(
            expected_artifact_inventory(BTreeMap::from([
                ("evidence".to_owned(), digest.to_owned()),
                ("evidence/result.json".to_owned(), digest.to_owned()),
            ]))
            .is_err()
        );

        let root = std::env::temp_dir().join(format!(
            "geoserver-rs-final-artifact-directories-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir(&root).unwrap();
        fs::write(root.join("evidence.json"), b"abc").unwrap();
        fs::create_dir(root.join("empty-dir")).unwrap();
        let expected =
            BTreeMap::from([("component:security:evidence".to_owned(), digest.to_owned())]);
        let binding = ArtifactBinding {
            id: "component:security:evidence".to_owned(),
            relative_path: PathBuf::from("evidence.json"),
        };
        assert!(verify_artifacts(&root, &expected, &[binding]).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn binds_signature_verification_result_to_component_and_signature() {
        let component = ComponentGateEvidence {
            id: "security".to_owned(),
            decision: ReleaseGateDecision::Pass,
            source_revision: "1".repeat(40),
            candidate_image_digest: format!("sha256:{}", "2".repeat(64)),
            evidence_digest: format!("sha256:{}", "3".repeat(64)),
            signature_digest: format!("sha256:{}", "4".repeat(64)),
            signature_verification_digest: format!("sha256:{}", "5".repeat(64)),
            verifier_id: "component-verifier-v1".to_owned(),
            verifier_binary_digest: format!("sha256:{}", "6".repeat(64)),
            verification_policy_digest: format!("sha256:{}", "7".repeat(64)),
            trust_root_digest: format!("sha256:{}", "8".repeat(64)),
        };
        let acceptance_binding_digest = format!("sha256:{}", "a".repeat(64));
        let release_policy_digest = format!("sha256:{}", "b".repeat(64));
        let release_evidence_digest = format!("sha256:{}", "c".repeat(64));
        let id = "component:security:signature-verification".to_owned();
        let manifest = serde_json::json!({
            "schema_version": 1,
            "component_id": component.id,
            "verified": true,
            "decision": component.decision,
            "source_revision": component.source_revision,
            "candidate_image_digest": component.candidate_image_digest,
            "evidence_digest": component.evidence_digest,
            "signature_digest": component.signature_digest,
            "acceptance_binding_digest": acceptance_binding_digest,
            "release_policy_digest": release_policy_digest,
            "release_evidence_digest": release_evidence_digest,
            "verifier_id": component.verifier_id,
            "verifier_binary_digest": component.verifier_binary_digest,
            "verification_policy_digest": component.verification_policy_digest,
            "trust_root_digest": component.trust_root_digest,
        });
        let artifacts = BTreeMap::from([(id.clone(), serde_json::to_vec(&manifest).unwrap())]);
        verify_component_signature_results(
            std::slice::from_ref(&component),
            &acceptance_binding_digest,
            &release_policy_digest,
            &release_evidence_digest,
            &artifacts,
        )
        .unwrap();

        let mut changed = manifest;
        changed["signature_digest"] =
            serde_json::Value::String(format!("sha256:{}", "9".repeat(64)));
        let artifacts = BTreeMap::from([(id, serde_json::to_vec(&changed).unwrap())]);
        assert!(
            verify_component_signature_results(
                std::slice::from_ref(&component),
                &acceptance_binding_digest,
                &release_policy_digest,
                &release_evidence_digest,
                &artifacts,
            )
            .is_err()
        );
    }

    #[test]
    fn binds_component_report_to_the_materialized_fixed_policy() {
        let policy = ComponentEvidencePolicy {
            schema_version: 1,
            policy_revision: COMPONENT_POLICY_REVISION.to_owned(),
            components: REQUIRED_COMPONENT_CHECKS
                .iter()
                .map(|(id, checks)| ComponentCheckPolicy {
                    id: (*id).to_owned(),
                    required_checks: checks.iter().map(|check| (*check).to_owned()).collect(),
                })
                .collect(),
        };
        let policy_bytes = serde_json::to_vec(&policy).unwrap();
        let policy_digest = format!("sha256:{:x}", Sha256::digest(&policy_bytes));
        let component = ComponentGateEvidence {
            id: "security".to_owned(),
            decision: ReleaseGateDecision::Pass,
            source_revision: "1".repeat(40),
            candidate_image_digest: format!("sha256:{}", "2".repeat(64)),
            evidence_digest: format!("sha256:{}", "3".repeat(64)),
            signature_digest: format!("sha256:{}", "4".repeat(64)),
            signature_verification_digest: format!("sha256:{}", "5".repeat(64)),
            verifier_id: "component-verifier-v1".to_owned(),
            verifier_binary_digest: format!("sha256:{}", "6".repeat(64)),
            verification_policy_digest: format!("sha256:{}", "7".repeat(64)),
            trust_root_digest: format!("sha256:{}", "8".repeat(64)),
        };
        let checks = REQUIRED_COMPONENT_CHECKS
            .iter()
            .find_map(|(id, checks)| (*id == "security").then_some(*checks))
            .unwrap();
        let mut report = ComponentEvidenceReport {
            schema_version: 1,
            component_id: component.id.clone(),
            decision: component.decision,
            source_revision: component.source_revision.clone(),
            candidate_image_digest: component.candidate_image_digest.clone(),
            policy_revision: COMPONENT_POLICY_REVISION.to_owned(),
            policy_digest: policy_digest.clone(),
            check_count: checks.len(),
            checks: checks
                .iter()
                .enumerate()
                .map(|(index, id)| ComponentCheckReport {
                    id: (*id).to_owned(),
                    evidence_digest: format!("sha256:{:064x}", index + 1),
                })
                .collect(),
        };
        let report_id = "component:security:evidence".to_owned();
        let mut artifacts = BTreeMap::from([
            ("component-evidence-policy".to_owned(), policy_bytes),
            (report_id.clone(), serde_json::to_vec(&report).unwrap()),
        ]);
        verify_component_evidence_reports(
            std::slice::from_ref(&component),
            &policy_digest,
            &artifacts,
        )
        .unwrap();

        report.policy_digest = format!("sha256:{}", "9".repeat(64));
        artifacts.insert(report_id, serde_json::to_vec(&report).unwrap());
        assert!(
            verify_component_evidence_reports(
                std::slice::from_ref(&component),
                &policy_digest,
                &artifacts,
            )
            .is_err()
        );
    }
}
