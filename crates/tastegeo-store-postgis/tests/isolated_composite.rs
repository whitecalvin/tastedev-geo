//! Real composite-key writes against an explicitly marked, owned disposable database.
use std::collections::BTreeMap;

use futures_util::TryStreamExt as _;
use tastegeo_datastore_api::{
    Arithmetic, Comparison, Feature, InsertIdentity, JoinPredicate, JoinProperty, JoinQuery,
    JoinSource, Literal, Predicate, Query, QueryContext, TransactionMode, Value, VectorStore,
};
use tastegeo_ogc_common::RequestContext;
use tastegeo_store_postgis::{PostgisCatalogStore, PostgisStore};

#[tokio::test]
#[ignore = "requires owned disposable composite database and matching environment marker"]
async fn isolated_transaction_reply_budget_rolls_back_all_three_protocols() {
    let url = std::env::var("TASTEGEO_COMPOSITE_TEST_URL").expect("owned database required");
    let marker = std::env::var("TASTEGEO_COMPOSITE_MARKER").expect("owned marker required");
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
    let store = PostgisStore::connect_named_relation(&url, "composite", "assets")
        .await
        .unwrap();
    let context = QueryContext::new("reply-budget", 100);
    let before: Vec<_> = store
        .query(&context, query(None))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(before.len(), 4);
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    for (major, minor) in [(1, 0), (1, 1), (2, 0)] {
        let tenant = format!(
            "reply-budget-{}-{nonce}-{major}-{minor}",
            std::process::id()
        );
        let plan = tastegeo_wfs::TransactionPlan {
            version: tastegeo_ogc_common::Version {
                major,
                minor,
                patch: 0,
            },
            operations: vec![tastegeo_wfs::TransactionOperation::Insert {
                type_name: "assets".into(),
                identity: InsertIdentity::ProvidedAttributes,
                features: vec![Feature {
                    id: "new".into(),
                    values: BTreeMap::from([
                        ("tenant".into(), Value::String(tenant)),
                        ("part".into(), Value::Int64(7106)),
                        (
                            "label".into(),
                            Value::String("reply-budget-rollback".into()),
                        ),
                    ]),
                }],
            }],
            lock_id: None,
            release_action: tastegeo_wfs::LockAction::All,
            handles: tastegeo_wfs::TransactionHandles {
                transaction: Some("root".into()),
                insertions: vec![tastegeo_wfs::InsertHandleBatch {
                    count: 1,
                    handle: Some("batch".into()),
                }],
            },
            // The labels fit. The actual transaction response does not, so the
            // executor must roll back the successful INSERT before COMMIT.
            response_limit: Some(64),
        };
        assert_eq!(
            tastegeo_wfs::execute_transaction(&store, &context, &plan).await,
            Err(tastegeo_wfs::WfsError::OutputLimit)
        );
        let after: Vec<_> = store
            .query(&context, query(None))
            .await
            .unwrap()
            .try_collect()
            .await
            .unwrap();
        assert_eq!(before, after);
    }
}

