use super::*;
use crate::http_range::identity_tests::{Fault, Server};
use std::{
    io::Cursor,
    sync::atomic::Ordering,
    time::{Duration, Instant},
};
use tiff::encoder::{TiffEncoder, colortype::RGB8};

fn image(origin: f64, pixels: &[u8]) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    {
        let mut encoder = TiffEncoder::new(&mut bytes).unwrap();
        let mut image = encoder.new_image::<RGB8>(2, 1).unwrap();
        image
            .encoder()
            .write_tag(Tag::ModelPixelScaleTag, &[1_f64, 1., 0.][..])
            .unwrap();
        image
            .encoder()
            .write_tag(Tag::ModelTiepointTag, &[0_f64, 0., 0., origin, 6., 0.][..])
            .unwrap();
        image
            .encoder()
            .write_tag(
                Tag::GeoKeyDirectoryTag,
                &[1_u16, 1, 0, 1, 2048, 0, 1, 4326][..],
            )
            .unwrap();
        image.write_data(pixels).unwrap();
    }
    let result = bytes.into_inner();
    assert!(
        GeoTiffStore::open_memory(result.clone(), "local-control", 4096).is_ok(),
        "local TIFF fixture must be valid"
    );
    result
}
fn open(server: &Server) -> GeoTiffStore {
    let mut policy = Server::policy();
    policy.range_bytes = 64;
    GeoTiffStore::open_cog_for_test(server.url.clone(), "remote".into(), 4096, policy)
        .unwrap_or_else(|error| {
            panic!(
                "open failed: {error:?}; requests={:?}",
                server.requests.lock().unwrap()
            )
        })
}
fn query(schema: &CoverageSchema) -> RasterQuery {
    RasterQuery {
        coverage_name: schema.name.clone(),
        envelope: schema.envelope,
        crs: schema.crs,
        width: 2,
        height: 1,
        bands: vec![0],
        resampling: ResamplingMethod::Nearest,
    }
}
#[tokio::test]
async fn changed_source_cannot_publish_cached_schema_or_mix_pixels_after_reopen() {
    let first = image(5., &[10, 20, 30, 40, 50, 60]);
    let next = image(9., &[70, 80, 90, 100, 110, 120]);
    assert_eq!(first.len(), next.len());
    let server = Server::new(first);
    let store = open(&server);
    let clone = store.clone();
    let context = QueryContext::new("identity", 0).with_max_pixels(2);
    let schema = store.coverage_schema(&context, "remote").await.unwrap();
    let original = store
        .query_raster(&context, query(&schema))
        .await
        .unwrap()
        .try_collect::<Vec<_>>()
        .await
        .unwrap();
    assert_eq!(original[0].data, vec![10, 40]);
    {
        let mut p = server.plan.lock().unwrap();
        p.data = next;
        p.etag = "\"v2\"".into();
    }
    assert!(matches!(
        store.coverage_types(&context).await,
        Err(StoreError::Backend)
    ));
    assert!(matches!(
        store.coverage_schema(&context, "remote").await,
        Err(StoreError::Backend)
    ));
    assert!(matches!(
        clone.query_raster(&context, query(&schema)).await,
        Err(StoreError::Backend)
    ));
    let refreshed = open(&server);
    let refreshed_schema = refreshed.coverage_schema(&context, "remote").await.unwrap();
    assert_ne!(refreshed_schema.envelope, schema.envelope);
    let chunks = refreshed
        .query_raster(&context, query(&refreshed_schema))
        .await
        .unwrap()
        .try_collect::<Vec<_>>()
        .await
        .unwrap();
    assert_eq!(chunks[0].data, vec![70, 100]);
    assert!(
        matches!(
            store.query_raster(&context, query(&schema)).await,
            Err(StoreError::Backend)
        ),
        "refresh must not silently rebind the old store"
    );
}
#[tokio::test]
async fn active_raster_and_metadata_cancellation_leave_store_reusable() {
    let server = Server::new(image(5., &[10, 20, 30, 40, 50, 60]));
    let store = open(&server);
    for metadata in [false, true] {
        let context = QueryContext::new("cancel", 0).with_max_pixels(2);
        let signal = context.cancellation.clone();
        let requests = server.requests.clone();
        let before = requests.lock().unwrap().len();
        server.plan.lock().unwrap().fault = Fault::StallBody;
        server.disconnected.store(false, Ordering::Relaxed);
        let cancel = tokio::spawn(async move {
            tokio::time::timeout(Duration::from_secs(3), async {
                loop {
                    if requests.lock().unwrap().len() > before {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(2)).await;
                }
            })
            .await
            .unwrap();
            signal.cancel();
        });
        let start = Instant::now();
        let result = if metadata {
            store.coverage_schema(&context, "remote").await.map(drop)
        } else {
            store
                .query_raster(&context, query(&store.schema))
                .await
                .map(drop)
        };
        cancel.await.unwrap();
        assert!(matches!(result, Err(StoreError::Cancelled)));
        assert!(start.elapsed() < Duration::from_secs(2));
        let until = Instant::now() + Duration::from_secs(1);
        while !server.disconnected.load(Ordering::Relaxed) {
            assert!(Instant::now() < until);
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
        server.plan.lock().unwrap().fault = Fault::None;
        let context = QueryContext::new("fresh", 0).with_max_pixels(2);
        let chunks = store
            .query_raster(&context, query(&store.schema))
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(chunks[0].data, vec![10, 40]);
    }
}
