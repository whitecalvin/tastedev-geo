//! Uploading data files over REST, as `GeoServer` does:
//!
//! - `PUT /rest/workspaces/{ws}/datastores/{store}/file.shp` — a zip holding one or more shapefiles,
//! - `PUT /rest/workspaces/{ws}/datastores/{store}/file.gpkg` — a `GeoPackage`,
//! - `PUT /rest/workspaces/{ws}/datastores/{store}/file.parquet` — a `GeoParquet` file, kept as a
//!   `GeoPackage`,
//! - `PUT /rest/workspaces/{ws}/coveragestores/{store}/file.geotiff` — a `GeoTIFF`,
//! - `PUT …/file.arcgrid`, `file.worldimage` — a zip holding one grid or image with its `.prj` and
//!   world file,
//! - `PUT …/file.imagemosaic` — a zip holding the `GeoTIFF` granules of a mosaic, its index
//!   (`.dbf`) and its `*.properties`.
//!
//! The body goes straight to disk under the data directory (`data/{ws}/{store}/`), is checked by
//! opening it, then the store is created and — unless `configure=none` — every feature type (or the
//! coverage) is published with a layer. A store that already exists is refused (409); nothing is
//! left behind when a step fails or the client goes away.

// Handlers answer early with a ready response, as the rest of the server does.
#![allow(clippy::result_large_err)]

use std::io::{Read as _, Seek as _, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Path as AxumPath, RawQuery, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use futures_util::StreamExt as _;
use tokio::io::AsyncWriteExt as _;

use super::{
    Action, AppState, MAX_RASTER_DECODE_BYTES, ReloadableOwsHandler, StoreMutationError,
    apply_catalog_mutation, authorize_rest_workspace_collection, emit_rest_success, rest_denial,
};

/// Most entries a zip may hold.
const MAX_ENTRIES: usize = 1_024;
/// A `GeoParquet` file is converted in memory.
const MAX_PARQUET_BYTES: usize = 512 * 1024 * 1024;
/// How long one upload may take; other requests keep the server's own time limit.
pub(crate) const UPLOAD_TIMEOUT: Duration = Duration::from_hours(1);
/// Shapefile parts kept from a zip; anything else is skipped.
const SHAPEFILE_PARTS: &[&str] = &["shp", "shx", "dbf", "prj", "cpg"];
const GRID_PARTS: &[&str] = &["asc", "arc", "grd"];
const IMAGE_PARTS: &[&str] = &["png", "jpg", "jpeg", "tif", "tiff"];
const WORLD_PARTS: &[&str] = &[
    "prj", "wld", "pgw", "pngw", "jgw", "jpgw", "jpegw", "tfw", "tifw", "tiffw",
];
const MOSAIC_PARTS: &[&str] = &["tif", "tiff", "dbf", "properties"];

fn bad(message: &str) -> Response {
    (StatusCode::BAD_REQUEST, message.to_owned()).into_response()
}

/// A store or file name kept as typed: letters and digits of any script, `_`, `-`, `.` — no paths.
fn safe_name(name: &str) -> bool {
    let mut characters = name.chars();
    !name.is_empty()
        && name.len() <= 160
        && characters
            .next()
            .is_some_and(|character| character.is_alphanumeric() || character == '_')
        && characters
            .all(|character| character.is_alphanumeric() || matches!(character, '_' | '-' | '.'))
        && !name.contains("..")
}

/// A file name inside a zip: letters and digits of any script, spaces and `_ - . ( )`.
fn safe_file_name(name: &str) -> bool {
    name.len() <= 200
        && name
            .chars()
            .next()
            .is_some_and(|character| character.is_alphanumeric() || character == '_')
        && name.chars().all(|character| {
            character.is_alphanumeric() || matches!(character, '_' | '-' | '.' | ' ' | '(' | ')')
        })
        && !name.contains("..")
        && !name.ends_with(['.', ' '])
}

fn extension_of(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase())
        .unwrap_or_default()
}

