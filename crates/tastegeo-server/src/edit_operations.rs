//! Recoverable WFS edit broker. Authorization still passes through the normal OWS boundary.
use super::*;
use axum::extract::Path;
use tastegeo_datastore_api::{EditIntent, QueryContext, TransactionMode, VectorStore};

tokio::task_local! { pub(super) static INTENT: (EditIntent, u8); }
tokio::task_local! { pub(super) static CONTROL: tastegeo_datastore_api::EditRecoveryCommand; }
tokio::task_local! { pub(super) static TARGET: Option<String>; }
tokio::task_local! { pub(super) static CATALOG: Option<Arc<tastegeo_catalog::Catalog>>; }

pub(super) async fn handle(
    State(state): State<AppState>,
    Path(key): Path<String>,
    client_ip: Option<Extension<ResolvedClientIp>>,
    mut headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    let Some((target, key)) = parse_key(&key) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let Ok(Some(principal)) = state.authenticator.authenticate(&headers) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let (owner, digest, generation, mode) = match request_identity(
        &headers,
        target.as_deref(),
        &body,
        state.limits.max_body_bytes,
    ) {
        Ok(value) => value,
        Err(response) => return *response,
    };
    let gate = Arc::clone(&state.catalog_mutation_gate);
    let catalog_guard = if mode == 3 {
        Some(gate.lock_owned().await)
    } else {
        None
    };
    let control = if mode == 3 {
        match scoped_recovery_command(&principal, &headers, &generation, &owner, target.as_deref())
        {
            Ok(command) => Some(command),
            Err(status) => return status.into_response(),
        }
    } else {
        None
    };
    let Ok(xml) = std::str::from_utf8(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let intent = EditIntent {
        generation: generation.clone(),
        key: key.to_owned(),
        scope: format!(
            "{:x}",
            Sha256::digest(format!("{}:{owner}", principal.subject))
        ),
        digest: content_digest(
            &format!(
                "{generation}:{digest}{}",
                target
                    .as_ref()
                    .map_or_else(String::new, |target| format!(":v2:{target}"))
            ),
            xml,
        ),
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
    let dispatch = TARGET.scope(
        target,
        INTENT.scope(
            (intent, mode),
            dispatch_ows(
                state,
                client_ip,
                headers,
                None,
                body,
                Some(tastegeo_ogc_common::Service::Wfs),
                None,
            ),
        ),
    );
    let mut response = if let Some(command) = control {
        detached_recovery(command, dispatch, catalog_guard).await
    } else {
        dispatch.await
    };
    response.headers_mut().insert(
        "cache-control",
        axum::http::HeaderValue::from_static("no-store"),
    );
    response
}

fn scoped_recovery_command(
    principal: &Principal,
    headers: &HeaderMap,
    generation: &str,
    owner: &str,
    target: Option<&str>,
) -> Result<tastegeo_datastore_api::EditRecoveryCommand, StatusCode> {
    let mut command = recovery_command(principal, headers, generation, owner)?;
    if let (Some(target), Ok(map)) = (
        target,
        std::env::var("TASTEGEO_EDIT_RECOVERY_SET_SHA256_BY_TARGET"),
    ) {
        let map = serde_json::from_str::<std::collections::BTreeMap<String, String>>(&map)
            .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
        command.trusted_set_digest = map.get(target).cloned().unwrap_or_default();
    }
    Ok(command)
}

fn request_identity(
    headers: &HeaderMap,
    target: Option<&str>,
    body: &[u8],
    limit: usize,
) -> Result<(String, String, String, u8), Box<Response>> {
    let hex = |name: &str| {
        headers
            .get(name)
            .and_then(|s| s.to_str().ok())
            .filter(|s| s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit()))
    };
    let (Some(owner), Some(digest)) = (hex("x-tastegeo-edit-owner"), hex("x-tastegeo-edit-digest"))
    else {
        return Err(StatusCode::BAD_REQUEST.into_response().into());
    };
    let Some(mode) = edit_mode(headers) else {
        return Err(StatusCode::BAD_REQUEST.into_response().into());
    };
    // The existing receipt format stores the WFS2 result. Legacy OGC transactions use
    // their direct endpoints until a versioned receipt contract is available.
    if let Some(response) = legacy_edit_rejection(mode, body, limit) {
        return Err(response.into());
    }
    // Kept in operator configuration outside the restored database backup.
    let Some(generation) = configured_generation(target) else {
        return Err(StatusCode::SERVICE_UNAVAILABLE.into_response().into());
    };
    if uuid::Uuid::parse_str(&generation).is_err() || generation.len() != 36 {
        return Err(StatusCode::SERVICE_UNAVAILABLE.into_response().into());
    }
    if mode < 2
        && headers
            .get("x-tastegeo-edit-generation")
            .and_then(|s| s.to_str().ok())
            != Some(generation.as_str())
    {
        return Err((StatusCode::CONFLICT, "EDIT_GENERATION_MISMATCH")
            .into_response()
            .into());
    }
    Ok((owner.to_owned(), digest.to_owned(), generation, mode))
}

// v1 UUIDs remain byte-for-byte compatible. v2 makes the target part of the public
// key namespace, so retargeting is a different explicit key, never an implicit retry.
fn parse_key(key: &str) -> Option<(Option<String>, &str)> {
    let (target, id) = if let Some(rest) = key.strip_prefix("v2.") {
        let (target, id) = rest.split_once('.')?;
        if target.len() != 64
            || !target
                .bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        {
            return None;
        }
        (Some(target.to_owned()), id)
    } else {
        (None, key)
    };
    (id.len() == 36 && uuid::Uuid::parse_str(id).is_ok()).then_some((target, id))
}

pub(super) fn configured_generation(target: Option<&str>) -> Option<String> {
    if let (Some(target), Ok(map)) = (target, std::env::var("TASTEGEO_EDIT_RECOVERY_GENERATIONS")) {
        let map: std::collections::BTreeMap<String, String> = serde_json::from_str(&map).ok()?;
        return map
            .get(target)
            .filter(|value| value.len() == 36 && uuid::Uuid::parse_str(value).is_ok())
            .cloned();
    }
    std::env::var("TASTEGEO_EDIT_RECOVERY_GENERATION").ok()
}

fn legacy_edit_rejection(mode: u8, body: &[u8], limit: usize) -> Option<Response> {
    (mode < 2 && is_legacy_edit(body, limit)).then(|| {
        (
            StatusCode::BAD_REQUEST,
            "RECOVERABLE_WFS_REQUIRES_VERSION_2",
        )
            .into_response()
    })
}

fn is_legacy_edit(body: &[u8], limit: usize) -> bool {
    tastegeo_wfs::request_context_from_xml("edit-version".to_owned(), body, limit)
        .is_ok_and(|context| context.version.is_some_and(|v| v.major == 1))
}

fn edit_mode(headers: &HeaderMap) -> Option<u8> {
    match headers
        .get("x-tastegeo-edit-mode")
        .and_then(|value| value.to_str().ok())
    {
        Some("lookup") => Some(1),
        Some("generation") => Some(2),
        Some("recovery") => Some(3),
        Some("execute") => Some(0),
        _ => None,
    }
}

// Keep the lease through COMMIT even when the caller drops its join handle.
async fn detached_recovery(
    command: tastegeo_datastore_api::EditRecoveryCommand,
    dispatch: impl std::future::Future<Output = Response> + Send + 'static,
    lease: Option<tokio::sync::OwnedMutexGuard<()>>,
) -> Response {
    match tokio::spawn(async move {
        let _lease = lease;
        CONTROL.scope(command, dispatch).await
    })
    .await
    {
        Ok(response) => response,
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}

pub(super) async fn lookup(
    store: &dyn VectorStore,
    context: &QueryContext,
    intent: &EditIntent,
    targets: &[String],
    limit: usize,
    generation_only: bool,
) -> OwsServiceResponse {
    let mut status = StatusCode::SERVICE_UNAVAILABLE;
    let mut body = Vec::new();
    // Resolve the same explicit target set for capability checks and the read
    // transaction. Unrelated published backends must not make a targeted lookup
    // ambiguous; mixed targets still fail closed in the router.
    if store
        .transaction_capabilities(targets)
        .is_ok_and(|caps| caps.supports(tastegeo_datastore_api::Capability::Transactions))
        && let Ok(mut tx) = store
            .begin_for_types(context, TransactionMode::ReadOnly, targets)
            .await
    {
        let validated = tx.edit_generation(&intent.generation).await.is_ok();
        let receipt = if validated && !generation_only {
            tx.edit_receipt(&intent.key).await
        } else {
            Err(tastegeo_datastore_api::StoreError::TransactionFailed)
        };
        if tx.rollback().await.is_ok() {
            if validated && generation_only {
                return OwsServiceResponse {
                    status: StatusCode::OK,
                    content_type: "application/json",
                    body: serde_json::to_vec(&serde_json::json!({"generation": intent.generation}))
                        .unwrap_or_default(),
                    stream: None,
                    cancellation: None,
                };
            }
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

pub(super) async fn recovery(
    store: &dyn VectorStore,
    context: &QueryContext,
    targets: &[String],
) -> OwsServiceResponse {
    let command = CONTROL.with(Clone::clone);
    let mut status = StatusCode::SERVICE_UNAVAILABLE;
    let mut body = Vec::new();
    let mode = if command.action == "status" {
        TransactionMode::ReadOnly
    } else {
        TransactionMode::ReadWrite
    };
    let opened = if context.edit_target_bound {
        store.begin_recovery_for_types(context, mode, targets).await
    } else {
        store.begin_recovery(context, mode).await
    };
    if let Ok(mut tx) = opened {
        match tx.edit_recovery(&command).await {
            Ok(state) => {
                let matched = state.generation == command.external_generation;
                let serialized = serde_json::json!({"generation":state.generation,"phase":state.phase,"revision":state.revision,"externalMatches":matched,"manifestText":state.manifest.clone(),"manifest":state.manifest.and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok()),"manifestDigest":state.manifest_digest,"observedManifest":state.observed_manifest.and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok()),"check":state.check,"recoverySet":state.recovery_set.as_ref().and_then(|s|serde_json::from_str::<serde_json::Value>(s).ok()),"restoreConfirmed":state.restore_confirmed,"setTrusted":state.recovery_set.as_ref().is_some_and(|s|format!("{:x}",Sha256::digest(s.as_bytes()))==command.trusted_set_digest),"setAnchorConfigured":!command.trusted_set_digest.is_empty()});
                let finished = if command.action == "status" {
                    tx.rollback().await
                } else {
                    tx.commit().await
                };
                if finished.is_ok() {
                    status = StatusCode::OK;
                    body = serde_json::to_vec(&serialized).unwrap_or_default();
                }
            }
            Err(error) => {
                let _ = tx.rollback().await;
                if matches!(error, tastegeo_datastore_api::StoreError::InvalidQuery) {
                    status = StatusCode::CONFLICT;
                }
                body = serde_json::to_vec(&serde_json::json!({"code":"RECOVERY_CHECK_UNAVAILABLE","message":"Recovery check failed; keep writes closed. Check target registration, limits, schema and database privileges; refresh status before retry."})).unwrap_or_default();
            }
        }
    }
    OwsServiceResponse {
        status,
        content_type: "application/json",
        body,
        stream: None,
        cancellation: None,
    }
}

fn recovery_command(
    principal: &tastegeo_security::Principal,
    headers: &HeaderMap,
    generation: &str,
    owner: &str,
) -> Result<tastegeo_datastore_api::EditRecoveryCommand, StatusCode> {
    if !principal.roles.contains("administrator") {
        return Err(StatusCode::FORBIDDEN);
    }
    let get = |name| {
        headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_owned()
    };
    let action = get("x-tastegeo-recovery-action");
    let revision = get("x-tastegeo-recovery-revision");
    let next_generation = get("x-tastegeo-recovery-generation");
    if !matches!(
        action.as_str(),
        "status" | "begin" | "capture" | "confirm_restore" | "rotate" | "verify" | "resume"
    ) || (action != "status" && uuid::Uuid::parse_str(&revision).is_err())
        || (action == "rotate"
            && (next_generation.len() != 36
                || uuid::Uuid::parse_str(&next_generation).is_err()
                || next_generation.to_ascii_lowercase() != next_generation))
    {
        return Err(StatusCode::BAD_REQUEST);
    }

    Ok(tastegeo_datastore_api::EditRecoveryCommand {
        action,
        revision,
        next_revision: uuid::Uuid::new_v4().to_string(),
        generation: next_generation,
        actor: format!(
            "{:x}",
            Sha256::digest(format!("{}:{owner}", principal.subject))
        ),
        external_generation: generation.to_owned(),
        expected_manifest: get("x-tastegeo-recovery-manifest"),
        recovery_set: crate::recovery_set::decode(headers)?,
        trusted_set_digest: std::env::var("TASTEGEO_EDIT_RECOVERY_SET_SHA256").unwrap_or_default(),
        observed_backup_digest: get("x-tastegeo-recovery-backup"),
        restore_completed: get("x-tastegeo-recovery-restored") == "yes",
        catalog: "{}".into(),
        required_targets: Vec::new(),
        catalog_error: Some("CATALOG_UNAVAILABLE".into()),
    })
}

#[cfg(test)]
mod tests {
    mod targeted_lookup;

    use super::content_digest;
    #[test]
    fn versioned_keys_are_explicit_and_legacy_keys_are_unchanged() {
        let id = "11111111-1111-4111-8111-111111111111";
        assert_eq!(super::parse_key(id), Some((None, id)));
        let target = "a".repeat(64);
        assert_eq!(
            super::parse_key(&format!("v2.{target}.{id}")),
            Some((Some(target), id))
        );
        for key in [
            format!("v3.{}.{id}", "a".repeat(64)),
            format!("v2.a.{id}"),
            format!("v2.{}.bad", "a".repeat(64)),
            format!("v2.{}.{id}", "G".repeat(64)),
        ] {
            assert!(super::parse_key(&key).is_none());
        }
    }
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
    #[test]
    fn recovery_control_requires_native_administrator_and_valid_cas_input() {
        use super::*;
        let mut headers = HeaderMap::new();
        headers.insert("x-tastegeo-recovery-action", "status".parse().unwrap());
        let mut principal = tastegeo_security::Principal::authenticated(
            "operator",
            std::collections::BTreeSet::default(),
        );
        assert_eq!(
            recovery_command(&principal, &headers, "generation", "owner").unwrap_err(),
            StatusCode::FORBIDDEN
        );
        principal.roles.insert("administrator".into());
        assert_eq!(
            recovery_command(&principal, &headers, "generation", "owner")
                .unwrap()
                .action,
            "status"
        );
        headers.insert("x-tastegeo-recovery-action", "rotate".parse().unwrap());
        assert_eq!(
            recovery_command(&principal, &headers, "generation", "owner").unwrap_err(),
            StatusCode::BAD_REQUEST
        );
        headers.insert(
            "x-tastegeo-recovery-revision",
            "11111111-1111-4111-8111-111111111111".parse().unwrap(),
        );
        headers.insert(
            "x-tastegeo-recovery-generation",
            "22222222-2222-4222-8222-222222222222".parse().unwrap(),
        );
        let c = recovery_command(&principal, &headers, "generation", "owner").unwrap();
        assert_eq!(c.generation, "22222222-2222-4222-8222-222222222222");
        assert_eq!(c.actor.len(), 64);
    }
}
