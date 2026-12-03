//! Tile packages: a layer's WMTS tiles written into one `MBTiles` or `PMTiles` (v3) file
//! for offline use, and those files served back as XYZ tiles.
//!
//!   POST   /rest/tilepackages            {name, layer, package: mbtiles|pmtiles, format, zoomStart,
//!                                         zoomStop, bounds?} — starts a background export (202)
//!   GET    /rest/tilepackages[.json]     running and finished exports, and the package files
//!   GET    /rest/tilepackages/{file}     downloads a package (`name.mbtiles`, `name.pmtiles`)
//!   DELETE /rest/tilepackages/{file}     removes a package file
//!   DELETE /rest/tilepackages/jobs/{id}  stops an export
//!   GET    /tiles/{name}/{z}/{x}/{y}     a tile of a package (XYZ, origin top left)
//!   GET    /tiles/{name}.json            its `TileJSON`
//!
//! Packages use the web mercator grid (`EPSG:900913`, XYZ / `GoogleMapsCompatible`). Files live in
//! the data directory under `tile-packages/`. Exports render tiles through the WMTS as the caller,
//! so layer grants apply; serving a package needs the right to read its layer over WMTS.

use std::collections::BTreeMap;
use std::io::{Read as _, Seek as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use axum::body::Body;
use axum::extract::{Path as AxumPath, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;

use super::{
    Action, AppState, RequestContext, SecuredResource, authorize_rest_collection, bounded_json,
    emit_rest_success, plan_seed, rest_denial,
};

const REST_COLLECTION: &str = "gwc";
const DIRECTORY: &str = "tile-packages";
/// Exports running at once.
const MAX_RUNNING: usize = 2;
/// Exports kept in the list (finished ones drop out oldest first).
const MAX_KEPT: usize = 64;
const EARTH_RADIUS: f64 = 6_378_137.0;
/// The `PMTiles` header length and the most bytes its root directory may take.
const PMTILES_HEADER: usize = 127;
const PMTILES_ROOT_LIMIT: usize = 16_384 - PMTILES_HEADER;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PackageKind {
    MbTiles,
    PmTiles,
}

impl PackageKind {
    fn parse(text: &str) -> Option<Self> {
        match text.to_ascii_lowercase().as_str() {
            "mbtiles" => Some(Self::MbTiles),
            "pmtiles" => Some(Self::PmTiles),
            _ => None,
        }
    }

    fn extension(self) -> &'static str {
        match self {
            Self::MbTiles => "mbtiles",
            Self::PmTiles => "pmtiles",
        }
    }

    fn of_file(file: &str) -> Option<(&str, Self)> {
        let (name, extension) = file.rsplit_once('.')?;
        Some((name, Self::parse(extension)?)).filter(|(name, _)| valid_name(name))
    }
}

/// Package names: letters and digits of any script, `_` and `-`, at most 64.
fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.chars().count() <= 64
        && name
            .chars()
            .all(|character| character.is_alphanumeric() || matches!(character, '_' | '-'))
}

// ── Tile formats ─────────────────────────────────────────────────────────────────────────────

/// The tile format of a package: MIME type, `MBTiles` `format` name, `PMTiles` tile type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TileFormat {
    Png,
    Jpeg,
    Mvt,
}

impl TileFormat {
    fn of_mime(mime: &str) -> Option<Self> {
        match mime {
            "image/png" => Some(Self::Png),
            "image/jpeg" => Some(Self::Jpeg),
            tastegeo_wmts::mvt::MVT_FORMAT => Some(Self::Mvt),
            _ => None,
        }
    }

    fn mime(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Mvt => tastegeo_wmts::mvt::MVT_FORMAT,
        }
    }

    fn mbtiles_name(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Mvt => "pbf",
        }
    }

    fn pmtiles_type(self) -> u8 {
        match self {
            Self::Mvt => 1,
            Self::Png => 2,
            Self::Jpeg => 3,
        }
    }

    fn of_pmtiles_type(kind: u8) -> Option<Self> {
        match kind {
            1 => Some(Self::Mvt),
            2 => Some(Self::Png),
            3 => Some(Self::Jpeg),
            _ => None,
        }
    }

    fn of_mbtiles_name(name: &str) -> Option<Self> {
        match name {
            "png" => Some(Self::Png),
            "jpg" | "jpeg" => Some(Self::Jpeg),
            "pbf" | "mvt" => Some(Self::Mvt),
            _ => None,
        }
    }
}

/// What a package describes: its layer, tile format, zoom levels and geographic bounds.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PackageInfo {
    pub name: String,
    pub layer: String,
    pub format: TileFormat,
    pub min_zoom: u8,
    pub max_zoom: u8,
    /// West, south, east, north in degrees.
    pub bounds: [f64; 4],
}

impl PackageInfo {
    fn center(&self) -> [f64; 2] {
        [
            f64::midpoint(self.bounds[0], self.bounds[2]),
            f64::midpoint(self.bounds[1], self.bounds[3]),
        ]
    }
}

/// Web mercator metres to degrees.
fn to_degrees(x: f64, y: f64) -> (f64, f64) {
    (
        (x / EARTH_RADIUS).to_degrees(),
        (y / EARTH_RADIUS).sinh().atan().to_degrees(),
    )
}

// ── PMTiles ──────────────────────────────────────────────────────────────────────────────────

