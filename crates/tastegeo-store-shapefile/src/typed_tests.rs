use super::*;
use base64::Engine as _;
use futures_util::TryStreamExt;
use tastegeo_datastore_api::{Comparison, Literal, SortDirection};

const FIELDS: [(&str, u8, u8); 6] = [
    ("small", 9, 0),
    ("wide", 10, 0),
    ("exact", 18, 0),
    ("signed", 20, 0),
    ("maximum", 19, 0),
    ("fraction", 12, 2),
];

fn fixture() -> (tempfile::TempDir, PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("typed.shp");
    let mut builder = shapefile::dbase::TableWriterBuilder::new();
    for (name, width, scale) in FIELDS {
        builder = builder.add_numeric_field(name.try_into().unwrap(), width, scale);
    }
    let mut writer = shapefile::Writer::from_path(&path, builder).unwrap();
    let mut record = shapefile::dbase::Record::default();
    for (name, _, _) in FIELDS {
        record.insert(name.into(), FieldValue::Numeric(None));
    }
    for index in 1..=3 {
        writer
            .write_shape_and_record(
                &shapefile::Point::new(f64::from(index), f64::from(index + 1)),
                &record,
            )
            .unwrap();
    }
    drop(writer);
    let rows = [
        [
            "123456789",
            "9999999999",
            "9007199254740993",
            "-9223372036854775808",
            "9223372036854775807",
            "12345.67",
        ],
        [
            "-12345678",
            "-999999999",
            "-9007199254740993",
            "-7",
            "7",
            "-0.25",
        ],
        ["", "", "", "", "", ""],
    ];
    let dbf = path.with_extension("dbf");
    let mut bytes = std::fs::read(&dbf).unwrap();
    let header = usize::from(u16::from_le_bytes([bytes[8], bytes[9]]));
    let size = usize::from(u16::from_le_bytes([bytes[10], bytes[11]]));
    for (index, row) in rows.iter().enumerate() {
        let mut offset = header + index * size + 1;
        for (value, (_, width, _)) in row.iter().zip(FIELDS) {
            let width = usize::from(width);
            bytes[offset..offset + width].fill(b' ');
            bytes[offset + width - value.len()..offset + width].copy_from_slice(value.as_bytes());
            offset += width;
        }
    }
    std::fs::write(dbf, bytes).unwrap();
    let prj = base64::engine::general_purpose::STANDARD
        .decode(include_str!("../../../tests/fixtures/shapefile/states.prj.b64").trim())
        .unwrap();
    std::fs::write(path.with_extension("prj"), prj).unwrap();
    (directory, path)
}

