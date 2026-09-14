#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};
use clap::Parser;
use same_file::Handle;
use serde::{Deserialize, Deserializer, Serialize, de::Error as _};
use sha2::{Digest, Sha256};
use tastegeo_compat_tests::bounded_evidence_file::{
    digest_stable_bounded_regular_file, read_stable_bounded_regular_file, sync_directory,
    sync_parent_directory,
};
use tastegeo_compat_tests::component_evidence::{
    ComponentEvidencePolicy, ComponentEvidenceReport, validate_component_evidence_policy,
    validate_component_evidence_report,
};
use tastegeo_compat_tests::{
    AcceptanceEvidenceBinding, ComponentGateEvidence, FinalAcceptanceBundle,
    REQUIRED_FINAL_COMPONENT_GATES, ReleaseEvidence, ReleaseEvidencePolicy, ReleaseGateDecision,
    evaluate_final_acceptance,
};

const ASSEMBLY_SCHEMA_VERSION: u8 = 1;
const FINAL_ACCEPTANCE_SCHEMA_VERSION: u8 = 4;
const MAXIMUM_MANIFEST_BYTES: u64 = 1024 * 1024;
const MAXIMUM_FRAGMENT_BYTES: u64 = 1024 * 1024;
const MAXIMUM_STRUCTURED_BYTES: u64 = 128 * 1024 * 1024;
const MAXIMUM_ARTIFACT_BYTES: u64 = 512 * 1024 * 1024;
const MAXIMUM_FINAL_INPUT_BYTES: usize = 192 * 1024 * 1024;
const MAXIMUM_ARTIFACTS: usize = 512;
const MAXIMUM_PATH_DEPTH: usize = 32;

