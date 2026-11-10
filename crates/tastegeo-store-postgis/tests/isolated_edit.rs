//! Real `PostGIS` editing regressions. Only the owned, disposable cluster may run these tests.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use futures_util::TryStreamExt as _;
use tastegeo_datastore_api::{
    Comparison, Feature, Literal, Predicate, Query, QueryContext, StoreError, TransactionMode,
    Value, VectorStore,
};
use tastegeo_geometry::{Coordinate, Geometry};
use tastegeo_lock_postgis::{LockTableNames, PostgisFeatureLockBackend};
use tastegeo_ogc_common::Version;
use tastegeo_store_postgis::{PostgisCatalogStore, PostgisStore};
use tastegeo_wfs::{
    FeatureLockBackend, LockAction, TransactionOperation, TransactionPlan, execute_transaction,
    execute_transaction_with_locks,
};
use tokio_postgres::Client;

struct Fixture {
    client: Client,
    store: PostgisStore,
    url: String,
    schema: String,
}

impl Fixture {
    async fn new(schema: &str) -> Self {
        let run = std::env::var("TASTEGEO_TEST_RUN").expect("isolated test run is required");
        assert!(run.bytes().all(|c| c.is_ascii_lowercase()));
        let schema = format!("{schema}_{run}");
        let url = std::env::var("POSTGIS_URL").expect("isolated test connection is required");
        let expected_data = std::env::var("TASTEGEO_TEST_DATA_DIR")
            .expect("owned test cluster directory is required");
        let (client, _) = tastegeo_postgis_transport::connect(&url).await.unwrap();
        let identity = client
            .query_one(
                "SELECT current_database(), current_setting('data_directory')",
                &[],
            )
            .await
            .unwrap();
        let database: String = identity.get(0);
        let data: String = identity.get(1);
        assert!(
            database == "tastegeo_edit_20261013",
            "refuse non-test database"
        );
        assert!(
            Path::new(&data).canonicalize().unwrap()
                == Path::new(&expected_data).canonicalize().unwrap(),
            "refuse foreign cluster"
        );
        assert!(
            schema.starts_with("edit_")
                && schema.bytes().all(|c| c.is_ascii_lowercase() || c == b'_')
        );
        // 새 DB의 시험별 스키마만 만든다. 기존 스키마를 덮어쓰거나 정리하지 않는다.
        client.batch_execute(&format!(
            "CREATE SCHEMA {schema}; CREATE TABLE {schema}.features (id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY, name text NOT NULL UNIQUE, revision bigint NOT NULL DEFAULT 0, geom geometry(Point,4326) NOT NULL)"
        )).await.unwrap();
        let store = PostgisStore::connect_named_relation(&url, &schema, "features")
            .await
            .unwrap();
        Self {
            client,
            store,
            url,
            schema,
        }
    }

    async fn rows(&self) -> Vec<Feature> {
        self.store
            .query(&context(), query(None))
            .await
            .unwrap()
            .try_collect()
            .await
            .unwrap()
    }

    async fn lock_backend(&self, tables: LockTableNames) -> PostgisFeatureLockBackend {
        PostgisFeatureLockBackend::connect(&self.url, tables, 10, 100, 10, Duration::from_secs(60))
            .await
            .unwrap()
    }
}

fn context() -> QueryContext {
    QueryContext::new("isolated-edit", 20)
}

fn query(predicate: Option<Predicate>) -> Query {
    Query {
        type_name: "features".into(),
        properties: None,
        predicate,
        bbox: None,
        sort: vec![],
        offset: 0,
        limit: None,
    }
}

fn feature(name: &str) -> Feature {
    Feature {
        id: format!("pending-{name}"),
        values: BTreeMap::from([
            ("name".into(), Value::String(name.into())),
            (
                "geom".into(),
                Value::Geometry(Geometry::Point(Some(Coordinate::xy(127.0, 37.0)))),
            ),
        ]),
    }
}

fn plan(operations: Vec<TransactionOperation>) -> TransactionPlan {
    TransactionPlan {
        handles: tastegeo_wfs::TransactionHandles::default(),
        response_limit: None,
        version: Version {
            major: 2,
            minor: 0,
            patch: 0,
        },
        operations,
        lock_id: None,
        release_action: LockAction::All,
    }
}

async fn insert(fixture: &Fixture, name: &str) -> String {
    let result = execute_transaction(
        &fixture.store,
        &context(),
        &plan(vec![TransactionOperation::Insert {
            identity: tastegeo_datastore_api::InsertIdentity::ProvidedAttributes,
            type_name: "features".into(),
            features: vec![feature(name)],
        }]),
    )
    .await
    .unwrap();
    assert_eq!(result.inserted, 1);
    fixture.rows().await[0].id.clone()
}

