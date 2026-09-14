#![forbid(unsafe_code)]

use anyhow::Result;
use clap::Parser;
#[cfg(test)]
use std::fs;
use std::path::{Path, PathBuf};
use tastegeo_compat_tests::ReleaseGateDecision;
use tastegeo_compat_tests::bounded_evidence_file::{
    read_stable_bounded_regular_file, write_new_synced_verified_file,
};
use tastegeo_compat_tests::production_rollout::{
    ProductionRolloutInput, evaluate_production_rollout_input,
};

#[derive(Debug, Parser)]
struct Arguments {
    #[arg(long)]
    input: PathBuf,
    #[arg(long)]
    output: Option<PathBuf>,
}
fn main() -> Result<()> {
    let args = Arguments::parse();
    let input_body =
        read_stable_bounded_regular_file(&args.input, 1024 * 1024, "production rollout input")?;
    let input: ProductionRolloutInput = serde_json::from_slice(&input_body)?;
    let report = evaluate_production_rollout_input(&input)?;
    let body = serde_json::to_vec_pretty(&report)?;
    persist(args.output.as_deref(), &body, report.decision)?;
    println!("{}", String::from_utf8(body)?);
    match report.decision {
        ReleaseGateDecision::Pass => Ok(()),
        ReleaseGateDecision::Fail => std::process::exit(2),
        ReleaseGateDecision::Hold => std::process::exit(3),
    }
}
fn persist(output: Option<&Path>, body: &[u8], decision: ReleaseGateDecision) -> Result<()> {
    if decision == ReleaseGateDecision::Pass
        && let Some(output) = output
    {
        write_new_synced_verified_file(output, body, "production rollout report")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};
    #[test]
    fn persists_only_pass_without_overwrite() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "tastegeo-production-rollout-{}-{nonce}.json",
            std::process::id()
        ));
        persist(Some(&path), b"hold", ReleaseGateDecision::Hold).unwrap();
        assert!(!path.exists());
        persist(Some(&path), b"pass", ReleaseGateDecision::Pass).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"pass");
        assert!(persist(Some(&path), b"again", ReleaseGateDecision::Pass).is_err());
        fs::remove_file(path).unwrap();
    }
}