/// Whether a request uploads a data file, which takes longer than any other request.
pub(crate) fn is_upload(method: &axum::http::Method, path: &str) -> bool {
    let mut parts = path.split('/').skip(1);
    method == axum::http::Method::PUT
        && parts.next() == Some("rest")
        && parts.next() == Some("workspaces")
        && parts.next().is_some()
        && matches!(parts.next(), Some("datastores" | "coveragestores"))
        && parts.next().is_some()
        && parts.next().is_some_and(|file| file.starts_with("file."))
        && parts.next().is_none()
}

/// The name of a zip entry: UTF-8, else CP949, which Korean Windows writes without marking it.
/// shortcut: other code pages are read as CP949 too, add them when someone uploads such a zip.
fn entry_name(bytes: &[u8]) -> String {
    std::str::from_utf8(bytes).map_or_else(
        |_| encoding_rs::EUC_KR.decode(bytes).0.into_owned(),
        str::to_owned,
    )
}

/// The `.cpg` label for the text of a `.dbf` without one, which would be read as ISO-8859-1:
/// UTF-8 or the CP949 most Korean data is in; nothing for other text.
fn dbf_charset(dbf: &[u8]) -> Option<&'static str> {
    let records = usize::from(u16::from_le_bytes([*dbf.get(8)?, *dbf.get(9)?]));
    let names = dbf
        .get(32..records)?
        .chunks(32)
        .filter_map(|field| field.get(..11));
    let text = [
        names.collect::<Vec<_>>().concat().as_slice(),
        dbf.get(records..)?,
    ]
    .concat();
    let (mut unicode, mut broken) = (0_usize, 0_usize);
    for character in String::from_utf8_lossy(&text).chars() {
        unicode += usize::from(!character.is_ascii() && character != char::REPLACEMENT_CHARACTER);
        broken += usize::from(character == char::REPLACEMENT_CHARACTER);
    }
    // Names and values may be cut inside a character, so a tenth may be broken.
    if unicode > 0 && broken * 9 <= unicode {
        return Some("UTF-8");
    }
    let (mut hangul, mut other, mut at) = (0_usize, 0_usize, 0);
    while let Some(byte) = text.get(at) {
        // The KS X 1001 rows of Hangul syllables.
        if matches!(byte, 0xb0..=0xc8) && text.get(at + 1).is_some_and(|next| *next >= 0xa1) {
            hangul += 1;
            at += 1;
        } else if !byte.is_ascii() {
            other += 1;
        }
        at += 1;
    }
    (hangul > 0 && other * 9 <= hangul).then_some("CP949")
}

/// Writes a `.cpg` next to each shapefile that came without one and holds Korean or UTF-8 text.
fn write_charsets(directory: &Path, names: &[String]) -> std::io::Result<()> {
    for name in names.iter().filter(|name| extension_of(name) == "dbf") {
        let path = directory.join(name);
        let label = path.with_extension("cpg");
        if label.exists() {
            continue;
        }
        let mut head = Vec::new();
        std::fs::File::open(&path)?
            .take(1024 * 1024)
            .read_to_end(&mut head)?;
        if let Some(charset) = dbf_charset(&head) {
            std::fs::write(label, charset)?;
        }
    }
    Ok(())
}

