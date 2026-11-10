//! Recover only a prepared file whose last committed private copy matches the external fence.
use super::{
    Connection, GeoPackageStore, Path, StoreError, generation_matches, verify_identity,
    writable_connection,
};
use std::io::Read;
use tastegeo_datastore_api::local_source::LocalSourceSnapshot;

pub(super) fn recover(path: &Path, generation: &str) -> Result<(), StoreError> {
    let sidecar = |suffix: &str| {
        let mut p = path.as_os_str().to_os_string();
        p.push(suffix);
        std::path::PathBuf::from(p)
    };
    let journal = sidecar("-journal");
    if !journal.exists() {
        return Ok(());
    }
    let original = same_file::Handle::from_path(path).map_err(|_| StoreError::Backend)?;
    let pinned = LocalSourceSnapshot::capture(&[path.to_path_buf()], &[sidecar("-wal"), journal])?;
    let staged = pinned.reader_path(path)?;
    // SQLite rolls back the copied journal, never the source, before its fence is trusted.
    validate_committed_copy(&staged, generation)?;
    GeoPackageStore::open(&staged)?;
    pinned.verify(&tokio_util::sync::CancellationToken::new())?;
    verify_identity(path, &original)?;
    // A live writer keeps its SQLite lock: it is not mistaken for a crashed writer.
    let connection = writable_connection(path)?;
    generation_matches(&connection, generation, false)?;
    verify_identity(path, &original)?;
    equal_bytes(&staged, path)?;
    drop(connection);
    Ok(())
}

fn validate_committed_copy(path: &Path, generation: &str) -> Result<(), StoreError> {
    let connection: Connection = writable_connection(path)?;
    generation_matches(&connection, generation, false)
}

fn equal_bytes(expected: &Path, actual: &Path) -> Result<(), StoreError> {
    let mut a = std::fs::File::open(expected).map_err(|_| StoreError::Backend)?;
    let mut b = std::fs::File::open(actual).map_err(|_| StoreError::Backend)?;
    let mut left = vec![0u8; 65536];
    let mut right = vec![0u8; 65536];
    loop {
        let n = a.read(&mut left).map_err(|_| StoreError::Backend)?;
        let m = b.read(&mut right).map_err(|_| StoreError::Backend)?;
        if n != m || left[..n] != right[..m] {
            return Err(StoreError::Backend);
        }
        if n == 0 {
            return Ok(());
        }
    }
}
