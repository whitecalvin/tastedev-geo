#![doc = "Canonical tile keys and a bounded, corruption-detecting file cache."]
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, RwLock};
use std::time::{Duration, Instant, SystemTime};

use fs2::{FileExt, lock_contended_error};
use sha2::{Digest, Sha256};
use tempfile::NamedTempFile;
use thiserror::Error;

/// Stable internal identifier used by workspace wiring and smoke tests.
pub const COMPONENT: &str = "tile_cache";

const MAGIC: &[u8; 8] = b"GRSTILE1";
const HEADER_BYTES: usize = MAGIC.len() + 8 + 32;
const REVISION_MANIFEST: &str = ".revisions.v1";
const MUTATION_LOCK: &str = ".mutation.lock";
/// Per-layer expiry and quota, one `expire_seconds<TAB>max_bytes<TAB>layer` line per layer.
const LAYER_POLICIES: &str = ".layer-policies.v1";
const REVISION_MANIFEST_MAGIC: &[u8; 8] = b"GRSREV01";
const MAX_ACTIVE_REVISIONS: usize = 100_000;
const MAX_KEY_TEXT_BYTES: usize = 4_096;
const MAX_DIMENSIONS: usize = 32;
const DEFAULT_LOCK_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_LOCK_TIMEOUT: Duration = Duration::from_secs(60);
pub const REVISION_DIMENSION: &str = "__geoserver_rs_catalog_revision";

fn increment(counter: &AtomicU64) {
    let _ = counter.try_update(Ordering::Relaxed, Ordering::Relaxed, |value| {
        Some(value.saturating_add(1))
    });
}

struct ExclusiveFileLock<'a>(&'a File);

impl Drop for ExclusiveFileLock<'_> {
    fn drop(&mut self) {
        let _ = FileExt::unlock(self.0);
    }
}

fn open_mutation_lock(root: &Path) -> Result<File, CacheError> {
    let path = root.join(MUTATION_LOCK);
    match path.symlink_metadata() {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
            return Err(CacheError::Unavailable);
        }
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return Err(CacheError::Unavailable),
    }
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .map_err(|_| CacheError::Unavailable)?;
    let path_metadata = path
        .symlink_metadata()
        .map_err(|_| CacheError::Unavailable)?;
    let file_metadata = file.metadata().map_err(|_| CacheError::Unavailable)?;
    if path_metadata.file_type().is_symlink()
        || !path_metadata.is_file()
        || !file_metadata.is_file()
        || path_metadata.len() != 0
        || file_metadata.len() != 0
    {
        return Err(CacheError::Unavailable);
    }
    Ok(file)
}

fn lock_exclusive(file: &File, timeout: Duration) -> Result<ExclusiveFileLock<'_>, CacheError> {
    let deadline = Instant::now()
        .checked_add(timeout)
        .ok_or(CacheError::LimitExceeded)?;
    loop {
        match FileExt::try_lock_exclusive(file) {
            Ok(()) => return Ok(ExclusiveFileLock(file)),
            Err(error) if error.raw_os_error() == lock_contended_error().raw_os_error() => {
                if Instant::now() >= deadline {
                    return Err(CacheError::Unavailable);
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(_) => return Err(CacheError::Unavailable),
        }
    }
}

/// Every value that changes rendered tile bytes participates in the cache key.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TileKey {
    pub layer: String,
    pub style: String,
    pub matrix_set: String,
    pub matrix: String,
    pub row: u32,
    pub column: u32,
    pub format: String,
    pub dimensions: BTreeMap<String, String>,
}

impl TileKey {
    /// Validates the bounded public key contract.
    ///
    /// # Errors
    /// Returns an error for empty, oversized, control-character, or excessive dimension input.
    pub fn validate(&self) -> Result<(), CacheError> {
        for value in [
            self.layer.as_str(),
            self.style.as_str(),
            self.matrix_set.as_str(),
            self.matrix.as_str(),
            self.format.as_str(),
        ] {
            validate_text(value)?;
        }
        if self.dimensions.len() > MAX_DIMENSIONS {
            return Err(CacheError::InvalidKey);
        }
        for (name, value) in &self.dimensions {
            validate_text(name)?;
            validate_text(value)?;
        }
        Ok(())
    }

    fn digest(&self) -> Result<String, CacheError> {
        self.validate()?;
        let mut digest = Sha256::new();
        for value in [
            self.layer.as_bytes(),
            self.style.as_bytes(),
            self.matrix_set.as_bytes(),
            self.matrix.as_bytes(),
            self.format.as_bytes(),
        ] {
            hash_field(&mut digest, value);
        }
        digest.update(self.row.to_be_bytes());
        digest.update(self.column.to_be_bytes());
        for (name, value) in &self.dimensions {
            hash_field(&mut digest, name.as_bytes());
            hash_field(&mut digest, value.as_bytes());
        }
        Ok(hex(&digest.finalize()))
    }

    /// The file name: where the tile is, so an edited area can be cleared, and the digest.
    /// `None` when the matrix does not end in a level number.
    fn file_name(&self, digest: &str) -> Option<String> {
        let level = self.matrix.rsplit(':').next()?.parse::<u8>().ok()?;
        Some(format!(
            "{}-{level}-{}-{}-{digest}.tile",
            matrix_set_id(&self.matrix_set),
            self.row,
            self.column
        ))
    }

    fn layer_digest(&self) -> Result<String, CacheError> {
        validate_text(&self.layer)?;
        Ok(hex(&Sha256::digest(self.layer.as_bytes())))
    }
}

/// Tiles of one level of a matrix set (its cache key), ends included.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileArea {
    pub matrix_set: String,
    pub level: u8,
    pub rows: (u32, u32),
    pub columns: (u32, u32),
}

/// A layer whose tiles were cleared: those showing the area (west, south, east, north in degrees),
/// or all of them.
pub type ClearedLayer = (String, Option<[f64; 4]>);

/// Stable cache failures. Paths, payloads, and backend error text are never exposed.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum CacheError {
    #[error("invalid tile cache key")]
    InvalidKey,
    #[error("tile cache limit exceeded")]
    LimitExceeded,
    #[error("tile cache unavailable")]
    Unavailable,
}

/// Per-layer cache policy; zero means "no limit" for both fields.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LayerPolicy {
    /// Tiles older than this many seconds are treated as missing and rendered again.
    pub expire_seconds: u64,
    /// Bytes the layer may occupy; the oldest tiles of the layer are evicted beyond it.
    pub max_bytes: u64,
}

/// File-backed cache with per-tile and aggregate byte limits.
#[derive(Debug)]
pub struct FileTileCache {
    root: PathBuf,
    max_tile_bytes: usize,
    max_total_bytes: u64,
    hits: AtomicU64,
    misses: AtomicU64,
    errors: AtomicU64,
    writes: AtomicU64,
    write_errors: AtomicU64,
    evictions: AtomicU64,
    occupancy_bytes: AtomicU64,
    mutation_lock: File,
    lock_timeout: Duration,
    mutations: Mutex<RevisionState>,
    policies: RwLock<BTreeMap<String, LayerPolicy>>,
    /// Hits and misses per layer (bounded by [`MAX_LAYER_COUNTERS`]).
    layer_counters: Mutex<BTreeMap<String, (u64, u64)>>,
    /// How many times tiles of a layer were cleared, so a map drawn before is not kept after it.
    epochs: Mutex<BTreeMap<String, u64>>,
    /// What this server cleared since [`Self::take_cleared`]; `None` until a cluster asks for it.
    cleared: Mutex<Option<Vec<ClearedLayer>>>,
}

/// Distinct layers whose hits and misses are counted.
pub const MAX_LAYER_COUNTERS: usize = 500;

#[derive(Debug, Default)]
struct RevisionState {
    active: BTreeMap<String, String>,
    persisted: BTreeMap<[u8; 32], [u8; 32]>,
}