/// The `PMTiles` tile id of z/x/y: the tiles of lower zooms, then the Hilbert curve index.
pub(crate) fn tile_id(zoom: u8, x: u32, y: u32) -> u64 {
    let base = ((1_u64 << (2 * u32::from(zoom))) - 1) / 3;
    let size = 1_u64 << zoom;
    let (mut x, mut y) = (u64::from(x), u64::from(y));
    let mut index = 0_u64;
    let mut step = size / 2;
    while step > 0 {
        let right = u64::from(x & step > 0);
        let down = u64::from(y & step > 0);
        index += step * step * ((3 * right) ^ down);
        if down == 0 {
            // Flipping within the whole grid keeps the low bits the next steps read.
            if right == 1 {
                x = size - 1 - x;
                y = size - 1 - y;
            }
            std::mem::swap(&mut x, &mut y);
        }
        step /= 2;
    }
    base + index
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Entry {
    tile_id: u64,
    offset: u64,
    length: u32,
    /// 0: a leaf directory.
    run_length: u32,
}

fn write_varint(out: &mut Vec<u8>, mut value: u64) {
    while value >= 0x80 {
        #[allow(clippy::cast_possible_truncation, reason = "the low seven bits")]
        out.push((value as u8 & 0x7f) | 0x80);
        value >>= 7;
    }
    #[allow(clippy::cast_possible_truncation, reason = "below 0x80")]
    out.push(value as u8);
}

fn read_varint(bytes: &[u8], at: &mut usize) -> Option<u64> {
    let mut value = 0_u64;
    for shift in (0..64).step_by(7) {
        let byte = *bytes.get(*at)?;
        *at += 1;
        value |= u64::from(byte & 0x7f) << shift;
        if byte < 0x80 {
            return Some(value);
        }
    }
    None
}

/// A directory: entry count, then tile id deltas, run lengths, lengths and offsets (0 when an entry
/// follows the previous one directly, else offset + 1).
fn directory_bytes(entries: &[Entry]) -> Vec<u8> {
    let mut out = Vec::new();
    write_varint(&mut out, entries.len() as u64);
    let mut last = 0;
    for entry in entries {
        write_varint(&mut out, entry.tile_id - last);
        last = entry.tile_id;
    }
    for entry in entries {
        write_varint(&mut out, u64::from(entry.run_length));
    }
    for entry in entries {
        write_varint(&mut out, u64::from(entry.length));
    }
    for (index, entry) in entries.iter().enumerate() {
        let follows = index > 0
            && entry.offset == entries[index - 1].offset + u64::from(entries[index - 1].length);
        write_varint(&mut out, if follows { 0 } else { entry.offset + 1 });
    }
    out
}

fn read_directory(bytes: &[u8]) -> Option<Vec<Entry>> {
    let mut at = 0;
    let count = usize::try_from(read_varint(bytes, &mut at)?).ok()?;
    if count > bytes.len() {
        return None;
    }
    let mut entries = vec![
        Entry {
            tile_id: 0,
            offset: 0,
            length: 0,
            run_length: 0,
        };
        count
    ];
    let mut last = 0_u64;
    for entry in &mut entries {
        last = last.checked_add(read_varint(bytes, &mut at)?)?;
        entry.tile_id = last;
    }
    for entry in &mut entries {
        entry.run_length = u32::try_from(read_varint(bytes, &mut at)?).ok()?;
    }
    for entry in &mut entries {
        entry.length = u32::try_from(read_varint(bytes, &mut at)?).ok()?;
    }
    for index in 0..count {
        let value = read_varint(bytes, &mut at)?;
        entries[index].offset = if value == 0 && index > 0 {
            entries[index - 1].offset + u64::from(entries[index - 1].length)
        } else {
            value.checked_sub(1)?
        };
    }
    Some(entries)
}

fn gzip(bytes: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(bytes)?;
    encoder.finish()
}

fn gunzip(bytes: &[u8], limit: u64) -> std::io::Result<Vec<u8>> {
    let mut out = Vec::new();
    flate2::read::GzDecoder::new(bytes)
        .take(limit)
        .read_to_end(&mut out)?;
    Ok(out)
}

/// The root directory, and the leaf directories when the root alone would be too large.
fn directories(entries: &[Entry]) -> std::io::Result<(Vec<u8>, Vec<u8>)> {
    let root = gzip(&directory_bytes(entries))?;
    if root.len() <= PMTILES_ROOT_LIMIT {
        return Ok((root, Vec::new()));
    }
    let mut leaf_size = 4_096;
    loop {
        let mut leaves = Vec::new();
        let mut root_entries = Vec::new();
        for chunk in entries.chunks(leaf_size) {
            let leaf = gzip(&directory_bytes(chunk))?;
            root_entries.push(Entry {
                tile_id: chunk[0].tile_id,
                offset: leaves.len() as u64,
                length: u32::try_from(leaf.len()).map_err(std::io::Error::other)?,
                run_length: 0,
            });
            leaves.extend_from_slice(&leaf);
        }
        let root = gzip(&directory_bytes(&root_entries))?;
        if root.len() <= PMTILES_ROOT_LIMIT {
            return Ok((root, leaves));
        }
        leaf_size *= 2;
    }
}

/// Writes a `PMTiles` v3 file: header, root directory, metadata, leaf directories, tile data
/// (copied from `data`, where each tile is at its entry's offset).
fn write_pmtiles(
    path: &Path,
    info: &PackageInfo,
    mut entries: Vec<Entry>,
    data: &mut std::fs::File,
) -> std::io::Result<()> {
    entries.sort_by_key(|entry| entry.tile_id);
    let (root, leaves) = directories(&entries)?;
    let mut metadata = serde_json::json!({
        "name": info.name,
        "description": format!("TASTEGEO tiles of {}", info.layer),
        "type": "overlay",
        "tastegeo_layer": info.layer,
    });
    // The vector tiles name their layer as the WMTS does (`workspace:name`).
    if info.format == TileFormat::Mvt {
        metadata["vector_layers"] = serde_json::json!([{ "id": info.layer, "fields": {} }]);
    }
    let metadata = gzip(metadata.to_string().as_bytes())?;
    let data_length = data.seek(SeekFrom::End(0))?;
    let root_offset = PMTILES_HEADER as u64;
    let metadata_offset = root_offset + root.len() as u64;
    let leaves_offset = metadata_offset + metadata.len() as u64;
    let data_offset = leaves_offset + leaves.len() as u64;
    let degrees = |value: f64| {
        #[allow(
            clippy::cast_possible_truncation,
            reason = "degrees times 1e7 fit an i32"
        )]
        let scaled = (value * 10_000_000.0).round() as i32;
        scaled
    };
    let center = info.center();
    let mut header = Vec::with_capacity(PMTILES_HEADER);
    header.extend_from_slice(b"PMTiles");
    header.push(3);
    for value in [
        root_offset,
        root.len() as u64,
        metadata_offset,
        metadata.len() as u64,
        leaves_offset,
        leaves.len() as u64,
        data_offset,
        data_length,
        entries.len() as u64,
        entries.len() as u64,
        entries.len() as u64,
    ] {
        header.extend_from_slice(&value.to_le_bytes());
    }
    // Not clustered (tiles are in walk order), gzip directories, tile compression, tile type.
    header.push(0);
    header.push(2);
    header.push(if info.format == TileFormat::Mvt { 2 } else { 1 });
    header.push(info.format.pmtiles_type());
    header.push(info.min_zoom);
    header.push(info.max_zoom);
    for value in info.bounds {
        header.extend_from_slice(&degrees(value).to_le_bytes());
    }
    header.push(info.min_zoom);
    header.extend_from_slice(&degrees(center[0]).to_le_bytes());
    header.extend_from_slice(&degrees(center[1]).to_le_bytes());
    debug_assert_eq!(header.len(), PMTILES_HEADER);
    let mut out = std::io::BufWriter::new(std::fs::File::create(path)?);
    out.write_all(&header)?;
    out.write_all(&root)?;
    out.write_all(&metadata)?;
    out.write_all(&leaves)?;
    data.seek(SeekFrom::Start(0))?;
    std::io::copy(data, &mut out)?;
    out.flush()
}

