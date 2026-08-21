#![forbid(unsafe_code)]

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::Parser;
use compat_tests::ReleaseGateDecision;
use compat_tests::native_ffi_audit::{NativeFfiAuditInput, evaluate_native_ffi_audit_input};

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
    let metadata = fs::metadata(&arguments.input).context("native/FFI audit input is missing")?;
    if !metadata.is_file() || metadata.len() == 0 || metadata.len() > MAXIMUM_INPUT_BYTES {
        bail!("native/FFI audit input size is invalid");
    }
    let input: NativeFfiAuditInput = serde_json::from_slice(&fs::read(&arguments.input)?)?;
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
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(output)
            .context("native/FFI audit report already exists or cannot be created")?;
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