/// Bounded-cardinality process-local cache counters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CacheStats {
    pub hits: u64,
    pub misses: u64,
    pub errors: u64,
    pub writes: u64,
    pub write_errors: u64,
    pub evictions: u64,
    pub occupancy_bytes: u64,
}

impl FileTileCache {
    /// Opens or creates an isolated cache root.
    ///
    /// # Errors
    /// Returns a stable error if limits are zero or the root cannot be safely prepared.
    pub fn open(
        root: impl AsRef<Path>,
        max_tile_bytes: usize,
        max_total_bytes: u64,
    ) -> Result<Self, CacheError> {
        Self::open_with_lock_timeout(root, max_tile_bytes, max_total_bytes, DEFAULT_LOCK_TIMEOUT)
    }

    /// Opens a cache with an explicit bounded wait for the shared-root mutation lock.
    ///
    /// # Errors
    /// Returns a stable error for invalid limits, unsafe storage, or lock timeout.
    pub fn open_with_lock_timeout(
        root: impl AsRef<Path>,
        max_tile_bytes: usize,
        max_total_bytes: u64,
        lock_timeout: Duration,
    ) -> Result<Self, CacheError> {
        if max_tile_bytes == 0 || max_total_bytes == 0 {
            return Err(CacheError::LimitExceeded);
        }
        if lock_timeout.is_zero() || lock_timeout > MAX_LOCK_TIMEOUT {
            return Err(CacheError::LimitExceeded);
        }
        fs::create_dir_all(root.as_ref()).map_err(|_| CacheError::Unavailable)?;
        let root = root
            .as_ref()
            .canonicalize()
            .map_err(|_| CacheError::Unavailable)?;
        if !root.is_dir() {
            return Err(CacheError::Unavailable);
        }
        let mutation_lock = open_mutation_lock(&root)?;
        let (persisted, occupancy_bytes) = {
            let _filesystem_lock = lock_exclusive(&mutation_lock, lock_timeout)?;
            (load_revision_manifest(&root)?, directory_bytes(&root)?)
        };
        if occupancy_bytes > max_total_bytes {
            return Err(CacheError::LimitExceeded);
        }
        let policies = load_layer_policies(&root);
        Ok(Self {
            root,
            max_tile_bytes,
            max_total_bytes,
            hits: AtomicU64::new(0),
            misses: AtomicU64::new(0),
            errors: AtomicU64::new(0),
            writes: AtomicU64::new(0),
            write_errors: AtomicU64::new(0),
            evictions: AtomicU64::new(0),
            occupancy_bytes: AtomicU64::new(occupancy_bytes),
            mutation_lock,
            lock_timeout,
            mutations: Mutex::new(RevisionState {
                active: BTreeMap::new(),
                persisted,
            }),
            policies: RwLock::new(policies),
            layer_counters: Mutex::new(BTreeMap::new()),
            epochs: Mutex::new(BTreeMap::new()),
            cleared: Mutex::new(None),
        })
    }

    /// Returns a verified tile, treating a truncated or checksum-invalid entry as a cache miss.
    /// Corrupt entries are removed so a following request can repopulate them.
    ///
    /// # Errors
    /// Returns a stable error for invalid keys or non-recoverable filesystem failures.
    pub fn get(&self, key: &TileKey) -> Result<Option<Vec<u8>>, CacheError> {
        match self.lookup(key) {
            Ok(Some(payload)) => {
                increment(&self.hits);
                self.count_layer(&key.layer, true);
                Ok(Some(payload))
            }
            Ok(None) => {
                increment(&self.misses);
                self.count_layer(&key.layer, false);
                Ok(None)
            }
            Err(error) => {
                increment(&self.errors);
                Err(error)
            }
        }
    }

