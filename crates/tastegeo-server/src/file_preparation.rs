//! Explicit preparation of an existing catalogued file, separate from write consent.
use super::*;

pub(super) async fn prepare(
    State(state): State<AppState>,
    axum::extract::Path((workspace, name)): axum::extract::Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    let principal = rest_principal!(
        &state,
        &headers,
        Action::Administer,
        authorize_rest_workspace_collection(
            &state,
            &headers,
            Action::Administer,
            &workspace,
            "datastores"
        )
    );
    // Preparation modifies private file metadata. An explicit current catalogue and
    // recovery generation are mandatory, even for otherwise trusted operators.
    if !headers.contains_key(catalog_preconditions::VERSION) {
        return StatusCode::PRECONDITION_REQUIRED.into_response();
    }
    let Ok(generation) = std::env::var("TASTEGEO_EDIT_RECOVERY_GENERATION") else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    if generation.len() != 36 || uuid::Uuid::parse_str(&generation).is_err() {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    if headers
        .get("x-tastegeo-edit-generation")
        .and_then(|v| v.to_str().ok())
        != Some(generation.as_str())
    {
        return (StatusCode::CONFLICT, "EDIT_GENERATION_MISMATCH").into_response();
    }
    let lease = state.catalog_mutation_gate.clone().lock_owned().await;
    if !catalog_preconditions::matches(&state) {
        return StatusCode::PRECONDITION_FAILED.into_response();
    }
    let Some(runtime) = state.rest_catalog.clone() else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let Some((_, catalog)) = runtime.catalog_snapshot() else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let qualified = format!("{workspace}:{name}");
    let Some(store) = catalog.stores.get(&qualified) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let tastegeo_catalog::StoreEndpoint::File { root } = &store.endpoint else {
        return StatusCode::CONFLICT.into_response();
    };
    if state.cluster.is_some() {
        return (StatusCode::CONFLICT, "files are read-only in a cluster").into_response();
    }
    let path = std::path::PathBuf::from(root);
    if store.kind != tastegeo_catalog::StoreKind::Vector
        || !path.is_file()
        || !path
            .extension()
            .is_some_and(|v| v.eq_ignore_ascii_case("gpkg") || v.eq_ignore_ascii_case("shp"))
        || catalog
            .file_store_options
            .get(&qualified)
            .is_some_and(|v| v.writable)
    {
        return StatusCode::CONFLICT.into_response();
    }
    let options = catalog
        .file_store_options
        .get(&qualified)
        .cloned()
        .unwrap_or_default();
    // The task owns the catalogue lease through SQLite COMMIT and handler refresh.
    // Client cancellation cannot release the gate while preparation is still live.
    match tokio::spawn(async move {
        let _lease = lease;
        let prepared = tokio::task::spawn_blocking(move || {
            prepare_existing_options(&path, &generation, &options)
        })
        .await;
        if !matches!(prepared, Ok(Ok(()))) {
            return (StatusCode::CONFLICT, "FILE_EDIT_PREPARATION_REJECTED").into_response();
        }
        refresh_prepared(&state, &runtime, &workspace, &name, &headers, &principal).await
    })
    .await
    {
        Ok(response) => response,
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}

// Caller retains the catalog lease, including across this handler rebuild.
async fn refresh_prepared(
    state: &AppState,
    runtime: &Arc<ReloadableOwsHandler>,
    workspace: &str,
    name: &str,
    headers: &HeaderMap,
    principal: &RestAuthorization,
) -> Response {
    // Consent remains disabled; failed refresh can be retried without enabling writes.
    match apply_catalog_mutation_locked(state, runtime, |staged| {
        staged.update_file_store_settings_with_writes(
            workspace,
            name,
            name,
            None,
            None,
            None,
            Some(false),
        )
    })
    .await
    {
        Ok(version) => {
            emit_rest_success(
                state,
                headers,
                principal,
                Action::Administer,
                "file-edit-prepared",
            );
            rest_mutation_response(StatusCode::OK, version)
        }
        Err(_) => (
            StatusCode::SERVICE_UNAVAILABLE,
            "FILE_EDIT_PREPARED_REFRESH_REQUIRED",
        )
            .into_response(),
    }
}

#[cfg(test)]
pub(super) fn prepare_existing(
    path: &std::path::Path,
    generation: &str,
) -> Result<(), tastegeo_datastore_api::StoreError> {
    prepare_existing_options(
        path,
        generation,
        &tastegeo_catalog::FileStoreOptions::default(),
    )
}
fn prepare_existing_options(
    path: &std::path::Path,
    generation: &str,
    options: &tastegeo_catalog::FileStoreOptions,
) -> Result<(), tastegeo_datastore_api::StoreError> {
    if path
        .extension()
        .is_some_and(|v| v.eq_ignore_ascii_case("shp"))
    {
        let charset = options
            .charset
            .as_deref()
            .map(tastegeo_store_shapefile::ShapefileEncoding::from_label)
            .transpose()?;
        tastegeo_store_shapefile::EditableShapefileStore::prepare_with_options(
            path.parent()
                .ok_or(tastegeo_datastore_api::StoreError::InvalidSchema)?,
            path,
            generation,
            charset,
            options.timezone.as_deref(),
        )
    } else {
        tastegeo_store_geopackage::EditableGeoPackageStore::prepare(path, generation)
    }
}
