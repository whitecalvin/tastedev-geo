#![doc = "Durable PostgreSQL-backed WFS feature leases."]
#![forbid(unsafe_code)]

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use tastegeo_wfs::{
    FeatureLockBackend, FeatureLockKey, FeatureMutationPermit, LockAction, LockLeaseAcquisition,
    WfsError,
};
use tokio::sync::{MappedMutexGuard, Mutex, MutexGuard};
use tokio_postgres::Client;
#[cfg(test)]
use tokio_postgres::NoTls;
use uuid::Uuid;

const STATEMENT_TIMEOUT_MS: u32 = 30_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LockTableNames {
    schema: String,
    tokens: String,
    features: String,
    mutations: String,
}

impl LockTableNames {
    /// Creates validated `PostgreSQL` identifiers for the durable lease tables.
    ///
    /// # Errors
    /// Returns a stable error for empty, oversized, or unsafe identifiers.
    pub fn new(schema: &str, prefix: &str) -> Result<Self, WfsError> {
        validate_identifier(schema)?;
        validate_identifier(prefix)?;
        let tokens = format!("{prefix}_tokens");
        let features = format!("{prefix}_features");
        let mutations = format!("{prefix}_mutations");
        validate_identifier(&tokens)?;
        validate_identifier(&features)?;
        validate_identifier(&mutations)?;
        Ok(Self {
            schema: schema.to_owned(),
            tokens,
            features,
            mutations,
        })
    }

    fn tokens(&self) -> String {
        format!("{}.{}", quote(&self.schema), quote(&self.tokens))
    }

    fn features(&self) -> String {
        format!("{}.{}", quote(&self.schema), quote(&self.features))
    }

    fn mutations(&self) -> String {
        format!("{}.{}", quote(&self.schema), quote(&self.mutations))
    }

    fn lock_namespace(&self) -> String {
        format!("{}.{}", self.schema, self.tokens)
    }

    /// Returns explicit idempotent DDL for operator-controlled migration.
    #[must_use]
    pub fn migration_sql(&self) -> String {
        let tokens = self.tokens();
        let features = self.features();
        let mutations = self.mutations();
        format!(
            "CREATE TABLE IF NOT EXISTS {tokens} (token text PRIMARY KEY, owner text NOT NULL, duration_seconds bigint NOT NULL CHECK (duration_seconds > 0), expires_at timestamptz NOT NULL);\nCREATE TABLE IF NOT EXISTS {features} (type_name text NOT NULL, feature_id text NOT NULL, token text NOT NULL REFERENCES {tokens}(token) ON DELETE CASCADE, owner text NOT NULL, expires_at timestamptz NOT NULL, PRIMARY KEY (type_name, feature_id));\nCREATE TABLE IF NOT EXISTS {mutations} (type_name text NOT NULL, feature_id text NOT NULL, permit_id text NOT NULL, expires_at timestamptz NOT NULL, PRIMARY KEY (type_name, feature_id));\nCREATE INDEX IF NOT EXISTS {} ON {tokens} (expires_at);\nCREATE INDEX IF NOT EXISTS {} ON {features} (expires_at);\nCREATE INDEX IF NOT EXISTS {} ON {mutations} (expires_at);\nCREATE INDEX IF NOT EXISTS {} ON {mutations} (permit_id);",
            quote(&format!("{}_expires_idx", self.tokens)),
            quote(&format!("{}_expires_idx", self.features)),
            quote(&format!("{}_expires_idx", self.mutations)),
            quote(&format!("{}_permit_idx", self.mutations)),
        )
    }
}

pub struct PostgisFeatureLockBackend {
    /// `None` while the database has not answered since the start.
    client: Arc<Mutex<Option<Client>>>,
    connection_url: Option<String>,
    tables: LockTableNames,
    max_features_per_lock: usize,
    max_active_features: usize,
    max_active_tokens: usize,
    max_duration: Duration,
}

impl PostgisFeatureLockBackend {
    /// Connects only when the operator-created lease tables already exist. A database that is
    /// away for now is connected, and its tables are verified, by the first operation.
    ///
    /// # Errors
    /// Returns a non-disclosing query error when connection, table verification, or limits fail.
    pub async fn connect(
        connection_url: &str,
        tables: LockTableNames,
        max_features_per_lock: usize,
        max_active_features: usize,
        max_active_tokens: usize,
        max_duration: Duration,
    ) -> Result<Self, WfsError> {
        validate_limits(
            max_features_per_lock,
            max_active_features,
            max_active_tokens,
            max_duration,
        )?;
        let client = match open(connection_url, &tables).await {
            Ok(client) => Some(client),
            // The first operation connects; until then locks answer that the store is away.
            Err(WfsError::StoreUnavailable) => None,
            Err(error) => return Err(error),
        };
        Ok(Self {
            client: Arc::new(Mutex::new(client)),
            connection_url: Some(connection_url.to_owned()),
            tables,
            max_features_per_lock,
            max_active_features,
            max_active_tokens,
            max_duration,
        })
    }

