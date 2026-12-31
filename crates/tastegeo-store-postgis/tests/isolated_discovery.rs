//! Primary-key discovery against an owned disposable database, never an operator database.

use std::collections::BTreeMap;

use futures_util::TryStreamExt as _;
use tastegeo_datastore_api::{
    Predicate, Query, QueryContext, StoreError, TransactionMode, Value, VectorStore,
};
use tastegeo_store_postgis::{PostgisCatalogStore, PostgisStore};

#[tokio::test]
#[allow(clippy::too_many_lines)]
#[ignore = "requires the owned disposable PostgreSQL/PostGIS discovery database"]
async fn isolated_primary_key_include_and_composite_safety() {
    let url = std::env::var("TASTEGEO_DISCOVERY_TEST_URL").expect("owned database required");
    let marker = std::env::var("TASTEGEO_DISCOVERY_MARKER").expect("owned marker required");
    let (client, _) = tastegeo_postgis_transport::connect(&url).await.unwrap();
    let row = client
        .query_one(
            "SELECT current_database(), marker FROM public.test_environment",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, String>(0), "tastegeo_discovery_20261031");
    assert_eq!(row.get::<_, String>(1), marker);
    let privileged: bool = client.query_one("SELECT rolsuper OR rolcreatedb OR rolcreaterole FROM pg_roles WHERE rolname=current_user", &[]).await.unwrap().get(0);
    assert!(
        !privileged,
        "discovery must work for an ordinary application role"
    );
    // CREATE, not IF NOT EXISTS: a reused or foreign fixture must fail before any mutation.
    client.batch_execute("CREATE SCHEMA discovery; CREATE TABLE discovery.aaa_composite (part bigint, suffix bigint, geom geometry(Point,4326), PRIMARY KEY(part,suffix)); INSERT INTO discovery.aaa_composite VALUES(1,1,ST_Point(127,37,4326)),(1,2,ST_Point(128,38,4326)); CREATE TABLE discovery.included (id bigint, label text, geom geometry(Point,4326), PRIMARY KEY(id) INCLUDE(label,geom)); INSERT INTO discovery.included VALUES(7,'same',ST_Point(127,37,4326)),(8,'same',ST_Point(128,38,4326)); CREATE TABLE discovery.no_key (id bigint, geom geometry(Point,4326))").await.unwrap();
    let composite = PostgisStore::connect_named_relation(&url, "discovery", "aaa_composite")
        .await
        .unwrap();
    assert_eq!(
        composite.relation().primary_key_columns(),
        &["part", "suffix"]
    );
    let automatic = PostgisStore::connect_first_compatible(&url).await.unwrap();
    assert_eq!(
        automatic.relation().table(),
        "aaa_composite",
        "retain the complete key when selecting a composite relation"
    );
    let store = PostgisStore::connect_named_relation(&url, "discovery", "included")
        .await
        .unwrap();
    let query = Query {
        type_name: "included".into(),
        properties: None,
        predicate: None,
        bbox: None,
        sort: vec![],
        offset: 0,
        limit: None,
    };
    let rows: Vec<_> = store
        .query(&QueryContext::new("isolated-discovery", 20), query.clone())
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(rows.len(), 2);
    assert_ne!(rows[0].id, rows[1].id);
    let catalog =
        PostgisCatalogStore::connect_named_relations(&url, "discovery", &["included".into()])
            .await
            .unwrap();
    let routed: Vec<_> = catalog
        .query(&QueryContext::new("isolated-discovery", 20), query)
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(rows, routed);
    let context = QueryContext::new("included-key-rollback", 20);
    let mut transaction = store
        .begin(&context, TransactionMode::ReadWrite)
        .await
        .unwrap();
    let query = Query {
        type_name: "included".into(),
        properties: None,
        predicate: Some(Predicate::ResourceId(rows[0].id.clone())),
        bbox: None,
        sort: vec![],
        offset: 0,
        limit: None,
    };
    assert_eq!(
        transaction
            .update(
                &context,
                query.clone(),
                BTreeMap::from([("label".into(), Value::String("changed".into()))])
            )
            .await
            .unwrap(),
        1
    );
    let changed: Vec<_> = transaction
        .query(&context, query)
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(changed.len(), 1);
    assert_eq!(
        changed[0].id, rows[0].id,
        "INCLUDE values cannot change feature identity"
    );
    transaction.rollback().await.unwrap();
    let labels: Vec<String> = client
        .query("SELECT label FROM discovery.included ORDER BY id", &[])
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    assert_eq!(labels, ["same", "same"]);
    println!(
        "INCLUDE_FIDS={:?}; catalog parity, one-row mutation, stable ID and rollback verified",
        rows.iter().map(|r| &r.id).collect::<Vec<_>>()
    );
    assert!(
        PostgisStore::connect_named_relation(&url, "discovery", "no_key")
            .await
            .unwrap()
            .discovered_schema()
            .geometry_attribute
            .is_some()
    );
    assert!(
        PostgisCatalogStore::connect_named_relations(
            &url,
            "discovery",
            &["included".into(), "aaa_composite".into()]
        )
        .await
        .is_ok()
    );
    // One table that cannot be served leaves the others; a column that cannot is left out.
    client.batch_execute("CREATE TABLE discovery.odd_columns (id bigint PRIMARY KEY, \"용량(gw)\" float8, extra jsonb, label text, geom geometry(PointZM,4326)); INSERT INTO discovery.odd_columns VALUES(1,2.5,'{}','kept',ST_SetSRID(ST_MakePoint(127,37,5,9),4326))").await.unwrap();
    let mixed = PostgisCatalogStore::connect_named_relations(
        &url,
        "discovery",
        &[
            "odd_columns".into(),
            "no_key".into(),
            "absent".into(),
            "bad(name)".into(),
        ],
    )
    .await
    .unwrap();
    assert_eq!(
        mixed
            .unreadable()
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["absent", "bad(name)"]
    );
    let context = QueryContext::new("isolated-discovery", 20);
    let schema = mixed.schema(&context, "odd_columns").await.unwrap();
    assert_eq!(
        schema
            .attributes
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>(),
        ["id", "label", "geom"]
    );
    let rows: Vec<_> = mixed
        .query(
            &context,
            Query {
                type_name: "odd_columns".into(),
                properties: None,
                predicate: None,
                bbox: None,
                sort: vec![],
                offset: 0,
                limit: None,
            },
        )
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(rows[0].values["label"], Value::String("kept".into()));
    assert!(matches!(
        PostgisCatalogStore::connect_named_relations(&url, "discovery", &["absent".into()]).await,
        Err(StoreError::TypeNotFound)
    ));
}