/// Writes the wanted entries of a zip (stored or deflated), read through its central directory, to
/// `directory` without their folders and returns their names. Their total size is bounded by
/// `limit`.
fn extract(
    archive: &Path,
    directory: &Path,
    limit: u64,
    wanted: impl Fn(&str) -> bool,
) -> Result<Vec<String>, &'static str> {
    const DAMAGED: &str = "the zip is damaged";
    let io = |_: std::io::Error| DAMAGED;
    let word = |bytes: &[u8], at: usize| -> Option<u16> {
        Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
    };
    let long = |bytes: &[u8], at: usize| -> Option<u32> {
        Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
    };
    let mut file = std::fs::File::open(archive).map_err(io)?;
    let length = file.metadata().map_err(io)?.len();
    // The end-of-central-directory record is in the last 64 KiB + 22 bytes.
    let mut tail = Vec::new();
    file.seek(SeekFrom::Start(length.saturating_sub(65_557)))
        .map_err(io)?;
    file.read_to_end(&mut tail).map_err(io)?;
    let end = (0..tail.len().saturating_sub(21))
        .rev()
        .find(|at| long(&tail, *at) == Some(0x0605_4b50))
        .ok_or("the file is not a zip")?;
    let count = word(&tail, end + 10).ok_or(DAMAGED)?;
    let size = long(&tail, end + 12).ok_or(DAMAGED)?;
    let offset = long(&tail, end + 16).ok_or(DAMAGED)?;
    if count == u16::MAX || offset == u32::MAX {
        return Err("zips of 4 GiB and more are not accepted");
    }
    if usize::from(count) > MAX_ENTRIES {
        return Err("the zip holds too many files");
    }
    if u64::from(offset) + u64::from(size) > length || size > 16 * 1024 * 1024 {
        return Err(DAMAGED);
    }
    let mut central = vec![0; usize::try_from(size).map_err(|_| DAMAGED)?];
    file.seek(SeekFrom::Start(u64::from(offset))).map_err(io)?;
    file.read_exact(&mut central).map_err(io)?;

    let mut at = 0;
    let mut total = 0_u64;
    let mut written = Vec::new();
    for _ in 0..count {
        if long(&central, at) != Some(0x0201_4b50) {
            return Err(DAMAGED);
        }
        let flags = word(&central, at + 8).ok_or(DAMAGED)?;
        let method = word(&central, at + 10).ok_or(DAMAGED)?;
        let packed = long(&central, at + 20).ok_or(DAMAGED)?;
        let plain = u64::from(long(&central, at + 24).ok_or(DAMAGED)?);
        let lengths = [28, 30, 32].map(|field| word(&central, at + field).map(usize::from));
        let [Some(name_length), Some(extra), Some(comment)] = lengths else {
            return Err(DAMAGED);
        };
        let local = long(&central, at + 42).ok_or(DAMAGED)?;
        let name = entry_name(central.get(at + 46..at + 46 + name_length).ok_or(DAMAGED)?);
        at += 46 + name_length + extra + comment;
        let name = name.rsplit(['/', '\\']).next().unwrap_or_default();
        if name.is_empty() || !wanted(name) {
            continue;
        }
        if flags & 1 != 0 {
            return Err("encrypted zips are not accepted");
        }
        if !safe_file_name(name) {
            return Err(
                "a file name in the zip uses characters other than letters, digits, spaces, _, -, . and ()",
            );
        }
        total = total.saturating_add(plain);
        if total > limit {
            return Err("the zip is larger than this server accepts");
        }
        let mut header = [0; 30];
        file.seek(SeekFrom::Start(u64::from(local))).map_err(io)?;
        file.read_exact(&mut header).map_err(io)?;
        if long(&header, 0) != Some(0x0403_4b50) {
            return Err(DAMAGED);
        }
        let skip = i64::from(word(&header, 26).ok_or(DAMAGED)?)
            + i64::from(word(&header, 28).ok_or(DAMAGED)?);
        file.seek(SeekFrom::Current(skip)).map_err(io)?;
        let mut output = std::fs::File::create_new(directory.join(name)).map_err(|error| {
            if error.kind() == std::io::ErrorKind::AlreadyExists {
                "the zip holds two files of the same name"
            } else {
                "the files could not be written"
            }
        })?;
        let data = std::io::BufReader::new((&mut file).take(u64::from(packed)));
        let copied = match method {
            0 => std::io::copy(&mut data.take(plain + 1), &mut output),
            8 => std::io::copy(
                &mut flate2::bufread::DeflateDecoder::new(data).take(plain + 1),
                &mut output,
            ),
            _ => return Err("the zip uses a compression this server does not read"),
        };
        if copied.map_err(io)? != plain {
            return Err(DAMAGED);
        }
        written.push(name.to_owned());
    }
    Ok(written)
}

