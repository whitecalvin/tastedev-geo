fn scoped_catalog() -> tastegeo_catalog::Catalog {
    let mut catalog = tastegeo_catalog::Catalog::default();
    for (store_name, schema, resource) in [("qa:a", "first", "qa:first"), ("qa:b", "second", "qa:second")] {
        catalog.stores.insert(store_name.into(), tastegeo_catalog::Store {
            name: store_name.into(), workspace: "qa".into(),
            endpoint: tastegeo_catalog::StoreEndpoint::Database {
                connection: tastegeo_catalog::SecretReference::environment("POSTGIS_URL").unwrap(),
            },
            kind: tastegeo_catalog::StoreKind::Vector, native_schema: Some(schema.into()),
            expose_primary_keys: Some(true),
        });
        catalog.resources.insert(resource.into(), tastegeo_catalog::Resource {
            name: resource.into(), store: store_name.into(), native_crs: Some("EPSG:4326".into()),
            kind: tastegeo_catalog::ResourceKind::Feature, native_name: Some("shared".into()),
        });
    }
    catalog
}

#[test]
fn scoped_assembly_preserves_same_native_names_and_original_sql_views() {
    let mut catalog = scoped_catalog();
    catalog.resources.insert("qa:view".into(), tastegeo_catalog::Resource {
        name: "qa:view".into(), store: "qa:b".into(), native_crs: None,
        kind: tastegeo_catalog::ResourceKind::Feature, native_name: Some("shared".into()),
    });
    let view = tastegeo_catalog::VirtualTable {
        name: "shared".into(), sql: "SELECT id FROM first.shared".into(),
        escape_sql: true, key_column: Some("id".into()), ..Default::default()
    };
    catalog.resource_metadata.insert("qa:view".into(), tastegeo_catalog::ResourceMetadata {
        virtual_table: Some(view.clone()), ..Default::default()
    });
    let resources = catalog.resources.values().collect::<Vec<_>>();
    let scoped = scoped_postgis_relations(&catalog, &resources).unwrap();
    assert_eq!(scoped.tables, vec![
        tastegeo_store_postgis::CatalogRelation { type_name: "table_0".into(), schema: "first".into(), table: "shared".into() },
        tastegeo_store_postgis::CatalogRelation { type_name: "table_1".into(), schema: "second".into(), table: "shared".into() },
    ]);
    assert_eq!(scoped.views, vec![tastegeo_store_postgis::CatalogView {
        type_name: "view_0".into(), schema: "second".into(), view: sql_view_of(&view),
    }]);
    assert_eq!(scoped.type_names, BTreeMap::from([
        ("qa:first".into(), "table_0".into()), ("qa:second".into(), "table_1".into()), ("qa:view".into(), "view_0".into()),
    ]));
    assert_eq!(shared_postgis_store_groups(&catalog).get("POSTGIS_URL"), Some(&vec!["qa:a".into(), "qa:b".into()]));
}

#[test]
fn scoped_assembly_counts_physical_tables_without_restricting_existing_public_aliases() {
    let mut catalog = scoped_catalog();
    for index in 0..300 {
        let name = format!("qa:alias{index:03}");
        let mut resource = catalog.resources["qa:first"].clone();
        resource.name.clone_from(&name);
        catalog.resources.insert(name, resource);
    }
    let resources = catalog.resources.values().collect::<Vec<_>>();
    let scoped = scoped_postgis_relations(&catalog, &resources).unwrap();
    assert_eq!(scoped.tables.len(), 2);
    assert_eq!(scoped.type_names.len(), 302);
    for index in 0..300 {
        assert_eq!(scoped.type_names[&format!("qa:alias{index:03}")], scoped.type_names["qa:first"]);
    }
    assert_ne!(scoped.type_names["qa:first"], scoped.type_names["qa:second"]);
}

#[test]
fn scoped_assembly_refuses_missing_physical_metadata_instead_of_guessing_a_schema() {
    let mut catalog = scoped_catalog();
    catalog.stores.get_mut("qa:b").unwrap().native_schema = None;
    let resources = catalog.resources.values().collect::<Vec<_>>();
    assert!(scoped_postgis_relations(&catalog, &resources).is_none());
    catalog.stores.get_mut("qa:b").unwrap().native_schema = Some("second".into());
    catalog.resources.get_mut("qa:second").unwrap().native_name = None;
    let resources = catalog.resources.values().collect::<Vec<_>>();
    assert!(scoped_postgis_relations(&catalog, &resources).is_none());
}
