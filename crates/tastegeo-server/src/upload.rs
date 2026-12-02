//! Uploading data files over REST, as `GeoServer` does:
//!
//! - `PUT /rest/workspaces/{ws}/datastores/{store}/file.shp` — a zip holding one or more shapefiles,
//! - `PUT /rest/workspaces/{ws}/datastores/{store}/file.gpkg` — a `GeoPackage`,
//! - `PUT /rest/workspaces/{ws}/datastores/{store}/file.parquet` — a `GeoParquet` file, kept as a
//!   `GeoPackage`,
//! - `PUT /rest/workspaces/{ws}/coveragestores/{store}/file.geotiff` — a `GeoTIFF`.
//!
//! The file is written under the data directory (`data/{ws}/{store}/`), checked by opening it,
//! then the store is created and — unless `configure=none` — every feature type (or the coverage)
//! is published with a layer. A store that already exists is refused (409); nothing is left
//! behind when a step fails.

// Handlers answer early with a ready response, as the rest of the server does.
#![allow(clippy::result_large_err)]

use std::io::Read as _;

use axum::extract::{Path as AxumPath, RawQuery, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};

use super::{
    Action, AppState, StoreMutationError, apply_catalog_mutation,
    authorize_rest_workspace_collection, emit_rest_success, rest_denial,
};

/// Most entries a shapefile zip may hold.
const MAX_ENTRIES: usize = 256;
/// Shapefile parts kept from a zip; anything else is skipped.
const SHAPEFILE_PARTS: &[&str] = &["shp", "shx", "dbf", "prj", "cpg"];

fn bad(message: &str) -> Response {
    (StatusCode::BAD_REQUEST, message.to_owned()).into_response()
}

/// A store or file name kept as typed: letters, digits, `_`, `-`, `.` — no paths.
fn safe_name(name: &str) -> bool {
    let mut characters = name.chars();
    !name.is_empty()
        && name.len() <= 160
        && characters
            .next()
            .is_some_and(|character| character.is_ascii_alphanumeric() || character == '_')
        && characters.all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '_' | '-' | '.')
        })
        && !name.contains("..")
}

/// The entries of a zip (stored or deflated), read through its central directory. Folder parts of
/// names are dropped; the total size is bounded by `limit`.
fn unzip(bytes: &[u8], limit: usize) -> Result<Vec<(String, Vec<u8>)>, &'static str> {
    let word = |at: usize| -> Option<u16> {
        Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
    };
    let long = |at: usize| -> Option<u32> {
        Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
    };
    let size = |value: u32| usize::try_from(value).ok();
    // The end-of-central-directory record is in the last 64 KiB + 22 bytes.
    let from = bytes.len().saturating_sub(65_557);
    let end = (from..bytes.len().saturating_sub(21))
        .rev()
        .find(|at| long(*at) == Some(0x0605_4b50))
        .ok_or("the file is not a zip")?;
    let count = usize::from(word(end + 10).ok_or("the zip is damaged")?);
    if count > MAX_ENTRIES {
        return Err("the zip holds too many files");
    }
    let mut at = long(end + 16).and_then(size).ok_or("the zip is damaged")?;
    let mut entries = Vec::with_capacity(count);
    let mut total = 0_usize;
    for _ in 0..count {
        if long(at) != Some(0x0201_4b50) {
            return Err("the zip is damaged");
        }
        let flags = word(at + 8).ok_or("the zip is damaged")?;
        let method = word(at + 10).ok_or("the zip is damaged")?;
        let packed = long(at + 20).and_then(size).ok_or("the zip is damaged")?;
        let plain = long(at + 24).and_then(size).ok_or("the zip is damaged")?;
        let (name_length, extra, comment) = (
            usize::from(word(at + 28).ok_or("the zip is damaged")?),
            usize::from(word(at + 30).ok_or("the zip is damaged")?),
            usize::from(word(at + 32).ok_or("the zip is damaged")?),
        );
        let local = long(at + 42).and_then(size).ok_or("the zip is damaged")?;
        let name = String::from_utf8_lossy(
            bytes
                .get(at + 46..at + 46 + name_length)
                .ok_or("the zip is damaged")?,
        )
        .into_owned();
        at += 46 + name_length + extra + comment;
        if name.ends_with('/') {
            continue;
        }
        if flags & 1 != 0 {
            return Err("encrypted zips are not accepted");
        }
        total = total.saturating_add(plain);
        if total > limit {
            return Err("the zip is larger than this server accepts");
        }
        if long(local) != Some(0x0403_4b50) {
            return Err("the zip is damaged");
        }
        let start = local
            + 30
            + usize::from(word(local + 26).ok_or("the zip is damaged")?)
            + usize::from(word(local + 28).ok_or("the zip is damaged")?);
        let data = bytes
            .get(start..start + packed)
            .ok_or("the zip is damaged")?;
        let content = match method {
            0 => data.to_vec(),
            8 => {
                let mut out = Vec::with_capacity(plain.min(limit));
                flate2::read::DeflateDecoder::new(data)
                    .take(u64::try_from(plain).unwrap_or(u64::MAX).saturating_add(1))
                    .read_to_end(&mut out)
                    .map_err(|_| "the zip is damaged")?;
                out
            }
            _ => return Err("the zip uses a compression this server does not read"),
        };
        if content.len() != plain {
            return Err("the zip is damaged");
        }
        let base = name
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or_default()
            .to_owned();
        entries.push((base, content));
    }
    Ok(entries)
}

