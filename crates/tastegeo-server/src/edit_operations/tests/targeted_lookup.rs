use super::super::lookup;
use axum::http::StatusCode;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tastegeo_datastore_api::{
    AttributeDescriptor, AttributeWriteMode, Capabilities, Capability, DataType, EditIntent,
    EditReceipt, Feature, FeatureStream, FeatureType, Query, QueryContext, RoutedVectorStore,
    StoreError, Transaction, TransactionMode, Value, VectorStore,
};

#[derive(Clone)]
struct Backend {
    generation: &'static str,
    owner: &'static str,
    begins: Arc<AtomicUsize>,
    rollbacks: Arc<AtomicUsize>,
    rollback_fails: bool,
}

impl Backend {
    fn new(owner: &'static str) -> Self {
        Self {
            generation: "generation-one",
            owner,
            begins: Arc::default(),
            rollbacks: Arc::default(),
            rollback_fails: false,
        }
    }
}

#[async_trait::async_trait]
impl VectorStore for Backend {
    fn capabilities(&self) -> Capabilities {
        Capabilities::new([
            Capability::Transactions,
            Capability::Insert,
            Capability::Update,
            Capability::Delete,
        ])
    }

    async fn feature_types(&self, _: &QueryContext) -> Result<Vec<FeatureType>, StoreError> {
        Err(StoreError::InvalidQuery)
    }

    async fn schema(&self, _: &QueryContext, name: &str) -> Result<FeatureType, StoreError> {
        Ok(FeatureType {
            name: name.into(),
            attributes: vec![AttributeDescriptor {
                name: "label".into(),
                data_type: DataType::String,
                nullable: true,
                write_mode: AttributeWriteMode::Required,
            }],
            geometry_attribute: None,
            crs: None,
        })
    }

    async fn query(&self, _: &QueryContext, _: Query) -> Result<FeatureStream, StoreError> {
        Err(StoreError::InvalidQuery)
    }

    async fn begin(
        &self,
        _: &QueryContext,
        mode: TransactionMode,
    ) -> Result<Box<dyn Transaction>, StoreError> {
        assert_eq!(mode, TransactionMode::ReadOnly);
        self.begins.fetch_add(1, Ordering::SeqCst);
        Ok(Box::new(self.clone()))
    }
}

#[async_trait::async_trait]
impl Transaction for Backend {
    async fn edit_generation(&mut self, expected: &str) -> Result<(), StoreError> {
        if expected == self.generation {
            Ok(())
        } else {
            Err(StoreError::TransactionFailed)
        }
    }

    async fn edit_receipt(&mut self, key: &str) -> Result<Option<EditReceipt>, StoreError> {
        if key != "shared-key" {
            return Ok(None);
        }
        Ok(Some(EditReceipt {
            scope: self.owner.into(),
            digest: "digest-one".into(),
            result: serde_json::to_string(&tastegeo_wfs::TransactionSummary::default()).unwrap(),
        }))
    }

    async fn query(&mut self, _: &QueryContext, _: Query) -> Result<FeatureStream, StoreError> {
        Err(StoreError::InvalidQuery)
    }

    async fn insert(
        &mut self,
        _: &QueryContext,
        _: &str,
        _: Vec<Feature>,
    ) -> Result<Vec<String>, StoreError> {
        panic!("lookup must never insert")
    }

    async fn update(
        &mut self,
        _: &QueryContext,
        _: Query,
        _: BTreeMap<String, Value>,
    ) -> Result<u64, StoreError> {
        panic!("lookup must never update")
    }

    async fn delete(&mut self, _: &QueryContext, _: Query) -> Result<u64, StoreError> {
        panic!("lookup must never delete")
    }

    async fn commit(self: Box<Self>) -> Result<(), StoreError> {
        panic!("lookup must never commit")
    }

    async fn rollback(self: Box<Self>) -> Result<(), StoreError> {
        self.rollbacks.fetch_add(1, Ordering::SeqCst);
        if self.rollback_fails {
            Err(StoreError::TransactionFailed)
        } else {
            Ok(())
        }
    }
}

fn routes(first: &Backend, second: &Backend) -> RoutedVectorStore {
    let mut store = RoutedVectorStore::new();
    store
        .add_route("qa:first", "native_first", Arc::new(first.clone()))
        .unwrap();
    store
        .add_route("qa:second", "native_second", Arc::new(second.clone()))
        .unwrap();
    store
}