    // Reconnect only before a new operation, never replay an ambiguous SQL/COMMIT.
    async fn lock_client(&self) -> Result<MappedMutexGuard<'_, Client>, WfsError> {
        let mut client = self.client.lock().await;
        if client.as_ref().is_none_or(Client::is_closed) {
            let url = self
                .connection_url
                .as_deref()
                .ok_or(WfsError::InvalidQuery)?;
            let replacement = tokio::time::timeout(Duration::from_secs(5), open(url, &self.tables))
                .await
                .map_err(|_| WfsError::StoreUnavailable)??;
            *client = Some(replacement);
        }
        MutexGuard::try_map(client, Option::as_mut).map_err(|_| WfsError::InvalidQuery)
    }

    #[cfg(test)]
    fn from_client(
        client: Client,
        tables: LockTableNames,
        max_features_per_lock: usize,
        max_active_features: usize,
        max_active_tokens: usize,
        max_duration: Duration,
    ) -> Self {
        Self {
            client: Arc::new(Mutex::new(Some(client))),
            connection_url: None,
            tables,
            max_features_per_lock,
            max_active_features,
            max_active_tokens,
            max_duration,
        }
    }
}

#[async_trait]
impl FeatureLockBackend for PostgisFeatureLockBackend {
    async fn acquire_feature_keys(
        &self,
        owner: &str,
        features_to_lock: &[FeatureLockKey],
        duration: Duration,
        action: LockAction,
    ) -> Result<LockLeaseAcquisition, WfsError> {
        validate_request(
            owner,
            features_to_lock,
            duration,
            self.max_features_per_lock,
            self.max_duration,
        )?;
        let duration_seconds =
            i64::try_from(duration.as_secs()).map_err(|_| WfsError::InvalidQuery)?;
        #[allow(clippy::cast_precision_loss)]
        let duration_seconds_f64 = duration_seconds as f64;
        let token = format!("urn:uuid:{}", Uuid::new_v4().hyphenated());
        let tokens = self.tables.tokens();
        let features = self.tables.features();
        let mutations = self.tables.mutations();
        let mut client = self.lock_client().await?;
        begin(&client).await?;
        let result = async {
            serialize_lock_operations(&client, &self.tables).await?;
            cleanup_expired(&client, &tokens, &mutations).await?;
            let remaining_features = ensure_capacity(
                &client,
                &tokens,
                &features,
                self.max_active_tokens,
                self.max_active_features,
            )
            .await?;
            client
                .execute(
                    &format!("INSERT INTO {tokens} (token, owner, duration_seconds, expires_at) VALUES ($1, $2, $3, clock_timestamp() + ($4 * interval '1 second'))"),
                    &[&token, &owner, &duration_seconds, &duration_seconds_f64],
                )
                .await
                .map_err(db_error)?;
            let mut locked_features = Vec::new();
            let mut not_locked_features = Vec::new();
            for feature in features_to_lock {
                if locked_features.len() >= remaining_features {
                    not_locked_features.push(feature.clone());
                    continue;
                }
                let mutation_reserved = client
                    .query_opt(
                        &format!("SELECT 1 FROM {mutations} WHERE type_name = $1 AND feature_id = $2"),
                        &[&feature.type_name, &feature.feature_id],
                    )
                    .await
                    .map_err(db_error)?
                    .is_some();
                if mutation_reserved {
                    not_locked_features.push(feature.clone());
                    continue;
                }
                let inserted = client
                    .execute(
                        &format!("INSERT INTO {features} (type_name, feature_id, token, owner, expires_at) VALUES ($1, $2, $3, $4, clock_timestamp() + ($5 * interval '1 second')) ON CONFLICT (type_name, feature_id) DO NOTHING"),
                        &[&feature.type_name, &feature.feature_id, &token, &owner, &duration_seconds_f64],
                    )
                    .await
                    .map_err(db_error)?;
                if inserted == 1 {
                    locked_features.push(feature.clone());
                } else {
                    not_locked_features.push(feature.clone());
                }
            }
            if action == LockAction::All && !not_locked_features.is_empty() {
                return Err(WfsError::CannotLockAllFeatures);
            }
            Ok(LockLeaseAcquisition {
                token,
                locked_features,
                not_locked_features,
            })
        }
        .await;
        finish(&mut client, result).await
    }

    async fn refresh_token(&self, token: &str, owner: &str) -> bool {
        if !safe_component(token, 512) || !safe_component(owner, 256) {
            return false;
        }
        let tokens = self.tables.tokens();
        let features = self.tables.features();
        let mutations = self.tables.mutations();
        let Ok(mut client) = self.lock_client().await else {
            return false;
        };
        if begin(&client).await.is_err() {
            return false;
        }
        let result = async {
            serialize_lock_operations(&client, &self.tables).await?;
            cleanup_expired(&client, &tokens, &mutations).await?;
            let row = client
                .query_opt(
                    &format!("UPDATE {tokens} SET expires_at = clock_timestamp() + (duration_seconds::double precision * interval '1 second') WHERE token = $1 AND owner = $2 RETURNING expires_at"),
                    &[&token, &owner],
                )
                .await
                .map_err(db_error)?;
            if row.is_none() {
                return Err(WfsError::InvalidQuery);
            }
            client
                .execute(
                    &format!("UPDATE {features} f SET expires_at = t.expires_at FROM {tokens} t WHERE f.token = t.token AND t.token = $1 AND t.owner = $2"),
                    &[&token, &owner],
                )
                .await
                .map_err(db_error)?;
            Ok(())
        }
        .await;
        finish(&mut client, result).await.is_ok()
    }