    fn lookup(&self, key: &TileKey) -> Result<Option<Vec<u8>>, CacheError> {
        let mut path = self.entry_path(key)?;
        let mut opened = File::open(&path);
        if opened
            .as_ref()
            .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)
        {
            path = self.old_entry_path(key)?;
            opened = File::open(&path);
        }
        let mut file = match opened {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(CacheError::Unavailable),
        };
        let expire = self.layer_policy(&key.layer).expire_seconds;
        if expire > 0 {
            let written = file
                .metadata()
                .and_then(|metadata| metadata.modified())
                .map_err(|_| CacheError::Unavailable)?;
            let age = SystemTime::now()
                .duration_since(written)
                .unwrap_or(Duration::ZERO);
            if age >= Duration::from_secs(expire) {
                drop(file);
                self.remove_entry(&path)?;
                return Ok(None);
            }
        }
        let mut header = [0_u8; HEADER_BYTES];
        if file.read_exact(&mut header).is_err() || &header[..MAGIC.len()] != MAGIC {
            self.remove_entry(&path)?;
            return Ok(None);
        }
        let length_offset = MAGIC.len();
        let length = u64::from_be_bytes(
            header[length_offset..length_offset + 8]
                .try_into()
                .map_err(|_| CacheError::Unavailable)?,
        );
        if length > self.max_tile_bytes as u64 {
            self.remove_entry(&path)?;
            return Ok(None);
        }
        let length = usize::try_from(length).map_err(|_| CacheError::LimitExceeded)?;
        let mut payload = Vec::with_capacity(length);
        file.take(length as u64 + 1)
            .read_to_end(&mut payload)
            .map_err(|_| CacheError::Unavailable)?;
        let checksum_offset = length_offset + 8;
        if payload.len() != length
            || Sha256::digest(&payload).as_slice() != &header[checksum_offset..checksum_offset + 32]
        {
            self.remove_entry(&path)?;
            return Ok(None);
        }
        Ok(Some(payload))
    }

    /// Atomically publishes a verified tile without exceeding configured quotas.
    ///
    /// # Errors
    /// Returns a stable error for invalid input, quota exhaustion, or storage failure.
    pub fn put(&self, key: &TileKey, payload: &[u8]) -> Result<(), CacheError> {
        self.put_since(key, payload, self.epoch(&key.layer))
    }

    /// Like [`Self::put`], but keeps nothing when tiles of the layer were cleared after `epoch`
    /// was read: the tile may have been drawn from the data before the change.
    ///
    /// # Errors
    /// Returns a stable error for invalid input, quota exhaustion, or storage failure.
    pub fn put_since(&self, key: &TileKey, payload: &[u8], epoch: u64) -> Result<(), CacheError> {
        let result = self.publish(key, payload, epoch);
        if result.is_err() {
            increment(&self.write_errors);
        }
        result
    }

    /// Read before drawing a tile of `layer`, for [`Self::put_since`].
    #[must_use]
    pub fn epoch(&self, layer: &str) -> u64 {
        self.epochs
            .lock()
            .map_or(0, |epochs| epochs.get(layer).copied().unwrap_or(0))
    }

    /// Call while holding `mutations`.
    fn next_epoch(&self, layer: &str) -> Result<(), CacheError> {
        let mut epochs = self.epochs.lock().map_err(|_| CacheError::Unavailable)?;
        *epochs.entry(layer.to_owned()).or_default() += 1;
        Ok(())
    }

    /// Starts keeping what this server clears, for the other servers of a cluster.
    pub fn record_cleared(&self) {
        if let Ok(mut cleared) = self.cleared.lock() {
            cleared.get_or_insert_default();
        }
    }

    /// Notes a clearing the other servers have to repeat.
    pub fn note_cleared(&self, layer: &str, area: Option<[f64; 4]>) {
        if let Ok(mut cleared) = self.cleared.lock()
            && let Some(cleared) = cleared.as_mut()
        {
            cleared.push((layer.to_owned(), area));
        }
    }

    /// What this server cleared since the last call.
    #[must_use]
    pub fn take_cleared(&self) -> Vec<ClearedLayer> {
        self.cleared
            .lock()
            .ok()
            .and_then(|mut cleared| cleared.as_mut().map(std::mem::take))
            .unwrap_or_default()
    }

    fn publish(&self, key: &TileKey, payload: &[u8], epoch: u64) -> Result<(), CacheError> {
        if payload.is_empty() || payload.len() > self.max_tile_bytes {
            return Err(CacheError::LimitExceeded);
        }
        let path = self.entry_path(key)?;
        if path.exists() && self.lookup(key)?.is_some() {
            return Ok(());
        }
        let mut active_revisions = self.mutations.lock().map_err(|_| CacheError::Unavailable)?;
        let _filesystem_lock = lock_exclusive(&self.mutation_lock, self.lock_timeout)?;
        if self.epoch(&key.layer) != epoch {
            return Ok(());
        }
        active_revisions.persisted = load_revision_manifest(&self.root)?;
        if !revision_is_active(&active_revisions.active, key) {
            return Ok(());
        }
        if !revision_is_persisted_active(&active_revisions.persisted, key) {
            return Ok(());
        }
        if path.exists() {
            return Ok(());
        }
        let new_bytes =
            u64::try_from(HEADER_BYTES + payload.len()).map_err(|_| CacheError::LimitExceeded)?;
        let mut current = directory_bytes(&self.root)?;
        self.occupancy_bytes.store(current, Ordering::Relaxed);
        self.evict_until_fits(&path, &mut current, new_bytes)?;
        let parent = path.parent().ok_or(CacheError::Unavailable)?;
        fs::create_dir_all(parent).map_err(|_| CacheError::Unavailable)?;
        let mut temporary = NamedTempFile::new_in(parent).map_err(|_| CacheError::Unavailable)?;
        temporary
            .write_all(MAGIC)
            .and_then(|()| temporary.write_all(&(payload.len() as u64).to_be_bytes()))
            .and_then(|()| temporary.write_all(&Sha256::digest(payload)))
            .and_then(|()| temporary.write_all(payload))
            .and_then(|()| temporary.as_file().sync_all())
            .map_err(|_| CacheError::Unavailable)?;
        if temporary.persist(&path).is_err() && self.lookup(key)?.is_none() {
            return Err(CacheError::Unavailable);
        }
        sync_directory(parent)?;
        increment(&self.writes);
        self.occupancy_bytes
            .store(current.saturating_add(new_bytes), Ordering::Relaxed);
        let max_bytes = self.layer_policy(&key.layer).max_bytes;
        if max_bytes > 0 {
            self.evict_layer_until_fits(parent, max_bytes, Some(&path))?;
        }
        Ok(())
    }

    fn count_layer(&self, layer: &str, hit: bool) {
        let Ok(mut counters) = self.layer_counters.lock() else {
            return;
        };
        if !counters.contains_key(layer) && counters.len() >= MAX_LAYER_COUNTERS {
            return;
        }
        let entry = counters.entry(layer.to_owned()).or_default();
        if hit {
            entry.0 = entry.0.saturating_add(1);
        } else {
            entry.1 = entry.1.saturating_add(1);
        }
    }

    /// Cache hits and misses per layer since the cache was opened: layer → (hits, misses).
    #[must_use]
    pub fn layer_counters(&self) -> BTreeMap<String, (u64, u64)> {
        self.layer_counters
            .lock()
            .map(|counters| counters.clone())
            .unwrap_or_default()
    }

    /// The expiry and quota of a layer (zeros when none is set).
    #[must_use]
    pub fn layer_policy(&self, layer: &str) -> LayerPolicy {
        self.policies
            .read()
            .map(|policies| policies.get(layer).copied().unwrap_or_default())
            .unwrap_or_default()
    }

    /// Sets (or clears, with zeros) the expiry and quota of a layer, persists them in the cache
    /// root and trims the layer to the new quota at once.
    ///
    /// # Errors
    /// Returns a stable error for an invalid layer or filesystem failure.
    pub fn set_layer_policy(&self, layer: &str, policy: LayerPolicy) -> Result<(), CacheError> {
        validate_text(layer)?;
        let _mutation = self.mutations.lock().map_err(|_| CacheError::Unavailable)?;
        let _filesystem_lock = lock_exclusive(&self.mutation_lock, self.lock_timeout)?;
        let snapshot = {
            let mut policies = self.policies.write().map_err(|_| CacheError::Unavailable)?;
            if policy == LayerPolicy::default() {
                policies.remove(layer);
            } else {
                policies.insert(layer.to_owned(), policy);
            }
            policies.clone()
        };
        persist_layer_policies(&self.root, &snapshot)?;
        if policy.max_bytes > 0 {
            let directory = self.root.join(hex(&Sha256::digest(layer.as_bytes())));
            if directory.is_dir() {
                self.evict_layer_until_fits(&directory, policy.max_bytes, None)?;
            }
        }
        Ok(())
    }

    /// Removes the oldest tiles of one layer directory until it fits `max_bytes`, keeping `keep`.
    fn evict_layer_until_fits(
        &self,
        directory: &Path,
        max_bytes: u64,
        keep: Option<&Path>,
    ) -> Result<(), CacheError> {
        let mut entries = tile_entries(directory)?;
        let mut used = entries.iter().map(|(_, _, bytes)| *bytes).sum::<u64>();
        if used <= max_bytes {
            return Ok(());
        }
        entries.sort_by(|left, right| left.0.cmp(&right.0).then_with(|| left.1.cmp(&right.1)));
        for (_, path, bytes) in entries {
            if used <= max_bytes {
                break;
            }
            if Some(path.as_path()) != keep && remove_file_if_present(&path)? {
                used = used.saturating_sub(bytes);
                increment(&self.evictions);
                let _ = self.occupancy_bytes.try_update(
                    Ordering::Relaxed,
                    Ordering::Relaxed,
                    |current| Some(current.saturating_sub(bytes)),
                );
            }
        }
        sync_directory(directory)
    }

    /// Returns a consistent-enough monotonic snapshot for operational metrics.
    #[must_use]
    pub fn stats(&self) -> CacheStats {
        CacheStats {
            hits: self.hits.load(Ordering::Relaxed),
            misses: self.misses.load(Ordering::Relaxed),
            errors: self.errors.load(Ordering::Relaxed),
            writes: self.writes.load(Ordering::Relaxed),
            write_errors: self.write_errors.load(Ordering::Relaxed),
            evictions: self.evictions.load(Ordering::Relaxed),
            occupancy_bytes: self.occupancy_bytes.load(Ordering::Relaxed),
        }
    }

    /// Atomically activates the complete layer revision set and removes entries belonging to
    /// revisions that were active in this process before the transition. A late publisher using
    /// an inactive revision is subsequently accepted as a no-op.
    ///
    /// # Errors
    /// Returns a stable error for invalid revision identifiers or filesystem failures.
    pub fn activate_revisions(
        &self,
        revisions: &BTreeMap<String, String>,
    ) -> Result<(), CacheError> {
        if revisions.len() > MAX_ACTIVE_REVISIONS {
            return Err(CacheError::LimitExceeded);
        }
        for (layer, revision) in revisions {
            validate_text(layer)?;
            validate_text(revision)?;
        }
        let next_persisted = revision_digest_map(revisions);
        let mut state = self.mutations.lock().map_err(|_| CacheError::Unavailable)?;
        let _filesystem_lock = lock_exclusive(&self.mutation_lock, self.lock_timeout)?;
        let on_disk = load_revision_manifest(&self.root)?;
        let process_active = revision_digest_map(&state.active);
        if ((!state.active.is_empty() && process_active != on_disk) || on_disk != state.persisted)
            && on_disk != next_persisted
        {
            return Err(CacheError::Unavailable);
        }
        state.persisted = on_disk;
        for layer_digest in state
            .persisted
            .iter()
            .filter(|(layer, revision)| next_persisted.get(*layer) != Some(*revision))
            .map(|(layer, _)| *layer)
            .collect::<Vec<_>>()
        {
            remove_layer_digest_directory(&self.root, &layer_digest)?;
        }
        persist_revision_manifest(&self.root, &next_persisted)?;
        state.active = revisions.clone();
        state.persisted = next_persisted;
        self.occupancy_bytes
            .store(directory_bytes(&self.root)?, Ordering::Relaxed);
        Ok(())
    }

    /// Invalidates every cached variant of a layer while leaving other layers intact.
    ///
    /// # Errors
    /// Returns a stable error for an invalid layer or filesystem failure.
    pub fn invalidate_layer(&self, layer: &str) -> Result<(), CacheError> {
        validate_text(layer)?;
        let _mutation = self.mutations.lock().map_err(|_| CacheError::Unavailable)?;
        let _filesystem_lock = lock_exclusive(&self.mutation_lock, self.lock_timeout)?;
        self.next_epoch(layer)?;
        if remove_layer_directory(&self.root, layer)? {
            sync_directory(&self.root)?;
        }
        self.occupancy_bytes
            .store(directory_bytes(&self.root)?, Ordering::Relaxed);
        Ok(())
    }

    /// Clears the tiles of a layer inside `areas`, in every style, format and dimension, and the
    /// tiles older versions stored, whose place is unknown.
    ///
    /// # Errors
    /// Returns a stable error for an invalid layer or filesystem failure.
    pub fn invalidate_areas(&self, layer: &str, areas: &[TileArea]) -> Result<(), CacheError> {
        validate_text(layer)?;
        let _mutation = self.mutations.lock().map_err(|_| CacheError::Unavailable)?;
        let _filesystem_lock = lock_exclusive(&self.mutation_lock, self.lock_timeout)?;
        self.next_epoch(layer)?;
        let mut wanted = BTreeMap::<(String, u8), Vec<&TileArea>>::new();
        for area in areas {
            wanted
                .entry((matrix_set_id(&area.matrix_set), area.level))
                .or_default()
                .push(area);
        }
        let directory = self.root.join(hex(&Sha256::digest(layer.as_bytes())));
        let entries = match fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(_) => return Err(CacheError::Unavailable),
        };
        let mut freed = 0_u64;
        for entry in entries {
            let entry = entry.map_err(|_| CacheError::Unavailable)?;
            let name = entry.file_name();
            let Some(name) = name.to_str().filter(|name| {
                Path::new(name)
                    .extension()
                    .is_some_and(|extension| extension == "tile")
            }) else {
                continue;
            };
            let outside = tile_place(name).is_some_and(|(set, level, row, column)| {
                !wanted.get(&(set, level)).is_some_and(|areas| {
                    areas.iter().any(|area| {
                        (area.rows.0..=area.rows.1).contains(&row)
                            && (area.columns.0..=area.columns.1).contains(&column)
                    })
                })
            });
            if outside {
                continue;
            }
            let path = entry.path();
            let bytes = file_bytes(&path)?;
            if remove_file_if_present(&path)? {
                freed = freed.saturating_add(bytes);
            }
        }
        let _ = self
            .occupancy_bytes
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |current| {
                Some(current.saturating_sub(freed))
            });
        sync_directory(&directory)
    }

    /// Bytes stored for one layer (every style, matrix set, format and revision).
    /// Returns zero when nothing of the layer is cached yet.
    ///
    /// # Errors
    /// Returns a stable error for an invalid layer or unsafe storage.
    pub fn layer_bytes(&self, layer: &str) -> Result<u64, CacheError> {
        validate_text(layer)?;
        let directory = self.root.join(hex(&Sha256::digest(layer.as_bytes())));
        match directory.symlink_metadata() {
            Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
                Err(CacheError::Unavailable)
            }
            Ok(_) => directory_bytes(&directory),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(0),
            Err(_) => Err(CacheError::Unavailable),
        }
    }

    /// Configured per-tile and aggregate byte limits.
    #[must_use]
    pub const fn limits(&self) -> (usize, u64) {
        (self.max_tile_bytes, self.max_total_bytes)
    }

    fn entry_path(&self, key: &TileKey) -> Result<PathBuf, CacheError> {
        match key.file_name(&key.digest()?) {
            Some(name) => Ok(self.root.join(key.layer_digest()?).join(name)),
            None => self.old_entry_path(key),
        }
    }

    /// Where versions up to 0.3.3 stored the tile.
    fn old_entry_path(&self, key: &TileKey) -> Result<PathBuf, CacheError> {
        Ok(self
            .root
            .join(key.layer_digest()?)
            .join(format!("{}.tile", key.digest()?)))
    }

    fn evict_until_fits(
        &self,
        target: &Path,
        current: &mut u64,
        new_bytes: u64,
    ) -> Result<(), CacheError> {
        if new_bytes > self.max_total_bytes {
            return Err(CacheError::LimitExceeded);
        }
        let mut entries = tile_entries(&self.root)?;
        entries.sort_by(|left, right| left.0.cmp(&right.0).then_with(|| left.1.cmp(&right.1)));
        for (_, path, bytes) in entries {
            if current.saturating_add(new_bytes) <= self.max_total_bytes {
                break;
            }
            if path != target && remove_file_if_present(&path)? {
                *current = current.saturating_sub(bytes);
                increment(&self.evictions);
                sync_directory(path.parent().ok_or(CacheError::Unavailable)?)?;
            }
        }
        if current.saturating_add(new_bytes) > self.max_total_bytes {
            return Err(CacheError::LimitExceeded);
        }
        Ok(())
    }

    fn remove_entry(&self, path: &Path) -> Result<(), CacheError> {
        let _mutation = self.mutations.lock().map_err(|_| CacheError::Unavailable)?;
        let _filesystem_lock = lock_exclusive(&self.mutation_lock, self.lock_timeout)?;
        let bytes = file_bytes(path)?;
        if remove_file_if_present(path)? {
            let _ =
                self.occupancy_bytes
                    .try_update(Ordering::Relaxed, Ordering::Relaxed, |current| {
                        Some(current.saturating_sub(bytes))
                    });
        }
        Ok(())
    }
}

