#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use anyhow::{Result, anyhow, bail};
use clap::Parser;
use compat_tests::{FinalAcceptanceBundle, ReleaseGateDecision, evaluate_final_acceptance};
use serde::{Deserialize, Deserializer, Serialize, de::Error as _};
use sha2::{Digest, Sha256};

const FINAL_ACCEPTANCE_SCHEMA_VERSION: u8 = 2;
const MAXIMUM_ARTIFACT_BYTES: u64 = 512 * 1024 * 1024;
const MAXIMUM_ARTIFACT_BINDINGS: usize = 512;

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
    let input: FinalAcceptanceInput = serde_json::from_slice(&fs::read(&arguments.input)?)?;
    if input.schema_version != FINAL_ACCEPTANCE_SCHEMA_VERSION {
        bail!("unsupported final acceptance input schema");
    }
    let report = evaluate_final_acceptance(&input.bundle)?;
    verify_artifacts(
        &arguments.artifact_root,
        &expected_artifact_digests(&input.bundle)?,
        &input.artifacts,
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
        validate_output_path(&arguments.artifact_root, &arguments.input, &output)?;
        fs::write(output, &body)?;
    }
    println!("{}", String::from_utf8(body)?);
    match decision {
        ReleaseGateDecision::Pass => Ok(()),
        ReleaseGateDecision::Fail => std::process::exit(2),
        ReleaseGateDecision::Hold => std::process::exit(3),
    }
}

fn validate_output_path(root: &Path, input: &Path, output: &Path) -> Result<()> {
    let canonical_root = fs::canonicalize(root)
        .map_err(|_| anyhow!("final acceptance artifact root is unavailable"))?;
    let canonical_input =
        fs::canonicalize(input).map_err(|_| anyhow!("final acceptance input is unavailable"))?;
    let canonical_output = if output.exists() {
        fs::canonicalize(output)
            .map_err(|_| anyhow!("final acceptance output path is unavailable"))?
    } else {
        let parent = output
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let canonical_parent = fs::canonicalize(parent)
            .map_err(|_| anyhow!("final acceptance output parent is unavailable"))?;
        let Some(name) = output.file_name() else {
            bail!("final acceptance output path is invalid");
        };
        canonical_parent.join(name)
    };
    if canonical_output == canonical_input || canonical_output.starts_with(canonical_root) {
        bail!("final acceptance output overlaps immutable input evidence");
    }
    Ok(())
}

fn expected_artifact_digests(bundle: &FinalAcceptanceBundle) -> Result<BTreeMap<String, String>> {
    let provenance = &bundle.binding.provenance;
    let mut expected = BTreeMap::new();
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
) -> Result<()> {
    if bindings.len() > MAXIMUM_ARTIFACT_BINDINGS || bindings.len() != expected.len() {
        bail!("final acceptance artifact set is incomplete");
    }
    let root_metadata = fs::symlink_metadata(root)
        .map_err(|_| anyhow!("final acceptance artifact root is unavailable"))?;
    if root_metadata.file_type().is_symlink() || !root_metadata.is_dir() {
        bail!("final acceptance artifact root is invalid");
    }
    let mut observed = BTreeSet::new();
    for binding in bindings {
        if !valid_artifact_id(&binding.id) || !observed.insert(binding.id.as_str()) {
            bail!("invalid final acceptance artifact binding");
        }
        let Some(expected_digest) = expected.get(&binding.id) else {
            bail!("unexpected final acceptance artifact binding");
        };
        let path = confined_regular_file(root, &binding.relative_path)?;
        if digest_file(&path)? != *expected_digest {
            bail!("final acceptance artifact digest differs from the bundle");
        }
    }
    if observed.len() != expected.len() {
        bail!("final acceptance artifact set is incomplete");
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

fn digest_file(path: &Path) -> Result<String> {
    let mut file =
        File::open(path).map_err(|_| anyhow!("final acceptance artifact is unavailable"))?;
    let metadata = file
        .metadata()
        .map_err(|_| anyhow!("final acceptance artifact is unavailable"))?;
    if !metadata.is_file() || metadata.len() == 0 || metadata.len() > MAXIMUM_ARTIFACT_BYTES {
        bail!("final acceptance artifact is invalid");
    }
    let mut digest = Sha256::new();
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
    }
    if bytes_read != metadata.len() {
        bail!("final acceptance artifact changed during verification");
    }
    Ok(format!("sha256:{:x}", digest.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(
            serde_json::from_str::<FinalAcceptanceInput>(
                r#"{"schema_version":2,"schema_version":2}"#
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
        let expected = BTreeMap::from([(
            "component:security:evidence".to_owned(),
            "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".to_owned(),
        )]);
        let binding = ArtifactBinding {
            id: "component:security:evidence".to_owned(),
            relative_path: PathBuf::from("evidence.json"),
        };
        verify_artifacts(&root, &expected, &[binding]).unwrap();

        let traversal = ArtifactBinding {
            id: "component:security:evidence".to_owned(),
            relative_path: PathBuf::from("..").join("evidence.json"),
        };
        assert!(verify_artifacts(&root, &expected, &[traversal]).is_err());
        fs::write(root.join("evidence.json"), b"changed").unwrap();
        let changed = ArtifactBinding {
            id: "component:security:evidence".to_owned(),
            relative_path: PathBuf::from("evidence.json"),
        };
        assert!(verify_artifacts(&root, &expected, &[changed]).is_err());
        assert!(
            validate_output_path(
                &root,
                &root.join("evidence.json"),
                &root.join("report.json")
            )
            .is_err()
        );
        fs::remove_dir_all(root).unwrap();
    }
}
