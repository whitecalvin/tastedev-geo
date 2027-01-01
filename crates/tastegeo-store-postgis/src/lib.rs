#![doc = "`PostGIS` schema discovery, parameterized query pushdown, and feature streaming."]
#![forbid(unsafe_code)]

mod generated_identity;

use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;

use async_trait::async_trait;
use futures_core::Stream;
use futures_util::StreamExt;
use tastegeo_crs::CrsId;
use tastegeo_datastore_api::{
    AttributeDescriptor, AttributeWriteMode, Capabilities, Capability, Comparison, DataType,
    Feature, FeatureStream, FeatureType, InsertIdentity, JoinPredicate, JoinProperty, JoinQuery,
    JoinSource, JoinStream, JoinedFeature, JoinedFeatureMember, Literal, Predicate, Query,
    QueryContext, SchemaTypeHint, SchemaTypeHints, SortDirection, SpatialRelation, StoreError,
    TemporalRelation, Transaction, TransactionMode, Value, VectorStore,
};
use tastegeo_geometry::{GeometryLimits, from_wkb_structural};
use tastegeo_postgis_transport::TransportPolicy;
use tokio_postgres::error::SqlState;
use tokio_postgres::types::ToSql;
use tokio_postgres::{Client, Row, RowStream};
use zeroize::Zeroizing;

mod edit_receipts;
mod expression_sql;
mod pool;
mod recovery_manifest;
mod recovery_sets;
mod view;

pub use view::{
    DEFAULT_VALIDATOR, SqlView, SqlViewGeometry, SqlViewParameter, parse_view_parameters,
};

/// The column that identifies rows without a key: a SQL view's row number, a table's row place.
const VIEW_ROW_ID: &str = "__tastegeo_row";

const STATEMENT_TIMEOUT_MS: u32 = 30_000;
const INITIALIZE_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relation {
    schema: String,
    table: String,
    id_column: String,
    key_columns: Vec<String>,
    key_casts: BTreeMap<String, &'static str>,
    /// A SQL view instead of a table (read-only).
    view: Option<Arc<SqlView>>,
}

impl Relation {
    /// Creates a relation descriptor from allowlisted SQL identifiers.
    ///
    /// # Errors
    ///
    /// Returns an invalid-schema error when any identifier is unsafe or empty.
    pub fn new(schema: &str, table: &str, id_column: &str) -> Result<Self, StoreError> {
        validate_identifier(schema)?;
        validate_identifier(table)?;
        validate_column(id_column)?;
        Ok(Self {
            schema: schema.to_owned(),
            table: table.to_owned(),
            id_column: id_column.to_owned(),
            key_columns: vec![id_column.to_owned()],
            key_casts: BTreeMap::new(),
            view: None,
        })
    }

    /// Creates a relation whose ordered primary key contains every identifying column.
    ///
    /// # Errors
    /// Rejects empty, duplicate, excessive, or unsafe key identifiers.
    pub fn with_primary_key(
        schema: &str,
        table: &str,
        columns: &[String],
    ) -> Result<Self, StoreError> {
        if columns.is_empty() || columns.len() > 32 {
            return Err(StoreError::InvalidSchema);
        }
        let mut relation = Self::new(schema, table, &columns[0])?;
        for (index, column) in columns.iter().enumerate() {
            validate_column(column)?;
            if columns[..index].contains(column) {
                return Err(StoreError::InvalidSchema);
            }
        }
        relation.key_columns = columns.to_vec();
        Ok(relation)
    }

    /// Key columns in the database's primary-key index order, excluding INCLUDE columns.
    #[must_use]
    pub fn primary_key_columns(&self) -> &[String] {
        &self.key_columns
    }

    fn feature_id_sql(&self, alias: Option<&str>) -> String {
        let columns: Vec<_> = self
            .key_columns
            .iter()
            .map(|column| {
                let column = alias.map_or_else(
                    || quote(column),
                    |alias| format!("{}.{}", quote(alias), quote(column)),
                );
                format!("{column}::text")
            })
            .collect();
        if columns.len() == 1 {
            return columns[0].clone();
        }
        // GeoTools joins components with dots without escaping. Never expose an ID
        // that could identify a different row when a key component contains a dot.
        let valid = columns
            .iter()
            .map(|column| format!("({column} IS NOT NULL AND position('.' in {column}) = 0)"))
            .collect::<Vec<_>>()
            .join(" AND ");
        format!(
            "CASE WHEN {valid} THEN {} ELSE NULL END",
            columns.join(" || '.' || ")
        )
    }

    /// A read-only relation over a SQL view; its id is the key column or the row number.
    ///
    /// # Errors
    ///
    /// Returns an invalid-schema error for an unsafe view definition.
    pub fn sql_view(schema: &str, view: SqlView) -> Result<Self, StoreError> {
        validate_identifier(schema)?;
        view.validate()?;
        Ok(Self {
            schema: schema.to_owned(),
            table: view.name.clone(),
            id_column: view
                .key_column
                .clone()
                .unwrap_or_else(|| VIEW_ROW_ID.to_owned()),
            key_columns: vec![
                view.key_column
                    .clone()
                    .unwrap_or_else(|| VIEW_ROW_ID.to_owned()),
            ],
            key_casts: BTreeMap::new(),
            view: Some(Arc::new(view)),
        })
    }

    fn qualified(&self) -> String {
        format!("{}.{}", quote(&self.schema), quote(&self.table))
    }

    /// What a `SELECT` reads from: the table, or the view's SQL filled with the request's values.
    fn source(&self, view_parameters: &BTreeMap<String, String>) -> Result<String, StoreError> {
        let Some(view) = &self.view else {
            return Ok(self.qualified());
        };
        let sql = view.substitute(view_parameters)?;
        Ok(if view.key_column.is_some() {
            format!("({sql}) AS {}", quote(&self.table))
        } else {
            format!(
                "(SELECT *, row_number() OVER () AS {} FROM ({sql}) AS \"__tastegeo_view\") AS {}",
                quote(VIEW_ROW_ID),
                quote(&self.table)
            )
        })
    }

    /// Views cannot be written or joined.
    fn require_table(&self) -> Result<(), StoreError> {
        if self.view.is_some() {
            Err(StoreError::InvalidQuery)
        } else {
            Ok(())
        }
    }

    #[must_use]
    pub fn schema(&self) -> &str {
        &self.schema
    }

    #[must_use]
    pub fn table(&self) -> &str {
        &self.table
    }
}

fn validate_identifier(identifier: &str) -> Result<(), StoreError> {
    let mut characters = identifier.chars();
    if identifier.len() > 63
        || !characters
            .next()
            .is_some_and(|character| character == '_' || character.is_alphabetic())
        || !characters.all(|character| character == '_' || character.is_alphanumeric())
    {
        Err(StoreError::InvalidSchema)
    } else {
        Ok(())
    }
}

/// A column may also hold the other characters of an XML name, `.` and `-`; it is always quoted.
fn validate_column(name: &str) -> Result<(), StoreError> {
    if name.len() > 63 {
        return Err(StoreError::InvalidSchema);
    }
    validate_identifier(&name.replace(['.', '-'], "_"))?;
    if name.starts_with(['.', '-']) {
        return Err(StoreError::InvalidSchema);
    }
    Ok(())
}

fn quote(identifier: &str) -> String {
    format!("\"{identifier}\"")
}

pub struct PostgisStore {
    client: Arc<Client>,
    connection_url: Arc<Zeroizing<String>>,
    transport_policy: TransportPolicy,
    dedicated_read_connections: bool,
    relation: Relation,
    schema: FeatureType,
    type_hints: SchemaTypeHints,
}

impl PostgisStore {
    /// Connects without exposing connection details in returned errors and discovers the schema.
    ///
    /// Transport selection is explicit and non-downgradable: `sslmode=require` uses platform-root
    /// certificate and hostname verification, while only explicit `sslmode=disable` uses cleartext.
    ///
    /// # Errors
    ///
    /// Returns a stable backend or schema error without the URL, credentials, or server message.
    pub async fn connect(connection_url: &str, relation: Relation) -> Result<Self, StoreError> {
        let initialize = async {
            let (client, transport_policy) = connect_client(connection_url).await?;
            let schema = discover_schema(&client, &relation).await?;
            let type_hints = discover_schema_type_hints(&client, &relation).await?;
            Ok(Self {
                client,
                connection_url: Arc::new(Zeroizing::new(connection_url.to_owned())),
                transport_policy,
                dedicated_read_connections: true,
                relation,
                schema,
                type_hints,
            })
        };
        tokio::time::timeout(INITIALIZE_TIMEOUT, initialize)
            .await
            .map_err(|_| StoreError::Unavailable)?
    }

    /// Connects to an explicitly named relation after discovering its primary-key column.
    /// One without a primary key is read-only.
    ///
    /// Schema and relation names are validated as identifiers and are supplied as bound query
    /// parameters. Every primary-key column is retained in index order.
    ///
    /// # Errors
    ///
    /// Returns a stable error when the relation is absent or its schema cannot be discovered. Connection details and backend diagnostics are not exposed.
    pub async fn connect_named_relation(
        connection_url: &str,
        schema: &str,
        table: &str,
    ) -> Result<Self, StoreError> {
        let initialize = async {
            let (client, transport_policy) = connect_client(connection_url).await?;
            let (relation, discovered) = discover_named_relation(&client, schema, table).await?;
            let type_hints = discover_schema_type_hints(&client, &relation).await?;
            Ok(Self {
                client,
                connection_url: Arc::new(Zeroizing::new(connection_url.to_owned())),
                transport_policy,
                dedicated_read_connections: true,
                relation,
                schema: discovered,
                type_hints,
            })
        };
        tokio::time::timeout(INITIALIZE_TIMEOUT, initialize)
            .await
            .map_err(|_| StoreError::Unavailable)?
    }

    #[must_use]
    pub fn discovered_schema(&self) -> &FeatureType {
        &self.schema
    }

    #[must_use]
    pub fn relation(&self) -> &Relation {
        &self.relation
    }

    /// Connects to the first readable spatial relation with a primary key.
    ///
    /// This is intended for diagnostics and integration conformance. Production catalogs should
    /// provide an explicit relation descriptor.
    ///
    /// # Errors
    ///
    /// Returns a stable backend or not-found error without exposing discovered names or connection
    /// details. Every primary-key component is retained; INCLUDE columns are not key columns.
    pub async fn connect_first_compatible(connection_url: &str) -> Result<Self, StoreError> {
        let initialize = async {
            let (client, transport_policy) = connect_client(connection_url).await?;
            let candidates = client
            .query(
                "SELECT g.f_table_schema, g.f_table_name FROM (SELECT f_table_schema, f_table_name FROM public.geometry_columns UNION SELECT f_table_schema, f_table_name FROM public.geography_columns) g JOIN pg_catalog.pg_namespace n ON n.nspname = g.f_table_schema JOIN pg_catalog.pg_class c ON c.relnamespace = n.oid AND c.relname = g.f_table_name JOIN pg_catalog.pg_index i ON i.indrelid = c.oid AND i.indisprimary WHERE c.relkind IN ('r','p') ORDER BY g.f_table_schema, g.f_table_name",
                &[],
            )
            .await
            .map_err(|error| read_error(&error))?;
            for row in candidates {
                let schema: String = row.try_get(0).map_err(|_| StoreError::Backend)?;
                let table: String = row.try_get(1).map_err(|_| StoreError::Backend)?;
                let Ok((relation, discovered)) =
                    discover_named_relation(&client, &schema, &table).await
                else {
                    continue;
                };
                let Ok(type_hints) = discover_schema_type_hints(&client, &relation).await else {
                    continue;
                };
                return Ok(Self {
                    client,
                    connection_url: Arc::new(Zeroizing::new(connection_url.to_owned())),
                    transport_policy,
                    dedicated_read_connections: true,
                    relation,
                    schema: discovered,
                    type_hints,
                });
            }
            Err(StoreError::TypeNotFound)
        };
        tokio::time::timeout(INITIALIZE_TIMEOUT, initialize)
            .await
            .map_err(|_| StoreError::Unavailable)?
    }
}

/// One `PostGIS` connection profile containing multiple named relations.
///
/// Queries dispatch by native type name and every transaction opens one database connection that
/// can atomically mutate any relation in this fixed, validated map.
pub struct PostgisCatalogStore {
    connection_url: Arc<Zeroizing<String>>,
    transport_policy: TransportPolicy,
    relations: BTreeMap<String, (Relation, FeatureType)>,
    type_hints: BTreeMap<String, SchemaTypeHints>,
    unreadable: BTreeSet<String>,
}

/// `None` for a relation the database answered about but that cannot be served.
fn readable<T>(
    discovered: Result<T, StoreError>,
    refusal: &mut Option<StoreError>,
) -> Result<Option<T>, StoreError> {
    match discovered {
        Ok(value) => Ok(Some(value)),
        Err(error @ (StoreError::InvalidSchema | StoreError::TypeNotFound)) => {
            refusal.get_or_insert(error);
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

/// A logical type mapped to one explicitly qualified physical relation.
/// Logical names keep equal table names in different schemas distinct.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogRelation {
    /// Stable logical query name, independent of the physical table name.
    pub type_name: String,
    /// Explicit PostgreSQL namespace; never derived from a search path.
    pub schema: String,
    /// Physical table identifier, quoted by the existing SQL planner.
    pub table: String,
}

/// A logical type mapped to a SQL view with its original schema and definition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogView {
    /// Stable logical query name.
    pub type_name: String,
    /// Original namespace for the view descriptor.
    pub schema: String,
    /// Original validated SQL view, including its read-only behavior.
    pub view: SqlView,
}

fn validate_scoped_types(
    tables: &[CatalogRelation],
    views: &[CatalogView],
) -> Result<(), StoreError> {
    if tables.len().saturating_add(views.len()) == 0
        || tables.len().saturating_add(views.len()) > 256
    {
        return Err(StoreError::InvalidSchema);
    }
    let logical_name = |name: &str| {
        !name.is_empty()
            && name.len() <= 256
            && !name.contains("..")
            && name.chars().all(|character| {
                character.is_alphanumeric() || matches!(character, '_' | '-' | '.' | ':')
            })
    };
    let mut names = BTreeMap::new();
    for table in tables {
        if !logical_name(&table.type_name) {
            return Err(StoreError::InvalidSchema);
        }
        validate_identifier(&table.schema)?;
        validate_identifier(&table.table)?;
        if let Some(previous) = names.insert(table.type_name.clone(), Some(table))
            && previous != Some(table)
        {
            return Err(StoreError::InvalidSchema);
        }
    }
    for view in views {
        if !logical_name(&view.type_name) || names.insert(view.type_name.clone(), None).is_some() {
            return Err(StoreError::InvalidSchema);
        }
        validate_identifier(&view.schema)?;
        view.view.validate()?;
    }
    Ok(())
}

impl PostgisCatalogStore {
    /// Connects once and discovers a bounded set of explicitly named relations.
    ///
    /// # Errors
    ///
    /// Rejects empty, oversized, missing, or unsupported-primary-key relation sets using stable
    /// errors that contain no connection or backend diagnostic. Repeated table names are discovered
    /// once so multiple public aliases can share the same native relation.
    pub async fn connect_named_relations(
        connection_url: &str,
        schema: &str,
        tables: &[String],
    ) -> Result<Self, StoreError> {
        Self::connect_named_relations_and_views(connection_url, schema, tables, &[]).await
    }

    /// [`Self::connect_named_relations`] with SQL views beside the tables (`GeoServer` virtual
    /// tables). Each view's columns are discovered by running it with its default parameters.
    ///
    /// # Errors
    ///
    /// As [`Self::connect_named_relations`], and when a view is unsafe or does not run.
    pub async fn connect_named_relations_and_views(
        connection_url: &str,
        schema: &str,
        tables: &[String],
        views: &[SqlView],
    ) -> Result<Self, StoreError> {
        if tables.len().saturating_add(views.len()) > 256 {
            return Err(StoreError::InvalidSchema);
        }
        let tables = tables
            .iter()
            .map(|table| CatalogRelation {
                type_name: table.clone(),
                schema: schema.to_owned(),
                table: table.clone(),
            })
            .collect::<Vec<_>>();
        let views = views
            .iter()
            .map(|view| CatalogView {
                type_name: view.name.clone(),
                schema: schema.to_owned(),
                view: view.clone(),
            })
            .collect::<Vec<_>>();
        Self::connect_scoped_relations_and_views(connection_url, &tables, &views).await
    }

    /// Builds one atomic backend for explicitly named relations in multiple schemas.
    /// Every transaction still uses exactly one connection and one commit boundary.
    ///
    /// # Errors
    /// Rejects invalid, conflicting or oversized descriptors before connecting.
    /// A relation that cannot be read is left out (see [`Self::unreadable`]); it fails when none
    /// can be read, and on every error of the connection itself.
    pub async fn connect_scoped_relations_and_views(
        connection_url: &str,
        tables: &[CatalogRelation],
        views: &[CatalogView],
    ) -> Result<Self, StoreError> {
        let initialize = async {
            let (tables, refused): (Vec<_>, Vec<_>) = tables
                .iter()
                .cloned()
                .partition(|table| validate_identifier(&table.table).is_ok());
            validate_scoped_types(&tables, views)?;
            let mut unreadable = refused
                .into_iter()
                .map(|table| table.type_name)
                .collect::<BTreeSet<_>>();
            let mut refusal = None;
            let (client, transport_policy) = connect_client(connection_url).await?;
            let mut relations = BTreeMap::new();
            let mut type_hints = BTreeMap::new();
            for table in &tables {
                if relations.contains_key(&table.type_name) {
                    continue;
                }
                let found = async {
                    let (relation, discovered) =
                        discover_named_relation(&client, &table.schema, &table.table).await?;
                    let hints = discover_schema_type_hints(&client, &relation).await?;
                    Ok((relation, discovered, hints))
                };
                let Some((relation, mut discovered, hints)) = readable(found.await, &mut refusal)?
                else {
                    unreadable.insert(table.type_name.clone());
                    continue;
                };
                discovered.name.clone_from(&table.type_name);
                type_hints.insert(discovered.name.clone(), hints);
                if relations
                    .insert(discovered.name.clone(), (relation, discovered))
                    .is_some()
                {
                    return Err(StoreError::InvalidSchema);
                }
            }
            for view in views {
                let found = discover_sql_view(&client, &view.schema, &view.view).await;
                let Some((relation, mut discovered)) = readable(found, &mut refusal)? else {
                    unreadable.insert(view.type_name.clone());
                    continue;
                };
                discovered.name.clone_from(&view.type_name);
                if relations
                    .insert(discovered.name.clone(), (relation, discovered))
                    .is_some()
                {
                    return Err(StoreError::InvalidSchema);
                }
            }
            if relations.is_empty() {
                return Err(refusal.unwrap_or(StoreError::TypeNotFound));
            }
            Ok(Self {
                connection_url: Arc::new(Zeroizing::new(connection_url.to_owned())),
                transport_policy,
                relations,
                type_hints,
                unreadable,
            })
        };
        tokio::time::timeout(INITIALIZE_TIMEOUT, initialize)
            .await
            .map_err(|_| StoreError::Unavailable)?
    }

    /// Logical names of the asked relations it does not serve: a missing table, one the role may
    /// not read, or one whose key or geometry column has an unusable name or type.
    #[must_use]
    pub const fn unreadable(&self) -> &BTreeSet<String> {
        &self.unreadable
    }
}

async fn discover_named_relation(
    client: &Client,
    schema: &str,
    table: &str,
) -> Result<(Relation, FeatureType), StoreError> {
    validate_identifier(schema)?;
    validate_identifier(table)?;
    let rows = client
        .query(
            "SELECT a.attname, t.typname FROM pg_catalog.pg_namespace n JOIN pg_catalog.pg_class c ON c.relnamespace = n.oid JOIN pg_catalog.pg_index i ON i.indrelid = c.oid AND i.indisprimary JOIN LATERAL unnest(i.indkey) WITH ORDINALITY AS k(attnum, ordinal) ON k.ordinal <= i.indnkeyatts JOIN pg_catalog.pg_attribute a ON a.attrelid = c.oid AND a.attnum = k.attnum JOIN pg_catalog.pg_type t ON t.oid = a.atttypid WHERE n.nspname = $1 AND c.relname = $2 AND c.relkind IN ('r','p') ORDER BY k.ordinal",
            &[&schema, &table],
        )
        .await
        .map_err(|error| read_error(&error))?;
    if rows.is_empty() {
        let view = keyless_relation(client, schema, table).await?;
        return discover_sql_view(client, schema, &view).await;
    }
    let keys = rows
        .iter()
        .map(|row| row.try_get::<_, String>(0).map_err(|_| StoreError::Backend))
        .collect::<Result<Vec<_>, _>>()?;
    let mut relation = Relation::with_primary_key(schema, table, &keys)?;
    for row in &rows {
        let name: String = row.try_get(0).map_err(|_| StoreError::Backend)?;
        let raw_type: String = row.try_get(1).map_err(|_| StoreError::Backend)?;
        // Only fixed built-in casts enter SQL. In particular, numeric identity must
        // never pass through float8 and UUID comparison must preserve its native type.
        let cast = match raw_type.as_str() {
            "uuid" => Some("uuid"),
            "numeric" => Some("numeric"),
            "bool" => Some("boolean"),
            "date" => Some("date"),
            "timestamp" => Some("timestamp"),
            "timestamptz" => Some("timestamptz"),
            _ => None,
        };
        if let Some(cast) = cast {
            relation.key_casts.insert(name, cast);
        }
    }
    let discovered = discover_schema(client, &relation).await?;
    Ok((relation, discovered))
}

/// A table without a primary key, or a database view, read as `GeoServer` does: without edits.
///
/// Rows of a table are identified by their place in it, which costs a map no spatial index and is
/// the same on every server. It changes when the row is updated or the table is rewritten.
/// shortcut: views and foreign tables have no such place, so their rows are numbered, which reads
/// all of them for every request; a SQL view with a key column avoids that.
async fn keyless_relation(
    client: &Client,
    schema: &str,
    table: &str,
) -> Result<SqlView, StoreError> {
    let relation = client
        .query_opt(
            "SELECT c.relkind IN ('r','p','m'), c.relkind = 'p' OR c.relhassubclass FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace WHERE n.nspname = $1 AND c.relname = $2 AND c.relkind IN ('r','p','m','v','f') AND has_table_privilege(c.oid, 'SELECT')",
            &[&schema, &table],
        )
        .await
        .map_err(|error| read_error(&error))?
        .ok_or(StoreError::TypeNotFound)?;
    let stored: bool = relation.try_get(0).map_err(|_| StoreError::Backend)?;
    let divided: bool = relation.try_get(1).map_err(|_| StoreError::Backend)?;
    let geometry = client
        .query_opt(
            "SELECT name, type, srid FROM (SELECT f_geometry_column::text AS name, type::text, srid FROM public.geometry_columns WHERE f_table_schema = $1 AND f_table_name = $2 UNION ALL SELECT f_geography_column::text, type::text, srid FROM public.geography_columns WHERE f_table_schema = $1 AND f_table_name = $2) spatial ORDER BY lower(name) = 'boundedby', name COLLATE \"C\" LIMIT 1",
            &[&schema, &table],
        )
        .await
        .map_err(|error| read_error(&error))?
        .map(|row| {
            Ok(SqlViewGeometry {
                name: row.try_get(0)?,
                geometry_type: row.try_get(1)?,
                srid: u32::try_from(row.try_get::<_, i32>(2)?)
                    .ok()
                    .filter(|srid| *srid > 0),
            })
        })
        .transpose()
        .map_err(|_: tokio_postgres::Error| StoreError::Backend)?;
    let place = "(ctid::text::point)[0]::int8 * 65536 + (ctid::text::point)[1]::int8";
    let id = match (stored, divided) {
        (false, _) => String::new(),
        (true, false) => format!(", {place} AS {}", quote(VIEW_ROW_ID)),
        // Each partition counts its own places.
        (true, true) => format!(
            ", tableoid::int8 || '_' || ({place}) AS {}",
            quote(VIEW_ROW_ID)
        ),
    };
    Ok(SqlView {
        name: table.to_owned(),
        sql: format!("SELECT *{id} FROM {}.{}", quote(schema), quote(table)),
        escape_sql: false,
        key_column: stored.then(|| VIEW_ROW_ID.to_owned()),
        geometry,
        parameters: Vec::new(),
    })
}

/// The columns of a SQL view, from its result description with the default parameters. Columns of
/// types the store does not map are left out; geometry type and SRID come from the definition,
/// else from the first row.
async fn discover_sql_view(
    client: &Client,
    schema: &str,
    view: &SqlView,
) -> Result<(Relation, FeatureType), StoreError> {
    let relation = Relation::sql_view(schema, view.clone())?;
    let source = relation.source(&BTreeMap::new())?;
    let statement = client
        .prepare(&format!("SELECT * FROM {source} LIMIT 0"))
        .await
        .map_err(|error| view_error(&error))?;
    let mut attributes = Vec::new();
    for column in statement.columns() {
        if column.name() == VIEW_ROW_ID {
            continue;
        }
        if validate_column(column.name()).is_err() {
            continue;
        }
        let data_type = match column.type_().name() {
            "bool" => DataType::Boolean,
            "int2" | "int4" => DataType::Int32,
            "int8" => DataType::Int64,
            "float4" | "float8" => DataType::Float64,
            "numeric" => DataType::Decimal,
            "date" => DataType::Date,
            "timestamp" | "timestamptz" => DataType::DateTime,
            "bytea" => DataType::Binary,
            "varchar" | "bpchar" | "text" | "name" | "uuid" => DataType::String,
            "geometry" => DataType::Geometry,
            "geography" => DataType::Geography,
            _ => continue,
        };
        attributes.push(AttributeDescriptor {
            name: column.name().to_owned(),
            data_type,
            nullable: true,
            write_mode: AttributeWriteMode::GeneratedAlways,
        });
    }
    if view.key_column.as_ref().is_some_and(|key| {
        key != VIEW_ROW_ID && !attributes.iter().any(|attribute| attribute.name == *key)
    }) {
        return Err(StoreError::InvalidSchema);
    }
    let spatial = |attribute: &&AttributeDescriptor| {
        matches!(
            attribute.data_type,
            DataType::Geometry | DataType::Geography
        )
    };
    let geometry_attribute = view
        .geometry
        .as_ref()
        .and_then(|geometry| {
            attributes
                .iter()
                .filter(spatial)
                .find(|attribute| attribute.name == geometry.name)
        })
        .or_else(|| attributes.iter().find(spatial))
        .map(|attribute| attribute.name.clone());
    let declared = view
        .geometry
        .as_ref()
        .filter(|geometry| Some(&geometry.name) == geometry_attribute.as_ref())
        .and_then(|geometry| geometry.srid);
    let crs = match (&geometry_attribute, declared) {
        (_, Some(srid)) => Some(CrsId::Epsg(srid)),
        (Some(name), None) => client
            .query_opt(
                &format!(
                    "SELECT ST_SRID({}::geometry) FROM {source} WHERE {} IS NOT NULL LIMIT 1",
                    quote(name),
                    quote(name)
                ),
                &[],
            )
            .await
            .map_err(|error| view_error(&error))?
            .and_then(|row| row.try_get::<_, i32>(0).ok())
            .and_then(|srid| u32::try_from(srid).ok())
            .filter(|srid| *srid > 0)
            .map(CrsId::Epsg),
        (None, None) => None,
    };
    let schema = FeatureType {
        name: view.name.clone(),
        attributes,
        geometry_attribute,
        crs,
    };
    schema.validate()?;
    Ok((relation, schema))
}

/// What a SQL view returns, for an editor to check it before saving: its columns (name and
/// `PostgreSQL` type) and its first rows as text (geometries as WKT, cut to 200 characters).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SqlViewPreview {
    pub columns: Vec<(String, String)>,
    pub rows: Vec<Vec<Option<String>>>,
}

