//! Encoded descriptor names must identify the same columns for schema, query and edit.
use super::{fixture, intent};
use crate::{EditableShapefileStore, ShapefileEncoding, ShapefileStore};
use futures_util::TryStreamExt;
use std::collections::BTreeMap;
use tastegeo_datastore_api::{DataType, Query, QueryContext, TransactionMode, Value, VectorStore};

fn named_fixture(
    charset: ShapefileEncoding,
    text_name: &str,
    number_name: &str,
) -> (tempfile::TempDir, std::path::PathBuf, Vec<u8>) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("encoded.shp");
    let fields = shapefile::dbase::TableWriterBuilder::new()
        .add_character_field("label".try_into().unwrap(), 24)
        .add_numeric_field("count".try_into().unwrap(), 18, 0);
    let mut writer = shapefile::Writer::from_path(&path, fields).unwrap();
    let mut record = shapefile::dbase::Record::default();
    record.insert(
        "label".into(),
        shapefile::dbase::FieldValue::Character(Some("before".into())),
    );
    record.insert(
        "count".into(),
        shapefile::dbase::FieldValue::Numeric(Some(7.0)),
    );
    writer
        .write_shape_and_record(&shapefile::Point::new(1.0, 2.0), &record)
        .unwrap();
    drop(writer);
    let (_prj, base) = fixture();
    std::fs::copy(base.with_extension("prj"), path.with_extension("prj")).unwrap();
    let dbf = path.with_extension("dbf");
    let mut raw = std::fs::read(&dbf).unwrap();
    for (offset, name) in [(32, text_name), (64, number_name)] {
        let (encoded, _, errors) = charset.encoding().encode(name);
        assert!(!errors);
        raw[offset..offset + 11].fill(0);
        raw[offset..offset + encoded.len()].copy_from_slice(&encoded);
    }
    std::fs::write(&dbf, &raw).unwrap();
    (dir, path, raw)
}

#[tokio::test]
async fn configured_descriptor_names_survive_schema_and_committed_edits() {
    for (charset, text_name, number_name) in [
        (ShapefileEncoding::Windows1252, "café", "côté"),
        (ShapefileEncoding::EucKr, "이름", "개수"),
    ] {
        let (dir, path, raw) = named_fixture(charset, text_name, number_name);
        let dbf = path.with_extension("dbf");
        let context = QueryContext::new("encoded-names", 20);
        let reader =
            ShapefileStore::open_within_with_options(dir.path(), &path, Some(charset), None)
                .unwrap();
        let schema = reader.schema(&context, "encoded").await.unwrap();
        assert!(
            schema
                .attributes
                .iter()
                .any(|f| f.name == number_name && f.data_type == DataType::Int64)
        );
        drop(reader);
        let intent = intent();
        EditableShapefileStore::prepare_with_options(
            dir.path(),
            &path,
            &intent.generation,
            Some(charset),
            None,
        )
        .unwrap();
        let store = EditableShapefileStore::open_within_with_options(
            dir.path(),
            &path,
            &intent.generation,
            Some(charset),
            None,
        )
        .unwrap();
        let mut context = context;
        context.recovery_generation = Some(intent.generation.clone());
        let query = Query {
            type_name: "encoded".into(),
            properties: None,
            predicate: None,
            bbox: None,
            sort: vec![],
            offset: 0,
            limit: None,
        };
        let mut tx = store
            .begin(&context, TransactionMode::ReadWrite)
            .await
            .unwrap();
        tx.update(
            &context,
            query.clone(),
            BTreeMap::from([
                (text_name.into(), Value::String("after".into())),
                (number_name.into(), Value::Int64(9_007_199_254_740_993)),
            ]),
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
        drop(store);
        let reopened = EditableShapefileStore::open_within_with_options(
            dir.path(),
            &path,
            &intent.generation,
            Some(charset),
            None,
        )
        .unwrap();
        let rows: Vec<_> = reopened
            .query(&context, query)
            .await
            .unwrap()
            .try_collect()
            .await
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].values[text_name], Value::String("after".into()));
        assert_eq!(
            rows[0].values[number_name],
            Value::Int64(9_007_199_254_740_993)
        );
        assert_eq!(rows[0].id, "1");
        let after = std::fs::read(dbf).unwrap();
        assert_eq!(
            &after[32..97],
            &raw[32..97],
            "descriptor bytes must stay unchanged"
        );
    }
}
