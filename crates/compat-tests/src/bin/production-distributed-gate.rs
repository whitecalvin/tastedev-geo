#![forbid(unsafe_code)]

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::Parser;
use compat_tests::ReleaseGateDecision;
use compat_tests::production_distributed::{
    ProductionDistributedEvidence, ProductionDistributedPolicy, evaluate_production_distributed,
};
use serde::Deserialize;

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
struct Input {
    schema_version: u8,
    policy: ProductionDistributedPolicy,
    evidence: ProductionDistributedEvidence,
}

fn main() -> Result<()> {
    let arguments = Arguments::parse();
    let metadata = fs::metadata(&arguments.input).context("distributed input is missing")?;
    if !metadata.is_file() || metadata.len() == 0 || metadata.len() > MAXIMUM_INPUT_BYTES {
        bail!("distributed input size is invalid");
    }
    let input: Input = serde_json::from_slice(&fs::read(&arguments.input)?)?;
    if input.schema_version != 2 {
        bail!("unsupported production distributed input schema");
    }
    let report = evaluate_production_distributed(&input.policy, &input.evidence)?;
    let body = serde_json::to_vec_pretty(&report)?;
    persist_passing_report(arguments.output.as_deref(), &body, report.decision)?;
    println!("{}", String::from_utf8(body)?);
    match report.decision {
        ReleaseGateDecision::Pass => Ok(()),
        ReleaseGateDecision::Fail => std::process::exit(2),
        ReleaseGateDecision::Hold => std::process::exit(3),
    }
}

fn persist_passing_report(
    output: Option<&Path>,
    body: &[u8],
    decision: ReleaseGateDecision,
) -> Result<()> {
    if decision == ReleaseGateDecision::Pass
        && let Some(output) = output
    {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(output)
            .context("production distributed report already exists or cannot be created")?;
        file.write_all(body)?;
        file.sync_all()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    #[test]
    fn persists_only_a_passing_report_without_overwrite() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "tastegeo-production-distributed-{}-{nonce}.json",
            std::process::id()
        ));
        assert!(!path.exists());
        persist_passing_report(Some(&path), b"hold", ReleaseGateDecision::Hold).unwrap();
        assert!(!path.exists());
        persist_passing_report(Some(&path), b"pass", ReleaseGateDecision::Pass).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"pass");
        assert!(persist_passing_report(Some(&path), b"again", ReleaseGateDecision::Pass).is_err());
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn checked_in_operator_template_is_hold_and_creates_no_report() {
        let template = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/production-distributed-input.template.json");
        let input: Input = serde_json::from_slice(&fs::read(template).unwrap()).unwrap();
        assert_eq!(input.schema_version, 2);
        let report = evaluate_production_distributed(&input.policy, &input.evidence).unwrap();
        assert_eq!(report.decision, ReleaseGateDecision::Hold);
        assert_eq!(report.schema_version, 2);
    }
}