#[tokio::test]
#[ignore = "requires owned disposable composite database and matching environment marker"]
#[allow(clippy::too_many_lines)]
async fn isolated_composite_visibility_preserves_shared_atomic_identity() {
    let url = std::env::var("TASTEGEO_COMPOSITE_TEST_URL").unwrap();
    let marker = std::env::var("TASTEGEO_COMPOSITE_MARKER").unwrap();
    let (client, _) = tastegeo_postgis_transport::connect(&url).await.unwrap();
    let row = client
        .query_one(
            "SELECT current_database(), marker FROM public.test_environment",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, String>(0), "tastegeo_composite_20261102");
    assert_eq!(row.get::<_, String>(1), marker);
    let backend: std::sync::Arc<dyn VectorStore> = std::sync::Arc::new(
        PostgisCatalogStore::connect_named_relations(
            &url,
            "composite",
            &[
                "assets".into(),
                "uuid_assets".into(),
                "numeric_assets".into(),
            ],
        )
        .await
        .unwrap(),
    );
    let mut routed = tastegeo_datastore_api::RoutedVectorStore::new();
    for (public, native, exposed) in [
        ("qa:shown", "assets", true),
        ("qa:hidden", "assets", false),
        ("qa:uuid", "uuid_assets", false),
        ("qa:numeric", "numeric_assets", false),
    ] {
        routed
            .add_route(public, native, std::sync::Arc::clone(&backend))
            .unwrap();
        routed.set_primary_keys_exposed(public, exposed).unwrap();
    }
    assert!(routed.try_enable_shared_backend_transactions());
    let mut context = QueryContext::new("visibility", 50);
    context.insert_identity = InsertIdentity::GenerateNew;
    let public_query = |name: &str, id: Option<&str>| Query {
        type_name: name.into(),
        ..query(id)
    };
    let before: Vec<_> = routed
        .query(&context, public_query("qa:shown", None))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    for public in ["qa:hidden", "qa:uuid", "qa:numeric"] {
        let keys = routed.identifier_attributes(public);
        assert_eq!(keys.len(), 2);
        assert!(routed.feature_ids_are_native(public));
        let schema = routed.schema(&context, public).await.unwrap();
        assert!(
            schema
                .attributes
                .iter()
                .all(|attribute| !keys.contains(&attribute.name))
        );
        let rows: Vec<_> = routed
            .query(&context, public_query(public, None))
            .await
            .unwrap()
            .try_collect()
            .await
            .unwrap();
        for row in rows {
            assert!(keys.iter().all(|key| !row.values.contains_key(key)));
            let found: Vec<_> = routed
                .query(&context, public_query(public, Some(&row.id)))
                .await
                .unwrap()
                .try_collect()
                .await
                .unwrap();
            assert_eq!(found, vec![row]);
        }
        let mut forbidden = public_query(public, None);
        forbidden.properties = Some(vec![keys[0].clone()]);
        assert!(routed.query(&context, forbidden).await.is_err());
    }
    let mut tx = routed
        .begin_for_types(
            &context,
            TransactionMode::ReadWrite,
            &["qa:hidden".into(), "qa:shown".into()],
        )
        .await
        .unwrap();
    tx.update(
        &context,
        public_query("qa:hidden", Some("north.7")),
        BTreeMap::from([("label".into(), Value::String("visibility-staged".into()))]),
    )
    .await
    .unwrap();
    let hidden: Vec<_> = tx
        .query(&context, public_query("qa:hidden", Some("north.7")))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    let shown: Vec<_> = tx
        .query(&context, public_query("qa:shown", Some("north.7")))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(hidden[0].id, shown[0].id);
    assert_eq!(
        hidden[0].values["label"],
        Value::String("visibility-staged".into())
    );
    assert!(!hidden[0].values.contains_key("tenant"));
    assert_eq!(shown[0].values["tenant"], Value::String("north".into()));
    assert!(
        tx.update(
            &context,
            public_query("qa:hidden", Some("north.7")),
            BTreeMap::from([("tenant".into(), Value::String("wrong".into()))])
        )
        .await
        .is_err()
    );
    let ids = tx
        .insert(
            &context,
            "qa:hidden",
            vec![Feature {
                id: "new".into(),
                values: BTreeMap::from([(
                    "label".into(),
                    Value::String("generated-hidden".into()),
                )]),
            }],
        )
        .await
        .unwrap();
    let inserted: Vec<_> = tx
        .query(&context, public_query("qa:hidden", Some(&ids[0])))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(inserted.len(), 1);
    assert_eq!(inserted[0].id, ids[0]);
    assert!(!inserted[0].values.contains_key("part"));
    assert_eq!(
        tx.delete(&context, public_query("qa:hidden", Some(&ids[0])))
            .await
            .unwrap(),
        1
    );
    tx.rollback().await.unwrap();
    let after: Vec<_> = routed
        .query(&context, public_query("qa:shown", None))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(before, after);
}

fn query(id: Option<&str>) -> Query {
    Query {
        type_name: "assets".into(),
        properties: None,
        predicate: id.map(|id| Predicate::ResourceId(id.into())),
        bbox: None,
        sort: vec![],
        offset: 0,
        limit: None,
    }
}

