use super::*;
use base64::Engine as _;
use futures_util::TryStreamExt;
use tastegeo_datastore_api::{Comparison, Literal, SortDirection};

fn fixture() -> (tempfile::TempDir, PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("temporal.shp");
    let builder = shapefile::dbase::TableWriterBuilder::new()
        .add_date_field("dateval".try_into().unwrap())
        .add_datetime_field("stamp".try_into().unwrap());
    let mut writer = shapefile::Writer::from_path(&path, builder).unwrap();
    for (index, date) in [
        Some(shapefile::dbase::Date::new(29, 2, 2020)),
        None,
        Some(shapefile::dbase::Date::new(1, 3, 2020)),
    ]
    .into_iter()
    .enumerate()
    {
        let mut row = shapefile::dbase::Record::default();
        row.insert("dateval".into(), FieldValue::Date(date));
        row.insert(
            "stamp".into(),
            FieldValue::DateTime(shapefile::dbase::DateTime::new(
                shapefile::dbase::Date::new(1, 1, 1970),
                shapefile::dbase::Time::new(0, 0, 0),
            )),
        );
        writer
            .write_shape_and_record(
                &shapefile::Point::new(f64::from(u32::try_from(index).unwrap()), 1.0),
                &row,
            )
            .unwrap();
    }
    drop(writer);
    let projection = base64::engine::general_purpose::STANDARD
        .decode(include_str!("../../../tests/fixtures/shapefile/states.prj.b64").trim())
        .unwrap();
    std::fs::write(path.with_extension("prj"), projection).unwrap();
    let dbf = path.with_extension("dbf");
    let mut bytes = std::fs::read(&dbf).unwrap();
    let header = usize::from(u16::from_le_bytes([bytes[8], bytes[9]]));
    bytes[header + 1 + 8 + 4..header + 1 + 8 + 8].copy_from_slice(&123_i32.to_le_bytes());
    std::fs::write(dbf, bytes).unwrap();
    (directory, path)
}

fn query() -> Query {
    Query {
        type_name: "temporal".into(),
        properties: None,
        predicate: None,
        bbox: None,
        sort: vec![],
        offset: 0,
        limit: Some(10),
    }
}

async fn rows(store: &ShapefileStore, query: Query) -> Result<Vec<Feature>, StoreError> {
    store
        .query(&QueryContext::new("dbf-temporal", 10), query)
        .await?
        .try_collect()
        .await
}

#[tokio::test]
async fn temporal_schema_values_filters_sort_and_reopen_use_the_selected_timezone() {
    let (directory, path) = fixture();
    let store =
        ShapefileStore::open_within_with_options(directory.path(), &path, None, Some("Asia/Seoul"))
            .unwrap();
    let schema = store
        .schema(&QueryContext::new("schema", 10), "temporal")
        .await
        .unwrap();
    assert_eq!(
        schema
            .attributes
            .iter()
            .find(|v| v.name == "dateval")
            .unwrap()
            .data_type,
        DataType::DateTime
    );
    let result = rows(&store, query()).await.unwrap();
    assert_eq!(
        result[0].values["dateval"],
        Value::DateTime("2020-02-28T15:00:00Z".into())
    );
    assert_eq!(
        result[0].values["stamp"],
        Value::DateTime("1970-01-01T00:00:00.123Z".into())
    );
    assert_eq!(result[1].values["dateval"], Value::Null);
    let mut filtered = query();
    filtered.predicate = Some(Predicate::Compare {
        property: "dateval".into(),
        operator: Comparison::Equal,
        literal: Literal::String("2020-02-29".into()),
    });
    assert!(!tastegeo_datastore_api::is_valid_datetime_literal(
        "2020-02-29"
    ));
    assert_eq!(
        rows(&store, filtered.clone()).await.unwrap(),
        Vec::<Feature>::new()
    );
    filtered.predicate = Some(Predicate::Compare {
        property: "dateval".into(),
        operator: Comparison::Equal,
        literal: Literal::String("2020-02-28T15:00:00Z".into()),
    });
    assert_eq!(rows(&store, filtered).await.unwrap()[0].id, "1");
    let mut ordered = query();
    ordered.sort.push(SortBy {
        property: "stamp".into(),
        direction: SortDirection::Descending,
    });
    assert_eq!(
        rows(&store, ordered)
            .await
            .unwrap()
            .iter()
            .map(|v| v.id.as_str())
            .collect::<Vec<_>>(),
        ["1", "2", "3"]
    );
    let reopened =
        ShapefileStore::open_within_with_options(directory.path(), &path, None, Some("UTC"))
            .unwrap();
    assert_eq!(
        rows(&reopened, query()).await.unwrap()[0].values["dateval"],
        Value::DateTime("2020-02-29T00:00:00Z".into())
    );
    assert_eq!(
        rows(&store, query()).await.unwrap()[0].values["dateval"],
        Value::DateTime("2020-02-28T15:00:00Z".into())
    );
}

#[tokio::test]
async fn malformed_binary_datetime_is_rejected_before_dependency_decoding() {
    let (directory, path) = fixture();
    let dbf = path.with_extension("dbf");
    let mut bytes = std::fs::read(&dbf).unwrap();
    let header = usize::from(u16::from_le_bytes([bytes[8], bytes[9]]));
    bytes[header + 1 + 8 + 4..header + 1 + 8 + 8].copy_from_slice(&86_400_000_i32.to_le_bytes());
    std::fs::write(dbf, bytes).unwrap();
    let store =
        ShapefileStore::open_within_with_options(directory.path(), &path, None, Some("UTC"))
            .unwrap();
    assert_eq!(
        rows(&store, query()).await.unwrap_err(),
        StoreError::InvalidFeature
    );
}
