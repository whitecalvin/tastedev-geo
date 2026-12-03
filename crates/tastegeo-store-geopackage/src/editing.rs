//! Explicitly initialized SQLite edits. The ordinary adapter remains immutable/read-only.
mod committed_snapshot;
mod crash_recovery;
mod recovery;
use super::{
    GeoPackageGeometryMetadata, GeoPackageStore, GeoPackageZRequirement, INTEGRITY_PROGRESS_OPS,
    MAX_ROW_BYTES, MAX_SCALAR_BYTES, cancelled, decode, decoded_fallback_predicate,
    geopackage_binary, plan_sql, predicate_contains_spatial, quote, read_only,
    validate_binary_envelope, validate_decoded_value, validate_value_ref, value_ref_bytes,
};
use async_trait::async_trait;
use chrono::DateTime;
use rusqlite::{
    Connection, OpenFlags, OptionalExtension, params, params_from_iter,
    types::{Value as SqlValue, ValueRef},
};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Arc, RwLock},
    time::Duration,
};
use tastegeo_datastore_api::{
    Capabilities, Capability, DataType, EditIntent, EditReceipt, Feature, FeatureStream,
    FeatureType, InsertIdentity, Query, QueryContext, SchemaTypeHints, StoreError, Transaction,
    TransactionMode, Value, VectorStore,
};
use tastegeo_geometry::{Geometry, GeometryLimits, from_wkb_structural};
use tokio::sync::{Mutex, OwnedMutexGuard};

const RESULT_LIMIT: usize = 1_048_576;

#[derive(Clone)]
pub struct EditableGeoPackageStore {
    path: PathBuf,
    generation: String,
    current: Arc<RwLock<GeoPackageStore>>,
    writer: Arc<Mutex<()>>,
}

impl EditableGeoPackageStore {
    /// Explicit first-time preparation, never an automatic response to a missing restore fence.
    /// Data and the new private recovery tables are committed together by SQLite.
    ///
    /// # Errors
    /// Rejects invalid containers, existing fences, unsafe generations and busy files.
    pub fn initialize(path: impl AsRef<Path>, generation: &str) -> Result<(), StoreError> {
        valid_token(generation)?;
        let original = GeoPackageStore::open_copy(path.as_ref())?;
        let existing: bool = read_only(&original.path)?
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='tastegeo_edit_control')",
                [],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        if existing {
            return Err(StoreError::TransactionFailed);
        }
        let path = path
            .as_ref()
            .canonicalize()
            .map_err(|_| StoreError::Backend)?;
        let identity = same_file::Handle::from_path(&path).map_err(|_| StoreError::Backend)?;
        let connection = writable_connection(&path)?;
        connection
            .execute_batch("BEGIN IMMEDIATE")
            .map_err(db_error)?;
        committed_snapshot::verify_under_lock(
            &connection,
            &path,
            &original,
            &tokio_util::sync::CancellationToken::new(),
        )?;
        connection.execute_batch(
            "CREATE TABLE tastegeo_edit_control(singleton INTEGER PRIMARY KEY CHECK(singleton=1), version INTEGER NOT NULL CHECK(version IN (1,2)), generation TEXT NOT NULL, phase TEXT NOT NULL CHECK(phase IN ('normal','maintenance')));
             CREATE TABLE tastegeo_edit_receipts(key TEXT PRIMARY KEY NOT NULL, generation TEXT NOT NULL, scope TEXT NOT NULL, digest TEXT NOT NULL, result TEXT NOT NULL);"
        ).map_err(db_error)?;
        connection
            .execute(
                "INSERT INTO tastegeo_edit_control VALUES(1,2,?1,'normal')",
                [generation],
            )
            .map_err(db_error)?;
        recovery::install(&connection, generation, "normal")?;
        verify_identity(&path, &identity)?;
        connection.execute_batch("COMMIT").map_err(db_error)?;
        verify_identity(&path, &identity)
    }

    /// Opens an already prepared file using a trusted generation outside the restored file.
    ///
    /// # Errors
    /// Missing/mismatched control state is rejected; this never initializes or rotates it.
    pub fn open(path: impl AsRef<Path>, generation: &str) -> Result<Self, StoreError> {
        valid_token(generation)?;
        let path = path
            .as_ref()
            .canonicalize()
            .map_err(|_| StoreError::Backend)?;
        crash_recovery::recover(&path, generation)?;
        let current = GeoPackageStore::open_copy(&path)?;
        let connection = read_only(&current.path)?;
        generation_matches(&connection, generation, false)?;
        Ok(Self {
            path,
            generation: generation.into(),
            current: Arc::new(RwLock::new(current)),
            writer: Arc::new(Mutex::new(())),
        })
    }

    /// Explicitly prepares or migrates a matching legacy fence. Opening a file never migrates it.
    ///
    /// # Errors
    /// Rejects mismatched generations, corrupt current metadata and unsafe file replacement.
    pub fn prepare(path: impl AsRef<Path>, generation: &str) -> Result<(), StoreError> {
        recovery::prepare(path.as_ref(), generation)
    }

    /// Chooses public PK visibility without changing native identities.
    #[must_use]
    pub fn with_primary_keys_exposed(self, exposed: bool) -> Self {
        if let Ok(mut current) = self.current.write() {
            current.expose_primary_keys = exposed;
        }
        self
    }

    fn snapshot(&self) -> Result<GeoPackageStore, StoreError> {
        self.current
            .read()
            .map(|value| value.clone())
            .map_err(|_| StoreError::Backend)
    }
}

