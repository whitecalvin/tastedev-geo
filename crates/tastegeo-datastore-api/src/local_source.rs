//! Immutable local reader bundles with fail-closed source identity checks.
use std::fs::{File, Metadata};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use same_file::Handle;
use sha2::{Digest, Sha256};
use tokio_util::sync::CancellationToken;

use crate::StoreError;

/// Maximum aggregate bytes pinned by one read-only vector adapter (2 GiB).
pub const MAX_LOCAL_SOURCE_BYTES: u64 = 2 * 1024 * 1024 * 1024;

/// Largest bundle copied and hashed to pin its content; larger ones are read in place, because
/// every request re-reads a pinned source to check it.
pub const MAX_PINNED_BYTES: u64 = 16 * 1024 * 1024;

/// Path, size, modification time and (when pinned) content hash of every file of a bundle.
pub type LocalSourceFingerprint = Vec<(PathBuf, Option<(u64, SystemTime)>, Option<[u8; 32]>)>;

#[derive(Debug)]
struct Entry {
    path: PathBuf,
    canonical: Option<PathBuf>,
    handle: Option<Handle>,
    stamp: Option<(u64, SystemTime)>,
    digest: Option<[u8; 32]>,
}

/// One immutable bundle, shared by adapter clones and retained by in-flight readers.
/// Source changes never mutate the bundle or silently refresh cached schema/index data.
#[derive(Debug, Clone)]
pub struct LocalSourceSnapshot {
    /// The private copies; `None` when the source itself is read ([`Self::reference`]).
    directory: Option<Arc<tempfile::TempDir>>,
    entries: Arc<Vec<Entry>>,
}

fn stamp(metadata: &Metadata) -> Result<(u64, SystemTime), StoreError> {
    if !metadata.is_file() {
        return Err(StoreError::Backend);
    }
    Ok((
        metadata.len(),
        metadata.modified().map_err(|_| StoreError::Backend)?,
    ))
}

fn check_cancel(token: &CancellationToken) -> Result<(), StoreError> {
    if token.is_cancelled() {
        Err(StoreError::Cancelled)
    } else {
        Ok(())
    }
}

fn transfer(
    source: &mut File,
    mut output: Option<&mut File>,
    remaining: &mut u64,
    token: &CancellationToken,
) -> Result<[u8; 32], StoreError> {
    let mut digest = Sha256::new();
    let mut buffer = vec![0_u8; 64 * 1024].into_boxed_slice();
    loop {
        check_cancel(token)?;
        let size = source.read(&mut buffer).map_err(|_| StoreError::Backend)?;
        if size == 0 {
            break;
        }
        *remaining = remaining
            .checked_sub(size as u64)
            .ok_or(StoreError::Backend)?;
        digest.update(&buffer[..size]);
        if let Some(file) = output.as_mut() {
            file.write_all(&buffer[..size])
                .map_err(|_| StoreError::Backend)?;
        }
    }
    Ok(digest.finalize().into())
}

impl LocalSourceSnapshot {
    /// Verifies source bytes without blocking an asynchronous executor thread.
    ///
    /// # Errors
    /// Returns the same fixed source/cancellation errors as [`Self::verify`].
    pub async fn verify_async(&self, token: &CancellationToken) -> Result<(), StoreError> {
        let snapshot = self.clone();
        let token = token.child_token();
        let _cancel_on_drop = token.clone().drop_guard();
        tokio::task::spawn_blocking(move || snapshot.verify(&token))
            .await
            .map_err(|_| StoreError::Backend)?
    }