#[derive(Debug, Parser)]
struct Arguments {
    #[arg(long)]
    manifest: PathBuf,
    #[arg(long)]
    source_root: PathBuf,
    #[arg(long)]
    output: PathBuf,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct AssemblyManifest {
    #[serde(deserialize_with = "deserialize_schema_version")]
    schema_version: u8,
    component_fragments: Vec<ComponentFragmentSource>,
    artifacts: Vec<SourceArtifact>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ComponentFragmentSource {
    id: String,
    relative_path: PathBuf,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SourceArtifact {
    id: String,
    relative_path: PathBuf,
}

#[derive(Debug, Serialize)]
#[serde(deny_unknown_fields)]
struct FinalAcceptanceInput {
    schema_version: u8,
    bundle: FinalAcceptanceBundle,
    artifacts: Vec<ArtifactBinding>,
}

#[derive(Debug, Serialize)]
#[serde(deny_unknown_fields)]
struct ArtifactBinding {
    id: String,
    relative_path: String,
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

struct PreparedAssembly {
    source_root: PathBuf,
    output_root: PathBuf,
    source_artifacts: BTreeMap<String, PathBuf>,
    bundle: FinalAcceptanceBundle,
    expected_digests: BTreeMap<String, String>,
}

fn deserialize_schema_version<'de, D>(deserializer: D) -> Result<u8, D::Error>
where
    D: Deserializer<'de>,
{
    let version = u8::deserialize(deserializer)?;
    if version != ASSEMBLY_SCHEMA_VERSION {
        return Err(D::Error::custom("unsupported final bundle assembly schema"));
    }
    Ok(version)
}

fn main() -> Result<()> {
    let arguments = Arguments::parse();
    let prepared = prepare_assembly(&arguments)?;
    let output = prepared.output_root.clone();
    fs::create_dir(&output).context("final bundle output could not be created")?;
    let output_identity =
        Handle::from_path(&output).context("final bundle output identity could not be captured")?;
    let assembly_result = materialize_assembly(prepared).and_then(|artifact_count| {
        sync_directory_tree(&output)?;
        let final_identity = Handle::from_path(&output)
            .context("final bundle output identity changed before readiness")?;
        if final_identity != output_identity {
            bail!("final bundle output identity changed before readiness");
        }
        Ok(artifact_count)
    });
    match assembly_result {
        Ok(artifact_count) => {
            println!("IMMUTABLE_BUNDLE_ARTIFACT_COUNT={artifact_count}");
            println!("IMMUTABLE_BUNDLE_ASSEMBLY_GATE=READY_FOR_FINAL_VERIFICATION");
            Ok(())
        }
        Err(error) => {
            cleanup_output_if_identity_matches(&output, &output_identity);
            Err(error)
        }
    }
}

fn cleanup_output_if_identity_matches(path: &Path, expected: &Handle) {
    cleanup_output_if_identity_matches_with_hook(path, expected, || {});
}

fn cleanup_output_if_identity_matches_with_hook<F>(path: &Path, expected: &Handle, before_check: F)
where
    F: FnOnce(),
{
    before_check();
    let Ok(current) = Handle::from_path(path) else {
        return;
    };
    if &current == expected && fs::remove_dir_all(path).is_ok() {
        let _ = sync_parent_directory(path, "final bundle cleanup");
    }
}

fn sync_directory_tree(root: &Path) -> Result<()> {
    let mut pending = vec![root.to_path_buf()];
    let mut directories = Vec::new();
    while let Some(directory) = pending.pop() {
        let metadata = fs::symlink_metadata(&directory)
            .context("final bundle directory tree is unavailable")?;
        if metadata.file_type().is_symlink() || !metadata.file_type().is_dir() {
            bail!("final bundle directory tree is invalid");
        }
        directories.push(directory.clone());
        if directories.len() > MAXIMUM_ARTIFACTS.saturating_mul(MAXIMUM_PATH_DEPTH) {
            bail!("final bundle directory tree is too large");
        }
        for entry in
            fs::read_dir(&directory).context("final bundle directory tree is unavailable")?
        {
            let entry = entry.context("final bundle directory entry is unavailable")?;
            let entry_metadata = entry
                .file_type()
                .context("final bundle directory entry is unavailable")?;
            if entry_metadata.is_symlink() {
                bail!("final bundle directory tree contains a symlink");
            }
            if entry_metadata.is_dir() {
                pending.push(entry.path());
            }
        }
    }
    directories.sort_by_key(|directory| std::cmp::Reverse(directory.components().count()));
    for directory in directories {
        sync_directory(&directory, "final bundle directory")?;
    }
    sync_parent_directory(root, "final bundle output")
}

fn prepare_assembly(arguments: &Arguments) -> Result<PreparedAssembly> {
    let manifest_bytes = read_bounded_input(&arguments.manifest, MAXIMUM_MANIFEST_BYTES)?;
    let manifest: AssemblyManifest = serde_json::from_slice(&manifest_bytes)
        .context("final bundle assembly manifest is invalid")?;
    if manifest.schema_version != ASSEMBLY_SCHEMA_VERSION {
        bail!("unsupported final bundle assembly schema");
    }
    let source_root = canonical_regular_directory(&arguments.source_root)?;
    let output_root = validate_new_output(&source_root, &arguments.output)?;
    let source_artifacts = validate_artifact_sources(&source_root, manifest.artifacts)?;
    let binding: AcceptanceEvidenceBinding = parse_source_artifact(
        &source_root,
        required_source(&source_artifacts, "acceptance-binding")?,
        MAXIMUM_STRUCTURED_BYTES,
    )?;
    let release_policy: ReleaseEvidencePolicy = parse_source_artifact(
        &source_root,
        required_source(&source_artifacts, "release-policy")?,
        MAXIMUM_STRUCTURED_BYTES,
    )?;
    let component_evidence_policy: ComponentEvidencePolicy = parse_source_artifact(
        &source_root,
        required_source(&source_artifacts, "component-evidence-policy")?,
        MAXIMUM_FRAGMENT_BYTES,
    )?;
    validate_component_evidence_policy(&component_evidence_policy)?;
    let release_evidence: ReleaseEvidence = parse_source_artifact(
        &source_root,
        required_source(&source_artifacts, "release-evidence")?,
        MAXIMUM_STRUCTURED_BYTES,
    )?;
    let component_gates = parse_component_fragments(
        &source_root,
        manifest.component_fragments,
        &source_artifacts,
    )?;
    let bundle = build_bundle(
        binding,
        release_policy,
        release_evidence,
        component_gates,
        &source_root,
        &source_artifacts,
    )?;
    verify_source_component_evidence(
        &bundle,
        &component_evidence_policy,
        &source_root,
        &source_artifacts,
    )?;
    let expected_digests = expected_artifact_digests(&bundle)?;
    let actual_ids = source_artifacts.keys().cloned().collect::<BTreeSet<_>>();
    let expected_ids = expected_digests.keys().cloned().collect::<BTreeSet<_>>();
    if actual_ids != expected_ids {
        bail!("final bundle artifact identity set is incomplete or contains extras");
    }
    if evaluate_final_acceptance(&bundle)?.decision != ReleaseGateDecision::Pass {
        bail!("final bundle is not ready for immutable assembly");
    }
    Ok(PreparedAssembly {
        source_root,
        output_root,
        source_artifacts,
        bundle,
        expected_digests,
    })
}

fn build_bundle(
    binding: AcceptanceEvidenceBinding,
    release_policy: ReleaseEvidencePolicy,
    release_evidence: ReleaseEvidence,
    component_gates: Vec<ComponentGateEvidence>,
    source_root: &Path,
    artifacts: &BTreeMap<String, PathBuf>,
) -> Result<FinalAcceptanceBundle> {
    let acceptance_binding_digest = digest_source(
        source_root,
        required_source(artifacts, "acceptance-binding")?,
        MAXIMUM_STRUCTURED_BYTES,
    )?;
    let release_policy_digest = digest_source(
        source_root,
        required_source(artifacts, "release-policy")?,
        MAXIMUM_STRUCTURED_BYTES,
    )?;
    let component_evidence_policy_digest = digest_source(
        source_root,
        required_source(artifacts, "component-evidence-policy")?,
        MAXIMUM_FRAGMENT_BYTES,
    )?;
    let release_evidence_digest = digest_source(
        source_root,
        required_source(artifacts, "release-evidence")?,
        MAXIMUM_STRUCTURED_BYTES,
    )?;
    Ok(FinalAcceptanceBundle {
        binding,
        acceptance_binding_digest,
        component_evidence_policy_digest,
        release_policy_digest,
        release_policy,
        release_evidence_digest,
        release_evidence,
        component_gates,
    })
}

fn verify_source_component_evidence(
    bundle: &FinalAcceptanceBundle,
    policy: &ComponentEvidencePolicy,
    root: &Path,
    artifacts: &BTreeMap<String, PathBuf>,
) -> Result<()> {
    for component in &bundle.component_gates {
        let id = format!("component:{}:evidence", component.id);
        let report: ComponentEvidenceReport = parse_source_artifact(
            root,
            required_source(artifacts, &id)?,
            MAXIMUM_FRAGMENT_BYTES,
        )?;
        validate_component_report_binding(bundle, component, policy, &report)?;
    }
    Ok(())
}

fn validate_component_report_binding(
    bundle: &FinalAcceptanceBundle,
    component: &ComponentGateEvidence,
    policy: &ComponentEvidencePolicy,
    report: &ComponentEvidenceReport,
) -> Result<()> {
    validate_component_evidence_report(policy, &bundle.component_evidence_policy_digest, report)?;
    if report.component_id != component.id
        || report.decision != component.decision
        || report.source_revision != component.source_revision
        || report.candidate_image_digest.as_deref() != Some(&component.candidate_image_digest)
        || report.candidate_binary_digest.is_some()
    {
        bail!("component evidence report differs from its final fragment");
    }
    Ok(())
}

fn parse_component_fragments(
    root: &Path,
    fragments: Vec<ComponentFragmentSource>,
    artifacts: &BTreeMap<String, PathBuf>,
) -> Result<Vec<ComponentGateEvidence>> {
    if fragments.len() != REQUIRED_FINAL_COMPONENT_GATES.len() {
        bail!("final bundle component fragment set is incomplete");
    }
    let required = REQUIRED_FINAL_COMPONENT_GATES
        .iter()
        .copied()
        .collect::<BTreeSet<_>>();
    let mut parsed = BTreeMap::new();
    let mut used_paths = artifacts
        .values()
        .map(|path| portable_relative_identity(path))
        .collect::<Result<BTreeSet<_>>>()?;
    for source in fragments {
        let fragment_path = portable_relative_identity(&source.relative_path)?;
        if !required.contains(source.id.as_str())
            || parsed.contains_key(&source.id)
            || !used_paths.insert(fragment_path)
        {
            bail!("invalid final bundle component fragment identity");
        }
        let fragment: ComponentGateEvidence =
            parse_source_artifact(root, &source.relative_path, MAXIMUM_FRAGMENT_BYTES)?;
        if fragment.id != source.id || fragment.decision != ReleaseGateDecision::Pass {
            bail!("final bundle component fragment is not a matching PASS result");
        }
        parsed.insert(source.id, fragment);
    }
    let mut ordered = Vec::with_capacity(REQUIRED_FINAL_COMPONENT_GATES.len());
    for id in REQUIRED_FINAL_COMPONENT_GATES {
        ordered.push(
            parsed
                .remove(id)
                .ok_or_else(|| anyhow!("final bundle component fragment is missing"))?,
        );
    }
    Ok(ordered)
}

fn validate_artifact_sources(
    root: &Path,
    artifacts: Vec<SourceArtifact>,
) -> Result<BTreeMap<String, PathBuf>> {
    if artifacts.is_empty() || artifacts.len() > MAXIMUM_ARTIFACTS {
        bail!("invalid final bundle artifact cardinality");
    }
    let mut by_id = BTreeMap::new();
    let mut portable_paths = BTreeSet::new();
    for artifact in artifacts {
        if !valid_artifact_id(&artifact.id)
            || by_id.contains_key(&artifact.id)
            || !portable_paths.insert(portable_relative_identity(&artifact.relative_path)?)
        {
            bail!("invalid or duplicate final bundle artifact binding");
        }
        validate_source_path(root, &artifact.relative_path)?;
        by_id.insert(artifact.id, artifact.relative_path);
    }
    Ok(by_id)
}

fn materialize_assembly(prepared: PreparedAssembly) -> Result<usize> {
    let artifact_root = prepared.output_root.join("artifacts");
    fs::create_dir(&artifact_root).context("final bundle artifact root could not be created")?;
    let mut bindings = Vec::with_capacity(prepared.source_artifacts.len());
    for (id, source_relative) in &prepared.source_artifacts {
        let output_relative = deterministic_output_path(id)?;
        let destination = artifact_root.join(&output_relative);
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent).context("final bundle directory could not be created")?;
        }
        let actual_digest = copy_stable_source(
            &prepared.source_root,
            source_relative,
            &destination,
            MAXIMUM_ARTIFACT_BYTES,
        )?;
        if actual_digest != prepared.expected_digests[id] {
            bail!("final bundle artifact digest does not match its binding");
        }
        bindings.push(ArtifactBinding {
            id: id.clone(),
            relative_path: portable_relative_identity(&output_relative)?,
        });
    }
    verify_materialized_structures(&artifact_root, &bindings, &prepared.bundle)?;
    if evaluate_final_acceptance(&prepared.bundle)?.decision != ReleaseGateDecision::Pass {
        bail!("materialized final bundle is not ready for final verification");
    }
    let final_input = FinalAcceptanceInput {
        schema_version: FINAL_ACCEPTANCE_SCHEMA_VERSION,
        bundle: prepared.bundle,
        artifacts: bindings,
    };
    write_canonical_json_new(
        &prepared.output_root.join("final-bundle.json"),
        &final_input,
    )?;
    Ok(final_input.artifacts.len())
}

fn verify_materialized_structures(
    root: &Path,
    bindings: &[ArtifactBinding],
    bundle: &FinalAcceptanceBundle,
) -> Result<()> {
    let paths = bindings
        .iter()
        .map(|binding| {
            (
                binding.id.as_str(),
                Path::new(binding.relative_path.as_str()),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let binding: AcceptanceEvidenceBinding = parse_direct_artifact(
        &root.join(required_binding(&paths, "acceptance-binding")?),
        MAXIMUM_STRUCTURED_BYTES,
    )?;
    let policy: ReleaseEvidencePolicy = parse_direct_artifact(
        &root.join(required_binding(&paths, "release-policy")?),
        MAXIMUM_STRUCTURED_BYTES,
    )?;
    let evidence: ReleaseEvidence = parse_direct_artifact(
        &root.join(required_binding(&paths, "release-evidence")?),
        MAXIMUM_STRUCTURED_BYTES,
    )?;
    let component_policy: ComponentEvidencePolicy = parse_direct_artifact(
        &root.join(required_binding(&paths, "component-evidence-policy")?),
        MAXIMUM_FRAGMENT_BYTES,
    )?;
    validate_component_evidence_policy(&component_policy)?;
    if binding != bundle.binding
        || policy != bundle.release_policy
        || evidence != bundle.release_evidence
    {
        bail!("materialized final bundle structured artifact changed");
    }
    for component in &bundle.component_gates {
        let evidence_id = format!("component:{}:evidence", component.id);
        let report: ComponentEvidenceReport = parse_direct_artifact(
            &root.join(required_binding(&paths, &evidence_id)?),
            MAXIMUM_FRAGMENT_BYTES,
        )?;
        validate_component_report_binding(bundle, component, &component_policy, &report)?;
        let id = format!("component:{}:signature-verification", component.id);
        let result: ComponentSignatureVerificationResult = parse_direct_artifact(
            &root.join(required_binding(&paths, &id)?),
            MAXIMUM_FRAGMENT_BYTES,
        )?;
        verify_signature_result(
            component,
            &result,
            &bundle.acceptance_binding_digest,
            &bundle.release_policy_digest,
            &bundle.release_evidence_digest,
        )?;
    }
    Ok(())
}

fn verify_signature_result(
    component: &ComponentGateEvidence,
    result: &ComponentSignatureVerificationResult,
    acceptance_binding_digest: &str,
    release_policy_digest: &str,
    release_evidence_digest: &str,
) -> Result<()> {
    if result.schema_version != 1
        || !result.verified
        || result.component_id != component.id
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
        bail!("component signature verification result is cross-bound or invalid");
    }
    Ok(())
}

fn expected_artifact_digests(bundle: &FinalAcceptanceBundle) -> Result<BTreeMap<String, String>> {
    let provenance = &bundle.binding.provenance;
    let mut expected = BTreeMap::from([
        (
            "acceptance-binding".to_owned(),
            bundle.acceptance_binding_digest.clone(),
        ),
        (
            "component-evidence-policy".to_owned(),
            bundle.component_evidence_policy_digest.clone(),
        ),
        (
            "release-policy".to_owned(),
            bundle.release_policy_digest.clone(),
        ),
        (
            "release-evidence".to_owned(),
            bundle.release_evidence_digest.clone(),
        ),
        ("sbom".to_owned(), provenance.sbom_digest.clone()),
        (
            "hosted-build-attestation".to_owned(),
            provenance.hosted_build_attestation_digest.clone(),
        ),
        (
            "measurement-environment".to_owned(),
            provenance.measurement_environment_digest.clone(),
        ),
        (
            "distributed-run-manifest".to_owned(),
            provenance.distributed_run_manifest_digest.clone(),
        ),
        (
            "hosted-build-evidence".to_owned(),
            bundle.binding.hosted_build.evidence_digest.clone(),
        ),
        (
            "measurement-environment-evidence".to_owned(),
            bundle
                .binding
                .measurement_environment
                .evidence_digest
                .clone(),
        ),
        (
            "distributed-run-evidence".to_owned(),
            bundle.binding.distributed_run.evidence_digest.clone(),
        ),
    ]);
    for (index, node) in bundle.binding.distributed_run.nodes.iter().enumerate() {
        insert_expected(
            &mut expected,
            format!("distributed-node:{index}:environment"),
            node.environment_digest.clone(),
        )?;
    }
    for component in &bundle.component_gates {
        insert_component_digests(&mut expected, component)?;
    }
    Ok(expected)
}

fn insert_component_digests(
    expected: &mut BTreeMap<String, String>,
    component: &ComponentGateEvidence,
) -> Result<()> {
    let prefix = format!("component:{}", component.id);
    for (suffix, digest) in [
        ("evidence", &component.evidence_digest),
        ("signature", &component.signature_digest),
        (
            "signature-verification",
            &component.signature_verification_digest,
        ),
        ("verifier-binary", &component.verifier_binary_digest),
        ("verification-policy", &component.verification_policy_digest),
        ("trust-root", &component.trust_root_digest),
    ] {
        insert_expected(expected, format!("{prefix}:{suffix}"), digest.clone())?;
    }
    Ok(())
}

fn insert_expected(
    expected: &mut BTreeMap<String, String>,
    id: String,
    digest: String,
) -> Result<()> {
    if !valid_artifact_id(&id) || expected.insert(id, digest).is_some() {
        bail!("invalid final bundle artifact identity");
    }
    Ok(())
}

fn deterministic_output_path(id: &str) -> Result<PathBuf> {
    let path = match id {
        "acceptance-binding" => "common/acceptance-binding.json".to_owned(),
        "component-evidence-policy" => "common/component-evidence-policy.json".to_owned(),
        "release-policy" => "common/release-policy.json".to_owned(),
        "release-evidence" => "common/release-evidence.json".to_owned(),
        "sbom" => "provenance/sbom.bin".to_owned(),
        "hosted-build-attestation" => "provenance/hosted-build-attestation.bin".to_owned(),
        "measurement-environment" => "provenance/measurement-environment.bin".to_owned(),
        "distributed-run-manifest" => "provenance/distributed-run-manifest.bin".to_owned(),
        "hosted-build-evidence" => "provenance/hosted-build-evidence.bin".to_owned(),
        "measurement-environment-evidence" => {
            "provenance/measurement-environment-evidence.bin".to_owned()
        }
        "distributed-run-evidence" => "provenance/distributed-run-evidence.bin".to_owned(),
        _ => dynamic_output_path(id)?,
    };
    let result = PathBuf::from(path);
    portable_relative_identity(&result)?;
    Ok(result)
}

fn dynamic_output_path(id: &str) -> Result<String> {
    if let Some(index) = id
        .strip_prefix("distributed-node:")
        .and_then(|value| value.strip_suffix(":environment"))
    {
        let index = index
            .parse::<usize>()
            .map_err(|_| anyhow!("invalid distributed node artifact identity"))?;
        return Ok(format!("nodes/{index:03}-environment.bin"));
    }
    let Some(rest) = id.strip_prefix("component:") else {
        bail!("unknown final bundle artifact identity");
    };
    let Some((component, suffix)) = rest.split_once(':') else {
        bail!("invalid component artifact identity");
    };
    if !REQUIRED_FINAL_COMPONENT_GATES.contains(&component) {
        bail!("unknown component artifact identity");
    }
    let name = match suffix {
        "evidence" => "evidence.json",
        "signature" => "signature.bundle",
        "signature-verification" => "signature-verification-result.json",
        "verifier-binary" => "verifier.bin",
        "verification-policy" => "verification-policy.json",
        "trust-root" => "trust-root.json",
        _ => bail!("unknown component artifact role"),
    };
    Ok(format!("components/{component}/{name}"))
}

fn required_source<'a>(artifacts: &'a BTreeMap<String, PathBuf>, id: &str) -> Result<&'a Path> {
    artifacts
        .get(id)
        .map(PathBuf::as_path)
        .ok_or_else(|| anyhow!("required final bundle artifact is missing"))
}

fn required_binding<'a>(artifacts: &'a BTreeMap<&str, &Path>, id: &str) -> Result<&'a Path> {
    artifacts
        .get(id)
        .copied()
        .ok_or_else(|| anyhow!("materialized final bundle artifact is missing"))
}