/// Whether `configure=none` asks to create only the store.
fn store_only(raw: Option<&str>) -> bool {
    form_urlencoded::parse(raw.unwrap_or_default().as_bytes()).any(|(key, value)| {
        key.eq_ignore_ascii_case("configure") && value.eq_ignore_ascii_case("none")
    })
}

/// The folder an upload is written to. Unless the store made of it is in the catalog, it is removed
/// when the request ends — by an error, the time limit or a client that went away.
struct Upload {
    directory: PathBuf,
    store: String,
    runtime: Arc<ReloadableOwsHandler>,
}

impl Drop for Upload {
    fn drop(&mut self) {
        let kept = self
            .runtime
            .catalog_snapshot()
            .is_some_and(|(_, catalog)| catalog.stores.contains_key(&self.store));
        if !kept {
            let _ = std::fs::remove_dir_all(&self.directory);
        }
    }
}

impl Upload {
    /// Claims the folder of a store; it must not hold files already.
    fn claim(
        state: &AppState,
        runtime: &Arc<ReloadableOwsHandler>,
        workspace: &str,
        store: &str,
    ) -> Result<Self, Response> {
        if !safe_name(store) || !safe_name(workspace) {
            return Err(bad("the store name uses letters, digits, _, - and . only"));
        }
        if let Some((_, catalog)) = runtime.catalog_snapshot() {
            if !catalog.workspaces.contains_key(workspace) {
                return Err(StatusCode::NOT_FOUND.into_response());
            }
            if catalog.stores.contains_key(&format!("{workspace}:{store}")) {
                return Err((StatusCode::CONFLICT, "the store already exists").into_response());
            }
        }
        let Some(root) = state.data_dir_root.as_deref() else {
            return Err((StatusCode::SERVICE_UNAVAILABLE, "no data directory").into_response());
        };
        let directory = root.join("data").join(workspace).join(store);
        if directory
            .read_dir()
            .is_ok_and(|mut entries| entries.next().is_some())
        {
            return Err(
                (StatusCode::CONFLICT, "files for this store already exist").into_response()
            );
        }
        std::fs::create_dir_all(&directory).map_err(|_| unwritten())?;
        Ok(Self {
            directory,
            store: format!("{workspace}:{store}"),
            runtime: Arc::clone(runtime),
        })
    }

    /// Writes the request body to `name` in the folder. A body over the limit is read to its end
    /// before it is refused, so the client gets the answer instead of a broken connection.
    async fn receive(
        &self,
        name: &str,
        body: axum::body::Body,
        limit: usize,
    ) -> Result<PathBuf, Response> {
        let path = self.directory.join(name);
        let mut file = tokio::fs::File::create_new(&path)
            .await
            .map_err(|_| unwritten())?;
        let mut total = 0_usize;
        let mut stream = body.into_data_stream();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|_| bad("the upload was interrupted"))?;
            total = total.saturating_add(chunk.len());
            if total <= limit {
                file.write_all(&chunk).await.map_err(|_| unwritten())?;
            }
        }
        file.flush().await.map_err(|_| unwritten())?;
        match total {
            0 => Err(bad("the file is empty")),
            _ if total > limit => Err((
                StatusCode::PAYLOAD_TOO_LARGE,
                format!(
                    "the file is larger than this server accepts ({} MiB, TASTEGEO_MAX_UPLOAD_MB)",
                    limit / 1024 / 1024
                ),
            )
                .into_response()),
            _ => Ok(path),
        }
    }

    /// Replaces a received zip with the wanted files in it.
    async fn unpack(
        &self,
        archive: PathBuf,
        limit: usize,
        wanted: impl Fn(&str) -> bool + Send + 'static,
    ) -> Result<Vec<String>, Response> {
        let directory = self.directory.clone();
        tokio::task::spawn_blocking(move || {
            let names = extract(
                &archive,
                &directory,
                u64::try_from(limit).unwrap_or(u64::MAX),
                wanted,
            )?;
            std::fs::remove_file(&archive).map_err(|_| "the files could not be written")?;
            Ok::<_, &'static str>(names)
        })
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())?
        .map_err(bad)
    }
}

