//! Explicitly prepared file editing uses private snapshots until a durable commit decision.
use super::{codec, ledger};
use crate::ShapefileStore;
use async_trait::async_trait;
use futures_util::TryStreamExt;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
};
use tastegeo_datastore_api::{
    Capabilities, Capability, EditIntent, EditReceipt, Feature, FeatureStream, FeatureType,
    InsertIdentity, Query, QueryContext, SchemaTypeHints, StoreError, Transaction, TransactionMode,
    Value, VectorStore,
};
use tokio::sync::{Mutex, OwnedMutexGuard};

fn backend<T>(_: T) -> StoreError {
    StoreError::Backend
}
#[derive(Clone)]
pub struct EditableShapefileStore {
    path: PathBuf,
    generation: String,
    writer: Arc<Mutex<()>>,
    decoding: crate::DbfDecoding,
}

fn resolve(root: &Path, path: &Path) -> Result<PathBuf, StoreError> {
    let candidate = if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    };
    let path = if candidate.try_exists().map_err(backend)? {
        candidate.canonicalize().map_err(backend)?
    } else {
        candidate
            .parent()
            .ok_or(StoreError::InvalidSchema)?
            .canonicalize()
            .map_err(backend)?
            .join(candidate.file_name().ok_or(StoreError::InvalidSchema)?)
    };
    if !path.starts_with(root)
        || !path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("shp"))
    {
        return Err(StoreError::InvalidSchema);
    }
    Ok(path)
}
struct MetadataView {
    reader: ShapefileStore,
    _directory: Option<Arc<tempfile::TempDir>>,
}
impl EditableShapefileStore {
    /// Prepares an existing source without enabling writes or changing feature records.
    /// # Errors
    /// Rejects unsafe paths, malformed sources and mismatched or corrupt existing ledgers.
    pub fn prepare(
        root: impl AsRef<Path>,
        path: impl AsRef<Path>,
        generation: &str,
    ) -> Result<(), StoreError> {
        let root = root.as_ref().canonicalize().map_err(backend)?;
        let path = resolve(&root, path.as_ref())?;
        let original = ShapefileStore::open_within(&root, &path)?;
        ledger::prepare_source(&path, generation, &original)
    }
    /// Prepares with the same explicit charset/timezone contract as the read-only adapter.
    /// # Errors
    /// Rejects invalid settings, unsafe sources and unexpected existing edit state.
    pub fn prepare_with_options(
        root: impl AsRef<Path>,
        path: impl AsRef<Path>,
        generation: &str,
        charset: Option<crate::ShapefileEncoding>,
        timezone: Option<&str>,
    ) -> Result<(), StoreError> {
        let root = root.as_ref().canonicalize().map_err(backend)?;
        let path = resolve(&root, path.as_ref())?;
        let original = ShapefileStore::open_within_with_options(&root, &path, charset, timezone)?;
        ledger::prepare_source(&path, generation, &original)
    }
    /// Opens prepared state, retaining operator diagnostics when raw files disagree.
    /// # Errors
    /// Rejects corrupt canonical images, unsafe roots and foreign normal-state generations.
    pub fn open_within(
        root: impl AsRef<Path>,
        path: impl AsRef<Path>,
        generation: &str,
    ) -> Result<Self, StoreError> {
        Self::open_internal(root.as_ref(), path.as_ref(), generation, None)
    }
    /// Opens with configured decoding; inconsistent raw files remain quarantined.
    /// # Errors
    /// Rejects invalid decoding and untrusted or incomplete preparation metadata.
    pub fn open_within_with_options(
        root: impl AsRef<Path>,
        path: impl AsRef<Path>,
        generation: &str,
        charset: Option<crate::ShapefileEncoding>,
        timezone: Option<&str>,
    ) -> Result<Self, StoreError> {
        Self::open_internal(
            root.as_ref(),
            path.as_ref(),
            generation,
            Some((charset, timezone)),
        )
    }
    fn open_internal(
        root: &Path,
        path: &Path,
        generation: &str,
        settings: Option<(Option<crate::ShapefileEncoding>, Option<&str>)>,
    ) -> Result<Self, StoreError> {
        if generation.len() != 36
            || uuid::Uuid::parse_str(generation).is_err()
            || generation != generation.to_ascii_lowercase()
        {
            return Err(StoreError::InvalidQuery);
        }
        let root = root.canonicalize().map_err(backend)?;
        let path = resolve(&root, path)?;
        super::journal_recovery::recover(&path, generation)?;
        let c = ledger::connection(&ledger::path(&path), false)?;
        c.execute_batch("BEGIN").map_err(backend)?;
        let expected = ledger::state(&c, &path)?;
        let (_, recovery) = super::recovery::load(&c, &path)?;
        if expected.generation != generation && recovery.phase == "normal" {
            return Err(StoreError::TransactionFailed);
        }
        let dir = tempfile::tempdir().map_err(backend)?;
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or(StoreError::InvalidSchema)?;
        let staged = ledger::stage_images(
            &c,
            dir.path(),
            name,
            &expected.manifest,
            &tokio_util::sync::CancellationToken::new(),
        )?;
        let reader = if let Some((charset, timezone)) = settings {
            ShapefileStore::open_within_with_options(dir.path(), staged, charset, timezone)?
        } else {
            ShapefileStore::open_within(dir.path(), staged)?
        };
        let decoding = reader.decoding;
        drop(c);
        if !expected.published && expected.generation == generation {
            // A known pending commit may finish. A foreign/missing component stays quarantined.
            // Normal reads/writes revalidate raw files; diagnostics use the committed schema only.
            let _pending = ledger::resume(&path, generation);
        }
        Ok(Self {
            path,
            generation: generation.into(),
            writer: Arc::new(Mutex::new(())),
            decoding,
        })
    }
    fn read_snapshot(&self, path: &Path) -> Result<ShapefileStore, StoreError> {
        ShapefileStore::open_within_decoding(
            path.parent().ok_or(StoreError::InvalidSchema)?,
            path,
            self.decoding.encoding,
            Some(self.decoding.encoding),
            self.decoding.timezone,
        )
    }
    async fn snapshot(&self) -> Result<ShapefileStore, StoreError> {
        let owner = self.clone();
        tokio::task::spawn_blocking(move || owner.read_snapshot(&owner.path))
            .await
            .map_err(backend)?
    }
    async fn metadata_snapshot(&self) -> Result<MetadataView, StoreError> {
        if let Ok(reader) = self.snapshot().await {
            return Ok(MetadataView {
                reader,
                _directory: None,
            });
        }
        let owner = self.clone();
        tokio::task::spawn_blocking(move || {
            let c = ledger::connection(&ledger::path(&owner.path), false)?;
            c.execute_batch("BEGIN").map_err(backend)?;
            super::recovery::load(&c, &owner.path)?;
            let state = ledger::state(&c, &owner.path)?;
            let directory = Arc::new(tempfile::tempdir().map_err(backend)?);
            let name = owner
                .path
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or(StoreError::InvalidSchema)?;
            let staged = ledger::stage_images(
                &c,
                directory.path(),
                name,
                &state.manifest,
                &tokio_util::sync::CancellationToken::new(),
            )?;
            let reader = owner.read_snapshot(&staged)?;
            Ok(MetadataView {
                reader,
                _directory: Some(directory),
            })
        })
        .await
        .map_err(backend)?
    }
}

