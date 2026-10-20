use super::*;

fn fixture(runtime: Arc<ReloadableOwsHandler>, write: bool) -> Router {
    let actions = if write { vec![Action::Read, Action::Write] } else { vec![Action::Read] };
    let grants = actions.into_iter().map(|action| tastegeo_security::Grant {
        role: "reader".to_owned(), action,
        resource: SecuredResource { service: "REST".to_owned(), workspace: None, layer: Some("namespaces".to_owned()) },
    }).collect();
    router(AppState::new(RequestLimits::default())
        .with_security(Arc::new(TestAuthenticator), Arc::new(Policy::new(grants)))
        .with_rest_catalog(runtime))
}

async fn initial() -> (Router, Arc<ReloadableOwsHandler>) {
    let runtime = Arc::new(ReloadableOwsHandler::new_with_catalog(Arc::new(NamedOwsHandler("ows")), tastegeo_catalog::Catalog::default()));
    let app = fixture(Arc::clone(&runtime), true);
    let result = app.clone().oneshot(Request::post("/rest/namespaces.json").header("content-type", "application/json")
        .body(Body::from(r#"{"namespace":{"prefix":"draft","uri":"urn:initial"}}"#)).unwrap()).await.unwrap();
    assert_eq!(result.status(), StatusCode::CREATED);
    (app, runtime)
}

async fn version(app: &Router) -> String {
    let read = app.clone().oneshot(Request::get("/rest/namespaces/draft.json").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(read.status(), StatusCode::OK);
    read.headers()[catalog_preconditions::VERSION].to_str().unwrap().to_owned()
}

fn update(token: &str, uri: &str) -> Request<Body> {
    Request::put("/rest/namespaces/draft.json").header("content-type", "application/json")
        .header(catalog_preconditions::VERSION, token)
        .body(Body::from(format!(r#"{{"namespace":{{"prefix":"draft","uri":"{uri}"}}}}"#))).unwrap()
}

#[tokio::test]
async fn two_concurrent_draft_updates_have_one_atomic_winner() {
    let (app, runtime) = initial().await;
    let token = version(&app).await;
    let (a,b) = tokio::join!(app.clone().oneshot(update(&token,"urn:first")),app.clone().oneshot(update(&token,"urn:second")));
    let mut statuses = [a.unwrap().status().as_u16(), b.unwrap().status().as_u16()]; statuses.sort_unstable();
    assert_eq!(statuses, [200,412]);
    assert_eq!(runtime.generation(), 2);
    assert_ne!(version(&app).await, token);
}

#[tokio::test]
async fn deletion_and_recreation_never_revalidate_a_recovered_draft() {
    let (app, runtime) = initial().await; let token = version(&app).await;
    let removed = app.clone().oneshot(Request::delete("/rest/namespaces/draft.json").body(Body::empty()).unwrap()).await.unwrap();
    assert!(removed.status().is_success());
    let stale = app.clone().oneshot(update(&token,"urn:stale")).await.unwrap();
    assert_eq!(stale.status(), StatusCode::PRECONDITION_FAILED);
    assert!(!runtime.catalog_snapshot().unwrap().1.namespaces.contains_key("draft"));
    let created = app.clone().oneshot(Request::post("/rest/namespaces.json").header("content-type","application/json")
        .body(Body::from(r#"{"namespace":{"prefix":"draft","uri":"urn:initial"}}"#)).unwrap()).await.unwrap();
    assert_eq!(created.status(), StatusCode::CREATED);
    assert_eq!(app.clone().oneshot(update(&token,"urn:stale")).await.unwrap().status(),StatusCode::PRECONDITION_FAILED);
}

#[tokio::test]
async fn runtime_incarnation_blocks_a_token_from_before_restart() {
    let (app,runtime) = initial().await; let token=version(&app).await;
    let restarted=fixture(runtime,true);
    assert_eq!(restarted.oneshot(update(&token,"urn:stale")).await.unwrap().status(),StatusCode::PRECONDITION_FAILED);
}

#[tokio::test]
async fn authorization_is_checked_before_version_and_stale_delete_is_atomic() {
    let (app,runtime)=initial().await; let token=version(&app).await;
    let readonly=fixture(Arc::clone(&runtime),false);
    assert_eq!(readonly.oneshot(update("invalid","urn:forbidden")).await.unwrap().status(),StatusCode::FORBIDDEN);
    assert!(app.clone().oneshot(update(&token,"urn:new")).await.unwrap().status().is_success());
    let removed=app.oneshot(Request::delete("/rest/namespaces/draft.json").header(catalog_preconditions::VERSION,token).body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(removed.status(),StatusCode::PRECONDITION_FAILED);
    assert_eq!(runtime.catalog_snapshot().unwrap().1.namespaces["draft"].uri,"urn:new");
}
