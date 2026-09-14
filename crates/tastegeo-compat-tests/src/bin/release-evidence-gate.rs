#![forbid(unsafe_code)]

#[cfg(test)]
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;
use clap::Parser;
use serde::{Deserialize, Deserializer, de::Error as _};
use tastegeo_compat_tests::bounded_evidence_file::{
    read_stable_bounded_regular_file, write_new_synced_verified_file,
};
use tastegeo_compat_tests::{
    ReleaseEvidence, ReleaseEvidencePolicy, ReleaseGateDecision, evaluate_release_evidence,
};

const RELEASE_EVIDENCE_SCHEMA_VERSION: u8 = 3;
const MAXIMUM_INPUT_BYTES: u64 = 128 * 1024 * 1024;

#[derive(Debug, Parser)]
struct Arguments {
    #[arg(long)]
    input: PathBuf,
    #[arg(long)]
    output: Option<PathBuf>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReleaseEvidenceInput {
    #[serde(deserialize_with = "deserialize_schema_version")]
    schema_version: u8,
    policy: ReleaseEvidencePolicy,
    evidence: ReleaseEvidence,
}

fn deserialize_schema_version<'de, D>(deserializer: D) -> Result<u8, D::Error>
where
    D: Deserializer<'de>,
{
    let version = u8::deserialize(deserializer)?;
    if version != RELEASE_EVIDENCE_SCHEMA_VERSION {
        return Err(D::Error::custom(
            "unsupported release evidence input schema",
        ));
    }
    Ok(version)
}

fn main() -> Result<()> {
    let arguments = Arguments::parse();
    let input_body = read_bounded_regular_input(&arguments.input)?;
    let input: ReleaseEvidenceInput = serde_json::from_slice(&input_body)?;
    if input.schema_version != RELEASE_EVIDENCE_SCHEMA_VERSION {
        anyhow::bail!("unsupported release evidence input schema");
    }
    let report = evaluate_release_evidence(&input.policy, &input.evidence)?;
    let body = serde_json::to_vec_pretty(&report)?;
    persist_passing_report(arguments.output.as_deref(), &body, report.decision)?;
    println!("{}", String::from_utf8(body)?);
    match report.decision {
        ReleaseGateDecision::Pass => Ok(()),
        ReleaseGateDecision::Fail => std::process::exit(2),
        ReleaseGateDecision::Hold => std::process::exit(3),
    }
}

fn read_bounded_regular_input(path: &Path) -> Result<Vec<u8>> {
    read_stable_bounded_regular_file(path, MAXIMUM_INPUT_BYTES, "release evidence input")
}

fn persist_passing_report(
    output: Option<&Path>,
    body: &[u8],
    decision: ReleaseGateDecision,
) -> Result<()> {
    if decision == ReleaseGateDecision::Pass
        && let Some(output) = output
    {
        write_new_synced_verified_file(output, body, "release evidence report")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    #[test]
    fn rejects_previous_missing_and_duplicate_schema_before_evaluation() {
        let previous =
            serde_json::from_str::<ReleaseEvidenceInput>(r#"{"schema_version":2}"#).unwrap_err();
        assert!(
            previous
                .to_string()
                .contains("unsupported release evidence input schema")
        );

        assert!(serde_json::from_str::<ReleaseEvidenceInput>(r#"{"schema_version":3}"#).is_err());
        assert!(
            serde_json::from_str::<ReleaseEvidenceInput>(
                r#"{"schema_version":3,"schema_version":3}"#
            )
            .is_err()
        );
    }

    #[test]
    fn release_evidence_gate_persists_only_a_passing_report_without_overwrite() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "tastegeo-release-evidence-{}-{nonce}.json",
            std::process::id()
        ));
        assert!(!path.exists());
        persist_passing_report(Some(&path), b"hold", ReleaseGateDecision::Hold).unwrap();
        assert!(!path.exists());
        persist_passing_report(Some(&path), b"fail", ReleaseGateDecision::Fail).unwrap();
        assert!(!path.exists());
        persist_passing_report(Some(&path), b"pass", ReleaseGateDecision::Pass).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"pass");
        assert!(persist_passing_report(Some(&path), b"again", ReleaseGateDecision::Pass).is_err());
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn release_evidence_gate_rejects_empty_oversized_and_non_regular_inputs() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "tastegeo-release-evidence-input-{}-{nonce}",
            std::process::id()
        ));
        fs::create_dir(&root).unwrap();
        let input = root.join("input.json");
        let file = fs::File::create(&input).unwrap();
        assert!(read_bounded_regular_input(&input).is_err());
        file.set_len(MAXIMUM_INPUT_BYTES + 1).unwrap();
        assert!(read_bounded_regular_input(&input).is_err());
        assert!(read_bounded_regular_input(&root).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
