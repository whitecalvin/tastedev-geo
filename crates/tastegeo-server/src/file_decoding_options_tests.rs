fn runtime() -> Arc<ReloadableOwsHandler> {
    let mut catalog = tastegeo_catalog::Catalog::default();
    catalog.workspaces.insert(
        "demo".into(),
        tastegeo_catalog::Workspace {
            name: "demo".into(),
        },
    );
    Arc::new(ReloadableOwsHandler::new_with_catalog(
        Arc::new(NamedOwsHandler("file-options")),
        catalog,
    ))
}

fn options() -> tastegeo_catalog::FileStoreOptions {
    tastegeo_catalog::FileStoreOptions {
        charset: Some("UTF-8".into()),
        timezone: Some("Asia/Seoul".into()),
        writable: false,
    }
}

#[test]
fn invalid_creation_or_combined_update_cannot_publish_partial_settings() {
    let runtime = runtime();
    let before = runtime.catalog_snapshot().unwrap();
    let mut invalid = options();
    invalid.charset = Some("unsupported".into());
    assert!(matches!(
        runtime.create_file_data_store_with_options(
            "demo",
            "shape",
            "data".into(),
            Some(false),
            Some(invalid)
        ),
        Err(StoreMutationError::Invalid)
    ));
    assert_eq!(runtime.catalog_snapshot().unwrap(), before);
    assert_eq!(
        runtime
            .create_file_data_store_with_options(
                "demo",
                "shape",
                "data".into(),
                Some(false),
                Some(options())
            )
            .unwrap(),
        1
    );
    let before = runtime.catalog_snapshot().unwrap();
    assert!(matches!(
        runtime.update_file_store_settings(
            "demo",
            "shape",
            "shape",
            Some(true),
            None,
            Some("invalid/timezone")
        ),
        Err(StoreMutationError::Invalid)
    ));
    assert_eq!(runtime.catalog_snapshot().unwrap(), before);
    assert!(!before.1.stores["demo:shape"].expose_primary_keys.unwrap());
    assert_eq!(
        DurableRestState::new(before.1.as_ref().clone()).schema_version,
        FILE_OPTIONS_STATE_SCHEMA_VERSION
    );
}

#[test]
fn partial_updates_inheritance_workspace_rename_and_delete_keep_option_ownership() {
    let runtime = runtime();
    runtime
        .create_file_data_store_with_options(
            "demo",
            "shape",
            "data".into(),
            Some(false),
            Some(options()),
        )
        .unwrap();
    runtime
        .update_file_decoding_options("demo", "shape", "shape", None, Some("UTC"))
        .unwrap();
    let catalog = runtime.catalog_snapshot().unwrap().1;
    assert_eq!(
        catalog.file_store_options["demo:shape"].charset.as_deref(),
        Some("UTF-8")
    );
    assert_eq!(
        catalog.file_store_options["demo:shape"].timezone.as_deref(),
        Some("UTC")
    );
    runtime
        .update_file_decoding_options("demo", "shape", "shape", Some(""), None)
        .unwrap();
    assert_eq!(
        runtime.catalog_snapshot().unwrap().1.file_store_options["demo:shape"].charset,
        None
    );
    runtime.update_workspace("demo", "renamed").unwrap();
    let catalog = runtime.catalog_snapshot().unwrap().1;
    assert!(!catalog.file_store_options.contains_key("demo:shape"));
    assert_eq!(
        catalog.file_store_options["renamed:shape"]
            .timezone
            .as_deref(),
        Some("UTC")
    );
    runtime.delete_data_store("renamed", "shape").unwrap();
    assert!(
        runtime
            .catalog_snapshot()
            .unwrap()
            .1
            .file_store_options
            .is_empty()
    );
}

