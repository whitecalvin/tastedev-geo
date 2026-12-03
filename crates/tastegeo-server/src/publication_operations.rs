//! Account-scoped publication receipts committed atomically with the durable catalog.
use super::*;

const MAX_RECEIPTS: usize = 4096;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublicationReceipt {
    scope: String,
    digest: String,
    status: u16,
    revision: u64,
    resource_kind: String,
    resource_key: String,
    result_fingerprint: String,
}

tokio::task_local! { static COMMIT: (String, PublicationReceipt); }

pub(super) fn attach_receipt(state: &mut DurableRestState) -> Result<(), DurableRestStateError> {
    if let Ok((key, mut receipt)) = COMMIT.try_with(Clone::clone) {
        if state.publication_operations.len() >= MAX_RECEIPTS {
            return Err(DurableRestStateError::TooLarge);
        }
        receipt.revision = state.revision;
        receipt.result_fingerprint = match receipt.resource_kind.as_str() {
            "datastore" => state
                .catalog
                .stores
                .get(&receipt.resource_key)
                .map(|value| {
                    format!(
                        "\"{:x}\"",
                        Sha256::digest(serde_json::to_vec(value).unwrap_or_default())
                    )
                }),
            "featuretype" | "apply" => state
                .catalog
                .layers
                .get(&receipt.resource_key)
                .map(layer_etag),
            "workspace" => state
                .catalog
                .workspaces
                .get(&receipt.resource_key)
                .map(|value| {
                    format!(
                        "{:x}",
                        Sha256::digest(serde_json::to_vec(value).unwrap_or_default())
                    )
                }),
            "style" => state
                .catalog
                .styles
                .get(&receipt.resource_key)
                .map(|value| format!("{:x}", Sha256::digest(value.source.as_bytes()))),
            _ => None,
        }
        .ok_or(DurableRestStateError::InvalidDocument)?;
        state.publication_operations.insert(key, receipt);
    }
    Ok(())
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Config {
    workspace: String,
    store: String,
    layer: String,
    schema: String,
    table: String,
    geometry: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Operation {
    step: String,
    config: Config,
    etag: Option<String>,
}

fn identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 63
        && value.chars().enumerate().all(|(index, character)| {
            character == '_'
                || character.is_alphabetic()
                || (index > 0 && character.is_alphanumeric())
        })
}

fn valid(operation: &Operation) -> bool {
    let c = &operation.config;
    [&c.workspace, &c.store, &c.layer, &c.schema, &c.table]
        .into_iter()
        .all(|name| identifier(name))
        && ["point", "line", "polygon"].contains(&c.geometry.as_str())
        && ["workspace", "datastore", "featuretype", "style", "apply"]
            .contains(&operation.step.as_str())
}

fn scope(principal: &Principal, headers: &HeaderMap) -> Option<String> {
    let owner = headers.get("x-tastegeo-publication-owner")?.to_str().ok()?;
    if owner.len() != 64 || !owner.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!(
        "{:x}",
        Sha256::digest(format!("{}:{owner}", principal.subject))
    ))
}

fn reply(receipt: &PublicationReceipt, replayed: bool, lookup: bool) -> Response {
    let status = if lookup {
        StatusCode::OK
    } else {
        StatusCode::from_u16(receipt.status).unwrap_or(StatusCode::OK)
    };
    (status, [("cache-control", "no-store")], axum::Json(serde_json::json!({ "status": receipt.status, "revision": receipt.revision, "replayed": replayed, "resultFingerprint": receipt.result_fingerprint }))).into_response()
}

pub(super) async fn get_receipt(
    State(state): State<AppState>,
    axum::extract::Path(key): axum::extract::Path<String>,
    headers: HeaderMap,
) -> Response {
    let principal = rest_principal!(
        &state,
        &headers,
        Action::Read,
        authorize_rest(&state, &headers, Action::Read)
    );
    let Some(scope) = scope(&principal, &headers) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some(store) = state
        .rest_catalog
        .as_ref()
        .and_then(|runtime| runtime.durable_store())
    else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let _guard = state.catalog_mutation_gate.lock().await;
    let document = match readable_document(store) {
        Ok(Some(document)) => document,
        Ok(None) => return StatusCode::NOT_FOUND.into_response(),
        Err(()) => return unavailable(),
    };
    let Some(receipt) = document
        .publication_operations
        .get(&key)
        .filter(|r| r.scope == scope)
    else {
        return StatusCode::NOT_FOUND.into_response();
    };
    reply(receipt, true, true)
}

// Only a validated, active primary proves absence. A read error, fallback-only
// state, or a committed document not yet installed must never permit a retry.
fn readable_document(store: &DurableRestStateStore) -> Result<Option<DurableRestState>, ()> {
    let document = store.load().map_err(|_| ())?;
    match &document {
        Some(document) if document.revision > store.seen_revision() => return Err(()),
        None if store.backup_path().try_exists().map_err(|_| ())? => return Err(()),
        _ => {}
    }
    Ok(document)
}

fn unavailable() -> Response {
    (StatusCode::SERVICE_UNAVAILABLE, [("cache-control", "no-store")], axum::Json(serde_json::json!({
        "code": "PUBLICATION_STATE_UNAVAILABLE",
        "message": "Publication state cannot be confirmed. Preserve the original key, check storage and runtime recovery, then query again."
    }))).into_response()
}