#[async_trait]
impl VectorStore for EditableGeoPackageStore {
    fn capabilities(&self) -> Capabilities {
        let Ok(snapshot) = self.snapshot() else {
            return Capabilities::default();
        };
        let mut caps = snapshot.capabilities().values().clone();
        caps.extend([
            Capability::Transactions,
            Capability::Insert,
            Capability::Update,
            Capability::Delete,
        ]);
        Capabilities::new(caps)
    }
    fn identifier_attribute(&self, name: &str) -> Option<String> {
        self.snapshot().ok()?.identifier_attribute(name)
    }
    fn identifier_attributes(&self, name: &str) -> Vec<String> {
        self.identifier_attribute(name).into_iter().collect()
    }
    async fn feature_types(&self, context: &QueryContext) -> Result<Vec<FeatureType>, StoreError> {
        self.snapshot()?.feature_types(context).await
    }
    async fn schema(&self, context: &QueryContext, name: &str) -> Result<FeatureType, StoreError> {
        self.snapshot()?.schema(context, name).await
    }
    async fn schema_type_hints(
        &self,
        context: &QueryContext,
        name: &str,
    ) -> Result<SchemaTypeHints, StoreError> {
        self.snapshot()?.schema_type_hints(context, name).await
    }
    async fn query(
        &self,
        context: &QueryContext,
        query: Query,
    ) -> Result<FeatureStream, StoreError> {
        self.snapshot()?.query(context, query).await
    }
    async fn metadata_feature_count(
        &self,
        context: &QueryContext,
        query: Query,
    ) -> Result<Option<u64>, StoreError> {
        self.snapshot()?
            .metadata_feature_count(context, query)
            .await
    }
    async fn begin(
        &self,
        context: &QueryContext,
        mode: TransactionMode,
    ) -> Result<Box<dyn Transaction>, StoreError> {
        self.begin_internal(context, mode, false).await
    }
    async fn begin_recovery(
        &self,
        context: &QueryContext,
        mode: TransactionMode,
    ) -> Result<Box<dyn Transaction>, StoreError> {
        self.begin_internal(context, mode, true).await
    }
}

impl EditableGeoPackageStore {
    async fn begin_internal(
        &self,
        context: &QueryContext,
        mode: TransactionMode,
        maintenance: bool,
    ) -> Result<Box<dyn Transaction>, StoreError> {
        cancelled(context)?;
        if !maintenance
            && mode == TransactionMode::ReadWrite
            && context.recovery_generation.as_deref() != Some(&self.generation)
        {
            return Err(StoreError::TransactionFailed);
        }
        let permit = tokio::select! {
            () = context.cancellation.cancelled() => return Err(StoreError::Cancelled),
            permit = self.writer.clone().lock_owned() => permit,
        };
        let snapshot = self.snapshot()?;
        snapshot.source.verify_async(&context.cancellation).await?;
        let path = self.path.clone();
        let generation = self.generation.clone();
        let cancellation = context.cancellation.clone();
        let (connection, identity) = tokio::task::spawn_blocking(move || {
            let identity = same_file::Handle::from_path(&path).map_err(|_| StoreError::Backend)?;
            let connection = writable_connection(&path)?;
            connection
                .execute_batch(if mode == TransactionMode::ReadWrite {
                    "BEGIN IMMEDIATE"
                } else {
                    "BEGIN"
                })
                .map_err(db_error)?;
            committed_snapshot::verify_under_lock(&connection, &path, &snapshot, &cancellation)?;
            if maintenance {
                recovery::load(&connection)?;
            } else {
                generation_matches(&connection, &generation, mode == TransactionMode::ReadWrite)?;
            }
            verify_identity(&path, &identity)?;
            Ok::<_, StoreError>((connection, identity))
        })
        .await
        .map_err(|_| StoreError::Backend)??;
        Ok(Box::new(GeoPackageTransaction {
            owner: self.clone(),
            snapshot: self.snapshot()?,
            connection: Some(connection),
            identity: Arc::new(identity),
            permit: Some(permit),
            context: context.clone(),
            writable: mode == TransactionMode::ReadWrite,
            purpose: if maintenance {
                TransactionPurpose::Recovery
            } else {
                TransactionPurpose::Features
            },
            failed: false,
            claim: None,
            receipt_state: ReceiptState::Unclaimed,
            changed: false,
        }))
    }
}

