//! One SQLite commit decision stores both component bytes and scoped operation receipts.
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use tastegeo_datastore_api::{
    EditIntent, EditReceipt, StoreError, local_source::MAX_LOCAL_SOURCE_BYTES,
};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

pub(super) const EXTENSIONS: [&str; 9] = [
    "shp", "shx", "dbf", "prj", "cpg", "fix", "qix", "sbn", "sbx",
];
const REQUIRED: [&str; 4] = ["shp", "shx", "dbf", "prj"];
const CHUNK: usize = 1_048_576;
const LEDGER_LIMIT: u64 = 2 * MAX_LOCAL_SOURCE_BYTES;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Component {
    pub bytes: u64,
    pub sha256: String,
}
pub(super) type Manifest = BTreeMap<String, Option<Component>>;
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct State {
    pub identity: String,
    pub generation: String,
    pub revision: String,
    pub published: bool,
    pub root: String,
    pub manifest: Manifest,
    pub previous: Option<Manifest>,
}
fn error<T>(_: T) -> StoreError {
    StoreError::TransactionFailed
}
fn schema<T>(_: T) -> StoreError {
    StoreError::InvalidSchema
}
pub(super) fn cancelled(token: &CancellationToken) -> Result<(), StoreError> {
    if token.is_cancelled() {
        Err(StoreError::Cancelled)
    } else {
        Ok(())
    }
}
pub(super) fn path(shape: &Path) -> PathBuf {
    shape.with_extension("tastegeo-edit.sqlite")
}
fn root(shape: &Path) -> Result<String, StoreError> {
    let canonical = if shape.try_exists().map_err(schema)? {
        shape.canonicalize().map_err(schema)?
    } else {
        shape
            .parent()
            .ok_or(StoreError::InvalidSchema)?
            .canonicalize()
            .map_err(schema)?
            .join(shape.file_name().ok_or(StoreError::InvalidSchema)?)
    };
    Ok(format!(
        "{:x}",
        Sha256::digest(
            canonical
                .to_str()
                .ok_or(StoreError::InvalidSchema)?
                .as_bytes()
        )
    ))
}
pub(super) fn connection(path: &Path, writable: bool) -> Result<Connection, StoreError> {
    let flags = if writable {
        OpenFlags::SQLITE_OPEN_READ_WRITE
    } else {
        OpenFlags::SQLITE_OPEN_READ_ONLY
    };
    let c = Connection::open_with_flags(path, flags | OpenFlags::SQLITE_OPEN_NO_MUTEX)
        .map_err(error)?;
    c.busy_timeout(Duration::from_millis(250)).map_err(error)?;
    c.execute_batch("PRAGMA trusted_schema=OFF;PRAGMA foreign_keys=ON;")
        .map_err(error)?;
    if writable {
        c.execute_batch("PRAGMA synchronous=FULL;").map_err(error)?;
    }
    let mode: String = c
        .query_row("PRAGMA journal_mode", [], |r| r.get(0))
        .map_err(error)?;
    if !mode.eq_ignore_ascii_case("delete") {
        return Err(StoreError::InvalidSchema);
    }
    if !writable {
        c.pragma_update(None, "query_only", true).map_err(error)?;
    }
    Ok(c)
}
fn valid_generation(generation: &str) -> bool {
    generation.len() == 36
        && Uuid::parse_str(generation).is_ok()
        && generation == generation.to_ascii_lowercase()
}
fn valid_intent(intent: &EditIntent) -> Result<(), StoreError> {
    if !valid_generation(&intent.generation)
        || intent.key.is_empty()
        || intent.key.len() > 160
        || !intent
            .key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        || intent.scope.is_empty()
        || intent.scope.len() > 4096
        || intent.digest.len() != 64
        || !intent.digest.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(StoreError::InvalidQuery);
    }
    Ok(())
}
pub(super) fn receipt(
    c: &Connection,
    intent: &EditIntent,
) -> Result<Option<EditReceipt>, StoreError> {
    valid_intent(intent)?;
    let result = lookup_receipt(c, &intent.key, &intent.generation)?;
    if result
        .as_ref()
        .is_some_and(|r| r.scope != intent.scope || r.digest != intent.digest)
    {
        return Err(StoreError::TransactionConflict);
    }
    Ok(result)
}
pub(super) fn lookup_receipt(
    c: &Connection,
    key: &str,
    generation: &str,
) -> Result<Option<EditReceipt>, StoreError> {
    if !valid_generation(generation)
        || key.is_empty()
        || key.len() > 160
        || !key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return Err(StoreError::InvalidQuery);
    }
    let result=c.query_row("SELECT scope,digest,result FROM tastegeo_shape_receipts WHERE key=?1 AND generation=?2",params![key,generation],|r|{
        let bounded=|index,max|->rusqlite::Result<String>{
            let value=r.get_ref(index)?.as_str()?;
            if value.len()>max{return Err(rusqlite::Error::InvalidQuery);}Ok(value.to_owned())
        };
        Ok(EditReceipt{scope:bounded(0,4096)?,digest:bounded(1,64)?,result:bounded(2,1_048_576)?})
    }).optional().map_err(schema)?;
    Ok(result)
}

