use super::*;
use base64::Engine as _;
use futures_util::TryStreamExt;
use tastegeo_datastore_api::{Comparison, Literal, SortDirection};

fn fixture() -> (tempfile::TempDir, PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ordered.shp");
    let builder = shapefile::dbase::TableWriterBuilder::new()
        .add_character_field("name".try_into().unwrap(), 20)
        .add_numeric_field("rank".try_into().unwrap(), 12, 0);
    let mut writer = shapefile::Writer::from_path(&path, builder).unwrap();
    for (index, (name, rank)) in [("z", 5.0), ("a", 2.0), ("a", 3.0), ("m", 1.0)]
        .into_iter()
        .enumerate()
    {
        let mut record = shapefile::dbase::Record::default();
        record.insert("name".into(), FieldValue::Character(Some(name.into())));
        record.insert("rank".into(), FieldValue::Numeric(Some(rank)));
        writer
            .write_shape_and_record(
                &shapefile::Point::new(f64::from(u32::try_from(index).unwrap()), 1.0),
                &record,
            )
            .unwrap();
    }
    drop(writer);
    let projection = base64::engine::general_purpose::STANDARD
        .decode(include_str!("../../../tests/fixtures/shapefile/states.prj.b64").trim())
        .unwrap();
    std::fs::write(path.with_extension("prj"), projection).unwrap();
    (directory, path)
}

fn query() -> Query {
    Query {
        type_name: "ordered".into(),
        properties: Some(vec!["rank".into()]),
        predicate: None,
        bbox: None,
        sort: vec![SortBy {
            property: "name".into(),
            direction: SortDirection::Ascending,
        }],
        offset: 0,
        limit: Some(10),
    }
}

fn deleted_fixture() -> (tempfile::TempDir, PathBuf) {
    let (directory, path) = fixture();
    let dbf = path.with_extension("dbf");
    let mut bytes = std::fs::read(&dbf).unwrap();
    let header = usize::from(u16::from_le_bytes([bytes[8], bytes[9]]));
    let size = usize::from(u16::from_le_bytes([bytes[10], bytes[11]]));
    // Both an interior and the last row are deleted. Neither may advance to
    // another row's attributes or make an end-of-file error.
    bytes[header + size] = b'*';
    bytes[header + 3 * size] = b'*';
    std::fs::write(dbf, bytes).unwrap();
    (directory, path)
}

#[tokio::test]
async fn fieldless_empty_dbf_preserves_geometry_ids_and_rejects_ambiguous_trailing_rows() {
    for eof in [false, true] {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("fieldless.shp");
        let mut writer =
            shapefile::Writer::from_path(&path, shapefile::dbase::TableWriterBuilder::new())
                .unwrap();
        for (x, y) in [(1.0, 2.0), (3.0, 4.0)] {
            writer
                .write_shape_and_record(
                    &shapefile::Point::new(x, y),
                    &shapefile::dbase::Record::default(),
                )
                .unwrap();
        }
        drop(writer);
        let (_source_directory, source_path) = fixture();
        std::fs::copy(
            source_path.with_extension("prj"),
            path.with_extension("prj"),
        )
        .unwrap();
        let dbf = path.with_extension("dbf");
        let mut bytes = std::fs::read(&dbf).unwrap();
        assert_eq!(u16::from_le_bytes([bytes[8], bytes[9]]), 33);
        bytes[4..8].copy_from_slice(&0_u32.to_le_bytes());
        bytes.truncate(33);
        if eof {
            bytes.push(0x1a);
        }
        std::fs::write(&dbf, &bytes).unwrap();
        let store = ShapefileStore::open_within(directory.path(), &path).unwrap();
        let context = QueryContext::new("fieldless", 10);
        let request = Query {
            type_name: "fieldless".into(),
            properties: None,
            predicate: None,
            bbox: None,
            sort: Vec::new(),
            offset: 0,
            limit: Some(10),
        };
        let rows = store
            .query(&context, request.clone())
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(
            rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
            ["1", "2"]
        );
        let mut indexed = request.clone();
        indexed.bbox = Some((
            tastegeo_geometry::Envelope::new(0.0, 0.0, 2.0, 3.0),
            tastegeo_crs::CrsId::Epsg(4326),
        ));
        let rows = store
            .query(&context, indexed)
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, "1");
        let mut fid = request;
        fid.predicate = Some(Predicate::ResourceId("2".into()));
        let rows = store
            .query(&context, fid)
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, "2");
        assert_eq!(std::fs::read(&dbf).unwrap(), bytes);
        // An undeclared physical row is not the geometry-only empty-table profile.
        bytes.truncate(33);
        bytes.push(b' ');
        std::fs::write(&dbf, bytes).unwrap();
        assert!(matches!(
            ShapefileStore::open_within(directory.path(), &path),
            Err(StoreError::InvalidSchema)
        ));
    }
}