/// Whether `configure=none` asks to create only the store.
fn store_only(raw: Option<&str>) -> bool {
    form_urlencoded::parse(raw.unwrap_or_default().as_bytes()).any(|(key, value)| {
        key.eq_ignore_ascii_case("configure") && value.eq_ignore_ascii_case("none")
    })
}

/// Where uploads of a store go; it must not hold files already.
fn target_directory(
    state: &AppState,
    workspace: &str,
    store: &str,
) -> Result<std::path::PathBuf, Response> {
    let Some(root) = state.data_dir_root.as_deref() else {
        return Err((StatusCode::SERVICE_UNAVAILABLE, "no data directory").into_response());
    };
    let directory = root.join("data").join(workspace).join(store);
    if directory
        .read_dir()
        .is_ok_and(|mut entries| entries.next().is_some())
    {
        return Err((StatusCode::CONFLICT, "files for this store already exist").into_response());
    }
    std::fs::create_dir_all(&directory).map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "the directory could not be made",
        )
            .into_response()
    })?;
    Ok(directory)
}

fn created(store: &str, published: &[String], key: &str) -> Response {
    (
        StatusCode::CREATED,
        [(axum::http::header::CONTENT_TYPE, "application/json")],
        serde_json::json!({ "store": store, key: published }).to_string(),
    )
        .into_response()
}

/// The feature types a written vector file offers, with their CRS (EPSG:4326 when unknown).
async fn vector_types(
    source: &std::path::Path,
    directory: &std::path::Path,
) -> Result<Vec<(String, String)>, &'static str> {
    use tastegeo_datastore_api::VectorStore as _;
    let context = tastegeo_datastore_api::QueryContext::new("upload", 1);
    let crs = |crs: Option<tastegeo_crs::CrsId>| {
        crs.map_or_else(|| "EPSG:4326".to_owned(), tastegeo_crs::CrsId::canonical)
    };
    let is_gpkg = source
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("gpkg"));
    if is_gpkg {
        let store = tastegeo_store_geopackage::GeoPackageStore::open(source)
            .map_err(|_| "the GeoPackage could not be opened")?;
        let types = store
            .feature_types(&context)
            .await
            .map_err(|_| "the GeoPackage has no readable tables")?;
        return Ok(types
            .into_iter()
            .map(|schema| (schema.name.clone(), crs(schema.crs)))
            .collect());
    }
    let mut out = Vec::new();
    for entry in std::fs::read_dir(directory)
        .map_err(|_| "the files could not be read")?
        .flatten()
    {
        let path = entry.path();
        if !path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("shp"))
        {
            continue;
        }
        let store = tastegeo_store_shapefile::ShapefileStore::open_within(directory, &path)
            .map_err(|_| "a shapefile could not be opened (its .dbf and .shx are needed)")?;
        for schema in store
            .feature_types(&context)
            .await
            .map_err(|_| "a shapefile could not be read")?
        {
            out.push((schema.name.clone(), crs(schema.crs)));
        }
    }
    Ok(out)
}