struct PmtilesHeader {
    root: (u64, u64),
    metadata: (u64, u64),
    leaves: u64,
    data: u64,
    format: Option<TileFormat>,
}

fn read_at(file: &mut std::fs::File, offset: u64, length: u64) -> std::io::Result<Vec<u8>> {
    if length > 64 * 1024 * 1024 {
        return Err(std::io::Error::other("entry too large"));
    }
    let mut out = vec![0; usize::try_from(length).map_err(std::io::Error::other)?];
    file.seek(SeekFrom::Start(offset))?;
    file.read_exact(&mut out)?;
    Ok(out)
}

fn pmtiles_header(file: &mut std::fs::File) -> std::io::Result<PmtilesHeader> {
    let bytes = read_at(file, 0, PMTILES_HEADER as u64)?;
    if &bytes[..7] != b"PMTiles" || bytes[7] != 3 {
        return Err(std::io::Error::other("not a PMTiles v3 file"));
    }
    let number = |index: usize| {
        u64::from_le_bytes(
            bytes[8 + index * 8..16 + index * 8]
                .try_into()
                .unwrap_or([0; 8]),
        )
    };
    if bytes[97] != 2 {
        return Err(std::io::Error::other("directories must be gzip compressed"));
    }
    Ok(PmtilesHeader {
        root: (number(0), number(1)),
        metadata: (number(2), number(3)),
        leaves: number(4),
        data: number(6),
        format: TileFormat::of_pmtiles_type(bytes[99]),
    })
}

/// A tile of a `PMTiles` file, `None` when it holds no such tile.
fn pmtiles_tile(path: &Path, zoom: u8, x: u32, y: u32) -> std::io::Result<Option<Vec<u8>>> {
    let mut file = std::fs::File::open(path)?;
    let header = pmtiles_header(&mut file)?;
    let wanted = tile_id(zoom, x, y);
    let mut directory = (header.root.0, header.root.1);
    // A root and at most a few levels of leaves.
    for _ in 0..4 {
        let bytes = gunzip(
            &read_at(&mut file, directory.0, directory.1)?,
            64 * 1024 * 1024,
        )?;
        let entries =
            read_directory(&bytes).ok_or_else(|| std::io::Error::other("bad directory"))?;
        let found = match entries.binary_search_by_key(&wanted, |entry| entry.tile_id) {
            Ok(index) => Some(index),
            Err(0) => None,
            Err(index) => Some(index - 1),
        };
        let Some(entry) = found.map(|index| entries[index]) else {
            return Ok(None);
        };
        if entry.run_length == 0 {
            directory = (header.leaves + entry.offset, u64::from(entry.length));
            continue;
        }
        if wanted >= entry.tile_id + u64::from(entry.run_length) {
            return Ok(None);
        }
        return read_at(
            &mut file,
            header.data + entry.offset,
            u64::from(entry.length),
        )
        .map(Some);
    }
    Ok(None)
}

// ── MBTiles ──────────────────────────────────────────────────────────────────────────────────

