//! One real atomic backend for equal table names in distinct owned schemas.
use futures_util::TryStreamExt as _;
use std::collections::BTreeMap;
use tastegeo_datastore_api::{
    Feature, InsertIdentity, Predicate, Query, QueryContext, StoreError, Transaction,
    TransactionMode, Value, VectorStore,
};
use tastegeo_store_postgis::{CatalogRelation, CatalogView, PostgisCatalogStore, SqlView};

fn query(name: &str, id: Option<&str>) -> Query {
    Query {
        type_name: name.into(),
        properties: None,
        predicate: id.map(|id| Predicate::ResourceId(id.into())),
        bbox: None,
        sort: Vec::new(),
        offset: 0,
        limit: None,
    }
}

async fn rows(store: &PostgisCatalogStore, context: &QueryContext, name: &str) -> Vec<Feature> {
    let mut rows: Vec<Feature> = store
        .query(context, query(name, None))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    rows.sort_by(|a, b| a.id.cmp(&b.id));
    rows
}

async fn owned_store() -> (PostgisCatalogStore, String) {
    let url = std::env::var("TASTEGEO_COMPOSITE_TEST_URL").expect("owned database required");
    let marker = std::env::var("TASTEGEO_COMPOSITE_MARKER").expect("owned marker required");
    let schema =
        std::env::var("TASTEGEO_UNICODE_KEY_SCHEMA").expect("retained Unicode schema required");
    let tag =
        std::env::var("TASTEGEO_SHARED_SCHEMA_TAG").expect("marked control relation required");
    let generation =
        std::env::var("TASTEGEO_SHARED_SCHEMA_GENERATION").expect("original generation required");
    assert!(
        schema.strip_prefix("unicode_key_").is_some_and(
            |suffix| suffix.len() == 12 && suffix.bytes().all(|b| b.is_ascii_hexdigit())
        )
    );
    let (client, _) = tastegeo_postgis_transport::connect(&url).await.unwrap();
    let row = client
        .query_one(
            "SELECT current_database(), marker, current_user FROM public.test_environment",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, String>(0), "tastegeo_composite_20261102");
    assert!(row.get::<_, String>(1) == marker, "Owned marker mismatch");
    assert_eq!(row.get::<_, String>(2), "store_app");
    let row = client
        .query_one(
            "SELECT obj_description('composite.unicode_keys'::regclass, 'pg_class')",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, String>(0), tag);
    let tables = [
        CatalogRelation {
            type_name: "qa:unicode".into(),
            schema: schema.clone(),
            table: "unicode_keys".into(),
        },
        CatalogRelation {
            type_name: "qa:control".into(),
            schema: "composite".into(),
            table: "unicode_keys".into(),
        },
        CatalogRelation {
            type_name: "qa:alias".into(),
            schema,
            table: "unicode_keys".into(),
        },
    ];
    let views = [CatalogView {
        type_name: "qa:readonly".into(),
        schema: "composite".into(),
        view: SqlView {
            name: "shared_view".into(),
            sql: "SELECT label FROM composite.unicode_keys".into(),
            escape_sql: true,
            key_column: Some("label".into()),
            geometry: None,
            parameters: Vec::new(),
        },
    }];
    let store = PostgisCatalogStore::connect_scoped_relations_and_views(&url, &tables, &views)
        .await
        .unwrap();
    (store, generation)
}

async fn stage_changes(tx: &mut dyn Transaction, context: &QueryContext) {
    let suffix = uuid::Uuid::new_v4().simple().to_string();
    let region = format!("범위_{suffix}");
    let first_id = format!("7120.{region}");
    let second_id = format!("{region}.7130");
    for (name, number, label, expected) in [
        ("qa:unicode", 7120, "scoped-unicode", &first_id),
        ("qa:control", 7130, "scoped-control", &second_id),
    ] {
        let result = tx
            .insert(
                context,
                name,
                vec![Feature {
                    id: "new".into(),
                    values: BTreeMap::from([
                        ("순번".into(), Value::Int64(number)),
                        ("구역".into(), Value::String(region.clone())),
                        ("label".into(), Value::String(label.into())),
                    ]),
                }],
            )
            .await
            .unwrap();
        assert_eq!(result, vec![expected.clone()]);
    }
    for (name, id, label) in [
        ("qa:unicode", &first_id, "scoped-unicode"),
        ("qa:alias", &first_id, "scoped-unicode"),
        ("qa:control", &second_id, "scoped-control"),
    ] {
        let found: Vec<Feature> = tx
            .query(context, query(name, Some(id)))
            .await
            .unwrap()
            .try_collect()
            .await
            .unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].values["label"], Value::String(label.into()));
    }
    assert_eq!(
        tx.update(
            context,
            query("qa:unicode", Some(&first_id)),
            BTreeMap::from([("label".into(), Value::String("updated".into()))])
        )
        .await
        .unwrap(),
        1
    );
    assert_eq!(
        tx.delete(context, query("qa:control", Some(&second_id)))
            .await
            .unwrap(),
        1
    );
    let denied = tx
        .insert(
            context,
            "qa:readonly",
            vec![Feature {
                id: "new".into(),
                values: BTreeMap::from([("label".into(), Value::String("forbidden".into()))]),
            }],
        )
        .await;
    assert_eq!(denied, Err(StoreError::InvalidQuery));
}

#[tokio::test]
#[ignore = "requires marked owned database, retained Unicode schema and shared-schema control relation"]
async fn scoped_catalog_keeps_schema_key_order_aliases_and_cross_schema_rollback() {
    let (store, generation) = owned_store().await;
    let mut context = QueryContext::new("scoped-postgis-rollback", 100);
    context.insert_identity = InsertIdentity::ProvidedAttributes;
    assert_eq!(store.identifier_attributes("qa:unicode"), ["순번", "구역"]);
    assert_eq!(store.identifier_attributes("qa:control"), ["구역", "순번"]);
    assert_eq!(
        store.schema(&context, "qa:unicode").await.unwrap().name,
        "qa:unicode"
    );
    assert_eq!(
        store.schema(&context, "qa:control").await.unwrap().name,
        "qa:control"
    );
    let first_before = rows(&store, &context, "qa:unicode").await;
    let second_before = rows(&store, &context, "qa:control").await;
    assert_eq!(rows(&store, &context, "qa:alias").await, first_before);
    assert_eq!(
        second_before
            .iter()
            .map(|f| f.id.as_str())
            .collect::<Vec<_>>(),
        ["control.9"]
    );
    let mut tx = store
        .begin(&context, TransactionMode::ReadWrite)
        .await
        .unwrap();
    tx.edit_generation(&generation).await.unwrap();
    stage_changes(tx.as_mut(), &context).await;
    tx.rollback().await.unwrap();
    assert_eq!(rows(&store, &context, "qa:unicode").await, first_before);
    assert_eq!(rows(&store, &context, "qa:control").await, second_before);
    assert_eq!(rows(&store, &context, "qa:alias").await, first_before);
}
