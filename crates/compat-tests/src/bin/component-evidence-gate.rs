#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};
use clap::Parser;
use compat_tests::ReleaseGateDecision;
use compat_tests::component_evidence::{
    COMPONENT_EVIDENCE_SCHEMA_VERSION, ComponentCheckEvidence, ComponentEvidenceInput,
    ComponentEvidencePolicy, ComponentEvidenceReport, evaluate_component_evidence,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};

const MAXIMUM_INPUT_BYTES: u64 = 1024 * 1024;
const MAXIMUM_POLICY_BYTES: u64 = 1024 * 1024;
const MAXIMUM_EVIDENCE_BYTES: u64 = 128 * 1024 * 1024;
const MAXIMUM_CHECKS: usize = 32;
const MAXIMUM_TREE_ENTRIES: usize = 256;
const MAXIMUM_PATH_DEPTH: usize = 16;

#[derive(Debug, Parser)]
struct Arguments {
    #[arg(long)]
    input: PathBuf,
    #[arg(long)]
    policy: PathBuf,
    #[arg(long)]
    artifact_root: PathBuf,
    #[arg(long)]
    output: Option<PathBuf>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ComponentEvidenceGateInput {
    schema_version: u8,
    component_id: String,
    source_revision: String,
    candidate_image_digest: String,
    checks: Vec<ComponentCheckArtifact>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ComponentCheckArtifact {
    id: String,
    decision: ReleaseGateDecision,
    evidence_digest: String,
    relative_path: PathBuf,
}

#[derive(Debug, PartialEq, Eq)]
struct ArtifactInventory {
    files: BTreeMap<String, String>,
    directories: BTreeSet<String>,
}

fn main() -> Result<()> {
    let arguments = Arguments::parse();
    let input_bytes = read_bounded_regular_file(&arguments.input, MAXIMUM_INPUT_BYTES)?;
    let policy_bytes = read_bounded_regular_file(&arguments.policy, MAXIMUM_POLICY_BYTES)?;
    let input: ComponentEvidenceGateInput =
        serde_json::from_slice(&input_bytes).context("component evidence gate input is invalid")?;
    let policy: ComponentEvidencePolicy =
        serde_json::from_slice(&policy_bytes).context("component evidence policy is invalid")?;
    if input.schema_version != COMPONENT_EVIDENCE_SCHEMA_VERSION {
        bail!("unsupported component evidence gate schema");
    }
    let policy_digest = format!("sha256:{:x}", Sha256::digest(&policy_bytes));
    let canonical_root = canonical_regular_directory(&arguments.artifact_root)?;
    let (evidence, expected_inventory) = validate_check_bindings(&canonical_root, input)?;
    if inventory_artifacts(&canonical_root)? != expected_inventory {
        bail!("component evidence artifact inventory is not exact");
    }
    let report = evaluate_component_evidence(&policy, &policy_digest, &evidence)?;
    if inventory_artifacts(&canonical_root)? != expected_inventory {
        bail!("component evidence artifacts changed during evaluation");
    }
    if let Some(output) = arguments.output {
        write_passing_report(
            report.decision,
            &canonical_root,
            &arguments.input,
            &arguments.policy,
            &output,
            &report,
        )?;
    }
    let mut body = serde_json::to_vec_pretty(&report)?;
    body.push(b'\n');
    print!("{}", String::from_utf8(body)?);
    match report.decision {
        ReleaseGateDecision::Pass => Ok(()),
        ReleaseGateDecision::Fail => std::process::exit(2),
        ReleaseGateDecision::Hold => std::process::exit(3),
    }
}

fn validate_check_bindings(
    root: &Path,
    input: ComponentEvidenceGateInput,
) -> Result<(ComponentEvidenceInput, ArtifactInventory)> {
    if input.checks.is_empty() || input.checks.len() > MAXIMUM_CHECKS {
        bail!("component evidence check cardinality is invalid");
    }
    let mut checks = Vec::with_capacity(input.checks.len());
    let mut files = BTreeMap::new();
    let mut directories = BTreeSet::new();
    let mut ids = BTreeSet::new();
    for check in input.checks {
        let identity = portable_relative_identity(&check.relative_path)?;
        if !ids.insert(check.id.clone()) || files.contains_key(&identity) {
            bail!("component evidence check binding is duplicated");
        }
        let path = confined_regular_file(root, &check.relative_path)?;
        let digest = digest_regular_file(&path, MAXIMUM_EVIDENCE_BYTES)?;
        if digest != check.evidence_digest {
            bail!("component check artifact digest does not match its binding");
        }
        add_parent_directories(&identity, &mut directories)?;
        files.insert(identity, digest);
        checks.push(ComponentCheckEvidence {
            id: check.id,
            decision: check.decision,
            evidence_digest: check.evidence_digest,
        });
    }
    let evidence = ComponentEvidenceInput {
        schema_version: input.schema_version,
        component_id: input.component_id,
        source_revision: input.source_revision,
        candidate_image_digest: input.candidate_image_digest,
        checks,
    };
    Ok((evidence, ArtifactInventory { files, directories }))
}

fn inventory_artifacts(root: &Path) -> Result<ArtifactInventory> {
    let mut files = BTreeMap::new();
    let mut directories = BTreeSet::new();
    let mut pending = vec![(root.to_path_buf(), PathBuf::new())];
    let mut entry_count = 0_usize;
    while let Some((directory, relative_directory)) = pending.pop() {
        let mut entries = fs::read_dir(&directory)
            .context("component evidence artifact directory is unavailable")?
            .collect::<std::io::Result<Vec<_>>>()?;
        entries.sort_by_key(std::fs::DirEntry::file_name);
        for entry in entries {
            entry_count = entry_count
                .checked_add(1)
                .ok_or_else(|| anyhow!("component evidence artifact inventory is too large"))?;
            if entry_count > MAXIMUM_TREE_ENTRIES {
                bail!("component evidence artifact inventory is too large");
            }
            let relative = relative_directory.join(entry.file_name());
            let identity = portable_relative_identity(&relative)?;
            let metadata = fs::symlink_metadata(entry.path())?;
            if metadata.file_type().is_symlink() {
                bail!("component evidence artifact inventory contains a symlink");
            }
            if metadata.is_dir() {
                if !directories.insert(identity) {
                    bail!("component evidence artifact directory alias is duplicated");
                }
                pending.push((entry.path(), relative));
            } else if metadata.is_file() {
                if files
                    .insert(
                        identity,
                        digest_regular_file(&entry.path(), MAXIMUM_EVIDENCE_BYTES)?,
                    )
                    .is_some()
                {
                    bail!("component evidence artifact path alias is duplicated");
                }
            } else {
                bail!("component evidence artifact inventory contains a special entry");
            }
        }
    }
    Ok(ArtifactInventory { files, directories })
}

fn add_parent_directories(path: &str, directories: &mut BTreeSet<String>) -> Result<()> {
    let segments = path.split('/').collect::<Vec<_>>();
    let mut parent = String::new();
    for segment in segments.iter().take(segments.len().saturating_sub(1)) {
        if !parent.is_empty() {
            parent.push('/');
        }
        parent.push_str(segment);
        directories.insert(parent.clone());
    }
    if directories.contains(path) {
        bail!("component evidence file and directory identities overlap");
    }
    Ok(())
}

fn write_passing_report(
    decision: ReleaseGateDecision,
    artifact_root: &Path,
    input: &Path,
    policy: &Path,
    output: &Path,
    report: &ComponentEvidenceReport,
) -> Result<()> {
    if decision != ReleaseGateDecision::Pass {
        return Ok(());
    }
    validate_output_path(artifact_root, input, policy, output)?;
    let mut body = serde_json::to_vec_pretty(report)?;
    body.push(b'\n');
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)
        .context("component evidence report could not be created")?;
    file.write_all(&body)?;
    file.sync_all()?;
    Ok(())
}

fn validate_output_path(root: &Path, input: &Path, policy: &Path, output: &Path) -> Result<()> {
    if output.exists() {
        bail!("component evidence output already exists");
    }
    let canonical_input = fs::canonicalize(input)?;
    let canonical_policy = fs::canonicalize(policy)?;
    let parent = output
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let canonical_parent = fs::canonicalize(parent)?;
    let name = output
        .file_name()
        .ok_or_else(|| anyhow!("component evidence output name is invalid"))?;
    if !valid_path_segment(name) {
        bail!("component evidence output name is invalid");
    }
    let candidate = canonical_parent.join(name);
    if candidate == canonical_input || candidate == canonical_policy || candidate.starts_with(root)
    {
        bail!("component evidence output overlaps immutable input");
    }
    Ok(())
}

fn canonical_regular_directory(path: &Path) -> Result<PathBuf> {
    let metadata = fs::symlink_metadata(path)?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        bail!("component evidence artifact root is invalid");
    }
    fs::canonicalize(path).context("component evidence artifact root is unavailable")
}

