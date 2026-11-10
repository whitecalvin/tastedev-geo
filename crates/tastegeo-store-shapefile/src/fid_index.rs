//! `GeoTools` FIX v1: stable feature identifiers are independent of physical SHX positions.
use std::{
    fs::File,
    io::{BufReader, Read},
    path::Path,
    sync::Arc,
};
use tastegeo_datastore_api::StoreError;

const HEADER_BYTES: u64 = 13;
const RECORD_BYTES: u64 = 12;
const MAX_ENTRIES: u64 = 1_000_000;

#[derive(Debug, Clone, Default)]
pub(super) struct FidIndex {
    live: Option<Arc<Vec<u64>>>,
    dangling: Arc<Vec<u64>>,
}

pub(super) fn validate_size(path: &Path) -> Result<(), StoreError> {
    match std::fs::metadata(path.with_extension("fix")) {
        Ok(m)
            if m.is_file()
                && (HEADER_BYTES..=HEADER_BYTES + MAX_ENTRIES * RECORD_BYTES)
                    .contains(&m.len()) =>
        {
            Ok(())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        _ => Err(StoreError::InvalidSchema),
    }
}

impl FidIndex {
    pub(super) fn load(path: &Path, physical_records: u64) -> Result<Self, StoreError> {
        let file = match File::open(path.with_extension("fix")) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(_) => return Err(StoreError::InvalidSchema),
        };
        let size = file
            .metadata()
            .map_err(|_| StoreError::InvalidSchema)?
            .len();
        if !(HEADER_BYTES..=HEADER_BYTES + MAX_ENTRIES * RECORD_BYTES).contains(&size) {
            return Err(StoreError::InvalidSchema);
        }
        let mut reader = BufReader::new(file);
        let mut header = [0; 13];
        reader
            .read_exact(&mut header)
            .map_err(|_| StoreError::InvalidSchema)?;
        let entries = i64::from_be_bytes(
            header[1..9]
                .try_into()
                .map_err(|_| StoreError::InvalidSchema)?,
        );
        let removed = i32::from_be_bytes(
            header[9..13]
                .try_into()
                .map_err(|_| StoreError::InvalidSchema)?,
        );
        let entries = u64::try_from(entries).map_err(|_| StoreError::InvalidSchema)?;
        if header[0] != 1
            || removed < 0
            || entries > MAX_ENTRIES
            || physical_records > entries
            || size != HEADER_BYTES + entries * RECORD_BYTES
        {
            return Err(StoreError::InvalidSchema);
        }
        let mut ids = Vec::with_capacity(
            usize::try_from(physical_records).map_err(|_| StoreError::InvalidSchema)?,
        );
        let mut previous = None;
        let mut dangling = Vec::new();
        for record in 0..entries {
            let mut bytes = [0; 12];
            reader
                .read_exact(&mut bytes)
                .map_err(|_| StoreError::InvalidSchema)?;
            let id = u64::try_from(i64::from_be_bytes(
                bytes[..8]
                    .try_into()
                    .map_err(|_| StoreError::InvalidSchema)?,
            ))
            .map_err(|_| StoreError::InvalidSchema)?;
            let index = i32::from_be_bytes(
                bytes[8..]
                    .try_into()
                    .map_err(|_| StoreError::InvalidSchema)?,
            );
            if u64::try_from(index).ok() != Some(record) || previous.is_some_and(|p| p >= id) {
                return Err(StoreError::InvalidSchema);
            }
            previous = Some(id);
            // GeoTools can retain an entry beyond SHX after deleting the last row.
            // It must never resolve to another live feature or be returned by a scan.
            if record < physical_records {
                ids.push(id);
            } else {
                dangling.push(id);
            }
        }
        Ok(Self {
            live: Some(Arc::new(ids)),
            dangling: Arc::new(dangling),
        })
    }

    pub(super) fn record(&self, id: &str) -> Result<Option<u64>, StoreError> {
        let Ok(id) = id.parse::<u64>() else {
            return Ok(None);
        };
        if self.dangling.binary_search(&id).is_ok() {
            return Err(StoreError::UnavailableFeatureRecord);
        }
        Ok(match &self.live {
            Some(ids) => ids
                .binary_search(&id)
                .ok()
                .and_then(|n| u64::try_from(n).ok()),
            None => id.checked_sub(1),
        })
    }
    pub(super) fn id(&self, record: u64) -> Result<String, StoreError> {
        match &self.live {
            Some(ids) => ids
                .get(usize::try_from(record).map_err(|_| StoreError::Backend)?)
                .map(ToString::to_string)
                .ok_or(StoreError::Backend),
            None => record
                .checked_add(1)
                .map(|id| id.to_string())
                .ok_or(StoreError::Backend),
        }
    }
}