/// Runs a SQL view with its default parameters and returns its columns and first `limit` rows.
///
/// # Errors
///
/// Returns a message for an unsafe definition, a missing parameter default or the database's
/// own error (its message only, never connection details).
pub async fn preview_sql_view(
    connection_url: &str,
    schema: &str,
    view: &SqlView,
    limit: usize,
) -> Result<SqlViewPreview, String> {
    let relation = Relation::sql_view(schema, view.clone())
        .map_err(|_| "the view name, key column or SQL is not accepted".to_owned())?;
    let source = relation
        .source(&BTreeMap::new())
        .map_err(|_| "a parameter used by the SQL has no default value".to_owned())?;
    let (client, _) = connect_client(connection_url)
        .await
        .map_err(|_| "the database could not be reached".to_owned())?;
    let database_error = |error: tokio_postgres::Error| {
        error.as_db_error().map_or_else(
            || "the query failed".to_owned(),
            |error| error.message().to_owned(),
        )
    };
    let statement = client
        .prepare(&format!("SELECT * FROM {source} LIMIT 0"))
        .await
        .map_err(database_error)?;
    let columns = statement
        .columns()
        .iter()
        .filter(|column| column.name() != VIEW_ROW_ID)
        .map(|column| (column.name().to_owned(), column.type_().name().to_owned()))
        .collect::<Vec<_>>();
    if columns.is_empty() {
        return Ok(SqlViewPreview {
            columns,
            rows: Vec::new(),
        });
    }
    let selections = columns
        .iter()
        .map(|(name, kind)| match kind.as_str() {
            "geometry" | "geography" => {
                format!("left(ST_AsText({}::geometry), 200)", quote_identifier(name))
            }
            _ => format!("left({}::text, 200)", quote_identifier(name)),
        })
        .collect::<Vec<_>>();
    let rows = client
        .query(
            &format!(
                "SELECT {} FROM {source} LIMIT {}",
                selections.join(", "),
                limit.clamp(1, 100)
            ),
            &[],
        )
        .await
        .map_err(database_error)?
        .iter()
        .map(|row| {
            (0..columns.len())
                .map(|index| row.try_get::<_, Option<String>>(index).ok().flatten())
                .collect()
        })
        .collect();
    Ok(SqlViewPreview { columns, rows })
}

/// A quoted identifier for any column name a view returns.
fn quote_identifier(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

async fn connect_client(
    connection_url: &str,
) -> Result<(Arc<Client>, TransportPolicy), StoreError> {
    let (client, transport_policy) = tastegeo_postgis_transport::connect(connection_url)
        .await
        .map_err(connect_error)?;
    client
        .batch_execute(&format!("SET statement_timeout = {STATEMENT_TIMEOUT_MS}"))
        .await
        .map_err(|error| read_error(&error))?;
    Ok((Arc::new(client), transport_policy))
}

/// The columns of a table. One whose name or type the services cannot carry is left out, as in a
/// SQL view; the key and geometry columns are required.
#[allow(clippy::too_many_lines)]
async fn discover_schema(client: &Client, relation: &Relation) -> Result<FeatureType, StoreError> {
    let rows = client
        .query(
            "SELECT column_name, data_type, udt_name, is_nullable, column_default, is_identity, identity_generation, is_generated FROM information_schema.columns WHERE table_schema = $1 AND table_name = $2 ORDER BY ordinal_position",
            &[&relation.schema, &relation.table],
        )
        .await
        .map_err(|error| read_error(&error))?;
    if rows.is_empty() {
        return Err(StoreError::TypeNotFound);
    }
    let geometry_rows = client
        .query(
            "SELECT spatial_column, srid, is_geography FROM (SELECT f_geometry_column AS spatial_column, srid, false AS is_geography FROM public.geometry_columns WHERE f_table_schema = $1 AND f_table_name = $2 UNION ALL SELECT f_geography_column AS spatial_column, srid, true AS is_geography FROM public.geography_columns WHERE f_table_schema = $1 AND f_table_name = $2) spatial_columns ORDER BY is_geography, spatial_column",
            &[&relation.schema, &relation.table],
        )
        .await
        .map_err(|error| read_error(&error))?;
    let mut spatial_columns = BTreeMap::new();
    for row in geometry_rows {
        let name = row
            .try_get::<_, String>(0)
            .map_err(|_| StoreError::Backend)?;
        validate_column(&name)?;
        let srid = row.try_get::<_, i32>(1).map_err(|_| StoreError::Backend)?;
        let crs = u32::try_from(srid)
            .ok()
            .filter(|srid| *srid > 0)
            .map(CrsId::Epsg);
        let geography = row.try_get::<_, bool>(2).map_err(|_| StoreError::Backend)?;
        if spatial_columns.insert(name, (crs, geography)).is_some() {
            return Err(StoreError::InvalidSchema);
        }
    }
    let geometry_attribute = spatial_columns
        .keys()
        .find(|name| !name.eq_ignore_ascii_case("boundedBy"))
        .or_else(|| spatial_columns.keys().next())
        .cloned();
    let crs = geometry_attribute
        .as_ref()
        .and_then(|name| spatial_columns.get(name))
        .and_then(|(crs, _)| *crs);
    if spatial_columns
        .values()
        .any(|(candidate, _)| *candidate != crs)
    {
        return Err(StoreError::InvalidSchema);
    }
    let mut attributes = Vec::with_capacity(rows.len());
    for row in rows {
        let name: String = row.try_get(0).map_err(|_| StoreError::Backend)?;
        if validate_column(&name).is_err() {
            continue;
        }
        let data_type: String = row.try_get(1).map_err(|_| StoreError::Backend)?;
        let udt_name: String = row.try_get(2).map_err(|_| StoreError::Backend)?;
        let nullable: String = row.try_get(3).map_err(|_| StoreError::Backend)?;
        let column_default: Option<String> = row.try_get(4).map_err(|_| StoreError::Backend)?;
        let is_identity: String = row.try_get(5).map_err(|_| StoreError::Backend)?;
        let identity_generation: Option<String> =
            row.try_get(6).map_err(|_| StoreError::Backend)?;
        let is_generated: String = row.try_get(7).map_err(|_| StoreError::Backend)?;
        let spatial = spatial_columns.get(&name);
        let data_type = if spatial.is_some_and(|(_, geography)| *geography) {
            DataType::Geography
        } else {
            let Ok(known) = postgres_type(&data_type, &udt_name, spatial.is_some()) else {
                continue;
            };
            known
        };
        attributes.push(AttributeDescriptor {
            name,
            data_type,
            nullable: nullable == "YES",
            write_mode: if is_generated != "NEVER"
                || (is_identity == "YES" && identity_generation.as_deref() == Some("ALWAYS"))
            {
                AttributeWriteMode::GeneratedAlways
            } else if column_default.is_some() || is_identity == "YES" {
                AttributeWriteMode::Defaulted
            } else {
                AttributeWriteMode::Required
            },
        });
    }
    if relation
        .key_columns
        .iter()
        .any(|key| !attributes.iter().any(|attribute| attribute.name == *key))
    {
        return Err(StoreError::InvalidSchema);
    }
    let schema = FeatureType {
        name: relation.table.clone(),
        attributes,
        geometry_attribute,
        crs,
    };
    schema.validate()?;
    Ok(schema)
}

async fn discover_schema_type_hints(
    client: &Client,
    relation: &Relation,
) -> Result<SchemaTypeHints, StoreError> {
    let rows = client
        .query(
            "SELECT spatial_column, spatial_type FROM (SELECT f_geometry_column AS spatial_column, type AS spatial_type FROM public.geometry_columns WHERE f_table_schema = $1 AND f_table_name = $2 UNION ALL SELECT f_geography_column AS spatial_column, type AS spatial_type FROM public.geography_columns WHERE f_table_schema = $1 AND f_table_name = $2) spatial_columns ORDER BY spatial_column",
            &[&relation.schema, &relation.table],
        )
        .await
        .map_err(|error| read_error(&error))?;
    let mut hints = SchemaTypeHints::new();
    for row in rows {
        let name = row
            .try_get::<_, String>(0)
            .map_err(|_| StoreError::Backend)?;
        validate_column(&name)?;
        let geometry_type = row
            .try_get::<_, String>(1)
            .map_err(|_| StoreError::Backend)?;
        if let Some(hint) = postgis_geometry_type_hint(&geometry_type)
            && hints.insert(name, hint).is_some()
        {
            return Err(StoreError::InvalidSchema);
        }
    }
    Ok(hints)
}

fn postgis_geometry_type_hint(value: &str) -> Option<SchemaTypeHint> {
    match value.to_ascii_uppercase().as_str() {
        "POINT" => Some(SchemaTypeHint::Point),
        "MULTIPOINT" => Some(SchemaTypeHint::MultiPoint),
        "LINESTRING" | "CIRCULARSTRING" | "COMPOUNDCURVE" | "CURVE" => Some(SchemaTypeHint::Curve),
        "MULTILINESTRING" | "MULTICURVE" => Some(SchemaTypeHint::MultiCurve),
        "POLYGON" | "CURVEPOLYGON" | "SURFACE" => Some(SchemaTypeHint::Surface),
        "MULTIPOLYGON" | "MULTISURFACE" => Some(SchemaTypeHint::MultiSurface),
        _ => None,
    }
}

fn postgres_type(data_type: &str, udt_name: &str, geometry: bool) -> Result<DataType, StoreError> {
    if geometry {
        return Ok(DataType::Geometry);
    }
    match (data_type, udt_name) {
        ("boolean", _) => Ok(DataType::Boolean),
        ("smallint" | "integer", _) => Ok(DataType::Int32),
        ("bigint", _) => Ok(DataType::Int64),
        ("real" | "double precision", _) => Ok(DataType::Float64),
        ("numeric" | "decimal", _) => Ok(DataType::Decimal),
        ("date", _) => Ok(DataType::Date),
        ("timestamp without time zone" | "timestamp with time zone", _) => Ok(DataType::DateTime),
        ("bytea", _) => Ok(DataType::Binary),
        ("character varying" | "character" | "text" | "name" | "uuid", _) => Ok(DataType::String),
        _ => Err(StoreError::InvalidSchema),
    }
}

pub struct QueryPlan {
    sql: String,
    parameters: Vec<SqlParameter>,
    projected: Vec<AttributeDescriptor>,
}

#[derive(Debug, Clone)]
struct JoinProjection {
    source: JoinSource,
    id_column_alias: String,
    attributes: Vec<(AttributeDescriptor, String)>,
}

/// Parameterized native join plan with deterministic tuple projection metadata.
pub struct JoinQueryPlan {
    sql: String,
    parameters: Vec<SqlParameter>,
    projections: Vec<JoinProjection>,
}

impl JoinQueryPlan {
    #[must_use]
    pub fn sql(&self) -> &str {
        &self.sql
    }

    #[must_use]
    pub fn parameter_count(&self) -> usize {
        self.parameters.len()
    }
}

/// Plans a bounded property-to-property join across one validated `PostGIS` catalog.
///
/// Runtime paging values are bound parameters and every relation, alias and column identifier
/// originates from validated catalog metadata.
///
/// # Errors
/// Rejects unknown relations, disconnected products, incompatible predicates, unsupported
/// temporal relations, schema mismatches and paging outside `PostgreSQL` integer bounds.
#[allow(
    clippy::too_many_lines,
    reason = "selection, relation, predicate, sort and paging clauses remain together for SQL security review"
)]
pub fn plan_join_query(
    relations: &BTreeMap<String, (Relation, FeatureType)>,
    query: &JoinQuery,
) -> Result<JoinQueryPlan, StoreError> {
    let schemas = query
        .sources
        .iter()
        .map(|source| {
            relations
                .get(&source.type_name)
                .map(|(_, schema)| schema.clone())
                .ok_or(StoreError::TypeNotFound)
        })
        .collect::<Result<Vec<_>, _>>()?;
    query.validate(&schemas)?;
    query.negotiate(&Capabilities::new([
        Capability::Projection,
        Capability::Sort,
        Capability::Paging,
        Capability::Streaming,
        Capability::StandardJoins,
        Capability::SpatialJoins,
        Capability::TemporalJoins,
    ]))?;

    let mut selections = Vec::new();
    let mut projections = Vec::with_capacity(query.sources.len());
    let mut from = Vec::with_capacity(query.sources.len());
    for (source_index, source) in query.sources.iter().enumerate() {
        let (relation, schema) = relations
            .get(&source.type_name)
            .ok_or(StoreError::TypeNotFound)?;
        relation.require_table()?;
        let alias = quote(&source.alias);
        from.push(format!("{} AS {alias}", relation.qualified()));
        let id_column_alias = format!("__j{source_index}_id");
        selections.push(format!(
            "{} AS {}",
            relation.feature_id_sql(Some(&source.alias)),
            quote(&id_column_alias)
        ));
        let projected = match &source.properties {
            Some(properties) => properties
                .iter()
                .map(|property| {
                    schema
                        .attributes
                        .iter()
                        .find(|attribute| attribute.name == *property)
                        .cloned()
                        .ok_or(StoreError::InvalidQuery)
                })
                .collect::<Result<Vec<_>, _>>()?,
            None => schema.attributes.clone(),
        };
        let mut attributes = Vec::with_capacity(projected.len());
        for (attribute_index, attribute) in projected.into_iter().enumerate() {
            let column_alias = format!("__j{source_index}_a{attribute_index}");
            selections.push(join_selection_sql(&alias, &attribute, &column_alias));
            attributes.push((attribute, column_alias));
        }
        projections.push(JoinProjection {
            source: source.clone(),
            id_column_alias,
            attributes,
        });
    }

    let mut plan = JoinQueryPlan {
        sql: format!(
            "SELECT {} FROM {}",
            selections.join(", "),
            from.join(" CROSS JOIN ")
        ),
        parameters: Vec::new(),
        projections,
    };
    plan.sql.push_str(" WHERE ");
    let predicate_sql = join_predicate_sql(
        &query.predicate,
        &query.sources,
        relations,
        &mut plan.parameters,
    )?;
    plan.sql.push_str(&predicate_sql);
    if !query.sort.is_empty() {
        plan.sql.push_str(" ORDER BY ");
        plan.sql.push_str(
            &query
                .sort
                .iter()
                .map(|sort| {
                    Ok(format!(
                        "{} {}",
                        join_property_sql(&sort.property, &query.sources, relations, true)?,
                        match sort.direction {
                            SortDirection::Ascending => "ASC",
                            SortDirection::Descending => "DESC",
                        }
                    ))
                })
                .collect::<Result<Vec<_>, StoreError>>()?
                .join(", "),
        );
    }
    if let Some(limit) = query.limit {
        push_parameter(
            &mut plan.parameters,
            SqlParameter::Int64(i64::try_from(limit).map_err(|_| StoreError::InvalidQuery)?),
        );
        write_placeholder_clause(&mut plan.sql, " LIMIT ", plan.parameters.len());
    }
    if query.offset > 0 {
        push_parameter(
            &mut plan.parameters,
            SqlParameter::Int64(i64::try_from(query.offset).map_err(|_| StoreError::InvalidQuery)?),
        );
        write_placeholder_clause(&mut plan.sql, " OFFSET ", plan.parameters.len());
    }
    Ok(plan)
}

fn join_selection_sql(alias: &str, attribute: &AttributeDescriptor, output: &str) -> String {
    let property = format!("{alias}.{}", quote(&attribute.name));
    let expression = match attribute.data_type {
        DataType::Geometry => format!("ST_AsEWKB({property})"),
        DataType::Geography => format!("ST_AsEWKB({property}::geometry)"),
        DataType::Int32 => format!("{property}::int4"),
        DataType::Float64 => format!("{property}::float8"),
        DataType::String | DataType::Decimal | DataType::Date => format!("{property}::text"),
        DataType::DateTime => format!("{property}::timestamptz::text"),
        _ => property,
    };
    format!("{expression} AS {}", quote(output))
}