#[tokio::test]
async fn physical_reported_counts_are_filtered_routed_bounded_and_source_pinned() {
    let (directory, path) = deleted_fixture();
    let store = ShapefileStore::open_within(directory.path(), &path).unwrap();
    let context = QueryContext::new("physical-count", 20);
    let request = query();
    assert_eq!(
        store
            .reported_feature_count(&context, request.clone())
            .await
            .unwrap(),
        Some(4)
    );
    let mut full_box = request.clone();
    full_box.bbox = Some((
        tastegeo_geometry::Envelope::new(-1.0, 0.0, 4.0, 2.0),
        tastegeo_crs::CrsId::Epsg(4326),
    ));
    assert_eq!(
        store
            .reported_feature_count(&context, full_box.clone())
            .await
            .unwrap(),
        None
    );
    full_box.sort.clear();
    assert_eq!(
        store
            .reported_feature_count(&context, full_box)
            .await
            .unwrap(),
        Some(4)
    );
    let mut filtered = request.clone();
    filtered.predicate = Some(Predicate::ResourceId("2".into()));
    assert_eq!(
        store
            .reported_feature_count(&context, filtered)
            .await
            .unwrap(),
        None
    );
    assert_eq!(
        store
            .reported_feature_count(&QueryContext::new("limited", 2), request.clone())
            .await
            .unwrap(),
        None
    );
    let mut invalid = request.clone();
    invalid.properties = Some(vec!["missing".into()]);
    assert!(matches!(
        store.reported_feature_count(&context, invalid).await,
        Err(StoreError::InvalidQuery)
    ));
    let mut routed = tastegeo_datastore_api::RoutedVectorStore::new();
    routed
        .add_route("published:roads", "ordered", Arc::new(store))
        .unwrap();
    let mut public = request;
    public.type_name = "published:roads".into();
    assert_eq!(
        routed
            .reported_feature_count(&context, public.clone())
            .await
            .unwrap(),
        Some(4)
    );
    let cancelled = QueryContext::new("cancel-count", 20);
    cancelled.cancellation.cancel();
    assert_eq!(
        routed
            .reported_feature_count(&cancelled, public.clone())
            .await,
        Err(StoreError::Cancelled)
    );
    let mut unknown = public.clone();
    unknown.type_name = "other:roads".into();
    assert_eq!(
        routed.reported_feature_count(&context, unknown).await,
        Err(StoreError::TypeNotFound)
    );
    let mut bytes = std::fs::read(path.with_extension("dbf")).unwrap();
    bytes[1] ^= 1;
    std::fs::write(path.with_extension("dbf"), bytes).unwrap();
    assert!(
        routed
            .reported_feature_count(&context, public)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn deleted_records_preserve_physical_fids_geometry_and_attributes() {
    let (directory, path) = deleted_fixture();
    let store = ShapefileStore::open_within(directory.path(), &path).unwrap();
    let context = QueryContext::new("physical-deletions", 20);
    let mut request = query();
    request.properties = None;
    request.sort.clear();
    let rows = store
        .query(&context, request.clone())
        .await
        .unwrap()
        .try_collect::<Vec<_>>()
        .await
        .unwrap();
    assert_eq!(
        rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
        ["1", "3"]
    );
    for (row, x, rank) in [(&rows[0], 0.0, 5), (&rows[1], 2.0, 3)] {
        assert_eq!(row.values["rank"], Value::Int64(rank));
        let Value::Geometry(Geometry::Point(Some(point))) = &row.values[GEOMETRY_COLUMN] else {
            panic!("point expected");
        };
        assert_eq!(point.x, x);
    }
    request.sort = query().sort;
    let rows = store
        .query(&context, request.clone())
        .await
        .unwrap()
        .try_collect::<Vec<_>>()
        .await
        .unwrap();
    assert_eq!(
        rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
        ["3", "1"]
    );
    request.offset = 1;
    request.limit = Some(1);
    assert_eq!(
        store
            .query(&context, request.clone())
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap()[0]
            .id,
        "1"
    );
    request.offset = 0;
    request.sort.clear();
    for deleted in ["2", "4"] {
        request.predicate = Some(Predicate::ResourceId(deleted.into()));
        assert_eq!(
            store
                .query(&context, request.clone())
                .await
                .unwrap()
                .try_collect::<Vec<_>>()
                .await
                .unwrap(),
            [] as [Feature; 0]
        );
    }
}

#[tokio::test]
async fn indexed_deleted_rows_use_their_own_attributes_and_keep_sequential_profile() {
    let (directory, path) = deleted_fixture();
    let store = ShapefileStore::open_within(directory.path(), &path).unwrap();
    let context = QueryContext::new("indexed-deletions", 20);
    let mut request = query();
    request.properties = None;
    request.sort.clear();
    request.limit = Some(1);
    request.predicate = None;
    request.bbox = Some((
        tastegeo_geometry::Envelope::new(0.9, 0.9, 1.1, 1.1),
        tastegeo_crs::CrsId::Epsg(4326),
    ));
    let rows = store
        .query(&context, request.clone())
        .await
        .unwrap()
        .try_collect::<Vec<_>>()
        .await
        .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, "2");
    assert_eq!(rows[0].values["rank"], Value::Int64(2));
    // The last physical row has no subsequent live record to accidentally read.
    request.bbox.as_mut().unwrap().0 = tastegeo_geometry::Envelope::new(2.9, 0.9, 3.1, 1.1);
    let rows = store
        .query(&context, request.clone())
        .await
        .unwrap()
        .try_collect::<Vec<_>>()
        .await
        .unwrap();
    assert_eq!(rows[0].id, "4");
    assert_eq!(rows[0].values["rank"], Value::Int64(1));
    // A partial envelope uses the indexed profile even through sort, offset,
    // projection and the second pass reading a selected physical record.
    request.bbox.as_mut().unwrap().0 = tastegeo_geometry::Envelope::new(0.9, 0.9, 2.1, 1.1);
    request.sort = query().sort;
    request.offset = 1;
    request.properties = Some(vec!["rank".into()]);
    let rows = store
        .query(&context, request.clone())
        .await
        .unwrap()
        .try_collect::<Vec<_>>()
        .await
        .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, "3");
    assert_eq!(rows[0].values["rank"], Value::Int64(3));
    // Covering the whole source envelope preserves GeoServer's sequential
    // profile, which suppresses deleted rows before paging.
    request.bbox.as_mut().unwrap().0 = tastegeo_geometry::Envelope::new(-1.0, 0.0, 4.0, 2.0);
    request.offset = 0;
    request.limit = Some(10);
    let rows = store
        .query(&context, request)
        .await
        .unwrap()
        .try_collect::<Vec<_>>()
        .await
        .unwrap();
    assert_eq!(
        rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
        ["3", "1"]
    );
    let retained = std::fs::read(path.with_extension("dbf")).unwrap();
    let header = usize::from(u16::from_le_bytes([retained[8], retained[9]]));
    let size = usize::from(u16::from_le_bytes([retained[10], retained[11]]));
    assert_eq!(retained[header + size], b'*');
    assert_eq!(retained[header + 3 * size], b'*');
}