#[tokio::test]
#[ignore = "requires owned disposable composite database and matching environment marker"]
#[allow(clippy::too_many_lines)]
async fn isolated_unqueryable_identity_aborts_insert_and_public_prefix_overflow_rolls_back() {
    let url = std::env::var("TASTEGEO_COMPOSITE_TEST_URL").expect("owned database required");
    let marker = std::env::var("TASTEGEO_COMPOSITE_MARKER").expect("owned marker required");
    let (client, _) = tastegeo_postgis_transport::connect(&url).await.unwrap();
    let row = client
        .query_one(
            "SELECT current_database(),marker FROM public.test_environment",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, String>(0), "tastegeo_composite_20261102");
    assert_eq!(row.get::<_, String>(1), marker);
    let store = PostgisStore::connect_named_relation(&url, "composite", "assets")
        .await
        .unwrap();
    let context = QueryContext::new("fid-boundary", 50);
    let before: Vec<_> = store
        .query(&context, query(None))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    let feature = |tenant: String| Feature {
        id: "new".into(),
        values: BTreeMap::from([
            ("tenant".into(), Value::String(tenant)),
            ("part".into(), Value::Int64(9)),
            ("label".into(), Value::String("boundary-only".into())),
        ]),
    };
    for tenant in [
        "a+b".into(),
        "a%20b".into(),
        "a,b".into(),
        "a b".into(),
        "a".repeat(511),
    ] {
        let mut tx = store
            .begin(&context, TransactionMode::ReadWrite)
            .await
            .unwrap();
        tx.insert(&context, "assets", vec![feature("boundary-staged".into())])
            .await
            .unwrap();
        assert!(
            tx.insert(&context, "assets", vec![feature(tenant)])
                .await
                .is_err()
        );
        // A caller that ignores insert failure still cannot commit the prior row.
        assert!(tx.commit().await.is_err());
        let after: Vec<_> = store
            .query(&context, query(None))
            .await
            .unwrap()
            .try_collect()
            .await
            .unwrap();
        assert_eq!(before, after);
    }
    // Native length512 is valid, but its public "assets." prefix exceeds the
    // shared512-byte request envelope. WFS must roll back before recording success.
    let tenant = "a".repeat(510);
    let mut tx = store
        .begin(&context, TransactionMode::ReadWrite)
        .await
        .unwrap();
    let ids = tx
        .insert(&context, "assets", vec![feature(tenant.clone())])
        .await
        .unwrap();
    assert_eq!(ids[0].len(), 512);
    let selected: Vec<_> = tx
        .query(&context, query(Some(&ids[0])))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(selected.len(), 1);
    tx.rollback().await.unwrap();
    for (major, minor) in [(1, 0), (1, 1), (2, 0)] {
        let plan = tastegeo_wfs::TransactionPlan {
            handles: tastegeo_wfs::TransactionHandles::default(),
            response_limit: None,
            version: tastegeo_ogc_common::Version {
                major,
                minor,
                patch: 0,
            },
            lock_id: None,
            release_action: tastegeo_wfs::LockAction::All,
            operations: vec![tastegeo_wfs::TransactionOperation::Insert {
                type_name: "assets".into(),
                identity: InsertIdentity::ProvidedAttributes,
                features: vec![feature(tenant.clone())],
            }],
        };
        assert!(
            tastegeo_wfs::execute_transaction(&store, &context, &plan)
                .await
                .is_err()
        );
        let after: Vec<_> = store
            .query(&context, query(None))
            .await
            .unwrap()
            .try_collect()
            .await
            .unwrap();
        assert_eq!(before, after);
    }
}