fn parse_source_artifact<T: for<'de> Deserialize<'de>>(
    root: &Path,
    relative: &Path,
    maximum_bytes: u64,
) -> Result<T> {
    let body = read_confined_source(root, relative, maximum_bytes)?;
    serde_json::from_slice(&body).context("final bundle structured source is invalid")
}

fn parse_direct_artifact<T: for<'de> Deserialize<'de>>(
    path: &Path,
    maximum_bytes: u64,
) -> Result<T> {
    let body = read_bounded_input(path, maximum_bytes)?;
    serde_json::from_slice(&body).context("materialized final bundle artifact is invalid")
}

fn digest_source(root: &Path, relative: &Path, maximum_bytes: u64) -> Result<String> {
    let body = read_confined_source(root, relative, maximum_bytes)?;
    Ok(format!("sha256:{:x}", Sha256::digest(body)))
}

fn read_confined_source(root: &Path, relative: &Path, maximum_bytes: u64) -> Result<Vec<u8>> {
    let path = validate_source_path(root, relative)?;
    let body = read_bounded_input(&path, maximum_bytes)?;
    validate_source_path(root, relative)?;
    Ok(body)
}

fn read_bounded_input(path: &Path, maximum_bytes: u64) -> Result<Vec<u8>> {
    read_stable_bounded_regular_file(path, maximum_bytes, "final bundle bounded input")
}