#[test]
fn invalid_physical_dbf_flags_counts_and_truncation_fail_closed() {
    for corruption in 0..3 {
        let (directory, path) = fixture();
        let dbf = path.with_extension("dbf");
        let mut bytes = std::fs::read(&dbf).unwrap();
        let header = usize::from(u16::from_le_bytes([bytes[8], bytes[9]]));
        match corruption {
            0 => bytes[header] = b'?',
            1 => bytes[4..8].copy_from_slice(&3_u32.to_le_bytes()),
            _ => bytes.truncate(header + 1),
        }
        std::fs::write(dbf, bytes).unwrap();
        assert!(matches!(
            ShapefileStore::open_within(directory.path(), &path),
            Err(StoreError::InvalidSchema)
        ));
    }
}

#[tokio::test]
async fn sorting_precedes_paging_projection_and_preserves_record_fids() {
    let (directory, path) = fixture();
    let store = ShapefileStore::open_within(directory.path(), &path).unwrap();
    assert!(store.capabilities().supports(Capability::Sort));
    let context = QueryContext::new("sorted", 20);
    let mut request = query();
    request.offset = 1;
    request.limit = Some(2);
    let rows = store
        .query(&context, request)
        .await
        .unwrap()
        .try_collect::<Vec<_>>()
        .await
        .unwrap();
    assert_eq!(
        rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
        ["3", "4"]
    );
    assert!(
        rows.iter()
            .all(|row| row.values.len() == 1 && !row.values.contains_key("name"))
    );
    assert_eq!(rows[0].values["rank"], Value::Int64(3));
}