fn join_predicate_sql(
    predicate: &JoinPredicate,
    sources: &[JoinSource],
    relations: &BTreeMap<String, (Relation, FeatureType)>,
    parameters: &mut Vec<SqlParameter>,
) -> Result<String, StoreError> {
    match predicate {
        JoinPredicate::Compare {
            left,
            operator,
            right,
        } => Ok(format!(
            "{} {} {}",
            join_property_sql(left, sources, relations, true)?,
            comparison_sql(*operator),
            join_property_sql(right, sources, relations, true)?
        )),
        JoinPredicate::CompareLiteral {
            property,
            operator,
            literal,
        } => {
            let source = sources
                .iter()
                .find(|source| source.alias == property.source)
                .ok_or(StoreError::InvalidQuery)?;
            let (_, schema) = relations
                .get(&source.type_name)
                .ok_or(StoreError::TypeNotFound)?;
            let data_type = property_data_type(&property.property, schema)?;
            parameters.push(if data_type == DataType::Decimal {
                numeric_key_parameter(literal)?
            } else {
                typed_literal_parameter(literal, data_type)?
            });
            Ok(format!(
                "{} {} ${}{}",
                join_property_sql(property, sources, relations, true)?,
                comparison_sql(*operator),
                parameters.len(),
                temporal_parameter_cast(data_type)
            ))
        }
        JoinPredicate::Spatial {
            left,
            relation,
            right,
        } => Ok(format!(
            "{}({}, {})",
            spatial_sql(*relation),
            join_property_sql(left, sources, relations, false)?,
            join_property_sql(right, sources, relations, false)?
        )),
        JoinPredicate::SpatialLiteral {
            property,
            relation,
            geometry,
            crs,
        } => join_spatial_literal_sql(
            property,
            *relation,
            geometry,
            *crs,
            (sources, relations),
            parameters,
        ),
        JoinPredicate::Temporal {
            left,
            relation,
            right,
        } => Ok(format!(
            "{} {} {}",
            join_property_sql(left, sources, relations, true)?,
            match relation {
                TemporalRelation::Before => "<",
                TemporalRelation::After => ">",
                TemporalRelation::Equals => "=",
                TemporalRelation::During
                | TemporalRelation::Contains
                | TemporalRelation::Overlaps => return Err(StoreError::InvalidQuery),
            },
            join_property_sql(right, sources, relations, true)?
        )),
        JoinPredicate::And(children) | JoinPredicate::Or(children) => {
            let separator = if matches!(predicate, JoinPredicate::And(_)) {
                " AND "
            } else {
                " OR "
            };
            Ok(format!(
                "({})",
                children
                    .iter()
                    .map(|child| join_predicate_sql(child, sources, relations, parameters))
                    .collect::<Result<Vec<_>, _>>()?
                    .join(separator)
            ))
        }
        JoinPredicate::Not(child) => Ok(format!(
            "NOT ({})",
            join_predicate_sql(child, sources, relations, parameters)?
        )),
    }
}

fn join_spatial_literal_sql(
    property: &JoinProperty,
    relation: SpatialRelation,
    geometry: &tastegeo_geometry::Geometry,
    crs: CrsId,
    scope: (&[JoinSource], &BTreeMap<String, (Relation, FeatureType)>),
    parameters: &mut Vec<SqlParameter>,
) -> Result<String, StoreError> {
    let (sources, relations) = scope;
    let CrsId::Epsg(srid) = crs else {
        return Err(StoreError::InvalidQuery);
    };
    let source = sources
        .iter()
        .find(|source| source.alias == property.source)
        .ok_or(StoreError::InvalidQuery)?;
    let (_, schema) = relations
        .get(&source.type_name)
        .ok_or(StoreError::TypeNotFound)?;
    let geography = property_data_type(&property.property, schema)? == DataType::Geography;
    if geography && srid != 4326 {
        return Err(StoreError::InvalidQuery);
    }
    let bytes = tastegeo_geometry::to_wkb_structural(
        geometry,
        tastegeo_geometry::WkbOptions::default(),
        GeometryLimits::default(),
    )
    .map_err(|_| StoreError::InvalidQuery)?;
    parameters.push(SqlParameter::Binary(bytes));
    let geometry_parameter = parameters.len();
    parameters.push(SqlParameter::Int32(
        i32::try_from(srid).map_err(|_| StoreError::InvalidQuery)?,
    ));
    let srid_parameter = parameters.len();
    let literal = valid_spatial_literal_sql(geometry_parameter, srid_parameter, geography);
    Ok(format!(
        "{}({}, {literal})",
        spatial_sql(relation),
        join_property_sql(property, sources, relations, false)?,
    ))
}

fn join_property_sql(
    property: &JoinProperty,
    sources: &[JoinSource],
    relations: &BTreeMap<String, (Relation, FeatureType)>,
    comparable: bool,
) -> Result<String, StoreError> {
    let source = sources
        .iter()
        .find(|source| source.alias == property.source)
        .ok_or(StoreError::InvalidQuery)?;
    let (_, schema) = relations
        .get(&source.type_name)
        .ok_or(StoreError::TypeNotFound)?;
    let data_type = property_data_type(&property.property, schema)?;
    let property = format!("{}.{}", quote(&source.alias), quote(&property.property));
    Ok(if comparable {
        match data_type {
            DataType::Int32 => format!("{property}::int8"),
            DataType::Float64 => format!("{property}::float8"),
            DataType::String => format!("{property}::text"),
            DataType::Date => format!("{property}::date"),
            DataType::DateTime => format!("{property}::timestamptz"),
            _ => property,
        }
    } else {
        property
    })
}

/// Parameterized `PostGIS` mutation statement. Identifiers are validated catalog
/// metadata; all runtime values remain bind parameters.
pub struct MutationPlan {
    sql: String,
    parameters: Vec<SqlParameter>,
}

impl MutationPlan {
    #[must_use]
    pub fn sql(&self) -> &str {
        &self.sql
    }

    #[must_use]
    pub fn parameter_count(&self) -> usize {
        self.parameters.len()
    }
}

/// Plans one bounded, filtered update without embedding runtime values in SQL.
///
/// # Errors
/// Rejects schema/query mismatches, unfiltered or paged mutation queries, primary
/// key changes, empty updates, invalid values, and unsupported CRS metadata.
pub fn plan_update(
    relation: &Relation,
    schema: &FeatureType,
    query: &Query,
    values: &BTreeMap<String, Value>,
) -> Result<MutationPlan, StoreError> {
    relation.require_table()?;
    validate_mutation_query(schema, query)?;
    if values.is_empty()
        || relation
            .key_columns
            .iter()
            .any(|key| values.contains_key(key))
    {
        return Err(StoreError::InvalidQuery);
    }
    let mut parameters = Vec::new();
    let mut assignments = Vec::with_capacity(values.len());
    for (name, value) in values {
        let data_type = property_data_type(name, schema)?;
        assignments.push(format!(
            "{} = {}",
            quote(name),
            mutation_value_sql(value, data_type, schema.crs, &mut parameters)?
        ));
    }
    let predicate = query.predicate.as_ref().ok_or(StoreError::InvalidQuery)?;
    let condition = predicate_sql(predicate, schema, relation, &mut parameters)?;
    Ok(MutationPlan {
        sql: format!(
            "UPDATE {} SET {} WHERE {}",
            relation.qualified(),
            assignments.join(", "),
            condition
        ),
        parameters,
    })
}

/// Plans one parameterized insert and returns the native primary key as text.
///
/// # Errors
/// Rejects missing required values, explicit generated values, unknown properties,
/// invalid geometry/temporal values, and schemas without a discoverable key.
pub fn plan_insert(
    relation: &Relation,
    schema: &FeatureType,
    feature: &Feature,
) -> Result<MutationPlan, StoreError> {
    relation.require_table()?;
    let mut materialized = None;
    let id_descriptor = schema
        .attributes
        .iter()
        .find(|descriptor| descriptor.name == relation.id_column);
    let feature = if relation.key_columns.len() == 1
        && !feature.values.contains_key(&relation.id_column)
        && id_descriptor.is_some_and(|descriptor| {
            descriptor.data_type == DataType::String
                && descriptor.write_mode == AttributeWriteMode::Required
        }) {
        let mut with_native_id = feature.clone();
        let native_id = feature
            .id
            .strip_prefix(&format!("{}.", schema.name))
            .unwrap_or(&feature.id)
            .to_owned();
        with_native_id
            .values
            .insert(relation.id_column.clone(), Value::String(native_id));
        materialized.insert(with_native_id)
    } else {
        feature
    };
    feature.validate_insert(schema, GeometryLimits::default())?;
    if relation.key_columns.len() > 1
        && relation.key_columns.iter().any(|column| {
            matches!(feature.values.get(column), Some(Value::String(value)) if value.contains('.'))
        })
    {
        return Err(StoreError::InvalidFeature);
    }
    let mut parameters = Vec::new();
    let mut columns = Vec::new();
    let mut values = Vec::new();
    for descriptor in &schema.attributes {
        if let Some(value) = feature.values.get(&descriptor.name) {
            columns.push(quote(&descriptor.name));
            let value_sql =
                mutation_value_sql(value, descriptor.data_type, schema.crs, &mut parameters)?;
            // String-like native keys (notably UUID) must bind as text before
            // conversion; asking tokio-postgres to bind a String as UUID fails.
            values.push(if descriptor.data_type == DataType::String {
                relation.key_casts.get(&descriptor.name).map_or_else(
                    || value_sql.clone(),
                    |cast| format!("({value_sql}::text)::{cast}"),
                )
            } else {
                value_sql
            });
        }
    }
    let returning = relation.feature_id_sql(None);
    let sql = if columns.is_empty() {
        format!(
            "INSERT INTO {} DEFAULT VALUES RETURNING {returning}",
            relation.qualified()
        )
    } else {
        format!(
            "INSERT INTO {} ({}) VALUES ({}) RETURNING {returning}",
            relation.qualified(),
            columns.join(", "),
            values.join(", ")
        )
    };
    Ok(MutationPlan { sql, parameters })
}

/// Plans one bounded, filtered delete without embedding runtime values in SQL.
///
/// # Errors
/// Rejects schema/query mismatches and unfiltered or paged mutation queries.
pub fn plan_delete(
    relation: &Relation,
    schema: &FeatureType,
    query: &Query,
) -> Result<MutationPlan, StoreError> {
    relation.require_table()?;
    validate_mutation_query(schema, query)?;
    let mut parameters = Vec::new();
    let predicate = query.predicate.as_ref().ok_or(StoreError::InvalidQuery)?;
    let condition = predicate_sql(predicate, schema, relation, &mut parameters)?;
    Ok(MutationPlan {
        sql: format!("DELETE FROM {} WHERE {}", relation.qualified(), condition),
        parameters,
    })
}

fn validate_mutation_query(schema: &FeatureType, query: &Query) -> Result<(), StoreError> {
    query.validate(schema)?;
    if query.properties.is_some()
        || query.bbox.is_some()
        || !query.sort.is_empty()
        || query.offset != 0
        || query.limit.is_some()
        || query.predicate.is_none()
    {
        Err(StoreError::InvalidQuery)
    } else {
        Ok(())
    }
}

fn mutation_value_sql(
    value: &Value,
    data_type: DataType,
    crs: Option<CrsId>,
    parameters: &mut Vec<SqlParameter>,
) -> Result<String, StoreError> {
    if matches!(value, Value::Null) {
        return Ok("NULL".to_owned());
    }
    let sql = match (value, data_type) {
        (Value::Boolean(value), DataType::Boolean) => {
            parameters.push(SqlParameter::Boolean(*value));
            format!("${}", parameters.len())
        }
        (Value::Int32(value), DataType::Int32) => {
            parameters.push(SqlParameter::Int32(*value));
            format!("${}", parameters.len())
        }
        (Value::Int64(value), DataType::Int64) => {
            parameters.push(SqlParameter::Int64(*value));
            format!("${}", parameters.len())
        }
        (Value::Float64(value), DataType::Float64) if value.is_finite() => {
            parameters.push(SqlParameter::Float64(*value));
            format!("${}", parameters.len())
        }
        (Value::Decimal(value), DataType::Decimal) => {
            parameters.push(SqlParameter::String(value.to_string()));
            format!("${}::text::numeric", parameters.len())
        }
        (Value::String(value), DataType::String) => {
            parameters.push(SqlParameter::String(value.clone()));
            format!("${}::text", parameters.len())
        }
        (Value::Date(value), DataType::Date) => {
            if !tastegeo_datastore_api::is_valid_date_literal(value) {
                return Err(StoreError::InvalidFeature);
            }
            parameters.push(SqlParameter::String(value.clone()));
            format!("${}::text::date", parameters.len())
        }
        (Value::DateTime(value), DataType::DateTime) => {
            if !tastegeo_datastore_api::is_valid_datetime_literal(value) {
                return Err(StoreError::InvalidFeature);
            }
            parameters.push(SqlParameter::String(value.clone()));
            format!("${}::text::timestamptz", parameters.len())
        }
        (Value::Binary(value), DataType::Binary) => {
            parameters.push(SqlParameter::Binary(value.clone()));
            format!("${}::bytea", parameters.len())
        }
        (Value::Geometry(value), DataType::Geometry | DataType::Geography) => {
            let CrsId::Epsg(srid) = crs.ok_or(StoreError::InvalidSchema)? else {
                return Err(StoreError::InvalidSchema);
            };
            if data_type == DataType::Geography && srid != 4326 {
                return Err(StoreError::InvalidSchema);
            }
            let bytes = tastegeo_geometry::to_wkb(
                value,
                tastegeo_geometry::WkbOptions::default(),
                GeometryLimits::default(),
            )
            .map_err(|_| StoreError::InvalidFeature)?;
            parameters.push(SqlParameter::Binary(bytes));
            let geometry = parameters.len();
            parameters.push(SqlParameter::Int32(
                i32::try_from(srid).map_err(|_| StoreError::InvalidSchema)?,
            ));
            let srid = parameters.len();
            format!(
                "ST_SetSRID(ST_GeomFromWKB(${geometry}), ${srid}){}",
                if data_type == DataType::Geography {
                    "::geography"
                } else {
                    ""
                }
            )
        }
        _ => return Err(StoreError::InvalidFeature),
    };
    Ok(sql)
}

impl QueryPlan {
    #[must_use]
    pub fn sql(&self) -> &str {
        &self.sql
    }

    #[must_use]
    pub fn parameter_count(&self) -> usize {
        self.parameters.len()
    }
}

enum SqlParameter {
    Boolean(bool),
    Int64(i64),
    Float64(f64),
    String(String),
    Binary(Vec<u8>),
    Int32(i32),
}

impl SqlParameter {
    fn as_sql(&self) -> &(dyn ToSql + Sync) {
        match self {
            Self::Boolean(value) => value,
            Self::Int64(value) => value,
            Self::Float64(value) => value,
            Self::String(value) => value,
            Self::Binary(value) => value,
            Self::Int32(value) => value,
        }
    }
}

/// Builds a SQL statement whose runtime values are represented only by bind parameters.
///
/// # Errors
///
/// Returns a stable schema, query, capability, or limit error.
pub fn plan_query(
    relation: &Relation,
    schema: &FeatureType,
    query: &Query,
) -> Result<QueryPlan, StoreError> {
    plan_query_with_view_parameters(relation, schema, query, &BTreeMap::new())
}

/// [`plan_query`] for a request carrying `VIEWPARAMS` (used by SQL view relations).
///
/// # Errors
/// As [`plan_query`], and an invalid-query error when a view parameter is missing or invalid.
#[allow(
    clippy::too_many_lines,
    reason = "the planner keeps SQL clause order and parameter numbering visible for security review"
)]
pub fn plan_query_with_view_parameters(
    relation: &Relation,
    schema: &FeatureType,
    query: &Query,
    view_parameters: &BTreeMap<String, String>,
) -> Result<QueryPlan, StoreError> {
    query.validate(schema)?;
    query.negotiate(&PostgisStore::capability_set())?;
    let projected = match &query.properties {
        Some(properties) => properties
            .iter()
            .map(|name| {
                schema
                    .attributes
                    .iter()
                    .find(|attribute| attribute.name == *name)
                    .cloned()
                    .ok_or(StoreError::InvalidQuery)
            })
            .collect::<Result<Vec<_>, _>>()?,
        None => schema.attributes.clone(),
    };
    let mut selections = vec![format!(
        "{} AS \"__feature_id\"",
        relation.feature_id_sql(None)
    )];
    for attribute in &projected {
        selections.push(match attribute.data_type {
            DataType::Geometry => format!(
                "ST_AsEWKB({}) AS {}",
                quote(&attribute.name),
                quote(&attribute.name)
            ),
            DataType::Geography => format!(
                "ST_AsEWKB({}::geometry) AS {}",
                quote(&attribute.name),
                quote(&attribute.name)
            ),
            DataType::Int32 => format!(
                "{}::int4 AS {}",
                quote(&attribute.name),
                quote(&attribute.name)
            ),
            DataType::Float64 => format!(
                "{}::float8 AS {}",
                quote(&attribute.name),
                quote(&attribute.name)
            ),
            DataType::String | DataType::Decimal | DataType::Date => format!(
                "{}::text AS {}",
                quote(&attribute.name),
                quote(&attribute.name)
            ),
            DataType::DateTime => format!(
                "{}::timestamptz::text AS {}",
                quote(&attribute.name),
                quote(&attribute.name)
            ),
            _ => quote(&attribute.name),
        });
    }
    let mut plan = QueryPlan {
        sql: format!(
            "SELECT {} FROM {}",
            selections.join(", "),
            relation.source(view_parameters)?
        ),
        parameters: Vec::new(),
        projected,
    };
    let mut conditions = Vec::new();
    if let Some(predicate) = &query.predicate {
        conditions.push(predicate_sql(
            predicate,
            schema,
            relation,
            &mut plan.parameters,
        )?);
    }
    if let Some((envelope, crs)) = query.bbox {
        let geometry = schema
            .geometry_attribute
            .as_deref()
            .ok_or(StoreError::InvalidQuery)?;
        conditions.push(bbox_sql(
            geometry,
            envelope,
            crs,
            property_data_type(geometry, schema)? == DataType::Geography,
            &mut plan.parameters,
        )?);
    }
    if !conditions.is_empty() {
        plan.sql.push_str(" WHERE ");
        plan.sql.push_str(&conditions.join(" AND "));
    }
    if !query.sort.is_empty() {
        plan.sql.push_str(" ORDER BY ");
        plan.sql.push_str(
            &query
                .sort
                .iter()
                .map(|sort| {
                    format!(
                        "{} {}",
                        quote(&sort.property),
                        match sort.direction {
                            SortDirection::Ascending => "ASC",
                            SortDirection::Descending => "DESC",
                        }
                    )
                })
                .collect::<Vec<_>>()
                .join(", "),
        );
    }
    if let Some(limit) = query.limit {
        push_parameter(
            &mut plan.parameters,
            SqlParameter::Int64(i64::try_from(limit).map_err(|_| StoreError::InvalidQuery)?),
        );
        write_placeholder_clause(&mut plan.sql, " LIMIT ", plan.parameters.len());
    }
    if query.offset > 0 {
        push_parameter(
            &mut plan.parameters,
            SqlParameter::Int64(i64::try_from(query.offset).map_err(|_| StoreError::InvalidQuery)?),
        );
        write_placeholder_clause(&mut plan.sql, " OFFSET ", plan.parameters.len());
    }
    Ok(plan)
}

fn write_placeholder_clause(sql: &mut String, clause: &str, index: usize) {
    sql.push_str(clause);
    sql.push('$');
    sql.push_str(&index.to_string());
}