fn confined_regular_file(root: &Path, relative: &Path) -> Result<PathBuf> {
    portable_relative_identity(relative)?;
    let mut current = root.to_path_buf();
    for component in relative.components() {
        let Component::Normal(segment) = component else {
            bail!("component evidence artifact path is invalid");
        };
        current.push(segment);
        let metadata = fs::symlink_metadata(&current)?;
        if metadata.file_type().is_symlink() {
            bail!("component evidence artifact path contains a symlink");
        }
    }
    let metadata = fs::metadata(&current)?;
    if !metadata.is_file() || metadata.len() == 0 || metadata.len() > MAXIMUM_EVIDENCE_BYTES {
        bail!("component evidence artifact is invalid");
    }
    Ok(current)
}

fn read_bounded_regular_file(path: &Path, maximum_bytes: u64) -> Result<Vec<u8>> {
    let metadata = fs::symlink_metadata(path)?;
    if metadata.file_type().is_symlink()
        || !metadata.is_file()
        || metadata.len() == 0
        || metadata.len() > maximum_bytes
    {
        bail!("bounded component evidence input is invalid");
    }
    let mut file = File::open(path)?;
    let mut body = Vec::with_capacity(usize::try_from(metadata.len())?);
    Read::by_ref(&mut file)
        .take(maximum_bytes.saturating_add(1))
        .read_to_end(&mut body)?;
    if u64::try_from(body.len())? != metadata.len() || file.metadata()?.len() != metadata.len() {
        bail!("bounded component evidence input changed during reading");
    }
    Ok(body)
}