#[tokio::test]
async fn filtering_and_multiple_directions_apply_before_sorted_page() {
    let (directory, path) = fixture();
    let store = ShapefileStore::open_within(directory.path(), &path).unwrap();
    let context = QueryContext::new("sorted-filter", 20);
    let mut request = query();
    request.predicate = Some(Predicate::Compare {
        property: "rank".into(),
        operator: Comparison::GreaterOrEqual,
        literal: Literal::Int64(2),
    });
    request.sort.push(SortBy {
        property: "rank".into(),
        direction: SortDirection::Descending,
    });
    let rows = store
        .query(&context, request)
        .await
        .unwrap()
        .try_collect::<Vec<_>>()
        .await
        .unwrap();
    assert_eq!(
        rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
        ["3", "2", "1"]
    );
    let mut request = query();
    request.sort[0].direction = SortDirection::Descending;
    request.limit = Some(1);
    let rows = store
        .query(&context, request)
        .await
        .unwrap()
        .try_collect::<Vec<_>>()
        .await
        .unwrap();
    assert_eq!(rows[0].id, "1");
}

#[tokio::test]
async fn sorted_queries_fail_closed_on_limits_invalid_fields_and_replaced_source() {
    let (directory, path) = fixture();
    let store = ShapefileStore::open_within(directory.path(), &path).unwrap();
    let mut context = QueryContext::new("sorted-limits", 20);
    context.max_scan_features = 2;
    let stream = store.query(&context, query()).await.unwrap();
    assert_eq!(
        stream.try_collect::<Vec<_>>().await,
        Err(StoreError::ScanLimitExceeded)
    );
    context.max_scan_features = 20;
    context.max_features = 2;
    let mut request = query();
    request.limit = None;
    assert_eq!(
        store
            .query(&context, request)
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await,
        Err(StoreError::FeatureLimitExceeded)
    );
    let mut request = query();
    request.sort[0].property = "unknown".into();
    assert!(matches!(
        store.query(&context, request).await,
        Err(StoreError::InvalidQuery)
    ));
    context.cancellation.cancel();
    assert!(matches!(
        store.query(&context, query()).await,
        Err(StoreError::Cancelled)
    ));
    context = QueryContext::new("changed-source", 20);
    let mut bytes = std::fs::read(path.with_extension("dbf")).unwrap();
    let last = bytes.len() - 2;
    bytes[last] ^= 1;
    std::fs::write(path.with_extension("dbf"), bytes).unwrap();
    assert!(store.query(&context, query()).await.is_err());
}

#[tokio::test]
async fn zero_limit_and_large_offsets_do_not_overflow_or_allocate_unbounded_pages() {
    let (directory, path) = fixture();
    let store = ShapefileStore::open_within(directory.path(), &path).unwrap();
    let context = QueryContext::new("sorted-empty", 20);
    for (offset, limit) in [(0, 0), (u64::MAX, 10)] {
        let mut request = query();
        request.offset = offset;
        request.limit = Some(limit);
        assert_eq!(
            store
                .query(&context, request)
                .await
                .unwrap()
                .try_collect::<Vec<_>>()
                .await
                .unwrap(),
            Vec::<Feature>::new()
        );
    }
}

#[tokio::test]
async fn zero_feature_budget_keeps_limit_error_for_sorted_and_unsorted_unbounded_queries() {
    let (directory, path) = fixture();
    let store = ShapefileStore::open_within(directory.path(), &path).unwrap();
    let mut context = QueryContext::new("zero-feature-budget", 0);
    context.max_scan_features = 20;
    for sorted in [false, true] {
        let mut request = query();
        request.limit = None;
        if !sorted {
            request.sort.clear();
        }
        let stream = store.query(&context, request).await.unwrap();
        assert_eq!(
            stream.try_collect::<Vec<_>>().await,
            Err(StoreError::FeatureLimitExceeded)
        );
    }
}
