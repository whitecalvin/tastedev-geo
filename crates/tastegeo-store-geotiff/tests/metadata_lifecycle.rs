use futures_util::TryStreamExt;
use std::path::Path;
use tastegeo_datastore_api::{QueryContext, RasterQuery, RasterStore, ResamplingMethod};
use tastegeo_geometry::Envelope;
use tastegeo_store_geotiff::GeoTiffStore;

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../resources/verification/confirmed-four-gaps-20261111/fixtures")
            .join(name),
    )
    .unwrap()
}
async fn values(store: &GeoTiffStore, envelope: Envelope, width: u32, height: u32) -> Vec<u8> {
    let ctx = QueryContext::new("metadata", 0);
    let schema = store.coverage_schema(&ctx, "grid").await.unwrap();
    store
        .query_raster(
            &ctx,
            RasterQuery {
                coverage_name: "grid".into(),
                envelope,
                crs: schema.crs,
                width,
                height,
                bands: vec![0],
                resampling: ResamplingMethod::Nearest,
            },
        )
        .await
        .unwrap()
        .try_collect::<Vec<_>>()
        .await
        .unwrap()
        .into_iter()
        .flat_map(|c| c.data)
        .collect()
}
#[tokio::test]
async fn transformed_pixel_centres_and_point_anchor_preserve_original_values() {
    for (name, anchor) in [("rotated.tif", 0.0), ("rotated-point.tif", 0.5)] {
        let store = GeoTiffStore::open_memory(fixture(name), "grid", 65536).unwrap();
        for y in 0..3u8 {
            for x in 0..4u8 {
                let gx = f64::from(x) + 0.5 - anchor;
                let gy = f64::from(y) + 0.5 - anchor;
                let wx = 100.0 + gx + 0.5 * gy;
                let wy = 40.0 + 0.25 * gx - gy;
                assert_eq!(
                    values(
                        &store,
                        Envelope::new(wx - 0.01, wy - 0.01, wx + 0.01, wy + 0.01),
                        1,
                        1
                    )
                    .await,
                    vec![1 + y * 4 + x]
                );
            }
        }
        let schema = store
            .coverage_schema(&QueryContext::new("bbox", 0), "grid")
            .await
            .unwrap();
        // A bounding-box corner outside the rotated footprint stays sparse, not edge-clamped.
        assert_eq!(
            values(
                &store,
                Envelope::new(
                    schema.envelope.min_x,
                    schema.envelope.min_y,
                    schema.envelope.min_x + 0.1,
                    schema.envelope.min_y + 0.1
                ),
                1,
                1
            )
            .await,
            [] as [u8; 0]
        );
    }
}
#[tokio::test]
async fn inline_user_defined_utm_resolves_complete_parameters() {
    let store = GeoTiffStore::open_memory(fixture("custom-utm.tif"), "grid", 65536).unwrap();
    let schema = store
        .coverage_schema(&QueryContext::new("custom", 0), "grid")
        .await
        .unwrap();
    assert_eq!(schema.crs, tastegeo_crs::CrsId::Epsg(32633));
    assert_eq!(
        values(&store, schema.envelope, 4, 3).await,
        (1u8..=12).collect::<Vec<_>>()
    );
}
#[tokio::test]
async fn a_file_that_names_no_crs_takes_the_declared_one_of_the_same_kind() {
    use tastegeo_crs::CrsId;
    let mut bytes = fixture("area.tif");
    let key = [2048u16, 0, 1, 4326].map(u16::to_le_bytes).concat();
    let at = bytes.windows(8).position(|part| part == key).unwrap();
    bytes[at + 6..at + 8].copy_from_slice(&32767u16.to_le_bytes());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.tif");
    std::fs::write(&path, bytes).unwrap();
    let open = |declared| tastegeo_store_geotiff::open_raster_file(&path, "grid", 65536, declared);
    assert!(open(None).is_err());
    assert!(open(Some(CrsId::Epsg(5179))).is_err(), "metres for degrees");
    let schema = open(Some(CrsId::Epsg(4326)))
        .unwrap()
        .coverage_schema(&QueryContext::new("declared", 0), "grid")
        .await
        .unwrap();
    assert_eq!(schema.crs, CrsId::Epsg(4326));
}
#[tokio::test]
async fn native_palette_retains_indices_and_exposes_exact_rgb() {
    let store = GeoTiffStore::open_memory(fixture("palette.tif"), "grid", 65536).unwrap();
    let ctx = QueryContext::new("palette", 0);
    let schema = store.coverage_schema(&ctx, "grid").await.unwrap();
    assert_eq!(
        &store.indexed_palette("grid").unwrap()[..4],
        &[
            [255, 0, 0, 255],
            [0, 255, 0, 255],
            [0, 0, 255, 255],
            [255, 255, 255, 255]
        ]
    );
    assert_eq!(
        values(&store, schema.envelope, 2, 2).await,
        vec![0, 1, 2, 3]
    );
}
#[tokio::test]
async fn changed_removed_and_same_byte_replaced_source_requires_explicit_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.tif");
    std::fs::write(&path, fixture("area.tif")).unwrap();
    let store = GeoTiffStore::open(&path, "grid", 65536).unwrap();
    let ctx = QueryContext::new("identity", 0);
    let schema = store.coverage_schema(&ctx, "grid").await.unwrap();
    let old = dir.path().join("old.tif");
    std::fs::rename(&path, &old).unwrap();
    std::fs::write(&path, fixture("area.tif")).unwrap();
    assert!(store.coverage_schema(&ctx, "grid").await.is_err());
    assert!(
        store
            .query_raster(
                &ctx,
                RasterQuery {
                    coverage_name: "grid".into(),
                    envelope: schema.envelope,
                    crs: schema.crs,
                    width: 4,
                    height: 3,
                    bands: vec![0],
                    resampling: ResamplingMethod::Nearest
                }
            )
            .await
            .is_err()
    );
    let reopened = GeoTiffStore::open(&path, "grid", 65536).unwrap();
    assert!(reopened.coverage_schema(&ctx, "grid").await.is_ok());
    std::fs::remove_file(&path).unwrap();
    assert!(reopened.coverage_schema(&ctx, "grid").await.is_err());
}

#[tokio::test]
async fn arcgrid_sidecar_addition_and_in_place_content_change_block_stale_metadata() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("grid.asc");
    let original = "ncols 2\nnrows 1\nxllcorner 0\nyllcorner 0\ncellsize 1\n1 2\n";
    std::fs::write(&path, original).unwrap();
    let ctx = QueryContext::new("arcguard", 0);
    let store = tastegeo_store_geotiff::open_arc_grid(
        &path,
        "grid".into(),
        65536,
        Some(tastegeo_crs::CrsId::Epsg(4326)),
    )
    .unwrap();
    std::fs::write(
        path.with_extension("prj"),
        "GEOGCS[\"WGS84\",AUTHORITY[\"EPSG\",\"4326\"]]",
    )
    .unwrap();
    assert!(store.coverage_schema(&ctx, "grid").await.is_err());
    let store = tastegeo_store_geotiff::open_arc_grid(&path, "grid".into(), 65536, None).unwrap();
    std::fs::write(&path, original.replace("1 2", "3 4")).unwrap();
    assert!(store.coverage_types(&ctx).await.is_err());
}

#[test]
fn missing_datum_uses_the_same_rejected_input_as_the_fixed_oracle() {
    let bytes=std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/verification/confirmed-four-gaps-20261111/reference-attempt2/fixtures/custom-utm.tif")).unwrap();
    assert!(GeoTiffStore::open_memory(bytes, "grid", 65536).is_err());
}