fn digest_regular_file(path: &Path, maximum_bytes: u64) -> Result<String> {
    let metadata = fs::symlink_metadata(path)?;
    if metadata.file_type().is_symlink()
        || !metadata.is_file()
        || metadata.len() == 0
        || metadata.len() > maximum_bytes
    {
        bail!("component evidence artifact is invalid");
    }
    let mut file = File::open(path)?;
    let mut digest = Sha256::new();
    let mut buffer = vec![0_u8; 64 * 1024];
    let mut read_bytes = 0_u64;
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        read_bytes = read_bytes
            .checked_add(count as u64)
            .ok_or_else(|| anyhow!("component evidence artifact is too large"))?;
        if read_bytes > maximum_bytes {
            bail!("component evidence artifact is too large");
        }
        digest.update(&buffer[..count]);
    }
    if read_bytes != metadata.len() || file.metadata()?.len() != metadata.len() {
        bail!("component evidence artifact changed during hashing");
    }
    Ok(format!("sha256:{:x}", digest.finalize()))
}

fn portable_relative_identity(path: &Path) -> Result<String> {
    if path.as_os_str().is_empty() || path.is_absolute() {
        bail!("component evidence relative path is invalid");
    }
    let mut segments = Vec::new();
    for component in path.components() {
        let Component::Normal(segment) = component else {
            bail!("component evidence relative path is invalid");
        };
        if !valid_path_segment(segment) {
            bail!("component evidence path segment is invalid");
        }
        segments.push(segment.to_string_lossy().to_ascii_lowercase());
    }
    if segments.is_empty() || segments.len() > MAXIMUM_PATH_DEPTH {
        bail!("component evidence relative path depth is invalid");
    }
    Ok(segments.join("/"))
}