    async fn token_feature_keys(
        &self,
        token: &str,
        owner: &str,
    ) -> Result<Vec<FeatureLockKey>, WfsError> {
        if !safe_component(token, 512) || !safe_component(owner, 256) {
            return Err(WfsError::InvalidQuery);
        }
        let tokens = self.tables.tokens();
        let features = self.tables.features();
        let mutations = self.tables.mutations();
        let row_limit = i64::try_from(self.max_features_per_lock.saturating_add(1))
            .map_err(|_| WfsError::InvalidQuery)?;
        let mut client = self.lock_client().await?;
        begin(&client).await?;
        let result = async {
            serialize_lock_operations(&client, &self.tables).await?;
            cleanup_expired(&client, &tokens, &mutations).await?;
            let owns_token = client
                .query_opt(
                    &format!("SELECT 1 FROM {tokens} WHERE token = $1 AND owner = $2"),
                    &[&token, &owner],
                )
                .await
                .map_err(db_error)?
                .is_some();
            if !owns_token {
                return Err(WfsError::InvalidQuery);
            }
            let rows = client
                .query(
                    &format!("SELECT type_name, feature_id FROM {features} WHERE token = $1 AND owner = $2 ORDER BY type_name, feature_id LIMIT $3"),
                    &[&token, &owner, &row_limit],
                )
                .await
                .map_err(db_error)?;
            if rows.is_empty() || rows.len() > self.max_features_per_lock {
                return Err(WfsError::InvalidQuery);
            }
            rows.into_iter()
                .map(|row| {
                    Ok(FeatureLockKey {
                        type_name: row.try_get(0).map_err(db_error)?,
                        feature_id: row.try_get(1).map_err(db_error)?,
                    })
                })
                .collect()
        }
        .await;
        finish(&mut client, result).await
    }

    async fn authorizes_features(
        &self,
        token: Option<&str>,
        owner: &str,
        features_to_check: &[FeatureLockKey],
    ) -> bool {
        if !authorization_request_is_valid(
            token,
            owner,
            features_to_check,
            self.max_features_per_lock,
        ) {
            return false;
        }
        let tokens = self.tables.tokens();
        let features = self.tables.features();
        let mutations = self.tables.mutations();
        let Ok(mut client) = self.lock_client().await else {
            return false;
        };
        if begin(&client).await.is_err() {
            return false;
        }
        let result = async {
            serialize_lock_operations(&client, &self.tables).await?;
            cleanup_expired(&client, &tokens, &mutations).await?;
            if let Some(token) = token {
                let owns_token = client
                    .query_opt(
                        &format!("SELECT 1 FROM {tokens} WHERE token = $1 AND owner = $2"),
                        &[&token, &owner],
                    )
                    .await
                    .map_err(db_error)?
                    .is_some();
                if !owns_token {
                    return Err(WfsError::InvalidQuery);
                }
            }
            for feature in features_to_check {
                let row = client
                    .query_opt(
                        &format!("SELECT token, owner FROM {features} WHERE type_name = $1 AND feature_id = $2"),
                        &[&feature.type_name, &feature.feature_id],
                    )
                    .await
                    .map_err(db_error)?;
                match (token, row) {
                    (None, None) => {}
                    (Some(expected_token), Some(row)) => {
                        let actual_token: String =
                            row.try_get(0).map_err(|_| WfsError::InvalidQuery)?;
                        let actual_owner: String =
                            row.try_get(1).map_err(|_| WfsError::InvalidQuery)?;
                        if actual_token != expected_token || actual_owner != owner {
                            return Err(WfsError::InvalidQuery);
                        }
                    }
                    _ => return Err(WfsError::InvalidQuery),
                }
            }
            Ok(())
        }
        .await;
        finish(&mut client, result).await.is_ok()
    }

