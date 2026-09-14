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
use tastegeo_compat_tests::{AcceptanceEvidenceBinding, validate_acceptance_evidence_binding};

const ACCEPTANCE_BINDING_SCHEMA_VERSION: u8 = 1;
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
struct AcceptanceBindingInput {
    #[serde(deserialize_with = "deserialize_schema_version")]
    schema_version: u8,
    binding: AcceptanceEvidenceBinding,
}

fn deserialize_schema_version<'de, D>(deserializer: D) -> Result<u8, D::Error>
where
    D: Deserializer<'de>,
{
    let version = u8::deserialize(deserializer)?;
    if version != ACCEPTANCE_BINDING_SCHEMA_VERSION {
        return Err(D::Error::custom(
            "unsupported acceptance binding input schema",
        ));
    }
    Ok(version)
}

fn main() -> Result<()> {
    let arguments = Arguments::parse();
    let input_body = read_bounded_regular_input(&arguments.input)?;
    let input: AcceptanceBindingInput = serde_json::from_slice(&input_body)?;
    if input.schema_version != ACCEPTANCE_BINDING_SCHEMA_VERSION {
        anyhow::bail!("unsupported acceptance binding input schema");
    }
    let report = validate_acceptance_evidence_binding(&input.binding)?;
    let body = serde_json::to_vec_pretty(&report)?;
    persist_report(arguments.output.as_deref(), &body)?;
    println!("{}", String::from_utf8(body)?);
    Ok(())
}

fn read_bounded_regular_input(path: &Path) -> Result<Vec<u8>> {
    read_stable_bounded_regular_file(path, MAXIMUM_INPUT_BYTES, "acceptance binding input")
}

fn persist_report(output: Option<&Path>, body: &[u8]) -> Result<()> {
    if let Some(output) = output {
        write_new_synced_verified_file(output, body, "acceptance binding report")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    #[test]
    fn rejects_previous_missing_and_duplicate_schema() {
        let previous =
            serde_json::from_str::<AcceptanceBindingInput>(r#"{"schema_version":0}"#).unwrap_err();
        assert!(
            previous
                .to_string()
                .contains("unsupported acceptance binding input schema")
        );
        assert!(serde_json::from_str::<AcceptanceBindingInput>(r#"{"schema_version":1}"#).is_err());
        assert!(
            serde_json::from_str::<AcceptanceBindingInput>(
                r#"{"schema_version":1,"schema_version":1}"#
            )
            .is_err()
        );
    }

    #[test]
    fn acceptance_binding_gate_rejects_empty_oversized_and_non_regular_inputs() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "tastegeo-acceptance-binding-input-{}-{nonce}",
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

    #[test]
    fn acceptance_binding_gate_report_is_create_new_and_synced() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "tastegeo-acceptance-binding-report-{}-{nonce}.json",
            std::process::id()
        ));
        persist_report(Some(&path), b"validated").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"validated");
        assert!(persist_report(Some(&path), b"again").is_err());
        fs::remove_file(path).unwrap();
    }
}
