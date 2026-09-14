#![forbid(unsafe_code)]

use std::path::PathBuf;

fn main() -> std::io::Result<()> {
    let mut arguments = std::env::args_os().skip(1);
    let root = PathBuf::from(
        arguments
            .next()
            .ok_or_else(|| std::io::Error::other("data directory argument is required"))?,
    );
    if arguments.next().is_some() || !root.is_absolute() {
        return Err(std::io::Error::other(
            "exactly one absolute data directory argument is required",
        ));
    }
    let imported = tastegeo_catalog::import_geoserver_data_dir(&root, 8 * 1024 * 1024)
        .map_err(|_| std::io::Error::other("catalog import admission failed"))?;
    let layer = "sf:PrimitiveGeoFeature";
    if !imported.catalog.layers.contains_key(layer) {
        return Err(std::io::Error::other("WMTS CITE layer is not published"));
    }
    let dimensions = imported
        .catalog
        .wmts_sample_dimensions
        .get(layer)
        .ok_or_else(|| std::io::Error::other("WMTS CITE dimensions are missing"))?;
    if dimensions.len() != 2
        || dimensions[0].identifier != "TIME"
        || dimensions[1].identifier != "ELEVATION"
        || dimensions
            .iter()
            .any(|dimension| dimension.values.len() < 2 || dimension.default.is_none())
    {
        return Err(std::io::Error::other(
            "WMTS CITE dimension contract is invalid",
        ));
    }
    println!("WMTS10_CITE_CATALOG_IMPORT=PASS");
    println!("WMTS10_CITE_PUBLISHED_LAYER=PASS");
    println!("WMTS10_CITE_DIMENSION_COUNT=2");
    Ok(())
}