/// Writes an `MBTiles` 1.3 file. `tiles` are (zoom, x, y with top origin, offset, length) in `data`.
fn write_mbtiles(
    path: &Path,
    info: &PackageInfo,
    tiles: &[(u8, u32, u32, u64, u32)],
    data: &mut std::fs::File,
) -> Result<(), String> {
    let error = |error: rusqlite::Error| error.to_string();
    let _ = std::fs::remove_file(path);
    let mut connection = rusqlite::Connection::open(path).map_err(error)?;
    connection
        .execute_batch(
            "CREATE TABLE metadata (name TEXT, value TEXT);
             CREATE TABLE tiles (zoom_level INTEGER, tile_column INTEGER, tile_row INTEGER, tile_data BLOB);
             CREATE UNIQUE INDEX tile_index ON tiles (zoom_level, tile_column, tile_row);",
        )
        .map_err(error)?;
    let transaction = connection.transaction().map_err(error)?;
    {
        let mut metadata = transaction
            .prepare("INSERT INTO metadata (name, value) VALUES (?1, ?2)")
            .map_err(error)?;
        let center = info.center();
        let mut rows = vec![
            ("name", info.name.clone()),
            ("description", format!("TASTEGEO tiles of {}", info.layer)),
            ("format", info.format.mbtiles_name().to_owned()),
            ("type", "overlay".to_owned()),
            ("version", "1.3".to_owned()),
            ("minzoom", info.min_zoom.to_string()),
            ("maxzoom", info.max_zoom.to_string()),
            (
                "bounds",
                info.bounds.map(|value| format!("{value:.6}")).join(","),
            ),
            (
                "center",
                format!("{:.6},{:.6},{}", center[0], center[1], info.min_zoom),
            ),
            ("tastegeo_layer", info.layer.clone()),
        ];
        if info.format == TileFormat::Mvt {
            rows.push((
                "json",
                serde_json::json!({ "vector_layers": [{ "id": info.layer, "fields": {} }] })
                    .to_string(),
            ));
        }
        for (name, value) in rows {
            metadata.execute((name, value)).map_err(error)?;
        }
        let mut insert = transaction
            .prepare("INSERT OR REPLACE INTO tiles (zoom_level, tile_column, tile_row, tile_data) VALUES (?1, ?2, ?3, ?4)")
            .map_err(error)?;
        for &(zoom, x, y, offset, length) in tiles {
            let bytes =
                read_at(data, offset, u64::from(length)).map_err(|error| error.to_string())?;
            // MBTiles rows count from the bottom (TMS).
            let row = (1_u32 << zoom) - 1 - y;
            insert.execute((zoom, x, row, bytes)).map_err(error)?;
        }
    }
    transaction.commit().map_err(error)
}

fn mbtiles_tile(path: &Path, zoom: u8, x: u32, y: u32) -> Result<Option<Vec<u8>>, String> {
    let connection =
        rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|error| error.to_string())?;
    let row = (1_u32 << zoom) - 1 - y;
    match connection.query_row(
        "SELECT tile_data FROM tiles WHERE zoom_level = ?1 AND tile_column = ?2 AND tile_row = ?3",
        (zoom, x, row),
        |row| row.get::<_, Vec<u8>>(0),
    ) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

/// The metadata of a package file: its layer, tile format and zoom range.
fn package_metadata(path: &Path, kind: PackageKind) -> Option<(String, TileFormat, u8, u8)> {
    match kind {
        PackageKind::MbTiles => {
            let connection = rusqlite::Connection::open_with_flags(
                path,
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
            )
            .ok()?;
            let value = |name: &str| {
                connection
                    .query_row(
                        "SELECT value FROM metadata WHERE name = ?1",
                        [name],
                        |row| row.get::<_, String>(0),
                    )
                    .ok()
            };
            Some((
                value("tastegeo_layer").unwrap_or_default(),
                TileFormat::of_mbtiles_name(&value("format")?)?,
                value("minzoom")?.parse().ok()?,
                value("maxzoom")?.parse().ok()?,
            ))
        }
        PackageKind::PmTiles => {
            let mut file = std::fs::File::open(path).ok()?;
            let header = pmtiles_header(&mut file).ok()?;
            let bytes = read_at(&mut file, 0, PMTILES_HEADER as u64).ok()?;
            let metadata = read_at(&mut file, header.metadata.0, header.metadata.1).ok()?;
            let metadata: serde_json::Value =
                serde_json::from_slice(&gunzip(&metadata, 1024 * 1024).ok()?).ok()?;
            Some((
                metadata["tastegeo_layer"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
                header.format?,
                bytes[100],
                bytes[101],
            ))
        }
    }
}

// ── Exports ──────────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
enum Phase {
    Waiting,
    Rendering,
    Writing,
    Done,
    Failed(String),
    Stopped,
}

impl Phase {
    fn finished(&self) -> bool {
        matches!(self, Self::Done | Self::Failed(_) | Self::Stopped)
    }

    fn name(&self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Rendering => "rendering",
            Self::Writing => "writing",
            Self::Done => "done",
            Self::Failed(_) => "failed",
            Self::Stopped => "stopped",
        }
    }
}

struct Export {
    id: u64,
    file: String,
    layer: String,
    total: u64,
    done: AtomicU64,
    failed: AtomicU64,
    owner: Option<String>,
    created: SystemTime,
    phase: Mutex<Phase>,
    cancel: CancellationToken,
}

