//! Actual same-DB schema coordination and bounded per-store fallback.
use futures_util::TryStreamExt as _;
use std::sync::Arc;
use tastegeo_catalog::{
    Catalog, Namespace, Resource, ResourceKind, ResourceMetadata, SecretReference, Store,
    StoreEndpoint, StoreKind, VirtualTable, Workspace,
};
use tastegeo_datastore_api::{Feature, Query, QueryContext, VectorStore};
use tastegeo_server::{StoreAssembly, assemble_vector_stores};

fn add_store(catalog: &mut Catalog, store: &str, schema: &str, resource: &str, table: &str) {
    catalog.stores.insert(
        store.into(),
        Store {
            name: store.into(),
            workspace: "qa".into(),
            endpoint: StoreEndpoint::Database {
                connection: SecretReference::environment("POSTGIS_URL").unwrap(),
            },
            kind: StoreKind::Vector,
            native_schema: Some(schema.into()),
            expose_primary_keys: Some(true),
        },
    );
    catalog.resources.insert(
        resource.into(),
        Resource {
            name: resource.into(),
            store: store.into(),
            native_crs: Some("EPSG:4326".into()),
            kind: ResourceKind::Feature,
            native_name: Some(table.into()),
        },
    );
}

fn catalog(schema: &str) -> Catalog {
    let mut catalog = Catalog::default();
    catalog
        .workspaces
        .insert("qa".into(), Workspace { name: "qa".into() });
    catalog.namespaces.insert(
        "qa".into(),
        Namespace {
            prefix: "qa".into(),
            uri: "urn:qa".into(),
            workspace: "qa".into(),
        },
    );
    add_store(
        &mut catalog,
        "qa:unicode_store",
        schema,
        "qa:unicode",
        "unicode_keys",
    );
    add_store(
        &mut catalog,
        "qa:control_store",
        "composite",
        "qa:control",
        "unicode_keys",
    );
    for index in 0..300 {
        let name = format!("qa:alias{index:03}");
        let mut resource = catalog.resources["qa:unicode"].clone();
        resource.name.clone_from(&name);
        catalog.resources.insert(name, resource);
    }
    catalog.resources.insert(
        "qa:view".into(),
        Resource {
            name: "qa:view".into(),
            store: "qa:control_store".into(),
            native_crs: None,
            kind: ResourceKind::Feature,
            native_name: Some("shared_view".into()),
        },
    );
    catalog.resource_metadata.insert(
        "qa:view".into(),
        ResourceMetadata {
            title: "Shared schema read-only view".into(),
            virtual_table: Some(VirtualTable {
                name: "shared_view".into(),
                sql: "SELECT label FROM composite.unicode_keys".into(),
                escape_sql: true,
                key_column: Some("label".into()),
                ..Default::default()
            }),
            ..Default::default()
        },
    );
    catalog
}

async fn rows(store: &dyn VectorStore, name: &str) -> Vec<Feature> {
    let context = QueryContext::new("shared-schema-assembly", 100);
    let mut rows: Vec<Feature> = store
        .query(
            &context,
            Query {
                type_name: name.into(),
                properties: None,
                predicate: None,
                bbox: None,
                sort: Vec::new(),
                offset: 0,
                limit: None,
            },
        )
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    rows.sort_by(|a, b| a.id.cmp(&b.id));
    rows
}

async fn owned_schema() -> String {
    let url = std::env::var("TASTEGEO_COMPOSITE_TEST_URL").expect("owned DB required");
    let marker = std::env::var("TASTEGEO_COMPOSITE_MARKER").expect("owned marker required");
    let schema = std::env::var("TASTEGEO_UNICODE_KEY_SCHEMA").expect("owned schema required");
    let tag = std::env::var("TASTEGEO_SHARED_SCHEMA_TAG").expect("owned control required");
    assert!(
        schema.strip_prefix("unicode_key_").is_some_and(
            |suffix| suffix.len() == 12 && suffix.bytes().all(|b| b.is_ascii_hexdigit())
        )
    );
    assert!(
        std::env::var("POSTGIS_URL").is_ok_and(|actual| actual == url),
        "Owned connection binding mismatch"
    );
    let (client, _) = tastegeo_postgis_transport::connect(&url).await.unwrap();
    let row = client
        .query_one(
            "SELECT current_database(),marker,current_user FROM public.test_environment",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, String>(0), "tastegeo_composite_20261102");
    assert!(row.get::<_, String>(1) == marker, "Owned marker mismatch");
    assert_eq!(row.get::<_, String>(2), "store_app");
    let row = client
        .query_one(
            "SELECT obj_description('composite.unicode_keys'::regclass,'pg_class')",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, String>(0), tag);
    schema
}

async fn assert_public_reads(assembly: &StoreAssembly) -> Vec<Feature> {
    let first = &assembly.vector_stores["qa:unicode_store"];
    let second = &assembly.vector_stores["qa:control_store"];
    let original = rows(first.as_ref(), "qa:unicode").await;
    assert_eq!(rows(first.as_ref(), "qa:alias299").await, original);
    assert_eq!(
        rows(second.as_ref(), "qa:control")
            .await
            .iter()
            .map(|f| f.id.as_str())
            .collect::<Vec<_>>(),
        ["control.9"]
    );
    assert_eq!(
        rows(second.as_ref(), "qa:view")
            .await
            .iter()
            .map(|f| f.id.as_str())
            .collect::<Vec<_>>(),
        ["control-original"]
    );
    original
}

#[tokio::test]
#[ignore = "requires marked owned DB, shared-schema control and POSTGIS_URL resolved to its minimum-privilege role"]
async fn same_secret_schemas_share_atomic_backend_and_bad_descriptor_preserves_individual_reads() {
    let schema = owned_schema().await;
    let catalog = catalog(&schema);
    let assembly = assemble_vector_stores(&catalog).await.unwrap();
    assert_eq!(assembly.issues, Vec::new());
    assert!(Arc::ptr_eq(
        &assembly.vector_stores["qa:unicode_store"],
        &assembly.vector_stores["qa:control_store"]
    ));
    let original = assert_public_reads(&assembly).await;
    let mut broken = catalog.clone();
    add_store(
        &mut broken,
        "qa:broken_store",
        "composite",
        "qa:broken",
        &format!("absent_{}", uuid::Uuid::new_v4().simple()),
    );
    let fallback = assemble_vector_stores(&broken).await.unwrap();
    assert!(!fallback.vector_stores.contains_key("qa:broken_store"));
    assert!(
        fallback
            .issues
            .iter()
            .any(|issue| issue.store == "qa:broken_store"
                && issue.code == "postgis-relation-unavailable")
    );
    assert!(!Arc::ptr_eq(
        &fallback.vector_stores["qa:unicode_store"],
        &fallback.vector_stores["qa:control_store"]
    ));
    assert_eq!(assert_public_reads(&fallback).await, original);
}
