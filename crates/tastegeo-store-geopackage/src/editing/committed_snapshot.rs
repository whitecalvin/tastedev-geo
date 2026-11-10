//! Compare pinned committed SQLite images, including WAL, without checkpointing the source.
use super::{Connection, GeoPackageStore, Path, StoreError, db_error, read_only};
use std::io::Read;
use tastegeo_datastore_api::local_source::MAX_LOCAL_SOURCE_BYTES;
use tokio_util::sync::CancellationToken;

fn wal(connection: &Connection) -> Result<bool, StoreError> {
    let mode: String = connection
        .query_row("PRAGMA journal_mode", [], |row| row.get(0))
        .map_err(db_error)?;
    Ok(mode.eq_ignore_ascii_case("wal"))
}

/// The caller owns BEGIN IMMEDIATE. SQLite may create WAL sidecars while opening the
/// source; this is not a new committed image. Compare every committed page before writing.
pub(super) fn verify_under_lock(
    connection: &Connection,
    path: &Path,
    before: &GeoPackageStore,
    cancellation: &CancellationToken,
) -> Result<(), StoreError> {
    if !wal(connection)? {
        return before.source.verify(cancellation);
    }
    // BEGIN alone does not pin a deferred read transaction. Establish its SQLite
    // view before comparing file bundles, so a later WAL commit cannot slip between
    // this check and the first generation/receipt read on the actual connection.
    let _: i64 = connection
        .query_row("SELECT count(*) FROM sqlite_master", [], |row| row.get(0))
        .map_err(db_error)?;
    if cancellation.is_cancelled() {
        return Err(StoreError::Cancelled);
    }
    let current = GeoPackageStore::open(path)?;
    equal_with_cancellation(before, &current, cancellation)?;
    current.source.verify(cancellation)
}

pub(super) fn equal(before: &GeoPackageStore, after: &GeoPackageStore) -> Result<(), StoreError> {
    equal_with_cancellation(before, after, &CancellationToken::new())
}

fn equal_with_cancellation(
    before: &GeoPackageStore,
    after: &GeoPackageStore,
    token: &CancellationToken,
) -> Result<(), StoreError> {
    let a = read_only(&before.path)?;
    let b = read_only(&after.path)?;
    if !wal(&a)? && !wal(&b)? {
        return equal_bytes(&before.path, &after.path, token);
    }
    // Backup reads the committed pager view, not an uncommitted WAL tail or the stale
    // main file. Both inputs are immutable private bundles. Never back up into the source.
    let directory = tempfile::Builder::new()
        .prefix("tastegeo-committed-")
        .tempdir()
        .map_err(|_| StoreError::Backend)?;
    let left = directory.path().join("before.gpkg");
    let right = directory.path().join("after.gpkg");
    materialize(&a, &left, token)?;
    materialize(&b, &right, token)?;
    equal_bytes(&left, &right, token)
}

fn materialize(
    source: &Connection,
    path: &Path,
    token: &CancellationToken,
) -> Result<(), StoreError> {
    let page_size: u64 = source
        .query_row("PRAGMA page_size", [], |r| r.get(0))
        .map_err(db_error)?;
    let pages: u64 = source
        .query_row("PRAGMA page_count", [], |r| r.get(0))
        .map_err(db_error)?;
    if page_size
        .checked_mul(pages)
        .is_none_or(|n| n > MAX_LOCAL_SOURCE_BYTES)
    {
        return Err(StoreError::Backend);
    }
    let mut destination = Connection::open(path).map_err(db_error)?;
    let backup = rusqlite::backup::Backup::new(source, &mut destination).map_err(db_error)?;
    loop {
        if token.is_cancelled() {
            return Err(StoreError::Cancelled);
        }
        match backup.step(128).map_err(db_error)? {
            rusqlite::backup::StepResult::Done => return Ok(()),
            rusqlite::backup::StepResult::More => {}
            _ => return Err(StoreError::Backend),
        }
    }
}

fn equal_bytes(left: &Path, right: &Path, token: &CancellationToken) -> Result<(), StoreError> {
    let mut left = std::fs::File::open(left).map_err(|_| StoreError::Backend)?;
    let mut right = std::fs::File::open(right).map_err(|_| StoreError::Backend)?;
    let mut a = vec![0; 65536];
    let mut b = vec![0; 65536];
    loop {
        if token.is_cancelled() {
            return Err(StoreError::Cancelled);
        }
        let n = left.read(&mut a).map_err(|_| StoreError::Backend)?;
        let m = right.read(&mut b).map_err(|_| StoreError::Backend)?;
        if n != m || a[..n] != b[..m] {
            return Err(StoreError::Backend);
        }
        if n == 0 {
            return Ok(());
        }
    }
}
