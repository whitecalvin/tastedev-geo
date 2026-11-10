//! Validate a private single-database rollback before permitting source-ledger recovery.
use super::ledger;
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};
use tastegeo_datastore_api::{StoreError, local_source::MAX_LOCAL_SOURCE_BYTES};
use tokio_util::sync::CancellationToken;

fn error<T>(_: T) -> StoreError {
    StoreError::Backend
}
fn journal(path: &Path) -> PathBuf {
    let mut n = path.as_os_str().to_os_string();
    n.push("-journal");
    n.into()
}
fn stamp(path: &Path) -> Result<(u64, std::time::SystemTime), StoreError> {
    let m = path.symlink_metadata().map_err(error)?;
    if !m.is_file() || m.file_type().is_symlink() {
        return Err(StoreError::InvalidSchema);
    }
    Ok((m.len(), m.modified().map_err(error)?))
}
fn copy(source: &Path, dest: Option<&Path>, remaining: &mut u64) -> Result<String, StoreError> {
    let mut input = File::open(source).map_err(error)?;
    let mut out = dest.map(File::create).transpose().map_err(error)?;
    let mut hash = Sha256::new();
    let mut buf = vec![0; 65_536];
    loop {
        let n = input.read(&mut buf).map_err(error)?;
        if n == 0 {
            break;
        }
        *remaining = remaining
            .checked_sub(u64::try_from(n).map_err(error)?)
            .ok_or(StoreError::InvalidSchema)?;
        hash.update(&buf[..n]);
        if let Some(o) = &mut out {
            o.write_all(&buf[..n]).map_err(error)?;
        }
    }
    Ok(format!("{:x}", hash.finalize()))
}
fn no_super_journal(path: &Path) -> Result<(), StoreError> {
    let mut file = File::open(path).map_err(error)?;
    let size = file.metadata().map_err(error)?.len();
    if size < 16 {
        return Ok(());
    }
    file.seek(SeekFrom::End(-16)).map_err(error)?;
    let mut tail = [0; 16];
    file.read_exact(&mut tail).map_err(error)?;
    if tail[8..] != [0xd9, 0xd5, 0x05, 0xf9, 0x20, 0xa1, 0x63, 0xd7] {
        return Ok(());
    }
    let count = u64::from(u32::from_be_bytes(tail[..4].try_into().map_err(error)?));
    if count == 0 {
        return Ok(());
    }
    if count > 32_768 || count > size - 16 {
        return Err(StoreError::InvalidSchema);
    }
    // Never let SQLite inspect an external super-journal named by a restore.
    // Reject the trailer regardless of platform-dependent signed-char checksums.
    Err(StoreError::InvalidSchema)
}
pub(super) fn recover(shape: &Path, generation: &str) -> Result<(), StoreError> {
    let db = ledger::path(shape);
    let log = journal(&db);
    if !log.try_exists().map_err(error)? {
        return Ok(());
    }
    no_super_journal(&log)?;
    let before = [stamp(&db)?, stamp(&log)?];
    let identities = [
        same_file::Handle::from_path(&db).map_err(error)?,
        same_file::Handle::from_path(&log).map_err(error)?,
    ];
    let directory = tempfile::Builder::new()
        .prefix("tastegeo-shape-recovery-")
        .tempdir()
        .map_err(error)?;
    let staged = directory.path().join("ledger.sqlite");
    let staged_log = journal(&staged);
    // Each ledger is bounded at4GiB, including a possible full-size rollback journal.
    let mut budget = 4 * MAX_LOCAL_SOURCE_BYTES;
    let hashes = [
        copy(&db, Some(&staged), &mut budget)?,
        copy(&log, Some(&staged_log), &mut budget)?,
    ];
    let private = ledger::connection(&staged, true)?;
    let s = ledger::state(&private, shape)?;
    let recovery:bool=private.query_row("SELECT EXISTS(SELECT 1 FROM pragma_table_info('tastegeo_shape_control') WHERE name='recovery_version')",[],|r|r.get(0)).map_err(error)?;
    let metadata = if recovery {
        Some(super::recovery::load(&private, shape)?.1)
    } else {
        None
    };
    if s.generation != generation && metadata.as_ref().is_none_or(|m| m.phase == "normal") {
        return Err(StoreError::TransactionFailed);
    }
    if recovery {
        // Validate the committed images before recovering source metadata. Raw files
        // may be an inconsistent restore; ordinary writes still reject that mismatch.
        let images = directory.path().join("images");
        std::fs::create_dir(&images).map_err(error)?;
        ledger::stage_images(
            &private,
            &images,
            "source.shp",
            &s.manifest,
            &CancellationToken::new(),
        )?;
    } else if s.published {
        ledger::check_files(shape, &s.manifest, &CancellationToken::new())?;
    } else {
        let old = s.previous.as_ref().ok_or(StoreError::InvalidSchema)?;
        let current = ledger::manifest(shape, &CancellationToken::new())?;
        if current
            .iter()
            .any(|(e, c)| Some(c) != old.get(e) && Some(c) != s.manifest.get(e))
        {
            return Err(StoreError::Backend);
        }
    }
    drop(private);
    for (i, path) in [&db, &log].into_iter().enumerate() {
        if stamp(path)? != before[i]
            || same_file::Handle::from_path(path).map_err(error)? != identities[i]
        {
            return Err(StoreError::Backend);
        }
        if copy(path, None, &mut (4 * MAX_LOCAL_SOURCE_BYTES))? != hashes[i] {
            return Err(StoreError::Backend);
        }
    }
    // SQLite respects a surviving writer's lock; this is not a forced rollback.
    let recovered = ledger::connection(&db, true)?;
    let observed = ledger::state(&recovered, shape)?;
    if observed != s || same_file::Handle::from_path(&db).map_err(error)? != identities[0] {
        return Err(StoreError::Backend);
    }
    drop(recovered);
    let mut a_budget = 2 * MAX_LOCAL_SOURCE_BYTES;
    let mut b_budget = 2 * MAX_LOCAL_SOURCE_BYTES;
    if copy(&db, None, &mut a_budget)? != copy(&staged, None, &mut b_budget)? {
        return Err(StoreError::Backend);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn super_journal_trailer_is_rejected_even_with_non_ascii_or_invalid_checksum() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("private-journal");
        for name in [b"external".as_slice(), b"\xffexternal".as_slice()] {
            for checksum in [0u32, u32::MAX] {
                let mut bytes = vec![0; 64];
                bytes.extend(name);
                bytes.extend(u32::try_from(name.len()).unwrap().to_be_bytes());
                bytes.extend(checksum.to_be_bytes());
                bytes.extend([0xd9, 0xd5, 0x05, 0xf9, 0x20, 0xa1, 0x63, 0xd7]);
                std::fs::write(&path, bytes).unwrap();
                assert!(matches!(
                    no_super_journal(&path),
                    Err(StoreError::InvalidSchema)
                ));
            }
        }
    }
}
