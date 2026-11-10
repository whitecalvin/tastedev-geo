use super::*;
use futures_util::TryStreamExt;
use tastegeo_datastore_api::SortDirection;

fn fixture() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("stable.shp");
    let fields = shapefile::dbase::TableWriterBuilder::new()
        .add_character_field("label".try_into().unwrap(), 24);
    let mut writer = shapefile::Writer::from_path(&path, fields).unwrap();
    for i in 1..=5 {
        let mut record = shapefile::dbase::Record::default();
        record.insert(
            "label".into(),
            FieldValue::Character(Some(format!("row-{i}"))),
        );
        writer
            .write_shape_and_record(
                &shapefile::Point::new(f64::from(i), f64::from(i + 10)),
                &record,
            )
            .unwrap();
    }
    drop(writer);
    std::fs::write(path.with_extension("prj"),r#"GEOGCS["WGS 84",DATUM["WGS_1984",SPHEROID["WGS 84",6378137,298.257223563]],PRIMEM["Greenwich",0],UNIT["degree",0.0174532925199433],AUTHORITY["EPSG","4326"]]"#).unwrap();
    (dir, path)
}
fn fix(path: &Path, ids: &[i64]) {
    let mut bytes = vec![1];
    bytes.extend_from_slice(&i64::try_from(ids.len()).unwrap().to_be_bytes());
    bytes.extend_from_slice(&0_i32.to_be_bytes());
    for (record, id) in ids.iter().enumerate() {
        bytes.extend_from_slice(&id.to_be_bytes());
        bytes.extend_from_slice(&i32::try_from(record).unwrap().to_be_bytes());
    }
    std::fs::write(path.with_extension("fix"), bytes).unwrap();
}

#[tokio::test]
async fn dangling_fix_reference_is_not_an_unknown_id_or_another_live_row() {
    let (dir, path) = fixture();
    fix(&path, &[1, 3, 4, 5, 6, 7]);
    let store = ShapefileStore::open_within(dir.path(), &path).unwrap();
    assert_eq!(rows(&store, query(None)).await.len(), 5);
    assert_eq!(
        rows(&store, query(Some(Predicate::ResourceId("999".into())))).await,
        [] as [Feature; 0]
    );
    for predicate in [
        Predicate::ResourceId("7".into()),
        Predicate::Or(vec![
            Predicate::ResourceId("3".into()),
            Predicate::ResourceId("7".into()),
        ]),
    ] {
        assert!(
            store
                .query(&QueryContext::new("dangling", 20), query(Some(predicate)))
                .await
                .is_err()
        );
    }
    let live = rows(&store, query(Some(Predicate::ResourceId("3".into())))).await;
    assert_eq!(live.len(), 1);
    assert_eq!(live[0].values["label"], Value::String("row-2".into()));
}
fn query(predicate: Option<Predicate>) -> Query {
    Query {
        type_name: "stable".into(),
        properties: None,
        predicate,
        bbox: None,
        sort: vec![],
        offset: 0,
        limit: None,
    }
}
async fn rows(store: &ShapefileStore, query: Query) -> Vec<Feature> {
    store
        .query(&QueryContext::new("stable-fids", 20), query)
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap()
}

#[tokio::test]
async fn fix_ids_drive_scan_direct_fid_or_sort_and_projection_without_aliasing_deleted_ids() {
    let (dir, path) = fixture();
    fix(&path, &[1, 3, 4, 5, 6]);
    let store = ShapefileStore::open_within(dir.path(), &path).unwrap();
    let all = rows(&store, query(None)).await;
    assert_eq!(
        all.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(),
        ["1", "3", "4", "5", "6"]
    );
    assert_eq!(all[1].values["label"], Value::String("row-2".into()));
    assert_eq!(
        rows(&store, query(Some(Predicate::ResourceId("2".into())))).await,
        [] as [Feature; 0]
    );
    let mut context = QueryContext::new("direct-fix-record", 1);
    context.max_scan_features = 1;
    let direct: Vec<_> = store
        .query(&context, query(Some(Predicate::ResourceId("5".into()))))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(direct, [all[3].clone()]);
    let predicate = Predicate::Or(vec![
        Predicate::ResourceId("3".into()),
        Predicate::ResourceId("3".into()),
        Predicate::ResourceId("6".into()),
    ]);
    assert_eq!(
        rows(&store, query(Some(predicate))).await,
        [all[1].clone(), all[4].clone()]
    );
    let mut sorted = query(None);
    sorted.sort = vec![SortBy {
        property: "label".into(),
        direction: SortDirection::Descending,
    }];
    sorted.offset = 1;
    sorted.limit = Some(2);
    sorted.properties = Some(vec!["label".into()]);
    let selected = rows(&store, sorted).await;
    assert_eq!(
        selected.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(),
        ["5", "4"]
    );
    assert_eq!(selected[0].values.len(), 1);
}