impl EditableShapefileStore {
    async fn begin_internal(
        &self,
        c: &QueryContext,
        mode: TransactionMode,
        purpose: Purpose,
    ) -> Result<Box<dyn Transaction>, StoreError> {
        ledger::cancelled(&c.cancellation)?;
        if purpose == Purpose::Features
            && mode == TransactionMode::ReadWrite
            && c.recovery_generation.as_deref() != Some(&self.generation)
        {
            return Err(StoreError::TransactionFailed);
        }
        let permit = tokio::select! {()=c.cancellation.cancelled()=>return Err(StoreError::Cancelled),p=self.writer.clone().lock_owned()=>p};
        let owner = self.clone();
        let context = c.clone();
        let tx = tokio::task::spawn_blocking(move || {
            if purpose == Purpose::Features {
                ledger::resume(&owner.path, &owner.generation)?;
            }
            let connection = ledger::connection(
                &ledger::path(&owner.path),
                mode == TransactionMode::ReadWrite,
            )?;
            connection
                .execute_batch(if mode == TransactionMode::ReadWrite {
                    "BEGIN IMMEDIATE"
                } else {
                    "BEGIN"
                })
                .map_err(backend)?;
            let expected = ledger::state(&connection, &owner.path)?;
            if purpose == Purpose::Features
                && (expected.generation != owner.generation || !expected.published)
            {
                return Err(StoreError::TransactionFailed);
            }
            let (_, recovery) = super::recovery::load(&connection, &owner.path)?;
            if purpose == Purpose::Features {
                if mode == TransactionMode::ReadWrite && recovery.phase != "normal" {
                    return Err(StoreError::TransactionFailed);
                }
                ledger::check_files(&owner.path, &expected.manifest, &context.cancellation)?;
            }
            let directory = Arc::new(tempfile::tempdir().map_err(backend)?);
            let name = owner
                .path
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or(StoreError::InvalidSchema)?;
            let staged = ledger::stage_images(
                &connection,
                directory.path(),
                name,
                &expected.manifest,
                &context.cancellation,
            )?;
            let snapshot = owner.read_snapshot(&staged)?;
            Ok(ShapeTransaction {
                owner,
                context,
                connection: Some(connection),
                expected,
                snapshot,
                directory,
                permit: Some(permit),
                mode,
                purpose,
                failed: false,
                changed: false,
                claim: None,
                result: None,
                replay: false,
            })
        })
        .await
        .map_err(backend)??;
        Ok(Box::new(tx))
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Purpose {
    Features,
    Recovery,
}
#[async_trait]
impl VectorStore for EditableShapefileStore {
    async fn schema(&self, c: &QueryContext, name: &str) -> Result<FeatureType, StoreError> {
        {
            let view = self.metadata_snapshot().await?;
            view.reader.schema(c, name).await
        }
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities::new([
            Capability::SchemaDiscovery,
            Capability::Projection,
            Capability::Filter,
            Capability::Bbox,
            Capability::Paging,
            Capability::Sort,
            Capability::Streaming,
            Capability::Cancellation,
            Capability::Transactions,
            Capability::Insert,
            Capability::Update,
            Capability::Delete,
        ])
    }
    async fn feature_types(&self, c: &QueryContext) -> Result<Vec<FeatureType>, StoreError> {
        {
            let view = self.metadata_snapshot().await?;
            view.reader.feature_types(c).await
        }
    }
    async fn schema_type_hints(
        &self,
        c: &QueryContext,
        name: &str,
    ) -> Result<SchemaTypeHints, StoreError> {
        {
            let view = self.metadata_snapshot().await?;
            view.reader.schema_type_hints(c, name).await
        }
    }
    async fn query(&self, c: &QueryContext, q: Query) -> Result<FeatureStream, StoreError> {
        self.snapshot().await?.query(c, q).await
    }
    async fn begin(
        &self,
        c: &QueryContext,
        mode: TransactionMode,
    ) -> Result<Box<dyn Transaction>, StoreError> {
        self.begin_internal(c, mode, Purpose::Features).await
    }
    async fn begin_recovery(
        &self,
        c: &QueryContext,
        mode: TransactionMode,
    ) -> Result<Box<dyn Transaction>, StoreError> {
        self.begin_internal(c, mode, Purpose::Recovery).await
    }
}
struct ShapeTransaction {
    owner: EditableShapefileStore,
    context: QueryContext,
    connection: Option<rusqlite::Connection>,
    expected: ledger::State,
    snapshot: ShapefileStore,
    directory: Arc<tempfile::TempDir>,
    permit: Option<OwnedMutexGuard<()>>,
    mode: TransactionMode,
    purpose: Purpose,
    failed: bool,
    changed: bool,
    claim: Option<EditIntent>,
    result: Option<String>,
    replay: bool,
}
impl Drop for ShapeTransaction {
    fn drop(&mut self) {
        let c = self.connection.take();
        let p = self.permit.take();
        let cleanup = move || {
            if let Some(c) = c {
                if !c.is_autocommit() {
                    let _ = c.execute_batch("ROLLBACK");
                }
                drop(c);
            }
            drop(p);
        };
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            drop(runtime.spawn_blocking(cleanup));
        } else {
            cleanup();
        }
    }
}
impl ShapeTransaction {
    fn writing(&self) -> Result<(), StoreError> {
        if self.mode != TransactionMode::ReadWrite
            || self.failed
            || self.replay
            || self.result.is_some()
        {
            Err(StoreError::TransactionFailed)
        } else {
            Ok(())
        }
    }
    async fn rewrite(
        &mut self,
        changes: BTreeMap<u64, Option<BTreeMap<String, Value>>>,
        inserts: Vec<Feature>,
    ) -> Result<Vec<String>, StoreError> {
        self.writing()?;
        let source = self.snapshot.clone();
        let context = self.context.clone();
        let name = self
            .owner
            .path
            .file_name()
            .ok_or(StoreError::InvalidSchema)?
            .to_owned();
        let outcome = tokio::task::spawn_blocking(move || {
            let directory = Arc::new(tempfile::tempdir().map_err(backend)?);
            let path = directory.path().join(name);
            let ids = codec::rewrite(&source, &path, &changes, &inserts, &context.cancellation)?;
            let snapshot = ShapefileStore::open_within_decoding(
                directory.path(),
                &path,
                source.decoding.encoding,
                Some(source.decoding.encoding),
                source.decoding.timezone,
            )?;
            Ok((directory, snapshot, ids))
        })
        .await
        .map_err(backend)?;
        match outcome {
            Ok((directory, snapshot, ids)) => {
                self.directory = directory;
                self.snapshot = snapshot;
                self.changed = true;
                Ok(ids)
            }
            Err(e) => {
                self.failed = true;
                Err(e)
            }
        }
    }
    async fn selected(&mut self, c: &QueryContext, q: Query) -> Result<Vec<u64>, StoreError> {
        self.writing()?;
        let mut stream = self.snapshot.query(c, q).await?;
        let mut ids = Vec::new();
        while let Some(feature) = stream.try_next().await? {
            ledger::cancelled(&self.context.cancellation)?;
            ids.push(
                self.snapshot
                    .feature_ids
                    .record(&feature.id)?
                    .ok_or(StoreError::InvalidFeature)?,
            );
        }
        Ok(ids)
    }
}
#[async_trait]
impl Transaction for ShapeTransaction {
    async fn edit_recovery(
        &mut self,
        command: &tastegeo_datastore_api::EditRecoveryCommand,
    ) -> Result<tastegeo_datastore_api::EditRecoveryState, StoreError> {
        if self.purpose != Purpose::Recovery
            || self.failed
            || (self.mode != TransactionMode::ReadWrite && command.action != "status")
        {
            return Err(StoreError::TransactionFailed);
        }
        let mut c = self
            .connection
            .take()
            .ok_or(StoreError::TransactionFailed)?;
        let command = command.clone();
        let path = self.owner.path.clone();
        let token = self.context.cancellation.clone();
        let outcome = tokio::task::spawn_blocking(move || {
            let cancel = token.clone();
            let result = c
                .progress_handler(1000, Some(move || cancel.is_cancelled()))
                .map_err(backend)
                .and_then(|()| super::recovery::apply(&c, &path, &command, &token));
            (c, result)
        })
        .await
        .map_err(backend)?;
        self.connection = Some(outcome.0);
        if outcome.1.is_err() {
            self.failed = true;
        }
        outcome.1
    }

