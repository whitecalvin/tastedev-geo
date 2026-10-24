//! The sample data directory shipped with the installers (`packaging/sample-data`, taken from
//! `GeoServer`'s release data) must import cleanly, so a fresh install shows the same sample
//! workspaces, layers and layer groups as `GeoServer`.

use std::path::Path;

#[test]
fn sample_data_dir_imports_geoserver_samples() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packaging/sample-data");
    let imported = tastegeo_catalog::import_geoserver_data_dir(&root, 1024 * 1024).unwrap();
    assert!(imported.issues.is_empty(), "{:?}", imported.issues);
    let catalog = &imported.catalog;
    assert_eq!(catalog.default_workspace.as_deref(), Some("ne"));
    assert_eq!(
        catalog.workspaces.keys().collect::<Vec<_>>(),
        ["ne", "nurc", "sf", "tiger", "topp"]
    );
    assert_eq!(catalog.stores.len(), 10);
    assert_eq!(catalog.layers.len(), 24);
    for layer in [
        "topp:states",
        "sf:sfdem",
        "tiger:tiger_roads",
        "nurc:mosaic",
        "ne:countries",
    ] {
        assert!(catalog.layers.contains_key(layer), "{layer}");
    }
    assert_eq!(
        catalog.layer_groups.keys().collect::<Vec<_>>(),
        ["ne:world", "spearfish", "tasmania", "tiger-ny"]
    );
    assert_eq!(catalog.styles.len(), 29);
    let image_resource = &catalog.layers["nurc:Img_Sample"].resource;
    assert_eq!(
        catalog.resource_metadata[image_resource]
            .coverage_native_format
            .as_deref(),
        Some("WorldImage")
    );
    let mosaic_resource = &catalog.layers["nurc:mosaic"].resource;
    assert_eq!(
        catalog.resource_metadata[mosaic_resource].coverage_output_transparent_color,
        Some([0, 0, 0])
    );
    for (layer, expected) in [
        ("nurc:Arc_Sample", vec!["precip30min"]),
        (
            "nurc:Img_Sample",
            vec!["Red_band", "Green_band", "Blue_band"],
        ),
        ("nurc:mosaic", vec!["RED_BAND", "GREEN_BAND", "BLUE_BAND"]),
    ] {
        let resource = &catalog.layers[layer].resource;
        assert_eq!(
            catalog.resource_metadata[resource].coverage_band_names,
            expected
        );
    }
}