fn intent() -> EditIntent {
    EditIntent {
        generation: "generation-one".into(),
        key: "shared-key".into(),
        scope: "owner-one".into(),
        digest: "digest-one".into(),
    }
}

#[tokio::test]
async fn targeted_generation_ignores_unrelated_backend_but_rejects_mixed_or_unknown_targets() {
    let first = Backend::new("owner-one");
    let second = Backend::new("owner-two");
    let store = routes(&first, &second);
    let context = QueryContext::new("targeted-generation", 10);
    assert!(store.transaction_capabilities(&[]).is_err());
    for (targets, status) in [
        (vec!["qa:first".into()], StatusCode::OK),
        (vec!["qa:second".into()], StatusCode::OK),
        (
            vec!["qa:first".into(), "qa:second".into()],
            StatusCode::SERVICE_UNAVAILABLE,
        ),
        (vec!["qa:missing".into()], StatusCode::SERVICE_UNAVAILABLE),
        (vec![], StatusCode::SERVICE_UNAVAILABLE),
    ] {
        let response = lookup(&store, &context, &intent(), &targets, 4096, true).await;
        assert_eq!(response.status, status);
        if status == StatusCode::OK {
            assert_eq!(
                serde_json::from_slice::<serde_json::Value>(&response.body).unwrap()["generation"],
                "generation-one"
            );
        }
    }
    assert_eq!(first.begins.load(Ordering::SeqCst), 1);
    assert_eq!(second.begins.load(Ordering::SeqCst), 1);
    assert_eq!(first.rollbacks.load(Ordering::SeqCst), 1);
    assert_eq!(second.rollbacks.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn targeted_receipt_keeps_backend_owner_digest_and_missing_result_isolation() {
    let first = Backend::new("owner-one");
    let second = Backend::new("owner-two");
    let store = routes(&first, &second);
    let context = QueryContext::new("targeted-receipt", 10);
    for (target, scope, digest, key, status) in [
        (
            "qa:first",
            "owner-one",
            "digest-one",
            "shared-key",
            StatusCode::OK,
        ),
        (
            "qa:second",
            "owner-one",
            "digest-one",
            "shared-key",
            StatusCode::NOT_FOUND,
        ),
        (
            "qa:second",
            "owner-two",
            "digest-one",
            "shared-key",
            StatusCode::OK,
        ),
        (
            "qa:first",
            "owner-one",
            "changed",
            "shared-key",
            StatusCode::CONFLICT,
        ),
        (
            "qa:first",
            "owner-one",
            "digest-one",
            "missing",
            StatusCode::ACCEPTED,
        ),
    ] {
        let expected = EditIntent {
            scope: scope.into(),
            digest: digest.into(),
            key: key.into(),
            ..intent()
        };
        let response = lookup(&store, &context, &expected, &[target.into()], 4096, false).await;
        assert_eq!(response.status, status);
        if status != StatusCode::OK {
            assert_eq!(response.body, [] as [u8; 0]);
        }
    }
    assert_eq!(first.begins.load(Ordering::SeqCst), 3);
    assert_eq!(second.begins.load(Ordering::SeqCst), 2);
    assert_eq!(first.rollbacks.load(Ordering::SeqCst), 3);
    assert_eq!(second.rollbacks.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn targeted_lookup_never_releases_generation_or_receipt_after_failed_fence_or_rollback() {
    let first = Backend::new("owner-one");
    let mut second = Backend::new("owner-one");
    second.rollback_fails = true;
    let store = routes(&first, &second);
    let context = QueryContext::new("targeted-fence", 10);
    for generation_only in [true, false] {
        let stale = EditIntent {
            generation: "previous-generation".into(),
            ..intent()
        };
        for (target, expected) in [("qa:first", &stale), ("qa:second", &intent())] {
            let response = lookup(
                &store,
                &context,
                expected,
                &[target.into()],
                4096,
                generation_only,
            )
            .await;
            assert_eq!(response.status, StatusCode::SERVICE_UNAVAILABLE);
            assert_eq!(response.body, [] as [u8; 0]);
        }
    }
    assert_eq!(first.rollbacks.load(Ordering::SeqCst), 2);
    assert_eq!(second.rollbacks.load(Ordering::SeqCst), 2);
}
