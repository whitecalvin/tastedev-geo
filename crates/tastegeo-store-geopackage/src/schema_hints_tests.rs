use super::*;

#[tokio::test]
async fn declared_geometry_hints_preserve_generic_types_and_hidden_keys() {
    for (kind, hint) in [
        ("POINT", Some(SchemaTypeHint::Point)),
        ("LINESTRING", Some(SchemaTypeHint::Curve)),
        ("POLYGON", Some(SchemaTypeHint::Surface)),
        ("MULTIPOINT", Some(SchemaTypeHint::MultiPoint)),
        ("MULTILINESTRING", Some(SchemaTypeHint::MultiCurve)),
        ("MULTIPOLYGON", Some(SchemaTypeHint::MultiSurface)),
        ("GEOMETRY", None),
        ("GEOMETRYCOLLECTION", None),
    ] {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("geometry.gpkg");
        let connection = Connection::open(&path).unwrap();
        tests::set_container_header(&connection);
        tests::create_core_metadata(&connection);
        connection
            .execute_batch(&format!(
                "CREATE TABLE shapes (fid INTEGER PRIMARY KEY, label TEXT, shape {kind});"
            ))
            .unwrap();
        tests::insert_feature_metadata(&connection, "shapes", "shape", kind);
        drop(connection);
        for expose in [false, true] {
            let store = GeoPackageStore::open(&path)
                .unwrap()
                .with_primary_keys_exposed(expose);
            let context = QueryContext::new("geometry-schema", 1);
            let hints = store.schema_type_hints(&context, "shapes").await.unwrap();
            assert_eq!(hints.get("shape"), hint.as_ref(), "{kind}");
            assert_eq!(hints.len(), usize::from(hint.is_some()));
            let schema = store.schema(&context, "shapes").await.unwrap();
            assert_eq!(schema.geometry_attribute.as_deref(), Some("shape"));
            assert_eq!(schema.attributes.iter().any(|a| a.name == "fid"), expose);
        }
    }
}

#[tokio::test]
async fn geometry_hints_reject_unknown_cancelled_and_changed_sources() {
    let (_directory, path) = tests::fixture();
    let store = GeoPackageStore::open(&path).unwrap();
    let context = QueryContext::new("geometry-schema", 1);
    assert_eq!(
        store.schema_type_hints(&context, "missing").await,
        Err(StoreError::TypeNotFound)
    );
    let cancelled = QueryContext::new("cancelled-schema", 1);
    cancelled.cancellation.cancel();
    assert_eq!(
        store.schema_type_hints(&cancelled, "roads").await,
        Err(StoreError::Cancelled)
    );
    let connection = Connection::open(&path).unwrap();
    connection
        .execute("UPDATE roads SET lanes=lanes+1", [])
        .unwrap();
    drop(connection);
    assert!(store.schema_type_hints(&context, "roads").await.is_err());
}