fn copy_stable_source(
    root: &Path,
    relative: &Path,
    destination: &Path,
    maximum_bytes: u64,
) -> Result<String> {
    let source_path = validate_source_path(root, relative)?;
    let mut source = File::open(source_path).context("final bundle source is unavailable")?;
    let metadata = source.metadata()?;
    if metadata.len() == 0 || metadata.len() > maximum_bytes {
        bail!("final bundle source size is invalid");
    }
    let mut destination_file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)
        .context("final bundle artifact could not be created")?;
    let first_digest =
        stream_digest_and_copy(&mut source, Some(&mut destination_file), maximum_bytes)?;
    destination_file.sync_all()?;
    if destination_file.metadata()?.len() != metadata.len()
        || source.metadata()?.len() != metadata.len()
    {
        bail!("final bundle source changed during copy");
    }
    source.seek(SeekFrom::Start(0))?;
    let second_digest = stream_digest_and_copy(&mut source, None, maximum_bytes)?;
    let final_source_path = validate_source_path(root, relative)?;
    if first_digest != second_digest || fs::metadata(final_source_path)?.len() != metadata.len() {
        bail!("final bundle source changed during copy");
    }
    drop(destination_file);
    let destination_digest = digest_stable_bounded_regular_file(
        destination,
        maximum_bytes,
        "materialized final bundle artifact",
    )?;
    if destination_digest != first_digest {
        bail!("materialized final bundle artifact differs from its source");
    }
    Ok(first_digest)
}