#[tokio::test]
async fn large_exact_fids_and_a_geotools_trailing_removed_entry_never_target_another_row() {
    let (dir, path) = fixture();
    let ids = [0, 3, 9_007_199_254_740_993, i64::MAX - 1, i64::MAX];
    fix(&path, &ids);
    let store = ShapefileStore::open_within(dir.path(), &path).unwrap();
    let all = rows(&store, query(None)).await;
    assert_eq!(all[2].id, "9007199254740993");
    assert_eq!(all[4].id, i64::MAX.to_string());
    assert_eq!(
        rows(&store, query(Some(Predicate::ResourceId("0".into())))).await,
        [all[0].clone()]
    );
    assert_eq!(
        rows(
            &store,
            query(Some(Predicate::ResourceId(i64::MAX.to_string())))
        )
        .await,
        [all[4].clone()]
    );
    for invalid in ["03", "-1", "18446744073709551615", "3.extra"] {
        assert_eq!(
            rows(&store, query(Some(Predicate::ResourceId(invalid.into())))).await,
            [] as [Feature; 0]
        );
    }
    assert!(matches!(
        store
            .query(
                &QueryContext::new("encoded-alias", 1),
                query(Some(Predicate::ResourceId("+3".into())))
            )
            .await,
        Err(StoreError::InvalidQuery)
    ));
    fix(&path, &[1, 3, 4, 5, 6, 7]);
    let store = ShapefileStore::open_within(dir.path(), &path).unwrap();
    assert_eq!(rows(&store, query(None)).await.len(), 5);
    assert!(matches!(
        store
            .query(
                &QueryContext::new("removed-tail", 20),
                query(Some(Predicate::ResourceId("7".into())))
            )
            .await,
        Err(StoreError::UnavailableFeatureRecord)
    ));
}

#[tokio::test]
async fn fix_presence_replacement_and_removal_invalidate_existing_source_snapshots() {
    let (dir, path) = fixture();
    let store = ShapefileStore::open_within(dir.path(), &path).unwrap();
    assert_eq!(rows(&store, query(None)).await[1].id, "2");
    fix(&path, &[1, 3, 4, 5, 6]);
    assert!(
        store
            .schema(&QueryContext::new("fix-appeared", 1), "stable")
            .await
            .is_err()
    );
    let store = ShapefileStore::open_within(dir.path(), &path).unwrap();
    fix(&path, &[1, 3, 4, 5, 7]);
    assert!(
        store
            .query(&QueryContext::new("fix-replaced", 1), query(None))
            .await
            .is_err()
    );
    let store = ShapefileStore::open_within(dir.path(), &path).unwrap();
    std::fs::remove_file(path.with_extension("fix")).unwrap();
    assert!(
        store
            .query(&QueryContext::new("fix-removed", 1), query(None))
            .await
            .is_err()
    );
    assert_eq!(
        rows(
            &ShapefileStore::open_within(dir.path(), &path).unwrap(),
            query(None)
        )
        .await[1]
            .id,
        "2"
    );
}

#[test]
fn malformed_fix_never_falls_back_to_ordinal_ids() {
    let (dir, path) = fixture();
    for ids in [
        &[1, 2, 3, 4][..],
        &[1, 2, 2, 4, 5],
        &[1, 3, 2, 4, 5],
        &[-1, 2, 3, 4, 5],
    ] {
        fix(&path, ids);
        assert!(ShapefileStore::open_within(dir.path(), &path).is_err());
    }
    for offset in [0, 1, 9, 21] {
        fix(&path, &[1, 2, 3, 4, 5]);
        let mut bytes = std::fs::read(path.with_extension("fix")).unwrap();
        bytes[offset] = 255;
        std::fs::write(path.with_extension("fix"), bytes).unwrap();
        assert!(ShapefileStore::open_within(dir.path(), &path).is_err());
    }
    std::fs::write(path.with_extension("fix"), []).unwrap();
    assert!(ShapefileStore::open_within(dir.path(), &path).is_err());
    let file = File::create(path.with_extension("fix")).unwrap();
    file.set_len(13 + 12 * 1_000_000 + 1).unwrap();
    drop(file);
    assert!(ShapefileStore::open_within(dir.path(), &path).is_err());
}
