use super::*;

#[tokio::test]
async fn extensionless_global_mutations_negotiate_json_and_xml_without_losing_identity() {
    let runtime = initial();
    let app = router(state(Arc::clone(&runtime), true));
    for (media, body, queryable) in [
        (
            "application/json; charset=utf-8",
            r#"{"layer":{"queryable":false}}"#,
            false,
        ),
        (
            "text/xml; charset=utf-8",
            "<layer><queryable>true</queryable></layer>",
            true,
        ),
    ] {
        let response = app
            .clone()
            .oneshot(update("/rest/layers/first:roads", body, media))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            runtime.catalog_snapshot().unwrap().1.layers["first:roads"].queryable,
            queryable
        );
        assert!(runtime.catalog_snapshot().unwrap().1.layers["second:roads"].queryable);
    }
    assert_eq!(
        app.clone()
            .oneshot(update("/rest/layers/first:roads", "ignored", "text/plain"))
            .await
            .unwrap()
            .status(),
        StatusCode::UNSUPPORTED_MEDIA_TYPE
    );
    assert_eq!(
        app.clone()
            .oneshot(
                Request::delete("/rest/layers/first:roads")
                    .body(Body::empty())
                    .unwrap()
            )
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
    assert!(
        runtime
            .catalog_snapshot()
            .unwrap()
            .1
            .resources
            .contains_key("first:roads")
    );
    assert_eq!(
        app.oneshot(
            Request::delete("/rest/layers/roads?recurse=true")
                .body(Body::empty())
                .unwrap()
        )
        .await
        .unwrap()
        .status(),
        StatusCode::OK
    );
    assert!(
        !runtime
            .catalog_snapshot()
            .unwrap()
            .1
            .resources
            .contains_key("second:roads")
    );
}

#[tokio::test]
async fn qualified_global_writes_use_target_workspace_permissions() {
    let runtime = initial();
    let grant = tastegeo_security::Grant {
        role: "reader".to_owned(),
        action: Action::Write,
        resource: SecuredResource {
            service: "REST".to_owned(),
            workspace: Some("first".to_owned()),
            layer: Some("layers".to_owned()),
        },
    };
    let app = router(
        AppState::new(RequestLimits::default())
            .with_security(
                Arc::new(TestAuthenticator),
                Arc::new(Policy::new(vec![grant])),
            )
            .with_rest_catalog(Arc::clone(&runtime)),
    );
    for (name, expected) in [
        ("first:roads", StatusCode::OK),
        ("second:roads", StatusCode::FORBIDDEN),
        ("roads", StatusCode::FORBIDDEN),
        ("second:missing", StatusCode::FORBIDDEN),
    ] {
        assert_eq!(
            app.clone()
                .oneshot(update(
                    &format!("/rest/layers/{name}.json"),
                    r#"{"layer":{"queryable":false}}"#,
                    "application/json"
                ))
                .await
                .unwrap()
                .status(),
            expected
        );
    }
    assert!(runtime.catalog_snapshot().unwrap().1.layers["second:roads"].queryable);
    assert_eq!(
        app.clone()
            .oneshot(
                Request::delete("/rest/layers/second:roads.json")
                    .body(Body::empty())
                    .unwrap()
            )
            .await
            .unwrap()
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        app.oneshot(
            Request::delete("/rest/layers/first:roads.json")
                .body(Body::empty())
                .unwrap()
        )
        .await
        .unwrap()
        .status(),
        StatusCode::OK
    );
}

fn initial() -> Arc<ReloadableOwsHandler> {
    let runtime = Arc::new(ReloadableOwsHandler::new_with_catalog(
        Arc::new(NamedOwsHandler("ows")),
        tastegeo_catalog::Catalog::default(),
    ));
    for workspace in ["first", "second"] {
        runtime.create_workspace(workspace.to_owned()).unwrap();
        runtime
            .create_data_store(workspace, "db", "TEST_DATABASE_URL", Some("public".into()))
            .unwrap();
        runtime
            .create_feature_type(
                workspace,
                "db",
                "roads",
                "roads".into(),
                "EPSG:4326".into(),
                None,
            )
            .unwrap();
    }
    runtime
}

fn state(runtime: Arc<ReloadableOwsHandler>, write: bool) -> AppState {
    let mut actions = vec![Action::Read];
    if write {
        actions.push(Action::Write);
    }
    let grants = actions.into_iter().map(|action| tastegeo_security::Grant {
        role: "reader".to_owned(),
        action,
        resource: SecuredResource {
            service: "REST".to_owned(),
            workspace: None,
            layer: Some("layers".to_owned()),
        },
    });
    AppState::new(RequestLimits::default())
        .with_security(
            Arc::new(TestAuthenticator),
            Arc::new(Policy::new(grants.collect())),
        )
        .with_rest_catalog(runtime)
}

fn update(path: &str, body: &str, media: &str) -> Request<Body> {
    Request::put(path)
        .header("content-type", media)
        .body(Body::from(body.to_owned()))
        .unwrap()
}