#[tokio::test]
#[ignore = "requires owned disposable composite database and matching environment marker"]
#[allow(clippy::too_many_lines)]
async fn isolated_generated_and_provided_composite_identities() {
    let url = std::env::var("TASTEGEO_COMPOSITE_TEST_URL").expect("owned database required");
    let marker = std::env::var("TASTEGEO_COMPOSITE_MARKER").expect("owned marker required");
    let (client, _) = tastegeo_postgis_transport::connect(&url).await.unwrap();
    let row = client
        .query_one(
            "SELECT current_database(),marker FROM public.test_environment",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, String>(0), "tastegeo_composite_20261102");
    assert_eq!(row.get::<_, String>(1), marker);
    let store = PostgisStore::connect_named_relation(&url, "composite", "assets")
        .await
        .unwrap();
    let mut generated = QueryContext::new("generated-composite", 50);
    generated.insert_identity = InsertIdentity::GenerateNew;
    let before: Vec<_> = store
        .query(&generated, query(None))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(before.len(), 4);
    let feature = || Feature {
        id: "ignored.client.id".into(),
        values: BTreeMap::from([
            ("tenant".into(), Value::String("ignored".into())),
            ("part".into(), Value::Int64(9999)),
            ("label".into(), Value::String("generated".into())),
        ]),
    };
    let mut tx = store
        .begin(&generated, TransactionMode::ReadWrite)
        .await
        .unwrap();
    let ids = tx
        .insert(&generated, "assets", vec![feature(), feature()])
        .await
        .unwrap();
    assert_eq!(ids.len(), 2);
    assert_ne!(ids[0], ids[1]);
    for (index, id) in ids.iter().enumerate() {
        let (tenant, part) = id.split_once('.').unwrap();
        assert!(tenant.starts_with("fid-") && tenant.split('_').count() == 3);
        assert_eq!(
            part.parse::<i64>().unwrap(),
            9 + i64::try_from(index).unwrap()
        );
        let found: Vec<_> = tx
            .query(&generated, query(Some(id)))
            .await
            .unwrap()
            .try_collect()
            .await
            .unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].values["tenant"], Value::String(tenant.into()));
        assert_eq!(found[0].values["geom"], Value::Null);
    }
    let mut provided = generated.clone();
    provided.insert_identity = InsertIdentity::UseExisting;
    let duplicate = Feature {
        id: ids[0].clone(),
        values: BTreeMap::new(),
    };
    assert!(
        tx.insert(&provided, "assets", vec![duplicate])
            .await
            .is_err()
    );
    tx.rollback().await.unwrap();
    let mut tx = store
        .begin(&provided, TransactionMode::ReadWrite)
        .await
        .unwrap();
    let explicit = Feature {
        id: "explicit.73".into(),
        values: BTreeMap::from([
            ("tenant".into(), Value::String("ignored".into())),
            ("part".into(), Value::Int64(9999)),
        ]),
    };
    assert_eq!(
        tx.insert(&provided, "assets", vec![explicit])
            .await
            .unwrap(),
        ["explicit.73"]
    );
    assert_eq!(
        tx.insert(
            &provided,
            "assets",
            vec![Feature {
                id: ".73".into(),
                values: BTreeMap::new(),
            }],
        )
        .await
        .unwrap(),
        [".73"]
    );
    let empty_key: Vec<_> = tx
        .query(&provided, query(Some(".73")))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(empty_key.len(), 1);
    assert_eq!(empty_key[0].id, ".73");
    assert_eq!(empty_key[0].values["tenant"], Value::String(String::new()));
    for id in ["explicit", "too.many.73", "explicit.", "explicit.invalid"] {
        assert!(
            tx.insert(
                &provided,
                "assets",
                vec![Feature {
                    id: id.into(),
                    values: BTreeMap::new()
                }]
            )
            .await
            .is_err()
        );
    }
    tx.rollback().await.unwrap();
    for (table, id) in [
        ("uuid_assets", "abcdefab-1234-5678-9abc-123456789abc.73"),
        ("numeric_assets", "precise.18446744073709551617"),
    ] {
        let store = PostgisStore::connect_named_relation(&url, "composite", table)
            .await
            .unwrap();
        let mut tx = store
            .begin(&provided, TransactionMode::ReadWrite)
            .await
            .unwrap();
        let ids = tx
            .insert(
                &provided,
                table,
                vec![Feature {
                    id: id.into(),
                    values: BTreeMap::new(),
                }],
            )
            .await
            .unwrap();
        assert_eq!(ids, [id]);
        let mut selected = query(Some(id));
        selected.type_name = table.into();
        let found: Vec<_> = tx
            .query(&provided, selected)
            .await
            .unwrap()
            .try_collect()
            .await
            .unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, id);
        tx.rollback().await.unwrap();
    }
    // Confirm a second allocator actually waits on the first database transaction
    // before cancelling it. Do not infer concurrency from elapsed time alone.
    let derived = PostgisStore::connect_named_relation(&url, "composite", "derived_assets")
        .await
        .unwrap();
    let mut tx = derived
        .begin(&generated, TransactionMode::ReadWrite)
        .await
        .unwrap();
    let ids = tx
        .insert(
            &generated,
            "derived_assets",
            vec![Feature {
                id: "ignored".into(),
                values: BTreeMap::new(),
            }],
        )
        .await
        .unwrap();
    assert_eq!(ids.len(), 1);
    let mut selected = query(Some(&ids[0]));
    selected.type_name = "derived_assets".into();
    let found: Vec<_> = tx
        .query(&generated, selected)
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(found[0].values["part"], Value::Int32(1));
    assert_eq!(found[0].values["derived"], Value::String("derived".into()));
    assert_eq!(found[0].values["optional"], Value::Null);
    assert_eq!(found[0].values["geom"], Value::Null);
    tx.rollback().await.unwrap();

    let mut first = store
        .begin(&generated, TransactionMode::ReadWrite)
        .await
        .unwrap();
    first
        .insert(&generated, "assets", vec![feature()])
        .await
        .unwrap();
    let mut second = store
        .begin(&generated, TransactionMode::ReadWrite)
        .await
        .unwrap();
    let mut waiting = generated.clone();
    waiting.cancellation = tokio_util::sync::CancellationToken::new();
    let cancellation = waiting.cancellation.clone();
    let payload = feature();
    let task = tokio::spawn(async move {
        let result = second.insert(&waiting, "assets", vec![payload]).await;
        second.rollback().await.unwrap();
        result
    });
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        let blocked: i64=client.query_one("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND usename=current_user AND wait_event_type='Lock' AND query='LOCK TABLE \"composite\".\"assets\" IN SHARE ROW EXCLUSIVE MODE'",&[]).await.unwrap().get(0);
        if blocked > 0 {
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "second allocator did not enter database lock wait"
        );
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    cancellation.cancel();
    assert!(matches!(
        task.await.unwrap(),
        Err(tastegeo_datastore_api::StoreError::Cancelled)
    ));
    first.rollback().await.unwrap();
    let after: Vec<_> = store
        .query(&generated, query(None))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(before, after);
}

