#![forbid(unsafe_code)]

#[cfg(test)]
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;
use clap::Parser;
use tastegeo_compat_tests::ReleaseGateDecision;
use tastegeo_compat_tests::bounded_evidence_file::{
    read_stable_bounded_regular_file, write_new_synced_verified_file,
};
use tastegeo_compat_tests::native_ffi_audit::{
    NativeFfiAuditInput, evaluate_native_ffi_audit_input,
};

const MAXIMUM_INPUT_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Parser)]
struct Arguments {
    #[arg(long)]
    input: PathBuf,
    #[arg(long)]
    output: Option<PathBuf>,
}

fn main() -> Result<()> {
    let arguments = Arguments::parse();
    let input_body = read_stable_bounded_regular_file(
        &arguments.input,
        MAXIMUM_INPUT_BYTES,
        "native/FFI audit input",
    )?;
    let input: NativeFfiAuditInput = serde_json::from_slice(&input_body)?;
    let report = evaluate_native_ffi_audit_input(&input)?;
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
        write_new_synced_verified_file(output, body, "native/FFI audit report")?;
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
            "tastegeo-native-ffi-audit-{}-{nonce}.json",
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
}
