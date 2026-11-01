use std::fs::File;

use futures_util::TryStreamExt;
use tastegeo_datastore_api::{QueryContext, RasterQuery, RasterStore, ResamplingMethod};
use tastegeo_geometry::Envelope;
use tastegeo_store_geotiff::GeoTiffStore;
use tiff::{
    encoder::{TiffEncoder, colortype::Gray32Float},
    tags::Tag,
};

#[tokio::test]
async fn odd_grid_reads_only_inside_samples_and_keeps_query_limits() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("odd.tif");
    let mut encoder = TiffEncoder::new(File::create(&path).unwrap()).unwrap();
    let mut image = encoder.new_image::<Gray32Float>(5, 3).unwrap();
    image
        .encoder()
        .write_tag(Tag::ModelPixelScaleTag, &[2.0_f64, 2.0, 0.0][..])
        .unwrap();
    image
        .encoder()
        .write_tag(
            Tag::ModelTiepointTag,
            &[0.0_f64, 0.0, 0.0, 0.0, 6.0, 0.0][..],
        )
        .unwrap();
    image
        .encoder()
        .write_tag(
            Tag::GeoKeyDirectoryTag,
            &[1_u16, 1, 0, 1, 2048, 0, 1, 4326][..],
        )
        .unwrap();
    image
        .write_data(&(0_u16..15).map(f32::from).collect::<Vec<_>>())
        .unwrap();
    drop(encoder);
    let store = GeoTiffStore::open(&path, "odd", 4096).unwrap();
    let context = QueryContext::new("read-grid", 0).with_max_pixels(6);
    let schema = store.coverage_schema(&context, "odd").await.unwrap();
    let query = RasterQuery {
        coverage_name: "odd".into(),
        crs: schema.crs,
        envelope: Envelope::new(0.0, -2.0, 12.0, 6.0),
        width: 3,
        height: 2,
        bands: vec![0],
        resampling: ResamplingMethod::NearestGrid,
    };
    let chunks = store
        .query_raster(&context, query.clone())
        .await
        .unwrap()
        .try_collect::<Vec<_>>()
        .await
        .unwrap();
    let values: Vec<_> = chunks[0]
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .map(|bytes| f32::from_le_bytes(*bytes))
        .collect();
    assert_eq!(values, [0.0, 2.0, 4.0, 10.0, 12.0, 14.0]);
    for bounds in [
        Envelope::new(-0.1, -2.0, 12.0, 6.0),
        Envelope::new(0.0, -2.0, 16.0, 6.0),
        Envelope::new(0.0, -7.0, 12.0, 6.0),
        Envelope::new(0.0, -2.0, 12.0, 6.1),
    ] {
        assert!(
            store
                .query_raster(
                    &context,
                    RasterQuery {
                        envelope: bounds,
                        ..query.clone()
                    }
                )
                .await
                .is_err()
        );
    }
    assert!(
        store
            .query_raster(
                &context,
                RasterQuery {
                    resampling: ResamplingMethod::Nearest,
                    ..query.clone()
                }
            )
            .await
            .is_err()
    );
    assert!(
        store
            .query_raster(&context.with_max_pixels(5), query)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn point_samples_and_equivalent_area_pixels_share_bounds_and_window_values() {
    let directory = tempfile::tempdir().unwrap();
    let mut stores = Vec::new();
    for (name, raster_type, tie) in [
        ("point", 2_u16, [3.0, 4.0, 0.0, 132.0, 30.0, 0.0]),
        ("area", 1_u16, [0.0, 0.0, 0.0, 125.0, 39.0, 0.0]),
    ] {
        let path = directory.path().join(format!("{name}.tif"));
        let mut encoder = TiffEncoder::new(File::create(&path).unwrap()).unwrap();
        let mut image = encoder.new_image::<Gray32Float>(5, 3).unwrap();
        image
            .encoder()
            .write_tag(Tag::ModelPixelScaleTag, &[2.0, 2.0, 0.0][..])
            .unwrap();
        image
            .encoder()
            .write_tag(Tag::ModelTiepointTag, &tie[..])
            .unwrap();
        image
            .encoder()
            .write_tag(
                Tag::GeoKeyDirectoryTag,
                &[1_u16, 1, 0, 2, 1025, 0, 1, raster_type, 2048, 0, 1, 4326][..],
            )
            .unwrap();
        image
            .write_data(&(0_u16..15).map(f32::from).collect::<Vec<_>>())
            .unwrap();
        drop(encoder);
        stores.push(GeoTiffStore::open(path, "coverage", 4096).unwrap());
    }
    let context = QueryContext::new("point-area-equivalence", 0).with_max_pixels(60);
    let expected = Envelope::new(125.0, 33.0, 135.0, 39.0);
    for resampling in [
        ResamplingMethod::Nearest,
        ResamplingMethod::Bilinear,
        ResamplingMethod::NearestGrid,
    ] {
        let mut results = Vec::new();
        for store in &stores {
            let schema = store.coverage_schema(&context, "coverage").await.unwrap();
            assert_eq!(schema.envelope, expected);
            let chunks = store
                .query_raster(
                    &context,
                    RasterQuery {
                        coverage_name: "coverage".into(),
                        crs: schema.crs,
                        envelope: expected,
                        width: 10,
                        height: 6,
                        bands: vec![0],
                        resampling,
                    },
                )
                .await
                .unwrap()
                .try_collect::<Vec<_>>()
                .await
                .unwrap();
            results.push(
                chunks
                    .into_iter()
                    .flat_map(|chunk| chunk.data)
                    .collect::<Vec<_>>(),
            );
        }
        assert_eq!(results[0], results[1]);
    }
}