/// The matrix set part of a tile file name.
fn matrix_set_id(matrix_set: &str) -> String {
    hex(&Sha256::digest(matrix_set.as_bytes())[..8])
}

/// Matrix set, level, row and column of a tile file name; `None` for names of older versions.
fn tile_place(name: &str) -> Option<(String, u8, u32, u32)> {
    let mut parts = name.split('-');
    let place = (
        parts.next()?.to_owned(),
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    );
    parts.next().is_some().then_some(place)
}

fn revision_is_active(active: &BTreeMap<String, String>, key: &TileKey) -> bool {
    active
        .get(&key.layer)
        .is_none_or(|revision| key.dimensions.get(REVISION_DIMENSION) == Some(revision))
}

fn revision_is_persisted_active(persisted: &BTreeMap<[u8; 32], [u8; 32]>, key: &TileKey) -> bool {
    let layer: [u8; 32] = Sha256::digest(key.layer.as_bytes()).into();
    persisted.get(&layer).is_none_or(|revision| {
        key.dimensions
            .get(REVISION_DIMENSION)
            .is_some_and(|value| Sha256::digest(value.as_bytes()).as_slice() == revision)
    })
}

fn remove_layer_directory(root: &Path, layer: &str) -> Result<bool, CacheError> {
    remove_layer_digest_directory(root, &Sha256::digest(layer.as_bytes()).into())
}

fn remove_layer_digest_directory(root: &Path, layer_digest: &[u8; 32]) -> Result<bool, CacheError> {
    let directory = root.join(hex(layer_digest));
    match directory.symlink_metadata() {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() || !metadata.is_dir() {
                return Err(CacheError::Unavailable);
            }
            fs::remove_dir_all(directory).map_err(|_| CacheError::Unavailable)?;
            Ok(true)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err(CacheError::Unavailable),
    }
}

