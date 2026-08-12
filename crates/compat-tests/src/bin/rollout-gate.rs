#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;

use anyhow::Result;
use clap::Parser;
use compat_tests::{
    RolloutAction, RolloutObservation, RolloutPolicy, RolloutStage, evaluate_rollout,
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
struct RolloutInput {
    schema_version: u8,
    stage: RolloutStage,
    policy: RolloutPolicy,
    observations: Vec<RolloutObservation>,
}

fn main() -> Result<()> {
    let arguments = Arguments::parse();
    let input: RolloutInput = serde_json::from_slice(&fs::read(arguments.input)?)?;
    if input.schema_version != 1 {
        anyhow::bail!("unsupported rollout input schema");
    }
    let report = evaluate_rollout(input.stage, &input.policy, &input.observations)?;
    let body = serde_json::to_vec_pretty(&report)?;
    if let Some(output) = arguments.output {
        fs::write(output, &body)?;
    }
    println!("{}", String::from_utf8(body)?);
    match report.action {
        RolloutAction::Advance => Ok(()),
        RolloutAction::Rollback => std::process::exit(2),
        RolloutAction::Hold => std::process::exit(3),
    }
}