#[tokio::test]
#[ignore = "requires owned disposable composite database and matching environment marker"]
#[allow(clippy::too_many_lines)]
async fn isolated_composite_identity_mutation_and_rollback() {
    let url = std::env::var("TASTEGEO_COMPOSITE_TEST_URL").expect("owned database required");
    let marker = std::env::var("TASTEGEO_COMPOSITE_MARKER").expect("owned marker required");
    let (client, _) = tastegeo_postgis_transport::connect(&url).await.unwrap();
    let environment = client
        .query_one(
            "SELECT current_database(), marker FROM public.test_environment",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(
        environment.get::<_, String>(0),
        "tastegeo_composite_20261102"
    );
    assert_eq!(environment.get::<_, String>(1), marker);
    let privileged: bool = client.query_one("SELECT rolsuper OR rolcreatedb OR rolcreaterole OR rolbypassrls FROM pg_roles WHERE rolname=current_user", &[]).await.unwrap().get(0);
    assert!(!privileged);
    let store = PostgisStore::connect_named_relation(&url, "composite", "assets")
        .await
        .unwrap();
    assert_eq!(store.relation().primary_key_columns(), &["tenant", "part"]);
    assert!(store.feature_ids_are_native("assets"));
    let context = QueryContext::new("owned-composite", 50);
    let before: Vec<_> = store
        .query(&context, query(None))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(before.len(), 4);
    for id in ["north.7", "north.8", "south.7", "assets.7"] {
        let rows: Vec<_> = store
            .query(&context, query(Some(id)))
            .await
            .unwrap()
            .try_collect()
            .await
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, id);
    }
    let rows: Vec<_> = store
        .query(&context, query(Some("north.007")))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(rows[0].id, "north.7");
    let catalog =
        PostgisCatalogStore::connect_named_relations(&url, "composite", &["assets".into()])
            .await
            .unwrap();
    assert!(catalog.feature_ids_are_native("assets"));
    let routed: Vec<_> = catalog
        .query(&context, query(None))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(routed, before);
    let schema = catalog.schema(&context, "assets").await.unwrap();
    let member = |alias: &str, property: &str| JoinProperty {
        source: alias.into(),
        property: property.into(),
    };
    let join_plan = tastegeo_wfs::GetFeatureJoinPlan {
        schema_encodings: vec![tastegeo_wfs::SchemaEncodingProfile::ExplicitApplicationSchema; 2],
        version: tastegeo_ogc_common::Version {
            major: 2,
            minor: 0,
            patch: 0,
        },
        query: JoinQuery {
            sources: ["a", "b"]
                .into_iter()
                .map(|alias| JoinSource {
                    type_name: "assets".into(),
                    alias: alias.into(),
                    properties: None,
                })
                .collect(),
            predicate: JoinPredicate::And(
                ["tenant", "part"]
                    .into_iter()
                    .map(|property| JoinPredicate::Compare {
                        left: member("a", property),
                        operator: Comparison::Equal,
                        right: member("b", property),
                    })
                    .collect(),
            ),
            sort: vec![],
            offset: 0,
            limit: None,
        },
        schemas: vec![schema.clone(), schema],
        namespaces: vec![("f".into(), "urn:assets".into())],
        output_crs: None,
        gml_crs: None,
        hits_only: false,
        output_format: tastegeo_wfs::FeatureOutputFormat::GeoJson,
        csv_separator: ',',
        feature_bounding: false,
    };
    let joined =
        tastegeo_wfs::execute_get_feature_join_stream(&catalog, &context, &join_plan, 65536)
            .await
            .unwrap();
    let body =
        String::from_utf8(joined.body.try_collect::<Vec<_>>().await.unwrap().concat()).unwrap();
    assert!(body.contains("\"id\":\"assets.assets.7\""), "{body}");

    for (version, type_parameter, id_parameter) in [
        ("1.0.0", "TYPENAME", "FEATUREID"),
        ("1.1.0", "TYPENAME", "FEATUREID"),
        ("2.0.0", "TYPENAMES", "RESOURCEID"),
    ] {
        let request = format!(
            "SERVICE=WFS&VERSION={version}&REQUEST=GetFeature&{type_parameter}=assets&{id_parameter}=assets.assets.7&OUTPUTFORMAT=application/json"
        );
        let request =
            RequestContext::from_query("composite-wfs".into(), request.as_bytes()).unwrap();
        let plan = tastegeo_wfs::plan_get_feature(&request, 50).unwrap();
        let response = tastegeo_wfs::execute_get_feature(&store, &context, &plan, 65536)
            .await
            .unwrap();
        let body = String::from_utf8(response.body).unwrap();
        assert!(
            body.contains("\"id\":\"assets.assets.7\""),
            "{version}: {body}"
        );
        assert!(!body.contains("assets.north.7"));
    }

    let mut transaction = store
        .begin(&context, TransactionMode::ReadWrite)
        .await
        .unwrap();
    assert_eq!(
        transaction
            .update(
                &context,
                query(Some("north.7")),
                BTreeMap::from([("label".into(), Value::String("changed".into()))])
            )
            .await
            .unwrap(),
        1
    );
    let changed: Vec<_> = transaction
        .query(&context, query(Some("north.7")))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(changed[0].values["label"], Value::String("changed".into()));
    assert_eq!(
        transaction
            .delete(&context, query(Some("south.7")))
            .await
            .unwrap(),
        1
    );
    let inserted = transaction
        .insert(
            &context,
            "assets",
            vec![Feature {
                id: "client-new".into(),
                values: BTreeMap::from([
                    ("tenant".into(), Value::String("north".into())),
                    ("part".into(), Value::Int64(9)),
                ]),
            }],
        )
        .await
        .unwrap();
    assert_eq!(inserted, vec!["north.9"]);
    transaction.rollback().await.unwrap();
    let after: Vec<_> = store
        .query(&context, query(None))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(after, before);

    let mut transaction = store
        .begin(&context, TransactionMode::ReadWrite)
        .await
        .unwrap();
    let row = |part| Feature {
        id: "client-new".into(),
        values: BTreeMap::from([
            ("tenant".into(), Value::String("north".into())),
            ("part".into(), Value::Int64(part)),
        ]),
    };
    assert_eq!(
        transaction
            .insert(&context, "assets", vec![row(9)])
            .await
            .unwrap(),
        vec!["north.9"]
    );
    assert!(
        transaction
            .insert(&context, "assets", vec![row(7)])
            .await
            .is_err()
    );
    assert!(
        transaction.commit().await.is_err(),
        "failed write must not report a successful partial commit"
    );
    let after: Vec<_> = store
        .query(&context, query(None))
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(after, before);
    let uuid = PostgisStore::connect_named_relation(&url, "composite", "uuid_assets")
        .await
        .unwrap();
    let uuid_query = Query {
        type_name: "uuid_assets".into(),
        predicate: Some(Predicate::ResourceId(
            "ABCDEFAB-1234-5678-9ABC-123456789ABC.7".into(),
        )),
        ..query(None)
    };
    let rows: Vec<_> = uuid
        .query(&context, uuid_query.clone())
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, "abcdefab-1234-5678-9abc-123456789abc.7");
    let mut transaction = uuid
        .begin(&context, TransactionMode::ReadWrite)
        .await
        .unwrap();
    assert_eq!(
        transaction
            .update(
                &context,
                uuid_query,
                BTreeMap::from([("label".into(), Value::String("uuid-changed".into()))])
            )
            .await
            .unwrap(),
        1
    );
    transaction.rollback().await.unwrap();

    let numeric = PostgisStore::connect_named_relation(&url, "composite", "numeric_assets")
        .await
        .unwrap();
    let mut decimal_transaction = numeric
        .begin(&context, TransactionMode::ReadWrite)
        .await
        .unwrap();
    let inserted = decimal_transaction
        .insert(
            &context,
            "numeric_assets",
            ["18446744073709551616", "18446744073709551617"]
                .into_iter()
                .map(|text| Feature {
                    id: "new-decimal".into(),
                    values: BTreeMap::from([
                        ("tenant".into(), Value::String("precise".into())),
                        ("amount".into(), Value::Decimal(text.parse().unwrap())),
                    ]),
                })
                .collect(),
        )
        .await
        .unwrap();
    assert_eq!(
        inserted,
        vec![
            "precise.18446744073709551616",
            "precise.18446744073709551617"
        ]
    );
    let exact_query = Query {
        type_name: "numeric_assets".into(),
        predicate: Some(Predicate::Compare {
            property: "amount".into(),
            operator: Comparison::Equal,
            literal: Literal::Decimal("18446744073709551617".parse().unwrap()),
        }),
        ..query(None)
    };
    assert_eq!(
        decimal_transaction
            .update(
                &context,
                exact_query,
                BTreeMap::from([("label".into(), Value::String("precise-write".into()))])
            )
            .await
            .unwrap(),
        1
    );
    decimal_transaction.rollback().await.unwrap();
    for id in ["north.9007199254740992", "north.9007199254740993"] {
        let numeric_query = Query {
            type_name: "numeric_assets".into(),
            ..query(Some(id))
        };
        let rows: Vec<_> = numeric
            .query(&context, numeric_query)
            .await
            .unwrap()
            .try_collect()
            .await
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, id);
        assert_eq!(
            rows[0].values["amount"],
            Value::Decimal(id.split_once('.').unwrap().1.parse().unwrap())
        );
    }
    for predicate in [
        Predicate::Compare {
            property: "amount".into(),
            operator: Comparison::Equal,
            literal: Literal::Int64(9_007_199_254_740_992),
        },
        Predicate::Between {
            property: "amount".into(),
            lower: Literal::Int64(9_007_199_254_740_992),
            upper: Literal::Int64(9_007_199_254_740_992),
        },
        Predicate::ArithmeticCompare {
            property: "amount".into(),
            arithmetic: Arithmetic::Add,
            operand: Literal::Int64(0),
            comparison: Comparison::Equal,
            target: Literal::Int64(9_007_199_254_740_992),
        },
    ] {
        let numeric_query = Query {
            type_name: "numeric_assets".into(),
            predicate: Some(predicate),
            ..query(None)
        };
        let rows: Vec<_> = numeric
            .query(&context, numeric_query.clone())
            .await
            .unwrap()
            .try_collect()
            .await
            .unwrap();
        assert_eq!(
            rows.len(),
            1,
            "numeric identity must not be rounded into another key"
        );
        assert_eq!(rows[0].id, "north.9007199254740992");
        let mut transaction = numeric
            .begin(&context, TransactionMode::ReadWrite)
            .await
            .unwrap();
        assert_eq!(
            transaction
                .update(
                    &context,
                    numeric_query,
                    BTreeMap::from([("label".into(), Value::String("exact-numeric".into()))])
                )
                .await
                .unwrap(),
            1
        );
        transaction.rollback().await.unwrap();
    }

    let generated = PostgisStore::connect_named_relation(&url, "composite", "generated_assets")
        .await
        .unwrap();
    let mut transaction = generated
        .begin(&context, TransactionMode::ReadWrite)
        .await
        .unwrap();
    assert!(
        transaction
            .insert(
                &context,
                "generated_assets",
                vec![Feature {
                    id: "generated".into(),
                    values: BTreeMap::new()
                }]
            )
            .await
            .is_err()
    );
    assert!(
        transaction.commit().await.is_err(),
        "an unrepresentable generated ID must abort the actual transaction"
    );
    assert_eq!(
        client
            .query_one("SELECT count(*) FROM composite.generated_assets", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        0
    );
    println!(
        "ordinary role, ordered complete keys, four distinct FIDs, WFS 1.0/1.1/2.0 prefix collision, exact writes, rollback and aborted commit verified"
    );
}
