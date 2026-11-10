use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

struct CountBackend {
    inner: MockStore,
    calls: Arc<AtomicUsize>,
}

#[async_trait]
impl VectorStore for CountBackend {
    fn capabilities(&self) -> Capabilities {
        self.inner.capabilities()
    }
    fn identifier_attributes(&self, _: &str) -> Vec<String> {
        vec!["id".into()]
    }
    async fn feature_types(&self, context: &QueryContext) -> Result<Vec<FeatureType>, StoreError> {
        self.inner.feature_types(context).await
    }
    async fn schema(&self, context: &QueryContext, name: &str) -> Result<FeatureType, StoreError> {
        self.inner.schema(context, name).await
    }
    async fn query(
        &self,
        context: &QueryContext,
        query: Query,
    ) -> Result<FeatureStream, StoreError> {
        self.inner.query(context, query).await
    }
    async fn reported_feature_count(
        &self,
        _: &QueryContext,
        query: Query,
    ) -> Result<Option<u64>, StoreError> {
        assert_eq!(query.type_name, "roads");
        assert_eq!(query.properties, Some(vec!["name".into()]));
        assert_eq!(query.predicate, None);
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(Some(7))
    }
    async fn metadata_feature_count(
        &self,
        context: &QueryContext,
        query: Query,
    ) -> Result<Option<u64>, StoreError> {
        self.reported_feature_count(context, query).await
    }
    async fn begin(
        &self,
        context: &QueryContext,
        mode: TransactionMode,
    ) -> Result<Box<dyn Transaction>, StoreError> {
        self.inner.begin(context, mode).await
    }
}

#[tokio::test]
async fn metadata_count_routes_preserve_hidden_keys_targets_and_cancellation() {
    let mut inner = mock_store();
    inner.schema.attributes.push(AttributeDescriptor {
        name: "id".into(),
        data_type: DataType::Int64,
        nullable: false,
        write_mode: AttributeWriteMode::Required,
    });
    let calls = Arc::new(AtomicUsize::new(0));
    let mut routed = RoutedVectorStore::new();
    routed
        .add_route(
            "public:roads",
            "roads",
            Arc::new(CountBackend {
                inner,
                calls: Arc::clone(&calls),
            }),
        )
        .unwrap();
    routed
        .set_primary_keys_exposed("public:roads", false)
        .unwrap();
    let context = QueryContext::new("metadata", 1);
    let query = Query {
        type_name: "public:roads".into(),
        properties: None,
        predicate: None,
        bbox: None,
        sort: vec![],
        offset: 0,
        limit: Some(1),
    };
    assert_eq!(
        routed
            .metadata_feature_count(&context, query.clone())
            .await
            .unwrap(),
        Some(7)
    );
    let mut hidden = query.clone();
    hidden.properties = Some(vec!["id".into()]);
    assert_eq!(
        routed.metadata_feature_count(&context, hidden).await,
        Err(StoreError::InvalidQuery)
    );
    let mut filtered = query.clone();
    filtered.predicate = Some(Predicate::IsNull {
        property: "id".into(),
    });
    assert_eq!(
        routed.metadata_feature_count(&context, filtered).await,
        Err(StoreError::InvalidQuery)
    );
    let mut foreign = query.clone();
    foreign.type_name = "foreign:roads".into();
    assert_eq!(
        routed.metadata_feature_count(&context, foreign).await,
        Err(StoreError::TypeNotFound)
    );
    context.cancellation.cancel();
    assert_eq!(
        routed.metadata_feature_count(&context, query).await,
        Err(StoreError::Cancelled)
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn reported_count_route_never_bypasses_hidden_key_or_target_validation() {
    let mut inner = mock_store();
    inner.schema.attributes.push(AttributeDescriptor {
        name: "id".into(),
        data_type: DataType::Int64,
        nullable: false,
        write_mode: AttributeWriteMode::Required,
    });
    let calls = Arc::new(AtomicUsize::new(0));
    let mut routed = RoutedVectorStore::new();
    routed
        .add_route(
            "public:roads",
            "roads",
            Arc::new(CountBackend {
                inner,
                calls: Arc::clone(&calls),
            }),
        )
        .unwrap();
    routed
        .set_primary_keys_exposed("public:roads", false)
        .unwrap();
    let context = QueryContext::new("public-count", 20);
    let query = Query {
        type_name: "public:roads".into(),
        properties: None,
        predicate: None,
        bbox: None,
        sort: vec![],
        offset: 0,
        limit: None,
    };
    assert_eq!(
        routed
            .reported_feature_count(&context, query.clone())
            .await
            .unwrap(),
        Some(7)
    );
    for predicate in [
        None,
        Some(Predicate::IsNull {
            property: "id".into(),
        }),
    ] {
        let mut invalid = query.clone();
        if let Some(predicate) = predicate {
            invalid.predicate = Some(predicate);
        } else {
            invalid.properties = Some(vec!["id".into()]);
        }
        assert_eq!(
            routed.reported_feature_count(&context, invalid).await,
            Err(StoreError::InvalidQuery)
        );
    }
    let mut unknown = query.clone();
    unknown.type_name = "other:roads".into();
    assert_eq!(
        routed.reported_feature_count(&context, unknown).await,
        Err(StoreError::TypeNotFound)
    );
    context.cancellation.cancel();
    assert_eq!(
        routed.reported_feature_count(&context, query).await,
        Err(StoreError::Cancelled)
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}
