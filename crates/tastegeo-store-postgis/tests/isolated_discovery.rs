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
    assert!(matches!(
        PostgisStore::connect_named_relation(&url, "discovery", "no_key").await,
        Err(StoreError::TypeNotFound)
    ));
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
        ["absent", "bad(name)", "no_key"]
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
        PostgisCatalogStore::connect_named_relations(&url, "discovery", &["no_key".into()]).await,
        Err(StoreError::TypeNotFound)
    ));
}
