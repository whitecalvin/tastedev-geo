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