impl Export {
    fn phase(&self) -> Phase {
        self.phase
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn set(&self, phase: Phase) {
        let mut current = self.phase.lock().unwrap_or_else(PoisonError::into_inner);
        if !current.finished() {
            *current = phase;
        }
    }
}

pub(crate) struct TilePackages {
    next: AtomicU64,
    exports: Mutex<Vec<Arc<Export>>>,
    slots: Arc<Semaphore>,
}

impl Default for TilePackages {
    fn default() -> Self {
        Self {
            next: AtomicU64::new(1),
            exports: Mutex::new(Vec::new()),
            slots: Arc::new(Semaphore::new(MAX_RUNNING)),
        }
    }
}

impl TilePackages {
    fn busy(&self, file: &str) -> bool {
        self.exports
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .any(|export| export.file == file && !export.phase().finished())
    }
}

fn package_directory(state: &AppState) -> Option<PathBuf> {
    state
        .data_dir_root
        .as_deref()
        .map(|root| root.join(DIRECTORY))
}

fn timestamp(time: SystemTime) -> String {
    chrono::DateTime::<chrono::Utc>::from(time).to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

fn bad(message: impl Into<String>) -> Response {
    (StatusCode::BAD_REQUEST, message.into()).into_response()
}

#[allow(
    clippy::too_many_lines,
    reason = "one handler checks the request, plans the walk and starts the export"
)]
pub(crate) async fn rest_create(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    let principal =
        match authorize_rest_collection(&state, &headers, Action::Write, REST_COLLECTION) {
            Ok(principal) => principal,
            Err(denial) => return rest_denial(&state, &headers, Action::Write, denial),
        };
    let Some(directory) = package_directory(&state) else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            "no data directory for tile packages",
        )
            .into_response();
    };
    let Ok(request) = serde_json::from_slice::<serde_json::Value>(&body) else {
        return bad("invalid JSON");
    };
    let Some(name) = request["name"].as_str().filter(|name| valid_name(name)) else {
        return bad("name must be 1 to 64 letters, digits, _ or -");
    };
    let Some(layer) = request["layer"]
        .as_str()
        .filter(|layer| !layer.is_empty() && layer.len() <= 320)
    else {
        return bad("layer is required");
    };
    let Some(kind) = request["package"].as_str().and_then(PackageKind::parse) else {
        return bad("package must be mbtiles or pmtiles");
    };
    if request["gridSetId"]
        .as_str()
        .is_some_and(|grid| grid != "EPSG:900913")
    {
        return bad("tile packages use the EPSG:900913 (web mercator) grid");
    }
    let mut seed = request.clone();
    seed["gridSetId"] = "EPSG:900913".into();
    let plan = match plan_seed(&state, layer, &seed, false) {
        Ok(plan) => plan,
        Err(response) => return *response,
    };
    let Some(format) = TileFormat::of_mime(&plan.walk.format) else {
        return bad("format must be image/png, image/jpeg or application/vnd.mapbox-vector-tile");
    };
    let file = format!("{name}.{}", kind.extension());
    if state.tile_packages.busy(&file) {
        return (StatusCode::CONFLICT, "that package is being written").into_response();
    }
    if let Err(error) = std::fs::create_dir_all(&directory) {
        return (StatusCode::SERVICE_UNAVAILABLE, error.to_string()).into_response();
    }
    let export = Arc::new(Export {
        id: state.tile_packages.next.fetch_add(1, Ordering::Relaxed),
        file: file.clone(),
        layer: layer.to_owned(),
        total: plan.total,
        done: AtomicU64::new(0),
        failed: AtomicU64::new(0),
        owner: Some(principal.subject.clone()),
        created: SystemTime::now(),
        phase: Mutex::new(Phase::Waiting),
        cancel: CancellationToken::new(),
    });
    {
        let mut exports = state
            .tile_packages
            .exports
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        while exports.len() >= MAX_KEPT {
            let Some(index) = exports.iter().position(|one| one.phase().finished()) else {
                return (
                    StatusCode::SERVICE_UNAVAILABLE,
                    "too many exports are running",
                )
                    .into_response();
            };
            exports.remove(index);
        }
        exports.push(export.clone());
    }
    let levels = &plan.walk.levels;
    let (min_zoom, max_zoom) = (
        levels.first().map_or(0, |range| range.level),
        levels.last().map_or(0, |range| range.level),
    );
    // Geographic bounds of the deepest level's tiles.
    let bounds = levels.last().and_then(|range| {
        let top_left = plan
            .walk
            .grid
            .tile_bounds(range.level, range.min_row, range.min_column)?;
        let bottom_right =
            plan.walk
                .grid
                .tile_bounds(range.level, range.max_row, range.max_column)?;
        let (west, north) = to_degrees(top_left.min_x, top_left.max_y);
        let (east, south) = to_degrees(bottom_right.max_x, bottom_right.min_y);
        Some([west, south, east, north])
    });
    let info = PackageInfo {
        name: name.to_owned(),
        layer: layer.to_owned(),
        format,
        min_zoom,
        max_zoom,
        bounds: bounds.unwrap_or([-180.0, -85.051_129, 180.0, 85.051_129]),
    };
    emit_rest_success(
        &state,
        &headers,
        &principal,
        Action::Write,
        "tilepackage-started",
    );
    let body =
        serde_json::json!({ "id": export.id, "file": file, "tiles": export.total }).to_string();
    tokio::spawn(run_export(
        state.clone(),
        plan,
        export,
        info,
        kind,
        directory,
        principal.principal.clone(),
    ));
    (
        StatusCode::ACCEPTED,
        [(axum::http::header::CONTENT_TYPE, "application/json")],
        body,
    )
        .into_response()
}

async fn run_export(
    state: AppState,
    plan: super::SeedPlan,
    export: Arc<Export>,
    info: PackageInfo,
    kind: PackageKind,
    directory: PathBuf,
    principal: super::Principal,
) {
    let slot = tokio::select! {
        slot = state.tile_packages.slots.clone().acquire_owned() => slot.ok(),
        () = export.cancel.cancelled() => None,
    };
    let Some(_slot) = slot else {
        export.set(Phase::Stopped);
        return;
    };
    export.set(Phase::Rendering);
    let part = directory.join(format!(".{}.part", export.file));
    let result = render(&plan, &export, &info, &part, &principal).await;
    let tiles = match result {
        Ok(Some(tiles)) => tiles,
        Ok(None) => {
            let _ = std::fs::remove_file(&part);
            export.set(Phase::Stopped);
            return;
        }
        Err(message) => {
            let _ = std::fs::remove_file(&part);
            export.set(Phase::Failed(message));
            return;
        }
    };
    export.set(Phase::Writing);
    let target = directory.join(&export.file);
    let temporary = directory.join(format!(".{}.writing", export.file));
    let written = tokio::task::spawn_blocking(move || -> Result<(), String> {
        let mut data = std::fs::File::open(&part).map_err(|error| error.to_string())?;
        let outcome = match kind {
            PackageKind::PmTiles => {
                let entries = tiles
                    .iter()
                    .map(|&(zoom, x, y, offset, length)| Entry {
                        tile_id: tile_id(zoom, x, y),
                        offset,
                        length,
                        run_length: 1,
                    })
                    .collect();
                write_pmtiles(&temporary, &info, entries, &mut data)
                    .map_err(|error| error.to_string())
            }
            PackageKind::MbTiles => write_mbtiles(&temporary, &info, &tiles, &mut data),
        };
        drop(data);
        let _ = std::fs::remove_file(&part);
        outcome?;
        std::fs::rename(&temporary, &target).map_err(|error| error.to_string())
    })
    .await;
    match written {
        Ok(Ok(())) => export.set(Phase::Done),
        Ok(Err(message)) => export.set(Phase::Failed(message)),
        Err(_) => export.set(Phase::Failed("the package could not be written".into())),
    }
}

