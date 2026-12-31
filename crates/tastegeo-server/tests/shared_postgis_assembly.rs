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
    assert_eq!(fallback.issues.len(), 1);
    assert!(fallback.unreadable_resources.contains("qa:broken"));
    // The absent table costs the other stores nothing, not even their shared transactions.
    assert!(Arc::ptr_eq(
        &fallback.vector_stores["qa:unicode_store"],
        &fallback.vector_stores["qa:control_store"]
    ));
    assert_eq!(assert_public_reads(&fallback).await, original);
}

/// One store of 201 layers, among them a table without a key, a national map in one polygon and a
/// table that is made only later.
#[tokio::test]
#[allow(clippy::too_many_lines)]
#[ignore = "requires the same owned DB; makes and drops its own schema"]
async fn a_store_serves_large_and_measured_geometries_beside_an_unreadable_table() {
    use tastegeo_server::{AppState, OwsBootstrapLimits, RequestLimits};
    use tower::ServiceExt as _;
    owned_schema().await;
    let schema = format!("partial_{}", uuid::Uuid::new_v4().simple());
    let url = std::env::var("TASTEGEO_COMPOSITE_TEST_URL").unwrap();
    let (client, _) = tastegeo_postgis_transport::connect(&url).await.unwrap();
    client
        .batch_execute(&format!(
            "CREATE SCHEMA {schema}; SET search_path = {schema}, public;
             CREATE TABLE nation(id bigint PRIMARY KEY, geom geometry(MultiPolygon,5179));
             INSERT INTO nation SELECT 1, ST_Multi(ST_MakePolygon(ST_AddPoint(l, ST_StartPoint(l)))) FROM (SELECT ST_SetSRID(ST_MakeLine(ARRAY(SELECT ST_MakePoint(1000000 + (250000 + 5 * (i % 2)) * cos(2 * pi() * i / 3997317), 1900000 + (250000 + 5 * (i % 2)) * sin(2 * pi() * i / 3997317)) FROM generate_series(0, 3997316) i ORDER BY i)), 5179) l) ring;
             CREATE TABLE measured(id bigint PRIMARY KEY, \"용량(gw)\" float8, geom geometry(PointZM,4326));
             INSERT INTO measured VALUES (1, 2, ST_SetSRID(ST_MakePoint(127.5, 37, 1, 2), 4326));
             CREATE TABLE keyless(id bigint, geom geometry(Point,4326));
             INSERT INTO keyless VALUES (5, ST_Point(127.5, 37, 4326));"
        ))
        .await
        .unwrap();
    let mut catalog = catalog(&schema);
    catalog.stores.retain(|name, _| name == "qa:unicode_store");
    catalog.resources.clear();
    catalog.resource_metadata.clear();
    catalog.styles.insert(
        "qa:plain".into(),
        tastegeo_catalog::Style {
            name: "qa:plain".into(),
            title: None,
            abstract_text: None,
            source: r#"<StyledLayerDescriptor><Rule><PolygonSymbolizer><Fill><CssParameter name="fill">#336699</CssParameter></Fill><Stroke/></PolygonSymbolizer><PointSymbolizer><Graphic><Mark><WellKnownName>circle</WellKnownName><Fill/></Mark><Size>9</Size></Graphic></PointSymbolizer></Rule></StyledLayerDescriptor>"#.into(),
        },
    );
    let mut tables = vec![
        ("qa:nation".to_owned(), "nation", "EPSG:5179"),
        ("qa:keyless".to_owned(), "keyless", "EPSG:4326"),
        ("qa:late".to_owned(), "late", "EPSG:4326"),
    ];
    tables.extend((0..198).map(|i| (format!("qa:m{i}"), "measured", "EPSG:4326")));
    for (name, table, crs) in tables {
        add_store(&mut catalog, "qa:unicode_store", &schema, &name, table);
        catalog.resources.get_mut(&name).unwrap().native_crs = Some(crs.into());
        catalog.resource_metadata.insert(
            name.clone(),
            ResourceMetadata {
                title: name.clone(),
                abstract_text: Some("two\r\nlines".into()),
                ..Default::default()
            },
        );
        catalog.layers.insert(
            name.clone(),
            tastegeo_catalog::Layer {
                name: name.clone(),
                resource: name,
                default_style: Some("qa:plain".into()),
                queryable: true,
            },
        );
    }
    let bootstrap = tastegeo_server::bootstrap_ows_from_catalog_with_runtime_backends(
        catalog,
        "http://127.0.0.1/ows".into(),
        &OwsBootstrapLimits::default(),
        None,
        None,
        None,
    )
    .await
    .unwrap();
    assert_eq!(
        bootstrap.unreadable_resources.iter().collect::<Vec<_>>(),
        ["qa:late"]
    );
    assert_eq!(bootstrap.catalog.layers.len(), 200);
    assert_eq!(bootstrap.configured.layers.len(), 201);
    let (authenticator, policy) = tastegeo_server::anonymous_read_security();
    let runtime = Arc::new(tastegeo_server::ReloadableOwsHandler::new_with_catalog(
        bootstrap.handler,
        bootstrap.configured,
    ));
    let state = AppState::new(RequestLimits::default())
        .with_security(authenticator, policy)
        .with_ows_handler(runtime.clone())
        .with_rest_catalog(runtime)
        .with_catalog_rebuilder(Arc::new(tastegeo_server::CatalogRebuilder::new(
            "http://127.0.0.1/ows".into(),
            OwsBootstrapLimits::default(),
        )));
    let app = tastegeo_server::router(state.clone());
    let map = |layer: &str, crs: &str, bounds: &str| {
        format!(
            "/wms?SERVICE=WMS&REQUEST=GetMap&VERSION=1.1.1&LAYERS=qa:{layer}&STYLES=&SRS={crs}&BBOX={bounds}&WIDTH=300&HEIGHT=300&FORMAT=image/png"
        )
    };
    for (uri, expected) in [
        (
            map("nation", "EPSG:5179", "700000,1600000,1300000,2200000"),
            "PNG",
        ),
        (
            map("nation", "EPSG:5179", "1240000,1890000,1260000,1910000"),
            "PNG",
        ),
        (map("m0", "EPSG:4326", "127,36.5,128,37.5"), "PNG"),
        (map("keyless", "EPSG:4326", "127,36.5,128,37.5"), "PNG"),
        (map("late", "EPSG:4326", "127,36.5,128,37.5"), "LayerNotDefined"),
        (
            "/wfs?SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=qa:keyless&FEATUREID=keyless.1&OUTPUTFORMAT=application/json".to_owned(),
            "\"properties\":{\"id\":5}",
        ),
        (
            "/wfs?SERVICE=WFS&REQUEST=GetCapabilities&VERSION=2.0.0".to_owned(),
            "qa:m197",
        ),
        (
            "/wfs?SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=qa:m0&COUNT=1&OUTPUTFORMAT=application/json".to_owned(),
            "[127.5,37",
        ),
    ] {
        let started = std::time::Instant::now();
        let response = app
            .clone()
            .oneshot(
                axum::http::Request::get(&uri)
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let text = String::from_utf8_lossy(&body);
        println!("{:?} {} bytes {uri}", started.elapsed(), body.len());
        assert!(text.contains(expected), "{uri}: {text:.400}");
    }
    // The table appears: its layer returns without a restart or a change of the configuration.
    client
        .batch_execute("CREATE TABLE late AS SELECT * FROM keyless")
        .await
        .unwrap();
    let (stop, stopped) = tokio::sync::watch::channel(false);
    let recovery = tokio::spawn(tastegeo_server::recover_unavailable_stores(state, stopped));
    let mut returned = false;
    for _ in 0..60 {
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        let response = app
            .clone()
            .oneshot(
                axum::http::Request::get(map("late", "EPSG:4326", "127,36.5,128,37.5"))
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        returned = response.headers()["content-type"] == "image/png";
        if returned {
            break;
        }
    }
    stop.send(true).unwrap();
    recovery.await.unwrap();
    assert!(returned, "the layer of the late table is served");
    client
        .batch_execute(&format!("DROP SCHEMA {schema} CASCADE"))
        .await
        .unwrap();
}