/// The name of a received zip; entries cannot be called like this.
const ARCHIVE: &str = ".upload.zip";

fn unwritten() -> Response {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        "the files could not be written",
    )
        .into_response()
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
    body: axum::body::Body,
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
    let limit = match kind.as_str() {
        "file.shp" | "file.gpkg" | "file.geopkg" => state.limits.max_upload_bytes,
        "file.parquet" | "file.geoparquet" => state.limits.max_upload_bytes.min(MAX_PARQUET_BYTES),
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    let upload = match Upload::claim(&state, &runtime, &workspace, &store) {
        Ok(upload) => upload,
        Err(response) => return response,
    };
    let received = match upload.receive(ARCHIVE, body, limit).await {
        Ok(path) => path,
        Err(response) => return response,
    };
    let directory = upload.directory.clone();
    let source = if kind == "file.shp" {
        let names = match upload
            .unpack(received, limit, |name| {
                SHAPEFILE_PARTS.contains(&extension_of(name).as_str())
            })
            .await
        {
            Ok(names) => names,
            Err(response) => return response,
        };
        if write_charsets(&directory, &names).is_err() {
            return unwritten();
        }
        let mut shapefiles = names.iter().filter(|name| extension_of(name) == "shp");
        match (shapefiles.next(), shapefiles.next()) {
            (None, _) => return bad("the zip holds no .shp file"),
            (Some(single), None) => directory.join(single),
            _ => directory.clone(),
        }
    } else {
        let path = directory.join(format!("{store}.gpkg"));
        let (target, table) = (path.clone(), store.clone());
        let parquet = kind.ends_with("parquet");
        let stored = tokio::task::spawn_blocking(move || {
            if !parquet {
                return std::fs::rename(&received, &target)
                    .map_err(|_| "the files could not be written".to_owned());
            }
            let bytes =
                std::fs::read(&received).map_err(|_| "the files could not be read".to_owned())?;
            let package = tastegeo_wfs::geoparquet_to_geopackage(bytes.into(), &table, limit)?;
            std::fs::write(&target, package)
                .and_then(|()| std::fs::remove_file(&received))
                .map_err(|_| "the files could not be written".to_owned())
        })
        .await;
        match stored {
            Ok(Ok(())) => path,
            Ok(Err(message)) => return bad(&message),
            Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        }
    };
    let types = match vector_types(&source, &directory).await {
        Ok(types) if !types.is_empty() => types,
        Ok(_) => return bad("the file holds no feature types"),
        Err(message) => return bad(message),
    };
    let Ok(root) = source.canonicalize() else {
        return unwritten();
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
        Err(StoreMutationError::WorkspaceNotFound) => StatusCode::NOT_FOUND.into_response(),
        Err(StoreMutationError::Conflict) => {
            (StatusCode::CONFLICT, "the store or a layer already exists").into_response()
        }
        Err(StoreMutationError::Unavailable) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
        Err(_) => bad("the store or its feature types could not be published"),
    }
}

