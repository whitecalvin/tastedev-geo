use super::*;
use crate::{GeoPackageGeometryType, GeoPackageZRequirement};
use tastegeo_geometry::OutputDimension;

fn xyz(x: f64, y: f64, z: f64) -> Coordinate {
    Coordinate { x, y, z: Some(z) }
}

#[test]
fn z_column_contract_preserves_all_geometry_families_and_empty_type_codes() {
    let a = xyz(0.0, 0.0, -7.25);
    let b = xyz(2.0, 0.0, 9.5);
    let c = xyz(0.0, 2.0, 100.0);
    let ring = vec![a, b, c, a];
    let point = Geometry::Point(Some(a));
    let geometries = [
        point.clone(),
        Geometry::LineString(vec![a, b]),
        Geometry::Polygon(vec![ring.clone()]),
        Geometry::MultiPoint(vec![None, Some(a), Some(b)]),
        Geometry::MultiLineString(vec![vec![a, b]]),
        Geometry::MultiPolygon(vec![vec![ring]]),
        Geometry::GeometryCollection(vec![Geometry::Point(None), point]),
    ];
    let (_dir, path) = crate::tests::fixture();
    let store = GeoPackageStore::open(path).unwrap();
    let mut metadata = store.geometry_metadata["roads"];
    metadata.geometry_type = GeoPackageGeometryType::Geometry;
    for z in [
        GeoPackageZRequirement::Mandatory,
        GeoPackageZRequirement::Optional,
    ] {
        metadata.z = z;
        for geometry in &geometries {
            let bytes = encode_geometry(geometry, metadata).unwrap();
            let binary = geopackage_binary(&bytes, metadata.srid).unwrap();
            let decoded = from_wkb_structural(binary.wkb, GeometryLimits::default()).unwrap();
            assert_eq!(decoded.dimension, OutputDimension::Three);
            assert_eq!(&decoded.geometry, geometry);
        }
        for empty in [
            Geometry::Point(None),
            Geometry::LineString(vec![]),
            Geometry::GeometryCollection(vec![]),
        ] {
            let bytes = encode_geometry(&empty, metadata).unwrap();
            let binary = geopackage_binary(&bytes, metadata.srid).unwrap();
            let decoded = from_wkb_structural(binary.wkb, GeometryLimits::default()).unwrap();
            assert_eq!(decoded.geometry, empty);
            assert_eq!(
                decoded.dimension,
                if z == GeoPackageZRequirement::Mandatory {
                    OutputDimension::Three
                } else {
                    OutputDimension::Two
                }
            );
        }
    }
    metadata.z = GeoPackageZRequirement::Prohibited;
    assert_eq!(
        encode_geometry(&geometries[0], metadata),
        Err(StoreError::InvalidFeature)
    );
    metadata.z = GeoPackageZRequirement::Mandatory;
    assert_eq!(
        encode_geometry(&Geometry::Point(Some(Coordinate::xy(1.0, 2.0))), metadata),
        Err(StoreError::InvalidFeature)
    );
    metadata.z = GeoPackageZRequirement::Optional;
    let mixed = Geometry::LineString(vec![a, Coordinate::xy(1.0, 1.0)]);
    assert_eq!(
        encode_geometry(&mixed, metadata),
        Err(StoreError::InvalidFeature)
    );
}

fn with_geometry(name: &str, geometry: Geometry) -> Feature {
    let mut value = feature(name);
    value
        .values
        .insert("geom".into(), Value::Geometry(geometry));
    value
}

async fn selected(store: &EditableGeoPackageStore, id: Option<&str>) -> Vec<Feature> {
    store
        .query(&context(), query(id))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap()
}

#[tokio::test]
async fn xyz_crud_receipt_reopen_and_failed_batch_rollback_keep_ordinates_and_keys() {
    let (_dir, path) = crate::tests::fixture();
    let db = Connection::open(&path).unwrap();
    db.execute_batch("DELETE FROM roads; UPDATE gpkg_geometry_columns SET z=1;")
        .unwrap();
    drop(db);
    EditableGeoPackageStore::initialize(&path, GENERATION).unwrap();
    let store = EditableGeoPackageStore::open(&path, GENERATION).unwrap();
    let context = context();
    let intent = intent();
    let original = Geometry::Point(Some(xyz(127.0, 37.0, -15.25)));
    let mut tx = store
        .begin(&context, TransactionMode::ReadWrite)
        .await
        .unwrap();
    tx.claim_edit(&intent).await.unwrap();
    let ids = tx
        .insert(
            &context,
            "roads",
            vec![with_geometry("xyz", original.clone())],
        )
        .await
        .unwrap();
    tx.record_edit(&intent, "xyz-saved").await.unwrap();
    tx.commit().await.unwrap();
    let store = EditableGeoPackageStore::open(&path, GENERATION).unwrap();
    let rows = selected(&store, Some(&ids[0])).await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].values["geom"], Value::Geometry(original));
    let mut tx = store
        .begin(&context, TransactionMode::ReadWrite)
        .await
        .unwrap();
    assert_eq!(
        tx.claim_edit(&intent).await.unwrap().unwrap().result,
        "xyz-saved"
    );
    tx.rollback().await.unwrap();
    let revised = Geometry::Point(Some(xyz(128.0, 38.0, 123.125)));
    let mut tx = store
        .begin(&context, TransactionMode::ReadWrite)
        .await
        .unwrap();
    assert_eq!(
        tx.update(
            &context,
            query(Some(&ids[0])),
            BTreeMap::from([("geom".into(), Value::Geometry(revised.clone()))])
        )
        .await
        .unwrap(),
        1
    );
    tx.commit().await.unwrap();
    let before = std::fs::read(&path).unwrap();
    let mut tx = store
        .begin(&context, TransactionMode::ReadWrite)
        .await
        .unwrap();
    // A valid Z row followed by forbidden XY must not commit a partial batch.
    assert!(
        tx.insert(
            &context,
            "roads",
            vec![
                with_geometry("staged", revised.clone()),
                feature("invalid-xy")
            ]
        )
        .await
        .is_err()
    );
    assert!(tx.commit().await.is_err());
    assert_eq!(std::fs::read(&path).unwrap(), before);
    let rows = selected(&store, None).await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].values["geom"], Value::Geometry(revised));
    let db = Connection::open(&path).unwrap();
    let bytes: Vec<u8> = db
        .query_row("SELECT geom FROM roads", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        from_wkb_structural(
            geopackage_binary(&bytes, 4326).unwrap().wkb,
            GeometryLimits::default()
        )
        .unwrap()
        .dimension,
        OutputDimension::Three
    );
    drop(db);
    let mut tx = store
        .begin(&context, TransactionMode::ReadWrite)
        .await
        .unwrap();
    assert_eq!(tx.delete(&context, query(Some(&ids[0]))).await.unwrap(), 1);
    tx.commit().await.unwrap();
    assert_eq!(selected(&store, None).await, [] as [Feature; 0]);
}