    async fn begin_mutation(
        &self,
        token: Option<&str>,
        owner: &str,
        features_to_check: &[FeatureLockKey],
        duration: Duration,
    ) -> Result<FeatureMutationPermit, WfsError> {
        if !authorization_request_is_valid(
            token,
            owner,
            features_to_check,
            self.max_features_per_lock,
        ) || duration.is_zero()
            || duration > self.max_duration
        {
            return Err(WfsError::InvalidQuery);
        }
        let duration_seconds =
            i64::try_from(duration.as_secs()).map_err(|_| WfsError::InvalidQuery)?;
        #[allow(clippy::cast_precision_loss)]
        let duration_seconds_f64 = duration_seconds as f64;
        let permit_id = format!("mutation-{}", Uuid::new_v4().simple());
        let tokens = self.tables.tokens();
        let features = self.tables.features();
        let mutations = self.tables.mutations();
        let mut client = self.lock_client().await?;
        begin(&client).await?;
        let result = async {
            serialize_lock_operations(&client, &self.tables).await?;
            cleanup_expired(&client, &tokens, &mutations).await?;
            if let Some(token) = token {
                let owns_token = client
                    .query_opt(
                        &format!("SELECT 1 FROM {tokens} WHERE token = $1 AND owner = $2"),
                        &[&token, &owner],
                    )
                    .await
                    .map_err(db_error)?
                    .is_some();
                if !owns_token {
                    return Err(WfsError::InvalidQuery);
                }
            }
            for feature in features_to_check {
                let lease = client
                    .query_opt(
                        &format!("SELECT token, owner FROM {features} WHERE type_name = $1 AND feature_id = $2"),
                        &[&feature.type_name, &feature.feature_id],
                    )
                    .await
                    .map_err(db_error)?;
                match (token, lease) {
                    (None, None) => {}
                    (None, Some(_)) => return Err(WfsError::MissingParameter("LOCKID")),
                    (Some(expected_token), Some(row)) => {
                        let actual_token: String =
                            row.try_get(0).map_err(|_| WfsError::InvalidQuery)?;
                        let actual_owner: String =
                            row.try_get(1).map_err(|_| WfsError::InvalidQuery)?;
                        if actual_token != expected_token || actual_owner != owner {
                            return Err(WfsError::InvalidQuery);
                        }
                    }
                    (Some(_), None) => return Err(WfsError::InvalidQuery),
                }
                let inserted = client
                    .execute(
                        &format!("INSERT INTO {mutations} (type_name, feature_id, permit_id, expires_at) VALUES ($1, $2, $3, clock_timestamp() + ($4 * interval '1 second')) ON CONFLICT (type_name, feature_id) DO NOTHING"),
                        &[&feature.type_name, &feature.feature_id, &permit_id, &duration_seconds_f64],
                    )
                    .await
                    .map_err(db_error)?;
                if inserted != 1 {
                    return Err(WfsError::InvalidQuery);
                }
            }
            Ok(FeatureMutationPermit::backend_issued(permit_id))
        }
        .await;
        finish(&mut client, result).await
    }

    async fn end_mutation(&self, permit: &FeatureMutationPermit) -> Result<(), WfsError> {
        if !safe_component(permit.backend_id(), 512) {
            return Err(WfsError::InvalidQuery);
        }
        let mutations = self.tables.mutations();
        let client = self.lock_client().await?;
        client
            .execute(
                &format!("DELETE FROM {mutations} WHERE permit_id = $1"),
                &[&permit.backend_id()],
            )
            .await
            .map(|_| ())
            .map_err(db_error)
    }

    async fn release_token(&self, token: &str, owner: &str) -> bool {
        self.release_token_checked(token, owner)
            .await
            .unwrap_or(false)
    }

    async fn release_token_checked(&self, token: &str, owner: &str) -> Result<bool, WfsError> {
        if !safe_component(token, 512) || !safe_component(owner, 256) {
            return Ok(false);
        }
        let tokens = self.tables.tokens();
        let client = self.lock_client().await?;
        client
            .execute(
                &format!("DELETE FROM {tokens} WHERE token = $1 AND owner = $2"),
                &[&token, &owner],
            )
            .await
            .map(|count| count == 1)
            .map_err(db_error)
    }

    async fn release_features_checked(
        &self,
        token: &str,
        owner: &str,
        features_to_release: &[FeatureLockKey],
    ) -> Result<bool, WfsError> {
        if !authorization_request_is_valid(
            Some(token),
            owner,
            features_to_release,
            self.max_features_per_lock,
        ) || features_to_release.is_empty()
        {
            return Ok(false);
        }
        let tokens = self.tables.tokens();
        let features = self.tables.features();
        let mutations = self.tables.mutations();
        let mut client = self.lock_client().await?;
        begin(&client).await?;
        let result = async {
            serialize_lock_operations(&client, &self.tables).await?;
            cleanup_expired(&client, &tokens, &mutations).await?;
            for feature in features_to_release {
                let matching_lease = client
                    .query_opt(
                        &format!("SELECT 1 FROM {features} WHERE type_name = $1 AND feature_id = $2 AND token = $3 AND owner = $4"),
                        &[&feature.type_name, &feature.feature_id, &token, &owner],
                    )
                    .await
                    .map_err(db_error)?
                    .is_some();
                if !matching_lease {
                    return Ok(false);
                }
            }
            for feature in features_to_release {
                client
                    .execute(
                        &format!("DELETE FROM {features} WHERE type_name = $1 AND feature_id = $2 AND token = $3 AND owner = $4"),
                        &[&feature.type_name, &feature.feature_id, &token, &owner],
                    )
                    .await
                    .map_err(db_error)?;
            }
            client
                .execute(
                    &format!("DELETE FROM {tokens} t WHERE t.token = $1 AND t.owner = $2 AND NOT EXISTS (SELECT 1 FROM {features} f WHERE f.token = t.token)"),
                    &[&token, &owner],
                )
                .await
                .map_err(db_error)?;
            Ok(true)
        }
        .await;
        finish(&mut client, result).await
    }
}