/// Renders every tile of the walk into `part`; (zoom, x, y, offset, length) of each written tile,
/// or `None` when the export was stopped.
#[allow(clippy::type_complexity, reason = "one tuple per tile")]
async fn render(
    plan: &super::SeedPlan,
    export: &Export,
    info: &PackageInfo,
    part: &Path,
    principal: &super::Principal,
) -> Result<Option<Vec<(u8, u32, u32, u64, u32)>>, String> {
    let mut out =
        std::io::BufWriter::new(std::fs::File::create(part).map_err(|error| error.to_string())?);
    let mut offset = 0_u64;
    let mut tiles = Vec::new();
    for range in &plan.walk.levels {
        for row in range.min_row..=range.max_row {
            for column in range.min_column..=range.max_column {
                if export.cancel.is_cancelled() {
                    return Ok(None);
                }
                let query = super::seed_tile_query(
                    &info.layer,
                    &plan.walk.grid,
                    &plan.walk.format,
                    &plan.walk.dimensions,
                    range.level,
                    row,
                    column,
                );
                let tile = match RequestContext::from_query_with_service_hint(
                    format!("tilepackage-{}", export.id),
                    query.as_bytes(),
                    Some(tastegeo_ogc_common::Service::Wmts),
                ) {
                    Ok(context) => plan
                        .handler
                        .handle(&context, &[], Some(principal))
                        .await
                        .ok()
                        .filter(|response| response.status == StatusCode::OK)
                        .map(|response| response.body),
                    Err(_) => None,
                };
                export.done.fetch_add(1, Ordering::AcqRel);
                let Some(mut bytes) = tile.filter(|bytes| !bytes.is_empty()) else {
                    export.failed.fetch_add(1, Ordering::AcqRel);
                    continue;
                };
                if info.format == TileFormat::Mvt && !bytes.starts_with(&[0x1f, 0x8b]) {
                    bytes = gzip(&bytes).map_err(|error| error.to_string())?;
                }
                let length =
                    u32::try_from(bytes.len()).map_err(|_| "a tile is too large".to_owned())?;
                out.write_all(&bytes).map_err(|error| error.to_string())?;
                tiles.push((range.level, column, row, offset, length));
                offset += u64::from(length);
            }
        }
    }
    out.flush().map_err(|error| error.to_string())?;
    if tiles.is_empty() {
        return Err("no tile could be drawn".into());
    }
    Ok(Some(tiles))
}

pub(crate) async fn rest_list(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let principal = match authorize_rest_collection(&state, &headers, Action::Read, REST_COLLECTION)
    {
        Ok(principal) => principal,
        Err(denial) => return rest_denial(&state, &headers, Action::Read, denial),
    };
    let exports = state
        .tile_packages
        .exports
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .rev()
        .map(|export| {
            let phase = export.phase();
            serde_json::json!({
                "id": export.id,
                "file": export.file,
                "layer": export.layer,
                "status": phase.name(),
                "message": match &phase { Phase::Failed(message) => Some(message.clone()), _ => None },
                "total": export.total,
                "done": export.done.load(Ordering::Acquire),
                "failed": export.failed.load(Ordering::Acquire),
                "owner": export.owner,
                "created": timestamp(export.created),
            })
        })
        .collect::<Vec<_>>();
    let mut packages = BTreeMap::new();
    if let Some(directory) = package_directory(&state)
        && let Ok(entries) = std::fs::read_dir(&directory)
    {
        for entry in entries.flatten() {
            let file = entry.file_name().to_string_lossy().into_owned();
            let Some((name, kind)) = PackageKind::of_file(&file) else {
                continue;
            };
            let Ok(meta) = entry.metadata() else { continue };
            let described = package_metadata(&entry.path(), kind);
            packages.insert(
                file.clone(),
                serde_json::json!({
                    "file": file,
                    "name": name,
                    "package": kind.extension(),
                    "size": meta.len(),
                    "modified": meta.modified().ok().map(timestamp),
                    "layer": described.as_ref().map(|(layer, ..)| layer.clone()),
                    "format": described.as_ref().map(|(_, format, ..)| format.mime()),
                    "minZoom": described.as_ref().map(|(_, _, min, _)| *min),
                    "maxZoom": described.as_ref().map(|(.., max)| *max),
                }),
            );
        }
    }
    emit_rest_success(
        &state,
        &headers,
        &principal,
        Action::Read,
        "tilepackages-read",
    );
    bounded_json(
        &serde_json::json!({ "exports": exports, "packages": packages.into_values().collect::<Vec<_>>() }),
        state.limits.max_output_bytes,
    )
}

pub(crate) async fn rest_download(
    State(state): State<AppState>,
    AxumPath(file): AxumPath<String>,
    headers: HeaderMap,
) -> Response {
    let principal = match authorize_rest_collection(&state, &headers, Action::Read, REST_COLLECTION)
    {
        Ok(principal) => principal,
        Err(denial) => return rest_denial(&state, &headers, Action::Read, denial),
    };
    let (Some(directory), Some(_)) = (package_directory(&state), PackageKind::of_file(&file))
    else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(handle) = tokio::fs::File::open(directory.join(&file)).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let length = handle.metadata().await.map_or(0, |meta| meta.len());
    emit_rest_success(
        &state,
        &headers,
        &principal,
        Action::Read,
        "tilepackage-download",
    );
    let stream = futures_util::StreamExt::fuse(futures_util::stream::unfold(
        handle,
        |mut handle| async move {
            use tokio::io::AsyncReadExt as _;
            let mut buffer = vec![0; 256 * 1024];
            match handle.read(&mut buffer).await {
                Ok(0) | Err(_) => None,
                Ok(read) => {
                    buffer.truncate(read);
                    Some((
                        Ok::<_, std::io::Error>(axum::body::Bytes::from(buffer)),
                        handle,
                    ))
                }
            }
        },
    ));
    (
        StatusCode::OK,
        [
            (
                axum::http::header::CONTENT_TYPE,
                "application/octet-stream".to_owned(),
            ),
            (axum::http::header::CONTENT_LENGTH, length.to_string()),
            (
                axum::http::header::CONTENT_DISPOSITION,
                crate::attachment(&file),
            ),
        ],
        Body::from_stream(stream),
    )
        .into_response()
}