fn stream_digest_and_copy(
    source: &mut File,
    mut destination: Option<&mut File>,
    maximum_bytes: u64,
) -> Result<String> {
    if maximum_bytes == 0 {
        bail!("final bundle source size limit is invalid");
    }
    let mut digest = Sha256::new();
    let mut buffer = vec![0_u8; 64 * 1024];
    let mut read_bytes = 0_u64;
    loop {
        let count = source.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        read_bytes = read_bytes
            .checked_add(count as u64)
            .ok_or_else(|| anyhow!("final bundle source is too large"))?;
        if read_bytes > maximum_bytes {
            bail!("final bundle source is too large");
        }
        digest.update(&buffer[..count]);
        if let Some(output) = &mut destination {
            output.write_all(&buffer[..count])?;
        }
    }
    Ok(format!("sha256:{:x}", digest.finalize()))
}

fn canonical_regular_directory(path: &Path) -> Result<PathBuf> {
    let metadata = fs::symlink_metadata(path).context("final bundle source root is unavailable")?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        bail!("final bundle source root is invalid");
    }
    fs::canonicalize(path).context("final bundle source root is unavailable")
}

fn validate_new_output(source_root: &Path, output: &Path) -> Result<PathBuf> {
    if output.exists() {
        bail!("final bundle output already exists");
    }
    let parent = output
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let canonical_parent =
        fs::canonicalize(parent).context("final bundle output parent is unavailable")?;
    let name = output
        .file_name()
        .ok_or_else(|| anyhow!("final bundle output name is invalid"))?;
    if !valid_path_segment(name) {
        bail!("final bundle output name is invalid");
    }
    let candidate = canonical_parent.join(name);
    if candidate.starts_with(source_root) || source_root.starts_with(&candidate) {
        bail!("final bundle output overlaps its source root");
    }
    Ok(candidate)
}

fn validate_source_path(root: &Path, relative: &Path) -> Result<PathBuf> {
    portable_relative_identity(relative)?;
    let mut current = root.to_path_buf();
    for component in relative.components() {
        let Component::Normal(segment) = component else {
            bail!("final bundle source path is invalid");
        };
        current.push(segment);
        let metadata =
            fs::symlink_metadata(&current).context("final bundle source path is unavailable")?;
        if metadata.file_type().is_symlink() {
            bail!("final bundle source path contains a symlink");
        }
    }
    if !fs::metadata(&current)?.is_file() {
        bail!("final bundle source path is not a regular file");
    }
    Ok(current)
}

fn portable_relative_identity(path: &Path) -> Result<String> {
    if path.as_os_str().is_empty() || path.is_absolute() {
        bail!("final bundle relative path is invalid");
    }
    let mut segments = Vec::new();
    for component in path.components() {
        let Component::Normal(segment) = component else {
            bail!("final bundle relative path is invalid");
        };
        if !valid_path_segment(segment) {
            bail!("final bundle path segment is invalid");
        }
        segments.push(segment.to_string_lossy().to_ascii_lowercase());
    }
    if segments.is_empty() || segments.len() > MAXIMUM_PATH_DEPTH {
        bail!("final bundle relative path depth is invalid");
    }
    Ok(segments.join("/"))
}

