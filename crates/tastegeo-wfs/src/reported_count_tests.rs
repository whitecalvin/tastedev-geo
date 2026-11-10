use super::*;
use futures_util::TryStreamExt;
use std::sync::atomic::{AtomicUsize, Ordering};

struct CountStore {
    inner: MockStore,
    reported: u64,
    calls: AtomicUsize,
    metadata: bool,
    queries: AtomicUsize,
    metadata_calls: AtomicUsize,
}

#[async_trait]
impl VectorStore for CountStore {
    fn capabilities(&self) -> Capabilities {
        self.inner.capabilities()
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
        self.queries.fetch_add(1, Ordering::SeqCst);
        self.inner.query(context, query).await
    }
    async fn reported_feature_count(
        &self,
        _: &QueryContext,
        query: Query,
    ) -> Result<Option<u64>, StoreError> {
        if self.metadata && query.predicate.is_some() {
            return Ok(None);
        }
        assert_eq!(query.type_name, "roads");
        assert_eq!(query.offset, 0);
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(Some(self.reported))
    }
    async fn metadata_feature_count(
        &self,
        context: &QueryContext,
        query: Query,
    ) -> Result<Option<u64>, StoreError> {
        if context.cancellation.is_cancelled() {
            return Err(StoreError::Cancelled);
        }
        self.metadata_calls.fetch_add(1, Ordering::SeqCst);
        Ok((self.metadata
            && query.predicate.is_none()
            && query.bbox.is_none()
            && query.sort.is_empty())
        .then_some(self.reported))
    }
    async fn begin(
        &self,
        context: &QueryContext,
        mode: TransactionMode,
    ) -> Result<Box<dyn Transaction>, StoreError> {
        self.inner.begin(context, mode).await
    }
}

fn store(reported: u64) -> CountStore {
    let mut schema = catalog().feature_types[0].schema.clone();
    schema.name = "roads".into();
    CountStore {
        inner: MockStore {
            schema,
            features: ["1", "3"]
                .into_iter()
                .map(|id| Feature {
                    id: id.into(),
                    values: BTreeMap::from([
                        ("name".into(), Value::String("Main".into())),
                        (
                            "geom".into(),
                            Value::Geometry(Geometry::Point(Some(Coordinate::xy(127.0, 37.0)))),
                        ),
                    ]),
                })
                .collect(),
        },
        reported,
        calls: AtomicUsize::new(0),
        metadata: false,
        queries: AtomicUsize::new(0),
        metadata_calls: AtomicUsize::new(0),
    }
}

