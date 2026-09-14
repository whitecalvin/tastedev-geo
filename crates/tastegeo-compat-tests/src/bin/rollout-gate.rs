#![forbid(unsafe_code)]

#[cfg(test)]
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;
use clap::Parser;
use serde::Deserialize;
use tastegeo_compat_tests::bounded_evidence_file::{
    read_stable_bounded_regular_file, write_new_synced_verified_file,
};
use tastegeo_compat_tests::{
    RolloutAction, RolloutObservation, RolloutPolicy, RolloutStage, evaluate_rollout,
};

const MAXIMUM_INPUT_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Parser)]
struct Arguments {
    #[arg(long)]
    input: PathBuf,
    #[arg(long)]
    output: Option<PathBuf>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RolloutInput {
    schema_version: u8,
    stage: RolloutStage,
    policy: RolloutPolicy,
    observations: Vec<RolloutObservation>,
}

fn main() -> Result<()> {
    let arguments = Arguments::parse();
    let input_body = read_bounded_input(&arguments.input)?;
    let input: RolloutInput = serde_json::from_slice(&input_body)?;
    if input.schema_version != 1 {
        anyhow::bail!("unsupported rollout input schema");
    }
    let report = evaluate_rollout(input.stage, &input.policy, &input.observations)?;
    let body = serde_json::to_vec_pretty(&report)?;
    persist_report(arguments.output.as_deref(), &body)?;
    println!("{}", String::from_utf8(body)?);
    match report.action {
        RolloutAction::Advance => Ok(()),
        RolloutAction::Rollback => std::process::exit(2),
        RolloutAction::Hold => std::process::exit(3),
    }
}

fn read_bounded_input(path: &Path) -> Result<Vec<u8>> {
    read_stable_bounded_regular_file(path, MAXIMUM_INPUT_BYTES, "rollout input")
}

fn persist_report(output: Option<&Path>, body: &[u8]) -> Result<()> {
    if let Some(output) = output {
        write_new_synced_verified_file(output, body, "rollout report")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temporary_path(label: &str) -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "tastegeo-rollout-gate-{label}-{}-{nonce}",
            std::process::id()
        ))
    }

    #[test]
    fn rollout_gate_report_is_create_new_and_synced() {
        let path = temporary_path("report.json");
        persist_report(Some(&path), b"advance").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"advance");
        assert!(persist_report(Some(&path), b"rollback").is_err());
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn rollout_gate_rejects_empty_oversized_and_non_regular_inputs() {
        let empty = temporary_path("empty.json");
        fs::write(&empty, []).unwrap();
        assert!(read_bounded_input(&empty).is_err());
        fs::remove_file(empty).unwrap();

        let oversized = temporary_path("oversized.json");
        let file = fs::File::create(&oversized).unwrap();
        file.set_len(MAXIMUM_INPUT_BYTES + 1).unwrap();
        assert!(read_bounded_input(&oversized).is_err());
        fs::remove_file(oversized).unwrap();

        let directory = temporary_path("directory");
        fs::create_dir(&directory).unwrap();
        assert!(read_bounded_input(&directory).is_err());
        fs::remove_dir(directory).unwrap();
    }
}
