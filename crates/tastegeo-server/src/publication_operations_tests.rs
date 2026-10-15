use super::*;

fn publication_app(source: &tempfile::TempDir, root: &tempfile::TempDir, max: usize) -> (Router, Arc<ReloadableOwsHandler>) {
    let store = durable_store(root.path(), source.path(), max);
    let catalog = store.load_recovering().unwrap().state.map_or_else(tastegeo_catalog::Catalog::default, |state| state.catalog);
    let runtime = Arc::new(ReloadableOwsHandler::new_with_catalog(Arc::new(NamedOwsHandler("publication")), catalog).with_durable_store(store));
    let grants = [Action::Read, Action::Write].map(|action| tastegeo_security::Grant { role: "reader".into(), action, resource: SecuredResource { service: "REST".into(), workspace: None, layer: Some("workspaces".into()) } });
    (router(AppState::new(RequestLimits::default()).with_security(Arc::new(TestAuthenticator), Arc::new(Policy::new(grants.to_vec()))).with_rest_catalog(runtime.clone())), runtime)
}

fn publication_request(key: &str, name: &str, owner: char) -> Request<Body> {
    Request::post(format!("/rest/publication-operations/{key}"))
        .header("content-type", "application/json").header("x-tastegeo-publication-owner", owner.to_string().repeat(64))
        .body(Body::from(serde_json::json!({ "step": "workspace", "config": { "workspace": name, "store": "postgis", "layer": "points", "schema": "public", "table": "points", "geometry": "point" } }).to_string())).unwrap()
}

#[tokio::test]
async fn publication_receipt_replays_after_restart_and_refuses_scope_or_body_reuse() {
    let source = tempfile::tempdir().unwrap(); let root = tempfile::tempdir().unwrap();
    let (app, runtime) = publication_app(&source, &root, 1_048_576);
    let key = "11111111-1111-4111-8111-111111111111";
    let first = app.clone().oneshot(publication_request(key, "once", 'a')).await.unwrap(); assert_eq!(first.status(), StatusCode::CREATED);
    let store = runtime.durable_store().unwrap(); let revision = store.load().unwrap().unwrap().revision;
    let second = app.clone().oneshot(publication_request(key, "once", 'a')).await.unwrap(); assert_eq!(second.status(), StatusCode::CREATED);
    let text = to_bytes(second.into_body(), 4096).await.unwrap(); assert_eq!(serde_json::from_slice::<serde_json::Value>(&text).unwrap()["replayed"], true);
    assert_eq!(store.load().unwrap().unwrap().revision, revision);
    assert_eq!(app.clone().oneshot(publication_request(key, "different", 'a')).await.unwrap().status(), StatusCode::CONFLICT);
    assert_eq!(app.oneshot(publication_request(key, "once", 'b')).await.unwrap().status(), StatusCode::NOT_FOUND);
    drop(runtime);
    let (restarted, runtime) = publication_app(&source, &root, 1_048_576);
    assert_eq!(restarted.clone().oneshot(publication_request(key, "once", 'a')).await.unwrap().status(), StatusCode::CREATED);
    assert_eq!(runtime.catalog_snapshot().unwrap().1.workspaces.len(), 1);
    let lookup = Request::get(format!("/rest/publication-operations/{key}")).header("x-tastegeo-publication-owner", "b".repeat(64)).body(Body::empty()).unwrap();
    assert_eq!(restarted.oneshot(lookup).await.unwrap().status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn publication_simultaneous_retries_commit_once_and_failed_save_commits_neither() {
    let source = tempfile::tempdir().unwrap(); let root = tempfile::tempdir().unwrap();
    let (app, runtime) = publication_app(&source, &root, 1_048_576); let key = "22222222-2222-4222-8222-222222222222";
    let (a, b) = tokio::join!(app.clone().oneshot(publication_request(key, "race", 'a')), app.oneshot(publication_request(key, "race", 'a')));
    assert_eq!(a.unwrap().status(), StatusCode::CREATED); assert_eq!(b.unwrap().status(), StatusCode::CREATED); assert_eq!(runtime.generation(), 1);
    let fail_root = tempfile::tempdir().unwrap(); let (failing, failed) = publication_app(&source, &fail_root, 1);
    assert_eq!(failing.oneshot(publication_request(key, "absent", 'a')).await.unwrap().status(), StatusCode::SERVICE_UNAVAILABLE);
    assert!(failed.catalog_snapshot().unwrap().1.workspaces.is_empty()); assert!(failed.durable_store().unwrap().load().unwrap().is_none());
}

#[test]
fn publication_kernel_lock_never_steals_live_old_file_and_releases_on_handle_close() {
    let root = tempfile::tempdir().unwrap(); let path = root.path().join("state.lock");
    let lock = StateLock::acquire(path.clone()).unwrap();
    lock.0.set_times(std::fs::FileTimes::new().set_modified(std::time::UNIX_EPOCH)).unwrap();
    let file = std::fs::OpenOptions::new().read(true).write(true).open(&path).unwrap();
    assert!(matches!(file.try_lock(), Err(std::fs::TryLockError::WouldBlock)));
    drop(lock); assert!(file.try_lock().is_ok()); file.unlock().unwrap(); assert!(path.exists());
}