fn valid_path_segment(segment: &std::ffi::OsStr) -> bool {
    let Some(segment) = segment.to_str() else {
        return false;
    };
    if segment.is_empty()
        || segment.len() > 255
        || segment.ends_with('.')
        || !segment
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    {
        return false;
    }
    let basename = segment.split('.').next().unwrap_or_default();
    !matches!(
        basename.to_ascii_lowercase().as_str(),
        "con"
            | "prn"
            | "aux"
            | "nul"
            | "com1"
            | "com2"
            | "com3"
            | "com4"
            | "com5"
            | "com6"
            | "com7"
            | "com8"
            | "com9"
            | "lpt1"
            | "lpt2"
            | "lpt3"
            | "lpt4"
            | "lpt5"
            | "lpt6"
            | "lpt7"
            | "lpt8"
            | "lpt9"
    )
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

fn write_canonical_json_new<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let mut body = serde_json::to_vec_pretty(value)?;
    body.push(b'\n');
    if body.len() > MAXIMUM_FINAL_INPUT_BYTES {
        bail!("assembled final bundle input exceeds its limit");
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .context("final bundle input could not be created")?;
    file.write_all(&body)?;
    file.sync_all()?;
    drop(file);
    let persisted = read_stable_bounded_regular_file(
        path,
        u64::try_from(MAXIMUM_FINAL_INPUT_BYTES)?,
        "materialized final bundle input",
    )?;
    if persisted != body {
        bail!("materialized final bundle input differs after persistence");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tastegeo_compat_tests::component_evidence::{
        COMPONENT_POLICY_REVISION, ComponentCheckPolicy, ComponentCheckReport,
        REQUIRED_COMPONENT_CHECKS,
    };
    use tastegeo_compat_tests::{
        BoundEvidenceManifest, DistributedEvidenceManifest, DistributedNodeEvidence,
        EvidenceProvenance, FaultEvidence, WorkloadEvidence,
    };

    struct TestCommonDigests {
        binding: String,
        release_policy: String,
        release_evidence: String,
        component_policy: String,
    }

    #[test]
    fn final_bundle_stream_copy_never_writes_beyond_its_ceiling() {
        let root = std::env::temp_dir().join(format!(
            "tastegeo-bundle-copy-ceiling-{}",
            std::process::id()
        ));
        let source_path = root.join("source.bin");
        let destination_path = root.join("destination.bin");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir(&root).unwrap();
        fs::write(&source_path, [0_u8; 9]).unwrap();
        let mut source = File::open(&source_path).unwrap();
        let mut destination = File::create(&destination_path).unwrap();
        assert!(stream_digest_and_copy(&mut source, Some(&mut destination), 8).is_err());
        assert!(destination.metadata().unwrap().len() <= 8);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_previous_missing_duplicate_and_unknown_schema() {
        assert!(serde_json::from_str::<AssemblyManifest>(r#"{"schema_version":0}"#).is_err());
        assert!(serde_json::from_str::<AssemblyManifest>(r#"{"schema_version":1}"#).is_err());
        assert!(
            serde_json::from_str::<AssemblyManifest>(
                r#"{"schema_version":1,"schema_version":1,"component_fragments":[],"artifacts":[]}"#
            )
            .is_err()
        );
        assert!(
            serde_json::from_str::<AssemblyManifest>(
                r#"{"schema_version":1,"component_fragments":[],"artifacts":[],"extra":true}"#
            )
            .is_err()
        );
    }

    #[test]
    fn creates_unique_portable_deterministic_paths() {
        let mut ids = vec![
            "acceptance-binding".to_owned(),
            "component-evidence-policy".to_owned(),
            "release-policy".to_owned(),
            "release-evidence".to_owned(),
            "sbom".to_owned(),
            "hosted-build-attestation".to_owned(),
            "measurement-environment".to_owned(),
            "distributed-run-manifest".to_owned(),
            "hosted-build-evidence".to_owned(),
            "measurement-environment-evidence".to_owned(),
            "distributed-run-evidence".to_owned(),
            "distributed-node:0:environment".to_owned(),
            "distributed-node:1:environment".to_owned(),
        ];
        for component in REQUIRED_FINAL_COMPONENT_GATES {
            for suffix in [
                "evidence",
                "signature",
                "signature-verification",
                "verifier-binary",
                "verification-policy",
                "trust-root",
            ] {
                ids.push(format!("component:{component}:{suffix}"));
            }
        }
        let paths = ids
            .iter()
            .map(|id| deterministic_output_path(id).unwrap())
            .collect::<Vec<_>>();
        let identities = paths
            .iter()
            .map(|path| portable_relative_identity(path).unwrap())
            .collect::<BTreeSet<_>>();
        assert_eq!(paths.len(), identities.len());
        let serialized_binding = serde_json::to_string(&ArtifactBinding {
            id: "acceptance-binding".to_owned(),
            relative_path: portable_relative_identity(&paths[0]).unwrap(),
        })
        .unwrap();
        assert!(serialized_binding.contains("common/acceptance-binding.json"));
        assert!(!serialized_binding.contains("\\\\"));
        assert!(deterministic_output_path("component:security:unknown").is_err());
        assert!(deterministic_output_path("distributed-node:x:environment").is_err());
    }

    #[test]
    fn rejects_unsafe_paths_and_existing_output() {
        for path in ["../evidence", "CON", "name with space", "a/b:stream"] {
            assert!(portable_relative_identity(Path::new(path)).is_err());
        }
        let root = std::env::temp_dir().join(format!(
            "tastegeo-bundle-assembler-paths-{}",
            std::process::id()
        ));
        let source = root.join("source");
        let output = root.join("output");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&source).unwrap();
        fs::create_dir(&output).unwrap();
        let canonical_source = canonical_regular_directory(&source).unwrap();
        assert!(validate_new_output(&canonical_source, &output).is_err());
        assert!(validate_new_output(&canonical_source, &source.join("nested")).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn identity_safe_cleanup_preserves_a_replacement_directory() {
        let root =
            std::env::temp_dir().join(format!("tastegeo-bundle-cleanup-{}", std::process::id()));
        let output = root.join("output");
        let displaced = root.join("displaced");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&output).unwrap();
        fs::write(output.join("created.json"), b"created").unwrap();
        let created_identity = Handle::from_path(&output).unwrap();
        let replacement_path = output.clone();
        let displaced_path = displaced.clone();
        cleanup_output_if_identity_matches_with_hook(&output, &created_identity, move || {
            fs::rename(&replacement_path, &displaced_path).unwrap();
            fs::create_dir(&replacement_path).unwrap();
            fs::write(replacement_path.join("sentinel.txt"), b"replacement").unwrap();
        });
        assert_eq!(
            fs::read(output.join("sentinel.txt")).unwrap(),
            b"replacement"
        );
        assert_eq!(
            fs::read(displaced.join("created.json")).unwrap(),
            b"created"
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_cross_bound_component_signature_result() {
        let digest = |byte: char| format!("sha256:{}", byte.to_string().repeat(64));
        let component = ComponentGateEvidence {
            id: "security".to_owned(),
            decision: ReleaseGateDecision::Pass,
            source_revision: "1".repeat(40),
            candidate_image_digest: digest('2'),
            evidence_digest: digest('3'),
            signature_digest: digest('4'),
            signature_verification_digest: digest('5'),
            verifier_id: "sigstore-cosign-v3".to_owned(),
            verifier_binary_digest: digest('6'),
            verification_policy_digest: digest('7'),
            trust_root_digest: digest('8'),
        };
        let binding = digest('a');
        let policy = digest('b');
        let evidence = digest('c');
        let mut result = ComponentSignatureVerificationResult {
            schema_version: 1,
            component_id: component.id.clone(),
            verified: true,
            decision: component.decision,
            source_revision: component.source_revision.clone(),
            candidate_image_digest: component.candidate_image_digest.clone(),
            evidence_digest: component.evidence_digest.clone(),
            signature_digest: component.signature_digest.clone(),
            acceptance_binding_digest: binding.clone(),
            release_policy_digest: policy.clone(),
            release_evidence_digest: evidence.clone(),
            verifier_id: component.verifier_id.clone(),
            verifier_binary_digest: component.verifier_binary_digest.clone(),
            verification_policy_digest: component.verification_policy_digest.clone(),
            trust_root_digest: component.trust_root_digest.clone(),
        };
        verify_signature_result(&component, &result, &binding, &policy, &evidence).unwrap();
        result.acceptance_binding_digest = digest('d');
        assert!(
            verify_signature_result(&component, &result, &binding, &policy, &evidence).is_err()
        );
    }

    #[test]
    fn assembles_complete_exact_bundle_and_detects_source_mutation() {
        let root = std::env::temp_dir().join(format!(
            "tastegeo-bundle-assembler-complete-{}",
            std::process::id()
        ));
        let source = root.join("source");
        let output = root.join("output");
        let changed_output = root.join("changed-output");
        let manifest_path = root.join("assembly.json");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&source).unwrap();
        let manifest = complete_test_source(&source);
        fs::write(&manifest_path, serde_json::to_vec(&manifest).unwrap()).unwrap();

        let arguments = Arguments {
            manifest: manifest_path.clone(),
            source_root: source.clone(),
            output: output.clone(),
        };
        let prepared = prepare_assembly(&arguments).unwrap();
        fs::create_dir(&output).unwrap();
        assert_eq!(materialize_assembly(prepared).unwrap(), 67);
        let final_input = fs::read_to_string(output.join("final-bundle.json")).unwrap();
        assert!(final_input.contains("\"schema_version\": 4"));
        assert!(final_input.contains("components/security/evidence.json"));
        assert!(!final_input.contains("\\\\"));

        let changed_arguments = Arguments {
            manifest: manifest_path,
            source_root: source.clone(),
            output: changed_output.clone(),
        };
        let changed = prepare_assembly(&changed_arguments).unwrap();
        fs::write(source.join("components/security/evidence.json"), b"changed").unwrap();
        fs::create_dir(&changed_output).unwrap();
        assert!(materialize_assembly(changed).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    fn complete_test_source(root: &Path) -> AssemblyManifest {
        let mut artifacts = Vec::new();
        let mut fragments = Vec::new();
        let hosted = add_test_artifact(
            root,
            &mut artifacts,
            "hosted-build-attestation",
            "provenance/hosted-build-attestation.bin",
            b"hosted-build",
        );
        add_test_artifact(
            root,
            &mut artifacts,
            "hosted-build-evidence",
            "provenance/hosted-build-evidence.bin",
            b"hosted-build",
        );
        let measurement = add_test_artifact(
            root,
            &mut artifacts,
            "measurement-environment",
            "provenance/measurement-environment.bin",
            b"measurement",
        );
        add_test_artifact(
            root,
            &mut artifacts,
            "measurement-environment-evidence",
            "provenance/measurement-environment-evidence.bin",
            b"measurement",
        );
        let distributed = add_test_artifact(
            root,
            &mut artifacts,
            "distributed-run-manifest",
            "provenance/distributed-run-manifest.bin",
            b"distributed",
        );
        add_test_artifact(
            root,
            &mut artifacts,
            "distributed-run-evidence",
            "provenance/distributed-run-evidence.bin",
            b"distributed",
        );
        let sbom = add_test_artifact(root, &mut artifacts, "sbom", "provenance/sbom.bin", b"sbom");
        let node_a = add_test_artifact(
            root,
            &mut artifacts,
            "distributed-node:0:environment",
            "nodes/node-a.bin",
            b"node-a",
        );
        let node_b = add_test_artifact(
            root,
            &mut artifacts,
            "distributed-node:1:environment",
            "nodes/node-b.bin",
            b"node-b",
        );
        let provenance = test_provenance(sbom, hosted, measurement, distributed);
        let evidence = test_release_evidence(provenance.clone());
        let policy = test_release_policy();
        let binding = test_binding(provenance, node_a, node_b);
        let binding_digest = add_test_json_artifact(
            root,
            &mut artifacts,
            "acceptance-binding",
            "common/acceptance-binding.json",
            &binding,
        );
        let policy_digest = add_test_json_artifact(
            root,
            &mut artifacts,
            "release-policy",
            "common/release-policy.json",
            &policy,
        );
        let evidence_digest = add_test_json_artifact(
            root,
            &mut artifacts,
            "release-evidence",
            "common/release-evidence.json",
            &evidence,
        );
        let common = TestCommonDigests {
            binding: binding_digest,
            release_policy: policy_digest,
            release_evidence: evidence_digest,
            component_policy: add_test_component_policy(root, &mut artifacts),
        };
        for component in REQUIRED_FINAL_COMPONENT_GATES {
            add_test_component(root, &mut artifacts, &mut fragments, component, &common);
        }
        AssemblyManifest {
            schema_version: 1,
            component_fragments: fragments,
            artifacts,
        }
    }

    fn add_test_component(
        root: &Path,
        artifacts: &mut Vec<SourceArtifact>,
        fragments: &mut Vec<ComponentFragmentSource>,
        id: &str,
        common: &TestCommonDigests,
    ) {
        let base = format!("components/{id}");
        let required_checks = REQUIRED_COMPONENT_CHECKS
            .iter()
            .find_map(|(component, checks)| (*component == id).then_some(*checks))
            .unwrap();
        let report = ComponentEvidenceReport {
            schema_version: 1,
            component_id: id.to_owned(),
            decision: ReleaseGateDecision::Pass,
            source_revision: "a".repeat(40),
            candidate_image_digest: Some(format!("sha256:{}", "b".repeat(64))),
            candidate_binary_digest: None,
            policy_revision: COMPONENT_POLICY_REVISION.to_owned(),
            policy_digest: common.component_policy.clone(),
            check_count: required_checks.len(),
            checks: required_checks
                .iter()
                .map(|check| ComponentCheckReport {
                    id: (*check).to_owned(),
                    evidence_digest: format!(
                        "sha256:{:x}",
                        Sha256::digest(format!("{id}:{check}").as_bytes())
                    ),
                })
                .collect(),
        };
        let evidence = add_test_json_artifact(
            root,
            artifacts,
            &format!("component:{id}:evidence"),
            &format!("{base}/evidence.json"),
            &report,
        );
        let signature = add_test_artifact(
            root,
            artifacts,
            &format!("component:{id}:signature"),
            &format!("{base}/signature.bundle"),
            format!("signature-{id}").as_bytes(),
        );
        let verifier = add_test_artifact(
            root,
            artifacts,
            &format!("component:{id}:verifier-binary"),
            &format!("{base}/verifier.bin"),
            format!("verifier-{id}").as_bytes(),
        );
        let verification_policy = add_test_artifact(
            root,
            artifacts,
            &format!("component:{id}:verification-policy"),
            &format!("{base}/verification-policy.json"),
            format!("policy-{id}").as_bytes(),
        );
        let trust_root = add_test_artifact(
            root,
            artifacts,
            &format!("component:{id}:trust-root"),
            &format!("{base}/trust-root.json"),
            format!("trust-{id}").as_bytes(),
        );
        let result = test_signature_result(
            id,
            &evidence,
            &signature,
            &common.binding,
            &common.release_policy,
            &common.release_evidence,
            &verifier,
            &verification_policy,
            &trust_root,
        );
        let result_digest = add_test_json_artifact(
            root,
            artifacts,
            &format!("component:{id}:signature-verification"),
            &format!("{base}/signature-verification-result.json"),
            &result,
        );
        let fragment = ComponentGateEvidence {
            id: id.to_owned(),
            decision: ReleaseGateDecision::Pass,
            source_revision: "a".repeat(40),
            candidate_image_digest: format!("sha256:{}", "b".repeat(64)),
            evidence_digest: evidence,
            signature_digest: signature,
            signature_verification_digest: result_digest,
            verifier_id: "component-verifier-v1".to_owned(),
            verifier_binary_digest: verifier,
            verification_policy_digest: verification_policy,
            trust_root_digest: trust_root,
        };
        let fragment_path = PathBuf::from(format!("{base}/component-fragment.json"));
        write_test_json(root, &fragment_path, &fragment);
        fragments.push(ComponentFragmentSource {
            id: id.to_owned(),
            relative_path: fragment_path,
        });
    }

    fn add_test_component_policy(root: &Path, artifacts: &mut Vec<SourceArtifact>) -> String {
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
        add_test_json_artifact(
            root,
            artifacts,
            "component-evidence-policy",
            "common/component-evidence-policy.json",
            &policy,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn test_signature_result(
        id: &str,
        evidence: &str,
        signature: &str,
        binding: &str,
        policy: &str,
        release_evidence: &str,
        verifier: &str,
        verification_policy: &str,
        trust_root: &str,
    ) -> serde_json::Value {
        serde_json::json!({
            "schema_version": 1,
            "component_id": id,
            "verified": true,
            "decision": "pass",
            "source_revision": "a".repeat(40),
            "candidate_image_digest": format!("sha256:{}", "b".repeat(64)),
            "evidence_digest": evidence,
            "signature_digest": signature,
            "acceptance_binding_digest": binding,
            "release_policy_digest": policy,
            "release_evidence_digest": release_evidence,
            "verifier_id": "component-verifier-v1",
            "verifier_binary_digest": verifier,
            "verification_policy_digest": verification_policy,
            "trust_root_digest": trust_root,
        })
    }

    fn add_test_artifact(
        root: &Path,
        artifacts: &mut Vec<SourceArtifact>,
        id: &str,
        relative: &str,
        body: &[u8],
    ) -> String {
        let relative_path = PathBuf::from(relative);
        let path = root.join(&relative_path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, body).unwrap();
        artifacts.push(SourceArtifact {
            id: id.to_owned(),
            relative_path,
        });
        format!("sha256:{:x}", Sha256::digest(body))
    }

    fn add_test_json_artifact<T: Serialize>(
        root: &Path,
        artifacts: &mut Vec<SourceArtifact>,
        id: &str,
        relative: &str,
        value: &T,
    ) -> String {
        let body = serde_json::to_vec(value).unwrap();
        add_test_artifact(root, artifacts, id, relative, &body)
    }

    fn write_test_json<T: Serialize>(root: &Path, relative: &Path, value: &T) {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, serde_json::to_vec(value).unwrap()).unwrap();
    }

    fn test_provenance(
        sbom: String,
        hosted: String,
        measurement: String,
        distributed: String,
    ) -> EvidenceProvenance {
        EvidenceProvenance {
            source_revision: "a".repeat(40),
            toolchain: "rust-test".to_owned(),
            candidate_image_digest: format!("sha256:{}", "b".repeat(64)),
            fixture_manifest_revision: "c".repeat(64),
            policy_revision: "release-policy-v1".to_owned(),
            sbom_digest: sbom,
            hosted_build_attestation_digest: hosted,
            measurement_environment_digest: measurement,
            distributed_run_manifest_digest: distributed,
            independent_node_count: 2,
        }
    }

    fn test_binding(
        provenance: EvidenceProvenance,
        node_a: String,
        node_b: String,
    ) -> AcceptanceEvidenceBinding {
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
                        environment_digest: node_a,
                    },
                    DistributedNodeEvidence {
                        node_id: "node-b".to_owned(),
                        environment_digest: node_b,
                    },
                ],
            },
            provenance,
        }
    }

    fn test_release_policy() -> ReleaseEvidencePolicy {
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

    fn test_release_evidence(provenance: EvidenceProvenance) -> ReleaseEvidence {
        ReleaseEvidence {
            provenance,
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
            reference_latency_microseconds: vec![100; 4],
            reference_ttfb_microseconds: vec![50; 4],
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
            reference_reload_microseconds: vec![100; 4],
            candidate_reload_microseconds: vec![100, 110, 120, 130],
            reference_database_query_microseconds: vec![100; 4],
            candidate_database_query_microseconds: vec![100, 110, 120, 130],
            reference_peak_database_connections: 10,
            candidate_peak_database_connections: 12,
            reference_eligible_filter_count: 10,
            reference_pushed_filter_count: 8,
            candidate_eligible_filter_count: 10,
            candidate_pushed_filter_count: 8,
            reference_cache_hit_microseconds: vec![50; 3],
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
}