/// `PUT …/datastores/{store}/file.shp` (zip), `file.gpkg` and `file.parquet`.
#[allow(
    clippy::too_many_lines,
    reason = "write, check, publish and clean up read together"
)]
pub(crate) async fn upload_data_store_file(
    State(state): State<AppState>,
    AxumPath((workspace, store, file)): AxumPath<(String, String, String)>,
    RawQuery(raw): RawQuery,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    let principal = match authorize_rest_workspace_collection(
        &state,
        &headers,
        Action::Write,
        &workspace,
        "datastores",
    ) {
        Ok(principal) => principal,
        Err(denial) => return rest_denial(&state, &headers, Action::Write, denial),
    };
    let Some(runtime) = state.rest_catalog.clone() else {
        return (StatusCode::SERVICE_UNAVAILABLE, "catalog unavailable").into_response();
    };
    let kind = file.to_ascii_lowercase();
    if !matches!(
        kind.as_str(),
        "file.shp" | "file.gpkg" | "file.geopkg" | "file.parquet" | "file.geoparquet"
    ) {
        return StatusCode::NOT_FOUND.into_response();
    }
    if !safe_name(&store) || !safe_name(&workspace) {
        return bad("the store name uses letters, digits, _, - and . only");
    }
    if body.is_empty() {
        return bad("the file is empty");
    }
    if let Some((_, catalog)) = runtime.catalog_snapshot() {
        if !catalog.workspaces.contains_key(&workspace) {
            return StatusCode::NOT_FOUND.into_response();
        }
        if catalog.stores.contains_key(&format!("{workspace}:{store}")) {
            return (StatusCode::CONFLICT, "the store already exists").into_response();
        }
    }
    let body = if kind.ends_with("parquet") {
        let (table, limit) = (store.clone(), state.limits.max_upload_bytes);
        let converted = tokio::task::spawn_blocking(move || {
            tastegeo_wfs::geoparquet_to_geopackage(body, &table, limit)
        });
        match converted.await {
            Ok(Ok(package)) => package.into(),
            Ok(Err(message)) => return bad(&message),
            Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        }
    } else {
        body
    };
    let directory = match target_directory(&state, &workspace, &store) {
        Ok(directory) => directory,
        Err(response) => return response,
    };
    let cleanup = || {
        let _ = std::fs::remove_dir_all(&directory);
    };
    let source = if kind == "file.shp" {
        let entries = match unzip(&body, state.limits.max_upload_bytes) {
            Ok(entries) => entries,
            Err(message) => {
                cleanup();
                return bad(message);
            }
        };
        let mut shapefiles = Vec::new();
        for (name, content) in entries {
            let extension = name
                .rsplit('.')
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase();
            if !SHAPEFILE_PARTS.contains(&extension.as_str()) {
                continue;
            }
            if !safe_name(&name) {
                cleanup();
                return bad(
                    "a file name in the zip uses characters other than letters, digits, _, - and .",
                );
            }
            if extension == "shp" {
                shapefiles.push(directory.join(&name));
            }
            if std::fs::write(directory.join(&name), content).is_err() {
                cleanup();
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "the files could not be written",
                )
                    .into_response();
            }
        }
        match shapefiles.as_slice() {
            [] => {
                cleanup();
                return bad("the zip holds no .shp file");
            }
            [single] => single.clone(),
            _ => directory.clone(),
        }
    } else {
        let path = directory.join(format!("{store}.gpkg"));
        if std::fs::write(&path, &body).is_err() {
            cleanup();
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                "the file could not be written",
            )
                .into_response();
        }
        path
    };
    let types = match vector_types(&source, &directory).await {
        Ok(types) if !types.is_empty() => types,
        Ok(_) => {
            cleanup();
            return bad("the file holds no feature types");
        }
        Err(message) => {
            cleanup();
            return bad(message);
        }
    };
    let Ok(root) = source.canonicalize() else {
        cleanup();
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            "the file could not be found again",
        )
            .into_response();
    };
    let publish = !store_only(raw.as_deref());
    let result = apply_catalog_mutation(&state, &runtime, |staged| {
        let mut generation = staged.create_file_data_store(
            &workspace,
            &store,
            root.to_string_lossy().into_owned(),
        )?;
        if publish {
            for (name, srs) in &types {
                generation = staged
                    .create_feature_type(&workspace, &store, name, name.clone(), srs.clone(), None)
                    .map_err(|_| StoreMutationError::Invalid)?;
            }
        }
        Ok::<u64, StoreMutationError>(generation)
    })
    .await;
    match result {
        Ok(_) => {
            emit_rest_success(
                &state,
                &headers,
                &principal,
                Action::Write,
                "datastore-file-uploaded",
            );
            let published = if publish {
                types.into_iter().map(|(name, _)| name).collect::<Vec<_>>()
            } else {
                Vec::new()
            };
            created(&store, &published, "featureTypes")
        }
        Err(error) => {
            cleanup();
            match error {
                StoreMutationError::WorkspaceNotFound => StatusCode::NOT_FOUND.into_response(),
                StoreMutationError::Conflict => {
                    (StatusCode::CONFLICT, "the store or a layer already exists").into_response()
                }
                StoreMutationError::Unavailable => StatusCode::SERVICE_UNAVAILABLE.into_response(),
                _ => bad("the store or its feature types could not be published"),
            }
        }
    }
}