#[allow(clippy::too_many_lines)]
fn predicate_sql(
    predicate: &Predicate,
    schema: &FeatureType,
    relation: &Relation,
    parameters: &mut Vec<SqlParameter>,
) -> Result<String, StoreError> {
    match predicate {
        Predicate::ResourceId(resource_id) => {
            let id_columns = &relation.key_columns;
            let components: Vec<_> = if id_columns.len() == 1 {
                vec![resource_id.as_str()]
            } else {
                resource_id.split('.').collect()
            };
            if components.len() != id_columns.len() {
                return Err(StoreError::InvalidQuery);
            }
            let mut conditions = Vec::with_capacity(id_columns.len());
            for (column, component) in id_columns.iter().zip(components) {
                if id_columns.len() > 1
                    && let Some(cast) = relation.key_casts.get(column)
                {
                    parameters.push(SqlParameter::String(component.to_owned()));
                    conditions.push(format!(
                        "{} = ${}::text::{cast}",
                        quote(column),
                        parameters.len()
                    ));
                    continue;
                }
                let (parameter, cast) = if id_columns.len() > 1 {
                    match property_data_type(column, schema)? {
                        DataType::Int32 | DataType::Int64 => (
                            SqlParameter::Int64(
                                component.parse().map_err(|_| StoreError::InvalidQuery)?,
                            ),
                            "::int8",
                        ),
                        _ => (SqlParameter::String(component.to_owned()), "::text"),
                    }
                } else {
                    (SqlParameter::String(component.to_owned()), "::text")
                };
                parameters.push(parameter);
                conditions.push(format!("{}{cast} = ${}", quote(column), parameters.len()));
            }
            Ok(if conditions.len() == 1 {
                conditions.remove(0)
            } else {
                format!("({})", conditions.join(" AND "))
            })
        }
        Predicate::Compare {
            property,
            operator,
            literal,
        } => {
            let exact_numeric = property_data_type(property, schema)? == DataType::Decimal
                || relation
                    .key_casts
                    .get(property)
                    .is_some_and(|cast| *cast == "numeric");
            parameters.push(if exact_numeric {
                numeric_key_parameter(literal)?
            } else {
                typed_literal_parameter(literal, property_data_type(property, schema)?)?
            });
            let data_type = schema
                .attributes
                .iter()
                .find(|attribute| attribute.name == *property)
                .map(|attribute| attribute.data_type)
                .ok_or(StoreError::InvalidQuery)?;
            let property = if exact_numeric {
                quote(property)
            } else {
                match data_type {
                    DataType::Int32 => format!("{}::int8", quote(property)),
                    DataType::Float64 => format!("{}::float8", quote(property)),
                    DataType::String => format!("{}::text", quote(property)),
                    DataType::Date => format!("{}::date", quote(property)),
                    DataType::DateTime => format!("{}::timestamptz", quote(property)),
                    _ => quote(property),
                }
            };
            let parameter_cast = if exact_numeric {
                "::text::numeric"
            } else {
                temporal_parameter_cast(data_type)
            };
            Ok(format!(
                "{} {} ${}{}",
                property,
                comparison_sql(*operator),
                parameters.len(),
                parameter_cast
            ))
        }
        Predicate::ArithmeticCompare {
            property,
            arithmetic,
            operand,
            comparison,
            target,
        } => {
            if property_data_type(property, schema)? == DataType::Decimal
                || relation
                    .key_casts
                    .get(property)
                    .is_some_and(|cast| *cast == "numeric")
            {
                parameters.push(numeric_key_parameter(operand)?);
                let operand = parameters.len();
                parameters.push(numeric_key_parameter(target)?);
                let target = parameters.len();
                return Ok(format!(
                    "({} {} ${operand}::text::numeric) {} ${target}::text::numeric",
                    quote(property),
                    arithmetic_sql(*arithmetic),
                    comparison_sql(*comparison)
                ));
            }
            let operand = arithmetic_parameter_sql(operand, parameters)?;
            let target = arithmetic_parameter_sql(target, parameters)?;
            Ok(format!(
                "({} {} {operand}) {} {target}",
                quote(property),
                arithmetic_sql(*arithmetic),
                comparison_sql(*comparison)
            ))
        }
        Predicate::FunctionCompare {
            property,
            function,
            comparison,
            literal,
        } => {
            if property_data_type(property, schema)? != DataType::String {
                return Err(StoreError::InvalidQuery);
            }
            let valid_literal = match function {
                tastegeo_datastore_api::StringFunction::LowerCase
                | tastegeo_datastore_api::StringFunction::UpperCase => {
                    matches!(literal, Literal::String(_))
                }
                tastegeo_datastore_api::StringFunction::Length => {
                    matches!(literal, Literal::Int64(_))
                }
            };
            if !valid_literal {
                return Err(StoreError::InvalidQuery);
            }
            parameters.push(literal_parameter(literal));
            let parameter = parameters.len();
            Ok(format!(
                "{}({}) {} ${parameter}{}",
                string_function_sql(*function),
                quote(property),
                comparison_sql(*comparison),
                if matches!(function, tastegeo_datastore_api::StringFunction::Length) {
                    "::int8"
                } else {
                    "::text"
                }
            ))
        }
        Predicate::Bbox {
            property,
            envelope,
            crs,
        } => bbox_sql(
            property,
            *envelope,
            *crs,
            property_data_type(property, schema)? == DataType::Geography,
            parameters,
        ),
        Predicate::Spatial {
            property,
            relation,
            geometry,
            crs,
        } => {
            let CrsId::Epsg(srid) = crs else {
                return Err(StoreError::InvalidQuery);
            };
            let bytes = tastegeo_geometry::to_wkb_structural(
                geometry,
                tastegeo_geometry::WkbOptions::default(),
                GeometryLimits::default(),
            )
            .map_err(|_| StoreError::InvalidQuery)?;
            parameters.push(SqlParameter::Binary(bytes));
            let geometry_parameter = parameters.len();
            parameters.push(SqlParameter::Int32(
                i32::try_from(*srid).map_err(|_| StoreError::InvalidQuery)?,
            ));
            let srid_parameter = parameters.len();
            let geography = property_data_type(property, schema)? == DataType::Geography;
            if geography && *srid != 4326 {
                return Err(StoreError::InvalidQuery);
            }
            let literal = valid_spatial_literal_sql(geometry_parameter, srid_parameter, geography);
            Ok(format!(
                "{}({}, {literal})",
                spatial_sql(*relation),
                quote(property),
            ))
        }
        Predicate::Distance {
            property,
            within,
            geometry,
            crs,
            distance,
            unit,
        } => {
            let CrsId::Epsg(srid) = crs else {
                return Err(StoreError::InvalidQuery);
            };
            let data_type = property_data_type(property, schema)?;
            let ground = tastegeo_datastore_api::ground_distance(*distance, *unit, *crs, data_type);
            let threshold = match ground {
                Some(metres) => metres,
                None => tastegeo_datastore_api::distance_in_native_units(
                    *distance, *unit, *crs, data_type,
                )?,
            };
            let bytes = tastegeo_geometry::to_wkb_structural(
                geometry,
                tastegeo_geometry::WkbOptions::default(),
                GeometryLimits::default(),
            )
            .map_err(|_| StoreError::InvalidQuery)?;
            parameters.push(SqlParameter::Binary(bytes));
            let geometry_parameter = parameters.len();
            parameters.push(SqlParameter::Int32(
                i32::try_from(*srid).map_err(|_| StoreError::InvalidQuery)?,
            ));
            let srid_parameter = parameters.len();
            parameters.push(SqlParameter::Float64(threshold));
            let distance_parameter = parameters.len();
            if ground.is_some() {
                let literal = valid_spatial_literal_sql(geometry_parameter, srid_parameter, true);
                let near = format!(
                    "ST_DWithin({}::geography, {literal}, ${distance_parameter})",
                    quote(property)
                );
                // The index knows degrees, so it narrows the rows before they are measured.
                return Ok(match ground_envelope(geometry, threshold) {
                    _ if !within => format!("NOT {near}"),
                    Some(envelope) => format!(
                        "({} AND {near})",
                        bbox_sql(property, envelope, *crs, false, parameters)?
                    ),
                    None => near,
                });
            }
            let geography = data_type == DataType::Geography;
            if geography && *srid != 4326 {
                return Err(StoreError::InvalidQuery);
            }
            let literal = valid_spatial_literal_sql(geometry_parameter, srid_parameter, geography);
            Ok(format!(
                "{}ST_DWithin({}, {literal}, ${distance_parameter})",
                if *within { "" } else { "NOT " },
                quote(property),
            ))
        }
        Predicate::Between {
            property,
            lower,
            upper,
        } => {
            let data_type = property_data_type(property, schema)?;
            let exact_numeric = data_type == DataType::Decimal
                || relation
                    .key_casts
                    .get(property)
                    .is_some_and(|cast| *cast == "numeric");
            let property = if exact_numeric {
                quote(property)
            } else {
                comparable_property(property, schema)?
            };
            parameters.push(if exact_numeric {
                numeric_key_parameter(lower)?
            } else {
                typed_literal_parameter(lower, data_type)?
            });
            let lower = parameters.len();
            parameters.push(if exact_numeric {
                numeric_key_parameter(upper)?
            } else {
                typed_literal_parameter(upper, data_type)?
            });
            let upper = parameters.len();
            let cast = if exact_numeric {
                "::text::numeric"
            } else {
                temporal_parameter_cast(data_type)
            };
            Ok(format!(
                "{property} BETWEEN ${lower}{cast} AND ${upper}{cast}"
            ))
        }
        Predicate::Like {
            property,
            pattern,
            case_sensitive,
        } => {
            parameters.push(SqlParameter::String(pattern.clone()));
            Ok(format!(
                "{} {} ${}",
                like_property(property, schema)?,
                if *case_sensitive { "LIKE" } else { "ILIKE" },
                parameters.len()
            ))
        }
        Predicate::IsNull { property } => Ok(format!("{} IS NULL", quote(property))),
        Predicate::And(children) | Predicate::Or(children) => {
            let separator = if matches!(predicate, Predicate::And(_)) {
                " AND "
            } else {
                " OR "
            };
            let children = children
                .iter()
                .map(|child| predicate_sql(child, schema, relation, parameters))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(format!("({})", children.join(separator)))
        }
        Predicate::Not(child) => Ok(format!(
            "({}) IS NOT TRUE",
            predicate_sql(child, schema, relation, parameters)?
        )),
        Predicate::Expression(expression) => {
            expression_sql::expression_sql(expression, schema, parameters)
        }
        Predicate::Include => Ok("TRUE".to_owned()),
        Predicate::Exclude => Ok("FALSE".to_owned()),
    }
}

const fn arithmetic_sql(value: tastegeo_datastore_api::Arithmetic) -> &'static str {
    match value {
        tastegeo_datastore_api::Arithmetic::Add => "+",
        tastegeo_datastore_api::Arithmetic::Subtract => "-",
        tastegeo_datastore_api::Arithmetic::Multiply => "*",
        tastegeo_datastore_api::Arithmetic::Divide => "/",
    }
}

const fn string_function_sql(value: tastegeo_datastore_api::StringFunction) -> &'static str {
    match value {
        tastegeo_datastore_api::StringFunction::LowerCase => "lower",
        tastegeo_datastore_api::StringFunction::UpperCase => "upper",
        tastegeo_datastore_api::StringFunction::Length => "char_length",
    }
}

const fn spatial_sql(value: SpatialRelation) -> &'static str {
    match value {
        SpatialRelation::Intersects => "ST_Intersects",
        SpatialRelation::Disjoint => "ST_Disjoint",
        SpatialRelation::Within => "ST_Within",
        SpatialRelation::Contains => "ST_Contains",
        SpatialRelation::Touches => "ST_Touches",
        SpatialRelation::Crosses => "ST_Crosses",
        SpatialRelation::Overlaps => "ST_Overlaps",
        SpatialRelation::Equals => "ST_Equals",
    }
}

fn valid_spatial_literal_sql(
    geometry_parameter: usize,
    srid_parameter: usize,
    geography: bool,
) -> String {
    format!(
        "ST_MakeValid(ST_SetSRID(ST_GeomFromWKB(${geometry_parameter}), ${srid_parameter})){}",
        if geography { "::geography" } else { "" }
    )
}

const fn comparison_sql(value: Comparison) -> &'static str {
    match value {
        Comparison::Equal => "=",
        // An absent value differs from every literal, as in GeoServer.
        Comparison::NotEqual => "IS DISTINCT FROM",
        Comparison::Less => "<",
        Comparison::LessOrEqual => "<=",
        Comparison::Greater => ">",
        Comparison::GreaterOrEqual => ">=",
    }
}

fn comparable_property(property: &str, schema: &FeatureType) -> Result<String, StoreError> {
    let data_type = property_data_type(property, schema)?;
    Ok(match data_type {
        DataType::Int32 => format!("{}::int8", quote(property)),
        DataType::Float64 => format!("{}::float8", quote(property)),
        DataType::String => format!("{}::text", quote(property)),
        DataType::Date => format!("{}::date", quote(property)),
        DataType::DateTime => format!("{}::timestamptz", quote(property)),
        _ => quote(property),
    })
}

fn like_property(property: &str, schema: &FeatureType) -> Result<String, StoreError> {
    property_data_type(property, schema)?;
    Ok(format!("{}::text", quote(property)))
}

fn property_data_type(property: &str, schema: &FeatureType) -> Result<DataType, StoreError> {
    schema
        .attributes
        .iter()
        .find(|attribute| attribute.name == property)
        .map(|attribute| attribute.data_type)
        .ok_or(StoreError::InvalidQuery)
}

const fn temporal_parameter_cast(data_type: DataType) -> &'static str {
    match data_type {
        DataType::Decimal => "::text::numeric",
        DataType::Date => "::text::date",
        DataType::DateTime => "::text::timestamptz",
        _ => "",
    }
}

fn numeric_key_parameter(literal: &Literal) -> Result<SqlParameter, StoreError> {
    match literal {
        Literal::Decimal(value) => Ok(SqlParameter::String(value.to_string())),
        Literal::Int64(value) => Ok(SqlParameter::String(value.to_string())),
        Literal::Float64(value) if value.is_finite() => Ok(SqlParameter::String(value.to_string())),
        _ => Err(StoreError::InvalidQuery),
    }
}

fn arithmetic_parameter_sql(
    literal: &Literal,
    parameters: &mut Vec<SqlParameter>,
) -> Result<String, StoreError> {
    let (parameter, cast) = match literal {
        Literal::Int64(value) => match i32::try_from(*value) {
            Ok(value) => (SqlParameter::Int32(value), "::int4"),
            Err(_) => (SqlParameter::Int64(*value), "::int8"),
        },
        Literal::Float64(value) if value.is_finite() => (SqlParameter::Float64(*value), "::float8"),
        Literal::Decimal(value) => (SqlParameter::String(value.to_string()), "::text::numeric"),
        _ => return Err(StoreError::InvalidQuery),
    };
    parameters.push(parameter);
    Ok(format!("${}{cast}", parameters.len()))
}

fn literal_parameter(literal: &Literal) -> SqlParameter {
    match literal {
        Literal::Boolean(value) => SqlParameter::Boolean(*value),
        Literal::Int64(value) => SqlParameter::Int64(*value),
        Literal::Float64(value) => SqlParameter::Float64(*value),
        Literal::Decimal(value) => SqlParameter::String(value.to_string()),
        Literal::String(value) => SqlParameter::String(value.clone()),
    }
}

fn typed_literal_parameter(
    literal: &Literal,
    data_type: DataType,
) -> Result<SqlParameter, StoreError> {
    if let (DataType::DateTime, Literal::String(value)) = (data_type, literal) {
        Ok(SqlParameter::String(datetime_comparison_literal(value)?))
    } else if let (DataType::Float64, Literal::Decimal(value)) = (data_type, literal) {
        Ok(SqlParameter::Float64(
            value.to_f64().ok_or(StoreError::InvalidQuery)?,
        ))
    } else if let (DataType::Float64, Literal::Int64(value)) = (data_type, literal) {
        // PostgreSQL reads a bound value as the column's type.
        #[allow(clippy::cast_precision_loss)]
        Ok(SqlParameter::Float64(*value as f64))
    } else {
        Ok(literal_parameter(literal))
    }
}

// Read comparison values must use the same UTC interpretation as the
// in-memory evaluator; a PostgreSQL session timezone must not change the row.
fn datetime_comparison_literal(value: &str) -> Result<String, StoreError> {
    if value.len() == 10 && tastegeo_datastore_api::is_valid_date_literal(value) {
        return Ok(format!("{value}T00:00:00Z"));
    }
    if !tastegeo_datastore_api::is_valid_datetime_literal(value) {
        return Err(StoreError::InvalidQuery);
    }
    let (index, separator) = value
        .char_indices()
        .find(|(_, c)| matches!(c, 'T' | 't') || c.is_whitespace())
        .ok_or(StoreError::InvalidQuery)?;
    let time = &value[index + separator.len_utf8()..];
    if time.ends_with(['Z', 'z']) || time.contains(['+', '-']) {
        Ok(value.to_owned())
    } else {
        Ok(format!("{}T{time}Z", &value[..index]))
    }
}

/// The degrees that reach a distance in metres around a geometry, or `None` where they pass a
/// pole or the date line.
fn ground_envelope(
    geometry: &tastegeo_geometry::Geometry,
    metres: f64,
) -> Option<tastegeo_geometry::Envelope> {
    let extent = geometry.envelope()?;
    // A degree of latitude is 110,574 m at least, so these margins are never short.
    let north = metres / 110_000.0;
    let furthest = extent.min_y.abs().max(extent.max_y.abs()) + north;
    if furthest >= 89.0 {
        return None;
    }
    let east = metres / (110_000.0 * furthest.to_radians().cos());
    let envelope = tastegeo_geometry::Envelope::new(
        extent.min_x - east,
        extent.min_y - north,
        extent.max_x + east,
        extent.max_y + north,
    );
    (envelope.min_x > -180.0 && envelope.max_x < 180.0).then_some(envelope)
}

fn bbox_sql(
    property: &str,
    envelope: tastegeo_geometry::Envelope,
    crs: CrsId,
    geography: bool,
    parameters: &mut Vec<SqlParameter>,
) -> Result<String, StoreError> {
    let CrsId::Epsg(srid) = crs else {
        return Err(StoreError::InvalidQuery);
    };
    if geography && srid != 4326 {
        return Err(StoreError::InvalidQuery);
    }
    let start = parameters.len() + 1;
    parameters.extend([
        SqlParameter::Float64(envelope.min_x),
        SqlParameter::Float64(envelope.min_y),
        SqlParameter::Float64(envelope.max_x),
        SqlParameter::Float64(envelope.max_y),
        SqlParameter::Int32(i32::try_from(srid).map_err(|_| StoreError::InvalidQuery)?),
    ]);
    Ok(format!(
        "{} && ST_MakeEnvelope(${start}, ${}, ${}, ${}, ${}){}",
        quote(property),
        start + 1,
        start + 2,
        start + 3,
        start + 4,
        if geography { "::geography" } else { "" }
    ))
}

fn push_parameter(parameters: &mut Vec<SqlParameter>, parameter: SqlParameter) {
    parameters.push(parameter);
}

impl PostgisStore {
    fn capability_set() -> Capabilities {
        Capabilities::new([
            Capability::SchemaDiscovery,
            Capability::Projection,
            Capability::Filter,
            Capability::Bbox,
            Capability::Sort,
            Capability::Paging,
            Capability::Streaming,
            Capability::Cancellation,
            Capability::Transactions,
            Capability::Insert,
            Capability::Update,
            Capability::Delete,
        ])
    }
}

#[async_trait]
impl VectorStore for PostgisStore {
    fn identifier_attributes(&self, type_name: &str) -> Vec<String> {
        if type_name == self.schema.name {
            self.relation.key_columns.clone()
        } else {
            Vec::new()
        }
    }

    fn feature_ids_are_native(&self, type_name: &str) -> bool {
        type_name == self.schema.name
    }

    fn capabilities(&self) -> Capabilities {
        Self::capability_set()
    }

    async fn feature_types(&self, context: &QueryContext) -> Result<Vec<FeatureType>, StoreError> {
        check_cancelled(context)?;
        Ok(vec![self.schema.clone()])
    }

    async fn schema(
        &self,
        context: &QueryContext,
        type_name: &str,
    ) -> Result<FeatureType, StoreError> {
        check_cancelled(context)?;
        if type_name == self.schema.name {
            Ok(self.schema.clone())
        } else {
            Err(StoreError::TypeNotFound)
        }
    }

    async fn schema_type_hints(
        &self,
        context: &QueryContext,
        type_name: &str,
    ) -> Result<SchemaTypeHints, StoreError> {
        check_cancelled(context)?;
        if type_name != self.schema.name {
            return Err(StoreError::TypeNotFound);
        }
        // The subtype hints belong to the same immutable discovery snapshot as `schema`.
        // A database restart must not leave DescribeFeatureType bound to a dead startup session.
        Ok(self.type_hints.clone())
    }

    async fn query(
        &self,
        context: &QueryContext,
        query: Query,
    ) -> Result<FeatureStream, StoreError> {
        if self.dedicated_read_connections {
            let (client, transport_policy) =
                connect_stream_client(context, self.connection_url.as_str(), self.transport_policy)
                    .await?;
            let rows = execute_query(
                &client,
                transport_policy,
                &self.relation,
                &self.schema,
                context,
                query,
            )
            .await?;
            Ok(client.after_rows(rows))
        } else {
            execute_query(
                &self.client,
                self.transport_policy,
                &self.relation,
                &self.schema,
                context,
                query,
            )
            .await
        }
    }

    async fn metadata_feature_count(
        &self,
        context: &QueryContext,
        query: Query,
    ) -> Result<Option<u64>, StoreError> {
        if self.dedicated_read_connections {
            let (client, transport_policy) =
                connect_stream_client(context, self.connection_url.as_str(), self.transport_policy)
                    .await?;
            let count = execute_count(
                &client,
                transport_policy,
                &self.relation,
                &self.schema,
                context,
                query,
            )
            .await;
            client.after(count)
        } else {
            execute_count(
                &self.client,
                self.transport_policy,
                &self.relation,
                &self.schema,
                context,
                query,
            )
            .await
        }
    }

    async fn native_extent(
        &self,
        context: &QueryContext,
        type_name: &str,
    ) -> Result<Option<tastegeo_geometry::Envelope>, StoreError> {
        if type_name != self.schema.name {
            return Err(StoreError::TypeNotFound);
        }
        let (client, transport_policy) =
            connect_stream_client(context, self.connection_url.as_str(), self.transport_policy)
                .await?;
        let extent = execute_extent(
            &client,
            transport_policy,
            &self.relation,
            &self.schema,
            context,
        )
        .await;
        client.after(extent)
    }

    async fn begin(
        &self,
        context: &QueryContext,
        mode: TransactionMode,
    ) -> Result<Box<dyn Transaction>, StoreError> {
        check_cancelled(context)?;
        let (client, transport_policy) = connect_transaction_client(
            context,
            self.connection_url.as_str(),
            self.transport_policy,
        )
        .await?;
        let begin = match mode {
            TransactionMode::ReadOnly => "BEGIN ISOLATION LEVEL READ COMMITTED READ ONLY",
            TransactionMode::ReadWrite => "BEGIN ISOLATION LEVEL READ COMMITTED READ WRITE",
        };
        tokio::select! {
            biased;
            () = context.cancellation.cancelled() => return Err(StoreError::Cancelled),
            result = tokio::time::timeout(INITIALIZE_TIMEOUT, client.batch_execute(begin)) => {
                result.map_err(|_| StoreError::Unavailable)?.map_err(|error| classify_transaction_error(&error))?;
            }
        }
        if mode == TransactionMode::ReadWrite
            && let Some(expected) = &context.recovery_generation
        {
            edit_receipts::generation(&client, expected).await?;
        }
        Ok(Box::new(PostgisTransaction {
            client,
            transport_policy,
            relation: self.relation.clone(),
            schema: self.schema.clone(),
            writable: mode == TransactionMode::ReadWrite,
            reads: pool::Reads::default(),
        }))
    }
}

#[async_trait]
impl VectorStore for PostgisCatalogStore {
    fn identifier_attributes(&self, type_name: &str) -> Vec<String> {
        self.relations
            .get(type_name)
            .map_or_else(Vec::new, |(relation, _)| relation.key_columns.clone())
    }

    fn feature_ids_are_native(&self, type_name: &str) -> bool {
        self.relations.contains_key(type_name)
    }

    fn capabilities(&self) -> Capabilities {
        let mut capabilities = PostgisStore::capability_set().values().clone();
        capabilities.extend([
            Capability::StandardJoins,
            Capability::SpatialJoins,
            Capability::TemporalJoins,
        ]);
        Capabilities::new(capabilities)
    }

    async fn feature_types(&self, context: &QueryContext) -> Result<Vec<FeatureType>, StoreError> {
        check_cancelled(context)?;
        Ok(self
            .relations
            .values()
            .map(|(_, schema)| schema.clone())
            .collect())
    }

    async fn schema(
        &self,
        context: &QueryContext,
        type_name: &str,
    ) -> Result<FeatureType, StoreError> {
        check_cancelled(context)?;
        self.relations
            .get(type_name)
            .map(|(_, schema)| schema.clone())
            .ok_or(StoreError::TypeNotFound)
    }

    async fn schema_type_hints(
        &self,
        context: &QueryContext,
        type_name: &str,
    ) -> Result<SchemaTypeHints, StoreError> {
        check_cancelled(context)?;
        let (relation, schema) = self
            .relations
            .get(type_name)
            .ok_or(StoreError::TypeNotFound)?;
        if let Some(view) = &relation.view {
            let mut hints = SchemaTypeHints::new();
            if let (Some(geometry), Some(name)) = (&view.geometry, &schema.geometry_attribute)
                && let Some(hint) = postgis_geometry_type_hint(&geometry.geometry_type)
            {
                hints.insert(name.clone(), hint);
            }
            return Ok(hints);
        }
        self.type_hints
            .get(type_name)
            .cloned()
            .ok_or(StoreError::TypeNotFound)
    }

    async fn query(
        &self,
        context: &QueryContext,
        query: Query,
    ) -> Result<FeatureStream, StoreError> {
        let (relation, schema) = self
            .relations
            .get(&query.type_name)
            .ok_or(StoreError::TypeNotFound)?;
        let (client, transport_policy) =
            connect_stream_client(context, self.connection_url.as_str(), self.transport_policy)
                .await?;
        let rows =
            execute_query(&client, transport_policy, relation, schema, context, query).await?;
        Ok(client.after_rows(rows))
    }