/// Record the complete new bundle and its result in the caller's transaction.
/// Filesystem publication happens only after this SQLite transaction commits.
#[cfg(test)]
pub(super) fn decide(
    c: &Connection,
    shape: &Path,
    expected: &State,
    staged: &Path,
    intent: &EditIntent,
    result: &str,
    token: &CancellationToken,
) -> Result<State, StoreError> {
    let decoded = super::super::ShapefileStore::open_within(
        staged.parent().ok_or(StoreError::InvalidSchema)?,
        staged,
    )?;
    decide_bundle(
        c,
        shape,
        expected,
        staged,
        &decoded,
        Some((intent, result)),
        token,
    )
}
pub(super) fn decide_bundle(
    c: &Connection,
    shape: &Path,
    expected: &State,
    staged: &Path,
    decoded: &super::super::ShapefileStore,
    record: Option<(&EditIntent, &str)>,
    token: &CancellationToken,
) -> Result<State, StoreError> {
    cancelled(token)?;
    if c.is_autocommit() {
        return Err(StoreError::InvalidQuery);
    }
    if let Some((intent, result)) = record {
        valid_intent(intent)?;
        if result.len() > 1_048_576 || serde_json::from_str::<serde_json::Value>(result).is_err() {
            return Err(StoreError::InvalidQuery);
        }
    }
    let observed = state(c, shape)?;
    if observed != *expected || !observed.published {
        return Err(StoreError::TransactionConflict);
    }
    if let Some((intent, _)) = record
        && (observed.generation != intent.generation || receipt(c, intent)?.is_some())
    {
        return Err(StoreError::TransactionConflict);
    }
    check_files(shape, &observed.manifest, token)?;
    let next = manifest(staged, token)?;
    decoded.source.verify(token)?;
    decoded.control.verify(token)?;
    for ext in ["shp", "shx", "dbf", "prj", "cpg", "fix"] {
        if component(&decoded.path.with_extension(ext), token)? != next[ext] {
            return Err(StoreError::InvalidSchema);
        }
    }
    // Savepoint prevents a failed image copy from poisoning an otherwise reusable transaction.
    c.execute_batch("SAVEPOINT tastegeo_shape_decision")
        .map_err(error)?;
    let decision = (|| {
        store_images(c, staged, &next, token)?;
        check_files(shape, &observed.manifest, token)?;
        let revision = Uuid::new_v4().to_string();
        let changed=c.execute("UPDATE tastegeo_shape_control SET revision=?1,published=0,manifest=?2,previous=?3 WHERE singleton=1 AND revision=?4 AND published=1",params![revision,serde_json::to_string(&next).map_err(error)?,serde_json::to_string(&observed.manifest).map_err(error)?,observed.revision]).map_err(error)?;
        if changed != 1 {
            return Err(StoreError::TransactionConflict);
        }
        if let Some((intent, result)) = record {
            c.execute(
                "INSERT INTO tastegeo_shape_receipts VALUES(?1,?2,?3,?4,?5)",
                params![
                    intent.key,
                    intent.generation,
                    intent.scope,
                    intent.digest,
                    result
                ],
            )
            .map_err(error)?;
        }
        cancelled(token)?;
        state(c, shape)
    })();
    match decision {
        Ok(next) => {
            c.execute_batch("RELEASE tastegeo_shape_decision")
                .map_err(error)?;
            Ok(next)
        }
        Err(e) => {
            c.execute_batch("ROLLBACK TO tastegeo_shape_decision;RELEASE tastegeo_shape_decision")
                .map_err(error)?;
            Err(e)
        }
    }
}
fn parse_manifest(raw: &str) -> Result<Manifest, StoreError> {
    if raw.len() > 65_536 {
        return Err(StoreError::InvalidSchema);
    }
    let m: Manifest = serde_json::from_str(raw).map_err(schema)?;
    if m.len() != EXTENSIONS.len()
        || EXTENSIONS.iter().any(|e| !m.contains_key(*e))
        || REQUIRED
            .iter()
            .any(|e| m.get(*e).is_none_or(Option::is_none))
    {
        return Err(StoreError::InvalidSchema);
    }
    let mut total = 0u64;
    for c in m.values().flatten() {
        total = total
            .checked_add(c.bytes)
            .ok_or(StoreError::InvalidSchema)?;
        if c.sha256.len() != 64
            || !c
                .sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            || total > MAX_LOCAL_SOURCE_BYTES
        {
            return Err(StoreError::InvalidSchema);
        }
    }
    Ok(m)
}
pub(super) fn state(c: &Connection, shape: &Path) -> Result<State, StoreError> {
    let allowed = [
        "tastegeo_shape_control",
        "tastegeo_shape_images",
        "tastegeo_shape_receipts",
        "tastegeo_shape_recovery",
        "tastegeo_shape_recovery_events",
    ];
    let mut layout = c
        .prepare("SELECT type,CASE WHEN length(CAST(name AS BLOB))<=64 THEN name ELSE NULL END FROM sqlite_master WHERE substr(name,1,7)!='sqlite_' LIMIT 6")
        .map_err(schema)?;
    let objects = layout
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(schema)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(schema)?;
    if objects.len() > 5
        || objects
            .iter()
            .any(|(kind, name)| kind != "table" || !allowed.contains(&name.as_str()))
    {
        return Err(StoreError::InvalidSchema);
    }
    for (_, name) in &objects {
        let linked: bool = c
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM pragma_foreign_key_list(?1))",
                [name],
                |r| r.get(0),
            )
            .map_err(schema)?;
        if linked {
            return Err(StoreError::InvalidSchema);
        }
    }
    let mut statement=c.prepare("SELECT singleton,version,identity,generation,revision,published,root,manifest,previous FROM tastegeo_shape_control LIMIT 2").map_err(schema)?;
    let mut rows = statement.query([]).map_err(schema)?;
    let r = rows
        .next()
        .map_err(schema)?
        .ok_or(StoreError::InvalidSchema)?;
    if r.get::<_, i64>(0).map_err(schema)? != 1 || r.get::<_, i64>(1).map_err(schema)? != 1 {
        return Err(StoreError::InvalidSchema);
    }
    // Validate borrowed SQLite values before allocating strings from an untrusted restore.
    let text = |column, max| -> Result<String, StoreError> {
        let raw = r
            .get_ref(column)
            .map_err(schema)?
            .as_str()
            .map_err(schema)?;
        if raw.len() > max {
            return Err(StoreError::InvalidSchema);
        }
        Ok(raw.to_owned())
    };
    let identity = text(2, 36)?;
    let generation = text(3, 36)?;
    let revision = text(4, 36)?;
    let published = r.get::<_, i64>(5).map_err(schema)?;
    let root_hash = text(6, 64)?;
    let manifest = parse_manifest(&text(7, 65_536)?)?;
    let previous = match r.get_ref(8).map_err(schema)? {
        rusqlite::types::ValueRef::Null => None,
        _ => Some(parse_manifest(&text(8, 65_536)?)?),
    };
    if !valid_generation(&identity)
        || !valid_generation(&generation)
        || !valid_generation(&revision)
        || !matches!(published, 0 | 1)
        || root_hash != root(shape)?
        || (published == 1) != previous.is_none()
    {
        return Err(StoreError::InvalidSchema);
    }
    let result = State {
        identity,
        generation,
        revision,
        published: published == 1,
        root: root_hash,
        manifest,
        previous,
    };
    if rows.next().map_err(schema)?.is_some() {
        return Err(StoreError::InvalidSchema);
    }
    Ok(result)
}
fn component(path: &Path, token: &CancellationToken) -> Result<Option<Component>, StoreError> {
    let m = match path.symlink_metadata() {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(schema(e)),
    };
    if !m.is_file() || m.file_type().is_symlink() || m.len() > MAX_LOCAL_SOURCE_BYTES {
        return Err(StoreError::InvalidSchema);
    }
    let mut file = File::open(path).map_err(schema)?;
    let mut digest = Sha256::new();
    let mut buffer = vec![0; 65_536];
    let mut bytes = 0u64;
    loop {
        cancelled(token)?;
        let n = file.read(&mut buffer).map_err(error)?;
        if n == 0 {
            break;
        }
        bytes = bytes
            .checked_add(u64::try_from(n).map_err(error)?)
            .ok_or(StoreError::InvalidSchema)?;
        if bytes > MAX_LOCAL_SOURCE_BYTES {
            return Err(StoreError::InvalidSchema);
        }
        digest.update(&buffer[..n]);
    }
    Ok(Some(Component {
        bytes,
        sha256: format!("{:x}", digest.finalize()),
    }))
}
pub(super) fn manifest(shape: &Path, token: &CancellationToken) -> Result<Manifest, StoreError> {
    let mut m = Manifest::new();
    let mut total = 0u64;
    for ext in EXTENSIONS {
        let value = component(&shape.with_extension(ext), token)?;
        if let Some(c) = &value {
            total = total
                .checked_add(c.bytes)
                .ok_or(StoreError::InvalidSchema)?;
        }
        if total > MAX_LOCAL_SOURCE_BYTES {
            return Err(StoreError::InvalidSchema);
        }
        m.insert(ext.into(), value);
    }
    parse_manifest(&serde_json::to_string(&m).map_err(error)?)
}
pub(super) fn check_files(
    shape: &Path,
    expected: &Manifest,
    token: &CancellationToken,
) -> Result<(), StoreError> {
    if &manifest(shape, token)? == expected {
        Ok(())
    } else {
        Err(StoreError::Backend)
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Guard {
    ledger: PathBuf,
    shape: PathBuf,
    expected: Option<State>,
    identity: Option<Arc<same_file::Handle>>,
}
impl Guard {
    pub(crate) fn capture(shape: &Path) -> Result<Self, StoreError> {
        let ledger = path(shape);
        if !ledger.try_exists().map_err(schema)? {
            return Ok(Self {
                ledger,
                shape: shape.into(),
                expected: None,
                identity: None,
            });
        }
        if ledger
            .symlink_metadata()
            .map_err(schema)?
            .file_type()
            .is_symlink()
        {
            return Err(StoreError::InvalidSchema);
        }
        let identity = Arc::new(same_file::Handle::from_path(&ledger).map_err(schema)?);
        let c = connection(&ledger, false)?;
        c.execute_batch("BEGIN").map_err(error)?;
        let expected = state(&c, shape)?;
        if !expected.published {
            return Err(StoreError::Backend);
        }
        Ok(Self {
            ledger,
            shape: shape.into(),
            expected: Some(expected),
            identity: Some(identity),
        })
    }
    pub(crate) fn is_editable(&self) -> bool {
        self.expected.is_some()
    }
    pub(crate) async fn verify_async(&self, token: &CancellationToken) -> Result<(), StoreError> {
        let guard = self.clone();
        let token = token.child_token();
        tokio::task::spawn_blocking(move || guard.verify(&token))
            .await
            .map_err(error)?
    }
    pub(crate) fn verify(&self, token: &CancellationToken) -> Result<(), StoreError> {
        cancelled(token)?;
        let Some(expected) = &self.expected else {
            return if self.ledger.try_exists().map_err(schema)? {
                Err(StoreError::Backend)
            } else {
                Ok(())
            };
        };
        let actual = same_file::Handle::from_path(&self.ledger).map_err(error)?;
        if self.identity.as_ref().is_none_or(|h| h.as_ref() != &actual) {
            return Err(StoreError::Backend);
        }
        let c = connection(&self.ledger, false)?;
        c.execute_batch("BEGIN").map_err(error)?;
        let observed = state(&c, &self.shape)?;
        if &observed != expected || !observed.published {
            return Err(StoreError::Backend);
        }
        Ok(())
    }
    pub(crate) fn validate_bundle(
        &self,
        private_shape: &Path,
        token: &CancellationToken,
    ) -> Result<(), StoreError> {
        self.verify(token)?;
        if let Some(s) = &self.expected {
            // The reader consumes these six files. Auxiliary spatial indexes are not used.
            for ext in ["shp", "shx", "dbf", "prj", "cpg", "fix"] {
                if component(&private_shape.with_extension(ext), token)? != s.manifest[ext] {
                    return Err(StoreError::Backend);
                }
            }
        }
        self.verify(token)
    }
}

#[cfg(test)]
pub(super) fn prepare(shape: &Path, generation: &str) -> Result<(), StoreError> {
    let original = super::super::ShapefileStore::open_within(
        shape.parent().ok_or(StoreError::InvalidSchema)?,
        shape,
    )?;
    prepare_source(shape, generation, &original)
}
pub(super) fn prepare_source(
    shape: &Path,
    generation: &str,
    original: &super::super::ShapefileStore,
) -> Result<(), StoreError> {
    if !valid_generation(generation) {
        return Err(StoreError::InvalidQuery);
    }
    let ledger = path(shape);
    if ledger.try_exists().map_err(error)? {
        super::journal_recovery::recover(shape, generation)?;
        let c = connection(&ledger, false)?;
        let s = state(&c, shape)?;
        if s.generation != generation || !s.published {
            return Err(StoreError::TransactionFailed);
        }
        check_files(shape, &s.manifest, &CancellationToken::new())?;
        let marker:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM pragma_table_info('tastegeo_shape_control') WHERE name='recovery_version')",[],|r|r.get(0)).map_err(schema)?;
        if marker {
            super::recovery::load(&c, shape)?;
            return Ok(());
        }
        drop(c);
        let identity = same_file::Handle::from_path(&ledger).map_err(error)?;
        let c = connection(&ledger, true)?;
        c.execute_batch("BEGIN IMMEDIATE").map_err(error)?;
        if state(&c, shape)? != s
            || same_file::Handle::from_path(&ledger).map_err(error)? != identity
        {
            return Err(StoreError::TransactionConflict);
        }
        check_files(shape, &s.manifest, &CancellationToken::new())?;
        // Only explicit preparation migrates the pre-recovery development format.
        // Missing current recovery metadata is never treated as legacy or repaired.
        c.execute_batch("ALTER TABLE tastegeo_shape_control ADD COLUMN recovery_version INTEGER NOT NULL DEFAULT 1 CHECK(recovery_version=1)").map_err(error)?;
        super::recovery::install(&c, generation, "maintenance")?;
        c.execute_batch("COMMIT").map_err(error)?;
        return Ok(());
    }
    let token = CancellationToken::new();
    let expected = manifest(shape, &token)?;
    let dir = tempfile::Builder::new()
        .prefix(".tastegeo-shape-prepare-")
        .tempdir_in(shape.parent().ok_or(StoreError::InvalidSchema)?)
        .map_err(error)?;
    let staged = dir.path().join("ledger.sqlite");
    let c = Connection::open(&staged).map_err(error)?;
    c.execute_batch("PRAGMA journal_mode=DELETE;PRAGMA synchronous=FULL;BEGIN IMMEDIATE;
       CREATE TABLE tastegeo_shape_control(singleton INTEGER PRIMARY KEY CHECK(singleton=1),version INTEGER NOT NULL CHECK(version=1),identity TEXT NOT NULL,generation TEXT NOT NULL,revision TEXT NOT NULL,published INTEGER NOT NULL CHECK(published IN(0,1)),root TEXT NOT NULL,manifest TEXT NOT NULL,previous TEXT,recovery_version INTEGER NOT NULL DEFAULT 1 CHECK(recovery_version=1));
       CREATE TABLE tastegeo_shape_images(component TEXT NOT NULL,part INTEGER NOT NULL,bytes BLOB NOT NULL,PRIMARY KEY(component,part)) WITHOUT ROWID;
       CREATE TABLE tastegeo_shape_receipts(key TEXT PRIMARY KEY NOT NULL,generation TEXT NOT NULL,scope TEXT NOT NULL,digest TEXT NOT NULL,result TEXT NOT NULL);").map_err(error)?;
    c.execute(
        "INSERT INTO tastegeo_shape_control(singleton,version,identity,generation,revision,published,root,manifest,previous) VALUES(1,1,?1,?2,?3,1,?4,?5,NULL)",
        params![
            Uuid::new_v4().to_string(),
            generation,
            Uuid::new_v4().to_string(),
            root(shape)?,
            serde_json::to_string(&expected).map_err(error)?
        ],
    )
    .map_err(error)?;
    store_images(&c, shape, &expected, &token)?;
    super::recovery::install(&c, generation, "normal")?;
    original.source.verify(&token)?;
    check_files(shape, &expected, &token)?;
    c.execute_batch("COMMIT").map_err(error)?;
    drop(c);
    OpenOptions::new()
        .write(true)
        .open(&staged)
        .map_err(error)?
        .sync_all()
        .map_err(error)?;
    // Same-directory hard link publishes a complete ledger without replacing any existing file.
    std::fs::hard_link(&staged, &ledger).map_err(error)?;
    sync_parent(shape)?;
    Ok(())
}
pub(super) fn store_images(
    c: &Connection,
    shape: &Path,
    m: &Manifest,
    token: &CancellationToken,
) -> Result<(), StoreError> {
    c.execute("DELETE FROM tastegeo_shape_images", [])
        .map_err(error)?;
    let mut insert = c
        .prepare("INSERT INTO tastegeo_shape_images VALUES(?1,?2,?3)")
        .map_err(error)?;
    for (ext, value) in m {
        if let Some(expected) = value {
            let mut f = File::open(shape.with_extension(ext)).map_err(error)?;
            let mut buffer = vec![0; CHUNK];
            let mut part = 0i64;
            let mut count = 0u64;
            let mut hash = Sha256::new();
            loop {
                cancelled(token)?;
                let n = f.read(&mut buffer).map_err(error)?;
                if n == 0 {
                    break;
                }
                count += u64::try_from(n).map_err(error)?;
                if count > expected.bytes {
                    return Err(StoreError::Backend);
                }
                hash.update(&buffer[..n]);
                insert
                    .execute(params![ext, part, &buffer[..n]])
                    .map_err(error)?;
                part += 1;
            }
            if count != expected.bytes || format!("{:x}", hash.finalize()) != expected.sha256 {
                return Err(StoreError::Backend);
            }
        }
    }
    let bytes: u64 = c
        .query_row("PRAGMA page_count", [], |r| r.get::<_, u64>(0))
        .map_err(error)?;
    let page: u64 = c
        .query_row("PRAGMA page_size", [], |r| r.get::<_, u64>(0))
        .map_err(error)?;
    if bytes.checked_mul(page).is_none_or(|v| v > LEDGER_LIMIT) {
        return Err(StoreError::Backend);
    }
    Ok(())
}
pub(super) fn stage_images(
    c: &Connection,
    dir: &Path,
    name: &str,
    m: &Manifest,
    token: &CancellationToken,
) -> Result<PathBuf, StoreError> {
    let shape = dir.join(name);
    let mut statement = c
        .prepare("SELECT part,bytes FROM tastegeo_shape_images WHERE component=?1 ORDER BY part")
        .map_err(error)?;
    for (ext, value) in m {
        if let Some(expected) = value {
            let mut output = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(shape.with_extension(ext))
                .map_err(error)?;
            let mut rows = statement.query([ext]).map_err(error)?;
            let mut part = 0i64;
            let mut count = 0u64;
            let mut hash = Sha256::new();
            while let Some(row) = rows.next().map_err(error)? {
                cancelled(token)?;
                let index: i64 = row.get(0).map_err(error)?;
                let raw = row.get_ref(1).map_err(error)?.as_blob().map_err(error)?;
                if index != part || raw.is_empty() || raw.len() > CHUNK {
                    return Err(StoreError::InvalidSchema);
                }
                part += 1;
                count += u64::try_from(raw.len()).map_err(error)?;
                if count > expected.bytes {
                    return Err(StoreError::InvalidSchema);
                }
                output.write_all(raw).map_err(error)?;
                hash.update(raw);
            }
            if count != expected.bytes || format!("{:x}", hash.finalize()) != expected.sha256 {
                return Err(StoreError::InvalidSchema);
            }
            output.sync_all().map_err(error)?;
        }
    }
    Ok(shape)
}
pub(super) fn publish(c: &Connection, shape: &Path, generation: &str) -> Result<State, StoreError> {
    // Caller owns BEGIN IMMEDIATE for the entire filesystem publication.
    let s = state(c, shape)?;
    if s.generation != generation {
        return Err(StoreError::TransactionFailed);
    }
    if s.published {
        return Ok(s);
    }
    let old = s.previous.as_ref().ok_or(StoreError::InvalidSchema)?;
    let token = CancellationToken::new();
    for ext in EXTENSIONS {
        let current = component(&shape.with_extension(ext), &token)?;
        if current != old[ext] && current != s.manifest[ext] {
            return Err(StoreError::Backend);
        }
    }
    let dir = tempfile::Builder::new()
        .prefix(".tastegeo-shape-publish-")
        .tempdir_in(shape.parent().ok_or(StoreError::InvalidSchema)?)
        .map_err(error)?;
    let staged = stage_images(
        c,
        dir.path(),
        shape
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or(StoreError::InvalidSchema)?,
        &s.manifest,
        &token,
    )?;
    for ext in EXTENSIONS {
        let target = shape.with_extension(ext);
        match &s.manifest[ext] {
            Some(_) => std::fs::rename(staged.with_extension(ext), &target).map_err(error)?,
            None => {
                if target.try_exists().map_err(error)? {
                    std::fs::remove_file(target).map_err(error)?;
                }
            }
        }
    }
    sync_parent(shape)?;
    check_files(shape, &s.manifest, &token)?;
    c.execute("UPDATE tastegeo_shape_control SET published=1,previous=NULL WHERE singleton=1 AND revision=?1",[&s.revision]).map_err(error)?;
    state(c, shape)
}
/// Only an explicitly prepared writer may recover or publish an interrupted decision.
pub(super) fn resume(shape: &Path, generation: &str) -> Result<State, StoreError> {
    if !valid_generation(generation) {
        return Err(StoreError::InvalidQuery);
    }
    super::journal_recovery::recover(shape, generation)?;
    let c = connection(&path(shape), true)?;
    c.execute_batch("BEGIN IMMEDIATE").map_err(error)?;
    let result = (|| {
        let before = state(&c, shape)?;
        if before.generation != generation {
            return Err(StoreError::TransactionFailed);
        }
        let after = publish(&c, shape, generation)?;
        check_files(shape, &after.manifest, &CancellationToken::new())?;
        c.execute_batch("COMMIT").map_err(error)?;
        Ok(after)
    })();
    // Dropping the connection rolls back a failure, including publication metadata.
    result
}
#[cfg_attr(
    not(unix),
    expect(
        clippy::unnecessary_wraps,
        reason = "same fallible API for Unix parent directory fsync"
    )
)]
fn sync_parent(shape: &Path) -> Result<(), StoreError> {
    #[cfg(unix)]
    File::open(shape.parent().ok_or(StoreError::InvalidSchema)?)
        .map_err(error)?
        .sync_all()
        .map_err(error)?;
    #[cfg(not(unix))]
    let _ = shape;
    Ok(())
}