async fn open(connection_url: &str, tables: &LockTableNames) -> Result<Client, WfsError> {
    let (client, _) = tastegeo_postgis_transport::connect(connection_url)
        .await
        .map_err(connect_error)?;
    client
        .batch_execute(&format!("SET statement_timeout = {STATEMENT_TIMEOUT_MS}"))
        .await
        .map_err(db_error)?;
    verify_tables(&client, tables).await?;
    Ok(client)
}

/// Every caller takes the advisory lock next. A later isolation level would keep reading what was
/// there before the lock was free, and fail when another server had changed it.
async fn begin(client: &Client) -> Result<(), WfsError> {
    client
        .batch_execute("BEGIN ISOLATION LEVEL READ COMMITTED")
        .await
        .map_err(db_error)
}

async fn finish<T>(client: &mut Client, result: Result<T, WfsError>) -> Result<T, WfsError> {
    match result {
        Ok(value) => {
            client
                .batch_execute("COMMIT")
                .await
                .map_err(|_| WfsError::InvalidQuery)?;
            Ok(value)
        }
        Err(error) => {
            let _ = client.batch_execute("ROLLBACK").await;
            Err(error)
        }
    }
}

async fn serialize_lock_operations(
    client: &Client,
    tables: &LockTableNames,
) -> Result<(), WfsError> {
    client
        .query_one(
            "SELECT pg_advisory_xact_lock(hashtext($1))",
            &[&tables.lock_namespace()],
        )
        .await
        .map(|_| ())
        .map_err(db_error)
}

async fn cleanup_expired(client: &Client, tokens: &str, mutations: &str) -> Result<(), WfsError> {
    client
        .batch_execute(&format!(
            "DELETE FROM {tokens} WHERE expires_at <= clock_timestamp(); DELETE FROM {mutations} WHERE expires_at <= clock_timestamp();"
        ))
        .await
        .map_err(db_error)
}

async fn ensure_capacity(
    client: &Client,
    tokens: &str,
    features: &str,
    max_tokens: usize,
    max_features: usize,
) -> Result<usize, WfsError> {
    let max_tokens = i64::try_from(max_tokens).map_err(|_| WfsError::InvalidQuery)?;
    let max_features = i64::try_from(max_features).map_err(|_| WfsError::InvalidQuery)?;
    let row = client
        .query_one(
            &format!("SELECT (SELECT count(*) FROM {tokens}), (SELECT count(*) FROM {features})"),
            &[],
        )
        .await
        .map_err(db_error)?;
    let token_count: i64 = row.try_get(0).map_err(|_| WfsError::InvalidQuery)?;
    let feature_count: i64 = row.try_get(1).map_err(|_| WfsError::InvalidQuery)?;
    let token_count = usize::try_from(token_count).map_err(|_| WfsError::InvalidQuery)?;
    let feature_count = usize::try_from(feature_count).map_err(|_| WfsError::InvalidQuery)?;
    if token_count >= usize::try_from(max_tokens).map_err(|_| WfsError::InvalidQuery)? {
        return Err(WfsError::InvalidQuery);
    }
    Ok(usize::try_from(max_features)
        .map_err(|_| WfsError::InvalidQuery)?
        .saturating_sub(feature_count))
}

async fn verify_tables(client: &Client, tables: &LockTableNames) -> Result<(), WfsError> {
    let tokens = format!("{}.{}", tables.schema, tables.tokens);
    let features = format!("{}.{}", tables.schema, tables.features);
    let mutations = format!("{}.{}", tables.schema, tables.mutations);
    verify_columns(
        client,
        &tokens,
        &[
            ("token", "text", true),
            ("owner", "text", true),
            ("duration_seconds", "int8", true),
            ("expires_at", "timestamptz", true),
        ],
    )
    .await?;
    verify_columns(
        client,
        &features,
        &[
            ("type_name", "text", true),
            ("feature_id", "text", true),
            ("token", "text", true),
            ("owner", "text", true),
            ("expires_at", "timestamptz", true),
        ],
    )
    .await?;
    verify_columns(
        client,
        &mutations,
        &[
            ("type_name", "text", true),
            ("feature_id", "text", true),
            ("permit_id", "text", true),
            ("expires_at", "timestamptz", true),
        ],
    )
    .await?;
    verify_primary_key(client, &tokens, &["token"]).await?;
    verify_primary_key(client, &features, &["type_name", "feature_id"]).await?;
    verify_primary_key(client, &mutations, &["type_name", "feature_id"]).await?;
    let cascade_fk: bool = client
        .query_one(
            "SELECT EXISTS (SELECT 1 FROM pg_constraint WHERE conrelid = to_regclass($1) AND confrelid = to_regclass($2) AND contype = 'f' AND confdeltype = 'c' AND conkey = ARRAY[(SELECT attnum FROM pg_attribute WHERE attrelid = to_regclass($1) AND attname = 'token')]::smallint[])",
            &[&features, &tokens],
        )
        .await
        .and_then(|row| row.try_get(0))
        .map_err(|_| WfsError::InvalidQuery)?;
    if !cascade_fk {
        return Err(WfsError::InvalidQuery);
    }
    Ok(())
}

