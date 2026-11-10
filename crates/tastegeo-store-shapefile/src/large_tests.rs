use super::*;
use base64::Engine as _;
use futures_util::TryStreamExt;

fn fixture() -> (tempfile::TempDir, PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("large.shp");
    let builder = shapefile::dbase::TableWriterBuilder::new()
        .add_character_field("label".try_into().unwrap(), 8);
    let mut writer = shapefile::Writer::from_path(&path, builder).unwrap();
    let mut record = shapefile::dbase::Record::default();
    record.insert("label".into(), FieldValue::Character(Some("row".into())));
    for index in 0..=MAX_INDEX_ENTRIES {
        let point = if index == MAX_INDEX_ENTRIES {
            record.insert("label".into(), FieldValue::Character(Some("last".into())));
            shapefile::Point::new(7.0, 8.0)
        } else {
            shapefile::Point::new(1.0, 2.0)
        };
        writer.write_shape_and_record(&point, &record).unwrap();
    }
    drop(writer);
    let projection = base64::engine::general_purpose::STANDARD
        .decode(include_str!("../../../tests/fixtures/shapefile/states.prj.b64").trim())
        .unwrap();
    std::fs::write(path.with_extension("prj"), projection).unwrap();
    (directory, path)
}

fn unsupported_header_stays_rejected(directory: &Path, path: &Path) {
    let mut bytes = std::fs::read(path).unwrap();
    bytes[32..36].copy_from_slice(&21_u32.to_le_bytes());
    std::fs::write(path, bytes).unwrap();
    assert!(matches!(
        ShapefileStore::open_within(directory, path),
        Err(StoreError::UnsupportedCapability(Capability::Streaming))
    ));
}

#[tokio::test]
async fn large_source_supports_metadata_pages_and_direct_fids_with_original_limits() {
    let (directory, path) = fixture();
    let store = ShapefileStore::open_within(directory.path(), &path).unwrap();
    let context = QueryContext::new("large", 1).with_max_scan_features(1);
    let request = Query {
        type_name: "large".into(),
        properties: None,
        predicate: None,
        bbox: None,
        sort: vec![],
        offset: 0,
        limit: Some(1),
    };
    assert_eq!(
        store
            .metadata_feature_count(&context, request.clone())
            .await
            .unwrap(),
        Some(1_000_001)
    );
    let rows = store
        .query(&context, request.clone())
        .await
        .unwrap()
        .try_collect::<Vec<_>>()
        .await
        .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, "1");
    let mut last = request.clone();
    last.predicate = Some(Predicate::ResourceId("1000001".into()));
    assert_eq!(
        store
            .metadata_feature_count(&context, last.clone())
            .await
            .unwrap(),
        None
    );
    let rows = store
        .query(&context, last)
        .await
        .unwrap()
        .try_collect::<Vec<_>>()
        .await
        .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, "1000001");
    assert_eq!(
        rows[0].values.get("label"),
        Some(&Value::String("last".into()))
    );
    assert_eq!(context.max_features, 1);
    assert_eq!(context.max_scan_features, 1);
    let mut outside = request.clone();
    outside.bbox = Some((
        tastegeo_geometry::Envelope::new(20.0, 20.0, 21.0, 21.0),
        tastegeo_crs::CrsId::Epsg(4326),
    ));
    assert_eq!(
        store
            .query(&context, outside)
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await,
        Err(StoreError::ScanLimitExceeded)
    );
    let mut unbounded = request.clone();
    unbounded.limit = None;
    let output_context = QueryContext::new("output-cap", 1).with_max_scan_features(2);
    assert_eq!(
        store
            .query(&output_context, unbounded)
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await,
        Err(StoreError::FeatureLimitExceeded)
    );
    let cancelled = QueryContext::new("cancelled", 1);
    cancelled.cancellation.cancel();
    assert_eq!(
        store
            .metadata_feature_count(&cancelled, request.clone())
            .await,
        Err(StoreError::Cancelled)
    );
    let dbf = path.with_extension("dbf");
    let mut bytes = std::fs::read(&dbf).unwrap();
    bytes[1] ^= 1;
    std::fs::write(&dbf, bytes).unwrap();
    assert!(
        store
            .metadata_feature_count(&context, request)
            .await
            .is_err()
    );
    // Unsupported geometry headers must not become valid when indexing is deferred.
    unsupported_header_stays_rejected(directory.path(), &path);
}
