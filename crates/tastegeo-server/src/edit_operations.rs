//! Recoverable WFS edit broker. Authorization still passes through the normal OWS boundary.
use super::*;
use axum::extract::Path;
use tastegeo_datastore_api::{EditIntent, QueryContext, TransactionMode, VectorStore};

tokio::task_local! { pub(super) static INTENT: (EditIntent, bool); }

pub(super) async fn handle(
    State(state): State<AppState>,
    Path(key): Path<String>,
    client_ip: Option<Extension<ResolvedClientIp>>,
    mut headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    if uuid::Uuid::parse_str(&key).is_err() || key.len() != 36 {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let Ok(Some(principal)) = state.authenticator.authenticate(&headers) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let hex = |name: &str| {
        headers
            .get(name)
            .and_then(|s| s.to_str().ok())
            .filter(|s| s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit()))
    };
    let (Some(owner), Some(digest)) = (hex("x-tastegeo-edit-owner"), hex("x-tastegeo-edit-digest"))
    else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let lookup = match headers
        .get("x-tastegeo-edit-mode")
        .and_then(|s| s.to_str().ok())
    {
        Some("lookup") => true,
        Some("execute") => false,
        _ => return StatusCode::BAD_REQUEST.into_response(),
    };
    let Ok(xml) = std::str::from_utf8(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let intent = EditIntent {
        key,
        scope: format!(
            "{:x}",
            Sha256::digest(format!("{}:{owner}", principal.subject))
        ),
        digest: content_digest(digest, xml),
    };
    let context = tastegeo_wfs::request_context_from_xml(
        "edit-intent".to_owned(),
        &body,
        state.limits.max_body_bytes,
    );
    if !context.is_ok_and(|c| c.operation.eq_ignore_ascii_case("Transaction")) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    headers.insert(
        "content-type",
        axum::http::HeaderValue::from_static("application/xml"),
    );
    let mut response = INTENT
        .scope(
            (intent, lookup),
            dispatch_ows(
                state,
                client_ip,
                headers,
                None,
                body,
                Some(tastegeo_ogc_common::Service::Wfs),
            ),
        )
        .await;
    response.headers_mut().insert(
        "cache-control",
        axum::http::HeaderValue::from_static("no-store"),
    );
    response
}

pub(super) async fn lookup(
    store: &dyn VectorStore,
    context: &QueryContext,
    intent: &EditIntent,
    limit: usize,
) -> OwsServiceResponse {
    let mut status = StatusCode::SERVICE_UNAVAILABLE;
    let mut body = Vec::new();
    if let Ok(mut tx) = store.begin(context, TransactionMode::ReadOnly).await {
        let receipt = tx.edit_receipt(&intent.key).await;
        if tx.rollback().await.is_ok() {
            match receipt {
                Ok(None) => {
                    status = StatusCode::ACCEPTED;
                }
                Ok(Some(receipt)) if receipt.scope != intent.scope => {
                    status = StatusCode::NOT_FOUND;
                }
                Ok(Some(receipt)) if receipt.digest != intent.digest => {
                    status = StatusCode::CONFLICT;
                }
                Ok(Some(receipt)) => {
                    if let Ok(summary) =
                        serde_json::from_str::<tastegeo_wfs::TransactionSummary>(&receipt.result)
                        && let Ok(response) = tastegeo_wfs::transaction_response(&summary, limit)
                    {
                        status = StatusCode::OK;
                        body = response.body;
                    }
                }
                Err(_) => {}
            }
        }
    }
    OwsServiceResponse {
        status,
        content_type: "application/xml",
        body,
        stream: None,
        cancellation: None,
    }
}

// A refreshed token and the explicit default release action do not change the edit.
fn content_digest(intent: &str, xml: &str) -> String {
    let mut reader = quick_xml::Reader::from_str(xml);
    loop {
        let begin = usize::try_from(reader.buffer_position()).unwrap_or(xml.len());
        match reader.read_event() {
            Ok(quick_xml::events::Event::Start(tag)) => {
                if tag.local_name().as_ref() != b"Transaction" {
                    break;
                }
                let attributes = tag
                    .attributes()
                    .filter_map(Result::ok)
                    .filter(|a| {
                        a.key.as_ref() != b"lockId"
                            && !(a.key.as_ref() == b"releaseAction" && a.value.as_ref() == b"ALL")
                    })
                    .map(|a| (a.key.as_ref().to_vec(), a.value.into_owned()))
                    .collect::<Vec<_>>();
                let end = usize::try_from(reader.buffer_position()).unwrap_or(xml.len());
                let canonical = serde_json::to_vec(&(
                    intent,
                    &xml[..begin],
                    tag.name().as_ref(),
                    attributes,
                    &xml[end..],
                ))
                .unwrap_or_default();
                return format!("{:x}", Sha256::digest(canonical));
            }
            Ok(quick_xml::events::Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&(intent, xml)).unwrap_or_default())
    )
}

#[cfg(test)]
mod tests {
    use super::content_digest;
    #[test]
    fn edit_intent_normalizes_refreshed_locks_but_binds_content() {
        let plain = "<wfs:Transaction><wfs:Update>original</wfs:Update></wfs:Transaction>";
        let locked = plain.replacen(
            "Transaction>",
            r#"Transaction lockId="lease-one" releaseAction="ALL">"#,
            1,
        );
        let refreshed = locked.replace("lease-one", "lease-two");
        assert_eq!(
            content_digest("intent", plain),
            content_digest("intent", &locked)
        );
        assert_eq!(
            content_digest("intent", &locked),
            content_digest("intent", &refreshed)
        );
        assert_ne!(
            content_digest("intent", plain),
            content_digest("changed-original", plain)
        );
        assert_ne!(
            content_digest("intent", plain),
            content_digest("intent", &plain.replace("original", "other"))
        );
        assert_ne!(
            content_digest("intent", plain),
            content_digest("intent", &locked.replace("ALL", "SOME"))
        );
        let property = plain.replace(
            "original",
            r#"<![CDATA[value lockId="data" releaseAction="ALL"]]>"#,
        );
        assert_ne!(
            content_digest("intent", &property),
            content_digest("intent", &property.replace("data", "different"))
        );
        let handle = plain.replacen("Transaction>", r#"Transaction handle=' lockId="data"'>"#, 1);
        assert_ne!(
            content_digest("intent", &handle),
            content_digest("intent", &handle.replace("data", "different"))
        );
    }
}