pub(crate) async fn rest_delete(
    State(state): State<AppState>,
    AxumPath(file): AxumPath<String>,
    headers: HeaderMap,
) -> Response {
    let principal =
        match authorize_rest_collection(&state, &headers, Action::Write, REST_COLLECTION) {
            Ok(principal) => principal,
            Err(denial) => return rest_denial(&state, &headers, Action::Write, denial),
        };
    let (Some(directory), Some(_)) = (package_directory(&state), PackageKind::of_file(&file))
    else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if state.tile_packages.busy(&file) {
        return (StatusCode::CONFLICT, "that package is being written").into_response();
    }
    if std::fs::remove_file(directory.join(&file)).is_err() {
        return StatusCode::NOT_FOUND.into_response();
    }
    emit_rest_success(
        &state,
        &headers,
        &principal,
        Action::Write,
        "tilepackage-deleted",
    );
    StatusCode::OK.into_response()
}

pub(crate) async fn rest_stop(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<u64>,
    headers: HeaderMap,
) -> Response {
    let principal =
        match authorize_rest_collection(&state, &headers, Action::Write, REST_COLLECTION) {
            Ok(principal) => principal,
            Err(denial) => return rest_denial(&state, &headers, Action::Write, denial),
        };
    let found = state
        .tile_packages
        .exports
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .find(|export| export.id == id)
        .cloned();
    let Some(export) = found else {
        return StatusCode::NOT_FOUND.into_response();
    };
    export.cancel.cancel();
    emit_rest_success(
        &state,
        &headers,
        &principal,
        Action::Write,
        "tilepackage-stopped",
    );
    StatusCode::OK.into_response()
}

// ── Serving ──────────────────────────────────────────────────────────────────────────────────

/// The package file named `name` (`.pmtiles` first, then `.mbtiles`).
fn find_package(state: &AppState, name: &str) -> Option<(PathBuf, PackageKind)> {
    if !valid_name(name) {
        return None;
    }
    let directory = package_directory(state)?;
    [PackageKind::PmTiles, PackageKind::MbTiles]
        .into_iter()
        .map(|kind| (directory.join(format!("{name}.{}", kind.extension())), kind))
        .find(|(path, _)| path.is_file())
}

/// Whether the caller may read the package's layer over WMTS.
fn may_read(state: &AppState, headers: &HeaderMap, layer: &str) -> Result<(), StatusCode> {
    let Ok(principal) = state.authenticator.authenticate(headers) else {
        return Err(StatusCode::UNAUTHORIZED);
    };
    let (workspace, local) = layer
        .split_once(':')
        .map_or((None, layer), |(workspace, local)| {
            (Some(workspace.to_owned()), local)
        });
    let resource = SecuredResource {
        service: "WMTS".to_owned(),
        workspace,
        layer: Some(local.to_owned()),
    };
    match state
        .policy
        .authorize(principal.as_ref(), Action::Read, &resource)
    {
        tastegeo_security::Decision::Allow => Ok(()),
        tastegeo_security::Decision::Deny(tastegeo_security::DenyReason::Unauthenticated) => {
            Err(StatusCode::UNAUTHORIZED)
        }
        tastegeo_security::Decision::Deny(_) => Err(StatusCode::FORBIDDEN),
    }
}