#[tokio::test]
async fn snapshot_metadata_count_preserves_row_validation_and_budgets_without_count_stream() {
    let mut store = store(1_000_001);
    store.metadata = true;
    let query_context = QueryContext::new("metadata-page", 1).with_max_scan_features(1);
    let plan = plan_get_feature(&context(b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAME=roads&COUNT=1&OUTPUTFORMAT=application/json"),1).unwrap();
    let response = execute_get_feature_stream(&store, &query_context, &plan, 8192)
        .await
        .unwrap();
    let body = response
        .body
        .try_collect::<Vec<_>>()
        .await
        .unwrap()
        .concat();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["numberMatched"], 1_000_001);
    assert_eq!(json["numberReturned"], 1);
    assert_eq!(store.queries.load(Ordering::SeqCst), 1);
    assert!(!query_context.cancellation.is_cancelled());
    assert_eq!(query_context.max_scan_features, 1);
    assert_eq!(query_context.max_features, 1);
    let calls = store.metadata_calls.load(Ordering::SeqCst);
    let mut bad = plan.clone();
    bad.properties = Some(vec!["not_public".into()]);
    assert!(
        execute_get_feature_stream(&store, &query_context, &bad, 8192)
            .await
            .is_err()
    );
    assert_eq!(store.metadata_calls.load(Ordering::SeqCst), calls);
    store.inner.features[0]
        .values
        .insert("geom".into(), Value::String("invalid".into()));
    let response = execute_get_feature_stream(&store, &query_context, &plan, 8192)
        .await
        .unwrap();
    assert!(response.body.try_collect::<Vec<_>>().await.is_err());
}

#[tokio::test]
async fn snapshot_metadata_hits_do_not_read_rows_or_validate_an_individual_id() {
    let mut store = store(1_000_001);
    store.metadata = true;
    for (version, expected) in [
        ("1.0.0", "numberOfFeatures=\"0\""),
        ("1.1.0", "numberOfFeatures=\"1000000\""),
        ("2.0.0", "numberMatched=\"1000001\""),
    ] {
        let raw = format!(
            "SERVICE=WFS&REQUEST=GetFeature&VERSION={version}&TYPENAME=roads&RESULTTYPE=hits"
        );
        let plan = plan_get_feature(&context(raw.as_bytes()), 1_000_000).unwrap();
        let ctx = QueryContext::new("metadata-hits", 1_000_000).with_max_scan_features(1);
        let response = execute_get_feature(&store, &ctx, &plan, 8192)
            .await
            .unwrap();
        assert!(String::from_utf8(response.body).unwrap().contains(expected));
        assert!(!ctx.cancellation.is_cancelled());
    }
    assert_eq!(store.queries.load(Ordering::SeqCst), 0);
    let mut plan = plan_get_feature(&context(b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAME=roads&COUNT=1&OUTPUTFORMAT=application/json"),1).unwrap();
    plan.get_feature_by_id = true;
    plan.filter = Some(Expression::ResourceId("roads.1".into()));
    let before = store.metadata_calls.load(Ordering::SeqCst);
    let ctx = QueryContext::new("actual-id", 1).with_max_scan_features(1);
    let response = execute_get_feature_stream(&store, &ctx, &plan, 8192)
        .await
        .unwrap();
    assert!(response.body.try_collect::<Vec<_>>().await.is_ok());
    assert_eq!(store.metadata_calls.load(Ordering::SeqCst), before);
}

#[tokio::test]
async fn reported_totals_and_format_specific_cardinalities_follow_reference() {
    let store = store(3);
    let query_context = QueryContext::new("reported-count", 20);
    for version in ["1.0.0", "1.1.0", "2.0.0"] {
        for offset in [0, 1, 2] {
            let raw = format!(
                "SERVICE=WFS&REQUEST=GetFeature&VERSION={version}&TYPENAME=roads&STARTINDEX={offset}&COUNT=1&MAXFEATURES=1&OUTPUTFORMAT=application/json"
            );
            // Only the version's own count parameter is legal.
            let raw = if version == "2.0.0" {
                raw.replace("&MAXFEATURES=1", "")
            } else {
                raw.replace("&COUNT=1", "")
            };
            let mut plan = plan_get_feature(&context(raw.as_bytes()), 20).unwrap();
            let response = execute_get_feature_stream(&store, &query_context, &plan, 64 * 1024)
                .await
                .unwrap();
            let json: serde_json::Value = serde_json::from_slice(
                &response
                    .body
                    .try_collect::<Vec<_>>()
                    .await
                    .unwrap()
                    .concat(),
            )
            .unwrap();
            let returned = usize::from(offset < 2);
            assert_eq!(json["numberMatched"], 3);
            assert_eq!(json["numberReturned"], returned);
            assert_eq!(json["features"].as_array().unwrap().len(), returned);
            let buffered = execute_get_feature(&store, &query_context, &plan, 64 * 1024)
                .await
                .unwrap();
            let json: serde_json::Value = serde_json::from_slice(&buffered.body).unwrap();
            assert_eq!(json["totalFeatures"], 3);
            assert_eq!(json["numberReturned"], returned);
            plan.output_format = FeatureOutputFormat::Gml;
            let response = execute_get_feature_stream(&store, &query_context, &plan, 64 * 1024)
                .await
                .unwrap();
            let advertised = usize::from(offset < 3);
            let xml = String::from_utf8(
                response
                    .body
                    .try_collect::<Vec<_>>()
                    .await
                    .unwrap()
                    .concat(),
            )
            .unwrap();
            if version == "2.0.0" {
                assert!(xml.contains("numberMatched=\"3\""));
                assert!(xml.contains(&format!("numberReturned=\"{advertised}\"")));
            } else if version == "1.1.0" {
                assert!(xml.contains(&format!("numberOfFeatures=\"{advertised}\"")));
            }
        }
    }
}

#[tokio::test]
async fn legacy_hits_use_available_physical_count_and_request_output_cap() {
    let store = store(3);
    for offset in 0_u64..=3 {
        for limit in [None, Some(1_u64)] {
            let mut raw = format!(
                "SERVICE=WFS&REQUEST=GetFeature&VERSION=1.1.0&TYPENAME=roads&RESULTTYPE=hits&STARTINDEX={offset}"
            );
            if let Some(limit) = limit {
                write!(raw, "&MAXFEATURES={limit}").unwrap();
            }
            let plan = plan_get_feature(&context(raw.as_bytes()), 20).unwrap();
            let ctx = QueryContext::new("legacy-hits-page", 20);
            let response = execute_get_feature(&store, &ctx, &plan, 8192)
                .await
                .unwrap();
            let expected = 3_u64.saturating_sub(offset).min(limit.unwrap_or(20));
            assert!(
                String::from_utf8(response.body)
                    .unwrap()
                    .contains(&format!("numberOfFeatures=\"{expected}\""))
            );
        }
    }
}

#[tokio::test]
async fn reported_counts_cannot_bypass_validation_cancellation_or_resource_limits() {
    let mut store = store(3);
    let query_context = QueryContext::new("count-limits", 20).with_max_scan_features(20);
    let plan=plan_get_feature(&context(b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAME=roads&OUTPUTFORMAT=application/json"),20).unwrap();
    for invalid in [1, 21] {
        store.reported = invalid;
        assert!(matches!(
            execute_get_feature_stream(&store, &query_context, &plan, 8192).await,
            Err(WfsError::ResourceLimit)
        ));
    }
    store.reported = 3;
    let mut bad = plan.clone();
    bad.properties = Some(vec!["not_public".into()]);
    let calls = store.calls.load(Ordering::SeqCst);
    assert!(
        execute_get_feature_stream(&store, &query_context, &bad, 8192)
            .await
            .is_err()
    );
    assert_eq!(store.calls.load(Ordering::SeqCst), calls);
    let cancelled = QueryContext::new("cancel-count", 20);
    cancelled.cancellation.cancel();
    assert!(
        execute_get_feature_stream(&store, &cancelled, &plan, 8192)
            .await
            .is_err()
    );
    assert_eq!(store.calls.load(Ordering::SeqCst), calls);
    store.inner.features[0]
        .values
        .insert("geom".into(), Value::String("invalid geometry".into()));
    assert!(
        execute_get_feature_stream(&store, &query_context, &plan, 8192)
            .await
            .is_err()
    );
    assert_eq!(store.calls.load(Ordering::SeqCst), calls);
}

#[tokio::test]
async fn count_work_uses_scan_budget_without_increasing_output_feature_budget() {
    let store = store(3);
    let query_context = QueryContext::new("one-output-row", 1).with_max_scan_features(3);
    let plan = plan_get_feature(
        &context(b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAME=roads&COUNT=1&OUTPUTFORMAT=application/json"),
        1,
    ).unwrap();
    let response = execute_get_feature_stream(&store, &query_context, &plan, 8192)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(
        &response
            .body
            .try_collect::<Vec<_>>()
            .await
            .unwrap()
            .concat(),
    )
    .unwrap();
    assert_eq!(json["numberMatched"], 3);
    assert_eq!(json["numberReturned"], 1);
    assert_eq!(json["features"].as_array().unwrap().len(), 1);
    assert_eq!(query_context.max_features, 1);
    assert_eq!(query_context.max_scan_features, 3);
}

#[tokio::test]
async fn zero_group_limit_keeps_first_visited_collection_total_without_rows() {
    let store = store(3);
    let query_context = QueryContext::new("zero-group", 20);
    let plan = plan_get_feature_query_set(&context(b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=(roads)(roads)&COUNT=0&OUTPUTFORMAT=application/json"),20).unwrap();
    let response = execute_get_feature_query_set_stream(&store, &query_context, &plan, 8192)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(
        &response
            .body
            .try_collect::<Vec<_>>()
            .await
            .unwrap()
            .concat(),
    )
    .unwrap();
    assert_eq!(json["numberMatched"], 3);
    assert_eq!(json["numberReturned"], 0);
    assert_eq!(json["features"].as_array().unwrap().len(), 0);
}
