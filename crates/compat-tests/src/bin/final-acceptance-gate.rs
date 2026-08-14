#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;

use anyhow::Result;
use clap::Parser;
use compat_tests::{FinalAcceptanceBundle, ReleaseGateDecision, evaluate_final_acceptance};
use serde::{Deserialize, Deserializer, de::Error as _};

const FINAL_ACCEPTANCE_SCHEMA_VERSION: u8 = 1;

#[derive(Debug, Parser)]
struct Arguments {
    #[arg(long)]
    input: PathBuf,
    #[arg(long)]
    output: Option<PathBuf>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FinalAcceptanceInput {
    #[serde(deserialize_with = "deserialize_schema_version")]
    schema_version: u8,
    bundle: FinalAcceptanceBundle,
}

fn deserialize_schema_version<'de, D>(deserializer: D) -> Result<u8, D::Error>
where
    D: Deserializer<'de>,
{
    let version = u8::deserialize(deserializer)?;
    if version != FINAL_ACCEPTANCE_SCHEMA_VERSION {
        return Err(D::Error::custom(
            "unsupported final acceptance input schema",
        ));
    }
    Ok(version)
}

fn main() -> Result<()> {
    let arguments = Arguments::parse();
    let input: FinalAcceptanceInput = serde_json::from_slice(&fs::read(arguments.input)?)?;
    if input.schema_version != FINAL_ACCEPTANCE_SCHEMA_VERSION {
        anyhow::bail!("unsupported final acceptance input schema");
    }
    let report = evaluate_final_acceptance(&input.bundle)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_previous_missing_and_duplicate_schema() {
        let previous =
            serde_json::from_str::<FinalAcceptanceInput>(r#"{"schema_version":0}"#).unwrap_err();
        assert!(
            previous
                .to_string()
                .contains("unsupported final acceptance input schema")
        );
        assert!(serde_json::from_str::<FinalAcceptanceInput>(r#"{"schema_version":1}"#).is_err());
        assert!(
            serde_json::from_str::<FinalAcceptanceInput>(
                r#"{"schema_version":1,"schema_version":1}"#
            )
            .is_err()
        );
    }
}