fn query() -> Query {
    Query {
        type_name: "typed".into(),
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
        .query(&QueryContext::new("exact-integers", 10), query)
        .await?
        .try_collect()
        .await
}

#[tokio::test]
async fn dbf_integer_width_values_nulls_filters_and_sort_preserve_exact_numbers() {
    let (directory, path) = fixture();
    let store = ShapefileStore::open_within(directory.path(), &path).unwrap();
    let context = QueryContext::new("integer-schema", 10);
    let schema = store.schema(&context, "typed").await.unwrap();
    assert_eq!(schema.attributes[0].name, GEOMETRY_COLUMN);
    assert_eq!(schema.attributes[0].data_type, DataType::Geometry);
    assert_eq!(schema.attributes[1].name, "small");
    assert_eq!(schema.attributes[1].data_type, DataType::Int32);
    assert_eq!(schema.attributes[2].name, "wide");
    assert_eq!(schema.attributes[2].data_type, DataType::Int64);
    let hints = store.schema_type_hints(&context, "typed").await.unwrap();
    assert_eq!(hints.get("small"), None);
    assert_eq!(hints.get("wide"), Some(&SchemaTypeHint::Integer64));
    let features = rows(&store, query()).await.unwrap();
    assert_eq!(features.len(), 3);
    for (name, value) in [
        ("small", Value::Int32(123_456_789)),
        ("wide", Value::Int64(9_999_999_999)),
        ("exact", Value::Int64(9_007_199_254_740_993)),
        ("signed", Value::Int64(i64::MIN)),
        ("maximum", Value::Int64(i64::MAX)),
    ] {
        assert_eq!(features[0].values.get(name), Some(&value));
    }
    assert_eq!(
        features[1].values.get("exact"),
        Some(&Value::Int64(-9_007_199_254_740_993))
    );
    assert!(
        FIELDS
            .iter()
            .all(|(name, _, _)| features[2].values.get(*name) == Some(&Value::Null))
    );
    for (number, expected) in [
        (9_007_199_254_740_993, 1),
        (9_007_199_254_740_992, 0),
        (-9_007_199_254_740_993, 1),
        (-9_007_199_254_740_992, 0),
    ] {
        let mut request = query();
        request.predicate = Some(Predicate::Compare {
            property: "exact".into(),
            operator: Comparison::Equal,
            literal: Literal::Int64(number),
        });
        assert_eq!(rows(&store, request).await.unwrap().len(), expected);
    }
    let mut request = query();
    request.properties = Some(vec!["exact".into()]);
    request.sort.push(SortBy {
        property: "exact".into(),
        direction: SortDirection::Descending,
    });
    assert_eq!(
        rows(&store, request)
            .await
            .unwrap()
            .iter()
            .map(|r| r.id.as_str())
            .collect::<Vec<_>>(),
        ["1", "2", "3"]
    );
}

#[tokio::test]
async fn raw_integer_decoder_keeps_deleted_spatial_rows_paired_with_their_own_values() {
    let (directory, path) = fixture();
    let dbf = path.with_extension("dbf");
    let mut bytes = std::fs::read(&dbf).unwrap();
    let header = usize::from(u16::from_le_bytes([bytes[8], bytes[9]]));
    let size = usize::from(u16::from_le_bytes([bytes[10], bytes[11]]));
    bytes[header + size] = b'*';
    std::fs::write(&dbf, &bytes).unwrap();
    let store = ShapefileStore::open_within(directory.path(), &path).unwrap();
    assert_eq!(
        rows(&store, query())
            .await
            .unwrap()
            .iter()
            .map(|r| r.id.as_str())
            .collect::<Vec<_>>(),
        ["1", "3"]
    );
    let mut spatial = query();
    spatial.bbox = Some((
        tastegeo_geometry::Envelope::new(1.9, 2.9, 2.1, 3.1),
        tastegeo_crs::CrsId::Epsg(4326),
    ));
    let selected = rows(&store, spatial).await.unwrap();
    assert_eq!(selected.len(), 1);
    assert_eq!(selected[0].id, "2");
    assert_eq!(
        selected[0].values.get("exact"),
        Some(&Value::Int64(-9_007_199_254_740_993))
    );
    assert_eq!(std::fs::read(&dbf).unwrap(), bytes);
}

#[tokio::test]
async fn out_of_range_integer_fails_instead_of_rounding_or_advancing_to_another_row() {
    let (directory, path) = fixture();
    let dbf = path.with_extension("dbf");
    let mut bytes = std::fs::read(&dbf).unwrap();
    let header = usize::from(u16::from_le_bytes([bytes[8], bytes[9]]));
    let offset = header
        + 1
        + FIELDS[..4]
            .iter()
            .map(|(_, w, _)| usize::from(*w))
            .sum::<usize>();
    bytes[offset..offset + 19].copy_from_slice(b"9223372036854775808");
    std::fs::write(&dbf, bytes).unwrap();
    let store = ShapefileStore::open_within(directory.path(), &path).unwrap();
    let mut request = query();
    request.predicate = Some(Predicate::ResourceId("1".into()));
    assert_eq!(rows(&store, request).await, Err(StoreError::InvalidFeature));
    let mut request = query();
    request.predicate = Some(Predicate::ResourceId("2".into()));
    let selected = rows(&store, request).await.unwrap();
    assert_eq!(selected[0].id, "2");
    assert_eq!(
        selected[0].values.get("exact"),
        Some(&Value::Int64(-9_007_199_254_740_993))
    );
}

fn character_fixture(values: &[&[u8]], cpg: Option<&str>) -> (tempfile::TempDir, PathBuf) {
    let (directory, path) = fixture();
    let builder = shapefile::dbase::TableWriterBuilder::new()
        .add_character_field("name".try_into().unwrap(), 24);
    let mut writer = shapefile::Writer::from_path(&path, builder).unwrap();
    let mut record = shapefile::dbase::Record::default();
    record.insert(
        "name".into(),
        FieldValue::Character(Some("placeholder".into())),
    );
    for (index, _) in values.iter().enumerate() {
        writer
            .write_shape_and_record(
                &shapefile::Point::new(f64::from(u32::try_from(index).unwrap()), 0.0),
                &record,
            )
            .unwrap();
    }
    drop(writer);
    let dbf = path.with_extension("dbf");
    let mut bytes = std::fs::read(&dbf).unwrap();
    let header = usize::from(u16::from_le_bytes([bytes[8], bytes[9]]));
    let size = usize::from(u16::from_le_bytes([bytes[10], bytes[11]]));
    for (index, value) in values.iter().enumerate() {
        let start = header + index * size + 1;
        bytes[start..start + 24].fill(b' ');
        bytes[start..start + value.len()].copy_from_slice(value);
    }
    std::fs::write(dbf, bytes).unwrap();
    if let Some(label) = cpg {
        std::fs::write(path.with_extension("cpg"), label).unwrap();
    }
    (directory, path)
}

#[tokio::test]
async fn explicit_charset_overrides_cpg_and_inherited_charset_uses_it() {
    let (directory, path) = character_fixture(&[b"\xe9"], Some("UTF-8"));
    let explicit = ShapefileStore::open_within_with_charset(
        directory.path(),
        &path,
        Some(ShapefileEncoding::Windows1252),
    )
    .unwrap();
    assert_eq!(
        rows(&explicit, query()).await.unwrap()[0].values["name"],
        Value::String("é".into())
    );
    let inherited =
        ShapefileStore::open_within_with_charset(directory.path(), &path, None).unwrap();
    assert_ne!(
        rows(&inherited, query()).await.unwrap()[0].values["name"],
        Value::String("é".into())
    );
    drop(explicit);
    drop(inherited);
    std::fs::write(path.with_extension("cpg"), "unsupported-label").unwrap();
    assert!(ShapefileStore::open_within_with_charset(directory.path(), &path, None).is_err());
    assert!(
        ShapefileStore::open_within_with_charset(
            directory.path(),
            &path,
            Some(ShapefileEncoding::Windows1252)
        )
        .is_ok()
    );
}

#[tokio::test]
async fn inherited_latin1_preserves_c1_codepoints_and_sort_uses_decoded_values() {
    let (directory, path) =
        character_fixture(&[b"\x81", b"\x80", b"\t edge \r", b"\xc2\xa0"], None);
    let store = ShapefileStore::open_within_with_charset(directory.path(), &path, None).unwrap();
    let result = rows(&store, query()).await.unwrap();
    assert_eq!(result[0].values["name"], Value::String("\u{81}".into()));
    assert_eq!(result[1].values["name"], Value::String("\u{80}".into()));
    assert_eq!(result[2].values["name"], Value::String("edge".into()));
    assert_eq!(result[3].values["name"], Value::String("Â\u{a0}".into()));
    let mut ordered = query();
    ordered.sort.push(tastegeo_datastore_api::SortBy {
        property: "name".into(),
        direction: SortDirection::Ascending,
    });
    let result = rows(&store, ordered).await.unwrap();
    assert_eq!(
        result.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
        ["3", "2", "1", "4"]
    );
}

#[test]
fn dbf_character_trim_matches_java_without_removing_unicode_spaces() {
    assert_eq!(
        field_value(
            &FieldValue::Character(Some("\t value \r".into())),
            DataType::String,
            None,
        )
        .unwrap(),
        Value::String("value".into())
    );
    assert_eq!(
        field_value(
            &FieldValue::Character(Some("\u{a0}value\u{2003}".into())),
            DataType::String,
            None,
        )
        .unwrap(),
        Value::String("\u{a0}value\u{2003}".into())
    );
}

#[tokio::test]
async fn adjacent_large_integer_sort_uses_exact_physical_values() {
    let (directory, path) = fixture();
    let dbf = path.with_extension("dbf");
    let mut bytes = std::fs::read(&dbf).unwrap();
    let header = usize::from(u16::from_le_bytes([bytes[8], bytes[9]]));
    let size = usize::from(u16::from_le_bytes([bytes[10], bytes[11]]));
    let start = header + size + 1 + 9 + 10;
    bytes[start..start + 18].copy_from_slice(b"  9007199254740992");
    std::fs::write(dbf, bytes).unwrap();
    let store = ShapefileStore::open_within(directory.path(), &path).unwrap();
    let mut ordered = query();
    ordered.sort.push(tastegeo_datastore_api::SortBy {
        property: "exact".into(),
        direction: SortDirection::Ascending,
    });
    let result = rows(&store, ordered).await.unwrap();
    assert_eq!(
        result.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
        ["3", "2", "1"]
    );
    assert_eq!(
        result[1].values["exact"],
        Value::Int64(9_007_199_254_740_992)
    );
    assert_eq!(
        result[2].values["exact"],
        Value::Int64(9_007_199_254_740_993)
    );
}
