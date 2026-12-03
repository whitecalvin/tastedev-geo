#![doc = "Read-only `GeoPackage` vector data-store adapter."]
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, NaiveDateTime};
use quick_xml::{Reader, XmlVersion, events::Event};
use rusqlite::{
    Connection, OpenFlags, OptionalExtension, params, params_from_iter, types::Value as SqlValue,
    types::ValueRef,
};
use serde::{Deserialize, de::IgnoredAny};
use tastegeo_crs::CrsId;
use tastegeo_datastore_api::local_source::{
    LocalSourceFingerprint, LocalSourceSnapshot, MAX_PINNED_BYTES,
};
use tastegeo_datastore_api::{
    AttributeDescriptor, Capabilities, Capability, Comparison, DataType, Feature, FeatureStream,
    FeatureType, Literal, Predicate, Query, QueryContext, SchemaTypeHint, SchemaTypeHints,
    SortDirection, StoreError, Transaction, TransactionMode, Value, VectorStore,
    is_valid_date_literal, is_valid_datetime_literal,
};
use tastegeo_geometry::{Geometry, GeometryLimits, OutputDimension, from_wkb_structural};
use tokio_stream::wrappers::ReceiverStream;

pub const COMPONENT: &str = "store_geopackage";
mod editing;
pub use editing::EditableGeoPackageStore;
const MAX_SCALAR_BYTES: usize = 8 * 1024 * 1024;
const MAX_ROW_BYTES: usize = 12 * 1024 * 1024;
const MAX_ATTRIBUTES: usize = 1_024;
const MAX_FEATURE_TYPES: usize = 256;
const MAX_CONTENT_ROWS: usize = 1_024;
const MAX_EXTENSION_ROWS: usize = 1_024;
const MAX_EXTENSION_DEFINITION_BYTES: usize = 4_096;
const MAX_CRS_WKT_BYTES: usize = 64 * 1024;
const MAX_CRS_WKT_DEPTH: usize = 64;
const MAX_SRS_ROWS: usize = 10_000;
const MAX_SCHEMA_ROWS: usize = 10_000;
const MAX_SCHEMA_TEXT_BYTES: usize = 4_096;
const MAX_METADATA_ROWS: usize = 10_000;
const MAX_METADATA_BYTES: usize = 8 * 1024 * 1024;
const MAX_METADATA_JSON_DEPTH: usize = 128;
const MAX_METADATA_JSON_TOKENS: usize = 100_000;
const MAX_METADATA_XML_DEPTH: usize = 128;
const MAX_METADATA_XML_NODES: usize = 100_000;
const MAX_METADATA_XML_ATTRIBUTES: usize = 256;
const MAX_TILE_MATRIX_ROWS: usize = 10_000;
const MAX_TILE_ROWS: usize = 100_000;
const MAX_ATTRIBUTE_ROWS: usize = 100_000;
const MAX_TILE_BYTES: usize = 16 * 1024 * 1024;
const MAX_TILE_DECODE_BYTES: usize = 64 * 1024 * 1024;
const MIN_USER_VERSION: u32 = 10_000;
const MAX_USER_VERSION: u32 = 10_499;
const MAX_RTREE_HINT_ROWS: usize = 100_000;
const MAX_RTREE_HINT_BYTES: usize = 256 * 1024 * 1024;
const INTEGRITY_PROGRESS_OPS: i32 = 1_000;
const MAX_INTEGRITY_PROGRESS_CALLS: usize = 50_000;
const MAX_INTEGRITY_DURATION: Duration = Duration::from_secs(5);

type DiscoveredSchemas = (
    BTreeMap<String, FeatureType>,
    BTreeMap<String, String>,
    BTreeMap<String, GeoPackageGeometryMetadata>,
    BTreeMap<String, String>,
    BTreeMap<String, BTreeMap<String, GeoPackageValueConstraint>>,
    BTreeSet<String>,
);
type Inspected = (DiscoveredSchemas, BTreeSet<String>);
type ValidatedFiles = VecDeque<(LocalSourceFingerprint, Inspected)>;

const MAX_VALIDATED_FILES: usize = 256;

/// What validation found in recently opened files: every catalog change reopens every store, and
/// an unchanged file need not be validated again.
fn validated_files() -> std::sync::MutexGuard<'static, ValidatedFiles> {
    static FILES: std::sync::Mutex<ValidatedFiles> = std::sync::Mutex::new(VecDeque::new());
    FILES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

type ColumnMetadata = (String, String, bool, i64);
type CoreColumnMetadata = (String, String, bool, Option<String>, i64);
type RTreeRow = (
    Option<i64>,
    Option<f64>,
    Option<f64>,
    Option<f64>,
    Option<f64>,
);

#[derive(Debug, Clone, Copy)]
struct CoreColumnDefinition {
    name: &'static str,
    declared_type: &'static str,
    not_null: bool,
    primary_key: i64,
    default: Option<&'static str>,
}

const EXTENSION_COLUMNS: &[CoreColumnDefinition] = &[
    core_column("table_name", "TEXT", false, 0, None),
    core_column("column_name", "TEXT", false, 0, None),
    core_column("extension_name", "TEXT", true, 0, None),
    core_column("definition", "TEXT", true, 0, None),
    core_column("scope", "TEXT", true, 0, None),
];
const DATA_COLUMNS_COLUMNS: &[CoreColumnDefinition] = &[
    core_column("table_name", "TEXT", true, 1, None),
    core_column("column_name", "TEXT", true, 2, None),
    core_column("name", "TEXT", false, 0, None),
    core_column("title", "TEXT", false, 0, None),
    core_column("description", "TEXT", false, 0, None),
    core_column("mime_type", "TEXT", false, 0, None),
    core_column("constraint_name", "TEXT", false, 0, None),
];
const DATA_CONSTRAINT_COLUMNS: &[CoreColumnDefinition] = &[
    core_column("constraint_name", "TEXT", true, 0, None),
    core_column("constraint_type", "TEXT", true, 0, None),
    core_column("value", "TEXT", false, 0, None),
    core_column("min", "NUMERIC", false, 0, None),
    core_column("min_is_inclusive", "BOOLEAN", false, 0, None),
    core_column("max", "NUMERIC", false, 0, None),
    core_column("max_is_inclusive", "BOOLEAN", false, 0, None),
    core_column("description", "TEXT", false, 0, None),
];
const LEGACY_DATA_CONSTRAINT_COLUMNS: &[CoreColumnDefinition] = &[
    core_column("constraint_name", "TEXT", true, 0, None),
    core_column("constraint_type", "TEXT", true, 0, None),
    core_column("value", "TEXT", false, 0, None),
    core_column("min", "NUMERIC", false, 0, None),
    core_column("minIsInclusive", "BOOLEAN", false, 0, None),
    core_column("max", "NUMERIC", false, 0, None),
    core_column("maxIsInclusive", "BOOLEAN", false, 0, None),
    core_column("description", "TEXT", false, 0, None),
];
const METADATA_COLUMNS: &[CoreColumnDefinition] = &[
    core_column("id", "INTEGER", false, 1, None),
    core_column("md_scope", "TEXT", true, 0, Some("'dataset'")),
    core_column("md_standard_uri", "TEXT", true, 0, None),
    core_column("mime_type", "TEXT", true, 0, Some("'text/xml'")),
    core_column("metadata", "TEXT", true, 0, Some("''")),
];
const METADATA_REFERENCE_COLUMNS: &[CoreColumnDefinition] = &[
    core_column("reference_scope", "TEXT", true, 0, None),
    core_column("table_name", "TEXT", false, 0, None),
    core_column("column_name", "TEXT", false, 0, None),
    core_column("row_id_value", "INTEGER", false, 0, None),
    core_column(
        "timestamp",
        "DATETIME",
        true,
        0,
        Some("strftime('%Y-%m-%dT%H:%M:%fZ','now')"),
    ),
    core_column("md_file_id", "INTEGER", true, 0, None),
    core_column("md_parent_id", "INTEGER", false, 0, None),
];
const TILE_MATRIX_SET_COLUMNS: &[CoreColumnDefinition] = &[
    core_column("table_name", "TEXT", true, 1, None),
    core_column("srs_id", "INTEGER", true, 0, None),
    core_column("min_x", "DOUBLE", true, 0, None),
    core_column("min_y", "DOUBLE", true, 0, None),
    core_column("max_x", "DOUBLE", true, 0, None),
    core_column("max_y", "DOUBLE", true, 0, None),
];
const TILE_MATRIX_COLUMNS: &[CoreColumnDefinition] = &[
    core_column("table_name", "TEXT", true, 1, None),
    core_column("zoom_level", "INTEGER", true, 2, None),
    core_column("matrix_width", "INTEGER", true, 0, None),
    core_column("matrix_height", "INTEGER", true, 0, None),
    core_column("tile_width", "INTEGER", true, 0, None),
    core_column("tile_height", "INTEGER", true, 0, None),
    core_column("pixel_x_size", "DOUBLE", true, 0, None),
    core_column("pixel_y_size", "DOUBLE", true, 0, None),
];

#[derive(Debug, Clone, Copy, PartialEq)]
enum GeoPackageValueConstraint {
    None,
    Boolean,
    IntegerRange { minimum: i64, maximum: i64 },
    Float32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GeoPackageGeometryType {
    Geometry,
    Point,
    LineString,
    Polygon,
    MultiPoint,
    MultiLineString,
    MultiPolygon,
    GeometryCollection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GeoPackageZRequirement {
    Prohibited,
    Mandatory,
    Optional,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct GeoPackageGeometryMetadata {
    geometry_type: GeoPackageGeometryType,
    crs: CrsId,
    srid: u32,
    z: GeoPackageZRequirement,
}

#[derive(Debug, Clone)]
pub struct GeoPackageStore {
    path: PathBuf,
    source: tastegeo_datastore_api::local_source::LocalSourceSnapshot,
    schemas: BTreeMap<String, FeatureType>,
    geometry_columns: BTreeMap<String, String>,
    geometry_metadata: BTreeMap<String, GeoPackageGeometryMetadata>,
    id_columns: BTreeMap<String, String>,
    expose_primary_keys: bool,
    optional_public_primary_keys: BTreeSet<String>,
    value_constraints: BTreeMap<String, BTreeMap<String, GeoPackageValueConstraint>>,
    rtree_hints: BTreeSet<String>,
}

impl GeoPackageStore {
    /// Opens and validates a regular `.gpkg` file without write permissions.
    ///
    /// # Errors
    /// Returns a stable schema/backend error for invalid paths or containers.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StoreError> {
        Self::open_with(path.as_ref(), false)
    }

    /// Like [`Self::open`], always reading a private copy: the source is edited while it is served.
    fn open_copy(path: &Path) -> Result<Self, StoreError> {
        Self::open_with(path, true)
    }

    fn open_with(path: &Path, copy: bool) -> Result<Self, StoreError> {
        if !path.is_file()
            || !path
                .extension()
                .is_some_and(|value| value.eq_ignore_ascii_case("gpkg"))
        {
            return Err(StoreError::InvalidSchema);
        }
        let path = path.canonicalize().map_err(|_| StoreError::Backend)?;
        let required = std::slice::from_ref(&path);
        let sidecars = side_files(&path);
        let large = path.metadata().map_err(|_| StoreError::Backend)?.len() > MAX_PINNED_BYTES;
        let source = if copy || has_pending_pages(&path) {
            LocalSourceSnapshot::capture(required, &sidecars)?
        } else {
            LocalSourceSnapshot::for_reading(required, &sidecars)?
        };
        let path = source.reader_path(&path)?;
        let fingerprint = source.fingerprint();
        let known = validated_files()
            .iter()
            .find(|(key, _)| *key == fingerprint)
            .map(|(_, value)| value.clone());
        let (
            (
                schemas,
                geometry_columns,
                geometry_metadata,
                id_columns,
                value_constraints,
                rtree_hints,
            ),
            optional_public_primary_keys,
        ) = if let Some(known) = known {
            known
        } else {
            let found = Self::inspect(&path, large)?;
            let mut files = validated_files();
            if files.len() == MAX_VALIDATED_FILES {
                files.pop_front();
            }
            files.push_back((fingerprint, found.clone()));
            found
        };
        Ok(Self {
            path,
            source,
            schemas,
            geometry_columns,
            geometry_metadata,
            id_columns,
            expose_primary_keys: true,
            optional_public_primary_keys,
            value_constraints,
            rtree_hints,
        })
    }

    /// Validates the container. Large files skip the checks that read every page or
    /// decode every row: they take minutes, and `SQLite` reports damage when it meets it.
    fn inspect(path: &Path, large: bool) -> Result<Inspected, StoreError> {
        let mut connection = read_only(path)?;
        validate_container_header(&connection)?;
        if !large {
            validate_file_integrity(&mut connection)?;
        }
        let discovered = discover(&connection, large)?;
        if discovered.0.is_empty() {
            return Err(StoreError::InvalidSchema);
        }
        // JDBC reports the declared NOT NULL bit, independently of the
        // implicit non-null rowid/primary-key constraint used for feature IDs.
        let mut optional_public_primary_keys = BTreeSet::new();
        for (table, identifier) in &discovered.3 {
            let optional = connection
                .query_row(
                    r#"SELECT "notnull" = 0 FROM pragma_table_info(?1) WHERE name = ?2"#,
                    params![table, identifier],
                    |row| row.get::<_, bool>(0),
                )
                .map_err(|_| StoreError::InvalidSchema)?;
            if optional || has_auto_increment_key(&connection, table)? {
                optional_public_primary_keys.insert(table.clone());
            }
        }
        Ok((discovered, optional_public_primary_keys))
    }

    /// Selects whether the storage identifier is also a public feature attribute.
    /// Feature IDs keep using the internal identifier in either mode.
    #[must_use]
    pub fn with_primary_keys_exposed(mut self, exposed: bool) -> Self {
        self.expose_primary_keys = exposed;
        self
    }

    fn public_schema(&self, schema: &FeatureType) -> FeatureType {
        let mut schema = schema.clone();
        if let Some(identifier) = self.id_columns.get(&schema.name) {
            if self.expose_primary_keys {
                // Match JDBC declared nullability, while keeping the physical
                // schema and FID constraints intact.
                if let Some(attribute) = schema
                    .attributes
                    .iter_mut()
                    .find(|attribute| attribute.name == *identifier)
                {
                    attribute.nullable = self.optional_public_primary_keys.contains(&schema.name);
                }
            } else {
                schema
                    .attributes
                    .retain(|attribute| attribute.name != *identifier);
            }
        }
        schema
    }

    fn query_type_metadata(
        &self,
        type_name: &str,
    ) -> Result<(Option<(String, GeoPackageGeometryMetadata)>, String), StoreError> {
        let geometry = match (
            self.geometry_columns.get(type_name),
            self.geometry_metadata.get(type_name),
        ) {
            (Some(column), Some(metadata)) => Some((column.clone(), *metadata)),
            (None, None) => None,
            _ => return Err(StoreError::InvalidSchema),
        };
        let id_column = self
            .id_columns
            .get(type_name)
            .ok_or(StoreError::InvalidSchema)?
            .clone();
        Ok((geometry, id_column))
    }
}

/// The `SQLite` side files of a container (`-wal`, `-journal`).
fn side_files(path: &Path) -> [PathBuf; 2] {
    ["-wal", "-journal"].map(|suffix| {
        let mut name = path.as_os_str().to_os_string();
        name.push(suffix);
        PathBuf::from(name)
    })
}

/// Whether a side file holds pages that belong to the container.
fn has_pending_pages(path: &Path) -> bool {
    side_files(path)
        .iter()
        .any(|file| file.metadata().is_ok_and(|metadata| metadata.len() > 0))
}

/// Opens a container that does not change while it is read. `immutable` keeps `SQLite` from
/// creating `-wal` and `-shm` files next to a source that is read in place.
fn read_only(path: &Path) -> Result<Connection, StoreError> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let uri = url::Url::from_file_path(path)
        .ok()
        .filter(|uri| uri.host().is_none() && !has_pending_pages(path));
    let connection = match uri {
        Some(uri) => Connection::open_with_flags(
            format!("{uri}?immutable=1"),
            flags | OpenFlags::SQLITE_OPEN_URI,
        ),
        None => Connection::open_with_flags(path, flags),
    }
    .map_err(|_| StoreError::Backend)?;
    connection
        .pragma_update(None, "query_only", true)
        .and_then(|()| connection.pragma_update(None, "trusted_schema", false))
        .and_then(|()| connection.pragma_update(None, "foreign_keys", true))
        .map_err(|_| StoreError::Backend)?;
    Ok(connection)
}

fn validate_container_header(connection: &Connection) -> Result<(), StoreError> {
    let id: u32 = connection
        .query_row("PRAGMA application_id", [], |row| row.get(0))
        .map_err(|_| StoreError::Backend)?;
    let version: u32 = connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|_| StoreError::Backend)?;
    if id == 0x4750_4B47 && (MIN_USER_VERSION..=MAX_USER_VERSION).contains(&version) {
        Ok(())
    } else {
        Err(StoreError::InvalidSchema)
    }
}

fn validate_file_integrity(connection: &mut Connection) -> Result<(), StoreError> {
    validate_file_integrity_with_budget(
        connection,
        INTEGRITY_PROGRESS_OPS,
        MAX_INTEGRITY_PROGRESS_CALLS,
        MAX_INTEGRITY_DURATION,
    )
}

fn validate_file_integrity_with_budget(
    connection: &mut Connection,
    progress_ops: i32,
    max_progress_calls: usize,
    max_duration: Duration,
) -> Result<(), StoreError> {
    let progress_calls = Arc::new(AtomicUsize::new(0));
    let observed_calls = Arc::clone(&progress_calls);
    let started = Instant::now();
    connection
        .progress_handler(
            progress_ops,
            Some(move || {
                observed_calls.fetch_add(1, Ordering::Relaxed) >= max_progress_calls
                    || started.elapsed() >= max_duration
            }),
        )
        .map_err(|_| StoreError::Backend)?;
    let result = (|| {
        let integrity = connection
            .query_row("PRAGMA integrity_check(1)", [], |row| {
                row.get::<_, String>(0)
            })
            .map_err(|_| StoreError::Backend)?;
        if integrity != "ok" {
            return Err(StoreError::InvalidSchema);
        }
        let foreign_key_violation = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM pragma_foreign_key_check LIMIT 1)",
                [],
                |row| row.get::<_, bool>(0),
            )
            .map_err(|_| StoreError::Backend)?;
        if foreign_key_violation {
            Err(StoreError::InvalidSchema)
        } else {
            Ok(())
        }
    })();
    let cleared = connection
        .progress_handler(0, None::<fn() -> bool>)
        .map_err(|_| StoreError::Backend);
    result.and(cleared)
}

fn discover(connection: &Connection, large: bool) -> Result<DiscoveredSchemas, StoreError> {
    validate_metadata_contracts(connection)?;
    let mut discovered = discover_feature_schemas(connection)?;
    discover_attribute_schemas(connection, &mut discovered)?;
    discovered.5 = discover_validated_rtree_hints(
        connection,
        &discovered.1,
        &discovered.2,
        &discovered.3,
        large,
    )?;
    Ok(discovered)
}

fn validate_metadata_contracts(connection: &Connection) -> Result<(), StoreError> {
    validate_core_table_definitions(connection)?;
    validate_required_srs_records(connection)?;
    validate_contents_rows(connection)?;
    validate_extensions(connection)?;
    validate_attribute_tables(connection)?;
    validate_tile_metadata(connection)?;
    validate_crs_wkt_extension(connection)?;
    validate_rtree_extensions(connection)?;
    validate_schema_extension(connection)?;
    validate_metadata_extension(connection)?;
    validate_feature_metadata_references(connection)
}

fn discover_feature_schemas(connection: &Connection) -> Result<DiscoveredSchemas, StoreError> {
    let mut statement = connection
        .prepare(
            "SELECT c.table_name, g.column_name, g.geometry_type_name, c.srs_id, g.srs_id, g.z, g.m, c.last_change FROM gpkg_contents c \
             JOIN gpkg_geometry_columns g ON g.table_name = c.table_name \
             WHERE c.data_type = 'features' ORDER BY c.table_name",
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    let metadata = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, i64>(5)?,
                row.get::<_, i64>(6)?,
                row.get::<_, String>(7)?,
            ))
        })
        .map_err(|_| StoreError::InvalidSchema)?;
    let mut schemas = BTreeMap::new();
    let mut geometry_columns = BTreeMap::new();
    let mut geometry_metadata = BTreeMap::new();
    let mut id_columns = BTreeMap::new();
    let mut value_constraints = BTreeMap::new();
    for (index, item) in metadata.take(MAX_FEATURE_TYPES + 1).enumerate() {
        if index == MAX_FEATURE_TYPES {
            return Err(StoreError::InvalidSchema);
        }
        let (
            table,
            geometry_column,
            geometry_type,
            contents_srid,
            geometry_srid,
            z,
            m,
            last_change,
        ) = item.map_err(|_| StoreError::InvalidSchema)?;
        portable_identifier(&table)?;
        portable_identifier(&geometry_column)?;
        if schemas.contains_key(&table) {
            return Err(StoreError::InvalidSchema);
        }
        let column_metadata = discover_columns(connection, &table)?;
        let primary_keys = column_metadata
            .iter()
            .filter(|(_, _, _, primary_key)| *primary_key > 0)
            .collect::<Vec<_>>();
        if primary_keys.len() != 1 || !primary_keys[0].1.trim().eq_ignore_ascii_case("INTEGER") {
            return Err(StoreError::InvalidSchema);
        }
        let id_column = primary_keys[0].0.clone();
        validate_rowid_alias(connection, &table)?;
        if geometry_type != geometry_type.to_ascii_uppercase() {
            return Err(StoreError::InvalidSchema);
        }
        let (descriptors, table_constraints) = build_descriptors(
            column_metadata,
            Some((&geometry_column, geometry_type.as_str())),
        )?;
        let (srid, crs) = validate_srs_metadata(connection, contents_srid, geometry_srid)?;
        let z = parse_z_requirement(z)?;
        if m != 0 {
            return Err(StoreError::InvalidSchema);
        }
        if !is_valid_geopackage_datetime(&last_change) {
            return Err(StoreError::InvalidSchema);
        }
        let schema = FeatureType {
            name: table.clone(),
            attributes: descriptors,
            geometry_attribute: Some(geometry_column.clone()),
            crs: Some(crs),
        };
        schema.validate()?;
        geometry_columns.insert(table.clone(), geometry_column);
        geometry_metadata.insert(
            table.clone(),
            GeoPackageGeometryMetadata {
                geometry_type: parse_geometry_type(&geometry_type)?,
                crs,
                srid,
                z,
            },
        );
        id_columns.insert(table.clone(), id_column);
        value_constraints.insert(table.clone(), table_constraints);
        schemas.insert(table, schema);
    }
    Ok((
        schemas,
        geometry_columns,
        geometry_metadata,
        id_columns,
        value_constraints,
        BTreeSet::new(),
    ))
}

fn discover_attribute_schemas(
    connection: &Connection,
    discovered: &mut DiscoveredSchemas,
) -> Result<(), StoreError> {
    let mut statement = connection
        .prepare(
            "SELECT table_name FROM gpkg_contents
             WHERE data_type='attributes' ORDER BY table_name",
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    let tables = statement
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|_| StoreError::InvalidSchema)?;
    for table in tables {
        let table = table.map_err(|_| StoreError::InvalidSchema)?;
        if discovered.0.len() >= MAX_FEATURE_TYPES || discovered.0.contains_key(&table) {
            return Err(StoreError::InvalidSchema);
        }
        portable_identifier(&table)?;
        let columns = discover_columns(connection, &table)?;
        let object_type = connection
            .query_row(
                "SELECT type FROM pragma_table_list
                 WHERE schema='main' AND name=?1 AND type IN ('table','view')",
                [&table],
                |row| row.get::<_, String>(0),
            )
            .map_err(|_| StoreError::InvalidSchema)?;
        let id_column = if object_type == "table" {
            columns
                .iter()
                .find(|(_, _, _, primary_key)| *primary_key > 0)
                .map(|(name, ..)| name.clone())
                .ok_or(StoreError::InvalidSchema)?
        } else {
            columns
                .first()
                .map(|(name, ..)| name.clone())
                .ok_or(StoreError::InvalidSchema)?
        };
        let (attributes, constraints) = build_descriptors(columns, None)?;
        let schema = FeatureType {
            name: table.clone(),
            attributes,
            geometry_attribute: None,
            crs: None,
        };
        schema.validate()?;
        discovered.3.insert(table.clone(), id_column);
        discovered.4.insert(table.clone(), constraints);
        discovered.0.insert(table, schema);
    }
    Ok(())
}

fn validate_core_table_definitions(connection: &Connection) -> Result<(), StoreError> {
    const SPATIAL_REF_SYS: &[CoreColumnDefinition] = &[
        core_column("srs_name", "TEXT", true, 0, None),
        core_column("srs_id", "INTEGER", false, 1, None),
        core_column("organization", "TEXT", true, 0, None),
        core_column("organization_coordsys_id", "INTEGER", true, 0, None),
        core_column("definition", "TEXT", true, 0, None),
        core_column("description", "TEXT", false, 0, None),
    ];
    const CONTENTS: &[CoreColumnDefinition] = &[
        core_column("table_name", "TEXT", true, 1, None),
        core_column("data_type", "TEXT", true, 0, None),
        core_column("identifier", "TEXT", false, 0, None),
        core_column("description", "TEXT", false, 0, Some("''")),
        core_column(
            "last_change",
            "DATETIME",
            true,
            0,
            Some("strftime('%Y-%m-%dT%H:%M:%fZ','now')"),
        ),
        core_column("min_x", "DOUBLE", false, 0, None),
        core_column("min_y", "DOUBLE", false, 0, None),
        core_column("max_x", "DOUBLE", false, 0, None),
        core_column("max_y", "DOUBLE", false, 0, None),
        core_column("srs_id", "INTEGER", false, 0, None),
    ];
    const GEOMETRY_COLUMNS: &[CoreColumnDefinition] = &[
        core_column("table_name", "TEXT", true, 1, None),
        core_column("column_name", "TEXT", true, 2, None),
        core_column("geometry_type_name", "TEXT", true, 0, None),
        core_column("srs_id", "INTEGER", true, 0, None),
        core_column("z", "TINYINT", true, 0, None),
        core_column("m", "TINYINT", true, 0, None),
    ];
    for (table, expected) in [
        ("gpkg_spatial_ref_sys", SPATIAL_REF_SYS),
        ("gpkg_contents", CONTENTS),
        ("gpkg_geometry_columns", GEOMETRY_COLUMNS),
    ] {
        let object_type = connection
            .query_row(
                "SELECT type FROM pragma_table_list WHERE schema='main' AND name=?1",
                [table],
                |row| row.get::<_, String>(0),
            )
            .map_err(|_| StoreError::InvalidSchema)?;
        if object_type != "table" {
            return Err(StoreError::InvalidSchema);
        }
        validate_core_columns(connection, table, expected)?;
    }
    require_unique_columns(connection, "gpkg_contents", &["identifier"])?;
    require_unique_columns(connection, "gpkg_geometry_columns", &["table_name"])?;
    require_foreign_key(
        connection,
        "gpkg_contents",
        "srs_id",
        "gpkg_spatial_ref_sys",
        "srs_id",
    )?;
    require_foreign_key(
        connection,
        "gpkg_geometry_columns",
        "table_name",
        "gpkg_contents",
        "table_name",
    )?;
    require_foreign_key(
        connection,
        "gpkg_geometry_columns",
        "srs_id",
        "gpkg_spatial_ref_sys",
        "srs_id",
    )?;
    Ok(())
}

const fn core_column(
    name: &'static str,
    declared_type: &'static str,
    not_null: bool,
    primary_key: i64,
    default: Option<&'static str>,
) -> CoreColumnDefinition {
    CoreColumnDefinition {
        name,
        declared_type,
        not_null,
        primary_key,
        default,
    }
}

fn validate_core_columns(
    connection: &Connection,
    table: &str,
    expected: &[CoreColumnDefinition],
) -> Result<(), StoreError> {
    let mut statement = connection
        .prepare(&format!("PRAGMA table_info({})", quote(table)))
        .map_err(|_| StoreError::InvalidSchema)?;
    let columns = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, i64>(3)? != 0,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, i64>(5)?,
            ))
        })
        .map_err(|_| StoreError::InvalidSchema)?
        .take(65)
        .collect::<Result<Vec<CoreColumnMetadata>, _>>()
        .map_err(|_| StoreError::InvalidSchema)?;
    if columns.len() > 64 {
        return Err(StoreError::InvalidSchema);
    }
    for required in expected {
        let Some((_, declared_type, not_null, default, primary_key)) =
            columns.iter().find(|(name, ..)| name == required.name)
        else {
            return Err(StoreError::InvalidSchema);
        };
        let integer_rowid_primary_key =
            required.primary_key == 1 && required.declared_type.eq_ignore_ascii_case("INTEGER");
        if !declared_type
            .trim()
            .eq_ignore_ascii_case(required.declared_type)
            || (!integer_rowid_primary_key && *not_null != required.not_null)
            || *primary_key != required.primary_key
            || !default_matches(default.as_deref(), required.default)
        {
            return Err(StoreError::InvalidSchema);
        }
    }
    Ok(())
}

fn default_matches(actual: Option<&str>, expected: Option<&str>) -> bool {
    match (actual, expected) {
        (None, None) => true,
        (Some(actual), Some(expected)) => {
            let actual = normalize_sql_default(actual);
            let expected = normalize_sql_default(expected);
            actual == expected || actual == format!("({expected})")
        }
        _ => false,
    }
}

fn normalize_sql_default(value: &str) -> String {
    let mut normalized = String::with_capacity(value.len());
    let mut quoted = false;
    for character in value.chars() {
        if character == '\'' {
            quoted = !quoted;
            normalized.push(character);
        } else if quoted {
            normalized.push(character);
        } else if !character.is_ascii_whitespace() {
            normalized.extend(character.to_lowercase());
        }
    }
    normalized
}

fn require_unique_columns(
    connection: &Connection,
    table: &str,
    expected: &[&str],
) -> Result<(), StoreError> {
    let mut statement = connection
        .prepare(&format!("PRAGMA index_list({})", quote(table)))
        .map_err(|_| StoreError::InvalidSchema)?;
    let indexes = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(1)?, row.get::<_, i64>(2)? != 0))
        })
        .map_err(|_| StoreError::InvalidSchema)?;
    for index in indexes {
        let (name, unique) = index.map_err(|_| StoreError::InvalidSchema)?;
        if unique {
            let mut columns = connection
                .prepare("SELECT name FROM pragma_index_info(?1) ORDER BY seqno")
                .map_err(|_| StoreError::InvalidSchema)?;
            let names = columns
                .query_map([name], |row| row.get::<_, String>(0))
                .map_err(|_| StoreError::InvalidSchema)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| StoreError::InvalidSchema)?;
            if names
                .iter()
                .map(String::as_str)
                .eq(expected.iter().copied())
            {
                return Ok(());
            }
        }
    }
    Err(StoreError::InvalidSchema)
}

fn require_foreign_key(
    connection: &Connection,
    table: &str,
    from: &str,
    target_table: &str,
    target_column: &str,
) -> Result<(), StoreError> {
    let mut statement = connection
        .prepare(&format!("PRAGMA foreign_key_list({})", quote(table)))
        .map_err(|_| StoreError::InvalidSchema)?;
    let keys = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, String>(6)?,
                row.get::<_, String>(7)?,
            ))
        })
        .map_err(|_| StoreError::InvalidSchema)?;
    for key in keys {
        let (target, source, column, on_update, on_delete, match_kind) =
            key.map_err(|_| StoreError::InvalidSchema)?;
        if target == target_table
            && source == from
            && column == target_column
            && on_update == "NO ACTION"
            && on_delete == "NO ACTION"
            && match_kind == "NONE"
        {
            return Ok(());
        }
    }
    Err(StoreError::InvalidSchema)
}

fn validate_required_srs_records(connection: &Connection) -> Result<(), StoreError> {
    for expected_id in [-1_i64, 0] {
        let (organization, organization_id, definition) = connection
            .query_row(
                "SELECT organization, organization_coordsys_id, definition
                 FROM gpkg_spatial_ref_sys WHERE srs_id=?1",
                [expected_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                },
            )
            .map_err(|_| StoreError::InvalidSchema)?;
        if !organization.eq_ignore_ascii_case("NONE")
            || organization_id != expected_id
            || definition != "undefined"
        {
            return Err(StoreError::InvalidSchema);
        }
    }
    let (organization, organization_id) = connection
        .query_row(
            "SELECT organization, organization_coordsys_id
             FROM gpkg_spatial_ref_sys WHERE srs_id=4326",
            [],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    if organization.eq_ignore_ascii_case("EPSG") && organization_id == 4326 {
        Ok(())
    } else {
        Err(StoreError::InvalidSchema)
    }
}

fn validate_contents_rows(connection: &Connection) -> Result<(), StoreError> {
    let mut statement = connection
        .prepare(
            "SELECT table_name, data_type, last_change, srs_id
             FROM gpkg_contents ORDER BY table_name",
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<i64>>(3)?,
            ))
        })
        .map_err(|_| StoreError::InvalidSchema)?;
    for (index, row) in rows.enumerate() {
        if index == MAX_CONTENT_ROWS {
            return Err(StoreError::InvalidSchema);
        }
        let (table, data_type, last_change, srs_id) = row.map_err(|_| StoreError::InvalidSchema)?;
        if !bounded_metadata_text(&table)
            || !bounded_metadata_text(&data_type)
            || !is_valid_geopackage_datetime(&last_change)
        {
            return Err(StoreError::InvalidSchema);
        }
        let canonical_core_type = data_type.to_ascii_lowercase();
        if matches!(
            canonical_core_type.as_str(),
            "features" | "tiles" | "attributes"
        ) && data_type != canonical_core_type
        {
            return Err(StoreError::InvalidSchema);
        }
        let object_type = connection
            .query_row(
                "SELECT type FROM pragma_table_list
                 WHERE schema='main' AND name=?1 AND type IN ('table','view')",
                [&table],
                |row| row.get::<_, String>(0),
            )
            .map_err(|_| StoreError::InvalidSchema)?;
        if !matches!(object_type.as_str(), "table" | "view") {
            return Err(StoreError::InvalidSchema);
        }
        if let Some(srs_id) = srs_id {
            let exists = connection
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM gpkg_spatial_ref_sys WHERE srs_id=?1)",
                    [srs_id],
                    |row| row.get::<_, bool>(0),
                )
                .map_err(|_| StoreError::InvalidSchema)?;
            if !exists {
                return Err(StoreError::InvalidSchema);
            }
        }
    }
    Ok(())
}

fn bounded_metadata_text(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 256
        && value
            .chars()
            .all(|character| !character.is_control() && character != '\0')
}

fn validate_attribute_tables(connection: &Connection) -> Result<(), StoreError> {
    let mut statement = connection
        .prepare(
            "SELECT table_name FROM gpkg_contents
             WHERE data_type='attributes' ORDER BY table_name",
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    let tables = statement
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|_| StoreError::InvalidSchema)?
        .take(MAX_CONTENT_ROWS + 1)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| StoreError::InvalidSchema)?;
    if tables.len() > MAX_CONTENT_ROWS {
        return Err(StoreError::InvalidSchema);
    }
    for table in tables {
        portable_identifier(&table)?;
        let object_type = connection
            .query_row(
                "SELECT type FROM pragma_table_list
                 WHERE schema='main' AND name=?1 AND type IN ('table','view')",
                [&table],
                |row| row.get::<_, String>(0),
            )
            .map_err(|_| StoreError::InvalidSchema)?;
        let columns = discover_columns(connection, &table)?;
        if columns.is_empty() {
            return Err(StoreError::InvalidSchema);
        }
        for (name, declared, ..) in &columns {
            portable_identifier(name)?;
            if object_type == "table" {
                sqlite_type(declared)?;
            }
        }
        match object_type.as_str() {
            "table" => {
                let primary_keys = columns
                    .iter()
                    .filter(|(_, _, _, primary_key)| *primary_key > 0)
                    .collect::<Vec<_>>();
                if primary_keys.len() != 1
                    || !primary_keys[0].1.trim().eq_ignore_ascii_case("INTEGER")
                {
                    return Err(StoreError::InvalidSchema);
                }
                validate_rowid_alias(connection, &table)?;
            }
            "view" => {
                if !columns[0].1.trim().eq_ignore_ascii_case("INTEGER") {
                    return Err(StoreError::InvalidSchema);
                }
                validate_attribute_view_key(connection, &table, &columns[0].0)?;
            }
            _ => return Err(StoreError::InvalidSchema),
        }
        let row_count = connection
            .query_row(
                &format!("SELECT count(*) FROM {}", quote(&table)),
                [],
                |row| row.get::<_, usize>(0),
            )
            .map_err(|_| StoreError::InvalidSchema)?;
        if row_count > MAX_ATTRIBUTE_ROWS {
            return Err(StoreError::InvalidSchema);
        }
    }
    Ok(())
}

fn validate_attribute_view_key(
    connection: &Connection,
    table: &str,
    key_column: &str,
) -> Result<(), StoreError> {
    let table = quote(table);
    let key = quote(key_column);
    let invalid = connection
        .query_row(
            &format!(
                "SELECT EXISTS(
                    SELECT 1 FROM {table}
                    GROUP BY {key}
                    HAVING typeof({key})!='integer' OR {key} IS NULL OR count(*)>1
                    LIMIT 1)"
            ),
            [],
            |row| row.get::<_, bool>(0),
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    if invalid {
        Err(StoreError::InvalidSchema)
    } else {
        Ok(())
    }
}

#[allow(clippy::too_many_lines)]
fn validate_tile_metadata(connection: &Connection) -> Result<(), StoreError> {
    let mut contents_statement = connection
        .prepare(
            "SELECT table_name, srs_id FROM gpkg_contents
             WHERE data_type='tiles' ORDER BY table_name",
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    let tile_contents = contents_statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, Option<i64>>(1)?))
        })
        .map_err(|_| StoreError::InvalidSchema)?
        .take(MAX_CONTENT_ROWS + 1)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| StoreError::InvalidSchema)?;
    if tile_contents.len() > MAX_CONTENT_ROWS {
        return Err(StoreError::InvalidSchema);
    }
    let tile_contents = tile_contents
        .into_iter()
        .map(|(table, srs_id)| Ok((table, srs_id.ok_or(StoreError::InvalidSchema)?)))
        .collect::<Result<BTreeMap<_, _>, StoreError>>()?;

    let set_object = ordinary_table_state(connection, "gpkg_tile_matrix_set")?;
    let matrix_object = ordinary_table_state(connection, "gpkg_tile_matrix")?;
    if set_object != matrix_object || (!tile_contents.is_empty() && !set_object) {
        return Err(StoreError::InvalidSchema);
    }
    if !set_object {
        return Ok(());
    }

    validate_exact_core_columns(connection, "gpkg_tile_matrix_set", TILE_MATRIX_SET_COLUMNS)?;
    validate_exact_core_columns(connection, "gpkg_tile_matrix", TILE_MATRIX_COLUMNS)?;
    require_foreign_key(
        connection,
        "gpkg_tile_matrix_set",
        "table_name",
        "gpkg_contents",
        "table_name",
    )?;
    require_foreign_key(
        connection,
        "gpkg_tile_matrix_set",
        "srs_id",
        "gpkg_spatial_ref_sys",
        "srs_id",
    )?;
    require_foreign_key(
        connection,
        "gpkg_tile_matrix",
        "table_name",
        "gpkg_contents",
        "table_name",
    )?;

    let mut set_statement = connection
        .prepare(
            "SELECT table_name, srs_id, min_x, min_y, max_x, max_y
             FROM gpkg_tile_matrix_set ORDER BY table_name",
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    let set_rows = set_statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, f64>(2)?,
                row.get::<_, f64>(3)?,
                row.get::<_, f64>(4)?,
                row.get::<_, f64>(5)?,
            ))
        })
        .map_err(|_| StoreError::InvalidSchema)?;
    let mut matrix_sets = BTreeMap::new();
    for (index, row) in set_rows.enumerate() {
        if index == MAX_CONTENT_ROWS {
            return Err(StoreError::InvalidSchema);
        }
        let (table, srs_id, min_x, min_y, max_x, max_y) =
            row.map_err(|_| StoreError::InvalidSchema)?;
        if tile_contents.get(&table) != Some(&srs_id)
            || ![min_x, min_y, max_x, max_y]
                .iter()
                .all(|value| value.is_finite())
            || min_x >= max_x
            || min_y >= max_y
            || matrix_sets
                .insert(table, (min_x, min_y, max_x, max_y))
                .is_some()
        {
            return Err(StoreError::InvalidSchema);
        }
    }
    if matrix_sets.len() != tile_contents.len() {
        return Err(StoreError::InvalidSchema);
    }

    let mut matrix_statement = connection
        .prepare(
            "SELECT table_name, zoom_level, matrix_width, matrix_height,
                    tile_width, tile_height, pixel_x_size, pixel_y_size
             FROM gpkg_tile_matrix ORDER BY table_name, zoom_level",
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    let matrix_rows = matrix_statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, i64>(5)?,
                row.get::<_, f64>(6)?,
                row.get::<_, f64>(7)?,
            ))
        })
        .map_err(|_| StoreError::InvalidSchema)?;
    let mut previous: Option<(String, f64, f64)> = None;
    for (index, row) in matrix_rows.enumerate() {
        if index == MAX_TILE_MATRIX_ROWS {
            return Err(StoreError::InvalidSchema);
        }
        let (table, zoom, matrix_width, matrix_height, tile_width, tile_height, pixel_x, pixel_y) =
            row.map_err(|_| StoreError::InvalidSchema)?;
        let Some((min_x, min_y, max_x, max_y)) = matrix_sets.get(&table).copied() else {
            return Err(StoreError::InvalidSchema);
        };
        let matrix_width = u32::try_from(matrix_width).map_err(|_| StoreError::InvalidSchema)?;
        let matrix_height = u32::try_from(matrix_height).map_err(|_| StoreError::InvalidSchema)?;
        let tile_width = u32::try_from(tile_width).map_err(|_| StoreError::InvalidSchema)?;
        let tile_height = u32::try_from(tile_height).map_err(|_| StoreError::InvalidSchema)?;
        if zoom < 0
            || [matrix_width, matrix_height, tile_width, tile_height].contains(&0)
            || !pixel_x.is_finite()
            || !pixel_y.is_finite()
            || pixel_x <= 0.0
            || pixel_y <= 0.0
            || !approximately_equal(
                max_x - min_x,
                f64::from(matrix_width) * f64::from(tile_width) * pixel_x,
            )
            || !approximately_equal(
                max_y - min_y,
                f64::from(matrix_height) * f64::from(tile_height) * pixel_y,
            )
        {
            return Err(StoreError::InvalidSchema);
        }
        if let Some((previous_table, previous_x, previous_y)) = &previous
            && previous_table == &table
            && (pixel_x > *previous_x || pixel_y > *previous_y)
        {
            return Err(StoreError::InvalidSchema);
        }
        previous = Some((table, pixel_x, pixel_y));
    }
    validate_tile_user_tables(connection, &tile_contents)
}

fn validate_tile_user_tables(
    connection: &Connection,
    tile_contents: &BTreeMap<String, i64>,
) -> Result<(), StoreError> {
    validate_webp_declarations(connection, tile_contents)?;
    validate_zoom_intervals(connection, tile_contents)?;
    for table in tile_contents.keys() {
        let (object_type, without_rowid) = connection
            .query_row(
                "SELECT type, wr FROM pragma_table_list WHERE schema='main' AND name=?1",
                [table],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
            )
            .map_err(|_| StoreError::InvalidSchema)?;
        let columns = tile_user_columns(connection, table)?;
        if columns.len() != 5
            || !columns[0].1.trim().eq_ignore_ascii_case("INTEGER")
            || !columns[1].0.eq("zoom_level")
            || !columns[1].1.trim().eq_ignore_ascii_case("INTEGER")
            || !columns[2].0.eq("tile_column")
            || !columns[2].1.trim().eq_ignore_ascii_case("INTEGER")
            || !columns[3].0.eq("tile_row")
            || !columns[3].1.trim().eq_ignore_ascii_case("INTEGER")
            || !columns[4].0.eq("tile_data")
            || !columns[4].1.trim().eq_ignore_ascii_case("BLOB")
        {
            return Err(StoreError::InvalidSchema);
        }
        match object_type.as_str() {
            "table"
                if without_rowid == 0
                    && columns[0].3 == 1
                    && columns[1..].iter().all(|column| column.2) =>
            {
                validate_rowid_alias(connection, table)?;
            }
            "view" if columns.iter().all(|column| column.3 == 0) => {}
            _ => return Err(StoreError::InvalidSchema),
        }
        validate_tile_user_rows(connection, table, &columns[0].0, object_type == "view")?;
    }
    Ok(())
}

fn validate_zoom_intervals(
    connection: &Connection,
    tile_contents: &BTreeMap<String, i64>,
) -> Result<(), StoreError> {
    let has_extensions = ordinary_table_state(connection, "gpkg_extensions")?;
    let mut other_intervals = BTreeSet::new();
    if has_extensions {
        let mut statement = connection
            .prepare(
                "SELECT table_name, column_name, scope FROM gpkg_extensions
                 WHERE extension_name='gpkg_zoom_other' ORDER BY table_name, column_name",
            )
            .map_err(|_| StoreError::InvalidSchema)?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, Option<String>>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(|_| StoreError::InvalidSchema)?;
        for row in rows {
            let (table, column, scope) = row.map_err(|_| StoreError::InvalidSchema)?;
            let table = table.ok_or(StoreError::InvalidSchema)?;
            if !tile_contents.contains_key(&table)
                || column.as_deref() != Some("tile_data")
                || scope != "read-write"
                || !other_intervals.insert(table)
            {
                return Err(StoreError::InvalidSchema);
            }
        }
    }
    for table in tile_contents.keys() {
        let quoted_table = quote(table);
        let has_tiles = connection
            .query_row(
                &format!("SELECT EXISTS(SELECT 1 FROM {quoted_table} LIMIT 1)"),
                [],
                |row| row.get::<_, bool>(0),
            )
            .map_err(|_| StoreError::InvalidSchema)?;
        if !has_tiles || other_intervals.contains(table) {
            continue;
        }
        let mut statement = connection
            .prepare(
                "SELECT zoom_level, pixel_x_size, pixel_y_size
                 FROM gpkg_tile_matrix WHERE table_name=?1 ORDER BY zoom_level",
            )
            .map_err(|_| StoreError::InvalidSchema)?;
        let rows = statement
            .query_map([table], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, f64>(1)?,
                    row.get::<_, f64>(2)?,
                ))
            })
            .map_err(|_| StoreError::InvalidSchema)?;
        let mut previous: Option<(i64, f64, f64)> = None;
        for row in rows {
            let current = row.map_err(|_| StoreError::InvalidSchema)?;
            if let Some((previous_zoom, previous_x, previous_y)) = previous
                && previous_zoom.checked_add(1) == Some(current.0)
                && (!approximately_equal(previous_x, current.1 * 2.0)
                    || !approximately_equal(previous_y, current.2 * 2.0))
            {
                return Err(StoreError::InvalidSchema);
            }
            previous = Some(current);
        }
    }
    Ok(())
}

fn validate_webp_declarations(
    connection: &Connection,
    tile_contents: &BTreeMap<String, i64>,
) -> Result<(), StoreError> {
    if !ordinary_table_state(connection, "gpkg_extensions")? {
        return Ok(());
    }
    let mut statement = connection
        .prepare(
            "SELECT table_name, column_name, scope FROM gpkg_extensions
             WHERE extension_name='gpkg_webp' ORDER BY table_name, column_name",
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, Option<String>>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, String>(2)?,
            ))
        })
        .map_err(|_| StoreError::InvalidSchema)?;
    for row in rows {
        let (table, column, scope) = row.map_err(|_| StoreError::InvalidSchema)?;
        if !table
            .as_ref()
            .is_some_and(|table| tile_contents.contains_key(table))
            || column.as_deref() != Some("tile_data")
            || scope != "read-write"
        {
            return Err(StoreError::InvalidSchema);
        }
    }
    Ok(())
}

fn tile_user_columns(
    connection: &Connection,
    table: &str,
) -> Result<Vec<ColumnMetadata>, StoreError> {
    let mut statement = connection
        .prepare(&format!("PRAGMA table_info({})", quote(table)))
        .map_err(|_| StoreError::InvalidSchema)?;
    statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, i64>(3)? != 0,
                row.get::<_, i64>(5)?,
            ))
        })
        .map_err(|_| StoreError::InvalidSchema)?
        .take(7)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| StoreError::InvalidSchema)
}

fn validate_tile_user_rows(
    connection: &Connection,
    table: &str,
    key_column: &str,
    is_view: bool,
) -> Result<(), StoreError> {
    let quoted_table = quote(table);
    let row_count = connection
        .query_row(&format!("SELECT count(*) FROM {quoted_table}"), [], |row| {
            row.get::<_, usize>(0)
        })
        .map_err(|_| StoreError::InvalidSchema)?;
    if row_count > MAX_TILE_ROWS {
        return Err(StoreError::InvalidSchema);
    }
    let invalid = connection
        .query_row(
            &format!(
                "SELECT EXISTS(
                    SELECT 1 FROM {quoted_table} t
                    LEFT JOIN gpkg_tile_matrix m
                      ON m.table_name=?1 AND m.zoom_level=t.zoom_level
                    WHERE typeof(t.zoom_level)!='integer'
                       OR typeof(t.tile_column)!='integer'
                       OR typeof(t.tile_row)!='integer'
                       OR typeof(t.tile_data)!='blob'
                       OR length(t.tile_data)=0 OR length(t.tile_data)>?2
                       OR m.table_name IS NULL
                       OR t.tile_column<0 OR t.tile_column>=m.matrix_width
                       OR t.tile_row<0 OR t.tile_row>=m.matrix_height
                    LIMIT 1)"
            ),
            params![
                table,
                i64::try_from(MAX_TILE_BYTES).expect("constant fits i64")
            ],
            |row| row.get::<_, bool>(0),
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    let duplicate_coordinate = connection
        .query_row(
            &format!(
                "SELECT EXISTS(
                    SELECT 1 FROM {quoted_table}
                    GROUP BY zoom_level, tile_column, tile_row
                    HAVING count(*)>1 LIMIT 1)"
            ),
            [],
            |row| row.get::<_, bool>(0),
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    let invalid_view_key = if is_view {
        let key = quote(key_column);
        connection
            .query_row(
                &format!(
                    "SELECT EXISTS(
                        SELECT 1 FROM {quoted_table}
                        GROUP BY {key}
                        HAVING typeof({key})!='integer' OR {key} IS NULL OR count(*)>1
                        LIMIT 1)"
                ),
                [],
                |row| row.get::<_, bool>(0),
            )
            .map_err(|_| StoreError::InvalidSchema)?
    } else {
        false
    };
    if invalid || duplicate_coordinate || invalid_view_key {
        return Err(StoreError::InvalidSchema);
    }
    validate_tile_payloads(connection, table)
}

fn validate_tile_payloads(connection: &Connection, table: &str) -> Result<(), StoreError> {
    let webp_allowed = ordinary_table_state(connection, "gpkg_extensions")?
        && connection
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM gpkg_extensions
                    WHERE extension_name='gpkg_webp'
                      AND table_name=?1
                      AND column_name='tile_data' AND scope='read-write')",
                [table],
                |row| row.get::<_, bool>(0),
            )
            .map_err(|_| StoreError::InvalidSchema)?;
    let quoted_table = quote(table);
    let mut statement = connection
        .prepare(&format!(
            "SELECT t.tile_data, m.tile_width, m.tile_height
             FROM {quoted_table} t JOIN gpkg_tile_matrix m
               ON m.table_name=?1 AND m.zoom_level=t.zoom_level
             ORDER BY t.zoom_level, t.tile_column, t.tile_row"
        ))
        .map_err(|_| StoreError::InvalidSchema)?;
    let mut rows = statement
        .query([table])
        .map_err(|_| StoreError::InvalidSchema)?;
    while let Some(row) = rows.next().map_err(|_| StoreError::InvalidSchema)? {
        let ValueRef::Blob(payload) = row.get_ref(0).map_err(|_| StoreError::InvalidSchema)? else {
            return Err(StoreError::InvalidSchema);
        };
        let width = u32::try_from(
            row.get::<_, i64>(1)
                .map_err(|_| StoreError::InvalidSchema)?,
        )
        .map_err(|_| StoreError::InvalidSchema)?;
        let height = u32::try_from(
            row.get::<_, i64>(2)
                .map_err(|_| StoreError::InvalidSchema)?,
        )
        .map_err(|_| StoreError::InvalidSchema)?;
        if payload.starts_with(b"\x89PNG\r\n\x1a\n") {
            validate_png_tile(payload, width, height)?;
        } else if payload.starts_with(&[0xff, 0xd8]) {
            validate_jpeg_tile(payload, width, height)?;
        } else if webp_allowed && payload.starts_with(b"RIFF") {
            validate_webp_tile(payload, width, height)?;
        } else {
            return Err(StoreError::InvalidSchema);
        }
    }
    Ok(())
}

fn validate_png_tile(payload: &[u8], width: u32, height: u32) -> Result<(), StoreError> {
    let decoder = png::Decoder::new_with_limits(
        payload,
        png::Limits {
            bytes: MAX_TILE_DECODE_BYTES,
        },
    );
    let mut reader = decoder.read_info().map_err(|_| StoreError::InvalidSchema)?;
    if reader.info().width != width || reader.info().height != height {
        return Err(StoreError::InvalidSchema);
    }
    let output_size = reader.output_buffer_size();
    if output_size == 0 || output_size > MAX_TILE_DECODE_BYTES {
        return Err(StoreError::InvalidSchema);
    }
    let mut frame_buffer = vec![0; output_size];
    let output = reader
        .next_frame(&mut frame_buffer)
        .map_err(|_| StoreError::InvalidSchema)?;
    if output.width == width && output.height == height {
        Ok(())
    } else {
        Err(StoreError::InvalidSchema)
    }
}

fn validate_jpeg_tile(payload: &[u8], width: u32, height: u32) -> Result<(), StoreError> {
    let decoded_ceiling = usize::try_from(width)
        .ok()
        .and_then(|width| {
            usize::try_from(height)
                .ok()
                .and_then(|height| width.checked_mul(height))
        })
        .and_then(|pixels| pixels.checked_mul(4));
    if payload.len() < 4
        || payload[..2] != [0xff, 0xd8]
        || payload[payload.len() - 2..] != [0xff, 0xd9]
        || decoded_ceiling.is_none_or(|bytes| bytes > MAX_TILE_DECODE_BYTES)
    {
        return Err(StoreError::InvalidSchema);
    }
    let mut decoder = zune_jpeg::JpegDecoder::new(std::io::Cursor::new(payload));
    let options = decoder
        .options()
        .set_max_width(usize::try_from(width).map_err(|_| StoreError::InvalidSchema)?)
        .set_max_height(usize::try_from(height).map_err(|_| StoreError::InvalidSchema)?);
    decoder.set_options(options);
    let pixels = decoder.decode().map_err(|_| StoreError::InvalidSchema)?;
    let info = decoder.info().ok_or(StoreError::InvalidSchema)?;
    if !pixels.is_empty()
        && u32::from(info.width) == width
        && u32::from(info.height) == height
        && pixels.len() <= MAX_TILE_DECODE_BYTES
    {
        Ok(())
    } else {
        Err(StoreError::InvalidSchema)
    }
}

fn validate_webp_tile(payload: &[u8], width: u32, height: u32) -> Result<(), StoreError> {
    if payload.len() < 20 || &payload[8..12] != b"WEBP" {
        return Err(StoreError::InvalidSchema);
    }
    let riff_size = u32::from_le_bytes(payload[4..8].try_into().expect("four-byte slice"));
    if usize::try_from(riff_size)
        .ok()
        .and_then(|size| size.checked_add(8))
        != Some(payload.len())
    {
        return Err(StoreError::InvalidSchema);
    }
    let mut cursor = 12;
    let mut canvas_dimensions = None;
    let mut image_dimensions = None;
    while cursor + 8 <= payload.len() {
        let kind = &payload[cursor..cursor + 4];
        let chunk_size = u32::from_le_bytes(
            payload[cursor + 4..cursor + 8]
                .try_into()
                .expect("four-byte slice"),
        );
        let data_start = cursor + 8;
        let data_end = data_start
            .checked_add(usize::try_from(chunk_size).map_err(|_| StoreError::InvalidSchema)?)
            .ok_or(StoreError::InvalidSchema)?;
        let data = payload
            .get(data_start..data_end)
            .ok_or(StoreError::InvalidSchema)?;
        if kind == b"VP8X" {
            let candidate = webp_vp8x_dimensions(data).ok_or(StoreError::InvalidSchema)?;
            if canvas_dimensions.replace(candidate).is_some() {
                return Err(StoreError::InvalidSchema);
            }
        } else if matches!(kind, b"VP8L" | b"VP8 ") {
            let candidate = if kind == b"VP8L" {
                webp_vp8l_dimensions(data)
            } else {
                webp_vp8_dimensions(data)
            }
            .ok_or(StoreError::InvalidSchema)?;
            if image_dimensions.replace(candidate).is_some() {
                return Err(StoreError::InvalidSchema);
            }
        }
        cursor =
            data_end + usize::from(u8::try_from(chunk_size % 2).expect("remainder is zero or one"));
    }
    if cursor != payload.len()
        || image_dimensions != Some((width, height))
        || canvas_dimensions.is_some_and(|canvas| canvas != (width, height))
    {
        return Err(StoreError::InvalidSchema);
    }
    let decoded_ceiling = usize::try_from(width)
        .ok()
        .and_then(|width| {
            usize::try_from(height)
                .ok()
                .and_then(|height| width.checked_mul(height))
        })
        .and_then(|pixels| pixels.checked_mul(4));
    if decoded_ceiling.is_none_or(|bytes| bytes > MAX_TILE_DECODE_BYTES) {
        return Err(StoreError::InvalidSchema);
    }
    let decoded = image::load_from_memory_with_format(payload, image::ImageFormat::WebP)
        .map_err(|_| StoreError::InvalidSchema)?;
    if decoded.width() == width
        && decoded.height() == height
        && decoded.as_bytes().len() <= MAX_TILE_DECODE_BYTES
    {
        Ok(())
    } else {
        Err(StoreError::InvalidSchema)
    }
}

fn webp_vp8x_dimensions(data: &[u8]) -> Option<(u32, u32)> {
    (data.len() >= 10).then(|| {
        (
            1 + u32::from(data[4]) + (u32::from(data[5]) << 8) + (u32::from(data[6]) << 16),
            1 + u32::from(data[7]) + (u32::from(data[8]) << 8) + (u32::from(data[9]) << 16),
        )
    })
}

fn webp_vp8l_dimensions(data: &[u8]) -> Option<(u32, u32)> {
    (data.len() >= 5 && data[0] == 0x2f).then(|| {
        (
            1 + u32::from(data[1]) + ((u32::from(data[2]) & 0x3f) << 8),
            1 + (u32::from(data[2]) >> 6)
                + (u32::from(data[3]) << 2)
                + ((u32::from(data[4]) & 0x0f) << 10),
        )
    })
}

fn webp_vp8_dimensions(data: &[u8]) -> Option<(u32, u32)> {
    (data.len() >= 10 && data[3..6] == [0x9d, 0x01, 0x2a]).then(|| {
        (
            u32::from(u16::from_le_bytes([data[6], data[7]]) & 0x3fff),
            u32::from(u16::from_le_bytes([data[8], data[9]]) & 0x3fff),
        )
    })
}

fn ordinary_table_state(connection: &Connection, table: &str) -> Result<bool, StoreError> {
    let states = connection
        .prepare(
            "SELECT type FROM pragma_table_list
             WHERE schema='main' AND name=?1",
        )
        .and_then(|mut statement| {
            statement
                .query_map([table], |row| row.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()
        })
        .map_err(|_| StoreError::InvalidSchema)?;
    match states.as_slice() {
        [] => Ok(false),
        [object_type] if object_type == "table" => Ok(true),
        _ => Err(StoreError::InvalidSchema),
    }
}

fn validate_exact_core_columns(
    connection: &Connection,
    table: &str,
    expected: &[CoreColumnDefinition],
) -> Result<(), StoreError> {
    validate_core_columns(connection, table, expected)?;
    let count = connection
        .query_row(
            "SELECT count(*) FROM pragma_table_info(?1)",
            [table],
            |row| row.get::<_, usize>(0),
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    if count == expected.len() {
        Ok(())
    } else {
        Err(StoreError::InvalidSchema)
    }
}

fn validate_extensions(connection: &Connection) -> Result<(), StoreError> {
    let object_count = connection
        .query_row(
            "SELECT count(*) FROM pragma_table_list
             WHERE schema='main' AND name='gpkg_extensions'",
            [],
            |row| row.get::<_, i64>(0),
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    if object_count == 0 {
        return Ok(());
    }
    let object_type = connection
        .query_row(
            "SELECT type FROM pragma_table_list
             WHERE schema='main' AND name='gpkg_extensions'",
            [],
            |row| row.get::<_, String>(0),
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    if object_type != "table" {
        return Err(StoreError::InvalidSchema);
    }
    validate_core_columns(connection, "gpkg_extensions", EXTENSION_COLUMNS)?;
    require_unique_columns(
        connection,
        "gpkg_extensions",
        &["table_name", "column_name", "extension_name"],
    )?;
    let duplicate_null_key = connection
        .query_row(
            "SELECT EXISTS(
                SELECT 1 FROM gpkg_extensions
                GROUP BY table_name, column_name, extension_name
                HAVING count(*) > 1 LIMIT 1
             )",
            [],
            |row| row.get::<_, bool>(0),
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    if duplicate_null_key {
        return Err(StoreError::InvalidSchema);
    }

    let mut statement = connection
        .prepare(
            "SELECT table_name, column_name, extension_name, definition, scope
             FROM gpkg_extensions
             ORDER BY extension_name, table_name, column_name",
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, Option<String>>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
            ))
        })
        .map_err(|_| StoreError::InvalidSchema)?;
    for (index, row) in rows.enumerate() {
        if index == MAX_EXTENSION_ROWS {
            return Err(StoreError::InvalidSchema);
        }
        let (table, column, extension, definition, scope) =
            row.map_err(|_| StoreError::InvalidSchema)?;
        if !valid_extension_name(&extension)
            || !valid_extension_definition(&definition)
            || !matches!(scope.as_str(), "read-write" | "write-only")
            || column.is_some() && table.is_none()
        {
            return Err(StoreError::InvalidSchema);
        }
        if let Some(table) = table.as_deref()
            && (!bounded_metadata_text(table) || !extension_object_exists(connection, table)?)
        {
            return Err(StoreError::InvalidSchema);
        }
        if let Some(column) = column.as_deref() {
            let table = table.as_deref().ok_or(StoreError::InvalidSchema)?;
            if !bounded_metadata_text(column)
                || !extension_column_exists(connection, table, column)?
            {
                return Err(StoreError::InvalidSchema);
            }
        }
        if scope == "read-write"
            && !supported_read_extension(&extension)
            && extension_affects_published_read(connection, table.as_deref())?
        {
            return Err(StoreError::InvalidSchema);
        }
    }
    Ok(())
}

fn supported_read_extension(extension: &str) -> bool {
    matches!(
        extension,
        "gpkg_zoom_other" | "gpkg_webp" | "gpkg_metadata" | "gpkg_schema" | "gpkg_crs_wkt"
    )
}

fn extension_affects_published_read(
    connection: &Connection,
    table: Option<&str>,
) -> Result<bool, StoreError> {
    let Some(table) = table else {
        return Ok(true);
    };
    if [
        "gpkg_spatial_ref_sys",
        "gpkg_contents",
        "gpkg_geometry_columns",
        "gpkg_tile_matrix_set",
        "gpkg_tile_matrix",
    ]
    .iter()
    .any(|core| table.eq_ignore_ascii_case(core))
    {
        return Ok(true);
    }
    connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM gpkg_contents WHERE lower(table_name)=lower(?1))",
            [table],
            |row| row.get(0),
        )
        .map_err(|_| StoreError::InvalidSchema)
}

fn extension_object_exists(connection: &Connection, table: &str) -> Result<bool, StoreError> {
    connection
        .query_row(
            "SELECT EXISTS(
                SELECT 1 FROM pragma_table_list
                WHERE schema='main' AND lower(name)=lower(?1) AND type IN ('table','view')
             )",
            [table],
            |row| row.get(0),
        )
        .map_err(|_| StoreError::InvalidSchema)
}

fn extension_column_exists(
    connection: &Connection,
    table: &str,
    column: &str,
) -> Result<bool, StoreError> {
    connection
        .query_row(
            "SELECT EXISTS(
                SELECT 1 FROM pragma_table_info(?1) WHERE lower(name)=lower(?2)
             )",
            [table, column],
            |row| row.get(0),
        )
        .map_err(|_| StoreError::InvalidSchema)
}

fn valid_extension_name(value: &str) -> bool {
    if value.len() > 256 {
        return false;
    }
    let Some((author, extension)) = value.split_once('_') else {
        return false;
    };
    if author.is_empty()
        || extension.is_empty()
        || !author.bytes().all(|byte| byte.is_ascii_alphanumeric())
        || !extension
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    {
        return false;
    }
    if author.eq_ignore_ascii_case("gpkg") && author != "gpkg" {
        return false;
    }
    author != "gpkg"
        || matches!(
            extension,
            "rtree_index"
                | "zoom_other"
                | "webp"
                | "metadata"
                | "schema"
                | "crs_wkt"
                | "2d_gridded_coverage"
                | "related_tables"
        )
        || extension
            .strip_prefix("geom_")
            .is_some_and(is_registered_extended_geometry)
}

fn is_registered_extended_geometry(value: &str) -> bool {
    matches!(
        value,
        "CIRCULARSTRING"
            | "COMPOUNDCURVE"
            | "CURVEPOLYGON"
            | "MULTICURVE"
            | "MULTISURFACE"
            | "CURVE"
            | "SURFACE"
    )
}

fn valid_extension_definition(value: &str) -> bool {
    if value.len() > MAX_EXTENSION_DEFINITION_BYTES || value.chars().any(char::is_control) {
        return false;
    }
    let value = value.trim();
    if value.is_empty() {
        return false;
    }
    if value.starts_with("Extension Title")
        || value
            .strip_prefix("Annex ")
            .is_some_and(|rest| !rest.is_empty())
    {
        return true;
    }
    let Some((scheme, reference)) = value.split_once(':') else {
        return false;
    };
    !reference.is_empty()
        && scheme
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_alphabetic())
        && scheme
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'-' | b'.'))
}

fn validate_crs_wkt_extension(connection: &Connection) -> Result<(), StoreError> {
    if validate_crs_wkt_declaration(connection)? {
        validate_crs_wkt_rows(connection)
    } else {
        Ok(())
    }
}

fn validate_crs_wkt_declaration(connection: &Connection) -> Result<bool, StoreError> {
    let column_count = connection
        .query_row(
            "SELECT count(*) FROM pragma_table_info('gpkg_spatial_ref_sys')
             WHERE name='definition_12_063'",
            [],
            |row| row.get::<_, i64>(0),
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    let extension_table_exists = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_list
             WHERE schema='main' AND name='gpkg_extensions' AND type='table')",
            [],
            |row| row.get::<_, bool>(0),
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    let extension_rows = if extension_table_exists {
        connection
            .query_row(
                "SELECT count(*) FROM gpkg_extensions WHERE extension_name='gpkg_crs_wkt'",
                [],
                |row| row.get::<_, i64>(0),
            )
            .map_err(|_| StoreError::InvalidSchema)?
    } else {
        0
    };
    if column_count == 0 && extension_rows == 0 {
        return Ok(false);
    }
    if column_count != 1 || extension_rows != 1 {
        return Err(StoreError::InvalidSchema);
    }
    let (declared_type, not_null, default) = connection
        .query_row(
            "SELECT type, \"notnull\", dflt_value
             FROM pragma_table_info('gpkg_spatial_ref_sys')
             WHERE name='definition_12_063'",
            [],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)? != 0,
                    row.get::<_, Option<String>>(2)?,
                ))
            },
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    if !declared_type.eq_ignore_ascii_case("TEXT")
        || !not_null
        || default.as_deref().is_some_and(|value| {
            normalize_sql_default(value) != normalize_sql_default("'undefined'")
        })
    {
        return Err(StoreError::InvalidSchema);
    }
    let (table, column, scope) = connection
        .query_row(
            "SELECT table_name, column_name, scope FROM gpkg_extensions
             WHERE extension_name='gpkg_crs_wkt'",
            [],
            |row| {
                Ok((
                    row.get::<_, Option<String>>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, String>(2)?,
                ))
            },
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    if table.as_deref() != Some("gpkg_spatial_ref_sys")
        || column.as_deref() != Some("definition_12_063")
        || scope != "read-write"
    {
        return Err(StoreError::InvalidSchema);
    }
    Ok(true)
}

fn validate_crs_wkt_rows(connection: &Connection) -> Result<(), StoreError> {
    let mut statement = connection
        .prepare(
            "SELECT srs_id, definition, definition_12_063
             FROM gpkg_spatial_ref_sys ORDER BY srs_id",
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })
        .map_err(|_| StoreError::InvalidSchema)?;
    for (index, row) in rows.enumerate() {
        if index == MAX_SRS_ROWS {
            return Err(StoreError::InvalidSchema);
        }
        let (srs_id, legacy, modern) = row.map_err(|_| StoreError::InvalidSchema)?;
        if matches!(srs_id, -1 | 0) {
            if modern != "undefined" {
                return Err(StoreError::InvalidSchema);
            }
        } else if modern != "undefined" {
            if !valid_crs_wkt(&modern) {
                return Err(StoreError::InvalidSchema);
            }
        } else if legacy == "undefined" || !valid_crs_wkt(&legacy) {
            return Err(StoreError::InvalidSchema);
        }
    }
    Ok(())
}

fn valid_crs_wkt(value: &str) -> bool {
    if value.is_empty()
        || value.len() > MAX_CRS_WKT_BYTES
        || value
            .chars()
            .any(|character| character.is_control() && !matches!(character, '\t' | '\n' | '\r'))
    {
        return false;
    }
    let value = value.trim();
    let bytes = value.as_bytes();
    let Some(open_index) = bytes.iter().position(|byte| matches!(byte, b'[' | b'(')) else {
        return false;
    };
    let root = value[..open_index].trim().to_ascii_uppercase();
    if !matches!(
        root.as_str(),
        "GEOGCS"
            | "PROJCS"
            | "GEOCCS"
            | "VERT_CS"
            | "COMPD_CS"
            | "LOCAL_CS"
            | "GEODCRS"
            | "GEODETICCRS"
            | "GEOGCRS"
            | "GEOGRAPHICCRS"
            | "PROJCRS"
            | "PROJECTEDCRS"
            | "VERTCRS"
            | "VERTICALCRS"
            | "COMPOUNDCRS"
            | "ENGCRS"
            | "ENGINEERINGCRS"
            | "PARAMETRICCRS"
            | "TIMECRS"
            | "BOUNDCRS"
            | "DERIVEDPROJCRS"
    ) {
        return false;
    }
    let first_value = bytes[open_index + 1..]
        .iter()
        .copied()
        .find(|byte| !byte.is_ascii_whitespace());
    if root == "BOUNDCRS" {
        if !value[open_index + 1..]
            .trim_start()
            .to_ascii_uppercase()
            .starts_with("SOURCECRS")
        {
            return false;
        }
    } else if first_value != Some(b'"') {
        return false;
    }

    parse_wkt_element(bytes, 0, 1) == Some(bytes.len())
        && valid_wkt_identifier_productions(value)
        && valid_wkt_unit_productions(value)
        && valid_wkt_coordinate_system_productions(value)
        && valid_wkt_axis_productions(
            value,
            matches!(
                root.as_str(),
                "GEOGCS" | "PROJCS" | "GEOCCS" | "VERT_CS" | "COMPD_CS" | "LOCAL_CS"
            ),
        )
        && valid_wkt_ellipsoid_productions(value)
        && valid_wkt_prime_meridian_productions(value)
        && valid_wkt_method_productions(value)
        && valid_wkt_parameter_productions(value)
        && valid_wkt_conversion_productions(value)
        && valid_wkt_conversion_placements(value)
        && valid_wkt_base_geodetic_crs_productions(value)
        && valid_wkt_base_projected_crs_productions(value)
        && valid_wkt_base_non_geodetic_crs_productions(value)
        && valid_wkt_derived_projected_crs_productions(value)
        && valid_wkt_derived_vertical_crs_productions(value)
        && valid_wkt_derived_engineering_parametric_temporal_crs_productions(value)
        && valid_wkt_derived_geodetic_geographic_crs_productions(value)
        && valid_wkt_direct_non_geodetic_crs_productions(value)
        && valid_wkt_direct_geodetic_geographic_projected_crs_productions(value)
        && valid_wkt_compound_crs_productions(value)
        && valid_wkt_abridged_transformation_productions(value)
        && valid_wkt_bound_crs_productions(value)
        && valid_wkt_legacy_vertical_local_crs_productions(value)
        && valid_wkt_legacy_geodetic_projected_compound_crs_productions(value)
        && valid_wkt_datum_productions(value)
        && valid_wkt_dynamic_productions(value)
        && valid_wkt_usage_productions(value)
}

fn valid_wkt_usage_productions(value: &str) -> bool {
    const MAX_EACH_PRODUCTION: usize = 256;
    let bytes = value.as_bytes();
    let mut counts = [0_usize; 7];
    let mut index = 0_usize;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => match skip_wkt_quoted(bytes, index) {
                Ok(next) => index = next,
                Err(_) => return false,
            },
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                let start = index;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                let keyword = value[start..index].to_ascii_uppercase();
                let kind = match keyword.as_str() {
                    "USAGE" => 0,
                    "SCOPE" => 1,
                    "AREA" => 2,
                    "BBOX" => 3,
                    "VERTICALEXTENT" => 4,
                    "TIMEEXTENT" => 5,
                    "REMARK" => 6,
                    _ => continue,
                };
                let open = skip_wkt_whitespace(bytes, index);
                if !bytes
                    .get(open)
                    .is_some_and(|byte| matches!(byte, b'[' | b'('))
                {
                    continue;
                }
                counts[kind] += 1;
                if counts[kind] > MAX_EACH_PRODUCTION {
                    return false;
                }
                let Ok(close) = matching_wkt_close(bytes, open) else {
                    return false;
                };
                let body = &value[open + 1..close];
                let valid = match keyword.as_str() {
                    "USAGE" => validate_wkt_usage_production(body),
                    "SCOPE" | "AREA" | "REMARK" => validate_single_quoted_wkt_production(body),
                    "BBOX" => validate_wkt_bbox_production(body),
                    "VERTICALEXTENT" => validate_wkt_vertical_extent_production(body),
                    "TIMEEXTENT" => validate_wkt_time_extent_production(body),
                    _ => unreachable!(),
                };
                if valid.is_err() {
                    return false;
                }
                index = close + 1;
            }
            _ => index += 1,
        }
    }
    true
}

fn validate_wkt_usage_production(value: &str) -> Result<(), StoreError> {
    let arguments = split_wkt_arguments(value, 6)?;
    if !(2..=5).contains(&arguments.len()) {
        return Err(StoreError::InvalidSchema);
    }
    let mut expected_extent_kind = 0_usize;
    for (index, argument) in arguments.iter().enumerate() {
        let Some((keyword, body)) = parse_wkt_nested_element(argument)? else {
            return Err(StoreError::InvalidSchema);
        };
        if index == 0 {
            if keyword != "SCOPE" {
                return Err(StoreError::InvalidSchema);
            }
            validate_single_quoted_wkt_production(body)?;
            continue;
        }
        let kind = match keyword.as_str() {
            "AREA" => {
                validate_single_quoted_wkt_production(body)?;
                1
            }
            "BBOX" => {
                validate_wkt_bbox_production(body)?;
                2
            }
            "VERTICALEXTENT" => {
                validate_wkt_vertical_extent_production(body)?;
                3
            }
            "TIMEEXTENT" => {
                validate_wkt_time_extent_production(body)?;
                4
            }
            _ => return Err(StoreError::InvalidSchema),
        };
        if kind <= expected_extent_kind {
            return Err(StoreError::InvalidSchema);
        }
        expected_extent_kind = kind;
    }
    Ok(())
}

fn validate_wkt_bbox_production(value: &str) -> Result<(), StoreError> {
    let arguments = split_wkt_arguments(value, 5)?;
    if arguments.len() != 4 {
        return Err(StoreError::InvalidSchema);
    }
    let values = arguments
        .iter()
        .map(|value| value.trim().parse::<f64>())
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| StoreError::InvalidSchema)?;
    if values.iter().any(|value| !value.is_finite())
        || !(-90.0..=90.0).contains(&values[0])
        || !(-90.0..=90.0).contains(&values[2])
        || !(-180.0..=180.0).contains(&values[1])
        || !(-180.0..=180.0).contains(&values[3])
        || values[0] >= values[2]
    {
        return Err(StoreError::InvalidSchema);
    }
    Ok(())
}

fn validate_wkt_vertical_extent_production(value: &str) -> Result<(), StoreError> {
    let arguments = split_wkt_arguments(value, 4)?;
    if !(2..=3).contains(&arguments.len())
        || !valid_finite_wkt_number(arguments[0])
        || !valid_finite_wkt_number(arguments[1])
    {
        return Err(StoreError::InvalidSchema);
    }
    let minimum = arguments[0]
        .trim()
        .parse::<f64>()
        .map_err(|_| StoreError::InvalidSchema)?;
    let maximum = arguments[1]
        .trim()
        .parse::<f64>()
        .map_err(|_| StoreError::InvalidSchema)?;
    if minimum > maximum {
        return Err(StoreError::InvalidSchema);
    }
    if let Some(unit) = arguments.get(2) {
        let Some((keyword, body)) = parse_wkt_nested_element(unit)? else {
            return Err(StoreError::InvalidSchema);
        };
        if keyword != "LENGTHUNIT" {
            return Err(StoreError::InvalidSchema);
        }
        validate_wkt_unit_production(&keyword, body)?;
    }
    Ok(())
}

fn validate_wkt_time_extent_production(value: &str) -> Result<(), StoreError> {
    let arguments = split_wkt_arguments(value, 3)?;
    if arguments.len() != 2 {
        return Err(StoreError::InvalidSchema);
    }
    let quoted = arguments
        .iter()
        .map(|value| parse_nonempty_quoted_wkt(value).is_ok())
        .collect::<Vec<_>>();
    if quoted[0] || quoted[1] {
        return if quoted[0] && quoted[1] {
            Ok(())
        } else {
            Err(StoreError::InvalidSchema)
        };
    }
    let start = wkt_temporal_extent_key(arguments[0]).ok_or(StoreError::InvalidSchema)?;
    let end = wkt_temporal_extent_key(arguments[1]).ok_or(StoreError::InvalidSchema)?;
    if start < end {
        Ok(())
    } else {
        Err(StoreError::InvalidSchema)
    }
}

fn wkt_temporal_extent_key(value: &str) -> Option<i64> {
    let value = value.trim();
    if let Ok(value) = DateTime::parse_from_rfc3339(value) {
        return Some(value.timestamp_micros());
    }
    for format in ["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%d %H:%M:%S%.f"] {
        if let Ok(value) = NaiveDateTime::parse_from_str(value, format) {
            return Some(value.and_utc().timestamp_micros());
        }
    }
    if let Ok(value) = NaiveDate::parse_from_str(value, "%Y-%m-%d") {
        return value
            .and_hms_opt(0, 0, 0)
            .map(|value| value.and_utc().timestamp_micros());
    }
    let (year, month) = value.split_once('-')?;
    if year.len() < 4
        || month.len() != 2
        || !year.bytes().all(|byte| byte.is_ascii_digit())
        || !month.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    let date = NaiveDate::from_ymd_opt(year.parse().ok()?, month.parse().ok()?, 1)?;
    date.and_hms_opt(0, 0, 0)
        .map(|value| value.and_utc().timestamp_micros())
}

fn valid_wkt_dynamic_productions(value: &str) -> bool {
    const MAX_EACH_PRODUCTION: usize = 256;
    let bytes = value.as_bytes();
    let mut counts = [0_usize; 4];
    let mut index = 0_usize;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => match skip_wkt_quoted(bytes, index) {
                Ok(next) => index = next,
                Err(_) => return false,
            },
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                let start = index;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                let keyword = value[start..index].to_ascii_uppercase();
                let kind = match keyword.as_str() {
                    "DYNAMIC" => 0,
                    "FRAMEEPOCH" => 1,
                    "MODEL" | "VELOCITYGRID" => 2,
                    "GEOIDMODEL" => 3,
                    _ => continue,
                };
                let open = skip_wkt_whitespace(bytes, index);
                if !bytes
                    .get(open)
                    .is_some_and(|byte| matches!(byte, b'[' | b'('))
                {
                    continue;
                }
                counts[kind] += 1;
                if counts[kind] > MAX_EACH_PRODUCTION {
                    return false;
                }
                let Ok(close) = matching_wkt_close(bytes, open) else {
                    return false;
                };
                let body = &value[open + 1..close];
                let valid = match keyword.as_str() {
                    "DYNAMIC" => validate_wkt_dynamic_production(body),
                    "FRAMEEPOCH" => validate_wkt_frame_epoch_production(body),
                    "MODEL" | "VELOCITYGRID" => validate_wkt_named_identifier_production(body, 16),
                    "GEOIDMODEL" => validate_wkt_named_identifier_production(body, 1),
                    _ => unreachable!(),
                };
                if valid.is_err() {
                    return false;
                }
                index = close + 1;
            }
            _ => index += 1,
        }
    }
    true
}

fn validate_wkt_dynamic_production(value: &str) -> Result<(), StoreError> {
    let arguments = split_wkt_arguments(value, 3)?;
    if !(1..=2).contains(&arguments.len()) {
        return Err(StoreError::InvalidSchema);
    }
    let Some((epoch_keyword, epoch_body)) = parse_wkt_nested_element(arguments[0])? else {
        return Err(StoreError::InvalidSchema);
    };
    if epoch_keyword != "FRAMEEPOCH" {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_frame_epoch_production(epoch_body)?;
    if let Some(model) = arguments.get(1) {
        let Some((model_keyword, model_body)) = parse_wkt_nested_element(model)? else {
            return Err(StoreError::InvalidSchema);
        };
        if !matches!(model_keyword.as_str(), "MODEL" | "VELOCITYGRID") {
            return Err(StoreError::InvalidSchema);
        }
        validate_wkt_named_identifier_production(model_body, 16)?;
    }
    Ok(())
}

fn validate_wkt_frame_epoch_production(value: &str) -> Result<(), StoreError> {
    let arguments = split_wkt_arguments(value, 2)?;
    if arguments.len() != 1 {
        return Err(StoreError::InvalidSchema);
    }
    let epoch = arguments[0].trim();
    let mut parts = epoch.split('.');
    let whole = parts.next().unwrap_or_default();
    let fraction = parts.next();
    if whole.is_empty()
        || !whole.bytes().all(|byte| byte.is_ascii_digit())
        || fraction.is_some_and(|value| !value.bytes().all(|byte| byte.is_ascii_digit()))
        || parts.next().is_some()
    {
        return Err(StoreError::InvalidSchema);
    }
    Ok(())
}

fn validate_wkt_named_identifier_production(
    value: &str,
    identifier_limit: usize,
) -> Result<(), StoreError> {
    let arguments = split_wkt_arguments(value, identifier_limit + 2)?;
    if arguments.is_empty() || arguments.len() > identifier_limit + 1 {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;
    validate_strict_wkt_ids(&arguments[1..], identifier_limit)
}

fn valid_wkt_datum_productions(value: &str) -> bool {
    const MAX_EACH_PRODUCTION: usize = 256;
    let bytes = value.as_bytes();
    let mut counts = [0_usize; 11];
    let mut index = 0_usize;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => match skip_wkt_quoted(bytes, index) {
                Ok(next) => index = next,
                Err(_) => return false,
            },
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                let start = index;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                let keyword = value[start..index].to_ascii_uppercase();
                let Some(kind) = datum_production_kind(&keyword) else {
                    continue;
                };
                let open = skip_wkt_whitespace(bytes, index);
                if !bytes
                    .get(open)
                    .is_some_and(|byte| matches!(byte, b'[' | b'('))
                {
                    continue;
                }
                counts[kind] += 1;
                if counts[kind] > MAX_EACH_PRODUCTION {
                    return false;
                }
                let Ok(close) = matching_wkt_close(bytes, open) else {
                    return false;
                };
                if validate_wkt_datum_production(&keyword, &value[open + 1..close]).is_err() {
                    return false;
                }
                index = close + 1;
            }
            _ => index += 1,
        }
    }
    true
}

fn datum_production_kind(keyword: &str) -> Option<usize> {
    match keyword {
        "DATUM" | "GEODETICDATUM" | "TRF" => Some(0),
        "ENSEMBLE" => Some(1),
        "MEMBER" => Some(2),
        "ENSEMBLEACCURACY" => Some(3),
        "ANCHOR" => Some(4),
        "TOWGS84" => Some(5),
        "VDATUM" | "VRF" | "VERTICALDATUM" | "EDATUM" | "ENGINEERINGDATUM" | "PDATUM"
        | "PARAMETRICDATUM" => Some(6),
        "TDATUM" | "TIMEDATUM" => Some(7),
        "CALENDAR" => Some(8),
        "TIMEORIGIN" => Some(9),
        "VERT_DATUM" | "LOCAL_DATUM" => Some(10),
        _ => None,
    }
}

fn validate_wkt_datum_production(keyword: &str, value: &str) -> Result<(), StoreError> {
    match keyword {
        "DATUM" | "GEODETICDATUM" | "TRF" => validate_wkt_geodetic_datum_production(keyword, value),
        "ENSEMBLE" => validate_wkt_ensemble_production(value),
        "MEMBER" => validate_wkt_member_production(value),
        "ENSEMBLEACCURACY" => validate_wkt_ensemble_accuracy_production(value),
        "ANCHOR" | "CALENDAR" => validate_single_quoted_wkt_production(value),
        "TOWGS84" => validate_wkt_towgs84_production(value),
        "VDATUM" | "VRF" | "VERTICALDATUM" | "EDATUM" | "ENGINEERINGDATUM" | "PDATUM"
        | "PARAMETRICDATUM" => validate_wkt_anchored_datum_production(value),
        "TDATUM" | "TIMEDATUM" => validate_wkt_temporal_datum_production(value),
        "TIMEORIGIN" => validate_wkt_time_origin_production(value),
        "VERT_DATUM" | "LOCAL_DATUM" => validate_wkt_legacy_typed_datum_production(value),
        _ => Err(StoreError::InvalidSchema),
    }
}

fn validate_wkt_legacy_typed_datum_production(value: &str) -> Result<(), StoreError> {
    let arguments = split_wkt_arguments(value, 4)?;
    if !(2..=3).contains(&arguments.len()) {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;
    if !valid_finite_wkt_number(arguments[1]) {
        return Err(StoreError::InvalidSchema);
    }
    if let Some(authority) = arguments.get(2) {
        let Some((keyword, body)) = parse_wkt_nested_element(authority)? else {
            return Err(StoreError::InvalidSchema);
        };
        if keyword != "AUTHORITY" {
            return Err(StoreError::InvalidSchema);
        }
        parse_wkt_crs_identifier_arguments(&keyword, body)?;
    }
    Ok(())
}

fn validate_wkt_anchored_datum_production(value: &str) -> Result<(), StoreError> {
    const MAX_DATUM_IDENTIFIERS: usize = 16;
    let arguments = split_wkt_arguments(value, MAX_DATUM_IDENTIFIERS + 3)?;
    if !(1..=MAX_DATUM_IDENTIFIERS + 2).contains(&arguments.len()) {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;
    let mut index = 1_usize;
    if nested_wkt_keyword(arguments.get(index), "ANCHOR")? {
        let (_, body) =
            parse_wkt_nested_element(arguments[index])?.ok_or(StoreError::InvalidSchema)?;
        validate_single_quoted_wkt_production(body)?;
        index += 1;
    }
    validate_strict_wkt_ids(&arguments[index..], MAX_DATUM_IDENTIFIERS)
}

fn validate_wkt_temporal_datum_production(value: &str) -> Result<(), StoreError> {
    const MAX_DATUM_IDENTIFIERS: usize = 16;
    let arguments = split_wkt_arguments(value, MAX_DATUM_IDENTIFIERS + 4)?;
    if !(1..=MAX_DATUM_IDENTIFIERS + 3).contains(&arguments.len()) {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;
    let mut index = 1_usize;
    if nested_wkt_keyword(arguments.get(index), "CALENDAR")? {
        let (_, body) =
            parse_wkt_nested_element(arguments[index])?.ok_or(StoreError::InvalidSchema)?;
        validate_single_quoted_wkt_production(body)?;
        index += 1;
    }
    if nested_wkt_keyword(arguments.get(index), "TIMEORIGIN")? {
        let (_, body) =
            parse_wkt_nested_element(arguments[index])?.ok_or(StoreError::InvalidSchema)?;
        validate_wkt_time_origin_production(body)?;
        index += 1;
    }
    validate_strict_wkt_ids(&arguments[index..], MAX_DATUM_IDENTIFIERS)
}

fn validate_strict_wkt_ids(arguments: &[&str], limit: usize) -> Result<(), StoreError> {
    if arguments.len() > limit {
        return Err(StoreError::InvalidSchema);
    }
    for argument in arguments {
        let Some((identifier_keyword, body)) = parse_wkt_nested_element(argument)? else {
            return Err(StoreError::InvalidSchema);
        };
        if identifier_keyword != "ID" {
            return Err(StoreError::InvalidSchema);
        }
        parse_wkt_crs_identifier_arguments(&identifier_keyword, body)?;
    }
    Ok(())
}

fn validate_wkt_time_origin_production(value: &str) -> Result<(), StoreError> {
    let arguments = split_wkt_arguments(value, 2)?;
    if arguments.len() != 1 {
        return Err(StoreError::InvalidSchema);
    }
    let origin = arguments[0].trim();
    if parse_nonempty_quoted_wkt(origin).is_ok()
        || is_valid_date_literal(origin)
        || is_valid_datetime_literal(origin)
    {
        Ok(())
    } else {
        Err(StoreError::InvalidSchema)
    }
}

fn validate_wkt_geodetic_datum_production(keyword: &str, value: &str) -> Result<(), StoreError> {
    const MAX_DATUM_IDENTIFIERS: usize = 16;
    let arguments = split_wkt_arguments(value, MAX_DATUM_IDENTIFIERS + 5)?;
    if !(2..=MAX_DATUM_IDENTIFIERS + 4).contains(&arguments.len()) {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;
    let Some((ellipsoid_keyword, ellipsoid_body)) = parse_wkt_nested_element(arguments[1])? else {
        return Err(StoreError::InvalidSchema);
    };
    if !matches!(ellipsoid_keyword.as_str(), "ELLIPSOID" | "SPHEROID") {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_ellipsoid_production(&ellipsoid_keyword, ellipsoid_body)?;

    let mut index = 2_usize;
    if nested_wkt_keyword(arguments.get(index), "ANCHOR")? {
        let (_, body) =
            parse_wkt_nested_element(arguments[index])?.ok_or(StoreError::InvalidSchema)?;
        validate_single_quoted_wkt_production(body)?;
        index += 1;
    }
    if keyword == "DATUM" && nested_wkt_keyword(arguments.get(index), "TOWGS84")? {
        let (_, body) =
            parse_wkt_nested_element(arguments[index])?.ok_or(StoreError::InvalidSchema)?;
        validate_wkt_towgs84_production(body)?;
        index += 1;
    }
    validate_wkt_datum_identifiers(keyword, &arguments[index..])
}

fn nested_wkt_keyword(value: Option<&&str>, expected: &str) -> Result<bool, StoreError> {
    Ok(value
        .map(|value| parse_wkt_nested_element(value))
        .transpose()?
        .flatten()
        .is_some_and(|(keyword, _)| keyword == expected))
}

fn validate_wkt_datum_identifiers(keyword: &str, arguments: &[&str]) -> Result<(), StoreError> {
    const MAX_DATUM_IDENTIFIERS: usize = 16;
    if arguments.len() > MAX_DATUM_IDENTIFIERS {
        return Err(StoreError::InvalidSchema);
    }
    for (position, argument) in arguments.iter().enumerate() {
        let Some((identifier_keyword, body)) = parse_wkt_nested_element(argument)? else {
            return Err(StoreError::InvalidSchema);
        };
        let modern = identifier_keyword == "ID";
        let legacy = keyword == "DATUM"
            && arguments.len() == 1
            && position == 0
            && identifier_keyword == "AUTHORITY";
        if !modern && !legacy {
            return Err(StoreError::InvalidSchema);
        }
        parse_wkt_crs_identifier_arguments(&identifier_keyword, body)?;
    }
    Ok(())
}

fn validate_wkt_ensemble_production(value: &str) -> Result<(), StoreError> {
    const MAX_ENSEMBLE_MEMBERS: usize = 256;
    const MAX_ENSEMBLE_IDENTIFIERS: usize = 16;
    let arguments =
        split_wkt_arguments(value, MAX_ENSEMBLE_MEMBERS + MAX_ENSEMBLE_IDENTIFIERS + 4)?;
    if arguments.len() < 4 {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;
    let mut index = 1_usize;
    let mut members = 0_usize;
    while nested_wkt_keyword(arguments.get(index), "MEMBER")? {
        let (_, body) =
            parse_wkt_nested_element(arguments[index])?.ok_or(StoreError::InvalidSchema)?;
        validate_wkt_member_production(body)?;
        members += 1;
        if members > MAX_ENSEMBLE_MEMBERS {
            return Err(StoreError::InvalidSchema);
        }
        index += 1;
    }
    if members < 2 {
        return Err(StoreError::InvalidSchema);
    }
    if let Some((ellipsoid_keyword, body)) = arguments
        .get(index)
        .map(|argument| parse_wkt_nested_element(argument))
        .transpose()?
        .flatten()
        && matches!(ellipsoid_keyword.as_str(), "ELLIPSOID" | "SPHEROID")
    {
        validate_wkt_ellipsoid_production(&ellipsoid_keyword, body)?;
        index += 1;
    }
    if !nested_wkt_keyword(arguments.get(index), "ENSEMBLEACCURACY")? {
        return Err(StoreError::InvalidSchema);
    }
    let (_, accuracy_body) =
        parse_wkt_nested_element(arguments[index])?.ok_or(StoreError::InvalidSchema)?;
    validate_wkt_ensemble_accuracy_production(accuracy_body)?;
    index += 1;
    if arguments.len().saturating_sub(index) > MAX_ENSEMBLE_IDENTIFIERS {
        return Err(StoreError::InvalidSchema);
    }
    for argument in &arguments[index..] {
        let Some((identifier_keyword, body)) = parse_wkt_nested_element(argument)? else {
            return Err(StoreError::InvalidSchema);
        };
        if identifier_keyword != "ID" {
            return Err(StoreError::InvalidSchema);
        }
        parse_wkt_crs_identifier_arguments(&identifier_keyword, body)?;
    }
    Ok(())
}

fn validate_wkt_member_production(value: &str) -> Result<(), StoreError> {
    const MAX_MEMBER_IDENTIFIERS: usize = 16;
    let arguments = split_wkt_arguments(value, MAX_MEMBER_IDENTIFIERS + 2)?;
    if !(1..=MAX_MEMBER_IDENTIFIERS + 1).contains(&arguments.len()) {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;
    for argument in &arguments[1..] {
        let Some((identifier_keyword, body)) = parse_wkt_nested_element(argument)? else {
            return Err(StoreError::InvalidSchema);
        };
        if identifier_keyword != "ID" {
            return Err(StoreError::InvalidSchema);
        }
        parse_wkt_crs_identifier_arguments(&identifier_keyword, body)?;
    }
    Ok(())
}

fn validate_wkt_ensemble_accuracy_production(value: &str) -> Result<(), StoreError> {
    let arguments = split_wkt_arguments(value, 2)?;
    if arguments.len() == 1 && valid_unsigned_finite_wkt_number(arguments[0], true) {
        Ok(())
    } else {
        Err(StoreError::InvalidSchema)
    }
}

fn validate_single_quoted_wkt_production(value: &str) -> Result<(), StoreError> {
    let arguments = split_wkt_arguments(value, 2)?;
    if arguments.len() != 1 {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0]).map(|_| ())
}

fn validate_wkt_towgs84_production(value: &str) -> Result<(), StoreError> {
    let arguments = split_wkt_arguments(value, 8)?;
    if !matches!(arguments.len(), 3 | 7)
        || arguments
            .iter()
            .any(|argument| !valid_finite_wkt_number(argument))
    {
        return Err(StoreError::InvalidSchema);
    }
    Ok(())
}

fn valid_wkt_parameter_productions(value: &str) -> bool {
    const MAX_PARAMETERS: usize = 256;
    let bytes = value.as_bytes();
    let mut count = 0_usize;
    let mut index = 0_usize;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => match skip_wkt_quoted(bytes, index) {
                Ok(next) => index = next,
                Err(_) => return false,
            },
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                let start = index;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                if !value[start..index].eq_ignore_ascii_case("PARAMETER") {
                    continue;
                }
                let open = skip_wkt_whitespace(bytes, index);
                if !bytes
                    .get(open)
                    .is_some_and(|byte| matches!(byte, b'[' | b'('))
                {
                    continue;
                }
                count += 1;
                if count > MAX_PARAMETERS {
                    return false;
                }
                let Ok(close) = matching_wkt_close(bytes, open) else {
                    return false;
                };
                if validate_wkt_parameter_production(&value[open + 1..close]).is_err() {
                    return false;
                }
                index = close + 1;
            }
            _ => index += 1,
        }
    }
    true
}

fn validate_wkt_parameter_production(value: &str) -> Result<(), StoreError> {
    const MAX_PARAMETER_IDENTIFIERS: usize = 16;
    let arguments = split_wkt_arguments(value, MAX_PARAMETER_IDENTIFIERS + 4)?;
    if !(2..=MAX_PARAMETER_IDENTIFIERS + 3).contains(&arguments.len()) {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;
    if !valid_finite_wkt_number(arguments[1]) {
        return Err(StoreError::InvalidSchema);
    }

    let mut index = 2_usize;
    if let Some((unit_keyword, body)) = arguments
        .get(index)
        .map(|argument| parse_wkt_nested_element(argument))
        .transpose()?
        .flatten()
        && matches!(
            unit_keyword.as_str(),
            "ANGLEUNIT"
                | "LENGTHUNIT"
                | "SCALEUNIT"
                | "TIMEUNIT"
                | "TEMPORALQUANTITY"
                | "PARAMETRICUNIT"
        )
    {
        validate_wkt_unit_production(&unit_keyword, body)?;
        index += 1;
    }
    if arguments.len().saturating_sub(index) > MAX_PARAMETER_IDENTIFIERS {
        return Err(StoreError::InvalidSchema);
    }
    for argument in &arguments[index..] {
        let Some((identifier_keyword, body)) = parse_wkt_nested_element(argument)? else {
            return Err(StoreError::InvalidSchema);
        };
        if identifier_keyword != "ID" {
            return Err(StoreError::InvalidSchema);
        }
        parse_wkt_crs_identifier_arguments(&identifier_keyword, body)?;
    }
    Ok(())
}

fn valid_wkt_conversion_productions(value: &str) -> bool {
    const MAX_EACH_PRODUCTION: usize = 256;
    let bytes = value.as_bytes();
    let mut counts = [0_usize; 3];
    let mut index = 0_usize;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => match skip_wkt_quoted(bytes, index) {
                Ok(next) => index = next,
                Err(_) => return false,
            },
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                let start = index;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                let keyword = value[start..index].to_ascii_uppercase();
                let production = match keyword.as_str() {
                    "CONVERSION" => Some(0_usize),
                    "DERIVINGCONVERSION" => Some(1_usize),
                    "PARAMETERFILE" => Some(2_usize),
                    _ => None,
                };
                let Some(production) = production else {
                    continue;
                };
                let open = skip_wkt_whitespace(bytes, index);
                if !bytes
                    .get(open)
                    .is_some_and(|byte| matches!(byte, b'[' | b'('))
                {
                    continue;
                }
                counts[production] += 1;
                if counts[production] > MAX_EACH_PRODUCTION {
                    return false;
                }
                let Ok(close) = matching_wkt_close(bytes, open) else {
                    return false;
                };
                let body = &value[open + 1..close];
                let result = if keyword == "PARAMETERFILE" {
                    validate_wkt_parameter_file_production(body)
                } else {
                    validate_wkt_conversion_production(&keyword, body)
                };
                if result.is_err() {
                    return false;
                }
                index = if production == 2 { close + 1 } else { open + 1 };
            }
            _ => index += 1,
        }
    }
    true
}

fn validate_wkt_conversion_production(keyword: &str, value: &str) -> Result<(), StoreError> {
    const MAX_CONVERSION_ARGUMENTS: usize = 256;
    const MAX_CONVERSION_IDENTIFIERS: usize = 16;
    let arguments = split_wkt_arguments(
        value,
        MAX_CONVERSION_ARGUMENTS + MAX_CONVERSION_IDENTIFIERS + 3,
    )?;
    if arguments.len() < 2 {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;

    let Some((method_keyword, method_body)) = parse_wkt_nested_element(arguments[1])? else {
        return Err(StoreError::InvalidSchema);
    };
    if (keyword == "CONVERSION" && !matches!(method_keyword.as_str(), "METHOD" | "PROJECTION"))
        || (keyword == "DERIVINGCONVERSION" && method_keyword != "METHOD")
    {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_method_production(&method_keyword, method_body)?;

    let mut argument_count = 0_usize;
    let mut identifier_start = arguments.len();
    for (index, argument) in arguments.iter().enumerate().skip(2) {
        let Some((argument_keyword, body)) = parse_wkt_nested_element(argument)? else {
            return Err(StoreError::InvalidSchema);
        };
        if argument_keyword == "ID" {
            identifier_start = index;
            break;
        }
        let allowed = argument_keyword == "PARAMETER"
            || (keyword == "DERIVINGCONVERSION" && argument_keyword == "PARAMETERFILE");
        if !allowed {
            return Err(StoreError::InvalidSchema);
        }
        argument_count += 1;
        if argument_count > MAX_CONVERSION_ARGUMENTS {
            return Err(StoreError::InvalidSchema);
        }
        if argument_keyword == "PARAMETER" {
            validate_wkt_parameter_production(body)?;
        } else {
            validate_wkt_parameter_file_production(body)?;
        }
    }
    validate_strict_wkt_ids(&arguments[identifier_start..], MAX_CONVERSION_IDENTIFIERS)
}

fn validate_wkt_parameter_file_production(value: &str) -> Result<(), StoreError> {
    const MAX_PARAMETER_FILE_IDENTIFIERS: usize = 16;
    let arguments = split_wkt_arguments(value, MAX_PARAMETER_FILE_IDENTIFIERS + 3)?;
    if !(2..=MAX_PARAMETER_FILE_IDENTIFIERS + 2).contains(&arguments.len()) {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;
    parse_nonempty_quoted_wkt(arguments[1])?;
    validate_strict_wkt_ids(&arguments[2..], MAX_PARAMETER_FILE_IDENTIFIERS)
}

fn valid_wkt_conversion_placements(value: &str) -> bool {
    let bytes = value.as_bytes();
    let mut parents: Vec<(&str, u8)> = Vec::new();
    let mut index = 0_usize;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => match skip_wkt_quoted(bytes, index) {
                Ok(next) => index = next,
                Err(_) => return false,
            },
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                let start = index;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                let open = skip_wkt_whitespace(bytes, index);
                let Some(delimiter) = bytes.get(open).copied() else {
                    continue;
                };
                let close = match delimiter {
                    b'[' => b']',
                    b'(' => b')',
                    _ => continue,
                };
                let keyword = &value[start..index];
                let parent = parents.last().map(|(keyword, _)| *keyword);
                let valid_parent = if keyword.eq_ignore_ascii_case("CONVERSION") {
                    parent.is_some_and(|parent| {
                        parent.eq_ignore_ascii_case("PROJCRS")
                            || parent.eq_ignore_ascii_case("PROJECTEDCRS")
                            || parent.eq_ignore_ascii_case("BASEPROJCRS")
                    })
                } else if keyword.eq_ignore_ascii_case("DERIVINGCONVERSION") {
                    parent.is_some_and(|parent| {
                        [
                            "DERIVEDPROJCRS",
                            "GEODCRS",
                            "GEODETICCRS",
                            "GEOGCRS",
                            "GEOGRAPHICCRS",
                            "VERTCRS",
                            "VERTICALCRS",
                            "ENGCRS",
                            "ENGINEERINGCRS",
                            "PARAMETRICCRS",
                            "TIMECRS",
                        ]
                        .iter()
                        .any(|candidate| parent.eq_ignore_ascii_case(candidate))
                    })
                } else if keyword.eq_ignore_ascii_case("PARAMETERFILE") {
                    parent.is_some_and(|parent| {
                        parent.eq_ignore_ascii_case("DERIVINGCONVERSION")
                            || parent.eq_ignore_ascii_case("ABRIDGEDTRANSFORMATION")
                    })
                } else if keyword.eq_ignore_ascii_case("SOURCECRS")
                    || keyword.eq_ignore_ascii_case("TARGETCRS")
                    || keyword.eq_ignore_ascii_case("ABRIDGEDTRANSFORMATION")
                {
                    parent.is_some_and(|parent| parent.eq_ignore_ascii_case("BOUNDCRS"))
                } else if keyword.eq_ignore_ascii_case("BASEPROJCRS") {
                    parent.is_some_and(|parent| parent.eq_ignore_ascii_case("DERIVEDPROJCRS"))
                } else if keyword.eq_ignore_ascii_case("BASEVERTCRS") {
                    parent.is_some_and(|parent| {
                        parent.eq_ignore_ascii_case("VERTCRS")
                            || parent.eq_ignore_ascii_case("VERTICALCRS")
                    })
                } else if keyword.eq_ignore_ascii_case("BASEENGCRS") {
                    parent.is_some_and(|parent| {
                        parent.eq_ignore_ascii_case("ENGCRS")
                            || parent.eq_ignore_ascii_case("ENGINEERINGCRS")
                    })
                } else if keyword.eq_ignore_ascii_case("BASEPARAMCRS") {
                    parent.is_some_and(|parent| parent.eq_ignore_ascii_case("PARAMETRICCRS"))
                } else if keyword.eq_ignore_ascii_case("BASETIMECRS") {
                    parent.is_some_and(|parent| parent.eq_ignore_ascii_case("TIMECRS"))
                } else {
                    true
                };
                if !valid_parent {
                    return false;
                }
                parents.push((keyword, close));
                index = open + 1;
            }
            byte @ (b']' | b')') => {
                if parents.pop().is_none_or(|(_, expected)| expected != byte) {
                    return false;
                }
                index += 1;
            }
            _ => index += 1,
        }
    }
    parents.is_empty()
}

fn valid_wkt_base_geodetic_crs_productions(value: &str) -> bool {
    const MAX_BASE_CRS_ELEMENTS: usize = 256;
    let bytes = value.as_bytes();
    let mut count = 0_usize;
    let mut index = 0_usize;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => match skip_wkt_quoted(bytes, index) {
                Ok(next) => index = next,
                Err(_) => return false,
            },
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                let start = index;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                let keyword = value[start..index].to_ascii_uppercase();
                if !matches!(
                    keyword.as_str(),
                    "BASEGEOGCRS" | "BASEGEODCRS" | "BASEGEODETICCRS"
                ) {
                    continue;
                }
                let open = skip_wkt_whitespace(bytes, index);
                if !bytes
                    .get(open)
                    .is_some_and(|byte| matches!(byte, b'[' | b'('))
                {
                    continue;
                }
                count += 1;
                if count > MAX_BASE_CRS_ELEMENTS {
                    return false;
                }
                let Ok(close) = matching_wkt_close(bytes, open) else {
                    return false;
                };
                if validate_wkt_base_geodetic_crs_production(&value[open + 1..close]).is_err() {
                    return false;
                }
                index = close + 1;
            }
            _ => index += 1,
        }
    }
    true
}

fn validate_wkt_base_geodetic_crs_production(value: &str) -> Result<(), StoreError> {
    const MAX_BASE_CRS_IDENTIFIERS: usize = 16;
    let arguments = split_wkt_arguments(value, MAX_BASE_CRS_IDENTIFIERS + 7)?;
    if !(2..=MAX_BASE_CRS_IDENTIFIERS + 6).contains(&arguments.len()) {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;

    let mut index = 1_usize;
    let dynamic = nested_wkt_keyword(arguments.get(index), "DYNAMIC")?;
    if dynamic {
        let (_, body) =
            parse_wkt_nested_element(arguments[index])?.ok_or(StoreError::InvalidSchema)?;
        validate_wkt_dynamic_production(body)?;
        index += 1;
    }

    let Some((datum_keyword, datum_body)) = arguments
        .get(index)
        .map(|argument| parse_wkt_nested_element(argument))
        .transpose()?
        .flatten()
    else {
        return Err(StoreError::InvalidSchema);
    };
    let geodetic_datum = matches!(datum_keyword.as_str(), "DATUM" | "GEODETICDATUM" | "TRF");
    if !geodetic_datum && (dynamic || datum_keyword != "ENSEMBLE") {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_datum_production(&datum_keyword, datum_body)?;
    index += 1;

    if geodetic_datum
        && arguments.get(index).is_some_and(|argument| {
            parse_wkt_nested_element(argument)
                .ok()
                .flatten()
                .is_some_and(|(keyword, _)| matches!(keyword.as_str(), "PRIMEM" | "PRIMEMERIDIAN"))
        })
    {
        let (_, body) =
            parse_wkt_nested_element(arguments[index])?.ok_or(StoreError::InvalidSchema)?;
        validate_wkt_prime_meridian_production(body)?;
        index += 1;
    }
    if nested_wkt_keyword(arguments.get(index), "ANGLEUNIT")? {
        let (_, body) =
            parse_wkt_nested_element(arguments[index])?.ok_or(StoreError::InvalidSchema)?;
        validate_wkt_unit_production("ANGLEUNIT", body)?;
        index += 1;
    }
    validate_strict_wkt_ids(&arguments[index..], MAX_BASE_CRS_IDENTIFIERS)
}

fn valid_wkt_base_projected_crs_productions(value: &str) -> bool {
    const MAX_BASE_PROJECTED_CRS_ELEMENTS: usize = 256;
    let bytes = value.as_bytes();
    let mut count = 0_usize;
    let mut index = 0_usize;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => match skip_wkt_quoted(bytes, index) {
                Ok(next) => index = next,
                Err(_) => return false,
            },
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                let start = index;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                if !value[start..index].eq_ignore_ascii_case("BASEPROJCRS") {
                    continue;
                }
                let open = skip_wkt_whitespace(bytes, index);
                if !bytes
                    .get(open)
                    .is_some_and(|byte| matches!(byte, b'[' | b'('))
                {
                    continue;
                }
                count += 1;
                if count > MAX_BASE_PROJECTED_CRS_ELEMENTS {
                    return false;
                }
                let Ok(close) = matching_wkt_close(bytes, open) else {
                    return false;
                };
                if validate_wkt_base_projected_crs_production(&value[open + 1..close]).is_err() {
                    return false;
                }
                index = close + 1;
            }
            _ => index += 1,
        }
    }
    true
}

fn validate_wkt_base_projected_crs_production(value: &str) -> Result<(), StoreError> {
    const MAX_BASE_PROJECTED_CRS_IDENTIFIERS: usize = 16;
    let arguments = split_wkt_arguments(value, MAX_BASE_PROJECTED_CRS_IDENTIFIERS + 4)?;
    if !(3..=MAX_BASE_PROJECTED_CRS_IDENTIFIERS + 3).contains(&arguments.len()) {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;

    let Some((base_keyword, base_body)) = parse_wkt_nested_element(arguments[1])? else {
        return Err(StoreError::InvalidSchema);
    };
    if !matches!(
        base_keyword.as_str(),
        "BASEGEOGCRS" | "BASEGEODCRS" | "BASEGEODETICCRS"
    ) {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_base_geodetic_crs_production(base_body)?;

    let Some((conversion_keyword, conversion_body)) = parse_wkt_nested_element(arguments[2])?
    else {
        return Err(StoreError::InvalidSchema);
    };
    if conversion_keyword != "CONVERSION" {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_conversion_production(&conversion_keyword, conversion_body)?;
    validate_strict_wkt_ids(&arguments[3..], MAX_BASE_PROJECTED_CRS_IDENTIFIERS)
}

fn valid_wkt_base_non_geodetic_crs_productions(value: &str) -> bool {
    const MAX_EACH_BASE_CRS_FAMILY: usize = 256;
    let bytes = value.as_bytes();
    let mut counts = [0_usize; 4];
    let mut index = 0_usize;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => match skip_wkt_quoted(bytes, index) {
                Ok(next) => index = next,
                Err(_) => return false,
            },
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                let start = index;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                let keyword = value[start..index].to_ascii_uppercase();
                let kind = match keyword.as_str() {
                    "BASEVERTCRS" => 0_usize,
                    "BASEENGCRS" => 1_usize,
                    "BASEPARAMCRS" => 2_usize,
                    "BASETIMECRS" => 3_usize,
                    _ => continue,
                };
                let open = skip_wkt_whitespace(bytes, index);
                if !bytes
                    .get(open)
                    .is_some_and(|byte| matches!(byte, b'[' | b'('))
                {
                    continue;
                }
                counts[kind] += 1;
                if counts[kind] > MAX_EACH_BASE_CRS_FAMILY {
                    return false;
                }
                let Ok(close) = matching_wkt_close(bytes, open) else {
                    return false;
                };
                if validate_wkt_base_non_geodetic_crs_production(&keyword, &value[open + 1..close])
                    .is_err()
                {
                    return false;
                }
                index = close + 1;
            }
            _ => index += 1,
        }
    }
    true
}

fn validate_wkt_base_non_geodetic_crs_production(
    keyword: &str,
    value: &str,
) -> Result<(), StoreError> {
    const MAX_BASE_CRS_IDENTIFIERS: usize = 16;
    let arguments = split_wkt_arguments(value, MAX_BASE_CRS_IDENTIFIERS + 4)?;
    if !(2..=MAX_BASE_CRS_IDENTIFIERS + 3).contains(&arguments.len()) {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;

    let mut index = 1_usize;
    let dynamic = keyword == "BASEVERTCRS" && nested_wkt_keyword(arguments.get(index), "DYNAMIC")?;
    if dynamic {
        let (_, body) =
            parse_wkt_nested_element(arguments[index])?.ok_or(StoreError::InvalidSchema)?;
        validate_wkt_dynamic_production(body)?;
        index += 1;
    }
    let Some((datum_keyword, datum_body)) = arguments
        .get(index)
        .map(|argument| parse_wkt_nested_element(argument))
        .transpose()?
        .flatten()
    else {
        return Err(StoreError::InvalidSchema);
    };
    let valid_datum = match keyword {
        "BASEVERTCRS" => {
            matches!(datum_keyword.as_str(), "VDATUM" | "VRF" | "VERTICALDATUM")
                || (!dynamic && datum_keyword == "ENSEMBLE")
        }
        "BASEENGCRS" => matches!(datum_keyword.as_str(), "EDATUM" | "ENGINEERINGDATUM"),
        "BASEPARAMCRS" => matches!(datum_keyword.as_str(), "PDATUM" | "PARAMETRICDATUM"),
        "BASETIMECRS" => matches!(datum_keyword.as_str(), "TDATUM" | "TIMEDATUM"),
        _ => false,
    };
    if !valid_datum {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_datum_production(&datum_keyword, datum_body)?;
    index += 1;
    validate_strict_wkt_ids(&arguments[index..], MAX_BASE_CRS_IDENTIFIERS)
}

fn valid_wkt_derived_projected_crs_productions(value: &str) -> bool {
    const MAX_DERIVED_PROJECTED_CRS_ELEMENTS: usize = 256;
    let bytes = value.as_bytes();
    let mut count = 0_usize;
    let mut index = 0_usize;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => match skip_wkt_quoted(bytes, index) {
                Ok(next) => index = next,
                Err(_) => return false,
            },
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                let start = index;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                if !value[start..index].eq_ignore_ascii_case("DERIVEDPROJCRS") {
                    continue;
                }
                let open = skip_wkt_whitespace(bytes, index);
                if !bytes
                    .get(open)
                    .is_some_and(|byte| matches!(byte, b'[' | b'('))
                {
                    continue;
                }
                count += 1;
                if count > MAX_DERIVED_PROJECTED_CRS_ELEMENTS {
                    return false;
                }
                let Ok(close) = matching_wkt_close(bytes, open) else {
                    return false;
                };
                if validate_wkt_derived_projected_crs_production(&value[open + 1..close]).is_err() {
                    return false;
                }
                index = close + 1;
            }
            _ => index += 1,
        }
    }
    true
}

fn validate_wkt_derived_projected_crs_production(value: &str) -> Result<(), StoreError> {
    const MAX_ROOT_ARGUMENTS: usize = 288;
    let arguments = split_wkt_arguments(value, MAX_ROOT_ARGUMENTS)?;
    if arguments.len() < 5 {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;

    let Some((base_keyword, base_body)) = parse_wkt_nested_element(arguments[1])? else {
        return Err(StoreError::InvalidSchema);
    };
    if base_keyword != "BASEPROJCRS" {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_base_projected_crs_production(base_body)?;

    let Some((conversion_keyword, conversion_body)) = parse_wkt_nested_element(arguments[2])?
    else {
        return Err(StoreError::InvalidSchema);
    };
    if conversion_keyword != "DERIVINGCONVERSION" {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_conversion_production(&conversion_keyword, conversion_body)?;

    let index = validate_wkt_derived_projected_coordinate_system(&arguments, 3)?;
    validate_wkt_crs_tail(&arguments[index..])
}

fn valid_wkt_derived_vertical_crs_productions(value: &str) -> bool {
    const MAX_DERIVED_VERTICAL_CRS_ELEMENTS: usize = 256;
    let bytes = value.as_bytes();
    let mut count = 0_usize;
    let mut index = 0_usize;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => match skip_wkt_quoted(bytes, index) {
                Ok(next) => index = next,
                Err(_) => return false,
            },
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                let start = index;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                if !matches!(
                    value[start..index].to_ascii_uppercase().as_str(),
                    "VERTCRS" | "VERTICALCRS"
                ) {
                    continue;
                }
                let open = skip_wkt_whitespace(bytes, index);
                if !bytes
                    .get(open)
                    .is_some_and(|byte| matches!(byte, b'[' | b'('))
                {
                    continue;
                }
                let Ok(close) = matching_wkt_close(bytes, open) else {
                    return false;
                };
                let body = &value[open + 1..close];
                let Ok(arguments) = split_wkt_arguments(body, 288) else {
                    return false;
                };
                let derived_marker = arguments.iter().skip(1).any(|argument| {
                    parse_wkt_nested_element(argument)
                        .ok()
                        .flatten()
                        .is_some_and(|(keyword, _)| {
                            matches!(keyword.as_str(), "BASEVERTCRS" | "DERIVINGCONVERSION")
                        })
                });
                if derived_marker {
                    count += 1;
                    if count > MAX_DERIVED_VERTICAL_CRS_ELEMENTS
                        || validate_wkt_derived_vertical_crs_production(&arguments).is_err()
                    {
                        return false;
                    }
                }
                index = close + 1;
            }
            _ => index += 1,
        }
    }
    true
}

fn validate_wkt_derived_vertical_crs_production(arguments: &[&str]) -> Result<(), StoreError> {
    if arguments.len() < 5 {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;

    let Some((base_keyword, base_body)) = parse_wkt_nested_element(arguments[1])? else {
        return Err(StoreError::InvalidSchema);
    };
    if base_keyword != "BASEVERTCRS" {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_base_non_geodetic_crs_production(&base_keyword, base_body)?;

    let Some((conversion_keyword, conversion_body)) = parse_wkt_nested_element(arguments[2])?
    else {
        return Err(StoreError::InvalidSchema);
    };
    if conversion_keyword != "DERIVINGCONVERSION" {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_conversion_production(&conversion_keyword, conversion_body)?;

    let index = validate_wkt_vertical_coordinate_system(arguments, 3)?;
    validate_wkt_crs_tail(&arguments[index..])
}

fn validate_wkt_vertical_coordinate_system(
    arguments: &[&str],
    start: usize,
) -> Result<usize, StoreError> {
    let Some((cs_keyword, cs_body)) = arguments
        .get(start)
        .map(|argument| parse_wkt_nested_element(argument))
        .transpose()?
        .flatten()
    else {
        return Err(StoreError::InvalidSchema);
    };
    if cs_keyword != "CS" {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_cs_production(cs_body)?;
    let cs_arguments = split_wkt_arguments(cs_body, 19)?;
    if !cs_arguments[0].trim().eq_ignore_ascii_case("vertical") || cs_arguments[1].trim() != "1" {
        return Err(StoreError::InvalidSchema);
    }

    let Some((axis_keyword, axis_body)) = arguments
        .get(start + 1)
        .map(|argument| parse_wkt_nested_element(argument))
        .transpose()?
        .flatten()
    else {
        return Err(StoreError::InvalidSchema);
    };
    if axis_keyword != "AXIS" {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_axis_production(axis_body)?;
    let axis_arguments = split_wkt_arguments(axis_body, 22)?;
    if !matches!(
        axis_arguments[1].trim().to_ascii_uppercase().as_str(),
        "UP" | "DOWN"
    ) {
        return Err(StoreError::InvalidSchema);
    }
    let (order, axis_has_unit) = wkt_axis_order_and_unit(axis_body)?;
    if order.is_some_and(|order| order != 1)
        || (axis_has_unit && !wkt_axis_unit_is(axis_body, "LENGTHUNIT")?)
    {
        return Err(StoreError::InvalidSchema);
    }

    let mut index = start + 2;
    let common_unit = nested_wkt_keyword(arguments.get(index), "LENGTHUNIT")?;
    if common_unit {
        let (_, body) =
            parse_wkt_nested_element(arguments[index])?.ok_or(StoreError::InvalidSchema)?;
        validate_wkt_unit_production("LENGTHUNIT", body)?;
        index += 1;
    }
    if axis_has_unit == common_unit {
        return Err(StoreError::InvalidSchema);
    }
    Ok(index)
}

fn wkt_axis_unit_is(value: &str, expected: &str) -> Result<bool, StoreError> {
    let arguments = split_wkt_arguments(value, 22)?;
    Ok(arguments[2..].iter().any(|argument| {
        parse_wkt_nested_element(argument)
            .ok()
            .flatten()
            .is_some_and(|(keyword, _)| keyword == expected)
    }))
}

fn wkt_axis_unit_is_spatial(value: &str) -> Result<bool, StoreError> {
    let arguments = split_wkt_arguments(value, 22)?;
    Ok(arguments[2..].iter().any(|argument| {
        parse_wkt_nested_element(argument)
            .ok()
            .flatten()
            .is_some_and(|(keyword, _)| {
                matches!(
                    keyword.as_str(),
                    "ANGLEUNIT" | "LENGTHUNIT" | "PARAMETRICUNIT" | "SCALEUNIT"
                )
            })
    }))
}

fn valid_wkt_direct_geodetic_geographic_projected_crs_productions(value: &str) -> bool {
    const MAX_EACH_DIRECT_CRS_FAMILY: usize = 256;
    let bytes = value.as_bytes();
    let mut counts = [0_usize; 3];
    let mut index = 0_usize;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => match skip_wkt_quoted(bytes, index) {
                Ok(next) => index = next,
                Err(_) => return false,
            },
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                let start = index;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                let keyword = value[start..index].to_ascii_uppercase();
                let family = match keyword.as_str() {
                    "GEODCRS" | "GEODETICCRS" => 0_usize,
                    "GEOGCRS" | "GEOGRAPHICCRS" => 1_usize,
                    "PROJCRS" | "PROJECTEDCRS" => 2_usize,
                    _ => continue,
                };
                let open = skip_wkt_whitespace(bytes, index);
                if !bytes
                    .get(open)
                    .is_some_and(|byte| matches!(byte, b'[' | b'('))
                {
                    continue;
                }
                let Ok(close) = matching_wkt_close(bytes, open) else {
                    return false;
                };
                let body = &value[open + 1..close];
                let Ok(arguments) = split_wkt_arguments(body, 288) else {
                    return false;
                };
                let derived_marker = family < 2
                    && arguments.iter().skip(1).any(|argument| {
                        parse_wkt_nested_element(argument)
                            .ok()
                            .flatten()
                            .is_some_and(|(child, _)| {
                                child.starts_with("BASE") || child == "DERIVINGCONVERSION"
                            })
                    });
                if !derived_marker {
                    counts[family] += 1;
                    if counts[family] > MAX_EACH_DIRECT_CRS_FAMILY
                        || validate_wkt_direct_geodetic_geographic_projected_crs_production(
                            family, &arguments,
                        )
                        .is_err()
                    {
                        return false;
                    }
                }
                index = close + 1;
            }
            _ => index += 1,
        }
    }
    true
}

fn valid_wkt_compound_crs_productions(value: &str) -> bool {
    const MAX_COMPOUND_CRS_ELEMENTS: usize = 256;
    let bytes = value.as_bytes();
    let mut count = 0_usize;
    let mut index = 0_usize;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => match skip_wkt_quoted(bytes, index) {
                Ok(next) => index = next,
                Err(_) => return false,
            },
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                let start = index;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                if !value[start..index].eq_ignore_ascii_case("COMPOUNDCRS") {
                    continue;
                }
                let open = skip_wkt_whitespace(bytes, index);
                if !bytes
                    .get(open)
                    .is_some_and(|byte| matches!(byte, b'[' | b'('))
                {
                    continue;
                }
                count += 1;
                if count > MAX_COMPOUND_CRS_ELEMENTS {
                    return false;
                }
                let Ok(close) = matching_wkt_close(bytes, open) else {
                    return false;
                };
                if validate_wkt_compound_crs_production(&value[open + 1..close]).is_err() {
                    return false;
                }
                index = close + 1;
            }
            _ => index += 1,
        }
    }
    true
}

fn validate_wkt_compound_crs_production(value: &str) -> Result<(), StoreError> {
    const MAX_COMPOUND_COMPONENTS: usize = 16;
    let arguments = split_wkt_arguments(value, MAX_COMPOUND_COMPONENTS + 24)?;
    if arguments.len() < 3 {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;
    let mut index = 1_usize;
    let mut components = 0_usize;
    let mut seen = Vec::with_capacity(MAX_COMPOUND_COMPONENTS);
    let mut component_profiles = Vec::with_capacity(MAX_COMPOUND_COMPONENTS);
    while let Some(argument) = arguments.get(index) {
        let Some((keyword, _)) = parse_wkt_nested_element(argument)? else {
            break;
        };
        if !is_wkt_single_crs_keyword(&keyword) {
            break;
        }
        let canonical = canonical_wkt_component(argument)?;
        components += 1;
        if components > MAX_COMPOUND_COMPONENTS
            || seen.contains(&canonical)
            || !valid_crs_wkt(argument)
        {
            return Err(StoreError::InvalidSchema);
        }
        component_profiles.push(wkt_compound_component_profile(argument, &keyword)?);
        seen.push(canonical);
        index += 1;
    }
    if components < 2 {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_compound_component_combination(&component_profiles)?;
    validate_wkt_crs_tail(&arguments[index..])
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum WktCompoundComponentProfile {
    Horizontal2d,
    Vertical,
    NearVerticalEngineering1d,
    OtherSpatial,
    Parametric,
    Temporal,
}

fn canonical_wkt_component(value: &str) -> Result<String, StoreError> {
    let mut canonical = String::with_capacity(value.len());
    let mut quoted = false;
    for character in value.chars() {
        if character == '"' {
            quoted = !quoted;
            canonical.push(character);
        } else if quoted {
            canonical.push(character);
        } else if !character.is_whitespace() {
            canonical.extend(character.to_lowercase());
        }
    }
    if quoted {
        return Err(StoreError::InvalidSchema);
    }
    Ok(canonical)
}

fn wkt_compound_component_profile(
    value: &str,
    keyword: &str,
) -> Result<WktCompoundComponentProfile, StoreError> {
    match keyword {
        "VERTCRS" | "VERTICALCRS" => Ok(WktCompoundComponentProfile::Vertical),
        "PARAMETRICCRS" => Ok(WktCompoundComponentProfile::Parametric),
        "TIMECRS" => Ok(WktCompoundComponentProfile::Temporal),
        "GEODCRS" | "GEODETICCRS" | "GEOGCRS" | "GEOGRAPHICCRS" | "PROJCRS" | "PROJECTEDCRS"
        | "DERIVEDPROJCRS" | "ENGCRS" | "ENGINEERINGCRS" => {
            let coordinate_system = single_direct_wkt_child(value, &["CS"])?;
            let open = coordinate_system
                .bytes()
                .position(|byte| matches!(byte, b'[' | b'('))
                .ok_or(StoreError::InvalidSchema)?;
            let close = matching_wkt_close(coordinate_system.as_bytes(), open)?;
            let arguments = split_wkt_arguments(&coordinate_system[open + 1..close], 19)?;
            let cs_type = arguments
                .first()
                .ok_or(StoreError::InvalidSchema)?
                .trim()
                .to_ascii_uppercase();
            let dimension = arguments
                .get(1)
                .ok_or(StoreError::InvalidSchema)?
                .trim()
                .parse::<usize>()
                .map_err(|_| StoreError::InvalidSchema)?;
            if dimension == 2
                && matches!(
                    keyword,
                    "GEODCRS"
                        | "GEODETICCRS"
                        | "GEOGCRS"
                        | "GEOGRAPHICCRS"
                        | "PROJCRS"
                        | "PROJECTEDCRS"
                        | "DERIVEDPROJCRS"
                        | "ENGCRS"
                        | "ENGINEERINGCRS"
                )
            {
                return Ok(WktCompoundComponentProfile::Horizontal2d);
            }
            if matches!(keyword, "ENGCRS" | "ENGINEERINGCRS")
                && dimension == 1
                && cs_type == "LINEAR"
            {
                let axis = single_direct_wkt_child(value, &["AXIS"])?;
                let axis_open = axis
                    .bytes()
                    .position(|byte| matches!(byte, b'[' | b'('))
                    .ok_or(StoreError::InvalidSchema)?;
                let axis_close = matching_wkt_close(axis.as_bytes(), axis_open)?;
                let axis_arguments = split_wkt_arguments(&axis[axis_open + 1..axis_close], 22)?;
                if axis_arguments.get(1).is_some_and(|direction| {
                    matches!(
                        direction.trim().to_ascii_uppercase().as_str(),
                        "UP" | "DOWN"
                    )
                }) {
                    return Ok(WktCompoundComponentProfile::NearVerticalEngineering1d);
                }
            }
            Ok(WktCompoundComponentProfile::OtherSpatial)
        }
        _ => Err(StoreError::InvalidSchema),
    }
}

fn validate_wkt_compound_component_combination(
    profiles: &[WktCompoundComponentProfile],
) -> Result<(), StoreError> {
    let parametric = profiles
        .iter()
        .filter(|profile| **profile == WktCompoundComponentProfile::Parametric)
        .count();
    let spatial = profiles
        .iter()
        .copied()
        .filter(|profile| {
            !matches!(
                profile,
                WktCompoundComponentProfile::Parametric | WktCompoundComponentProfile::Temporal
            )
        })
        .collect::<Vec<_>>();
    let spatial_valid = match spatial.as_slice() {
        [] | [_] => true,
        [first, second] => matches!(
            (*first, *second),
            (
                WktCompoundComponentProfile::Horizontal2d,
                WktCompoundComponentProfile::Vertical
                    | WktCompoundComponentProfile::NearVerticalEngineering1d
            ) | (
                WktCompoundComponentProfile::Vertical
                    | WktCompoundComponentProfile::NearVerticalEngineering1d,
                WktCompoundComponentProfile::Horizontal2d
            ) | (
                WktCompoundComponentProfile::NearVerticalEngineering1d,
                WktCompoundComponentProfile::Vertical
            ) | (
                WktCompoundComponentProfile::Vertical,
                WktCompoundComponentProfile::NearVerticalEngineering1d
            )
        ),
        _ => false,
    };
    let parametric_spatial_valid = parametric == 0
        || spatial.is_empty()
        || spatial.contains(&WktCompoundComponentProfile::Horizontal2d);
    if !spatial_valid || !parametric_spatial_valid {
        return Err(StoreError::InvalidSchema);
    }
    Ok(())
}

fn is_wkt_single_crs_keyword(keyword: &str) -> bool {
    matches!(
        keyword,
        "GEODCRS"
            | "GEODETICCRS"
            | "GEOGCRS"
            | "GEOGRAPHICCRS"
            | "PROJCRS"
            | "PROJECTEDCRS"
            | "VERTCRS"
            | "VERTICALCRS"
            | "ENGCRS"
            | "ENGINEERINGCRS"
            | "PARAMETRICCRS"
            | "TIMECRS"
            | "DERIVEDPROJCRS"
    )
}

fn valid_wkt_bound_crs_productions(value: &str) -> bool {
    const MAX_BOUND_CRS_ELEMENTS: usize = 256;
    let bytes = value.as_bytes();
    let mut count = 0_usize;
    let mut index = 0_usize;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => match skip_wkt_quoted(bytes, index) {
                Ok(next) => index = next,
                Err(_) => return false,
            },
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                let start = index;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                if !value[start..index].eq_ignore_ascii_case("BOUNDCRS") {
                    continue;
                }
                let open = skip_wkt_whitespace(bytes, index);
                if !bytes
                    .get(open)
                    .is_some_and(|byte| matches!(byte, b'[' | b'('))
                {
                    continue;
                }
                count += 1;
                if count > MAX_BOUND_CRS_ELEMENTS {
                    return false;
                }
                let Ok(close) = matching_wkt_close(bytes, open) else {
                    return false;
                };
                if validate_wkt_bound_crs_production(&value[open + 1..close]).is_err() {
                    return false;
                }
                index = close + 1;
            }
            _ => index += 1,
        }
    }
    true
}

fn validate_wkt_bound_crs_production(value: &str) -> Result<(), StoreError> {
    let arguments = split_wkt_arguments(value, 27)?;
    if arguments.len() < 3 {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_crs_wrapper(arguments[0], "SOURCECRS")?;
    validate_wkt_crs_wrapper(arguments[1], "TARGETCRS")?;
    let Some((transformation_keyword, transformation_body)) =
        parse_wkt_nested_element(arguments[2])?
    else {
        return Err(StoreError::InvalidSchema);
    };
    if transformation_keyword != "ABRIDGEDTRANSFORMATION" {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_abridged_transformation_production(transformation_body)?;
    validate_wkt_crs_tail(&arguments[3..])
}

fn validate_wkt_crs_wrapper(value: &str, expected: &str) -> Result<(), StoreError> {
    let Some((keyword, body)) = parse_wkt_nested_element(value)? else {
        return Err(StoreError::InvalidSchema);
    };
    if keyword != expected {
        return Err(StoreError::InvalidSchema);
    }
    let arguments = split_wkt_arguments(body, 2)?;
    if arguments.len() != 1 {
        return Err(StoreError::InvalidSchema);
    }
    let Some((crs_keyword, _)) = parse_wkt_nested_element(arguments[0])? else {
        return Err(StoreError::InvalidSchema);
    };
    if (!is_wkt_single_crs_keyword(&crs_keyword) && crs_keyword != "COMPOUNDCRS")
        || !valid_crs_wkt(arguments[0])
    {
        return Err(StoreError::InvalidSchema);
    }
    Ok(())
}

fn valid_wkt_abridged_transformation_productions(value: &str) -> bool {
    const MAX_ABRIDGED_TRANSFORMATIONS: usize = 256;
    let bytes = value.as_bytes();
    let mut count = 0_usize;
    let mut index = 0_usize;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => match skip_wkt_quoted(bytes, index) {
                Ok(next) => index = next,
                Err(_) => return false,
            },
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                let start = index;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                if !value[start..index].eq_ignore_ascii_case("ABRIDGEDTRANSFORMATION") {
                    continue;
                }
                let open = skip_wkt_whitespace(bytes, index);
                if !bytes
                    .get(open)
                    .is_some_and(|byte| matches!(byte, b'[' | b'('))
                {
                    continue;
                }
                count += 1;
                if count > MAX_ABRIDGED_TRANSFORMATIONS {
                    return false;
                }
                let Ok(close) = matching_wkt_close(bytes, open) else {
                    return false;
                };
                if validate_wkt_abridged_transformation_production(&value[open + 1..close]).is_err()
                {
                    return false;
                }
                index = close + 1;
            }
            _ => index += 1,
        }
    }
    true
}

fn validate_wkt_abridged_transformation_production(value: &str) -> Result<(), StoreError> {
    const MAX_OPERATION_ARGUMENTS: usize = 256;
    let arguments = split_wkt_arguments(value, MAX_OPERATION_ARGUMENTS + 24)?;
    if arguments.len() < 2 {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;
    let mut index = 1_usize;
    if nested_wkt_keyword(arguments.get(index), "VERSION")? {
        let (_, body) =
            parse_wkt_nested_element(arguments[index])?.ok_or(StoreError::InvalidSchema)?;
        validate_single_quoted_wkt_production(body)?;
        index += 1;
    }
    let Some((method_keyword, method_body)) = arguments
        .get(index)
        .map(|argument| parse_wkt_nested_element(argument))
        .transpose()?
        .flatten()
    else {
        return Err(StoreError::InvalidSchema);
    };
    if method_keyword != "METHOD" {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_method_production(&method_keyword, method_body)?;
    let method = arguments[index];
    index += 1;

    let operation_start = index;
    let mut operation_arguments = 0_usize;
    while let Some(argument) = arguments.get(index) {
        let Some((keyword, body)) = parse_wkt_nested_element(argument)? else {
            break;
        };
        if !matches!(keyword.as_str(), "PARAMETER" | "PARAMETERFILE") {
            break;
        }
        operation_arguments += 1;
        if operation_arguments > MAX_OPERATION_ARGUMENTS {
            return Err(StoreError::InvalidSchema);
        }
        if keyword == "PARAMETER" {
            validate_wkt_abridged_parameter_production(body)?;
        } else {
            validate_wkt_parameter_file_production(body)?;
        }
        index += 1;
    }
    validate_known_wkt_abridged_method(method, &arguments[operation_start..index])?;
    validate_wkt_crs_tail(&arguments[index..])
}

fn validate_wkt_abridged_parameter_production(value: &str) -> Result<(), StoreError> {
    const MAX_PARAMETER_IDENTIFIERS: usize = 16;
    let arguments = split_wkt_arguments(value, MAX_PARAMETER_IDENTIFIERS + 3)?;
    if !(2..=MAX_PARAMETER_IDENTIFIERS + 2).contains(&arguments.len()) {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;
    if !valid_finite_wkt_number(arguments[1]) {
        return Err(StoreError::InvalidSchema);
    }
    validate_strict_wkt_ids(&arguments[2..], MAX_PARAMETER_IDENTIFIERS)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum WktOperationArgumentKind {
    Parameter,
    ParameterFile,
}

type WktOperationArgumentProfile = (&'static str, u32, WktOperationArgumentKind);

fn validate_known_wkt_abridged_method(
    method: &str,
    operation_arguments: &[&str],
) -> Result<(), StoreError> {
    let Some(method_epsg) = single_optional_wkt_epsg_identifier(method)? else {
        return Ok(());
    };
    let Some(expected) = known_wkt_abridged_method_profile(method_epsg) else {
        return Ok(());
    };
    if operation_arguments.len() != expected.len() {
        return Err(StoreError::InvalidSchema);
    }
    let mut seen = vec![false; expected.len()];
    for argument in operation_arguments {
        let Some((keyword, body)) = parse_wkt_nested_element(argument)? else {
            return Err(StoreError::InvalidSchema);
        };
        let kind = match keyword.as_str() {
            "PARAMETER" => WktOperationArgumentKind::Parameter,
            "PARAMETERFILE" => WktOperationArgumentKind::ParameterFile,
            _ => return Err(StoreError::InvalidSchema),
        };
        let values = split_wkt_arguments(body, 18)?;
        let parsed_name = parse_wkt_scalar(values.first().ok_or(StoreError::InvalidSchema)?)?;
        let name = normalize_wkt_operation_name(&parsed_name);
        let position = expected
            .iter()
            .position(|profile| profile.0.as_bytes() == name.as_slice() && profile.2 == kind)
            .ok_or(StoreError::InvalidSchema)?;
        if seen[position] {
            return Err(StoreError::InvalidSchema);
        }
        seen[position] = true;
        validate_optional_component_epsg(argument, expected[position].1)?;
        if expected[position].1 == 8611 {
            let _scale = parse_wkt_scalar(values.get(1).ok_or(StoreError::InvalidSchema)?)?
                .parse::<f64>()
                .ok()
                .filter(|value| value.is_finite() && *value > 0.0)
                .ok_or(StoreError::InvalidSchema)?;
        }
    }
    Ok(())
}

const WKT_GEOCENTRIC_TRANSLATION: &[WktOperationArgumentProfile] = &[
    (
        "xaxistranslation",
        8605,
        WktOperationArgumentKind::Parameter,
    ),
    (
        "yaxistranslation",
        8606,
        WktOperationArgumentKind::Parameter,
    ),
    (
        "zaxistranslation",
        8607,
        WktOperationArgumentKind::Parameter,
    ),
];
const WKT_SEVEN_PARAMETER_TRANSFORMATION: &[WktOperationArgumentProfile] = &[
    (
        "xaxistranslation",
        8605,
        WktOperationArgumentKind::Parameter,
    ),
    (
        "yaxistranslation",
        8606,
        WktOperationArgumentKind::Parameter,
    ),
    (
        "zaxistranslation",
        8607,
        WktOperationArgumentKind::Parameter,
    ),
    ("xaxisrotation", 8608, WktOperationArgumentKind::Parameter),
    ("yaxisrotation", 8609, WktOperationArgumentKind::Parameter),
    ("zaxisrotation", 8610, WktOperationArgumentKind::Parameter),
    ("scaledifference", 8611, WktOperationArgumentKind::Parameter),
];
const WKT_MOLODENSKY_BADEKAS: &[WktOperationArgumentProfile] = &[
    (
        "xaxistranslation",
        8605,
        WktOperationArgumentKind::Parameter,
    ),
    (
        "yaxistranslation",
        8606,
        WktOperationArgumentKind::Parameter,
    ),
    (
        "zaxistranslation",
        8607,
        WktOperationArgumentKind::Parameter,
    ),
    ("xaxisrotation", 8608, WktOperationArgumentKind::Parameter),
    ("yaxisrotation", 8609, WktOperationArgumentKind::Parameter),
    ("zaxisrotation", 8610, WktOperationArgumentKind::Parameter),
    ("scaledifference", 8611, WktOperationArgumentKind::Parameter),
    (
        "ordinate1ofevaluationpoint",
        8617,
        WktOperationArgumentKind::Parameter,
    ),
    (
        "ordinate2ofevaluationpoint",
        8618,
        WktOperationArgumentKind::Parameter,
    ),
    (
        "ordinate3ofevaluationpoint",
        8667,
        WktOperationArgumentKind::Parameter,
    ),
];
const WKT_NTV2: &[WktOperationArgumentProfile] = &[(
    "latitudeandlongitudedifferencefile",
    8656,
    WktOperationArgumentKind::ParameterFile,
)];
const WKT_NADCON: &[WktOperationArgumentProfile] = &[
    (
        "latitudedifferencefile",
        8657,
        WktOperationArgumentKind::ParameterFile,
    ),
    (
        "longitudedifferencefile",
        8658,
        WktOperationArgumentKind::ParameterFile,
    ),
];
const WKT_NADCON_3D: &[WktOperationArgumentProfile] = &[
    (
        "latitudedifferencefile",
        8657,
        WktOperationArgumentKind::ParameterFile,
    ),
    (
        "longitudedifferencefile",
        8658,
        WktOperationArgumentKind::ParameterFile,
    ),
    (
        "ellipsoidalheightdifferencefile",
        1058,
        WktOperationArgumentKind::ParameterFile,
    ),
];
const WKT_VERTICAL_OFFSET: &[WktOperationArgumentProfile] =
    &[("verticaloffset", 8603, WktOperationArgumentKind::Parameter)];
const WKT_LONGITUDE_ROTATION: &[WktOperationArgumentProfile] = &[(
    "longituderotation",
    8602,
    WktOperationArgumentKind::Parameter,
)];

fn known_wkt_abridged_method_profile(
    method_epsg: u32,
) -> Option<&'static [WktOperationArgumentProfile]> {
    match method_epsg {
        1031 => Some(WKT_GEOCENTRIC_TRANSLATION),
        1032 | 1033 => Some(WKT_SEVEN_PARAMETER_TRANSFORMATION),
        1034 => Some(WKT_MOLODENSKY_BADEKAS),
        9615 => Some(WKT_NTV2),
        9613 => Some(WKT_NADCON),
        1075 => Some(WKT_NADCON_3D),
        9616 => Some(WKT_VERTICAL_OFFSET),
        9601 => Some(WKT_LONGITUDE_ROTATION),
        _ => None,
    }
}

fn single_optional_wkt_epsg_identifier(value: &str) -> Result<Option<u32>, StoreError> {
    let mut epsg = None;
    for (authority, code) in top_level_wkt_identifiers(value)? {
        if !authority.eq_ignore_ascii_case("EPSG") {
            continue;
        }
        let code = code
            .parse::<u32>()
            .ok()
            .filter(|code| *code > 0)
            .ok_or(StoreError::InvalidSchema)?;
        if epsg.replace(code).is_some() {
            return Err(StoreError::InvalidSchema);
        }
    }
    Ok(epsg)
}

fn normalize_wkt_operation_name(value: &str) -> Vec<u8> {
    value
        .bytes()
        .filter(u8::is_ascii_alphanumeric)
        .map(|byte| byte.to_ascii_lowercase())
        .collect()
}

fn valid_wkt_legacy_vertical_local_crs_productions(value: &str) -> bool {
    const MAX_EACH_LEGACY_CRS_FAMILY: usize = 256;
    let bytes = value.as_bytes();
    let mut counts = [0_usize; 2];
    let mut index = 0_usize;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => match skip_wkt_quoted(bytes, index) {
                Ok(next) => index = next,
                Err(_) => return false,
            },
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                let start = index;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                let family = match value[start..index].to_ascii_uppercase().as_str() {
                    "VERT_CS" => 0_usize,
                    "LOCAL_CS" => 1_usize,
                    _ => continue,
                };
                let open = skip_wkt_whitespace(bytes, index);
                if !bytes
                    .get(open)
                    .is_some_and(|byte| matches!(byte, b'[' | b'('))
                {
                    continue;
                }
                counts[family] += 1;
                if counts[family] > MAX_EACH_LEGACY_CRS_FAMILY {
                    return false;
                }
                let Ok(close) = matching_wkt_close(bytes, open) else {
                    return false;
                };
                if validate_wkt_legacy_vertical_local_crs_production(
                    family,
                    &value[open + 1..close],
                )
                .is_err()
                {
                    return false;
                }
                index = close + 1;
            }
            _ => index += 1,
        }
    }
    true
}

fn validate_wkt_legacy_vertical_local_crs_production(
    family: usize,
    value: &str,
) -> Result<(), StoreError> {
    let arguments = split_wkt_arguments(value, 6)?;
    if !(3..=5).contains(&arguments.len()) {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;
    let Some((datum_keyword, datum_body)) = parse_wkt_nested_element(arguments[1])? else {
        return Err(StoreError::InvalidSchema);
    };
    let expected_datum = if family == 0 {
        "VERT_DATUM"
    } else {
        "LOCAL_DATUM"
    };
    if datum_keyword != expected_datum {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_legacy_typed_datum_production(datum_body)?;
    let Some((unit_keyword, unit_body)) = parse_wkt_nested_element(arguments[2])? else {
        return Err(StoreError::InvalidSchema);
    };
    if unit_keyword != "UNIT" {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_unit_production(&unit_keyword, unit_body)?;

    let mut index = 3_usize;
    if nested_wkt_keyword(arguments.get(index), "AXIS")? {
        let (_, body) =
            parse_wkt_nested_element(arguments[index])?.ok_or(StoreError::InvalidSchema)?;
        let direction = validate_wkt1_axis_production(body)?;
        if family == 0 && !matches!(direction.as_str(), "UP" | "DOWN") {
            return Err(StoreError::InvalidSchema);
        }
        index += 1;
    }
    if let Some(authority) = arguments.get(index) {
        let Some((keyword, body)) = parse_wkt_nested_element(authority)? else {
            return Err(StoreError::InvalidSchema);
        };
        if keyword != "AUTHORITY" {
            return Err(StoreError::InvalidSchema);
        }
        parse_wkt_crs_identifier_arguments(&keyword, body)?;
        index += 1;
    }
    if index != arguments.len() {
        return Err(StoreError::InvalidSchema);
    }
    Ok(())
}

fn valid_wkt_legacy_geodetic_projected_compound_crs_productions(value: &str) -> bool {
    const MAX_EACH_LEGACY_CRS_FAMILY: usize = 256;
    let bytes = value.as_bytes();
    let mut counts = [0_usize; 4];
    let mut index = 0_usize;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => match skip_wkt_quoted(bytes, index) {
                Ok(next) => index = next,
                Err(_) => return false,
            },
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                let start = index;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                let family = match value[start..index].to_ascii_uppercase().as_str() {
                    "GEOGCS" => 0_usize,
                    "GEOCCS" => 1_usize,
                    "PROJCS" => 2_usize,
                    "COMPD_CS" => 3_usize,
                    _ => continue,
                };
                let open = skip_wkt_whitespace(bytes, index);
                if !bytes
                    .get(open)
                    .is_some_and(|byte| matches!(byte, b'[' | b'('))
                {
                    continue;
                }
                counts[family] += 1;
                if counts[family] > MAX_EACH_LEGACY_CRS_FAMILY {
                    return false;
                }
                let Ok(close) = matching_wkt_close(bytes, open) else {
                    return false;
                };
                let body = &value[open + 1..close];
                let result = match family {
                    0 | 1 => validate_wkt1_geodetic_crs_production(family, body),
                    2 => validate_wkt1_projected_crs_production(body),
                    3 => validate_wkt1_compound_crs_production(body),
                    _ => unreachable!(),
                };
                if result.is_err() {
                    return false;
                }
                index = close + 1;
            }
            _ => index += 1,
        }
    }
    true
}

fn validate_wkt1_geodetic_crs_production(family: usize, value: &str) -> Result<(), StoreError> {
    let arguments = split_wkt_arguments(value, 9)?;
    if !(4..=8).contains(&arguments.len()) {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;
    validate_wkt1_nested(arguments[1], "DATUM", |body| {
        validate_wkt_datum_production("DATUM", body)
    })?;
    validate_wkt1_nested(arguments[2], "PRIMEM", |body| {
        validate_wkt_prime_meridian_production(body)
    })?;
    validate_wkt1_nested(arguments[3], "UNIT", |body| {
        validate_wkt_unit_production("UNIT", body)
    })?;

    let expected_axes = if family == 0 { 2_usize } else { 3_usize };
    let index = validate_wkt1_optional_axes(&arguments, 4, expected_axes)?;
    validate_wkt1_axis_direction_set(
        &arguments[4..index],
        if family == 0 {
            Wkt1AxisProfile::Geographic
        } else {
            Wkt1AxisProfile::Geocentric
        },
    )?;
    validate_wkt1_optional_authority(&arguments[index..])
}

fn validate_wkt1_projected_crs_production(value: &str) -> Result<(), StoreError> {
    const MAX_PARAMETERS: usize = 256;
    let arguments = split_wkt_arguments(value, MAX_PARAMETERS + 9)?;
    if arguments.len() < 4 {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;
    let Some((base_keyword, _)) = parse_wkt_nested_element(arguments[1])? else {
        return Err(StoreError::InvalidSchema);
    };
    if base_keyword != "GEOGCS" || !valid_crs_wkt(arguments[1]) {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt1_nested(arguments[2], "PROJECTION", |body| {
        validate_wkt_method_production("PROJECTION", body)
    })?;

    let mut index = 3_usize;
    let parameter_start = index;
    while nested_wkt_keyword(arguments.get(index), "PARAMETER")? {
        let (_, body) =
            parse_wkt_nested_element(arguments[index])?.ok_or(StoreError::InvalidSchema)?;
        validate_wkt_parameter_production(body)?;
        index += 1;
    }
    if index - parameter_start > MAX_PARAMETERS {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt1_nested(
        arguments.get(index).ok_or(StoreError::InvalidSchema)?,
        "UNIT",
        |body| validate_wkt_unit_production("UNIT", body),
    )?;
    index += 1;
    let axis_start = index;
    index = validate_wkt1_optional_axes(&arguments, index, 2)?;
    validate_wkt1_axis_direction_set(&arguments[axis_start..index], Wkt1AxisProfile::Projected)?;
    validate_wkt1_optional_authority(&arguments[index..])
}

fn validate_wkt1_compound_crs_production(value: &str) -> Result<(), StoreError> {
    let arguments = split_wkt_arguments(value, 5)?;
    if !(3..=4).contains(&arguments.len()) {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;
    for component in &arguments[1..3] {
        let Some((keyword, _)) = parse_wkt_nested_element(component)? else {
            return Err(StoreError::InvalidSchema);
        };
        if !matches!(
            keyword.as_str(),
            "GEOGCS" | "GEOCCS" | "PROJCS" | "VERT_CS" | "LOCAL_CS"
        ) || !valid_crs_wkt(component)
        {
            return Err(StoreError::InvalidSchema);
        }
    }
    validate_wkt1_optional_authority(&arguments[3..])
}

fn validate_wkt1_nested(
    value: &str,
    expected: &str,
    validator: impl FnOnce(&str) -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    let Some((keyword, body)) = parse_wkt_nested_element(value)? else {
        return Err(StoreError::InvalidSchema);
    };
    if keyword != expected {
        return Err(StoreError::InvalidSchema);
    }
    validator(body)
}

fn validate_wkt1_optional_axes(
    arguments: &[&str],
    mut index: usize,
    expected_axes: usize,
) -> Result<usize, StoreError> {
    let start = index;
    while nested_wkt_keyword(arguments.get(index), "AXIS")? {
        let (_, body) =
            parse_wkt_nested_element(arguments[index])?.ok_or(StoreError::InvalidSchema)?;
        validate_wkt1_axis_production(body)?;
        index += 1;
    }
    let count = index - start;
    if count != 0 && count != expected_axes {
        return Err(StoreError::InvalidSchema);
    }
    Ok(index)
}

#[derive(Clone, Copy)]
enum Wkt1AxisProfile {
    Geographic,
    Geocentric,
    Projected,
}

fn validate_wkt1_axis_production(value: &str) -> Result<String, StoreError> {
    let arguments = split_wkt_arguments(value, 2)?;
    if arguments.len() != 2 {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;
    let direction = arguments[1].trim().to_ascii_uppercase();
    if !matches!(
        direction.as_str(),
        "NORTH" | "EAST" | "SOUTH" | "WEST" | "UP" | "DOWN" | "OTHER"
    ) {
        return Err(StoreError::InvalidSchema);
    }
    Ok(direction)
}

fn validate_wkt1_axis_direction_set(
    axes: &[&str],
    profile: Wkt1AxisProfile,
) -> Result<(), StoreError> {
    if axes.is_empty() {
        return Ok(());
    }
    let directions = axes
        .iter()
        .map(|axis| {
            let (_, body) = parse_wkt_nested_element(axis)?.ok_or(StoreError::InvalidSchema)?;
            validate_wkt1_axis_production(body)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let valid = match profile {
        Wkt1AxisProfile::Geographic | Wkt1AxisProfile::Projected => {
            directions.len() == 2
                && directions
                    .iter()
                    .filter(|direction| matches!(direction.as_str(), "NORTH" | "SOUTH"))
                    .count()
                    == 1
                && directions
                    .iter()
                    .filter(|direction| matches!(direction.as_str(), "EAST" | "WEST"))
                    .count()
                    == 1
        }
        Wkt1AxisProfile::Geocentric => {
            directions.len() == 3
                && directions[0] == "OTHER"
                && matches!(directions[1].as_str(), "EAST" | "WEST")
                && matches!(directions[2].as_str(), "NORTH" | "SOUTH")
        }
    };
    if !valid {
        return Err(StoreError::InvalidSchema);
    }
    Ok(())
}

fn validate_wkt1_optional_authority(arguments: &[&str]) -> Result<(), StoreError> {
    if arguments.is_empty() {
        return Ok(());
    }
    if arguments.len() != 1 {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt1_nested(arguments[0], "AUTHORITY", |body| {
        parse_wkt_crs_identifier_arguments("AUTHORITY", body).map(|_| ())
    })
}

fn validate_wkt_direct_geodetic_geographic_projected_crs_production(
    family: usize,
    arguments: &[&str],
) -> Result<(), StoreError> {
    if family == 2 {
        return validate_wkt_direct_projected_crs_production(arguments);
    }
    if arguments.len() < 5 {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;
    let mut index = 1_usize;
    let dynamic = nested_wkt_keyword(arguments.get(index), "DYNAMIC")?;
    if dynamic {
        let (_, body) =
            parse_wkt_nested_element(arguments[index])?.ok_or(StoreError::InvalidSchema)?;
        validate_wkt_dynamic_production(body)?;
        index += 1;
    }
    let Some((datum_keyword, datum_body)) = arguments
        .get(index)
        .map(|argument| parse_wkt_nested_element(argument))
        .transpose()?
        .flatten()
    else {
        return Err(StoreError::InvalidSchema);
    };
    let geodetic_datum = matches!(datum_keyword.as_str(), "DATUM" | "GEODETICDATUM" | "TRF");
    if !geodetic_datum && (dynamic || datum_keyword != "ENSEMBLE") {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_datum_production(&datum_keyword, datum_body)?;
    index += 1;
    if geodetic_datum
        && arguments.get(index).is_some_and(|argument| {
            parse_wkt_nested_element(argument)
                .ok()
                .flatten()
                .is_some_and(|(keyword, _)| matches!(keyword.as_str(), "PRIMEM" | "PRIMEMERIDIAN"))
        })
    {
        let (_, body) =
            parse_wkt_nested_element(arguments[index])?.ok_or(StoreError::InvalidSchema)?;
        validate_wkt_prime_meridian_production(body)?;
        index += 1;
    }
    let profile = if family == 0 {
        WktMultiAxisProfile::Geodetic
    } else {
        WktMultiAxisProfile::Geographic
    };
    index = validate_wkt_multi_axis_coordinate_system(arguments, index, profile)?;
    validate_wkt_crs_tail(&arguments[index..])
}

fn validate_wkt_direct_projected_crs_production(arguments: &[&str]) -> Result<(), StoreError> {
    if arguments.len() < 7 {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;
    let Some((base_keyword, base_body)) = parse_wkt_nested_element(arguments[1])? else {
        return Err(StoreError::InvalidSchema);
    };
    if !matches!(
        base_keyword.as_str(),
        "BASEGEOGCRS" | "BASEGEODCRS" | "BASEGEODETICCRS"
    ) {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_base_geodetic_crs_production(base_body)?;
    let Some((conversion_keyword, conversion_body)) = parse_wkt_nested_element(arguments[2])?
    else {
        return Err(StoreError::InvalidSchema);
    };
    if conversion_keyword != "CONVERSION" {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_conversion_production(&conversion_keyword, conversion_body)?;
    let index = validate_wkt_multi_axis_coordinate_system(
        arguments,
        3,
        WktMultiAxisProfile::DirectProjected,
    )?;
    validate_wkt_crs_tail(&arguments[index..])
}

fn valid_wkt_direct_non_geodetic_crs_productions(value: &str) -> bool {
    const MAX_EACH_DIRECT_CRS_FAMILY: usize = 256;
    let bytes = value.as_bytes();
    let mut counts = [0_usize; 4];
    let mut index = 0_usize;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => match skip_wkt_quoted(bytes, index) {
                Ok(next) => index = next,
                Err(_) => return false,
            },
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                let start = index;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                let keyword = value[start..index].to_ascii_uppercase();
                let family = match keyword.as_str() {
                    "VERTCRS" | "VERTICALCRS" => 0_usize,
                    "ENGCRS" | "ENGINEERINGCRS" => 1_usize,
                    "PARAMETRICCRS" => 2_usize,
                    "TIMECRS" => 3_usize,
                    _ => continue,
                };
                let open = skip_wkt_whitespace(bytes, index);
                if !bytes
                    .get(open)
                    .is_some_and(|byte| matches!(byte, b'[' | b'('))
                {
                    continue;
                }
                let Ok(close) = matching_wkt_close(bytes, open) else {
                    return false;
                };
                let body = &value[open + 1..close];
                let Ok(arguments) = split_wkt_arguments(body, 288) else {
                    return false;
                };
                let derived_marker = arguments.iter().skip(1).any(|argument| {
                    parse_wkt_nested_element(argument)
                        .ok()
                        .flatten()
                        .is_some_and(|(child, _)| {
                            child.starts_with("BASE") || child == "DERIVINGCONVERSION"
                        })
                });
                if !derived_marker {
                    counts[family] += 1;
                    if counts[family] > MAX_EACH_DIRECT_CRS_FAMILY
                        || validate_wkt_direct_non_geodetic_crs_production(family, &arguments)
                            .is_err()
                    {
                        return false;
                    }
                }
                index = close + 1;
            }
            _ => index += 1,
        }
    }
    true
}

fn validate_wkt_direct_non_geodetic_crs_production(
    family: usize,
    arguments: &[&str],
) -> Result<(), StoreError> {
    if arguments.len() < 4 {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;
    let mut index = 1_usize;
    let dynamic = family == 0 && nested_wkt_keyword(arguments.get(index), "DYNAMIC")?;
    if dynamic {
        let (_, body) =
            parse_wkt_nested_element(arguments[index])?.ok_or(StoreError::InvalidSchema)?;
        validate_wkt_dynamic_production(body)?;
        index += 1;
    }
    let Some((datum_keyword, datum_body)) = arguments
        .get(index)
        .map(|argument| parse_wkt_nested_element(argument))
        .transpose()?
        .flatten()
    else {
        return Err(StoreError::InvalidSchema);
    };
    let valid_datum = match family {
        0 => {
            matches!(datum_keyword.as_str(), "VDATUM" | "VRF" | "VERTICALDATUM")
                || (!dynamic && datum_keyword == "ENSEMBLE")
        }
        1 => matches!(datum_keyword.as_str(), "EDATUM" | "ENGINEERINGDATUM"),
        2 => matches!(datum_keyword.as_str(), "PDATUM" | "PARAMETRICDATUM"),
        3 => matches!(datum_keyword.as_str(), "TDATUM" | "TIMEDATUM"),
        _ => false,
    };
    if !valid_datum {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_datum_production(&datum_keyword, datum_body)?;
    index += 1;
    index = match family {
        0 => validate_wkt_vertical_coordinate_system(arguments, index)?,
        1 => validate_wkt_multi_axis_coordinate_system(
            arguments,
            index,
            WktMultiAxisProfile::Engineering,
        )?,
        2 => validate_wkt_parametric_coordinate_system(arguments, index)?,
        3 => validate_wkt_temporal_coordinate_system(arguments, index)?,
        _ => return Err(StoreError::InvalidSchema),
    };
    if family == 0 && nested_wkt_keyword(arguments.get(index), "GEOIDMODEL")? {
        let (_, body) =
            parse_wkt_nested_element(arguments[index])?.ok_or(StoreError::InvalidSchema)?;
        validate_wkt_named_identifier_production(body, 1)?;
        index += 1;
    }
    validate_wkt_crs_tail(&arguments[index..])
}

fn valid_wkt_derived_engineering_parametric_temporal_crs_productions(value: &str) -> bool {
    const MAX_EACH_DERIVED_CRS_FAMILY: usize = 256;
    let bytes = value.as_bytes();
    let mut counts = [0_usize; 3];
    let mut index = 0_usize;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => match skip_wkt_quoted(bytes, index) {
                Ok(next) => index = next,
                Err(_) => return false,
            },
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                let start = index;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                let keyword = value[start..index].to_ascii_uppercase();
                let (family, base_keyword) = match keyword.as_str() {
                    "ENGCRS" | "ENGINEERINGCRS" => (0_usize, "BASEENGCRS"),
                    "PARAMETRICCRS" => (1_usize, "BASEPARAMCRS"),
                    "TIMECRS" => (2_usize, "BASETIMECRS"),
                    _ => continue,
                };
                let open = skip_wkt_whitespace(bytes, index);
                if !bytes
                    .get(open)
                    .is_some_and(|byte| matches!(byte, b'[' | b'('))
                {
                    continue;
                }
                let Ok(close) = matching_wkt_close(bytes, open) else {
                    return false;
                };
                let body = &value[open + 1..close];
                let Ok(arguments) = split_wkt_arguments(body, 288) else {
                    return false;
                };
                let derived_marker = arguments.iter().skip(1).any(|argument| {
                    parse_wkt_nested_element(argument)
                        .ok()
                        .flatten()
                        .is_some_and(|(child, _)| {
                            child == base_keyword || child == "DERIVINGCONVERSION"
                        })
                });
                if derived_marker {
                    counts[family] += 1;
                    if counts[family] > MAX_EACH_DERIVED_CRS_FAMILY
                        || validate_wkt_derived_simple_crs_production(
                            family,
                            base_keyword,
                            &arguments,
                        )
                        .is_err()
                    {
                        return false;
                    }
                }
                index = close + 1;
            }
            _ => index += 1,
        }
    }
    true
}

fn validate_wkt_derived_simple_crs_production(
    family: usize,
    base_keyword: &str,
    arguments: &[&str],
) -> Result<(), StoreError> {
    if arguments.len() < 5 {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;
    let Some((actual_base_keyword, base_body)) = parse_wkt_nested_element(arguments[1])? else {
        return Err(StoreError::InvalidSchema);
    };
    if actual_base_keyword != base_keyword {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_base_non_geodetic_crs_production(&actual_base_keyword, base_body)?;

    let Some((conversion_keyword, conversion_body)) = parse_wkt_nested_element(arguments[2])?
    else {
        return Err(StoreError::InvalidSchema);
    };
    if conversion_keyword != "DERIVINGCONVERSION" {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_conversion_production(&conversion_keyword, conversion_body)?;

    let index = match family {
        0 => validate_wkt_multi_axis_coordinate_system(
            arguments,
            3,
            WktMultiAxisProfile::Engineering,
        )?,
        1 => validate_wkt_parametric_coordinate_system(arguments, 3)?,
        2 => validate_wkt_temporal_coordinate_system(arguments, 3)?,
        _ => return Err(StoreError::InvalidSchema),
    };
    validate_wkt_crs_tail(&arguments[index..])
}

fn validate_wkt_parametric_coordinate_system(
    arguments: &[&str],
    start: usize,
) -> Result<usize, StoreError> {
    let (axis_body, mut index) = validate_wkt_single_axis_cs(arguments, start, "PARAMETRIC")?;
    let (order, axis_has_unit) = wkt_axis_order_and_unit(axis_body)?;
    if order.is_some_and(|order| order != 1)
        || (axis_has_unit && !wkt_axis_unit_is(axis_body, "PARAMETRICUNIT")?)
    {
        return Err(StoreError::InvalidSchema);
    }
    let common_unit = nested_wkt_keyword(arguments.get(index), "PARAMETRICUNIT")?;
    if common_unit {
        let (_, body) =
            parse_wkt_nested_element(arguments[index])?.ok_or(StoreError::InvalidSchema)?;
        validate_wkt_unit_production("PARAMETRICUNIT", body)?;
        index += 1;
    }
    if axis_has_unit == common_unit {
        return Err(StoreError::InvalidSchema);
    }
    Ok(index)
}

fn validate_wkt_temporal_coordinate_system(
    arguments: &[&str],
    start: usize,
) -> Result<usize, StoreError> {
    let Some((cs_keyword, cs_body)) = arguments
        .get(start)
        .map(|argument| parse_wkt_nested_element(argument))
        .transpose()?
        .flatten()
    else {
        return Err(StoreError::InvalidSchema);
    };
    if cs_keyword != "CS" {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_cs_production(cs_body)?;
    let cs_arguments = split_wkt_arguments(cs_body, 19)?;
    let cs_type = cs_arguments[0].trim().to_ascii_uppercase();
    if !matches!(
        cs_type.as_str(),
        "TEMPORALDATETIME" | "TEMPORALCOUNT" | "TEMPORALMEASURE"
    ) || cs_arguments[1].trim() != "1"
    {
        return Err(StoreError::InvalidSchema);
    }
    let Some((axis_keyword, axis_body)) = arguments
        .get(start + 1)
        .map(|argument| parse_wkt_nested_element(argument))
        .transpose()?
        .flatten()
    else {
        return Err(StoreError::InvalidSchema);
    };
    if axis_keyword != "AXIS" {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_axis_production(axis_body)?;
    let axis_arguments = split_wkt_arguments(axis_body, 22)?;
    if !matches!(
        axis_arguments[1].trim().to_ascii_uppercase().as_str(),
        "FUTURE" | "PAST"
    ) {
        return Err(StoreError::InvalidSchema);
    }
    let (order, axis_has_unit) = wkt_axis_order_and_unit(axis_body)?;
    if order.is_some_and(|order| order != 1) {
        return Err(StoreError::InvalidSchema);
    }
    let time_unit = wkt_axis_unit_is(axis_body, "TIMEUNIT")?
        || wkt_axis_unit_is(axis_body, "TEMPORALQUANTITY")?;
    if (cs_type == "TEMPORALDATETIME" && axis_has_unit)
        || (cs_type != "TEMPORALDATETIME" && (!axis_has_unit || !time_unit))
    {
        return Err(StoreError::InvalidSchema);
    }
    Ok(start + 2)
}

fn validate_wkt_single_axis_cs<'a>(
    arguments: &'a [&str],
    start: usize,
    expected_type: &str,
) -> Result<(&'a str, usize), StoreError> {
    let Some((cs_keyword, cs_body)) = arguments
        .get(start)
        .map(|argument| parse_wkt_nested_element(argument))
        .transpose()?
        .flatten()
    else {
        return Err(StoreError::InvalidSchema);
    };
    if cs_keyword != "CS" {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_cs_production(cs_body)?;
    let cs_arguments = split_wkt_arguments(cs_body, 19)?;
    if !cs_arguments[0].trim().eq_ignore_ascii_case(expected_type) || cs_arguments[1].trim() != "1"
    {
        return Err(StoreError::InvalidSchema);
    }
    let Some((axis_keyword, axis_body)) = arguments
        .get(start + 1)
        .map(|argument| parse_wkt_nested_element(argument))
        .transpose()?
        .flatten()
    else {
        return Err(StoreError::InvalidSchema);
    };
    if axis_keyword != "AXIS" {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_axis_production(axis_body)?;
    Ok((axis_body, start + 2))
}

fn valid_wkt_derived_geodetic_geographic_crs_productions(value: &str) -> bool {
    const MAX_EACH_DERIVED_CRS_FAMILY: usize = 256;
    let bytes = value.as_bytes();
    let mut counts = [0_usize; 2];
    let mut index = 0_usize;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => match skip_wkt_quoted(bytes, index) {
                Ok(next) => index = next,
                Err(_) => return false,
            },
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                let start = index;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                let keyword = value[start..index].to_ascii_uppercase();
                let (family, profile) = match keyword.as_str() {
                    "GEODCRS" | "GEODETICCRS" => (0_usize, WktMultiAxisProfile::Geodetic),
                    "GEOGCRS" | "GEOGRAPHICCRS" => (1_usize, WktMultiAxisProfile::Geographic),
                    _ => continue,
                };
                let open = skip_wkt_whitespace(bytes, index);
                if !bytes
                    .get(open)
                    .is_some_and(|byte| matches!(byte, b'[' | b'('))
                {
                    continue;
                }
                let Ok(close) = matching_wkt_close(bytes, open) else {
                    return false;
                };
                let body = &value[open + 1..close];
                let Ok(arguments) = split_wkt_arguments(body, 288) else {
                    return false;
                };
                let derived_marker = arguments.iter().skip(1).any(|argument| {
                    parse_wkt_nested_element(argument)
                        .ok()
                        .flatten()
                        .is_some_and(|(child, _)| {
                            matches!(
                                child.as_str(),
                                "BASEGEODCRS"
                                    | "BASEGEOGCRS"
                                    | "BASEGEODETICCRS"
                                    | "DERIVINGCONVERSION"
                            )
                        })
                });
                if derived_marker {
                    counts[family] += 1;
                    if counts[family] > MAX_EACH_DERIVED_CRS_FAMILY
                        || validate_wkt_derived_geodetic_geographic_crs_production(
                            &arguments, profile,
                        )
                        .is_err()
                    {
                        return false;
                    }
                }
                index = close + 1;
            }
            _ => index += 1,
        }
    }
    true
}

fn validate_wkt_derived_geodetic_geographic_crs_production(
    arguments: &[&str],
    profile: WktMultiAxisProfile,
) -> Result<(), StoreError> {
    if arguments.len() < 5 {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;
    let Some((base_keyword, base_body)) = parse_wkt_nested_element(arguments[1])? else {
        return Err(StoreError::InvalidSchema);
    };
    if !matches!(
        base_keyword.as_str(),
        "BASEGEODCRS" | "BASEGEOGCRS" | "BASEGEODETICCRS"
    ) {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_derived_geodetic_base_crs_production(base_body)?;

    let Some((conversion_keyword, conversion_body)) = parse_wkt_nested_element(arguments[2])?
    else {
        return Err(StoreError::InvalidSchema);
    };
    if conversion_keyword != "DERIVINGCONVERSION" {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_conversion_production(&conversion_keyword, conversion_body)?;
    let index = validate_wkt_multi_axis_coordinate_system(arguments, 3, profile)?;
    validate_wkt_crs_tail(&arguments[index..])
}

fn validate_wkt_derived_geodetic_base_crs_production(value: &str) -> Result<(), StoreError> {
    const MAX_BASE_CRS_IDENTIFIERS: usize = 16;
    let arguments = split_wkt_arguments(value, MAX_BASE_CRS_IDENTIFIERS + 5)?;
    if !(2..=MAX_BASE_CRS_IDENTIFIERS + 4).contains(&arguments.len()) {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;
    let mut index = 1_usize;
    let dynamic = nested_wkt_keyword(arguments.get(index), "DYNAMIC")?;
    if dynamic {
        let (_, body) =
            parse_wkt_nested_element(arguments[index])?.ok_or(StoreError::InvalidSchema)?;
        validate_wkt_dynamic_production(body)?;
        index += 1;
    }
    let Some((datum_keyword, datum_body)) = arguments
        .get(index)
        .map(|argument| parse_wkt_nested_element(argument))
        .transpose()?
        .flatten()
    else {
        return Err(StoreError::InvalidSchema);
    };
    let geodetic_datum = matches!(datum_keyword.as_str(), "DATUM" | "GEODETICDATUM" | "TRF");
    if !geodetic_datum && (dynamic || datum_keyword != "ENSEMBLE") {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_datum_production(&datum_keyword, datum_body)?;
    index += 1;
    if geodetic_datum
        && arguments.get(index).is_some_and(|argument| {
            parse_wkt_nested_element(argument)
                .ok()
                .flatten()
                .is_some_and(|(keyword, _)| matches!(keyword.as_str(), "PRIMEM" | "PRIMEMERIDIAN"))
        })
    {
        let (_, body) =
            parse_wkt_nested_element(arguments[index])?.ok_or(StoreError::InvalidSchema)?;
        validate_wkt_prime_meridian_production(body)?;
        index += 1;
    }
    validate_strict_wkt_ids(&arguments[index..], MAX_BASE_CRS_IDENTIFIERS)
}

fn validate_wkt_derived_projected_coordinate_system(
    arguments: &[&str],
    start: usize,
) -> Result<usize, StoreError> {
    validate_wkt_multi_axis_coordinate_system(
        arguments,
        start,
        WktMultiAxisProfile::DerivedProjected,
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum WktMultiAxisProfile {
    DerivedProjected,
    DirectProjected,
    Engineering,
    Geodetic,
    Geographic,
}

fn validate_wkt_multi_axis_coordinate_system(
    arguments: &[&str],
    start: usize,
    profile: WktMultiAxisProfile,
) -> Result<usize, StoreError> {
    let Some((cs_keyword, cs_body)) = arguments
        .get(start)
        .map(|argument| parse_wkt_nested_element(argument))
        .transpose()?
        .flatten()
    else {
        return Err(StoreError::InvalidSchema);
    };
    if cs_keyword != "CS" {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_cs_production(cs_body)?;
    let cs_arguments = split_wkt_arguments(cs_body, 19)?;
    let cs_type = cs_arguments[0].trim().to_ascii_uppercase();
    let dimension = cs_arguments[1]
        .trim()
        .parse::<usize>()
        .map_err(|_| StoreError::InvalidSchema)?;
    if !valid_wkt_multi_axis_type_dimension(profile, &cs_type, dimension) {
        return Err(StoreError::InvalidSchema);
    }

    let axes = validate_wkt_multi_axis_group(arguments, start + 1, dimension, profile, &cs_type)?;
    let mut index = axes.next;
    validate_wkt_profile_axis_set(profile, &cs_type, &axes.directions, &axes.meridians)?;

    let common_unit = arguments
        .get(index)
        .map(|argument| parse_wkt_nested_element(argument))
        .transpose()?
        .flatten()
        .filter(|(keyword, _)| {
            matches!(
                keyword.as_str(),
                "ANGLEUNIT" | "LENGTHUNIT" | "SCALEUNIT" | "PARAMETRICUNIT"
            )
        });
    let common_unit_keyword = common_unit.as_ref().map(|(keyword, _)| keyword.clone());
    let has_common_unit = common_unit_keyword.is_some();
    if let Some((unit_keyword, unit_body)) = common_unit {
        validate_wkt_unit_production(&unit_keyword, unit_body)?;
        index += 1;
    }
    let axis_unit_count = axes.units.iter().filter(|unit| unit.is_some()).count();
    if cs_type == "ORDINAL" {
        if axis_unit_count != 0 || has_common_unit {
            return Err(StoreError::InvalidSchema);
        }
    } else if !((axis_unit_count == dimension && !has_common_unit)
        || (axis_unit_count == 0 && has_common_unit))
    {
        return Err(StoreError::InvalidSchema);
    }

    validate_wkt_profile_units(
        profile,
        &cs_type,
        dimension,
        &axes.units,
        common_unit_keyword.as_deref(),
    )?;

    if axes.orders.iter().all(Option::is_none) {
        return Ok(index);
    }
    if axes.orders.iter().any(Option::is_none)
        || axes
            .orders
            .iter()
            .zip(1_u32..)
            .any(|(order, expected)| *order != Some(expected))
    {
        return Err(StoreError::InvalidSchema);
    }
    Ok(index)
}

struct WktValidatedAxes {
    next: usize,
    orders: Vec<Option<u32>>,
    units: Vec<Option<String>>,
    directions: Vec<String>,
    meridians: Vec<Option<f64>>,
}

fn validate_wkt_multi_axis_group(
    arguments: &[&str],
    start: usize,
    dimension: usize,
    profile: WktMultiAxisProfile,
    cs_type: &str,
) -> Result<WktValidatedAxes, StoreError> {
    let mut axes = WktValidatedAxes {
        next: start,
        orders: Vec::with_capacity(dimension),
        units: Vec::with_capacity(dimension),
        directions: Vec::with_capacity(dimension),
        meridians: Vec::with_capacity(dimension),
    };
    for axis_index in 0..dimension {
        let Some((axis_keyword, axis_body)) = arguments
            .get(axes.next)
            .map(|argument| parse_wkt_nested_element(argument))
            .transpose()?
            .flatten()
        else {
            return Err(StoreError::InvalidSchema);
        };
        if axis_keyword != "AXIS" {
            return Err(StoreError::InvalidSchema);
        }
        validate_wkt_axis_production(axis_body)?;
        let (order, has_unit) = wkt_axis_order_and_unit(axis_body)?;
        if has_unit && !wkt_axis_unit_is_spatial(axis_body)? {
            return Err(StoreError::InvalidSchema);
        }
        let (direction, meridian) = wkt_axis_direction_and_meridian(axis_body)?;
        validate_wkt_profile_axis_direction(profile, cs_type, axis_index, direction.as_str())?;
        axes.orders.push(order);
        axes.units.push(wkt_axis_unit_keyword(axis_body)?);
        axes.directions.push(direction);
        axes.meridians.push(meridian);
        axes.next += 1;
    }
    Ok(axes)
}

fn valid_wkt_multi_axis_type_dimension(
    profile: WktMultiAxisProfile,
    cs_type: &str,
    dimension: usize,
) -> bool {
    match profile {
        WktMultiAxisProfile::DerivedProjected => match cs_type {
            "AFFINE" | "CARTESIAN" => matches!(dimension, 2 | 3),
            "CYLINDRICAL" | "SPHERICAL" => dimension == 3,
            "ORDINAL" => matches!(dimension, 1..=3),
            "POLAR" => dimension == 2,
            _ => false,
        },
        WktMultiAxisProfile::DirectProjected => cs_type == "CARTESIAN" && dimension == 2,
        WktMultiAxisProfile::Engineering => match cs_type {
            "AFFINE" | "CARTESIAN" => matches!(dimension, 2 | 3),
            "CYLINDRICAL" | "SPHERICAL" => dimension == 3,
            "LINEAR" => dimension == 1,
            "ORDINAL" => matches!(dimension, 1..=3),
            "POLAR" => dimension == 2,
            _ => false,
        },
        WktMultiAxisProfile::Geodetic => {
            matches!(cs_type, "CARTESIAN" | "SPHERICAL") && dimension == 3
                || cs_type == "ELLIPSOIDAL" && matches!(dimension, 2 | 3)
        }
        WktMultiAxisProfile::Geographic => cs_type == "ELLIPSOIDAL" && matches!(dimension, 2 | 3),
    }
}

fn validate_wkt_profile_axis_direction(
    profile: WktMultiAxisProfile,
    cs_type: &str,
    axis_index: usize,
    direction: &str,
) -> Result<(), StoreError> {
    let expected = match (profile, cs_type, axis_index) {
        (WktMultiAxisProfile::Geographic | WktMultiAxisProfile::Geodetic, "ELLIPSOIDAL", 0) => {
            Some("NORTH")
        }
        (WktMultiAxisProfile::Geographic | WktMultiAxisProfile::Geodetic, "ELLIPSOIDAL", 1) => {
            Some("EAST")
        }
        (WktMultiAxisProfile::Geographic | WktMultiAxisProfile::Geodetic, "ELLIPSOIDAL", 2) => {
            Some("UP")
        }
        (WktMultiAxisProfile::Geodetic, "CARTESIAN", 0) => Some("GEOCENTRICX"),
        (WktMultiAxisProfile::Geodetic, "CARTESIAN", 1) => Some("GEOCENTRICY"),
        (WktMultiAxisProfile::Geodetic, "CARTESIAN", 2) => Some("GEOCENTRICZ"),
        (WktMultiAxisProfile::DirectProjected, "CARTESIAN", _) => {
            if !matches!(direction, "NORTH" | "SOUTH" | "EAST" | "WEST") {
                return Err(StoreError::InvalidSchema);
            }
            None
        }
        _ => None,
    };
    if expected.is_some_and(|expected| direction != expected) {
        return Err(StoreError::InvalidSchema);
    }
    Ok(())
}

fn wkt_axis_direction_and_meridian(value: &str) -> Result<(String, Option<f64>), StoreError> {
    let arguments = split_wkt_arguments(value, 22)?;
    let direction = arguments
        .get(1)
        .ok_or(StoreError::InvalidSchema)?
        .trim()
        .to_ascii_uppercase();
    let mut meridian = None;
    for argument in arguments.iter().skip(2) {
        let Some((keyword, body)) = parse_wkt_nested_element(argument)? else {
            continue;
        };
        if keyword != "MERIDIAN" {
            continue;
        }
        if meridian.is_some() {
            return Err(StoreError::InvalidSchema);
        }
        let meridian_arguments = split_wkt_arguments(body, 2)?;
        let value = meridian_arguments
            .first()
            .ok_or(StoreError::InvalidSchema)?
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|value| value.is_finite())
            .ok_or(StoreError::InvalidSchema)?;
        meridian = Some(value);
    }
    Ok((direction, meridian))
}

fn validate_wkt_profile_axis_set(
    profile: WktMultiAxisProfile,
    cs_type: &str,
    directions: &[String],
    meridians: &[Option<f64>],
) -> Result<(), StoreError> {
    if profile != WktMultiAxisProfile::DirectProjected || cs_type != "CARTESIAN" {
        return Ok(());
    }
    let north_south = directions
        .iter()
        .filter(|direction| matches!(direction.as_str(), "NORTH" | "SOUTH"))
        .count();
    let east_west = directions
        .iter()
        .filter(|direction| matches!(direction.as_str(), "EAST" | "WEST"))
        .count();
    if north_south == 1 && east_west == 1 {
        return Ok(());
    }
    if north_south == 2
        && directions[0] == directions[1]
        && meridians.iter().all(Option::is_some)
        && !wkt_number_matches(
            meridians[0].ok_or(StoreError::InvalidSchema)?,
            meridians[1].ok_or(StoreError::InvalidSchema)?,
        )
    {
        return Ok(());
    }
    Err(StoreError::InvalidSchema)
}

fn validate_wkt_profile_units(
    profile: WktMultiAxisProfile,
    cs_type: &str,
    dimension: usize,
    axis_units: &[Option<String>],
    common_unit: Option<&str>,
) -> Result<(), StoreError> {
    let valid = match (profile, cs_type, dimension) {
        (WktMultiAxisProfile::Geographic | WktMultiAxisProfile::Geodetic, "ELLIPSOIDAL", 2) => {
            common_unit == Some("ANGLEUNIT")
                || common_unit.is_none() && wkt_axis_units_match(axis_units, &["ANGLEUNIT"; 2])
        }
        (WktMultiAxisProfile::Geographic | WktMultiAxisProfile::Geodetic, "ELLIPSOIDAL", 3) => {
            common_unit.is_none()
                && wkt_axis_units_match(axis_units, &["ANGLEUNIT", "ANGLEUNIT", "LENGTHUNIT"])
        }
        (WktMultiAxisProfile::Geodetic, "CARTESIAN", 3) => {
            common_unit == Some("LENGTHUNIT")
                || common_unit.is_none() && wkt_axis_units_match(axis_units, &["LENGTHUNIT"; 3])
        }
        (WktMultiAxisProfile::Geodetic, "SPHERICAL", 3) => common_unit.is_none(),
        (WktMultiAxisProfile::DirectProjected, "CARTESIAN", 2) => {
            common_unit == Some("LENGTHUNIT")
                || common_unit.is_none() && wkt_axis_units_match(axis_units, &["LENGTHUNIT"; 2])
        }
        _ => true,
    };
    if !valid {
        return Err(StoreError::InvalidSchema);
    }
    Ok(())
}

fn wkt_axis_units_match(axis_units: &[Option<String>], expected: &[&str]) -> bool {
    axis_units.len() == expected.len()
        && axis_units
            .iter()
            .zip(expected)
            .all(|(actual, expected)| actual.as_deref() == Some(*expected))
}

fn wkt_axis_unit_keyword(value: &str) -> Result<Option<String>, StoreError> {
    let arguments = split_wkt_arguments(value, 22)?;
    for argument in &arguments[2..] {
        let Some((keyword, _)) = parse_wkt_nested_element(argument)? else {
            continue;
        };
        if matches!(
            keyword.as_str(),
            "UNIT"
                | "ANGLEUNIT"
                | "LENGTHUNIT"
                | "SCALEUNIT"
                | "PARAMETRICUNIT"
                | "TIMEUNIT"
                | "TEMPORALQUANTITY"
        ) {
            return Ok(Some(keyword));
        }
    }
    Ok(None)
}

fn wkt_axis_order_and_unit(value: &str) -> Result<(Option<u32>, bool), StoreError> {
    let arguments = split_wkt_arguments(value, 22)?;
    let mut order = None;
    let mut has_unit = false;
    for argument in &arguments[2..] {
        let Some((keyword, body)) = parse_wkt_nested_element(argument)? else {
            continue;
        };
        if keyword == "ORDER" {
            if order.is_some() {
                return Err(StoreError::InvalidSchema);
            }
            let order_arguments = split_wkt_arguments(body, 2)?;
            if order_arguments.len() != 1 {
                return Err(StoreError::InvalidSchema);
            }
            order = Some(
                order_arguments[0]
                    .parse::<u32>()
                    .ok()
                    .filter(|value| *value > 0)
                    .ok_or(StoreError::InvalidSchema)?,
            );
        } else if matches!(
            keyword.as_str(),
            "UNIT"
                | "ANGLEUNIT"
                | "LENGTHUNIT"
                | "SCALEUNIT"
                | "PARAMETRICUNIT"
                | "TIMEUNIT"
                | "TEMPORALQUANTITY"
        ) {
            if has_unit {
                return Err(StoreError::InvalidSchema);
            }
            has_unit = true;
        }
    }
    Ok((order, has_unit))
}

fn validate_wkt_crs_tail(arguments: &[&str]) -> Result<(), StoreError> {
    const MAX_ROOT_IDENTIFIERS: usize = 16;
    let mut index = 0_usize;
    if nested_wkt_keyword(arguments.get(index), "USAGE")? {
        while nested_wkt_keyword(arguments.get(index), "USAGE")? {
            let (_, body) =
                parse_wkt_nested_element(arguments[index])?.ok_or(StoreError::InvalidSchema)?;
            validate_wkt_usage_production(body)?;
            index += 1;
        }
    } else if nested_wkt_keyword(arguments.get(index), "SCOPE")? {
        let (_, body) =
            parse_wkt_nested_element(arguments[index])?.ok_or(StoreError::InvalidSchema)?;
        validate_single_quoted_wkt_production(body)?;
        index += 1;
        for expected in ["AREA", "BBOX", "VERTICALEXTENT", "TIMEEXTENT"] {
            if nested_wkt_keyword(arguments.get(index), expected)? {
                let (_, body) =
                    parse_wkt_nested_element(arguments[index])?.ok_or(StoreError::InvalidSchema)?;
                match expected {
                    "AREA" => validate_single_quoted_wkt_production(body)?,
                    "BBOX" => validate_wkt_bbox_production(body)?,
                    "VERTICALEXTENT" => validate_wkt_vertical_extent_production(body)?,
                    "TIMEEXTENT" => validate_wkt_time_extent_production(body)?,
                    _ => unreachable!(),
                }
                index += 1;
            }
        }
    }

    let identifier_start = index;
    while nested_wkt_keyword(arguments.get(index), "ID")? {
        index += 1;
    }
    validate_strict_wkt_ids(&arguments[identifier_start..index], MAX_ROOT_IDENTIFIERS)?;
    if nested_wkt_keyword(arguments.get(index), "REMARK")? {
        let (_, body) =
            parse_wkt_nested_element(arguments[index])?.ok_or(StoreError::InvalidSchema)?;
        validate_single_quoted_wkt_production(body)?;
        index += 1;
    }
    if index != arguments.len() {
        return Err(StoreError::InvalidSchema);
    }
    Ok(())
}

fn valid_wkt_method_productions(value: &str) -> bool {
    const MAX_METHODS: usize = 256;
    let bytes = value.as_bytes();
    let mut count = 0_usize;
    let mut index = 0_usize;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => match skip_wkt_quoted(bytes, index) {
                Ok(next) => index = next,
                Err(_) => return false,
            },
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                let start = index;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                let keyword = value[start..index].to_ascii_uppercase();
                if !matches!(keyword.as_str(), "METHOD" | "PROJECTION") {
                    continue;
                }
                let open = skip_wkt_whitespace(bytes, index);
                if !bytes
                    .get(open)
                    .is_some_and(|byte| matches!(byte, b'[' | b'('))
                {
                    continue;
                }
                count += 1;
                if count > MAX_METHODS {
                    return false;
                }
                let Ok(close) = matching_wkt_close(bytes, open) else {
                    return false;
                };
                if validate_wkt_method_production(&keyword, &value[open + 1..close]).is_err() {
                    return false;
                }
                index = close + 1;
            }
            _ => index += 1,
        }
    }
    true
}

fn validate_wkt_method_production(keyword: &str, value: &str) -> Result<(), StoreError> {
    const MAX_METHOD_IDENTIFIERS: usize = 16;
    let arguments = split_wkt_arguments(value, MAX_METHOD_IDENTIFIERS + 2)?;
    if !(1..=MAX_METHOD_IDENTIFIERS + 1).contains(&arguments.len()) {
        return Err(StoreError::InvalidSchema);
    }
    if keyword == "PROJECTION" && arguments.len() > 2 {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;
    for argument in &arguments[1..] {
        let Some((identifier_keyword, body)) = parse_wkt_nested_element(argument)? else {
            return Err(StoreError::InvalidSchema);
        };
        if (keyword == "METHOD" && identifier_keyword != "ID")
            || (keyword == "PROJECTION" && identifier_keyword != "AUTHORITY")
        {
            return Err(StoreError::InvalidSchema);
        }
        parse_wkt_crs_identifier_arguments(&identifier_keyword, body)?;
    }
    Ok(())
}

fn valid_wkt_prime_meridian_productions(value: &str) -> bool {
    const MAX_PRIME_MERIDIANS: usize = 256;
    let bytes = value.as_bytes();
    let mut count = 0_usize;
    let mut index = 0_usize;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => match skip_wkt_quoted(bytes, index) {
                Ok(next) => index = next,
                Err(_) => return false,
            },
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                let start = index;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                if !value[start..index].eq_ignore_ascii_case("PRIMEM")
                    && !value[start..index].eq_ignore_ascii_case("PRIMEMERIDIAN")
                {
                    continue;
                }
                let open = skip_wkt_whitespace(bytes, index);
                if !bytes
                    .get(open)
                    .is_some_and(|byte| matches!(byte, b'[' | b'('))
                {
                    continue;
                }
                count += 1;
                if count > MAX_PRIME_MERIDIANS {
                    return false;
                }
                let Ok(close) = matching_wkt_close(bytes, open) else {
                    return false;
                };
                if validate_wkt_prime_meridian_production(&value[open + 1..close]).is_err() {
                    return false;
                }
                index = close + 1;
            }
            _ => index += 1,
        }
    }
    true
}

fn validate_wkt_prime_meridian_production(value: &str) -> Result<(), StoreError> {
    const MAX_PRIME_MERIDIAN_IDENTIFIERS: usize = 16;
    let arguments = split_wkt_arguments(value, MAX_PRIME_MERIDIAN_IDENTIFIERS + 4)?;
    if !(2..=MAX_PRIME_MERIDIAN_IDENTIFIERS + 3).contains(&arguments.len()) {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;
    if !valid_finite_wkt_number(arguments[1]) {
        return Err(StoreError::InvalidSchema);
    }

    let mut index = 2_usize;
    if let Some((unit_keyword, body)) = arguments
        .get(index)
        .map(|argument| parse_wkt_nested_element(argument))
        .transpose()?
        .flatten()
        && unit_keyword == "ANGLEUNIT"
    {
        validate_wkt_unit_production(&unit_keyword, body)?;
        index += 1;
    }
    if arguments.len().saturating_sub(index) > MAX_PRIME_MERIDIAN_IDENTIFIERS {
        return Err(StoreError::InvalidSchema);
    }
    let mut legacy_authority = false;
    for argument in &arguments[index..] {
        let Some((identifier_keyword, body)) = parse_wkt_nested_element(argument)? else {
            return Err(StoreError::InvalidSchema);
        };
        match identifier_keyword.as_str() {
            "ID" if !legacy_authority => {}
            "AUTHORITY" if index + 1 == arguments.len() => legacy_authority = true,
            _ => return Err(StoreError::InvalidSchema),
        }
        parse_wkt_crs_identifier_arguments(&identifier_keyword, body)?;
    }
    Ok(())
}

fn valid_wkt_ellipsoid_productions(value: &str) -> bool {
    const MAX_ELLIPSOIDS: usize = 256;
    let bytes = value.as_bytes();
    let mut count = 0_usize;
    let mut index = 0_usize;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => match skip_wkt_quoted(bytes, index) {
                Ok(next) => index = next,
                Err(_) => return false,
            },
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                let start = index;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                let keyword = value[start..index].to_ascii_uppercase();
                if !matches!(keyword.as_str(), "ELLIPSOID" | "SPHEROID") {
                    continue;
                }
                let open = skip_wkt_whitespace(bytes, index);
                if !bytes
                    .get(open)
                    .is_some_and(|byte| matches!(byte, b'[' | b'('))
                {
                    continue;
                }
                count += 1;
                if count > MAX_ELLIPSOIDS {
                    return false;
                }
                let Ok(close) = matching_wkt_close(bytes, open) else {
                    return false;
                };
                if validate_wkt_ellipsoid_production(&keyword, &value[open + 1..close]).is_err() {
                    return false;
                }
                index = close + 1;
            }
            _ => index += 1,
        }
    }
    true
}

fn validate_wkt_ellipsoid_production(keyword: &str, value: &str) -> Result<(), StoreError> {
    const MAX_ELLIPSOID_IDENTIFIERS: usize = 16;
    let arguments = split_wkt_arguments(value, MAX_ELLIPSOID_IDENTIFIERS + 5)?;
    if !(3..=MAX_ELLIPSOID_IDENTIFIERS + 4).contains(&arguments.len()) {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;
    if !valid_unsigned_finite_wkt_number(arguments[1], false)
        || !valid_unsigned_finite_wkt_number(arguments[2], true)
    {
        return Err(StoreError::InvalidSchema);
    }

    let mut index = 3_usize;
    if let Some((unit_keyword, body)) = arguments
        .get(index)
        .map(|argument| parse_wkt_nested_element(argument))
        .transpose()?
        .flatten()
        && unit_keyword == "LENGTHUNIT"
    {
        validate_wkt_unit_production(&unit_keyword, body)?;
        index += 1;
    }
    if arguments.len().saturating_sub(index) > MAX_ELLIPSOID_IDENTIFIERS {
        return Err(StoreError::InvalidSchema);
    }
    let mut legacy_authority = false;
    for argument in &arguments[index..] {
        let Some((identifier_keyword, body)) = parse_wkt_nested_element(argument)? else {
            return Err(StoreError::InvalidSchema);
        };
        match identifier_keyword.as_str() {
            "ID" if !legacy_authority => {}
            "AUTHORITY" if keyword == "SPHEROID" && index + 1 == arguments.len() => {
                legacy_authority = true;
            }
            _ => return Err(StoreError::InvalidSchema),
        }
        parse_wkt_crs_identifier_arguments(&identifier_keyword, body)?;
    }
    Ok(())
}

fn valid_unsigned_finite_wkt_number(value: &str, allow_zero: bool) -> bool {
    let value = value.trim();
    value
        .as_bytes()
        .first()
        .is_some_and(|byte| byte.is_ascii_digit() || *byte == b'.')
        && value.parse::<f64>().is_ok_and(|number| {
            number.is_finite() && (number > 0.0 || (allow_zero && number == 0.0))
        })
}

fn valid_wkt_axis_productions(value: &str, legacy: bool) -> bool {
    const MAX_AXES: usize = 256;
    let bytes = value.as_bytes();
    let mut count = 0_usize;
    let mut index = 0_usize;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => match skip_wkt_quoted(bytes, index) {
                Ok(next) => index = next,
                Err(_) => return false,
            },
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                let start = index;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                if !value[start..index].eq_ignore_ascii_case("AXIS") {
                    continue;
                }
                let open = skip_wkt_whitespace(bytes, index);
                if !bytes
                    .get(open)
                    .is_some_and(|byte| matches!(byte, b'[' | b'('))
                {
                    continue;
                }
                count += 1;
                if count > MAX_AXES {
                    return false;
                }
                let Ok(close) = matching_wkt_close(bytes, open) else {
                    return false;
                };
                let body = &value[open + 1..close];
                if if legacy {
                    validate_wkt1_axis_production(body).is_err()
                } else {
                    validate_wkt_axis_production(body).is_err()
                } {
                    return false;
                }
                index = close + 1;
            }
            _ => index += 1,
        }
    }
    true
}

fn validate_wkt_axis_production(value: &str) -> Result<(), StoreError> {
    const MAX_AXIS_IDENTIFIERS: usize = 16;
    const UNIT_KEYWORDS: [&str; 7] = [
        "UNIT",
        "ANGLEUNIT",
        "LENGTHUNIT",
        "SCALEUNIT",
        "PARAMETRICUNIT",
        "TIMEUNIT",
        "TEMPORALQUANTITY",
    ];
    let arguments = split_wkt_arguments(value, MAX_AXIS_IDENTIFIERS + 6)?;
    if !(2..=MAX_AXIS_IDENTIFIERS + 5).contains(&arguments.len()) {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;
    let raw_direction = arguments[1].trim();
    if raw_direction.is_empty() || !raw_direction.bytes().all(|byte| byte.is_ascii_alphabetic()) {
        return Err(StoreError::InvalidSchema);
    }
    let direction = raw_direction.to_ascii_uppercase();
    if !valid_wkt_axis_direction(&direction) {
        return Err(StoreError::InvalidSchema);
    }

    let mut index = 2_usize;
    let supplement = arguments
        .get(index)
        .map(|argument| parse_wkt_nested_element(argument))
        .transpose()?
        .flatten();
    match direction.as_str() {
        "NORTH" | "SOUTH" => {
            if let Some((keyword, body)) = supplement.as_ref()
                && keyword == "MERIDIAN"
            {
                validate_wkt_meridian_production(body)?;
                index += 1;
            }
        }
        "CLOCKWISE" | "COUNTERCLOCKWISE" => {
            let Some((keyword, body)) = supplement else {
                return Err(StoreError::InvalidSchema);
            };
            if keyword != "BEARING" {
                return Err(StoreError::InvalidSchema);
            }
            validate_wkt_bearing_production(body)?;
            index += 1;
        }
        _ => {}
    }

    if let Some((keyword, body)) = arguments
        .get(index)
        .map(|argument| parse_wkt_nested_element(argument))
        .transpose()?
        .flatten()
        && keyword == "ORDER"
    {
        validate_wkt_order_production(body)?;
        index += 1;
    }
    if let Some((keyword, body)) = arguments
        .get(index)
        .map(|argument| parse_wkt_nested_element(argument))
        .transpose()?
        .flatten()
        && UNIT_KEYWORDS.contains(&keyword.as_str())
    {
        validate_wkt_unit_production(&keyword, body)?;
        index += 1;
    }
    if arguments.len().saturating_sub(index) > MAX_AXIS_IDENTIFIERS {
        return Err(StoreError::InvalidSchema);
    }
    for argument in &arguments[index..] {
        let Some((keyword, body)) = parse_wkt_nested_element(argument)? else {
            return Err(StoreError::InvalidSchema);
        };
        if keyword != "ID" {
            return Err(StoreError::InvalidSchema);
        }
        parse_wkt_crs_identifier_arguments(&keyword, body)?;
    }
    Ok(())
}

fn valid_wkt_axis_direction(direction: &str) -> bool {
    matches!(
        direction,
        "NORTH"
            | "NORTHNORTHEAST"
            | "NORTHEAST"
            | "EASTNORTHEAST"
            | "EAST"
            | "EASTSOUTHEAST"
            | "SOUTHEAST"
            | "SOUTHSOUTHEAST"
            | "SOUTH"
            | "SOUTHSOUTHWEST"
            | "SOUTHWEST"
            | "WESTSOUTHWEST"
            | "WEST"
            | "WESTNORTHWEST"
            | "NORTHWEST"
            | "NORTHNORTHWEST"
            | "GEOCENTRICX"
            | "GEOCENTRICY"
            | "GEOCENTRICZ"
            | "UP"
            | "DOWN"
            | "FORWARD"
            | "AFT"
            | "PORT"
            | "STARBOARD"
            | "CLOCKWISE"
            | "COUNTERCLOCKWISE"
            | "COLUMNPOSITIVE"
            | "COLUMNNEGATIVE"
            | "ROWPOSITIVE"
            | "ROWNEGATIVE"
            | "DISPLAYRIGHT"
            | "DISPLAYLEFT"
            | "DISPLAYUP"
            | "DISPLAYDOWN"
            | "FUTURE"
            | "PAST"
            | "TOWARDS"
            | "AWAYFROM"
            | "UNSPECIFIED"
    )
}

fn validate_wkt_meridian_production(value: &str) -> Result<(), StoreError> {
    let arguments = split_wkt_arguments(value, 3)?;
    if arguments.len() != 2 || !valid_finite_wkt_number(arguments[0]) {
        return Err(StoreError::InvalidSchema);
    }
    let Some((keyword, body)) = parse_wkt_nested_element(arguments[1])? else {
        return Err(StoreError::InvalidSchema);
    };
    if !matches!(keyword.as_str(), "UNIT" | "ANGLEUNIT") {
        return Err(StoreError::InvalidSchema);
    }
    validate_wkt_unit_production(&keyword, body)
}

fn validate_wkt_bearing_production(value: &str) -> Result<(), StoreError> {
    let arguments = split_wkt_arguments(value, 2)?;
    if arguments.len() == 1 && valid_finite_wkt_number(arguments[0]) {
        Ok(())
    } else {
        Err(StoreError::InvalidSchema)
    }
}

fn valid_finite_wkt_number(value: &str) -> bool {
    let value = value.trim();
    !value.is_empty() && !value.starts_with('"') && value.parse::<f64>().is_ok_and(f64::is_finite)
}

fn valid_wkt_coordinate_system_productions(value: &str) -> bool {
    const MAX_COORDINATE_SYSTEMS: usize = 256;
    const MAX_ORDERS: usize = 256;
    let bytes = value.as_bytes();
    let mut coordinate_systems = 0_usize;
    let mut orders = 0_usize;
    let mut index = 0_usize;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => match skip_wkt_quoted(bytes, index) {
                Ok(next) => index = next,
                Err(_) => return false,
            },
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                let start = index;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                let keyword = value[start..index].to_ascii_uppercase();
                if !matches!(keyword.as_str(), "CS" | "ORDER") {
                    continue;
                }
                let open = skip_wkt_whitespace(bytes, index);
                if !bytes
                    .get(open)
                    .is_some_and(|byte| matches!(byte, b'[' | b'('))
                {
                    continue;
                }
                let Ok(close) = matching_wkt_close(bytes, open) else {
                    return false;
                };
                let valid = if keyword == "CS" {
                    coordinate_systems += 1;
                    coordinate_systems <= MAX_COORDINATE_SYSTEMS
                        && validate_wkt_cs_production(&value[open + 1..close]).is_ok()
                } else {
                    orders += 1;
                    orders <= MAX_ORDERS
                        && validate_wkt_order_production(&value[open + 1..close]).is_ok()
                };
                if !valid {
                    return false;
                }
                index = close + 1;
            }
            _ => index += 1,
        }
    }
    true
}

fn validate_wkt_cs_production(value: &str) -> Result<(), StoreError> {
    const MAX_CS_IDENTIFIERS: usize = 16;
    let arguments = split_wkt_arguments(value, MAX_CS_IDENTIFIERS + 3)?;
    if !(2..=MAX_CS_IDENTIFIERS + 2).contains(&arguments.len()) {
        return Err(StoreError::InvalidSchema);
    }
    let raw_cs_type = arguments[0].trim();
    if raw_cs_type.is_empty() || !raw_cs_type.bytes().all(|byte| byte.is_ascii_alphabetic()) {
        return Err(StoreError::InvalidSchema);
    }
    let cs_type = raw_cs_type.to_ascii_uppercase();
    if !matches!(
        cs_type.as_str(),
        "AFFINE"
            | "CARTESIAN"
            | "CYLINDRICAL"
            | "ELLIPSOIDAL"
            | "LINEAR"
            | "ORDINAL"
            | "PARAMETRIC"
            | "POLAR"
            | "SPHERICAL"
            | "TEMPORAL"
            | "TEMPORALCOUNT"
            | "TEMPORALDATETIME"
            | "TEMPORALMEASURE"
            | "VERTICAL"
    ) {
        return Err(StoreError::InvalidSchema);
    }
    let dimension = arguments[1].trim();
    if !dimension.bytes().all(|byte| byte.is_ascii_digit())
        || !matches!(dimension.parse::<u32>(), Ok(1..=3))
    {
        return Err(StoreError::InvalidSchema);
    }
    for argument in &arguments[2..] {
        let Some((keyword, body)) = parse_wkt_nested_element(argument)? else {
            return Err(StoreError::InvalidSchema);
        };
        if keyword != "ID" {
            return Err(StoreError::InvalidSchema);
        }
        parse_wkt_crs_identifier_arguments(&keyword, body)?;
    }
    Ok(())
}

fn validate_wkt_order_production(value: &str) -> Result<(), StoreError> {
    let arguments = split_wkt_arguments(value, 2)?;
    if arguments.len() != 1 {
        return Err(StoreError::InvalidSchema);
    }
    let order = arguments[0].trim();
    if order.bytes().all(|byte| byte.is_ascii_digit())
        && order.parse::<u32>().is_ok_and(|order| order > 0)
    {
        Ok(())
    } else {
        Err(StoreError::InvalidSchema)
    }
}

fn valid_wkt_unit_productions(value: &str) -> bool {
    const MAX_UNITS: usize = 256;
    let bytes = value.as_bytes();
    let mut count = 0_usize;
    let mut index = 0_usize;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => match skip_wkt_quoted(bytes, index) {
                Ok(next) => index = next,
                Err(_) => return false,
            },
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                let start = index;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                let keyword = value[start..index].to_ascii_uppercase();
                if !matches!(
                    keyword.as_str(),
                    "UNIT"
                        | "ANGLEUNIT"
                        | "LENGTHUNIT"
                        | "SCALEUNIT"
                        | "PARAMETRICUNIT"
                        | "TIMEUNIT"
                        | "TEMPORALQUANTITY"
                ) {
                    continue;
                }
                let open = skip_wkt_whitespace(bytes, index);
                if !bytes
                    .get(open)
                    .is_some_and(|byte| matches!(byte, b'[' | b'('))
                {
                    continue;
                }
                count += 1;
                if count > MAX_UNITS {
                    return false;
                }
                let Ok(close) = matching_wkt_close(bytes, open) else {
                    return false;
                };
                if validate_wkt_unit_production(&keyword, &value[open + 1..close]).is_err() {
                    return false;
                }
                index = close + 1;
            }
            _ => index += 1,
        }
    }
    true
}

fn validate_wkt_unit_production(keyword: &str, value: &str) -> Result<(), StoreError> {
    const MAX_UNIT_IDENTIFIERS: usize = 16;
    let arguments = split_wkt_arguments(value, MAX_UNIT_IDENTIFIERS + 3)?;
    let temporal = matches!(keyword, "TIMEUNIT" | "TEMPORALQUANTITY");
    let minimum_arguments = if temporal { 1 } else { 2 };
    if !(minimum_arguments..=MAX_UNIT_IDENTIFIERS + 2).contains(&arguments.len()) {
        return Err(StoreError::InvalidSchema);
    }
    parse_nonempty_quoted_wkt(arguments[0])?;
    let mut index = 1_usize;
    if arguments.get(index).is_some_and(|factor| {
        let factor = factor.trim();
        factor
            .as_bytes()
            .first()
            .is_some_and(|byte| byte.is_ascii_digit() || *byte == b'.')
            && factor
                .parse::<f64>()
                .is_ok_and(|factor| factor.is_finite() && factor > 0.0)
    }) {
        index += 1;
    } else if !temporal {
        return Err(StoreError::InvalidSchema);
    }
    for argument in &arguments[index..] {
        let Some((identifier_keyword, body)) = parse_wkt_nested_element(argument)? else {
            return Err(StoreError::InvalidSchema);
        };
        if identifier_keyword != "ID" && !(keyword == "UNIT" && identifier_keyword == "AUTHORITY") {
            return Err(StoreError::InvalidSchema);
        }
        parse_wkt_crs_identifier_arguments(&identifier_keyword, body)?;
    }
    Ok(())
}

fn valid_wkt_identifier_productions(value: &str) -> bool {
    const MAX_IDENTIFIERS: usize = 256;
    let bytes = value.as_bytes();
    let mut count = 0_usize;
    let mut index = 0_usize;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => match skip_wkt_quoted(bytes, index) {
                Ok(next) => index = next,
                Err(_) => return false,
            },
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                let start = index;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                let keyword = value[start..index].to_ascii_uppercase();
                if !matches!(keyword.as_str(), "ID" | "AUTHORITY") {
                    continue;
                }
                let open = skip_wkt_whitespace(bytes, index);
                if !bytes
                    .get(open)
                    .is_some_and(|byte| matches!(byte, b'[' | b'('))
                {
                    continue;
                }
                count += 1;
                if count > MAX_IDENTIFIERS {
                    return false;
                }
                let Ok(close) = matching_wkt_close(bytes, open) else {
                    return false;
                };
                if parse_wkt_crs_identifier_arguments(&keyword, &value[open + 1..close]).is_err() {
                    return false;
                }
                index = close + 1;
            }
            _ => index += 1,
        }
    }
    true
}

fn parse_wkt_element(bytes: &[u8], mut index: usize, depth: usize) -> Option<usize> {
    if depth > MAX_CRS_WKT_DEPTH
        || !bytes
            .get(index)
            .is_some_and(|byte| byte.is_ascii_alphabetic() || *byte == b'_')
    {
        return None;
    }
    while bytes
        .get(index)
        .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
    {
        index += 1;
    }
    index = skip_wkt_whitespace(bytes, index);
    let open = *bytes.get(index)?;
    let close = match open {
        b'[' => b']',
        b'(' => b')',
        _ => return None,
    };
    index += 1;
    loop {
        index = skip_wkt_whitespace(bytes, index);
        if bytes.get(index).is_none_or(|byte| *byte == close) {
            return None;
        }
        index = parse_wkt_argument(bytes, index, depth)?;
        index = skip_wkt_whitespace(bytes, index);
        match bytes.get(index).copied()? {
            byte if byte == close => return Some(index + 1),
            b',' => {
                index += 1;
                let next = skip_wkt_whitespace(bytes, index);
                if bytes
                    .get(next)
                    .is_none_or(|byte| *byte == close || *byte == b',')
                {
                    return None;
                }
                index = next;
            }
            _ => return None,
        }
    }
}

fn parse_wkt_argument(bytes: &[u8], index: usize, depth: usize) -> Option<usize> {
    if bytes.get(index) == Some(&b'"') {
        let mut cursor = index + 1;
        while let Some(byte) = bytes.get(cursor) {
            if *byte == b'"' {
                if bytes.get(cursor + 1) == Some(&b'"') {
                    cursor += 2;
                } else {
                    return Some(cursor + 1);
                }
            } else {
                cursor += 1;
            }
        }
        return None;
    }
    if bytes
        .get(index)
        .is_some_and(|byte| byte.is_ascii_alphabetic() || *byte == b'_')
    {
        let mut keyword_end = index;
        while bytes
            .get(keyword_end)
            .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
        {
            keyword_end += 1;
        }
        let open = skip_wkt_whitespace(bytes, keyword_end);
        if bytes
            .get(open)
            .is_some_and(|byte| matches!(byte, b'[' | b'('))
        {
            return parse_wkt_element(bytes, index, depth + 1);
        }
        if bytes[index..keyword_end].eq_ignore_ascii_case(b"nan")
            || bytes[index..keyword_end].eq_ignore_ascii_case(b"inf")
            || bytes[index..keyword_end].eq_ignore_ascii_case(b"infinity")
        {
            return None;
        }
        return Some(keyword_end);
    }
    let mut cursor = index;
    while bytes.get(cursor).is_some_and(|byte| {
        !byte.is_ascii_whitespace()
            && !matches!(byte, b',' | b'[' | b']' | b'(' | b')' | b'"' | b';')
    }) {
        cursor += 1;
    }
    if cursor == index {
        return None;
    }
    let token = std::str::from_utf8(&bytes[index..cursor]).ok()?;
    if token.parse::<f64>().is_ok_and(f64::is_finite)
        || is_valid_date_literal(token)
        || is_valid_datetime_literal(token)
        || wkt_temporal_extent_key(token).is_some()
    {
        Some(cursor)
    } else {
        None
    }
}

fn skip_wkt_whitespace(bytes: &[u8], mut index: usize) -> usize {
    while bytes.get(index).is_some_and(u8::is_ascii_whitespace) {
        index += 1;
    }
    index
}

fn validate_crs_wkt_authority(value: &str, expected_epsg: u32) -> Result<(), StoreError> {
    if !valid_crs_wkt(value) {
        return Err(StoreError::InvalidSchema);
    }
    validate_known_epsg_wkt_root(value, expected_epsg)?;
    validate_known_epsg_wkt_coordinate_system(value, expected_epsg)?;
    validate_known_epsg_wkt_datum(value, expected_epsg)?;
    validate_known_epsg_wkt_prime_meridian(value, expected_epsg)?;
    validate_known_epsg_wkt_conversion_method(value, expected_epsg)?;
    let identifiers = top_level_wkt_identifiers(value)?;
    let mut saw_identifier = false;
    let mut saw_matching_epsg = false;
    for (authority, code) in identifiers {
        saw_identifier = true;
        if authority.eq_ignore_ascii_case("EPSG") {
            let code = code
                .parse::<u32>()
                .ok()
                .filter(|code| *code > 0)
                .ok_or(StoreError::InvalidSchema)?;
            if code != expected_epsg {
                return Err(StoreError::InvalidSchema);
            }
            saw_matching_epsg = true;
        }
    }
    if saw_identifier && !saw_matching_epsg {
        Err(StoreError::InvalidSchema)
    } else {
        Ok(())
    }
}

fn validate_known_epsg_wkt_conversion_method(
    value: &str,
    expected_epsg: u32,
) -> Result<(), StoreError> {
    let expected_method_epsg = match expected_epsg {
        3857 => 1024,
        5179 | 5186 => 9807,
        _ => return Ok(()),
    };
    let root_open = value
        .bytes()
        .position(|byte| matches!(byte, b'[' | b'('))
        .ok_or(StoreError::InvalidSchema)?;
    let root = value[..root_open].trim().to_ascii_uppercase();
    let (method, legacy) = if root == "PROJCS" {
        (single_direct_wkt_child(value, &["PROJECTION"])?, true)
    } else {
        let conversion = single_direct_wkt_child(value, &["CONVERSION"])?;
        (single_direct_wkt_child(conversion, &["METHOD"])?, false)
    };
    validate_optional_component_epsg(method, expected_method_epsg)?;
    let open = method
        .bytes()
        .position(|byte| matches!(byte, b'[' | b'('))
        .ok_or(StoreError::InvalidSchema)?;
    let close = matching_wkt_close(method.as_bytes(), open)?;
    let arguments = split_wkt_arguments(&method[open + 1..close], 16)?;
    let name = arguments
        .first()
        .ok_or(StoreError::InvalidSchema)
        .and_then(|value| parse_wkt_scalar(value))?;
    let normalized = name
        .bytes()
        .filter(u8::is_ascii_alphanumeric)
        .map(|byte| byte.to_ascii_lowercase())
        .collect::<Vec<_>>();
    let valid_name = match expected_epsg {
        3857 if legacy => matches!(
            normalized.as_slice(),
            b"mercator1sp" | b"popularvisualisationpseudomercator"
        ),
        3857 => normalized == b"popularvisualisationpseudomercator",
        5179 | 5186 => normalized == b"transversemercator",
        _ => true,
    };
    if !valid_name {
        return Err(StoreError::InvalidSchema);
    }
    let parameter_parent = if legacy {
        value
    } else {
        single_direct_wkt_child(value, &["CONVERSION"])?
    };
    validate_known_epsg_wkt_conversion_parameters(parameter_parent, expected_epsg, legacy)
}

type WktParameterProfile = (&'static str, u32, f64, &'static str, f64);

fn known_epsg_wkt_conversion_parameters(
    expected_epsg: u32,
    legacy: bool,
) -> Option<&'static [WktParameterProfile]> {
    let profile: &'static [WktParameterProfile] = match (expected_epsg, legacy) {
        (3857, false) => &[
            (
                "latitudeofnaturalorigin",
                8801,
                0.0,
                "ANGLEUNIT",
                std::f64::consts::PI / 180.0,
            ),
            (
                "longitudeofnaturalorigin",
                8802,
                0.0,
                "ANGLEUNIT",
                std::f64::consts::PI / 180.0,
            ),
            ("falseeasting", 8806, 0.0, "LENGTHUNIT", 1.0),
            ("falsenorthing", 8807, 0.0, "LENGTHUNIT", 1.0),
        ],
        (3857, true) => &[
            ("centralmeridian", 8802, 0.0, "", 0.0),
            ("scalefactor", 8805, 1.0, "", 0.0),
            ("falseeasting", 8806, 0.0, "", 0.0),
            ("falsenorthing", 8807, 0.0, "", 0.0),
        ],
        (5179, false) => &[
            (
                "latitudeofnaturalorigin",
                8801,
                38.0,
                "ANGLEUNIT",
                std::f64::consts::PI / 180.0,
            ),
            (
                "longitudeofnaturalorigin",
                8802,
                127.5,
                "ANGLEUNIT",
                std::f64::consts::PI / 180.0,
            ),
            ("scalefactoratnaturalorigin", 8805, 0.9996, "SCALEUNIT", 1.0),
            ("falseeasting", 8806, 1_000_000.0, "LENGTHUNIT", 1.0),
            ("falsenorthing", 8807, 2_000_000.0, "LENGTHUNIT", 1.0),
        ],
        (5186, false) => &[
            (
                "latitudeofnaturalorigin",
                8801,
                38.0,
                "ANGLEUNIT",
                std::f64::consts::PI / 180.0,
            ),
            (
                "longitudeofnaturalorigin",
                8802,
                127.0,
                "ANGLEUNIT",
                std::f64::consts::PI / 180.0,
            ),
            ("scalefactoratnaturalorigin", 8805, 1.0, "SCALEUNIT", 1.0),
            ("falseeasting", 8806, 200_000.0, "LENGTHUNIT", 1.0),
            ("falsenorthing", 8807, 600_000.0, "LENGTHUNIT", 1.0),
        ],
        (5179, true) => &[
            ("latitudeoforigin", 8801, 38.0, "", 0.0),
            ("centralmeridian", 8802, 127.5, "", 0.0),
            ("scalefactor", 8805, 0.9996, "", 0.0),
            ("falseeasting", 8806, 1_000_000.0, "", 0.0),
            ("falsenorthing", 8807, 2_000_000.0, "", 0.0),
        ],
        (5186, true) => &[
            ("latitudeoforigin", 8801, 38.0, "", 0.0),
            ("centralmeridian", 8802, 127.0, "", 0.0),
            ("scalefactor", 8805, 1.0, "", 0.0),
            ("falseeasting", 8806, 200_000.0, "", 0.0),
            ("falsenorthing", 8807, 600_000.0, "", 0.0),
        ],
        _ => return None,
    };
    Some(profile)
}

fn validate_known_epsg_wkt_conversion_parameters(
    parent: &str,
    expected_epsg: u32,
    legacy: bool,
) -> Result<(), StoreError> {
    let Some(expected) = known_epsg_wkt_conversion_parameters(expected_epsg, legacy) else {
        return Ok(());
    };
    let parameters = direct_wkt_children(parent, &["PARAMETER"], 8)?;
    if parameters.len() != expected.len() {
        return Err(StoreError::InvalidSchema);
    }
    let mut seen = vec![false; expected.len()];
    for parameter in parameters {
        let open = parameter
            .bytes()
            .position(|byte| matches!(byte, b'[' | b'('))
            .ok_or(StoreError::InvalidSchema)?;
        let close = matching_wkt_close(parameter.as_bytes(), open)?;
        let arguments = split_wkt_arguments(&parameter[open + 1..close], 16)?;
        if arguments.len() < 2 {
            return Err(StoreError::InvalidSchema);
        }
        let name = parse_wkt_scalar(arguments[0])?
            .bytes()
            .filter(u8::is_ascii_alphanumeric)
            .map(|byte| byte.to_ascii_lowercase())
            .collect::<Vec<_>>();
        let index = expected
            .iter()
            .position(|item| name == item.0.as_bytes())
            .ok_or(StoreError::InvalidSchema)?;
        if seen[index] {
            return Err(StoreError::InvalidSchema);
        }
        seen[index] = true;
        let (_, parameter_epsg, expected_value, unit_keyword, unit_factor) = expected[index];
        validate_optional_component_epsg(parameter, parameter_epsg)?;
        let value = parse_wkt_scalar(arguments[1])?
            .parse::<f64>()
            .ok()
            .filter(|value| value.is_finite())
            .ok_or(StoreError::InvalidSchema)?;
        if !wkt_number_matches(value, expected_value) {
            return Err(StoreError::InvalidSchema);
        }
        match top_level_wkt_units(parameter)?.as_slice() {
            [] => {}
            [(keyword, factor)] if !legacy => {
                validate_wkt_unit(keyword, *factor, unit_keyword, unit_factor, false)?;
            }
            _ => return Err(StoreError::InvalidSchema),
        }
    }
    Ok(())
}

fn validate_known_epsg_wkt_prime_meridian(
    value: &str,
    expected_epsg: u32,
) -> Result<(), StoreError> {
    if !matches!(expected_epsg, 4326 | 3857 | 5179 | 5186) {
        return Ok(());
    }
    let root_open = value
        .bytes()
        .position(|byte| matches!(byte, b'[' | b'('))
        .ok_or(StoreError::InvalidSchema)?;
    let root = value[..root_open].trim().to_ascii_uppercase();
    let modern = !matches!(root.as_str(), "GEOGCS" | "PROJCS");
    let geodetic = if expected_epsg == 4326 {
        value
    } else if modern {
        single_direct_wkt_child(value, &["BASEGEOGCRS", "BASEGEODCRS", "BASEGEODETICCRS"])?
    } else {
        single_direct_wkt_child(value, &["GEOGCS"])?
    };
    let Some(prime_meridian) = optional_direct_wkt_child(geodetic, &["PRIMEM", "PRIMEMERIDIAN"])?
    else {
        return Ok(());
    };
    validate_optional_component_epsg(prime_meridian, 8901)?;
    let open = prime_meridian
        .bytes()
        .position(|byte| matches!(byte, b'[' | b'('))
        .ok_or(StoreError::InvalidSchema)?;
    let close = matching_wkt_close(prime_meridian.as_bytes(), open)?;
    let arguments = split_wkt_arguments(&prime_meridian[open + 1..close], 16)?;
    if arguments.len() < 2 || parse_wkt_scalar(arguments[0])?.is_empty() {
        return Err(StoreError::InvalidSchema);
    }
    let longitude = parse_wkt_scalar(arguments[1])?
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
        .ok_or(StoreError::InvalidSchema)?;
    if !wkt_number_matches(longitude, 0.0) {
        return Err(StoreError::InvalidSchema);
    }
    match top_level_wkt_units(prime_meridian)?.as_slice() {
        [] => {}
        [(keyword, factor)] if modern => {
            validate_wkt_unit(
                keyword,
                *factor,
                "ANGLEUNIT",
                std::f64::consts::PI / 180.0,
                false,
            )?;
        }
        _ => return Err(StoreError::InvalidSchema),
    }
    Ok(())
}

fn validate_known_epsg_wkt_datum(value: &str, expected_epsg: u32) -> Result<(), StoreError> {
    let (datum_epsg, ellipsoid_epsg, semi_major, inverse_flattening) = match expected_epsg {
        4326 | 3857 => (6326, 7030, 6_378_137.0, 298.257_223_563),
        5179 | 5186 => (6737, 7019, 6_378_137.0, 298.257_222_101),
        _ => return Ok(()),
    };
    let root_open = value
        .bytes()
        .position(|byte| matches!(byte, b'[' | b'('))
        .ok_or(StoreError::InvalidSchema)?;
    let root = value[..root_open].trim().to_ascii_uppercase();
    let modern = !matches!(root.as_str(), "GEOGCS" | "PROJCS");
    let geodetic = if expected_epsg == 4326 {
        value
    } else if modern {
        single_direct_wkt_child(value, &["BASEGEOGCRS", "BASEGEODCRS", "BASEGEODETICCRS"])?
    } else {
        single_direct_wkt_child(value, &["GEOGCS"])?
    };
    let datum_keywords: &[&str] = if modern && matches!(expected_epsg, 4326 | 3857) {
        &["DATUM", "ENSEMBLE"]
    } else {
        &["DATUM"]
    };
    let datum = single_direct_wkt_child(geodetic, datum_keywords)?;
    validate_optional_component_epsg(datum, datum_epsg)?;
    let ellipsoid_keywords: &[&str] = if modern {
        &["ELLIPSOID"]
    } else {
        &["SPHEROID"]
    };
    let ellipsoid = single_direct_wkt_child(datum, ellipsoid_keywords)?;
    validate_optional_component_epsg(ellipsoid, ellipsoid_epsg)?;
    let open = ellipsoid
        .bytes()
        .position(|byte| matches!(byte, b'[' | b'('))
        .ok_or(StoreError::InvalidSchema)?;
    let close = matching_wkt_close(ellipsoid.as_bytes(), open)?;
    let arguments = split_wkt_arguments(&ellipsoid[open + 1..close], 16)?;
    if arguments.len() < 3 || parse_wkt_scalar(arguments[0])?.is_empty() {
        return Err(StoreError::InvalidSchema);
    }
    let actual_semi_major = parse_wkt_finite_positive(arguments[1])?;
    let actual_inverse_flattening = parse_wkt_finite_positive(arguments[2])?;
    if !wkt_number_matches(actual_semi_major, semi_major)
        || !wkt_number_matches(actual_inverse_flattening, inverse_flattening)
    {
        return Err(StoreError::InvalidSchema);
    }
    match top_level_wkt_units(ellipsoid)?.as_slice() {
        [] => {}
        [(keyword, factor)] => validate_wkt_unit(keyword, *factor, "LENGTHUNIT", 1.0, !modern)?,
        _ => return Err(StoreError::InvalidSchema),
    }
    Ok(())
}

fn validate_optional_component_epsg(value: &str, expected_epsg: u32) -> Result<(), StoreError> {
    let identifiers = top_level_wkt_identifiers(value)?;
    if identifiers.is_empty() {
        return Ok(());
    }
    let mut matched = false;
    for (authority, code) in identifiers {
        if authority.eq_ignore_ascii_case("EPSG") {
            let code = code
                .parse::<u32>()
                .ok()
                .filter(|code| *code > 0)
                .ok_or(StoreError::InvalidSchema)?;
            if code != expected_epsg {
                return Err(StoreError::InvalidSchema);
            }
            matched = true;
        }
    }
    if matched {
        Ok(())
    } else {
        Err(StoreError::InvalidSchema)
    }
}

fn parse_wkt_finite_positive(value: &str) -> Result<f64, StoreError> {
    parse_wkt_scalar(value)?
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite() && *value > 0.0)
        .ok_or(StoreError::InvalidSchema)
}

fn wkt_number_matches(actual: f64, expected: f64) -> bool {
    let tolerance = 1.0e-12 * expected.abs().max(1.0);
    (actual - expected).abs() <= tolerance
}

fn validate_known_epsg_wkt_coordinate_system(
    value: &str,
    expected_epsg: u32,
) -> Result<(), StoreError> {
    let (expected_unit, expected_factor, expected_directions) = match expected_epsg {
        4326 => ("ANGLEUNIT", std::f64::consts::PI / 180.0, ["NORTH", "EAST"]),
        3857 => ("LENGTHUNIT", 1.0, ["EAST", "NORTH"]),
        5179 | 5186 => ("LENGTHUNIT", 1.0, ["NORTH", "EAST"]),
        _ => return Ok(()),
    };
    let root_open = value
        .bytes()
        .position(|byte| matches!(byte, b'[' | b'('))
        .ok_or(StoreError::InvalidSchema)?;
    let root = value[..root_open].trim().to_ascii_uppercase();
    let modern = !matches!(root.as_str(), "GEOGCS" | "PROJCS");
    if modern {
        let expected_cs = if expected_epsg == 4326 {
            "ELLIPSOIDAL"
        } else {
            "CARTESIAN"
        };
        if top_level_wkt_coordinate_system(value)? != Some((expected_cs.to_owned(), 2)) {
            return Err(StoreError::InvalidSchema);
        }
    }
    let axes = top_level_wkt_axes(value)?;
    if modern && axes.len() != 2 || !axes.is_empty() && axes.len() != 2 {
        return Err(StoreError::InvalidSchema);
    }
    if let [first, second] = axes.as_slice() {
        if first.direction != expected_directions[0] || second.direction != expected_directions[1] {
            return Err(StoreError::InvalidSchema);
        }
        match (first.order, second.order) {
            (None, None) | (Some(1), Some(2)) => {}
            _ => return Err(StoreError::InvalidSchema),
        }
    }

    let root_units = top_level_wkt_units(value)?;
    let axis_units = axes
        .iter()
        .filter_map(|axis| axis.unit.as_ref())
        .collect::<Vec<_>>();
    let units = match (root_units.as_slice(), axis_units.as_slice()) {
        ([unit], []) => vec![unit; axes.len().max(1)],
        ([], [first, second]) if axes.len() == 2 => vec![*first, *second],
        _ => return Err(StoreError::InvalidSchema),
    };
    for (keyword, factor) in units {
        validate_wkt_unit(keyword, *factor, expected_unit, expected_factor, !modern)?;
    }
    Ok(())
}

fn validate_wkt_unit(
    keyword: &str,
    factor: f64,
    expected_keyword: &str,
    expected_factor: f64,
    allow_legacy_unit: bool,
) -> Result<(), StoreError> {
    if keyword != expected_keyword && !(allow_legacy_unit && keyword == "UNIT") {
        return Err(StoreError::InvalidSchema);
    }
    let tolerance = 16.0 * f64::EPSILON * expected_factor.abs().max(1.0);
    if !factor.is_finite() || factor <= 0.0 || (factor - expected_factor).abs() > tolerance {
        return Err(StoreError::InvalidSchema);
    }
    Ok(())
}

#[derive(Debug, PartialEq)]
struct WktAxis {
    direction: String,
    order: Option<u32>,
    unit: Option<(String, f64)>,
}

fn validate_known_epsg_wkt_root(value: &str, expected_epsg: u32) -> Result<(), StoreError> {
    let open = value
        .bytes()
        .position(|byte| matches!(byte, b'[' | b'('))
        .ok_or(StoreError::InvalidSchema)?;
    let root = value[..open].trim().to_ascii_uppercase();
    let valid = match expected_epsg {
        4326 => matches!(
            root.as_str(),
            "GEOGCS" | "GEODCRS" | "GEODETICCRS" | "GEOGCRS" | "GEOGRAPHICCRS"
        ),
        3857 | 5179 | 5186 => matches!(
            root.as_str(),
            "PROJCS" | "PROJCRS" | "PROJECTEDCRS" | "DERIVEDPROJCRS"
        ),
        _ => true,
    };
    if valid {
        Ok(())
    } else {
        Err(StoreError::InvalidSchema)
    }
}

fn top_level_wkt_identifiers(value: &str) -> Result<Vec<(String, String)>, StoreError> {
    const MAX_IDENTIFIERS: usize = 16;
    let bytes = value.as_bytes();
    let root_open = bytes
        .iter()
        .position(|byte| matches!(byte, b'[' | b'('))
        .ok_or(StoreError::InvalidSchema)?;
    let mut identifiers = Vec::new();
    let mut depth = 0_usize;
    let mut index = root_open;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => index = skip_wkt_quoted(bytes, index)?,
            b'[' | b'(' => {
                depth = depth.checked_add(1).ok_or(StoreError::InvalidSchema)?;
                index += 1;
            }
            b']' | b')' => {
                depth = depth.checked_sub(1).ok_or(StoreError::InvalidSchema)?;
                index += 1;
            }
            byte if depth == 1 && (byte.is_ascii_alphabetic() || byte == b'_') => {
                let start = index;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                let keyword = value[start..index].to_ascii_uppercase();
                let mut open = index;
                while bytes.get(open).is_some_and(u8::is_ascii_whitespace) {
                    open += 1;
                }
                if !matches!(keyword.as_str(), "ID" | "AUTHORITY")
                    || !bytes
                        .get(open)
                        .is_some_and(|byte| matches!(byte, b'[' | b'('))
                {
                    continue;
                }
                let close = matching_wkt_close(bytes, open)?;
                let (authority, code) =
                    parse_wkt_crs_identifier_arguments(&keyword, &value[open + 1..close])?;
                if identifiers.len() == MAX_IDENTIFIERS {
                    return Err(StoreError::InvalidSchema);
                }
                identifiers.push((authority, code));
                index = close + 1;
            }
            _ => index += 1,
        }
    }
    Ok(identifiers)
}

fn top_level_wkt_units(value: &str) -> Result<Vec<(String, f64)>, StoreError> {
    const MAX_UNITS: usize = 4;
    let bytes = value.as_bytes();
    let root_open = bytes
        .iter()
        .position(|byte| matches!(byte, b'[' | b'('))
        .ok_or(StoreError::InvalidSchema)?;
    let mut units = Vec::new();
    let mut depth = 0_usize;
    let mut index = root_open;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => index = skip_wkt_quoted(bytes, index)?,
            b'[' | b'(' => {
                depth = depth.checked_add(1).ok_or(StoreError::InvalidSchema)?;
                index += 1;
            }
            b']' | b')' => {
                depth = depth.checked_sub(1).ok_or(StoreError::InvalidSchema)?;
                index += 1;
            }
            byte if depth == 1 && (byte.is_ascii_alphabetic() || byte == b'_') => {
                let start = index;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                let keyword = value[start..index].to_ascii_uppercase();
                let mut open = index;
                while bytes.get(open).is_some_and(u8::is_ascii_whitespace) {
                    open += 1;
                }
                if !matches!(keyword.as_str(), "UNIT" | "ANGLEUNIT" | "LENGTHUNIT")
                    || !bytes
                        .get(open)
                        .is_some_and(|byte| matches!(byte, b'[' | b'('))
                {
                    continue;
                }
                let close = matching_wkt_close(bytes, open)?;
                let (_, factor) = parse_wkt_identifier_arguments(&value[open + 1..close])?;
                let factor = factor
                    .parse::<f64>()
                    .ok()
                    .filter(|factor| factor.is_finite() && *factor > 0.0)
                    .ok_or(StoreError::InvalidSchema)?;
                if units.len() == MAX_UNITS {
                    return Err(StoreError::InvalidSchema);
                }
                units.push((keyword, factor));
                index = close + 1;
            }
            _ => index += 1,
        }
    }
    Ok(units)
}

fn top_level_wkt_axes(value: &str) -> Result<Vec<WktAxis>, StoreError> {
    const MAX_AXES: usize = 4;
    let bytes = value.as_bytes();
    let root_open = bytes
        .iter()
        .position(|byte| matches!(byte, b'[' | b'('))
        .ok_or(StoreError::InvalidSchema)?;
    let mut axes = Vec::new();
    let mut depth = 0_usize;
    let mut index = root_open;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => index = skip_wkt_quoted(bytes, index)?,
            b'[' | b'(' => {
                depth = depth.checked_add(1).ok_or(StoreError::InvalidSchema)?;
                index += 1;
            }
            b']' | b')' => {
                depth = depth.checked_sub(1).ok_or(StoreError::InvalidSchema)?;
                index += 1;
            }
            byte if depth == 1 && (byte.is_ascii_alphabetic() || byte == b'_') => {
                let start = index;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                let keyword = value[start..index].to_ascii_uppercase();
                let mut open = index;
                while bytes.get(open).is_some_and(u8::is_ascii_whitespace) {
                    open += 1;
                }
                if keyword != "AXIS"
                    || !bytes
                        .get(open)
                        .is_some_and(|byte| matches!(byte, b'[' | b'('))
                {
                    continue;
                }
                let close = matching_wkt_close(bytes, open)?;
                if axes.len() == MAX_AXES {
                    return Err(StoreError::InvalidSchema);
                }
                axes.push(parse_wkt_axis(&value[open + 1..close])?);
                index = close + 1;
            }
            _ => index += 1,
        }
    }
    Ok(axes)
}

fn top_level_wkt_coordinate_system(value: &str) -> Result<Option<(String, u32)>, StoreError> {
    let bytes = value.as_bytes();
    let root_open = bytes
        .iter()
        .position(|byte| matches!(byte, b'[' | b'('))
        .ok_or(StoreError::InvalidSchema)?;
    let mut coordinate_system = None;
    let mut depth = 0_usize;
    let mut index = root_open;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => index = skip_wkt_quoted(bytes, index)?,
            b'[' | b'(' => {
                depth = depth.checked_add(1).ok_or(StoreError::InvalidSchema)?;
                index += 1;
            }
            b']' | b')' => {
                depth = depth.checked_sub(1).ok_or(StoreError::InvalidSchema)?;
                index += 1;
            }
            byte if depth == 1 && (byte.is_ascii_alphabetic() || byte == b'_') => {
                let start = index;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                let keyword = value[start..index].to_ascii_uppercase();
                let mut open = index;
                while bytes.get(open).is_some_and(u8::is_ascii_whitespace) {
                    open += 1;
                }
                if keyword != "CS"
                    || !bytes
                        .get(open)
                        .is_some_and(|byte| matches!(byte, b'[' | b'('))
                {
                    continue;
                }
                if coordinate_system.is_some() {
                    return Err(StoreError::InvalidSchema);
                }
                let close = matching_wkt_close(bytes, open)?;
                let arguments = split_wkt_arguments(&value[open + 1..close], 4)?;
                if arguments.len() < 2 {
                    return Err(StoreError::InvalidSchema);
                }
                let cs_type = parse_wkt_scalar(arguments[0])?.to_ascii_uppercase();
                let dimension = parse_wkt_scalar(arguments[1])?
                    .parse::<u32>()
                    .ok()
                    .filter(|dimension| *dimension > 0)
                    .ok_or(StoreError::InvalidSchema)?;
                coordinate_system = Some((cs_type, dimension));
                index = close + 1;
            }
            _ => index += 1,
        }
    }
    Ok(coordinate_system)
}

fn single_direct_wkt_child<'a>(value: &'a str, keywords: &[&str]) -> Result<&'a str, StoreError> {
    optional_direct_wkt_child(value, keywords)?.ok_or(StoreError::InvalidSchema)
}

fn direct_wkt_children<'a>(
    value: &'a str,
    keywords: &[&str],
    limit: usize,
) -> Result<Vec<&'a str>, StoreError> {
    let bytes = value.as_bytes();
    let root_open = bytes
        .iter()
        .position(|byte| matches!(byte, b'[' | b'('))
        .ok_or(StoreError::InvalidSchema)?;
    let mut found = Vec::new();
    let mut depth = 0_usize;
    let mut index = root_open;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => index = skip_wkt_quoted(bytes, index)?,
            b'[' | b'(' => {
                depth = depth.checked_add(1).ok_or(StoreError::InvalidSchema)?;
                index += 1;
            }
            b']' | b')' => {
                depth = depth.checked_sub(1).ok_or(StoreError::InvalidSchema)?;
                index += 1;
            }
            byte if depth == 1 && (byte.is_ascii_alphabetic() || byte == b'_') => {
                let start = index;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                let keyword = value[start..index].to_ascii_uppercase();
                let mut open = index;
                while bytes.get(open).is_some_and(u8::is_ascii_whitespace) {
                    open += 1;
                }
                if !keywords.iter().any(|candidate| *candidate == keyword)
                    || !bytes
                        .get(open)
                        .is_some_and(|byte| matches!(byte, b'[' | b'('))
                {
                    continue;
                }
                if found.len() >= limit {
                    return Err(StoreError::InvalidSchema);
                }
                let close = matching_wkt_close(bytes, open)?;
                found.push(&value[start..=close]);
                index = close + 1;
            }
            _ => index += 1,
        }
    }
    Ok(found)
}

fn optional_direct_wkt_child<'a>(
    value: &'a str,
    keywords: &[&str],
) -> Result<Option<&'a str>, StoreError> {
    let bytes = value.as_bytes();
    let root_open = bytes
        .iter()
        .position(|byte| matches!(byte, b'[' | b'('))
        .ok_or(StoreError::InvalidSchema)?;
    let mut found = None;
    let mut depth = 0_usize;
    let mut index = root_open;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => index = skip_wkt_quoted(bytes, index)?,
            b'[' | b'(' => {
                depth = depth.checked_add(1).ok_or(StoreError::InvalidSchema)?;
                index += 1;
            }
            b']' | b')' => {
                depth = depth.checked_sub(1).ok_or(StoreError::InvalidSchema)?;
                index += 1;
            }
            byte if depth == 1 && (byte.is_ascii_alphabetic() || byte == b'_') => {
                let start = index;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                let keyword = value[start..index].to_ascii_uppercase();
                let mut open = index;
                while bytes.get(open).is_some_and(u8::is_ascii_whitespace) {
                    open += 1;
                }
                if !keywords.iter().any(|candidate| *candidate == keyword)
                    || !bytes
                        .get(open)
                        .is_some_and(|byte| matches!(byte, b'[' | b'('))
                {
                    continue;
                }
                if found.is_some() {
                    return Err(StoreError::InvalidSchema);
                }
                let close = matching_wkt_close(bytes, open)?;
                found = Some(&value[start..=close]);
                index = close + 1;
            }
            _ => index += 1,
        }
    }
    Ok(found)
}

fn parse_wkt_axis(value: &str) -> Result<WktAxis, StoreError> {
    let arguments = split_wkt_arguments(value, 16)?;
    if arguments.len() < 2 {
        return Err(StoreError::InvalidSchema);
    }
    let name = parse_wkt_scalar(arguments[0])?;
    if name.is_empty() {
        return Err(StoreError::InvalidSchema);
    }
    let direction = parse_wkt_scalar(arguments[1])?.to_ascii_uppercase();
    if direction.is_empty() || !direction.bytes().all(|byte| byte.is_ascii_alphabetic()) {
        return Err(StoreError::InvalidSchema);
    }
    let mut order = None;
    let mut unit = None;
    for argument in &arguments[2..] {
        let Some((keyword, body)) = parse_wkt_nested_element(argument)? else {
            continue;
        };
        match keyword.as_str() {
            "ORDER" => {
                if order.is_some() {
                    return Err(StoreError::InvalidSchema);
                }
                order = Some(
                    parse_wkt_scalar(body)?
                        .parse::<u32>()
                        .ok()
                        .filter(|order| *order > 0)
                        .ok_or(StoreError::InvalidSchema)?,
                );
            }
            "UNIT" | "ANGLEUNIT" | "LENGTHUNIT" => {
                if unit.is_some() {
                    return Err(StoreError::InvalidSchema);
                }
                let (_, factor) = parse_wkt_identifier_arguments(body)?;
                let factor = factor
                    .parse::<f64>()
                    .ok()
                    .filter(|factor| factor.is_finite() && *factor > 0.0)
                    .ok_or(StoreError::InvalidSchema)?;
                unit = Some((keyword, factor));
            }
            _ => {}
        }
    }
    Ok(WktAxis {
        direction,
        order,
        unit,
    })
}

fn split_wkt_arguments(value: &str, limit: usize) -> Result<Vec<&str>, StoreError> {
    let bytes = value.as_bytes();
    let mut arguments = Vec::new();
    let mut stack = Vec::new();
    let mut start = 0_usize;
    let mut index = 0_usize;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => index = skip_wkt_quoted(bytes, index)?,
            b'[' => {
                stack.push(b']');
                index += 1;
            }
            b'(' => {
                stack.push(b')');
                index += 1;
            }
            byte @ (b']' | b')') => {
                if stack.pop() != Some(byte) {
                    return Err(StoreError::InvalidSchema);
                }
                index += 1;
            }
            b',' if stack.is_empty() => {
                if arguments.len() == limit {
                    return Err(StoreError::InvalidSchema);
                }
                arguments.push(value[start..index].trim());
                start = index + 1;
                index += 1;
            }
            _ => index += 1,
        }
    }
    if !stack.is_empty() || arguments.len() == limit {
        return Err(StoreError::InvalidSchema);
    }
    arguments.push(value[start..].trim());
    Ok(arguments)
}

fn parse_wkt_nested_element(value: &str) -> Result<Option<(String, &str)>, StoreError> {
    let value = value.trim();
    let Some(open) = value.bytes().position(|byte| matches!(byte, b'[' | b'(')) else {
        return Ok(None);
    };
    let keyword = value[..open].trim().to_ascii_uppercase();
    if !keyword
        .as_bytes()
        .first()
        .is_some_and(|byte| byte.is_ascii_alphabetic() || *byte == b'_')
        || !keyword
            .bytes()
            .skip(1)
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    {
        return Err(StoreError::InvalidSchema);
    }
    let close = matching_wkt_close(value.as_bytes(), open)?;
    if !value[close + 1..].trim().is_empty() {
        return Err(StoreError::InvalidSchema);
    }
    Ok(Some((keyword, &value[open + 1..close])))
}

fn skip_wkt_quoted(bytes: &[u8], mut index: usize) -> Result<usize, StoreError> {
    index += 1;
    while index < bytes.len() {
        if bytes[index] == b'"' {
            if bytes.get(index + 1) == Some(&b'"') {
                index += 2;
            } else {
                return Ok(index + 1);
            }
        } else {
            index += 1;
        }
    }
    Err(StoreError::InvalidSchema)
}

fn matching_wkt_close(bytes: &[u8], open: usize) -> Result<usize, StoreError> {
    let mut stack = vec![match bytes.get(open) {
        Some(b'[') => b']',
        Some(b'(') => b')',
        _ => return Err(StoreError::InvalidSchema),
    }];
    let mut index = open + 1;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => index = skip_wkt_quoted(bytes, index)?,
            b'[' => {
                stack.push(b']');
                index += 1;
            }
            b'(' => {
                stack.push(b')');
                index += 1;
            }
            byte @ (b']' | b')') => {
                if stack.pop() != Some(byte) {
                    return Err(StoreError::InvalidSchema);
                }
                if stack.is_empty() {
                    return Ok(index);
                }
                index += 1;
            }
            _ => index += 1,
        }
    }
    Err(StoreError::InvalidSchema)
}

fn parse_wkt_crs_identifier_arguments(
    keyword: &str,
    value: &str,
) -> Result<(String, String), StoreError> {
    let arguments = split_wkt_arguments(value, 6)?;
    if keyword == "AUTHORITY" {
        if arguments.len() != 2 {
            return Err(StoreError::InvalidSchema);
        }
        return Ok((
            parse_nonempty_quoted_wkt(arguments[0])?,
            parse_nonempty_quoted_wkt(arguments[1])?,
        ));
    }
    if keyword != "ID" || !(2..=5).contains(&arguments.len()) {
        return Err(StoreError::InvalidSchema);
    }
    let authority = parse_nonempty_quoted_wkt(arguments[0])?;
    validate_wkt_number_or_quoted(arguments[1])?;
    let code = parse_wkt_scalar(arguments[1])?;
    let mut index = 2_usize;
    if arguments
        .get(index)
        .is_some_and(|argument| parse_wkt_nested_element(argument).ok().flatten().is_none())
    {
        validate_wkt_number_or_quoted(arguments[index])?;
        index += 1;
    }
    for expected in ["CITATION", "URI"] {
        let Some(argument) = arguments.get(index) else {
            continue;
        };
        let Some((nested_keyword, body)) = parse_wkt_nested_element(argument)? else {
            return Err(StoreError::InvalidSchema);
        };
        if nested_keyword == expected {
            let nested_arguments = split_wkt_arguments(body, 2)?;
            if nested_arguments.len() != 1 {
                return Err(StoreError::InvalidSchema);
            }
            parse_nonempty_quoted_wkt(nested_arguments[0])?;
            index += 1;
        } else if expected == "URI" {
            return Err(StoreError::InvalidSchema);
        }
    }
    if index != arguments.len() {
        return Err(StoreError::InvalidSchema);
    }
    Ok((authority, code))
}

fn parse_nonempty_quoted_wkt(value: &str) -> Result<String, StoreError> {
    let value = value.trim();
    if value.len() < 2 || !value.starts_with('"') || !value.ends_with('"') {
        return Err(StoreError::InvalidSchema);
    }
    parse_wkt_scalar(value).and_then(|value| {
        if value.is_empty() {
            Err(StoreError::InvalidSchema)
        } else {
            Ok(value)
        }
    })
}

fn validate_wkt_number_or_quoted(value: &str) -> Result<(), StoreError> {
    let value = value.trim();
    if value.starts_with('"') {
        parse_nonempty_quoted_wkt(value).map(|_| ())
    } else {
        value
            .parse::<f64>()
            .ok()
            .filter(|value| value.is_finite())
            .map(|_| ())
            .ok_or(StoreError::InvalidSchema)
    }
}

fn parse_wkt_identifier_arguments(value: &str) -> Result<(String, String), StoreError> {
    let bytes = value.as_bytes();
    let mut quoted = false;
    let mut separators = Vec::with_capacity(2);
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'"' {
            if quoted && bytes.get(index + 1) == Some(&b'"') {
                index += 2;
                continue;
            }
            quoted = !quoted;
        } else if bytes[index] == b',' && !quoted {
            separators.push(index);
            if separators.len() == 2 {
                break;
            }
        }
        index += 1;
    }
    let first = *separators.first().ok_or(StoreError::InvalidSchema)?;
    let second = separators.get(1).copied().unwrap_or(value.len());
    Ok((
        parse_wkt_scalar(&value[..first])?,
        parse_wkt_scalar(&value[first + 1..second])?,
    ))
}

fn parse_wkt_scalar(value: &str) -> Result<String, StoreError> {
    let value = value.trim();
    if let Some(inner) = value
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
    {
        if inner.contains('"') && !inner.contains("\"\"") {
            return Err(StoreError::InvalidSchema);
        }
        let decoded = inner.replace("\"\"", "\"");
        if decoded.is_empty() || decoded.chars().any(char::is_control) {
            return Err(StoreError::InvalidSchema);
        }
        Ok(decoded)
    } else if !value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
    {
        Ok(value.to_owned())
    } else {
        Err(StoreError::InvalidSchema)
    }
}

fn validate_rtree_extensions(connection: &Connection) -> Result<(), StoreError> {
    let extension_table_exists = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_list
             WHERE schema='main' AND name='gpkg_extensions' AND type='table')",
            [],
            |row| row.get::<_, bool>(0),
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    if !extension_table_exists {
        return validate_rtree_registration_completeness(connection);
    }
    let mut statement = connection
        .prepare(
            "SELECT table_name, column_name, scope FROM gpkg_extensions
             WHERE extension_name='gpkg_rtree_index'
             ORDER BY lower(table_name), lower(column_name)",
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, Option<String>>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, String>(2)?,
            ))
        })
        .map_err(|_| StoreError::InvalidSchema)?;
    for row in rows {
        let (Some(table), Some(column), scope) = row.map_err(|_| StoreError::InvalidSchema)? else {
            return Err(StoreError::InvalidSchema);
        };
        if scope != "write-only" {
            return Err(StoreError::InvalidSchema);
        }
        let (actual_table, actual_column) = connection
            .query_row(
                "SELECT table_name, column_name FROM gpkg_geometry_columns
                 WHERE lower(table_name)=lower(?1) AND lower(column_name)=lower(?2)",
                params![table, column],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
            )
            .map_err(|_| StoreError::InvalidSchema)?;
        let columns = discover_columns(connection, &actual_table)?;
        let primary_keys = columns
            .iter()
            .filter(|(_, _, _, position)| *position > 0)
            .collect::<Vec<_>>();
        if primary_keys.len() != 1 || !primary_keys[0].1.trim().eq_ignore_ascii_case("INTEGER") {
            return Err(StoreError::InvalidSchema);
        }
        validate_rtree_objects(
            connection,
            &actual_table,
            &actual_column,
            &primary_keys[0].0,
        )?;
    }
    validate_rtree_registration_completeness(connection)
}

fn discover_validated_rtree_hints(
    connection: &Connection,
    geometry_columns: &BTreeMap<String, String>,
    geometry_metadata: &BTreeMap<String, GeoPackageGeometryMetadata>,
    id_columns: &BTreeMap<String, String>,
    large: bool,
) -> Result<BTreeSet<String>, StoreError> {
    let extension_table_exists = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_list
             WHERE schema='main' AND name='gpkg_extensions' AND type='table')",
            [],
            |row| row.get::<_, bool>(0),
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    if !extension_table_exists {
        return Ok(BTreeSet::new());
    }
    let mut validated = BTreeSet::new();
    for (table, geometry_column) in geometry_columns {
        let declarations = connection
            .query_row(
                "SELECT count(*) FROM gpkg_extensions
                 WHERE extension_name='gpkg_rtree_index'
                   AND lower(table_name)=lower(?1) AND lower(column_name)=lower(?2)",
                params![table, geometry_column],
                |row| row.get::<_, i64>(0),
            )
            .map_err(|_| StoreError::InvalidSchema)?;
        if declarations != 1 {
            continue;
        }
        let metadata = *geometry_metadata
            .get(table)
            .ok_or(StoreError::InvalidSchema)?;
        let id_column = id_columns.get(table).ok_or(StoreError::InvalidSchema)?;
        let complete = if large {
            rtree_covers_every_geometry(connection, table, geometry_column)?
        } else {
            rtree_rows_are_complete(connection, table, geometry_column, id_column, metadata)?
        };
        if complete {
            validated.insert(table.clone());
        }
    }
    Ok(validated)
}

/// The large-file check: as many index rows as geometries, kept in step by the standard triggers.
fn rtree_covers_every_geometry(
    connection: &Connection,
    table: &str,
    geometry_column: &str,
) -> Result<bool, StoreError> {
    connection
        .query_row(
            &format!(
                "SELECT (SELECT count({}) FROM {}) = (SELECT count(*) FROM {})",
                quote(geometry_column),
                quote(table),
                quote(&format!("rtree_{table}_{geometry_column}_rowid"))
            ),
            [],
            |row| row.get(0),
        )
        .map_err(|_| StoreError::InvalidSchema)
}

fn rtree_rows_are_complete(
    connection: &Connection,
    table: &str,
    geometry_column: &str,
    id_column: &str,
    metadata: GeoPackageGeometryMetadata,
) -> Result<bool, StoreError> {
    let rtree = format!("rtree_{table}_{geometry_column}");
    let feature_count = connection
        .query_row(
            &format!("SELECT count(*) FROM {}", quote(table)),
            [],
            |row| row.get::<_, usize>(0),
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    let index_count = connection
        .query_row(
            &format!("SELECT count(*) FROM {}", quote(&rtree)),
            [],
            |row| row.get::<_, usize>(0),
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    if feature_count > MAX_RTREE_HINT_ROWS || index_count > MAX_RTREE_HINT_ROWS {
        return Ok(false);
    }
    let sql = format!(
        "SELECT t.{}, t.{}, r.id, r.minx, r.maxx, r.miny, r.maxy \
         FROM {} t LEFT JOIN {} r ON r.id=t.{} ORDER BY t.{}",
        quote(id_column),
        quote(geometry_column),
        quote(table),
        quote(&rtree),
        quote(id_column),
        quote(id_column)
    );
    let mut statement = connection
        .prepare(&sql)
        .map_err(|_| StoreError::InvalidSchema)?;
    let mut rows = statement.query([]).map_err(|_| StoreError::InvalidSchema)?;
    let mut total_bytes = 0_usize;
    while let Some(row) = rows.next().map_err(|_| StoreError::InvalidSchema)? {
        let identifier = row
            .get::<_, i64>(0)
            .map_err(|_| StoreError::InvalidSchema)?;
        let geometry = row.get_ref(1).map_err(|_| StoreError::InvalidSchema)?;
        total_bytes = total_bytes
            .checked_add(value_ref_bytes(geometry))
            .filter(|total| *total <= MAX_RTREE_HINT_BYTES)
            .unwrap_or(MAX_RTREE_HINT_BYTES.saturating_add(1));
        if total_bytes > MAX_RTREE_HINT_BYTES {
            return Ok(false);
        }
        let indexed = (
            row.get::<_, Option<i64>>(2)
                .map_err(|_| StoreError::InvalidSchema)?,
            row.get::<_, Option<f64>>(3)
                .map_err(|_| StoreError::InvalidSchema)?,
            row.get::<_, Option<f64>>(4)
                .map_err(|_| StoreError::InvalidSchema)?,
            row.get::<_, Option<f64>>(5)
                .map_err(|_| StoreError::InvalidSchema)?,
            row.get::<_, Option<f64>>(6)
                .map_err(|_| StoreError::InvalidSchema)?,
        );
        let envelope = if matches!(geometry, ValueRef::Null) {
            None
        } else {
            match decode(geometry, DataType::Geometry, Some(metadata)) {
                Ok(Value::Geometry(geometry)) => geometry.envelope(),
                _ => return Ok(false),
            }
        };
        if !rtree_row_encloses(identifier, envelope, indexed) {
            return Ok(false);
        }
    }
    let orphan_exists = connection
        .query_row(
            &format!(
                "SELECT EXISTS(SELECT 1 FROM {} r LEFT JOIN {} t ON t.{}=r.id \
                 WHERE t.{} IS NULL LIMIT 1)",
                quote(&rtree),
                quote(table),
                quote(id_column),
                quote(id_column)
            ),
            [],
            |row| row.get::<_, bool>(0),
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    Ok(!orphan_exists)
}

fn rtree_row_encloses(
    identifier: i64,
    envelope: Option<tastegeo_geometry::Envelope>,
    indexed: RTreeRow,
) -> bool {
    let (Some(indexed_id), Some(min_x), Some(max_x), Some(min_y), Some(max_y)) = indexed else {
        return envelope.is_none() && indexed.0.is_none();
    };
    let Some(envelope) = envelope else {
        return false;
    };
    indexed_id == identifier
        && [min_x, max_x, min_y, max_y].into_iter().all(f64::is_finite)
        && min_x <= envelope.min_x
        && max_x >= envelope.max_x
        && min_y <= envelope.min_y
        && max_y >= envelope.max_y
}

fn validate_rtree_registration_completeness(connection: &Connection) -> Result<(), StoreError> {
    let mut statement = connection
        .prepare(
            "SELECT table_name, column_name FROM gpkg_geometry_columns
             ORDER BY table_name, column_name LIMIT ?1",
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    let rows = statement
        .query_map(
            [i64::try_from(MAX_FEATURE_TYPES + 1).unwrap_or(i64::MAX)],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    for (index, row) in rows.enumerate() {
        if index == MAX_FEATURE_TYPES {
            return Err(StoreError::InvalidSchema);
        }
        let (table, column) = row.map_err(|_| StoreError::InvalidSchema)?;
        let rtree = format!("rtree_{table}_{column}");
        let object_exists = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE name=?1)",
                [&rtree],
                |row| row.get::<_, bool>(0),
            )
            .map_err(|_| StoreError::InvalidSchema)?;
        if object_exists {
            let declarations = connection
                .query_row(
                    "SELECT count(*) FROM gpkg_extensions
                     WHERE extension_name='gpkg_rtree_index'
                       AND lower(table_name)=lower(?1) AND lower(column_name)=lower(?2)",
                    params![table, column],
                    |row| row.get::<_, i64>(0),
                )
                .map_err(|_| StoreError::InvalidSchema)?;
            if declarations != 1 {
                return Err(StoreError::InvalidSchema);
            }
        }
    }
    Ok(())
}

fn validate_rtree_objects(
    connection: &Connection,
    table: &str,
    column: &str,
    identifier: &str,
) -> Result<(), StoreError> {
    let rtree = format!("rtree_{table}_{column}");
    let table_sql = connection
        .query_row(
            "SELECT sql FROM sqlite_schema WHERE type='table' AND name=?1",
            [&rtree],
            |row| row.get::<_, String>(0),
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    let expected_table =
        format!("CREATE VIRTUAL TABLE {rtree} USING rtree(id, minx, maxx, miny, maxy)");
    if normalize_schema_sql(&table_sql) != normalize_schema_sql(&expected_table) {
        return Err(StoreError::InvalidSchema);
    }
    let modern = rtree_trigger_definitions(table, column, identifier);
    if rtree_trigger_suite_matches(connection, table, &modern)? {
        return Ok(());
    }
    let user_version = connection
        .query_row("PRAGMA user_version", [], |row| row.get::<_, u32>(0))
        .map_err(|_| StoreError::InvalidSchema)?;
    if user_version <= 10_399 {
        let corrected = rtree_legacy_trigger_definitions(table, column, identifier, true);
        if rtree_trigger_suite_matches(connection, table, &corrected)? {
            return Ok(());
        }
        if user_version <= 10_200 {
            let original = rtree_legacy_trigger_definitions(table, column, identifier, false);
            if rtree_trigger_suite_matches(connection, table, &original)? {
                return Ok(());
            }
        }
    }
    Err(StoreError::InvalidSchema)
}

fn rtree_trigger_suite_matches(
    connection: &Connection,
    table: &str,
    definitions: &[(String, String)],
) -> Result<bool, StoreError> {
    for (name, expected) in definitions {
        let actual = connection
            .query_row(
                "SELECT sql FROM sqlite_schema
                 WHERE type='trigger' AND name=?1 AND tbl_name=?2",
                params![name, table],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(|_| StoreError::InvalidSchema)?;
        if actual
            .as_deref()
            .is_none_or(|actual| normalize_schema_sql(actual) != normalize_schema_sql(expected))
        {
            return Ok(false);
        }
    }
    Ok(true)
}

fn normalize_schema_sql(value: &str) -> String {
    value
        .chars()
        .filter(|character| {
            !character.is_ascii_whitespace() && !matches!(character, '"' | '\'' | '`' | '[' | ']')
        })
        .flat_map(char::to_lowercase)
        .collect()
}

fn rtree_trigger_definitions(table: &str, column: &str, id: &str) -> Vec<(String, String)> {
    let root = format!("rtree_{table}_{column}");
    vec![
        (
            format!("{root}_insert"),
            format!(
                "CREATE TRIGGER {root}_insert AFTER INSERT ON {table}
                WHEN (new.{column} NOT NULL AND NOT ST_IsEmpty(NEW.{column})) BEGIN
                INSERT OR REPLACE INTO {root} VALUES (NEW.{id}, ST_MinX(NEW.{column}),
                ST_MaxX(NEW.{column}), ST_MinY(NEW.{column}), ST_MaxY(NEW.{column})); END"
            ),
        ),
        (
            format!("{root}_update2"),
            format!(
                "CREATE TRIGGER {root}_update2 AFTER UPDATE OF {column} ON {table}
                WHEN OLD.{id}=NEW.{id} AND (NEW.{column} ISNULL OR ST_IsEmpty(NEW.{column}))
                BEGIN DELETE FROM {root} WHERE id=OLD.{id}; END"
            ),
        ),
        (
            format!("{root}_update4"),
            format!(
                "CREATE TRIGGER {root}_update4 AFTER UPDATE ON {table}
                WHEN OLD.{id}!=NEW.{id} AND (NEW.{column} ISNULL OR ST_IsEmpty(NEW.{column}))
                BEGIN DELETE FROM {root} WHERE id IN (OLD.{id},NEW.{id}); END"
            ),
        ),
        (
            format!("{root}_update5"),
            format!(
                "CREATE TRIGGER {root}_update5 AFTER UPDATE ON {table}
                WHEN OLD.{id}!=NEW.{id} AND (NEW.{column} NOTNULL AND NOT ST_IsEmpty(NEW.{column}))
                BEGIN DELETE FROM {root} WHERE id=OLD.{id};
                INSERT OR REPLACE INTO {root} VALUES (NEW.{id}, ST_MinX(NEW.{column}),
                ST_MaxX(NEW.{column}), ST_MinY(NEW.{column}), ST_MaxY(NEW.{column})); END"
            ),
        ),
        (
            format!("{root}_update6"),
            format!(
                "CREATE TRIGGER {root}_update6 AFTER UPDATE OF {column} ON {table}
                WHEN OLD.{id}=NEW.{id} AND (NEW.{column} NOTNULL AND NOT ST_IsEmpty(NEW.{column}))
                AND (OLD.{column} NOTNULL AND NOT ST_IsEmpty(OLD.{column})) BEGIN
                UPDATE {root} SET minx=ST_MinX(NEW.{column}), maxx=ST_MaxX(NEW.{column}),
                miny=ST_MinY(NEW.{column}), maxy=ST_MaxY(NEW.{column}) WHERE id=NEW.{id}; END"
            ),
        ),
        (
            format!("{root}_update7"),
            format!(
                "CREATE TRIGGER {root}_update7 AFTER UPDATE OF {column} ON {table}
                WHEN OLD.{id}=NEW.{id} AND (NEW.{column} NOTNULL AND NOT ST_IsEmpty(NEW.{column}))
                AND (OLD.{column} ISNULL OR ST_IsEmpty(OLD.{column})) BEGIN
                INSERT INTO {root} VALUES (NEW.{id}, ST_MinX(NEW.{column}), ST_MaxX(NEW.{column}),
                ST_MinY(NEW.{column}), ST_MaxY(NEW.{column})); END"
            ),
        ),
        (
            format!("{root}_delete"),
            format!(
                "CREATE TRIGGER {root}_delete AFTER DELETE ON {table}
                WHEN old.{column} NOT NULL BEGIN DELETE FROM {root} WHERE id=OLD.{id}; END"
            ),
        ),
    ]
}

fn rtree_legacy_trigger_definitions(
    table: &str,
    column: &str,
    id: &str,
    corrected_update3: bool,
) -> Vec<(String, String)> {
    let root = format!("rtree_{table}_{column}");
    let mut definitions = rtree_trigger_definitions(table, column, id);
    definitions.retain(|(name, _)| {
        !name.ends_with("_update5") && !name.ends_with("_update6") && !name.ends_with("_update7")
    });
    definitions.push((
        format!("{root}_update1"),
        format!(
            "CREATE TRIGGER {root}_update1 AFTER UPDATE OF {column} ON {table}
            WHEN OLD.{id}=NEW.{id} AND (NEW.{column} NOTNULL AND NOT ST_IsEmpty(NEW.{column}))
            BEGIN INSERT OR REPLACE INTO {root} VALUES (NEW.{id}, ST_MinX(NEW.{column}),
            ST_MaxX(NEW.{column}), ST_MinY(NEW.{column}), ST_MaxY(NEW.{column})); END"
        ),
    ));
    definitions.push((
        format!("{root}_update3"),
        format!(
            "CREATE TRIGGER {root}_update3 AFTER UPDATE {} ON {table}
            WHEN OLD.{id}!=NEW.{id} AND (NEW.{column} NOTNULL AND NOT ST_IsEmpty(NEW.{column}))
            BEGIN DELETE FROM {root} WHERE id=OLD.{id};
            INSERT OR REPLACE INTO {root} VALUES (NEW.{id}, ST_MinX(NEW.{column}),
            ST_MaxX(NEW.{column}), ST_MinY(NEW.{column}), ST_MaxY(NEW.{column})); END",
            if corrected_update3 {
                String::new()
            } else {
                format!("OF {column}")
            }
        ),
    ));
    definitions
}

fn validate_schema_extension(connection: &Connection) -> Result<(), StoreError> {
    let data_columns = schema_table_exists(connection, "gpkg_data_columns")?;
    let constraints = schema_table_exists(connection, "gpkg_data_column_constraints")?;
    let extension_table = schema_table_exists(connection, "gpkg_extensions")?;
    let extension_rows = if extension_table {
        connection
            .query_row(
                "SELECT count(*) FROM gpkg_extensions WHERE extension_name='gpkg_schema'",
                [],
                |row| row.get::<_, i64>(0),
            )
            .map_err(|_| StoreError::InvalidSchema)?
    } else {
        0
    };
    if !data_columns && !constraints && extension_rows == 0 {
        return Ok(());
    }
    let user_version = connection
        .query_row("PRAGMA user_version", [], |row| row.get::<_, u32>(0))
        .map_err(|_| StoreError::InvalidSchema)?;
    validate_schema_declarations(
        connection,
        user_version,
        extension_rows,
        data_columns,
        constraints,
    )?;
    if data_columns {
        validate_data_columns_table(connection)?;
    }
    if constraints {
        validate_data_constraints_table(connection, user_version)?;
    }
    if data_columns {
        validate_data_columns_rows(connection, extension_table, constraints)?;
    }
    if constraints {
        validate_data_constraint_rows(connection)?;
    }
    Ok(())
}

fn schema_table_exists(connection: &Connection, table: &str) -> Result<bool, StoreError> {
    let object = connection
        .query_row(
            "SELECT type FROM pragma_table_list WHERE schema='main' AND name=?1",
            [table],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|_| StoreError::InvalidSchema)?;
    match object.as_deref() {
        None => Ok(false),
        Some("table") => Ok(true),
        Some(_) => Err(StoreError::InvalidSchema),
    }
}

fn validate_schema_declarations(
    connection: &Connection,
    user_version: u32,
    extension_rows: i64,
    data_columns: bool,
    constraints: bool,
) -> Result<(), StoreError> {
    if user_version >= 10_201 {
        if extension_rows != 2 || !data_columns || !constraints {
            return Err(StoreError::InvalidSchema);
        }
    } else if extension_rows > 2 || (extension_rows > 0 && !data_columns && !constraints) {
        return Err(StoreError::InvalidSchema);
    }
    if extension_rows == 0 {
        return Ok(());
    }
    let mut statement = connection
        .prepare(
            "SELECT table_name, column_name, scope FROM gpkg_extensions
             WHERE extension_name='gpkg_schema' ORDER BY table_name",
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, Option<String>>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, String>(2)?,
            ))
        })
        .map_err(|_| StoreError::InvalidSchema)?;
    let mut seen_columns = false;
    let mut seen_constraints = false;
    for row in rows {
        let (Some(table), column, scope) = row.map_err(|_| StoreError::InvalidSchema)? else {
            return Err(StoreError::InvalidSchema);
        };
        if column.is_some() || scope != "read-write" {
            return Err(StoreError::InvalidSchema);
        }
        match table.as_str() {
            "gpkg_data_columns" if data_columns && !seen_columns => seen_columns = true,
            "gpkg_data_column_constraints" if constraints && !seen_constraints => {
                seen_constraints = true;
            }
            _ => return Err(StoreError::InvalidSchema),
        }
    }
    if user_version >= 10_201 && (!seen_columns || !seen_constraints) {
        Err(StoreError::InvalidSchema)
    } else {
        Ok(())
    }
}

fn validate_data_columns_table(connection: &Connection) -> Result<(), StoreError> {
    validate_core_columns(connection, "gpkg_data_columns", DATA_COLUMNS_COLUMNS)?;
    require_unique_columns(connection, "gpkg_data_columns", &["table_name", "name"])
}

fn validate_data_constraints_table(
    connection: &Connection,
    user_version: u32,
) -> Result<(), StoreError> {
    if validate_core_columns(
        connection,
        "gpkg_data_column_constraints",
        DATA_CONSTRAINT_COLUMNS,
    )
    .is_err()
    {
        if user_version >= 10_100 {
            return Err(StoreError::InvalidSchema);
        }
        validate_core_columns(
            connection,
            "gpkg_data_column_constraints",
            LEGACY_DATA_CONSTRAINT_COLUMNS,
        )?;
    }
    require_unique_columns(
        connection,
        "gpkg_data_column_constraints",
        &["constraint_name", "constraint_type", "value"],
    )
}

fn validate_data_columns_rows(
    connection: &Connection,
    extension_table_exists: bool,
    constraints_exist: bool,
) -> Result<(), StoreError> {
    let mut statement = connection
        .prepare(
            "SELECT table_name, column_name, name, title, description, mime_type, constraint_name
             FROM gpkg_data_columns ORDER BY table_name, column_name",
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, Option<String>>(5)?,
                row.get::<_, Option<String>>(6)?,
            ))
        })
        .map_err(|_| StoreError::InvalidSchema)?;
    for (index, row) in rows.enumerate() {
        if index == MAX_SCHEMA_ROWS {
            return Err(StoreError::InvalidSchema);
        }
        let (table, column, name, title, description, mime_type, constraint_name) =
            row.map_err(|_| StoreError::InvalidSchema)?;
        if !bounded_metadata_text(&table)
            || !bounded_metadata_text(&column)
            || [
                name.as_deref(),
                title.as_deref(),
                description.as_deref(),
                mime_type.as_deref(),
            ]
            .into_iter()
            .flatten()
            .any(|value| !bounded_schema_text(value))
        {
            return Err(StoreError::InvalidSchema);
        }
        let mut registered = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM gpkg_contents WHERE table_name=?1)",
                [&table],
                |row| row.get::<_, bool>(0),
            )
            .map_err(|_| StoreError::InvalidSchema)?;
        if !registered && extension_table_exists {
            registered = connection
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM gpkg_extensions WHERE table_name=?1)",
                    [&table],
                    |row| row.get::<_, bool>(0),
                )
                .map_err(|_| StoreError::InvalidSchema)?;
        }
        let declared_type = connection
            .query_row(
                "SELECT type FROM pragma_table_info(?1) WHERE name=?2",
                params![table, column],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(|_| StoreError::InvalidSchema)?;
        let Some(declared_type) = declared_type else {
            return Err(StoreError::InvalidSchema);
        };
        if !registered {
            return Err(StoreError::InvalidSchema);
        }
        if let Some(mime_type) = mime_type
            && (sqlite_type(&declared_type)?.0 != DataType::Binary || !valid_mime_type(&mime_type))
        {
            return Err(StoreError::InvalidSchema);
        }
        if let Some(constraint_name) = constraint_name {
            validate_data_column_constraint_reference(
                connection,
                constraints_exist,
                &constraint_name,
            )?;
        }
    }
    Ok(())
}

fn validate_data_column_constraint_reference(
    connection: &Connection,
    constraints_exist: bool,
    constraint_name: &str,
) -> Result<(), StoreError> {
    if !constraints_exist || !lowercase_schema_name(constraint_name) {
        return Err(StoreError::InvalidSchema);
    }
    let exists = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM gpkg_data_column_constraints
             WHERE constraint_name=?1)",
            [constraint_name],
            |row| row.get::<_, bool>(0),
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    if exists {
        Ok(())
    } else {
        Err(StoreError::InvalidSchema)
    }
}

fn bounded_schema_text(value: &str) -> bool {
    value.len() <= MAX_SCHEMA_TEXT_BYTES && !value.chars().any(char::is_control)
}

fn lowercase_schema_name(value: &str) -> bool {
    bounded_metadata_text(value) && value == value.to_lowercase()
}

fn validate_data_constraint_rows(connection: &Connection) -> Result<(), StoreError> {
    let inclusive_columns = if connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('gpkg_data_column_constraints')
             WHERE name='min_is_inclusive')",
            [],
            |row| row.get::<_, bool>(0),
        )
        .map_err(|_| StoreError::InvalidSchema)?
    {
        ("min_is_inclusive", "max_is_inclusive")
    } else {
        ("minIsInclusive", "maxIsInclusive")
    };
    let sql = format!(
        "SELECT constraint_name, constraint_type, value, min, {}, max, {}, description
         FROM gpkg_data_column_constraints ORDER BY constraint_name, constraint_type, value",
        inclusive_columns.0, inclusive_columns.1
    );
    let mut statement = connection
        .prepare(&sql)
        .map_err(|_| StoreError::InvalidSchema)?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, SqlValue>(2)?,
                row.get::<_, SqlValue>(3)?,
                row.get::<_, SqlValue>(4)?,
                row.get::<_, SqlValue>(5)?,
                row.get::<_, SqlValue>(6)?,
                row.get::<_, Option<String>>(7)?,
            ))
        })
        .map_err(|_| StoreError::InvalidSchema)?;
    for (index, row) in rows.enumerate() {
        if index == MAX_SCHEMA_ROWS {
            return Err(StoreError::InvalidSchema);
        }
        let (name, kind, value, min, min_inclusive, max, max_inclusive, description) =
            row.map_err(|_| StoreError::InvalidSchema)?;
        if !lowercase_schema_name(&name)
            || description
                .as_deref()
                .is_some_and(|value| !bounded_schema_text(value))
        {
            return Err(StoreError::InvalidSchema);
        }
        match kind.as_str() {
            "range" => validate_range_constraint(
                connection,
                &name,
                &value,
                &min,
                &min_inclusive,
                &max,
                &max_inclusive,
            )?,
            "enum" => validate_text_constraint(&value, &min, &min_inclusive, &max, &max_inclusive)?,
            "glob" => {
                validate_text_constraint(&value, &min, &min_inclusive, &max, &max_inclusive)?;
                require_single_constraint_name(connection, &name)?;
            }
            _ => return Err(StoreError::InvalidSchema),
        }
    }
    Ok(())
}

fn validate_range_constraint(
    connection: &Connection,
    name: &str,
    value: &SqlValue,
    min: &SqlValue,
    min_inclusive: &SqlValue,
    max: &SqlValue,
    max_inclusive: &SqlValue,
) -> Result<(), StoreError> {
    let ordered = sqlite_numeric_less(connection, min, max)?;
    if !matches!(value, SqlValue::Null)
        || !ordered
        || !boolean_value(min_inclusive)
        || !boolean_value(max_inclusive)
    {
        return Err(StoreError::InvalidSchema);
    }
    require_single_constraint_name(connection, name)
}

fn validate_text_constraint(
    value: &SqlValue,
    min: &SqlValue,
    min_inclusive: &SqlValue,
    max: &SqlValue,
    max_inclusive: &SqlValue,
) -> Result<(), StoreError> {
    if !matches!(value, SqlValue::Text(value) if bounded_schema_text(value))
        || ![min, min_inclusive, max, max_inclusive]
            .iter()
            .all(|value| matches!(value, SqlValue::Null))
    {
        return Err(StoreError::InvalidSchema);
    }
    Ok(())
}

fn sqlite_numeric_less(
    connection: &Connection,
    left: &SqlValue,
    right: &SqlValue,
) -> Result<bool, StoreError> {
    if !finite_numeric(left) || !finite_numeric(right) {
        return Ok(false);
    }
    connection
        .query_row("SELECT ?1 < ?2", params![left, right], |row| {
            row.get::<_, bool>(0)
        })
        .map_err(|_| StoreError::InvalidSchema)
}

fn finite_numeric(value: &SqlValue) -> bool {
    matches!(value, SqlValue::Integer(_))
        || matches!(value, SqlValue::Real(value) if value.is_finite())
}

fn boolean_value(value: &SqlValue) -> bool {
    matches!(value, SqlValue::Integer(0 | 1))
}

fn require_single_constraint_name(connection: &Connection, name: &str) -> Result<(), StoreError> {
    let count = connection
        .query_row(
            "SELECT count(*) FROM gpkg_data_column_constraints WHERE constraint_name=?1",
            [name],
            |row| row.get::<_, i64>(0),
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    if count == 1 {
        Ok(())
    } else {
        Err(StoreError::InvalidSchema)
    }
}

fn validate_metadata_extension(connection: &Connection) -> Result<(), StoreError> {
    let metadata = schema_table_exists(connection, "gpkg_metadata")?;
    let references = schema_table_exists(connection, "gpkg_metadata_reference")?;
    let extensions = schema_table_exists(connection, "gpkg_extensions")?;
    let extension_rows = if extensions {
        connection
            .query_row(
                "SELECT count(*) FROM gpkg_extensions WHERE extension_name='gpkg_metadata'",
                [],
                |row| row.get::<_, i64>(0),
            )
            .map_err(|_| StoreError::InvalidSchema)?
    } else {
        0
    };
    if !metadata && !references && extension_rows == 0 {
        return Ok(());
    }
    if !metadata || !references {
        return Err(StoreError::InvalidSchema);
    }
    let user_version = connection
        .query_row("PRAGMA user_version", [], |row| row.get::<_, u32>(0))
        .map_err(|_| StoreError::InvalidSchema)?;
    validate_metadata_declarations(connection, user_version, extension_rows)?;
    validate_metadata_table_definition(connection)?;
    validate_metadata_reference_definition(connection)?;
    validate_metadata_rows(connection)?;
    validate_metadata_reference_rows(connection)
}

fn validate_metadata_declarations(
    connection: &Connection,
    user_version: u32,
    extension_rows: i64,
) -> Result<(), StoreError> {
    if (user_version >= 10_201 && extension_rows != 2) || extension_rows > 2 {
        return Err(StoreError::InvalidSchema);
    }
    if extension_rows == 0 {
        return Ok(());
    }
    let mut statement = connection
        .prepare(
            "SELECT table_name, column_name, scope FROM gpkg_extensions
             WHERE extension_name='gpkg_metadata' ORDER BY table_name",
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, Option<String>>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, String>(2)?,
            ))
        })
        .map_err(|_| StoreError::InvalidSchema)?;
    let mut seen_metadata = false;
    let mut seen_reference = false;
    for row in rows {
        let (Some(table), column, scope) = row.map_err(|_| StoreError::InvalidSchema)? else {
            return Err(StoreError::InvalidSchema);
        };
        if column.is_some() || scope != "read-write" {
            return Err(StoreError::InvalidSchema);
        }
        match table.as_str() {
            "gpkg_metadata" if !seen_metadata => seen_metadata = true,
            "gpkg_metadata_reference" if !seen_reference => seen_reference = true,
            _ => return Err(StoreError::InvalidSchema),
        }
    }
    if user_version >= 10_201 && (!seen_metadata || !seen_reference) {
        Err(StoreError::InvalidSchema)
    } else {
        Ok(())
    }
}

fn validate_metadata_table_definition(connection: &Connection) -> Result<(), StoreError> {
    validate_core_columns(connection, "gpkg_metadata", METADATA_COLUMNS)?;
    let sql = connection
        .query_row(
            "SELECT sql FROM sqlite_schema WHERE type='table' AND name='gpkg_metadata'",
            [],
            |row| row.get::<_, String>(0),
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    if normalize_schema_sql(&sql).contains("idintegerprimarykeyautoincrement") {
        Ok(())
    } else {
        Err(StoreError::InvalidSchema)
    }
}

fn validate_metadata_reference_definition(connection: &Connection) -> Result<(), StoreError> {
    validate_core_columns(
        connection,
        "gpkg_metadata_reference",
        METADATA_REFERENCE_COLUMNS,
    )?;
    require_foreign_key(
        connection,
        "gpkg_metadata_reference",
        "md_file_id",
        "gpkg_metadata",
        "id",
    )?;
    require_foreign_key(
        connection,
        "gpkg_metadata_reference",
        "md_parent_id",
        "gpkg_metadata",
        "id",
    )
}

fn validate_metadata_rows(connection: &Connection) -> Result<(), StoreError> {
    let mut statement = connection
        .prepare(
            "SELECT id, md_scope, md_standard_uri, mime_type,
                    typeof(metadata), length(CAST(metadata AS BLOB)), metadata
             FROM gpkg_metadata ORDER BY id",
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    let rows = statement
        .query_map([], |row| {
            let mime_type = row.get::<_, String>(3)?;
            let payload_valid = match row.get_ref(6)? {
                ValueRef::Text(payload) => valid_metadata_payload(&mime_type, payload),
                _ => false,
            };
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                mime_type,
                row.get::<_, String>(4)?,
                row.get::<_, i64>(5)?,
                payload_valid,
            ))
        })
        .map_err(|_| StoreError::InvalidSchema)?;
    for (index, row) in rows.enumerate() {
        if index == MAX_METADATA_ROWS {
            return Err(StoreError::InvalidSchema);
        }
        let (_, scope, standard_uri, mime_type, metadata_type, metadata_bytes, payload_valid) =
            row.map_err(|_| StoreError::InvalidSchema)?;
        let oversized =
            usize::try_from(metadata_bytes).map_or(true, |bytes| bytes > MAX_METADATA_BYTES);
        if !valid_metadata_scope(&scope)
            || !valid_metadata_uri(&standard_uri)
            || !valid_mime_type(&mime_type)
            || metadata_type != "text"
            || metadata_bytes < 0
            || oversized
            || !payload_valid
        {
            return Err(StoreError::InvalidSchema);
        }
    }
    Ok(())
}

fn valid_metadata_scope(value: &str) -> bool {
    matches!(
        value,
        "undefined"
            | "fieldSession"
            | "collectionSession"
            | "series"
            | "dataset"
            | "featureType"
            | "feature"
            | "attributeType"
            | "attribute"
            | "tile"
            | "model"
            | "catalog"
            | "schema"
            | "taxonomy"
            | "software"
            | "service"
            | "collectionHardware"
            | "nonGeographicDataset"
            | "dimensionGroup"
            | "style"
    )
}

fn valid_metadata_uri(value: &str) -> bool {
    value.len() <= MAX_SCHEMA_TEXT_BYTES
        && !value.chars().any(char::is_control)
        && value.split_once(':').is_some_and(|(scheme, rest)| {
            !rest.is_empty()
                && scheme
                    .bytes()
                    .next()
                    .is_some_and(|byte| byte.is_ascii_alphabetic())
                && scheme
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'-' | b'.'))
        })
}

fn valid_mime_type(value: &str) -> bool {
    if value.is_empty() || value.len() > 256 || value.chars().any(char::is_control) {
        return false;
    }
    let mut parts = value.split(';');
    let Some(media_type) = parts.next() else {
        return false;
    };
    let Some((kind, subtype)) = media_type.trim().split_once('/') else {
        return false;
    };
    !kind.is_empty()
        && !subtype.is_empty()
        && kind.bytes().all(mime_token_byte)
        && subtype.bytes().all(mime_token_byte)
        && parts.all(valid_mime_parameter)
}

fn valid_metadata_payload(mime_type: &str, payload: &[u8]) -> bool {
    let media_type = mime_type
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    let Some((_, subtype)) = media_type.split_once('/') else {
        return false;
    };
    if subtype == "json" || subtype.ends_with("+json") {
        valid_json_metadata(payload)
    } else if subtype == "xml" || subtype.ends_with("+xml") {
        valid_xml_metadata(payload)
    } else {
        true
    }
}

fn valid_json_metadata(payload: &[u8]) -> bool {
    if !valid_json_shape_limits(payload) {
        return false;
    }
    let mut deserializer = serde_json::Deserializer::from_slice(payload);
    IgnoredAny::deserialize(&mut deserializer).is_ok() && deserializer.end().is_ok()
}

fn valid_json_shape_limits(payload: &[u8]) -> bool {
    let mut depth = 0_usize;
    let mut tokens = 0_usize;
    let mut in_string = false;
    let mut escaped = false;
    for byte in payload {
        if in_string {
            if escaped {
                escaped = false;
            } else if *byte == b'\\' {
                escaped = true;
            } else if *byte == b'"' {
                in_string = false;
            }
            continue;
        }
        match *byte {
            b'"' => in_string = true,
            b'{' | b'[' => {
                depth = depth.saturating_add(1);
                tokens = tokens.saturating_add(1);
                if depth > MAX_METADATA_JSON_DEPTH {
                    return false;
                }
            }
            b'}' | b']' => {
                let Some(next_depth) = depth.checked_sub(1) else {
                    return false;
                };
                depth = next_depth;
            }
            b',' | b':' => {
                tokens = tokens.saturating_add(1);
            }
            _ => {}
        }
        if tokens > MAX_METADATA_JSON_TOKENS {
            return false;
        }
    }
    !in_string && !escaped && depth == 0
}

fn valid_xml_metadata(payload: &[u8]) -> bool {
    if payload.is_empty() {
        return false;
    }
    let mut reader = Reader::from_reader(payload);
    reader.config_mut().trim_text(false);
    let mut depth = 0_usize;
    let mut nodes = 0_usize;
    let mut root_seen = false;
    let mut root_closed = false;
    let mut declaration_seen = false;
    let mut xml_version = XmlVersion::Implicit1_0;
    loop {
        let Ok(event) = reader.read_event() else {
            return false;
        };
        match event {
            Event::Start(element) => {
                if !valid_metadata_xml_element(&reader, &element, xml_version)
                    || !start_metadata_xml_node(&mut depth, &mut nodes, &mut root_seen, root_closed)
                {
                    return false;
                }
            }
            Event::Empty(element) => {
                if !valid_metadata_xml_element(&reader, &element, xml_version)
                    || !empty_metadata_xml_node(depth, &mut nodes, &mut root_seen, &mut root_closed)
                {
                    return false;
                }
            }
            Event::End(_) => {
                let Some(next_depth) = depth.checked_sub(1) else {
                    return false;
                };
                depth = next_depth;
                if depth == 0 {
                    root_closed = true;
                }
            }
            Event::Text(text) => {
                let Ok(value) = text.decode() else {
                    return false;
                };
                if depth == 0 && !value.trim().is_empty() {
                    return false;
                }
            }
            Event::CData(text) => {
                if depth == 0 || text.decode().is_err() {
                    return false;
                }
            }
            Event::GeneralRef(reference) => {
                if depth == 0 || !valid_metadata_xml_reference(reference.as_ref(), xml_version) {
                    return false;
                }
            }
            Event::Decl(declaration) if !declaration_seen && !root_seen && depth == 0 => {
                let Ok(version) = declaration.xml_version() else {
                    return false;
                };
                if !valid_metadata_xml_encoding(&declaration) {
                    return false;
                }
                xml_version = version;
                declaration_seen = true;
            }
            Event::Comment(_) | Event::PI(_) => {}
            Event::DocType(_) | Event::Decl(_) => return false,
            Event::Eof => return root_seen && root_closed && depth == 0,
        }
    }
}

fn valid_metadata_xml_element(
    reader: &Reader<&[u8]>,
    element: &quick_xml::events::BytesStart<'_>,
    xml_version: XmlVersion,
) -> bool {
    let mut count = 0_usize;
    for attribute in element.attributes().with_checks(true) {
        count = count.saturating_add(1);
        let Ok(attribute) = attribute else {
            return false;
        };
        if count > MAX_METADATA_XML_ATTRIBUTES
            || attribute
                .decoded_and_normalized_value(xml_version, reader.decoder())
                .is_err()
        {
            return false;
        }
    }
    true
}

fn start_metadata_xml_node(
    depth: &mut usize,
    nodes: &mut usize,
    root_seen: &mut bool,
    root_closed: bool,
) -> bool {
    if root_closed || (*depth == 0 && *root_seen) {
        return false;
    }
    if *depth == 0 {
        *root_seen = true;
    }
    *nodes = nodes.saturating_add(1);
    *depth = depth.saturating_add(1);
    *nodes <= MAX_METADATA_XML_NODES && *depth <= MAX_METADATA_XML_DEPTH
}

fn empty_metadata_xml_node(
    depth: usize,
    nodes: &mut usize,
    root_seen: &mut bool,
    root_closed: &mut bool,
) -> bool {
    if *root_closed || (depth == 0 && *root_seen) {
        return false;
    }
    *nodes = nodes.saturating_add(1);
    if depth == 0 {
        *root_seen = true;
        *root_closed = true;
    }
    *nodes <= MAX_METADATA_XML_NODES && depth < MAX_METADATA_XML_DEPTH
}

fn valid_metadata_xml_encoding(declaration: &quick_xml::events::BytesDecl<'_>) -> bool {
    match declaration.encoding() {
        None => true,
        Some(Ok(encoding)) => {
            encoding.eq_ignore_ascii_case(b"utf-8") || encoding.eq_ignore_ascii_case(b"utf8")
        }
        Some(Err(_)) => false,
    }
}

fn valid_metadata_xml_reference(reference: &[u8], xml_version: XmlVersion) -> bool {
    if matches!(reference, b"amp" | b"lt" | b"gt" | b"apos" | b"quot") {
        return true;
    }
    let Some(numeric) = reference.strip_prefix(b"#") else {
        return false;
    };
    let parsed = numeric.strip_prefix(b"x").map_or_else(
        || std::str::from_utf8(numeric).ok()?.parse::<u32>().ok(),
        |hex| u32::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok(),
    );
    parsed
        .and_then(char::from_u32)
        .is_some_and(|character| valid_xml_char(character, xml_version))
}

fn valid_xml_char(character: char, xml_version: XmlVersion) -> bool {
    let common = ('\u{E000}'..='\u{FFFD}').contains(&character)
        || ('\u{10000}'..='\u{10FFFF}').contains(&character);
    if xml_version == XmlVersion::Explicit1_1 {
        ('\u{1}'..='\u{D7FF}').contains(&character) || common
    } else {
        matches!(character, '\u{9}' | '\u{A}' | '\u{D}')
            || ('\u{20}'..='\u{D7FF}').contains(&character)
            || common
    }
}

fn valid_mime_parameter(value: &str) -> bool {
    let value = value.trim();
    let Some((name, value)) = value.split_once('=') else {
        return false;
    };
    let name = name.trim();
    let value = value.trim();
    !name.is_empty()
        && !value.is_empty()
        && name.bytes().all(mime_token_byte)
        && (value.bytes().all(mime_token_byte) || valid_quoted_mime_value(value))
}

fn valid_quoted_mime_value(value: &str) -> bool {
    let Some(inner) = value
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
    else {
        return false;
    };
    let mut escaped = false;
    for byte in inner.bytes() {
        if escaped {
            if !(0x20..=0x7e).contains(&byte) {
                return false;
            }
            escaped = false;
        } else if byte == b'\\' {
            escaped = true;
        } else if byte == b'"' || !(0x20..=0x7e).contains(&byte) {
            return false;
        }
    }
    !escaped
}

fn mime_token_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric()
        || matches!(
            byte,
            b'!' | b'#'
                | b'$'
                | b'%'
                | b'&'
                | b'\''
                | b'*'
                | b'+'
                | b'-'
                | b'.'
                | b'^'
                | b'_'
                | b'`'
                | b'|'
                | b'~'
        )
}

fn validate_metadata_reference_rows(connection: &Connection) -> Result<(), StoreError> {
    let mut statement = connection
        .prepare(
            "SELECT reference_scope, table_name, column_name, row_id_value,
                    timestamp, md_file_id, md_parent_id
             FROM gpkg_metadata_reference
             ORDER BY timestamp, md_file_id, reference_scope, table_name, column_name, row_id_value",
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<i64>>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, i64>(5)?,
                row.get::<_, Option<i64>>(6)?,
            ))
        })
        .map_err(|_| StoreError::InvalidSchema)?;
    let mut hierarchy = BTreeMap::<i64, BTreeSet<i64>>::new();
    for (index, row) in rows.enumerate() {
        if index == MAX_METADATA_ROWS {
            return Err(StoreError::InvalidSchema);
        }
        let (scope, table, column, row_id, timestamp, file_id, parent_id) =
            row.map_err(|_| StoreError::InvalidSchema)?;
        validate_metadata_reference_target(
            connection,
            &scope,
            table.as_deref(),
            column.as_deref(),
            row_id,
        )?;
        let parent_valid = match parent_id {
            None => true,
            Some(parent) => parent != file_id && metadata_id_exists(connection, parent)?,
        };
        if !is_valid_geopackage_datetime(&timestamp)
            || !metadata_id_exists(connection, file_id)?
            || !parent_valid
        {
            return Err(StoreError::InvalidSchema);
        }
        hierarchy.entry(file_id).or_default();
        if let Some(parent_id) = parent_id {
            hierarchy.entry(file_id).or_default().insert(parent_id);
            hierarchy.entry(parent_id).or_default();
        }
    }
    validate_metadata_hierarchy(&hierarchy)
}

fn validate_metadata_hierarchy(hierarchy: &BTreeMap<i64, BTreeSet<i64>>) -> Result<(), StoreError> {
    let mut incoming = hierarchy
        .keys()
        .copied()
        .map(|id| (id, 0_usize))
        .collect::<BTreeMap<_, _>>();
    for parents in hierarchy.values() {
        for parent in parents {
            let degree = incoming.get_mut(parent).ok_or(StoreError::InvalidSchema)?;
            *degree = degree.checked_add(1).ok_or(StoreError::InvalidSchema)?;
        }
    }
    let mut ready = incoming
        .iter()
        .filter_map(|(id, degree)| (*degree == 0).then_some(*id))
        .collect::<BTreeSet<_>>();
    let mut visited = 0_usize;
    while let Some(id) = ready.pop_first() {
        visited = visited.checked_add(1).ok_or(StoreError::InvalidSchema)?;
        let parents = hierarchy.get(&id).ok_or(StoreError::InvalidSchema)?;
        for parent in parents {
            let degree = incoming.get_mut(parent).ok_or(StoreError::InvalidSchema)?;
            *degree = degree.checked_sub(1).ok_or(StoreError::InvalidSchema)?;
            if *degree == 0 {
                ready.insert(*parent);
            }
        }
    }
    if visited == hierarchy.len() {
        Ok(())
    } else {
        Err(StoreError::InvalidSchema)
    }
}

fn validate_metadata_reference_target(
    connection: &Connection,
    scope: &str,
    table: Option<&str>,
    column: Option<&str>,
    row_id: Option<i64>,
) -> Result<(), StoreError> {
    let (requires_table, requires_column, requires_row) = match scope {
        "geopackage" => (false, false, false),
        "table" => (true, false, false),
        "column" => (true, true, false),
        "row" => (true, false, true),
        "row/col" => (true, true, true),
        _ => return Err(StoreError::InvalidSchema),
    };
    if table.is_some() != requires_table
        || column.is_some() != requires_column
        || row_id.is_some() != requires_row
    {
        return Err(StoreError::InvalidSchema);
    }
    let Some(table) = table else {
        return Ok(());
    };
    let registered = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM gpkg_contents WHERE table_name=?1)",
            [table],
            |row| row.get::<_, bool>(0),
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    if !registered {
        return Err(StoreError::InvalidSchema);
    }
    if let Some(column) = column {
        let exists = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_info(?1) WHERE name=?2)",
                params![table, column],
                |row| row.get::<_, bool>(0),
            )
            .map_err(|_| StoreError::InvalidSchema)?;
        if !exists {
            return Err(StoreError::InvalidSchema);
        }
    }
    if let Some(row_id) = row_id {
        let exists = connection
            .query_row(
                &format!(
                    "SELECT EXISTS(SELECT 1 FROM {} WHERE rowid=?1)",
                    quote(table)
                ),
                [row_id],
                |row| row.get::<_, bool>(0),
            )
            .map_err(|_| StoreError::InvalidSchema)?;
        if !exists {
            return Err(StoreError::InvalidSchema);
        }
    }
    Ok(())
}

fn metadata_id_exists(connection: &Connection, id: i64) -> Result<bool, StoreError> {
    connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM gpkg_metadata WHERE id=?1)",
            [id],
            |row| row.get::<_, bool>(0),
        )
        .map_err(|_| StoreError::InvalidSchema)
}

fn validate_feature_metadata_references(connection: &Connection) -> Result<(), StoreError> {
    let non_lowercase_features: bool = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM gpkg_contents
             WHERE lower(data_type)='features' AND data_type!='features' LIMIT 1)",
            [],
            |row| row.get(0),
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    let missing_geometry: bool = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM gpkg_contents c WHERE c.data_type='features' \
             AND NOT EXISTS(SELECT 1 FROM gpkg_geometry_columns g WHERE g.table_name=c.table_name) LIMIT 1)",
            [],
            |row| row.get(0),
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    let orphan_geometry: bool = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM gpkg_geometry_columns g \
             WHERE NOT EXISTS(SELECT 1 FROM gpkg_contents c WHERE c.table_name=g.table_name \
             AND c.data_type='features') LIMIT 1)",
            [],
            |row| row.get(0),
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    if non_lowercase_features || missing_geometry || orphan_geometry {
        Err(StoreError::InvalidSchema)
    } else {
        Ok(())
    }
}

fn build_descriptors(
    column_metadata: Vec<ColumnMetadata>,
    geometry: Option<(&str, &str)>,
) -> Result<
    (
        Vec<AttributeDescriptor>,
        BTreeMap<String, GeoPackageValueConstraint>,
    ),
    StoreError,
> {
    let mut descriptors = Vec::with_capacity(column_metadata.len());
    let mut constraints = BTreeMap::new();
    for (name, declared, nullable, _) in column_metadata {
        portable_identifier(&name)?;
        let (data_type, constraint) = if geometry.is_some_and(|(column, _)| name == column) {
            let (_, geometry_type) = geometry.ok_or(StoreError::InvalidSchema)?;
            if declared.trim() != geometry_type {
                return Err(StoreError::InvalidSchema);
            }
            (DataType::Geometry, GeoPackageValueConstraint::None)
        } else {
            sqlite_type(&declared)?
        };
        constraints.insert(name.clone(), constraint);
        descriptors.push(AttributeDescriptor {
            name,
            data_type,
            nullable,
            write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
        });
    }
    Ok((descriptors, constraints))
}

// SQLite allows AUTOINCREMENT only for its single INTEGER rowid primary key.
// Inspect real tokens, not substrings in quoted names, literals or comments.
fn has_auto_increment_key(connection: &Connection, table: &str) -> Result<bool, StoreError> {
    let sql = connection
        .query_row(
            "SELECT sql FROM sqlite_schema WHERE type='table' AND name=?1",
            [table],
            |row| row.get::<_, String>(0),
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    let bytes = sql.as_bytes();
    let mut i = 0;
    let mut depth = 0_u32;
    while i < bytes.len() {
        if bytes[i..].starts_with(b"--") {
            i += 2;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
        } else if bytes[i..].starts_with(b"/*") {
            i += 2;
            while i + 1 < bytes.len() && !bytes[i..].starts_with(b"*/") {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
        } else if matches!(bytes[i], b'\'' | b'"' | b'`' | b'[') {
            let end = if bytes[i] == b'[' { b']' } else { bytes[i] };
            i += 1;
            while i < bytes.len() {
                if bytes[i] == end {
                    i += 1;
                    if i < bytes.len() && bytes[i] == end {
                        i += 1;
                    } else {
                        break;
                    }
                } else {
                    i += 1;
                }
            }
        } else if bytes[i] == b'(' {
            depth += 1;
            i += 1;
        } else if bytes[i] == b')' {
            depth = depth.saturating_sub(1);
            i += 1;
        } else if bytes[i].is_ascii_alphabetic() || bytes[i] == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            if depth == 1 && bytes[start..i].eq_ignore_ascii_case(b"AUTOINCREMENT") {
                return Ok(true);
            }
        } else {
            i += 1;
        }
    }
    Ok(false)
}

fn discover_columns(
    connection: &Connection,
    table: &str,
) -> Result<Vec<ColumnMetadata>, StoreError> {
    let mut columns = connection
        .prepare(&format!("PRAGMA table_info({})", quote(table)))
        .map_err(|_| StoreError::InvalidSchema)?;
    let column_metadata = columns
        .query_map([], |row| {
            let primary_key = row.get::<_, i64>(5)?;
            Ok((
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, i64>(3)? == 0 && primary_key == 0,
                primary_key,
            ))
        })
        .map_err(|_| StoreError::InvalidSchema)?
        .take(MAX_ATTRIBUTES + 1)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| StoreError::InvalidSchema)?;
    if column_metadata.len() > MAX_ATTRIBUTES {
        Err(StoreError::InvalidSchema)
    } else {
        Ok(column_metadata)
    }
}

fn validate_rowid_alias(connection: &Connection, table: &str) -> Result<(), StoreError> {
    let (object_type, without_rowid) = connection
        .query_row(
            "SELECT type, wr FROM pragma_table_list WHERE schema='main' AND name=?1",
            [table],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    if object_type != "table" || without_rowid != 0 {
        return Err(StoreError::InvalidSchema);
    }
    let mut indexes = connection
        .prepare(&format!("PRAGMA index_list({})", quote(table)))
        .map_err(|_| StoreError::InvalidSchema)?;
    let origins = indexes
        .query_map([], |row| row.get::<_, String>(3))
        .map_err(|_| StoreError::InvalidSchema)?;
    for origin in origins {
        if origin.map_err(|_| StoreError::InvalidSchema)? == "pk" {
            return Err(StoreError::InvalidSchema);
        }
    }
    Ok(())
}

fn validate_srs_metadata(
    connection: &Connection,
    contents_srid: i64,
    geometry_srid: i64,
) -> Result<(u32, CrsId), StoreError> {
    if contents_srid != geometry_srid {
        return Err(StoreError::InvalidSchema);
    }
    let srid = u32::try_from(geometry_srid).map_err(|_| StoreError::InvalidSchema)?;
    let (organization, organization_id, legacy_definition) = connection
        .query_row(
            "SELECT organization, organization_coordsys_id, definition
             FROM gpkg_spatial_ref_sys WHERE srs_id=?1",
            [geometry_srid],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                ))
            },
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    let authority_code = u32::try_from(organization_id)
        .ok()
        .filter(|code| *code > 0)
        .ok_or(StoreError::InvalidSchema)?;
    if !organization.eq_ignore_ascii_case("EPSG") {
        return Err(StoreError::InvalidSchema);
    }
    let has_modern_definition = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('gpkg_spatial_ref_sys')
             WHERE name='definition_12_063')",
            [],
            |row| row.get::<_, bool>(0),
        )
        .map_err(|_| StoreError::InvalidSchema)?;
    let modern_definition = if has_modern_definition {
        connection
            .query_row(
                "SELECT definition_12_063 FROM gpkg_spatial_ref_sys WHERE srs_id=?1",
                [geometry_srid],
                |row| row.get::<_, String>(0),
            )
            .map_err(|_| StoreError::InvalidSchema)?
    } else {
        "undefined".to_owned()
    };
    let selected_definition = if modern_definition == "undefined" {
        legacy_definition.as_str()
    } else {
        modern_definition.as_str()
    };
    validate_crs_wkt_authority(selected_definition, authority_code)?;
    Ok((srid, CrsId::Epsg(authority_code)))
}

fn parse_z_requirement(value: i64) -> Result<GeoPackageZRequirement, StoreError> {
    match value {
        0 => Ok(GeoPackageZRequirement::Prohibited),
        1 => Ok(GeoPackageZRequirement::Mandatory),
        2 => Ok(GeoPackageZRequirement::Optional),
        _ => Err(StoreError::InvalidSchema),
    }
}

fn parse_geometry_type(value: &str) -> Result<GeoPackageGeometryType, StoreError> {
    match value.to_ascii_uppercase().as_str() {
        "GEOMETRY" => Ok(GeoPackageGeometryType::Geometry),
        "POINT" => Ok(GeoPackageGeometryType::Point),
        "LINESTRING" => Ok(GeoPackageGeometryType::LineString),
        "POLYGON" => Ok(GeoPackageGeometryType::Polygon),
        "MULTIPOINT" => Ok(GeoPackageGeometryType::MultiPoint),
        "MULTILINESTRING" => Ok(GeoPackageGeometryType::MultiLineString),
        "MULTIPOLYGON" => Ok(GeoPackageGeometryType::MultiPolygon),
        "GEOMETRYCOLLECTION" => Ok(GeoPackageGeometryType::GeometryCollection),
        _ => Err(StoreError::InvalidSchema),
    }
}

fn sqlite_type(declared: &str) -> Result<(DataType, GeoPackageValueConstraint), StoreError> {
    let declared = declared.trim().to_ascii_uppercase();
    let result = match declared.as_str() {
        "BOOLEAN" => (DataType::Boolean, GeoPackageValueConstraint::Boolean),
        "TINYINT" => (
            DataType::Int32,
            GeoPackageValueConstraint::IntegerRange {
                minimum: i64::from(i8::MIN),
                maximum: i64::from(i8::MAX),
            },
        ),
        "SMALLINT" => (
            DataType::Int32,
            GeoPackageValueConstraint::IntegerRange {
                minimum: i64::from(i16::MIN),
                maximum: i64::from(i16::MAX),
            },
        ),
        "MEDIUMINT" => (
            DataType::Int32,
            GeoPackageValueConstraint::IntegerRange {
                minimum: i64::from(i32::MIN),
                maximum: i64::from(i32::MAX),
            },
        ),
        "INT" | "INTEGER" => (DataType::Int64, GeoPackageValueConstraint::None),
        "FLOAT" => (DataType::Float64, GeoPackageValueConstraint::Float32),
        "DOUBLE" | "REAL" => (DataType::Float64, GeoPackageValueConstraint::None),
        "DATE" => (DataType::Date, GeoPackageValueConstraint::None),
        "DATETIME" => (DataType::DateTime, GeoPackageValueConstraint::None),
        _ if parameterized_type(&declared, "TEXT") => {
            (DataType::String, GeoPackageValueConstraint::None)
        }
        _ if parameterized_type(&declared, "BLOB") => {
            (DataType::Binary, GeoPackageValueConstraint::None)
        }
        _ => return Err(StoreError::InvalidSchema),
    };
    Ok(result)
}

fn parameterized_type(declared: &str, base: &str) -> bool {
    if declared == base {
        return true;
    }
    declared
        .strip_prefix(base)
        .and_then(|suffix| suffix.strip_prefix('('))
        .and_then(|digits| digits.strip_suffix(')'))
        .is_some_and(|digits| {
            !digits.is_empty()
                && digits.bytes().all(|byte| byte.is_ascii_digit())
                && digits.parse::<u64>().is_ok_and(|maximum| maximum > 0)
        })
}

fn portable_identifier(value: &str) -> Result<(), StoreError> {
    if value.is_empty()
        || value.len() > 256
        || !value
            .chars()
            .all(|character| character.is_alphanumeric() || matches!(character, '_' | '-' | '.'))
    {
        Err(StoreError::InvalidSchema)
    } else {
        Ok(())
    }
}

fn quote(value: &str) -> String {
    format!("\"{}\"", value.replace('"', "\"\""))
}

#[async_trait]
impl VectorStore for GeoPackageStore {
    fn identifier_attribute(&self, type_name: &str) -> Option<String> {
        self.id_columns.get(type_name).cloned()
    }
    fn capabilities(&self) -> Capabilities {
        let values = vec![
            Capability::SchemaDiscovery,
            Capability::Projection,
            Capability::Filter,
            Capability::Bbox,
            Capability::Sort,
            Capability::Paging,
            Capability::Streaming,
            Capability::Cancellation,
        ];
        Capabilities::new(values)
    }

    async fn feature_types(&self, context: &QueryContext) -> Result<Vec<FeatureType>, StoreError> {
        cancelled(context)?;
        self.source.verify_async(&context.cancellation).await?;
        Ok(self
            .schemas
            .values()
            .map(|schema| self.public_schema(schema))
            .collect())
    }

    async fn schema(
        &self,
        context: &QueryContext,
        type_name: &str,
    ) -> Result<FeatureType, StoreError> {
        cancelled(context)?;
        self.source.verify_async(&context.cancellation).await?;
        self.schemas
            .get(type_name)
            .map(|schema| self.public_schema(schema))
            .ok_or(StoreError::TypeNotFound)
    }

    async fn schema_type_hints(
        &self,
        context: &QueryContext,
        type_name: &str,
    ) -> Result<SchemaTypeHints, StoreError> {
        cancelled(context)?;
        self.source.verify_async(&context.cancellation).await?;
        let schema = self
            .schemas
            .get(type_name)
            .ok_or(StoreError::TypeNotFound)?;
        let mut hints = SchemaTypeHints::new();
        if let Some(constraints) = self.value_constraints.get(type_name) {
            for attribute in &self.public_schema(schema).attributes {
                let hint = match constraints.get(&attribute.name) {
                    Some(GeoPackageValueConstraint::IntegerRange {
                        minimum: -128,
                        maximum: 127,
                    }) => Some(SchemaTypeHint::Integer8),
                    Some(GeoPackageValueConstraint::IntegerRange {
                        minimum: -32768,
                        maximum: 32767,
                    }) => Some(SchemaTypeHint::Integer16),
                    _ => None,
                };
                if let Some(hint) = hint {
                    hints.insert(attribute.name.clone(), hint);
                }
            }
        }
        if let (Some(column), Some(metadata)) = (
            schema.geometry_attribute.as_ref(),
            self.geometry_metadata.get(type_name),
        ) {
            let hint = match metadata.geometry_type {
                GeoPackageGeometryType::Point => Some(SchemaTypeHint::Point),
                GeoPackageGeometryType::LineString => Some(SchemaTypeHint::Curve),
                GeoPackageGeometryType::Polygon => Some(SchemaTypeHint::Surface),
                GeoPackageGeometryType::MultiPoint => Some(SchemaTypeHint::MultiPoint),
                GeoPackageGeometryType::MultiLineString => Some(SchemaTypeHint::MultiCurve),
                GeoPackageGeometryType::MultiPolygon => Some(SchemaTypeHint::MultiSurface),
                GeoPackageGeometryType::Geometry | GeoPackageGeometryType::GeometryCollection => {
                    None
                }
            };
            if let Some(hint) = hint {
                hints.insert(column.clone(), hint);
            }
        }
        Ok(hints)
    }

    async fn metadata_feature_count(
        &self,
        context: &QueryContext,
        query: Query,
    ) -> Result<Option<u64>, StoreError> {
        cancelled(context)?;
        self.source.verify_async(&context.cancellation).await?;
        let schema = self
            .schemas
            .get(&query.type_name)
            .ok_or(StoreError::TypeNotFound)?;
        let schema = self.public_schema(schema);
        query.validate(&schema)?;
        // Spatial conditions are decided on decoded geometries, not in SQL.
        if query.bbox.is_some()
            || query
                .predicate
                .as_ref()
                .is_some_and(predicate_contains_spatial)
        {
            return Ok(None);
        }
        let (geometry, id_column) = self.query_type_metadata(&query.type_name)?;
        let (sql, parameters) = plan_sql(
            &Query {
                sort: Vec::new(),
                offset: 0,
                ..query
            },
            &schema,
            std::slice::from_ref(&id_column),
            geometry.as_ref().map(|(column, _)| column.as_str()),
            &id_column,
            i64::MAX.unsigned_abs(),
        )?;
        let (path, cancellation) = (self.path.clone(), context.cancellation.clone());
        tokio::task::spawn_blocking(move || {
            let mut connection = read_only(&path)?;
            let observed = cancellation.clone();
            connection
                .progress_handler(1000, Some(move || observed.is_cancelled()))
                .map_err(|_| StoreError::Backend)?;
            connection
                .query_row(
                    &format!("SELECT count(*) FROM ({sql})"),
                    params_from_iter(parameters.iter()),
                    |row| row.get::<_, u64>(0),
                )
                .map(Some)
                .map_err(|_| {
                    if cancellation.is_cancelled() {
                        StoreError::Cancelled
                    } else {
                        StoreError::Backend
                    }
                })
        })
        .await
        .map_err(|_| StoreError::Backend)?
    }

    #[allow(
        clippy::too_many_lines,
        reason = "the plan and the rows it streams are set up together"
    )]
    async fn query(
        &self,
        context: &QueryContext,
        query: Query,
    ) -> Result<FeatureStream, StoreError> {
        cancelled(context)?;
        self.source.verify_async(&context.cancellation).await?;
        let schema = self
            .schemas
            .get(&query.type_name)
            .ok_or(StoreError::TypeNotFound)?;
        let schema = &self.public_schema(schema);
        query.validate(schema)?;
        let projected = query.properties.clone().unwrap_or_else(|| {
            schema
                .attributes
                .iter()
                .map(|item| item.name.clone())
                .collect()
        });
        let requested_limit = query.limit;
        let limit = requested_limit
            .unwrap_or(context.max_features)
            .min(context.max_features);
        let (geometry, id_column) = self.query_type_metadata(&query.type_name)?;
        let value_constraints = self
            .value_constraints
            .get(&query.type_name)
            .ok_or(StoreError::InvalidSchema)?
            .clone();
        let fallback_predicate = query.bbox.is_some()
            || query
                .predicate
                .as_ref()
                .is_some_and(predicate_contains_spatial);
        let rtree_bbox = validated_rtree_bbox_hint(&query, geometry.as_ref(), &self.rtree_hints);
        let selected = if fallback_predicate {
            schema
                .attributes
                .iter()
                .map(|item| item.name.clone())
                .collect::<Vec<_>>()
        } else {
            projected.clone()
        };
        let mut sql_query = query.clone();
        if fallback_predicate {
            sql_query.predicate = None;
            sql_query.bbox = rtree_bbox;
            sql_query.offset = 0;
        }
        let scan_limit = fallback_predicate.then_some(context.max_scan_features);
        let fetch = if let Some(scan_limit) = scan_limit {
            scan_limit.saturating_add(1)
        } else {
            fetch_limit(query.limit, context.max_features)
        };
        let (sql, parameters) = plan_sql(
            &sql_query,
            schema,
            &selected,
            geometry.as_ref().map(|(column, _)| column.as_str()),
            &id_column,
            fetch,
        )?;
        let dense = dense_plan(&sql_query, geometry.as_ref(), &id_column, &sql);
        let path = self.path.clone();
        let schema = schema.clone();
        let cancellation = context.cancellation.clone();
        let predicate = fallback_predicate
            .then(|| {
                geometry
                    .as_ref()
                    .and_then(|(column, _)| decoded_fallback_predicate(&query, column))
            })
            .flatten();
        let offset = if fallback_predicate { query.offset } else { 0 };
        let (sender, receiver) = tokio::sync::mpsc::channel(8);
        let source = self.source.clone();
        tokio::task::spawn_blocking(move || {
            let sql = match dense {
                Some((probe, envelope, checking)) if is_dense(&path, &probe, envelope) => checking,
                _ => sql,
            };
            let result = stream_rows(
                &path,
                &sql,
                &parameters,
                limit,
                requested_limit.is_none(),
                &selected,
                &projected,
                geometry.as_ref().map(|(column, _)| column.as_str()),
                geometry.as_ref().map(|(_, metadata)| *metadata),
                &schema,
                &value_constraints,
                predicate.as_ref(),
                offset,
                scan_limit,
                &cancellation,
                &sender,
                &source,
            );
            if let Err(error) = result {
                let _ = sender.blocking_send(Err(error));
            }
        });
        Ok(Box::pin(ReceiverStream::new(receiver)))
    }

    async fn begin(
        &self,
        context: &QueryContext,
        _mode: TransactionMode,
    ) -> Result<Box<dyn Transaction>, StoreError> {
        cancelled(context)?;
        Err(StoreError::UnsupportedCapability(Capability::Transactions))
    }
}

fn fetch_limit(requested: Option<u64>, maximum: u64) -> u64 {
    requested
        .unwrap_or(maximum.saturating_add(1))
        .min(maximum.saturating_add(u64::from(requested.is_none())))
}

fn plan_sql(
    query: &Query,
    schema: &FeatureType,
    projected: &[String],
    geometry_column: Option<&str>,
    id_column: &str,
    fetch: u64,
) -> Result<(String, Vec<SqlValue>), StoreError> {
    let mut parameters = Vec::new();
    let mut clauses = Vec::new();
    if let Some(predicate) = &query.predicate {
        clauses.push(predicate_sql(
            predicate,
            schema,
            &query.type_name,
            geometry_column,
            id_column,
            &mut parameters,
        )?);
    }
    if let Some((envelope, crs)) = query.bbox {
        let geometry_column = geometry_column.ok_or(StoreError::InvalidQuery)?;
        clauses.push(rtree_sql(
            &query.type_name,
            geometry_column,
            id_column,
            envelope,
            crs,
            schema,
            &mut parameters,
        )?);
    }
    let mut sql = format!(
        "SELECT t.{}, {} FROM {} t",
        quote(id_column),
        projected
            .iter()
            .map(|name| format!("t.{}", quote(name)))
            .collect::<Vec<_>>()
            .join(", "),
        quote(&query.type_name)
    );
    if !clauses.is_empty() {
        sql.push_str(" WHERE ");
        sql.push_str(&clauses.join(" AND "));
    }
    let mut order = query
        .sort
        .iter()
        .map(|sort| {
            format!(
                "t.{} {}",
                quote(&sort.property),
                if sort.direction == SortDirection::Ascending {
                    "ASC"
                } else {
                    "DESC"
                }
            )
        })
        .collect::<Vec<_>>();
    if !query.sort.iter().any(|sort| sort.property == id_column) {
        order.push(format!("t.{} ASC", quote(id_column)));
    }
    sql.push_str(" ORDER BY ");
    sql.push_str(&order.join(", "));
    parameters.push(SqlValue::Integer(
        i64::try_from(fetch).map_err(|_| StoreError::InvalidQuery)?,
    ));
    let limit_parameter = parameters.len();
    parameters.push(SqlValue::Integer(
        i64::try_from(query.offset).map_err(|_| StoreError::InvalidQuery)?,
    ));
    let offset_parameter = parameters.len();
    write!(sql, " LIMIT ?{limit_parameter} OFFSET ?{offset_parameter}")
        .expect("writing to a String cannot fail");
    Ok((sql, parameters))
}

#[allow(clippy::too_many_lines)]
fn predicate_sql(
    predicate: &Predicate,
    schema: &FeatureType,
    table: &str,
    geometry_column: Option<&str>,
    id_column: &str,
    parameters: &mut Vec<SqlValue>,
) -> Result<String, StoreError> {
    match predicate {
        Predicate::ResourceId(resource_id) => {
            let resource_id = resource_id
                .parse::<i64>()
                .map_err(|_| StoreError::InvalidQuery)?;
            let parameter = push_sql_value(parameters, SqlValue::Integer(resource_id));
            Ok(format!("t.{} = ?{parameter}", quote(id_column)))
        }
        Predicate::Compare {
            property,
            operator,
            literal,
        } => {
            let parameter = push_sql_value(parameters, literal_value(literal));
            let data_type = property_data_type(property, schema)?;
            let (property, parameter) = temporal_operands(property, parameter, data_type);
            Ok(format!(
                "{property} {} {parameter}",
                match operator {
                    Comparison::Equal => "=",
                    Comparison::NotEqual => "<>",
                    Comparison::Less => "<",
                    Comparison::LessOrEqual => "<=",
                    Comparison::Greater => ">",
                    Comparison::GreaterOrEqual => ">=",
                }
            ))
        }
        Predicate::ArithmeticCompare {
            property,
            arithmetic,
            operand,
            comparison,
            target,
        } => {
            let operand = push_sql_value(parameters, literal_value(operand));
            let target = push_sql_value(parameters, literal_value(target));
            Ok(format!(
                "(CAST(t.{} AS REAL) {} CAST(?{operand} AS REAL)) {} CAST(?{target} AS REAL)",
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
            let parameter = push_sql_value(parameters, literal_value(literal));
            Ok(format!(
                "{}(t.{}) {} ?{parameter}",
                string_function_sql(*function),
                quote(property),
                comparison_sql(*comparison)
            ))
        }
        Predicate::Between {
            property,
            lower,
            upper,
        } => {
            let lower = push_sql_value(parameters, literal_value(lower));
            let upper = push_sql_value(parameters, literal_value(upper));
            let data_type = property_data_type(property, schema)?;
            let (property_sql, lower_sql) = temporal_operands(property, lower, data_type);
            let (_, upper_sql) = temporal_operands(property, upper, data_type);
            Ok(format!(
                "{property_sql} BETWEEN {lower_sql} AND {upper_sql}"
            ))
        }
        Predicate::Like {
            property,
            pattern,
            case_sensitive,
        } => {
            let value = if *case_sensitive {
                sql_like_to_glob(pattern)?
            } else {
                pattern.clone()
            };
            let parameter = push_sql_value(parameters, SqlValue::Text(value));
            Ok(if *case_sensitive {
                format!("t.{} GLOB ?{parameter}", quote(property))
            } else {
                format!(
                    "t.{} LIKE ?{parameter} ESCAPE '\\' COLLATE NOCASE",
                    quote(property)
                )
            })
        }
        Predicate::IsNull { property } => Ok(format!("t.{} IS NULL", quote(property))),
        Predicate::Bbox {
            property,
            envelope,
            crs,
        } => {
            let geometry_column = geometry_column.ok_or(StoreError::InvalidQuery)?;
            if property != geometry_column {
                return Err(StoreError::InvalidQuery);
            }
            rtree_sql(
                table,
                geometry_column,
                id_column,
                *envelope,
                *crs,
                schema,
                parameters,
            )
        }
        Predicate::Spatial { .. } | Predicate::Distance { .. } => {
            Err(StoreError::UnsupportedCapability(Capability::Filter))
        }
        Predicate::And(children) | Predicate::Or(children) => {
            let separator = if matches!(predicate, Predicate::And(_)) {
                " AND "
            } else {
                " OR "
            };
            Ok(format!(
                "({})",
                children
                    .iter()
                    .map(|child| {
                        predicate_sql(child, schema, table, geometry_column, id_column, parameters)
                    })
                    .collect::<Result<Vec<_>, _>>()?
                    .join(separator)
            ))
        }
        Predicate::Not(child) => Ok(format!(
            "NOT ({})",
            predicate_sql(child, schema, table, geometry_column, id_column, parameters,)?
        )),
        Predicate::Include => Ok("TRUE".to_owned()),
        Predicate::Exclude => Ok("FALSE".to_owned()),
    }
}

fn property_data_type(property: &str, schema: &FeatureType) -> Result<DataType, StoreError> {
    schema
        .attributes
        .iter()
        .find(|attribute| attribute.name == property)
        .map(|attribute| attribute.data_type)
        .ok_or(StoreError::InvalidQuery)
}

const fn string_function_sql(value: tastegeo_datastore_api::StringFunction) -> &'static str {
    match value {
        tastegeo_datastore_api::StringFunction::LowerCase => "lower",
        tastegeo_datastore_api::StringFunction::UpperCase => "upper",
        tastegeo_datastore_api::StringFunction::Length => "length",
    }
}

fn temporal_operands(property: &str, parameter: usize, data_type: DataType) -> (String, String) {
    match data_type {
        DataType::Date => (
            format!("date(t.{})", quote(property)),
            format!("date(?{parameter})"),
        ),
        DataType::DateTime => (
            format!("julianday(t.{})", quote(property)),
            format!("julianday(?{parameter})"),
        ),
        _ => (format!("t.{}", quote(property)), format!("?{parameter}")),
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

const fn comparison_sql(value: Comparison) -> &'static str {
    match value {
        Comparison::Equal => "=",
        Comparison::NotEqual => "<>",
        Comparison::Less => "<",
        Comparison::LessOrEqual => "<=",
        Comparison::Greater => ">",
        Comparison::GreaterOrEqual => ">=",
    }
}

fn rtree_sql(
    table: &str,
    geometry_column: &str,
    id_column: &str,
    envelope: tastegeo_geometry::Envelope,
    crs: CrsId,
    schema: &FeatureType,
    parameters: &mut Vec<SqlValue>,
) -> Result<String, StoreError> {
    if schema.crs != Some(crs) {
        return Err(StoreError::InvalidQuery);
    }
    let max_x = push_sql_value(parameters, SqlValue::Real(envelope.max_x));
    let min_x = push_sql_value(parameters, SqlValue::Real(envelope.min_x));
    let max_y = push_sql_value(parameters, SqlValue::Real(envelope.max_y));
    let min_y = push_sql_value(parameters, SqlValue::Real(envelope.min_y));
    let (driving, _) = rtree_conditions(table, geometry_column, id_column);
    Ok(format!(
        "{driving}r.minx<=?{max_x} AND r.maxx>=?{min_x} AND r.miny<=?{max_y} AND r.maxy>=?{min_y})"
    ))
}

/// From this many matches on, rows are walked in order and checked against the index: the page is
/// filled long before every matching identifier could be collected.
const DENSE_MATCHES: u32 = 100_000;

/// The probe for [`DENSE_MATCHES`], the box it counts in, and the statement to use if it is reached.
fn dense_plan(
    query: &Query,
    geometry: Option<&(String, GeoPackageGeometryMetadata)>,
    id_column: &str,
    sql: &str,
) -> Option<(String, tastegeo_geometry::Envelope, String)> {
    let ((column, _), (envelope, _)) = (geometry?, query.bbox?);
    if !query.sort.is_empty() {
        return None;
    }
    let (driving, checking) = rtree_conditions(&query.type_name, column, id_column);
    let probe = format!(
        "SELECT count(*) FROM (SELECT 1 FROM {} WHERE minx<=?1 AND maxx>=?2 AND miny<=?3 AND maxy>=?4 LIMIT {DENSE_MATCHES})",
        quote(&format!("rtree_{}_{column}", query.type_name))
    );
    Some((probe, envelope, sql.replacen(&driving, &checking, 1)))
}

/// How a box condition starts: finding rows from the index, or checking each row against it.
fn rtree_conditions(table: &str, geometry_column: &str, id_column: &str) -> (String, String) {
    let rtree = quote(&format!("rtree_{table}_{geometry_column}"));
    let id = quote(id_column);
    (
        format!("t.{id} IN (SELECT r.id FROM {rtree} r WHERE "),
        format!("EXISTS (SELECT 1 FROM {rtree} r WHERE r.id=t.{id} AND "),
    )
}

/// A failed probe only costs the faster plan; the query itself reports the error.
fn is_dense(path: &Path, probe: &str, envelope: tastegeo_geometry::Envelope) -> bool {
    let bounds = [
        envelope.max_x,
        envelope.min_x,
        envelope.max_y,
        envelope.min_y,
    ];
    read_only(path)
        .ok()
        .and_then(|connection| connection.query_row(probe, bounds, |row| row.get(0)).ok())
        .is_some_and(|count: u32| count >= DENSE_MATCHES)
}

fn literal_value(literal: &Literal) -> SqlValue {
    match literal {
        Literal::Boolean(value) => SqlValue::Integer(i64::from(*value)),
        Literal::Int64(value) => SqlValue::Integer(*value),
        Literal::Float64(value) => SqlValue::Real(*value),
        Literal::Decimal(value) => SqlValue::Text(value.to_string()),
        Literal::String(value) => SqlValue::Text(value.clone()),
    }
}

fn push_sql_value(parameters: &mut Vec<SqlValue>, value: SqlValue) -> usize {
    parameters.push(value);
    parameters.len()
}

fn sql_like_to_glob(pattern: &str) -> Result<String, StoreError> {
    let mut output = String::new();
    let mut escaped = false;
    for character in pattern.chars() {
        if escaped {
            if matches!(character, '*' | '?' | '[') {
                output.push('[');
                output.push(character);
                output.push(']');
            } else {
                output.push(character);
            }
            escaped = false;
        } else {
            match character {
                '\\' => escaped = true,
                '%' => output.push('*'),
                '_' => output.push('?'),
                '*' | '?' | '[' => {
                    output.push('[');
                    output.push(character);
                    output.push(']');
                }
                _ => output.push(character),
            }
        }
    }
    if escaped {
        Err(StoreError::InvalidQuery)
    } else {
        Ok(output)
    }
}

fn predicate_contains_spatial(predicate: &Predicate) -> bool {
    match predicate {
        Predicate::Bbox { .. } | Predicate::Spatial { .. } | Predicate::Distance { .. } => true,
        Predicate::And(children) | Predicate::Or(children) => {
            children.iter().any(predicate_contains_spatial)
        }
        Predicate::Not(child) => predicate_contains_spatial(child),
        _ => false,
    }
}

fn conjunctive_bbox_hint(
    predicate: &Predicate,
    geometry_column: &str,
) -> Option<(tastegeo_geometry::Envelope, CrsId)> {
    match predicate {
        Predicate::Bbox {
            property,
            envelope,
            crs,
        } if property == geometry_column => Some((*envelope, *crs)),
        Predicate::And(children) => children
            .iter()
            .find_map(|child| conjunctive_bbox_hint(child, geometry_column)),
        _ => None,
    }
}

fn validated_rtree_bbox_hint(
    query: &Query,
    geometry: Option<&(String, GeoPackageGeometryMetadata)>,
    validated_types: &BTreeSet<String>,
) -> Option<(tastegeo_geometry::Envelope, CrsId)> {
    if !validated_types.contains(&query.type_name) {
        return None;
    }
    query.bbox.or_else(|| {
        let geometry_column = &geometry?.0;
        conjunctive_bbox_hint(query.predicate.as_ref()?, geometry_column)
    })
}

fn decoded_fallback_predicate(query: &Query, geometry_column: &str) -> Option<Predicate> {
    let bbox = query.bbox.map(|(envelope, crs)| Predicate::Bbox {
        property: geometry_column.to_owned(),
        envelope,
        crs,
    });
    match (query.predicate.clone(), bbox) {
        (Some(predicate), Some(bbox)) => Some(Predicate::And(vec![predicate, bbox])),
        (Some(predicate), None) => Some(predicate),
        (None, Some(bbox)) => Some(bbox),
        (None, None) => None,
    }
}

fn cancellable_read_only(
    path: &Path,
    cancellation: &tokio_util::sync::CancellationToken,
    sender: &tokio::sync::mpsc::Sender<Result<Feature, StoreError>>,
) -> Result<Connection, StoreError> {
    let mut connection = read_only(path)?;
    let observed_cancel = cancellation.clone();
    let observed_sender = sender.clone();
    connection
        .progress_handler(
            1000,
            Some(move || observed_cancel.is_cancelled() || observed_sender.is_closed()),
        )
        .map_err(|_| StoreError::Backend)?;
    Ok(connection)
}

fn active_stream(
    cancellation: &tokio_util::sync::CancellationToken,
    sender: &tokio::sync::mpsc::Sender<Result<Feature, StoreError>>,
) -> Result<(), StoreError> {
    if cancellation.is_cancelled() || sender.is_closed() {
        Err(StoreError::Cancelled)
    } else {
        Ok(())
    }
}

fn stream_failure(
    cancellation: &tokio_util::sync::CancellationToken,
    sender: &tokio::sync::mpsc::Sender<Result<Feature, StoreError>>,
) -> StoreError {
    active_stream(cancellation, sender)
        .err()
        .unwrap_or(StoreError::Backend)
}

#[allow(clippy::too_many_arguments)]
fn stream_rows(
    path: &Path,
    sql: &str,
    parameters: &[SqlValue],
    limit: u64,
    enforce_feature_limit: bool,
    selected: &[String],
    projected: &[String],
    geometry_column: Option<&str>,
    geometry_metadata: Option<GeoPackageGeometryMetadata>,
    schema: &FeatureType,
    value_constraints: &BTreeMap<String, GeoPackageValueConstraint>,
    predicate: Option<&Predicate>,
    offset: u64,
    scan_limit: Option<u64>,
    cancellation: &tokio_util::sync::CancellationToken,
    sender: &tokio::sync::mpsc::Sender<Result<Feature, StoreError>>,
    source: &tastegeo_datastore_api::local_source::LocalSourceSnapshot,
) -> Result<(), StoreError> {
    source.verify_fast(cancellation)?;
    let connection = cancellable_read_only(path, cancellation, sender)?;
    let mut statement = connection.prepare(sql).map_err(|_| StoreError::Backend)?;
    let mut rows = statement
        .query(params_from_iter(parameters.iter()))
        .map_err(|_| StoreError::Backend)?;
    let mut emitted = 0_u64;
    let mut matched = 0_u64;
    let mut scanned = 0_u64;
    while let Some(row) = rows
        .next()
        .map_err(|_| stream_failure(cancellation, sender))?
    {
        active_stream(cancellation, sender)?;
        if emitted == limit {
            if enforce_feature_limit {
                sender
                    .blocking_send(Err(StoreError::FeatureLimitExceeded))
                    .map_err(|_| StoreError::Cancelled)?;
            }
            break;
        }
        if scan_limit.is_some_and(|limit| scanned >= limit) {
            return Err(StoreError::ScanLimitExceeded);
        }
        scanned += 1;
        let id = row
            .get::<_, i64>(0)
            .map_err(|_| StoreError::Backend)?
            .to_string();
        let mut row_bytes = id.len();
        let mut values = BTreeMap::new();
        for (index, name) in selected.iter().enumerate() {
            let descriptor = schema
                .attributes
                .iter()
                .find(|item| item.name == *name)
                .ok_or(StoreError::InvalidSchema)?;
            let value_ref = row.get_ref(index + 1).map_err(|_| StoreError::Backend)?;
            row_bytes = row_bytes
                .checked_add(name.len())
                .and_then(|total| total.checked_add(value_ref_bytes(value_ref)))
                .filter(|total| *total <= MAX_ROW_BYTES)
                .ok_or(StoreError::Backend)?;
            validate_value_ref(
                value_ref,
                *value_constraints
                    .get(name)
                    .ok_or(StoreError::InvalidSchema)?,
            )?;
            let value = decode(
                value_ref,
                descriptor.data_type,
                if geometry_column.is_some_and(|column| name == column) {
                    let geometry_metadata = geometry_metadata.ok_or(StoreError::InvalidSchema)?;
                    match schema.crs {
                        Some(crs) if crs == geometry_metadata.crs => Some(geometry_metadata),
                        _ => return Err(StoreError::InvalidSchema),
                    }
                } else {
                    None
                },
            )?;
            validate_decoded_value(&value, descriptor)?;
            values.insert(name.clone(), value);
        }
        let complete = Feature { id, values };
        if let Some(predicate) = predicate
            && !tastegeo_datastore_api::evaluate_predicate(predicate, &complete, schema)?
        {
            continue;
        }
        if matched < offset {
            matched += 1;
            continue;
        }
        let values = projected
            .iter()
            .map(|name| {
                complete
                    .values
                    .get(name)
                    .cloned()
                    .map(|value| (name.clone(), value))
                    .ok_or(StoreError::Backend)
            })
            .collect::<Result<BTreeMap<_, _>, _>>()?;
        emitted += 1;
        matched += 1;
        if sender
            .blocking_send(Ok(Feature {
                id: complete.id,
                values,
            }))
            .is_err()
        {
            return Ok(());
        }
    }
    source.verify_fast(cancellation)
}

fn value_ref_bytes(value: ValueRef<'_>) -> usize {
    match value {
        ValueRef::Null => 0,
        ValueRef::Integer(_) | ValueRef::Real(_) => size_of::<u64>(),
        ValueRef::Text(bytes) | ValueRef::Blob(bytes) => bytes.len(),
    }
}

#[allow(clippy::cast_possible_truncation)]
fn is_exact_float32(value: f64) -> bool {
    let narrowed = value as f32;
    value.is_finite() && narrowed.is_finite() && f64::from(narrowed).to_bits() == value.to_bits()
}

fn validate_value_ref(
    value: ValueRef<'_>,
    constraint: GeoPackageValueConstraint,
) -> Result<(), StoreError> {
    if matches!(value, ValueRef::Null) {
        return Ok(());
    }
    match constraint {
        GeoPackageValueConstraint::None => Ok(()),
        GeoPackageValueConstraint::Boolean => match value.as_i64() {
            Ok(0 | 1) => Ok(()),
            _ => Err(StoreError::Backend),
        },
        GeoPackageValueConstraint::IntegerRange { minimum, maximum } => value
            .as_i64()
            .map_err(|_| StoreError::Backend)
            .and_then(|value| {
                if (minimum..=maximum).contains(&value) {
                    Ok(())
                } else {
                    Err(StoreError::Backend)
                }
            }),
        GeoPackageValueConstraint::Float32 => value
            .as_f64()
            .map_err(|_| StoreError::Backend)
            .and_then(|value| {
                if is_exact_float32(value) {
                    Ok(())
                } else {
                    Err(StoreError::Backend)
                }
            }),
    }
}

fn decode(
    value: ValueRef<'_>,
    data_type: DataType,
    geometry_metadata: Option<GeoPackageGeometryMetadata>,
) -> Result<Value, StoreError> {
    if matches!(value, ValueRef::Null) {
        return Ok(Value::Null);
    }
    if matches!(value, ValueRef::Text(bytes) | ValueRef::Blob(bytes) if bytes.len() > MAX_SCALAR_BYTES)
    {
        return Err(StoreError::Backend);
    }
    if let Some(metadata) = geometry_metadata {
        let bytes = value.as_blob().map_err(|_| StoreError::Backend)?;
        let binary = geopackage_binary(bytes, metadata.srid)?;
        let decoded = from_wkb_structural(binary.wkb, GeometryLimits::default())
            .map_err(|_| StoreError::Backend)?;
        if decoded.ewkb || decoded.srid.is_some() {
            return Err(StoreError::Backend);
        }
        validate_geometry_type(&decoded.geometry, metadata.geometry_type)?;
        validate_z_dimension(decoded.dimension, metadata.z)?;
        validate_binary_envelope(&binary, &decoded.geometry, decoded.dimension)?;
        return Ok(Value::Geometry(decoded.geometry));
    }
    match data_type {
        DataType::Boolean => value.as_i64().map(|v| Value::Boolean(v == 1)),
        DataType::Int32 => value
            .as_i64()
            .and_then(|v| {
                i32::try_from(v).map_err(|_| rusqlite::types::FromSqlError::OutOfRange(v))
            })
            .map(Value::Int32),
        DataType::Int64 => value.as_i64().map(Value::Int64),
        DataType::Decimal => {
            return value
                .as_str()
                .map_err(|_| StoreError::Backend)?
                .parse()
                .map(Value::Decimal);
        }
        DataType::Float64 => value.as_f64().map(Value::Float64),
        DataType::String => value.as_str().map(|v| Value::String(v.to_owned())),
        DataType::Date => value.as_str().map(|v| Value::Date(v.to_owned())),
        DataType::DateTime => value.as_str().map(|v| Value::DateTime(v.to_owned())),
        DataType::Binary => value.as_blob().map(|v| Value::Binary(v.to_vec())),
        DataType::Geometry | DataType::Geography => return Err(StoreError::Backend),
    }
    .map_err(|_| StoreError::Backend)
}

fn validate_decoded_value(
    value: &Value,
    descriptor: &AttributeDescriptor,
) -> Result<(), StoreError> {
    let valid = match value {
        Value::Null => descriptor.nullable,
        Value::Float64(value) => value.is_finite(),
        Value::Date(value) => is_valid_date_literal(value),
        Value::DateTime(value) => is_valid_geopackage_datetime(value),
        _ => true,
    };
    if valid {
        Ok(())
    } else {
        Err(StoreError::Backend)
    }
}

fn is_valid_geopackage_datetime(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 24
        && matches!(bytes.get(4), Some(b'-'))
        && matches!(bytes.get(7), Some(b'-'))
        && matches!(bytes.get(10), Some(b'T'))
        && matches!(bytes.get(13), Some(b':'))
        && matches!(bytes.get(16), Some(b':'))
        && matches!(bytes.get(19), Some(b'.'))
        && matches!(bytes.get(23), Some(b'Z'))
        && bytes.iter().enumerate().all(|(index, byte)| {
            matches!(index, 4 | 7 | 10 | 13 | 16 | 19 | 23) || byte.is_ascii_digit()
        })
        && is_valid_datetime_literal(value)
}

fn validate_z_dimension(
    dimension: OutputDimension,
    expected: GeoPackageZRequirement,
) -> Result<(), StoreError> {
    let matches = match expected {
        GeoPackageZRequirement::Prohibited => dimension == OutputDimension::Two,
        GeoPackageZRequirement::Mandatory => dimension == OutputDimension::Three,
        GeoPackageZRequirement::Optional => true,
    };
    if matches {
        Ok(())
    } else {
        Err(StoreError::Backend)
    }
}

fn validate_geometry_type(
    geometry: &Geometry,
    expected: GeoPackageGeometryType,
) -> Result<(), StoreError> {
    let matches = match expected {
        GeoPackageGeometryType::Geometry => true,
        GeoPackageGeometryType::Point => matches!(geometry, Geometry::Point(_)),
        GeoPackageGeometryType::LineString => matches!(geometry, Geometry::LineString(_)),
        GeoPackageGeometryType::Polygon => matches!(geometry, Geometry::Polygon(_)),
        GeoPackageGeometryType::MultiPoint => matches!(geometry, Geometry::MultiPoint(_)),
        GeoPackageGeometryType::MultiLineString => {
            matches!(geometry, Geometry::MultiLineString(_))
        }
        GeoPackageGeometryType::MultiPolygon => matches!(geometry, Geometry::MultiPolygon(_)),
        GeoPackageGeometryType::GeometryCollection => {
            matches!(geometry, Geometry::GeometryCollection(_))
        }
    };
    if matches {
        Ok(())
    } else {
        Err(StoreError::Backend)
    }
}

#[derive(Debug, PartialEq)]
struct GeoPackageBinary<'a> {
    wkb: &'a [u8],
    envelope: Option<[f64; 4]>,
    envelope_indicator: u8,
    empty: bool,
}

fn geopackage_binary(bytes: &[u8], expected_srid: u32) -> Result<GeoPackageBinary<'_>, StoreError> {
    if bytes.len() < 8 || &bytes[..2] != b"GP" || bytes[2] != 0 || bytes[3] & 0xE0 != 0 {
        return Err(StoreError::Backend);
    }
    let flags = bytes[3];
    let stored_srid = if flags & 0x01 == 0 {
        u32::from_be_bytes(bytes[4..8].try_into().map_err(|_| StoreError::Backend)?)
    } else {
        u32::from_le_bytes(bytes[4..8].try_into().map_err(|_| StoreError::Backend)?)
    };
    if stored_srid != expected_srid {
        return Err(StoreError::Backend);
    }
    let envelope_indicator = (flags >> 1) & 0x07;
    if flags & 0x10 != 0 && envelope_indicator != 0 {
        return Err(StoreError::Backend);
    }
    let envelope_size = match envelope_indicator {
        0 => 0,
        1 => 32,
        2 | 3 => 48,
        4 => 64,
        _ => return Err(StoreError::Backend),
    };
    let envelope_bytes = bytes.get(8..8 + envelope_size).ok_or(StoreError::Backend)?;
    let envelope = if envelope_indicator == 0 {
        None
    } else {
        let mut values = [0.0; 4];
        for (index, value) in values.iter_mut().enumerate() {
            let start = index * 8;
            let raw: [u8; 8] = envelope_bytes[start..start + 8]
                .try_into()
                .map_err(|_| StoreError::Backend)?;
            *value = if flags & 0x01 == 0 {
                f64::from_be_bytes(raw)
            } else {
                f64::from_le_bytes(raw)
            };
        }
        if values.iter().any(|value| !value.is_finite())
            || values[0] > values[1]
            || values[2] > values[3]
        {
            return Err(StoreError::Backend);
        }
        let mut extra_min = None;
        for (index, extra) in envelope_bytes[32..].as_chunks::<8>().0.iter().enumerate() {
            let raw = *extra;
            let value = if flags & 0x01 == 0 {
                f64::from_be_bytes(raw)
            } else {
                f64::from_le_bytes(raw)
            };
            if !value.is_finite() {
                return Err(StoreError::Backend);
            }
            if index % 2 == 0 {
                extra_min = Some(value);
            } else if extra_min.is_some_and(|minimum| minimum > value) {
                return Err(StoreError::Backend);
            }
        }
        Some(values)
    };
    let wkb = bytes
        .get(8 + envelope_size..)
        .filter(|value| !value.is_empty())
        .ok_or(StoreError::Backend)?;
    Ok(GeoPackageBinary {
        wkb,
        envelope,
        envelope_indicator,
        empty: flags & 0x10 != 0,
    })
}

fn validate_binary_envelope(
    binary: &GeoPackageBinary<'_>,
    geometry: &Geometry,
    dimension: OutputDimension,
) -> Result<(), StoreError> {
    if matches!(binary.envelope_indicator, 3 | 4)
        || (binary.envelope_indicator == 2 && dimension != OutputDimension::Three)
    {
        return Err(StoreError::Backend);
    }
    let actual = geometry.envelope();
    if binary.empty != actual.is_none() {
        return Err(StoreError::Backend);
    }
    let Some(expected) = binary.envelope else {
        return Ok(());
    };
    let actual = actual.ok_or(StoreError::Backend)?;
    let actual = [actual.min_x, actual.max_x, actual.min_y, actual.max_y];
    if expected
        .iter()
        .zip(actual)
        .all(|(expected, actual)| approximately_equal(*expected, actual))
    {
        Ok(())
    } else {
        Err(StoreError::Backend)
    }
}

fn approximately_equal(left: f64, right: f64) -> bool {
    (left - right).abs() <= 1.0e-12 * left.abs().max(right.abs()).max(1.0)
}

fn cancelled(context: &QueryContext) -> Result<(), StoreError> {
    if context.cancellation.is_cancelled() {
        Err(StoreError::Cancelled)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod schema_hints_tests;

#[cfg(test)]
mod integer_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::params;
    use tastegeo_datastore_api::{Arithmetic, DistanceUnit, StringFunction};
    use tempfile::tempdir;

    fn valid_wkt_inner_productions(wkt: &str) -> bool {
        let bytes = wkt.as_bytes();
        parse_wkt_element(bytes, 0, 1) == Some(bytes.len())
            && valid_wkt_identifier_productions(wkt)
            && valid_wkt_unit_productions(wkt)
            && valid_wkt_coordinate_system_productions(wkt)
            && valid_wkt_axis_productions(wkt, false)
            && valid_wkt_ellipsoid_productions(wkt)
            && valid_wkt_prime_meridian_productions(wkt)
            && valid_wkt_method_productions(wkt)
            && valid_wkt_parameter_productions(wkt)
            && valid_wkt_conversion_productions(wkt)
            && valid_wkt_base_geodetic_crs_productions(wkt)
            && valid_wkt_base_projected_crs_productions(wkt)
            && valid_wkt_base_non_geodetic_crs_productions(wkt)
            && valid_wkt_datum_productions(wkt)
            && valid_wkt_dynamic_productions(wkt)
            && valid_wkt_usage_productions(wkt)
    }

    fn derived_projected_wkt(
        base_suffix: &str,
        deriving_conversion: &str,
        coordinate_system: &str,
        tail: &str,
    ) -> String {
        let tail = if tail.is_empty() {
            String::new()
        } else {
            format!(",{tail}")
        };
        format!(
            "DERIVEDPROJCRS[\"Private\",BASEPROJCRS[\"Base\",BASEGEOGCRS[\"WGS84\",DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0]]],CONVERSION[\"Map\",METHOD[\"Transverse Mercator\"]]{base_suffix}],{deriving_conversion},{coordinate_system}{tail}]"
        )
    }

    fn direct_projected_wkt(conversion: &str) -> String {
        format!(
            "PROJCRS[\"Private\",BASEGEOGCRS[\"Base\",DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0]]],{conversion},CS[Cartesian,2],AXIS[\"Easting\",east],AXIS[\"Northing\",north],LENGTHUNIT[\"metre\",1]]"
        )
    }

    const CORE_METADATA_SCHEMA: &str = "
        CREATE TABLE gpkg_spatial_ref_sys (
            srs_name TEXT NOT NULL,
            srs_id INTEGER PRIMARY KEY,
            organization TEXT NOT NULL,
            organization_coordsys_id INTEGER NOT NULL,
            definition TEXT NOT NULL,
            description TEXT
        );
        CREATE TABLE gpkg_contents (
            table_name TEXT NOT NULL PRIMARY KEY,
            data_type TEXT NOT NULL,
            identifier TEXT UNIQUE,
            description TEXT DEFAULT '',
            last_change DATETIME NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
            min_x DOUBLE,
            min_y DOUBLE,
            max_x DOUBLE,
            max_y DOUBLE,
            srs_id INTEGER,
            CONSTRAINT fk_gc_r_srs_id FOREIGN KEY (srs_id)
                REFERENCES gpkg_spatial_ref_sys(srs_id)
        );
        CREATE TABLE gpkg_geometry_columns (
            table_name TEXT NOT NULL,
            column_name TEXT NOT NULL,
            geometry_type_name TEXT NOT NULL,
            srs_id INTEGER NOT NULL,
            z TINYINT NOT NULL,
            m TINYINT NOT NULL,
            CONSTRAINT pk_geom_cols PRIMARY KEY (table_name, column_name),
            CONSTRAINT uk_gc_table_name UNIQUE (table_name),
            CONSTRAINT fk_gc_tn FOREIGN KEY (table_name)
                REFERENCES gpkg_contents(table_name),
            CONSTRAINT fk_gc_srs FOREIGN KEY (srs_id)
                REFERENCES gpkg_spatial_ref_sys(srs_id)
        );";
    const EXTENSIONS_SCHEMA: &str = "
        CREATE TABLE gpkg_extensions (
            table_name TEXT,
            column_name TEXT,
            extension_name TEXT NOT NULL,
            definition TEXT NOT NULL,
            scope TEXT NOT NULL,
            CONSTRAINT ge_tce UNIQUE (table_name, column_name, extension_name)
        );";
    const SCHEMA_EXTENSION_SCHEMA: &str = "
        CREATE TABLE gpkg_data_columns (
            table_name TEXT NOT NULL,
            column_name TEXT NOT NULL,
            name TEXT,
            title TEXT,
            description TEXT,
            mime_type TEXT,
            constraint_name TEXT,
            CONSTRAINT pk_gdc PRIMARY KEY (table_name, column_name),
            CONSTRAINT gdc_tn UNIQUE (table_name, name)
        );
        CREATE TABLE gpkg_data_column_constraints (
            constraint_name TEXT NOT NULL,
            constraint_type TEXT NOT NULL,
            value TEXT,
            min NUMERIC,
            min_is_inclusive BOOLEAN,
            max NUMERIC,
            max_is_inclusive BOOLEAN,
            description TEXT,
            CONSTRAINT gdcc_ntv UNIQUE (constraint_name, constraint_type, value)
        );";
    const METADATA_EXTENSION_SCHEMA: &str = "
        CREATE TABLE gpkg_metadata (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            md_scope TEXT NOT NULL DEFAULT 'dataset',
            md_standard_uri TEXT NOT NULL,
            mime_type TEXT NOT NULL DEFAULT 'text/xml',
            metadata TEXT NOT NULL DEFAULT ''
        );
        CREATE TABLE gpkg_metadata_reference (
            reference_scope TEXT NOT NULL,
            table_name TEXT,
            column_name TEXT,
            row_id_value INTEGER,
            timestamp DATETIME NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
            md_file_id INTEGER NOT NULL,
            md_parent_id INTEGER,
            CONSTRAINT crmr_mfi_fk FOREIGN KEY (md_file_id) REFERENCES gpkg_metadata(id),
            CONSTRAINT crmr_mpi_fk FOREIGN KEY (md_parent_id) REFERENCES gpkg_metadata(id)
        );";
    const TILE_METADATA_SCHEMA: &str = "
        CREATE TABLE gpkg_tile_matrix_set (
            table_name TEXT NOT NULL PRIMARY KEY,
            srs_id INTEGER NOT NULL,
            min_x DOUBLE NOT NULL,
            min_y DOUBLE NOT NULL,
            max_x DOUBLE NOT NULL,
            max_y DOUBLE NOT NULL,
            CONSTRAINT fk_gtms_table_name FOREIGN KEY (table_name)
                REFERENCES gpkg_contents(table_name),
            CONSTRAINT fk_gtms_srs FOREIGN KEY (srs_id)
                REFERENCES gpkg_spatial_ref_sys(srs_id)
        );
        CREATE TABLE gpkg_tile_matrix (
            table_name TEXT NOT NULL,
            zoom_level INTEGER NOT NULL,
            matrix_width INTEGER NOT NULL,
            matrix_height INTEGER NOT NULL,
            tile_width INTEGER NOT NULL,
            tile_height INTEGER NOT NULL,
            pixel_x_size DOUBLE NOT NULL,
            pixel_y_size DOUBLE NOT NULL,
            CONSTRAINT pk_ttm PRIMARY KEY (table_name, zoom_level),
            CONSTRAINT fk_tmm_table_name FOREIGN KEY (table_name)
                REFERENCES gpkg_contents(table_name)
        );";

    pub(super) fn set_container_header(connection: &Connection) {
        connection
            .pragma_update(None, "application_id", 0x4750_4B47_u32)
            .unwrap();
        connection
            .pragma_update(None, "user_version", 10_400_u32)
            .unwrap();
    }

    pub(super) fn create_core_metadata(connection: &Connection) {
        connection.execute_batch(CORE_METADATA_SCHEMA).unwrap();
        connection
            .execute_batch(
                r#"INSERT INTO gpkg_spatial_ref_sys VALUES
                    ('Undefined Cartesian', -1, 'NONE', -1, 'undefined', NULL),
                    ('Undefined Geographic', 0, 'NONE', 0, 'undefined', NULL),
                    ('WGS 84', 4326, 'EPSG', 4326,
                     'GEOGCS["WGS 84",DATUM["WGS_1984",SPHEROID["WGS 84",6378137,298.257223563]],PRIMEM["Greenwich",0],UNIT["degree",0.0174532925199433],AUTHORITY["EPSG","4326"]]', NULL);"#,
            )
            .unwrap();
    }

    fn create_extensions(connection: &Connection) {
        let exists = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_list
                 WHERE schema='main' AND name='gpkg_extensions' AND type='table')",
                [],
                |row| row.get::<_, bool>(0),
            )
            .unwrap();
        if !exists {
            connection.execute_batch(EXTENSIONS_SCHEMA).unwrap();
        }
    }

    fn enable_crs_wkt_extension(connection: &Connection) {
        connection
            .execute_batch(
                "ALTER TABLE gpkg_spatial_ref_sys
                    ADD COLUMN definition_12_063 TEXT NOT NULL DEFAULT 'undefined';",
            )
            .unwrap();
        create_extensions(connection);
        connection
            .execute_batch(
                "INSERT INTO gpkg_extensions VALUES
                    ('gpkg_spatial_ref_sys', 'definition_12_063', 'gpkg_crs_wkt',
                     'https://www.geopackage.org/spec140/#extension_crs_wkt', 'read-write');
                 UPDATE gpkg_spatial_ref_sys
                    SET definition_12_063 =
                    'GEOGCRS[\"WGS 84\",DATUM[\"World Geodetic System 1984\",ELLIPSOID[\"WGS 84\",6378137,298.257223563],ID[\"EPSG\",6326]],CS[ellipsoidal,2],AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"EPSG\",4326]]'
                    WHERE srs_id=4326;",
            )
            .unwrap();
    }

    fn enable_rtree_extension(connection: &Connection) {
        enable_rtree_extension_with(
            connection,
            rtree_trigger_definitions("roads", "geom", "fid"),
        );
    }

    fn create_rtree_table(connection: &Connection) {
        connection
            .execute_batch(
                "CREATE VIRTUAL TABLE rtree_roads_geom
                 USING rtree(id, minx, maxx, miny, maxy);",
            )
            .unwrap();
    }

    fn enable_schema_extension(connection: &Connection) {
        create_extensions(connection);
        connection.execute_batch(SCHEMA_EXTENSION_SCHEMA).unwrap();
        connection
            .execute_batch(
                "INSERT INTO gpkg_extensions VALUES
                    ('gpkg_data_columns', NULL, 'gpkg_schema',
                     'https://www.geopackage.org/spec140/#extension_schema', 'read-write'),
                    ('gpkg_data_column_constraints', NULL, 'gpkg_schema',
                     'https://www.geopackage.org/spec140/#extension_schema', 'read-write');
                 INSERT INTO gpkg_data_column_constraints VALUES
                    ('lanesrange', 'range', NULL, 0, 1, 20, 1, 'lane range'),
                    ('roadclass', 'enum', 'local', NULL, NULL, NULL, NULL, 'local road'),
                    ('roadclass', 'enum', 'arterial', NULL, NULL, NULL, NULL, 'arterial road'),
                    ('yearglob', 'glob', '[1-2][0-9][0-9][0-9]', NULL, NULL, NULL, NULL, 'year');
                 INSERT INTO gpkg_data_columns VALUES
                    ('roads', 'lanes', 'lanes', 'Lane count', 'Number of lanes', NULL, 'lanesrange'),
                    ('roads', 'name', 'road_name', 'Road name', NULL, NULL, 'roadclass'),
                    ('roads', 'payload', 'payload', 'Payload', NULL,
                     'application/octet-stream; profile=\"binary\"', NULL);",
            )
            .unwrap();
    }

    fn enable_metadata_extension(connection: &Connection) {
        create_extensions(connection);
        connection.execute_batch(METADATA_EXTENSION_SCHEMA).unwrap();
        connection
            .execute_batch(
                "INSERT INTO gpkg_extensions VALUES
                    ('gpkg_metadata', NULL, 'gpkg_metadata',
                     'https://www.geopackage.org/spec140/#extension_metadata', 'read-write'),
                    ('gpkg_metadata_reference', NULL, 'gpkg_metadata',
                     'https://www.geopackage.org/spec140/#extension_metadata', 'read-write');
                 INSERT INTO gpkg_metadata
                    (id, md_scope, md_standard_uri, mime_type, metadata) VALUES
                    (1, 'dataset', 'https://example.invalid/metadata', 'application/xml', '<root/>'),
                    (2, 'feature', 'urn:example:feature', 'application/json', '{}');
                 INSERT INTO gpkg_metadata_reference VALUES
                    ('geopackage', NULL, NULL, NULL, '2024-01-01T00:00:00.000Z', 1, NULL),
                    ('table', 'roads', NULL, NULL, '2024-01-01T00:00:00.001Z', 1, NULL),
                    ('column', 'roads', 'name', NULL, '2024-01-01T00:00:00.002Z', 1, NULL),
                    ('row', 'roads', NULL, 1, '2024-01-01T00:00:00.003Z', 2, 1),
                    ('row/col', 'roads', 'lanes', 2, '2024-01-01T00:00:00.004Z', 2, 1);",
            )
            .unwrap();
    }

    fn enable_tile_metadata(connection: &Connection) {
        connection.execute_batch(TILE_METADATA_SCHEMA).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE map_tiles (
                    id INTEGER PRIMARY KEY,
                    zoom_level INTEGER NOT NULL,
                    tile_column INTEGER NOT NULL,
                    tile_row INTEGER NOT NULL,
                    tile_data BLOB NOT NULL
                 );
                 INSERT INTO gpkg_contents
                    (table_name, data_type, min_x, min_y, max_x, max_y, srs_id)
                 VALUES ('map_tiles', 'tiles', 0, 0, 256, 256, 4326);
                 INSERT INTO gpkg_tile_matrix_set
                 VALUES ('map_tiles', 4326, 0, 0, 256, 256);
                 INSERT INTO gpkg_tile_matrix
                 VALUES ('map_tiles', 0, 1, 1, 256, 256, 1, 1);",
            )
            .unwrap();
    }

    fn enable_tile_view_metadata(connection: &Connection) {
        connection.execute_batch(TILE_METADATA_SCHEMA).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE map_tile_source (
                    source_id INTEGER PRIMARY KEY,
                    id INTEGER,
                    zoom_level INTEGER,
                    tile_column INTEGER,
                    tile_row INTEGER,
                    tile_data BLOB
                 );
                 CREATE VIEW map_tiles AS
                    SELECT id, zoom_level, tile_column, tile_row, tile_data
                    FROM map_tile_source;
                 INSERT INTO gpkg_contents
                    (table_name, data_type, min_x, min_y, max_x, max_y, srs_id)
                 VALUES ('map_tiles', 'tiles', 0, 0, 256, 256, 4326);
                 INSERT INTO gpkg_tile_matrix_set
                 VALUES ('map_tiles', 4326, 0, 0, 256, 256);
                 INSERT INTO gpkg_tile_matrix
                 VALUES ('map_tiles', 0, 1, 1, 256, 256, 1, 1);",
            )
            .unwrap();
    }

    fn png_tile(width: u32, height: u32) -> Vec<u8> {
        let mut encoded = Vec::new();
        let mut configuration = png::Encoder::new(&mut encoded, width, height);
        configuration.set_color(png::ColorType::Grayscale);
        configuration.set_depth(png::BitDepth::Eight);
        let mut writer = configuration.write_header().unwrap();
        writer
            .write_image_data(&vec![0; usize::try_from(width * height).unwrap()])
            .unwrap();
        drop(writer);
        encoded
    }

    fn jpeg_tile(width: u16, height: u16) -> Vec<u8> {
        let mut encoded = Vec::new();
        jpeg_encoder::Encoder::new(&mut encoded, 90)
            .encode(
                &vec![0; usize::from(width) * usize::from(height) * 3],
                width,
                height,
                jpeg_encoder::ColorType::Rgb,
            )
            .unwrap();
        encoded
    }

    fn webp_tile(width: u32, height: u32) -> Vec<u8> {
        let mut encoded = Vec::new();
        image::codecs::webp::WebPEncoder::new_lossless(&mut encoded)
            .encode(
                &vec![0; usize::try_from(width * height * 3).unwrap()],
                width,
                height,
                image::ExtendedColorType::Rgb8,
            )
            .unwrap();
        encoded
    }

    fn structural_webp_lossless_tile(width: u16, height: u16) -> Vec<u8> {
        let width = u32::from(width) - 1;
        let height = u32::from(height) - 1;
        let header = [
            0x2f,
            u8::try_from(width & 0xff).unwrap(),
            u8::try_from(((width >> 8) & 0x3f) | ((height & 0x03) << 6)).unwrap(),
            u8::try_from((height >> 2) & 0xff).unwrap(),
            u8::try_from((height >> 10) & 0x0f).unwrap(),
        ];
        let mut encoded = b"RIFF".to_vec();
        encoded.extend_from_slice(&18_u32.to_le_bytes());
        encoded.extend_from_slice(b"WEBPVP8L");
        encoded.extend_from_slice(&5_u32.to_le_bytes());
        encoded.extend_from_slice(&header);
        encoded.push(0);
        encoded
    }

    fn enable_rtree_extension_with(connection: &Connection, definitions: Vec<(String, String)>) {
        create_extensions(connection);
        connection
            .execute_batch(
                "INSERT INTO gpkg_extensions VALUES
                    ('roads', 'geom', 'gpkg_rtree_index',
                     'https://www.geopackage.org/spec140/#extension_rtree', 'write-only');",
            )
            .unwrap();
        for (_, sql) in definitions {
            connection.execute_batch(&sql).unwrap();
        }
    }

    pub(super) fn insert_feature_metadata(
        connection: &Connection,
        table: &str,
        geometry_column: &str,
        geometry_type: &str,
    ) {
        connection
            .execute(
                "INSERT INTO gpkg_contents (table_name, data_type, srs_id)
                 VALUES (?1, 'features', 4326)",
                [table],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO gpkg_geometry_columns
                    (table_name, column_name, geometry_type_name, srs_id, z, m)
                 VALUES (?1, ?2, ?3, 4326, 0, 0)",
                params![table, geometry_column, geometry_type],
            )
            .unwrap();
    }

    #[tokio::test]
    async fn changed_database_rejects_old_schema_and_inflight_stream_never_mixes_rows() {
        use futures_util::{StreamExt, TryStreamExt};
        let (_directory, path) = fixture();
        let store = GeoPackageStore::open(&path).unwrap();
        let context = QueryContext::new("database-generation", 32);
        let query = Query {
            type_name: "roads".to_owned(),
            properties: Some(vec!["name".to_owned()]),
            predicate: None,
            bbox: None,
            sort: vec![],
            offset: 0,
            limit: Some(32),
        };
        let mut stream = store.query(&context, query.clone()).await.unwrap();
        assert!(stream.next().await.unwrap().is_ok());
        Connection::open(&path).unwrap().execute_batch("ALTER TABLE roads ADD COLUMN fresh TEXT; UPDATE roads SET name='changed', fresh='new';").unwrap();
        let rest: Vec<_> = stream.collect().await;
        assert!(rest.iter().any(Result::is_err));
        for row in rest.into_iter().filter_map(Result::ok) {
            assert_ne!(
                row.values.get("name"),
                Some(&Value::String("changed".to_owned()))
            );
        }
        assert!(store.schema(&context, "roads").await.is_err());
        assert!(store.query(&context, query.clone()).await.is_err());
        let reopened = GeoPackageStore::open(&path).unwrap();
        assert!(
            reopened
                .schema(&context, "roads")
                .await
                .unwrap()
                .attributes
                .iter()
                .any(|a| a.name == "fresh")
        );
        let rows: Vec<_> = reopened
            .query(&context, query)
            .await
            .unwrap()
            .try_collect()
            .await
            .unwrap();
        assert_eq!(rows.len(), 32);
        assert!(
            rows.iter()
                .all(|r| r.values.get("name") == Some(&Value::String("changed".to_owned())))
        );
    }

    pub(super) fn fixture() -> (tempfile::TempDir, PathBuf) {
        fixture_with_geometry_type("POINT")
    }

    fn fixture_with_geometry_type(geometry_type: &str) -> (tempfile::TempDir, PathBuf) {
        assert!(matches!(geometry_type, "POINT" | "GEOMETRY"));
        let directory = tempdir().unwrap();
        let path = directory.path().join("sample.gpkg");
        let connection = Connection::open(&path).unwrap();
        set_container_header(&connection);
        create_core_metadata(&connection);
        connection
            .execute_batch(&format!(
                "CREATE TABLE roads (fid INTEGER PRIMARY KEY, name TEXT NOT NULL, lanes INTEGER NOT NULL, observed_at DATETIME NOT NULL, active BOOLEAN, grade TINYINT, ratio FLOAT, note TEXT, payload BLOB, geom {geometry_type} NOT NULL);"
            ))
            .unwrap();
        insert_feature_metadata(&connection, "roads", "geom", geometry_type);
        let mut blob = b"GP\x00\x01\xE6\x10\x00\x00".to_vec();
        blob.extend(
            tastegeo_geometry::to_wkb(
                &tastegeo_geometry::Geometry::Point(Some(tastegeo_geometry::Coordinate::xy(
                    1.0, 2.0,
                ))),
                tastegeo_geometry::WkbOptions::default(),
                GeometryLimits::default(),
            )
            .unwrap(),
        );
        for index in 0..32 {
            connection
                .execute(
                    "INSERT INTO roads (name, lanes, observed_at, geom) VALUES (?1, ?2, ?3, ?4)",
                    params![
                        format!("main-{index}"),
                        index,
                        format!("2024-01-01T{:02}:00:00.000Z", index % 24),
                        &blob
                    ],
                )
                .unwrap();
        }
        drop(connection);
        (directory, path)
    }

    #[tokio::test]
    async fn hidden_primary_keys_preserve_resource_ids_and_reject_attribute_access() {
        use futures_util::TryStreamExt;
        let (_directory, path) = fixture();
        let store = GeoPackageStore::open(&path)
            .unwrap()
            .with_primary_keys_exposed(false);
        let context = QueryContext::new("hidden-primary-key", 2);
        let schema = store.schema(&context, "roads").await.unwrap();
        assert!(!schema.attributes.iter().any(|column| column.name == "fid"));
        assert!(
            !store.feature_types(&context).await.unwrap()[0]
                .attributes
                .iter()
                .any(|column| column.name == "fid")
        );
        let query = Query {
            type_name: "roads".to_owned(),
            properties: None,
            predicate: Some(Predicate::ResourceId("1".to_owned())),
            bbox: None,
            sort: vec![],
            offset: 0,
            limit: Some(1),
        };
        let rows: Vec<_> = store
            .query(&context, query.clone())
            .await
            .unwrap()
            .try_collect()
            .await
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, "1");
        assert!(!rows[0].values.contains_key("fid"));
        assert_eq!(
            rows[0].values.get("name"),
            Some(&Value::String("main-0".to_owned()))
        );
        let mut spatial = query.clone();
        spatial.bbox = Some((
            tastegeo_geometry::Envelope::new(0.0, 1.0, 2.0, 3.0),
            "EPSG:4326".parse().unwrap(),
        ));
        let spatial_rows: Vec<_> = store
            .query(&context, spatial)
            .await
            .unwrap()
            .try_collect()
            .await
            .unwrap();
        assert_eq!(spatial_rows, rows);
        let mut requested = query.clone();
        requested.properties = Some(vec!["fid".to_owned()]);
        assert!(store.query(&context, requested).await.is_err());
        let exposed = store.with_primary_keys_exposed(true);
        assert!(
            exposed
                .schema(&context, "roads")
                .await
                .unwrap()
                .attributes
                .iter()
                .any(|column| column.name == "fid")
        );
        let public = exposed.schema(&context, "roads").await.unwrap();
        assert!(
            public
                .attributes
                .iter()
                .find(|a| a.name == "fid")
                .unwrap()
                .nullable
        );
        assert_eq!(exposed.feature_types(&context).await.unwrap()[0], public);
        assert!(
            !exposed.schemas["roads"]
                .attributes
                .iter()
                .find(|a| a.name == "fid")
                .unwrap()
                .nullable
        );
        let rows: Vec<_> = exposed
            .query(&context, query)
            .await
            .unwrap()
            .try_collect()
            .await
            .unwrap();
        assert_eq!(rows[0].id, "1");
        assert_eq!(rows[0].values.get("fid"), Some(&Value::Int64(1)));
    }

    #[tokio::test]
    async fn explicit_not_null_primary_key_remains_required_in_public_schema() {
        use futures_util::TryStreamExt;
        let (_directory, path) = fixture();
        let connection = Connection::open(&path).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE required_keys (fid INTEGER PRIMARY KEY NOT NULL, geom POINT);
             INSERT INTO required_keys SELECT fid, geom FROM roads WHERE fid=1;",
            )
            .unwrap();
        insert_feature_metadata(&connection, "required_keys", "geom", "POINT");
        connection.execute_batch("CREATE TABLE automatic_keys(fid INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL, geom POINT);").unwrap();
        insert_feature_metadata(&connection, "automatic_keys", "geom", "POINT");
        drop(connection);
        let store = GeoPackageStore::open(&path)
            .unwrap()
            .with_primary_keys_exposed(true);
        let context = QueryContext::new("required-primary-key", 1);
        let automatic = store.schema(&context, "automatic_keys").await.unwrap();
        assert!(
            automatic
                .attributes
                .iter()
                .find(|a| a.name == "fid")
                .unwrap()
                .nullable
        );
        assert!(
            !store.schemas["automatic_keys"]
                .attributes
                .iter()
                .find(|a| a.name == "fid")
                .unwrap()
                .nullable
        );
        let schema = store.schema(&context, "required_keys").await.unwrap();
        let id = schema.attributes.iter().find(|a| a.name == "fid").unwrap();
        assert!(!id.nullable);
        assert_eq!(id.data_type, DataType::Int64);
        assert!(
            !store.schemas["required_keys"]
                .attributes
                .iter()
                .find(|a| a.name == "fid")
                .unwrap()
                .nullable
        );
        let query = Query {
            type_name: "required_keys".to_owned(),
            properties: None,
            predicate: Some(Predicate::ResourceId("1".to_owned())),
            bbox: None,
            sort: vec![],
            offset: 0,
            limit: Some(1),
        };
        let rows: Vec<_> = store
            .query(&context, query)
            .await
            .unwrap()
            .try_collect()
            .await
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, "1");
        assert_eq!(rows[0].values.get("fid"), Some(&Value::Int64(1)));
    }

    #[test]
    fn auto_increment_metadata_does_not_match_literals_or_comments() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE ordinary(fid INTEGER PRIMARY KEY NOT NULL, note TEXT DEFAULT 'AUTOINCREMENT', [AUTOINCREMENT] TEXT /* AUTOINCREMENT */);
             CREATE TABLE automatic(fid INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL);"
        ).unwrap();
        assert!(!has_auto_increment_key(&db, "ordinary").unwrap());
        assert!(has_auto_increment_key(&db, "automatic").unwrap());
        assert!(has_auto_increment_key(&db, "missing").is_err());
    }

    #[test]
    fn rejects_core_metadata_views() {
        for table in [
            "gpkg_spatial_ref_sys",
            "gpkg_contents",
            "gpkg_geometry_columns",
        ] {
            let (_directory, path) = fixture();
            let connection = Connection::open(&path).unwrap();
            connection
                .execute_batch(&format!(
                    "ALTER TABLE {table} RENAME TO {table}_backing; \
                     CREATE VIEW {table} AS SELECT * FROM {table}_backing;"
                ))
                .unwrap();
            drop(connection);
            assert!(matches!(
                GeoPackageStore::open(path),
                Err(StoreError::InvalidSchema)
            ));
        }
    }

    #[test]
    fn rejects_core_metadata_column_and_constraint_drift() {
        let replacements = [
            ("srs_name TEXT NOT NULL", "other_name TEXT NOT NULL"),
            ("srs_name TEXT NOT NULL", "srs_name BLOB NOT NULL"),
            ("data_type TEXT NOT NULL", "data_type TEXT"),
            (
                "table_name TEXT NOT NULL PRIMARY KEY",
                "table_name TEXT NOT NULL",
            ),
            ("identifier TEXT UNIQUE", "identifier TEXT"),
            ("description TEXT DEFAULT ''", "description TEXT"),
            (
                "last_change DATETIME NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))",
                "last_change DATETIME NOT NULL",
            ),
            (
                "            CONSTRAINT uk_gc_table_name UNIQUE (table_name),\n",
                "",
            ),
            (
                "            srs_id INTEGER,\n            CONSTRAINT fk_gc_r_srs_id FOREIGN KEY (srs_id)\n                REFERENCES gpkg_spatial_ref_sys(srs_id)\n",
                "            srs_id INTEGER\n",
            ),
            (
                "            CONSTRAINT fk_gc_tn FOREIGN KEY (table_name)\n                REFERENCES gpkg_contents(table_name),\n",
                "",
            ),
            (
                "            CONSTRAINT fk_gc_srs FOREIGN KEY (srs_id)\n                REFERENCES gpkg_spatial_ref_sys(srs_id)\n",
                "            CONSTRAINT fk_gc_srs FOREIGN KEY (srs_id)\n                REFERENCES gpkg_contents(table_name)\n",
            ),
        ];
        for (needle, replacement) in replacements {
            assert!(CORE_METADATA_SCHEMA.contains(needle), "{needle}");
            let connection = Connection::open_in_memory().unwrap();
            connection
                .execute_batch(&CORE_METADATA_SCHEMA.replacen(needle, replacement, 1))
                .unwrap();
            assert_eq!(
                validate_core_table_definitions(&connection),
                Err(StoreError::InvalidSchema),
                "{needle}"
            );
        }
        let explicit_not_null = Connection::open_in_memory().unwrap();
        explicit_not_null
            .execute_batch(&CORE_METADATA_SCHEMA.replacen(
                "srs_id INTEGER PRIMARY KEY",
                "srs_id INTEGER NOT NULL PRIMARY KEY",
                1,
            ))
            .unwrap();
        assert_eq!(validate_core_table_definitions(&explicit_not_null), Ok(()));
        let timestamp = "strftime('%Y-%m-%dT%H:%M:%fZ','now')";
        assert!(default_matches(
            Some("STRFTIME('%Y-%m-%dT%H:%M:%fZ', 'now')"),
            Some(timestamp)
        ));
        assert!(!default_matches(
            Some("strftime('%y-%m-%dT%H:%M:%fZ','now')"),
            Some(timestamp)
        ));
    }

    #[test]
    fn validates_all_required_core_srs_records() {
        let connection = Connection::open_in_memory().unwrap();
        create_core_metadata(&connection);
        assert_eq!(validate_required_srs_records(&connection), Ok(()));
        connection
            .execute(
                "UPDATE gpkg_spatial_ref_sys SET definition='invalid' WHERE srs_id=-1",
                [],
            )
            .unwrap();
        assert_eq!(
            validate_required_srs_records(&connection),
            Err(StoreError::InvalidSchema)
        );

        let missing = Connection::open_in_memory().unwrap();
        missing.execute_batch(CORE_METADATA_SCHEMA).unwrap();
        missing
            .execute(
                r#"INSERT INTO gpkg_spatial_ref_sys VALUES
                 ('WGS 84', 4326, 'EPSG', 4326,
                  'GEOGCS["WGS 84",DATUM["WGS_1984",SPHEROID["WGS 84",6378137,298.257223563]],PRIMEM["Greenwich",0],UNIT["degree",0.0174532925199433],AUTHORITY["EPSG","4326"]]', NULL)"#,
                [],
            )
            .unwrap();
        assert_eq!(
            validate_required_srs_records(&missing),
            Err(StoreError::InvalidSchema)
        );
    }

    #[test]
    fn rejects_invalid_feature_contents_type_and_timestamp() {
        let (_directory, timestamp_path) = fixture();
        let connection = Connection::open(&timestamp_path).unwrap();
        connection
            .execute(
                "UPDATE gpkg_contents SET last_change='2024-01-01T00:00:00+00:00'",
                [],
            )
            .unwrap();
        drop(connection);
        assert!(matches!(
            GeoPackageStore::open(timestamp_path),
            Err(StoreError::InvalidSchema)
        ));

        let (_directory, type_path) = fixture();
        let connection = Connection::open(&type_path).unwrap();
        connection
            .execute("UPDATE gpkg_contents SET data_type='Features'", [])
            .unwrap();
        drop(connection);
        assert!(matches!(
            GeoPackageStore::open(type_path),
            Err(StoreError::InvalidSchema)
        ));
    }

    #[test]
    fn validates_all_contents_rows_before_feature_publication() {
        let (_directory, valid_path) = fixture();
        let connection = Connection::open(&valid_path).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE attributes_data (fid INTEGER PRIMARY KEY, value TEXT);
                 CREATE VIEW extension_view AS SELECT fid, value FROM attributes_data;
                 INSERT INTO gpkg_contents (table_name, data_type, srs_id)
                    VALUES ('attributes_data', 'attributes', NULL);
                 INSERT INTO gpkg_contents (table_name, data_type, srs_id)
                    VALUES ('extension_view', 'vendor_custom', 4326);",
            )
            .unwrap();
        drop(connection);
        assert!(GeoPackageStore::open(valid_path).is_ok());

        for mutation in [
            "INSERT INTO gpkg_contents (table_name, data_type, srs_id) VALUES ('missing_data', 'attributes', NULL)",
            "CREATE TABLE bad_time (fid INTEGER PRIMARY KEY); INSERT INTO gpkg_contents (table_name, data_type, last_change, srs_id) VALUES ('bad_time', 'attributes', '2024-01-01T00:00:00+00:00', NULL)",
            "CREATE TABLE bad_srs (fid INTEGER PRIMARY KEY); INSERT INTO gpkg_contents (table_name, data_type, srs_id) VALUES ('bad_srs', 'attributes', 999999)",
            "CREATE TABLE bad_type (fid INTEGER PRIMARY KEY); INSERT INTO gpkg_contents (table_name, data_type, srs_id) VALUES ('bad_type', 'Attributes', NULL)",
            "CREATE TABLE empty_type (fid INTEGER PRIMARY KEY); INSERT INTO gpkg_contents (table_name, data_type, srs_id) VALUES ('empty_type', '', NULL)",
        ] {
            let (_directory, path) = fixture();
            let connection = Connection::open(&path).unwrap();
            connection
                .pragma_update(None, "foreign_keys", false)
                .unwrap();
            connection.execute_batch(mutation).unwrap();
            drop(connection);
            assert!(
                matches!(GeoPackageStore::open(path), Err(StoreError::InvalidSchema)),
                "{mutation}"
            );
        }
    }

    #[test]
    fn rejects_excessive_contents_count_and_metadata_width() {
        let mut connection = Connection::open_in_memory().unwrap();
        create_core_metadata(&connection);
        let transaction = connection.transaction().unwrap();
        for index in 0..=MAX_CONTENT_ROWS {
            let table = format!("content_{index}");
            transaction
                .execute_batch(&format!("CREATE TABLE {table} (fid INTEGER PRIMARY KEY);"))
                .unwrap();
            transaction
                .execute(
                    "INSERT INTO gpkg_contents (table_name, data_type, srs_id)
                     VALUES (?1, 'attributes', NULL)",
                    [&table],
                )
                .unwrap();
        }
        transaction.commit().unwrap();
        assert_eq!(
            validate_contents_rows(&connection),
            Err(StoreError::InvalidSchema)
        );

        for data_type in ["x".repeat(257), "vendor\ncustom".to_owned()] {
            let (_directory, path) = fixture();
            let connection = Connection::open(&path).unwrap();
            connection
                .execute_batch("CREATE TABLE extra_content (fid INTEGER PRIMARY KEY);")
                .unwrap();
            connection
                .execute(
                    "INSERT INTO gpkg_contents (table_name, data_type, srs_id)
                     VALUES ('extra_content', ?1, NULL)",
                    [&data_type],
                )
                .unwrap();
            drop(connection);
            assert!(matches!(
                GeoPackageStore::open(path),
                Err(StoreError::InvalidSchema)
            ));
        }
    }

    #[test]
    fn validates_attribute_table_and_view_contracts() {
        let (_directory, path) = fixture();
        let connection = Connection::open(&path).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE observations (
                    observation_id INTEGER PRIMARY KEY,
                    enabled BOOLEAN,
                    quality TINYINT,
                    sample_count SMALLINT,
                    sequence MEDIUMINT,
                    measured REAL,
                    observed_on DATE,
                    observed_at DATETIME,
                    label TEXT(64),
                    payload BLOB(1024)
                 );
                 CREATE VIEW observation_view AS
                    SELECT observation_id, label FROM observations;
                 INSERT INTO observations
                    (observation_id, enabled, quality, sample_count, sequence,
                     measured, observed_on, observed_at, label, payload)
                 VALUES
                    (1, 1, 100, 1000, 100000, 1.5,
                     '2024-01-01', '2024-01-01T00:00:00.000Z', 'sample', x'00');
                 INSERT INTO gpkg_contents (table_name, data_type, srs_id) VALUES
                    ('observations', 'attributes', NULL),
                    ('observation_view', 'attributes', NULL);",
            )
            .unwrap();
        assert_eq!(validate_attribute_tables(&connection), Ok(()));
        drop(connection);
        assert!(GeoPackageStore::open(path).is_ok());
    }

    #[tokio::test]
    async fn publishes_and_queries_bounded_attribute_tables_and_views() {
        use futures_util::TryStreamExt;

        let (_directory, path) = fixture();
        let connection = Connection::open(&path).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE observations (
                    observation_id INTEGER PRIMARY KEY,
                    enabled BOOLEAN NOT NULL,
                    measured DOUBLE,
                    label TEXT(3) NOT NULL,
                    payload BLOB(3) NOT NULL
                 );
                 INSERT INTO observations VALUES
                    (1, 1, 1.5, 'first', X'01020304'),
                    (2, 0, 2.5, 'second', X'05060708');
                 CREATE VIEW observation_view AS
                    SELECT observation_id, label FROM observations;
                 INSERT INTO gpkg_contents (table_name, data_type, srs_id) VALUES
                    ('observations', 'attributes', NULL),
                    ('observation_view', 'attributes', NULL);",
            )
            .unwrap();
        drop(connection);

        let store = GeoPackageStore::open(path).unwrap();
        let context = QueryContext::new("gpkg-attributes", 2);
        let schemas = store.feature_types(&context).await.unwrap();
        let observations = schemas
            .iter()
            .find(|schema| schema.name == "observations")
            .unwrap();
        assert_eq!(observations.geometry_attribute, None);
        assert_eq!(observations.crs, None);
        assert!(
            schemas
                .iter()
                .any(|schema| schema.name == "observation_view")
        );

        let features = store
            .query(
                &context,
                Query {
                    type_name: "observations".to_owned(),
                    properties: Some(vec![
                        "label".to_owned(),
                        "measured".to_owned(),
                        "payload".to_owned(),
                    ]),
                    predicate: Some(Predicate::Compare {
                        property: "enabled".to_owned(),
                        operator: Comparison::Equal,
                        literal: Literal::Boolean(false),
                    }),
                    bbox: None,
                    sort: vec![tastegeo_datastore_api::SortBy {
                        property: "measured".to_owned(),
                        direction: SortDirection::Descending,
                    }],
                    offset: 0,
                    limit: Some(1),
                },
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(features.len(), 1);
        assert_eq!(features[0].id, "2");
        assert_eq!(
            features[0].values["label"],
            Value::String("second".to_owned())
        );
        assert_eq!(features[0].values["measured"], Value::Float64(2.5));
        assert_eq!(
            features[0].values["payload"],
            Value::Binary(vec![5, 6, 7, 8])
        );

        let view = store
            .query(
                &context,
                Query {
                    type_name: "observation_view".to_owned(),
                    properties: None,
                    predicate: Some(Predicate::ResourceId("1".to_owned())),
                    bbox: None,
                    sort: Vec::new(),
                    offset: 0,
                    limit: Some(1),
                },
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(view.len(), 1);
        assert_eq!(view[0].id, "1");
        assert_eq!(view[0].values["label"], Value::String("first".to_owned()));
    }

    #[test]
    fn rejects_invalid_attribute_table_definitions() {
        for definition in [
            "CREATE TABLE subject (id TEXT PRIMARY KEY, value TEXT)",
            "CREATE TABLE subject (id INTEGER, value TEXT)",
            "CREATE TABLE subject (id INTEGER, part INTEGER, PRIMARY KEY (id, part))",
            "CREATE TABLE subject (id INTEGER PRIMARY KEY, value VARCHAR(20))",
            "CREATE TABLE subject (id INTEGER PRIMARY KEY) WITHOUT ROWID",
        ] {
            let (_directory, path) = fixture();
            let connection = Connection::open(&path).unwrap();
            connection.execute_batch(definition).unwrap();
            connection
                .execute(
                    "INSERT INTO gpkg_contents (table_name, data_type, srs_id)
                     VALUES ('subject', 'attributes', NULL)",
                    [],
                )
                .unwrap();
            drop(connection);
            assert!(
                matches!(GeoPackageStore::open(path), Err(StoreError::InvalidSchema)),
                "{definition}"
            );
        }
    }

    #[test]
    fn rejects_invalid_attribute_view_keys() {
        for setup in [
            "CREATE TABLE source (id INTEGER PRIMARY KEY, value TEXT);
             INSERT INTO source VALUES (1, 'a'), (2, 'b');
             CREATE VIEW subject AS SELECT value, id FROM source",
            "CREATE TABLE source (row_id INTEGER PRIMARY KEY, id INTEGER, value TEXT);
             INSERT INTO source VALUES (1, 7, 'a'), (2, 7, 'b');
             CREATE VIEW subject AS SELECT id, value FROM source",
            "CREATE TABLE source (row_id INTEGER PRIMARY KEY, id INTEGER, value TEXT);
             INSERT INTO source VALUES (1, NULL, 'a');
             CREATE VIEW subject AS SELECT id, value FROM source",
            "CREATE TABLE source (id TEXT PRIMARY KEY, value TEXT);
             INSERT INTO source VALUES ('1', 'a');
             CREATE VIEW subject AS SELECT id, value FROM source",
        ] {
            let (_directory, path) = fixture();
            let connection = Connection::open(&path).unwrap();
            connection.execute_batch(setup).unwrap();
            connection
                .execute(
                    "INSERT INTO gpkg_contents (table_name, data_type, srs_id)
                     VALUES ('subject', 'attributes', NULL)",
                    [],
                )
                .unwrap();
            drop(connection);
            assert!(
                matches!(GeoPackageStore::open(path), Err(StoreError::InvalidSchema)),
                "{setup}"
            );
        }
    }

    #[test]
    fn rejects_excessive_attribute_rows_and_columns() {
        let (_directory, path) = fixture();
        let connection = Connection::open(&path).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE subject (id INTEGER PRIMARY KEY);
                 INSERT INTO gpkg_contents (table_name, data_type, srs_id)
                    VALUES ('subject', 'attributes', NULL);
                 WITH RECURSIVE rows(value) AS (
                    SELECT 1 UNION ALL SELECT value + 1 FROM rows WHERE value <= 100000
                 ) INSERT INTO subject SELECT value FROM rows;",
            )
            .unwrap();
        drop(connection);
        assert!(matches!(
            GeoPackageStore::open(path),
            Err(StoreError::InvalidSchema)
        ));

        let (_directory, path) = fixture();
        let connection = Connection::open(&path).unwrap();
        let columns = (0..MAX_ATTRIBUTES)
            .map(|index| format!("value_{index} TEXT"))
            .collect::<Vec<_>>()
            .join(", ");
        connection
            .execute_batch(&format!(
                "CREATE TABLE subject (id INTEGER PRIMARY KEY, {columns});
                 INSERT INTO gpkg_contents (table_name, data_type, srs_id)
                    VALUES ('subject', 'attributes', NULL);"
            ))
            .unwrap();
        drop(connection);
        assert!(matches!(
            GeoPackageStore::open(path),
            Err(StoreError::InvalidSchema)
        ));
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn validates_tile_matrix_set_and_zoom_metadata_contracts() {
        let (_directory, valid_path) = fixture();
        let connection = Connection::open(&valid_path).unwrap();
        enable_tile_metadata(&connection);
        connection
            .execute(
                "INSERT INTO gpkg_tile_matrix VALUES
                 ('map_tiles', 1, 2, 2, 256, 256, 0.5, 0.5)",
                [],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO map_tiles VALUES (1, 0, 0, 0, ?1)",
                [png_tile(256, 256)],
            )
            .unwrap();
        drop(connection);
        assert!(GeoPackageStore::open(valid_path).is_ok());

        for mutation in [
            "DELETE FROM gpkg_tile_matrix_set",
            "UPDATE gpkg_tile_matrix_set SET srs_id=0",
            "UPDATE gpkg_tile_matrix_set SET max_x=min_x",
            "UPDATE gpkg_tile_matrix SET zoom_level=-1",
            "UPDATE gpkg_tile_matrix SET matrix_width=0",
            "UPDATE gpkg_tile_matrix SET tile_height=0",
            "UPDATE gpkg_tile_matrix SET pixel_x_size=0",
            "UPDATE gpkg_tile_matrix SET pixel_y_size=-1",
            "UPDATE gpkg_tile_matrix SET matrix_width=2",
            "INSERT INTO gpkg_tile_matrix VALUES ('map_tiles', 1, 2, 2, 256, 256, 2, 2)",
            "ALTER TABLE gpkg_tile_matrix ADD COLUMN extra TEXT",
            "ALTER TABLE map_tiles RENAME COLUMN tile_data TO payload",
            "INSERT INTO map_tiles VALUES (1, 1, 0, 0, X'00')",
            "INSERT INTO map_tiles VALUES (1, 0, -1, 0, X'00')",
            "INSERT INTO map_tiles VALUES (1, 0, 1, 0, X'00')",
            "INSERT INTO map_tiles VALUES (1, 0, 0, 1, X'00')",
            "INSERT INTO map_tiles VALUES (1, 0, 0, 0, 'not-a-blob')",
            "INSERT INTO map_tiles VALUES (1, 0, 0, 0, X'')",
            "INSERT INTO map_tiles VALUES (1, 0, 0, 0, zeroblob(16777217))",
            "INSERT INTO map_tiles VALUES (1, 0, 0, 0, X'00'); INSERT INTO map_tiles VALUES (2, 0, 0, 0, X'00')",
        ] {
            let (_directory, path) = fixture();
            let connection = Connection::open(&path).unwrap();
            enable_tile_metadata(&connection);
            connection.execute_batch(mutation).unwrap();
            drop(connection);
            assert!(
                matches!(GeoPackageStore::open(path), Err(StoreError::InvalidSchema)),
                "{mutation}"
            );
        }

        let (_directory, orphan_path) = fixture();
        let connection = Connection::open(&orphan_path).unwrap();
        enable_tile_metadata(&connection);
        connection
            .pragma_update(None, "foreign_keys", false)
            .unwrap();
        connection
            .execute("UPDATE gpkg_tile_matrix SET table_name='missing_tiles'", [])
            .unwrap();
        drop(connection);
        assert!(matches!(
            GeoPackageStore::open(orphan_path),
            Err(StoreError::InvalidSchema)
        ));

        let (_directory, excessive_path) = fixture();
        let mut connection = Connection::open(&excessive_path).unwrap();
        enable_tile_metadata(&connection);
        let transaction = connection.transaction().unwrap();
        for zoom in 1..=MAX_TILE_MATRIX_ROWS {
            transaction
                .execute(
                    "INSERT INTO gpkg_tile_matrix VALUES
                     ('map_tiles', ?1, 1, 1, 256, 256, 1, 1)",
                    [i64::try_from(zoom).unwrap()],
                )
                .unwrap();
        }
        transaction.commit().unwrap();
        drop(connection);
        assert!(matches!(
            GeoPackageStore::open(excessive_path),
            Err(StoreError::InvalidSchema)
        ));

        let (_directory, excessive_tiles_path) = fixture();
        let connection = Connection::open(&excessive_tiles_path).unwrap();
        enable_tile_metadata(&connection);
        connection
            .execute_batch(
                "UPDATE gpkg_tile_matrix
                    SET matrix_width=100001, tile_width=1,
                        pixel_x_size=256.0/100001.0;
                 WITH RECURSIVE counter(value) AS (
                    VALUES(0) UNION ALL
                    SELECT value+1 FROM counter WHERE value<100000
                 )
                 INSERT INTO map_tiles
                    SELECT value+1, 0, value, 0, X'00' FROM counter;",
            )
            .unwrap();
        drop(connection);
        assert!(matches!(
            GeoPackageStore::open(excessive_tiles_path),
            Err(StoreError::InvalidSchema)
        ));
    }

    #[test]
    fn validates_png_jpeg_and_registered_webp_tile_payloads() {
        for payload in [png_tile(256, 256), jpeg_tile(256, 256)] {
            let (_directory, path) = fixture();
            let connection = Connection::open(&path).unwrap();
            enable_tile_metadata(&connection);
            connection
                .execute("INSERT INTO map_tiles VALUES (1, 0, 0, 0, ?1)", [payload])
                .unwrap();
            drop(connection);
            assert!(GeoPackageStore::open(path).is_ok());
        }

        let (_directory, webp_path) = fixture();
        let connection = Connection::open(&webp_path).unwrap();
        enable_tile_metadata(&connection);
        create_extensions(&connection);
        connection
            .execute_batch(
                "INSERT INTO gpkg_extensions VALUES
                    ('map_tiles', 'tile_data', 'gpkg_webp',
                     'https://www.geopackage.org/spec140/#extension_tiles_encoding_webp',
                     'read-write');",
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO map_tiles VALUES (1, 0, 0, 0, ?1)",
                [webp_tile(256, 256)],
            )
            .unwrap();
        drop(connection);
        assert!(GeoPackageStore::open(webp_path).is_ok());

        let (_directory, invalid_webp_path) = fixture();
        let connection = Connection::open(&invalid_webp_path).unwrap();
        enable_tile_metadata(&connection);
        create_extensions(&connection);
        connection
            .execute_batch(
                "INSERT INTO gpkg_extensions VALUES
                    ('map_tiles', 'tile_data', 'gpkg_webp',
                     'https://www.geopackage.org/spec140/#extension_tiles_encoding_webp',
                     'read-write');",
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO map_tiles VALUES (1, 0, 0, 0, ?1)",
                [structural_webp_lossless_tile(1, 1)],
            )
            .unwrap();
        drop(connection);
        assert!(matches!(
            GeoPackageStore::open(invalid_webp_path),
            Err(StoreError::InvalidSchema)
        ));

        for declaration in [
            "('roads', 'geom', 'gpkg_webp', 'Extension Title: WebP', 'read-write')",
            "('map_tiles', 'zoom_level', 'gpkg_webp', 'Extension Title: WebP', 'read-write')",
            "('map_tiles', 'tile_data', 'gpkg_webp', 'Extension Title: WebP', 'write-only')",
        ] {
            let (_directory, path) = fixture();
            let connection = Connection::open(&path).unwrap();
            enable_tile_metadata(&connection);
            create_extensions(&connection);
            connection
                .execute_batch(&format!(
                    "INSERT INTO gpkg_extensions VALUES {declaration};"
                ))
                .unwrap();
            drop(connection);
            assert!(matches!(
                GeoPackageStore::open(path),
                Err(StoreError::InvalidSchema)
            ));
        }

        for payload in [
            b"\x89PNG\r\n\x1a\ntruncated".to_vec(),
            jpeg_tile(1, 1),
            structural_webp_lossless_tile(256, 256),
        ] {
            let (_directory, path) = fixture();
            let connection = Connection::open(&path).unwrap();
            enable_tile_metadata(&connection);
            connection
                .execute("INSERT INTO map_tiles VALUES (1, 0, 0, 0, ?1)", [payload])
                .unwrap();
            drop(connection);
            assert!(matches!(
                GeoPackageStore::open(path),
                Err(StoreError::InvalidSchema)
            ));
        }
    }

    #[test]
    fn requires_zoom_other_registration_for_non_factor_two_intervals() {
        let create_irregular_zoom = |connection: &Connection| {
            connection
                .execute(
                    "INSERT INTO map_tiles VALUES (1, 0, 0, 0, ?1)",
                    [png_tile(256, 256)],
                )
                .unwrap();
            connection
                .execute_batch(
                    "INSERT INTO gpkg_tile_matrix VALUES
                        ('map_tiles', 1, 4, 4, 256, 256, 0.25, 0.25);",
                )
                .unwrap();
        };

        let (_directory, missing_path) = fixture();
        let connection = Connection::open(&missing_path).unwrap();
        enable_tile_metadata(&connection);
        create_irregular_zoom(&connection);
        drop(connection);
        assert!(matches!(
            GeoPackageStore::open(missing_path),
            Err(StoreError::InvalidSchema)
        ));

        let (_directory, registered_path) = fixture();
        let connection = Connection::open(&registered_path).unwrap();
        enable_tile_metadata(&connection);
        create_irregular_zoom(&connection);
        create_extensions(&connection);
        connection
            .execute_batch(
                "INSERT INTO gpkg_extensions VALUES
                    ('map_tiles', 'tile_data', 'gpkg_zoom_other',
                     'https://www.geopackage.org/spec140/#extension_zoom_other',
                     'read-write');",
            )
            .unwrap();
        drop(connection);
        assert!(GeoPackageStore::open(registered_path).is_ok());

        for declaration in [
            "('roads', 'geom', 'gpkg_zoom_other', 'Extension Title: Zoom', 'read-write')",
            "('map_tiles', 'zoom_level', 'gpkg_zoom_other', 'Extension Title: Zoom', 'read-write')",
            "('map_tiles', 'tile_data', 'gpkg_zoom_other', 'Extension Title: Zoom', 'write-only')",
        ] {
            let (_directory, path) = fixture();
            let connection = Connection::open(&path).unwrap();
            enable_tile_metadata(&connection);
            create_extensions(&connection);
            connection
                .execute_batch(&format!(
                    "INSERT INTO gpkg_extensions VALUES {declaration};"
                ))
                .unwrap();
            drop(connection);
            assert!(matches!(
                GeoPackageStore::open(path),
                Err(StoreError::InvalidSchema)
            ));
        }
    }

    #[test]
    fn validates_tile_view_key_like_column_and_rows() {
        let (_directory, valid_path) = fixture();
        let connection = Connection::open(&valid_path).unwrap();
        enable_tile_view_metadata(&connection);
        connection
            .execute(
                "INSERT INTO map_tile_source VALUES (1, 7, 0, 0, 0, ?1)",
                [png_tile(256, 256)],
            )
            .unwrap();
        drop(connection);
        assert!(GeoPackageStore::open(valid_path).is_ok());

        let (_directory, duplicate_path) = fixture();
        let connection = Connection::open(&duplicate_path).unwrap();
        enable_tile_view_metadata(&connection);
        connection
            .execute_batch(
                "INSERT INTO gpkg_tile_matrix VALUES
                    ('map_tiles', 1, 2, 2, 256, 256, 0.5, 0.5);",
            )
            .unwrap();
        for (source_id, zoom) in [(1, 0), (2, 1)] {
            connection
                .execute(
                    "INSERT INTO map_tile_source VALUES (?1, 7, ?2, 0, 0, ?3)",
                    params![source_id, zoom, png_tile(256, 256)],
                )
                .unwrap();
        }
        drop(connection);
        assert!(matches!(
            GeoPackageStore::open(duplicate_path),
            Err(StoreError::InvalidSchema)
        ));

        for key in [SqlValue::Text("key".to_owned()), SqlValue::Null] {
            let (_directory, path) = fixture();
            let connection = Connection::open(&path).unwrap();
            enable_tile_view_metadata(&connection);
            connection
                .execute(
                    "INSERT INTO map_tile_source VALUES (1, ?1, 0, 0, 0, ?2)",
                    params![key, png_tile(256, 256)],
                )
                .unwrap();
            drop(connection);
            assert!(matches!(
                GeoPackageStore::open(path),
                Err(StoreError::InvalidSchema)
            ));
        }
    }

    #[test]
    fn rejects_tile_metadata_definition_drift_and_partial_objects() {
        for (needle, replacement) in [
            ("srs_id INTEGER NOT NULL,", "srs_id TEXT NOT NULL,"),
            ("min_x DOUBLE NOT NULL,", "min_x DOUBLE,"),
            (
                "            CONSTRAINT fk_gtms_srs FOREIGN KEY (srs_id)\n                REFERENCES gpkg_spatial_ref_sys(srs_id)\n",
                "            CONSTRAINT fk_gtms_srs FOREIGN KEY (srs_id)\n                REFERENCES gpkg_contents(table_name)\n",
            ),
            (
                "            CONSTRAINT fk_tmm_table_name FOREIGN KEY (table_name)\n                REFERENCES gpkg_contents(table_name)\n",
                "            CONSTRAINT fk_tmm_table_name FOREIGN KEY (table_name)\n                REFERENCES gpkg_spatial_ref_sys(srs_id)\n",
            ),
        ] {
            assert!(TILE_METADATA_SCHEMA.contains(needle), "{needle}");
            let connection = Connection::open_in_memory().unwrap();
            connection
                .pragma_update(None, "foreign_keys", false)
                .unwrap();
            create_core_metadata(&connection);
            connection
                .execute_batch(
                    "CREATE TABLE map_tiles (
                        id INTEGER PRIMARY KEY, zoom_level INTEGER NOT NULL,
                        tile_column INTEGER NOT NULL, tile_row INTEGER NOT NULL,
                        tile_data BLOB NOT NULL);
                     INSERT INTO gpkg_contents
                        (table_name, data_type, min_x, min_y, max_x, max_y, srs_id)
                     VALUES ('map_tiles', 'tiles', 0, 0, 256, 256, 4326);",
                )
                .unwrap();
            connection
                .execute_batch(&TILE_METADATA_SCHEMA.replacen(needle, replacement, 1))
                .unwrap();
            connection
                .execute_batch(
                    "INSERT INTO gpkg_tile_matrix_set
                        (table_name, srs_id, min_x, min_y, max_x, max_y)
                     VALUES ('map_tiles', 4326, 0, 0, 256, 256);
                     INSERT INTO gpkg_tile_matrix VALUES
                        ('map_tiles', 0, 1, 1, 256, 256, 1, 1);",
                )
                .unwrap();
            assert_eq!(
                validate_tile_metadata(&connection),
                Err(StoreError::InvalidSchema),
                "{needle}"
            );
        }

        for remaining_object in ["gpkg_tile_matrix_set", "gpkg_tile_matrix"] {
            let connection = Connection::open_in_memory().unwrap();
            create_core_metadata(&connection);
            connection.execute_batch(TILE_METADATA_SCHEMA).unwrap();
            let other = if remaining_object == "gpkg_tile_matrix_set" {
                "gpkg_tile_matrix"
            } else {
                "gpkg_tile_matrix_set"
            };
            connection
                .execute_batch(&format!("DROP TABLE {other}"))
                .unwrap();
            assert_eq!(
                validate_tile_metadata(&connection),
                Err(StoreError::InvalidSchema)
            );
        }
    }

    #[test]
    fn validates_optional_extension_table_and_rows() {
        assert!(valid_extension_name("gpkg_geom_CURVE"));
        assert!(!valid_extension_name("gpkg_geom_UNKNOWN"));
        let (_directory, path) = fixture();
        let connection = Connection::open(&path).unwrap();
        create_extensions(&connection);
        connection
            .execute_batch(
                "CREATE TABLE acme_data (value TEXT);
                 INSERT INTO gpkg_extensions VALUES
                    ('acme_data', NULL, 'acme_table', 'Extension Title: ACME', 'read-write'),
                    ('ROADS', 'GEOM', 'acme_writer',
                     'https://example.invalid/extensions/writer', 'write-only');",
            )
            .unwrap();
        drop(connection);
        assert!(GeoPackageStore::open(path).is_ok());

        for mutation in [
            "INSERT INTO gpkg_extensions VALUES (NULL, 'geom', 'acme_column', 'Extension Title', 'read-write')",
            "INSERT INTO gpkg_extensions VALUES (NULL, NULL, 'acme_package', 'Extension Title', 'read-write')",
            "INSERT INTO gpkg_extensions VALUES ('roads', 'geom', 'acme_reader', 'Extension Title', 'read-write')",
            "INSERT INTO gpkg_extensions VALUES ('gpkg_contents', 'data_type', 'acme_core', 'Extension Title', 'read-write')",
            "INSERT INTO gpkg_extensions VALUES ('missing', NULL, 'acme_table', 'Extension Title', 'read-write')",
            "INSERT INTO gpkg_extensions VALUES ('roads', 'missing', 'acme_column', 'Extension Title', 'read-write')",
            "INSERT INTO gpkg_extensions VALUES (NULL, NULL, 'invalid', 'Extension Title', 'read-write')",
            "INSERT INTO gpkg_extensions VALUES (NULL, NULL, 'bad-author_name', 'Extension Title', 'read-write')",
            "INSERT INTO gpkg_extensions VALUES (NULL, NULL, 'gpkg_unknown', 'Extension Title', 'read-write')",
            "INSERT INTO gpkg_extensions VALUES (NULL, NULL, 'gpkg_geom_curve', 'Extension Title', 'read-write')",
            "INSERT INTO gpkg_extensions VALUES (NULL, NULL, 'gpkg_geom_UNKNOWN', 'Extension Title', 'read-write')",
            "INSERT INTO gpkg_extensions VALUES (NULL, NULL, 'acme_empty', '', 'read-write')",
            "INSERT INTO gpkg_extensions VALUES (NULL, NULL, 'acme_reference', 'not a document reference', 'read-write')",
            "INSERT INTO gpkg_extensions VALUES (NULL, NULL, 'acme_control', 'Extension Title
', 'read-write')",
            "INSERT INTO gpkg_extensions VALUES (NULL, NULL, 'acme_scope', 'Extension Title', 'Read-write')",
            "INSERT INTO gpkg_extensions VALUES (NULL, NULL, 'acme_duplicate', 'Extension Title', 'read-write'); INSERT INTO gpkg_extensions VALUES (NULL, NULL, 'acme_duplicate', 'Extension Title', 'read-write')",
        ] {
            let (_directory, path) = fixture();
            let connection = Connection::open(&path).unwrap();
            create_extensions(&connection);
            connection.execute_batch(mutation).unwrap();
            drop(connection);
            assert!(
                matches!(GeoPackageStore::open(path), Err(StoreError::InvalidSchema)),
                "{mutation}"
            );
        }
    }

    #[test]
    fn rejects_extension_declared_attribute_types_without_a_supported_reader() {
        for scope in ["read-write", "write-only"] {
            let (_directory, path) = fixture();
            let connection = Connection::open(&path).unwrap();
            create_extensions(&connection);
            connection
                .execute_batch("ALTER TABLE roads ADD COLUMN rating ACME_SCORE")
                .unwrap();
            connection
                .execute(
                    "INSERT INTO gpkg_extensions VALUES
                        ('roads', 'rating', 'acme_score', 'Extension Title: ACME score', ?1)",
                    [scope],
                )
                .unwrap();
            drop(connection);
            assert!(matches!(
                GeoPackageStore::open(path),
                Err(StoreError::InvalidSchema)
            ));
        }
    }

    #[test]
    fn custom_named_rtree_is_ignored_and_cannot_satisfy_standard_registration() {
        let (_directory, path) = fixture();
        let connection = Connection::open(&path).unwrap();
        connection
            .execute_batch(
                "CREATE VIRTUAL TABLE roads_geom_custom
                 USING rtree(id, minx, maxx, miny, maxy);
                 INSERT INTO roads_geom_custom VALUES (1, 127, 127, 37, 37);",
            )
            .unwrap();
        drop(connection);
        let store = GeoPackageStore::open(path).unwrap();
        assert!(store.rtree_hints.is_empty());

        let (_directory, declared_path) = fixture();
        let connection = Connection::open(&declared_path).unwrap();
        create_extensions(&connection);
        connection
            .execute_batch(
                "CREATE VIRTUAL TABLE roads_geom_custom
                 USING rtree(id, minx, maxx, miny, maxy);
                 INSERT INTO gpkg_extensions VALUES
                    ('roads', 'geom', 'gpkg_rtree_index',
                     'https://www.geopackage.org/spec140/#extension_rtree', 'write-only');",
            )
            .unwrap();
        drop(connection);
        assert!(matches!(
            GeoPackageStore::open(declared_path),
            Err(StoreError::InvalidSchema)
        ));
    }

    #[test]
    fn validates_declared_rtree_extension_objects_and_triggers() {
        let (_directory, path) = fixture();
        let connection = Connection::open(&path).unwrap();
        create_rtree_table(&connection);
        enable_rtree_extension(&connection);
        drop(connection);
        assert!(GeoPackageStore::open(path).is_ok());

        let (_directory, legacy_path) = fixture();
        let connection = Connection::open(&legacy_path).unwrap();
        create_rtree_table(&connection);
        connection
            .pragma_update(None, "user_version", 10_301_u32)
            .unwrap();
        enable_rtree_extension_with(
            &connection,
            rtree_legacy_trigger_definitions("roads", "geom", "fid", true),
        );
        drop(connection);
        assert!(GeoPackageStore::open(legacy_path).is_ok());

        let (_directory, original_path) = fixture();
        let connection = Connection::open(&original_path).unwrap();
        create_rtree_table(&connection);
        connection
            .pragma_update(None, "user_version", 10_200_u32)
            .unwrap();
        enable_rtree_extension_with(
            &connection,
            rtree_legacy_trigger_definitions("roads", "geom", "fid", false),
        );
        drop(connection);
        assert!(GeoPackageStore::open(original_path).is_ok());

        let (_directory, corrected_required_path) = fixture();
        let connection = Connection::open(&corrected_required_path).unwrap();
        create_rtree_table(&connection);
        connection
            .pragma_update(None, "user_version", 10_201_u32)
            .unwrap();
        enable_rtree_extension_with(
            &connection,
            rtree_legacy_trigger_definitions("roads", "geom", "fid", false),
        );
        drop(connection);
        assert!(matches!(
            GeoPackageStore::open(corrected_required_path),
            Err(StoreError::InvalidSchema)
        ));

        let (_directory, obsolete_path) = fixture();
        let connection = Connection::open(&obsolete_path).unwrap();
        create_rtree_table(&connection);
        enable_rtree_extension_with(
            &connection,
            rtree_legacy_trigger_definitions("roads", "geom", "fid", true),
        );
        drop(connection);
        assert!(matches!(
            GeoPackageStore::open(obsolete_path),
            Err(StoreError::InvalidSchema)
        ));

        for mutation in [
            "DELETE FROM gpkg_extensions WHERE extension_name='gpkg_rtree_index'",
            "UPDATE gpkg_extensions SET scope='read-write' WHERE extension_name='gpkg_rtree_index'",
            "UPDATE gpkg_extensions SET table_name=NULL, column_name=NULL WHERE extension_name='gpkg_rtree_index'",
            "UPDATE gpkg_extensions SET column_name='name' WHERE extension_name='gpkg_rtree_index'",
            "DROP TRIGGER rtree_roads_geom_update7",
            "DROP TRIGGER rtree_roads_geom_delete; CREATE TRIGGER rtree_roads_geom_delete AFTER DELETE ON roads BEGIN SELECT 1; END",
            "DROP TABLE rtree_roads_geom; CREATE TABLE rtree_roads_geom (id INTEGER, minx REAL, maxx REAL, miny REAL, maxy REAL)",
        ] {
            let (_directory, path) = fixture();
            let connection = Connection::open(&path).unwrap();
            create_rtree_table(&connection);
            enable_rtree_extension(&connection);
            connection.execute_batch(mutation).unwrap();
            drop(connection);
            assert!(
                matches!(GeoPackageStore::open(path), Err(StoreError::InvalidSchema)),
                "{mutation}"
            );
        }
    }

    #[test]
    fn validates_schema_extension_tables_references_values_and_limits() {
        let (_directory, path) = fixture();
        let connection = Connection::open(&path).unwrap();
        enable_schema_extension(&connection);
        drop(connection);
        assert!(GeoPackageStore::open(path).is_ok());

        for mutation in [
            "DELETE FROM gpkg_extensions WHERE table_name='gpkg_data_columns'",
            "UPDATE gpkg_extensions SET scope='write-only' WHERE extension_name='gpkg_schema'",
            "UPDATE gpkg_extensions SET column_name='name' WHERE table_name='gpkg_data_columns'",
            "UPDATE gpkg_data_columns SET table_name='missing' WHERE column_name='lanes'",
            "UPDATE gpkg_data_columns SET column_name='missing' WHERE column_name='lanes'",
            "UPDATE gpkg_data_columns SET constraint_name='Missing' WHERE column_name='lanes'",
            "UPDATE gpkg_data_columns SET mime_type='text/plain' WHERE column_name='name'",
            "UPDATE gpkg_data_columns SET mime_type='not-a-media-type' WHERE column_name='payload'",
            "UPDATE gpkg_data_columns SET mime_type='application/octet-stream; broken' WHERE column_name='payload'",
            "UPDATE gpkg_data_columns SET mime_type='application/octet-stream; profile=\"unterminated' WHERE column_name='payload'",
            "UPDATE gpkg_data_column_constraints SET constraint_type='Range' WHERE constraint_name='lanesrange'",
            "UPDATE gpkg_data_column_constraints SET value='unexpected' WHERE constraint_name='lanesrange'",
            "UPDATE gpkg_data_column_constraints SET min=20 WHERE constraint_name='lanesrange'",
            "UPDATE gpkg_data_column_constraints SET min_is_inclusive=2 WHERE constraint_name='lanesrange'",
            "UPDATE gpkg_data_column_constraints SET min=0 WHERE constraint_type='enum'",
            "UPDATE gpkg_data_column_constraints SET value=NULL WHERE constraint_type='glob'",
            "INSERT INTO gpkg_data_column_constraints VALUES ('yearglob','glob','*',NULL,NULL,NULL,NULL,NULL)",
        ] {
            let (_directory, path) = fixture();
            let connection = Connection::open(&path).unwrap();
            enable_schema_extension(&connection);
            connection.execute_batch(mutation).unwrap();
            drop(connection);
            assert!(
                matches!(GeoPackageStore::open(path), Err(StoreError::InvalidSchema)),
                "{mutation}"
            );
        }

        let (_directory, legacy_path) = fixture();
        let connection = Connection::open(&legacy_path).unwrap();
        connection
            .pragma_update(None, "user_version", 10_000_u32)
            .unwrap();
        connection
            .execute_batch(
                "CREATE TABLE gpkg_data_column_constraints (
                    constraint_name TEXT NOT NULL, constraint_type TEXT NOT NULL, value TEXT,
                    min NUMERIC, minIsInclusive BOOLEAN, max NUMERIC, maxIsInclusive BOOLEAN,
                    description TEXT, UNIQUE (constraint_name, constraint_type, value)
                 );
                 INSERT INTO gpkg_data_column_constraints VALUES
                    ('legacyrange','range',NULL,0,1,1,1,NULL);",
            )
            .unwrap();
        drop(connection);
        assert!(GeoPackageStore::open(legacy_path).is_ok());

        let mut connection = Connection::open_in_memory().unwrap();
        create_core_metadata(&connection);
        create_extensions(&connection);
        connection.execute_batch(SCHEMA_EXTENSION_SCHEMA).unwrap();
        connection
            .execute_batch(
                "INSERT INTO gpkg_extensions VALUES
                    ('gpkg_data_columns',NULL,'gpkg_schema','Extension Title','read-write'),
                    ('gpkg_data_column_constraints',NULL,'gpkg_schema','Extension Title','read-write');",
            )
            .unwrap();
        let transaction = connection.transaction().unwrap();
        for index in 0..=MAX_SCHEMA_ROWS {
            transaction
                .execute(
                    "INSERT INTO gpkg_data_column_constraints VALUES
                     ('manyenum','enum',?1,NULL,NULL,NULL,NULL,NULL)",
                    [index.to_string()],
                )
                .unwrap();
        }
        transaction.commit().unwrap();
        assert_eq!(
            validate_schema_extension(&connection),
            Err(StoreError::InvalidSchema)
        );
    }

    #[test]
    fn validates_bounded_mime_type_syntax() {
        for value in [
            "application/octet-stream",
            "image/vnd.example+png",
            "application/example; profile=binary",
            "application/example; charset = \"utf-8\"",
            "application/example; note=\"escaped\\\"quote\"",
        ] {
            assert!(valid_mime_type(value), "{value}");
        }
        for value in [
            "",
            "plain",
            "/plain",
            "text/",
            "text/plain; broken",
            "text/plain; =value",
            "text/plain; key=",
            "text/plain; key=\"unterminated",
            "text/plain; key=\"bad\"quote\"",
            "text/plain\n",
        ] {
            assert!(!valid_mime_type(value), "{value:?}");
        }
        assert!(!valid_mime_type(&"x".repeat(257)));
    }

    #[test]
    fn validates_structured_metadata_payload_semantics_and_limits() {
        for (mime_type, payload) in [
            (
                "application/json",
                br#"{"name":"roads","count":2}"#.as_slice(),
            ),
            (
                "application/vnd.example+json; charset=utf-8",
                b"[true,null,3]",
            ),
            (
                "application/xml",
                b"<?xml version=\"1.0\"?><root a=\"1\">ok</root>",
            ),
            ("text/xml", b"<root>&amp;&#65;&#x41;</root>"),
            (
                "application/xml",
                b"<?xml version=\"1.1\" encoding=\"UTF-8\"?><root>&#1;</root>",
            ),
            ("application/xml", b"<?profile safe?><root/>"),
            ("application/vnd.example+xml", b"<root><child/></root>"),
            (
                "application/octet-stream",
                b"opaque non-structured metadata",
            ),
        ] {
            assert!(valid_metadata_payload(mime_type, payload), "{mime_type}");
        }
        for (mime_type, payload) in [
            ("application/json", b"{".as_slice()),
            ("application/geo+json", b"{} true"),
            ("application/xml", b"<root>"),
            ("application/xml", b"<first/><second/>"),
            ("application/xml", b"<!DOCTYPE root><root/>"),
            ("application/xml", b"<root>&custom;</root>"),
            ("application/xml", b"<root>&#1;</root>"),
            (
                "application/xml",
                b"<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?><root/>",
            ),
        ] {
            assert!(!valid_metadata_payload(mime_type, payload), "{mime_type}");
        }

        let deep_json = format!("{}0{}", "[".repeat(129), "]".repeat(129));
        assert!(!valid_metadata_payload(
            "application/json",
            deep_json.as_bytes()
        ));
        let excessive_json_tokens = format!("[{}0]", "0,".repeat(MAX_METADATA_JSON_TOKENS));
        assert!(!valid_metadata_payload(
            "application/json",
            excessive_json_tokens.as_bytes()
        ));
        let deep_xml = format!("{}{}", "<n>".repeat(129), "</n>".repeat(129));
        assert!(!valid_metadata_payload(
            "application/xml",
            deep_xml.as_bytes()
        ));
        let excessive_attributes = format!(
            "<root {}/>",
            (0..=MAX_METADATA_XML_ATTRIBUTES)
                .map(|index| format!("a{index}=\"v\""))
                .collect::<Vec<_>>()
                .join(" ")
        );
        assert!(!valid_metadata_payload(
            "application/xml",
            excessive_attributes.as_bytes()
        ));
        let excessive_nodes = format!("<root>{}</root>", "<n/>".repeat(MAX_METADATA_XML_NODES));
        assert!(!valid_metadata_payload(
            "application/xml",
            excessive_nodes.as_bytes()
        ));
    }

    #[test]
    fn rejects_schema_extension_table_definition_drift() {
        for (needle, replacement) in [
            ("column_name TEXT NOT NULL", "column_name BLOB NOT NULL"),
            ("name TEXT,", "name TEXT NOT NULL,"),
            (
                "CONSTRAINT gdc_tn UNIQUE (table_name, name)",
                "CONSTRAINT gdc_tn UNIQUE (name)",
            ),
            ("constraint_type TEXT NOT NULL", "constraint_type TEXT"),
            ("min NUMERIC", "min REAL"),
            (
                "CONSTRAINT gdcc_ntv UNIQUE (constraint_name, constraint_type, value)",
                "CONSTRAINT gdcc_ntv UNIQUE (constraint_name, value)",
            ),
        ] {
            let connection = Connection::open_in_memory().unwrap();
            create_core_metadata(&connection);
            create_extensions(&connection);
            connection
                .execute_batch(&SCHEMA_EXTENSION_SCHEMA.replacen(needle, replacement, 1))
                .unwrap();
            connection
                .execute_batch(
                    "INSERT INTO gpkg_extensions VALUES
                        ('gpkg_data_columns',NULL,'gpkg_schema','Extension Title','read-write'),
                        ('gpkg_data_column_constraints',NULL,'gpkg_schema','Extension Title','read-write');",
                )
                .unwrap();
            assert_eq!(
                validate_schema_extension(&connection),
                Err(StoreError::InvalidSchema),
                "{needle}"
            );
        }
    }

    #[test]
    fn validates_metadata_extension_scopes_references_and_limits() {
        let (_directory, path) = fixture();
        let connection = Connection::open(&path).unwrap();
        enable_metadata_extension(&connection);
        drop(connection);
        assert!(GeoPackageStore::open(path).is_ok());

        for mutation in [
            "DELETE FROM gpkg_extensions WHERE table_name='gpkg_metadata_reference'",
            "UPDATE gpkg_extensions SET scope='write-only' WHERE extension_name='gpkg_metadata'",
            "UPDATE gpkg_extensions SET column_name='metadata' WHERE table_name='gpkg_metadata'",
            "UPDATE gpkg_metadata SET md_scope='Dataset' WHERE id=1",
            "UPDATE gpkg_metadata SET md_standard_uri='not-a-uri' WHERE id=1",
            "UPDATE gpkg_metadata SET mime_type='invalid' WHERE id=1",
            "UPDATE gpkg_metadata SET metadata=X'00' WHERE id=1",
            "UPDATE gpkg_metadata SET metadata='{' WHERE id=2",
            "UPDATE gpkg_metadata SET metadata='<root>' WHERE id=1",
            "UPDATE gpkg_metadata SET metadata='<!DOCTYPE root><root/>' WHERE id=1",
            "UPDATE gpkg_metadata SET metadata='<first/><second/>' WHERE id=1",
            "UPDATE gpkg_metadata_reference SET reference_scope='package' WHERE reference_scope='geopackage'",
            "UPDATE gpkg_metadata_reference SET table_name='roads' WHERE reference_scope='geopackage'",
            "UPDATE gpkg_metadata_reference SET column_name='name' WHERE reference_scope='table'",
            "UPDATE gpkg_metadata_reference SET column_name='missing' WHERE reference_scope='column'",
            "UPDATE gpkg_metadata_reference SET row_id_value=9999 WHERE reference_scope='row'",
            "UPDATE gpkg_metadata_reference SET timestamp='2024-01-01T00:00:00Z' WHERE reference_scope='table'",
            "UPDATE gpkg_metadata_reference SET md_file_id=9999 WHERE reference_scope='table'",
            "UPDATE gpkg_metadata_reference SET md_parent_id=md_file_id WHERE reference_scope='row'",
            "UPDATE gpkg_metadata_reference SET md_parent_id=9999 WHERE reference_scope='row'",
            "INSERT INTO gpkg_metadata
                (id, md_scope, md_standard_uri, mime_type, metadata) VALUES
                (3, 'dataset', 'urn:example:third', 'application/json', '{}');
             UPDATE gpkg_metadata_reference SET md_parent_id=3
                WHERE reference_scope='geopackage';
             INSERT INTO gpkg_metadata_reference VALUES
                ('geopackage', NULL, NULL, NULL, '2024-01-01T00:00:00.005Z', 3, 2)",
        ] {
            let (_directory, path) = fixture();
            let connection = Connection::open(&path).unwrap();
            enable_metadata_extension(&connection);
            connection
                .pragma_update(None, "foreign_keys", false)
                .unwrap();
            connection.execute_batch(mutation).unwrap();
            drop(connection);
            assert!(
                matches!(GeoPackageStore::open(path), Err(StoreError::InvalidSchema)),
                "{mutation}"
            );
        }

        let (_directory, oversized_path) = fixture();
        let connection = Connection::open(&oversized_path).unwrap();
        enable_metadata_extension(&connection);
        connection
            .execute(
                "UPDATE gpkg_metadata SET metadata=?1 WHERE id=1",
                ["x".repeat(MAX_METADATA_BYTES + 1)],
            )
            .unwrap();
        drop(connection);
        assert!(matches!(
            GeoPackageStore::open(oversized_path),
            Err(StoreError::InvalidSchema)
        ));

        let mut connection = Connection::open_in_memory().unwrap();
        create_core_metadata(&connection);
        create_extensions(&connection);
        connection.execute_batch(METADATA_EXTENSION_SCHEMA).unwrap();
        let transaction = connection.transaction().unwrap();
        for index in 0..=MAX_METADATA_ROWS {
            transaction
                .execute(
                    "INSERT INTO gpkg_metadata
                     (md_scope, md_standard_uri, mime_type, metadata)
                     VALUES ('dataset', 'urn:test', 'text/plain', ?1)",
                    [index.to_string()],
                )
                .unwrap();
        }
        transaction.commit().unwrap();
        assert_eq!(
            validate_metadata_extension(&connection),
            Err(StoreError::InvalidSchema)
        );
    }

    #[test]
    fn rejects_metadata_extension_definition_drift_and_accepts_legacy_registration_gap() {
        for (needle, replacement) in [
            (
                "id INTEGER PRIMARY KEY AUTOINCREMENT",
                "id INTEGER PRIMARY KEY",
            ),
            ("md_scope TEXT NOT NULL", "md_scope TEXT"),
            ("DEFAULT 'dataset'", "DEFAULT 'series'"),
            ("mime_type TEXT NOT NULL", "mime_type BLOB NOT NULL"),
            ("reference_scope TEXT NOT NULL", "reference_scope TEXT"),
            ("row_id_value INTEGER", "row_id_value TEXT"),
            (
                "CONSTRAINT crmr_mfi_fk FOREIGN KEY (md_file_id) REFERENCES gpkg_metadata(id),",
                "",
            ),
        ] {
            let connection = Connection::open_in_memory().unwrap();
            create_core_metadata(&connection);
            create_extensions(&connection);
            connection
                .execute_batch(&METADATA_EXTENSION_SCHEMA.replacen(needle, replacement, 1))
                .unwrap();
            connection
                .execute_batch(
                    "INSERT INTO gpkg_extensions VALUES
                        ('gpkg_metadata',NULL,'gpkg_metadata','Extension Title','read-write'),
                        ('gpkg_metadata_reference',NULL,'gpkg_metadata','Extension Title','read-write');",
                )
                .unwrap();
            assert_eq!(
                validate_metadata_extension(&connection),
                Err(StoreError::InvalidSchema),
                "{needle}"
            );
        }

        let (_directory, legacy_path) = fixture();
        let connection = Connection::open(&legacy_path).unwrap();
        connection
            .pragma_update(None, "user_version", 10_200_u32)
            .unwrap();
        connection.execute_batch(METADATA_EXTENSION_SCHEMA).unwrap();
        drop(connection);
        assert!(GeoPackageStore::open(legacy_path).is_ok());
    }

    #[test]
    fn rejects_extension_table_definition_and_resource_drift() {
        for (needle, replacement) in [
            ("table_name TEXT", "table_name BLOB"),
            ("extension_name TEXT NOT NULL", "extension_name TEXT"),
            (
                ",\n            CONSTRAINT ge_tce UNIQUE (table_name, column_name, extension_name)",
                "",
            ),
        ] {
            let connection = Connection::open_in_memory().unwrap();
            connection
                .execute_batch(&EXTENSIONS_SCHEMA.replacen(needle, replacement, 1))
                .unwrap();
            assert_eq!(
                validate_extensions(&connection),
                Err(StoreError::InvalidSchema),
                "{needle}"
            );
        }

        let view = Connection::open_in_memory().unwrap();
        view.execute_batch(
            "CREATE VIEW gpkg_extensions AS
             SELECT NULL AS table_name, NULL AS column_name,
                    'acme_view' AS extension_name,
                    'Extension Title' AS definition, 'read-write' AS scope;",
        )
        .unwrap();
        assert_eq!(validate_extensions(&view), Err(StoreError::InvalidSchema));

        let connection = Connection::open_in_memory().unwrap();
        create_extensions(&connection);
        for index in 0..=MAX_EXTENSION_ROWS {
            connection
                .execute(
                    "INSERT INTO gpkg_extensions VALUES
                     (NULL, NULL, ?1, 'Extension Title', 'read-write')",
                    [format!("a_e{index}")],
                )
                .unwrap();
        }
        assert_eq!(
            validate_extensions(&connection),
            Err(StoreError::InvalidSchema)
        );

        let definition = Connection::open_in_memory().unwrap();
        create_extensions(&definition);
        definition
            .execute(
                "INSERT INTO gpkg_extensions VALUES
                 (NULL, NULL, 'acme_wide', ?1, 'read-write')",
                ["x".repeat(MAX_EXTENSION_DEFINITION_BYTES + 1)],
            )
            .unwrap();
        assert_eq!(
            validate_extensions(&definition),
            Err(StoreError::InvalidSchema)
        );
    }

    #[test]
    fn validates_crs_wkt_extension_declaration_and_rows() {
        let (_directory, path) = fixture();
        let connection = Connection::open(&path).unwrap();
        enable_crs_wkt_extension(&connection);
        drop(connection);
        assert!(GeoPackageStore::open(path).is_ok());

        let (_directory, fallback_path) = fixture();
        let connection = Connection::open(&fallback_path).unwrap();
        enable_crs_wkt_extension(&connection);
        connection
            .execute_batch(
                "UPDATE gpkg_spatial_ref_sys
                    SET definition='GEOGCS[\"WGS 84\",DATUM[\"WGS_1984\",SPHEROID[\"WGS 84\",6378137,298.257223563]],PRIMEM[\"Greenwich\",0],UNIT[\"degree\",0.0174532925199433]]',
                        definition_12_063='undefined'
                    WHERE srs_id=4326;",
            )
            .unwrap();
        drop(connection);
        assert!(GeoPackageStore::open(fallback_path).is_ok());

        let (_directory, undeclared_path) = fixture();
        let connection = Connection::open(&undeclared_path).unwrap();
        connection
            .execute_batch(
                "ALTER TABLE gpkg_spatial_ref_sys
                 ADD COLUMN definition_12_063 TEXT NOT NULL DEFAULT 'undefined';",
            )
            .unwrap();
        drop(connection);
        assert!(matches!(
            GeoPackageStore::open(undeclared_path),
            Err(StoreError::InvalidSchema)
        ));

        for mutation in [
            "UPDATE gpkg_extensions SET table_name='roads', column_name='geom' WHERE extension_name='gpkg_crs_wkt'",
            "UPDATE gpkg_extensions SET scope='write-only' WHERE extension_name='gpkg_crs_wkt'",
            "INSERT INTO gpkg_extensions VALUES ('roads', 'geom', 'gpkg_crs_wkt', 'Extension Title', 'read-write')",
            "UPDATE gpkg_spatial_ref_sys SET definition_12_063='GEOGCRS[\"invalid\"' WHERE srs_id=4326",
            "UPDATE gpkg_spatial_ref_sys SET definition_12_063='GEOGCRS[\"WGS 84\",DATUM[\"World Geodetic System 1984\"],CS[ellipsoidal,2],AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"EPSG\",3857]]' WHERE srs_id=4326",
            "UPDATE gpkg_spatial_ref_sys SET definition='undefined', definition_12_063='undefined' WHERE srs_id=4326",
            "UPDATE gpkg_spatial_ref_sys SET definition_12_063='GEOGCRS[\"Undefined\"]' WHERE srs_id=-1",
        ] {
            let (_directory, path) = fixture();
            let connection = Connection::open(&path).unwrap();
            enable_crs_wkt_extension(&connection);
            connection.execute_batch(mutation).unwrap();
            drop(connection);
            assert!(
                matches!(GeoPackageStore::open(path), Err(StoreError::InvalidSchema)),
                "{mutation}"
            );
        }
    }

    #[test]
    fn validates_only_top_level_wkt_authority_against_epsg_metadata() {
        let matching = "GEOGCRS[\"WGS 84\",DATUM[\"World Geodetic System 1984\",ELLIPSOID[\"WGS 84\",6378137,298.257223563,ID[\"EPSG\",7030]],ID[\"EPSG\",6326]],CS[ellipsoidal,2],AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"EPSG\",4326]]";
        assert_eq!(validate_crs_wkt_authority(matching, 4326), Ok(()));
        assert_eq!(
            validate_crs_wkt_authority(
                "GEOGCRS[\"WGS 84\",CS[ellipsoidal,2],AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"EPSG\",3857]]",
                4326,
            ),
            Err(StoreError::InvalidSchema)
        );
        assert_eq!(
            validate_crs_wkt_authority(
                "GEOGCRS[\"WGS 84\",CS[ellipsoidal,2],AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"OGC\",\"CRS84\"]]",
                4326,
            ),
            Err(StoreError::InvalidSchema)
        );
        assert_eq!(
            validate_crs_wkt_authority(
                "GEOGCRS[\"WGS 84\",DATUM[\"World Geodetic System 1984\",ELLIPSOID[\"WGS 84\",6378137,298.257223563]],CS[ellipsoidal,2],AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433]]",
                4326,
            ),
            Ok(())
        );
        assert_eq!(
            validate_crs_wkt_authority(
                "PROJCRS[\"Not WGS 84\",CS[Cartesian,2],AXIS[\"Easting\",east],AXIS[\"Northing\",north],LENGTHUNIT[\"metre\",1],ID[\"EPSG\",4326]]",
                4326,
            ),
            Err(StoreError::InvalidSchema)
        );
        assert_eq!(
            validate_crs_wkt_authority(
                "GEOGCRS[\"Not Pseudo-Mercator\",CS[ellipsoidal,2],AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"EPSG\",3857]]",
                3857,
            ),
            Err(StoreError::InvalidSchema)
        );
        assert_eq!(
            validate_crs_wkt_authority(
                "PROJCRS[\"WGS 84 / Pseudo-Mercator\",BASEGEOGCRS[\"WGS 84\",DATUM[\"World Geodetic System 1984\",ELLIPSOID[\"WGS 84\",6378137,298.257223563]]],CONVERSION[\"Popular Visualisation Pseudo-Mercator\",METHOD[\"Popular Visualisation Pseudo Mercator\",ID[\"EPSG\",1024]],PARAMETER[\"Latitude of natural origin\",0,ID[\"EPSG\",8801]],PARAMETER[\"Longitude of natural origin\",0,ID[\"EPSG\",8802]],PARAMETER[\"False easting\",0,ID[\"EPSG\",8806]],PARAMETER[\"False northing\",0,ID[\"EPSG\",8807]]],CS[Cartesian,2],AXIS[\"Easting\",east],AXIS[\"Northing\",north],LENGTHUNIT[\"metre\",1],ID[\"EPSG\",3857]]",
                3857,
            ),
            Ok(())
        );
        assert_eq!(
            validate_crs_wkt_authority(
                "LOCAL_CS[\"Private grid\",LOCAL_DATUM[\"Engineering\",10000],UNIT[\"metre\",1],AUTHORITY[\"EPSG\",\"999999\"]]",
                999_999,
            ),
            Ok(())
        );
        assert_eq!(
            validate_crs_wkt_authority(
                "GEOGCRS[\"WGS 84\",CS[ellipsoidal,2],AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],LENGTHUNIT[\"metre\",1],ID[\"EPSG\",4326]]",
                4326,
            ),
            Err(StoreError::InvalidSchema)
        );
        assert_eq!(
            validate_crs_wkt_authority(
                "GEOGCRS[\"WGS 84\",CS[ellipsoidal,2],AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],ID[\"EPSG\",4326]]",
                4326,
            ),
            Err(StoreError::InvalidSchema)
        );
        assert_eq!(
            validate_crs_wkt_authority(
                "GEOGCRS[\"WGS 84\",CS[ellipsoidal,2],AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],ANGLEUNIT[\"degree\",1],ID[\"EPSG\",4326]]",
                4326,
            ),
            Err(StoreError::InvalidSchema)
        );
        assert_eq!(
            validate_crs_wkt_authority(
                "PROJCRS[\"WGS 84 / Pseudo-Mercator\",BASEGEOGCRS[\"WGS 84\",DATUM[\"World Geodetic System 1984\",ELLIPSOID[\"WGS 84\",6378137,298.257223563]],ANGLEUNIT[\"degree\",0.0174532925199433]],CONVERSION[\"Popular Visualisation Pseudo-Mercator\",METHOD[\"Popular Visualisation Pseudo Mercator\",ID[\"EPSG\",1024]],PARAMETER[\"Latitude of natural origin\",0,ID[\"EPSG\",8801]],PARAMETER[\"Longitude of natural origin\",0,ID[\"EPSG\",8802]],PARAMETER[\"False easting\",0,ID[\"EPSG\",8806]],PARAMETER[\"False northing\",0,ID[\"EPSG\",8807]]],CS[Cartesian,2],AXIS[\"Easting\",east],AXIS[\"Northing\",north],LENGTHUNIT[\"metre\",1],ID[\"EPSG\",3857]]",
                3857,
            ),
            Ok(())
        );
        assert_eq!(
            validate_crs_wkt_authority(
                "PROJCS[\"WGS 84 / Pseudo-Mercator\",GEOGCS[\"WGS 84\",DATUM[\"WGS_1984\",SPHEROID[\"WGS 84\",6378137,298.257223563]],PRIMEM[\"Greenwich\",0],UNIT[\"degree\",0.0174532925199433]],PROJECTION[\"Mercator_1SP\"],PARAMETER[\"central_meridian\",0],PARAMETER[\"scale_factor\",1],PARAMETER[\"false_easting\",0],PARAMETER[\"false_northing\",0],UNIT[\"metre\",1],AUTHORITY[\"EPSG\",\"3857\"]]",
                3857,
            ),
            Ok(())
        );
        assert_eq!(
            validate_crs_wkt_authority(
                "PROJCRS[\"WGS 84 / Pseudo-Mercator\",CS[Cartesian,2],AXIS[\"Easting\",east],AXIS[\"Northing\",north],ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"EPSG\",3857]]",
                3857,
            ),
            Err(StoreError::InvalidSchema)
        );
        assert_eq!(
            validate_crs_wkt_authority(
                "PROJCRS[\"WGS 84 / Pseudo-Mercator\",CS[Cartesian,2],AXIS[\"Easting\",east],AXIS[\"Northing\",north],LENGTHUNIT[\"metre\",0.999],ID[\"EPSG\",3857]]",
                3857,
            ),
            Err(StoreError::InvalidSchema)
        );
    }

    #[test]
    fn validates_builtin_axis_order_and_per_axis_units() {
        assert_eq!(
            validate_crs_wkt_authority(
                "GEOGCRS[\"WGS 84\",ENSEMBLE[\"World Geodetic System 1984 ensemble\",MEMBER[\"WGS 84 (Transit)\",ID[\"EPSG\",1166]],MEMBER[\"WGS 84 (G730)\",ID[\"EPSG\",1152]],ELLIPSOID[\"WGS 84\",6378137,298.257223563,ID[\"EPSG\",7030]],ENSEMBLEACCURACY[2],ID[\"EPSG\",6326]],CS[ellipsoidal,2],AXIS[\"Latitude\",north,ORDER[1],ANGLEUNIT[\"degree\",0.0174532925199433]],AXIS[\"Longitude\",east,ORDER[2],ANGLEUNIT[\"degree\",0.0174532925199433]],ID[\"EPSG\",4326]]",
                4326,
            ),
            Ok(())
        );
        for invalid in [
            "GEOGCRS[\"WGS 84\",CS[ellipsoidal,2],AXIS[\"Longitude\",east],AXIS[\"Latitude\",north],ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"EPSG\",4326]]",
            "GEOGCRS[\"WGS 84\",CS[ellipsoidal,2],AXIS[\"Latitude\",north,ORDER[1]],AXIS[\"Longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"EPSG\",4326]]",
            "GEOGCRS[\"WGS 84\",CS[ellipsoidal,2],AXIS[\"Latitude\",north,ANGLEUNIT[\"degree\",0.0174532925199433]],AXIS[\"Longitude\",east],ID[\"EPSG\",4326]]",
            "GEOGCRS[\"WGS 84\",CS[ellipsoidal,2],AXIS[\"Latitude\",north,ANGLEUNIT[\"degree\",0.0174532925199433]],AXIS[\"Longitude\",east,ANGLEUNIT[\"degree\",0.0174532925199433]],ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"EPSG\",4326]]",
            "GEOGCRS[\"WGS 84\",CS[ellipsoidal,2],AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],UNIT[\"degree\",0.0174532925199433],ID[\"EPSG\",4326]]",
            "GEOGCRS[\"WGS 84\",CS[Cartesian,2],AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"EPSG\",4326]]",
            "GEOGCRS[\"WGS 84\",CS[ellipsoidal,3],AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"EPSG\",4326]]",
            "GEOGCRS[\"WGS 84\",AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"EPSG\",4326]]",
        ] {
            assert_eq!(
                validate_crs_wkt_authority(invalid, 4326),
                Err(StoreError::InvalidSchema),
                "{invalid}"
            );
        }
        assert_eq!(
            validate_crs_wkt_authority(
                "PROJCRS[\"WGS 84 / Pseudo-Mercator\",BASEGEOGCRS[\"WGS 84\",ENSEMBLE[\"World Geodetic System 1984 ensemble\",MEMBER[\"WGS 84 (Transit)\"],MEMBER[\"WGS 84 (G730)\"],ELLIPSOID[\"WGS 84\",6378137,298.257223563],ENSEMBLEACCURACY[2],ID[\"EPSG\",6326]]],CONVERSION[\"Popular Visualisation Pseudo-Mercator\",METHOD[\"Popular Visualisation Pseudo Mercator\",ID[\"EPSG\",1024]],PARAMETER[\"Latitude of natural origin\",0,ID[\"EPSG\",8801]],PARAMETER[\"Longitude of natural origin\",0,ID[\"EPSG\",8802]],PARAMETER[\"False easting\",0,ID[\"EPSG\",8806]],PARAMETER[\"False northing\",0,ID[\"EPSG\",8807]]],CS[Cartesian,2],AXIS[\"Easting\",east,ORDER[1]],AXIS[\"Northing\",north,ORDER[2]],LENGTHUNIT[\"metre\",1],ID[\"EPSG\",3857]]",
                3857,
            ),
            Ok(())
        );
        for epsg in [5179, 5186] {
            let (longitude, scale, false_easting, false_northing) = if epsg == 5179 {
                (127.5, 0.9996, 1_000_000, 2_000_000)
            } else {
                (127.0, 1.0, 200_000, 600_000)
            };
            let wkt = format!(
                "PROJCRS[\"Korean grid\",BASEGEOGCRS[\"KGD2002\",DATUM[\"Korean Geodetic Datum 2002\",ELLIPSOID[\"GRS 1980\",6378137,298.257222101,ID[\"EPSG\",7019]],ID[\"EPSG\",6737]]],CONVERSION[\"Korean grid conversion\",METHOD[\"Transverse Mercator\",ID[\"EPSG\",9807]],PARAMETER[\"Latitude of natural origin\",38,ID[\"EPSG\",8801]],PARAMETER[\"Longitude of natural origin\",{longitude},ID[\"EPSG\",8802]],PARAMETER[\"Scale factor at natural origin\",{scale},ID[\"EPSG\",8805]],PARAMETER[\"False easting\",{false_easting},ID[\"EPSG\",8806]],PARAMETER[\"False northing\",{false_northing},ID[\"EPSG\",8807]]],CS[Cartesian,2],AXIS[\"Northing\",north],AXIS[\"Easting\",east],LENGTHUNIT[\"metre\",1],ID[\"EPSG\",{epsg}]]"
            );
            assert_eq!(validate_crs_wkt_authority(&wkt, epsg), Ok(()));
        }
        assert_eq!(
            validate_crs_wkt_authority(
                "PROJCRS[\"KGD2002 / Unified CS\",CS[Cartesian,2],AXIS[\"Easting\",east],AXIS[\"Northing\",north],LENGTHUNIT[\"metre\",1],ID[\"EPSG\",5179]]",
                5179,
            ),
            Err(StoreError::InvalidSchema)
        );
        assert_eq!(
            validate_crs_wkt_authority(
                "PROJCRS[\"WGS 84 / Pseudo-Mercator\",CS[ellipsoidal,2],AXIS[\"Easting\",east],AXIS[\"Northing\",north],LENGTHUNIT[\"metre\",1],ID[\"EPSG\",3857]]",
                3857,
            ),
            Err(StoreError::InvalidSchema)
        );
        assert_eq!(
            validate_crs_wkt_authority(
                "GEOGCS[\"WGS 84\",AXIS[\"Longitude\",EAST],AXIS[\"Latitude\",NORTH],UNIT[\"degree\",0.0174532925199433],AUTHORITY[\"EPSG\",\"4326\"]]",
                4326,
            ),
            Err(StoreError::InvalidSchema)
        );
    }

    #[test]
    fn validates_builtin_datum_and_ellipsoid_semantics() {
        for invalid in [
            "GEOGCRS[\"WGS 84\",DATUM[\"World Geodetic System 1984\",ELLIPSOID[\"WGS 84\",6378137,298.257222101]],CS[ellipsoidal,2],AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"EPSG\",4326]]",
            "GEOGCRS[\"WGS 84\",DATUM[\"World Geodetic System 1984\",ELLIPSOID[\"WGS 84\",6378137,298.257223563,ID[\"EPSG\",7019]],ID[\"EPSG\",6326]],CS[ellipsoidal,2],AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"EPSG\",4326]]",
            "GEOGCRS[\"WGS 84\",DATUM[\"World Geodetic System 1984\",ELLIPSOID[\"WGS 84\",6378137,298.257223563,LENGTHUNIT[\"foot\",0.3048]],ID[\"EPSG\",6326]],CS[ellipsoidal,2],AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"EPSG\",4326]]",
            "GEOGCRS[\"WGS 84\",DATUM[\"World Geodetic System 1984\",ELLIPSOID[\"WGS 84\",6378137,298.257223563],ID[\"EPSG\",6737]],CS[ellipsoidal,2],AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"EPSG\",4326]]",
            "GEOGCRS[\"WGS 84\",DATUM[\"World Geodetic System 1984\"],CS[ellipsoidal,2],AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"EPSG\",4326]]",
            "GEOGCRS[\"WGS 84\",DATUM[\"One\",ELLIPSOID[\"WGS 84\",6378137,298.257223563]],DATUM[\"Two\",ELLIPSOID[\"WGS 84\",6378137,298.257223563]],CS[ellipsoidal,2],AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"EPSG\",4326]]",
        ] {
            assert_eq!(
                validate_crs_wkt_authority(invalid, 4326),
                Err(StoreError::InvalidSchema),
                "{invalid}"
            );
        }
        assert_eq!(
            validate_crs_wkt_authority(
                "PROJCRS[\"KGD2002 / Unified CS\",BASEGEOGCRS[\"KGD2002\",DATUM[\"Korean Geodetic Datum 2002\",ELLIPSOID[\"WGS 84\",6378137,298.257223563]]],CS[Cartesian,2],AXIS[\"Northing\",north],AXIS[\"Easting\",east],LENGTHUNIT[\"metre\",1],ID[\"EPSG\",5179]]",
                5179,
            ),
            Err(StoreError::InvalidSchema)
        );
        assert_eq!(
            validate_crs_wkt_authority(
                "PROJCRS[\"WGS 84 / Pseudo-Mercator\",BASEGEOGCRS[\"WGS 84\",CONVERSION[\"spoof\",DATUM[\"World Geodetic System 1984\",ELLIPSOID[\"WGS 84\",6378137,298.257223563]]]],CS[Cartesian,2],AXIS[\"Easting\",east],AXIS[\"Northing\",north],LENGTHUNIT[\"metre\",1],ID[\"EPSG\",3857]]",
                3857,
            ),
            Err(StoreError::InvalidSchema)
        );
    }

    #[test]
    fn validates_builtin_prime_meridian_semantics() {
        let modern_without_prime_meridian = "GEOGCRS[\"WGS 84\",DATUM[\"World Geodetic System 1984\",ELLIPSOID[\"WGS 84\",6378137,298.257223563]],CS[ellipsoidal,2],AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"EPSG\",4326]]";
        assert_eq!(
            validate_crs_wkt_authority(modern_without_prime_meridian, 4326),
            Ok(())
        );
        let modern_greenwich = "GEOGCRS[\"WGS 84\",DATUM[\"World Geodetic System 1984\",ELLIPSOID[\"WGS 84\",6378137,298.257223563]],PRIMEM[\"Greenwich\",0,ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"EPSG\",8901]],CS[ellipsoidal,2],AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"EPSG\",4326]]";
        assert_eq!(validate_crs_wkt_authority(modern_greenwich, 4326), Ok(()));
        let modern_greenwich_alias = "GEOGCRS[\"WGS 84\",DATUM[\"World Geodetic System 1984\",ELLIPSOID[\"WGS 84\",6378137,298.257223563]],PRIMEMERIDIAN[\"Greenwich\",0,ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"EPSG\",8901]],CS[ellipsoidal,2],AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"EPSG\",4326]]";
        assert_eq!(
            validate_crs_wkt_authority(modern_greenwich_alias, 4326),
            Ok(())
        );
        let projected_greenwich = "PROJCRS[\"WGS 84 / Pseudo-Mercator\",BASEGEOGCRS[\"WGS 84\",DATUM[\"World Geodetic System 1984\",ELLIPSOID[\"WGS 84\",6378137,298.257223563]],PRIMEM[\"Greenwich\",0,ID[\"EPSG\",8901]]],CONVERSION[\"Popular Visualisation Pseudo-Mercator\",METHOD[\"Popular Visualisation Pseudo Mercator\",ID[\"EPSG\",1024]],PARAMETER[\"Latitude of natural origin\",0,ID[\"EPSG\",8801]],PARAMETER[\"Longitude of natural origin\",0,ID[\"EPSG\",8802]],PARAMETER[\"False easting\",0,ID[\"EPSG\",8806]],PARAMETER[\"False northing\",0,ID[\"EPSG\",8807]]],CS[Cartesian,2],AXIS[\"Easting\",east],AXIS[\"Northing\",north],LENGTHUNIT[\"metre\",1],ID[\"EPSG\",3857]]";
        assert_eq!(
            validate_crs_wkt_authority(projected_greenwich, 3857),
            Ok(())
        );
        let legacy_greenwich = "GEOGCS[\"WGS 84\",DATUM[\"WGS_1984\",SPHEROID[\"WGS 84\",6378137,298.257223563]],PRIMEM[\"Greenwich\",0,AUTHORITY[\"EPSG\",\"8901\"]],UNIT[\"degree\",0.0174532925199433],AUTHORITY[\"EPSG\",\"4326\"]]";
        assert_eq!(validate_crs_wkt_authority(legacy_greenwich, 4326), Ok(()));

        for prime_meridian in [
            "PRIMEM[\"Paris\",2.33722917]",
            "PRIMEM[\"Greenwich\",NaN]",
            "PRIMEM[\"Greenwich\",0,ID[\"EPSG\",8903]]",
            "PRIMEM[\"Greenwich\",0,ID[\"ESRI\",8901]]",
            "PRIMEM[\"Greenwich\",0,ANGLEUNIT[\"radian\",1]]",
        ] {
            let invalid = format!(
                "GEOGCRS[\"WGS 84\",DATUM[\"World Geodetic System 1984\",ELLIPSOID[\"WGS 84\",6378137,298.257223563]],{prime_meridian},CS[ellipsoidal,2],AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"EPSG\",4326]]"
            );
            assert_eq!(
                validate_crs_wkt_authority(&invalid, 4326),
                Err(StoreError::InvalidSchema),
                "{prime_meridian}"
            );
        }
        let duplicate = "GEOGCRS[\"WGS 84\",DATUM[\"World Geodetic System 1984\",ELLIPSOID[\"WGS 84\",6378137,298.257223563]],PRIMEM[\"Greenwich\",0],PRIMEM[\"Greenwich\",0],CS[ellipsoidal,2],AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"EPSG\",4326]]";
        assert_eq!(
            validate_crs_wkt_authority(duplicate, 4326),
            Err(StoreError::InvalidSchema)
        );
        let mixed_duplicate = "GEOGCRS[\"WGS 84\",DATUM[\"World Geodetic System 1984\",ELLIPSOID[\"WGS 84\",6378137,298.257223563]],PRIMEM[\"Greenwich\",0],PRIMEMERIDIAN[\"Greenwich\",0],CS[ellipsoidal,2],AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"EPSG\",4326]]";
        assert_eq!(
            validate_crs_wkt_authority(mixed_duplicate, 4326),
            Err(StoreError::InvalidSchema)
        );
    }

    #[test]
    fn validates_builtin_conversion_method_identity() {
        let pseudo_mercator = "PROJCRS[\"WGS 84 / Pseudo-Mercator\",BASEGEOGCRS[\"WGS 84\",DATUM[\"World Geodetic System 1984\",ELLIPSOID[\"WGS 84\",6378137,298.257223563]]],CONVERSION[\"Popular Visualisation Pseudo-Mercator\",METHOD[\"Popular Visualisation Pseudo Mercator\"],PARAMETER[\"Latitude of natural origin\",0],PARAMETER[\"Longitude of natural origin\",0],PARAMETER[\"False easting\",0],PARAMETER[\"False northing\",0]],CS[Cartesian,2],AXIS[\"Easting\",east],AXIS[\"Northing\",north],LENGTHUNIT[\"metre\",1],ID[\"EPSG\",3857]]";
        assert_eq!(validate_crs_wkt_authority(pseudo_mercator, 3857), Ok(()));
        let legacy = "PROJCS[\"WGS 84 / Pseudo-Mercator\",GEOGCS[\"WGS 84\",DATUM[\"WGS_1984\",SPHEROID[\"WGS 84\",6378137,298.257223563]],PRIMEM[\"Greenwich\",0],UNIT[\"degree\",0.0174532925199433]],PROJECTION[\"Mercator_1SP\"],PARAMETER[\"central_meridian\",0],PARAMETER[\"scale_factor\",1],PARAMETER[\"false_easting\",0],PARAMETER[\"false_northing\",0],UNIT[\"metre\",1],AUTHORITY[\"EPSG\",\"3857\"]]";
        assert_eq!(validate_crs_wkt_authority(legacy, 3857), Ok(()));

        for conversion in [
            "",
            "CONVERSION[\"wrong\",METHOD[\"Transverse Mercator\",ID[\"EPSG\",9807]]],",
            "CONVERSION[\"wrong\",METHOD[\"Popular Visualisation Pseudo Mercator\",ID[\"EPSG\",9807]]],",
            "CONVERSION[\"duplicate\",METHOD[\"Popular Visualisation Pseudo Mercator\"],METHOD[\"Popular Visualisation Pseudo Mercator\"]],",
            "CONVERSION[\"nested\",PARAMETER[\"spoof\",0,METHOD[\"Popular Visualisation Pseudo Mercator\",ID[\"EPSG\",1024]]]],",
        ] {
            let invalid = format!(
                "PROJCRS[\"WGS 84 / Pseudo-Mercator\",BASEGEOGCRS[\"WGS 84\",DATUM[\"World Geodetic System 1984\",ELLIPSOID[\"WGS 84\",6378137,298.257223563]]],{conversion}CS[Cartesian,2],AXIS[\"Easting\",east],AXIS[\"Northing\",north],LENGTHUNIT[\"metre\",1],ID[\"EPSG\",3857]]"
            );
            assert_eq!(
                validate_crs_wkt_authority(&invalid, 3857),
                Err(StoreError::InvalidSchema),
                "{conversion}"
            );
        }
        let wrong_legacy = "PROJCS[\"WGS 84 / Pseudo-Mercator\",GEOGCS[\"WGS 84\",DATUM[\"WGS_1984\",SPHEROID[\"WGS 84\",6378137,298.257223563]],UNIT[\"degree\",0.0174532925199433]],PROJECTION[\"Transverse_Mercator\"],UNIT[\"metre\",1],AUTHORITY[\"EPSG\",\"3857\"]]";
        assert_eq!(
            validate_crs_wkt_authority(wrong_legacy, 3857),
            Err(StoreError::InvalidSchema)
        );
    }

    #[test]
    fn validates_builtin_conversion_parameter_semantics() {
        let pseudo_mercator = "CONVERSION[\"Pseudo-Mercator\",PARAMETER[\"Latitude of natural origin\",0,ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"EPSG\",8801]],PARAMETER[\"Longitude of natural origin\",0,ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"EPSG\",8802]],PARAMETER[\"False easting\",0,LENGTHUNIT[\"metre\",1],ID[\"EPSG\",8806]],PARAMETER[\"False northing\",0,LENGTHUNIT[\"metre\",1],ID[\"EPSG\",8807]]]";
        assert_eq!(
            validate_known_epsg_wkt_conversion_parameters(pseudo_mercator, 3857, false),
            Ok(())
        );
        let korean = "CONVERSION[\"Unified CS\",PARAMETER[\"Latitude of natural origin\",38],PARAMETER[\"Longitude of natural origin\",127.5],PARAMETER[\"Scale factor at natural origin\",0.9996],PARAMETER[\"False easting\",1000000],PARAMETER[\"False northing\",2000000]]";
        assert_eq!(
            validate_known_epsg_wkt_conversion_parameters(korean, 5179, false),
            Ok(())
        );
        for invalid in [
            "CONVERSION[\"missing\",PARAMETER[\"Latitude of natural origin\",0],PARAMETER[\"Longitude of natural origin\",0],PARAMETER[\"False easting\",0]]",
            "CONVERSION[\"value\",PARAMETER[\"Latitude of natural origin\",0],PARAMETER[\"Longitude of natural origin\",1],PARAMETER[\"False easting\",0],PARAMETER[\"False northing\",0]]",
            "CONVERSION[\"id\",PARAMETER[\"Latitude of natural origin\",0,ID[\"EPSG\",8802]],PARAMETER[\"Longitude of natural origin\",0],PARAMETER[\"False easting\",0],PARAMETER[\"False northing\",0]]",
            "CONVERSION[\"unit\",PARAMETER[\"Latitude of natural origin\",0,ANGLEUNIT[\"radian\",1]],PARAMETER[\"Longitude of natural origin\",0],PARAMETER[\"False easting\",0],PARAMETER[\"False northing\",0]]",
            "CONVERSION[\"duplicate\",PARAMETER[\"Latitude of natural origin\",0],PARAMETER[\"Longitude of natural origin\",0],PARAMETER[\"False easting\",0],PARAMETER[\"False easting\",0]]",
            "CONVERSION[\"nonfinite\",PARAMETER[\"Latitude of natural origin\",NaN],PARAMETER[\"Longitude of natural origin\",0],PARAMETER[\"False easting\",0],PARAMETER[\"False northing\",0]]",
        ] {
            assert_eq!(
                validate_known_epsg_wkt_conversion_parameters(invalid, 3857, false),
                Err(StoreError::InvalidSchema),
                "{invalid}"
            );
        }
    }

    #[test]
    fn rejects_crs_wkt_column_drift_and_parser_bombs() {
        for declaration in [
            "definition_12_063 BLOB NOT NULL DEFAULT 'undefined'",
            "definition_12_063 TEXT DEFAULT 'undefined'",
            "definition_12_063 TEXT NOT NULL DEFAULT 'invalid'",
        ] {
            let connection = Connection::open_in_memory().unwrap();
            create_core_metadata(&connection);
            connection
                .execute_batch(&format!(
                    "ALTER TABLE gpkg_spatial_ref_sys ADD COLUMN {declaration};"
                ))
                .unwrap();
            create_extensions(&connection);
            connection
                .execute_batch(
                    "INSERT INTO gpkg_extensions VALUES
                        ('gpkg_spatial_ref_sys', 'definition_12_063', 'gpkg_crs_wkt',
                         'Extension Title', 'read-write');",
                )
                .unwrap();
            assert_eq!(
                validate_crs_wkt_extension(&connection),
                Err(StoreError::InvalidSchema),
                "{declaration}"
            );
        }

        for invalid in [
            "UNKNOWN[\"name\"]".to_owned(),
            "GEOGCRS[name]".to_owned(),
            "GEOGCRS[\"name\"".to_owned(),
            "GEOGCRS[\"name\"];DROP TABLE roads".to_owned(),
            "GEOGCRS[\"na\0me\"]".to_owned(),
            "LOCAL_CS[\"Private\",,UNIT[\"metre\",1]]".to_owned(),
            "LOCAL_CS[\"Private\",UNIT[\"metre\",1],]".to_owned(),
            "LOCAL_CS[\"Private\" UNIT[\"metre\",1]]".to_owned(),
            "LOCAL_CS[\"Private\",UNIT[]]".to_owned(),
            "LOCAL_CS[\"Private\",UNIT[\"metre\",1)]".to_owned(),
            "LOCAL_CS[\"Private\",AXIS[north east]]".to_owned(),
            "LOCAL_CS[\"Private\",UNIT[\"metre\",@bad]]".to_owned(),
            "LOCAL_CS[\"Private\",UNIT[\"metre\",1foo]]".to_owned(),
            "LOCAL_CS[\"Private\",UNIT[\"metre\",NaN]]".to_owned(),
            "LOCAL_CS[\"Private\",UNIT[\"metre\",1e999]]".to_owned(),
            "LOCAL_CS[\"Private\",AXIS[\"x\",north-east]]".to_owned(),
            "x".repeat(MAX_CRS_WKT_BYTES + 1),
            format!(
                "GEOGCRS[\"name\",{}{}]",
                "A[".repeat(MAX_CRS_WKT_DEPTH + 1),
                "]".repeat(MAX_CRS_WKT_DEPTH + 1)
            ),
        ] {
            assert!(!valid_crs_wkt(&invalid), "{invalid}");
        }
        assert!(valid_crs_wkt(
            "GEOGCRS[\"WGS 84\",DATUM[\"World Geodetic System 1984\",ELLIPSOID[\"WGS 84\",6378137,298.257223563]],CS[ellipsoidal,2],AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"EPSG\",4326]]"
        ));
        assert!(valid_crs_wkt(
            "PROJCS(\"Projected\",GEOGCS(\"Base\",DATUM(\"Datum\",SPHEROID(\"Sphere\",6371000,0)),PRIMEM(\"Greenwich\",0),UNIT(\"degree\",0.0174532925199433)),PROJECTION(\"Mercator_1SP\"),UNIT(\"metre\",1))"
        ));
        assert!(valid_crs_wkt(
            "LOCAL_CS[\"Private \"\"grid\"\"\",LOCAL_DATUM[\"Engineering\",10000],UNIT[\"metre\",1]]"
        ));
        assert!(valid_crs_wkt(
            "LOCAL_CS[\"Private\",LOCAL_DATUM[\"Engineering\",10000],UNIT[\"metre\",1e0],AXIS[\"x\",north]]"
        ));

        let mut connection = Connection::open_in_memory().unwrap();
        create_core_metadata(&connection);
        connection
            .execute_batch(
                "ALTER TABLE gpkg_spatial_ref_sys
                    ADD COLUMN definition_12_063 TEXT NOT NULL DEFAULT 'undefined';
                 UPDATE gpkg_spatial_ref_sys
                    SET definition_12_063='GEOGCRS[\"WGS 84\",ID[\"EPSG\",4326]]'
                    WHERE srs_id=4326;",
            )
            .unwrap();
        let transaction = connection.transaction().unwrap();
        for srs_id in 1..=i64::try_from(MAX_SRS_ROWS).unwrap() {
            if srs_id != 4326 {
                transaction
                    .execute(
                        "INSERT INTO gpkg_spatial_ref_sys VALUES
                         ('Synthetic', ?1, 'ACME', ?1, 'undefined', NULL,
                          'GEOGCRS[\"Synthetic\",ID[\"ACME\",1]]')",
                        [srs_id],
                    )
                    .unwrap();
            }
        }
        transaction.commit().unwrap();
        assert_eq!(
            validate_crs_wkt_rows(&connection),
            Err(StoreError::InvalidSchema)
        );
    }

    #[test]
    fn validates_wkt_identifier_productions() {
        for invalid in [
            "LOCAL_CS[\"Private\",AUTHORITY[EPSG,\"999999\"]]",
            "LOCAL_CS[\"Private\",AUTHORITY[\"EPSG\",\"999999\",\"extra\"]]",
            "ENGCRS[\"Private\",ID[EPSG,999999]]",
            "ENGCRS[\"Private\",ID[\"EPSG\",CRS84]]",
            "ENGCRS[\"Private\",ID[\"EPSG\",999999,VERSION[\"1\"]]]",
            "ENGCRS[\"Private\",ID[\"EPSG\",999999,URI[\"urn:test\"],CITATION[\"test\"]]]",
            "ENGCRS[\"Private\",ID[\"EPSG\",999999,CITATION[\"one\",\"two\"]]]",
            "ENGCRS[\"Private\",ID[\"\",999999]]",
        ] {
            assert!(!valid_wkt_inner_productions(invalid), "{invalid}");
        }
        assert!(valid_wkt_inner_productions(
            "ENGCRS[\"Private\",ID[\"ACME\",999999,1.2,CITATION[\"registry\"],URI[\"urn:acme:999999\"]]]"
        ));
        assert!(valid_wkt_inner_productions(
            "ENGCRS[\"Private\",ID[\"ACME\",\"grid\",\"2026-08\",URI[\"urn:acme:grid\"]]]"
        ));
    }

    #[test]
    fn validates_wkt_unit_productions() {
        for valid in [
            "ENGCRS[\"Private\",LENGTHUNIT[\"metre\",1,ID[\"EPSG\",9001]]]",
            "ENGCRS[\"Private\",ANGLEUNIT[\"degree\",0.0174532925199433]]",
            "ENGCRS[\"Private\",SCALEUNIT[\"unity\",1E0]]",
            "ENGCRS[\"Private\",PARAMETRICUNIT[\"hectopascal\",100]]",
            "TIMECRS[\"Private\",TIMEUNIT[\"second\",1]]",
            "TIMECRS[\"Private\",TIMEUNIT[\"day\"]]",
            "TIMECRS[\"Private\",TIMEUNIT[\"second\",1,ID[\"EPSG\",1040]]]",
            "TIMECRS[\"Private\",TEMPORALQUANTITY[\"month\"]]",
            "TIMECRS[\"Private\",TEMPORALQUANTITY[\"second\",1]]",
            "LOCAL_CS[\"Private\",UNIT[\"metre\",1,AUTHORITY[\"EPSG\",\"9001\"]]]",
        ] {
            assert!(valid_wkt_inner_productions(valid), "{valid}");
        }
        for invalid in [
            "ENGCRS[\"Private\",LENGTHUNIT[metre,1]]",
            "ENGCRS[\"Private\",LENGTHUNIT[\"metre\",\"1\"]]",
            "ENGCRS[\"Private\",LENGTHUNIT[\"metre\",0]]",
            "ENGCRS[\"Private\",LENGTHUNIT[\"metre\",-1]]",
            "ENGCRS[\"Private\",LENGTHUNIT[\"metre\",+1]]",
            "ENGCRS[\"Private\",LENGTHUNIT[\"metre\",1,CITATION[\"bad\"]]]",
            "ENGCRS[\"Private\",LENGTHUNIT[\"metre\",1,AUTHORITY[\"EPSG\",\"9001\"]]]",
            "TIMECRS[\"Private\",TIMEUNIT[\"second\",0]]",
            "TIMECRS[\"Private\",TIMEUNIT[\"second\",-1]]",
            "TIMECRS[\"Private\",TIMEUNIT[\"second\",AUTHORITY[\"EPSG\",\"1040\"]]]",
            "TIMECRS[\"Private\",TEMPORALQUANTITY[month]]",
            "LOCAL_CS[\"Private\",UNIT[\"metre\",1,ID[\"EPSG\",9001],REMARK[\"bad\"]]]",
        ] {
            assert!(!valid_wkt_inner_productions(invalid), "{invalid}");
        }
        let identifiers = (0..=16)
            .map(|index| format!("ID[\"ACME\",{index}]"))
            .collect::<Vec<_>>()
            .join(",");
        assert!(!valid_wkt_inner_productions(&format!(
            "ENGCRS[\"Private\",LENGTHUNIT[\"metre\",1,{identifiers}]]"
        )));
    }

    #[test]
    fn validates_wkt_coordinate_system_productions() {
        for cs_type in [
            "affine",
            "Cartesian",
            "cylindrical",
            "ellipsoidal",
            "linear",
            "ordinal",
            "parametric",
            "polar",
            "spherical",
            "temporal",
            "temporalCount",
            "temporalDateTime",
            "temporalMeasure",
            "vertical",
        ] {
            let valid = format!(
                "ENGCRS[\"Private\",CS[{cs_type},2,ID[\"ACME\",1]],AXIS[\"x\",east,ORDER[1]]]"
            );
            assert!(valid_wkt_inner_productions(&valid), "{cs_type}");
        }
        for invalid in [
            "ENGCRS[\"Private\",CS[\"Cartesian\",2]]",
            "ENGCRS[\"Private\",CS[unknown,2]]",
            "ENGCRS[\"Private\",CS[Cartesian,0]]",
            "ENGCRS[\"Private\",CS[Cartesian,4]]",
            "ENGCRS[\"Private\",CS[Cartesian,2.0]]",
            "ENGCRS[\"Private\",CS[Cartesian,+2]]",
            "ENGCRS[\"Private\",CS[Cartesian,2,extra]]",
            "ENGCRS[\"Private\",CS[Cartesian,2,AUTHORITY[\"EPSG\",\"1\"]]]",
            "ENGCRS[\"Private\",AXIS[\"x\",east,ORDER[0]]]",
            "ENGCRS[\"Private\",AXIS[\"x\",east,ORDER[-1]]]",
            "ENGCRS[\"Private\",AXIS[\"x\",east,ORDER[1.0]]]",
            "ENGCRS[\"Private\",AXIS[\"x\",east,ORDER[\"1\"]]]",
            "ENGCRS[\"Private\",AXIS[\"x\",east,ORDER[1,2]]]",
        ] {
            assert!(!valid_wkt_inner_productions(invalid), "{invalid}");
        }
        let coordinate_systems = std::iter::repeat_n("CS[Cartesian,2]", 257)
            .collect::<Vec<_>>()
            .join(",");
        assert!(!valid_wkt_inner_productions(&format!(
            "ENGCRS[\"Private\",{coordinate_systems}]"
        )));
    }

    #[test]
    fn validates_wkt_axis_productions() {
        for direction in [
            "north",
            "northNorthEast",
            "northEast",
            "eastNorthEast",
            "east",
            "eastSouthEast",
            "southEast",
            "southSouthEast",
            "south",
            "southSouthWest",
            "southWest",
            "westSouthWest",
            "west",
            "westNorthWest",
            "northWest",
            "northNorthWest",
            "geocentricX",
            "geocentricY",
            "geocentricZ",
            "up",
            "down",
            "forward",
            "aft",
            "port",
            "starboard",
            "clockwise",
            "counterClockwise",
            "columnPositive",
            "columnNegative",
            "rowPositive",
            "rowNegative",
            "displayRight",
            "displayLeft",
            "displayUp",
            "displayDown",
            "future",
            "past",
            "towards",
            "awayFrom",
            "unspecified",
        ] {
            let supplement = if matches!(direction, "clockwise" | "counterClockwise") {
                ",BEARING[-45]"
            } else {
                ""
            };
            let valid = format!(
                "ENGCRS[\"Private\",AXIS[\"x\",{direction}{supplement},ORDER[1],LENGTHUNIT[\"metre\",1],ID[\"ACME\",1]]]"
            );
            assert!(valid_wkt_inner_productions(&valid), "{direction}");
        }
        for valid in [
            "GEOGCRS[\"Private\",AXIS[\"Latitude\",north,MERIDIAN[0,ANGLEUNIT[\"degree\",0.0174532925199433]]]]",
            "GEOGCS[\"Private\",AXIS[\"Latitude\",NORTH,MERIDIAN[-180,UNIT[\"degree\",0.0174532925199433]]]]",
            "ENGCRS[\"Private\",AXIS[\"rotation\",clockwise,BEARING[0]]]",
            "TIMECRS[\"Private\",AXIS[\"time\",future,TEMPORALQUANTITY[\"month\"]]]",
        ] {
            assert!(valid_wkt_inner_productions(valid), "{valid}");
        }
        for invalid in [
            "ENGCRS[\"Private\",AXIS[x,east]]",
            "ENGCRS[\"Private\",AXIS[\"\",east]]",
            "ENGCRS[\"Private\",AXIS[\"x\",\"east\"]]",
            "ENGCRS[\"Private\",AXIS[\"x\",north-east]]",
            "ENGCRS[\"Private\",AXIS[\"x\",sideways]]",
            "ENGCRS[\"Private\",AXIS[\"x\",clockwise]]",
            "ENGCRS[\"Private\",AXIS[\"x\",clockwise,ORDER[1]]]",
            "ENGCRS[\"Private\",AXIS[\"x\",east,BEARING[0]]]",
            "ENGCRS[\"Private\",AXIS[\"x\",east,MERIDIAN[0,ANGLEUNIT[\"degree\",1]]]]",
            "GEOGCRS[\"Private\",AXIS[\"x\",north,MERIDIAN[\"0\",ANGLEUNIT[\"degree\",1]]]]",
            "GEOGCRS[\"Private\",AXIS[\"x\",north,MERIDIAN[0,LENGTHUNIT[\"metre\",1]]]]",
            "GEOGCRS[\"Private\",AXIS[\"x\",north,MERIDIAN[0,ANGLEUNIT[\"degree\",1],ID[\"ACME\",1]]]]",
            "ENGCRS[\"Private\",AXIS[\"x\",clockwise,BEARING[0,1]]]",
            "ENGCRS[\"Private\",AXIS[\"x\",clockwise,BEARING[1e999]]]",
            "ENGCRS[\"Private\",AXIS[\"x\",east,LENGTHUNIT[\"metre\",1],ORDER[1]]]",
            "ENGCRS[\"Private\",AXIS[\"x\",east,ORDER[1],ORDER[2]]]",
            "ENGCRS[\"Private\",AXIS[\"x\",east,LENGTHUNIT[\"metre\",1],LENGTHUNIT[\"metre\",1]]]",
            "ENGCRS[\"Private\",AXIS[\"x\",east,AUTHORITY[\"ACME\",\"1\"]]]",
        ] {
            assert!(!valid_wkt_inner_productions(invalid), "{invalid}");
        }
        let identifiers = (0..=16)
            .map(|index| format!("ID[\"ACME\",{index}]"))
            .collect::<Vec<_>>()
            .join(",");
        assert!(!valid_wkt_inner_productions(&format!(
            "ENGCRS[\"Private\",AXIS[\"x\",east,{identifiers}]]"
        )));
        let axes = std::iter::repeat_n("AXIS[\"x\",east]", 257)
            .collect::<Vec<_>>()
            .join(",");
        assert!(!valid_wkt_inner_productions(&format!(
            "ENGCRS[\"Private\",{axes}]"
        )));
    }

    #[test]
    fn validates_wkt_ellipsoid_productions() {
        for valid in [
            "GEOGCRS[\"Private\",DATUM[\"Datum\",ELLIPSOID[\"GRS 1980\",6378137,298.257222101]]]",
            "GEOGCRS[\"Private\",DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0,LENGTHUNIT[\"metre\",1],ID[\"ACME\",1]]]]",
            "GEOGCS[\"Private\",DATUM[\"Datum\",SPHEROID[\"Legacy\",6378137,298.257223563,AUTHORITY[\"EPSG\",\"7030\"]]]]",
            "GEOGCRS[\"Private\",DATUM[\"Datum\",SPHEROID[\"Alias\",6378137,298.257223563,LENGTHUNIT[\"metre\",1],ID[\"ACME\",1],ID[\"ACME\",2]]]]",
        ] {
            assert!(valid_wkt_inner_productions(valid), "{valid}");
        }
        for invalid in [
            "GEOGCRS[\"Private\",ELLIPSOID[GRS,6378137,298.257222101]]",
            "GEOGCRS[\"Private\",ELLIPSOID[\"\",6378137,298.257222101]]",
            "GEOGCRS[\"Private\",ELLIPSOID[\"GRS\",6378137]]",
            "GEOGCRS[\"Private\",ELLIPSOID[\"GRS\",0,298.257222101]]",
            "GEOGCRS[\"Private\",ELLIPSOID[\"GRS\",-6378137,298.257222101]]",
            "GEOGCRS[\"Private\",ELLIPSOID[\"GRS\",+6378137,298.257222101]]",
            "GEOGCRS[\"Private\",ELLIPSOID[\"GRS\",\"6378137\",298.257222101]]",
            "GEOGCRS[\"Private\",ELLIPSOID[\"GRS\",1e999,298.257222101]]",
            "GEOGCRS[\"Private\",ELLIPSOID[\"GRS\",6378137,-298.257222101]]",
            "GEOGCRS[\"Private\",ELLIPSOID[\"GRS\",6378137,+298.257222101]]",
            "GEOGCRS[\"Private\",ELLIPSOID[\"GRS\",6378137,\"0\"]]",
            "GEOGCRS[\"Private\",ELLIPSOID[\"GRS\",6378137,1e999]]",
            "GEOGCRS[\"Private\",ELLIPSOID[\"GRS\",6378137,298.257222101,ANGLEUNIT[\"degree\",1]]]",
            "GEOGCRS[\"Private\",ELLIPSOID[\"GRS\",6378137,298.257222101,ID[\"ACME\",1],LENGTHUNIT[\"metre\",1]]]",
            "GEOGCRS[\"Private\",ELLIPSOID[\"GRS\",6378137,298.257222101,AUTHORITY[\"EPSG\",\"7030\"]]]",
            "GEOGCRS[\"Private\",SPHEROID[\"GRS\",6378137,298.257222101,ID[\"ACME\",1],AUTHORITY[\"EPSG\",\"7030\"]]]",
            "GEOGCRS[\"Private\",SPHEROID[\"GRS\",6378137,298.257222101,AUTHORITY[\"EPSG\",\"7030\"],AUTHORITY[\"EPSG\",\"7030\"]]]",
            "GEOGCRS[\"Private\",ELLIPSOID[\"GRS\",6378137,298.257222101,REMARK[\"bad\"]]]",
        ] {
            assert!(!valid_wkt_inner_productions(invalid), "{invalid}");
        }
        let identifiers = (0..=16)
            .map(|index| format!("ID[\"ACME\",{index}]"))
            .collect::<Vec<_>>()
            .join(",");
        assert!(!valid_wkt_inner_productions(&format!(
            "GEOGCRS[\"Private\",ELLIPSOID[\"GRS\",6378137,298.257222101,{identifiers}]]"
        )));
        let ellipsoids = std::iter::repeat_n("ELLIPSOID[\"GRS\",6378137,298.257222101]", 257)
            .collect::<Vec<_>>()
            .join(",");
        assert!(!valid_wkt_inner_productions(&format!(
            "GEOGCRS[\"Private\",{ellipsoids}]"
        )));
    }

    #[test]
    fn validates_wkt_prime_meridian_productions() {
        for valid in [
            "GEOGCRS[\"Private\",PRIMEM[\"Greenwich\",0]]",
            "GEOGCRS[\"Private\",PRIMEM[\"Paris\",2.33722917,ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"EPSG\",8903]]]",
            "GEOGCRS[\"Private\",PRIMEMERIDIAN[\"Greenwich\",0,ID[\"EPSG\",8901]]]",
            "GEOGCS[\"Private\",PRIMEM[\"Greenwich\",0,AUTHORITY[\"EPSG\",\"8901\"]]]",
            "GEOGCRS[\"Private\",PRIMEM[\"West\",-17.6666666667,ID[\"ACME\",1],ID[\"ACME\",2]]]",
        ] {
            assert!(valid_wkt_inner_productions(valid), "{valid}");
        }
        for invalid in [
            "GEOGCRS[\"Private\",PRIMEM[Greenwich,0]]",
            "GEOGCRS[\"Private\",PRIMEM[\"\",0]]",
            "GEOGCRS[\"Private\",PRIMEM[\"Greenwich\"]]",
            "GEOGCRS[\"Private\",PRIMEM[\"Greenwich\",\"0\"]]",
            "GEOGCRS[\"Private\",PRIMEM[\"Greenwich\",NaN]]",
            "GEOGCRS[\"Private\",PRIMEM[\"Greenwich\",1e999]]",
            "GEOGCRS[\"Private\",PRIMEM[\"Greenwich\",0,LENGTHUNIT[\"metre\",1]]]",
            "GEOGCRS[\"Private\",PRIMEM[\"Greenwich\",0,ID[\"EPSG\",8901],ANGLEUNIT[\"degree\",0.0174532925199433]]]",
            "GEOGCRS[\"Private\",PRIMEM[\"Greenwich\",0,AUTHORITY[\"EPSG\",\"8901\"],ID[\"EPSG\",8901]]]",
            "GEOGCRS[\"Private\",PRIMEM[\"Greenwich\",0,AUTHORITY[\"EPSG\",\"8901\"],AUTHORITY[\"EPSG\",\"8901\"]]]",
            "GEOGCRS[\"Private\",PRIMEM[\"Greenwich\",0,REMARK[\"bad\"]]]",
        ] {
            assert!(!valid_wkt_inner_productions(invalid), "{invalid}");
        }
        let identifiers = (0..=16)
            .map(|index| format!("ID[\"ACME\",{index}]"))
            .collect::<Vec<_>>()
            .join(",");
        assert!(!valid_wkt_inner_productions(&format!(
            "GEOGCRS[\"Private\",PRIMEM[\"Greenwich\",0,{identifiers}]]"
        )));
        let prime_meridians = std::iter::repeat_n("PRIMEM[\"Greenwich\",0]", 257)
            .collect::<Vec<_>>()
            .join(",");
        assert!(!valid_wkt_inner_productions(&format!(
            "GEOGCRS[\"Private\",{prime_meridians}]"
        )));
    }

    #[test]
    fn validates_wkt_method_productions() {
        for valid in [
            direct_projected_wkt("CONVERSION[\"Operation\",METHOD[\"Transverse Mercator\"]]"),
            direct_projected_wkt(
                "CONVERSION[\"Operation\",METHOD[\"Transverse Mercator\",ID[\"EPSG\",9807],ID[\"ACME\",1]]]",
            ),
            "PROJCS[\"Private\",PROJECTION[\"Transverse_Mercator\"]]".to_owned(),
            "PROJCS[\"Private\",PROJECTION[\"Transverse_Mercator\",AUTHORITY[\"EPSG\",\"9807\"]]]"
                .to_owned(),
        ] {
            assert!(valid_wkt_inner_productions(&valid), "{valid}");
        }
        for invalid in [
            "PROJCRS[\"Private\",METHOD[Transverse_Mercator]]",
            "PROJCRS[\"Private\",METHOD[\"\"]]",
            "PROJCRS[\"Private\",METHOD[]]",
            "PROJCRS[\"Private\",METHOD[\"TM\",AUTHORITY[\"EPSG\",\"9807\"]]]",
            "PROJCS[\"Private\",PROJECTION[\"TM\",ID[\"EPSG\",9807]]]",
            "PROJCS[\"Private\",PROJECTION[\"TM\",AUTHORITY[\"EPSG\",\"9807\"],AUTHORITY[\"EPSG\",\"9807\"]]]",
            "PROJCRS[\"Private\",METHOD[\"TM\",REMARK[\"bad\"]]]",
            "PROJCRS[\"Private\",METHOD[\"TM\",1]]",
        ] {
            assert!(!valid_wkt_inner_productions(invalid), "{invalid}");
        }
        let identifiers = (0..=16)
            .map(|index| format!("ID[\"ACME\",{index}]"))
            .collect::<Vec<_>>()
            .join(",");
        assert!(!valid_crs_wkt(&format!(
            "PROJCRS[\"Private\",METHOD[\"TM\",{identifiers}]]"
        )));
        let methods = std::iter::repeat_n("METHOD[\"TM\"]", 257)
            .collect::<Vec<_>>()
            .join(",");
        assert!(!valid_crs_wkt(&format!("PROJCRS[\"Private\",{methods}]")));
    }

    #[test]
    fn validates_wkt_conversion_container_productions() {
        for valid in [
            direct_projected_wkt("CONVERSION[\"Operation\",METHOD[\"Transverse Mercator\"]]"),
            direct_projected_wkt(
                "CONVERSION[\"Operation\",METHOD[\"Transverse Mercator\"],PARAMETER[\"False easting\",0],ID[\"EPSG\",16031],ID[\"ACME\",1]]",
            ),
            derived_projected_wkt(
                "",
                "DERIVINGCONVERSION[\"Operation\",METHOD[\"Point motion\"],PARAMETER[\"Epoch\",2020,TIMEUNIT[\"year\",31556925.445]],PARAMETERFILE[\"Velocity grid\",\"velocity.tif\",ID[\"ACME\",1]],ID[\"ACME\",2]]",
                "CS[ordinal,2],AXIS[\"I\",north],AXIS[\"J\",east]",
                "",
            ),
        ] {
            assert!(valid_crs_wkt(&valid), "{valid}");
        }
        for invalid in [
            "PROJCRS[\"Private\",CONVERSION[Operation,METHOD[\"TM\"]]]",
            "PROJCRS[\"Private\",CONVERSION[\"\",METHOD[\"TM\"]]]",
            "PROJCRS[\"Private\",CONVERSION[\"Operation\"]]",
            "PROJCRS[\"Private\",CONVERSION[\"Operation\",PARAMETER[\"False easting\",0],METHOD[\"TM\"]]]",
            "PROJCRS[\"Private\",CONVERSION[\"Operation\",METHOD[\"TM\"],METHOD[\"TM\"]]]",
            "DERIVEDPROJCRS[\"Private\",DERIVINGCONVERSION[\"Operation\",PROJECTION[\"TM\"]]]",
            "PROJCRS[\"Private\",CONVERSION[\"Operation\",METHOD[\"TM\"],PARAMETERFILE[\"Grid\",\"grid.tif\"]]]",
            "PROJCRS[\"Private\",CONVERSION[\"Operation\",METHOD[\"TM\"],ID[\"ACME\",1],PARAMETER[\"False easting\",0]]]",
            "PROJCRS[\"Private\",CONVERSION[\"Operation\",METHOD[\"TM\"],AUTHORITY[\"EPSG\",\"16031\"]]]",
            "GEOGCRS[\"Private\",CONVERSION[\"Operation\",METHOD[\"TM\"]]]",
            "PROJCRS[\"Private\",BASEGEOGCRS[\"Base\",CONVERSION[\"Operation\",METHOD[\"TM\"]]]]]",
            "PROJCRS[\"Private\",DERIVINGCONVERSION[\"Operation\",METHOD[\"TM\"]]]",
            "DERIVEDPROJCRS[\"Private\",PARAMETERFILE[\"Grid\",\"grid.tif\"]]",
            "DERIVEDPROJCRS[\"Private\",PARAMETERFILE[Grid,\"grid.tif\"]]",
            "DERIVEDPROJCRS[\"Private\",PARAMETERFILE[\"\",\"grid.tif\"]]",
            "DERIVEDPROJCRS[\"Private\",PARAMETERFILE[\"Grid\",\"\"]]",
            "DERIVEDPROJCRS[\"Private\",PARAMETERFILE[\"Grid\"]]",
            "DERIVEDPROJCRS[\"Private\",PARAMETERFILE[\"Grid\",\"grid.tif\",AUTHORITY[\"ACME\",\"1\"]]]",
        ] {
            assert!(!valid_crs_wkt(invalid), "{invalid}");
        }

        let identifiers = (0..=16)
            .map(|index| format!("ID[\"ACME\",{index}]"))
            .collect::<Vec<_>>()
            .join(",");
        assert!(!valid_crs_wkt(&format!(
            "PROJCRS[\"Private\",CONVERSION[\"Operation\",METHOD[\"TM\"],{identifiers}]]"
        )));
        let parameters = std::iter::repeat_n("PARAMETER[\"False easting\",0]", 257)
            .collect::<Vec<_>>()
            .join(",");
        assert!(!valid_crs_wkt(&format!(
            "PROJCRS[\"Private\",CONVERSION[\"Operation\",METHOD[\"TM\"],{parameters}]]"
        )));
        let files = std::iter::repeat_n("PARAMETERFILE[\"Grid\",\"grid.tif\"]", 257)
            .collect::<Vec<_>>()
            .join(",");
        assert!(!valid_crs_wkt(&format!(
            "DERIVEDPROJCRS[\"Private\",DERIVINGCONVERSION[\"Operation\",METHOD[\"Grid\"],{files}]]"
        )));
        let bounded_files = std::iter::repeat_n("PARAMETERFILE[\"Grid\",\"grid.tif\"]", 256)
            .collect::<Vec<_>>()
            .join(",");
        assert!(!valid_crs_wkt(&format!(
            "DERIVEDPROJCRS[\"Private\",DERIVINGCONVERSION[\"One\",METHOD[\"Grid\"],{bounded_files}],DERIVINGCONVERSION[\"Two\",METHOD[\"Grid\"],PARAMETERFILE[\"Grid\",\"grid.tif\"]]]"
        )));
        let conversions = std::iter::repeat_n(
            "CONVERSION[\"Operation\",METHOD[\"Transverse Mercator\"]]",
            257,
        )
        .collect::<Vec<_>>()
        .join(",");
        assert!(!valid_crs_wkt(&format!(
            "PROJCRS[\"Private\",{conversions}]"
        )));
    }

    #[test]
    fn validates_wkt_parameter_productions() {
        for valid in [
            "PROJCRS[\"Private\",PARAMETER[\"Longitude of origin\",0]]",
            "PROJCRS[\"Private\",PARAMETER[\"False easting\",-500000,LENGTHUNIT[\"metre\",1],ID[\"EPSG\",8806]]]",
            "PROJCRS[\"Private\",PARAMETER[\"Scale factor\",0.9996,SCALEUNIT[\"unity\",1],ID[\"EPSG\",8805],ID[\"ACME\",1]]]",
            "PROJCS[\"Private\",PARAMETER[\"central_meridian\",127.5]]",
            "TIMECRS[\"Private\",PARAMETER[\"Epoch offset\",0,TEMPORALQUANTITY[\"day\"]]]",
        ] {
            assert!(valid_wkt_inner_productions(valid), "{valid}");
        }
        for invalid in [
            "PROJCRS[\"Private\",PARAMETER[Origin,0]]",
            "PROJCRS[\"Private\",PARAMETER[\"\",0]]",
            "PROJCRS[\"Private\",PARAMETER[\"Origin\"]]",
            "PROJCRS[\"Private\",PARAMETER[\"Origin\",\"0\"]]",
            "PROJCRS[\"Private\",PARAMETER[\"Origin\",NaN]]",
            "PROJCRS[\"Private\",PARAMETER[\"Origin\",1e999]]",
            "PROJCRS[\"Private\",PARAMETER[\"Origin\",0,UNIT[\"degree\",1]]]",
            "PROJCRS[\"Private\",PARAMETER[\"Origin\",0,ID[\"EPSG\",8802],ANGLEUNIT[\"degree\",0.0174532925199433]]]",
            "PROJCRS[\"Private\",PARAMETER[\"Origin\",0,AUTHORITY[\"EPSG\",\"8802\"]]]",
            "PROJCRS[\"Private\",PARAMETER[\"Origin\",0,REMARK[\"bad\"]]]",
        ] {
            assert!(!valid_wkt_inner_productions(invalid), "{invalid}");
        }
        let identifiers = (0..=16)
            .map(|index| format!("ID[\"ACME\",{index}]"))
            .collect::<Vec<_>>()
            .join(",");
        assert!(!valid_wkt_inner_productions(&format!(
            "PROJCRS[\"Private\",PARAMETER[\"Origin\",0,{identifiers}]]"
        )));
        let parameters = std::iter::repeat_n("PARAMETER[\"Origin\",0]", 257)
            .collect::<Vec<_>>()
            .join(",");
        assert!(!valid_wkt_inner_productions(&format!(
            "PROJCRS[\"Private\",{parameters}]"
        )));
    }

    #[test]
    fn validates_wkt_base_geodetic_crs_productions() {
        for valid in [
            "PROJCRS[\"Private\",BASEGEOGCRS[\"WGS 84\",DATUM[\"World Geodetic System 1984\",ELLIPSOID[\"WGS 84\",6378137,298.257223563]]]]",
            "PROJECTEDCRS[\"Private\",BASEGEODCRS[\"Dynamic frame\",DYNAMIC[FRAMEEPOCH[2020]],TRF[\"Frame\",ELLIPSOID[\"Sphere\",6371000,0]],PRIMEM[\"Greenwich\",0],ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"ACME\",1]]]",
            "PROJCRS[\"Private\",BASEGEOGCRS[\"Ensemble\",ENSEMBLE[\"Frames\",MEMBER[\"A\"],MEMBER[\"B\"],ELLIPSOID[\"Sphere\",6371000,0],ENSEMBLEACCURACY[1]],ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"ACME\",1],ID[\"ACME\",2]]]",
            "PROJCRS[\"Private\",BASEGEODETICCRS[\"Compatibility alias\",GEODETICDATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0]],PRIMEMERIDIAN[\"Greenwich\",0]]]",
        ] {
            assert!(valid_wkt_inner_productions(valid), "{valid}");
        }
        for invalid in [
            "PROJCRS[\"Private\",BASEGEOGCRS[WGS84,DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0]]]]",
            "PROJCRS[\"Private\",BASEGEOGCRS[\"\",DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0]]]]",
            "PROJCRS[\"Private\",BASEGEOGCRS[\"WGS84\"]]",
            "PROJCRS[\"Private\",BASEGEOGCRS[\"WGS84\",DYNAMIC[FRAMEEPOCH[2020]],ENSEMBLE[\"Frames\",MEMBER[\"A\"],MEMBER[\"B\"],ELLIPSOID[\"Sphere\",6371000,0],ENSEMBLEACCURACY[1]]]]",
            "PROJCRS[\"Private\",BASEGEOGCRS[\"WGS84\",ENSEMBLE[\"Frames\",MEMBER[\"A\"],MEMBER[\"B\"],ELLIPSOID[\"Sphere\",6371000,0],ENSEMBLEACCURACY[1]],PRIMEM[\"Greenwich\",0]]]",
            "PROJCRS[\"Private\",BASEGEOGCRS[\"WGS84\",DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0]],ANGLEUNIT[\"degree\",0.0174532925199433],PRIMEM[\"Greenwich\",0]]]",
            "PROJCRS[\"Private\",BASEGEOGCRS[\"WGS84\",DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0]],PRIMEM[\"Greenwich\",0],PRIMEMERIDIAN[\"Greenwich\",0]]]",
            "PROJCRS[\"Private\",BASEGEOGCRS[\"WGS84\",DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0]],ANGLEUNIT[\"degree\",0.0174532925199433],ANGLEUNIT[\"degree\",0.0174532925199433]]]",
            "PROJCRS[\"Private\",BASEGEOGCRS[\"WGS84\",DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0]],AUTHORITY[\"ACME\",\"1\"]]]",
        ] {
            assert!(!valid_wkt_inner_productions(invalid), "{invalid}");
        }

        let identifiers = (0..=16)
            .map(|index| format!("ID[\"ACME\",{index}]"))
            .collect::<Vec<_>>()
            .join(",");
        assert!(!valid_wkt_inner_productions(&format!(
            "PROJCRS[\"Private\",BASEGEOGCRS[\"WGS84\",DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0]],{identifiers}]]"
        )));
        let base_crs = std::iter::repeat_n(
            "BASEGEOGCRS[\"WGS84\",DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0]]]",
            257,
        )
        .collect::<Vec<_>>()
        .join(",");
        assert!(!valid_wkt_inner_productions(&format!(
            "PROJCRS[\"Private\",{base_crs}]"
        )));
    }

    #[test]
    fn validates_wkt_base_projected_crs_productions() {
        let base = "BASEGEOGCRS[\"WGS84\",DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0]]]";
        let conversion =
            "CONVERSION[\"Map\",METHOD[\"Transverse Mercator\"],PARAMETER[\"False easting\",0]]";
        for valid in [
            derived_projected_wkt(
                "",
                "DERIVINGCONVERSION[\"Grid\",METHOD[\"Affine\"]]",
                "CS[ordinal,2],AXIS[\"I\",north],AXIS[\"J\",east]",
                "",
            ),
            derived_projected_wkt(
                ",ID[\"ACME\",1],ID[\"ACME\",2]",
                "DERIVINGCONVERSION[\"Grid\",METHOD[\"Affine\"]]",
                "CS[ordinal,2],AXIS[\"I\",north],AXIS[\"J\",east]",
                "",
            ),
        ] {
            assert!(valid_crs_wkt(&valid), "{valid}");
        }
        for invalid in [
            format!("PROJCRS[\"Private\",BASEPROJCRS[\"Base\",{base},{conversion}]]"),
            format!("DERIVEDPROJCRS[\"Private\",BASEPROJCRS[Base,{base},{conversion}]]"),
            "DERIVEDPROJCRS[\"Private\",BASEPROJCRS[\"Base\"]]".to_owned(),
            format!("DERIVEDPROJCRS[\"Private\",BASEPROJCRS[\"Base\",{conversion},{base}]]"),
            format!(
                "DERIVEDPROJCRS[\"Private\",BASEPROJCRS[\"Base\",{base},DERIVINGCONVERSION[\"Map\",METHOD[\"TM\"]]]]"
            ),
            format!(
                "DERIVEDPROJCRS[\"Private\",BASEPROJCRS[\"Base\",{base},{conversion},CS[Cartesian,2]]]"
            ),
            format!(
                "DERIVEDPROJCRS[\"Private\",BASEPROJCRS[\"Base\",{base},{conversion},AUTHORITY[\"ACME\",\"1\"]]]"
            ),
        ] {
            assert!(!valid_crs_wkt(&invalid), "{invalid}");
        }

        let identifiers = (0..=16)
            .map(|index| format!("ID[\"ACME\",{index}]"))
            .collect::<Vec<_>>()
            .join(",");
        assert!(!valid_crs_wkt(&format!(
            "DERIVEDPROJCRS[\"Private\",BASEPROJCRS[\"Base\",{base},{conversion},{identifiers}]]"
        )));
        let base_projected =
            std::iter::repeat_n(format!("BASEPROJCRS[\"Base\",{base},{conversion}]"), 257)
                .collect::<Vec<_>>()
                .join(",");
        assert!(!valid_crs_wkt(&format!(
            "DERIVEDPROJCRS[\"Private\",{base_projected}]"
        )));
    }

    #[test]
    fn validates_wkt_derived_projected_crs_root_production() {
        let deriving = "DERIVINGCONVERSION[\"Grid\",METHOD[\"Affine\"]]";
        for valid in [
            derived_projected_wkt("", deriving, "CS[ordinal,1],AXIS[\"I\",north]", ""),
            derived_projected_wkt(
                "",
                deriving,
                "CS[ordinal,2],AXIS[\"I\",north],AXIS[\"J\",east]",
                "",
            ),
            derived_projected_wkt(
                "",
                deriving,
                "CS[Cartesian,2],AXIS[\"X\",east,ORDER[1]],AXIS[\"Y\",north,ORDER[2]],LENGTHUNIT[\"metre\",1]",
                "USAGE[SCOPE[\"Survey\"],AREA[\"Site\"]],USAGE[SCOPE[\"Backup\"],BBOX[-10,-20,10,20]],ID[\"ACME\",1],REMARK[\"Verified\"]",
            ),
            derived_projected_wkt(
                "",
                deriving,
                "CS[polar,2],AXIS[\"Distance\",awayFrom,LENGTHUNIT[\"metre\",1]],AXIS[\"Bearing\",clockwise,BEARING[0],ANGLEUNIT[\"degree\",0.0174532925199433]]",
                "SCOPE[\"Survey\"],AREA[\"Site\"],BBOX[-10,-20,10,20],VERTICALEXTENT[0,100],TIMEEXTENT[2020-01-01,2021-01-01],ID[\"ACME\",1]",
            ),
        ] {
            assert!(valid_crs_wkt(&valid), "{valid}");
        }
    }

    #[test]
    fn rejects_invalid_wkt_derived_projected_crs_root_production() {
        let deriving = "DERIVINGCONVERSION[\"Grid\",METHOD[\"Affine\"]]";
        let valid_base = "BASEPROJCRS[\"Base\",BASEGEOGCRS[\"WGS84\",DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0]]],CONVERSION[\"Map\",METHOD[\"TM\"]]]";
        for invalid in [
            format!("DERIVEDPROJCRS[\"Private\",{valid_base},{deriving}]"),
            format!(
                "DERIVEDPROJCRS[\"Private\",{deriving},{valid_base},CS[ordinal,1],AXIS[\"I\",north]]"
            ),
            derived_projected_wkt(
                "",
                deriving,
                "CS[vertical,1],AXIS[\"H\",up,LENGTHUNIT[\"metre\",1]]",
                "",
            ),
            derived_projected_wkt(
                "",
                deriving,
                "CS[Cartesian,1],AXIS[\"X\",east,LENGTHUNIT[\"metre\",1]]",
                "",
            ),
            derived_projected_wkt(
                "",
                deriving,
                "CS[Cartesian,2],AXIS[\"X\",east,LENGTHUNIT[\"metre\",1]]",
                "",
            ),
            derived_projected_wkt(
                "",
                deriving,
                "CS[Cartesian,2],AXIS[\"X\",east,ORDER[1],LENGTHUNIT[\"metre\",1]],AXIS[\"Y\",north,LENGTHUNIT[\"metre\",1]]",
                "",
            ),
            derived_projected_wkt(
                "",
                deriving,
                "CS[Cartesian,2],AXIS[\"X\",east,ORDER[2],LENGTHUNIT[\"metre\",1]],AXIS[\"Y\",north,ORDER[1],LENGTHUNIT[\"metre\",1]]",
                "",
            ),
            derived_projected_wkt(
                "",
                deriving,
                "CS[ordinal,2],AXIS[\"I\",north,LENGTHUNIT[\"metre\",1]],AXIS[\"J\",east]",
                "",
            ),
            derived_projected_wkt(
                "",
                deriving,
                "CS[Cartesian,2],AXIS[\"X\",east],AXIS[\"Y\",north]",
                "",
            ),
            derived_projected_wkt(
                "",
                deriving,
                "CS[Cartesian,2],AXIS[\"X\",east,LENGTHUNIT[\"metre\",1]],AXIS[\"Y\",north,LENGTHUNIT[\"metre\",1]],LENGTHUNIT[\"metre\",1]",
                "",
            ),
            derived_projected_wkt(
                "",
                deriving,
                "CS[ordinal,2],AXIS[\"I\",north],AXIS[\"J\",east]",
                "ID[\"ACME\",1],USAGE[SCOPE[\"late\"]]",
            ),
            derived_projected_wkt(
                "",
                deriving,
                "CS[ordinal,2],AXIS[\"I\",north],AXIS[\"J\",east]",
                "USAGE[SCOPE[\"new\"]],SCOPE[\"legacy\"]",
            ),
            derived_projected_wkt(
                "",
                deriving,
                "CS[ordinal,2],AXIS[\"I\",north],AXIS[\"J\",east]",
                "REMARK[\"one\"],REMARK[\"two\"]",
            ),
        ] {
            assert!(!valid_crs_wkt(&invalid), "{invalid}");
        }

        let identifiers = (0..=16)
            .map(|index| format!("ID[\"ACME\",{index}]"))
            .collect::<Vec<_>>()
            .join(",");
        assert!(!valid_crs_wkt(&derived_projected_wkt(
            "",
            deriving,
            "CS[ordinal,1],AXIS[\"I\",north]",
            &identifiers,
        )));
        let roots = std::iter::repeat_n(
            "DERIVEDPROJCRS[\"D\",BASEPROJCRS[\"B\",BASEGEOGCRS[\"G\",DATUM[\"D\",ELLIPSOID[\"E\",1,0]]],CONVERSION[\"C\",METHOD[\"M\"]]],DERIVINGCONVERSION[\"D\",METHOD[\"M\"]],CS[ordinal,1],AXIS[\"A\",north]]",
            257,
        )
        .collect::<Vec<_>>()
        .join(",");
        assert!(!valid_crs_wkt(&format!("COMPOUNDCRS[\"C\",{roots}]")));
    }

    #[test]
    fn validates_wkt_derived_vertical_crs_root_production() {
        let base = "BASEVERTCRS[\"Base\",VDATUM[\"Datum\"]]";
        let deriving = "DERIVINGCONVERSION[\"Shift\",METHOD[\"Offset\"]]";
        for valid in [
            format!(
                "VERTCRS[\"Derived\",{base},{deriving},CS[vertical,1],AXIS[\"Height\",up],LENGTHUNIT[\"metre\",1]]"
            ),
            format!(
                "VERTICALCRS[\"Derived\",{base},{deriving},CS[vertical,1],AXIS[\"Depth\",down,ORDER[1],LENGTHUNIT[\"metre\",1]],USAGE[SCOPE[\"Survey\"],AREA[\"Site\"]],ID[\"ACME\",1],REMARK[\"Verified\"]]"
            ),
        ] {
            assert!(valid_crs_wkt(&valid), "{valid}");
        }
        for invalid in [
            format!("VERTCRS[\"Derived\",{base},{deriving}]"),
            format!(
                "VERTCRS[\"Derived\",{deriving},{base},CS[vertical,1],AXIS[\"H\",up],LENGTHUNIT[\"metre\",1]]"
            ),
            format!(
                "VERTCRS[\"Derived\",{base},{deriving},CS[Cartesian,1],AXIS[\"H\",up],LENGTHUNIT[\"metre\",1]]"
            ),
            format!(
                "VERTCRS[\"Derived\",{base},{deriving},CS[vertical,2],AXIS[\"H\",up],LENGTHUNIT[\"metre\",1]]"
            ),
            format!(
                "VERTCRS[\"Derived\",{base},{deriving},CS[vertical,1],AXIS[\"H\",north],LENGTHUNIT[\"metre\",1]]"
            ),
            format!(
                "VERTCRS[\"Derived\",{base},{deriving},CS[vertical,1],AXIS[\"H\",up,ORDER[2]],LENGTHUNIT[\"metre\",1]]"
            ),
            format!("VERTCRS[\"Derived\",{base},{deriving},CS[vertical,1],AXIS[\"H\",up]]"),
            format!(
                "VERTCRS[\"Derived\",{base},{deriving},CS[vertical,1],AXIS[\"H\",up,ANGLEUNIT[\"degree\",0.0174532925199433]]]"
            ),
            format!(
                "VERTCRS[\"Derived\",{base},{deriving},CS[vertical,1],AXIS[\"H\",up,LENGTHUNIT[\"metre\",1]],LENGTHUNIT[\"metre\",1]]"
            ),
        ] {
            assert!(!valid_crs_wkt(&invalid), "{invalid}");
        }

        let roots = std::iter::repeat_n(
            "VERTCRS[\"D\",BASEVERTCRS[\"B\",VDATUM[\"D\"]],DERIVINGCONVERSION[\"C\",METHOD[\"M\"]],CS[vertical,1],AXIS[\"H\",up],LENGTHUNIT[\"metre\",1]]",
            257,
        )
        .collect::<Vec<_>>()
        .join(",");
        assert!(!valid_crs_wkt(&format!("COMPOUNDCRS[\"C\",{roots}]")));
    }

    #[test]
    fn validates_wkt_derived_engineering_parametric_and_temporal_roots() {
        let deriving = "DERIVINGCONVERSION[\"Shift\",METHOD[\"Offset\"]]";
        for valid in [
            format!(
                "ENGCRS[\"Derived\",BASEENGCRS[\"Base\",EDATUM[\"Datum\"]],{deriving},CS[linear,1],AXIS[\"Distance\",forward,LENGTHUNIT[\"metre\",1]]]"
            ),
            format!(
                "ENGINEERINGCRS[\"Derived\",BASEENGCRS[\"Base\",ENGINEERINGDATUM[\"Datum\"]],{deriving},CS[Cartesian,2],AXIS[\"X\",forward,ORDER[1]],AXIS[\"Y\",starboard,ORDER[2]],LENGTHUNIT[\"metre\",1],USAGE[SCOPE[\"Site\"],AREA[\"Plant\"]]]"
            ),
            format!(
                "PARAMETRICCRS[\"Derived\",BASEPARAMCRS[\"Base\",PDATUM[\"Datum\"]],{deriving},CS[parametric,1],AXIS[\"Pressure\",up],PARAMETRICUNIT[\"pascal\",1]]"
            ),
            format!(
                "PARAMETRICCRS[\"Derived\",BASEPARAMCRS[\"Base\",PARAMETRICDATUM[\"Datum\"]],{deriving},CS[parametric,1],AXIS[\"Pressure\",down,ORDER[1],PARAMETRICUNIT[\"pascal\",1]],ID[\"ACME\",1]]"
            ),
            format!(
                "TIMECRS[\"Derived\",BASETIMECRS[\"Base\",TDATUM[\"Datum\"]],{deriving},CS[temporalDateTime,1],AXIS[\"Time\",future]]"
            ),
            format!(
                "TIMECRS[\"Derived\",BASETIMECRS[\"Base\",TIMEDATUM[\"Datum\"]],{deriving},CS[temporalCount,1],AXIS[\"Time\",past,ORDER[1],TIMEUNIT[\"second\",1]]]"
            ),
            format!(
                "TIMECRS[\"Derived\",BASETIMECRS[\"Base\",TDATUM[\"Datum\"]],{deriving},CS[temporalMeasure,1],AXIS[\"Time\",future,TEMPORALQUANTITY[\"year\"]],REMARK[\"Verified\"]]"
            ),
        ] {
            assert!(valid_crs_wkt(&valid), "{valid}");
        }
    }

    #[test]
    fn rejects_invalid_derived_engineering_parametric_and_temporal_roots() {
        let deriving = "DERIVINGCONVERSION[\"Shift\",METHOD[\"Offset\"]]";
        let eng_base = "BASEENGCRS[\"Base\",EDATUM[\"Datum\"]]";
        let param_base = "BASEPARAMCRS[\"Base\",PDATUM[\"Datum\"]]";
        let time_base = "BASETIMECRS[\"Base\",TDATUM[\"Datum\"]]";
        for invalid in [
            format!("ENGCRS[\"Derived\",{eng_base},{deriving}]"),
            format!(
                "ENGCRS[\"Derived\",{deriving},{eng_base},CS[linear,1],AXIS[\"X\",forward,LENGTHUNIT[\"metre\",1]]]"
            ),
            format!(
                "ENGCRS[\"Derived\",{eng_base},{deriving},CS[vertical,1],AXIS[\"X\",up,LENGTHUNIT[\"metre\",1]]]"
            ),
            format!(
                "ENGCRS[\"Derived\",{eng_base},{deriving},CS[Cartesian,1],AXIS[\"X\",forward,LENGTHUNIT[\"metre\",1]]]"
            ),
            format!(
                "ENGCRS[\"Derived\",{eng_base},{deriving},CS[Cartesian,2],AXIS[\"X\",forward],AXIS[\"Y\",starboard]]"
            ),
            format!(
                "PARAMETRICCRS[\"Derived\",{param_base},{deriving},CS[linear,1],AXIS[\"P\",up,PARAMETRICUNIT[\"pascal\",1]]]"
            ),
            format!(
                "PARAMETRICCRS[\"Derived\",{param_base},{deriving},CS[parametric,2],AXIS[\"P\",up,PARAMETRICUNIT[\"pascal\",1]]]"
            ),
            format!(
                "PARAMETRICCRS[\"Derived\",{param_base},{deriving},CS[parametric,1],AXIS[\"P\",up]]"
            ),
            format!(
                "PARAMETRICCRS[\"Derived\",{param_base},{deriving},CS[parametric,1],AXIS[\"P\",up,LENGTHUNIT[\"metre\",1]]]"
            ),
            format!(
                "PARAMETRICCRS[\"Derived\",{param_base},{deriving},CS[parametric,1],AXIS[\"P\",up,PARAMETRICUNIT[\"pascal\",1]],PARAMETRICUNIT[\"pascal\",1]]"
            ),
            format!(
                "TIMECRS[\"Derived\",{time_base},{deriving},CS[temporalDateTime,1],AXIS[\"Time\",sideways]]"
            ),
            format!(
                "TIMECRS[\"Derived\",{time_base},{deriving},CS[temporalDateTime,1],AXIS[\"Time\",future,TIMEUNIT[\"second\",1]]]"
            ),
            format!(
                "TIMECRS[\"Derived\",{time_base},{deriving},CS[temporalCount,1],AXIS[\"Time\",future]]"
            ),
            format!(
                "TIMECRS[\"Derived\",{time_base},{deriving},CS[temporalMeasure,1],AXIS[\"Time\",future,LENGTHUNIT[\"metre\",1]]]"
            ),
            format!(
                "TIMECRS[\"Derived\",{time_base},{deriving},CS[temporalCount,2],AXIS[\"Time\",future,TIMEUNIT[\"second\",1]]]"
            ),
        ] {
            assert!(!valid_crs_wkt(&invalid), "{invalid}");
        }

        let roots = std::iter::repeat_n(
            "ENGCRS[\"D\",BASEENGCRS[\"B\",EDATUM[\"D\"]],DERIVINGCONVERSION[\"C\",METHOD[\"M\"]],CS[linear,1],AXIS[\"X\",forward,LENGTHUNIT[\"metre\",1]]]",
            257,
        )
        .collect::<Vec<_>>()
        .join(",");
        assert!(!valid_crs_wkt(&format!("COMPOUNDCRS[\"C\",{roots}]")));
    }

    #[test]
    fn validates_wkt_derived_geodetic_and_geographic_roots() {
        let datum = "DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0]]";
        let deriving = "DERIVINGCONVERSION[\"Shift\",METHOD[\"Rotation\"]]";
        for valid in [
            format!(
                "GEODCRS[\"Derived\",BASEGEODCRS[\"Base\",{datum}],{deriving},CS[Cartesian,3],AXIS[\"(X)\",geocentricX],AXIS[\"(Y)\",geocentricY],AXIS[\"(Z)\",geocentricZ],LENGTHUNIT[\"metre\",1]]"
            ),
            format!(
                "GEODETICCRS[\"Derived\",BASEGEODETICCRS[\"Base\",DYNAMIC[FRAMEEPOCH[2020]],TRF[\"Frame\",ELLIPSOID[\"Sphere\",6371000,0]],PRIMEM[\"Greenwich\",0]],{deriving},CS[spherical,3],AXIS[\"Radius\",awayFrom,LENGTHUNIT[\"metre\",1]],AXIS[\"Longitude\",counterClockwise,BEARING[0],ANGLEUNIT[\"degree\",0.0174532925199433]],AXIS[\"Elevation\",up,ANGLEUNIT[\"degree\",0.0174532925199433]]]"
            ),
            format!(
                "GEOGCRS[\"Derived\",BASEGEOGCRS[\"Base\",{datum}],{deriving},CS[ellipsoidal,2],AXIS[\"latitude\",north],AXIS[\"longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433]]"
            ),
            format!(
                "GEOGRAPHICCRS[\"Derived\",BASEGEODCRS[\"Base\",{datum}],{deriving},CS[ellipsoidal,3],AXIS[\"latitude\",north,ORDER[1],ANGLEUNIT[\"degree\",0.0174532925199433]],AXIS[\"longitude\",east,ORDER[2],ANGLEUNIT[\"degree\",0.0174532925199433]],AXIS[\"ellipsoidal height\",up,ORDER[3],LENGTHUNIT[\"metre\",1]],USAGE[SCOPE[\"Survey\"],AREA[\"Site\"]]]"
            ),
        ] {
            assert!(valid_crs_wkt(&valid), "{valid}");
        }
    }

    #[test]
    fn rejects_invalid_derived_geodetic_and_geographic_roots() {
        let datum = "DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0]]";
        let base = format!("BASEGEOGCRS[\"Base\",{datum}]");
        let deriving = "DERIVINGCONVERSION[\"Shift\",METHOD[\"Rotation\"]]";
        for invalid in [
            format!("GEOGCRS[\"Derived\",{base},{deriving}]"),
            format!(
                "GEOGCRS[\"Derived\",{deriving},{base},CS[ellipsoidal,2],AXIS[\"latitude\",north],AXIS[\"longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433]]"
            ),
            format!(
                "GEOGCRS[\"Derived\",{base},{deriving},CS[Cartesian,2],AXIS[\"X\",north],AXIS[\"Y\",east],LENGTHUNIT[\"metre\",1]]"
            ),
            format!(
                "GEODCRS[\"Derived\",{base},{deriving},CS[Cartesian,2],AXIS[\"X\",east],AXIS[\"Y\",north],LENGTHUNIT[\"metre\",1]]"
            ),
            format!(
                "GEOGCRS[\"Derived\",{base},{deriving},CS[ellipsoidal,2],AXIS[\"longitude\",east],AXIS[\"latitude\",north],ANGLEUNIT[\"degree\",0.0174532925199433]]"
            ),
            format!(
                "GEOGRAPHICCRS[\"Derived\",{base},{deriving},CS[ellipsoidal,3],AXIS[\"latitude\",north],AXIS[\"longitude\",east],AXIS[\"ellipsoidal height\",up],ANGLEUNIT[\"degree\",0.0174532925199433]]"
            ),
            format!(
                "GEODCRS[\"Derived\",{base},{deriving},CS[Cartesian,3],AXIS[\"X\",geocentricX],AXIS[\"Y\",geocentricY],AXIS[\"Z\",geocentricZ],ANGLEUNIT[\"degree\",0.0174532925199433]]"
            ),
            format!(
                "GEOGCRS[\"Derived\",BASEGEOGCRS[\"Base\",{datum},ANGLEUNIT[\"degree\",0.0174532925199433]],{deriving},CS[ellipsoidal,2],AXIS[\"latitude\",north],AXIS[\"longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433]]"
            ),
            format!(
                "GEOGCRS[\"Derived\",BASEGEOGCRS[\"Base\",DYNAMIC[FRAMEEPOCH[2020]],ENSEMBLE[\"Frames\",MEMBER[\"A\"],MEMBER[\"B\"],ELLIPSOID[\"Sphere\",6371000,0],ENSEMBLEACCURACY[1]]],{deriving},CS[ellipsoidal,2],AXIS[\"latitude\",north],AXIS[\"longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433]]"
            ),
        ] {
            assert!(!valid_crs_wkt(&invalid), "{invalid}");
        }

        let roots = std::iter::repeat_n(
            format!("GEOGCRS[\"D\",{base},{deriving},CS[ellipsoidal,2],AXIS[\"latitude\",north],AXIS[\"longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433]]"),
            257,
        )
        .collect::<Vec<_>>()
        .join(",");
        assert!(!valid_crs_wkt(&format!("COMPOUNDCRS[\"C\",{roots}]")));
    }

    #[test]
    fn validates_wkt_direct_non_geodetic_roots() {
        for valid in [
            "VERTCRS[\"Height\",VDATUM[\"Datum\"],CS[vertical,1],AXIS[\"gravity-related height\",up],LENGTHUNIT[\"metre\",1]]",
            "VERTICALCRS[\"Height\",DYNAMIC[FRAMEEPOCH[2020]],VRF[\"Frame\"],CS[vertical,1],AXIS[\"depth\",down,LENGTHUNIT[\"metre\",1]],GEOIDMODEL[\"Model\",ID[\"ACME\",1]],ID[\"ACME\",2]]",
            "ENGCRS[\"Site\",EDATUM[\"Datum\"],CS[Cartesian,2],AXIS[\"X\",forward],AXIS[\"Y\",starboard],LENGTHUNIT[\"metre\",1]]",
            "ENGINEERINGCRS[\"Grid\",ENGINEERINGDATUM[\"Datum\"],CS[ordinal,2],AXIS[\"I\",columnPositive,ORDER[1]],AXIS[\"J\",rowPositive,ORDER[2]]]",
            "PARAMETRICCRS[\"Pressure\",PDATUM[\"Datum\"],CS[parametric,1],AXIS[\"Pressure\",up],PARAMETRICUNIT[\"pascal\",1]]",
            "TIMECRS[\"Date time\",TDATUM[\"Gregorian\"],CS[temporalDateTime,1],AXIS[\"Time\",future]]",
            "TIMECRS[\"Count\",TIMEDATUM[\"Epoch\"],CS[temporalCount,1],AXIS[\"Time\",past,TIMEUNIT[\"second\",1]]]",
        ] {
            assert!(valid_crs_wkt(valid), "{valid}");
        }
    }

    #[test]
    fn rejects_invalid_direct_non_geodetic_roots() {
        for invalid in [
            "VERTCRS[\"Height\",VDATUM[\"Datum\"]]",
            "VERTCRS[\"Height\",DYNAMIC[FRAMEEPOCH[2020]],ENSEMBLE[\"Frames\",MEMBER[\"A\"],MEMBER[\"B\"],ENSEMBLEACCURACY[1]],CS[vertical,1],AXIS[\"H\",up],LENGTHUNIT[\"metre\",1]]",
            "VERTCRS[\"Height\",VDATUM[\"Datum\"],GEOIDMODEL[\"Model\"],CS[vertical,1],AXIS[\"H\",up],LENGTHUNIT[\"metre\",1]]",
            "ENGCRS[\"Site\",VDATUM[\"Datum\"],CS[linear,1],AXIS[\"X\",forward,LENGTHUNIT[\"metre\",1]]]",
            "ENGCRS[\"Site\",EDATUM[\"Datum\"],CS[vertical,1],AXIS[\"X\",up,LENGTHUNIT[\"metre\",1]]]",
            "PARAMETRICCRS[\"Pressure\",PDATUM[\"Datum\"],CS[parametric,1],AXIS[\"Pressure\",up]]",
            "TIMECRS[\"Date time\",TDATUM[\"Gregorian\"],CS[temporalDateTime,1],AXIS[\"Time\",future,TIMEUNIT[\"second\",1]]]",
            "TIMECRS[\"Count\",TDATUM[\"Epoch\"],CS[temporalCount,1],AXIS[\"Time\",future],TIMEUNIT[\"second\",1]]",
        ] {
            assert!(!valid_crs_wkt(invalid), "{invalid}");
        }

        let roots = std::iter::repeat_n(
            "TIMECRS[\"T\",TDATUM[\"D\"],CS[temporalDateTime,1],AXIS[\"Time\",future]]",
            257,
        )
        .collect::<Vec<_>>()
        .join(",");
        assert!(!valid_crs_wkt(&format!("COMPOUNDCRS[\"C\",{roots}]")));
    }

    #[test]
    fn validates_wkt_direct_geodetic_geographic_and_projected_roots() {
        for valid in [
            "GEODCRS[\"Geocentric\",DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0]],CS[Cartesian,3],AXIS[\"X\",geocentricX],AXIS[\"Y\",geocentricY],AXIS[\"Z\",geocentricZ],LENGTHUNIT[\"metre\",1]]".to_owned(),
            "GEODETICCRS[\"Dynamic\",DYNAMIC[FRAMEEPOCH[2020]],TRF[\"Frame\",ELLIPSOID[\"Sphere\",6371000,0]],PRIMEMERIDIAN[\"Greenwich\",0],CS[spherical,3],AXIS[\"Latitude\",north,ANGLEUNIT[\"degree\",0.0174532925199433]],AXIS[\"Longitude\",east,ANGLEUNIT[\"degree\",0.0174532925199433]],AXIS[\"Radius\",up,LENGTHUNIT[\"metre\",1]]]".to_owned(),
            "GEOGCRS[\"Geographic\",DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0]],PRIMEM[\"Greenwich\",0],CS[ellipsoidal,2],AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"ACME\",1]]".to_owned(),
            "GEOGRAPHICCRS[\"Three dimensional\",ENSEMBLE[\"Frames\",MEMBER[\"A\"],MEMBER[\"B\"],ELLIPSOID[\"Sphere\",6371000,0],ENSEMBLEACCURACY[1]],CS[ellipsoidal,3],AXIS[\"Latitude\",north,ANGLEUNIT[\"degree\",0.0174532925199433]],AXIS[\"Longitude\",east,ANGLEUNIT[\"degree\",0.0174532925199433]],AXIS[\"Height\",up,LENGTHUNIT[\"metre\",1]]]".to_owned(),
            direct_projected_wkt("CONVERSION[\"Map\",METHOD[\"Transverse Mercator\"]]"),
        ] {
            assert!(valid_crs_wkt(&valid), "{valid}");
        }
    }

    #[test]
    fn rejects_invalid_direct_geodetic_geographic_and_projected_roots() {
        for invalid in [
            "GEODCRS[\"Incomplete\",DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0]]]",
            "GEODCRS[\"Dynamic ensemble\",DYNAMIC[FRAMEEPOCH[2020]],ENSEMBLE[\"Frames\",MEMBER[\"A\"],MEMBER[\"B\"],ELLIPSOID[\"Sphere\",6371000,0],ENSEMBLEACCURACY[1]],CS[Cartesian,3],AXIS[\"X\",geocentricX],AXIS[\"Y\",geocentricY],AXIS[\"Z\",geocentricZ],LENGTHUNIT[\"metre\",1]]",
            "GEOGCRS[\"Wrong axis\",DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0]],CS[ellipsoidal,2],AXIS[\"Longitude\",east],AXIS[\"Latitude\",north],ANGLEUNIT[\"degree\",0.0174532925199433]]",
            "GEOGRAPHICCRS[\"Wrong unit\",DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0]],CS[ellipsoidal,2],AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],LENGTHUNIT[\"metre\",1]]",
            "PROJCRS[\"Missing conversion\",BASEGEOGCRS[\"Base\",DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0]]],CS[Cartesian,2],AXIS[\"Easting\",east],AXIS[\"Northing\",north],LENGTHUNIT[\"metre\",1]]",
            "PROJECTEDCRS[\"Wrong CS\",BASEGEOGCRS[\"Base\",DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0]]],CONVERSION[\"Map\",METHOD[\"TM\"]],CS[Cartesian,3],AXIS[\"X\",east],AXIS[\"Y\",north],AXIS[\"Z\",up],LENGTHUNIT[\"metre\",1]]",
        ] {
            assert!(!valid_crs_wkt(invalid), "{invalid}");
        }
        let roots = std::iter::repeat_n(
            "GEOGCRS[\"G\",DATUM[\"D\",ELLIPSOID[\"S\",6371000,0]],CS[ellipsoidal,2],AXIS[\"Lat\",north],AXIS[\"Lon\",east],ANGLEUNIT[\"degree\",0.0174532925199433]]",
            257,
        )
        .collect::<Vec<_>>()
        .join(",");
        assert!(!valid_crs_wkt(&format!("COMPOUNDCRS[\"C\",{roots}]")));
    }

    #[test]
    fn validates_wkt_crs_axis_direction_semantics() {
        let conversion = "CONVERSION[\"Map\",METHOD[\"Transverse Mercator\"]]";
        let projected = direct_projected_wkt(conversion);
        let polar = projected.replace(
            "AXIS[\"Easting\",east],AXIS[\"Northing\",north]",
            "AXIS[\"First\",south,MERIDIAN[0,ANGLEUNIT[\"degree\",0.0174532925199433]]],AXIS[\"Second\",south,MERIDIAN[90,ANGLEUNIT[\"degree\",0.0174532925199433]]]",
        );
        assert!(valid_crs_wkt(&projected));
        assert!(valid_crs_wkt(&polar));

        let geocentric = "GEODCRS[\"Geocentric\",DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0]],CS[Cartesian,3],AXIS[\"X\",geocentricX],AXIS[\"Y\",geocentricY],AXIS[\"Z\",geocentricZ],LENGTHUNIT[\"metre\",1]]";
        assert!(valid_crs_wkt(geocentric));

        for invalid in [
            geocentric.replace("geocentricX", "east"),
            projected.replace("AXIS[\"Northing\",north]", "AXIS[\"Westing\",west]"),
            projected.replace("AXIS[\"Easting\",east]", "AXIS[\"Southing\",south]"),
            projected.replace("AXIS[\"Northing\",north]", "AXIS[\"Height\",up]"),
            polar.replace("MERIDIAN[90,ANGLEUNIT", "MERIDIAN[0,ANGLEUNIT"),
            polar.replace(",MERIDIAN[90,ANGLEUNIT[\"degree\",0.0174532925199433]]", ""),
        ] {
            assert!(!valid_crs_wkt(&invalid), "{invalid}");
        }
    }

    #[test]
    fn validates_wkt_compound_crs_root_production() {
        let geographic = "GEOGCRS[\"Geographic\",DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0]],CS[ellipsoidal,2],AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433]]";
        let vertical = "VERTCRS[\"Height\",VDATUM[\"Datum\"],CS[vertical,1],AXIS[\"Height\",up],LENGTHUNIT[\"metre\",1]]";
        let near_vertical = "ENGCRS[\"Local height\",EDATUM[\"Datum\"],CS[linear,1],AXIS[\"Height\",up],LENGTHUNIT[\"metre\",1]]";
        let parametric = "PARAMETRICCRS[\"Pressure\",PDATUM[\"Datum\"],CS[parametric,1],AXIS[\"Pressure\",up],PARAMETRICUNIT[\"pascal\",1]]";
        let temporal =
            "TIMECRS[\"Time\",TDATUM[\"Gregorian\"],CS[temporalDateTime,1],AXIS[\"Time\",future]]";
        let forecast = "TIMECRS[\"Forecast offset\",TDATUM[\"Model run\"],CS[temporalCount,1],AXIS[\"Offset\",future,TIMEUNIT[\"hour\",3600]]]";
        assert!(valid_crs_wkt(&format!(
            "COMPOUNDCRS[\"Spatial\",{geographic},{vertical}]"
        )));
        assert!(valid_crs_wkt(&format!(
            "COMPOUNDCRS[\"Near vertical\",{near_vertical},{vertical}]"
        )));
        assert!(valid_crs_wkt(&format!(
            "COMPOUNDCRS[\"Spatio-parametric\",{geographic},{parametric}]"
        )));
        assert!(valid_crs_wkt(&format!(
            "COMPOUNDCRS[\"Independent times\",{temporal},{forecast}]"
        )));
        assert!(valid_crs_wkt(&format!(
            "COMPOUNDCRS[\"Spatio-temporal\",{geographic},{vertical},{temporal},USAGE[SCOPE[\"Analysis\"],AREA[\"World\"]],ID[\"ACME\",1],REMARK[\"Three independent components\"]]"
        )));
    }

    #[test]
    fn rejects_invalid_wkt_compound_crs_root_production() {
        let geographic = "GEOGCRS[\"Geographic\",DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0]],CS[ellipsoidal,2],AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433]]";
        let geographic_3d = "GEOGCRS[\"Geographic 3D\",DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0]],CS[ellipsoidal,3],AXIS[\"Latitude\",north,ANGLEUNIT[\"degree\",0.0174532925199433]],AXIS[\"Longitude\",east,ANGLEUNIT[\"degree\",0.0174532925199433]],AXIS[\"Height\",up,LENGTHUNIT[\"metre\",1]]]";
        let vertical = "VERTCRS[\"Height\",VDATUM[\"Datum\"],CS[vertical,1],AXIS[\"Height\",up],LENGTHUNIT[\"metre\",1]]";
        let second_vertical = "VERTCRS[\"Depth\",VDATUM[\"Datum\"],CS[vertical,1],AXIS[\"Depth\",down],LENGTHUNIT[\"metre\",1]]";
        let parametric = "PARAMETRICCRS[\"Pressure\",PDATUM[\"Datum\"],CS[parametric,1],AXIS[\"Pressure\",up],PARAMETRICUNIT[\"pascal\",1]]";
        let engineering_2d = "ENGCRS[\"Site\",EDATUM[\"Datum\"],CS[Cartesian,2],AXIS[\"X\",forward],AXIS[\"Y\",starboard],LENGTHUNIT[\"metre\",1]]";
        let projected = direct_projected_wkt("CONVERSION[\"Map\",METHOD[\"Transverse Mercator\"]]");
        for invalid in [
            format!("COMPOUNDCRS[\"One\",{geographic}]"),
            format!("COMPOUNDCRS[\"Duplicate\",{geographic},{geographic}]"),
            format!(
                "COMPOUNDCRS[\"Canonical duplicate\",{geographic},{}]",
                geographic.replace("GEOGCRS", "geogcrs")
            ),
            format!("COMPOUNDCRS[\"Two horizontal\",{geographic},{projected}]"),
            format!("COMPOUNDCRS[\"Two horizontal kinds\",{geographic},{engineering_2d}]"),
            format!("COMPOUNDCRS[\"Redundant height\",{geographic_3d},{vertical}]"),
            format!("COMPOUNDCRS[\"Two vertical\",{vertical},{second_vertical}]"),
            format!("COMPOUNDCRS[\"Non-horizontal parametric\",{vertical},{parametric}]"),
            format!(
                "COMPOUNDCRS[\"Incomplete\",{geographic},VERTCRS[\"Height\",VDATUM[\"Datum\"]]]"
            ),
            format!("COMPOUNDCRS[\"Tail first\",{geographic},ID[\"ACME\",1],{vertical}]"),
            format!(
                "COMPOUNDCRS[\"Nested\",{geographic},COMPOUNDCRS[\"Inner\",{geographic},{vertical}]]"
            ),
        ] {
            assert!(!valid_crs_wkt(&invalid), "{invalid}");
        }

        let components = (0..17)
            .map(|index| geographic.replace("Geographic", &format!("Geographic {index}")))
            .collect::<Vec<_>>()
            .join(",");
        assert!(!valid_crs_wkt(&format!(
            "COMPOUNDCRS[\"Too many\",{components}]"
        )));

        let root = format!("COMPOUNDCRS[\"C\",{geographic},{vertical}]");
        let roots = std::iter::repeat_n(root, 257).collect::<Vec<_>>().join(",");
        assert!(!valid_crs_wkt(&format!("LOCAL_CS[\"Outer\",{roots}]")));
    }

    #[test]
    fn validates_wkt_bound_crs_and_abridged_transformation_productions() {
        let source = "GEOGCRS[\"Source\",DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0]],CS[ellipsoidal,2],AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433]]";
        let target = "GEOGCRS[\"Target\",DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0]],CS[ellipsoidal,2],AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433]]";
        let vertical = "VERTCRS[\"Height\",VDATUM[\"Datum\"],CS[vertical,1],AXIS[\"Height\",up],LENGTHUNIT[\"metre\",1]]";
        let geocentric_translation = "ABRIDGEDTRANSFORMATION[\"Shift\",METHOD[\"Geocentric translations\",ID[\"EPSG\",1031]],PARAMETER[\"X-axis translation\",-146.414],PARAMETER[\"Y-axis translation\",507.337,ID[\"EPSG\",8606]],PARAMETER[\"Z-axis translation\",680.507]]";
        let open = geocentric_translation.find('[').expect("abridged open");
        assert!(
            validate_wkt_abridged_transformation_production(
                &geocentric_translation[open + 1..geocentric_translation.len() - 1]
            )
            .is_ok()
        );
        assert!(valid_wkt_abridged_transformation_productions(
            geocentric_translation
        ));
        assert!(valid_crs_wkt(&format!(
            "BOUNDCRS[SOURCECRS[{source}],TARGETCRS[{target}],{geocentric_translation}]"
        )));
        assert!(valid_crs_wkt(&format!(
            "BOUNDCRS[SOURCECRS[COMPOUNDCRS[\"Source + height\",{source},{vertical}]],TARGETCRS[{target}],ABRIDGEDTRANSFORMATION[\"Grid\",VERSION[\"2026\"],METHOD[\"NADCON\"],PARAMETERFILE[\"Latitude difference file\",\"grid.las\",ID[\"ACME\",1]],USAGE[SCOPE[\"Transformation\"],AREA[\"Test area\"]],ID[\"ACME\",2],REMARK[\"Abridged\"]],ID[\"ACME\",3],REMARK[\"Bound\"]]"
        )));
    }

    #[test]
    fn rejects_invalid_wkt_bound_crs_and_abridged_transformation_productions() {
        let source = "GEOGCRS[\"Source\",DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0]],CS[ellipsoidal,2],AXIS[\"Latitude\",north],AXIS[\"Longitude\",east],ANGLEUNIT[\"degree\",0.0174532925199433]]";
        let target = source.replace("Source", "Target");
        let transformation = "ABRIDGEDTRANSFORMATION[\"Shift\",METHOD[\"Geocentric translations\"],PARAMETER[\"X-axis translation\",1]]";
        for invalid in [
            format!("BOUNDCRS[\"Name\",SOURCECRS[{source}],TARGETCRS[{target}],{transformation}]"),
            format!("BOUNDCRS[TARGETCRS[{target}],SOURCECRS[{source}],{transformation}]"),
            format!("BOUNDCRS[SOURCECRS[{source},{target}],TARGETCRS[{target}],{transformation}]"),
            format!("BOUNDCRS[SOURCECRS[{source}],TARGETCRS[{target}]]"),
            format!(
                "BOUNDCRS[SOURCECRS[{source}],TARGETCRS[{target}],ABRIDGEDTRANSFORMATION[\"Shift\",PROJECTION[\"Legacy\"]]]"
            ),
            format!(
                "BOUNDCRS[SOURCECRS[{source}],TARGETCRS[{target}],ABRIDGEDTRANSFORMATION[\"Shift\",METHOD[\"Method\"],VERSION[\"late\"]]]"
            ),
            format!(
                "BOUNDCRS[SOURCECRS[{source}],TARGETCRS[{target}],ABRIDGEDTRANSFORMATION[\"Shift\",METHOD[\"Method\"],PARAMETER[\"X\",1,LENGTHUNIT[\"metre\",1]]]]"
            ),
            format!("LOCAL_CS[\"Private\",{transformation}]"),
        ] {
            assert!(!valid_crs_wkt(&invalid), "{invalid}");
        }

        let bound = format!("BOUNDCRS[SOURCECRS[{source}],TARGETCRS[{target}],{transformation}]");
        let roots = std::iter::repeat_n(bound, 257)
            .collect::<Vec<_>>()
            .join(",");
        assert!(!valid_crs_wkt(&format!("LOCAL_CS[\"Outer\",{roots}]")));
    }

    #[test]
    fn validates_known_wkt_abridged_method_parameter_profiles() {
        let geocentric = [
            "PARAMETER[\"Z-axis translation\",3,ID[\"EPSG\",8607]]",
            "PARAMETER[\"X-axis translation\",1]",
            "PARAMETER[\"Y-axis translation\",2,ID[\"EPSG\",8606]]",
        ];
        assert!(
            validate_known_wkt_abridged_method(
                "METHOD[\"Geocentric translations\",ID[\"EPSG\",1031]]",
                &geocentric,
            )
            .is_ok()
        );

        let coordinate_frame = [
            "PARAMETER[\"X-axis translation\",1]",
            "PARAMETER[\"Y-axis translation\",2]",
            "PARAMETER[\"Z-axis translation\",3]",
            "PARAMETER[\"X-axis rotation\",0.1]",
            "PARAMETER[\"Y-axis rotation\",0.2]",
            "PARAMETER[\"Z-axis rotation\",0.3]",
            "PARAMETER[\"Scale difference\",1.000001,ID[\"EPSG\",8611]]",
        ];
        assert!(
            validate_known_wkt_abridged_method(
                "METHOD[\"Coordinate Frame rotation\",ID[\"EPSG\",1032]]",
                &coordinate_frame,
            )
            .is_ok()
        );

        let nadcon = [
            "PARAMETERFILE[\"Longitude difference file\",\"longitude.los\"]",
            "PARAMETERFILE[\"Latitude difference file\",\"latitude.las\",ID[\"EPSG\",8657]]",
        ];
        assert!(
            validate_known_wkt_abridged_method("METHOD[\"NADCON\",ID[\"EPSG\",9613]]", &nadcon,)
                .is_ok()
        );
        assert!(
            validate_known_wkt_abridged_method(
                "METHOD[\"Private\",ID[\"ACME\",1]]",
                &["PARAMETER[\"Custom\",1]"],
            )
            .is_ok()
        );

        let identified_geocentric = "METHOD[\"Geocentric translations\",ID[\"EPSG\",1031]]";
        assert!(
            validate_known_wkt_abridged_method(identified_geocentric, &geocentric[..2]).is_err()
        );
        assert!(
            validate_known_wkt_abridged_method(
                identified_geocentric,
                &[
                    "PARAMETER[\"X-axis translation\",1]",
                    "PARAMETER[\"Y-axis translation\",2]",
                    "PARAMETER[\"Scale difference\",1]",
                ],
            )
            .is_err()
        );
        assert!(
            validate_known_wkt_abridged_method(
                identified_geocentric,
                &[
                    "PARAMETER[\"X-axis translation\",1,ID[\"EPSG\",8606]]",
                    "PARAMETER[\"Y-axis translation\",2]",
                    "PARAMETER[\"Z-axis translation\",3]",
                ],
            )
            .is_err()
        );
        assert!(
            validate_known_wkt_abridged_method(
                "METHOD[\"Coordinate Frame\",ID[\"EPSG\",1032]]",
                &[
                    "PARAMETER[\"X-axis translation\",1]",
                    "PARAMETER[\"Y-axis translation\",2]",
                    "PARAMETER[\"Z-axis translation\",3]",
                    "PARAMETER[\"X-axis rotation\",0.1]",
                    "PARAMETER[\"Y-axis rotation\",0.2]",
                    "PARAMETER[\"Z-axis rotation\",0.3]",
                    "PARAMETER[\"Scale difference\",0]",
                ],
            )
            .is_err()
        );
    }

    #[test]
    fn validates_wkt_base_non_geodetic_crs_productions() {
        for valid in [
            "VERTCRS[\"Derived\",BASEVERTCRS[\"Base\",VDATUM[\"Datum\"],ID[\"ACME\",1]],DERIVINGCONVERSION[\"Shift\",METHOD[\"Offset\"]],CS[vertical,1],AXIS[\"Height\",up],LENGTHUNIT[\"metre\",1]]",
            "VERTICALCRS[\"Derived\",BASEVERTCRS[\"Base\",DYNAMIC[FRAMEEPOCH[2020]],VRF[\"Frame\"]],DERIVINGCONVERSION[\"Shift\",METHOD[\"Offset\"]],CS[vertical,1],AXIS[\"Height\",up],LENGTHUNIT[\"metre\",1]]",
            "VERTCRS[\"Derived\",BASEVERTCRS[\"Base\",ENSEMBLE[\"Frames\",MEMBER[\"A\"],MEMBER[\"B\"],ENSEMBLEACCURACY[1]]],DERIVINGCONVERSION[\"Shift\",METHOD[\"Offset\"]],CS[vertical,1],AXIS[\"Height\",up],LENGTHUNIT[\"metre\",1]]",
            "ENGCRS[\"Derived\",BASEENGCRS[\"Base\",EDATUM[\"Datum\"],ID[\"ACME\",1]],DERIVINGCONVERSION[\"Shift\",METHOD[\"Affine\"]],CS[linear,1],AXIS[\"Distance\",forward],LENGTHUNIT[\"metre\",1]]",
            "ENGINEERINGCRS[\"Derived\",BASEENGCRS[\"Base\",ENGINEERINGDATUM[\"Datum\"]],DERIVINGCONVERSION[\"Shift\",METHOD[\"Affine\"]],CS[ordinal,1],AXIS[\"Index\",forward]]",
            "PARAMETRICCRS[\"Derived\",BASEPARAMCRS[\"Base\",PDATUM[\"Datum\"]],DERIVINGCONVERSION[\"Scale\",METHOD[\"Scale\"]],CS[parametric,1],AXIS[\"Pressure\",up],PARAMETRICUNIT[\"pascal\",1]]",
            "TIMECRS[\"Derived\",BASETIMECRS[\"Base\",TIMEDATUM[\"Gregorian\"]],DERIVINGCONVERSION[\"Offset\",METHOD[\"Time offset\"]],CS[temporalDateTime,1],AXIS[\"Time\",future]]",
        ] {
            assert!(valid_crs_wkt(valid), "{valid}");
        }
        for invalid in [
            "GEOGCRS[\"Wrong parent\",BASEVERTCRS[\"Base\",VDATUM[\"Datum\"]]]",
            "VERTCRS[\"Derived\",BASEVERTCRS[Base,VDATUM[\"Datum\"]]]",
            "VERTCRS[\"Derived\",BASEVERTCRS[\"\",VDATUM[\"Datum\"]]]",
            "VERTCRS[\"Derived\",BASEVERTCRS[\"Base\"]]",
            "VERTCRS[\"Derived\",BASEVERTCRS[\"Base\",DYNAMIC[FRAMEEPOCH[2020]],ENSEMBLE[\"Frames\",MEMBER[\"A\"],MEMBER[\"B\"],ENSEMBLEACCURACY[1]]]]",
            "ENGCRS[\"Derived\",BASEENGCRS[\"Base\",VDATUM[\"Datum\"]]]",
            "PARAMETRICCRS[\"Derived\",BASEPARAMCRS[\"Base\",DYNAMIC[FRAMEEPOCH[2020]],PDATUM[\"Datum\"]]]",
            "TIMECRS[\"Derived\",BASETIMECRS[\"Base\",TDATUM[\"Datum\"],AUTHORITY[\"ACME\",\"1\"]]]",
            "TIMECRS[\"Derived\",BASETIMECRS[\"Base\",ID[\"ACME\",1],TDATUM[\"Datum\"]]]",
        ] {
            assert!(!valid_crs_wkt(invalid), "{invalid}");
        }

        let identifiers = (0..=16)
            .map(|index| format!("ID[\"ACME\",{index}]"))
            .collect::<Vec<_>>()
            .join(",");
        assert!(!valid_crs_wkt(&format!(
            "ENGCRS[\"Derived\",BASEENGCRS[\"Base\",EDATUM[\"Datum\"],{identifiers}]]"
        )));
        let base_crs = std::iter::repeat_n("BASEENGCRS[\"Base\",EDATUM[\"Datum\"]]", 257)
            .collect::<Vec<_>>()
            .join(",");
        assert!(!valid_crs_wkt(&format!("ENGCRS[\"Derived\",{base_crs}]")));
    }

    #[test]
    fn validates_wkt_datum_and_ensemble_productions() {
        for valid in [
            "GEOGCRS[\"Private\",DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0]]]",
            "GEOGCRS[\"Private\",GEODETICDATUM[\"Datum\",ELLIPSOID[\"GRS 1980\",6378137,298.257222101],ANCHOR[\"Origin\"],ID[\"EPSG\",6269],ID[\"ACME\",1]]]",
            "GEOGCRS[\"Private\",TRF[\"Frame\",ELLIPSOID[\"GRS 1980\",6378137,298.257222101],ID[\"ACME\",1]]]",
            "GEOGCS[\"Private\",DATUM[\"Legacy\",SPHEROID[\"WGS 84\",6378137,298.257223563],TOWGS84[0,0,0,0,0,0,0],AUTHORITY[\"EPSG\",\"6326\"]]]",
            "GEOGCRS[\"Private\",ENSEMBLE[\"Frames\",MEMBER[\"Frame A\",ID[\"ACME\",1]],MEMBER[\"Frame B\",ID[\"ACME\",2]],ELLIPSOID[\"Sphere\",6371000,0],ENSEMBLEACCURACY[1],ID[\"ACME\",10]]]",
            "VERTCRS[\"Private\",ENSEMBLE[\"Vertical frames\",MEMBER[\"Frame A\"],MEMBER[\"Frame B\"],ENSEMBLEACCURACY[0.01]]]",
        ] {
            assert!(valid_wkt_inner_productions(valid), "{valid}");
        }
        for invalid in [
            "GEOGCRS[\"Private\",DATUM[Datum,ELLIPSOID[\"Sphere\",6371000,0]]]",
            "GEOGCRS[\"Private\",DATUM[\"\",ELLIPSOID[\"Sphere\",6371000,0]]]",
            "GEOGCRS[\"Private\",DATUM[\"Datum\"]]",
            "GEOGCRS[\"Private\",DATUM[\"Datum\",ANCHOR[\"Origin\"],ELLIPSOID[\"Sphere\",6371000,0]]]",
            "GEOGCRS[\"Private\",DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0],ANCHOR[Origin]]]",
            "GEOGCRS[\"Private\",DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0],TOWGS84[0,0,0,0]]]",
            "GEOGCRS[\"Private\",DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0],TOWGS84[0,0,NaN]]]",
            "GEOGCRS[\"Private\",GEODETICDATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0],TOWGS84[0,0,0]]]",
            "GEOGCRS[\"Private\",DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0],ID[\"ACME\",1],AUTHORITY[\"ACME\",\"1\"]]]",
            "GEOGCRS[\"Private\",ENSEMBLE[\"Frames\",MEMBER[\"Only\"],ELLIPSOID[\"Sphere\",6371000,0],ENSEMBLEACCURACY[1]]]",
            "GEOGCRS[\"Private\",ENSEMBLE[\"Frames\",MEMBER[\"A\"],MEMBER[\"B\"],ELLIPSOID[\"Sphere\",6371000,0]]]",
            "GEOGCRS[\"Private\",ENSEMBLE[\"Frames\",ELLIPSOID[\"Sphere\",6371000,0],MEMBER[\"A\"],MEMBER[\"B\"],ENSEMBLEACCURACY[1]]]",
            "GEOGCRS[\"Private\",ENSEMBLE[\"Frames\",MEMBER[\"A\"],MEMBER[\"B\"],ENSEMBLEACCURACY[-1]]]",
            "GEOGCRS[\"Private\",ENSEMBLE[\"Frames\",MEMBER[\"A\"],MEMBER[\"B\"],ENSEMBLEACCURACY[\"1\"]]]",
            "GEOGCRS[\"Private\",ENSEMBLE[\"Frames\",MEMBER[\"\"],MEMBER[\"B\"],ENSEMBLEACCURACY[1]]]",
            "GEOGCRS[\"Private\",ENSEMBLE[\"Frames\",MEMBER[\"A\"],MEMBER[\"B\"],ENSEMBLEACCURACY[1],AUTHORITY[\"ACME\",\"1\"]]]",
        ] {
            assert!(!valid_wkt_inner_productions(invalid), "{invalid}");
        }
        let identifiers = (0..=16)
            .map(|index| format!("ID[\"ACME\",{index}]"))
            .collect::<Vec<_>>()
            .join(",");
        assert!(!valid_wkt_inner_productions(&format!(
            "GEOGCRS[\"Private\",DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0],{identifiers}]]"
        )));
        let members = (0..257)
            .map(|index| format!("MEMBER[\"Frame {index}\"]"))
            .collect::<Vec<_>>()
            .join(",");
        assert!(!valid_wkt_inner_productions(&format!(
            "GEOGCRS[\"Private\",ENSEMBLE[\"Frames\",{members},ENSEMBLEACCURACY[1]]]"
        )));
        let datums = std::iter::repeat_n("DATUM[\"Datum\",ELLIPSOID[\"Sphere\",6371000,0]]", 257)
            .collect::<Vec<_>>()
            .join(",");
        assert!(!valid_wkt_inner_productions(&format!(
            "GEOGCRS[\"Private\",{datums}]"
        )));
    }

    #[test]
    fn validates_wkt_non_geodetic_datum_productions() {
        for valid in [
            "VERTCRS[\"Private\",VDATUM[\"Newlyn\"]]",
            "VERTCRS[\"Private\",VRF[\"Tide gauge\",ANCHOR[\"Newlyn benchmark\"],ID[\"ACME\",1]]]",
            "ENGCRS[\"Private\",EDATUM[\"Site datum\",ANCHOR[\"Survey peg\"],ID[\"ACME\",1]]]",
            "ENGCRS[\"Private\",ENGINEERINGDATUM[\"Site datum\"]]",
            "PARAMETRICCRS[\"Private\",PDATUM[\"Pressure datum\"]]",
            "PARAMETRICCRS[\"Private\",PARAMETRICDATUM[\"Pressure datum\",ANCHOR[\"1013.25 hPa\"]]]",
            "TIMECRS[\"Private\",TDATUM[\"Gregorian\"]]",
            "TIMECRS[\"Private\",TIMEDATUM[\"Gregorian\",CALENDAR[\"proleptic Gregorian\"],TIMEORIGIN[0000-01-01],ID[\"ACME\",1]]]",
            "TIMECRS[\"Private\",TIMEDATUM[\"Unix time\",TIMEORIGIN[1970-01-01T00:00:00Z]]]",
            "TIMECRS[\"Private\",TIMEDATUM[\"Named epoch\",TIMEORIGIN[\"Julian day zero\"]]]",
            "VERT_CS[\"Private\",VERT_DATUM[\"Mean Sea Level\",2005]]",
            "LOCAL_CS[\"Private\",LOCAL_DATUM[\"Engineering\",10000,AUTHORITY[\"ACME\",\"1\"]]]",
        ] {
            assert!(valid_wkt_inner_productions(valid), "{valid}");
        }
        for invalid in [
            "VERTCRS[\"Private\",VDATUM[Newlyn]]",
            "VERTCRS[\"Private\",VDATUM[\"\"]]",
            "VERTCRS[\"Private\",VDATUM[\"Newlyn\",ID[\"ACME\",1],ANCHOR[\"late\"]]]",
            "VERTCRS[\"Private\",VDATUM[\"Newlyn\",AUTHORITY[\"ACME\",\"1\"]]]",
            "ENGCRS[\"Private\",EDATUM[\"Site\",ANCHOR[\"one\",\"two\"]]]",
            "TIMECRS[\"Private\",TDATUM[Gregorian]]",
            "TIMECRS[\"Private\",TDATUM[\"Gregorian\",CALENDAR[Gregorian]]]",
            "TIMECRS[\"Private\",TDATUM[\"Gregorian\",TIMEORIGIN[2023-02-29]]]",
            "TIMECRS[\"Private\",TDATUM[\"Gregorian\",TIMEORIGIN[1970-01-01,2000-01-01]]]",
            "TIMECRS[\"Private\",TDATUM[\"Gregorian\",TIMEORIGIN[1970-01-01],CALENDAR[\"Gregorian\"]]]",
            "TIMECRS[\"Private\",TDATUM[\"Gregorian\",CALENDAR[\"Gregorian\"],CALENDAR[\"Julian\"]]]",
            "TIMECRS[\"Private\",TDATUM[\"Gregorian\",TIMEORIGIN[1970-01-01],TIMEORIGIN[2000-01-01]]]",
            "TIMECRS[\"Private\",TDATUM[\"Gregorian\",REMARK[\"bad\"]]]",
            "VERT_CS[\"Private\",VERT_DATUM[Mean_Sea_Level,2005]]",
            "VERT_CS[\"Private\",VERT_DATUM[\"Mean Sea Level\"]]",
            "VERT_CS[\"Private\",VERT_DATUM[\"Mean Sea Level\",NaN]]",
            "LOCAL_CS[\"Private\",LOCAL_DATUM[\"Engineering\",10000,ID[\"ACME\",1]]]",
            "LOCAL_CS[\"Private\",LOCAL_DATUM[\"Engineering\",10000,AUTHORITY[\"ACME\",\"1\"],AUTHORITY[\"ACME\",\"2\"]]]",
        ] {
            assert!(!valid_wkt_inner_productions(invalid), "{invalid}");
        }
        let identifiers = (0..=16)
            .map(|index| format!("ID[\"ACME\",{index}]"))
            .collect::<Vec<_>>()
            .join(",");
        assert!(!valid_wkt_inner_productions(&format!(
            "VERTCRS[\"Private\",VDATUM[\"Newlyn\",{identifiers}]]"
        )));
        let datums = std::iter::repeat_n("VDATUM[\"Newlyn\"]", 257)
            .collect::<Vec<_>>()
            .join(",");
        assert!(!valid_wkt_inner_productions(&format!(
            "VERTCRS[\"Private\",{datums}]"
        )));
        let origins = std::iter::repeat_n("TIMEORIGIN[1970-01-01]", 257)
            .collect::<Vec<_>>()
            .join(",");
        assert!(!valid_wkt_inner_productions(&format!(
            "TIMECRS[\"Private\",{origins}]"
        )));
    }

    #[test]
    fn validates_wkt1_vertical_and_local_crs_roots() {
        for valid in [
            "VERT_CS[\"Height\",VERT_DATUM[\"Mean Sea Level\",2005],UNIT[\"metre\",1],AXIS[\"Height\",UP],AUTHORITY[\"ACME\",\"1\"]]",
            "VERT_CS[\"Depth\",VERT_DATUM[\"Chart Datum\",2006],UNIT[\"metre\",1],AXIS[\"Depth\",DOWN]]",
            "LOCAL_CS[\"Site\",LOCAL_DATUM[\"Engineering\",10000],UNIT[\"metre\",1]]",
            "LOCAL_CS[\"Track\",LOCAL_DATUM[\"Engineering\",10000,AUTHORITY[\"ACME\",\"2\"]],UNIT[\"metre\",1],AXIS[\"Track axis\",OTHER],AUTHORITY[\"ACME\",\"3\"]]",
        ] {
            assert!(valid_crs_wkt(valid), "{valid}");
        }
    }

    #[test]
    fn rejects_invalid_wkt1_vertical_and_local_crs_roots() {
        for invalid in [
            "VERT_CS[\"Height\",VERT_DATUM[\"Mean Sea Level\",2005]]",
            "VERT_CS[\"Height\",LOCAL_DATUM[\"Engineering\",10000],UNIT[\"metre\",1]]",
            "VERT_CS[\"Height\",VERT_DATUM[\"Mean Sea Level\",2005],ANGLEUNIT[\"degree\",1]]",
            "VERT_CS[\"Height\",VERT_DATUM[\"Mean Sea Level\",2005],UNIT[\"metre\",1],AXIS[\"X\",EAST]]",
            "LOCAL_CS[\"Site\",LOCAL_DATUM[\"Engineering\",10000],UNIT[\"metre\",1],AUTHORITY[\"ACME\",\"1\"],AXIS[\"late\",FORWARD]]",
            "LOCAL_CS[\"Site\",LOCAL_DATUM[\"Engineering\",10000],UNIT[\"metre\",1],AUTHORITY[\"ACME\",\"1\"],AUTHORITY[\"ACME\",\"2\"]]",
        ] {
            assert!(!valid_crs_wkt(invalid), "{invalid}");
        }
        let roots = std::iter::repeat_n(
            "VERT_CS[\"H\",VERT_DATUM[\"D\",2005],UNIT[\"metre\",1]]",
            257,
        )
        .collect::<Vec<_>>()
        .join(",");
        assert!(!valid_crs_wkt(&format!("COMPD_CS[\"Outer\",{roots}]")));
    }

    #[test]
    fn validates_wkt1_geodetic_projected_and_compound_crs_roots() {
        let geographic = "GEOGCS[\"WGS 84\",DATUM[\"WGS_1984\",SPHEROID[\"WGS 84\",6378137,298.257223563]],PRIMEM[\"Greenwich\",0],UNIT[\"degree\",0.0174532925199433],AXIS[\"Longitude\",EAST],AXIS[\"Latitude\",NORTH],AUTHORITY[\"EPSG\",\"4326\"]]";
        let geocentric = "GEOCCS[\"Geocentric\",DATUM[\"WGS_1984\",SPHEROID[\"WGS 84\",6378137,298.257223563]],PRIMEM[\"Greenwich\",0],UNIT[\"metre\",1],AXIS[\"X\",OTHER],AXIS[\"Y\",EAST],AXIS[\"Z\",NORTH]]";
        let projected = format!(
            "PROJCS[\"Web Mercator\",{geographic},PROJECTION[\"Mercator_1SP\"],PARAMETER[\"central_meridian\",0],UNIT[\"metre\",1],AXIS[\"Easting\",EAST],AXIS[\"Northing\",NORTH],AUTHORITY[\"EPSG\",\"3857\"]]"
        );
        let vertical = "VERT_CS[\"Height\",VERT_DATUM[\"Mean Sea Level\",2005],UNIT[\"metre\",1]]";
        for valid in [geographic, geocentric, projected.as_str()] {
            assert!(valid_crs_wkt(valid), "{valid}");
        }
        assert!(valid_crs_wkt(&format!(
            "COMPD_CS[\"3D\",{projected},{vertical},AUTHORITY[\"ACME\",\"1\"]]"
        )));
    }

    #[test]
    fn rejects_invalid_wkt1_geodetic_projected_and_compound_crs_roots() {
        let geographic = "GEOGCS[\"WGS 84\",DATUM[\"WGS_1984\",SPHEROID[\"WGS 84\",6378137,298.257223563]],PRIMEM[\"Greenwich\",0],UNIT[\"degree\",0.0174532925199433]]";
        let vertical = "VERT_CS[\"Height\",VERT_DATUM[\"Mean Sea Level\",2005],UNIT[\"metre\",1]]";
        for invalid in [
            "GEOGCS[\"Missing prime\",DATUM[\"D\",SPHEROID[\"S\",6371000,0]],UNIT[\"degree\",0.0174532925199433]]",
            "GEOGCS[\"One axis\",DATUM[\"D\",SPHEROID[\"S\",6371000,0]],PRIMEM[\"Greenwich\",0],UNIT[\"degree\",0.0174532925199433],AXIS[\"Longitude\",EAST]]",
            "GEOCCS[\"Two axes\",DATUM[\"D\",SPHEROID[\"S\",6371000,0]],PRIMEM[\"Greenwich\",0],UNIT[\"metre\",1],AXIS[\"X\",GEOCENTRICX],AXIS[\"Y\",GEOCENTRICY]]",
            "PROJCS[\"Missing base\",PROJECTION[\"Mercator_1SP\"],UNIT[\"metre\",1]]",
            "PROJCS[\"Wrong order\",GEOGCS[\"Base\",DATUM[\"D\",SPHEROID[\"S\",6371000,0]],PRIMEM[\"Greenwich\",0],UNIT[\"degree\",0.0174532925199433]],UNIT[\"metre\",1],PROJECTION[\"Mercator_1SP\"]]",
            "COMPD_CS[\"One\",VERT_CS[\"Height\",VERT_DATUM[\"D\",2005],UNIT[\"metre\",1]]]",
            "COMPD_CS[\"Nested\",COMPD_CS[\"Inner\",VERT_CS[\"A\",VERT_DATUM[\"D\",2005],UNIT[\"metre\",1]],VERT_CS[\"B\",VERT_DATUM[\"D\",2005],UNIT[\"metre\",1]]],VERT_CS[\"C\",VERT_DATUM[\"D\",2005],UNIT[\"metre\",1]]]",
        ] {
            assert!(!valid_crs_wkt(invalid), "{invalid}");
        }
        assert!(!valid_crs_wkt(&format!(
            "COMPD_CS[\"Three\",{geographic},{vertical},{vertical}]"
        )));
        let roots = std::iter::repeat_n(geographic, 257)
            .collect::<Vec<_>>()
            .join(",");
        assert!(!valid_crs_wkt(&format!("COMPD_CS[\"Outer\",{roots}]")));
    }

    #[test]
    fn validates_wkt1_crs_axis_direction_semantics() {
        let geographic = "GEOGCS[\"Geographic\",DATUM[\"D\",SPHEROID[\"S\",6371000,0]],PRIMEM[\"Greenwich\",0],UNIT[\"degree\",0.0174532925199433],AXIS[\"Latitude\",SOUTH],AXIS[\"Longitude\",WEST]]";
        let projected = format!(
            "PROJCS[\"Projected\",{geographic},PROJECTION[\"Mercator_1SP\"],UNIT[\"metre\",1],AXIS[\"Northing\",NORTH],AXIS[\"Easting\",EAST]]"
        );
        let geocentric = "GEOCCS[\"Geocentric\",DATUM[\"D\",SPHEROID[\"S\",6371000,0]],PRIMEM[\"Greenwich\",0],UNIT[\"metre\",1],AXIS[\"X\",OTHER],AXIS[\"Y\",WEST],AXIS[\"Z\",SOUTH]]";
        for valid in [geographic, projected.as_str(), geocentric] {
            assert!(valid_crs_wkt(valid), "{valid}");
        }

        for invalid in [
            geographic.replace("AXIS[\"Longitude\",WEST]", "AXIS[\"Height\",UP]"),
            geographic.replace("AXIS[\"Longitude\",WEST]", "AXIS[\"Other\",SOUTH]"),
            projected.replace("AXIS[\"Easting\",EAST]", "AXIS[\"Depth\",DOWN]"),
            geocentric.replace("AXIS[\"X\",OTHER]", "AXIS[\"X\",EAST]"),
            geocentric.replace("AXIS[\"Y\",WEST]", "AXIS[\"Y\",NORTH]"),
            geocentric.replace("AXIS[\"Z\",SOUTH]", "AXIS[\"Z\",EAST]"),
            geocentric.replace("AXIS[\"X\",OTHER]", "AXIS[\"X\",GEOCENTRICX]"),
            geographic.replace(
                "AXIS[\"Latitude\",SOUTH]",
                "AXIS[\"Latitude\",SOUTH,AUTHORITY[\"ACME\",\"1\"]]",
            ),
            "LOCAL_CS[\"Track\",LOCAL_DATUM[\"D\",10000],UNIT[\"metre\",1],AXIS[\"Forward\",FORWARD]]".to_owned(),
        ] {
            assert!(!valid_crs_wkt(&invalid), "{invalid}");
        }
    }

    #[test]
    fn validates_wkt_dynamic_frame_productions() {
        for valid in [
            "GEOGCRS[\"Dynamic\",DYNAMIC[FRAMEEPOCH[2010]],TRF[\"Frame\",ELLIPSOID[\"Sphere\",6371000,0]]]",
            "GEOGCRS[\"Dynamic\",DYNAMIC[FRAMEEPOCH[2010.0],MODEL[\"Velocity model\"]],TRF[\"Frame\",ELLIPSOID[\"Sphere\",6371000,0]]]",
            "GEOGCRS[\"Dynamic\",DYNAMIC[FRAMEEPOCH[2010.],VELOCITYGRID[\"Grid\",ID[\"ACME\",1]]],TRF[\"Frame\",ELLIPSOID[\"Sphere\",6371000,0]]]",
            "VERTCRS[\"Dynamic\",DYNAMIC[FRAMEEPOCH[2020.5]],VRF[\"Frame\"],GEOIDMODEL[\"Geoid\"]]",
            "VERTCRS[\"Dynamic\",DYNAMIC[FRAMEEPOCH[2020.5]],VRF[\"Frame\"],GEOIDMODEL[\"Geoid\",ID[\"ACME\",1]]]",
        ] {
            assert!(valid_wkt_inner_productions(valid), "{valid}");
        }
        for invalid in [
            "GEOGCRS[\"Dynamic\",DYNAMIC[]]",
            "GEOGCRS[\"Dynamic\",DYNAMIC[MODEL[\"Model\"]]]",
            "GEOGCRS[\"Dynamic\",DYNAMIC[FRAMEEPOCH[-2010]]]",
            "GEOGCRS[\"Dynamic\",DYNAMIC[FRAMEEPOCH[+2010]]]",
            "GEOGCRS[\"Dynamic\",DYNAMIC[FRAMEEPOCH[2010.0.1]]]",
            "GEOGCRS[\"Dynamic\",DYNAMIC[FRAMEEPOCH[2010e0]]]",
            "GEOGCRS[\"Dynamic\",DYNAMIC[FRAMEEPOCH[\"2010\"]]]",
            "GEOGCRS[\"Dynamic\",DYNAMIC[FRAMEEPOCH[2010],MODEL[\"One\"],MODEL[\"Two\"]]]",
            "GEOGCRS[\"Dynamic\",DYNAMIC[FRAMEEPOCH[2010],GEOIDMODEL[\"Geoid\"]]]",
            "GEOGCRS[\"Dynamic\",DYNAMIC[FRAMEEPOCH[2010],MODEL[Model]]]",
            "VERTCRS[\"Dynamic\",GEOIDMODEL[\"Geoid\",ID[\"ACME\",1],ID[\"ACME\",2]]]",
            "VERTCRS[\"Dynamic\",GEOIDMODEL[\"Geoid\",AUTHORITY[\"ACME\",\"1\"]]]",
        ] {
            assert!(!valid_wkt_inner_productions(invalid), "{invalid}");
        }
        let identifiers = (0..=16)
            .map(|index| format!("ID[\"ACME\",{index}]"))
            .collect::<Vec<_>>()
            .join(",");
        assert!(!valid_wkt_inner_productions(&format!(
            "GEOGCRS[\"Dynamic\",MODEL[\"Model\",{identifiers}]]"
        )));
        let dynamics = std::iter::repeat_n("DYNAMIC[FRAMEEPOCH[2010]]", 257)
            .collect::<Vec<_>>()
            .join(",");
        assert!(!valid_wkt_inner_productions(&format!(
            "GEOGCRS[\"Dynamic\",{dynamics}]"
        )));
    }

    #[test]
    fn validates_wkt_usage_and_extent_productions() {
        for valid in [
            "GEOGCRS[\"Private\",USAGE[SCOPE[\"Mapping\"],AREA[\"Netherlands offshore\"]]]",
            "GEOGCRS[\"Private\",USAGE[SCOPE[\"Mapping\"],BBOX[51.43,2.54,55.77,6.40]]]",
            "GEOGCRS[\"Private\",USAGE[SCOPE[\"Pacific\"],BBOX[-55.95,160.60,-25.88,-171.20]]]",
            "VERTCRS[\"Private\",USAGE[SCOPE[\"Engineering\"],VERTICALEXTENT[-1000,0]]]",
            "VERTCRS[\"Private\",USAGE[SCOPE[\"Engineering\"],VERTICALEXTENT[-1000,0,LENGTHUNIT[\"metre\",1]]]]",
            "TIMECRS[\"Private\",USAGE[SCOPE[\"Historic\"],TIMEEXTENT[1976-01,2001-04]]]",
            "TIMECRS[\"Private\",USAGE[SCOPE[\"Survey\"],TIMEEXTENT[2013-01-01,2013-12-31]]]",
            "TIMECRS[\"Private\",USAGE[SCOPE[\"Runtime\"],TIMEEXTENT[1970-01-01T00:00:00Z,1970-01-01T00:00:01Z]]]",
            "TIMECRS[\"Private\",USAGE[SCOPE[\"Geology\"],TIMEEXTENT[\"Jurassic\",\"Quaternary\"]]]",
            "GEOGCRS[\"Private\",USAGE[SCOPE[\"All\"],AREA[\"World\"],BBOX[-90,-180,90,180],VERTICALEXTENT[-1000,10000],TIMEEXTENT[1900-01,2100-01]],REMARK[\"Unicode 주석\"]]",
            "GEOGCRS[\"Legacy-compatible\",SCOPE[\"Mapping\"],AREA[\"World\"],BBOX[-90,-180,90,180],REMARK[\"Informative\"]]",
        ] {
            assert!(valid_wkt_inner_productions(valid), "{valid}");
        }
        for invalid in [
            "GEOGCRS[\"Private\",USAGE[]]",
            "GEOGCRS[\"Private\",USAGE[SCOPE[\"Mapping\"]]]",
            "GEOGCRS[\"Private\",USAGE[AREA[\"World\"],SCOPE[\"Mapping\"]]]",
            "GEOGCRS[\"Private\",USAGE[SCOPE[Mapping],AREA[\"World\"]]]",
            "GEOGCRS[\"Private\",USAGE[SCOPE[\"Mapping\"],BBOX[-90,-180,90,180],AREA[\"late\"]]]",
            "GEOGCRS[\"Private\",USAGE[SCOPE[\"Mapping\"],AREA[\"one\"],AREA[\"two\"]]]",
            "GEOGCRS[\"Private\",BBOX[-91,0,10,20]]",
            "GEOGCRS[\"Private\",BBOX[-10,-181,10,20]]",
            "GEOGCRS[\"Private\",BBOX[10,0,10,20]]",
            "GEOGCRS[\"Private\",BBOX[20,0,10,20]]",
            "GEOGCRS[\"Private\",BBOX[-10,0,10,NaN]]",
            "VERTCRS[\"Private\",VERTICALEXTENT[10,-10]]",
            "VERTCRS[\"Private\",VERTICALEXTENT[-10,10,ANGLEUNIT[\"degree\",1]]]",
            "TIMECRS[\"Private\",TIMEEXTENT[2013-12-31,2013-01-01]]",
            "TIMECRS[\"Private\",TIMEEXTENT[2013-01-01,2013-01-01]]",
            "TIMECRS[\"Private\",TIMEEXTENT[2013-02-29,2013-03-01]]",
            "TIMECRS[\"Private\",TIMEEXTENT[\"Jurassic\",2013-01-01]]",
            "GEOGCRS[\"Private\",REMARK[]]",
            "GEOGCRS[\"Private\",REMARK[bare]]",
        ] {
            assert!(!valid_wkt_inner_productions(invalid), "{invalid}");
        }
        let usages = std::iter::repeat_n("USAGE[SCOPE[\"Mapping\"],AREA[\"World\"]]", 257)
            .collect::<Vec<_>>()
            .join(",");
        assert!(!valid_wkt_inner_productions(&format!(
            "GEOGCRS[\"Private\",{usages}]"
        )));
    }

    #[tokio::test]
    #[allow(clippy::too_many_lines)]
    async fn discovers_and_reads_projection_without_writes() {
        use futures_util::TryStreamExt;
        let (_directory, path) = fixture();
        let store = GeoPackageStore::open(path).unwrap();
        let context = QueryContext::new("gpkg", 2);
        let schema = store.schema(&context, "roads").await.unwrap();
        assert_eq!(schema.geometry_attribute.as_deref(), Some("geom"));
        let identifier = schema
            .attributes
            .iter()
            .find(|item| item.name == "fid")
            .unwrap();
        assert_eq!(identifier.data_type, DataType::Int64);
        assert!(identifier.nullable);
        assert!(
            !store.schemas["roads"]
                .attributes
                .iter()
                .find(|attribute| attribute.name == "fid")
                .unwrap()
                .nullable
        );
        let features = store
            .query(
                &context,
                Query {
                    type_name: "roads".to_owned(),
                    properties: Some(vec!["name".to_owned(), "geom".to_owned()]),
                    predicate: None,
                    bbox: None,
                    sort: vec![],
                    offset: 0,
                    limit: Some(1),
                },
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(features.len(), 1);
        assert_eq!(
            features[0].values["name"],
            Value::String("main-0".to_owned())
        );

        let by_id_query = Query {
            type_name: "roads".to_owned(),
            properties: Some(vec!["name".to_owned()]),
            predicate: Some(Predicate::ResourceId("2".to_owned())),
            bbox: None,
            sort: vec![],
            offset: 0,
            limit: Some(10),
        };
        let (resource_sql, resource_parameters) = plan_sql(
            &by_id_query,
            &schema,
            &["name".to_owned()],
            Some("geom"),
            "fid",
            10,
        )
        .unwrap();
        assert!(resource_sql.contains("t.\"fid\" = ?1"));
        assert!(resource_sql.contains("ORDER BY t.\"fid\" ASC"));
        assert_eq!(resource_parameters[0], SqlValue::Integer(2));
        let by_id = store
            .query(&QueryContext::new("gpkg-resource-id", 10), by_id_query)
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(by_id.len(), 1);
        assert_eq!(by_id[0].id, "2");
        assert_eq!(by_id[0].values["name"], Value::String("main-1".to_owned()));

        let connection = Connection::open(&store.path).unwrap();
        connection
            .execute("UPDATE roads SET lanes=0 WHERE fid=2", [])
            .unwrap();
        drop(connection);
        let stable_tie = store
            .query(
                &QueryContext::new("gpkg-stable-sort", 1),
                Query {
                    type_name: "roads".to_owned(),
                    properties: Some(vec!["lanes".to_owned()]),
                    predicate: None,
                    bbox: None,
                    sort: vec![tastegeo_datastore_api::SortBy {
                        property: "lanes".to_owned(),
                        direction: SortDirection::Ascending,
                    }],
                    offset: 1,
                    limit: Some(1),
                },
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(stable_tie[0].id, "2");

        let limited = QueryContext::new("gpkg-limit", 1);
        let result = store
            .query(
                &limited,
                Query {
                    type_name: "roads".to_owned(),
                    properties: Some(vec!["name".to_owned()]),
                    predicate: None,
                    bbox: None,
                    sort: vec![],
                    offset: 0,
                    limit: None,
                },
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await;
        assert_eq!(result, Err(StoreError::FeatureLimitExceeded));

        let cancelled = QueryContext::new("gpkg-cancel", 100);
        let stream = store
            .query(
                &cancelled,
                Query {
                    type_name: "roads".to_owned(),
                    properties: Some(vec!["name".to_owned()]),
                    predicate: None,
                    bbox: None,
                    sort: vec![],
                    offset: 0,
                    limit: Some(100),
                },
            )
            .await
            .unwrap();
        cancelled.cancellation.cancel();
        assert_eq!(
            stream.try_collect::<Vec<_>>().await,
            Err(StoreError::Cancelled)
        );

        let filtered = store
            .query(
                &QueryContext::new("gpkg-filter", 10),
                Query {
                    type_name: "roads".to_owned(),
                    properties: Some(vec!["name".to_owned()]),
                    predicate: Some(Predicate::Like {
                        property: "name".to_owned(),
                        pattern: "main-1%".to_owned(),
                        case_sensitive: true,
                    }),
                    bbox: Some((
                        tastegeo_geometry::Envelope::new(0.0, 1.0, 2.0, 3.0),
                        CrsId::Epsg(4326),
                    )),
                    sort: vec![tastegeo_datastore_api::SortBy {
                        property: "name".to_owned(),
                        direction: SortDirection::Descending,
                    }],
                    offset: 0,
                    limit: Some(2),
                },
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(filtered.len(), 2);
        assert_eq!(
            filtered[0].values["name"],
            Value::String("main-19".to_owned())
        );

        let injection = "main-1%' OR 1=1 --";
        let result = store
            .query(
                &QueryContext::new("gpkg-injection", 10),
                Query {
                    type_name: "roads".to_owned(),
                    properties: Some(vec!["name".to_owned()]),
                    predicate: Some(Predicate::Compare {
                        property: "name".to_owned(),
                        operator: Comparison::Equal,
                        literal: Literal::String(injection.to_owned()),
                    }),
                    bbox: None,
                    sort: vec![],
                    offset: 0,
                    limit: Some(10),
                },
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(result, [] as [tastegeo_datastore_api::Feature; 0]);

        let arithmetic = store
            .query(
                &QueryContext::new("gpkg-arithmetic", 10),
                Query {
                    type_name: "roads".to_owned(),
                    properties: Some(vec!["name".to_owned(), "lanes".to_owned()]),
                    predicate: Some(Predicate::ArithmeticCompare {
                        property: "lanes".to_owned(),
                        arithmetic: Arithmetic::Add,
                        operand: Literal::Int64(1),
                        comparison: Comparison::GreaterOrEqual,
                        target: Literal::Int64(31),
                    }),
                    bbox: None,
                    sort: vec![tastegeo_datastore_api::SortBy {
                        property: "lanes".to_owned(),
                        direction: SortDirection::Ascending,
                    }],
                    offset: 0,
                    limit: Some(10),
                },
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(arithmetic.len(), 2);
        assert_eq!(arithmetic[0].values["lanes"], Value::Int64(30));

        let temporal = store
            .query(
                &QueryContext::new("gpkg-temporal", 10),
                Query {
                    type_name: "roads".to_owned(),
                    properties: Some(vec!["name".to_owned(), "observed_at".to_owned()]),
                    predicate: Some(Predicate::Compare {
                        property: "observed_at".to_owned(),
                        operator: Comparison::Equal,
                        literal: Literal::String("2024-01-01T00:00:00+00:00".to_owned()),
                    }),
                    bbox: None,
                    sort: vec![tastegeo_datastore_api::SortBy {
                        property: "name".to_owned(),
                        direction: SortDirection::Ascending,
                    }],
                    offset: 0,
                    limit: Some(10),
                },
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(temporal.len(), 2);

        let spatial = store
            .query(
                &QueryContext::new("gpkg-spatial-fallback", 40),
                Query {
                    type_name: "roads".to_owned(),
                    properties: Some(vec!["name".to_owned()]),
                    predicate: Some(Predicate::Spatial {
                        property: "geom".to_owned(),
                        relation: tastegeo_datastore_api::SpatialRelation::Intersects,
                        geometry: tastegeo_geometry::Geometry::Point(Some(
                            tastegeo_geometry::Coordinate::xy(1.0, 2.0),
                        )),
                        crs: CrsId::Epsg(4326),
                    }),
                    bbox: None,
                    sort: vec![],
                    offset: 1,
                    limit: Some(2),
                },
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(spatial.len(), 2);
        assert_eq!(
            spatial[0].values["name"],
            Value::String("main-1".to_owned())
        );
        assert!(!spatial[0].values.contains_key("geom"));

        let distance = store
            .query(
                &QueryContext::new("gpkg-distance-fallback", 40),
                Query {
                    type_name: "roads".to_owned(),
                    properties: Some(vec!["name".to_owned()]),
                    predicate: Some(Predicate::Distance {
                        property: "geom".to_owned(),
                        within: false,
                        geometry: tastegeo_geometry::Geometry::Point(Some(
                            tastegeo_geometry::Coordinate::xy(2.0, 2.0),
                        )),
                        crs: CrsId::Epsg(4326),
                        distance: 0.5,
                        unit: DistanceUnit::Degree,
                    }),
                    bbox: None,
                    sort: vec![],
                    offset: 0,
                    limit: Some(2),
                },
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(distance.len(), 2);
        assert!(!distance[0].values.contains_key("geom"));

        let function = store
            .query(
                &QueryContext::new("gpkg-function", 40),
                Query {
                    type_name: "roads".to_owned(),
                    properties: Some(vec!["name".to_owned()]),
                    predicate: Some(Predicate::FunctionCompare {
                        property: "name".to_owned(),
                        function: StringFunction::Length,
                        comparison: Comparison::Equal,
                        literal: Literal::Int64(6),
                    }),
                    bbox: None,
                    sort: vec![],
                    offset: 0,
                    limit: Some(20),
                },
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(function.len(), 10);
        assert!(function.iter().all(|feature| {
            matches!(feature.values.get("name"), Some(Value::String(value)) if value.chars().count() == 6)
        }));
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn rejects_non_geopackage_and_malformed_geometry_header() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("wrong.gpkg");
        Connection::open(&path).unwrap();
        assert!(matches!(
            GeoPackageStore::open(path),
            Err(StoreError::InvalidSchema)
        ));
        assert_eq!(geopackage_binary(b"GP\x00", 4326), Err(StoreError::Backend));
        let little_endian = b"GP\x00\x01\xE6\x10\x00\x00wkb";
        assert_eq!(geopackage_binary(little_endian, 4326).unwrap().wkb, b"wkb");
        assert_eq!(
            geopackage_binary(little_endian, 3857),
            Err(StoreError::Backend)
        );
        let big_endian = b"GP\x00\x00\x00\x00\x10\xE6wkb";
        assert_eq!(geopackage_binary(big_endian, 4326).unwrap().wkb, b"wkb");
        assert_eq!(
            geopackage_binary(b"GP\x01\x01\xE6\x10\x00\x00wkb", 4326),
            Err(StoreError::Backend)
        );
        assert_eq!(
            geopackage_binary(b"GP\x00\x11\xE6\x10\x00\x00", 4326),
            Err(StoreError::Backend)
        );
        let mut empty = b"GP\x00\x11\xE6\x10\x00\x00".to_vec();
        let empty_wkb = tastegeo_geometry::to_wkb(
            &tastegeo_geometry::Geometry::Point(None),
            tastegeo_geometry::WkbOptions::default(),
            GeometryLimits::default(),
        )
        .unwrap();
        empty.extend(&empty_wkb);
        let empty_binary = geopackage_binary(&empty, 4326).unwrap();
        assert_eq!(empty_binary.wkb, empty_wkb);
        assert_eq!(
            validate_binary_envelope(&empty_binary, &Geometry::Point(None), OutputDimension::Two),
            Ok(())
        );
        let mut unmarked_empty = b"GP\x00\x01\xE6\x10\x00\x00".to_vec();
        unmarked_empty.extend(&empty_wkb);
        assert_eq!(
            validate_binary_envelope(
                &geopackage_binary(&unmarked_empty, 4326).unwrap(),
                &Geometry::Point(None),
                OutputDimension::Two
            ),
            Err(StoreError::Backend)
        );
        let mut invalid_empty_envelope = b"GP\x00\x13\xE6\x10\x00\x00".to_vec();
        invalid_empty_envelope.extend([0_u8; 32]);
        invalid_empty_envelope.extend(&empty_wkb);
        assert_eq!(
            geopackage_binary(&invalid_empty_envelope, 4326),
            Err(StoreError::Backend)
        );

        let point = Geometry::Point(Some(tastegeo_geometry::Coordinate::xy(1.0, 2.0)));
        let point_wkb = tastegeo_geometry::to_wkb(
            &point,
            tastegeo_geometry::WkbOptions::default(),
            GeometryLimits::default(),
        )
        .unwrap();
        let envelope_blob = |values: [f64; 4]| {
            let mut value = b"GP\x00\x03\xE6\x10\x00\x00".to_vec();
            for coordinate in values {
                value.extend(coordinate.to_le_bytes());
            }
            value.extend(&point_wkb);
            value
        };
        let valid_envelope = envelope_blob([1.0, 1.0, 2.0, 2.0]);
        let binary = geopackage_binary(&valid_envelope, 4326).unwrap();
        assert_eq!(binary.envelope, Some([1.0, 1.0, 2.0, 2.0]));
        assert_eq!(
            validate_binary_envelope(&binary, &point, OutputDimension::Two),
            Ok(())
        );
        let mismatched_envelope = envelope_blob([1.0, 2.0, 2.0, 2.0]);
        assert_eq!(
            validate_binary_envelope(
                &geopackage_binary(&mismatched_envelope, 4326).unwrap(),
                &point,
                OutputDimension::Two
            ),
            Err(StoreError::Backend)
        );
        assert_eq!(
            geopackage_binary(&envelope_blob([2.0, 1.0, 2.0, 2.0]), 4326),
            Err(StoreError::Backend)
        );
        assert_eq!(
            geopackage_binary(&envelope_blob([f64::NAN, 1.0, 2.0, 2.0]), 4326),
            Err(StoreError::Backend)
        );
        for (name, expected) in [
            ("geometry", GeoPackageGeometryType::Geometry),
            ("POINT", GeoPackageGeometryType::Point),
            ("LineString", GeoPackageGeometryType::LineString),
            ("POLYGON", GeoPackageGeometryType::Polygon),
            ("MULTIPOINT", GeoPackageGeometryType::MultiPoint),
            ("MULTILINESTRING", GeoPackageGeometryType::MultiLineString),
            ("MULTIPOLYGON", GeoPackageGeometryType::MultiPolygon),
            (
                "GEOMETRYCOLLECTION",
                GeoPackageGeometryType::GeometryCollection,
            ),
        ] {
            assert_eq!(parse_geometry_type(name).unwrap(), expected);
        }
        assert_eq!(
            parse_geometry_type("CURVEPOLYGON"),
            Err(StoreError::InvalidSchema)
        );
        assert_eq!(
            parse_z_requirement(0),
            Ok(GeoPackageZRequirement::Prohibited)
        );
        assert_eq!(
            parse_z_requirement(1),
            Ok(GeoPackageZRequirement::Mandatory)
        );
        assert_eq!(parse_z_requirement(2), Ok(GeoPackageZRequirement::Optional));
        assert_eq!(parse_z_requirement(-1), Err(StoreError::InvalidSchema));
        assert_eq!(parse_z_requirement(3), Err(StoreError::InvalidSchema));
    }

    #[test]
    fn rejects_unsupported_geometry_type_metadata() {
        let (_directory, path) = fixture();
        let connection = Connection::open(&path).unwrap();
        connection
            .execute(
                "UPDATE gpkg_geometry_columns SET geometry_type_name='CURVEPOLYGON'",
                [],
            )
            .unwrap();
        drop(connection);
        assert!(matches!(
            GeoPackageStore::open(path),
            Err(StoreError::InvalidSchema)
        ));
    }

    #[test]
    fn accepts_supported_and_rejects_missing_or_future_container_versions() {
        let (_directory, path) = fixture();
        for version in [10_000_u32, 10_123, 10_400, 10_499] {
            let connection = Connection::open(&path).unwrap();
            connection
                .pragma_update(None, "user_version", version)
                .unwrap();
            drop(connection);
            assert!(GeoPackageStore::open(&path).is_ok(), "{version}");
        }
        for version in [0_u32, 9_999, 10_500, 20_000] {
            let connection = Connection::open(&path).unwrap();
            connection
                .pragma_update(None, "user_version", version)
                .unwrap();
            drop(connection);
            assert!(matches!(
                GeoPackageStore::open(&path),
                Err(StoreError::InvalidSchema)
            ));
        }
    }

    #[test]
    fn rejects_missing_non_integer_or_composite_feature_primary_key() {
        for columns in [
            "name TEXT, geom POINT NOT NULL",
            "fid TEXT PRIMARY KEY, geom POINT NOT NULL",
            "left_id INTEGER, right_id INTEGER, geom POINT NOT NULL, PRIMARY KEY(left_id, right_id)",
        ] {
            let directory = tempdir().unwrap();
            let path = directory.path().join("invalid-key.gpkg");
            let connection = Connection::open(&path).unwrap();
            set_container_header(&connection);
            create_core_metadata(&connection);
            connection
                .execute_batch(&format!("CREATE TABLE roads ({columns});"))
                .unwrap();
            insert_feature_metadata(&connection, "roads", "geom", "POINT");
            drop(connection);
            assert!(matches!(
                GeoPackageStore::open(path),
                Err(StoreError::InvalidSchema)
            ));
        }
    }

    #[test]
    fn rejects_geometry_declaration_mismatch_and_non_rowid_primary_keys() {
        for (columns, metadata_type, table_suffix) in [
            ("fid INTEGER PRIMARY KEY, geom BLOB NOT NULL", "POINT", ""),
            ("fid INTEGER PRIMARY KEY, geom POINT NOT NULL", "point", ""),
            (
                "fid INTEGER PRIMARY KEY DESC, geom POINT NOT NULL",
                "POINT",
                "",
            ),
            (
                "fid INTEGER PRIMARY KEY, geom POINT NOT NULL",
                "POINT",
                " WITHOUT ROWID",
            ),
        ] {
            let directory = tempdir().unwrap();
            let path = directory.path().join("invalid-feature-table.gpkg");
            let connection = Connection::open(&path).unwrap();
            set_container_header(&connection);
            create_core_metadata(&connection);
            connection
                .execute_batch(&format!("CREATE TABLE roads ({columns}){table_suffix};"))
                .unwrap();
            insert_feature_metadata(&connection, "roads", "geom", metadata_type);
            drop(connection);
            assert!(matches!(
                GeoPackageStore::open(path),
                Err(StoreError::InvalidSchema)
            ));
        }
    }

    #[test]
    fn accepts_only_core_attribute_type_declarations() {
        for declared in [
            "BOOLEAN",
            "TINYINT",
            "SMALLINT",
            "MEDIUMINT",
            "INT",
            "INTEGER",
            "FLOAT",
            "DOUBLE",
            "REAL",
            "TEXT",
            "TEXT(10)",
            "BLOB",
            "BLOB(10)",
            "DATE",
            "DATETIME",
        ] {
            assert!(sqlite_type(declared).is_ok(), "{declared}");
        }
        for declared in [
            "PAINT",
            "VARCHAR",
            "CLOB",
            "NUMERIC",
            "TEXT()",
            "TEXT(0)",
            "TEXT(-1)",
            "BLOB(1) trailing",
        ] {
            assert_eq!(sqlite_type(declared), Err(StoreError::InvalidSchema));
        }
    }

    #[test]
    fn opens_with_defensive_read_only_sqlite_policy() {
        let (_directory, path) = fixture();
        let connection = read_only(&path).unwrap();
        for (pragma, expected) in [
            ("query_only", 1_i64),
            ("trusted_schema", 0_i64),
            ("foreign_keys", 1_i64),
        ] {
            let actual = connection
                .query_row(&format!("PRAGMA {pragma}"), [], |row| row.get::<_, i64>(0))
                .unwrap();
            assert_eq!(actual, expected, "{pragma}");
        }
        assert!(
            connection
                .execute("CREATE TABLE forbidden(value INTEGER)", [])
                .is_err()
        );
    }

    #[test]
    fn validates_integrity_and_foreign_keys_with_a_bounded_progress_handler() {
        let (_directory, path) = fixture();
        let mut connection = read_only(&path).unwrap();
        assert_eq!(validate_file_integrity(&mut connection), Ok(()));
        assert_eq!(
            validate_file_integrity_with_budget(&mut connection, 1, 0, Duration::from_secs(5)),
            Err(StoreError::Backend)
        );

        drop(connection);
        let writer = Connection::open(&path).unwrap();
        writer.pragma_update(None, "foreign_keys", false).unwrap();
        writer
            .execute(
                "UPDATE gpkg_contents SET srs_id=999999 WHERE table_name='roads'",
                [],
            )
            .unwrap();
        drop(writer);
        let mut connection = read_only(path.as_path()).unwrap();
        assert_eq!(
            validate_file_integrity(&mut connection),
            Err(StoreError::InvalidSchema)
        );
    }

    #[test]
    fn accepts_only_utc_millisecond_geopackage_datetimes() {
        for value in ["2024-01-01T00:00:00.000Z", "2024-02-29T23:59:59.999Z"] {
            assert!(is_valid_geopackage_datetime(value), "{value}");
        }
        for value in [
            "2024-01-01T00:00:00Z",
            "2024-01-01T00:00:00.00Z",
            "2024-01-01T00:00:00.0000Z",
            "2024-01-01T00:00:00.000+00:00",
            "2024-01-01T00:00:00.000",
            "2024-01-01t00:00:00.000z",
            "2023-02-29T00:00:00.000Z",
        ] {
            assert!(!is_valid_geopackage_datetime(value), "{value}");
        }
    }

    #[test]
    fn rejects_excessive_attribute_count_during_discovery() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("wide.gpkg");
        let connection = Connection::open(&path).unwrap();
        set_container_header(&connection);
        create_core_metadata(&connection);
        let mut columns = "fid INTEGER PRIMARY KEY, geom POINT NOT NULL".to_owned();
        for index in 0..(MAX_ATTRIBUTES - 1) {
            write!(columns, ", c{index} TEXT").unwrap();
        }
        connection
            .execute_batch(&format!("CREATE TABLE roads ({columns});"))
            .unwrap();
        insert_feature_metadata(&connection, "roads", "geom", "POINT");
        drop(connection);
        assert!(matches!(
            GeoPackageStore::open(path),
            Err(StoreError::InvalidSchema)
        ));
    }

    #[test]
    fn rejects_excessive_feature_type_count_during_discovery() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("many-types.gpkg");
        let connection = Connection::open(&path).unwrap();
        set_container_header(&connection);
        create_core_metadata(&connection);
        let mut schema = String::new();
        for index in 0..=MAX_FEATURE_TYPES {
            write!(
                schema,
                " CREATE TABLE f{index} (fid INTEGER PRIMARY KEY, geom POINT NOT NULL); \
                 INSERT INTO gpkg_contents (table_name, data_type, srs_id) \
                    VALUES ('f{index}', 'features', 4326); \
                 INSERT INTO gpkg_geometry_columns \
                    (table_name, column_name, geometry_type_name, srs_id, z, m) \
                    VALUES ('f{index}', 'geom', 'POINT', 4326, 0, 0);"
            )
            .unwrap();
        }
        connection.execute_batch(&schema).unwrap();
        drop(connection);
        assert!(matches!(
            GeoPackageStore::open(path),
            Err(StoreError::InvalidSchema)
        ));

        let (_directory, path) = fixture();
        let connection = Connection::open(&path).unwrap();
        let mut attributes = String::new();
        for index in 0..MAX_FEATURE_TYPES {
            write!(
                attributes,
                " CREATE TABLE a{index} (fid INTEGER PRIMARY KEY, value TEXT); \
                 INSERT INTO gpkg_contents (table_name, data_type, srs_id) \
                    VALUES ('a{index}', 'attributes', NULL);"
            )
            .unwrap();
        }
        connection.execute_batch(&attributes).unwrap();
        drop(connection);
        assert!(matches!(
            GeoPackageStore::open(path),
            Err(StoreError::InvalidSchema)
        ));
    }

    #[test]
    fn core_geometry_metadata_unique_constraint_prevents_duplicate_tables() {
        let (_directory, path) = fixture();
        let connection = Connection::open(path).unwrap();
        assert!(
            connection
                .execute(
                    "INSERT INTO gpkg_geometry_columns \
                    (table_name, column_name, geometry_type_name, srs_id, z, m) \
                 VALUES ('roads', 'other_geom', 'POINT', 4326, 0, 0)",
                    [],
                )
                .is_err()
        );
    }

    #[test]
    fn rejects_missing_and_orphan_feature_geometry_metadata() {
        let (_directory, missing_path) = fixture();
        let connection = Connection::open(&missing_path).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE missing_geometry (fid INTEGER PRIMARY KEY, geom POINT); \
                 INSERT INTO gpkg_contents (table_name, data_type, srs_id) \
                    VALUES ('missing_geometry', 'features', 4326);",
            )
            .unwrap();
        drop(connection);
        assert!(matches!(
            GeoPackageStore::open(missing_path),
            Err(StoreError::InvalidSchema)
        ));

        let (_directory, orphan_path) = fixture();
        let connection = Connection::open(&orphan_path).unwrap();
        connection
            .pragma_update(None, "foreign_keys", false)
            .unwrap();
        connection
            .execute(
                "INSERT INTO gpkg_geometry_columns \
                    (table_name, column_name, geometry_type_name, srs_id, z, m) \
                 VALUES ('orphan', 'geom', 'POINT', 4326, 0, 0)",
                [],
            )
            .unwrap();
        drop(connection);
        assert!(matches!(
            GeoPackageStore::open(orphan_path),
            Err(StoreError::InvalidSchema)
        ));
    }

    #[test]
    fn rejects_inconsistent_missing_or_non_epsg_spatial_reference() {
        let (_directory, path) = fixture();
        let connection = Connection::open(&path).unwrap();
        connection
            .pragma_update(None, "foreign_keys", false)
            .unwrap();
        connection
            .execute("UPDATE gpkg_contents SET srs_id=3857", [])
            .unwrap();
        drop(connection);
        assert!(matches!(
            GeoPackageStore::open(&path),
            Err(StoreError::InvalidSchema)
        ));

        let connection = Connection::open(&path).unwrap();
        connection
            .pragma_update(None, "foreign_keys", false)
            .unwrap();
        connection
            .execute("UPDATE gpkg_contents SET srs_id=4326", [])
            .unwrap();
        connection
            .execute("UPDATE gpkg_spatial_ref_sys SET organization='NONE'", [])
            .unwrap();
        drop(connection);
        assert!(matches!(
            GeoPackageStore::open(&path),
            Err(StoreError::InvalidSchema)
        ));

        let connection = Connection::open(&path).unwrap();
        connection
            .pragma_update(None, "foreign_keys", false)
            .unwrap();
        connection
            .execute("DELETE FROM gpkg_spatial_ref_sys", [])
            .unwrap();
        drop(connection);
        assert!(matches!(
            GeoPackageStore::open(path),
            Err(StoreError::InvalidSchema)
        ));
    }

    #[tokio::test]
    async fn maps_a_distinct_local_srs_id_to_its_epsg_authority_code() {
        use futures_util::TryStreamExt;

        const LOCAL_SRS_ID: u32 = 100_000;
        let (_directory, path) = fixture();
        let connection = Connection::open(&path).unwrap();
        connection
            .execute(
                r#"INSERT INTO gpkg_spatial_ref_sys
                    (srs_name, srs_id, organization, organization_coordsys_id, definition)
                 VALUES ('Local WGS 84 alias', ?1, 'EPSG', 4326,
                    'GEOGCS["WGS 84",DATUM["WGS_1984",SPHEROID["WGS 84",6378137,298.257223563]],PRIMEM["Greenwich",0],UNIT["degree",0.0174532925199433],AUTHORITY["EPSG","4326"]]')"#,
                [LOCAL_SRS_ID],
            )
            .unwrap();
        connection
            .execute(
                "UPDATE gpkg_contents SET srs_id=?1 WHERE table_name='roads'",
                [LOCAL_SRS_ID],
            )
            .unwrap();
        connection
            .execute(
                "UPDATE gpkg_geometry_columns SET srs_id=?1 WHERE table_name='roads'",
                [LOCAL_SRS_ID],
            )
            .unwrap();
        let mut geometry = connection
            .query_row("SELECT geom FROM roads WHERE fid=1", [], |row| {
                row.get::<_, Vec<u8>>(0)
            })
            .unwrap();
        geometry[4..8].copy_from_slice(&LOCAL_SRS_ID.to_le_bytes());
        connection
            .execute("UPDATE roads SET geom=?1", [&geometry])
            .unwrap();
        drop(connection);

        let store = GeoPackageStore::open(path).unwrap();
        let context = QueryContext::new("gpkg-local-srs", 1);
        assert_eq!(
            store.schema(&context, "roads").await.unwrap().crs,
            Some(CrsId::Epsg(4326))
        );
        let features = store
            .query(
                &context,
                Query {
                    type_name: "roads".to_owned(),
                    properties: Some(vec!["geom".to_owned()]),
                    predicate: Some(Predicate::ResourceId("1".to_owned())),
                    bbox: None,
                    sort: vec![],
                    offset: 0,
                    limit: Some(1),
                },
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(features.len(), 1);
    }

    #[test]
    fn rejects_oversized_scalar_before_copying() {
        let oversized = vec![b'x'; MAX_SCALAR_BYTES + 1];
        assert_eq!(
            decode(ValueRef::Text(&oversized), DataType::String, None),
            Err(StoreError::Backend)
        );
        assert_eq!(
            decode(ValueRef::Blob(&oversized), DataType::Binary, None),
            Err(StoreError::Backend)
        );
        let descriptor = AttributeDescriptor {
            name: "value".to_owned(),
            data_type: DataType::Float64,
            nullable: false,
            write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
        };
        assert_eq!(
            validate_decoded_value(&Value::Float64(f64::INFINITY), &descriptor),
            Err(StoreError::Backend)
        );
        assert_eq!(
            validate_decoded_value(&Value::Null, &descriptor),
            Err(StoreError::Backend)
        );
    }

    #[tokio::test]
    async fn rejects_non_finite_and_invalid_temporal_rows() {
        use futures_util::TryStreamExt;

        let (_directory, path) = fixture();
        let query = |property: &str| Query {
            type_name: "roads".to_owned(),
            properties: Some(vec![property.to_owned()]),
            predicate: Some(Predicate::ResourceId("1".to_owned())),
            bbox: None,
            sort: vec![],
            offset: 0,
            limit: Some(1),
        };
        let connection = Connection::open(&path).unwrap();
        connection
            .execute(
                "UPDATE roads SET observed_at='2024-01-01T00:00:00+00:00' WHERE fid=1",
                [],
            )
            .unwrap();
        drop(connection);
        let store = GeoPackageStore::open(&path).unwrap();
        assert_eq!(
            store
                .query(
                    &QueryContext::new("gpkg-invalid-temporal", 1),
                    query("observed_at"),
                )
                .await
                .unwrap()
                .try_collect::<Vec<_>>()
                .await,
            Err(StoreError::Backend)
        );

        let connection = Connection::open(&path).unwrap();
        connection
            .execute(
                "UPDATE roads SET observed_at='2024-01-01T00:00:00.000Z', lanes=?1 WHERE fid=1",
                [f64::INFINITY],
            )
            .unwrap();
        drop(connection);
        assert!(
            store
                .schema(&QueryContext::new("changed-temporal-source", 1), "roads")
                .await
                .is_err()
        );
        let store = GeoPackageStore::open(&path).unwrap();
        assert_eq!(
            store
                .query(&QueryContext::new("gpkg-non-finite", 1), query("lanes"),)
                .await
                .unwrap()
                .try_collect::<Vec<_>>()
                .await,
            Err(StoreError::Backend)
        );
    }

    #[tokio::test]
    async fn rejects_ewkb_payload_even_when_embedded_srid_matches_header() {
        use futures_util::TryStreamExt;

        let (_directory, path) = fixture();
        let mut blob = b"GP\x00\x01\xE6\x10\x00\x00".to_vec();
        blob.extend(
            tastegeo_geometry::to_wkb(
                &Geometry::Point(Some(tastegeo_geometry::Coordinate::xy(1.0, 2.0))),
                tastegeo_geometry::WkbOptions {
                    ewkb: true,
                    srid: Some(4326),
                    ..tastegeo_geometry::WkbOptions::default()
                },
                GeometryLimits::default(),
            )
            .unwrap(),
        );
        let connection = Connection::open(&path).unwrap();
        connection
            .execute("UPDATE roads SET geom=?1 WHERE fid=1", [&blob])
            .unwrap();
        drop(connection);
        let result = GeoPackageStore::open(path)
            .unwrap()
            .query(
                &QueryContext::new("gpkg-ewkb", 1),
                Query {
                    type_name: "roads".to_owned(),
                    properties: Some(vec!["geom".to_owned()]),
                    predicate: Some(Predicate::ResourceId("1".to_owned())),
                    bbox: None,
                    sort: vec![],
                    offset: 0,
                    limit: Some(1),
                },
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await;
        assert_eq!(result, Err(StoreError::Backend));
    }

    #[tokio::test]
    async fn rejects_mixed_root_and_nested_wkb_dimensions() {
        use futures_util::TryStreamExt;

        let (_directory, path) = fixture_with_geometry_type("GEOMETRY");
        let collection = Geometry::GeometryCollection(vec![Geometry::Point(Some(
            tastegeo_geometry::Coordinate {
                x: 1.0,
                y: 2.0,
                z: Some(3.0),
            },
        ))]);
        let mut payload = tastegeo_geometry::to_wkb(
            &collection,
            tastegeo_geometry::WkbOptions {
                dimension: OutputDimension::Three,
                ..tastegeo_geometry::WkbOptions::default()
            },
            GeometryLimits::default(),
        )
        .unwrap();
        payload[1..5].copy_from_slice(&7_u32.to_le_bytes());
        let mut blob = b"GP\x00\x01\xE6\x10\x00\x00".to_vec();
        blob.extend(payload);
        let connection = Connection::open(&path).unwrap();
        connection
            .execute("UPDATE roads SET geom=?1 WHERE fid=1", [&blob])
            .unwrap();
        drop(connection);

        let result = GeoPackageStore::open(path)
            .unwrap()
            .query(
                &QueryContext::new("gpkg-mixed-wkb-dimension", 1),
                Query {
                    type_name: "roads".to_owned(),
                    properties: Some(vec!["geom".to_owned()]),
                    predicate: Some(Predicate::ResourceId("1".to_owned())),
                    bbox: None,
                    sort: vec![],
                    offset: 0,
                    limit: Some(1),
                },
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await;
        assert_eq!(result, Err(StoreError::Backend));
    }

    #[tokio::test]
    async fn rejects_aggregate_row_bytes_before_copying_all_values() {
        use futures_util::TryStreamExt;

        let (_directory, path) = fixture();
        let connection = Connection::open(&path).unwrap();
        let large_text = "x".repeat(7 * 1024 * 1024);
        let large_blob = vec![b'y'; 7 * 1024 * 1024];
        connection
            .execute(
                "UPDATE roads SET note=?1, payload=?2 WHERE fid=1",
                params![large_text, large_blob],
            )
            .unwrap();
        drop(connection);
        let store = GeoPackageStore::open(&path).unwrap();
        let result = store
            .query(
                &QueryContext::new("gpkg-row-budget", 1),
                Query {
                    type_name: "roads".to_owned(),
                    properties: Some(vec!["note".to_owned(), "payload".to_owned()]),
                    predicate: Some(Predicate::ResourceId("1".to_owned())),
                    bbox: None,
                    sort: vec![],
                    offset: 0,
                    limit: Some(1),
                },
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await;
        assert_eq!(result, Err(StoreError::Backend));
    }

    #[tokio::test]
    async fn rejects_out_of_range_boolean_integer_and_float_values() {
        use futures_util::TryStreamExt;

        let (_directory, path) = fixture();
        let query = |property: &str| Query {
            type_name: "roads".to_owned(),
            properties: Some(vec![property.to_owned()]),
            predicate: Some(Predicate::ResourceId("1".to_owned())),
            bbox: None,
            sort: vec![],
            offset: 0,
            limit: Some(1),
        };
        for (assignment, property) in [
            ("active=2", "active"),
            ("active=1, grade=128", "grade"),
            ("grade=1, ratio=1e40", "ratio"),
            ("grade=1, ratio=1.1", "ratio"),
        ] {
            let connection = Connection::open(&path).unwrap();
            connection
                .execute(&format!("UPDATE roads SET {assignment} WHERE fid=1"), [])
                .unwrap();
            drop(connection);
            let store = GeoPackageStore::open(&path).unwrap();
            assert_eq!(
                store
                    .query(&QueryContext::new("gpkg-subtype-range", 1), query(property),)
                    .await
                    .unwrap()
                    .try_collect::<Vec<_>>()
                    .await,
                Err(StoreError::Backend)
            );
        }
    }

    #[test]
    fn accepts_only_exactly_representable_float32_values() {
        for value in [
            0.0_f32,
            -0.0_f32,
            f32::from_bits(1),
            f32::MIN_POSITIVE,
            1.1_f32,
            f32::MAX,
            f32::MIN,
        ] {
            assert_eq!(
                validate_value_ref(
                    ValueRef::Real(f64::from(value)),
                    GeoPackageValueConstraint::Float32,
                ),
                Ok(()),
                "{value:?}"
            );
        }
        for value in [
            1.1_f64,
            f64::from(f32::MAX).next_up(),
            f64::from(f32::from_bits(1)) / 2.0,
            f64::INFINITY,
            f64::NAN,
        ] {
            assert_eq!(
                validate_value_ref(ValueRef::Real(value), GeoPackageValueConstraint::Float32,),
                Err(StoreError::Backend),
                "{value:?}"
            );
        }
    }

    #[test]
    fn rejects_invalid_or_unsupported_dimension_metadata() {
        let (_directory, path) = fixture();
        let connection = Connection::open(&path).unwrap();
        connection
            .execute("UPDATE gpkg_geometry_columns SET m=1", [])
            .unwrap();
        drop(connection);
        assert!(matches!(
            GeoPackageStore::open(&path),
            Err(StoreError::InvalidSchema)
        ));

        let connection = Connection::open(&path).unwrap();
        connection
            .execute("UPDATE gpkg_geometry_columns SET m=0, z=3", [])
            .unwrap();
        drop(connection);
        assert!(matches!(
            GeoPackageStore::open(path),
            Err(StoreError::InvalidSchema)
        ));
    }

    #[tokio::test]
    #[allow(clippy::too_many_lines)]
    async fn validates_declared_z_dimension_including_empty_geometry() {
        use futures_util::TryStreamExt;

        fn blob(geometry: &Geometry, dimension: OutputDimension) -> Vec<u8> {
            let flags = if geometry.envelope().is_none() {
                0x11
            } else {
                0x01
            };
            let mut value = vec![b'G', b'P', 0, flags, 0xE6, 0x10, 0, 0];
            value.extend(
                tastegeo_geometry::to_wkb(
                    geometry,
                    tastegeo_geometry::WkbOptions {
                        dimension,
                        ..tastegeo_geometry::WkbOptions::default()
                    },
                    GeometryLimits::default(),
                )
                .unwrap(),
            );
            value
        }

        fn query() -> Query {
            Query {
                type_name: "roads".to_owned(),
                properties: Some(vec!["geom".to_owned()]),
                predicate: Some(Predicate::ResourceId("1".to_owned())),
                bbox: None,
                sort: vec![],
                offset: 0,
                limit: Some(1),
            }
        }

        let (_directory, path) = fixture();
        let point_3d = Geometry::Point(Some(tastegeo_geometry::Coordinate {
            x: 1.0,
            y: 2.0,
            z: Some(3.0),
        }));
        let connection = Connection::open(&path).unwrap();
        connection
            .execute("UPDATE gpkg_geometry_columns SET z=1", [])
            .unwrap();
        connection
            .execute(
                "UPDATE roads SET geom=?1 WHERE rowid=1",
                [blob(&point_3d, OutputDimension::Three)],
            )
            .unwrap();
        drop(connection);
        let mandatory = GeoPackageStore::open(&path).unwrap();
        let features = mandatory
            .query(&QueryContext::new("gpkg-z-mandatory", 1), query())
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert!(matches!(
            features[0].values.get("geom"),
            Some(Value::Geometry(Geometry::Point(Some(coordinate)))) if coordinate.z == Some(3.0)
        ));

        let point_2d = Geometry::Point(Some(tastegeo_geometry::Coordinate::xy(1.0, 2.0)));
        let connection = Connection::open(&path).unwrap();
        connection
            .execute(
                "UPDATE roads SET geom=?1 WHERE rowid=1",
                [blob(&point_2d, OutputDimension::Two)],
            )
            .unwrap();
        drop(connection);
        assert!(
            mandatory
                .schema(&QueryContext::new("changed-z-source", 1), "roads")
                .await
                .is_err()
        );
        let mandatory = GeoPackageStore::open(&path).unwrap();
        assert_eq!(
            mandatory
                .query(&QueryContext::new("gpkg-z-required-2d", 1), query())
                .await
                .unwrap()
                .try_collect::<Vec<_>>()
                .await,
            Err(StoreError::Backend)
        );

        let connection = Connection::open(&path).unwrap();
        connection
            .execute("UPDATE gpkg_geometry_columns SET z=2", [])
            .unwrap();
        drop(connection);
        GeoPackageStore::open(&path)
            .unwrap()
            .query(&QueryContext::new("gpkg-z-optional-2d", 1), query())
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();

        let empty_3d = blob(&Geometry::Point(None), OutputDimension::Three);
        let connection = Connection::open(&path).unwrap();
        connection
            .execute("UPDATE gpkg_geometry_columns SET z=1", [])
            .unwrap();
        connection
            .execute("UPDATE roads SET geom=?1 WHERE rowid=1", [&empty_3d])
            .unwrap();
        drop(connection);
        GeoPackageStore::open(&path)
            .unwrap()
            .query(&QueryContext::new("gpkg-z-empty-3d", 1), query())
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();

        let connection = Connection::open(&path).unwrap();
        connection
            .execute("UPDATE gpkg_geometry_columns SET z=0", [])
            .unwrap();
        drop(connection);
        assert_eq!(
            GeoPackageStore::open(path)
                .unwrap()
                .query(&QueryContext::new("gpkg-z-prohibited-empty", 1), query())
                .await
                .unwrap()
                .try_collect::<Vec<_>>()
                .await,
            Err(StoreError::Backend)
        );
    }

    #[tokio::test]
    async fn validates_declared_geometry_type_during_streaming() {
        use futures_util::TryStreamExt;

        let (_directory, path) = fixture();
        let connection = Connection::open(&path).unwrap();
        let ring = vec![
            tastegeo_geometry::Coordinate::xy(0.0, 0.0),
            tastegeo_geometry::Coordinate::xy(1.0, 0.0),
            tastegeo_geometry::Coordinate::xy(1.0, 1.0),
            tastegeo_geometry::Coordinate::xy(0.0, 0.0),
        ];
        let mut blob = b"GP\x00\x01\xE6\x10\x00\x00".to_vec();
        blob.extend(
            tastegeo_geometry::to_wkb(
                &tastegeo_geometry::Geometry::Polygon(vec![ring]),
                tastegeo_geometry::WkbOptions::default(),
                GeometryLimits::default(),
            )
            .unwrap(),
        );
        connection
            .execute("UPDATE roads SET geom=?1 WHERE rowid=1", [&blob])
            .unwrap();
        drop(connection);

        let query = Query {
            type_name: "roads".to_owned(),
            properties: Some(vec!["geom".to_owned()]),
            predicate: Some(Predicate::ResourceId("1".to_owned())),
            bbox: None,
            sort: vec![],
            offset: 0,
            limit: Some(1),
        };
        let store = GeoPackageStore::open(path).unwrap();
        let mismatched = store
            .query(&QueryContext::new("gpkg-kind-mismatch", 1), query.clone())
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await;
        assert_eq!(mismatched, Err(StoreError::Backend));

        let (_generic_directory, generic_path) = fixture_with_geometry_type("GEOMETRY");
        let connection = Connection::open(&generic_path).unwrap();
        connection
            .execute("UPDATE roads SET geom=?1 WHERE rowid=1", [&blob])
            .unwrap();
        drop(connection);
        let generic = GeoPackageStore::open(generic_path)
            .unwrap()
            .query(&QueryContext::new("gpkg-kind-generic", 1), query)
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert!(matches!(
            generic[0].values.get("geom"),
            Some(Value::Geometry(Geometry::Polygon(_)))
        ));
    }

    #[tokio::test]
    async fn rejects_geometry_header_envelope_drift_during_streaming() {
        use futures_util::TryStreamExt;

        let (_directory, path) = fixture();
        let mut geometry = b"GP\x00\x03\xE6\x10\x00\x00".to_vec();
        for value in [1.0_f64, 9.0, 2.0, 2.0] {
            geometry.extend(value.to_le_bytes());
        }
        geometry.extend(
            tastegeo_geometry::to_wkb(
                &Geometry::Point(Some(tastegeo_geometry::Coordinate::xy(1.0, 2.0))),
                tastegeo_geometry::WkbOptions::default(),
                GeometryLimits::default(),
            )
            .unwrap(),
        );
        let connection = Connection::open(&path).unwrap();
        connection
            .execute("UPDATE roads SET geom=?1 WHERE rowid=1", [&geometry])
            .unwrap();
        drop(connection);

        let result = GeoPackageStore::open(path)
            .unwrap()
            .query(
                &QueryContext::new("gpkg-envelope-drift", 1),
                Query {
                    type_name: "roads".to_owned(),
                    properties: Some(vec!["geom".to_owned()]),
                    predicate: Some(Predicate::ResourceId("1".to_owned())),
                    bbox: None,
                    sort: vec![],
                    offset: 0,
                    limit: Some(1),
                },
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await;
        assert_eq!(result, Err(StoreError::Backend));
    }

    #[tokio::test]
    async fn rejects_geometry_header_srid_drift_during_streaming() {
        use futures_util::TryStreamExt;

        let (_directory, path) = fixture();
        let connection = Connection::open(&path).unwrap();
        let mut geometry = b"GP\x00\x01\x11\x0F\x00\x00".to_vec();
        geometry.extend(
            tastegeo_geometry::to_wkb(
                &tastegeo_geometry::Geometry::Point(Some(tastegeo_geometry::Coordinate::xy(
                    1.0, 2.0,
                ))),
                tastegeo_geometry::WkbOptions::default(),
                GeometryLimits::default(),
            )
            .unwrap(),
        );
        connection
            .execute("UPDATE roads SET geom=?1 WHERE rowid=1", [&geometry])
            .unwrap();
        drop(connection);

        let store = GeoPackageStore::open(path).unwrap();
        let result = store
            .query(
                &QueryContext::new("gpkg-srid-drift", 1),
                Query {
                    type_name: "roads".to_owned(),
                    properties: Some(vec!["geom".to_owned()]),
                    predicate: Some(Predicate::ResourceId("1".to_owned())),
                    bbox: None,
                    sort: vec![],
                    offset: 0,
                    limit: Some(1),
                },
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await;
        assert_eq!(result, Err(StoreError::Backend));
    }

    #[tokio::test]
    async fn bbox_uses_decoded_geometry_when_rtree_is_stale_or_missing() {
        use futures_util::TryStreamExt;

        let (_directory, path) = fixture();
        let mut far = b"GP\x00\x01\xE6\x10\x00\x00".to_vec();
        far.extend(
            tastegeo_geometry::to_wkb(
                &Geometry::Point(Some(tastegeo_geometry::Coordinate::xy(100.0, 100.0))),
                tastegeo_geometry::WkbOptions::default(),
                GeometryLimits::default(),
            )
            .unwrap(),
        );
        let stale_store = GeoPackageStore::open(&path).unwrap();
        let connection = Connection::open(&path).unwrap();
        connection
            .execute("UPDATE roads SET geom=?1 WHERE fid=1", [&far])
            .unwrap();
        connection
            .execute_batch(
                "CREATE VIRTUAL TABLE rtree_roads_geom
                 USING rtree(id, minx, maxx, miny, maxy);
                 INSERT INTO rtree_roads_geom
                 SELECT fid, 100, 101, 100, 101 FROM roads;",
            )
            .unwrap();
        drop(connection);

        let query = Query {
            type_name: "roads".to_owned(),
            properties: Some(vec!["name".to_owned()]),
            predicate: None,
            bbox: Some((
                tastegeo_geometry::Envelope::new(0.0, 1.0, 2.0, 3.0),
                CrsId::Epsg(4326),
            )),
            sort: vec![],
            offset: 0,
            limit: Some(1),
        };
        assert!(
            stale_store
                .query(&QueryContext::new("changed-index-source", 1), query.clone())
                .await
                .is_err()
        );
        // Changed originals cannot reuse the former hint; invalid index declarations still fail closed.
        assert!(matches!(
            GeoPackageStore::open(&path),
            Err(StoreError::InvalidSchema)
        ));

        let (_missing_directory, missing_path) = fixture();
        let connection = Connection::open(&missing_path).unwrap();
        connection
            .execute("UPDATE roads SET geom=?1 WHERE fid=1", [&far])
            .unwrap();
        drop(connection);
        let store = GeoPackageStore::open(missing_path).unwrap();
        let missing = store
            .query(
                &QueryContext::new("gpkg-missing-rtree", 1).with_max_scan_features(2),
                query.clone(),
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(missing[0].id, "2");
        assert_eq!(
            store
                .query(
                    &QueryContext::new("gpkg-bbox-scan-limit", 1).with_max_scan_features(1),
                    query,
                )
                .await
                .unwrap()
                .try_collect::<Vec<_>>()
                .await,
            Err(StoreError::ScanLimitExceeded)
        );
    }

    pub(super) fn complete_rtree_fixture(remove_last: bool) -> (tempfile::TempDir, PathBuf) {
        let (directory, path) = fixture();
        let connection = Connection::open(&path).unwrap();
        for index in 0_u32..32 {
            let mut geometry = b"GP\x00\x01\xE6\x10\x00\x00".to_vec();
            geometry.extend(
                tastegeo_geometry::to_wkb(
                    &Geometry::Point(Some(tastegeo_geometry::Coordinate::xy(
                        f64::from(index),
                        f64::from(index),
                    ))),
                    tastegeo_geometry::WkbOptions::default(),
                    GeometryLimits::default(),
                )
                .unwrap(),
            );
            connection
                .execute(
                    "UPDATE roads SET geom=?1 WHERE fid=?2",
                    params![geometry, i64::from(index) + 1],
                )
                .unwrap();
        }
        create_rtree_table(&connection);
        connection
            .execute(
                "INSERT INTO rtree_roads_geom
                 SELECT fid, fid-1, fid-1, fid-1, fid-1 FROM roads",
                [],
            )
            .unwrap();
        if remove_last {
            connection
                .execute("DELETE FROM rtree_roads_geom WHERE id=32", [])
                .unwrap();
        }
        enable_rtree_extension(&connection);
        drop(connection);
        (directory, path)
    }

    fn last_feature_bbox_query() -> Query {
        Query {
            type_name: "roads".to_owned(),
            properties: Some(vec!["name".to_owned()]),
            predicate: None,
            bbox: Some((
                tastegeo_geometry::Envelope::new(31.0, 31.0, 31.0, 31.0),
                CrsId::Epsg(4326),
            )),
            sort: Vec::new(),
            offset: 0,
            limit: Some(1),
        }
    }

    #[tokio::test]
    #[allow(clippy::too_many_lines)]
    async fn complete_rtree_is_a_bounded_hint_and_incomplete_rows_fall_back() {
        use futures_util::TryStreamExt;

        let query = last_feature_bbox_query();

        let (_directory, path) = complete_rtree_fixture(false);
        let store = GeoPackageStore::open(path).unwrap();
        assert!(store.rtree_hints.contains("roads"));
        // Both plans for a box find the same rows.
        let mut boxed = query.clone();
        boxed.predicate = None;
        let (geometry, id) = store.query_type_metadata("roads").unwrap();
        let (driving, parameters) = plan_sql(
            &boxed,
            &store.schemas["roads"],
            std::slice::from_ref(&id),
            geometry.as_ref().map(|(column, _)| column.as_str()),
            &id,
            100,
        )
        .unwrap();
        let (probe, envelope, checking) =
            dense_plan(&boxed, geometry.as_ref(), &id, &driving).unwrap();
        assert_ne!(driving, checking);
        assert!(!is_dense(&store.path, &probe, envelope));
        let connection = read_only(&store.path).unwrap();
        for sql in [driving, checking] {
            let found: i64 = connection
                .query_row(&sql, params_from_iter(parameters.iter()), |row| row.get(0))
                .unwrap();
            assert_eq!(found, 32);
        }
        // The total is not cut at the scan limit; a spatial condition needs the rows.
        let context = QueryContext::new("gpkg-count", 1).with_max_scan_features(1);
        let mut unfiltered = query.clone();
        (unfiltered.bbox, unfiltered.predicate) = (None, None);
        for (predicate, expected) in [
            (None, 32),
            (
                Some(Predicate::Compare {
                    property: "name".to_owned(),
                    operator: Comparison::Equal,
                    literal: Literal::String("main-31".to_owned()),
                }),
                1,
            ),
        ] {
            unfiltered.predicate = predicate;
            assert_eq!(
                store
                    .metadata_feature_count(&context, unfiltered.clone())
                    .await
                    .unwrap(),
                Some(expected)
            );
        }
        assert_eq!(
            store.metadata_feature_count(&context, query.clone()).await,
            Ok(None)
        );
        let features = store
            .query(
                &QueryContext::new("gpkg-complete-rtree", 1).with_max_scan_features(1),
                query.clone(),
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(features.len(), 1);
        assert_eq!(features[0].id, "32");
        assert_eq!(
            features[0].values["name"],
            Value::String("main-31".to_owned())
        );

        let (_directory, path) = complete_rtree_fixture(true);
        let store = GeoPackageStore::open(path).unwrap();
        assert!(!store.rtree_hints.contains("roads"));
        assert_eq!(
            store
                .query(
                    &QueryContext::new("gpkg-incomplete-rtree", 1).with_max_scan_features(1),
                    query,
                )
                .await
                .unwrap()
                .try_collect::<Vec<_>>()
                .await,
            Err(StoreError::ScanLimitExceeded)
        );

        let (_directory, path) = complete_rtree_fixture(false);
        let connection = Connection::open(&path).unwrap();
        connection
            .execute(
                "UPDATE rtree_roads_geom
                 SET minx=0, maxx=0, miny=0, maxy=0 WHERE id=32",
                [],
            )
            .unwrap();
        drop(connection);
        assert!(
            !GeoPackageStore::open(path)
                .unwrap()
                .rtree_hints
                .contains("roads")
        );

        let (_directory, path) = complete_rtree_fixture(false);
        let connection = Connection::open(&path).unwrap();
        connection
            .execute("INSERT INTO rtree_roads_geom VALUES (999, 0, 0, 0, 0)", [])
            .unwrap();
        drop(connection);
        assert!(
            !GeoPackageStore::open(path)
                .unwrap()
                .rtree_hints
                .contains("roads")
        );
    }

    #[test]
    fn reading_a_write_ahead_container_in_place_leaves_no_side_files() {
        let (_directory, path) = complete_rtree_fixture(false);
        let connection = Connection::open(&path).unwrap();
        connection
            .pragma_update(None, "journal_mode", "wal")
            .unwrap();
        drop(connection);
        let opened = read_only(&path.canonicalize().unwrap()).unwrap();
        assert!(discover(&opened, true).unwrap().5.contains("roads"));
        assert!(side_files(&path).iter().all(|file| !file.exists()));
    }

    #[test]
    fn a_large_file_keeps_its_rtree_only_when_it_covers_every_geometry() {
        let hinted = |missing: bool, sql: &str| {
            let (_directory, path) = complete_rtree_fixture(missing);
            let connection = Connection::open(&path).unwrap();
            connection.execute_batch(sql).unwrap();
            discover(&connection, true).unwrap().5.contains("roads")
        };
        assert!(hinted(false, ""));
        assert!(!hinted(true, ""));
        assert!(!hinted(
            false,
            "INSERT INTO rtree_roads_geom VALUES (999, 0, 0, 0, 0)"
        ));
    }

    #[tokio::test]
    async fn conjunctive_predicate_bbox_uses_hint_but_disjunction_does_not() {
        use futures_util::TryStreamExt;

        let (_directory, path) = complete_rtree_fixture(false);
        let store = GeoPackageStore::open(path).unwrap();
        let mut query = last_feature_bbox_query();
        let bbox = Predicate::Bbox {
            property: "geom".to_owned(),
            envelope: tastegeo_geometry::Envelope::new(31.0, 31.0, 31.0, 31.0),
            crs: CrsId::Epsg(4326),
        };
        query.bbox = None;
        query.predicate = Some(Predicate::And(vec![
            Predicate::Compare {
                property: "name".to_owned(),
                operator: Comparison::Equal,
                literal: Literal::String("main-31".to_owned()),
            },
            bbox.clone(),
        ]));
        let features = store
            .query(
                &QueryContext::new("gpkg-conjunctive-rtree", 1).with_max_scan_features(1),
                query.clone(),
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(features[0].id, "32");

        query.predicate = Some(Predicate::Or(vec![
            Predicate::Compare {
                property: "name".to_owned(),
                operator: Comparison::Equal,
                literal: Literal::String("no-match".to_owned()),
            },
            bbox,
        ]));
        assert_eq!(
            store
                .query(
                    &QueryContext::new("gpkg-disjunctive-rtree", 1).with_max_scan_features(1),
                    query,
                )
                .await
                .unwrap()
                .try_collect::<Vec<_>>()
                .await,
            Err(StoreError::ScanLimitExceeded)
        );
    }

    #[tokio::test]
    async fn spatial_fallback_scans_past_non_matches_or_fails_at_explicit_budget() {
        use futures_util::TryStreamExt;

        let (_directory, path) = fixture();
        let connection = Connection::open(&path).unwrap();
        let mut geometry = b"GP\x00\x01\xE6\x10\x00\x00".to_vec();
        geometry.extend(
            tastegeo_geometry::to_wkb(
                &tastegeo_geometry::Geometry::Point(Some(tastegeo_geometry::Coordinate::xy(
                    0.0, 0.0,
                ))),
                tastegeo_geometry::WkbOptions::default(),
                GeometryLimits::default(),
            )
            .unwrap(),
        );
        connection
            .execute("UPDATE roads SET geom=?1 WHERE rowid<=30", [&geometry])
            .unwrap();
        drop(connection);
        let store = GeoPackageStore::open(path).unwrap();
        let query = Query {
            type_name: "roads".to_owned(),
            properties: Some(vec!["name".to_owned()]),
            predicate: Some(Predicate::Spatial {
                property: "geom".to_owned(),
                relation: tastegeo_datastore_api::SpatialRelation::Intersects,
                geometry: tastegeo_geometry::Geometry::Point(Some(
                    tastegeo_geometry::Coordinate::xy(1.0, 2.0),
                )),
                crs: CrsId::Epsg(4326),
            }),
            bbox: None,
            sort: vec![],
            offset: 0,
            limit: Some(2),
        };

        let features = store
            .query(
                &QueryContext::new("gpkg-spatial-scan", 2).with_max_scan_features(32),
                query.clone(),
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(features.len(), 2);
        assert_eq!(
            features[0].values["name"],
            Value::String("main-30".to_owned())
        );
        assert_eq!(
            features[1].values["name"],
            Value::String("main-31".to_owned())
        );

        let limited = store
            .query(
                &QueryContext::new("gpkg-spatial-scan-limit", 2).with_max_scan_features(31),
                query,
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await;
        assert_eq!(limited, Err(StoreError::ScanLimitExceeded));
    }

    #[tokio::test]
    #[ignore = "requires GEOPACKAGE_FIXTURE pointing to a readable existing container"]
    async fn integration_reads_existing_geopackage_without_writes() {
        use futures_util::TryStreamExt;
        let path = std::env::var_os("GEOPACKAGE_FIXTURE").expect("fixture must be configured");
        let mut connection =
            read_only(Path::new(&path)).expect("deployment fixture read-only open");
        for (stage, result) in [
            ("container header", validate_container_header(&connection)),
            ("file integrity", validate_file_integrity(&mut connection)),
            ("core tables", validate_core_table_definitions(&connection)),
            ("required SRS", validate_required_srs_records(&connection)),
            ("contents rows", validate_contents_rows(&connection)),
            ("extensions", validate_extensions(&connection)),
            ("attributes", validate_attribute_tables(&connection)),
            ("tiles", validate_tile_metadata(&connection)),
            ("CRS WKT", validate_crs_wkt_extension(&connection)),
            ("RTree", validate_rtree_extensions(&connection)),
            ("schema extension", validate_schema_extension(&connection)),
            (
                "metadata extension",
                validate_metadata_extension(&connection),
            ),
            (
                "feature references",
                validate_feature_metadata_references(&connection),
            ),
        ] {
            assert_eq!(result, Ok(()), "deployment fixture stage: {stage}");
        }
        drop(connection);
        let store = GeoPackageStore::open(path).unwrap();
        let context = QueryContext::new("gpkg-existing", 1);
        let schema = store
            .feature_types(&context)
            .await
            .unwrap()
            .into_iter()
            .next()
            .unwrap();
        let features = store
            .query(
                &context,
                Query {
                    type_name: schema.name,
                    properties: None,
                    predicate: None,
                    bbox: None,
                    sort: vec![],
                    offset: 0,
                    limit: Some(1),
                },
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert!(features.len() <= 1);
    }
}