/// `PUT …/coveragestores/{store}/file.geotiff`.
#[allow(
    clippy::too_many_lines,
    reason = "write, check, publish and clean up read together"
)]
pub(crate) async fn upload_coverage_store_file(
    State(state): State<AppState>,
    AxumPath((workspace, store, file)): AxumPath<(String, String, String)>,
    RawQuery(raw): RawQuery,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    use tastegeo_datastore_api::RasterStore as _;
    let principal = match authorize_rest_workspace_collection(
        &state,
        &headers,
        Action::Write,
        &workspace,
        "coveragestores",
    ) {
        Ok(principal) => principal,
        Err(denial) => return rest_denial(&state, &headers, Action::Write, denial),
    };
    let Some(runtime) = state.rest_catalog.clone() else {
        return (StatusCode::SERVICE_UNAVAILABLE, "catalog unavailable").into_response();
    };
    if !matches!(
        file.to_ascii_lowercase().as_str(),
        "file.geotiff" | "file.tif" | "file.tiff"
    ) {
        return StatusCode::NOT_FOUND.into_response();
    }
    if !safe_name(&store) || !safe_name(&workspace) {
        return bad("the store name uses letters, digits, _, - and . only");
    }
    if body.is_empty() {
        return bad("the file is empty");
    }
    if let Some((_, catalog)) = runtime.catalog_snapshot() {
        if !catalog.workspaces.contains_key(&workspace) {
            return StatusCode::NOT_FOUND.into_response();
        }
        if catalog.stores.contains_key(&format!("{workspace}:{store}")) {
            return (StatusCode::CONFLICT, "the store already exists").into_response();
        }
    }
    let directory = match target_directory(&state, &workspace, &store) {
        Ok(directory) => directory,
        Err(response) => return response,
    };
    let cleanup = || {
        let _ = std::fs::remove_dir_all(&directory);
    };
    let path = directory.join(format!("{store}.tif"));
    if std::fs::write(&path, &body).is_err() {
        cleanup();
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            "the file could not be written",
        )
            .into_response();
    }
    let opened = tastegeo_store_geotiff::open_raster_file(
        &path,
        store.clone(),
        state.limits.max_upload_bytes,
        None,
    );
    let context = tastegeo_datastore_api::QueryContext::new("upload", 1);
    let schema = match opened {
        Ok(raster) => raster.coverage_schema(&context, &store).await.ok(),
        Err(_) => None,
    };
    let Some(schema) = schema else {
        cleanup();
        return bad("the file is not a georeferenced GeoTIFF");
    };
    let srs = schema.crs.canonical();
    let Ok(source) = path.canonicalize() else {
        cleanup();
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            "the file could not be found again",
        )
            .into_response();
    };
    let publish = !store_only(raw.as_deref());
    let result = apply_catalog_mutation(&state, &runtime, |staged| {
        let mut generation = staged.create_coverage_store(
            &workspace,
            &store,
            source.to_string_lossy().into_owned(),
        )?;
        if publish {
            generation = staged
                .create_coverage(&workspace, &store, &store, store.clone(), srs.clone())
                .map_err(|_| StoreMutationError::Invalid)?;
        }
        Ok::<u64, StoreMutationError>(generation)
    })
    .await;
    match result {
        Ok(_) => {
            emit_rest_success(
                &state,
                &headers,
                &principal,
                Action::Write,
                "coveragestore-file-uploaded",
            );
            created(
                &store,
                &if publish {
                    vec![store.clone()]
                } else {
                    Vec::new()
                },
                "coverages",
            )
        }
        Err(error) => {
            cleanup();
            match error {
                StoreMutationError::Conflict => {
                    (StatusCode::CONFLICT, "the store or a layer already exists").into_response()
                }
                StoreMutationError::Unavailable => StatusCode::SERVICE_UNAVAILABLE.into_response(),
                _ => bad("the store or its coverage could not be published"),
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
        // Stored entries, with a central directory, as zip tools write them.
        let (mut out, mut central) = (Vec::new(), Vec::new());
        for (name, data) in files {
            let offset = u32::try_from(out.len()).unwrap();
            let crc = crc32fast::hash(data);
            let size = u32::try_from(data.len()).unwrap();
            let name_length = u16::try_from(name.len()).unwrap();
            out.extend_from_slice(&0x0403_4b50_u32.to_le_bytes());
            out.extend_from_slice(&[20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&size.to_le_bytes());
            out.extend_from_slice(&size.to_le_bytes());
            out.extend_from_slice(&name_length.to_le_bytes());
            out.extend_from_slice(&0_u16.to_le_bytes());
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(data);
            central.extend_from_slice(&0x0201_4b50_u32.to_le_bytes());
            central.extend_from_slice(&[20, 0, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            central.extend_from_slice(&crc.to_le_bytes());
            central.extend_from_slice(&size.to_le_bytes());
            central.extend_from_slice(&size.to_le_bytes());
            central.extend_from_slice(&name_length.to_le_bytes());
            central.extend_from_slice(&[0; 12]);
            central.extend_from_slice(&offset.to_le_bytes());
            central.extend_from_slice(name.as_bytes());
        }
        let (start, length) = (
            u32::try_from(out.len()).unwrap(),
            u32::try_from(central.len()).unwrap(),
        );
        let count = u16::try_from(files.len()).unwrap();
        out.append(&mut central);
        out.extend_from_slice(&0x0605_4b50_u32.to_le_bytes());
        out.extend_from_slice(&[0; 4]);
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&length.to_le_bytes());
        out.extend_from_slice(&start.to_le_bytes());
        out.extend_from_slice(&0_u16.to_le_bytes());
        out
    }

    #[test]
    fn reads_zip_entries_without_their_folders() {
        let bytes = zip(&[
            ("data/roads.shp", b"shp"),
            ("data/", b""),
            ("roads.dbf", b"dbf"),
        ]);
        let entries = unzip(&bytes, 1024).unwrap();
        assert_eq!(
            entries,
            [
                ("roads.shp".to_owned(), b"shp".to_vec()),
                ("roads.dbf".to_owned(), b"dbf".to_vec())
            ]
        );
        assert_eq!(
            unzip(&bytes, 4),
            Err("the zip is larger than this server accepts")
        );
        assert_eq!(
            unzip(b"not a zip at all, just text", 1024),
            Err("the file is not a zip")
        );
    }

    #[test]
    fn accepts_plain_names_only() {
        assert!(safe_name("roads_2026.shp") && safe_name("pg"));
        for name in ["", "../x", "a/b", "도로", ".hidden", "a..b"] {
            assert!(!safe_name(name), "{name}");
        }
        assert!(store_only(Some("configure=none")));
        assert!(!store_only(Some("configure=all")) && !store_only(None));
    }
}
