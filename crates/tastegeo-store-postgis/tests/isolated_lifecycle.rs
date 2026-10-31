//! Lifecycle checks require a disposable database and its unguessable ownership marker.
use std::time::Duration;

use tastegeo_datastore_api::{Query, QueryContext, SchemaTypeHint, StoreError, VectorStore};
use tastegeo_store_postgis::{PostgisCatalogStore, PostgisStore};

async fn fixture() -> (String, tokio_postgres::Client) {
    let url = std::env::var("TASTEGEO_LIFECYCLE_URL").expect("owned application URL required");
    let admin = std::env::var("TASTEGEO_LIFECYCLE_ADMIN_URL").expect("owned controller required");
    let marker = std::env::var("TASTEGEO_LIFECYCLE_MARKER").expect("owned marker required");
    let (client, _) = tastegeo_postgis_transport::connect(&admin).await.unwrap();
    let row = client
        .query_one(
            "SELECT current_database(), marker FROM public.test_environment",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, String>(0), "tastegeo_lifecycle_20261031");
    assert_eq!(row.get::<_, String>(1), marker);
    (url, client)
}

#[tokio::test]
#[ignore = "requires the owned disposable lifecycle database"]
async fn isolated_metadata_snapshot_survives_connection_loss() {
    let (url, admin) = fixture().await;
    let url = format!("{url} application_name=life_metadata_probe");
    let single = PostgisStore::connect_named_relation(&url, "sandbox", "points")
        .await
        .unwrap();
    let catalog = PostgisCatalogStore::connect_named_relations(&url, "sandbox", &["points".into()])
        .await
        .unwrap();
    let ctx = QueryContext::new("metadata", 10);
    assert_eq!(
        single.schema_type_hints(&ctx, "points").await.unwrap()["geom"],
        SchemaTypeHint::Point
    );
    assert_eq!(
        catalog.schema_type_hints(&ctx, "points").await.unwrap()["geom"],
        SchemaTypeHint::Point
    );
    admin.query("SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname=current_database() AND application_name='life_metadata_probe' AND pid<>pg_backend_pid()", &[]).await.unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(
        single.schema_type_hints(&ctx, "points").await.unwrap()["geom"],
        SchemaTypeHint::Point
    );
    assert_eq!(
        catalog.schema_type_hints(&ctx, "points").await.unwrap()["geom"],
        SchemaTypeHint::Point
    );
}

#[tokio::test]
#[ignore = "requires the owned disposable lifecycle database"]
async fn isolated_cancel_interrupts_connection_acquisition() {
    let (_url, _admin) = fixture().await;
    let port: u16 = std::env::var("TASTEGEO_LIFECYCLE_PORT")
        .unwrap()
        .parse()
        .unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let proxy_port = listener.local_addr().unwrap().port();
    let proxy = tokio::spawn(async move {
        let (mut first, _) = listener.accept().await.unwrap();
        let mut backend = tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .unwrap();
        tokio::spawn(async move {
            let _ = tokio::io::copy_bidirectional(&mut first, &mut backend).await;
        });
        let (_held, _) = listener.accept().await.unwrap();
        std::future::pending::<()>().await;
    });
    let url = format!(
        "host=127.0.0.1 port={proxy_port} user=life_app dbname=tastegeo_lifecycle_20261031 sslmode=disable connect_timeout=1 application_name=life_cancel_probe"
    );
    let store = PostgisStore::connect_named_relation(&url, "sandbox", "points")
        .await
        .unwrap();
    let ctx = QueryContext::new("cancel-connect", 10);
    let signal = ctx.cancellation.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(100)).await;
        signal.cancel();
    });
    let q = Query {
        type_name: "points".into(),
        properties: None,
        predicate: None,
        bbox: None,
        sort: vec![],
        offset: 0,
        limit: None,
    };
    let result = tokio::time::timeout(Duration::from_millis(800), store.query(&ctx, q)).await;
    proxy.abort();
    assert!(
        matches!(result, Ok(Err(StoreError::Cancelled))),
        "connection acquisition must observe request cancellation"
    );
}