struct GeoPackageTransaction {
    owner: EditableGeoPackageStore,
    snapshot: GeoPackageStore,
    connection: Option<Connection>,
    identity: Arc<same_file::Handle>,
    permit: Option<OwnedMutexGuard<()>>,
    context: QueryContext,
    writable: bool,
    purpose: TransactionPurpose,
    failed: bool,
    claim: Option<EditIntent>,
    receipt_state: ReceiptState,
    changed: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ReceiptState {
    Unclaimed,
    Pending,
    Replay,
    Recorded,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TransactionPurpose {
    Features,
    Recovery,
}

impl Drop for GeoPackageTransaction {
    fn drop(&mut self) {
        let Some(connection) = self.connection.take() else {
            return;
        };
        let owner = self.owner.clone();
        let snapshot = self.snapshot.clone();
        let identity = self.identity.clone();
        let permit = self.permit.take();
        let cleanup = move || {
            if !connection.is_autocommit() {
                let rolled_back = connection.execute_batch("ROLLBACK").is_ok();
                drop(connection);
                if rolled_back {
                    let _ = refresh_rollback(&owner, &snapshot, &identity);
                }
            }
            drop(permit);
        };
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            drop(runtime.spawn_blocking(cleanup));
        } else {
            cleanup();
        }
    }
}

impl GeoPackageTransaction {
    async fn run<T: Send + 'static>(
        &mut self,
        action: impl FnOnce(&Connection) -> Result<T, StoreError> + Send + 'static,
    ) -> Result<T, StoreError> {
        if self.failed {
            return Err(StoreError::TransactionFailed);
        }
        cancelled(&self.context)?;
        let mut connection = self
            .connection
            .take()
            .ok_or(StoreError::TransactionFailed)?;
        let token = self.context.cancellation.clone();
        let job = tokio::task::spawn_blocking(move || {
            let cancellation = token.clone();
            let watched = connection
                .progress_handler(
                    INTEGRITY_PROGRESS_OPS,
                    Some(move || cancellation.is_cancelled()),
                )
                .map_err(|_| StoreError::Backend);
            let result = if token.is_cancelled() {
                Err(StoreError::Cancelled)
            } else {
                watched.and_then(|()| action(&connection))
            };
            (connection, result)
        })
        .await
        .map_err(|_| StoreError::Backend);
        match job {
            Ok((connection, result)) => {
                self.connection = Some(connection);
                if result.is_err() {
                    self.failed = true;
                }
                result
            }
            Err(error) => {
                self.failed = true;
                Err(error)
            }
        }
    }
    fn writing(&self) -> Result<(), StoreError> {
        if !self.writable
            || self.purpose == TransactionPurpose::Recovery
            || self.failed
            || matches!(
                self.receipt_state,
                ReceiptState::Replay | ReceiptState::Recorded
            )
        {
            Err(StoreError::TransactionFailed)
        } else {
            Ok(())
        }
    }
}