fn valid_path_segment(segment: &std::ffi::OsStr) -> bool {
    let Some(value) = segment.to_str() else {
        return false;
    };
    if value.is_empty()
        || value.len() > 255
        || value.ends_with('.')
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    {
        return false;
    }
    let stem = value.split('.').next().unwrap_or_default();
    !matches!(
        stem.to_ascii_lowercase().as_str(),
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

#[cfg(test)]
mod tests {
    use super::*;
    use compat_tests::component_evidence::{
        COMPONENT_POLICY_REVISION, ComponentCheckPolicy, REQUIRED_COMPONENT_CHECKS,
    };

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
    fn pass_report_is_create_new_and_hold_report_is_not_persisted() {
        let root = std::env::temp_dir().join(format!(
            "tastegeo-component-evidence-output-{}",
            std::process::id()
        ));
        let artifacts = root.join("artifacts");
        let input = root.join("input.json");
        let policy_path = root.join("policy.json");
        let output = root.join("report.json");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&artifacts).unwrap();
        fs::write(&input, b"input").unwrap();
        fs::write(&policy_path, serde_json::to_vec(&policy()).unwrap()).unwrap();
        let report = ComponentEvidenceReport {
            schema_version: 1,
            component_id: "license-review".to_owned(),
            decision: ReleaseGateDecision::Hold,
            source_revision: "a".repeat(40),
            candidate_image_digest: format!("sha256:{}", "b".repeat(64)),
            policy_revision: COMPONENT_POLICY_REVISION.to_owned(),
            policy_digest: format!("sha256:{}", "c".repeat(64)),
            check_count: 0,
            checks: Vec::new(),
        };
        let canonical_root = canonical_regular_directory(&artifacts).unwrap();
        write_passing_report(
            report.decision,
            &canonical_root,
            &input,
            &policy_path,
            &output,
            &report,
        )
        .unwrap();
        assert!(!output.exists());
        let mut passing = report;
        passing.decision = ReleaseGateDecision::Pass;
        write_passing_report(
            passing.decision,
            &canonical_root,
            &input,
            &policy_path,
            &output,
            &passing,
        )
        .unwrap();
        assert!(output.exists());
        assert!(
            write_passing_report(
                passing.decision,
                &canonical_root,
                &input,
                &policy_path,
                &output,
                &passing,
            )
            .is_err()
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn exact_inventory_rejects_extra_and_mutated_artifacts() {
        let root = std::env::temp_dir().join(format!(
            "tastegeo-component-evidence-inventory-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir(&root).unwrap();
        fs::write(root.join("evidence.json"), b"evidence").unwrap();
        let digest = digest_regular_file(&root.join("evidence.json"), 1024).unwrap();
        let expected = ArtifactInventory {
            files: BTreeMap::from([("evidence.json".to_owned(), digest)]),
            directories: BTreeSet::new(),
        };
        assert_eq!(inventory_artifacts(&root).unwrap(), expected);
        fs::write(root.join("extra.json"), b"extra").unwrap();
        assert_ne!(inventory_artifacts(&root).unwrap(), expected);
        fs::remove_file(root.join("extra.json")).unwrap();
        fs::write(root.join("evidence.json"), b"mutated").unwrap();
        assert_ne!(inventory_artifacts(&root).unwrap(), expected);
        fs::remove_dir_all(root).unwrap();
    }
}