    /// Pins at most eight sibling regular files, including the absence of optional sidecars.
    ///
    /// # Errors
    /// Rejects unsafe paths, changing sources, missing required files and bundles over 2 GiB.
    /// Temporary copies are private and removed when the last reader releases this bundle.
    pub fn capture(required: &[PathBuf], optional: &[PathBuf]) -> Result<Self, StoreError> {
        if required.is_empty() || required.len() + optional.len() > 8 {
            return Err(StoreError::InvalidSchema);
        }
        let root = required[0]
            .parent()
            .ok_or(StoreError::InvalidSchema)?
            .canonicalize()
            .map_err(|_| StoreError::Backend)?;
        let directory = Arc::new(
            tempfile::Builder::new()
                .prefix("tastegeo-vector-")
                .tempdir()
                .map_err(|_| StoreError::Backend)?,
        );
        let token = CancellationToken::new();
        let mut remaining = MAX_LOCAL_SOURCE_BYTES;
        let mut entries = Vec::new();
        for (path, required) in required
            .iter()
            .map(|p| (p, true))
            .chain(optional.iter().map(|p| (p, false)))
        {
            let entry = pin_entry(
                path,
                &root,
                required,
                directory.path(),
                &mut remaining,
                &token,
            )?;
            if entries.iter().any(|e: &Entry| e.path == entry.path) {
                return Err(StoreError::InvalidSchema);
            }
            entries.push(entry);
        }
        let snapshot = Self {
            directory: Some(directory),
            entries: Arc::new(entries),
        };
        snapshot.verify(&token)?;
        Ok(snapshot)
    }

    /// Pins a small bundle like [`Self::capture`] and fences a larger one ([`MAX_PINNED_BYTES`]):
    /// its readers open the source itself, and [`Self::verify`] checks identity, size and
    /// modification time, not content.
    ///
    /// # Errors
    /// Rejects unsafe paths and missing required files.
    pub fn for_reading(required: &[PathBuf], optional: &[PathBuf]) -> Result<Self, StoreError> {
        let size = |path: &PathBuf| path.metadata().map_or(0, |metadata| metadata.len());
        if required.iter().chain(optional).map(size).sum::<u64>() <= MAX_PINNED_BYTES {
            return Self::capture(required, optional);
        }
        let root = required
            .first()
            .and_then(|path| path.parent()?.canonicalize().ok())
            .ok_or(StoreError::Backend)?;
        let entry = |path: &PathBuf, required: bool| {
            if path.parent().and_then(|p| p.canonicalize().ok()).as_deref() != Some(root.as_path())
            {
                return Err(StoreError::InvalidSchema);
            }
            let path = root.join(path.file_name().ok_or(StoreError::InvalidSchema)?);
            let canonical = match absent_or_canonical(&path, required)? {
                Some(canonical) if canonical.parent() == Some(root.as_path()) => canonical,
                Some(_) => return Err(StoreError::Backend),
                None => return Ok(Entry::absent(path)),
            };
            Ok(Entry {
                handle: Some(Handle::from_path(&path).map_err(|_| StoreError::Backend)?),
                stamp: Some(stamp(&path.metadata().map_err(|_| StoreError::Backend)?)?),
                canonical: Some(canonical),
                path,
                digest: None,
            })
        };
        let required = required.iter().map(|path| entry(path, true));
        let optional = optional.iter().map(|path| entry(path, false));
        Ok(Self {
            directory: None,
            entries: Arc::new(required.chain(optional).collect::<Result<_, _>>()?),
        })
    }

    /// Whether readers open the source itself instead of a private copy.
    #[must_use]
    pub fn reads_in_place(&self) -> bool {
        self.directory.is_none()
    }

    /// Identifies the files this bundle was opened from.
    #[must_use]
    pub fn fingerprint(&self) -> LocalSourceFingerprint {
        self.entries
            .iter()
            .map(|entry| (entry.path.clone(), entry.stamp, entry.digest))
            .collect()
    }

    /// Returns the immutable reader path; the bundle must outlive all readers of it.
    ///
    /// # Errors
    /// Returns a fixed error if the requested source was not pinned.
    pub fn reader_path(&self, original: &Path) -> Result<PathBuf, StoreError> {
        let normalized = original
            .parent()
            .ok_or(StoreError::Backend)?
            .canonicalize()
            .map_err(|_| StoreError::Backend)?
            .join(original.file_name().ok_or(StoreError::Backend)?);
        let entry = self
            .entries
            .iter()
            .find(|e| e.path == normalized && e.handle.is_some())
            .ok_or(StoreError::Backend)?;
        let Some(directory) = &self.directory else {
            return entry.canonical.clone().ok_or(StoreError::Backend);
        };
        directory
            .path()
            .join(original.file_name().ok_or(StoreError::Backend)?)
            .canonicalize()
            .map_err(|_| StoreError::Backend)
    }

