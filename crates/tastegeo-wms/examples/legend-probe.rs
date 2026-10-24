//! Offline diagnostic: data directory, captured request matrix, output directory.
use std::path::PathBuf;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    if args.len() != 3 {
        return Err("expected data-dir matrix.json output-dir".into());
    }
    let catalog = tastegeo_catalog::import_geoserver_data_dir(&args[0], 1024 * 1024)?.catalog;
    let data: serde_json::Value = serde_json::from_slice(&std::fs::read(&args[1])?)?;
    std::fs::create_dir_all(&args[2])?;
    let mut rows = Vec::new();
    for (index, c) in data["cases"].as_array().ok_or("cases")?.iter().enumerate() {
        if c["operation"] != "GetLegendGraphic" {
            continue;
        }
        let mut query = form_urlencoded::Serializer::new(String::new());
        for (k, v) in c["query"].as_object().ok_or("query")? {
            query.append_pair(k, v.as_str().ok_or("string")?);
        }
        let context = tastegeo_ogc_common::RequestContext::from_query(
            "legend-probe".into(),
            query.finish().as_bytes(),
        )?;
        let limits = tastegeo_wms::LegendLimits {
            max_width: 4096,
            max_height: 4096,
            max_pixels: 16_777_216,
            max_commands: 1000,
            max_output_bytes: 32 * 1024 * 1024,
            raster: tastegeo_render::RasterLimits {
                antialias: true,
                max_pixel_operations: 100_000_000,
                max_symbol_size: 256,
                max_labels: 1000,
            },
            jpeg_quality: 90,
        };
        let result = (|| -> Result<_, Box<dyn std::error::Error>> {
            let plan = tastegeo_wms::plan_legend(&context, &catalog, limits)?;
            let mut style = tastegeo_style::Style {
                name: None,
                rules: Vec::new(),
            };
            for name in &plan.source_styles {
                let raw = catalog.styles[name].source.as_bytes();
                style.rules.extend(
                    tastegeo_style::parse_sld(raw, tastegeo_style::ParseLimits::default())?.rules,
                );
            }
            let image = tastegeo_wms::execute_legend(&plan, &style, limits)?;
            let file = format!("legend-{index}.png");
            std::fs::write(args[2].join(&file), image.body)?;
            Ok(file)
        })();
        rows.push(serde_json::json!({"id":c["id"],"index":index,"file":result.as_ref().ok(),"error":result.err().map(|e|e.to_string())}));
    }
    std::fs::write(
        args[2].join("results.json"),
        serde_json::to_vec_pretty(&rows)?,
    )?;
    Ok(())
}
