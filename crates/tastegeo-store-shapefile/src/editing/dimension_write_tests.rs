//! Public store dimension conversion, following the fixed `GeoServer` write oracle.
use super::{fixture, intent};
use crate::{Coordinate, EditableShapefileStore, Geometry};
use futures_util::TryStreamExt;
use std::collections::BTreeMap;
use tastegeo_datastore_api::{Query, QueryContext, TransactionMode, Value, VectorStore};

#[tokio::test]
async fn point_updates_convert_dimensions_to_the_existing_file_type() {
    for target_z in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("dimension.shp");
        let fields = shapefile::dbase::TableWriterBuilder::new()
            .add_character_field("label".try_into().unwrap(), 24);
        let mut writer = shapefile::Writer::from_path(&path, fields).unwrap();
        let mut record = shapefile::dbase::Record::default();
        record.insert(
            "label".into(),
            shapefile::dbase::FieldValue::Character(Some("before".into())),
        );
        if target_z {
            writer
                .write_shape_and_record(
                    &shapefile::PointZ::new(1.0, 2.0, 3.0, shapefile::NO_DATA),
                    &record,
                )
                .unwrap();
        } else {
            writer
                .write_shape_and_record(&shapefile::Point::new(1.0, 2.0), &record)
                .unwrap();
        }
        drop(writer);
        let (_prj, base) = fixture();
        std::fs::copy(base.with_extension("prj"), path.with_extension("prj")).unwrap();
        let intent = intent();
        EditableShapefileStore::prepare(dir.path(), &path, &intent.generation).unwrap();
        let store =
            EditableShapefileStore::open_within(dir.path(), &path, &intent.generation).unwrap();
        let mut context = QueryContext::new("dimension", 10);
        context.recovery_generation = Some(intent.generation.clone());
        let query = Query {
            type_name: "dimension".into(),
            properties: None,
            predicate: None,
            bbox: None,
            sort: vec![],
            offset: 0,
            limit: None,
        };
        let coordinate = Coordinate {
            x: 23.0,
            y: 33.0,
            z: (!target_z).then_some(43.0),
        };
        let mut tx = store
            .begin(&context, TransactionMode::ReadWrite)
            .await
            .unwrap();
        tx.update(
            &context,
            query.clone(),
            BTreeMap::from([(
                "the_geom".into(),
                Value::Geometry(Geometry::Point(Some(coordinate))),
            )]),
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
        drop(store);
        let store =
            EditableShapefileStore::open_within(dir.path(), &path, &intent.generation).unwrap();
        let rows: Vec<_> = store
            .query(&context, query)
            .await
            .unwrap()
            .try_collect()
            .await
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, "1");
        assert_eq!(rows[0].values["label"], Value::String("before".into()));
        assert_eq!(
            rows[0].values["the_geom"],
            Value::Geometry(Geometry::Point(Some(Coordinate {
                x: 23.0,
                y: 33.0,
                z: target_z.then_some(0.0)
            })))
        );
        let header = std::fs::read(&path).unwrap();
        assert_eq!(
            i32::from_le_bytes(header[32..36].try_into().unwrap()),
            if target_z { 11 } else { 1 }
        );
    }
}