#[tokio::test]
#[ignore = "requires the owned disposable PostgreSQL/PostGIS cluster"]
async fn isolated_wfs_insert_update_delete_commit_and_requery() {
    let fixture = Fixture::new("edit_crud").await;
    let id = insert(&fixture, "서울").await;
    let initial = fixture.rows().await;
    assert_eq!(initial[0].values["name"], Value::String("서울".into()));
    let geometry = Value::Geometry(Geometry::Point(Some(Coordinate::xy(128.0, 38.0))));
    let updated = execute_transaction(
        &fixture.store,
        &context(),
        &plan(vec![TransactionOperation::Update {
            query: query(Some(Predicate::ResourceId(id.clone()))),
            values: BTreeMap::from([
                ("name".into(), Value::String("수정 & 재조회".into())),
                ("geom".into(), geometry.clone()),
            ]),
        }]),
    )
    .await
    .unwrap();
    assert_eq!(updated.updated, 1);
    let rows = fixture.rows().await;
    assert_eq!(
        rows[0].values["name"],
        Value::String("수정 & 재조회".into())
    );
    assert_eq!(rows[0].values["geom"], geometry);
    let deleted = execute_transaction(
        &fixture.store,
        &context(),
        &plan(vec![TransactionOperation::Delete {
            query: query(Some(Predicate::ResourceId(id))),
        }]),
    )
    .await
    .unwrap();
    assert_eq!(deleted.deleted, 1);
    assert_eq!(fixture.rows().await, Vec::new());
}

#[tokio::test]
#[ignore = "requires the owned disposable PostgreSQL/PostGIS cluster"]
async fn isolated_wfs_sql_failure_rolls_back_prior_update_and_insert() {
    let fixture = Fixture::new("edit_atomic").await;
    let id = insert(&fixture, "original").await;
    let before = fixture.rows().await;
    let result = execute_transaction(
        &fixture.store,
        &context(),
        &plan(vec![
            TransactionOperation::Update {
                query: query(Some(Predicate::ResourceId(id))),
                values: BTreeMap::from([("name".into(), Value::String("changed".into()))]),
            },
            TransactionOperation::Insert {
                identity: tastegeo_datastore_api::InsertIdentity::ProvidedAttributes,
                type_name: "features".into(),
                features: vec![feature("duplicate"), feature("duplicate")],
            },
        ]),
    )
    .await;
    assert!(result.is_err());
    assert_eq!(
        fixture.rows().await,
        before,
        "SQL failure must undo earlier operations"
    );
}

async fn assert_aborted_commit(store: &dyn VectorStore) {
    let mut transaction = store
        .begin(&context(), TransactionMode::ReadWrite)
        .await
        .unwrap();
    assert!(
        transaction
            .insert(
                &context(),
                "features",
                vec![feature("same"), feature("same")]
            )
            .await
            .is_err()
    );
    // PostgreSQL은 실패 상태의 COMMIT을 ROLLBACK으로 바꾼다. API가 성공을 보고하면 안 된다.
    assert_eq!(
        transaction.commit().await,
        Err(StoreError::TransactionFailed)
    );
}

#[tokio::test]
#[ignore = "requires the owned disposable PostgreSQL/PostGIS cluster"]
async fn isolated_single_store_aborted_commit_is_not_success() {
    let fixture = Fixture::new("edit_abort_single").await;
    assert_aborted_commit(&fixture.store).await;
    assert_eq!(fixture.rows().await, Vec::new());
}

#[tokio::test]
#[ignore = "requires the owned disposable PostgreSQL/PostGIS cluster"]
async fn isolated_catalog_store_aborted_commit_is_not_success() {
    let fixture = Fixture::new("edit_abort_catalog").await;
    let store = PostgisCatalogStore::connect_named_relations(
        &fixture.url,
        &fixture.schema,
        &["features".into()],
    )
    .await
    .unwrap();
    assert_aborted_commit(&store).await;
    assert_eq!(fixture.rows().await, Vec::new());
}

#[tokio::test]
#[ignore = "requires the owned disposable PostgreSQL/PostGIS cluster"]
async fn isolated_explicit_rollback_restores_deleted_and_updated_features() {
    let fixture = Fixture::new("edit_rollback").await;
    let id = insert(&fixture, "keep").await;
    let before = fixture.rows().await;
    let mut transaction = fixture
        .store
        .begin(&context(), TransactionMode::ReadWrite)
        .await
        .unwrap();
    assert_eq!(
        transaction
            .update(
                &context(),
                query(Some(Predicate::ResourceId(id.clone()))),
                BTreeMap::from([("name".into(), Value::String("temporary".into()))])
            )
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        transaction
            .delete(&context(), query(Some(Predicate::ResourceId(id))))
            .await
            .unwrap(),
        1
    );
    transaction
        .insert(&context(), "features", vec![feature("uncommitted")])
        .await
        .unwrap();
    transaction.rollback().await.unwrap();
    assert_eq!(fixture.rows().await, before);
}