    /// Cheap identity/presence/metadata fence used throughout a streaming read.
    ///
    /// # Errors
    /// Changed, deleted, redirected or newly present files fail closed without source details.
    pub fn verify_fast(&self, token: &CancellationToken) -> Result<(), StoreError> {
        check_cancel(token)?;
        for entry in self.entries.iter() {
            if let Some(expected) = &entry.handle {
                if entry.path.canonicalize().ok().as_ref() != entry.canonical.as_ref()
                    || Handle::from_path(&entry.path).map_err(|_| StoreError::Backend)? != *expected
                    || Some(stamp(
                        &entry.path.metadata().map_err(|_| StoreError::Backend)?,
                    )?) != entry.stamp
                {
                    return Err(StoreError::Backend);
                }
            } else if entry.path.symlink_metadata().is_ok()
                || entry
                    .path
                    .symlink_metadata()
                    .is_err_and(|e| e.kind() != std::io::ErrorKind::NotFound)
            {
                return Err(StoreError::Backend);
            }
        }
        Ok(())
    }

    /// Checks content too, including same-size edits with a restored modification time.
    ///
    /// # Errors
    /// Returns cancellation or a fixed backend error. Work is chunked and bounded by 2 GiB.
    pub fn verify(&self, token: &CancellationToken) -> Result<(), StoreError> {
        self.verify_fast(token)?;
        let mut remaining = MAX_LOCAL_SOURCE_BYTES;
        for entry in self.entries.iter().filter(|e| e.digest.is_some()) {
            let mut file = File::open(&entry.path).map_err(|_| StoreError::Backend)?;
            if Some(
                Handle::from_file(file.try_clone().map_err(|_| StoreError::Backend)?)
                    .map_err(|_| StoreError::Backend)?,
            )
            .as_ref()
                != entry.handle.as_ref()
                || Some(transfer(&mut file, None, &mut remaining, token)?) != entry.digest
            {
                return Err(StoreError::Backend);
            }
        }
        self.verify_fast(token)
    }
}

impl Entry {
    fn absent(path: PathBuf) -> Self {
        Self {
            path,
            canonical: None,
            handle: None,
            stamp: None,
            digest: None,
        }
    }
}

/// The canonical path, or `None` for an optional file that does not exist.
fn absent_or_canonical(path: &Path, required: bool) -> Result<Option<PathBuf>, StoreError> {
    match path.canonicalize() {
        Ok(canonical) => Ok(Some(canonical)),
        Err(error)
            if !required
                && error.kind() == std::io::ErrorKind::NotFound
                && path.symlink_metadata().is_err() =>
        {
            Ok(None)
        }
        Err(_) => Err(StoreError::Backend),
    }
}

