#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;

use anyhow::Result;
use clap::Parser;
use compat_tests::{
    ReleaseEvidence, ReleaseEvidencePolicy, ReleaseGateDecision, evaluate_release_evidence,
};
use serde::Deserialize;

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
    schema_version: u8,
    policy: ReleaseEvidencePolicy,
    evidence: ReleaseEvidence,
}

fn main() -> Result<()> {
    let arguments = Arguments::parse();
    let input: ReleaseEvidenceInput = serde_json::from_slice(&fs::read(arguments.input)?)?;
    if input.schema_version != 3 {
        anyhow::bail!("unsupported release evidence input schema");
    }
    let report = evaluate_release_evidence(&input.policy, &input.evidence)?;
    let body = serde_json::to_vec_pretty(&report)?;
    if let Some(output) = arguments.output {
        fs::write(output, &body)?;
    }
    println!("{}", String::from_utf8(body)?);
    match report.decision {
        ReleaseGateDecision::Pass => Ok(()),
        ReleaseGateDecision::Fail => std::process::exit(2),
        ReleaseGateDecision::Hold => std::process::exit(3),
    }
}