async fn verify_columns(
    client: &Client,
    qualified: &str,
    expected: &[(&str, &str, bool)],
) -> Result<(), WfsError> {
    let rows = client
        .query(
            "SELECT a.attname, t.typname, a.attnotnull FROM pg_attribute a JOIN pg_type t ON t.oid = a.atttypid WHERE a.attrelid = to_regclass($1) AND a.attnum > 0 AND NOT a.attisdropped ORDER BY a.attnum",
            &[&qualified],
        )
        .await
        .map_err(db_error)?;
    if rows.len() != expected.len()
        || rows.iter().zip(expected).any(|(row, expected)| {
            !matches!(row.try_get::<_, String>(0), Ok(value) if value == expected.0)
                || !matches!(row.try_get::<_, String>(1), Ok(value) if value == expected.1)
                || !matches!(row.try_get::<_, bool>(2), Ok(value) if value == expected.2)
        })
    {
        return Err(WfsError::InvalidQuery);
    }
    Ok(())
}

async fn verify_primary_key(
    client: &Client,
    qualified: &str,
    expected: &[&str],
) -> Result<(), WfsError> {
    let rows = client
        .query(
            "SELECT a.attname FROM pg_index i CROSS JOIN LATERAL unnest(i.indkey) WITH ORDINALITY AS key(attnum, position) JOIN pg_attribute a ON a.attrelid = i.indrelid AND a.attnum = key.attnum WHERE i.indrelid = to_regclass($1) AND i.indisprimary ORDER BY key.position",
            &[&qualified],
        )
        .await
        .map_err(db_error)?;
    if rows.len() != expected.len()
        || rows
            .iter()
            .zip(expected)
            .any(|(row, expected)| {
                !matches!(row.try_get::<_, String>(0), Ok(value) if value == *expected)
            })
    {
        return Err(WfsError::InvalidQuery);
    }
    Ok(())
}

fn validate_limits(
    max_features_per_lock: usize,
    max_active_features: usize,
    max_active_tokens: usize,
    max_duration: Duration,
) -> Result<(), WfsError> {
    if max_features_per_lock == 0
        || max_active_features < max_features_per_lock
        || max_active_tokens == 0
        || max_duration.is_zero()
        || max_duration.as_secs() > i64::MAX as u64
    {
        Err(WfsError::InvalidQuery)
    } else {
        Ok(())
    }
}

fn validate_request(
    owner: &str,
    features: &[FeatureLockKey],
    duration: Duration,
    max_features_per_lock: usize,
    max_duration: Duration,
) -> Result<(), WfsError> {
    if !safe_component(owner, 256)
        || features.len() > max_features_per_lock
        || duration.is_zero()
        || duration > max_duration
    {
        return Err(WfsError::InvalidQuery);
    }
    let mut unique = std::collections::BTreeSet::new();
    if features.iter().any(|feature| {
        !safe_component(&feature.type_name, 256)
            || !tastegeo_wfs::valid_resource_id(&feature.feature_id)
            || !unique.insert(feature)
    }) {
        Err(WfsError::InvalidQuery)
    } else {
        Ok(())
    }
}

fn authorization_request_is_valid(
    token: Option<&str>,
    owner: &str,
    features: &[FeatureLockKey],
    max_features: usize,
) -> bool {
    if features.len() > max_features
        || token.is_some_and(|value| !safe_component(value, 512))
        || (token.is_some() && !safe_component(owner, 256))
    {
        return false;
    }
    let mut unique = std::collections::BTreeSet::new();
    features.iter().all(|feature| {
        safe_component(&feature.type_name, 256)
            && tastegeo_wfs::valid_resource_id(&feature.feature_id)
            && unique.insert(feature)
    })
}

fn safe_component(value: &str, max_len: usize) -> bool {
    !value.is_empty()
        && value.len() <= max_len
        && value.chars().all(|character| {
            character.is_alphanumeric() || matches!(character, ':' | '_' | '-' | '.' | '@')
        })
}

fn validate_identifier(identifier: &str) -> Result<(), WfsError> {
    let mut characters = identifier.chars();
    if identifier.len() > 63
        || !characters
            .next()
            .is_some_and(|character| character == '_' || character.is_ascii_alphabetic())
        || !characters.all(|character| character == '_' || character.is_ascii_alphanumeric())
    {
        Err(WfsError::InvalidQuery)
    } else {
        Ok(())
    }
}