    async fn metadata_feature_count(
        &self,
        context: &QueryContext,
        query: Query,
    ) -> Result<Option<u64>, StoreError> {
        let (relation, schema) = self
            .relations
            .get(&query.type_name)
            .ok_or(StoreError::TypeNotFound)?;
        let (client, transport_policy) =
            connect_stream_client(context, self.connection_url.as_str(), self.transport_policy)
                .await?;
        let answer =
            execute_count(&client, transport_policy, relation, schema, context, query).await;
        client.after(answer)
    }

    async fn native_extent(
        &self,
        context: &QueryContext,
        type_name: &str,
    ) -> Result<Option<tastegeo_geometry::Envelope>, StoreError> {
        let (relation, schema) = self
            .relations
            .get(type_name)
            .ok_or(StoreError::TypeNotFound)?;
        let (client, transport_policy) =
            connect_stream_client(context, self.connection_url.as_str(), self.transport_policy)
                .await?;
        let answer = execute_extent(&client, transport_policy, relation, schema, context).await;
        client.after(answer)
    }

    async fn join(
        &self,
        context: &QueryContext,
        query: JoinQuery,
    ) -> Result<JoinStream, StoreError> {
        let (client, transport_policy) =
            connect_stream_client(context, self.connection_url.as_str(), self.transport_policy)
                .await?;
        let rows =
            execute_join_query(&client, transport_policy, &self.relations, context, query).await?;
        Ok(client.after_rows(rows))
    }

    async fn begin(
        &self,
        context: &QueryContext,
        mode: TransactionMode,
    ) -> Result<Box<dyn Transaction>, StoreError> {
        check_cancelled(context)?;
        let (client, transport_policy) = connect_transaction_client(
            context,
            self.connection_url.as_str(),
            self.transport_policy,
        )
        .await?;
        let begin = match mode {
            TransactionMode::ReadOnly => "BEGIN ISOLATION LEVEL READ COMMITTED READ ONLY",
            TransactionMode::ReadWrite => "BEGIN ISOLATION LEVEL READ COMMITTED READ WRITE",
        };
        tokio::select! {
            biased;
            () = context.cancellation.cancelled() => return Err(StoreError::Cancelled),
            result = tokio::time::timeout(INITIALIZE_TIMEOUT, client.batch_execute(begin)) => {
                result.map_err(|_| StoreError::Unavailable)?.map_err(|error| classify_transaction_error(&error))?;
            }
        }
        if mode == TransactionMode::ReadWrite
            && let Some(expected) = &context.recovery_generation
        {
            edit_receipts::generation(&client, expected).await?;
        }
        Ok(Box::new(PostgisCatalogTransaction {
            client,
            transport_policy,
            relations: self.relations.clone(),
            writable: mode == TransactionMode::ReadWrite,
            reads: pool::Reads::default(),
        }))
    }
}

fn check_cancelled(context: &QueryContext) -> Result<(), StoreError> {
    if context.cancellation.is_cancelled() {
        Err(StoreError::Cancelled)
    } else {
        Ok(())
    }
}

async fn connect_transaction_client(
    context: &QueryContext,
    connection_url: &str,
    expected_policy: TransportPolicy,
) -> Result<(pool::PooledClient, TransportPolicy), StoreError> {
    connect_pooled_client(context, connection_url, expected_policy, false)
        .await
        .map_err(|error| match error {
            StoreError::Cancelled | StoreError::Unavailable => error,
            _ => StoreError::TransactionFailed,
        })
}

async fn connect_stream_client(
    context: &QueryContext,
    connection_url: &str,
    expected_policy: TransportPolicy,
) -> Result<(pool::PooledClient, TransportPolicy), StoreError> {
    connect_pooled_client(context, connection_url, expected_policy, true).await
}

async fn connect_pooled_client(
    context: &QueryContext,
    connection_url: &str,
    expected_policy: TransportPolicy,
    bounded: bool,
) -> Result<(pool::PooledClient, TransportPolicy), StoreError> {
    check_cancelled(context)?;
    let connect = async {
        let (client, transport_policy) = tastegeo_postgis_transport::connect(connection_url)
            .await
            .map_err(connect_error)?;
        if transport_policy != expected_policy {
            return Err(StoreError::Backend);
        }
        client
            .batch_execute(&format!("SET statement_timeout = {STATEMENT_TIMEOUT_MS}"))
            .await
            .map_err(|error| read_error(&error))?;
        Ok(client)
    };
    let acquire = pool::PooledClient::acquire(connection_url, bounded, connect);
    tokio::select! {
        biased;
        () = context.cancellation.cancelled() => Err(StoreError::Cancelled),
        result = tokio::time::timeout(INITIALIZE_TIMEOUT, acquire) => Ok((result.map_err(|_| StoreError::Unavailable)??, expected_policy)),
    }
}

#[cfg(test)]
async fn connect_cleartext_test_client(
    connection_url: &str,
) -> Result<(Client, TransportPolicy), StoreError> {
    let (client, transport_policy) = tastegeo_postgis_transport::connect_with_policy(
        connection_url,
        TransportPolicy::ExplicitCleartext,
    )
    .await
    .map_err(|_| StoreError::TransactionFailed)?;
    client
        .batch_execute(&format!("SET statement_timeout = {STATEMENT_TIMEOUT_MS}"))
        .await
        .map_err(|_| StoreError::TransactionFailed)?;
    Ok((client, transport_policy))
}

async fn execute_query(
    client: &Client,
    transport_policy: TransportPolicy,
    relation: &Relation,
    schema: &FeatureType,
    context: &QueryContext,
    query: Query,
) -> Result<FeatureStream, StoreError> {
    check_cancelled(context)?;
    let plan = plan_query_with_view_parameters(relation, schema, &query, &context.view_parameters)?;
    let parameters = plan
        .parameters
        .iter()
        .map(SqlParameter::as_sql)
        .collect::<Vec<_>>();
    let mut pending_cancellation =
        PendingQueryCancellation::new(client.cancel_token(), transport_policy);
    let query_rows = client.query_raw(&plan.sql, parameters);
    tokio::pin!(query_rows);
    let rows = tokio::select! {
        result = &mut query_rows => {
            pending_cancellation.disarm();
            result.map_err(|error| read_error(&error))?
        }
        () = context.cancellation.cancelled() => {
            pending_cancellation.cancel().await;
            if let Ok(rows) = query_rows.await {
                drain_row_stream(rows).await;
            }
            return Err(StoreError::Cancelled);
        }
    };
    Ok(Box::pin(PostgisFeatureStream {
        rows: Some(Box::pin(rows)),
        projected: plan.projected,
        cancellation: context.cancellation.clone(),
        cancel: client.cancel_token(),
        transport_policy,
        remaining: context.max_features,
        terminal: false,
        cancel_future: None,
        pending_error: None,
    }))
}

/// Every predicate is planned in SQL, so the database counts what `execute_query` would stream.
async fn execute_count(
    client: &Client,
    transport_policy: TransportPolicy,
    relation: &Relation,
    schema: &FeatureType,
    context: &QueryContext,
    query: Query,
) -> Result<Option<u64>, StoreError> {
    check_cancelled(context)?;
    let plan = plan_query_with_view_parameters(
        relation,
        schema,
        &Query {
            sort: Vec::new(),
            offset: 0,
            limit: None,
            ..query
        },
        &context.view_parameters,
    )?;
    let sql = format!("SELECT count(*) FROM ({}) AS counted", plan.sql);
    let parameters = plan
        .parameters
        .iter()
        .map(|parameter| parameter.as_sql() as &(dyn ToSql + Sync))
        .collect::<Vec<_>>();
    let row = query_one(client, transport_policy, context, &sql, &parameters).await?;
    let count: i64 = row.try_get(0).map_err(|_| StoreError::Backend)?;
    Ok(Some(u64::try_from(count).map_err(|_| StoreError::Backend)?))
}

async fn execute_extent(
    client: &Client,
    transport_policy: TransportPolicy,
    relation: &Relation,
    schema: &FeatureType,
    context: &QueryContext,
) -> Result<Option<tastegeo_geometry::Envelope>, StoreError> {
    check_cancelled(context)?;
    let geometry = schema
        .geometry_attribute
        .as_deref()
        .ok_or(StoreError::InvalidSchema)?;
    let sql = format!(
        "SELECT ST_XMin(e), ST_YMin(e), ST_XMax(e), ST_YMax(e) \
         FROM (SELECT ST_Extent({}::geometry) AS e FROM {}) AS extent",
        quote(geometry),
        relation.source(&context.view_parameters)?
    );
    let row = query_one(client, transport_policy, context, &sql, &[]).await?;
    let mut values = [0.0_f64; 4];
    for (index, value) in values.iter_mut().enumerate() {
        match row.try_get(index).map_err(|_| StoreError::Backend)? {
            Some(read) => *value = read,
            None => return Ok(None),
        }
    }
    let [min_x, min_y, max_x, max_y] = values;
    Ok(Some(tastegeo_geometry::Envelope::new(
        min_x, min_y, max_x, max_y,
    )))
}

/// Runs a one-row statement that stops when the request is cancelled.
async fn query_one(
    client: &Client,
    transport_policy: TransportPolicy,
    context: &QueryContext,
    sql: &str,
    parameters: &[&(dyn ToSql + Sync)],
) -> Result<tokio_postgres::Row, StoreError> {
    let mut pending_cancellation =
        PendingQueryCancellation::new(client.cancel_token(), transport_policy);
    let answer = client.query_one(sql, parameters);
    tokio::pin!(answer);
    tokio::select! {
        result = &mut answer => {
            pending_cancellation.disarm();
            result.map_err(|error| read_error(&error))
        }
        () = context.cancellation.cancelled() => {
            pending_cancellation.cancel().await;
            let _ = answer.await;
            Err(StoreError::Cancelled)
        }
    }
}

async fn execute_join_query(
    client: &Client,
    transport_policy: TransportPolicy,
    relations: &BTreeMap<String, (Relation, FeatureType)>,
    context: &QueryContext,
    query: JoinQuery,
) -> Result<JoinStream, StoreError> {
    check_cancelled(context)?;
    let plan = plan_join_query(relations, &query)?;
    let parameters = plan
        .parameters
        .iter()
        .map(SqlParameter::as_sql)
        .collect::<Vec<_>>();
    let mut pending_cancellation =
        PendingQueryCancellation::new(client.cancel_token(), transport_policy);
    let query_rows = client.query_raw(&plan.sql, parameters);
    tokio::pin!(query_rows);
    let rows = tokio::select! {
        result = &mut query_rows => {
            pending_cancellation.disarm();
            result.map_err(|error| read_error(&error))?
        }
        () = context.cancellation.cancelled() => {
            pending_cancellation.cancel().await;
            if let Ok(rows) = query_rows.await {
                drain_row_stream(rows).await;
            }
            return Err(StoreError::Cancelled);
        }
    };
    Ok(Box::pin(PostgisJoinStream {
        rows: Some(Box::pin(rows)),
        projections: plan.projections,
        cancellation: context.cancellation.clone(),
        cancel: client.cancel_token(),
        transport_policy,
        remaining: context.max_features,
        terminal: false,
        cancel_future: None,
        pending_error: None,
    }))
}

struct PostgisTransaction {
    client: pool::PooledClient,
    transport_policy: TransportPolicy,
    relation: Relation,
    schema: FeatureType,
    writable: bool,
    reads: pool::Reads,
}

struct PendingQueryCancellation {
    cancel: Option<tokio_postgres::CancelToken>,
    transport_policy: TransportPolicy,
}

async fn drain_row_stream(rows: RowStream) {
    let mut rows = Box::pin(rows);
    while rows.next().await.is_some() {}
}

impl PendingQueryCancellation {
    fn new(cancel: tokio_postgres::CancelToken, transport_policy: TransportPolicy) -> Self {
        Self {
            cancel: Some(cancel),
            transport_policy,
        }
    }

    fn disarm(&mut self) {
        self.cancel = None;
    }

    async fn cancel(&mut self) {
        if let Some(cancel) = self.cancel.take() {
            let _ = tastegeo_postgis_transport::cancel(cancel, self.transport_policy).await;
        }
    }
}

impl Drop for PendingQueryCancellation {
    fn drop(&mut self) {
        let Some(cancel) = self.cancel.take() else {
            return;
        };
        let transport_policy = self.transport_policy;
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            drop(runtime.spawn(async move {
                let _ = tastegeo_postgis_transport::cancel(cancel, transport_policy).await;
            }));
        }
    }
}

#[async_trait]
impl Transaction for PostgisTransaction {
    async fn edit_recovery(
        &mut self,
        command: &tastegeo_datastore_api::EditRecoveryCommand,
    ) -> Result<tastegeo_datastore_api::EditRecoveryState, StoreError> {
        if !self.writable && command.action != "status" {
            return Err(StoreError::TransactionFailed);
        }
        edit_receipts::recovery(&self.client, command).await
    }

    async fn edit_generation(&mut self, expected: &str) -> Result<(), StoreError> {
        edit_receipts::generation(&self.client, expected).await
    }
    async fn edit_receipt(
        &mut self,
        key: &str,
    ) -> Result<Option<tastegeo_datastore_api::EditReceipt>, StoreError> {
        edit_receipts::lookup(&self.client, key).await
    }
    async fn claim_edit(
        &mut self,
        intent: &tastegeo_datastore_api::EditIntent,
    ) -> Result<Option<tastegeo_datastore_api::EditReceipt>, StoreError> {
        if !self.writable {
            return Err(StoreError::TransactionFailed);
        }
        edit_receipts::claim(&self.client, intent).await
    }
    async fn record_edit(
        &mut self,
        intent: &tastegeo_datastore_api::EditIntent,
        result: &str,
    ) -> Result<(), StoreError> {
        if !self.writable {
            return Err(StoreError::TransactionFailed);
        }
        edit_receipts::record(&self.client, intent, result).await
    }

    async fn query(
        &mut self,
        context: &QueryContext,
        query: Query,
    ) -> Result<FeatureStream, StoreError> {
        self.reads.begin();
        let rows = execute_query(
            &self.client,
            self.transport_policy,
            &self.relation,
            &self.schema,
            context,
            query,
        )
        .await?;
        Ok(self.reads.until_end(rows))
    }

    async fn insert(
        &mut self,
        context: &QueryContext,
        type_name: &str,
        features: Vec<Feature>,
    ) -> Result<Vec<String>, StoreError> {
        if !self.writable {
            return Err(StoreError::UnsupportedCapability(Capability::Insert));
        }
        if type_name != self.schema.name || features.is_empty() {
            return Err(StoreError::InvalidFeature);
        }
        let mut identifiers = Vec::with_capacity(features.len());
        for feature in &features {
            let feature = materialize_insert_identity(
                &self.client,
                self.transport_policy,
                context,
                &self.relation,
                &self.schema,
                feature,
            )
            .await?;
            let plan = plan_insert(&self.relation, &self.schema, &feature)?;
            identifiers
                .push(execute_insert(&self.client, self.transport_policy, context, &plan).await?);
        }
        Ok(identifiers)
    }

    async fn update(
        &mut self,
        context: &QueryContext,
        query: Query,
        values: BTreeMap<String, Value>,
    ) -> Result<u64, StoreError> {
        if !self.writable {
            return Err(StoreError::UnsupportedCapability(Capability::Update));
        }
        let plan = plan_update(&self.relation, &self.schema, &query, &values)?;
        execute_mutation(&self.client, self.transport_policy, context, &plan).await
    }

    async fn delete(&mut self, context: &QueryContext, query: Query) -> Result<u64, StoreError> {
        if !self.writable {
            return Err(StoreError::UnsupportedCapability(Capability::Delete));
        }
        let plan = plan_delete(&self.relation, &self.schema, &query)?;
        execute_mutation(&self.client, self.transport_policy, context, &plan).await
    }

    async fn commit(self: Box<Self>) -> Result<(), StoreError> {
        let result = commit_transaction(&self.client).await;
        if self.reads.finished() {
            self.client.after(result)
        } else {
            result
        }
    }

    async fn rollback(self: Box<Self>) -> Result<(), StoreError> {
        self.client
            .batch_execute("ROLLBACK")
            .await
            .map_err(|error| classify_transaction_error(&error))
    }
}

struct PostgisCatalogTransaction {
    client: pool::PooledClient,
    transport_policy: TransportPolicy,
    relations: BTreeMap<String, (Relation, FeatureType)>,
    writable: bool,
    reads: pool::Reads,
}

#[async_trait]
impl Transaction for PostgisCatalogTransaction {
    async fn edit_recovery(
        &mut self,
        command: &tastegeo_datastore_api::EditRecoveryCommand,
    ) -> Result<tastegeo_datastore_api::EditRecoveryState, StoreError> {
        if !self.writable && command.action != "status" {
            return Err(StoreError::TransactionFailed);
        }
        edit_receipts::recovery(&self.client, command).await
    }

    async fn edit_generation(&mut self, expected: &str) -> Result<(), StoreError> {
        edit_receipts::generation(&self.client, expected).await
    }
    async fn edit_receipt(
        &mut self,
        key: &str,
    ) -> Result<Option<tastegeo_datastore_api::EditReceipt>, StoreError> {
        edit_receipts::lookup(&self.client, key).await
    }
    async fn claim_edit(
        &mut self,
        intent: &tastegeo_datastore_api::EditIntent,
    ) -> Result<Option<tastegeo_datastore_api::EditReceipt>, StoreError> {
        if !self.writable {
            return Err(StoreError::TransactionFailed);
        }
        edit_receipts::claim(&self.client, intent).await
    }
    async fn record_edit(
        &mut self,
        intent: &tastegeo_datastore_api::EditIntent,
        result: &str,
    ) -> Result<(), StoreError> {
        if !self.writable {
            return Err(StoreError::TransactionFailed);
        }
        edit_receipts::record(&self.client, intent, result).await
    }

    async fn query(
        &mut self,
        context: &QueryContext,
        query: Query,
    ) -> Result<FeatureStream, StoreError> {
        self.reads.begin();
        let (relation, schema) = self
            .relations
            .get(&query.type_name)
            .ok_or(StoreError::TypeNotFound)?;
        let rows = execute_query(
            &self.client,
            self.transport_policy,
            relation,
            schema,
            context,
            query,
        )
        .await?;
        Ok(self.reads.until_end(rows))
    }

    async fn insert(
        &mut self,
        context: &QueryContext,
        type_name: &str,
        features: Vec<Feature>,
    ) -> Result<Vec<String>, StoreError> {
        if !self.writable {
            return Err(StoreError::UnsupportedCapability(Capability::Insert));
        }
        if features.is_empty() {
            return Err(StoreError::InvalidFeature);
        }
        let (relation, schema) = self
            .relations
            .get(type_name)
            .ok_or(StoreError::TypeNotFound)?;
        let mut identifiers = Vec::with_capacity(features.len());
        for feature in &features {
            let feature = materialize_insert_identity(
                &self.client,
                self.transport_policy,
                context,
                relation,
                schema,
                feature,
            )
            .await?;
            let plan = plan_insert(relation, schema, &feature)?;
            identifiers
                .push(execute_insert(&self.client, self.transport_policy, context, &plan).await?);
        }
        Ok(identifiers)
    }

    async fn update(
        &mut self,
        context: &QueryContext,
        query: Query,
        values: BTreeMap<String, Value>,
    ) -> Result<u64, StoreError> {
        if !self.writable {
            return Err(StoreError::UnsupportedCapability(Capability::Update));
        }
        let (relation, schema) = self
            .relations
            .get(&query.type_name)
            .ok_or(StoreError::TypeNotFound)?;
        let plan = plan_update(relation, schema, &query, &values)?;
        execute_mutation(&self.client, self.transport_policy, context, &plan).await
    }

    async fn delete(&mut self, context: &QueryContext, query: Query) -> Result<u64, StoreError> {
        if !self.writable {
            return Err(StoreError::UnsupportedCapability(Capability::Delete));
        }
        let (relation, schema) = self
            .relations
            .get(&query.type_name)
            .ok_or(StoreError::TypeNotFound)?;
        let plan = plan_delete(relation, schema, &query)?;
        execute_mutation(&self.client, self.transport_policy, context, &plan).await
    }

    async fn commit(self: Box<Self>) -> Result<(), StoreError> {
        let result = commit_transaction(&self.client).await;
        if self.reads.finished() {
            self.client.after(result)
        } else {
            result
        }
    }

    async fn rollback(self: Box<Self>) -> Result<(), StoreError> {
        self.client
            .batch_execute("ROLLBACK")
            .await
            .map_err(|error| classify_transaction_error(&error))
    }
}

/// Resolve OGC insertion identities inside the same writable transaction. A
/// table lock protects max+1 fallback keys against every database writer, not
/// just writers in this process. Defaults/sequences remain database-owned.
async fn materialize_insert_identity(
    client: &Client,
    transport_policy: TransportPolicy,
    context: &QueryContext,
    relation: &Relation,
    schema: &FeatureType,
    feature: &Feature,
) -> Result<Feature, StoreError> {
    if context.insert_identity == InsertIdentity::ProvidedAttributes {
        return Ok(feature.clone());
    }
    relation.require_table()?;
    check_cancelled(context)?;
    let mut materialized = feature.clone();
    for column in &relation.key_columns {
        materialized.values.remove(column);
    }
    // GeoTools builds omitted nullable attributes as NULL. Leaving a column out
    // of INSERT would instead apply its database default (including a default
    // geometry), changing the feature represented by the same OGC request.
    for attribute in &schema.attributes {
        if attribute.nullable
            && attribute.write_mode != AttributeWriteMode::GeneratedAlways
            && !relation.key_columns.contains(&attribute.name)
        {
            materialized
                .values
                .entry(attribute.name.clone())
                .or_insert(Value::Null);
        }
    }
    if context.insert_identity == InsertIdentity::UseExisting {
        let components: Vec<_> = feature.id.split('.').collect();
        // Empty text is a valid SQL key component (GeoTools UseExisting),
        // while typed conversion below still rejects empty numeric keys.
        if components.len() != relation.key_columns.len() {
            return Err(StoreError::InvalidFeature);
        }
        for (column, component) in relation.key_columns.iter().zip(components) {
            let descriptor = schema
                .attributes
                .iter()
                .find(|a| &a.name == column)
                .ok_or(StoreError::InvalidSchema)?;
            materialized.values.insert(
                column.clone(),
                identity_value(component, descriptor.data_type)?,
            );
        }
        return Ok(materialized);
    }
    let manual_keys: Vec<_> = schema
        .attributes
        .iter()
        .filter(|attribute| {
            relation.key_columns.contains(&attribute.name)
                && attribute.write_mode == AttributeWriteMode::Required
        })
        .collect();
    if manual_keys.iter().any(|attribute| {
        matches!(
            attribute.data_type,
            DataType::Int32 | DataType::Int64 | DataType::Decimal | DataType::Float64
        )
    }) {
        identity_database_call(
            client,
            transport_policy,
            context,
            client.batch_execute(&format!(
                "LOCK TABLE {} IN SHARE ROW EXCLUSIVE MODE",
                relation.qualified()
            )),
        )
        .await?;
    }
    for descriptor in manual_keys {
        let value = match descriptor.data_type {
            DataType::String => Value::String(generated_identity::for_column(
                relation.key_casts.get(&descriptor.name).copied(),
            )?),
            kind @ (DataType::Int32 | DataType::Int64 | DataType::Decimal | DataType::Float64) => {
                let sql = format!(
                    "SELECT (COALESCE(MAX({})::numeric, 0) + 1)::text FROM {}",
                    quote(&descriptor.name),
                    relation.qualified()
                );
                let row = identity_database_call(
                    client,
                    transport_policy,
                    context,
                    client.query_one(&sql, &[]),
                )
                .await?;
                let text: String = row.try_get(0).map_err(|_| StoreError::Backend)?;
                identity_value(&text, kind)?
            }
            _ => return Err(StoreError::UnsupportedCapability(Capability::Insert)),
        };
        materialized.values.insert(descriptor.name.clone(), value);
    }
    Ok(materialized)
}

