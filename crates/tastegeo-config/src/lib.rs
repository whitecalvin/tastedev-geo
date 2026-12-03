#![doc = "Validated configuration snapshots, persistence, migration, and atomic reload."]
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fs;
#[cfg(unix)]
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use arc_swap::ArcSwap;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tempfile::NamedTempFile;
use thiserror::Error;

pub const CURRENT_SCHEMA_VERSION: u32 = 1;
pub const DEFAULT_MAX_CONFIG_BYTES: usize = 4 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DataDirAnalysisLimits {
    pub max_files: usize,
    pub max_file_bytes: u64,
    pub max_total_bytes: u64,
    pub max_depth: usize,
}

impl Default for DataDirAnalysisLimits {
    fn default() -> Self {
        Self {
            max_files: 100_000,
            max_file_bytes: 64 * 1024 * 1024,
            max_total_bytes: 4 * 1024 * 1024 * 1024,
            max_depth: 32,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompatibilityClass {
    Supported,
    Partial,
    Unsupported,
    Corrupt,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DataDirEntry {
    pub relative_path: String,
    pub size_bytes: u64,
    pub sha256: Option<String>,
    pub classification: CompatibilityClass,
    pub reason: String,
    /// Stands in for the checksum of a file [`observe_data_dir`] does not read.
    #[serde(skip)]
    modified: Option<std::time::SystemTime>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DataDirAnalysis {
    pub format_version: u32,
    pub entries: Vec<DataDirEntry>,
    pub external_dependency_kinds: Vec<String>,
    pub total_files: usize,
    pub total_bytes: u64,
}

/// Inspects a `GeoServer` data directory without following links or modifying any path.
///
/// File content is used only to calculate a checksum; reports never contain configuration
/// values. Entries and dependency kinds are deterministically sorted.
///
/// # Errors
///
/// Returns a bounded, non-disclosing error for invalid roots, traversal failures, or limits.
pub fn analyze_data_dir(
    root: &Path,
    limits: DataDirAnalysisLimits,
) -> Result<DataDirAnalysis, DataDirError> {
    inspect_data_dir(root, limits, true)
}

/// [`analyze_data_dir`] for a running server: only configuration files are read. Data files, which
/// may be many gigabytes, are told apart by size and modification time and are not limited in size.
///
/// # Errors
///
/// As [`analyze_data_dir`].
pub fn observe_data_dir(root: &Path) -> Result<DataDirAnalysis, DataDirError> {
    let limits = DataDirAnalysisLimits {
        max_files: 1_000_000,
        ..DataDirAnalysisLimits::default()
    };
    inspect_data_dir(root, limits, false)
}

fn inspect_data_dir(
    root: &Path,
    limits: DataDirAnalysisLimits,
    read_data: bool,
) -> Result<DataDirAnalysis, DataDirError> {
    if limits.max_files == 0
        || limits.max_file_bytes == 0
        || limits.max_total_bytes == 0
        || limits.max_depth == 0
    {
        return Err(DataDirError::InvalidLimits);
    }
    let root = root.canonicalize().map_err(|_| DataDirError::InvalidRoot)?;
    if !root.is_dir() {
        return Err(DataDirError::InvalidRoot);
    }
    let mut pending = vec![(root.clone(), 0_usize)];
    let mut entries = Vec::new();
    let mut total_bytes = 0_u64;
    let mut dependencies = std::collections::BTreeSet::new();
    while let Some((directory, depth)) = pending.pop() {
        if depth > limits.max_depth {
            return Err(DataDirError::LimitExceeded);
        }
        let mut children = fs::read_dir(&directory)
            .map_err(|_| DataDirError::ReadFailed)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| DataDirError::ReadFailed)?;
        children.sort_by_key(std::fs::DirEntry::file_name);
        for child in children.into_iter().rev() {
            let path = child.path();
            let relative = path
                .strip_prefix(&root)
                .map_err(|_| DataDirError::PathEscape)?;
            let relative_path = portable_relative_path(relative)?;
            let metadata = fs::symlink_metadata(&path).map_err(|_| DataDirError::ReadFailed)?;
            if metadata.file_type().is_symlink() {
                if entries.len() >= limits.max_files {
                    return Err(DataDirError::LimitExceeded);
                }
                entries.push(DataDirEntry {
                    relative_path,
                    size_bytes: 0,
                    sha256: None,
                    classification: CompatibilityClass::Corrupt,
                    reason: "symbolic-link-not-followed".into(),
                    modified: None,
                });
            } else if metadata.is_dir() {
                pending.push((path, depth + 1));
            } else if metadata.is_file() {
                let (classification, reason) = classify_data_dir_entry(&relative_path);
                let read = read_data
                    || (reason != OPAQUE_RESOURCE && metadata.len() <= limits.max_file_bytes);
                if entries.len() >= limits.max_files
                    || (read && metadata.len() > limits.max_file_bytes)
                {
                    return Err(DataDirError::LimitExceeded);
                }
                total_bytes = total_bytes
                    .checked_add(metadata.len())
                    .filter(|total| !read_data || *total <= limits.max_total_bytes)
                    .ok_or(DataDirError::LimitExceeded)?;
                let sha256 = if read {
                    let bytes = fs::read(&path).map_err(|_| DataDirError::ReadFailed)?;
                    if u64::try_from(bytes.len()).ok() != Some(metadata.len()) {
                        return Err(DataDirError::ReadFailed);
                    }
                    Some(format!("{:x}", Sha256::digest(bytes)))
                } else {
                    None
                };
                detect_external_dependency(&relative_path, &mut dependencies);
                entries.push(DataDirEntry {
                    relative_path,
                    size_bytes: metadata.len(),
                    sha256,
                    classification,
                    reason: reason.into(),
                    modified: if read { None } else { metadata.modified().ok() },
                });
            }
        }
    }
    entries.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));
    Ok(DataDirAnalysis {
        format_version: 1,
        total_files: entries.len(),
        total_bytes,
        entries,
        external_dependency_kinds: dependencies.into_iter().collect(),
    })
}

fn portable_relative_path(path: &Path) -> Result<String, DataDirError> {
    let parts = path
        .components()
        .map(|component| match component {
            std::path::Component::Normal(value) => value.to_str().ok_or(DataDirError::InvalidName),
            _ => Err(DataDirError::PathEscape),
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(parts.join("/"))
}

const OPAQUE_RESOURCE: &str = "opaque-resource-preserved";

fn classify_data_dir_entry(path: &str) -> (CompatibilityClass, &'static str) {
    let lowercase = path.to_ascii_lowercase();
    let extension = Path::new(&lowercase)
        .extension()
        .and_then(std::ffi::OsStr::to_str);
    if matches!(extension, Some("xml" | "sld" | "json")) {
        if lowercase.starts_with("security/") || lowercase.contains("layergroups/") {
            (
                CompatibilityClass::Partial,
                "recognized-configuration-partial-profile",
            )
        } else {
            (
                CompatibilityClass::Supported,
                "recognized-core-configuration",
            )
        }
    } else if matches!(extension, Some("properties" | "class")) {
        (
            CompatibilityClass::Unsupported,
            "runtime-or-extension-artifact",
        )
    } else {
        (CompatibilityClass::Partial, OPAQUE_RESOURCE)
    }
}

fn detect_external_dependency(path: &str, dependencies: &mut std::collections::BTreeSet<String>) {
    let lowercase = path.to_ascii_lowercase();
    if lowercase.contains("datastore") {
        dependencies.insert("vector-datastore".into());
    }
    if lowercase.contains("coveragestore") {
        dependencies.insert("raster-coverage-store".into());
    }
    if lowercase.starts_with("security/") {
        dependencies.insert("security-provider".into());
    }
}

#[derive(Debug, Clone, Copy, Error, PartialEq, Eq)]
pub enum DataDirError {
    #[error("data directory root is invalid")]
    InvalidRoot,
    #[error("data directory analysis limits are invalid")]
    InvalidLimits,
    #[error("data directory analysis exceeded a configured limit")]
    LimitExceeded,
    #[error("data directory entry could not be read")]
    ReadFailed,
    #[error("data directory entry escaped the root")]
    PathEscape,
    #[error("data directory entry name is not portable Unicode")]
    InvalidName,
}

const MIGRATION_CHECKPOINT: &str = ".geoserver-rs-migration.json";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MigrationOptions {
    pub dry_run: bool,
    pub max_files_per_run: Option<usize>,
    pub analysis_limits: DataDirAnalysisLimits,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MigrationState {
    DryRun,
    Incomplete,
    Complete,
    RolledBack,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MigrationReport {
    pub format_version: u32,
    pub state: MigrationState,
    pub source_fingerprint: String,
    pub planned_files: usize,
    pub completed_files: usize,
    pub skipped_corrupt_entries: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct MigrationCheckpoint {
    format_version: u32,
    source_fingerprint: String,
    files: BTreeMap<String, String>,
}

/// Copies a bounded, analyzed data directory to a distinct destination.
///
/// Every copied file is written atomically and recorded in a same-destination
/// checkpoint. Re-running resumes only when the source fingerprint and every
/// completed output checksum still match. Dry runs never create the destination.
///
/// # Errors
///
/// Returns a non-disclosing migration error for unsafe paths, unmanaged output,
/// source changes, output tampering, limits, or I/O failures.
pub fn migrate_data_dir(
    source: &Path,
    destination: &Path,
    options: MigrationOptions,
) -> Result<MigrationReport, MigrationError> {
    if options.max_files_per_run == Some(0) {
        return Err(MigrationError::InvalidOptions);
    }
    let source = source
        .canonicalize()
        .map_err(|_| MigrationError::InvalidSource)?;
    if !source.is_dir() {
        return Err(MigrationError::InvalidSource);
    }
    validate_separate_destination(&source, destination)?;
    let analysis = analyze_data_dir(&source, options.analysis_limits)?;
    let source_fingerprint = analysis_fingerprint(&analysis);
    let migratable = analysis
        .entries
        .iter()
        .filter(|entry| entry.sha256.is_some())
        .collect::<Vec<_>>();
    let skipped_corrupt_entries = analysis.entries.len() - migratable.len();
    if options.dry_run {
        return Ok(MigrationReport {
            format_version: 1,
            state: MigrationState::DryRun,
            source_fingerprint,
            planned_files: migratable.len(),
            completed_files: 0,
            skipped_corrupt_entries,
        });
    }
    prepare_managed_destination(destination)?;
    let checkpoint_path = destination.join(MIGRATION_CHECKPOINT);
    let mut checkpoint = load_or_create_checkpoint(&checkpoint_path, &source_fingerprint)?;
    validate_completed_outputs(destination, &checkpoint)?;
    let mut copied_this_run = 0_usize;
    for entry in &migratable {
        let expected = entry.sha256.as_ref().ok_or(MigrationError::SourceChanged)?;
        if checkpoint.files.get(&entry.relative_path) == Some(expected) {
            continue;
        }
        if options
            .max_files_per_run
            .is_some_and(|limit| copied_this_run >= limit)
        {
            break;
        }
        let source_file = checked_relative_join(&source, &entry.relative_path)?;
        let destination_file = checked_relative_join(destination, &entry.relative_path)?;
        let bytes = fs::read(&source_file).map_err(|_| MigrationError::SourceChanged)?;
        if sha256_hex(&bytes) != *expected {
            return Err(MigrationError::SourceChanged);
        }
        let parent = destination_file
            .parent()
            .ok_or(MigrationError::UnsafeDestination)?;
        fs::create_dir_all(parent).map_err(|_| MigrationError::WriteFailed)?;
        atomic_replace(&destination_file, &bytes).map_err(|_| MigrationError::WriteFailed)?;
        checkpoint
            .files
            .insert(entry.relative_path.clone(), expected.clone());
        save_checkpoint(&checkpoint_path, &checkpoint)?;
        copied_this_run += 1;
    }
    let completed_files = checkpoint.files.len();
    let state = if completed_files == migratable.len() {
        MigrationState::Complete
    } else {
        MigrationState::Incomplete
    };
    Ok(MigrationReport {
        format_version: 1,
        state,
        source_fingerprint,
        planned_files: migratable.len(),
        completed_files,
        skipped_corrupt_entries,
    })
}

/// Removes only outputs listed by a valid migration checkpoint.
///
/// # Errors
///
/// Refuses unmanaged, modified, linked, or non-empty destinations.
pub fn rollback_data_dir_migration(destination: &Path) -> Result<MigrationReport, MigrationError> {
    let destination_metadata =
        fs::symlink_metadata(destination).map_err(|_| MigrationError::UnmanagedDestination)?;
    if !destination_metadata.is_dir() || destination_metadata.file_type().is_symlink() {
        return Err(MigrationError::UnmanagedDestination);
    }
    let checkpoint_path = destination.join(MIGRATION_CHECKPOINT);
    let checkpoint_metadata =
        fs::symlink_metadata(&checkpoint_path).map_err(|_| MigrationError::UnmanagedDestination)?;
    if !checkpoint_metadata.is_file() || checkpoint_metadata.file_type().is_symlink() {
        return Err(MigrationError::UnmanagedDestination);
    }
    let bytes = fs::read(&checkpoint_path).map_err(|_| MigrationError::UnmanagedDestination)?;
    let checkpoint: MigrationCheckpoint =
        serde_json::from_slice(&bytes).map_err(|_| MigrationError::InvalidCheckpoint)?;
    if checkpoint.format_version != 1 {
        return Err(MigrationError::InvalidCheckpoint);
    }
    validate_completed_outputs(destination, &checkpoint)?;
    validate_rollback_ownership(destination, &checkpoint)?;
    let mut directories = std::collections::BTreeSet::new();
    for relative in checkpoint.files.keys() {
        let path = checked_relative_join(destination, relative)?;
        let metadata = fs::symlink_metadata(&path).map_err(|_| MigrationError::OutputChanged)?;
        if !metadata.is_file() || metadata.file_type().is_symlink() {
            return Err(MigrationError::OutputChanged);
        }
        fs::remove_file(&path).map_err(|_| MigrationError::WriteFailed)?;
        let mut parent = path.parent();
        while let Some(directory) = parent {
            if directory == destination {
                break;
            }
            directories.insert(directory.to_path_buf());
            parent = directory.parent();
        }
    }
    fs::remove_file(&checkpoint_path).map_err(|_| MigrationError::WriteFailed)?;
    for directory in directories.iter().rev() {
        match fs::remove_dir(directory) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::DirectoryNotEmpty => {}
            Err(_) => return Err(MigrationError::WriteFailed),
        }
    }
    fs::remove_dir(destination).map_err(|_| MigrationError::UnmanagedDestination)?;
    Ok(MigrationReport {
        format_version: 1,
        state: MigrationState::RolledBack,
        source_fingerprint: checkpoint.source_fingerprint,
        planned_files: checkpoint.files.len(),
        completed_files: 0,
        skipped_corrupt_entries: 0,
    })
}

fn validate_separate_destination(source: &Path, destination: &Path) -> Result<(), MigrationError> {
    let absolute_destination = if destination.is_absolute() {
        destination.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|_| MigrationError::UnsafeDestination)?
            .join(destination)
    };
    let parent = absolute_destination
        .parent()
        .ok_or(MigrationError::UnsafeDestination)?;
    let canonical_parent = parent
        .canonicalize()
        .map_err(|_| MigrationError::UnsafeDestination)?;
    let name = absolute_destination
        .file_name()
        .ok_or(MigrationError::UnsafeDestination)?;
    let normalized = canonical_parent.join(name);
    if normalized == source || normalized.starts_with(source) || source.starts_with(&normalized) {
        return Err(MigrationError::UnsafeDestination);
    }
    Ok(())
}

fn prepare_managed_destination(destination: &Path) -> Result<(), MigrationError> {
    if destination.exists() {
        let metadata =
            fs::symlink_metadata(destination).map_err(|_| MigrationError::UnsafeDestination)?;
        if !metadata.is_dir() || metadata.file_type().is_symlink() {
            return Err(MigrationError::UnsafeDestination);
        }
        let mut entries = fs::read_dir(destination).map_err(|_| MigrationError::WriteFailed)?;
        if entries.next().is_some() && !destination.join(MIGRATION_CHECKPOINT).is_file() {
            return Err(MigrationError::UnmanagedDestination);
        }
    } else {
        fs::create_dir(destination).map_err(|_| MigrationError::WriteFailed)?;
    }
    Ok(())
}

fn load_or_create_checkpoint(
    path: &Path,
    source_fingerprint: &str,
) -> Result<MigrationCheckpoint, MigrationError> {
    if path.exists() {
        let metadata = fs::symlink_metadata(path).map_err(|_| MigrationError::InvalidCheckpoint)?;
        if !metadata.is_file() || metadata.file_type().is_symlink() {
            return Err(MigrationError::InvalidCheckpoint);
        }
        let bytes = fs::read(path).map_err(|_| MigrationError::InvalidCheckpoint)?;
        let checkpoint: MigrationCheckpoint =
            serde_json::from_slice(&bytes).map_err(|_| MigrationError::InvalidCheckpoint)?;
        if checkpoint.format_version != 1 || checkpoint.source_fingerprint != source_fingerprint {
            return Err(MigrationError::SourceChanged);
        }
        Ok(checkpoint)
    } else {
        let checkpoint = MigrationCheckpoint {
            format_version: 1,
            source_fingerprint: source_fingerprint.into(),
            files: BTreeMap::new(),
        };
        save_checkpoint(path, &checkpoint)?;
        Ok(checkpoint)
    }
}

fn validate_rollback_ownership(
    destination: &Path,
    checkpoint: &MigrationCheckpoint,
) -> Result<(), MigrationError> {
    let mut pending = vec![(destination.to_path_buf(), 0_usize)];
    let max_nodes = checkpoint
        .files
        .len()
        .saturating_mul(8)
        .saturating_add(1024);
    let mut nodes = 0_usize;
    while let Some((directory, depth)) = pending.pop() {
        if depth > 64 {
            return Err(MigrationError::UnmanagedDestination);
        }
        for entry in fs::read_dir(directory).map_err(|_| MigrationError::UnmanagedDestination)? {
            let entry = entry.map_err(|_| MigrationError::UnmanagedDestination)?;
            nodes = nodes.saturating_add(1);
            if nodes > max_nodes {
                return Err(MigrationError::UnmanagedDestination);
            }
            let path = entry.path();
            let metadata =
                fs::symlink_metadata(&path).map_err(|_| MigrationError::UnmanagedDestination)?;
            if metadata.file_type().is_symlink() {
                return Err(MigrationError::UnmanagedDestination);
            }
            if metadata.is_dir() {
                pending.push((path, depth + 1));
            } else if metadata.is_file() {
                let relative = path
                    .strip_prefix(destination)
                    .map_err(|_| MigrationError::UnmanagedDestination)?;
                let relative = portable_relative_path(relative)
                    .map_err(|_| MigrationError::UnmanagedDestination)?;
                if relative != MIGRATION_CHECKPOINT && !checkpoint.files.contains_key(&relative) {
                    return Err(MigrationError::UnmanagedDestination);
                }
            } else {
                return Err(MigrationError::UnmanagedDestination);
            }
        }
    }
    Ok(())
}

fn save_checkpoint(path: &Path, checkpoint: &MigrationCheckpoint) -> Result<(), MigrationError> {
    let bytes =
        serde_json::to_vec_pretty(checkpoint).map_err(|_| MigrationError::InvalidCheckpoint)?;
    atomic_replace(path, &bytes).map_err(|_| MigrationError::WriteFailed)
}

fn validate_completed_outputs(
    destination: &Path,
    checkpoint: &MigrationCheckpoint,
) -> Result<(), MigrationError> {
    for (relative, expected) in &checkpoint.files {
        let path = checked_relative_join(destination, relative)?;
        let metadata = fs::symlink_metadata(&path).map_err(|_| MigrationError::OutputChanged)?;
        if !metadata.is_file() || metadata.file_type().is_symlink() {
            return Err(MigrationError::OutputChanged);
        }
        let bytes = fs::read(path).map_err(|_| MigrationError::OutputChanged)?;
        if sha256_hex(&bytes) != *expected {
            return Err(MigrationError::OutputChanged);
        }
    }
    Ok(())
}

fn checked_relative_join(root: &Path, relative: &str) -> Result<PathBuf, MigrationError> {
    let mut path = root.to_path_buf();
    for part in relative.split('/') {
        if part.is_empty()
            || part == "."
            || part == ".."
            || part
                .chars()
                .any(|character| matches!(character, '\\' | ':'))
        {
            return Err(MigrationError::UnsafeDestination);
        }
        path.push(part);
    }
    Ok(path)
}

fn analysis_fingerprint(analysis: &DataDirAnalysis) -> String {
    let mut digest = Sha256::new();
    for entry in &analysis.entries {
        digest.update(entry.relative_path.as_bytes());
        digest.update([0]);
        digest.update(entry.sha256.as_deref().unwrap_or("symlink").as_bytes());
        digest.update([0]);
    }
    format!("{:x}", digest.finalize())
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[derive(Debug, Error)]
pub enum MigrationError {
    #[error(transparent)]
    Analysis(#[from] DataDirError),
    #[error("migration options are invalid")]
    InvalidOptions,
    #[error("migration source is invalid")]
    InvalidSource,
    #[error("migration destination is unsafe")]
    UnsafeDestination,
    #[error("migration destination is not managed by this tool")]
    UnmanagedDestination,
    #[error("migration checkpoint is invalid")]
    InvalidCheckpoint,
    #[error("migration source changed after planning")]
    SourceChanged,
    #[error("migration output changed after checkpointing")]
    OutputChanged,
    #[error("migration output could not be written")]
    WriteFailed,
}

pub trait Validate {
    /// Validates the complete document before it can become active.
    ///
    /// # Errors
    ///
    /// Returns a stable validation error without exposing secret values.
    fn validate(&self) -> Result<(), ValidationError>;
}

/// Reference to a secret supplied by the process environment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SecretReference(String);

impl SecretReference {
    /// Creates an environment secret reference without reading its value.
    ///
    /// # Errors
    ///
    /// Returns an error unless the name uses portable uppercase environment syntax.
    pub fn environment(name: &str) -> Result<Self, ValidationError> {
        if name.is_empty()
            || !name
                .starts_with(|character: char| character.is_ascii_uppercase() || character == '_')
            || !name.chars().all(|character| {
                character.is_ascii_uppercase() || character.is_ascii_digit() || character == '_'
            })
        {
            return Err(ValidationError::InvalidSecretReference);
        }
        Ok(Self(format!("env:{name}")))
    }

    #[must_use]
    pub fn variable_name(&self) -> Option<&str> {
        self.0.strip_prefix("env:")
    }
}

impl Validate for SecretReference {
    fn validate(&self) -> Result<(), ValidationError> {
        let name = self
            .variable_name()
            .ok_or(ValidationError::InvalidSecretReference)?;
        Self::environment(name).map(|_| ())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigDocument {
    pub schema_version: u32,
    pub catalog_directory: String,
    #[serde(default)]
    pub secrets: BTreeMap<String, SecretReference>,
}

impl Validate for ConfigDocument {
    fn validate(&self) -> Result<(), ValidationError> {
        if self.schema_version != CURRENT_SCHEMA_VERSION {
            return Err(ValidationError::UnsupportedSchemaVersion);
        }
        if self.catalog_directory.trim().is_empty() {
            return Err(ValidationError::MissingCatalogDirectory);
        }
        for reference in self.secrets.values() {
            reference.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug)]
pub struct Snapshot<T> {
    pub generation: u64,
    pub value: T,
}

/// Lock-free readers with validate-before-swap reload semantics.
pub struct ConfigManager<T> {
    active: ArcSwap<Snapshot<T>>,
    generation: AtomicU64,
    path: PathBuf,
    max_bytes: usize,
}

impl<T> ConfigManager<T>
where
    T: Validate + Serialize + DeserializeOwned + Send + Sync + 'static,
{
    /// Creates a manager with an already validated initial value.
    ///
    /// # Errors
    ///
    /// Returns an error when the initial value is invalid.
    pub fn new(path: PathBuf, initial: T, max_bytes: usize) -> Result<Self, ConfigError> {
        initial.validate()?;
        if max_bytes == 0 {
            return Err(ConfigError::InvalidSizeLimit);
        }
        Ok(Self {
            active: ArcSwap::from_pointee(Snapshot {
                generation: 0,
                value: initial,
            }),
            generation: AtomicU64::new(0),
            path,
            max_bytes,
        })
    }

    #[must_use]
    pub fn snapshot(&self) -> Arc<Snapshot<T>> {
        self.active.load_full()
    }

    /// Parses and validates JSON before atomically swapping the active snapshot.
    ///
    /// # Errors
    ///
    /// Returns an error for oversized, malformed, or invalid configuration. The
    /// previous snapshot remains active on every failure.
    pub fn reload_json(&self, bytes: &[u8]) -> Result<Arc<Snapshot<T>>, ConfigError> {
        if bytes.len() > self.max_bytes {
            return Err(ConfigError::TooLarge);
        }
        let value: T = serde_json::from_slice(bytes).map_err(|_| ConfigError::Malformed)?;
        value.validate()?;
        let generation = self.generation.fetch_add(1, Ordering::AcqRel) + 1;
        let snapshot = Arc::new(Snapshot { generation, value });
        self.active.store(Arc::clone(&snapshot));
        Ok(snapshot)
    }

    /// Persists the active snapshot through a same-directory temporary file.
    ///
    /// # Errors
    ///
    /// Returns an I/O or serialization error. Temporary files are removed on failure.
    pub fn save_active(&self) -> Result<(), ConfigError> {
        let parent = self.path.parent().ok_or(ConfigError::InvalidPath)?;
        fs::create_dir_all(parent)?;
        let bytes = serde_json::to_vec_pretty(&self.snapshot().value)
            .map_err(|_| ConfigError::Serialization)?;
        if bytes.len() > self.max_bytes {
            return Err(ConfigError::TooLarge);
        }
        atomic_replace(&self.path, &bytes)
    }
}

fn atomic_replace(path: &Path, bytes: &[u8]) -> Result<(), ConfigError> {
    let parent = path.parent().ok_or(ConfigError::InvalidPath)?;
    let mut temporary = NamedTempFile::new_in(parent)?;
    temporary.write_all(bytes)?;
    temporary.flush()?;
    temporary.as_file().sync_all()?;
    temporary
        .persist(path)
        .map_err(|error| ConfigError::Io(error.error))?;
    sync_directory(parent)?;
    Ok(())
}

#[cfg(unix)]
fn sync_directory(path: &Path) -> Result<(), ConfigError> {
    File::open(path)?.sync_all().map_err(ConfigError::Io)
}

#[cfg(not(unix))]
#[allow(clippy::unnecessary_wraps)] // Keeps the cross-platform call site and error contract uniform.
fn sync_directory(_path: &Path) -> Result<(), ConfigError> {
    Ok(())
}

#[derive(Debug, Clone, Copy, Error, PartialEq, Eq)]
pub enum ValidationError {
    #[error("configuration schema version is unsupported")]
    UnsupportedSchemaVersion,
    #[error("catalog directory is required")]
    MissingCatalogDirectory,
    #[error("secret reference is invalid")]
    InvalidSecretReference,
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error(transparent)]
    Validation(#[from] ValidationError),
    #[error("configuration document is malformed")]
    Malformed,
    #[error("configuration document exceeds the configured size limit")]
    TooLarge,
    #[error("configuration size limit must be positive")]
    InvalidSizeLimit,
    #[error("configuration path is invalid")]
    InvalidPath,
    #[error("configuration serialization failed")]
    Serialization,
    #[error("configuration I/O failed")]
    Io(#[from] std::io::Error),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(directory: &str) -> ConfigDocument {
        ConfigDocument {
            schema_version: CURRENT_SCHEMA_VERSION,
            catalog_directory: directory.to_owned(),
            secrets: BTreeMap::new(),
        }
    }

    #[test]
    fn rejects_literal_or_malformed_secret_references() {
        assert_eq!(
            SecretReference("password".to_owned()).validate(),
            Err(ValidationError::InvalidSecretReference)
        );
        assert!(SecretReference::environment("POSTGIS_URL").is_ok());
    }

    #[test]
    fn failed_reload_preserves_active_snapshot() {
        let directory = tempfile::tempdir().unwrap();
        let manager = ConfigManager::new(
            directory.path().join("config.json"),
            document("first"),
            1024,
        )
        .unwrap();
        assert!(
            manager
                .reload_json(br#"{"schema_version":999,"catalog_directory":"second"}"#)
                .is_err()
        );
        let active = manager.snapshot();
        assert_eq!(active.generation, 0);
        assert_eq!(active.value.catalog_directory, "first");
    }

    #[test]
    fn reload_swaps_complete_immutable_snapshot() {
        let directory = tempfile::tempdir().unwrap();
        let manager = ConfigManager::new(
            directory.path().join("config.json"),
            document("first"),
            1024,
        )
        .unwrap();
        let previous = manager.snapshot();
        let next = manager
            .reload_json(br#"{"schema_version":1,"catalog_directory":"second"}"#)
            .unwrap();
        assert_eq!(previous.value.catalog_directory, "first");
        assert_eq!(next.value.catalog_directory, "second");
        assert_eq!(next.generation, 1);
    }

    #[test]
    fn atomic_save_round_trips_active_document() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("config.json");
        let manager = ConfigManager::new(path.clone(), document("catalog"), 1024).unwrap();
        manager.save_active().unwrap();
        manager
            .reload_json(br#"{"schema_version":1,"catalog_directory":"updated"}"#)
            .unwrap();
        manager.save_active().unwrap();
        let saved: ConfigDocument = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        assert_eq!(saved, document("updated"));
    }

    #[test]
    fn data_dir_analysis_is_deterministic_bounded_and_content_free() {
        let directory = tempfile::tempdir().unwrap();
        fs::create_dir_all(directory.path().join("workspaces/demo/store")).unwrap();
        fs::create_dir_all(directory.path().join("security")).unwrap();
        fs::write(
            directory.path().join("workspaces/demo/store/datastore.xml"),
            b"<dataStore><password>must-not-appear</password></dataStore>",
        )
        .unwrap();
        fs::write(directory.path().join("security/config.xml"), b"<security/>").unwrap();
        fs::write(directory.path().join("README.txt"), b"opaque").unwrap();
        let first = analyze_data_dir(directory.path(), DataDirAnalysisLimits::default()).unwrap();
        let second = analyze_data_dir(directory.path(), DataDirAnalysisLimits::default()).unwrap();
        assert_eq!(first, second);
        assert_eq!(first.total_files, 3);
        assert_eq!(
            first.external_dependency_kinds,
            vec!["security-provider", "vector-datastore"]
        );
        assert!(first.entries.iter().all(|entry| {
            entry
                .sha256
                .as_ref()
                .is_some_and(|checksum| checksum.len() == 64)
        }));
        let report = serde_json::to_string(&first).unwrap();
        assert!(!report.contains("must-not-appear"));
        assert_eq!(
            analyze_data_dir(
                directory.path(),
                DataDirAnalysisLimits {
                    max_files: 2,
                    ..DataDirAnalysisLimits::default()
                }
            ),
            Err(DataDirError::LimitExceeded)
        );
    }

    #[test]
    fn a_running_server_does_not_read_or_limit_data_files() {
        let directory = tempfile::tempdir().unwrap();
        let (data, xml) = (
            directory.path().join("big.tif"),
            directory.path().join("global.xml"),
        );
        fs::write(&xml, b"<global/>").unwrap();
        let file = fs::File::create(&data).unwrap();
        file.set_len(DataDirAnalysisLimits::default().max_file_bytes + 1)
            .unwrap();
        assert_eq!(
            analyze_data_dir(directory.path(), DataDirAnalysisLimits::default()),
            Err(DataDirError::LimitExceeded)
        );
        let first = observe_data_dir(directory.path()).unwrap();
        assert_eq!(first, observe_data_dir(directory.path()).unwrap());
        assert_eq!(first.entries[0].sha256, None);
        assert!(first.entries[1].sha256.is_some());
        file.set_modified(std::time::SystemTime::UNIX_EPOCH)
            .unwrap();
        let touched = observe_data_dir(directory.path()).unwrap();
        assert_ne!(first, touched, "a data file was replaced");
        fs::write(&xml, b"<other_/>").unwrap();
        assert_ne!(touched, observe_data_dir(directory.path()).unwrap());
    }

    #[test]
    fn migration_dry_run_resumes_detects_tampering_and_rolls_back() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source");
        let destination = root.path().join("migrated");
        fs::create_dir(&source).unwrap();
        fs::write(source.join("a.xml"), b"alpha").unwrap();
        fs::create_dir(source.join("styles")).unwrap();
        fs::write(source.join("styles/b.sld"), b"bravo").unwrap();

        let dry_run = migrate_data_dir(
            &source,
            &destination,
            MigrationOptions {
                dry_run: true,
                ..MigrationOptions::default()
            },
        )
        .unwrap();
        assert_eq!(dry_run.state, MigrationState::DryRun);
        assert!(!destination.exists());

        let first = migrate_data_dir(
            &source,
            &destination,
            MigrationOptions {
                max_files_per_run: Some(1),
                ..MigrationOptions::default()
            },
        )
        .unwrap();
        assert_eq!(first.state, MigrationState::Incomplete);
        assert_eq!(first.completed_files, 1);
        fs::write(destination.join("a.xml"), b"tampered").unwrap();
        assert!(matches!(
            migrate_data_dir(&source, &destination, MigrationOptions::default()),
            Err(MigrationError::OutputChanged)
        ));
        fs::write(destination.join("a.xml"), b"alpha").unwrap();
        let complete =
            migrate_data_dir(&source, &destination, MigrationOptions::default()).unwrap();
        assert_eq!(complete.state, MigrationState::Complete);
        assert_eq!(complete.completed_files, 2);
        assert_eq!(
            fs::read(destination.join("styles/b.sld")).unwrap(),
            b"bravo"
        );

        fs::write(destination.join("unmanaged.txt"), b"preserve").unwrap();
        assert!(matches!(
            rollback_data_dir_migration(&destination),
            Err(MigrationError::UnmanagedDestination)
        ));
        assert_eq!(fs::read(destination.join("a.xml")).unwrap(), b"alpha");
        fs::remove_file(destination.join("unmanaged.txt")).unwrap();
        let rollback = rollback_data_dir_migration(&destination).unwrap();
        assert_eq!(rollback.state, MigrationState::RolledBack);
        assert!(!destination.exists());
        assert_eq!(fs::read(source.join("a.xml")).unwrap(), b"alpha");
    }

    #[test]
    #[ignore = "requires GEOSERVER_DATA_DIR pointing to a readable existing data directory"]
    fn integration_analyzes_existing_data_dir_without_writes() {
        let root = std::env::var_os("GEOSERVER_DATA_DIR").expect("GEOSERVER_DATA_DIR is required");
        let first = analyze_data_dir(Path::new(&root), DataDirAnalysisLimits::default()).unwrap();
        let second = analyze_data_dir(Path::new(&root), DataDirAnalysisLimits::default()).unwrap();
        assert_eq!(first, second);
        assert!(first.total_files > 0);
        assert!(first.entries.iter().all(|entry| {
            !entry.relative_path.contains("..")
                && entry
                    .sha256
                    .as_ref()
                    .is_none_or(|checksum| checksum.len() == 64)
        }));
    }

    #[test]
    #[ignore = "requires GEOSERVER_DATA_DIR and copies it only into an isolated temporary directory"]
    fn integration_migrates_and_rolls_back_existing_data_dir() {
        let root = std::env::var_os("GEOSERVER_DATA_DIR").expect("GEOSERVER_DATA_DIR is required");
        let source = Path::new(&root);
        let before = analyze_data_dir(source, DataDirAnalysisLimits::default()).unwrap();
        let temporary = tempfile::tempdir().unwrap();
        let destination = temporary.path().join("migrated");
        let dry_run = migrate_data_dir(
            source,
            &destination,
            MigrationOptions {
                dry_run: true,
                ..MigrationOptions::default()
            },
        )
        .unwrap();
        assert_eq!(dry_run.state, MigrationState::DryRun);
        let completed =
            migrate_data_dir(source, &destination, MigrationOptions::default()).unwrap();
        assert_eq!(completed.state, MigrationState::Complete);
        assert_eq!(completed.planned_files, completed.completed_files);
        let rolled_back = rollback_data_dir_migration(&destination).unwrap();
        assert_eq!(rolled_back.state, MigrationState::RolledBack);
        assert!(!destination.exists());
        let after = analyze_data_dir(source, DataDirAnalysisLimits::default()).unwrap();
        assert_eq!(before, after);
    }
}