fn revision_digest_map(revisions: &BTreeMap<String, String>) -> BTreeMap<[u8; 32], [u8; 32]> {
    revisions
        .iter()
        .map(|(layer, revision)| {
            (
                Sha256::digest(layer.as_bytes()).into(),
                Sha256::digest(revision.as_bytes()).into(),
            )
        })
        .collect()
}

fn load_revision_manifest(root: &Path) -> Result<BTreeMap<[u8; 32], [u8; 32]>, CacheError> {
    let path = root.join(REVISION_MANIFEST);
    let metadata = match path.symlink_metadata() {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(_) => return Err(CacheError::Unavailable),
    };
    let max_bytes = 8_u64 + 4 + (MAX_ACTIVE_REVISIONS as u64 * 64) + 32;
    if metadata.file_type().is_symlink()
        || !metadata.is_file()
        || metadata.len() < 44
        || metadata.len() > max_bytes
    {
        return Err(CacheError::Unavailable);
    }
    let modified = metadata.modified().map_err(|_| CacheError::Unavailable)?;
    let bytes = fs::read(path).map_err(|_| CacheError::Unavailable)?;
    let after = root
        .join(REVISION_MANIFEST)
        .symlink_metadata()
        .map_err(|_| CacheError::Unavailable)?;
    if after.file_type().is_symlink()
        || !after.is_file()
        || after.len() != metadata.len()
        || after.modified().ok() != Some(modified)
        || u64::try_from(bytes.len()).ok() != Some(metadata.len())
        || bytes.get(..8) != Some(REVISION_MANIFEST_MAGIC.as_slice())
    {
        return Err(CacheError::Unavailable);
    }
    let count = u32::from_be_bytes(
        bytes
            .get(8..12)
            .ok_or(CacheError::Unavailable)?
            .try_into()
            .map_err(|_| CacheError::Unavailable)?,
    ) as usize;
    if count > MAX_ACTIVE_REVISIONS {
        return Err(CacheError::Unavailable);
    }
    let records_bytes = count.checked_mul(64).ok_or(CacheError::Unavailable)?;
    let checksum_offset = 12_usize
        .checked_add(records_bytes)
        .ok_or(CacheError::Unavailable)?;
    if bytes.len() != checksum_offset + 32
        || Sha256::digest(&bytes[..checksum_offset]).as_slice() != &bytes[checksum_offset..]
    {
        return Err(CacheError::Unavailable);
    }
    let mut revisions = BTreeMap::new();
    for record in bytes[12..checksum_offset].as_chunks::<64>().0 {
        let layer = record[..32]
            .try_into()
            .map_err(|_| CacheError::Unavailable)?;
        let revision = record[32..]
            .try_into()
            .map_err(|_| CacheError::Unavailable)?;
        if revisions.insert(layer, revision).is_some() {
            return Err(CacheError::Unavailable);
        }
    }
    Ok(revisions)
}

fn persist_revision_manifest(
    root: &Path,
    revisions: &BTreeMap<[u8; 32], [u8; 32]>,
) -> Result<(), CacheError> {
    let count = u32::try_from(revisions.len()).map_err(|_| CacheError::LimitExceeded)?;
    let mut bytes = Vec::with_capacity(12 + revisions.len() * 64 + 32);
    bytes.extend_from_slice(REVISION_MANIFEST_MAGIC);
    bytes.extend_from_slice(&count.to_be_bytes());
    for (layer, revision) in revisions {
        bytes.extend_from_slice(layer);
        bytes.extend_from_slice(revision);
    }
    let checksum = Sha256::digest(&bytes);
    bytes.extend_from_slice(&checksum);
    let path = root.join(REVISION_MANIFEST);
    match path.symlink_metadata() {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
            return Err(CacheError::Unavailable);
        }
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return Err(CacheError::Unavailable),
    }
    let mut temporary = NamedTempFile::new_in(root).map_err(|_| CacheError::Unavailable)?;
    temporary
        .write_all(&bytes)
        .and_then(|()| temporary.as_file().sync_all())
        .map_err(|_| CacheError::Unavailable)?;
    temporary
        .persist(path)
        .map_err(|_| CacheError::Unavailable)?;
    sync_directory(root)
}

fn load_layer_policies(root: &Path) -> BTreeMap<String, LayerPolicy> {
    let Ok(text) = fs::read_to_string(root.join(LAYER_POLICIES)) else {
        return BTreeMap::new();
    };
    text.lines()
        .filter_map(|line| {
            let mut fields = line.splitn(3, '\t');
            let expire_seconds = fields.next()?.parse().ok()?;
            let max_bytes = fields.next()?.parse().ok()?;
            let layer = fields.next()?;
            validate_text(layer).ok()?;
            Some((
                layer.to_owned(),
                LayerPolicy {
                    expire_seconds,
                    max_bytes,
                },
            ))
        })
        .collect()
}

fn persist_layer_policies(
    root: &Path,
    policies: &BTreeMap<String, LayerPolicy>,
) -> Result<(), CacheError> {
    use std::fmt::Write as _;
    let mut text = String::new();
    for (layer, policy) in policies {
        writeln!(
            text,
            "{}\t{}\t{layer}",
            policy.expire_seconds, policy.max_bytes
        )
        .map_err(|_| CacheError::Unavailable)?;
    }
    let mut temporary = NamedTempFile::new_in(root).map_err(|_| CacheError::Unavailable)?;
    temporary
        .write_all(text.as_bytes())
        .and_then(|()| temporary.as_file().sync_all())
        .map_err(|_| CacheError::Unavailable)?;
    temporary
        .persist(root.join(LAYER_POLICIES))
        .map_err(|_| CacheError::Unavailable)?;
    sync_directory(root)
}

fn validate_text(value: &str) -> Result<(), CacheError> {
    if value.is_empty() || value.len() > MAX_KEY_TEXT_BYTES || value.chars().any(char::is_control) {
        Err(CacheError::InvalidKey)
    } else {
        Ok(())
    }
}

fn hash_field(digest: &mut Sha256, value: &[u8]) {
    digest.update((value.len() as u64).to_be_bytes());
    digest.update(value);
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(
        String::with_capacity(bytes.len() * 2),
        |mut output, byte| {
            write!(output, "{byte:02x}").expect("writing to a String cannot fail");
            output
        },
    )
}

fn directory_bytes(root: &Path) -> Result<u64, CacheError> {
    let mut total = 0_u64;
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(directory).map_err(|_| CacheError::Unavailable)? {
            let entry = entry.map_err(|_| CacheError::Unavailable)?;
            let metadata = entry
                .path()
                .symlink_metadata()
                .map_err(|_| CacheError::Unavailable)?;
            if metadata.file_type().is_symlink() {
                return Err(CacheError::Unavailable);
            }
            if metadata.is_dir() {
                pending.push(entry.path());
            } else if metadata.is_file()
                && entry.path() != root.join(REVISION_MANIFEST)
                && entry.path() != root.join(MUTATION_LOCK)
                && entry.path() != root.join(LAYER_POLICIES)
            {
                total = total.saturating_add(metadata.len());
            }
        }
    }
    Ok(total)
}

fn tile_entries(root: &Path) -> Result<Vec<(SystemTime, PathBuf, u64)>, CacheError> {
    let mut entries = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(directory).map_err(|_| CacheError::Unavailable)? {
            let path = entry.map_err(|_| CacheError::Unavailable)?.path();
            let metadata = path
                .symlink_metadata()
                .map_err(|_| CacheError::Unavailable)?;
            if metadata.file_type().is_symlink() {
                return Err(CacheError::Unavailable);
            }
            if metadata.is_dir() {
                pending.push(path);
            } else if metadata.is_file() && path.extension().is_some_and(|value| value == "tile") {
                entries.push((
                    metadata.modified().map_err(|_| CacheError::Unavailable)?,
                    path,
                    metadata.len(),
                ));
            }
        }
    }
    Ok(entries)
}