/// An instant as the database writes it (`2020-01-01 09:00:00+09`) in the form every service and
/// export expects (`2020-01-01T00:00:00Z`). What has no such form, like `infinity`, is kept.
fn utc_time(text: String) -> String {
    chrono::DateTime::parse_from_str(&text, "%Y-%m-%d %H:%M:%S%.f%#z").map_or(text, |time| {
        time.to_utc()
            .to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true)
    })
}

fn identity_value(text: &str, data_type: DataType) -> Result<Value, StoreError> {
    match data_type {
        DataType::String => Ok(Value::String(text.to_owned())),
        DataType::Int32 => text
            .parse()
            .map(Value::Int32)
            .map_err(|_| StoreError::InvalidFeature),
        DataType::Int64 => text
            .parse()
            .map(Value::Int64)
            .map_err(|_| StoreError::InvalidFeature),
        DataType::Decimal => text
            .parse()
            .map(Value::Decimal)
            .map_err(|_| StoreError::InvalidFeature),
        DataType::Float64 => text
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .map(Value::Float64)
            .ok_or(StoreError::InvalidFeature),
        DataType::Boolean => match text {
            "true" => Ok(Value::Boolean(true)),
            "false" => Ok(Value::Boolean(false)),
            _ => Err(StoreError::InvalidFeature),
        },
        DataType::Date => Ok(Value::Date(text.to_owned())),
        DataType::DateTime => Ok(Value::DateTime(utc_time(text.to_owned()))),
        _ => Err(StoreError::InvalidFeature),
    }
}

async fn identity_database_call<T, F>(
    client: &Client,
    transport_policy: TransportPolicy,
    context: &QueryContext,
    operation: F,
) -> Result<T, StoreError>
where
    F: Future<Output = Result<T, tokio_postgres::Error>>,
{
    check_cancelled(context)?;
    tokio::pin!(operation);
    tokio::select! {
        result = &mut operation => result.map_err(|error| classify_transaction_error(&error)),
        () = context.cancellation.cancelled() => {
            let _ = tastegeo_postgis_transport::cancel(client.cancel_token(), transport_policy).await;
            let _ = operation.await;
            Err(StoreError::Cancelled)
        }
    }
}

async fn execute_mutation(
    client: &Client,
    transport_policy: TransportPolicy,
    context: &QueryContext,
    plan: &MutationPlan,
) -> Result<u64, StoreError> {
    check_cancelled(context)?;
    let parameters = plan
        .parameters
        .iter()
        .map(SqlParameter::as_sql)
        .collect::<Vec<_>>();
    let execute = client.execute(&plan.sql, &parameters);
    tokio::pin!(execute);
    tokio::select! {
        result = &mut execute => result.map_err(|error| classify_transaction_error(&error)),
        () = context.cancellation.cancelled() => {
            let _ = tastegeo_postgis_transport::cancel(client.cancel_token(), transport_policy).await;
            let _ = execute.await;
            Err(StoreError::Cancelled)
        }
    }
}

async fn execute_insert(
    client: &Client,
    transport_policy: TransportPolicy,
    context: &QueryContext,
    plan: &MutationPlan,
) -> Result<String, StoreError> {
    check_cancelled(context)?;
    let parameters = plan
        .parameters
        .iter()
        .map(SqlParameter::as_sql)
        .collect::<Vec<_>>();
    let query = client.query_one(&plan.sql, &parameters);
    tokio::pin!(query);
    tokio::select! {
        result = &mut query => {
            let row = result.map_err(|error| classify_transaction_error(&error))?;
            if let Ok(id) = row.try_get::<_, String>(0)
                && queryable_native_id(&id)
            {
                Ok(id)
            } else {
                    // A generated key that cannot be represented safely must abort the
                    // database transaction too. Returning a client-side error alone would
                    // leave the inserted row committable if a caller ignored that error.
                    let _ = client.batch_execute("SELECT 1 / 0").await;
                    Err(StoreError::TransactionFailed)
            }
        },
        () = context.cancellation.cancelled() => {
            let _ = tastegeo_postgis_transport::cancel(client.cancel_token(), transport_policy).await;
            let _ = query.await;
            Err(StoreError::Cancelled)
        }
    }
}

// Keep a successful mutation inside the same identifier envelope accepted by
// ResourceId predicates. Defaults and triggers can produce an ID that was not
// present in the input; validating only the supplied feature is insufficient.
fn queryable_native_id(id: &str) -> bool {
    tastegeo_datastore_api::valid_resource_id(id)
}

async fn commit_transaction(client: &Client) -> Result<(), StoreError> {
    // 실패 상태의 COMMIT은 PostgreSQL에서 ROLLBACK으로 끝나도 프로토콜 오류가 없다.
    // 같은 요청 안의 SELECT가 그 상태를 거부하게 하여 실제 커밋 없이 성공을 보고하지 않는다.
    let result = client.batch_execute("SELECT 1; COMMIT").await;
    if result.is_err() {
        // 오류 반환 전에 잔여 row lock을 해제한다. 연결 종료도 마지막 rollback 경계다.
        let _ = client.batch_execute("ROLLBACK").await;
    }
    // A connection lost here leaves open whether the edit was saved: never `Unavailable`, which
    // tells the client to send it again.
    result.map_err(|error| classify_transaction_code(error.code()))
}

/// For statements before the commit: a lost connection rolls them back.
fn classify_transaction_error(error: &tokio_postgres::Error) -> StoreError {
    if tastegeo_postgis_transport::is_outage(error) {
        return StoreError::Unavailable;
    }
    classify_transaction_code(error.code())
}

fn read_error(error: &tokio_postgres::Error) -> StoreError {
    if tastegeo_postgis_transport::is_outage(error) {
        StoreError::Unavailable
    } else {
        StoreError::Backend
    }
}

/// The definition of a SQL view is at fault, unless the connection was lost.
fn view_error(error: &tokio_postgres::Error) -> StoreError {
    match read_error(error) {
        StoreError::Unavailable => StoreError::Unavailable,
        _ => StoreError::InvalidSchema,
    }
}

fn connect_error(error: tastegeo_postgis_transport::TransportError) -> StoreError {
    match error {
        tastegeo_postgis_transport::TransportError::Unavailable => StoreError::Unavailable,
        tastegeo_postgis_transport::TransportError::Refused => StoreError::Backend,
    }
}

fn classify_transaction_code(code: Option<&SqlState>) -> StoreError {
    match code {
        Some(code)
            if code == &SqlState::T_R_SERIALIZATION_FAILURE
                || code == &SqlState::T_R_DEADLOCK_DETECTED =>
        {
            StoreError::TransactionConflict
        }
        _ => StoreError::TransactionFailed,
    }
}

struct PostgisFeatureStream {
    rows: Option<Pin<Box<RowStream>>>,
    projected: Vec<AttributeDescriptor>,
    cancellation: tokio_util::sync::CancellationToken,
    cancel: tokio_postgres::CancelToken,
    transport_policy: TransportPolicy,
    remaining: u64,
    terminal: bool,
    cancel_future: Option<Pin<Box<dyn Future<Output = ()> + Send>>>,
    pending_error: Option<StoreError>,
}

impl Stream for PostgisFeatureStream {
    type Item = Result<Feature, StoreError>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        if self.terminal {
            return Poll::Ready(None);
        }
        if let Some(future) = &mut self.cancel_future {
            match future.as_mut().poll(context) {
                Poll::Ready(()) => {
                    self.cancel_future = None;
                }
                Poll::Pending => return Poll::Pending,
            }
        }
        if self.pending_error.is_some() {
            for _ in 0..64 {
                match self
                    .rows
                    .as_mut()
                    .expect("a live stream retains its rows")
                    .as_mut()
                    .poll_next(context)
                {
                    Poll::Ready(Some(_)) => {}
                    Poll::Ready(None) => {
                        self.terminal = true;
                        return Poll::Ready(self.pending_error.take().map(Err));
                    }
                    Poll::Pending => return Poll::Pending,
                }
            }
            context.waker().wake_by_ref();
            return Poll::Pending;
        }
        if self.cancellation.is_cancelled() {
            let cancel = self.cancel.clone();
            let transport_policy = self.transport_policy;
            self.cancel_future = Some(Box::pin(async move {
                let _ = tastegeo_postgis_transport::cancel(cancel, transport_policy).await;
            }));
            self.pending_error = Some(StoreError::Cancelled);
            context.waker().wake_by_ref();
            return Poll::Pending;
        }
        match self
            .rows
            .as_mut()
            .expect("a live stream retains its rows")
            .as_mut()
            .poll_next(context)
        {
            Poll::Ready(Some(Ok(_))) if self.remaining == 0 => {
                let cancel = self.cancel.clone();
                let transport_policy = self.transport_policy;
                self.cancel_future = Some(Box::pin(async move {
                    let _ = tastegeo_postgis_transport::cancel(cancel, transport_policy).await;
                }));
                self.pending_error = Some(StoreError::FeatureLimitExceeded);
                context.waker().wake_by_ref();
                Poll::Pending
            }
            Poll::Ready(Some(Ok(row))) => {
                self.remaining -= 1;
                Poll::Ready(Some(decode_feature(&row, &self.projected)))
            }
            Poll::Ready(Some(Err(error))) => {
                self.terminal = true;
                Poll::Ready(Some(Err(read_error(&error))))
            }
            Poll::Ready(None) => {
                self.terminal = true;
                Poll::Ready(None)
            }
            Poll::Pending => Poll::Pending,
        }
    }
}

impl Drop for PostgisFeatureStream {
    fn drop(&mut self) {
        if self.terminal {
            return;
        }
        let Some(mut rows) = self.rows.take() else {
            return;
        };
        let cancel_future = self.cancel_future.take();
        let cancel = self.cancel.clone();
        let transport_policy = self.transport_policy;
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            drop(runtime.spawn(async move {
                if let Some(future) = cancel_future {
                    future.await;
                } else {
                    let _ = tastegeo_postgis_transport::cancel(cancel, transport_policy).await;
                }
                while rows.next().await.is_some() {}
            }));
        }
    }
}

struct PostgisJoinStream {
    rows: Option<Pin<Box<RowStream>>>,
    projections: Vec<JoinProjection>,
    cancellation: tokio_util::sync::CancellationToken,
    cancel: tokio_postgres::CancelToken,
    transport_policy: TransportPolicy,
    remaining: u64,
    terminal: bool,
    cancel_future: Option<Pin<Box<dyn Future<Output = ()> + Send>>>,
    pending_error: Option<StoreError>,
}

impl Stream for PostgisJoinStream {
    type Item = Result<JoinedFeature, StoreError>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        if self.terminal {
            return Poll::Ready(None);
        }
        if let Some(future) = &mut self.cancel_future {
            match future.as_mut().poll(context) {
                Poll::Ready(()) => {
                    self.cancel_future = None;
                }
                Poll::Pending => return Poll::Pending,
            }
        }
        if self.pending_error.is_some() {
            for _ in 0..64 {
                match self
                    .rows
                    .as_mut()
                    .expect("a live stream retains its rows")
                    .as_mut()
                    .poll_next(context)
                {
                    Poll::Ready(Some(_)) => {}
                    Poll::Ready(None) => {
                        self.terminal = true;
                        return Poll::Ready(self.pending_error.take().map(Err));
                    }
                    Poll::Pending => return Poll::Pending,
                }
            }
            context.waker().wake_by_ref();
            return Poll::Pending;
        }
        if self.cancellation.is_cancelled() {
            let cancel = self.cancel.clone();
            let transport_policy = self.transport_policy;
            self.cancel_future = Some(Box::pin(async move {
                let _ = tastegeo_postgis_transport::cancel(cancel, transport_policy).await;
            }));
            self.pending_error = Some(StoreError::Cancelled);
            context.waker().wake_by_ref();
            return Poll::Pending;
        }
        match self
            .rows
            .as_mut()
            .expect("a live stream retains its rows")
            .as_mut()
            .poll_next(context)
        {
            Poll::Ready(Some(Ok(_))) if self.remaining == 0 => {
                let cancel = self.cancel.clone();
                let transport_policy = self.transport_policy;
                self.cancel_future = Some(Box::pin(async move {
                    let _ = tastegeo_postgis_transport::cancel(cancel, transport_policy).await;
                }));
                self.pending_error = Some(StoreError::FeatureLimitExceeded);
                context.waker().wake_by_ref();
                Poll::Pending
            }
            Poll::Ready(Some(Ok(row))) => {
                self.remaining -= 1;
                Poll::Ready(Some(decode_joined_feature(&row, &self.projections)))
            }
            Poll::Ready(Some(Err(error))) => {
                self.terminal = true;
                Poll::Ready(Some(Err(read_error(&error))))
            }
            Poll::Ready(None) => {
                self.terminal = true;
                Poll::Ready(None)
            }
            Poll::Pending => Poll::Pending,
        }
    }
}

impl Drop for PostgisJoinStream {
    fn drop(&mut self) {
        if self.terminal {
            return;
        }
        let Some(mut rows) = self.rows.take() else {
            return;
        };
        let cancel_future = self.cancel_future.take();
        let cancel = self.cancel.clone();
        let transport_policy = self.transport_policy;
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            drop(runtime.spawn(async move {
                if let Some(future) = cancel_future {
                    future.await;
                } else {
                    let _ = tastegeo_postgis_transport::cancel(cancel, transport_policy).await;
                }
                while rows.next().await.is_some() {}
            }));
        }
    }
}

fn decode_joined_feature(
    row: &Row,
    projections: &[JoinProjection],
) -> Result<JoinedFeature, StoreError> {
    let mut members = Vec::with_capacity(projections.len());
    for projection in projections {
        let id = row
            .try_get::<_, String>(projection.id_column_alias.as_str())
            .map_err(|_| StoreError::Backend)?;
        let mut values = BTreeMap::new();
        for (attribute, column_alias) in &projection.attributes {
            let index = row
                .columns()
                .iter()
                .position(|column| column.name() == column_alias)
                .ok_or(StoreError::Backend)?;
            values.insert(
                attribute.name.clone(),
                decode_value_at(row, index, attribute.data_type)?,
            );
        }
        members.push(JoinedFeatureMember {
            source: projection.source.alias.clone(),
            type_name: projection.source.type_name.clone(),
            feature: Feature { id, values },
        });
    }
    Ok(JoinedFeature { members })
}

fn decode_feature(row: &Row, projected: &[AttributeDescriptor]) -> Result<Feature, StoreError> {
    let id = row
        .try_get::<_, String>("__feature_id")
        .map_err(|_| StoreError::Backend)?;
    let mut values = BTreeMap::new();
    for attribute in projected {
        let value = decode_value(row, attribute)?;
        values.insert(attribute.name.clone(), value);
    }
    Ok(Feature { id, values })
}

fn decode_value(row: &Row, attribute: &AttributeDescriptor) -> Result<Value, StoreError> {
    let index = row
        .columns()
        .iter()
        .position(|column| column.name() == attribute.name)
        .ok_or(StoreError::Backend)?;
    decode_value_at(row, index, attribute.data_type)
}

