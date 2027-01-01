//! Conservative catalogue-wide optimistic concurrency for recovered Admin drafts.
//! The runtime incarnation prevents replay after a restart/generation reset; in a cluster the
//! revision of the shared state does.
use super::{AppState, AtomicBool, Ordering, Response, State, StatusCode};
use axum::{body::Body, http::Request, middleware::Next, response::IntoResponse};
use std::sync::Arc;

pub(super) const VERSION: &str = "x-tastegeo-catalog-version";

tokio::task_local! {
    static EXPECTED: (String, Arc<AtomicBool>);
}

fn version(state: &AppState) -> Option<String> {
    let runtime = state.rest_catalog.as_ref()?;
    let (generation, _) = runtime.catalog_snapshot()?;
    // Servers of a cluster share the saved state, so what one hands out holds for the others.
    if let (Some(_), Some(store)) = (&state.cluster, runtime.durable_store()) {
        return Some(format!("shared:{}", store.seen_revision()));
    }
    Some(format!("{}:{generation}", state.catalog_incarnation))
}

/// Keep name resolution and the eventual commit on the same catalogue snapshot.
/// An explicit caller precondition must remain authoritative.
pub(super) async fn pin_current(
    state: &AppState,
    operation: impl std::future::Future<Output = Response>,
) -> Response {
    if EXPECTED.try_with(|_| ()).is_ok() {
        return operation.await;
    }
    let Some(expected) = version(state) else {
        // The handler must still authenticate before reporting availability.
        // Without a catalogue it cannot reach a mutation/commit anyway.
        return operation.await;
    };
    let failed = Arc::new(AtomicBool::new(false));
    let response = EXPECTED
        .scope((expected, Arc::clone(&failed)), operation)
        .await;
    if failed.load(Ordering::Acquire) {
        return (
            StatusCode::PRECONDITION_FAILED,
            "catalog changed; resolve the layer again before saving",
        )
            .into_response();
    }
    response
}

/// Must be called while holding the same gate as the mutation/commit.
pub(super) fn matches(state: &AppState) -> bool {
    EXPECTED
        .try_with(|(expected, failed)| {
            let matches = version(state).as_ref() == Some(expected);
            if !matches {
                failed.store(true, Ordering::Release);
            }
            matches
        })
        .unwrap_or(true)
}

pub(super) async fn guard(
    State(state): State<AppState>,
    request: Request<Body>,
    next: Next,
) -> Response {
    let path = request.uri().path();
    if ![
        "/rest/workspaces",
        "/rest/namespaces",
        "/rest/layers",
        "/rest/styles",
        "/rest/layergroups",
        "/rest/urlchecks",
    ]
    .iter()
    .any(|root| {
        path.strip_prefix(root)
            .is_some_and(|tail| tail.is_empty() || tail.starts_with(['/', '.']))
    }) {
        return next.run(request).await;
    }
    // Capture before the GET, never afterwards: a concurrent write must make
    // this read stale rather than label old content with a newer version.
    let before = version(&state);
    let read = request.method() == axum::http::Method::GET;
    let expected = request
        .headers()
        .get(VERSION)
        .map(|v| v.to_str().unwrap_or_default().to_owned());
    let failed = Arc::new(AtomicBool::new(false));
    let mut response = if let Some(expected) = expected {
        EXPECTED
            .scope((expected, Arc::clone(&failed)), next.run(request))
            .await
    } else {
        next.run(request).await
    };
    if failed.load(Ordering::Acquire) {
        return (
            StatusCode::PRECONDITION_FAILED,
            "catalog changed; compare the current data before saving",
        )
            .into_response();
    }
    if read
        && response.status().is_success()
        && let Some(value) = before.and_then(|v| v.parse().ok())
    {
        response.headers_mut().insert(VERSION, value);
    }
    response
}