fn file_bytes(path: &Path) -> Result<u64, CacheError> {
    match path.symlink_metadata() {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() || !metadata.is_file() {
                Err(CacheError::Unavailable)
            } else {
                Ok(metadata.len())
            }
        }
        Err(error) => {
            if error.kind() == std::io::ErrorKind::NotFound {
                Ok(0)
            } else {
                Err(CacheError::Unavailable)
            }
        }
    }
}

fn remove_file_if_present(path: &Path) -> Result<bool, CacheError> {
    match fs::remove_file(path) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err(CacheError::Unavailable),
    }
}

#[cfg_attr(not(unix), allow(clippy::unnecessary_wraps))]
fn sync_directory(path: &Path) -> Result<(), CacheError> {
    #[cfg(unix)]
    File::open(path)
        .and_then(|directory| directory.sync_all())
        .map_err(|_| CacheError::Unavailable)?;
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct OwnedChild(std::process::Child);

    impl Drop for OwnedChild {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    #[cfg(windows)]
    struct DeniedWriteAcl {
        root: PathBuf,
        principal: String,
        restored: bool,
    }

    #[cfg(windows)]
    impl DeniedWriteAcl {
        fn restore(&mut self) -> bool {
            let removed = std::process::Command::new("icacls")
                .arg(&self.root)
                .args(["/remove:d", &self.principal, "/T", "/C", "/Q"])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .is_ok_and(|status| status.success());
            let reset = std::process::Command::new("icacls")
                .arg(&self.root)
                .args(["/reset", "/T", "/C", "/Q"])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .is_ok_and(|status| status.success());
            self.restored = removed && reset;
            self.restored
        }
    }

    #[cfg(windows)]
    impl Drop for DeniedWriteAcl {
        fn drop(&mut self) {
            if !self.restored {
                let _ = self.restore();
            }
        }
    }

    #[cfg(windows)]
    fn deny_current_principal_write(root: &Path) -> DeniedWriteAcl {
        let output = std::process::Command::new("whoami")
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .output()
            .unwrap();
        assert!(output.status.success());
        let principal = String::from_utf8(output.stdout).unwrap().trim().to_owned();
        assert!(!principal.is_empty() && !principal.chars().any(char::is_control));
        let permission = format!("{principal}:(OI)(CI)(W)");
        let status = std::process::Command::new("icacls")
            .arg(root)
            .args(["/deny", &permission, "/C", "/Q"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap();
        assert!(status.success());
        DeniedWriteAcl {
            root: root.to_path_buf(),
            principal,
            restored: false,
        }
    }

    fn spawn_lock_child(root: &Path) -> OwnedChild {
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "tests::subprocess_lock_holder", "--nocapture"])
            .env("GEOSERVER_RS_TEST_CACHE_LOCK_ROOT", root)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let child = OwnedChild(child);
        let ready = root.join(".test-lock-ready");
        let deadline = Instant::now() + Duration::from_secs(5);
        while !ready.is_file() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(ready.is_file());
        fs::remove_file(ready).unwrap();
        child
    }

    fn key(layer: &str, style: &str) -> TileKey {
        TileKey {
            layer: layer.to_owned(),
            style: style.to_owned(),
            matrix_set: "EPSG:3857".to_owned(),
            matrix: "7".to_owned(),
            row: 11,
            column: 12,
            format: "image/png".to_owned(),
            dimensions: BTreeMap::from([("TIME".to_owned(), "2026-08-08".to_owned())]),
        }
    }

    #[test]
    fn canonical_key_separates_fields_and_sorted_dimensions() {
        let first = key("ab", "c");
        let second = key("a", "bc");
        assert_ne!(first.digest().unwrap(), second.digest().unwrap());
        let mut reordered = first.clone();
        reordered.dimensions = [("TIME".to_owned(), "2026-08-08".to_owned())]
            .into_iter()
            .collect();
        assert_eq!(first.digest().unwrap(), reordered.digest().unwrap());
        let mut changed = first.clone();
        changed.row += 1;
        assert_ne!(first.digest().unwrap(), changed.digest().unwrap());
    }

    #[test]
    fn layer_policies_expire_tiles_trim_the_layer_and_persist() {
        let root = tempfile::tempdir().unwrap();
        let cache = FileTileCache::open(root.path(), 1024, 1024 * 1024).unwrap();
        let tile = |layer: &str, column: u32| TileKey {
            layer: layer.into(),
            style: "default".into(),
            matrix_set: "EPSG:900913".into(),
            matrix: "EPSG:900913:3".into(),
            row: 0,
            column,
            format: "image/png".into(),
            dimensions: BTreeMap::new(),
        };
        assert_eq!(cache.layer_policy("roads"), LayerPolicy::default());
        assert!(cache.get(&tile("roads", 9)).unwrap().is_none());
        assert_eq!(cache.layer_counters()["roads"], (0, 1));
        for column in 0..4 {
            cache.put(&tile("roads", column), &[7; 100]).unwrap();
            std::thread::sleep(Duration::from_millis(15));
        }
        cache.put(&tile("rivers", 0), &[7; 100]).unwrap();
        let per_tile = (HEADER_BYTES + 100) as u64;
        // A quota of two tiles keeps the two newest tiles of the layer, other layers stay.
        cache
            .set_layer_policy(
                "roads",
                LayerPolicy {
                    expire_seconds: 0,
                    max_bytes: per_tile * 2,
                },
            )
            .unwrap();
        assert_eq!(cache.layer_bytes("roads").unwrap(), per_tile * 2);
        assert!(cache.get(&tile("roads", 0)).unwrap().is_none());
        assert!(cache.get(&tile("roads", 3)).unwrap().is_some());
        assert!(cache.get(&tile("rivers", 0)).unwrap().is_some());
        // Writing beyond the quota evicts the oldest again.
        cache.put(&tile("roads", 5), &[7; 100]).unwrap();
        assert_eq!(cache.layer_bytes("roads").unwrap(), per_tile * 2);
        assert!(cache.get(&tile("roads", 5)).unwrap().is_some());
        // Expiry treats old tiles as missing and removes them.
        cache
            .set_layer_policy(
                "rivers",
                LayerPolicy {
                    expire_seconds: 1,
                    max_bytes: 0,
                },
            )
            .unwrap();
        assert!(cache.get(&tile("rivers", 0)).unwrap().is_some());
        std::thread::sleep(Duration::from_millis(1100));
        assert!(cache.get(&tile("rivers", 0)).unwrap().is_none());
        assert_eq!(cache.layer_bytes("rivers").unwrap(), 0);
        cache.put(&tile("rivers", 0), &[8; 100]).unwrap();
        assert_eq!(cache.get(&tile("rivers", 0)).unwrap(), Some(vec![8; 100]));
        // Policies survive reopening; zeros clear a policy.
        drop(cache);
        let reopened = FileTileCache::open(root.path(), 1024, 1024 * 1024).unwrap();
        assert_eq!(reopened.layer_policy("roads").max_bytes, per_tile * 2);
        assert_eq!(reopened.layer_policy("rivers").expire_seconds, 1);
        reopened
            .set_layer_policy("rivers", LayerPolicy::default())
            .unwrap();
        drop(reopened);
        let again = FileTileCache::open(root.path(), 1024, 1024 * 1024).unwrap();
        assert_eq!(again.layer_policy("rivers"), LayerPolicy::default());
    }

    #[test]
    fn layer_bytes_reports_one_layer_and_limits_are_exposed() {
        let root = tempfile::tempdir().unwrap();
        let cache = FileTileCache::open(root.path(), 16, 512).unwrap();
        assert_eq!(cache.limits(), (16, 512));
        assert_eq!(cache.layer_bytes("roads").unwrap(), 0);
        cache.put(&key("roads", "default"), b"road tile").unwrap();
        cache
            .put(&key("buildings", "default"), b"building tile")
            .unwrap();
        assert_eq!(
            cache.layer_bytes("roads").unwrap(),
            (HEADER_BYTES + b"road tile".len()) as u64
        );
        assert_eq!(
            cache.layer_bytes("buildings").unwrap(),
            (HEADER_BYTES + b"building tile".len()) as u64
        );
        cache.invalidate_layer("roads").unwrap();
        assert_eq!(cache.layer_bytes("roads").unwrap(), 0);
        assert_eq!(cache.layer_bytes(""), Err(CacheError::InvalidKey));
    }

    #[test]
    fn clears_only_the_tiles_of_an_area_and_keeps_none_drawn_before() {
        let root = tempfile::tempdir().unwrap();
        let cache = FileTileCache::open(root.path(), 16, 4096).unwrap();
        let at = |row, column, level: u8| TileKey {
            matrix: format!("EPSG:3857:{level}"),
            row,
            column,
            ..key("roads", "default")
        };
        let (inside, outside, other_level) = (at(11, 12, 7), at(11, 13, 7), at(11, 12, 8));
        for key in [&inside, &outside, &other_level] {
            cache.put(key, b"tile").unwrap();
        }
        // A tile of an older version: found, and cleared with any area.
        let old = at(50, 50, 7);
        cache.put(&old, b"old").unwrap();
        fs::rename(
            cache.entry_path(&old).unwrap(),
            cache.old_entry_path(&old).unwrap(),
        )
        .unwrap();
        assert_eq!(cache.get(&old).unwrap().unwrap(), b"old");
        let before = cache.epoch("roads");
        let area = TileArea {
            matrix_set: "EPSG:3857".into(),
            level: 7,
            rows: (10, 11),
            columns: (12, 12),
        };
        cache.invalidate_areas("roads", &[area]).unwrap();
        assert_eq!(cache.get(&inside).unwrap(), None);
        assert_eq!(cache.get(&old).unwrap(), None);
        assert!(cache.get(&outside).unwrap().is_some());
        assert!(cache.get(&other_level).unwrap().is_some());
        assert_eq!(
            cache.stats().occupancy_bytes,
            directory_bytes(root.path()).unwrap()
        );
        cache.put_since(&inside, b"stale", before).unwrap();
        assert_eq!(cache.get(&inside).unwrap(), None);
        cache
            .put_since(&inside, b"fresh", cache.epoch("roads"))
            .unwrap();
        assert_eq!(cache.get(&inside).unwrap().unwrap(), b"fresh");
        cache.invalidate_areas("nothing", &[]).unwrap();

        cache.note_cleared("roads", None);
        assert_eq!(cache.take_cleared(), []);
        cache.record_cleared();
        cache.note_cleared("roads", None);
        assert_eq!(cache.take_cleared(), vec![("roads".to_owned(), None)]);
        assert_eq!(cache.take_cleared(), []);
    }

    #[test]
    fn file_cache_round_trips_enforces_quota_and_invalidates_one_layer() {
        let root = tempfile::tempdir().unwrap();
        let cache = FileTileCache::open(root.path(), 16, 512).unwrap();
        let roads = key("roads", "default");
        let buildings = key("buildings", "default");
        cache.put(&roads, b"road tile").unwrap();
        cache.put(&buildings, b"building tile").unwrap();
        assert_eq!(cache.get(&roads).unwrap().unwrap(), b"road tile");
        cache.put(&roads, b"different").unwrap();
        assert_eq!(cache.get(&roads).unwrap().unwrap(), b"road tile");
        cache.invalidate_layer("roads").unwrap();
        assert_eq!(cache.get(&roads).unwrap(), None);
        assert_eq!(cache.get(&buildings).unwrap().unwrap(), b"building tile");
        assert_eq!(
            cache.put(&roads, &[0_u8; 17]),
            Err(CacheError::LimitExceeded)
        );
        assert_eq!(
            cache.stats(),
            CacheStats {
                hits: 3,
                misses: 1,
                errors: 0,
                writes: 2,
                write_errors: 1,
                evictions: 0,
                occupancy_bytes: 61,
            }
        );
    }

    #[test]
    fn revision_activation_removes_stale_entries_and_blocks_late_publication() {
        let root = tempfile::tempdir().unwrap();
        let cache = std::sync::Arc::new(FileTileCache::open(root.path(), 64, 4096).unwrap());
        let mut old = key("roads", "default");
        old.dimensions
            .insert(REVISION_DIMENSION.to_owned(), "old".to_owned());
        let mut current = old.clone();
        current
            .dimensions
            .insert(REVISION_DIMENSION.to_owned(), "current".to_owned());
        cache.put(&old, b"old tile").unwrap();
        cache
            .activate_revisions(&BTreeMap::from([("roads".to_owned(), "old".to_owned())]))
            .unwrap();
        assert_eq!(
            cache.get(&old).unwrap().as_deref(),
            Some(b"old tile".as_slice())
        );
        cache
            .activate_revisions(&BTreeMap::from([(
                "roads".to_owned(),
                "current".to_owned(),
            )]))
            .unwrap();
        assert_eq!(cache.get(&old).unwrap(), None);

        let workers = (0..8)
            .map(|_| {
                let cache = cache.clone();
                let old = old.clone();
                std::thread::spawn(move || cache.put(&old, b"late old tile").unwrap())
            })
            .collect::<Vec<_>>();
        for worker in workers {
            worker.join().unwrap();
        }
        assert_eq!(cache.get(&old).unwrap(), None);
        assert_eq!(cache.stats().writes, 1);
        cache.put(&current, b"current tile").unwrap();
        assert_eq!(
            cache.get(&current).unwrap().as_deref(),
            Some(b"current tile".as_slice())
        );
        assert_eq!(cache.stats().writes, 2);
    }

    #[test]
    fn revision_manifest_reclaims_stale_entries_after_restart_and_rejects_corruption() {
        let root = tempfile::tempdir().unwrap();
        let mut old = key("roads", "default");
        old.dimensions
            .insert(REVISION_DIMENSION.to_owned(), "old".to_owned());
        {
            let cache = FileTileCache::open(root.path(), 64, 4096).unwrap();
            cache
                .activate_revisions(&BTreeMap::from([("roads".to_owned(), "old".to_owned())]))
                .unwrap();
            cache.put(&old, b"old tile").unwrap();
        }
        let cache = FileTileCache::open(root.path(), 64, 4096).unwrap();
        assert_eq!(cache.stats().occupancy_bytes, 56);
        cache
            .activate_revisions(&BTreeMap::from([(
                "roads".to_owned(),
                "current".to_owned(),
            )]))
            .unwrap();
        assert_eq!(cache.get(&old).unwrap(), None);
        assert_eq!(cache.stats().occupancy_bytes, 0);
        drop(cache);

        fs::write(root.path().join(REVISION_MANIFEST), b"corrupt").unwrap();
        assert_eq!(
            FileTileCache::open(root.path(), 64, 4096).unwrap_err(),
            CacheError::Unavailable
        );
    }

    #[test]
    fn shared_root_lock_suppresses_stale_process_and_serializes_quota() {
        let root = tempfile::tempdir().unwrap();
        let first = std::sync::Arc::new(FileTileCache::open(root.path(), 64, 56).unwrap());
        let second = std::sync::Arc::new(FileTileCache::open(root.path(), 64, 56).unwrap());
        let old_revisions = BTreeMap::from([("roads".to_owned(), "old".to_owned())]);
        first.activate_revisions(&old_revisions).unwrap();
        second.activate_revisions(&old_revisions).unwrap();
        let mut old = key("roads", "default");
        old.dimensions
            .insert(REVISION_DIMENSION.to_owned(), "old".to_owned());
        first.put(&old, b"old tile").unwrap();

        let current_revisions = BTreeMap::from([("roads".to_owned(), "current".to_owned())]);
        second.activate_revisions(&current_revisions).unwrap();
        first.put(&old, b"late old tile").unwrap();
        assert_eq!(first.stats().writes, 1);
        assert_eq!(
            first.activate_revisions(&old_revisions),
            Err(CacheError::Unavailable)
        );
        first.activate_revisions(&current_revisions).unwrap();

        let workers = (0..8)
            .map(|column| {
                let cache = if column % 2 == 0 {
                    first.clone()
                } else {
                    second.clone()
                };
                std::thread::spawn(move || {
                    let mut current = key("roads", "default");
                    current.column = column;
                    current
                        .dimensions
                        .insert(REVISION_DIMENSION.to_owned(), "current".to_owned());
                    cache.put(&current, b"new tile").unwrap();
                })
            })
            .collect::<Vec<_>>();
        for worker in workers {
            worker.join().unwrap();
        }
        assert_eq!(tile_entries(root.path()).unwrap().len(), 1);
        assert!(directory_bytes(root.path()).unwrap() <= 56);
    }

    #[test]
    fn subprocess_lock_holder() {
        let Some(root) = std::env::var_os("GEOSERVER_RS_TEST_CACHE_LOCK_ROOT") else {
            return;
        };
        let root = PathBuf::from(root);
        let lock = open_mutation_lock(&root).unwrap();
        let _guard = lock_exclusive(&lock, MAX_LOCK_TIMEOUT).unwrap();
        fs::write(root.join(".test-lock-ready"), []).unwrap();
        loop {
            std::thread::park();
        }
    }

    #[test]
    fn subprocess_crash_releases_lock_and_cache_recovers() {
        let root = tempfile::tempdir().unwrap();
        let mut child = spawn_lock_child(root.path());

        let cache_root = root.path().to_path_buf();
        let (sender, receiver) = std::sync::mpsc::sync_channel(1);
        let opener = std::thread::spawn(move || {
            sender
                .send(FileTileCache::open(cache_root, 64, 4096))
                .unwrap();
        });
        assert!(
            receiver
                .recv_timeout(std::time::Duration::from_millis(100))
                .is_err()
        );
        child.0.kill().unwrap();
        child.0.wait().unwrap();
        let cache = receiver
            .recv_timeout(std::time::Duration::from_secs(5))
            .unwrap()
            .unwrap();
        opener.join().unwrap();
        let tile = key("roads", "default");
        cache.put(&tile, b"recovered").unwrap();
        assert_eq!(
            cache.get(&tile).unwrap().as_deref(),
            Some(b"recovered".as_slice())
        );
    }

    #[test]
    fn subprocess_lock_wait_times_out_then_recovers() {
        let root = tempfile::tempdir().unwrap();
        let mut child = spawn_lock_child(root.path());
        let started = Instant::now();
        assert_eq!(
            FileTileCache::open_with_lock_timeout(
                root.path(),
                64,
                4096,
                Duration::from_millis(50),
            )
            .unwrap_err(),
            CacheError::Unavailable
        );
        assert!(started.elapsed() >= Duration::from_millis(40));
        assert!(started.elapsed() < Duration::from_secs(2));
        child.0.kill().unwrap();
        child.0.wait().unwrap();
        assert!(FileTileCache::open(root.path(), 64, 4096).is_ok());
    }

    #[cfg(windows)]
    #[test]
    fn windows_write_acl_denial_is_fail_closed_and_recoverable() {
        let root = tempfile::tempdir().unwrap();
        let cache = FileTileCache::open(root.path(), 64, 4096).unwrap();
        let tile = key("roads", "default");
        let mut denied = deny_current_principal_write(root.path());
        assert_eq!(cache.put(&tile, b"denied"), Err(CacheError::Unavailable));
        assert_eq!(cache.stats().writes, 0);
        assert_eq!(cache.stats().write_errors, 1);
        assert!(denied.restore());
        drop(denied);
        assert_eq!(tile_entries(root.path()).unwrap().len(), 0);
        let probe = root.path().join(".acl-probe");
        assert!(fs::write(&probe, b"probe").is_ok());
        fs::remove_file(probe).unwrap();
        cache.put(&tile, b"recovered").unwrap();
        assert_eq!(
            cache.get(&tile).unwrap().as_deref(),
            Some(b"recovered".as_slice())
        );
        assert_eq!(cache.stats().writes, 1);
    }

    #[test]
    fn corrupt_entry_is_removed_and_can_be_repopulated() {
        let root = tempfile::tempdir().unwrap();
        let cache = FileTileCache::open(root.path(), 64, 512).unwrap();
        let key = key("roads", "default");
        cache.put(&key, b"valid").unwrap();
        let path = cache.entry_path(&key).unwrap();
        fs::write(&path, b"truncated").unwrap();
        assert_eq!(cache.get(&key).unwrap(), None);
        assert!(!path.exists());
        cache.put(&key, b"recovered").unwrap();
        assert_eq!(cache.get(&key).unwrap().unwrap(), b"recovered");
        assert_eq!(
            cache.stats(),
            CacheStats {
                hits: 1,
                misses: 1,
                errors: 0,
                writes: 2,
                write_errors: 0,
                evictions: 0,
                occupancy_bytes: 57,
            }
        );
    }

    #[test]
    fn quota_evicts_oldest_published_entry_and_tracks_occupancy() {
        let root = tempfile::tempdir().unwrap();
        let cache = FileTileCache::open(root.path(), 16, 55).unwrap();
        let first = key("first", "default");
        let second = key("second", "default");
        cache.put(&first, b"1111").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        cache.put(&second, b"2222").unwrap();
        assert_eq!(cache.get(&first).unwrap(), None);
        assert_eq!(
            cache.get(&second).unwrap().as_deref(),
            Some(b"2222".as_slice())
        );
        assert_eq!(
            cache.stats(),
            CacheStats {
                hits: 1,
                misses: 1,
                errors: 0,
                writes: 2,
                write_errors: 0,
                evictions: 1,
                occupancy_bytes: 52,
            }
        );
    }

    #[test]
    fn concurrent_publication_never_exceeds_aggregate_quota() {
        let root = tempfile::tempdir().unwrap();
        let cache = std::sync::Arc::new(FileTileCache::open(root.path(), 16, 55).unwrap());
        let workers = (0..8)
            .map(|column| {
                let cache = cache.clone();
                std::thread::spawn(move || {
                    let mut tile = key("roads", "default");
                    tile.column = column;
                    cache.put(&tile, b"tile").unwrap();
                })
            })
            .collect::<Vec<_>>();
        for worker in workers {
            worker.join().unwrap();
        }
        assert_eq!(tile_entries(root.path()).unwrap().len(), 1);
        assert_eq!(
            cache.stats(),
            CacheStats {
                hits: 0,
                misses: 0,
                errors: 0,
                writes: 8,
                write_errors: 0,
                evictions: 7,
                occupancy_bytes: 52,
            }
        );
    }

    #[test]
    fn quota_exhaustion_is_fail_closed_and_observable() {
        let root = tempfile::tempdir().unwrap();
        let cache = FileTileCache::open(root.path(), 16, 16).unwrap();
        assert_eq!(
            cache.put(&key("roads", "default"), b"x"),
            Err(CacheError::LimitExceeded)
        );
        assert_eq!(tile_entries(root.path()).unwrap().len(), 0);
        assert_eq!(cache.stats().writes, 0);
        assert_eq!(cache.stats().write_errors, 1);
        assert_eq!(cache.stats().occupancy_bytes, 0);
    }

    #[test]
    fn rejects_unsafe_unbounded_and_empty_keys() {
        let mut invalid = key("roads", "default");
        invalid.layer = "bad\nlayer".to_owned();
        assert_eq!(invalid.validate(), Err(CacheError::InvalidKey));
        invalid = key("roads", "default");
        invalid.dimensions = (0..=MAX_DIMENSIONS)
            .map(|index| (format!("D{index}"), "v".to_owned()))
            .collect();
        assert_eq!(invalid.validate(), Err(CacheError::InvalidKey));
    }
}