fn decode_value_at(row: &Row, index: usize, data_type: DataType) -> Result<Value, StoreError> {
    match data_type {
        DataType::Boolean => row
            .try_get::<_, Option<bool>>(index)
            .map(|value| value.map_or(Value::Null, Value::Boolean)),
        DataType::Int32 => row
            .try_get::<_, Option<i32>>(index)
            .map(|value| value.map_or(Value::Null, Value::Int32)),
        DataType::Int64 => row
            .try_get::<_, Option<i64>>(index)
            .map(|value| value.map_or(Value::Null, Value::Int64)),
        DataType::Float64 => row
            .try_get::<_, Option<f64>>(index)
            .map(|value| value.map_or(Value::Null, Value::Float64)),
        DataType::Decimal => {
            let value = row
                .try_get::<_, Option<String>>(index)
                .map_err(|_| StoreError::Backend)?;
            return value
                .map(|value| value.parse().map(Value::Decimal))
                .transpose()
                .map(|value| value.unwrap_or(Value::Null));
        }
        DataType::String => row
            .try_get::<_, Option<String>>(index)
            .map(|value| value.map_or(Value::Null, Value::String)),
        DataType::Date => row
            .try_get::<_, Option<String>>(index)
            .map(|value| value.map_or(Value::Null, Value::Date)),
        DataType::DateTime => row
            .try_get::<_, Option<String>>(index)
            .map(|value| value.map_or(Value::Null, |text| Value::DateTime(utc_time(text)))),
        DataType::Binary => row
            .try_get::<_, Option<Vec<u8>>>(index)
            .map(|value| value.map_or(Value::Null, Value::Binary)),
        DataType::Geometry | DataType::Geography => {
            let Some(bytes) = row
                .try_get::<_, Option<Vec<u8>>>(index)
                .map_err(|_| StoreError::Backend)?
            else {
                return Ok(Value::Null);
            };
            let geometry = from_wkb_structural(&bytes, GeometryLimits::default())
                .map_err(|_| StoreError::Backend)?
                .geometry;
            Ok(Value::Geometry(geometry))
        }
    }
    .map_err(|_| StoreError::Backend)
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::TryStreamExt;
    use tastegeo_datastore_api::{Arithmetic, DistanceUnit, Predicate, SortBy, StringFunction};
    use tastegeo_geometry::{Coordinate, Envelope, Geometry};

    #[test]
    fn maps_postgis_geometry_types_to_precise_gml_schema_hints() {
        for (name, expected) in [
            ("POINT", Some(SchemaTypeHint::Point)),
            ("MULTIPOINT", Some(SchemaTypeHint::MultiPoint)),
            ("LINESTRING", Some(SchemaTypeHint::Curve)),
            ("COMPOUNDCURVE", Some(SchemaTypeHint::Curve)),
            ("MULTILINESTRING", Some(SchemaTypeHint::MultiCurve)),
            ("POLYGON", Some(SchemaTypeHint::Surface)),
            ("CURVEPOLYGON", Some(SchemaTypeHint::Surface)),
            ("MULTIPOLYGON", Some(SchemaTypeHint::MultiSurface)),
            ("GEOMETRY", None),
        ] {
            assert_eq!(postgis_geometry_type_hint(name), expected, "{name}");
        }
    }

    fn schema() -> FeatureType {
        FeatureType {
            name: "roads".to_owned(),
            attributes: vec![
                AttributeDescriptor {
                    name: "id".to_owned(),
                    data_type: DataType::Int64,
                    nullable: false,
                    write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
                },
                AttributeDescriptor {
                    name: "name".to_owned(),
                    data_type: DataType::String,
                    nullable: false,
                    write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
                },
                AttributeDescriptor {
                    name: "opened".to_owned(),
                    data_type: DataType::Date,
                    nullable: true,
                    write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
                },
                AttributeDescriptor {
                    name: "observed_at".to_owned(),
                    data_type: DataType::DateTime,
                    nullable: true,
                    write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
                },
                AttributeDescriptor {
                    name: "geom".to_owned(),
                    data_type: DataType::Geometry,
                    nullable: false,
                    write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
                },
            ],
            geometry_attribute: Some("geom".to_owned()),
            crs: Some(CrsId::Epsg(4326)),
        }
    }

    fn geography_schema() -> FeatureType {
        let mut schema = schema();
        schema
            .attributes
            .iter_mut()
            .find(|attribute| attribute.name == "geom")
            .unwrap()
            .data_type = DataType::Geography;
        schema
    }

    include!("unicode_identifier_tests.rs");
    include!("scoped_catalog_tests.rs");

    #[test]
    fn columns_may_hold_the_characters_of_an_xml_name() {
        for name in ["attribut.Géométrie", "a-b", "_x", "이름.1"] {
            assert!(validate_column(name).is_ok(), "{name}");
        }
        for name in ["", ".a", "-a", "1a", "a b", "a\"b", "a;b", &"a".repeat(64)] {
            assert!(validate_column(name).is_err(), "{name}");
        }
        assert!(validate_identifier("a.b").is_err());
    }

    #[test]
    fn rejects_unsafe_relation_identifiers() {
        assert_eq!(
            Relation::new("public", "roads", "id").unwrap().qualified(),
            "\"public\".\"roads\""
        );
        assert!(matches!(
            Relation::new("public;drop", "roads", "id"),
            Err(StoreError::InvalidSchema)
        ));
    }

    #[test]
    fn mutation_plans_bind_values_and_require_filtered_unpaged_queries() {
        let relation = Relation::new("public", "roads", "id").unwrap();
        let query = Query {
            type_name: "roads".into(),
            properties: None,
            predicate: Some(Predicate::ResourceId("1".into())),
            bbox: None,
            sort: Vec::new(),
            offset: 0,
            limit: None,
        };
        let values = BTreeMap::from([
            ("name".into(), Value::String("x', name='owned".into())),
            (
                "geom".into(),
                Value::Geometry(Geometry::Point(Some(Coordinate::xy(1.0, 2.0)))),
            ),
        ]);
        let update = plan_update(&relation, &schema(), &query, &values).unwrap();
        assert!(update.sql().starts_with("UPDATE \"public\".\"roads\" SET"));
        assert!(update.sql().contains("\"name\" = $"));
        assert!(update.sql().contains("ST_SetSRID(ST_GeomFromWKB($"));
        assert!(update.sql().contains("WHERE \"id\"::text = $"));
        assert!(!update.sql().contains("owned"));
        assert_eq!(update.parameter_count(), 4);

        let delete = plan_delete(&relation, &schema(), &query).unwrap();
        assert_eq!(
            delete.sql(),
            "DELETE FROM \"public\".\"roads\" WHERE \"id\"::text = $1"
        );
        assert_eq!(delete.parameter_count(), 1);

        let mut invalid = query.clone();
        invalid.predicate = None;
        assert!(plan_delete(&relation, &schema(), &invalid).is_err());
        invalid = query.clone();
        invalid.limit = Some(1);
        assert!(plan_delete(&relation, &schema(), &invalid).is_err());
        assert!(
            plan_update(
                &relation,
                &schema(),
                &query,
                &BTreeMap::from([("id".into(), Value::Int64(2))])
            )
            .is_err()
        );
    }

    #[test]
    fn mutation_plans_bind_temporal_text_before_database_casts() {
        let relation = Relation::new("public", "roads", "id").unwrap();
        let query = Query {
            type_name: "roads".into(),
            properties: None,
            predicate: Some(Predicate::ResourceId("1".into())),
            bbox: None,
            sort: Vec::new(),
            offset: 0,
            limit: None,
        };
        let values = BTreeMap::from([
            ("opened".into(), Value::Date("2026-08-29".into())),
            (
                "observed_at".into(),
                Value::DateTime("2026-08-29T01:02:03Z".into()),
            ),
        ]);

        let plan = plan_update(&relation, &schema(), &query, &values).unwrap();
        assert!(plan.sql().contains("$1::text::timestamptz"));
        assert!(plan.sql().contains("$2::text::date"));
        assert_eq!(plan.parameter_count(), 3);
    }

    #[test]
    fn insert_plan_omits_generated_and_defaulted_columns_and_returns_native_id() {
        let relation = Relation::new("public", "roads", "id").unwrap();
        let mut schema = schema();
        schema.attributes[0].write_mode = AttributeWriteMode::GeneratedAlways;
        schema.attributes[2].write_mode = AttributeWriteMode::Defaulted;
        let feature = Feature {
            id: "temporary-client-id".to_owned(),
            values: BTreeMap::from([
                (
                    "name".to_owned(),
                    Value::String("x'); DROP TABLE roads; --".to_owned()),
                ),
                (
                    "geom".to_owned(),
                    Value::Geometry(Geometry::Point(Some(Coordinate::xy(1.0, 2.0)))),
                ),
            ]),
        };
        let plan = plan_insert(&relation, &schema, &feature).unwrap();
        assert!(plan.sql().starts_with(
            "INSERT INTO \"public\".\"roads\" (\"name\", \"geom\") VALUES ($1::text, ST_SetSRID(ST_GeomFromWKB($2), $3))"
        ));
        assert!(plan.sql().ends_with("RETURNING \"id\"::text"));
        assert!(!plan.sql().contains("DROP TABLE"));
        assert_eq!(plan.parameter_count(), 3);

        let mut invalid = feature;
        invalid.values.insert("id".to_owned(), Value::Int64(7));
        assert!(matches!(
            plan_insert(&relation, &schema, &invalid),
            Err(StoreError::InvalidFeature)
        ));
    }

    #[test]
    fn insert_plan_materializes_required_string_primary_key_from_public_feature_id() {
        let relation = Relation::new("public", "roads", "id").unwrap();
        let mut schema = schema();
        schema.attributes[0].data_type = DataType::String;
        let feature = Feature {
            id: "roads.client-1".to_owned(),
            values: BTreeMap::from([
                ("name".to_owned(), Value::String("First".to_owned())),
                (
                    "geom".to_owned(),
                    Value::Geometry(Geometry::Point(Some(Coordinate::xy(1.0, 2.0)))),
                ),
            ]),
        };

        let plan = plan_insert(&relation, &schema, &feature).unwrap();
        assert!(plan.sql().contains("(\"id\", \"name\", \"geom\")"));
        assert_eq!(plan.parameter_count(), 4);
        assert!(!plan.sql().contains("client-1"));
    }

    #[test]
    fn planner_quotes_identifiers_and_binds_every_runtime_value() {
        let query = Query {
            type_name: "roads".to_owned(),
            properties: Some(vec!["name".to_owned(), "geom".to_owned()]),
            predicate: Some(Predicate::Compare {
                property: "name".to_owned(),
                operator: Comparison::Equal,
                literal: Literal::String("x' OR 1=1 --".to_owned()),
            }),
            bbox: Some((Envelope::new(0.0, 1.0, 2.0, 3.0), CrsId::Epsg(4326))),
            sort: vec![SortBy {
                property: "name".to_owned(),
                direction: SortDirection::Descending,
            }],
            offset: 2,
            limit: Some(5),
        };
        let plan = plan_query(
            &Relation::new("public", "roads", "id").unwrap(),
            &schema(),
            &query,
        )
        .unwrap();
        assert!(plan.sql().contains("ST_AsEWKB(\"geom\")"));
        assert!(plan.sql().contains("\"name\"::text = $1"));
        assert!(plan.sql().contains("ST_MakeEnvelope($2, $3, $4, $5, $6)"));
        assert!(
            plan.sql()
                .contains("ORDER BY \"name\" DESC LIMIT $7 OFFSET $8")
        );
        assert!(!plan.sql().contains("OR 1=1"));
        assert_eq!(plan.parameter_count(), 8);
    }

    #[test]
    fn join_planner_qualifies_every_identifier_and_binds_paging() {
        let roads = schema();
        let mut lakes = roads.clone();
        lakes.name = "lakes".into();
        let relations = BTreeMap::from([
            (
                "roads".into(),
                (Relation::new("public", "roads", "id").unwrap(), roads),
            ),
            (
                "lakes".into(),
                (Relation::new("public", "lakes", "id").unwrap(), lakes),
            ),
        ]);
        let property = |source: &str, property: &str| JoinProperty {
            source: source.into(),
            property: property.into(),
        };
        let query = JoinQuery {
            sources: vec![
                JoinSource {
                    type_name: "roads".into(),
                    alias: "r".into(),
                    properties: Some(vec!["name".into(), "geom".into()]),
                },
                JoinSource {
                    type_name: "lakes".into(),
                    alias: "l".into(),
                    properties: Some(vec!["name".into(), "geom".into()]),
                },
            ],
            predicate: JoinPredicate::And(vec![
                JoinPredicate::Compare {
                    left: property("r", "name"),
                    operator: Comparison::Equal,
                    right: property("l", "name"),
                },
                JoinPredicate::Spatial {
                    left: property("r", "geom"),
                    relation: SpatialRelation::Intersects,
                    right: property("l", "geom"),
                },
                JoinPredicate::Temporal {
                    left: property("r", "observed_at"),
                    relation: TemporalRelation::Before,
                    right: property("l", "observed_at"),
                },
                JoinPredicate::CompareLiteral {
                    property: property("r", "name"),
                    operator: Comparison::Equal,
                    literal: Literal::String("x' OR TRUE --".into()),
                },
                JoinPredicate::SpatialLiteral {
                    property: property("l", "geom"),
                    relation: SpatialRelation::Within,
                    geometry: Geometry::Point(Some(Coordinate::xy(127.0, 37.0))),
                    crs: CrsId::Epsg(4326),
                },
            ]),
            sort: vec![tastegeo_datastore_api::JoinSortBy {
                property: property("r", "name"),
                direction: SortDirection::Descending,
            }],
            offset: 2,
            limit: Some(5),
        };
        let plan = plan_join_query(&relations, &query).unwrap();
        assert!(plan.sql().contains(
            "FROM \"public\".\"roads\" AS \"r\" CROSS JOIN \"public\".\"lakes\" AS \"l\""
        ));
        assert!(
            plan.sql()
                .contains("\"r\".\"name\"::text = \"l\".\"name\"::text")
        );
        assert!(
            plan.sql()
                .contains("ST_Intersects(\"r\".\"geom\", \"l\".\"geom\")")
        );
        assert!(
            plan.sql().contains(
                "\"r\".\"observed_at\"::timestamptz < \"l\".\"observed_at\"::timestamptz"
            )
        );
        assert!(plan.sql().contains("\"r\".\"name\"::text = $1"));
        assert!(!plan.sql().contains("OR TRUE"));
        assert!(plan.sql().contains(
            "ST_Within(\"l\".\"geom\", ST_MakeValid(ST_SetSRID(ST_GeomFromWKB($2), $3)))"
        ));
        assert!(
            plan.sql()
                .contains("ORDER BY \"r\".\"name\"::text DESC LIMIT $4 OFFSET $5")
        );
        assert_eq!(plan.parameter_count(), 5);

        let mut unsafe_query = query;
        unsafe_query.sources[0].alias = "r;DROP".into();
        assert!(matches!(
            plan_join_query(&relations, &unsafe_query),
            Err(StoreError::InvalidQuery)
        ));
    }

    #[test]
    fn spatial_self_join_uses_distinct_safe_aliases_for_one_relation() {
        let mut primitive = schema();
        primitive.name = "PrimitiveGeoFeature".into();
        primitive.attributes.extend([
            AttributeDescriptor {
                name: "surfaceProperty".into(),
                data_type: DataType::Geometry,
                nullable: true,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            },
            AttributeDescriptor {
                name: "curveProperty".into(),
                data_type: DataType::Geometry,
                nullable: true,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            },
        ]);
        let relations = BTreeMap::from([(
            "PrimitiveGeoFeature".into(),
            (
                Relation::new("public", "PrimitiveGeoFeature", "id").unwrap(),
                primitive,
            ),
        )]);
        let property = |source: &str, property: &str| JoinProperty {
            source: source.into(),
            property: property.into(),
        };
        let query = JoinQuery {
            sources: vec![
                JoinSource {
                    type_name: "PrimitiveGeoFeature".into(),
                    alias: "_join0".into(),
                    properties: None,
                },
                JoinSource {
                    type_name: "PrimitiveGeoFeature".into(),
                    alias: "_join1".into(),
                    properties: None,
                },
            ],
            predicate: JoinPredicate::Spatial {
                left: property("_join0", "surfaceProperty"),
                relation: SpatialRelation::Intersects,
                right: property("_join1", "curveProperty"),
            },
            sort: Vec::new(),
            offset: 0,
            limit: None,
        };
        let plan = plan_join_query(&relations, &query).unwrap();
        assert!(plan.sql().contains(
            "FROM \"public\".\"PrimitiveGeoFeature\" AS \"_join0\" CROSS JOIN \"public\".\"PrimitiveGeoFeature\" AS \"_join1\""
        ));
        assert!(plan.sql().contains(
            "ST_Intersects(\"_join0\".\"surfaceProperty\", \"_join1\".\"curveProperty\")"
        ));
    }

    #[test]
    fn resource_id_uses_the_primary_key_and_a_bind_parameter() {
        let mut query = Query {
            type_name: "roads".to_owned(),
            properties: None,
            predicate: None,
            bbox: None,
            sort: Vec::new(),
            offset: 0,
            limit: None,
        };
        query.predicate = Some(Predicate::ResourceId("1 OR TRUE".to_owned()));
        let literal = plan_query(
            &Relation::new("public", "roads", "id").unwrap(),
            &schema(),
            &query,
        )
        .unwrap();
        assert!(!literal.sql().contains("OR TRUE"));
        assert_eq!(literal.parameter_count(), 1);

        query.predicate = Some(Predicate::ResourceId("roads.1".to_owned()));
        let plan = plan_query(
            &Relation::new("public", "roads", "id").unwrap(),
            &schema(),
            &query,
        )
        .unwrap();
        assert!(plan.sql().contains("\"id\"::text = $1"));
        assert!(!plan.sql().contains("roads.1"));
        assert_eq!(plan.parameter_count(), 1);
    }

    #[test]
    fn planner_lowers_bounded_patterns_ranges_nulls_and_constants() {
        let query = Query {
            type_name: "roads".to_owned(),
            properties: None,
            predicate: Some(Predicate::And(vec![
                Predicate::Between {
                    property: "id".to_owned(),
                    lower: Literal::Int64(10),
                    upper: Literal::Int64(20),
                },
                Predicate::Like {
                    property: "name".to_owned(),
                    pattern: "safe%".to_owned(),
                    case_sensitive: false,
                },
                Predicate::IsNull {
                    property: "name".to_owned(),
                },
                Predicate::Include,
                Predicate::Not(Box::new(Predicate::Exclude)),
            ])),
            bbox: None,
            sort: Vec::new(),
            offset: 0,
            limit: None,
        };
        let plan = plan_query(
            &Relation::new("public", "roads", "id").unwrap(),
            &schema(),
            &query,
        )
        .unwrap();
        assert!(plan.sql().contains("\"id\" BETWEEN $1 AND $2"));
        assert!(plan.sql().contains("\"name\"::text ILIKE $3"));
        assert!(plan.sql().contains("\"name\" IS NULL"));
        assert!(plan.sql().contains("TRUE"));
        assert!(plan.sql().contains("(FALSE) IS NOT TRUE"));
        assert_eq!(plan.parameter_count(), 3);
    }

    #[test]
    fn planner_binds_arithmetic_operands_and_targets() {
        let query = Query {
            type_name: "roads".to_owned(),
            properties: None,
            predicate: Some(Predicate::ArithmeticCompare {
                property: "id".to_owned(),
                arithmetic: Arithmetic::Multiply,
                operand: Literal::Int64(-2),
                comparison: Comparison::Less,
                target: Literal::Float64(-5.0),
            }),
            bbox: None,
            sort: Vec::new(),
            offset: 0,
            limit: None,
        };
        let plan = plan_query(
            &Relation::new("public", "roads", "id").unwrap(),
            &schema(),
            &query,
        )
        .unwrap();
        assert!(plan.sql().contains("(\"id\" * $1::int4) < $2::float8"));
        assert!(matches!(plan.parameters[0], SqlParameter::Int32(-2)));
        assert!(
            matches!(plan.parameters[1], SqlParameter::Float64(value) if value.to_bits() == (-5.0_f64).to_bits())
        );
        assert!(!plan.sql().contains("-5"));
        assert_eq!(plan.parameter_count(), 2);
    }

    #[test]
    fn decimal_literals_bind_as_the_declared_float_type_in_comparisons_and_ranges() {
        let mut declared = schema();
        declared
            .attributes
            .iter_mut()
            .find(|field| field.name == "name")
            .unwrap()
            .data_type = DataType::Float64;
        let decimal = "0.12345678901234567890123456789".parse().unwrap();
        for predicate in [
            Predicate::Compare {
                property: "name".into(),
                operator: Comparison::Equal,
                literal: Literal::Decimal(decimal),
            },
            Predicate::Between {
                property: "name".into(),
                lower: Literal::Decimal("0.1".parse().unwrap()),
                upper: Literal::Decimal("0.2".parse().unwrap()),
            },
            Predicate::Compare {
                property: "name".into(),
                operator: Comparison::Greater,
                literal: Literal::Int64(50_000),
            },
        ] {
            let query = Query {
                type_name: "roads".into(),
                properties: None,
                predicate: Some(predicate),
                bbox: None,
                sort: vec![],
                offset: 0,
                limit: None,
            };
            let plan = plan_query(
                &Relation::new("public", "roads", "id").unwrap(),
                &declared,
                &query,
            )
            .unwrap();
            assert!(plan.parameters.iter().all(
                |parameter| matches!(parameter,SqlParameter::Float64(value) if value.is_finite())
            ));
            assert!(!plan.sql().contains("0.123"));
        }
    }

    #[test]
    fn planner_uses_typed_temporal_comparison_and_bound_values() {
        let query = Query {
            type_name: "roads".to_owned(),
            properties: None,
            predicate: Some(Predicate::And(vec![
                Predicate::Compare {
                    property: "opened".to_owned(),
                    operator: Comparison::GreaterOrEqual,
                    literal: Literal::String("2024-02-29+09:00".to_owned()),
                },
                Predicate::Between {
                    property: "observed_at".to_owned(),
                    lower: Literal::String("2024-01-01T00:00:00Z".to_owned()),
                    upper: Literal::String("2024-01-02T00:00:00Z".to_owned()),
                },
            ])),
            bbox: None,
            sort: Vec::new(),
            offset: 0,
            limit: None,
        };
        let plan = plan_query(
            &Relation::new("public", "roads", "id").unwrap(),
            &schema(),
            &query,
        )
        .unwrap();
        assert!(plan.sql().contains("\"opened\"::date >= $1::text::date"));
        assert!(plan.sql().contains(
            "\"observed_at\"::timestamptz BETWEEN $2::text::timestamptz AND $3::text::timestamptz"
        ));
        assert!(!plan.sql().contains("2024-"));
        assert_eq!(plan.parameter_count(), 3);
    }

    #[test]
    fn datetime_read_parameters_are_independent_of_the_database_session_timezone() {
        for (input, expected) in [
            ("2020-02-29", "2020-02-29T00:00:00Z"),
            (
                "2020-02-29T01:02:03.123456789",
                "2020-02-29T01:02:03.123456789Z",
            ),
            ("2020-02-29 01:02:03", "2020-02-29T01:02:03Z"),
            ("2020-02-29T01:02:03+09:00", "2020-02-29T01:02:03+09:00"),
        ] {
            let query = Query {
                type_name: "roads".into(),
                properties: None,
                predicate: Some(Predicate::Compare {
                    property: "observed_at".into(),
                    operator: Comparison::Equal,
                    literal: Literal::String(input.into()),
                }),
                bbox: None,
                sort: vec![],
                offset: 0,
                limit: None,
            };
            let plan = plan_query(
                &Relation::new("public", "roads", "id").unwrap(),
                &schema(),
                &query,
            )
            .unwrap();
            assert!(
                plan.sql()
                    .contains("\"observed_at\"::timestamptz = $1::text::timestamptz")
            );
            assert!(matches!(&plan.parameters[0],SqlParameter::String(value) if value==expected));
        }
        assert!(!tastegeo_datastore_api::is_valid_datetime_literal(
            "2020-02-29"
        ));
    }

    #[test]
    fn planner_binds_spatial_geometry_and_srid_separately() {
        let query = Query {
            type_name: "roads".to_owned(),
            properties: None,
            predicate: Some(Predicate::Spatial {
                property: "geom".to_owned(),
                relation: SpatialRelation::Intersects,
                geometry: Geometry::Point(Some(Coordinate::xy(1.0, 2.0))),
                crs: CrsId::Epsg(4326),
            }),
            bbox: None,
            sort: Vec::new(),
            offset: 0,
            limit: None,
        };
        let plan = plan_query(
            &Relation::new("public", "roads", "id").unwrap(),
            &schema(),
            &query,
        )
        .unwrap();
        assert!(
            plan.sql().contains(
                "ST_Intersects(\"geom\", ST_MakeValid(ST_SetSRID(ST_GeomFromWKB($1), $2)))"
            )
        );
        assert!(!plan.sql().contains("POINT"));
        assert_eq!(plan.parameter_count(), 2);
    }

    #[test]
    fn planner_handles_geography_projection_bbox_and_spatial_bindings() {
        let query = Query {
            type_name: "roads".to_owned(),
            properties: Some(vec!["geom".to_owned()]),
            predicate: Some(Predicate::Spatial {
                property: "geom".to_owned(),
                relation: SpatialRelation::Contains,
                geometry: Geometry::Point(Some(Coordinate::xy(1.0, 2.0))),
                crs: CrsId::Epsg(4326),
            }),
            bbox: Some((Envelope::new(0.0, 0.0, 2.0, 3.0), CrsId::Epsg(4326))),
            sort: Vec::new(),
            offset: 0,
            limit: None,
        };
        let plan = plan_query(
            &Relation::new("public", "roads", "id").unwrap(),
            &geography_schema(),
            &query,
        )
        .unwrap();
        assert!(plan.sql().contains("ST_AsEWKB(\"geom\"::geometry)"));
        assert!(
            plan.sql()
                .contains("ST_MakeValid(ST_SetSRID(ST_GeomFromWKB($1), $2))::geography")
        );
        assert!(
            plan.sql()
                .contains("ST_MakeEnvelope($3, $4, $5, $6, $7)::geography")
        );
        assert_eq!(plan.parameter_count(), 7);
    }

    #[test]
    fn planner_parameterizes_distance_and_converts_geography_units() {
        let query = Query {
            type_name: "roads".to_owned(),
            properties: None,
            predicate: Some(Predicate::Distance {
                property: "geom".to_owned(),
                within: true,
                geometry: Geometry::Point(Some(Coordinate::xy(1.0, 2.0))),
                crs: CrsId::Epsg(4326),
                distance: 1.5,
                unit: DistanceUnit::Kilometre,
            }),
            bbox: None,
            sort: Vec::new(),
            offset: 0,
            limit: None,
        };
        let plan = plan_query(
            &Relation::new("public", "roads", "id").unwrap(),
            &geography_schema(),
            &query,
        )
        .unwrap();
        assert!(plan.sql().contains(
            "ST_DWithin(\"geom\", ST_MakeValid(ST_SetSRID(ST_GeomFromWKB($1), $2))::geography, $3)"
        ));
        assert!(!plan.sql().contains("1.5"));
        assert!(!plan.sql().contains("1500"));
        assert_eq!(plan.parameter_count(), 3);

        let mut beyond = query;
        let Some(Predicate::Distance { within, .. }) = beyond.predicate.as_mut() else {
            panic!("distance predicate expected");
        };
        *within = false;
        let plan = plan_query(
            &Relation::new("public", "roads", "id").unwrap(),
            &geography_schema(),
            &beyond,
        )
        .unwrap();
        assert!(plan.sql().contains("NOT ST_DWithin"));
    }

    #[test]
    fn planner_allowlists_string_functions_and_binds_comparison_values() {
        for (function, sql) in [
            (StringFunction::LowerCase, "lower(\"name\") = $1::text"),
            (StringFunction::UpperCase, "upper(\"name\") = $1::text"),
            (StringFunction::Length, "char_length(\"name\") = $1::int8"),
        ] {
            let literal = if function == StringFunction::Length {
                Literal::Int64(4)
            } else {
                Literal::String("x' OR TRUE --".to_owned())
            };
            let query = Query {
                type_name: "roads".to_owned(),
                properties: None,
                predicate: Some(Predicate::FunctionCompare {
                    property: "name".to_owned(),
                    function,
                    comparison: Comparison::Equal,
                    literal,
                }),
                bbox: None,
                sort: Vec::new(),
                offset: 0,
                limit: None,
            };
            let plan = plan_query(
                &Relation::new("public", "roads", "id").unwrap(),
                &schema(),
                &query,
            )
            .unwrap();
            assert!(plan.sql().contains(sql));
            assert!(!plan.sql().contains("OR TRUE"));
            assert_eq!(plan.parameter_count(), 1);
        }
    }

    #[test]
    fn geometry_ewkb_decode_contract_is_compatible() {
        let geometry = Geometry::Point(Some(Coordinate::xy(1.0, 2.0)));
        let bytes = tastegeo_geometry::to_wkb(
            &geometry,
            tastegeo_geometry::WkbOptions {
                ewkb: true,
                srid: Some(4326),
                ..tastegeo_geometry::WkbOptions::default()
            },
            GeometryLimits::default(),
        )
        .unwrap();
        assert_eq!(
            from_wkb_structural(&bytes, GeometryLimits::default())
                .unwrap()
                .geometry,
            geometry
        );
    }

    #[tokio::test]
    #[allow(clippy::too_many_lines)]
    #[ignore = "requires POSTGIS_URL and a readable compatible spatial relation"]
    async fn integration_discovers_and_streams_postgis_without_writes() {
        let url = std::env::var("POSTGIS_URL").expect("POSTGIS_URL must be present");
        let store = PostgisStore::connect_first_compatible(&url).await.unwrap();
        let explicit = PostgisStore::connect_named_relation(
            &url,
            store.relation().schema(),
            store.relation().table(),
        )
        .await
        .unwrap();
        assert_eq!(explicit.discovered_schema(), store.discovered_schema());
        let timeout_active: bool = store
            .client
            .query_one(
                "SELECT current_setting('statement_timeout')::interval = interval '30 seconds'",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert!(timeout_active);
        let schema = store.discovered_schema().clone();
        let context = QueryContext::new("postgis-integration", 1);
        let base_query = Query {
            type_name: schema.name.clone(),
            properties: None,
            predicate: None,
            bbox: None,
            sort: vec![SortBy {
                property: store.relation.id_column.clone(),
                direction: SortDirection::Ascending,
            }],
            offset: 0,
            limit: Some(1),
        };
        // The total ignores paging and the output row cap (1 here).
        let total: i64 = store
            .client
            .query_one(
                &format!(
                    "SELECT count(*) FROM {}",
                    store.relation.source(&BTreeMap::new()).unwrap()
                ),
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(
            store
                .metadata_feature_count(&context, base_query.clone())
                .await
                .unwrap(),
            Some(u64::try_from(total).unwrap())
        );
        let features = store
            .query(&context, base_query.clone())
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert!(features.len() <= 1);

        for attempt in 0..4 {
            let cancelled_context = QueryContext::new(format!("postgis-cancel-{attempt}"), 1);
            let mut cancelled_stream = store
                .query(&cancelled_context, base_query.clone())
                .await
                .unwrap();
            cancelled_context.cancellation.cancel();
            assert_eq!(
                tokio::time::timeout(
                    std::time::Duration::from_secs(5),
                    cancelled_stream.try_next(),
                )
                .await
                .expect("stream cancellation must complete"),
                Err(StoreError::Cancelled)
            );
            let probe: i32 = tokio::time::timeout(
                std::time::Duration::from_secs(5),
                store.client.query_one("SELECT 1::int4", &[]),
            )
            .await
            .expect("the connection must remain responsive after cancellation")
            .expect("the connection must return to ReadyForQuery")
            .get(0);
            assert_eq!(probe, 1);
        }

        let id_type = schema
            .attributes
            .iter()
            .find(|attribute| attribute.name == store.relation.id_column)
            .map(|attribute| attribute.data_type)
            .unwrap();
        let literal = features
            .first()
            .and_then(|feature| feature.values.get(&store.relation.id_column))
            .and_then(value_literal)
            .or_else(|| synthetic_literal(id_type));
        if let Some(literal) = literal {
            let mut equality_query = base_query.clone();
            equality_query.predicate = Some(Predicate::Compare {
                property: store.relation.id_column.clone(),
                operator: Comparison::Equal,
                literal,
            });
            let results = store
                .query(&context, equality_query)
                .await
                .unwrap()
                .try_collect::<Vec<_>>()
                .await
                .unwrap();
            assert!(results.len() <= 1);
        }

        if let Some(crs) = schema.crs {
            let feature_geometry = features
                .first()
                .and_then(|feature| {
                    schema
                        .geometry_attribute
                        .as_ref()
                        .and_then(|name| feature.values.get(name))
                })
                .and_then(|value| match value {
                    Value::Geometry(geometry) => Some(geometry.clone()),
                    _ => None,
                });
            let envelope = feature_geometry
                .as_ref()
                .and_then(Geometry::envelope)
                .unwrap_or_else(|| Envelope::new(0.0, 0.0, 0.0, 0.0));
            let mut bbox_query = base_query.clone();
            bbox_query.bbox = Some((envelope, crs));
            let results = store
                .query(&context, bbox_query)
                .await
                .unwrap()
                .try_collect::<Vec<_>>()
                .await
                .unwrap();
            assert!(results.len() <= 1);

            if let (Some(property), Some(geometry)) =
                (schema.geometry_attribute.clone(), feature_geometry)
            {
                let mut spatial_query = base_query;
                spatial_query.predicate = Some(Predicate::Spatial {
                    property,
                    relation: SpatialRelation::Intersects,
                    geometry,
                    crs,
                });
                let results = store
                    .query(&context, spatial_query)
                    .await
                    .unwrap()
                    .try_collect::<Vec<_>>()
                    .await
                    .unwrap();
                assert_eq!(results.len(), 1);
            }
        }
    }

    #[tokio::test]
    #[ignore = "requires POSTGIS_URL; performs a read-only Unicode function parity query"]
    async fn integration_postgis_unicode_string_functions_match_in_memory_core_profile() {
        let url = std::env::var("POSTGIS_URL").expect("POSTGIS_URL must be present");
        let (client, _) = connect_cleartext_test_client(&url).await.unwrap();
        let row = client
            .query_one(
                "SELECT lower($1::text), upper($2::text), char_length($3::text)::int8",
                &[&"한글ABCÄÖÜ", &"한글abcäöü", &"한글A"],
            )
            .await
            .unwrap();
        let lowered: String = row.get(0);
        let uppered: String = row.get(1);
        let length: i64 = row.get(2);
        assert_eq!(lowered, "한글abcäöü");
        assert_eq!(uppered, "한글ABCÄÖÜ");
        assert_eq!(length, 3);

        for (value, function, literal) in [
            (
                "한글ABCÄÖÜ",
                StringFunction::LowerCase,
                Literal::String(lowered),
            ),
            (
                "한글abcäöü",
                StringFunction::UpperCase,
                Literal::String(uppered),
            ),
            ("한글A", StringFunction::Length, Literal::Int64(length)),
        ] {
            let feature = Feature {
                id: "roads.unicode".to_owned(),
                values: BTreeMap::from([("name".to_owned(), Value::String(value.to_owned()))]),
            };
            let predicate = Predicate::FunctionCompare {
                property: "name".to_owned(),
                function,
                comparison: Comparison::Equal,
                literal,
            };
            assert!(
                tastegeo_datastore_api::evaluate_predicate(&predicate, &feature, &schema())
                    .unwrap()
            );
        }
    }

    #[tokio::test]
    #[ignore = "requires POSTGIS_URL; creates only a connection-local temporary table and rolls back"]
    #[allow(clippy::too_many_lines)]
    async fn integration_postgis_streams_through_wfs_formats_without_persisting() {
        let url = std::env::var("POSTGIS_URL").expect("POSTGIS_URL must be present");
        let (client, transport_policy) = connect_cleartext_test_client(&url).await.unwrap();
        client.batch_execute("BEGIN").await.unwrap();
        client
            .batch_execute(
                "CREATE TEMP TABLE geoserver_rs_wfs_contract (id bigint PRIMARY KEY, name text NOT NULL, geom geometry(Point,4326) NOT NULL) ON COMMIT DROP; INSERT INTO geoserver_rs_wfs_contract VALUES (1, 'first', ST_SetSRID(ST_MakePoint(127.0,37.0),4326)), (2, '둘째', ST_SetSRID(ST_MakePoint(128.0,38.0),4326))",
            )
            .await
            .unwrap();
        let temporary_schema: String = client
            .query_one(
                "SELECT nspname FROM pg_catalog.pg_namespace WHERE oid = pg_my_temp_schema()",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        let relation = Relation::new(&temporary_schema, "geoserver_rs_wfs_contract", "id").unwrap();
        let schema = discover_schema(&client, &relation).await.unwrap();
        let type_hints = discover_schema_type_hints(&client, &relation)
            .await
            .unwrap();
        let store = PostgisStore {
            client: Arc::new(client),
            connection_url: Arc::new(Zeroizing::new(url)),
            transport_policy,
            dedicated_read_connections: false,
            relation,
            schema,
            type_hints,
        };
        let context = QueryContext::new("postgis-wfs-integration", 2);
        for (output_format, content_type, marker) in [
            (
                tastegeo_wfs::FeatureOutputFormat::GeoJson,
                "application/json",
                "FeatureCollection",
            ),
            (
                tastegeo_wfs::FeatureOutputFormat::Gml,
                "application/gml+xml",
                "둘째",
            ),
            (tastegeo_wfs::FeatureOutputFormat::Csv, "text/csv", "first"),
        ] {
            let plan = tastegeo_wfs::GetFeaturePlan {
                schema_encoding: tastegeo_wfs::SchemaEncodingProfile::default(),
                version: tastegeo_ogc_common::Version {
                    major: 2,
                    minor: 0,
                    patch: 0,
                },
                type_name: "geoserver_rs_wfs_contract".to_owned(),
                properties: None,
                filter: None,
                bbox: None,
                output_crs: None,
                gml_crs: None,
                sort: vec![SortBy {
                    property: "id".to_owned(),
                    direction: SortDirection::Ascending,
                }],
                offset: 0,
                limit: Some(2),
                paging_requested: false,
                hits_only: false,
                get_feature_by_id: false,
                output_format,
                csv_separator: ',',
                feature_namespace_uri: None,
                public_schema: None,
                application_schema_url: None,
                hits_next_url: None,
                previous_url: None,
                feature_bounding: false,
            };
            let body = if output_format == tastegeo_wfs::FeatureOutputFormat::Gml {
                let response =
                    tastegeo_wfs::execute_get_feature(&store, &context, &plan, 64 * 1024)
                        .await
                        .unwrap();
                assert_eq!(response.content_type, content_type);
                response.body
            } else {
                let response =
                    tastegeo_wfs::execute_get_feature_stream(&store, &context, &plan, 64 * 1024)
                        .await
                        .unwrap();
                assert_eq!(response.content_type, content_type);
                response
                    .body
                    .try_collect::<Vec<_>>()
                    .await
                    .unwrap()
                    .concat()
            };
            let body = String::from_utf8(body).unwrap();
            assert!(body.contains(marker));
            assert!(body.contains("geoserver_rs_wfs_contract.1"));
        }
        store.client.batch_execute("ROLLBACK").await.unwrap();
    }

    #[tokio::test]
    #[ignore = "requires POSTGIS_URL and a writable compatible spatial relation; every mutation is rolled back"]
    async fn integration_postgis_transaction_updates_then_rolls_back() {
        let url = std::env::var("POSTGIS_URL").expect("POSTGIS_URL must be present");
        let store = PostgisStore::connect_first_compatible(&url).await.unwrap();
        assert_transaction_capabilities(&store);

        let schema = store.discovered_schema().clone();
        let context = QueryContext::new("postgis-transaction", 1);
        let read_one = Query {
            type_name: schema.name.clone(),
            properties: None,
            predicate: None,
            bbox: None,
            sort: vec![SortBy {
                property: store.relation.id_column.clone(),
                direction: SortDirection::Ascending,
            }],
            offset: 0,
            limit: Some(1),
        };
        let before = store
            .query(&context, read_one.clone())
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();

        let cancelled = QueryContext::new("postgis-transaction-cancelled", 1);
        cancelled.cancellation.cancel();
        assert!(matches!(
            store.begin(&cancelled, TransactionMode::ReadWrite).await,
            Err(StoreError::Cancelled)
        ));

        store
            .begin(&context, TransactionMode::ReadWrite)
            .await
            .unwrap()
            .commit()
            .await
            .unwrap();

        let mut read_only = store
            .begin(&context, TransactionMode::ReadOnly)
            .await
            .unwrap();
        if let Some(feature) = before.first() {
            let mutation = Query {
                type_name: schema.name.clone(),
                properties: None,
                predicate: Some(Predicate::ResourceId(feature.id.clone())),
                bbox: None,
                sort: Vec::new(),
                offset: 0,
                limit: None,
            };
            let (name, value) = feature
                .values
                .iter()
                .find(|(name, _)| *name != &store.relation.id_column)
                .map(|(name, value)| (name.clone(), value.clone()))
                .expect("spatial relation must expose a non-primary-key value");
            assert!(matches!(
                read_only
                    .update(
                        &context,
                        mutation.clone(),
                        BTreeMap::from([(name.clone(), value.clone())])
                    )
                    .await,
                Err(StoreError::UnsupportedCapability(Capability::Update))
            ));
            read_only.rollback().await.unwrap();

            let mut transaction = store
                .begin(&context, TransactionMode::ReadWrite)
                .await
                .unwrap();
            assert_eq!(
                transaction
                    .update(&context, mutation, BTreeMap::from([(name, value)]))
                    .await
                    .unwrap(),
                1
            );
            transaction.rollback().await.unwrap();
            let after = store
                .query(&context, read_one)
                .await
                .unwrap()
                .try_collect::<Vec<_>>()
                .await
                .unwrap();
            assert_eq!(after, before);
        } else {
            read_only.rollback().await.unwrap();
            store
                .begin(&context, TransactionMode::ReadWrite)
                .await
                .unwrap()
                .rollback()
                .await
                .unwrap();
        }
    }

    #[tokio::test]
    #[ignore = "requires POSTGIS_URL; creates only a connection-local temporary table and rolls back"]
    async fn integration_postgis_generated_insert_returns_id_and_rolls_back() {
        let url = std::env::var("POSTGIS_URL").expect("POSTGIS_URL must be present");
        let (client, transport_policy) = connect_cleartext_test_client(&url).await.unwrap();
        client.batch_execute("BEGIN").await.unwrap();
        client
            .batch_execute(
                "CREATE TEMP TABLE geoserver_rs_insert_contract (id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY, name text NOT NULL, created_at timestamptz NOT NULL DEFAULT now()) ON COMMIT DROP",
            )
            .await
            .unwrap();
        let temporary_schema: String = client
            .query_one(
                "SELECT nspname FROM pg_catalog.pg_namespace WHERE oid = pg_my_temp_schema()",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        let relation =
            Relation::new(&temporary_schema, "geoserver_rs_insert_contract", "id").unwrap();
        let schema = discover_schema(&client, &relation).await.unwrap();
        assert_eq!(
            schema.attributes[0].write_mode,
            AttributeWriteMode::GeneratedAlways
        );
        assert_eq!(
            schema.attributes[1].write_mode,
            AttributeWriteMode::Required
        );
        assert_eq!(
            schema.attributes[2].write_mode,
            AttributeWriteMode::Defaulted
        );
        let mut transaction = PostgisTransaction {
            client: pool::PooledClient::acquire(&url, false, async { Ok(client) })
                .await
                .unwrap(),
            transport_policy,
            relation,
            schema,
            writable: true,
            reads: pool::Reads::default(),
        };
        let identifiers = transaction
            .insert(
                &QueryContext::new("postgis-generated-insert", 2),
                "geoserver_rs_insert_contract",
                vec![
                    Feature {
                        id: "temporary-1".to_owned(),
                        values: BTreeMap::from([(
                            "name".to_owned(),
                            Value::String("first".to_owned()),
                        )]),
                    },
                    Feature {
                        id: "temporary-2".to_owned(),
                        values: BTreeMap::from([(
                            "name".to_owned(),
                            Value::String("second".to_owned()),
                        )]),
                    },
                ],
            )
            .await
            .unwrap();
        assert_eq!(identifiers, ["1", "2"]);
        let count: i64 = transaction
            .client
            .query_one(
                "SELECT count(*) FROM pg_temp.geoserver_rs_insert_contract",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(count, 2);
        Box::new(transaction).rollback().await.unwrap();
    }

    #[tokio::test]
    #[ignore = "requires POSTGIS_URL; uses transaction-scoped advisory locks and a cancellable sleep"]
    async fn integration_postgis_classifies_deadlock_and_cancels_mid_statement() {
        let url = std::env::var("POSTGIS_URL").expect("POSTGIS_URL must be present");
        let (first, _) = connect_cleartext_test_client(&url).await.unwrap();
        let (second, _) = connect_cleartext_test_client(&url).await.unwrap();
        first.batch_execute("BEGIN").await.unwrap();
        second.batch_execute("BEGIN").await.unwrap();
        let first_key = 7_214_011_i64;
        let second_key = 7_214_012_i64;
        first
            .query_one("SELECT pg_advisory_xact_lock($1)", &[&first_key])
            .await
            .unwrap();
        second
            .query_one("SELECT pg_advisory_xact_lock($1)", &[&second_key])
            .await
            .unwrap();
        let first_parameters: [&(dyn ToSql + Sync); 1] = [&second_key];
        let second_parameters: [&(dyn ToSql + Sync); 1] = [&first_key];
        let first_wait = first.query_one("SELECT pg_advisory_xact_lock($1)", &first_parameters);
        let second_wait = second.query_one("SELECT pg_advisory_xact_lock($1)", &second_parameters);
        let (first_result, second_result) = tokio::join!(first_wait, second_wait);
        let errors = [first_result.err(), second_result.err()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>();
        assert_eq!(errors.len(), 1);
        assert_eq!(
            classify_transaction_error(&errors[0]),
            StoreError::TransactionConflict
        );
        let _ = first.batch_execute("ROLLBACK").await;
        let _ = second.batch_execute("ROLLBACK").await;

        let (client, transport_policy) = connect_cleartext_test_client(&url).await.unwrap();
        client.batch_execute("BEGIN").await.unwrap();
        let context = QueryContext::new("postgis-mid-statement-cancel", 1);
        let cancellation = context.cancellation.clone();
        let cancel = tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            cancellation.cancel();
        });
        let plan = MutationPlan {
            sql: "SELECT pg_sleep(30)".to_owned(),
            parameters: Vec::new(),
        };
        assert_eq!(
            execute_mutation(&client, transport_policy, &context, &plan).await,
            Err(StoreError::Cancelled)
        );
        cancel.await.unwrap();
        let _ = client.batch_execute("ROLLBACK").await;

        client
            .batch_execute(
                "CREATE TEMP TABLE geoserver_rs_pending_query (id bigint PRIMARY KEY, name text NOT NULL, opened date, observed_at timestamptz, geom geometry(Point,4326) NOT NULL); INSERT INTO geoserver_rs_pending_query VALUES (1, 'pending', NULL, NULL, ST_SetSRID(ST_MakePoint(127.0,37.0),4326)); CREATE TEMP VIEW geoserver_rs_pending_query_view AS SELECT id, name, opened, observed_at, geom FROM geoserver_rs_pending_query WHERE pg_sleep(30) IS NULL",
            )
            .await
            .unwrap();
        let temporary_schema: String = client
            .query_one(
                "SELECT nspname FROM pg_catalog.pg_namespace WHERE oid = pg_my_temp_schema()",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        let relation =
            Relation::new(&temporary_schema, "geoserver_rs_pending_query_view", "id").unwrap();
        let context = QueryContext::new("postgis-pre-stream-cancel", 1);
        let cancellation = context.cancellation.clone();
        let cancel = tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            cancellation.cancel();
        });
        assert_eq!(
            execute_query(
                &client,
                transport_policy,
                &relation,
                &schema(),
                &context,
                Query {
                    type_name: "roads".to_owned(),
                    properties: None,
                    predicate: None,
                    bbox: None,
                    sort: Vec::new(),
                    offset: 0,
                    limit: None,
                },
            )
            .await
            .map(|_| ()),
            Err(StoreError::Cancelled)
        );
        cancel.await.unwrap();
    }

    fn assert_transaction_capabilities(store: &PostgisStore) {
        let capabilities = store.capabilities();
        assert!(capabilities.supports(Capability::Transactions));
        assert!(capabilities.supports(Capability::Update));
        assert!(capabilities.supports(Capability::Delete));
        assert!(capabilities.supports(Capability::Insert));
    }

    #[test]
    fn classifies_retryable_transaction_conflicts_without_backend_text() {
        assert_eq!(
            classify_transaction_code(Some(&SqlState::T_R_SERIALIZATION_FAILURE)),
            StoreError::TransactionConflict
        );
        assert_eq!(
            classify_transaction_code(Some(&SqlState::T_R_DEADLOCK_DETECTED)),
            StoreError::TransactionConflict
        );
        assert_eq!(
            classify_transaction_code(Some(&SqlState::UNIQUE_VIOLATION)),
            StoreError::TransactionFailed
        );
        assert_eq!(
            classify_transaction_code(None),
            StoreError::TransactionFailed
        );
    }

    #[test]
    fn instants_are_read_as_utc() {
        for (text, wanted) in [
            ("2020-01-01 09:00:00+09", "2020-01-01T00:00:00Z"),
            ("2020-01-01 05:30:00.25+05:30", "2020-01-01T00:00:00.250Z"),
            ("2019-12-31 19:00:00-05", "2020-01-01T00:00:00Z"),
            ("infinity", "infinity"),
        ] {
            assert_eq!(utc_time(text.to_owned()), wanted);
        }
    }

    fn value_literal(value: &Value) -> Option<Literal> {
        match value {
            Value::Boolean(value) => Some(Literal::Boolean(*value)),
            Value::Int32(value) => Some(Literal::Int64(i64::from(*value))),
            Value::Int64(value) => Some(Literal::Int64(*value)),
            Value::Float64(value) if value.is_finite() => Some(Literal::Float64(*value)),
            Value::Decimal(value) => Some(Literal::Decimal(value.clone())),
            Value::String(value) | Value::Date(value) | Value::DateTime(value) => {
                Some(Literal::String(value.clone()))
            }
            _ => None,
        }
    }

    fn synthetic_literal(data_type: DataType) -> Option<Literal> {
        match data_type {
            DataType::Boolean => Some(Literal::Boolean(false)),
            DataType::Int32 | DataType::Int64 => Some(Literal::Int64(0)),
            DataType::Float64 => Some(Literal::Float64(0.0)),
            DataType::Decimal => Some(Literal::Decimal("0".parse().ok()?)),
            DataType::String => Some(Literal::String("__geoserver_rs_no_match__".to_owned())),
            DataType::Date => Some(Literal::String("0001-01-01".to_owned())),
            DataType::DateTime => Some(Literal::String("0001-01-01T00:00:00Z".to_owned())),
            _ => None,
        }
    }
}