fn quote(identifier: &str) -> String {
    format!("\"{identifier}\"")
}

#[allow(clippy::needless_pass_by_value)] // for `map_err`
fn db_error(error: tokio_postgres::Error) -> WfsError {
    if tastegeo_postgis_transport::is_outage(&error) {
        WfsError::StoreUnavailable
    } else {
        WfsError::InvalidQuery
    }
}

fn connect_error(error: tastegeo_postgis_transport::TransportError) -> WfsError {
    match error {
        tastegeo_postgis_transport::TransportError::Unavailable => WfsError::StoreUnavailable,
        tastegeo_postgis_transport::TransportError::Refused => WfsError::InvalidQuery,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migration_quotes_only_validated_identifiers() {
        let tables = LockTableNames::new("public", "geoserver_rs_locks").unwrap();
        let sql = tables.migration_sql();
        assert!(sql.contains("\"public\".\"geoserver_rs_locks_tokens\""));
        assert!(sql.contains("\"public\".\"geoserver_rs_locks_mutations\""));
        assert!(sql.contains("permit_id text NOT NULL"));
        assert!(sql.contains("ON DELETE CASCADE"));
        assert!(LockTableNames::new("public;drop", "locks").is_err());
        assert!(LockTableNames::new("public", "locks--").is_err());
    }

    #[test]
    fn validates_bounded_unique_safe_requests() {
        assert!(
            validate_request(
                "owner@example.test",
                &[],
                Duration::from_secs(30),
                2,
                Duration::from_secs(60),
            )
            .is_ok()
        );
        assert!(
            validate_request(
                "owner@example.test",
                &[
                    FeatureLockKey {
                        type_name: "demo:roads".to_owned(),
                        feature_id: "roads.1".to_owned()
                    },
                    FeatureLockKey {
                        type_name: "demo:roads".to_owned(),
                        feature_id: "roads.2".to_owned()
                    },
                ],
                Duration::from_secs(30),
                2,
                Duration::from_secs(60),
            )
            .is_ok()
        );
        assert!(
            validate_request(
                "owner@example.test",
                &[
                    FeatureLockKey {
                        type_name: "demo:roads".to_owned(),
                        feature_id: "dup".to_owned()
                    },
                    FeatureLockKey {
                        type_name: "demo:roads".to_owned(),
                        feature_id: "dup".to_owned()
                    },
                ],
                Duration::from_secs(30),
                2,
                Duration::from_secs(60),
            )
            .is_err()
        );
        let feature = FeatureLockKey {
            type_name: "demo:roads".to_owned(),
            feature_id: "roads.1".to_owned(),
        };
        assert!(authorization_request_is_valid(
            Some("lock-1"),
            "owner@example.test",
            std::slice::from_ref(&feature),
            2,
        ));
        assert!(!authorization_request_is_valid(
            Some("unsafe/token"),
            "owner@example.test",
            &[feature.clone(), feature],
            2,
        ));
    }

    #[test]
    fn literal_feature_ids_do_not_broaden_owner_or_token_rules() {
        let features = [FeatureLockKey {
            type_name: "qa:assets".into(),
            feature_id: "서울 a,b/&.7".into(),
        }];
        assert!(
            validate_request(
                "owner-a",
                &features,
                Duration::from_secs(5),
                2,
                Duration::from_secs(10)
            )
            .is_ok()
        );
        assert!(authorization_request_is_valid(
            Some("token-a"),
            "owner-a",
            &features,
            2
        ));
        assert!(!authorization_request_is_valid(
            Some("bad token"),
            "owner-a",
            &features,
            2
        ));
        assert!(!authorization_request_is_valid(
            Some("token-a"),
            "bad owner",
            &features,
            2
        ));
        for id in ["a%20b.7", "a+b.7", "../secret", "assets./secret", "a\t.7"] {
            let invalid = [FeatureLockKey {
                feature_id: id.into(),
                ..features[0].clone()
            }];
            assert!(
                validate_request(
                    "owner-a",
                    &invalid,
                    Duration::from_secs(5),
                    2,
                    Duration::from_secs(10)
                )
                .is_err()
            );
            assert!(!authorization_request_is_valid(
                Some("token-a"),
                "owner-a",
                &invalid,
                2
            ));
        }
    }

    #[tokio::test]
    #[allow(clippy::too_many_lines)]
    #[ignore = "requires POSTGIS_URL; creates only connection-local pg_temp lease tables"]
    async fn integration_postgis_temp_tables_enforce_all_some_refresh_release_and_expiry() {
        let url = std::env::var("POSTGIS_URL").expect("POSTGIS_URL must be present");
        let (client, connection) = tokio_postgres::connect(&url, NoTls).await.unwrap();
        tokio::spawn(async move {
            let _ = connection.await;
        });
        let tables = LockTableNames::new("pg_temp", "geoserver_rs_lock_test").unwrap();
        client.batch_execute(&tables.migration_sql()).await.unwrap();
        verify_tables(&client, &tables).await.unwrap();
        let backend = PostgisFeatureLockBackend::from_client(
            client,
            tables,
            4,
            8,
            8,
            Duration::from_secs(60),
        );
        let empty = backend
            .acquire_feature_keys("owner-empty", &[], Duration::from_secs(30), LockAction::All)
            .await
            .unwrap();
        assert_eq!(
            empty.locked_features,
            [] as [tastegeo_wfs::FeatureLockKey; 0]
        );
        assert_eq!(
            empty.not_locked_features,
            [] as [tastegeo_wfs::FeatureLockKey; 0]
        );
        assert!(backend.release_token(&empty.token, "owner-empty").await);
        let first = backend
            .acquire_features(
                "owner-a",
                "demo:roads",
                &["1".to_owned(), "2".to_owned()],
                Duration::from_secs(30),
                LockAction::All,
            )
            .await
            .unwrap();
        assert_eq!(first.locked_features.len(), 2);
        assert_eq!(
            backend
                .token_feature_keys(&first.token, "owner-a")
                .await
                .unwrap(),
            first.locked_features
        );
        assert!(
            backend
                .token_feature_keys(&first.token, "owner-b")
                .await
                .is_err()
        );
        assert!(
            backend
                .authorizes_features(Some(&first.token), "owner-a", &first.locked_features)
                .await
        );
        assert!(
            !backend
                .authorizes_features(Some(&first.token), "owner-b", &first.locked_features)
                .await
        );
        assert!(
            !backend
                .authorizes_features(None, "owner-b", &first.locked_features)
                .await
        );
        assert_eq!(
            backend
                .begin_mutation(
                    None,
                    "owner-b",
                    &first.locked_features,
                    Duration::from_secs(30),
                )
                .await,
            Err(WfsError::MissingParameter("LOCKID"))
        );
        assert!(
            backend
                .release_features_checked(&first.token, "owner-a", &first.locked_features[..1],)
                .await
                .unwrap()
        );
        assert!(
            !backend
                .authorizes_features(Some(&first.token), "owner-a", &first.locked_features[..1],)
                .await
        );
        assert!(
            backend
                .authorizes_features(Some(&first.token), "owner-a", &first.locked_features[1..],)
                .await
        );
        assert!(
            backend
                .authorizes_features(
                    None,
                    "owner-b",
                    &[FeatureLockKey {
                        type_name: "demo:roads".to_owned(),
                        feature_id: "99".to_owned(),
                    }],
                )
                .await
        );
        let partial = backend
            .acquire_features(
                "owner-b",
                "demo:roads",
                &["2".to_owned(), "3".to_owned()],
                Duration::from_secs(30),
                LockAction::Some,
            )
            .await
            .unwrap();
        assert_eq!(partial.locked_features[0].feature_id, "3");
        assert_eq!(partial.not_locked_features[0].feature_id, "2");
        assert!(!backend.refresh_token(&partial.token, "owner-a").await);
        assert!(backend.refresh_token(&partial.token, "owner-b").await);
        assert!(backend.release_token(&partial.token, "owner-b").await);
        assert!(backend.release_token(&first.token, "owner-a").await);

        let mutation_key = FeatureLockKey {
            type_name: "demo:roads".to_owned(),
            feature_id: "99".to_owned(),
        };
        let permit = backend
            .begin_mutation(
                None,
                "writer-a",
                std::slice::from_ref(&mutation_key),
                Duration::from_secs(30),
            )
            .await
            .unwrap();
        assert!(
            backend
                .acquire_feature_keys(
                    "owner-b",
                    std::slice::from_ref(&mutation_key),
                    Duration::from_secs(30),
                    LockAction::All,
                )
                .await
                .is_err()
        );
        backend.end_mutation(&permit).await.unwrap();
        let after_mutation = backend
            .acquire_feature_keys(
                "owner-b",
                &[mutation_key],
                Duration::from_secs(30),
                LockAction::All,
            )
            .await
            .unwrap();
        assert!(
            backend
                .release_token(&after_mutation.token, "owner-b")
                .await
        );

        let multi_type = backend
            .acquire_feature_keys(
                "owner-a",
                &[
                    FeatureLockKey {
                        type_name: "demo:roads".into(),
                        feature_id: "same-id".into(),
                    },
                    FeatureLockKey {
                        type_name: "demo:buildings".into(),
                        feature_id: "same-id".into(),
                    },
                ],
                Duration::from_secs(30),
                LockAction::All,
            )
            .await
            .unwrap();
        assert_eq!(multi_type.locked_features.len(), 2);
        assert!(backend.release_token(&multi_type.token, "owner-a").await);

        let expiring = backend
            .acquire_features(
                "owner-a",
                "demo:roads",
                &["4".to_owned()],
                Duration::from_secs(1),
                LockAction::All,
            )
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(1_100)).await;
        let replacement = backend
            .acquire_features(
                "owner-b",
                "demo:roads",
                &["4".to_owned()],
                Duration::from_secs(1),
                LockAction::All,
            )
            .await
            .unwrap();
        assert_ne!(replacement.token, expiring.token);
    }
}