#[tokio::test]
#[ignore = "requires the owned disposable PostgreSQL/PostGIS cluster"]
async fn isolated_concurrent_guarded_edits_have_one_winner() {
    let fixture = Fixture::new("edit_concurrent").await;
    let id = insert(&fixture, "original").await;
    let guarded = query(Some(Predicate::And(vec![
        Predicate::ResourceId(id),
        Predicate::Compare {
            property: "revision".into(),
            operator: Comparison::Equal,
            literal: Literal::Int64(0),
        },
    ])));
    let mut first = fixture
        .store
        .begin(&context(), TransactionMode::ReadWrite)
        .await
        .unwrap();
    assert_eq!(
        first
            .update(
                &context(),
                guarded.clone(),
                BTreeMap::from([
                    ("name".into(), Value::String("winner".into())),
                    ("revision".into(), Value::Int64(1)),
                ])
            )
            .await
            .unwrap(),
        1
    );
    let mut second = fixture
        .store
        .begin(&context(), TransactionMode::ReadWrite)
        .await
        .unwrap();
    let pending = tokio::spawn(async move {
        let count = second
            .update(
                &context(),
                guarded,
                BTreeMap::from([
                    ("name".into(), Value::String("stale".into())),
                    ("revision".into(), Value::Int64(1)),
                ]),
            )
            .await
            .unwrap();
        second.rollback().await.unwrap();
        count
    });
    // 실제 row-lock 대기를 관찰한 뒤 첫 편집을 commit 한다. 고정 sleep 에 의존하지 않는다.
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let waiting: bool = fixture.client.query_one(
                "SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE datname=current_database() AND wait_event_type='Lock' AND query LIKE 'UPDATE%')", &[]
            ).await.unwrap().get(0);
            if waiting { break; }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }).await.unwrap();
    first.commit().await.unwrap();
    assert_eq!(
        tokio::time::timeout(Duration::from_secs(10), pending)
            .await
            .unwrap()
            .unwrap(),
        0
    );
    let rows = fixture.rows().await;
    assert_eq!(rows[0].values["name"], Value::String("winner".into()));
    assert_eq!(rows[0].values["revision"], Value::Int64(1));
}

#[tokio::test]
#[ignore = "requires the owned disposable PostgreSQL/PostGIS cluster"]
async fn isolated_wfs_persistent_lock_rejects_foreign_editor_then_releases() {
    let fixture = Fixture::new("edit_lease").await;
    let id = insert(&fixture, "original").await;
    let tables = LockTableNames::new(&fixture.schema, "lease").unwrap();
    fixture
        .client
        .batch_execute(&tables.migration_sql())
        .await
        .unwrap();
    let owner_a = fixture.lock_backend(tables.clone()).await;
    let owner_b = fixture.lock_backend(tables).await;
    let lease = owner_a
        .acquire_features(
            "editor-a",
            "features",
            std::slice::from_ref(&id),
            Duration::from_secs(30),
            LockAction::All,
        )
        .await
        .unwrap();
    assert!(
        owner_b
            .acquire_features(
                "editor-b",
                "features",
                std::slice::from_ref(&id),
                Duration::from_secs(30),
                LockAction::All,
            )
            .await
            .is_err()
    );
    let update = TransactionOperation::Update {
        query: query(Some(Predicate::ResourceId(id.clone()))),
        values: BTreeMap::from([("name".into(), Value::String("owner-a".into()))]),
    };
    let before = fixture.rows().await;
    let mut edit = plan(vec![update]);
    assert!(
        execute_transaction_with_locks(&fixture.store, &owner_b, &context(), "editor-b", &edit,)
            .await
            .is_err()
    );
    edit.lock_id = Some(lease.token);
    assert!(
        execute_transaction_with_locks(&fixture.store, &owner_b, &context(), "editor-b", &edit,)
            .await
            .is_err()
    );
    assert_eq!(
        fixture.rows().await,
        before,
        "foreign editors must not mutate"
    );
    let result =
        execute_transaction_with_locks(&fixture.store, &owner_a, &context(), "editor-a", &edit)
            .await
            .unwrap();
    assert_eq!(result.updated, 1);
    assert_eq!(
        fixture.rows().await[0].values["name"],
        Value::String("owner-a".into())
    );
    let next = owner_b
        .acquire_features(
            "editor-b",
            "features",
            &[id],
            Duration::from_secs(30),
            LockAction::All,
        )
        .await
        .unwrap();
    edit.lock_id = Some(next.token);
    let result =
        execute_transaction_with_locks(&fixture.store, &owner_b, &context(), "editor-b", &edit)
            .await
            .unwrap();
    assert_eq!(result.updated, 1);
    let remaining: i64 = fixture.client.query_one(
        &format!("SELECT (SELECT count(*) FROM {}.lease_tokens) + (SELECT count(*) FROM {}.lease_features) + (SELECT count(*) FROM {}.lease_mutations)", fixture.schema, fixture.schema, fixture.schema), &[],
    ).await.unwrap().get(0);
    assert_eq!(
        remaining, 0,
        "committed release must remove persistent leases and permits"
    );
}