fn pin_entry(
    path: &Path,
    root: &Path,
    required: bool,
    directory: &Path,
    remaining: &mut u64,
    token: &CancellationToken,
) -> Result<Entry, StoreError> {
    if path.parent().and_then(|p| p.canonicalize().ok()).as_deref() != Some(root) {
        return Err(StoreError::InvalidSchema);
    }
    let path = root.join(path.file_name().ok_or(StoreError::InvalidSchema)?);
    let Some(canonical) = absent_or_canonical(&path, required)? else {
        return Ok(Entry::absent(path));
    };
    if canonical.parent() != Some(root) {
        return Err(StoreError::Backend);
    }
    let mut source = File::open(&path).map_err(|_| StoreError::Backend)?;
    let stamp = stamp(&source.metadata().map_err(|_| StoreError::Backend)?)?;
    if stamp.0 > *remaining {
        return Err(StoreError::Backend);
    }
    let handle = Handle::from_file(source.try_clone().map_err(|_| StoreError::Backend)?)
        .map_err(|_| StoreError::Backend)?;
    let mut copy = File::create(directory.join(path.file_name().ok_or(StoreError::InvalidSchema)?))
        .map_err(|_| StoreError::Backend)?;
    let digest = transfer(&mut source, Some(&mut copy), remaining, token)?;
    Ok(Entry {
        path,
        canonical: Some(canonical),
        handle: Some(handle),
        stamp: Some(stamp),
        digest: Some(digest),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_replacement_is_a_new_generation_and_oversized_source_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("source.shp");
        let other = dir.path().join("new.shp");
        std::fs::write(&path, b"same").unwrap();
        let source = LocalSourceSnapshot::capture(std::slice::from_ref(&path), &[]).unwrap();
        let modified = path.metadata().unwrap().modified().unwrap();
        std::fs::write(&other, b"same").unwrap();
        File::options()
            .write(true)
            .open(&other)
            .unwrap()
            .set_modified(modified)
            .unwrap();
        std::fs::rename(&path, dir.path().join("former.shp")).unwrap();
        std::fs::rename(&other, &path).unwrap();
        assert!(source.verify_fast(&CancellationToken::new()).is_err());
        File::create(&other)
            .unwrap()
            .set_len(MAX_LOCAL_SOURCE_BYTES + 1)
            .unwrap();
        assert!(LocalSourceSnapshot::capture(&[other], &[]).is_err());
    }

    #[test]
    fn a_referenced_source_is_read_in_place_and_fails_after_a_change() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("large.shp");
        let sidecar = path.with_extension("cpg");
        let open = || {
            LocalSourceSnapshot::for_reading(
                std::slice::from_ref(&path),
                std::slice::from_ref(&sidecar),
            )
        };
        assert!(open().is_err());
        std::fs::write(&path, b"original").unwrap();
        assert!(!open().unwrap().reads_in_place());
        File::create(&path)
            .unwrap()
            .set_len(MAX_PINNED_BYTES + 1)
            .unwrap();
        let source = open().unwrap();
        assert!(source.reads_in_place());
        assert_eq!(
            source.reader_path(&path).unwrap(),
            path.canonicalize().unwrap()
        );
        source.verify(&CancellationToken::new()).unwrap();
        assert_eq!(source.fingerprint(), open().unwrap().fingerprint());
        std::fs::write(&sidecar, b"UTF-8").unwrap();
        assert!(source.verify(&CancellationToken::new()).is_err());
        assert_ne!(source.fingerprint(), open().unwrap().fingerprint());
        std::fs::remove_file(&sidecar).unwrap();
        source.verify(&CancellationToken::new()).unwrap();
        std::fs::write(&path, b"shorter content").unwrap();
        assert!(source.verify(&CancellationToken::new()).is_err());
    }

    #[test]
    fn immutable_bytes_and_content_fence_survive_same_size_restored_timestamp_edit() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("data.gpkg");
        std::fs::write(&path, b"original").unwrap();
        let snapshot = LocalSourceSnapshot::capture(std::slice::from_ref(&path), &[]).unwrap();
        let reader = snapshot.reader_path(&path).unwrap();
        let modified = path.metadata().unwrap().modified().unwrap();
        std::fs::write(&path, b"replaced").unwrap();
        File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(modified)
            .unwrap();
        assert!(snapshot.verify(&CancellationToken::new()).is_err());
        assert_eq!(std::fs::read(&reader).unwrap(), b"original");
        let clone = snapshot.clone();
        drop(snapshot);
        assert!(reader.exists());
        drop(clone);
        assert!(!reader.exists());
    }

    #[test]
    fn optional_presence_deletion_and_cancellation_fail_closed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("data.shp");
        let cpg = path.with_extension("cpg");
        std::fs::write(&path, b"data").unwrap();
        let snapshot =
            LocalSourceSnapshot::capture(std::slice::from_ref(&path), std::slice::from_ref(&cpg))
                .unwrap();
        let token = CancellationToken::new();
        token.cancel();
        assert!(matches!(
            snapshot.verify(&token),
            Err(StoreError::Cancelled)
        ));
        std::fs::write(&cpg, b"UTF-8").unwrap();
        assert!(snapshot.verify_fast(&CancellationToken::new()).is_err());
        std::fs::remove_file(&cpg).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert!(snapshot.verify_fast(&CancellationToken::new()).is_err());
    }
}