pub(crate) async fn serve_tile(
    State(state): State<AppState>,
    AxumPath((name, zoom, x, y)): AxumPath<(String, u8, u32, String)>,
    headers: HeaderMap,
) -> Response {
    let y = y.split('.').next().unwrap_or_default();
    let (Ok(y), Some((path, kind))) = (y.parse::<u32>(), find_package(&state, &name)) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if zoom > 30 || x >= 1_u32 << zoom || y >= 1_u32 << zoom {
        return StatusCode::NOT_FOUND.into_response();
    }
    let read = tokio::task::spawn_blocking(move || {
        let described = package_metadata(&path, kind);
        let tile = match kind {
            PackageKind::PmTiles => {
                pmtiles_tile(&path, zoom, x, y).map_err(|error| error.to_string())
            }
            PackageKind::MbTiles => mbtiles_tile(&path, zoom, x, y),
        };
        (described, tile)
    })
    .await;
    let Ok((Some((layer, format, ..)), tile)) = read else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if let Err(status) = may_read(&state, &headers, &layer) {
        return status.into_response();
    }
    match tile {
        Ok(Some(bytes)) => {
            let mut response = (
                StatusCode::OK,
                [
                    (axum::http::header::CONTENT_TYPE, format.mime()),
                    (axum::http::header::CACHE_CONTROL, "public, max-age=3600"),
                ],
                bytes.clone(),
            )
                .into_response();
            if format == TileFormat::Mvt && bytes.starts_with(&[0x1f, 0x8b]) {
                response.headers_mut().insert(
                    axum::http::header::CONTENT_ENCODING,
                    axum::http::HeaderValue::from_static("gzip"),
                );
            }
            response
        }
        Ok(None) => StatusCode::NO_CONTENT.into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `/tiles/{name}.json`: the package's `TileJSON`, with this server's XYZ address.
pub(crate) async fn serve_tilejson(
    State(state): State<AppState>,
    AxumPath(file): AxumPath<String>,
    headers: HeaderMap,
) -> Response {
    let Some(name) = file.strip_suffix(".json") else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some((path, kind)) = find_package(&state, name) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(Some((layer, format, min_zoom, max_zoom))) =
        tokio::task::spawn_blocking(move || package_metadata(&path, kind)).await
    else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if let Err(status) = may_read(&state, &headers, &layer) {
        return status.into_response();
    }
    let host = headers
        .get(axum::http::header::HOST)
        .and_then(|value| value.to_str().ok())
        .filter(|host| {
            host.chars().all(|character| {
                character.is_ascii_alphanumeric()
                    || matches!(character, '.' | ':' | '-' | '[' | ']')
            })
        })
        .unwrap_or("localhost");
    let extension = match format {
        TileFormat::Png => "png",
        TileFormat::Jpeg => "jpg",
        TileFormat::Mvt => "pbf",
    };
    bounded_json(
        &serde_json::json!({
            "tilejson": "3.0.0",
            "name": name,
            "description": layer,
            "scheme": "xyz",
            "minzoom": min_zoom,
            "maxzoom": max_zoom,
            "tiles": [tastegeo_rest_api::web_address(format!("http://{host}/tiles/{name}/{{z}}/{{x}}/{{y}}.{extension}"))],
        }),
        state.limits.max_output_bytes,
    )
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn tile_ids_follow_the_hilbert_curve() {
        assert_eq!(tile_id(0, 0, 0), 0);
        assert_eq!(tile_id(1, 0, 0), 1);
        assert_eq!(tile_id(1, 0, 1), 2);
        assert_eq!(tile_id(1, 1, 1), 3);
        assert_eq!(tile_id(1, 1, 0), 4);
        assert_eq!(tile_id(2, 0, 0), 5);
        assert_eq!(tile_id(20, 0, 0), 366_503_875_925);
    }

    #[test]
    fn directories_round_trip_and_split_into_leaves() {
        // Irregular ids and lengths, so the directory does not compress away.
        let mut seed = 0x2545_f491_u64;
        let mut next = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            seed >> 33
        };
        let mut tile = 0;
        let mut offset = 0;
        let entries = (0..50_000)
            .map(|_| {
                tile += 1 + next() % 1_000;
                let length = u32::try_from(1 + next() % 100_000).unwrap();
                offset += u64::from(length) + next() % 7;
                Entry {
                    tile_id: tile,
                    offset,
                    length,
                    run_length: 1,
                }
            })
            .collect::<Vec<_>>();
        assert_eq!(
            read_directory(&directory_bytes(&entries[..5])).unwrap(),
            entries[..5]
        );
        let (root, leaves) = directories(&entries).unwrap();
        assert!(root.len() <= PMTILES_ROOT_LIMIT);
        assert!(!leaves.is_empty(), "50 000 entries need leaf directories");
        let root = read_directory(&gunzip(&root, 1 << 20).unwrap()).unwrap();
        assert!(root.iter().all(|entry| entry.run_length == 0));
    }

    #[test]
    fn writes_and_reads_pmtiles_and_mbtiles() {
        let directory = tempfile::tempdir().unwrap();
        let mut data = tempfile::tempfile().unwrap();
        data.write_all(b"tile-00tile-10tile-11").unwrap();
        let tiles = [
            (0_u8, 0_u32, 0_u32, 0_u64, 7_u32),
            (1, 1, 0, 7, 7),
            (1, 1, 1, 14, 7),
        ];
        let info = PackageInfo {
            name: "demo".into(),
            layer: "topp:states".into(),
            format: TileFormat::Png,
            min_zoom: 0,
            max_zoom: 1,
            bounds: [-180.0, -85.0, 180.0, 85.0],
        };
        let pmtiles = directory.path().join("demo.pmtiles");
        let entries = tiles
            .iter()
            .map(|&(zoom, x, y, offset, length)| Entry {
                tile_id: tile_id(zoom, x, y),
                offset,
                length,
                run_length: 1,
            })
            .collect();
        write_pmtiles(&pmtiles, &info, entries, &mut data).unwrap();
        assert_eq!(
            pmtiles_tile(&pmtiles, 1, 1, 0).unwrap().as_deref(),
            Some(&b"tile-10"[..])
        );
        assert_eq!(
            pmtiles_tile(&pmtiles, 1, 1, 1).unwrap().as_deref(),
            Some(&b"tile-11"[..])
        );
        assert_eq!(pmtiles_tile(&pmtiles, 1, 0, 0).unwrap(), None);
        assert_eq!(
            package_metadata(&pmtiles, PackageKind::PmTiles),
            Some(("topp:states".into(), TileFormat::Png, 0, 1))
        );
        let mbtiles = directory.path().join("demo.mbtiles");
        write_mbtiles(&mbtiles, &info, &tiles, &mut data).unwrap();
        assert_eq!(
            mbtiles_tile(&mbtiles, 1, 1, 0).unwrap().as_deref(),
            Some(&b"tile-10"[..])
        );
        assert_eq!(
            mbtiles_tile(&mbtiles, 0, 0, 0).unwrap().as_deref(),
            Some(&b"tile-00"[..])
        );
        assert_eq!(mbtiles_tile(&mbtiles, 1, 0, 1).unwrap(), None);
        assert_eq!(
            package_metadata(&mbtiles, PackageKind::MbTiles),
            Some(("topp:states".into(), TileFormat::Png, 0, 1))
        );
        if let Ok(keep) = std::env::var("TASTEGEO_FORMATS_DIR") {
            std::fs::copy(&pmtiles, Path::new(&keep).join("demo.pmtiles")).unwrap();
            std::fs::copy(&mbtiles, Path::new(&keep).join("demo.mbtiles")).unwrap();
        }
    }
}
