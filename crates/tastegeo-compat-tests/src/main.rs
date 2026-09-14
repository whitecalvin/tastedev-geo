#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, ValueEnum};
use tastegeo_compat_tests::{
    ImageTolerance, compare_capabilities, compare_fixture_metadata, compare_geojson,
    compare_images_with_tolerance, compare_json, compare_ogc_exception, compare_xml,
    render_markdown_report,
};

#[derive(Debug, Clone, ValueEnum)]
enum Kind {
    Capabilities,
    Xml,
    Json,
    Geojson,
    Image,
    Geotiff,
    Metadata,
    OgcException,
}

#[derive(Debug, Parser)]
struct Arguments {
    #[arg(long, value_enum)]
    kind: Kind,
    #[arg(long)]
    reference: PathBuf,
    #[arg(long)]
    candidate: PathBuf,
    #[arg(long, default_value_t = 0.0)]
    numeric_tolerance: f64,
    #[arg(long, default_value_t = 0.0)]
    max_changed_fraction: f64,
    #[arg(long, default_value_t = 0.0)]
    max_mean_absolute_error: f64,
    #[arg(long, default_value_t = 1.0)]
    min_ssim: f64,
    #[arg(long)]
    markdown_report: Option<PathBuf>,
}

fn main() -> Result<()> {
    let arguments = Arguments::parse();
    let report = match arguments.kind {
        Kind::Capabilities => compare_capabilities(
            &fs::read_to_string(&arguments.reference)?,
            &fs::read_to_string(&arguments.candidate)?,
        )?,
        Kind::Image => compare_images_with_tolerance(
            &arguments.reference,
            &arguments.candidate,
            ImageTolerance {
                max_changed_fraction: arguments.max_changed_fraction,
                max_mean_absolute_error: arguments.max_mean_absolute_error,
                min_ssim: arguments.min_ssim,
            },
        )?,
        Kind::Geotiff => tastegeo_compat_tests::compare_geotiff(
            &arguments.reference,
            &arguments.candidate,
            arguments.numeric_tolerance,
        )?,
        Kind::Xml => compare_xml(
            &fs::read_to_string(&arguments.reference)?,
            &fs::read_to_string(&arguments.candidate)?,
        )?,
        Kind::Json => compare_json(
            &fs::read_to_string(&arguments.reference)?,
            &fs::read_to_string(&arguments.candidate)?,
            arguments.numeric_tolerance,
        )?,
        Kind::Geojson => compare_geojson(
            &fs::read_to_string(&arguments.reference)?,
            &fs::read_to_string(&arguments.candidate)?,
            arguments.numeric_tolerance,
        )?,
        Kind::Metadata => compare_fixture_metadata(
            &fs::read_to_string(&arguments.reference)?,
            &fs::read_to_string(&arguments.candidate)?,
        )?,
        Kind::OgcException => compare_ogc_exception(
            &fs::read_to_string(&arguments.reference)?,
            &fs::read_to_string(&arguments.candidate)?,
        )?,
    };
    if let Some(path) = arguments.markdown_report {
        fs::write(
            path,
            render_markdown_report("Compatibility comparison", std::slice::from_ref(&report)),
        )?;
    }
    println!("{}", serde_json::to_string_pretty(&report)?);
    if report.equal {
        Ok(())
    } else {
        std::process::exit(1)
    }
}