#[tokio::test]
async fn qualified_global_mutations_keep_workspace_identity_and_resource_data() {
    let runtime = initial();
    let app = router(state(Arc::clone(&runtime), true));
    let changed = app
        .clone()
        .oneshot(update(
            "/rest/layers/first:roads.json",
            r#"{"layer":{"queryable":false}}"#,
            "application/json",
        ))
        .await
        .unwrap();
    assert_eq!(changed.status(), StatusCode::OK);
    let catalog = runtime.catalog_snapshot().unwrap().1;
    assert!(!catalog.layers["first:roads"].queryable);
    assert!(catalog.layers["second:roads"].queryable);
    let removed = app
        .clone()
        .oneshot(
            Request::delete("/rest/layers/first:roads.xml")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(removed.status(), StatusCode::OK);
    let catalog = runtime.catalog_snapshot().unwrap().1;
    assert!(!catalog.layers.contains_key("first:roads"));
    assert!(catalog.resources.contains_key("first:roads"));
    assert!(catalog.layers.contains_key("second:roads"));
    let removed = app
        .oneshot(
            Request::delete("/rest/layers/roads.json?recurse=true")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(removed.status(), StatusCode::OK);
    let catalog = runtime.catalog_snapshot().unwrap().1;
    assert!(!catalog.resources.contains_key("second:roads"));
    assert!(catalog.stores.contains_key("second:db"));
}

#[tokio::test]
async fn ambiguous_and_forbidden_global_mutations_never_select_a_workspace() {
    let runtime = initial();
    let generation = runtime.generation();
    for write in [true, false] {
        let app = router(state(Arc::clone(&runtime), write));
        for name in ["roads", "first:roads", "missing"] {
            let expected = if !write {
                StatusCode::FORBIDDEN
            } else if name == "roads" {
                StatusCode::CONFLICT
            } else if name == "missing" {
                StatusCode::NOT_FOUND
            } else {
                continue;
            };
            assert_eq!(
                app.clone()
                    .oneshot(update(
                        &format!("/rest/layers/{name}.json"),
                        r#"{"layer":{"queryable":false}}"#,
                        "application/json"
                    ))
                    .await
                    .unwrap()
                    .status(),
                expected
            );
            assert_eq!(
                app.clone()
                    .oneshot(
                        Request::delete(format!("/rest/layers/{name}.json"))
                            .body(Body::empty())
                            .unwrap()
                    )
                    .await
                    .unwrap()
                    .status(),
                expected
            );
        }
    }
    assert_eq!(runtime.generation(), generation);
}

#[tokio::test]
async fn global_and_workspace_updates_share_the_same_conflict_boundary() {
    let runtime = initial();
    let app = router(state(Arc::clone(&runtime), true));
    let read = app
        .clone()
        .oneshot(
            Request::get("/rest/layers/first:roads.json")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let token = read.headers()[catalog_preconditions::VERSION].clone();
    let etag = read.headers()["etag"].clone();
    let mut global = update(
        "/rest/layers/first:roads.xml",
        "<layer><queryable>false</queryable></layer>",
        "application/xml",
    );
    global
        .headers_mut()
        .insert(catalog_preconditions::VERSION, token.clone());
    let mut local = update(
        "/rest/workspaces/first/layers/roads.json",
        r#"{"layer":{"queryable":false}}"#,
        "application/json",
    );
    local
        .headers_mut()
        .insert(catalog_preconditions::VERSION, token.clone());
    let (a, b) = tokio::join!(app.clone().oneshot(global), app.clone().oneshot(local));
    let mut statuses = [a.unwrap().status().as_u16(), b.unwrap().status().as_u16()];
    statuses.sort_unstable();
    assert_eq!(statuses, [200, 412]);
    let mut stale = update(
        "/rest/layers/first:roads.json",
        r#"{"layer":{"queryable":true}}"#,
        "application/json",
    );
    stale.headers_mut().insert("if-match", etag);
    assert_eq!(
        app.clone().oneshot(stale).await.unwrap().status(),
        StatusCode::PRECONDITION_FAILED
    );
    let removed = app
        .oneshot(
            Request::delete("/rest/layers/first:roads.json")
                .header(catalog_preconditions::VERSION, token)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(removed.status(), StatusCode::PRECONDITION_FAILED);
    assert!(
        runtime
            .catalog_snapshot()
            .unwrap()
            .1
            .layers
            .contains_key("first:roads")
    );
}

#[tokio::test]
async fn changed_resolution_snapshot_cannot_commit_without_a_caller_token() {
    let runtime = initial();
    let state = state(Arc::clone(&runtime), true);
    let response = Box::pin(catalog_preconditions::pin_current(&state, async {
        runtime.create_workspace("concurrent".to_owned()).unwrap();
        rest_delete_layer(
            State(state.clone()),
            axum::extract::Path(("first".to_owned(), "roads.json".to_owned())),
            RawQuery(None),
            HeaderMap::new(),
        )
        .await
    }))
    .await;
    assert_eq!(response.status(), StatusCode::PRECONDITION_FAILED);
    assert!(
        runtime
            .catalog_snapshot()
            .unwrap()
            .1
            .layers
            .contains_key("first:roads")
    );
}
