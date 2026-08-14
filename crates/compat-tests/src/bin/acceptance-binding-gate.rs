#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;

use anyhow::Result;
use clap::Parser;
use compat_tests::{AcceptanceEvidenceBinding, validate_acceptance_evidence_binding};
use serde::{Deserialize, Deserializer, de::Error as _};

const ACCEPTANCE_BINDING_SCHEMA_VERSION: u8 = 1;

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
    let input: AcceptanceBindingInput = serde_json::from_slice(&fs::read(arguments.input)?)?;
    if input.schema_version != ACCEPTANCE_BINDING_SCHEMA_VERSION {
        anyhow::bail!("unsupported acceptance binding input schema");
    }
    let report = validate_acceptance_evidence_binding(&input.binding)?;
    let body = serde_json::to_vec_pretty(&report)?;
    if let Some(output) = arguments.output {
        fs::write(output, &body)?;
    }
    println!("{}", String::from_utf8(body)?);
    Ok(())
}

#[cfg(test)]
mod tests {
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
}