async fn get(app: &Router) -> (HeaderMap, serde_json::Value) {
    let response = app
        .clone()
        .oneshot(
            Request::get("/rest/workspaces/demo/datastores/shape.json")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let headers = response.headers().clone();
    let body = to_bytes(response.into_body(), 65536).await.unwrap();
    (headers, serde_json::from_slice(&body).unwrap())
}

#[tokio::test]
async fn http_settings_etag_stale_write_clear_and_readonly_denial_preserve_state() {
    let runtime = runtime();
    runtime
        .create_file_data_store_with_options(
            "demo",
            "shape",
            "data".into(),
            Some(false),
            Some(options()),
        )
        .unwrap();
    let grants = [Action::Read, Action::Write].map(|action| tastegeo_security::Grant {
        role: "reader".into(),
        action,
        resource: SecuredResource {
            service: "REST".into(),
            workspace: Some("demo".into()),
            layer: Some("datastores".into()),
        },
    });
    let app = router(
        AppState::new(RequestLimits::default())
            .with_security(
                Arc::new(TestAuthenticator),
                Arc::new(Policy::new(grants.to_vec())),
            )
            .with_rest_catalog(Arc::clone(&runtime)),
    );
    let (first, body) = get(&app).await;
    assert_eq!(
        body["dataStore"]["connectionParameters"]["charset"]["string"],
        "UTF-8"
    );
    assert_eq!(
        body["dataStore"]["connectionParameters"]["timezone"]["string"],
        "Asia/Seoul"
    );
    assert!(
        body["dataStore"]["connectionParameters"]
            .get("url")
            .is_none()
    );
    let update = |text: &str| {
        Request::put("/rest/workspaces/demo/datastores/shape.json")
            .header("content-type", "application/json")
            .header(
                catalog_preconditions::VERSION,
                first[catalog_preconditions::VERSION].clone(),
            )
            .body(Body::from(text.to_owned()))
            .unwrap()
    };
    let before = runtime.catalog_snapshot().unwrap();
    let response=app.clone().oneshot(update(r#"{"dataStore":{"name":"shape","connectionParameters":{"exposePrimaryKeys":true,"timezone":{"string":"invalid/timezone"}}}}"#)).await.unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert_eq!(runtime.catalog_snapshot().unwrap(), before);
    let response=app.clone().oneshot(update(r#"{"dataStore":{"name":"shape","connectionParameters":{"timezone":{"string":"UTC"}}}}"#)).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let (current, body) = get(&app).await;
    assert_ne!(first["etag"], current["etag"]);
    assert_eq!(
        body["dataStore"]["connectionParameters"]["charset"]["string"],
        "UTF-8"
    );
    assert_eq!(
        body["dataStore"]["connectionParameters"]["timezone"]["string"],
        "UTC"
    );
    let stale=app.clone().oneshot(update(r#"{"dataStore":{"name":"shape","connectionParameters":{"charset":{"string":"Windows-1252"}}}}"#)).await.unwrap();
    assert_eq!(stale.status(), StatusCode::PRECONDITION_FAILED);
    let response=app.clone().oneshot(Request::put("/rest/workspaces/demo/datastores/shape.xml")
        .header("content-type","application/xml").header(catalog_preconditions::VERSION,current[catalog_preconditions::VERSION].clone())
        .body(Body::from("<dataStore><name>shape</name><connectionParameters><charset><string></string></charset></connectionParameters></dataStore>")).unwrap()).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let (_, body) = get(&app).await;
    assert!(
        body["dataStore"]["connectionParameters"]
            .get("charset")
            .is_none()
    );
    assert_eq!(
        body["dataStore"]["connectionParameters"]["timezone"]["string"],
        "UTC"
    );
    let before = runtime.catalog_snapshot().unwrap();
    let denied = router(
        AppState::new(RequestLimits::default())
            .with_security(Arc::new(TestAuthenticator), Arc::new(Policy::default()))
            .with_rest_catalog(Arc::clone(&runtime)),
    );
    let response=denied.oneshot(update(r#"{"dataStore":{"name":"shape","connectionParameters":{"timezone":{"string":"GMT"}}}}"#)).await.unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert_eq!(runtime.catalog_snapshot().unwrap(), before);
}