#[async_trait]
impl Transaction for GeoPackageTransaction {
    async fn edit_recovery(
        &mut self,
        command: &tastegeo_datastore_api::EditRecoveryCommand,
    ) -> Result<tastegeo_datastore_api::EditRecoveryState, StoreError> {
        if self.purpose != TransactionPurpose::Recovery
            || (!self.writable && command.action != "status")
        {
            return Err(StoreError::TransactionFailed);
        }
        let command = command.clone();
        self.run(move |connection| recovery::apply(connection, &command))
            .await
    }
    async fn edit_generation(&mut self, expected: &str) -> Result<(), StoreError> {
        let expected = expected.to_owned();
        self.run(move |connection| generation_matches(connection, &expected, true))
            .await
    }
    async fn edit_receipt(&mut self, key: &str) -> Result<Option<EditReceipt>, StoreError> {
        valid_token(key)?;
        let key = key.to_owned();
        let generation = self.owner.generation.clone();
        self.run(move |connection| receipt(connection, &key, &generation))
            .await
    }
    async fn claim_edit(&mut self, intent: &EditIntent) -> Result<Option<EditReceipt>, StoreError> {
        self.writing()?;
        if self.claim.is_some() || intent.generation != self.owner.generation {
            return Err(StoreError::TransactionFailed);
        }
        valid_intent(intent)?;
        let intent = intent.clone();
        let input = intent.clone();
        let prior = self
            .run(move |connection| {
                generation_matches(connection, &input.generation, true)?;
                let prior = receipt(connection, &input.key, &input.generation)?;
                if prior
                    .as_ref()
                    .is_some_and(|r| r.scope != input.scope || r.digest != input.digest)
                {
                    return Err(StoreError::TransactionFailed);
                }
                Ok(prior)
            })
            .await?;
        self.claim = Some(intent);
        self.receipt_state = if prior.is_some() {
            ReceiptState::Replay
        } else {
            ReceiptState::Pending
        };
        Ok(prior)
    }
    async fn record_edit(&mut self, intent: &EditIntent, result: &str) -> Result<(), StoreError> {
        self.writing()?;
        if !self.claim.as_ref().is_some_and(|i| same_intent(i, intent))
            || result.len() > RESULT_LIMIT
        {
            return Err(StoreError::TransactionFailed);
        }
        let i = intent.clone();
        let result = result.to_owned();
        self.run(move |connection| {
            generation_matches(connection, &i.generation, true)?;
            connection
                .execute(
                    "INSERT INTO tastegeo_edit_receipts VALUES(?1,?2,?3,?4,?5)",
                    params![i.key, i.generation, i.scope, i.digest, result],
                )
                .map_err(db_error)?;
            Ok(())
        })
        .await?;
        self.receipt_state = ReceiptState::Recorded;
        Ok(())
    }
    async fn query(
        &mut self,
        context: &QueryContext,
        query: Query,
    ) -> Result<FeatureStream, StoreError> {
        cancelled(context)?;
        let snapshot = self.snapshot.clone();
        let context = context.clone();
        let rows = self
            .run(move |connection| select_rows(connection, &snapshot, &context, &query))
            .await?;
        Ok(Box::pin(futures_util::stream::iter(
            rows.into_iter().map(Ok),
        )))
    }
    async fn insert(
        &mut self,
        context: &QueryContext,
        name: &str,
        features: Vec<Feature>,
    ) -> Result<Vec<String>, StoreError> {
        self.writing()?;
        cancelled(context)?;
        let snapshot = self.snapshot.clone();
        let context = context.clone();
        let name = name.to_owned();
        let result = self
            .run(move |connection| insert_rows(connection, &snapshot, &context, &name, features))
            .await?;
        self.changed = true;
        Ok(result)
    }
    async fn update(
        &mut self,
        context: &QueryContext,
        query: Query,
        values: BTreeMap<String, Value>,
    ) -> Result<u64, StoreError> {
        self.writing()?;
        cancelled(context)?;
        let snapshot = self.snapshot.clone();
        let context = context.clone();
        let count = self
            .run(move |connection| {
                change_rows(connection, &snapshot, &context, &query, Some(&values))
            })
            .await?;
        self.changed |= count > 0;
        Ok(count)
    }
    async fn delete(&mut self, context: &QueryContext, query: Query) -> Result<u64, StoreError> {
        self.writing()?;
        cancelled(context)?;
        let snapshot = self.snapshot.clone();
        let context = context.clone();
        let count = self
            .run(move |connection| change_rows(connection, &snapshot, &context, &query, None))
            .await?;
        self.changed |= count > 0;
        Ok(count)
    }
    async fn commit(mut self: Box<Self>) -> Result<(), StoreError> {
        if self.failed || (self.changed && self.receipt_state == ReceiptState::Pending) {
            let _ = self.rollback().await;
            return Err(StoreError::TransactionFailed);
        }
        if let Err(error) = cancelled(&self.context)
            .and_then(|()| verify_identity(&self.owner.path, &self.identity))
        {
            let _ = self.rollback().await;
            return Err(error);
        }
        if let Err(error) = self
            .run(|connection| connection.execute_batch("COMMIT").map_err(db_error))
            .await
        {
            let _ = self.rollback().await;
            return Err(error);
        }
        verify_identity(&self.owner.path, &self.identity)?;
        if self.writable {
            let owner = self.owner.clone();
            let exposed = self.snapshot.expose_primary_keys;
            let connection = self.connection.take();
            tokio::task::spawn_blocking(move || {
                drop(connection);
                let fresh =
                    GeoPackageStore::open_copy(&owner.path)?.with_primary_keys_exposed(exposed);
                *owner.current.write().map_err(|_| StoreError::Backend)? = fresh;
                Ok::<_, StoreError>(())
            })
            .await
            .map_err(|_| StoreError::Backend)??;
        }
        Ok(())
    }
    async fn rollback(mut self: Box<Self>) -> Result<(), StoreError> {
        let connection = self
            .connection
            .take()
            .ok_or(StoreError::TransactionFailed)?;
        let owner = self.owner.clone();
        let snapshot = self.snapshot.clone();
        let identity = self.identity.clone();
        tokio::task::spawn_blocking(move || {
            connection.execute_batch("ROLLBACK").map_err(db_error)?;
            drop(connection);
            refresh_rollback(&owner, &snapshot, &identity)
        })
        .await
        .map_err(|_| StoreError::Backend)?
    }
}

fn refresh_rollback(
    owner: &EditableGeoPackageStore,
    before: &GeoPackageStore,
    identity: &same_file::Handle,
) -> Result<(), StoreError> {
    verify_identity(&owner.path, identity)?;
    let fresh = GeoPackageStore::open_copy(&owner.path)?
        .with_primary_keys_exposed(before.expose_primary_keys);
    committed_snapshot::equal(before, &fresh)?;
    *owner.current.write().map_err(|_| StoreError::Backend)? = fresh;
    Ok(())
}

