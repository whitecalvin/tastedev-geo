//! Opt-in Unicode-key SQL regression on the retained, marked separate schema.
use std::collections::BTreeMap;

use futures_util::TryStreamExt as _;
use tastegeo_datastore_api::{
    Feature, InsertIdentity, Predicate, Query, QueryContext, TransactionMode, Value, VectorStore,
};
use tastegeo_store_postgis::PostgisStore;

async fn fixture() -> PostgisStore {
    let url = std::env::var("TASTEGEO_COMPOSITE_TEST_URL").expect("owned database required");
    let marker = std::env::var("TASTEGEO_COMPOSITE_MARKER").expect("owned marker required");
    let schema =
        std::env::var("TASTEGEO_UNICODE_KEY_SCHEMA").expect("owned separate schema required");
    assert!(schema.strip_prefix("unicode_key_").is_some_and(|suffix| {
        suffix.len() == 12 && suffix.bytes().all(|byte| byte.is_ascii_hexdigit())
    }));
    let (client, _) = tastegeo_postgis_transport::connect(&url).await.unwrap();
    let row = client
        .query_one(
            "SELECT current_database(), marker, current_user FROM public.test_environment",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, String>(0), "tastegeo_composite_20261102");
    assert_eq!(row.get::<_, String>(1), marker);
    assert_eq!(row.get::<_, String>(2), "store_app");
    PostgisStore::connect_named_relation(&url, &schema, "unicode_keys")
        .await
        .unwrap()
}

fn query(id: Option<&str>) -> Query {
    Query {
        type_name: "unicode_keys".into(),
        properties: None,
        predicate: id.map(|value| Predicate::ResourceId(value.to_owned())),
        bbox: None,
        sort: Vec::new(),
        offset: 0,
        limit: None,
    }
}

async fn rows(store: &PostgisStore, context: &QueryContext) -> Vec<Feature> {
    let mut rows: Vec<Feature> = store
        .query(context, query(None))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    rows.sort_by(|a, b| a.id.cmp(&b.id));
    rows
}

#[tokio::test]
#[ignore = "requires owned marked database and retained Unicode-key fixture schema"]
async fn unicode_key_discovery_crud_and_rollback_preserve_order_and_rows() {
    let store = fixture().await;
    let mut context = QueryContext::new("unicode-key-regression", 100);
    context.insert_identity = InsertIdentity::ProvidedAttributes;
    assert_eq!(
        store.identifier_attributes("unicode_keys"),
        ["순번", "구역"]
    );
    let schema = store.schema(&context, "unicode_keys").await.unwrap();
    for name in ["순번", "구역"] {
        assert!(
            schema
                .attributes
                .iter()
                .any(|attribute| attribute.name == name)
        );
    }
    let before = rows(&store, &context).await;
    assert_eq!(
        before.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
        ["7.서울", "8.부산"]
    );
    let mut tx = store
        .begin(&context, TransactionMode::ReadWrite)
        .await
        .unwrap();
    let inserted = tx
        .insert(
            &context,
            "unicode_keys",
            vec![Feature {
                id: "new".into(),
                values: BTreeMap::from([
                    ("순번".into(), Value::Int64(7108)),
                    ("구역".into(), Value::String("새구역".into())),
                    ("label".into(), Value::String("inserted".into())),
                ]),
            }],
        )
        .await
        .unwrap();
    assert_eq!(inserted, ["7108.새구역"]);
    assert_eq!(
        tx.update(
            &context,
            query(Some("7.서울")),
            BTreeMap::from([("label".into(), Value::String("미확정".into()))])
        )
        .await
        .unwrap(),
        1
    );
    assert_eq!(tx.delete(&context, query(Some("8.부산"))).await.unwrap(), 1);
    let found: Vec<Feature> = tx
        .query(&context, query(Some("7108.새구역")))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].values["순번"], Value::Int64(7108));
    assert_eq!(found[0].values["구역"], Value::String("새구역".into()));
    tx.rollback().await.unwrap();
    assert_eq!(rows(&store, &context).await, before);
}