fn mutate(
    runtime: &ReloadableOwsHandler,
    operation: &Operation,
) -> Result<u64, WorkspaceMutationError> {
    let c = &operation.config;
    match operation.step.as_str() {
        "workspace" => runtime.create_workspace(c.workspace.clone()),
        "datastore" => runtime
            .create_data_store(
                &c.workspace,
                &c.store,
                "POSTGIS_URL",
                Some(c.schema.clone()),
            )
            .map_err(|_| WorkspaceMutationError::Conflict),
        "featuretype" => runtime
            .create_feature_type(
                &c.workspace,
                &c.store,
                &c.layer,
                c.table.clone(),
                "EPSG:4326".into(),
                None,
            )
            .map_err(|_| WorkspaceMutationError::Conflict),
        "style" => runtime
            .create_style(&c.workspace, &format!("{}_sample", c.layer), style(c))
            .map_err(|_| WorkspaceMutationError::Conflict),
        "apply" => runtime
            .update_layer(
                &c.workspace,
                &c.layer,
                None,
                Some(&format!("{}_sample", c.layer)),
                Some(true),
            )
            .map_err(|_| WorkspaceMutationError::Conflict),
        _ => Err(WorkspaceMutationError::Invalid),
    }
}

fn style(c: &Config) -> String {
    let symbol = match c.geometry.as_str() {
        "line" => {
            "<LineSymbolizer><Stroke><CssParameter name=\"stroke\">#2563eb</CssParameter><CssParameter name=\"stroke-width\">2</CssParameter></Stroke></LineSymbolizer>"
        }
        "polygon" => {
            "<PolygonSymbolizer><Fill><CssParameter name=\"fill\">#93c5fd</CssParameter></Fill><Stroke><CssParameter name=\"stroke\">#2563eb</CssParameter></Stroke></PolygonSymbolizer>"
        }
        _ => {
            "<PointSymbolizer><Graphic><Mark><WellKnownName>circle</WellKnownName><Fill><CssParameter name=\"fill\">#2563eb</CssParameter></Fill></Mark><Size>10</Size></Graphic></PointSymbolizer>"
        }
    };
    format!(
        "<StyledLayerDescriptor version=\"1.0.0\" xmlns=\"http://www.opengis.net/sld\"><NamedLayer><Name>{}</Name><UserStyle><FeatureTypeStyle><Rule>{symbol}</Rule></FeatureTypeStyle></UserStyle></NamedLayer></StyledLayerDescriptor>",
        c.layer
    )
}

fn make_receipt(scope: String, digest: String, operation: &Operation) -> PublicationReceipt {
    PublicationReceipt {
        scope,
        digest,
        status: if operation.step == "apply" { 200 } else { 201 },
        revision: 0,
        resource_kind: operation.step.clone(),
        resource_key: match operation.step.as_str() {
            "workspace" => operation.config.workspace.clone(),
            "datastore" => format!("{}:{}", operation.config.workspace, operation.config.store),
            "style" => format!(
                "{}:{}_sample",
                operation.config.workspace, operation.config.layer
            ),
            _ => format!("{}:{}", operation.config.workspace, operation.config.layer),
        },
        result_fingerprint: String::new(),
    }
}

pub(super) async fn execute(
    State(state): State<AppState>,
    axum::extract::Path(key): axum::extract::Path<String>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    let Ok(operation) = serde_json::from_slice::<Operation>(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    if body.len() > 8192 || !valid(&operation) || uuid::Uuid::parse_str(&key).is_err() {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let collection = match operation.step.as_str() {
        "datastore" => "datastores",
        "featuretype" => "featuretypes",
        "style" => "styles",
        _ => "layers",
    };
    let principal = rest_principal!(
        &state,
        &headers,
        Action::Write,
        if operation.step == "workspace" {
            authorize_rest(&state, &headers, Action::Write)
        } else {
            authorize_rest_workspace_collection(
                &state,
                &headers,
                Action::Write,
                &operation.config.workspace,
                collection,
            )
        }
    );
    let Some(scope) = scope(&principal, &headers) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let Some(runtime) = &state.rest_catalog else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let Some(store) = runtime.durable_store() else {
        return (StatusCode::SERVICE_UNAVAILABLE, "durable state required").into_response();
    };
    let digest = format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&operation).unwrap_or_default())
    );
    let _guard = state.catalog_mutation_gate.lock().await;
    let Ok(document) = readable_document(store) else {
        return unavailable();
    };
    if let Some(receipt) = document
        .as_ref()
        .and_then(|doc| doc.publication_operations.get(&key))
    {
        if receipt.scope != scope {
            return StatusCode::NOT_FOUND.into_response();
        }
        if receipt.digest != digest {
            return (StatusCode::CONFLICT, "idempotency key content differs").into_response();
        }
        return reply(receipt, true, false);
    }
    if operation.step == "apply" {
        let Some((_, catalog)) = runtime.catalog_snapshot() else {
            return StatusCode::SERVICE_UNAVAILABLE.into_response();
        };
        let Some(layer) = catalog.layers.get(&format!(
            "{}:{}",
            operation.config.workspace, operation.config.layer
        )) else {
            return StatusCode::NOT_FOUND.into_response();
        };
        if operation.etag.as_deref() != Some(layer_etag(layer).as_str()) {
            return StatusCode::PRECONDITION_FAILED.into_response();
        }
    }
    let receipt = make_receipt(scope, digest, &operation);
    let result = COMMIT
        .scope(
            (key.clone(), receipt),
            apply_catalog_mutation_locked(&state, runtime, |staged| mutate(staged, &operation)),
        )
        .await;
    match result {
        Ok(_) => match store
            .load()
            .ok()
            .flatten()
            .and_then(|doc| doc.publication_operations.get(&key).cloned())
        {
            Some(receipt) => reply(&receipt, false, false),
            None => StatusCode::SERVICE_UNAVAILABLE.into_response(),
        },
        Err(WorkspaceMutationError::Conflict) => StatusCode::CONFLICT.into_response(),
        Err(WorkspaceMutationError::Invalid) => StatusCode::BAD_REQUEST.into_response(),
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}
