//! Real read-only HTTP routing against the marked disposable composite database.
use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use futures_util::TryStreamExt as _;
use std::{collections::BTreeMap, sync::Arc};
use tastegeo_datastore_api::{
    Feature, Predicate, Query, QueryContext, RoutedVectorStore, Value, VectorStore,
};
use tastegeo_server::{AppState, RequestLimits, WfsOwsHandler, anonymous_read_security, router};
use tastegeo_store_postgis::PostgisStore;
use tastegeo_wfs::SchemaEncodingProfile;
use tastegeo_wfs::{
    FeatureVersionManager, FeatureVersionRecord, FeatureVersionState, PublishedFeatureType,
    WfsCatalog,
};
use tower::ServiceExt as _;

async fn read_one(store: &dyn VectorStore, id: &str) -> Feature {
    let context = QueryContext::new("literal-history-fixture", 10);
    let rows: Vec<_> = store
        .query(
            &context,
            Query {
                type_name: "literal_assets".into(),
                properties: None,
                predicate: Some(Predicate::ResourceId(id.into())),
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
    assert_eq!(rows.len(), 1);
    rows[0].clone()
}

#[tokio::test]
#[ignore = "requires owned disposable composite database and matching environment marker"]
#[allow(clippy::too_many_lines)]
async fn ordinary_json_ids_remain_live_when_gml_history_exists() {
    let url = std::env::var("TASTEGEO_COMPOSITE_TEST_URL").unwrap();
    let expected = std::env::var("TASTEGEO_COMPOSITE_MARKER").unwrap();
    let (client, _) = tastegeo_postgis_transport::connect(&url).await.unwrap();
    let row = client
        .query_one(
            "SELECT current_database(), marker FROM public.test_environment",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, String>(0), "tastegeo_composite_20261102");
    assert_eq!(row.get::<_, String>(1), expected);
    let store = Arc::new(
        PostgisStore::connect_named_relation(&url, "composite", "literal_assets")
            .await
            .unwrap(),
    );
    let original = read_one(store.as_ref(), "north east.7").await;
    let mut before = original.clone();
    before.id = "literal_assets.north east.7".into();
    before
        .values
        .insert("label".into(), Value::String("history-before".into()));
    let mut after = before.clone();
    after.id = "literal_assets.north east.7-v2".into();
    after
        .values
        .insert("label".into(), Value::String("history-after".into()));
    let records = [
        FeatureVersionRecord {
            type_name: "qa:literal_assets".into(),
            rid: before.id.clone(),
            previous_rid: None,
            physical_id: original.id.clone(),
            version: 1,
            state: FeatureVersionState::Superseded,
            feature: before,
        },
        FeatureVersionRecord {
            type_name: "qa:literal_assets".into(),
            rid: after.id.clone(),
            previous_rid: Some("literal_assets.north east.7".into()),
            physical_id: original.id.clone(),
            version: 2,
            state: FeatureVersionState::Valid,
            feature: after,
        },
    ];
    let temporary = tempfile::tempdir().unwrap();
    let path = temporary.path().join("history.json");
    std::fs::write(&path, serde_json::to_vec(&serde_json::json!({"schema_version":1,"chains":[{"type_name":"qa:literal_assets","root_physical_id":original.id,"records":records}]})).unwrap()).unwrap();
    let versions = Arc::new(FeatureVersionManager::open_file(path, 20, 20, 65536).unwrap());
    let mut routed = RoutedVectorStore::new();
    routed
        .add_route("qa:literal_assets", "literal_assets", store)
        .unwrap();
    let context = QueryContext::new("literal-history-schema", 10);
    let schema = routed.schema(&context, "qa:literal_assets").await.unwrap();
    let catalog = WfsCatalog {
        title: "Owned literal profile".into(),
        abstract_text: String::new(),
        keywords: vec![],
        provider: None,
        namespace_imports: vec![],
        feature_types: vec![PublishedFeatureType {
            schema_encoding: SchemaEncodingProfile::default(),
            name: "qa:literal_assets".into(),
            title: "Literal".into(),
            abstract_text: None,
            keywords: vec![],
            wgs84_bounds: None,
            namespace_uri: "urn:qa".into(),
            schema,
            schema_type_hints: BTreeMap::new(),
            identifier_attributes: vec![],
        }],
    };
    let handler = WfsOwsHandler::new(
        catalog,
        "http://example.invalid/wfs".into(),
        Some(Arc::new(routed)),
        20,
        65536,
    )
    .with_version_manager(versions);
    let (auth, policy) = anonymous_read_security();
    let state = AppState::new(RequestLimits::default())
        .with_security(auth, policy)
        .with_ows_handler(Arc::new(handler));
    state.set_ready(true);
    let app = router(state);
    for (rid, format, version, expected_status, text) in [
        (
            "literal_assets.north east.7",
            "application/json",
            "",
            StatusCode::OK,
            "original",
        ),
        (
            "literal_assets.north east.7",
            "application/gml+xml; version=3.2",
            "",
            StatusCode::OK,
            "history-before",
        ),
        (
            "literal_assets.north east.7",
            "application/gml+xml; version=3.2",
            " version=\"LAST\"",
            StatusCode::OK,
            "history-after",
        ),
        (
            "literal_assets.é.7",
            "application/gml+xml; version=3.2",
            "",
            StatusCode::OK,
            "original",
        ),
        (
            "literal_assets.north east.7",
            "application/json",
            " version=\"LAST\"",
            StatusCode::BAD_REQUEST,
            "ExceptionReport",
        ),
    ] {
        let body = format!(
            r#"<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:fes="http://www.opengis.net/fes/2.0" xmlns:qa="urn:qa" service="WFS" version="2.0.0" outputFormat="{format}"><wfs:Query typeNames="qa:literal_assets"><fes:Filter><fes:ResourceId rid="{rid}"{version}/></fes:Filter></wfs:Query></wfs:GetFeature>"#
        );
        let response = app
            .clone()
            .oneshot(
                Request::post("/wfs")
                    .header("content-type", "application/xml")
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        let body = String::from_utf8(
            to_bytes(response.into_body(), 65536)
                .await
                .unwrap()
                .to_vec(),
        )
        .unwrap();
        assert_eq!(status, expected_status, "{rid}: {body}");
        assert!(body.contains(text), "{rid}: {body}");
        if format == "application/json" && status == StatusCode::OK {
            let document: serde_json::Value = serde_json::from_str(&body).unwrap();
            assert_eq!(document["features"][0]["properties"]["label"], "original");
        }
    }
}