fn db_error(_: rusqlite::Error) -> StoreError {
    StoreError::TransactionFailed
}
fn valid_token(value: &str) -> Result<(), StoreError> {
    if value.is_empty()
        || value.len() > 160
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        Err(StoreError::InvalidQuery)
    } else {
        Ok(())
    }
}
fn valid_intent(i: &EditIntent) -> Result<(), StoreError> {
    valid_token(&i.key)?;
    valid_token(&i.generation)?;
    if i.scope.is_empty()
        || i.scope.len() > 4096
        || i.digest.len() != 64
        || !i.digest.bytes().all(|b| b.is_ascii_hexdigit())
    {
        Err(StoreError::InvalidQuery)
    } else {
        Ok(())
    }
}
fn same_intent(a: &EditIntent, b: &EditIntent) -> bool {
    a.generation == b.generation && a.key == b.key && a.scope == b.scope && a.digest == b.digest
}
fn verify_identity(path: &Path, original: &same_file::Handle) -> Result<(), StoreError> {
    let now = same_file::Handle::from_path(path).map_err(|_| StoreError::Backend)?;
    if &now == original {
        Ok(())
    } else {
        Err(StoreError::Backend)
    }
}
fn generation_matches(
    connection: &Connection,
    generation: &str,
    writing: bool,
) -> Result<(), StoreError> {
    let (actual, phase, version): (String, String, i64) = connection
        .query_row(
            "SELECT generation,phase,version FROM tastegeo_edit_control WHERE singleton=1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map_err(db_error)?;
    if !matches!(version, 1 | 2) || actual != generation || (writing && phase != "normal") {
        Err(StoreError::TransactionFailed)
    } else {
        if version == 2 {
            recovery::load(connection)?;
        }
        Ok(())
    }
}
fn receipt(
    connection: &Connection,
    key: &str,
    generation: &str,
) -> Result<Option<EditReceipt>, StoreError> {
    connection
        .query_row(
            "SELECT scope,digest,result FROM tastegeo_edit_receipts WHERE key=?1 AND generation=?2",
            params![key, generation],
            |r| {
                Ok(EditReceipt {
                    scope: r.get(0)?,
                    digest: r.get(1)?,
                    result: r.get(2)?,
                })
            },
        )
        .optional()
        .map_err(db_error)
}
fn writable_connection(path: &Path) -> Result<Connection, StoreError> {
    let connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(db_error)?;
    connection
        .busy_timeout(Duration::from_millis(250))
        .map_err(db_error)?;
    connection
        .execute_batch(
            "PRAGMA foreign_keys=ON; PRAGMA trusted_schema=OFF; PRAGMA synchronous=FULL;",
        )
        .map_err(db_error)?;
    let mode: String = connection
        .query_row("PRAGMA journal_mode", [], |r| r.get(0))
        .map_err(db_error)?;
    if !mode.eq_ignore_ascii_case("delete") && !mode.eq_ignore_ascii_case("wal") {
        return Err(StoreError::UnsupportedCapability(Capability::Transactions));
    }
    register_geometry_functions(&connection)?;
    Ok(connection)
}

fn select_rows(
    connection: &Connection,
    store: &GeoPackageStore,
    context: &QueryContext,
    query: &Query,
) -> Result<Vec<Feature>, StoreError> {
    cancelled(context)?;
    let physical = store
        .schemas
        .get(&query.type_name)
        .ok_or(StoreError::TypeNotFound)?;
    let schema = store.public_schema(physical);
    query.validate(&schema)?;
    let (geometry, id) = store.query_type_metadata(&query.type_name)?;
    let columns: Vec<_> = schema.attributes.iter().map(|a| a.name.clone()).collect();
    let fallback = query.bbox.is_some()
        || query
            .predicate
            .as_ref()
            .is_some_and(predicate_contains_spatial);
    let mut planned = query.clone();
    if fallback {
        planned.predicate = None;
        planned.bbox = None;
        planned.offset = 0;
    }
    let limit = if fallback {
        context.max_scan_features
    } else {
        query
            .limit
            .unwrap_or(context.max_features)
            .min(context.max_features)
    };
    let fetch = if !fallback && query.limit.is_some() {
        limit
    } else {
        limit.saturating_add(1)
    };
    let (sql, params) = plan_sql(
        &planned,
        &schema,
        &columns,
        geometry.as_ref().map(|(name, _)| name.as_str()),
        &id,
        fetch,
    )?;
    let mut statement = connection.prepare(&sql).map_err(db_error)?;
    let mut rows = statement
        .query(params_from_iter(params.iter()))
        .map_err(db_error)?;
    let mut output = Vec::new();
    let mut scanned = 0u64;
    let mut skipped = 0u64;
    let predicate = if fallback {
        geometry
            .as_ref()
            .and_then(|(column, _)| decoded_fallback_predicate(query, column))
    } else {
        None
    };
    while let Some(row) = rows.next().map_err(db_error)? {
        cancelled(context)?;
        if query.limit.is_some()
            && output.len() as u64
                == query
                    .limit
                    .unwrap_or(context.max_features)
                    .min(context.max_features)
        {
            break;
        }
        if scanned == limit {
            return Err(if fallback {
                StoreError::ScanLimitExceeded
            } else {
                StoreError::FeatureLimitExceeded
            });
        }
        scanned += 1;
        let mut feature = decode_row(row, store, &schema, geometry.as_ref())?;
        if let Some(predicate) = &predicate
            && !tastegeo_datastore_api::evaluate_predicate(predicate, &feature, &schema)?
        {
            continue;
        }
        if fallback && skipped < query.offset {
            skipped += 1;
            continue;
        }
        if output.len() as u64
            == query
                .limit
                .unwrap_or(context.max_features)
                .min(context.max_features)
        {
            return Err(StoreError::FeatureLimitExceeded);
        }
        if let Some(properties) = &query.properties {
            feature.values.retain(|name, _| properties.contains(name));
        }
        output.push(feature);
    }
    Ok(output)
}

fn decode_row(
    row: &rusqlite::Row<'_>,
    store: &GeoPackageStore,
    schema: &FeatureType,
    geometry: Option<&(String, GeoPackageGeometryMetadata)>,
) -> Result<Feature, StoreError> {
    let mut feature = Feature {
        id: row.get::<_, i64>(0).map_err(db_error)?.to_string(),
        values: BTreeMap::new(),
    };
    let mut bytes = feature.id.len();
    for (index, attribute) in schema.attributes.iter().enumerate() {
        let raw = row.get_ref(index + 1).map_err(db_error)?;
        bytes = bytes
            .checked_add(value_ref_bytes(raw))
            .and_then(|n| n.checked_add(attribute.name.len()))
            .filter(|n| *n <= MAX_ROW_BYTES)
            .ok_or(StoreError::InvalidFeature)?;
        let constraint = store
            .value_constraints
            .get(&schema.name)
            .and_then(|v| v.get(&attribute.name))
            .copied()
            .ok_or(StoreError::InvalidSchema)?;
        validate_value_ref(raw, constraint)?;
        let value = decode(
            raw,
            attribute.data_type,
            geometry.and_then(|(name, metadata)| (name == &attribute.name).then_some(*metadata)),
        )?;
        validate_decoded_value(&value, attribute)?;
        feature.values.insert(attribute.name.clone(), value);
    }
    Ok(feature)
}

fn insert_rows(
    connection: &Connection,
    store: &GeoPackageStore,
    context: &QueryContext,
    name: &str,
    features: Vec<Feature>,
) -> Result<Vec<String>, StoreError> {
    if features.is_empty() || features.len() as u64 > context.max_features {
        return Err(StoreError::FeatureLimitExceeded);
    }
    let physical = store.schemas.get(name).ok_or(StoreError::TypeNotFound)?;
    let id = &store.id_columns[name];
    let mut ids = Vec::new();
    for mut feature in features {
        cancelled(context)?;
        if context.insert_identity == InsertIdentity::GenerateNew {
            feature.values.remove(id);
        }
        if context.insert_identity == InsertIdentity::UseExisting {
            let number = feature
                .id
                .parse::<i64>()
                .map_err(|_| StoreError::InvalidFeature)?;
            if number.to_string() != feature.id {
                return Err(StoreError::InvalidFeature);
            }
            if feature
                .values
                .get(id)
                .is_some_and(|v| *v != Value::Int64(number))
            {
                return Err(StoreError::InvalidFeature);
            }
            feature.values.insert(id.clone(), Value::Int64(number));
        }
        let mut schema = physical.clone();
        if let Some(column) = schema.attributes.iter_mut().find(|a| &a.name == id) {
            column.write_mode = tastegeo_datastore_api::AttributeWriteMode::Defaulted;
        }
        feature.validate_insert(&schema, GeometryLimits::default())?;
        let (names, parameters) = write_values(store, name, &feature.values)?;
        let sql = if names.is_empty() {
            format!("INSERT INTO {} DEFAULT VALUES", quote(name))
        } else {
            format!(
                "INSERT INTO {} ({}) VALUES ({})",
                quote(name),
                names.iter().map(|n| quote(n)).collect::<Vec<_>>().join(","),
                (0..names.len()).map(|_| "?").collect::<Vec<_>>().join(",")
            )
        };
        connection
            .execute(&sql, params_from_iter(parameters.iter()))
            .map_err(db_error)?;
        ids.push(connection.last_insert_rowid().to_string());
    }
    update_contents(connection, store, name)?;
    Ok(ids)
}

fn change_rows(
    connection: &Connection,
    store: &GeoPackageStore,
    context: &QueryContext,
    query: &Query,
    values: Option<&BTreeMap<String, Value>>,
) -> Result<u64, StoreError> {
    let id = store
        .id_columns
        .get(&query.type_name)
        .ok_or(StoreError::TypeNotFound)?;
    if values.is_some_and(|v| v.is_empty() || v.contains_key(id)) {
        return Err(StoreError::InvalidFeature);
    }
    let mut selection = query.clone();
    selection.properties = None;
    let rows = select_rows(connection, store, context, &selection)?;
    let count = rows.len() as u64;
    for mut feature in rows {
        cancelled(context)?;
        if let Some(values) = values {
            feature.values.extend(values.clone());
            feature.validate(
                &store.public_schema(&store.schemas[&query.type_name]),
                GeometryLimits::default(),
            )?;
            let (names, mut parameters) = write_values(store, &query.type_name, values)?;
            parameters.push(SqlValue::Integer(
                feature.id.parse().map_err(|_| StoreError::InvalidFeature)?,
            ));
            let sql = format!(
                "UPDATE {} SET {} WHERE {}=?",
                quote(&query.type_name),
                names
                    .iter()
                    .map(|n| format!("{}=?", quote(n)))
                    .collect::<Vec<_>>()
                    .join(","),
                quote(id)
            );
            connection
                .execute(&sql, params_from_iter(parameters.iter()))
                .map_err(db_error)?;
        } else {
            connection
                .execute(
                    &format!(
                        "DELETE FROM {} WHERE {}=?1",
                        quote(&query.type_name),
                        quote(id)
                    ),
                    [feature
                        .id
                        .parse::<i64>()
                        .map_err(|_| StoreError::InvalidFeature)?],
                )
                .map_err(db_error)?;
        }
    }
    if count > 0 {
        update_contents(connection, store, &query.type_name)?;
    }
    Ok(count)
}

fn write_values(
    store: &GeoPackageStore,
    name: &str,
    values: &BTreeMap<String, Value>,
) -> Result<(Vec<String>, Vec<SqlValue>), StoreError> {
    let schema = store.schemas.get(name).ok_or(StoreError::TypeNotFound)?;
    let mut names = Vec::new();
    let mut parameters = Vec::new();
    let mut bytes = 0usize;
    for (name, value) in values {
        let attribute = schema
            .attributes
            .iter()
            .find(|a| a.name == *name)
            .ok_or(StoreError::InvalidFeature)?;
        let sql = match value {
            Value::Null => SqlValue::Null,
            Value::Boolean(v) => SqlValue::Integer(i64::from(*v)),
            Value::Int32(v) => SqlValue::Integer(i64::from(*v)),
            Value::Int64(v) => SqlValue::Integer(*v),
            Value::Float64(v) => SqlValue::Real(*v),
            Value::Decimal(v) => SqlValue::Text(v.to_string()),
            Value::String(v) | Value::Date(v) => SqlValue::Text(v.clone()),
            Value::DateTime(v) => SqlValue::Text(
                DateTime::parse_from_rfc3339(v)
                    .map_err(|_| StoreError::InvalidFeature)?
                    .with_timezone(&chrono::Utc)
                    .to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
            ),
            Value::Binary(v) => SqlValue::Blob(v.clone()),
            Value::Geometry(v) => {
                let metadata = store
                    .geometry_metadata
                    .get(&schema.name)
                    .ok_or(StoreError::InvalidSchema)?;
                if schema.geometry_attribute.as_ref() != Some(name) {
                    return Err(StoreError::InvalidFeature);
                }
                SqlValue::Blob(encode_geometry(v, *metadata)?)
            }
        };
        bytes = bytes
            .checked_add(value_ref_bytes(ValueRef::from(&sql)))
            .filter(|n| *n <= MAX_ROW_BYTES)
            .ok_or(StoreError::InvalidFeature)?;
        if value_ref_bytes(ValueRef::from(&sql)) > MAX_SCALAR_BYTES {
            return Err(StoreError::InvalidFeature);
        }
        validate_value_ref(
            ValueRef::from(&sql),
            *store
                .value_constraints
                .get(&schema.name)
                .and_then(|v| v.get(name))
                .ok_or(StoreError::InvalidSchema)?,
        )?;
        let decoded = decode(
            ValueRef::from(&sql),
            attribute.data_type,
            store
                .geometry_metadata
                .get(&schema.name)
                .filter(|_| schema.geometry_attribute.as_ref() == Some(name))
                .copied(),
        )?;
        validate_decoded_value(&decoded, attribute)?;
        names.push(name.clone());
        parameters.push(sql);
    }
    Ok((names, parameters))
}

fn encode_geometry(
    geometry: &Geometry,
    metadata: GeoPackageGeometryMetadata,
) -> Result<Vec<u8>, StoreError> {
    geometry
        .validate(GeometryLimits::default())
        .map_err(|_| StoreError::InvalidFeature)?;
    let encode = |dimension| {
        tastegeo_geometry::to_wkb_structural(
            geometry,
            tastegeo_geometry::WkbOptions {
                dimension,
                ..Default::default()
            },
            GeometryLimits::default(),
        )
    };
    // The column declares whether Z is forbidden, required or optional. Never strip Z or
    // invent a missing ordinate. Empty required-Z geometries still need an ISO Z type code.
    let dimension = if metadata.z == GeoPackageZRequirement::Mandatory {
        tastegeo_geometry::OutputDimension::Three
    } else {
        tastegeo_geometry::OutputDimension::Two
    };
    let wkb = match encode(dimension) {
        Err(tastegeo_geometry::GeometryError::DimensionMismatch)
            if metadata.z == GeoPackageZRequirement::Optional =>
        {
            encode(tastegeo_geometry::OutputDimension::Three)
        }
        result => result,
    }
    .map_err(|_| StoreError::InvalidFeature)?;
    let mut bytes = vec![
        b'G',
        b'P',
        0,
        if geometry.envelope().is_some() { 3 } else { 17 },
    ];
    bytes.extend_from_slice(&metadata.srid.to_le_bytes());
    if let Some(e) = geometry.envelope() {
        for v in [e.min_x, e.max_x, e.min_y, e.max_y] {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
    }
    bytes.extend_from_slice(&wkb);
    decode(ValueRef::Blob(&bytes), DataType::Geometry, Some(metadata))?;
    Ok(bytes)
}

fn register_geometry_functions(connection: &Connection) -> Result<(), StoreError> {
    use rusqlite::functions::FunctionFlags;
    let flags = FunctionFlags::SQLITE_UTF8
        | FunctionFlags::SQLITE_DETERMINISTIC
        | FunctionFlags::SQLITE_INNOCUOUS;
    for (name, index) in [
        ("ST_MinX", 0),
        ("ST_MaxX", 1),
        ("ST_MinY", 2),
        ("ST_MaxY", 3),
    ] {
        connection
            .create_scalar_function(name, 1, flags, move |context| {
                let value = context.get_raw(0);
                if matches!(value, ValueRef::Null) {
                    return Ok(None);
                }
                let geometry = function_geometry(value)?;
                Ok(geometry
                    .envelope()
                    .map(|e| [e.min_x, e.max_x, e.min_y, e.max_y][index]))
            })
            .map_err(db_error)?;
    }
    connection
        .create_scalar_function("ST_IsEmpty", 1, flags, |context| {
            if matches!(context.get_raw(0), ValueRef::Null) {
                return Ok(None);
            }
            Ok(Some(i64::from(
                function_geometry(context.get_raw(0))?.envelope().is_none(),
            )))
        })
        .map_err(db_error)?;
    Ok(())
}
fn function_geometry(value: ValueRef<'_>) -> rusqlite::Result<Geometry> {
    let fail = || {
        rusqlite::Error::UserFunctionError(Box::new(std::io::Error::other(
            "invalid GeoPackage geometry",
        )))
    };
    let bytes = value.as_blob().map_err(|_| fail())?;
    if bytes.len() < 8 || bytes.len() > MAX_SCALAR_BYTES {
        return Err(fail());
    }
    let srid = if bytes[3] & 1 == 0 {
        u32::from_be_bytes(bytes[4..8].try_into().map_err(|_| fail())?)
    } else {
        u32::from_le_bytes(bytes[4..8].try_into().map_err(|_| fail())?)
    };
    let binary = geopackage_binary(bytes, srid).map_err(|_| fail())?;
    let decoded = from_wkb_structural(binary.wkb, GeometryLimits::default()).map_err(|_| fail())?;
    if decoded.ewkb || decoded.srid.is_some() {
        return Err(fail());
    }
    validate_binary_envelope(&binary, &decoded.geometry, decoded.dimension).map_err(|_| fail())?;
    Ok(decoded.geometry)
}
fn update_contents(
    connection: &Connection,
    store: &GeoPackageStore,
    name: &str,
) -> Result<(), StoreError> {
    if let Some(geometry) = store.geometry_columns.get(name) {
        let column = quote(geometry);
        let table = quote(name);
        let sql = format!(
            "UPDATE gpkg_contents SET last_change=strftime('%Y-%m-%dT%H:%M:%fZ','now'), (min_x,max_x,min_y,max_y)=(SELECT min(ST_MinX({column})),max(ST_MaxX({column})),min(ST_MinY({column})),max(ST_MaxY({column})) FROM {table}) WHERE table_name=?1"
        );
        connection.execute(&sql, [name]).map_err(db_error)?;
    } else {
        connection.execute("UPDATE gpkg_contents SET last_change=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE table_name=?1",[name]).map_err(db_error)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
