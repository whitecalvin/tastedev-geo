fn persistence_lookup(key: &str) -> Request<Body> {
    Request::get(format!("/rest/publication-operations/{key}"))
        .header("x-tastegeo-publication-owner", "a".repeat(64))
        .body(Body::empty())
        .unwrap()
}

#[tokio::test]
async fn publication_unreadable_or_fallback_only_state_never_proves_absence() {
    let source = tempfile::tempdir().unwrap();
    let root = tempfile::tempdir().unwrap();
    let (app, runtime) = publication_app(&source, &root, 1_048_576);
    let key = "33333333-3333-4333-8333-333333333333";
    assert_eq!(
        app.clone()
            .oneshot(publication_request(key, "kept", 'a'))
            .await
            .unwrap()
            .status(),
        StatusCode::CREATED
    );
    let path = runtime.durable_store().unwrap().path();
    let original = std::fs::read(path).unwrap();
    std::fs::write(path, b"{invalid").unwrap();
    assert_eq!(
        app.clone()
            .oneshot(persistence_lookup(key))
            .await
            .unwrap()
            .status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert_eq!(
        app.clone()
            .oneshot(publication_request(key, "kept", 'a'))
            .await
            .unwrap()
            .status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert_eq!(std::fs::read(path).unwrap(), b"{invalid");
    std::fs::write(runtime.durable_store().unwrap().backup_path(), &original).unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(
        app.clone()
            .oneshot(persistence_lookup(key))
            .await
            .unwrap()
            .status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert_eq!(
        app.oneshot(publication_request(key, "kept", 'a'))
            .await
            .unwrap()
            .status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert!(!path.exists());
}

#[tokio::test]
async fn publication_new_primary_is_not_replayed_until_runtime_has_recovered_it() {
    let source = tempfile::tempdir().unwrap();
    let root = tempfile::tempdir().unwrap();
    let (app, runtime) = publication_app(&source, &root, 1_048_576);
    let key = "44444444-4444-4444-8444-444444444444";
    assert_eq!(
        app.clone()
            .oneshot(publication_request(key, "kept", 'a'))
            .await
            .unwrap()
            .status(),
        StatusCode::CREATED
    );
    let writer = durable_store(root.path(), source.path(), 1_048_576);
    let document = writer.load_recovering().unwrap().state.unwrap();
    writer.save(&document).unwrap();
    assert!(
        writer.load().unwrap().unwrap().revision > runtime.durable_store().unwrap().seen_revision()
    );
    assert_eq!(
        app.clone()
            .oneshot(persistence_lookup(key))
            .await
            .unwrap()
            .status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert_eq!(
        app.oneshot(publication_request(key, "kept", 'a'))
            .await
            .unwrap()
            .status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    let (restarted, recovered) = publication_app(&source, &root, 1_048_576);
    assert_eq!(
        restarted
            .clone()
            .oneshot(persistence_lookup(key))
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        restarted
            .oneshot(publication_request(key, "kept", 'a'))
            .await
            .unwrap()
            .status(),
        StatusCode::CREATED
    );
    assert_eq!(recovered.catalog_snapshot().unwrap().1.workspaces.len(), 1);
}