    async fn edit_receipt(&mut self, key: &str) -> Result<Option<EditReceipt>, StoreError> {
        if self.failed {
            return Err(StoreError::TransactionFailed);
        }
        ledger::lookup_receipt(
            self.connection
                .as_ref()
                .ok_or(StoreError::TransactionFailed)?,
            key,
            &self.owner.generation,
        )
    }
    async fn edit_generation(&mut self, expected: &str) -> Result<(), StoreError> {
        if self.failed || expected != self.owner.generation {
            self.failed = true;
            Err(StoreError::TransactionFailed)
        } else {
            Ok(())
        }
    }
    async fn claim_edit(&mut self, intent: &EditIntent) -> Result<Option<EditReceipt>, StoreError> {
        self.writing()?;
        if self.changed || self.claim.is_some() || intent.generation != self.owner.generation {
            self.failed = true;
            return Err(StoreError::TransactionFailed);
        }
        let prior = ledger::receipt(
            self.connection
                .as_ref()
                .ok_or(StoreError::TransactionFailed)?,
            intent,
        );
        let prior = match prior {
            Ok(v) => v,
            Err(e) => {
                self.failed = true;
                return Err(e);
            }
        };
        self.replay = prior.is_some();
        self.claim = Some(intent.clone());
        Ok(prior)
    }
    async fn record_edit(&mut self, intent: &EditIntent, result: &str) -> Result<(), StoreError> {
        self.writing()?;
        let claim = self.claim.as_ref().ok_or(StoreError::TransactionFailed)?;
        if claim.generation != intent.generation
            || claim.key != intent.key
            || claim.scope != intent.scope
            || claim.digest != intent.digest
            || result.len() > 1_048_576
            || serde_json::from_str::<serde_json::Value>(result).is_err()
        {
            self.failed = true;
            return Err(StoreError::TransactionFailed);
        }
        self.result = Some(result.into());
        Ok(())
    }
    async fn query(&mut self, c: &QueryContext, q: Query) -> Result<FeatureStream, StoreError> {
        if self.failed {
            return Err(StoreError::TransactionFailed);
        }
        self.snapshot.query(c, q).await
    }
    async fn insert(
        &mut self,
        c: &QueryContext,
        name: &str,
        features: Vec<Feature>,
    ) -> Result<Vec<String>, StoreError> {
        self.writing()?;
        ledger::cancelled(&c.cancellation)?;
        if name != self.snapshot.schema.name {
            return Err(StoreError::TypeNotFound);
        }
        if c.insert_identity == InsertIdentity::UseExisting {
            return Err(StoreError::InvalidFeature);
        }
        if u64::try_from(features.len()).map_err(backend)? > c.max_features {
            return Err(StoreError::FeatureLimitExceeded);
        }
        self.rewrite(BTreeMap::new(), features).await
    }
    async fn update(
        &mut self,
        c: &QueryContext,
        q: Query,
        values: BTreeMap<String, Value>,
    ) -> Result<u64, StoreError> {
        let selected = self.selected(c, q).await?;
        let count = u64::try_from(selected.len()).map_err(backend)?;
        if count != 0 {
            self.rewrite(
                selected
                    .into_iter()
                    .map(|i| (i, Some(values.clone())))
                    .collect(),
                vec![],
            )
            .await?;
        }
        Ok(count)
    }
    async fn delete(&mut self, c: &QueryContext, q: Query) -> Result<u64, StoreError> {
        let selected = self.selected(c, q).await?;
        let count = u64::try_from(selected.len()).map_err(backend)?;
        if count != 0 {
            self.rewrite(selected.into_iter().map(|i| (i, None)).collect(), vec![])
                .await?;
        }
        Ok(count)
    }
    async fn commit(self: Box<Self>) -> Result<(), StoreError> {
        tokio::task::spawn_blocking(move || {
            let mut this = *self;
            ledger::cancelled(&this.context.cancellation)?;
            if this.failed {
                return Err(StoreError::TransactionFailed);
            }
            if this.changed && this.claim.is_some() && this.result.is_none() {
                return Err(StoreError::TransactionFailed);
            }
            let c = this
                .connection
                .as_ref()
                .ok_or(StoreError::TransactionFailed)?;
            if this.changed || this.result.is_some() {
                let raw = this.directory.path().join(
                    this.owner
                        .path
                        .file_name()
                        .ok_or(StoreError::InvalidSchema)?,
                );
                ledger::decide_bundle(
                    c,
                    &this.owner.path,
                    &this.expected,
                    &raw,
                    &this.snapshot,
                    this.claim.as_ref().zip(this.result.as_deref()),
                    &this.context.cancellation,
                )?;
            }
            c.execute_batch("COMMIT").map_err(backend)?;
            if this.changed || this.result.is_some() {
                c.execute_batch("BEGIN IMMEDIATE").map_err(backend)?;
                ledger::publish(c, &this.owner.path, &this.owner.generation)?;
                c.execute_batch("COMMIT").map_err(backend)?;
            }
            this.connection.take();
            Ok(())
        })
        .await
        .map_err(backend)?
    }
    async fn rollback(self: Box<Self>) -> Result<(), StoreError> {
        tokio::task::spawn_blocking(move || {
            let mut this = *self;
            let c = this
                .connection
                .take()
                .ok_or(StoreError::TransactionFailed)?;
            c.execute_batch("ROLLBACK").map_err(backend)
        })
        .await
        .map_err(backend)?
    }
}