/// Relations without a primary key are read, by the same feature ids each time, but not edited.
#[tokio::test]
#[allow(clippy::too_many_lines)]
#[ignore = "requires the owned disposable PostgreSQL/PostGIS discovery database"]
async fn isolated_relations_without_a_key_are_read_only() {
    let url = std::env::var("TASTEGEO_DISCOVERY_TEST_URL").expect("owned database required");
    let (client, _) = tastegeo_postgis_transport::connect(&url).await.unwrap();
    client
        .batch_execute(
            "CREATE SCHEMA keyless; SET search_path = keyless, public;
             CREATE TABLE plain (이름 text, geom geometry(Point,4326));
             INSERT INTO plain SELECT 'p' || i, ST_Point(120 + i / 1000.0, 37, 4326) FROM generate_series(1, 20000) i;
             CREATE INDEX plain_geom ON plain USING gist (geom); ANALYZE plain;
             CREATE TABLE parts (region int, geom geometry(Point,4326)) PARTITION BY LIST (region);
             CREATE TABLE parts_1 PARTITION OF parts FOR VALUES IN (1); CREATE TABLE parts_2 PARTITION OF parts FOR VALUES IN (2);
             INSERT INTO parts VALUES (1, ST_Point(127,37,4326)), (2, ST_Point(128,38,4326));
             CREATE VIEW looked AS SELECT * FROM plain WHERE 이름 IN ('p1','p2','p3');
             CREATE MATERIALIZED VIEW kept AS SELECT * FROM looked;
             CREATE TABLE refused (geom geometry(Point,4326)); REVOKE ALL ON refused FROM CURRENT_USER;",
        )
        .await
        .unwrap();
    let names = ["plain", "parts", "looked", "kept", "refused"].map(String::from);
    let store = PostgisCatalogStore::connect_named_relations(&url, "keyless", &names)
        .await
        .unwrap();
    assert_eq!(store.unreadable().iter().collect::<Vec<_>>(), ["refused"]);
    let context = QueryContext::new("isolated-keyless", 30_000);
    let query = |name: &str, id: Option<&str>| Query {
        type_name: name.into(),
        properties: None,
        predicate: id.map(|id| Predicate::ResourceId(id.into())),
        bbox: None,
        sort: vec![],
        offset: 0,
        limit: None,
    };
    for (name, count) in [("plain", 20_000), ("parts", 2), ("looked", 3), ("kept", 3)] {
        let schema = store.schema(&context, name).await.unwrap();
        assert_eq!(schema.geometry_attribute.as_deref(), Some("geom"));
        assert_eq!(schema.crs, Some(tastegeo_crs::CrsId::Epsg(4326)));
        assert_eq!(schema.attributes.len(), 2, "{name}: the id is no attribute");
        assert_eq!(
            store.schema_type_hints(&context, name).await.unwrap().len(),
            1
        );
        let rows: Vec<_> = store
            .query(&context, query(name, None))
            .await
            .unwrap()
            .try_collect()
            .await
            .unwrap();
        assert_eq!(rows.len(), count);
        let ids: std::collections::BTreeSet<_> = rows.iter().map(|row| &row.id).collect();
        assert_eq!(ids.len(), count, "{name}: every row has its own id");
        let last = rows.last().unwrap();
        let found: Vec<_> = store
            .query(&context, query(name, Some(&last.id)))
            .await
            .unwrap()
            .try_collect()
            .await
            .unwrap();
        assert_eq!(found, std::slice::from_ref(last), "{name}");
        let mut transaction = store
            .begin(&context, TransactionMode::ReadWrite)
            .await
            .unwrap();
        assert_eq!(
            transaction
                .delete(&context, query(name, Some(&last.id)))
                .await,
            Err(StoreError::InvalidQuery)
        );
        transaction.rollback().await.unwrap();
    }
    // A map of a small area finds its rows by the spatial index.
    let single = PostgisStore::connect_named_relation(&url, "keyless", "plain")
        .await
        .unwrap();
    let mut area = query("plain", None);
    area.bbox = Some((
        tastegeo_geometry::Envelope::new(120.0, 36.0, 120.01, 38.0),
        tastegeo_crs::CrsId::Epsg(4326),
    ));
    let plan =
        tastegeo_store_postgis::plan_query(single.relation(), single.discovered_schema(), &area)
            .unwrap();
    client
        .batch_execute("SET plan_cache_mode = force_generic_plan; SET enable_seqscan = off")
        .await
        .unwrap();
    client
        .batch_execute(&format!("PREPARE area AS {}", plan.sql()))
        .await
        .unwrap();
    let places: i64 = client
        .query_one(
            "SELECT cardinality(parameter_types)::int8 FROM pg_prepared_statements WHERE name = 'area'",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    let nulls = vec!["NULL"; usize::try_from(places).unwrap()].join(", ");
    let explained = client
        .query(&format!("EXPLAIN EXECUTE area({nulls})"), &[])
        .await
        .unwrap()
        .iter()
        .map(|row| row.get::<_, String>(0))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(explained.contains("plain_geom"), "{explained}");
    client
        .batch_execute("DROP SCHEMA keyless CASCADE")
        .await
        .unwrap();
}
