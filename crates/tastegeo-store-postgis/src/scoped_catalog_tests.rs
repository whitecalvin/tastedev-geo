fn scoped_table(name: &str, schema: &str, table: &str) -> CatalogRelation {
    CatalogRelation { type_name: name.into(), schema: schema.into(), table: table.into() }
}

fn scoped_view(name: &str) -> CatalogView {
    CatalogView {
        type_name: name.into(), schema: "second".into(),
        view: SqlView {
            name: "shared".into(), sql: "SELECT 1 AS id".into(), escape_sql: true,
            key_column: Some("id".into()), geometry: None, parameters: Vec::new(),
        },
    }
}

#[test]
fn scoped_catalog_retains_distinct_aliases_schemas_and_same_native_table_names() {
    let first = scoped_table("qa:first", "first", "shared");
    let second = scoped_table("qa:second", "second", "shared");
    let alias = scoped_table("qa:alias", "first", "shared");
    assert_eq!(validate_scoped_types(&[first.clone(), second, alias, first], &[scoped_view("qa:view")]), Ok(()));
    // Existing Unicode physical identifiers remain accepted; logical names are
    // map keys, never SQL fragments or replacements for the physical relation.
    assert_eq!(validate_scoped_types(&[scoped_table("qa:unicode", "자료", "피처")], &[]), Ok(()));
}

#[test]
fn scoped_catalog_never_overwrites_a_conflicting_table_or_view_mapping() {
    let first = scoped_table("qa:shared", "first", "shared");
    for other in [scoped_table("qa:shared", "second", "shared"), scoped_table("qa:shared", "first", "other")] {
        assert_eq!(validate_scoped_types(&[first.clone(), other], &[]), Err(StoreError::InvalidSchema));
    }
    assert_eq!(validate_scoped_types(&[first], &[scoped_view("qa:shared")]), Err(StoreError::InvalidSchema));
    assert_eq!(validate_scoped_types(&[], &[scoped_view("qa:view"), scoped_view("qa:view")]), Err(StoreError::InvalidSchema));
}

#[test]
fn scoped_catalog_keeps_identifier_sql_and_descriptor_count_limits() {
    assert_eq!(validate_scoped_types(&[], &[]), Err(StoreError::InvalidSchema));
    for name in ["", "qa:../shared", "qa:path/shared", "qa:bad\0name", "qa:bad;SELECT"] {
        assert_eq!(validate_scoped_types(&[scoped_table(name, "first", "shared")], &[]), Err(StoreError::InvalidSchema));
    }
    assert_eq!(validate_scoped_types(&[scoped_table(&"a".repeat(257), "first", "shared")], &[]), Err(StoreError::InvalidSchema));
    for (schema, table) in [("first;SELECT", "shared"), ("first", "shared\";SELECT")] {
        assert_eq!(validate_scoped_types(&[scoped_table("qa:valid", schema, table)], &[]), Err(StoreError::InvalidSchema));
    }
    let oversized = (0..257).map(|i| scoped_table(&format!("qa:alias{i}"), "first", "shared")).collect::<Vec<_>>();
    assert_eq!(validate_scoped_types(&oversized, &[]), Err(StoreError::InvalidSchema));
    let mut view = scoped_view("qa:view");
    view.view.sql = "SELECT 1; DELETE FROM secrets".into();
    assert_eq!(validate_scoped_types(&[], &[view]), Err(StoreError::InvalidSchema));
}