/// `PUT …/coveragestores/{store}/file.geotiff`, `file.arcgrid`, `file.worldimage` and
/// `file.imagemosaic`.
#[allow(
    clippy::too_many_lines,
    reason = "write, check, publish and clean up read together"
)]
pub(crate) async fn upload_coverage_store_file(
    State(state): State<AppState>,
    AxumPath((workspace, store, file)): AxumPath<(String, String, String)>,
    RawQuery(raw): RawQuery,
    headers: HeaderMap,
    body: axum::body::Body,
) -> Response {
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
    let kind = file.to_ascii_lowercase();
    let limit = state.limits.max_upload_bytes;
    let (parts, wanted): (&[&str], fn(&str) -> bool) = match kind.as_str() {
        "file.geotiff" | "file.tif" | "file.tiff" => (&[], |_| false),
        "file.arcgrid" => (GRID_PARTS, |name| {
            let extension = extension_of(name);
            extension == "prj" || GRID_PARTS.contains(&extension.as_str())
        }),
        "file.worldimage" => (IMAGE_PARTS, |name| {
            let extension = extension_of(name);
            [IMAGE_PARTS, WORLD_PARTS]
                .iter()
                .any(|parts| parts.contains(&extension.as_str()))
        }),
        // `datastore.properties` holds the password of the index database.
        "file.imagemosaic" => (MOSAIC_PARTS, |name| {
            MOSAIC_PARTS.contains(&extension_of(name).as_str())
                && !name.eq_ignore_ascii_case("datastore.properties")
        }),
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    let upload = match Upload::claim(&state, &runtime, &workspace, &store) {
        Ok(upload) => upload,
        Err(response) => return response,
    };
    let tiff = format!("{store}.tif");
    let name = if parts.is_empty() { &tiff } else { ARCHIVE };
    let received = match upload.receive(name, body, limit).await {
        Ok(path) => path,
        Err(response) => return response,
    };
    let path = if parts.is_empty() {
        received
    } else {
        let names = match upload.unpack(received, limit, wanted).await {
            Ok(names) => names,
            Err(response) => return response,
        };
        if kind == "file.imagemosaic" {
            upload.directory.clone()
        } else {
            let mut sources = names
                .iter()
                .filter(|name| parts.contains(&extension_of(name).as_str()));
            match (sources.next(), sources.next()) {
                (Some(single), None) => upload.directory.join(single),
                _ => return bad("the zip must hold one grid or image"),
            }
        }
    };
    let publish = !store_only(raw.as_deref());
    let Ok(source) = path.canonicalize() else {
        return unwritten();
    };
    // Without a coverage yet, a file that carries no CRS is checked with a stand-in.
    let declared = (!publish).then_some(tastegeo_crs::CrsId::Epsg(4326));
    let (root, coverage) = (source.to_string_lossy().into_owned(), store.clone());
    let opened = tokio::task::spawn_blocking(move || {
        super::open_raster_source(&root, &coverage, MAX_RASTER_DECODE_BYTES, declared)
    })
    .await;
    let context = tastegeo_datastore_api::QueryContext::new("upload", 1);
    let schema = match opened {
        Ok(Ok(raster)) => raster.coverage_schema(&context, &store).await.ok(),
        _ => None,
    };
    let Some(schema) = schema else {
        return bad(match kind.as_str() {
            "file.arcgrid" => "the zip holds no readable ArcGrid with a known CRS",
            "file.worldimage" => {
                "the zip holds no readable image with a world file and a known CRS"
            }
            "file.imagemosaic" => {
                "the zip holds no GeoTIFF granules of one CRS, resolution and band layout (256 at most)"
            }
            _ => "the file is not a georeferenced GeoTIFF",
        });
    };
    let srs = schema.crs.canonical();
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
        Err(StoreMutationError::Conflict) => {
            (StatusCode::CONFLICT, "the store or a layer already exists").into_response()
        }
        Err(StoreMutationError::Unavailable) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
        Err(_) => bad("the store or its coverage could not be published"),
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
    fn guesses_the_text_of_a_dbf_without_a_cpg() {
        let dbf = |name: &[u8], value: &[u8]| {
            let mut out = vec![0; 64];
            out[8] = 65;
            out[32..32 + name.len()].copy_from_slice(name);
            [out.as_slice(), b"\r ", value].concat()
        };
        let korean = |text| encoding_rs::EUC_KR.encode(text).0.into_owned();
        let name = korean("명칭");
        assert_eq!(dbf_charset(&dbf(&name, b"a")), Some("CP949"));
        let value = korean("서울특별시 종로구");
        assert_eq!(dbf_charset(&dbf(b"NAME", &value)), Some("CP949"));
        assert_eq!(dbf_charset(&dbf("명칭".as_bytes(), b"a")), Some("UTF-8"));
        // ASCII, Latin-1 and Shift_JIS stay as they are.
        for value in [
            &b"Seoul"[..],
            b"Z\xfcrich Gen\xe8ve",
            b"\x93\x8c\x8b\x9e\x82\xcc",
        ] {
            assert_eq!(dbf_charset(&dbf(b"NAME", value)), None);
        }
        assert_eq!(dbf_charset(b"short"), None);
    }

    #[test]
    fn extracts_wanted_zip_entries_without_their_folders() {
        let directory = tempfile::tempdir().unwrap();
        let archive = directory.path().join(".upload.zip");
        let extracted = |files: &[(&str, &[u8])], limit: u64| {
            std::fs::write(&archive, zip(files)).unwrap();
            let target = tempfile::tempdir().unwrap();
            let names = extract(&archive, target.path(), limit, |name| {
                extension_of(name) != "txt"
            })?;
            Ok::<_, &'static str>(
                names
                    .into_iter()
                    .map(|name| {
                        let content = std::fs::read(target.path().join(&name)).unwrap();
                        (name, content)
                    })
                    .collect::<Vec<_>>(),
            )
        };
        let files: &[(&str, &[u8])] = &[
            ("data/도로 (1).shp", b"shp"),
            ("data/", b""),
            ("roads.dbf", b"dbf"),
            ("notes.txt", b"not wanted, so not counted"),
        ];
        assert_eq!(
            extracted(files, 6).unwrap(),
            [
                ("도로 (1).shp".to_owned(), b"shp".to_vec()),
                ("roads.dbf".to_owned(), b"dbf".to_vec())
            ]
        );
        assert_eq!(
            extracted(files, 5),
            Err("the zip is larger than this server accepts")
        );
        assert_eq!(
            extracted(&[("a/x.shp", b"1"), ("b/x.shp", b"2")], 9),
            Err("the zip holds two files of the same name")
        );
        assert!(extracted(&[("a:b.shp", b"1")], 9).is_err());
        std::fs::write(&archive, b"not a zip at all, just text").unwrap();
        assert_eq!(
            extract(&archive, directory.path(), 9, |_| true),
            Err("the file is not a zip")
        );
    }

    #[test]
    fn knows_upload_addresses() {
        let put = axum::http::Method::PUT;
        for path in [
            "/rest/workspaces/a/datastores/b/file.gpkg",
            "/rest/workspaces/a/coveragestores/b/file.geotiff",
        ] {
            assert!(is_upload(&put, path), "{path}");
            assert!(!is_upload(&axum::http::Method::GET, path), "{path}");
        }
        for path in [
            "/rest/workspaces/a/datastores/b/featuretypes/file.x",
            "/rest/workspaces/a/datastores/b.json",
            "/rest/workspaces/a/datastores/b/c.json",
        ] {
            assert!(!is_upload(&put, path), "{path}");
        }
    }

    #[test]
    fn accepts_plain_names_only() {
        assert!(safe_name("roads_2026.shp") && safe_name("pg") && safe_name("도로_2026"));
        assert_eq!(entry_name("도로.shp".as_bytes()), "도로.shp");
        assert_eq!(entry_name(b"\xb5\xb5\xb7\xce.shp"), "도로.shp");
        for name in ["", "../x", "a/b", "도로 1", ".hidden", "a..b"] {
            assert!(!safe_name(name), "{name}");
        }
        assert!(store_only(Some("configure=none")));
        assert!(!store_only(Some("configure=all")) && !store_only(None));
    }
}
