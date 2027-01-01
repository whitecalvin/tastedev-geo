#![doc = "`WFS` protocol contracts, streaming feature output, and transactions."]
#![forbid(unsafe_code)]

pub use tastegeo_datastore_api::valid_resource_id;

mod transaction_handles;
pub use transaction_handles::{InsertHandleBatch, TransactionHandles};

use std::fmt::Write as _;
use std::io::{Read as _, Write as _};
use std::pin::Pin;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use futures_util::{Stream, TryStreamExt, stream};
use quick_xml::{
    Reader, Writer,
    events::{BytesStart, Event},
};
use tastegeo_datastore_api::expression::{FUNCTIONS, ValueKind};
use tastegeo_datastore_api::{
    BoundedFeatureStream, Capability, Comparison, DataType, Feature, FeatureType, InsertIdentity,
    JoinPredicate, JoinProperty, JoinQuery, JoinSortBy, JoinSource, JoinStream, JoinedFeature,
    Literal, Query, QueryContext, SchemaTypeHint, SchemaTypeHints, SortBy, SortDirection,
    StoreError, TemporalRelation, TransactionMode, Value, ValueExpression, VectorStore,
};
use tastegeo_filter::{
    ComparisonOperator, Expression, FilterLimits, LiteralValue, TemporalOperator, lower,
    normalize_resource_ids, parse_cql, parse_cql_with_axes, parse_filter_xml,
};
use tastegeo_geometry::{Envelope, GeometryLimits};
pub use tastegeo_ogc_common::ServiceProvider;
use tastegeo_ogc_common::{RequestContext, RequestEncoding, Service, Version};
use thiserror::Error;

mod export;
pub use export::zip_files;
mod formats;
mod geoparquet;
pub use geoparquet::geoparquet_to_geopackage;
#[cfg(test)]
mod selector_conflict_tests;

pub const COMPONENT: &str = "wfs";

const V100: Version = Version {
    major: 1,
    minor: 0,
    patch: 0,
};
const V110: Version = Version {
    major: 1,
    minor: 1,
    patch: 0,
};
const V200: Version = Version {
    major: 2,
    minor: 0,
    patch: 0,
};
const V202: Version = Version {
    major: 2,
    minor: 0,
    patch: 2,
};
const WFS20_SCHEMA_WRAPPER_NAMESPACE: &str = "urn:tastegeo:wfs:describe-feature-type-wrapper";

const fn is_wfs20(version: Version) -> bool {
    version.major == 2 && version.minor == 0 && matches!(version.patch, 0 | 2)
}

/// Distinguishes declared application XSD behavior from generated simple-feature schemas.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SchemaEncodingProfile {
    #[default]
    ExplicitApplicationSchema,
    GeoServerSimpleFeatures,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PublishedFeatureType {
    pub schema_encoding: SchemaEncodingProfile,
    /// Ordered native identity attributes, supplied by the registered backend.
    pub identifier_attributes: Vec<String>,
    pub name: String,
    pub title: String,
    pub abstract_text: Option<String>,
    pub keywords: Vec<String>,
    pub wgs84_bounds: Option<(f64, f64, f64, f64)>,
    pub namespace_uri: String,
    pub schema: FeatureType,
    pub schema_type_hints: SchemaTypeHints,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WfsCatalog {
    pub title: String,
    pub abstract_text: String,
    pub keywords: Vec<String>,
    pub provider: Option<ServiceProvider>,
    pub namespace_imports: Vec<NamespaceImport>,
    pub feature_types: Vec<PublishedFeatureType>,
}

/// Runtime operations that may be truthfully advertised by this service instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent OGC conformance classes are truthfully advertised as orthogonal capabilities"
)]
pub struct WfsOperationProfile {
    pub corrigendum_202: bool,
    pub transactional: bool,
    pub locking: bool,
    pub joins: WfsJoinProfile,
    pub filters: WfsFilterProfile,
    pub manage_stored_queries: bool,
    pub feature_versioning: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WfsJoinProfile {
    pub standard: bool,
    pub spatial: bool,
    pub temporal: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WfsFilterProfile {
    pub spatial: bool,
    pub temporal: bool,
    pub version_navigation: bool,
}

impl Default for WfsOperationProfile {
    fn default() -> Self {
        Self {
            corrigendum_202: false,
            transactional: false,
            locking: false,
            joins: WfsJoinProfile::default(),
            filters: WfsFilterProfile {
                spatial: false,
                temporal: true,
                version_navigation: false,
            },
            manage_stored_queries: false,
            feature_versioning: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamespaceImport {
    pub prefix: String,
    pub namespace_uri: String,
    pub type_names: Vec<String>,
}

impl Default for WfsCatalog {
    fn default() -> Self {
        Self {
            title: "GeoServer-RS WFS".to_owned(),
            abstract_text: String::new(),
            keywords: vec![
                "VECTOR".to_owned(),
                "WFS".to_owned(),
                "GEOSERVER".to_owned(),
            ],
            provider: None,
            namespace_imports: Vec::new(),
            feature_types: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeatureOutputFormat {
    GeoJson,
    Gml,
    Csv,
    /// KML 2.2 placemarks in CRS:84, streamed.
    Kml,
    /// Zipped shapefiles (`SHAPE-ZIP`), built from the whole bounded result.
    ShapeZip,
    /// A `GeoPackage` file, built from the whole bounded result.
    GeoPackage,
    /// An Excel workbook (`excel2007`), built from the whole bounded result.
    Excel,
    /// An R12 DXF drawing (geometries only), built from the whole bounded result.
    Dxf,
    /// A `FlatGeobuf` file without a spatial index, built from the whole bounded result.
    FlatGeobuf,
    /// A `GeoParquet` file, built from the whole bounded result.
    GeoParquet,
}

impl FeatureOutputFormat {
    /// Formats written one feature at a time (the others need the whole result).
    #[must_use]
    pub const fn streams(self) -> bool {
        !matches!(
            self,
            Self::ShapeZip
                | Self::GeoPackage
                | Self::Excel
                | Self::Dxf
                | Self::FlatGeobuf
                | Self::GeoParquet
        )
    }
}

/// `OUTPUTFORMAT` names of the download formats, shared by every WFS version.
fn download_output_format(requested: &str) -> Option<FeatureOutputFormat> {
    Some(match requested {
        // `+` in a query string arrives as a space.
        "application/vnd.google-earth.kml+xml" | "application/vnd.google-earth.kml xml" | "kml" => {
            FeatureOutputFormat::Kml
        }
        "shape-zip" | "shapezip" | "application/zip" => FeatureOutputFormat::ShapeZip,
        "geopackage"
        | "geopkg"
        | "gpkg"
        | "application/geopackage+sqlite3"
        | "application/x-gpkg" => FeatureOutputFormat::GeoPackage,
        "excel2007"
        | "xlsx"
        | "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" => {
            FeatureOutputFormat::Excel
        }
        "dxf" | "application/dxf" => FeatureOutputFormat::Dxf,
        "flatgeobuf" | "fgb" | "application/flatgeobuf" => FeatureOutputFormat::FlatGeobuf,
        "geoparquet" | "parquet" | "application/vnd.apache.parquet" | "application/parquet" => {
            FeatureOutputFormat::GeoParquet
        }
        _ => return None,
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct GmlOutputCrs {
    pub srs_name: String,
    pub axis_order: tastegeo_crs::AxisOrder,
}

#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Debug, PartialEq)]
pub struct GetFeaturePlan {
    pub schema_encoding: SchemaEncodingProfile,
    pub version: Version,
    pub type_name: String,
    pub properties: Option<Vec<String>>,
    pub filter: Option<Expression>,
    pub bbox: Option<(Envelope, tastegeo_crs::CrsId)>,
    /// Optional requested output CRS applied after datastore filtering and paging.
    pub output_crs: Option<tastegeo_crs::CrsId>,
    /// Validated wire CRS profile; keeps short XY identifiers distinct from authority URIs.
    pub gml_crs: Option<GmlOutputCrs>,
    pub sort: Vec<SortBy>,
    pub offset: u64,
    /// Whether the client explicitly supplied `startIndex`; this controls `previous` link
    /// generation while a bounded first page still receives `next` when more results exist.
    pub paging_requested: bool,
    pub limit: Option<u64>,
    pub hits_only: bool,
    /// The WFS 2.0 standard `GetFeatureById` stored query requires a bare GML feature response.
    pub get_feature_by_id: bool,
    pub output_format: FeatureOutputFormat,
    pub csv_separator: char,
    /// Published namespace URI bound by the service adapter after catalog validation.
    pub feature_namespace_uri: Option<String>,
    /// Published schema projected from the catalog rather than the backing relation.
    pub public_schema: Option<FeatureType>,
    /// Externally visible application schema URL used by GML 2 instance validation.
    pub application_schema_url: Option<String>,
    /// WFS 2.0 hits continuation link bound to the externally visible service endpoint.
    pub hits_next_url: Option<String>,
    /// WFS 2.0 previous-page link for a non-zero result offset.
    pub previous_url: Option<String>,
    /// Writes each feature's own bounds (`GeoServer`'s `featureBounding` service setting).
    pub feature_bounding: bool,
}

/// A bounded WFS 2.0 property-value query lowered to the shared feature read path.
#[derive(Clone, Debug, PartialEq)]
pub struct GetPropertyValuePlan {
    pub feature: GetFeaturePlan,
    pub value_reference: String,
    /// Canonical XML prefix for a qualified property reference after catalog binding.
    pub value_prefix: Option<String>,
    /// Selects the synthetic public GML feature identifier instead of a datastore property.
    pub feature_id: bool,
}

/// A bounded ordered set of WFS KVP queries with request-wide paging semantics.
#[derive(Clone, Debug, PartialEq)]
pub struct GetFeatureQuerySetPlan {
    pub queries: Vec<GetFeaturePlan>,
    pub offset: u64,
    pub limit: Option<u64>,
    pub hits_only: bool,
    pub output_format: FeatureOutputFormat,
    pub csv_separator: char,
}

/// WFS 2.0 native join plan producing `wfs:Tuple` members.
#[derive(Clone, Debug, PartialEq)]
pub struct GetFeatureJoinPlan {
    pub version: Version,
    pub query: JoinQuery,
    pub schemas: Vec<FeatureType>,
    pub schema_encodings: Vec<SchemaEncodingProfile>,
    pub namespaces: Vec<(String, String)>,
    pub output_crs: Option<tastegeo_crs::CrsId>,
    pub gml_crs: Option<GmlOutputCrs>,
    pub hits_only: bool,
    pub output_format: FeatureOutputFormat,
    pub csv_separator: char,
    /// See [`GetFeaturePlan::feature_bounding`].
    pub feature_bounding: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeatureResponse {
    pub content_type: &'static str,
    pub body: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeatureVersionRequest {
    pub rid: String,
    pub navigation: FeatureVersionNavigation,
    /// True when the selector came from an explicit `fes:ResourceId` filter.
    ///
    /// A fixed `GetFeatureById` stored query addresses the live feature and must
    /// not resurrect a deleted root identifier from version history. An
    /// explicit resource-id filter is the WFS 2.0 history-selection surface.
    pub resource_id_filter: bool,
}

/// Extracts one bounded WFS 2.0 `ResourceId` version selector from the canonical request context.
///
/// # Errors
/// Returns a stable query error for multiple identifiers, malformed XML, or unsupported selectors.
pub fn feature_version_request(
    context: &RequestContext,
) -> Result<Option<FeatureVersionRequest>, WfsError> {
    if let Some(rid) = parse_get_feature_by_id(context, negotiate_version(context)?)? {
        return Ok(Some(FeatureVersionRequest {
            rid,
            navigation: FeatureVersionNavigation::Exact,
            resource_id_filter: false,
        }));
    }
    let filters = context
        .parameters
        .values("FILTER")
        .iter()
        .chain(context.parameters.values("FILTER_XML").iter())
        .collect::<Vec<_>>();
    if filters.is_empty() {
        return Ok(None);
    }
    if filters.len() != 1 {
        return Err(WfsError::InvalidQuery);
    }
    let root = parse_transaction_xml_tree(
        filters[0].as_bytes(),
        TransactionXmlLimits {
            max_input_bytes: 64 * 1024,
            max_depth: 16,
            max_nodes: 128,
            ..TransactionXmlLimits::default()
        },
    )?;
    let mut resource_ids = Vec::new();
    collect_resource_id_nodes(&root, &mut resource_ids);
    if resource_ids.len() != 1 {
        return Ok(None);
    }
    let node = resource_ids[0];
    if node.attributes.keys().any(|name| {
        !matches!(
            name.as_str(),
            "rid" | "version" | "previousRid" | "startDate" | "endDate"
        )
    }) {
        return Err(WfsError::InvalidQuery);
    }
    let rid = node
        .attributes
        .get("rid")
        .filter(|value| !value.is_empty() && value.len() <= 512)
        .cloned()
        .ok_or(WfsError::InvalidQuery)?;
    let navigation = match node.attributes.get("version").map(String::as_str) {
        None => FeatureVersionNavigation::Exact,
        Some("FIRST") => FeatureVersionNavigation::First,
        Some("LAST") => FeatureVersionNavigation::Last,
        Some("PREVIOUS") => FeatureVersionNavigation::Previous,
        Some("NEXT") => FeatureVersionNavigation::Next,
        Some("ALL") => FeatureVersionNavigation::All,
        Some(value) => {
            let version = value.parse::<u64>().map_err(|_| WfsError::InvalidQuery)?;
            if version == 0 {
                return Err(WfsError::InvalidQuery);
            }
            FeatureVersionNavigation::Number(version)
        }
    };
    Ok(Some(FeatureVersionRequest {
        rid,
        navigation,
        resource_id_filter: true,
    }))
}

fn collect_resource_id_nodes<'a>(
    node: &'a TransactionXmlNode,
    output: &mut Vec<&'a TransactionXmlNode>,
) {
    if node.name == "ResourceId" {
        output.push(node);
    }
    for child in &node.children {
        collect_resource_id_nodes(child, output);
    }
}

pub type FeatureByteStream =
    Pin<Box<dyn Stream<Item = Result<Vec<u8>, WfsError>> + Send + 'static>>;

pub struct StreamingFeatureResponse {
    pub content_type: &'static str,
    pub body: FeatureByteStream,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TransactionOperation {
    Insert {
        type_name: String,
        features: Vec<Feature>,
        identity: InsertIdentity,
    },
    Update {
        query: Query,
        values: std::collections::BTreeMap<String, Value>,
    },
    Delete {
        query: Query,
    },
    Replace {
        query: Query,
        type_name: String,
        feature: Feature,
        gml_identifier: Option<String>,
    },
}

const HISTORY_GML_IDENTIFIER: &str = "__tastegeo_gml_identifier";

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FeatureVersionState {
    Valid,
    Superseded,
    Retired,
}

impl FeatureVersionState {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Valid => "valid",
            Self::Superseded => "superseded",
            Self::Retired => "retired",
        }
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FeatureVersionRecord {
    pub type_name: String,
    pub rid: String,
    pub previous_rid: Option<String>,
    pub physical_id: String,
    pub version: u64,
    pub state: FeatureVersionState,
    pub feature: Feature,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeatureVersionNavigation {
    Exact,
    Number(u64),
    First,
    Last,
    Previous,
    Next,
    All,
}

#[derive(Clone, Default)]
struct FeatureVersionHistory {
    chains: std::collections::BTreeMap<(String, String), Vec<FeatureVersionRecord>>,
    rid_index: std::collections::BTreeMap<(String, String), (String, usize)>,
    physical_index: std::collections::BTreeMap<(String, String), String>,
}

/// Bounded, process-local WFS feature history. It stores complete immutable feature snapshots;
/// callers must only publish versioning conformance while this manager is attached.
pub struct FeatureVersionManager {
    history: std::sync::Mutex<FeatureVersionHistory>,
    max_features: usize,
    max_versions_per_feature: usize,
    persistence: Option<FeatureVersionPersistence>,
}

struct FeatureVersionPersistence {
    path: std::path::PathBuf,
    max_bytes: usize,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct PersistedFeatureVersionHistory {
    schema_version: u32,
    chains: Vec<PersistedFeatureVersionChain>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct PersistedFeatureVersionChain {
    type_name: String,
    root_physical_id: String,
    records: Vec<FeatureVersionRecord>,
}

impl FeatureVersionManager {
    #[must_use]
    pub fn new(max_features: usize, max_versions_per_feature: usize) -> Self {
        Self {
            history: std::sync::Mutex::new(FeatureVersionHistory::default()),
            max_features: max_features.max(1),
            max_versions_per_feature: max_versions_per_feature.max(2),
            persistence: None,
        }
    }

    /// Opens or creates one bounded restart-durable feature-history document.
    ///
    /// # Errors
    /// Returns a stable error for an unsafe path, oversized or malformed state, invalid chains, or
    /// an unavailable parent directory.
    pub fn open_file(
        path: std::path::PathBuf,
        max_features: usize,
        max_versions_per_feature: usize,
        max_bytes: usize,
    ) -> Result<Self, WfsError> {
        if !path.is_absolute()
            || max_bytes == 0
            || path.parent().is_none_or(|parent| !parent.is_dir())
            || !safe_feature_history_target(&path)?
        {
            return Err(WfsError::InvalidQuery);
        }
        let max_features = max_features.max(1);
        let max_versions_per_feature = max_versions_per_feature.max(2);
        let persistence = FeatureVersionPersistence { path, max_bytes };
        let history =
            load_feature_version_history(&persistence, max_features, max_versions_per_feature)?;
        Ok(Self {
            history: std::sync::Mutex::new(history),
            max_features,
            max_versions_per_feature,
            persistence: Some(persistence),
        })
    }

    #[must_use]
    pub fn resolve(
        &self,
        type_name: &str,
        rid: &str,
        navigation: FeatureVersionNavigation,
    ) -> Vec<FeatureVersionRecord> {
        let history = self
            .history
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some((physical_id, index)) = history
            .rid_index
            .get(&(type_name.to_owned(), rid.to_owned()))
        else {
            return Vec::new();
        };
        let Some(chain) = history
            .chains
            .get(&(type_name.to_owned(), physical_id.clone()))
        else {
            return Vec::new();
        };
        match navigation {
            FeatureVersionNavigation::Exact => chain.get(*index).cloned().into_iter().collect(),
            FeatureVersionNavigation::Number(version) => chain
                .iter()
                .find(|record| record.version == version)
                .cloned()
                .into_iter()
                .collect(),
            FeatureVersionNavigation::First => chain.first().cloned().into_iter().collect(),
            FeatureVersionNavigation::Last => chain.last().cloned().into_iter().collect(),
            FeatureVersionNavigation::Previous => index
                .checked_sub(1)
                .and_then(|value| chain.get(value))
                .cloned()
                .into_iter()
                .collect(),
            FeatureVersionNavigation::Next => chain
                .get(index.saturating_add(1))
                .cloned()
                .into_iter()
                .collect(),
            FeatureVersionNavigation::All => chain.clone(),
        }
    }

    /// Returns whether `rid` names an immutable revision rather than the mutable root identity.
    /// Exact root lookups must continue to the live datastore so retired features cannot be
    /// resurrected by the history layer.
    #[must_use]
    pub fn contains_immutable_rid(&self, type_name: &str, rid: &str) -> bool {
        let history = self
            .history
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        history
            .rid_index
            .get(&(type_name.to_owned(), rid.to_owned()))
            .is_some_and(|(_, index)| *index > 0)
    }

    fn retired_snapshot_for_explicit_mutation(&self, query: &Query) -> Option<Feature> {
        let tastegeo_datastore_api::Predicate::ResourceId(id) = query.predicate.as_ref()? else {
            return None;
        };
        let public = public_feature_id(&query.type_name, id);
        let record = self
            .resolve(&query.type_name, &public, FeatureVersionNavigation::Last)
            .pop()?;
        if record.state != FeatureVersionState::Retired {
            return None;
        }
        let mut feature = record.feature;
        feature.id = record.physical_id;
        Some(feature)
    }

    fn apply(&self, mutations: Vec<PendingVersionMutation>) -> Result<(), WfsError> {
        let mut history = self
            .history
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut staged = history.clone();
        for mutation in mutations {
            apply_version_mutation(
                &mut staged,
                mutation,
                self.max_features,
                self.max_versions_per_feature,
            )?;
        }
        if let Some(persistence) = &self.persistence {
            persist_feature_version_history(persistence, &staged)?;
        }
        *history = staged;
        Ok(())
    }
}

fn safe_feature_history_target(path: &std::path::Path) -> Result<bool, WfsError> {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) => Ok(metadata.is_file() && !metadata.file_type().is_symlink()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(true),
        Err(_) => Err(WfsError::InvalidQuery),
    }
}

fn load_feature_version_history(
    persistence: &FeatureVersionPersistence,
    max_features: usize,
    max_versions_per_feature: usize,
) -> Result<FeatureVersionHistory, WfsError> {
    let mut file = match std::fs::File::open(&persistence.path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(FeatureVersionHistory::default());
        }
        Err(_) => return Err(WfsError::InvalidQuery),
    };
    let limit = u64::try_from(persistence.max_bytes).map_err(|_| WfsError::OutputLimit)?;
    let mut bytes = Vec::new();
    std::io::Read::by_ref(&mut file)
        .take(limit.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|_| WfsError::InvalidQuery)?;
    if bytes.is_empty() || bytes.len() > persistence.max_bytes {
        return Err(WfsError::OutputLimit);
    }
    let persisted = serde_json::from_slice::<PersistedFeatureVersionHistory>(&bytes)
        .map_err(|_| WfsError::InvalidQuery)?;
    restore_feature_version_history(persisted, max_features, max_versions_per_feature)
}

fn restore_feature_version_history(
    persisted: PersistedFeatureVersionHistory,
    max_features: usize,
    max_versions_per_feature: usize,
) -> Result<FeatureVersionHistory, WfsError> {
    if persisted.schema_version != 1
        || persisted.chains.len() > max_features
        || persisted.chains.iter().any(|chain| {
            chain.type_name.is_empty()
                || chain.type_name.len() > 256
                || chain.root_physical_id.is_empty()
                || chain.root_physical_id.len() > 512
                || chain.records.is_empty()
                || chain.records.len() > max_versions_per_feature
        })
    {
        return Err(WfsError::InvalidQuery);
    }
    let mut history = FeatureVersionHistory::default();
    for persisted_chain in persisted.chains {
        let key = (
            persisted_chain.type_name.clone(),
            persisted_chain.root_physical_id.clone(),
        );
        if history.chains.contains_key(&key) {
            return Err(WfsError::InvalidQuery);
        }
        for (index, record) in persisted_chain.records.iter().enumerate() {
            let version = u64::try_from(index)
                .map_err(|_| WfsError::InvalidQuery)?
                .saturating_add(1);
            let expected_previous = index
                .checked_sub(1)
                .and_then(|previous| persisted_chain.records.get(previous))
                .map(|previous| previous.rid.as_str());
            if record.type_name != persisted_chain.type_name
                || record.version != version
                || record.rid.is_empty()
                || record.rid.len() > 512
                || record.physical_id.is_empty()
                || record.physical_id.len() > 512
                || record.feature.id != record.rid
                || record.previous_rid.as_deref() != expected_previous
                || history
                    .rid_index
                    .insert(
                        (record.type_name.clone(), record.rid.clone()),
                        (persisted_chain.root_physical_id.clone(), index),
                    )
                    .is_some()
            {
                return Err(WfsError::InvalidQuery);
            }
            let physical_key = (record.type_name.clone(), record.physical_id.clone());
            if history
                .physical_index
                .insert(physical_key, persisted_chain.root_physical_id.clone())
                .is_some_and(|existing| existing != persisted_chain.root_physical_id)
            {
                return Err(WfsError::InvalidQuery);
            }
        }
        history.chains.insert(key, persisted_chain.records);
    }
    Ok(history)
}

fn persist_feature_version_history(
    persistence: &FeatureVersionPersistence,
    history: &FeatureVersionHistory,
) -> Result<(), WfsError> {
    let document = PersistedFeatureVersionHistory {
        schema_version: 1,
        chains: history
            .chains
            .iter()
            .map(
                |((type_name, root_physical_id), records)| PersistedFeatureVersionChain {
                    type_name: type_name.clone(),
                    root_physical_id: root_physical_id.clone(),
                    records: records.clone(),
                },
            )
            .collect(),
    };
    let bytes = serde_json::to_vec_pretty(&document).map_err(|_| WfsError::InvalidQuery)?;
    if bytes.len() > persistence.max_bytes {
        return Err(WfsError::OutputLimit);
    }
    let parent = persistence.path.parent().ok_or(WfsError::InvalidQuery)?;
    let mut temporary =
        tempfile::NamedTempFile::new_in(parent).map_err(|_| WfsError::InvalidQuery)?;
    temporary
        .write_all(&bytes)
        .and_then(|()| temporary.flush())
        .and_then(|()| temporary.as_file().sync_all())
        .map_err(|_| WfsError::InvalidQuery)?;
    temporary
        .persist(&persistence.path)
        .map_err(|_| WfsError::InvalidQuery)?;
    sync_feature_version_directory(parent)
}

#[cfg(unix)]
fn sync_feature_version_directory(path: &std::path::Path) -> Result<(), WfsError> {
    std::fs::File::open(path)
        .and_then(|directory| directory.sync_all())
        .map_err(|_| WfsError::InvalidQuery)
}

#[cfg(not(unix))]
#[allow(clippy::unnecessary_wraps)]
fn sync_feature_version_directory(_path: &std::path::Path) -> Result<(), WfsError> {
    Ok(())
}

#[allow(
    clippy::too_many_lines,
    reason = "the bounded state transition is kept together so history invariants are auditable"
)]
fn apply_version_mutation(
    history: &mut FeatureVersionHistory,
    mutation: PendingVersionMutation,
    max_features: usize,
    max_versions_per_feature: usize,
) -> Result<(), WfsError> {
    let (type_name, before, after, terminal) = match mutation {
        PendingVersionMutation::Insert { type_name, feature } => {
            (type_name, None, Some(feature), None)
        }
        PendingVersionMutation::Update {
            type_name,
            before,
            after,
        }
        | PendingVersionMutation::Replace {
            type_name,
            before,
            after,
        } => (
            type_name,
            Some(before),
            Some(after),
            Some(FeatureVersionState::Superseded),
        ),
        PendingVersionMutation::Delete { type_name, before } => (
            type_name,
            Some(before),
            None,
            Some(FeatureVersionState::Retired),
        ),
    };
    let physical = before
        .as_ref()
        .map(|feature| feature.id.clone())
        .or_else(|| after.as_ref().map(|feature| feature.id.clone()))
        .ok_or(WfsError::InvalidQuery)?;
    let root = history
        .physical_index
        .get(&(type_name.clone(), physical.clone()))
        .cloned()
        .unwrap_or_else(|| physical.clone());
    if !history
        .chains
        .contains_key(&(type_name.clone(), root.clone()))
        && history.chains.len() >= max_features
    {
        return Err(WfsError::OutputLimit);
    }
    let had_chain = history
        .chains
        .get(&(type_name.clone(), root.clone()))
        .is_some_and(|chain| !chain.is_empty());
    let chain = history
        .chains
        .entry((type_name.clone(), root.clone()))
        .or_default();
    if chain.is_empty() {
        let seed = before
            .as_ref()
            .or(after.as_ref())
            .ok_or(WfsError::InvalidQuery)?;
        let rid = public_feature_id(&type_name, &seed.id);
        let mut feature = seed.clone();
        feature.id.clone_from(&rid);
        chain.push(FeatureVersionRecord {
            type_name: type_name.clone(),
            rid: rid.clone(),
            previous_rid: None,
            physical_id: seed.id.clone(),
            version: 1,
            state: terminal.unwrap_or(FeatureVersionState::Valid),
            feature,
        });
        history
            .rid_index
            .insert((type_name.clone(), rid), (root.clone(), 0));
    } else if let Some(state) = terminal
        && let Some(last) = chain.last_mut()
    {
        last.state = state;
    }
    if let Some(after) = after {
        if before.is_some() || had_chain {
            if chain.len() >= max_versions_per_feature {
                return Err(WfsError::OutputLimit);
            }
            let previous_rid = chain.last().map(|record| record.rid.clone());
            let version = u64::try_from(chain.len())
                .unwrap_or(u64::MAX)
                .saturating_add(1);
            let base = public_feature_id(&type_name, &root);
            let rid = format!("{base}-v{version}");
            let mut feature = after.clone();
            feature.id.clone_from(&rid);
            chain.push(FeatureVersionRecord {
                type_name: type_name.clone(),
                rid: rid.clone(),
                previous_rid,
                physical_id: after.id.clone(),
                version,
                state: FeatureVersionState::Valid,
                feature,
            });
            history.rid_index.insert(
                (type_name.clone(), rid),
                (root.clone(), chain.len().saturating_sub(1)),
            );
        }
        history
            .physical_index
            .insert((type_name.clone(), after.id), root.clone());
    }
    history.physical_index.insert((type_name, physical), root);
    Ok(())
}

fn append_version_results(
    versions: &FeatureVersionManager,
    plan: &TransactionPlan,
    inserted_targets: &[(String, Vec<String>)],
    summary: &mut TransactionSummary,
) {
    for (type_name, identifiers) in inserted_targets {
        for id in identifiers {
            let public = public_feature_id(type_name, id);
            if let Some(record) = versions
                .resolve(type_name, &public, FeatureVersionNavigation::Last)
                .pop()
            {
                summary.inserted_versions.push(version_result(&record));
            }
        }
    }
    for operation in &plan.operations {
        match operation {
            TransactionOperation::Update { query, .. } => {
                append_latest_for_query(versions, query, &mut summary.updated_versions);
            }
            TransactionOperation::Replace { query, .. } => {
                append_latest_for_query(versions, query, &mut summary.replaced_versions);
            }
            TransactionOperation::Insert { .. } | TransactionOperation::Delete { .. } => {}
        }
    }
}

fn append_latest_for_query(
    versions: &FeatureVersionManager,
    query: &Query,
    results: &mut Vec<TransactionVersionResult>,
) {
    let Some(tastegeo_datastore_api::Predicate::ResourceId(id)) = query.predicate.as_ref() else {
        return;
    };
    let public = public_feature_id(&query.type_name, id);
    if let Some(record) = versions
        .resolve(&query.type_name, &public, FeatureVersionNavigation::Last)
        .pop()
    {
        results.push(version_result(&record));
    }
}

fn version_result(record: &FeatureVersionRecord) -> TransactionVersionResult {
    TransactionVersionResult {
        rid: record.rid.clone(),
        previous_rid: record.previous_rid.clone(),
        version: record.version,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TransactionPlan {
    pub version: Version,
    pub operations: Vec<TransactionOperation>,
    pub lock_id: Option<String>,
    pub release_action: LockAction,
    pub handles: TransactionHandles,
    /// Network adapters bind their response budget before execution.
    pub response_limit: Option<usize>,
}

impl TransactionPlan {
    /// Binds the output budget checked before committing data and its result.
    #[must_use]
    pub fn with_response_limit(mut self, limit: usize) -> Self {
        self.response_limit = Some(limit);
        self
    }

    /// Canonical authorized data targets, excluding token-only release operations.
    #[must_use]
    pub fn target_types(&self) -> Vec<String> {
        self.operations
            .iter()
            .map(|operation| match operation {
                TransactionOperation::Insert { type_name, .. }
                | TransactionOperation::Replace { type_name, .. } => type_name.clone(),
                TransactionOperation::Update { query, .. }
                | TransactionOperation::Delete { query } => query.type_name.clone(),
            })
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LockFeaturePlan {
    pub version: Version,
    pub queries: Vec<Query>,
    pub lock_id: Option<String>,
    pub duration: Duration,
    pub action: LockAction,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GetFeatureWithLockPlan {
    pub queries: Vec<GetFeatureWithLockQuery>,
    pub offset: u64,
    pub limit: u64,
    pub duration: Duration,
    pub action: LockAction,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GetFeatureWithLockQuery {
    pub feature: GetFeaturePlan,
    pub query: Query,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LockAction {
    All,
    Some,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LockFeatureResult {
    pub lock_id: String,
    pub resource_ids: Vec<String>,
    pub not_locked_resource_ids: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransactionXmlLimits {
    pub max_input_bytes: usize,
    pub max_depth: usize,
    pub max_nodes: usize,
    pub max_operations: usize,
    pub max_features_per_insert: usize,
    pub max_value_bytes: usize,
}

impl Default for TransactionXmlLimits {
    fn default() -> Self {
        Self {
            max_input_bytes: 1024 * 1024,
            max_depth: 32,
            max_nodes: 4096,
            max_operations: 256,
            max_features_per_insert: 1000,
            max_value_bytes: 64 * 1024,
        }
    }
}

#[derive(Debug)]
struct TransactionXmlNode {
    name: String,
    raw_name: String,
    /// The `xmlns="…"` of the element itself.
    own_default_namespace: Option<String>,
    attributes: std::collections::BTreeMap<String, String>,
    has_unqualified_fid: bool,
    text: String,
    children: Vec<Self>,
}

/// Parses the bounded WFS 2.0 Insert/Update/Delete XML profile into one atomic plan.
///
/// # Errors
/// Returns a stable query error for unsafe XML, unsupported attributes/elements, ambiguous public
/// types, invalid filters, schema/type mismatches, missing required values, or resource limits.
pub fn parse_transaction_xml(
    input: &[u8],
    catalog: &WfsCatalog,
    limits: TransactionXmlLimits,
) -> Result<TransactionPlan, WfsError> {
    parse_transaction_xml_with_context(input, catalog, None, limits)
}

/// Parses a transaction while resolving operation type `QNames` from trusted XML metadata.
///
/// # Errors
/// Returns a stable error for unsafe XML, spoofed namespaces, unsupported operations, ambiguous
/// public types, invalid filters or values, schema mismatches, and resource limits.
pub fn parse_transaction_xml_with_context(
    input: &[u8],
    catalog: &WfsCatalog,
    context: Option<&RequestContext>,
    limits: TransactionXmlLimits,
) -> Result<TransactionPlan, WfsError> {
    catalog.validate()?;
    let mut root = parse_transaction_xml_tree(input, limits)?;
    let legacy_version = lock_feature_version(&root)?;
    legacy_write::normalize_transaction(&mut root, legacy_version)?;
    if root.name != "Transaction" {
        return Err(WfsError::InvalidOperation);
    }
    let service = root.attributes.get("service").map_or("WFS", String::as_str);
    if !service.eq_ignore_ascii_case("WFS")
        || root.attributes.keys().any(|name| {
            !matches!(
                name.as_str(),
                "service" | "version" | "handle" | "releaseAction" | "lockId"
            )
        })
    {
        return Err(WfsError::InvalidQuery);
    }
    let release_action = match root.attributes.get("releaseAction").map(String::as_str) {
        None | Some("ALL") => LockAction::All,
        Some("SOME") => LockAction::Some,
        Some(_) => return Err(WfsError::InvalidQuery),
    };
    let lock_id = root.attributes.get("lockId").cloned();
    if lock_id
        .as_deref()
        .is_some_and(|value| value.is_empty() || value.len() > 512 || !safe_lock_component(value))
    {
        return Err(WfsError::InvalidParameter("LOCKID"));
    }
    let version = root
        .attributes
        .get("version")
        .map(|value| {
            value
                .parse::<Version>()
                .map_err(|_| WfsError::UnsupportedVersion)
        })
        .transpose()?
        .unwrap_or(V200);
    if !legacy_write::supported(version)
        || root.children.len() > limits.max_operations
        || (root.children.is_empty() && lock_id.is_none())
    {
        return Err(WfsError::InvalidQuery);
    }
    let mut operations = Vec::with_capacity(root.children.len());
    let mut generated_id = 0_u64;
    for operation in &root.children {
        let parsed = match operation.name.as_str() {
            "Insert" => parse_transaction_insert(
                operation,
                catalog,
                context,
                limits,
                version,
                &mut generated_id,
            )?,
            "Update" => vec![parse_transaction_update(
                operation, catalog, context, limits, version,
            )?],
            "Delete" => vec![parse_transaction_delete(
                operation, catalog, context, limits,
            )?],
            "Replace" => vec![parse_transaction_replace(
                operation, catalog, context, limits, version,
            )?],
            _ => return Err(WfsError::InvalidQuery),
        };
        if parsed.is_empty()
            || operations
                .len()
                .checked_add(parsed.len())
                .is_none_or(|count| count > limits.max_operations)
        {
            return Err(WfsError::InvalidQuery);
        }
        operations.extend(parsed);
    }
    let handles = TransactionHandles::from_xml(&root, version, limits)?;
    Ok(TransactionPlan {
        version,
        operations,
        lock_id,
        release_action,
        handles,
        response_limit: None,
    })
}

/// Parses the bounded WFS 2.0 `LockFeature` query profile.
///
/// # Errors
/// Returns a stable error for unsafe XML, unsupported semantics, catalog/schema
/// mismatch, invalid filters, or an expiry outside the bounded positive range.
pub fn parse_lock_feature_xml(
    input: &[u8],
    catalog: &WfsCatalog,
    limits: TransactionXmlLimits,
) -> Result<LockFeaturePlan, WfsError> {
    parse_lock_feature_xml_with_context(input, catalog, None, limits)
}

/// Parses `LockFeature` while resolving query `QNames` from trusted XML transport metadata.
///
/// # Errors
/// Returns a stable error for unsafe XML, spoofed namespace bindings, unsupported semantics,
/// catalog/schema mismatch, invalid filters, or an invalid expiry.
pub fn parse_lock_feature_xml_with_context(
    input: &[u8],
    catalog: &WfsCatalog,
    context: Option<&RequestContext>,
    limits: TransactionXmlLimits,
) -> Result<LockFeaturePlan, WfsError> {
    catalog.validate()?;
    let mut root = parse_transaction_xml_tree(input, limits)?;
    let legacy_version = lock_feature_version(&root)?;
    legacy_write::normalize_lock(&mut root, legacy_version)?;
    if root.name != "LockFeature" {
        return Err(WfsError::InvalidOperation);
    }
    if root.attributes.keys().any(|name| {
        !matches!(
            name.as_str(),
            "service" | "version" | "handle" | "expiry" | "lockAction" | "lockId"
        )
    }) || root
        .attributes
        .get("service")
        .is_some_and(|value| !value.eq_ignore_ascii_case("WFS"))
        || !root.text.is_empty()
    {
        return Err(WfsError::InvalidQuery);
    }
    let version = lock_feature_version(&root)?;
    if let Some(lock_id) = root.attributes.get("lockId") {
        if lock_id.is_empty()
            || lock_id.len() > 512
            || !safe_lock_component(lock_id)
            || root.attributes.contains_key("lockAction")
        {
            return Err(WfsError::InvalidParameter("LOCKID"));
        }
        if !root.children.is_empty() {
            return Err(if version == V202 {
                WfsError::OperationParsingFailed
            } else {
                WfsError::InvalidParameter("LOCKID")
            });
        }
        return Ok(LockFeaturePlan {
            version,
            queries: Vec::new(),
            lock_id: Some(lock_id.clone()),
            duration: Duration::ZERO,
            action: LockAction::All,
        });
    }
    if root.children.is_empty() || root.children.len() > limits.max_operations {
        return Err(WfsError::InvalidQuery);
    }
    let duration =
        legacy_write::duration(root.attributes.get("expiry").map(String::as_str), version)?;
    let action = lock_action(&root)?;
    let queries = root
        .children
        .iter()
        .map(|query_node| parse_lock_query(query_node, catalog, context, limits))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(LockFeaturePlan {
        version,
        queries,
        lock_id: None,
        duration,
        action,
    })
}

/// Plans the WFS 2.0 KVP encoding of `LockFeature` through the same bounded
/// query contract used by `GetFeatureWithLock`.
///
/// # Errors
/// Returns a stable parameter, catalog, filter, or resource-limit error for
/// unsupported KVP shapes.
pub fn plan_lock_feature(
    context: &RequestContext,
    catalog: &WfsCatalog,
    max_count: u64,
) -> Result<LockFeaturePlan, WfsError> {
    require_operation(context, "LockFeature")?;
    validate_feature_selectors(context)?;
    let mut compatible = context.clone();
    "GetFeatureWithLock".clone_into(&mut compatible.operation);
    let plan = plan_get_feature_with_lock(&compatible, catalog, max_count)?;
    Ok(LockFeaturePlan {
        queries: plan.queries.into_iter().map(|query| query.query).collect(),
        lock_id: None,
        duration: plan.duration,
        action: plan.action,
        version: negotiate_version(context)?,
    })
}

/// Parses the bounded WFS 2.0 `GetFeatureWithLock` XML POST profile.
///
/// The implemented XML profile permits bounded multi-query paging, projection and sorting, GML
/// 3.2 output, and `lockAction=ALL|SOME`. The reference rejects stored queries for this operation,
/// so they are rejected before datastore or lease processing. Joins and non-GML lock-token
/// encodings are also outside this profile.
///
/// # Errors
/// Returns a stable error for unsafe XML, unsupported parameters, invalid
/// filters, unknown types, or an expiry outside the positive bounded range.
pub fn parse_get_feature_with_lock_xml(
    input: &[u8],
    catalog: &WfsCatalog,
    limits: TransactionXmlLimits,
    max_count: u64,
) -> Result<GetFeatureWithLockPlan, WfsError> {
    parse_get_feature_with_lock_xml_with_context(input, catalog, None, limits, max_count)
}

/// Parses `GetFeatureWithLock` XML while binding type `QName` values through the trusted request
/// envelope captured before authorization.
///
/// # Errors
/// Returns the same bounded validation errors as [`parse_get_feature_with_lock_xml`] and rejects
/// namespace-spoofed or ambiguous type identities.
pub fn parse_get_feature_with_lock_xml_with_context(
    input: &[u8],
    catalog: &WfsCatalog,
    context: Option<&RequestContext>,
    limits: TransactionXmlLimits,
    max_count: u64,
) -> Result<GetFeatureWithLockPlan, WfsError> {
    catalog.validate()?;
    if max_count == 0 {
        return Err(WfsError::ResourceLimit);
    }
    let mut root = parse_transaction_xml_tree(input, limits)?;
    let legacy_version = lock_feature_version(&root)?;
    legacy_write::normalize_lock(&mut root, legacy_version)?;
    if root.name != "GetFeatureWithLock" {
        return Err(WfsError::InvalidOperation);
    }
    if root.attributes.keys().any(|name| {
        !matches!(
            name.as_str(),
            "service"
                | "version"
                | "handle"
                | "expiry"
                | "lockAction"
                | "outputFormat"
                | "count"
                | "startIndex"
                | "resolve"
                | "resolveDepth"
                | "resolveTimeout"
                | "resultType"
        )
    }) || root
        .attributes
        .get("service")
        .is_some_and(|value| !value.eq_ignore_ascii_case("WFS"))
        || !root.text.is_empty()
        || root.children.is_empty()
        || root.children.len() > limits.max_operations
    {
        return Err(WfsError::InvalidQuery);
    }
    let version = lock_feature_version(&root)?;
    let action = lock_action(&root)?;
    if root
        .attributes
        .get("resultType")
        .is_some_and(|value| !value.eq_ignore_ascii_case("results"))
    {
        return Err(WfsError::InvalidParameter("RESULTTYPE"));
    }
    legacy_write::validate_locked_format(
        root.attributes.get("outputFormat").map(String::as_str),
        version,
    )?;
    if root.attributes.get("resolve").is_some_and(|value| {
        !value.eq_ignore_ascii_case("none") && !value.eq_ignore_ascii_case("local")
    }) {
        return Err(WfsError::InvalidParameter("RESOLVE"));
    }
    for parameter in ["resolveDepth", "resolveTimeout"] {
        if root.attributes.contains_key(parameter) {
            return Err(WfsError::InvalidParameter(match parameter {
                "resolveDepth" => "RESOLVEDEPTH",
                _ => "RESOLVETIMEOUT",
            }));
        }
    }
    let duration =
        legacy_write::duration(root.attributes.get("expiry").map(String::as_str), version)?;
    let requested_count = root
        .attributes
        .get("count")
        .map(|value| {
            value
                .parse::<u64>()
                .map_err(|_| WfsError::InvalidParameter("COUNT"))
        })
        .transpose()?
        .unwrap_or(max_count)
        .min(max_count);
    if requested_count == 0 {
        return Err(WfsError::InvalidParameter("COUNT"));
    }
    let start_index = root
        .attributes
        .get("startIndex")
        .map(|value| {
            value
                .parse::<u64>()
                .map_err(|_| WfsError::InvalidParameter("STARTINDEX"))
        })
        .transpose()?
        .unwrap_or(0);
    let queries = get_feature_with_lock_queries(&root, catalog, context, limits, version)?;
    Ok(GetFeatureWithLockPlan {
        queries,
        offset: start_index,
        limit: requested_count,
        duration,
        action,
    })
}

/// Plans the bounded WFS 2.0 `GetFeatureWithLock` KVP query-set profile.
///
/// The response remains GML 3.2 so the acquired lock identifier has a
/// standards-defined transport. Nested one-type query groups use the same `GeoServer` alignment
/// contract as `GetFeature`. Flat-feature `resolve=none|local` is accepted; stored queries, joins,
/// depth/timeout resolve parameters, and non-GML lock-token encodings are rejected.
///
/// # Errors
/// Returns a stable error for unsupported versions or encodings, missing or
/// repeated lock parameters, unknown types, invalid filters, or unsafe query
/// shapes.
pub fn plan_get_feature_with_lock(
    context: &RequestContext,
    catalog: &WfsCatalog,
    max_count: u64,
) -> Result<GetFeatureWithLockPlan, WfsError> {
    require_operation(context, "GetFeatureWithLock")?;
    validate_feature_selectors(context)?;
    catalog.validate()?;
    let wire_version = legacy_write::request_version(context)?;
    if wire_version.major == 1 {
        legacy_write::validate_locked_format(scalar(context, "OUTPUTFORMAT")?, wire_version)?;
    }

    if max_count == 0 {
        return Err(WfsError::ResourceLimit);
    }
    if !context.parameters.values("STOREDQUERY_ID").is_empty() {
        return Err(WfsError::InvalidParameter("STOREDQUERY_ID"));
    }
    if scalar(context, "RESOLVE")?.is_some_and(|value| {
        !value.eq_ignore_ascii_case("none") && !value.eq_ignore_ascii_case("local")
    }) {
        return Err(WfsError::InvalidParameter("RESOLVE"));
    }
    let mut get_feature_context = context.clone();
    "GetFeature".clone_into(&mut get_feature_context.operation);
    let query_set = plan_get_feature_query_set(&get_feature_context, max_count)?;
    if query_set.hits_only
        || query_set.output_format != FeatureOutputFormat::Gml
        || query_set
            .queries
            .iter()
            .any(|feature| !legacy_write::supported(feature.version))
    {
        return Err(WfsError::InvalidParameter("OUTPUTFORMAT"));
    }
    let duration = legacy_write::duration(scalar(context, "EXPIRY")?, wire_version)?;
    let action = match scalar(context, "LOCKACTION")?.unwrap_or("ALL") {
        value if value.eq_ignore_ascii_case("ALL") => LockAction::All,
        value if value.eq_ignore_ascii_case("SOME") => LockAction::Some,
        _ => return Err(WfsError::InvalidParameter("LOCKACTION")),
    };
    let limit = query_set.limit.unwrap_or(max_count).min(max_count);
    if limit == 0 {
        return Err(WfsError::InvalidParameter("COUNT"));
    }
    let offset = query_set.offset;
    let queries = query_set
        .queries
        .into_iter()
        .map(|feature| get_feature_with_lock_kvp_query(context, catalog, feature))
        .collect::<Result<Vec<_>, _>>()?;
    if queries.is_empty() {
        return Err(WfsError::InvalidParameter("TYPENAMES"));
    }
    Ok(GetFeatureWithLockPlan {
        queries,
        offset,
        limit,
        duration,
        action,
    })
}

fn get_feature_with_lock_kvp_query(
    context: &RequestContext,
    catalog: &WfsCatalog,
    mut feature: GetFeaturePlan,
) -> Result<GetFeatureWithLockQuery, WfsError> {
    let published = resolve_context_published_type(context, catalog, &feature.type_name)?;
    feature.type_name.clone_from(&published.name);
    feature.feature_namespace_uri = Some(published.namespace_uri.clone());
    feature.public_schema = Some(published.schema.clone());
    let normalized_filter = feature
        .filter
        .as_ref()
        .map(|filter| normalize_resource_ids(filter, &published.name));
    let predicate = normalized_filter
        .as_ref()
        .map(|filter| lower(filter, &published.schema).map_err(|_| WfsError::InvalidQuery))
        .transpose()?;
    let query = Query {
        type_name: published.name.clone(),
        properties: feature.properties.clone(),
        predicate,
        bbox: feature.bbox,
        sort: feature.sort.clone(),
        offset: 0,
        limit: None,
    };
    let mut public_schema = published.schema.clone();
    public_schema.name.clone_from(&published.name);
    query
        .validate(&public_schema)
        .map_err(|_| WfsError::InvalidQuery)?;
    Ok(GetFeatureWithLockQuery { feature, query })
}

fn get_feature_with_lock_queries(
    root: &TransactionXmlNode,
    catalog: &WfsCatalog,
    context: Option<&RequestContext>,
    limits: TransactionXmlLimits,
    version: Version,
) -> Result<Vec<GetFeatureWithLockQuery>, WfsError> {
    if root.children.iter().any(|node| node.name == "StoredQuery") {
        return Err(WfsError::InvalidParameter("STOREDQUERY_ID"));
    }
    root.children
        .iter()
        .map(|node| {
            let query = parse_get_feature_with_lock_query(node, catalog, context, limits)?;
            let published = resolve_published_type(catalog, &query.type_name)?;
            Ok(GetFeatureWithLockQuery {
                feature: GetFeaturePlan {
                    schema_encoding: published.schema_encoding,
                    version,
                    type_name: published.name.clone(),
                    properties: query.properties.clone(),
                    filter: None,
                    bbox: None,
                    output_crs: None,
                    gml_crs: None,
                    sort: query.sort.clone(),
                    offset: 0,
                    paging_requested: false,
                    limit: None,
                    hits_only: false,
                    get_feature_by_id: false,
                    output_format: FeatureOutputFormat::Gml,
                    csv_separator: ',',
                    feature_namespace_uri: Some(published.namespace_uri.clone()),
                    public_schema: Some(published.schema.clone()),
                    application_schema_url: None,
                    hits_next_url: None,
                    previous_url: None,
                    feature_bounding: false,
                },
                query,
            })
        })
        .collect()
}

fn parse_lock_query(
    query_node: &TransactionXmlNode,
    catalog: &WfsCatalog,
    context: Option<&RequestContext>,
    limits: TransactionXmlLimits,
) -> Result<Query, WfsError> {
    if query_node.name == "StoredQuery" {
        return parse_lock_stored_query(query_node, catalog, context);
    }
    if query_node.name != "Query"
        || query_node
            .attributes
            .keys()
            .any(|name| !matches!(name.as_str(), "typeNames" | "typeName" | "handle"))
        || !query_node.text.is_empty()
        || query_node.children.len() > 1
        || query_node
            .children
            .first()
            .is_some_and(|child| child.name != "Filter")
    {
        return Err(WfsError::InvalidQuery);
    }
    let requested_type = query_node
        .attributes
        .get("typeNames")
        .or_else(|| query_node.attributes.get("typeName"))
        .filter(|value| !value.is_empty() && !value.contains(char::is_whitespace))
        .ok_or(WfsError::InvalidParameter("TYPENAMES"))?;
    let published = context.map_or_else(
        || resolve_published_type(catalog, requested_type),
        |context| resolve_context_published_type(context, catalog, requested_type),
    )?;
    let predicate = query_node
        .children
        .first()
        .map(|filter_node| {
            let mut xml = String::new();
            write_transaction_node(&mut xml, filter_node);
            let expression = parse_filter_xml(
                xml.as_bytes(),
                FilterLimits {
                    max_input_bytes: limits.max_input_bytes,
                    max_nodes: limits.max_nodes,
                    max_depth: limits.max_depth,
                    max_literal_bytes: limits.max_value_bytes,
                    ..FilterLimits::default()
                },
            )
            .map_err(|_| WfsError::InvalidQuery)?;
            let normalized = normalize_resource_ids(&expression, &published.name);
            lower(&normalized, &published.schema).map_err(|_| WfsError::InvalidQuery)
        })
        .transpose()?;
    Ok(transaction_query(&published.name, predicate))
}

fn parse_lock_stored_query(
    query_node: &TransactionXmlNode,
    catalog: &WfsCatalog,
    context: Option<&RequestContext>,
) -> Result<Query, WfsError> {
    if query_node.attributes.keys().any(|name| name != "id")
        || !query_node.text.is_empty()
        || query_node.children.len() != 1
        || !query_node.attributes.get("id").is_some_and(|id| {
            id.eq_ignore_ascii_case(GET_FEATURE_BY_ID) || id == GET_FEATURE_BY_ID_DEPRECATED
        })
    {
        return Err(WfsError::InvalidParameter("STOREDQUERY_ID"));
    }
    let parameter = &query_node.children[0];
    if parameter.name != "Parameter"
        || parameter.attributes.len() != 1
        || !parameter
            .attributes
            .get("name")
            .is_some_and(|name| name.eq_ignore_ascii_case("ID"))
        || !parameter.children.is_empty()
        || parameter.text.is_empty()
        || parameter.text.len() > 1024
    {
        return Err(WfsError::InvalidParameter("ID"));
    }
    let feature_id = parameter.text.trim();
    let type_name =
        validate_feature_id(feature_id, "ID")?.ok_or(WfsError::InvalidParameter("ID"))?;
    let published = context.map_or_else(
        || resolve_published_type(catalog, type_name),
        |context| resolve_context_published_type(context, catalog, type_name),
    )?;
    let normalized = normalize_resource_ids(
        &Expression::ResourceId(feature_id.to_owned()),
        &published.name,
    );
    let predicate = lower(&normalized, &published.schema).map_err(|_| WfsError::InvalidQuery)?;
    Ok(transaction_query(&published.name, Some(predicate)))
}

fn parse_get_feature_with_lock_query(
    query_node: &TransactionXmlNode,
    catalog: &WfsCatalog,
    context: Option<&RequestContext>,
    limits: TransactionXmlLimits,
) -> Result<Query, WfsError> {
    if query_node.name != "Query"
        || query_node
            .attributes
            .keys()
            .any(|name| !matches!(name.as_str(), "typeNames" | "typeName" | "handle"))
        || !query_node.text.is_empty()
        || query_node.children.len() > limits.max_operations
    {
        return Err(WfsError::InvalidQuery);
    }
    let requested_type = query_node
        .attributes
        .get("typeNames")
        .or_else(|| query_node.attributes.get("typeName"))
        .filter(|value| !value.is_empty() && !value.contains(char::is_whitespace))
        .ok_or(WfsError::InvalidParameter("TYPENAMES"))?;
    let published = context.map_or_else(
        || resolve_published_type(catalog, requested_type),
        |context| resolve_context_published_type(context, catalog, requested_type),
    )?;
    let mut properties = Vec::new();
    let mut predicate = None;
    let mut sort = Vec::new();
    for child in &query_node.children {
        match child.name.as_str() {
            "PropertyName" | "ValueReference" => {
                if !child.attributes.is_empty()
                    || !child.children.is_empty()
                    || child.text.is_empty()
                    || child.text.len() > limits.max_value_bytes
                    || properties.iter().any(|property| property == &child.text)
                    || !published
                        .schema
                        .attributes
                        .iter()
                        .any(|attribute| attribute.name == child.text)
                {
                    return Err(WfsError::InvalidParameter("PROPERTYNAME"));
                }
                properties.push(child.text.clone());
            }
            "Filter" if predicate.is_none() => {
                let mut xml = String::new();
                write_transaction_node(&mut xml, child);
                let expression = parse_filter_xml(
                    xml.as_bytes(),
                    FilterLimits {
                        max_input_bytes: limits.max_input_bytes,
                        max_nodes: limits.max_nodes,
                        max_depth: limits.max_depth,
                        max_literal_bytes: limits.max_value_bytes,
                        ..FilterLimits::default()
                    },
                )
                .map_err(|_| WfsError::InvalidQuery)?;
                let normalized = normalize_resource_ids(&expression, &published.name);
                predicate = Some(
                    lower(&normalized, &published.schema).map_err(|_| WfsError::InvalidQuery)?,
                );
            }
            "SortBy" if sort.is_empty() => {
                sort = parse_lock_sort(child, &published.schema, limits)?;
            }
            _ => return Err(WfsError::InvalidQuery),
        }
    }
    Ok(Query {
        type_name: published.name.clone(),
        properties: (!properties.is_empty()).then_some(properties),
        predicate,
        bbox: None,
        sort,
        offset: 0,
        limit: None,
    })
}

fn parse_lock_sort(
    node: &TransactionXmlNode,
    schema: &FeatureType,
    limits: TransactionXmlLimits,
) -> Result<Vec<SortBy>, WfsError> {
    if !node.attributes.is_empty()
        || !node.text.is_empty()
        || node.children.is_empty()
        || node.children.len() > limits.max_operations
    {
        return Err(WfsError::InvalidParameter("SORTBY"));
    }
    let mut sort = Vec::with_capacity(node.children.len());
    for sort_property in &node.children {
        if sort_property.name != "SortProperty"
            || !sort_property.attributes.is_empty()
            || !sort_property.text.is_empty()
        {
            return Err(WfsError::InvalidParameter("SORTBY"));
        }
        let reference = sort_property
            .children
            .iter()
            .find(|child| matches!(child.name.as_str(), "ValueReference" | "PropertyName"))
            .ok_or(WfsError::InvalidParameter("SORTBY"))?;
        let order = sort_property
            .children
            .iter()
            .find(|child| child.name == "SortOrder");
        if sort_property.children.len() != usize::from(order.is_some()) + 1
            || !reference.attributes.is_empty()
            || !reference.children.is_empty()
            || reference.text.is_empty()
            || reference.text.len() > limits.max_value_bytes
            || !schema
                .attributes
                .iter()
                .any(|attribute| attribute.name == reference.text)
            || sort
                .iter()
                .any(|entry: &SortBy| entry.property == reference.text)
        {
            return Err(WfsError::InvalidParameter("SORTBY"));
        }
        let direction = match order.map(|child| child.text.as_str()) {
            None | Some("A" | "ASC") => SortDirection::Ascending,
            Some("D" | "DESC") => SortDirection::Descending,
            Some(_) => return Err(WfsError::InvalidParameter("SORTBY")),
        };
        if order.is_some_and(|child| {
            !child.attributes.is_empty()
                || !child.children.is_empty()
                || child.text.len() > limits.max_value_bytes
        }) {
            return Err(WfsError::InvalidParameter("SORTBY"));
        }
        sort.push(SortBy {
            property: reference.text.clone(),
            direction,
        });
    }
    Ok(sort)
}

fn lock_feature_version(root: &TransactionXmlNode) -> Result<Version, WfsError> {
    let version = root
        .attributes
        .get("version")
        .map(|value| {
            value
                .parse::<Version>()
                .map_err(|_| WfsError::UnsupportedVersion)
        })
        .transpose()?
        .unwrap_or(V200);
    legacy_write::supported(version)
        .then_some(version)
        .ok_or(WfsError::UnsupportedVersion)
}

fn lock_action(root: &TransactionXmlNode) -> Result<LockAction, WfsError> {
    match root.attributes.get("lockAction").map(String::as_str) {
        None | Some("ALL") => Ok(LockAction::All),
        Some("SOME") => Ok(LockAction::Some),
        Some(_) => Err(WfsError::InvalidParameter("LOCKACTION")),
    }
}

fn lock_duration(value: Option<&str>) -> Result<Duration, WfsError> {
    let seconds = value
        .map(str::parse::<u64>)
        .transpose()
        .map_err(|_| WfsError::InvalidParameter("EXPIRY"))?
        .unwrap_or(300);
    (seconds > 0)
        .then(|| Duration::from_secs(seconds))
        .ok_or(WfsError::InvalidParameter("EXPIRY"))
}

fn parse_transaction_insert(
    node: &TransactionXmlNode,
    catalog: &WfsCatalog,
    context: Option<&RequestContext>,
    limits: TransactionXmlLimits,
    version: Version,
    generated_id: &mut u64,
) -> Result<Vec<TransactionOperation>, WfsError> {
    if node
        .attributes
        .keys()
        .any(|name| !matches!(name.as_str(), "handle" | "idgen"))
        || node.children.is_empty()
        || node.children.len() > limits.max_features_per_insert
        || !node.text.is_empty()
    {
        return Err(WfsError::InvalidQuery);
    }
    let requested_identity = match node.attributes.get("idgen").map(String::as_str) {
        Some("UseExisting") if version == V110 => InsertIdentity::UseExisting,
        None | Some("GenerateNew" | "UseExisting" | "ReplaceDuplicate") => {
            InsertIdentity::GenerateNew
        }
        _ => return Err(WfsError::InvalidQuery),
    };
    let mut operations = Vec::<TransactionOperation>::new();
    let mut operation_by_type =
        std::collections::BTreeMap::<(String, InsertIdentity), usize>::new();
    for feature_node in &node.children {
        let published =
            resolve_transaction_published_type(context, catalog, &feature_node.type_name(context))?;
        let identity = requested_identity;
        *generated_id = generated_id.checked_add(1).ok_or(WfsError::InvalidQuery)?;
        let explicit_id = transaction_insert_identifier(feature_node, version)?;
        let id = explicit_id.map_or_else(|| format!("new-{generated_id:016x}"), str::to_owned);
        if id.is_empty() || id.len() > 512 {
            return Err(WfsError::InvalidQuery);
        }
        let mut values = std::collections::BTreeMap::new();
        for value_node in &feature_node.children {
            if transaction_gml_metadata_node(context, value_node)?
                && !transaction_materializes_gml_intrinsic(&published.schema, value_node)
            {
                continue;
            }
            if values.contains_key(&value_node.name) {
                return Err(WfsError::InvalidQuery);
            }
            let descriptor = published
                .schema
                .attributes
                .iter()
                .find(|attribute| attribute.name == value_node.name)
                .ok_or(WfsError::InvalidQuery)?;
            values.insert(
                descriptor.name.clone(),
                transaction_value(
                    value_node,
                    descriptor.data_type,
                    published.schema.crs,
                    limits,
                    version,
                )?,
            );
        }
        let mut feature = Feature { id, values };
        materialize_transaction_feature_id(&mut feature, &published.schema);
        validate_insert_identity(&mut feature, published, identity, explicit_id.is_some())?;
        if let Some(index) = operation_by_type
            .get(&(published.name.clone(), identity))
            .copied()
        {
            let Some(TransactionOperation::Insert {
                features,
                identity: previous_identity,
                ..
            }) = operations.get_mut(index)
            else {
                return Err(WfsError::InvalidQuery);
            };
            if *previous_identity != identity {
                return Err(WfsError::InvalidQuery);
            }
            features.push(feature);
        } else {
            let index = operations.len();
            operation_by_type.insert((published.name.clone(), identity), index);
            operations.push(TransactionOperation::Insert {
                type_name: published.name.clone(),
                features: vec![feature],
                identity,
            });
        }
    }
    Ok(operations)
}

fn transaction_insert_identifier(
    node: &TransactionXmlNode,
    version: Version,
) -> Result<Option<&str>, WfsError> {
    let legacy_fid = (version == V100 || version == V110) && node.has_unqualified_fid;
    if node
        .attributes
        .keys()
        .any(|name| name != "id" && (name != "fid" || !legacy_fid))
    {
        return Err(WfsError::InvalidQuery);
    }
    let id = node.attributes.get("id");
    let fid = if legacy_fid {
        node.attributes.get("fid")
    } else {
        None
    };
    // Never resolve conflicting identity spellings by attribute order.
    if id.is_some() && fid.is_some() {
        return Err(WfsError::InvalidQuery);
    }
    Ok(id.or(fid).map(String::as_str))
}

fn validate_insert_identity(
    feature: &mut Feature,
    published: &PublishedFeatureType,
    identity: InsertIdentity,
    explicit_id: bool,
) -> Result<(), WfsError> {
    let mut insert_schema = published.schema.clone();
    for attribute in &mut insert_schema.attributes {
        if published.identifier_attributes.contains(&attribute.name) {
            // The backend materializes keys; non-key fields stay strictly validated.
            feature.values.remove(&attribute.name);
            attribute.write_mode = tastegeo_datastore_api::AttributeWriteMode::Defaulted;
        }
    }
    if identity == InsertIdentity::UseExisting {
        if !explicit_id {
            return Err(WfsError::InvalidQuery);
        }
        if !published.identifier_attributes.is_empty() {
            let local = published.name.rsplit(':').next().unwrap_or(&published.name);
            let prefix = format!("{local}.");
            let arity = published.identifier_attributes.len();
            if feature
                .id
                .strip_prefix(&prefix)
                .is_some_and(|native| native.split('.').count() == arity)
            {
                feature.id.drain(..prefix.len());
            } else if feature.id.split('.').count() != arity {
                return Err(WfsError::InvalidQuery);
            }
        }
    }
    feature
        .validate_insert(&insert_schema, GeometryLimits::default())
        .map_err(|_| WfsError::InvalidQuery)
}

fn parse_transaction_update(
    node: &TransactionXmlNode,
    catalog: &WfsCatalog,
    context: Option<&RequestContext>,
    limits: TransactionXmlLimits,
    version: Version,
) -> Result<TransactionOperation, WfsError> {
    let type_name = transaction_type_name(node)?;
    let published = resolve_transaction_published_type(context, catalog, type_name)?;
    let mut values = std::collections::BTreeMap::new();
    let mut filter = None;
    for child in &node.children {
        if child.name == "Property" {
            if child.attributes.keys().any(|name| name != "handle") || !child.text.is_empty() {
                return Err(WfsError::InvalidQuery);
            }
            let reference = child
                .children
                .iter()
                .find(|node| matches!(node.name.as_str(), "ValueReference" | "Name"))
                .ok_or(WfsError::InvalidQuery)?;
            let value = child
                .children
                .iter()
                .find(|node| node.name == "Value")
                .ok_or(WfsError::InvalidQuery)?;
            if child.children.len() != 2 {
                return Err(WfsError::InvalidQuery);
            }
            let requested_property = reference.text.trim();
            let requested_property = requested_property
                .strip_suffix("[1]")
                .unwrap_or(requested_property);
            let local_property = requested_property
                .rsplit_once(':')
                .map_or(requested_property, |(_, local)| local);
            let descriptor = published
                .schema
                .attributes
                .iter()
                .find(|attribute| {
                    attribute.name == requested_property || attribute.name == local_property
                })
                .ok_or(WfsError::InvalidQuery)?;
            if values.contains_key(&descriptor.name) {
                return Err(WfsError::InvalidQuery);
            }
            values.insert(
                descriptor.name.clone(),
                transaction_value(
                    value,
                    descriptor.data_type,
                    published.schema.crs,
                    limits,
                    version,
                )?,
            );
        } else if child.name == "Filter" && filter.is_none() {
            filter = Some(transaction_filter(child, published, context, limits)?);
        } else {
            return Err(WfsError::InvalidQuery);
        }
    }
    if values.is_empty() || filter.is_none() {
        return Err(WfsError::InvalidQuery);
    }
    Ok(TransactionOperation::Update {
        query: transaction_query(&published.name, filter),
        values,
    })
}

fn parse_transaction_delete(
    node: &TransactionXmlNode,
    catalog: &WfsCatalog,
    context: Option<&RequestContext>,
    limits: TransactionXmlLimits,
) -> Result<TransactionOperation, WfsError> {
    let published =
        resolve_transaction_published_type(context, catalog, transaction_type_name(node)?)?;
    if node.children.len() != 1 || node.children[0].name != "Filter" || !node.text.is_empty() {
        return Err(WfsError::InvalidQuery);
    }
    let filter = transaction_filter(&node.children[0], published, context, limits)?;
    Ok(TransactionOperation::Delete {
        query: transaction_query(&published.name, Some(filter)),
    })
}

fn parse_transaction_replace(
    node: &TransactionXmlNode,
    catalog: &WfsCatalog,
    context: Option<&RequestContext>,
    limits: TransactionXmlLimits,
    version: Version,
) -> Result<TransactionOperation, WfsError> {
    if node.attributes.keys().any(|name| name != "handle")
        || node.children.len() != 2
        || !node.text.is_empty()
    {
        return Err(WfsError::InvalidQuery);
    }
    let feature_node = &node.children[0];
    let filter_node = &node.children[1];
    if filter_node.name != "Filter" {
        return Err(WfsError::InvalidQuery);
    }
    let published =
        resolve_transaction_published_type(context, catalog, &feature_node.type_name(context))?;
    let id = feature_node
        .attributes
        .get("id")
        .cloned()
        .ok_or(WfsError::InvalidQuery)?;
    if feature_node.attributes.keys().any(|name| name != "id") || id.is_empty() || id.len() > 512 {
        return Err(WfsError::InvalidQuery);
    }
    let mut values = std::collections::BTreeMap::new();
    let mut gml_identifier = None;
    for value_node in &feature_node.children {
        if transaction_gml_metadata_node(context, value_node)? {
            if value_node.name == "identifier" {
                if gml_identifier.is_some()
                    || !value_node.children.is_empty()
                    || value_node.text.is_empty()
                    || value_node.text.len() > limits.max_value_bytes
                {
                    return Err(WfsError::InvalidQuery);
                }
                gml_identifier = Some(value_node.text.clone());
                continue;
            }
            if !transaction_materializes_gml_intrinsic(&published.schema, value_node) {
                continue;
            }
        }
        if values.contains_key(&value_node.name) {
            return Err(WfsError::InvalidQuery);
        }
        let descriptor = published
            .schema
            .attributes
            .iter()
            .find(|attribute| attribute.name == value_node.name)
            .ok_or(WfsError::InvalidQuery)?;
        values.insert(
            descriptor.name.clone(),
            transaction_value(
                value_node,
                descriptor.data_type,
                published.schema.crs,
                limits,
                version,
            )?,
        );
    }
    if gml_identifier.is_some()
        && published
            .schema
            .attributes
            .iter()
            .any(|attribute| attribute.name == HISTORY_GML_IDENTIFIER)
    {
        return Err(WfsError::InvalidQuery);
    }
    let mut feature = Feature { id, values };
    materialize_transaction_feature_id(&mut feature, &published.schema);
    feature
        .validate_insert(&published.schema, GeometryLimits::default())
        .map_err(|_| WfsError::InvalidQuery)?;
    let filter = transaction_filter(filter_node, published, context, limits)?;
    Ok(TransactionOperation::Replace {
        query: transaction_query(&published.name, Some(filter)),
        type_name: published.name.clone(),
        feature,
        gml_identifier,
    })
}

fn materialize_transaction_feature_id(feature: &mut Feature, schema: &FeatureType) {
    let requires_string_id = schema.attributes.iter().any(|descriptor| {
        descriptor.name == "id"
            && descriptor.data_type == DataType::String
            && descriptor.write_mode == tastegeo_datastore_api::AttributeWriteMode::Required
    });
    if requires_string_id && !feature.values.contains_key("id") {
        let native_id = feature
            .id
            .strip_prefix(&format!("{}.", schema.name))
            .unwrap_or(&feature.id)
            .to_owned();
        feature
            .values
            .insert("id".to_owned(), Value::String(native_id));
    }
}

fn transaction_type_name(node: &TransactionXmlNode) -> Result<&str, WfsError> {
    if node
        .attributes
        .keys()
        .any(|name| !matches!(name.as_str(), "typeName" | "handle"))
    {
        return Err(WfsError::InvalidQuery);
    }
    node.attributes
        .get("typeName")
        .map(String::as_str)
        .ok_or(WfsError::InvalidQuery)
}

fn transaction_gml_metadata_node(
    context: Option<&RequestContext>,
    node: &TransactionXmlNode,
) -> Result<bool, WfsError> {
    if !matches!(
        node.name.as_str(),
        "metaDataProperty" | "description" | "identifier" | "name" | "boundedBy"
    ) {
        return Ok(false);
    }
    let Some((prefix, _)) = node.raw_name.split_once(':') else {
        return Ok(false);
    };
    let Some(context) = context else {
        return Ok(false);
    };
    Ok(request_namespace_for_prefix(context, prefix)?
        .as_deref()
        .is_some_and(is_gml_namespace))
}

fn transaction_materializes_gml_intrinsic(schema: &FeatureType, node: &TransactionXmlNode) -> bool {
    matches!(node.name.as_str(), "description" | "name")
        && materialized_gml_intrinsic_property(&node.name, schema)
}

fn resolve_published_type<'a>(
    catalog: &'a WfsCatalog,
    requested: &str,
) -> Result<&'a PublishedFeatureType, WfsError> {
    let mut matches = catalog.feature_types.iter().filter(|published| {
        published.name == requested
            || published.schema.name == requested
            || published.name.rsplit(':').next() == Some(requested)
    });
    let found = matches.next().ok_or(WfsError::UnknownType)?;
    if matches.next().is_some() {
        Err(WfsError::InvalidQuery)
    } else {
        Ok(found)
    }
}

fn resolve_transaction_published_type<'a>(
    context: Option<&RequestContext>,
    catalog: &'a WfsCatalog,
    requested: &str,
) -> Result<&'a PublishedFeatureType, WfsError> {
    context.map_or_else(
        || resolve_published_type(catalog, requested),
        |context| resolve_context_published_type(context, catalog, requested),
    )
}

fn resolve_context_published_type<'a>(
    context: &RequestContext,
    catalog: &'a WfsCatalog,
    requested: &str,
) -> Result<&'a PublishedFeatureType, WfsError> {
    if context.encoding == RequestEncoding::Kvp {
        parse_kvp_namespace_bindings(context)?;
    }
    let Some((prefix, local_name)) = requested.split_once(':') else {
        return resolve_published_type(catalog, requested);
    };
    if prefix.is_empty() || local_name.is_empty() || local_name.contains(':') {
        return Err(WfsError::UnknownType);
    }
    let declared_namespace = request_namespace_for_prefix(context, prefix)?;
    let Some(namespace) = declared_namespace else {
        return resolve_published_type(catalog, requested);
    };
    let mut matches = catalog.feature_types.iter().filter(|published| {
        published.namespace_uri == namespace
            && published.name.rsplit(':').next() == Some(local_name)
    });
    let published = matches.next().ok_or(WfsError::UnknownType)?;
    if matches.next().is_some() {
        Err(WfsError::InvalidQuery)
    } else {
        Ok(published)
    }
}

fn request_namespace_for_prefix(
    context: &RequestContext,
    prefix: &str,
) -> Result<Option<String>, WfsError> {
    if context.encoding == RequestEncoding::Xml {
        return Ok(context
            .parameters
            .values("XMLNS")
            .iter()
            .filter_map(|binding| binding.split_once('='))
            .find_map(|(candidate, namespace)| (candidate == prefix).then_some(namespace))
            .map(str::to_owned));
    }
    Ok(parse_kvp_namespace_bindings(context)?
        .into_iter()
        .find_map(|(candidate, namespace)| (candidate == prefix).then_some(namespace)))
}

fn parse_kvp_namespace_bindings(
    context: &RequestContext,
) -> Result<Vec<(String, String)>, WfsError> {
    let singular = scalar(context, "NAMESPACE")?;
    let plural = scalar(context, "NAMESPACES")?;
    if singular.is_some() && plural.is_some() {
        return Err(WfsError::InvalidParameter("NAMESPACE"));
    }
    let (parameter, separator, value) = match (singular, plural) {
        (Some(value), None) => ("NAMESPACE", '=', value),
        (None, Some(value)) => ("NAMESPACES", ',', value),
        (None, None) => return Ok(Vec::new()),
        (Some(_), Some(_)) => unreachable!(),
    };
    if value.is_empty() || value.len() > 64 * 1024 {
        return Err(WfsError::InvalidParameter(parameter));
    }
    let mut remaining = value;
    let mut bindings = Vec::<(String, String)>::new();
    loop {
        let body = remaining
            .strip_prefix("xmlns(")
            .and_then(|value| {
                value
                    .find(')')
                    .map(|end| (&value[..end], &value[end + 1..]))
            })
            .ok_or(WfsError::InvalidParameter(parameter))?;
        let (prefix, namespace) = body
            .0
            .split_once(separator)
            .ok_or(WfsError::InvalidParameter(parameter))?;
        let fixed_xml_binding = prefix.eq_ignore_ascii_case("xml");
        if (fixed_xml_binding && namespace != "http://www.w3.org/XML/1998/namespace")
            || (!fixed_xml_binding && !is_namespace_prefix(prefix))
            || namespace.is_empty()
            || namespace.len() > 2048
            || namespace.contains([',', '(', ')'])
            || namespace.chars().any(char::is_whitespace)
            || bindings.iter().any(|(candidate, _)| candidate == prefix)
            || bindings.len() == 64
        {
            return Err(WfsError::InvalidParameter(parameter));
        }
        bindings.push((prefix.to_owned(), namespace.to_owned()));
        if body.1.is_empty() {
            break;
        }
        remaining = body
            .1
            .strip_prefix(',')
            .ok_or(WfsError::InvalidParameter(parameter))?;
    }
    Ok(bindings)
}

fn is_namespace_prefix(value: &str) -> bool {
    let mut characters = value.chars();
    characters
        .next()
        .is_some_and(|character| character == '_' || character.is_alphabetic())
        && characters.all(|character| {
            character == '_' || character == '-' || character == '.' || character.is_alphanumeric()
        })
        && !matches!(value.to_ascii_lowercase().as_str(), "xml" | "xmlns")
}

fn transaction_query(
    type_name: &str,
    predicate: Option<tastegeo_datastore_api::Predicate>,
) -> Query {
    Query {
        type_name: type_name.to_owned(),
        properties: None,
        predicate,
        bbox: None,
        sort: Vec::new(),
        offset: 0,
        limit: None,
    }
}

fn transaction_filter(
    node: &TransactionXmlNode,
    published: &PublishedFeatureType,
    context: Option<&RequestContext>,
    limits: TransactionXmlLimits,
) -> Result<tastegeo_datastore_api::Predicate, WfsError> {
    let mut xml = String::new();
    write_transaction_node(&mut xml, node);
    if let Some(context) = context {
        // The rewritten filter lost the declarations its property prefixes refer to.
        let mut declarations = String::new();
        for binding in context.parameters.values("XMLNS") {
            if let Some((prefix, namespace)) = binding.split_once('=')
                && !prefix.is_empty()
            {
                declarations.push_str(" xmlns:");
                declarations.push_str(prefix);
                declarations.push_str("=\"");
                escape_xml(&mut declarations, namespace);
                declarations.push('"');
            }
        }
        xml.insert_str(1 + node.name.len(), &declarations);
    }
    let expression = parse_filter_xml(
        xml.as_bytes(),
        FilterLimits {
            max_input_bytes: limits.max_input_bytes,
            max_nodes: limits.max_nodes,
            max_depth: limits.max_depth,
            max_literal_bytes: limits.max_value_bytes,
            ..FilterLimits::default()
        },
    )
    .map_err(|_| WfsError::InvalidQuery)?;
    let mut normalized = normalize_resource_ids(&expression, &published.name);
    if let Some(context) = context {
        let prefix = published
            .name
            .split_once(':')
            .map_or("", |(prefix, _)| prefix);
        canonicalize_feature_expression(
            &mut normalized,
            prefix,
            &published.namespace_uri,
            &published.schema,
            context,
        )
        .map_err(|_| WfsError::InvalidQuery)?;
        // Reads treat an absent `gml:name` as null everywhere; a write must not match every row.
        if matches_all(&normalized) && !matches_all(&expression) {
            return Err(WfsError::InvalidQuery);
        }
    }
    lower(&normalized, &published.schema).map_err(|_| WfsError::InvalidQuery)
}

fn matches_all(expression: &Expression) -> bool {
    match expression {
        Expression::Include => true,
        Expression::And(children) | Expression::Or(children) => children.iter().any(matches_all),
        Expression::Not(child) => matches_all(child),
        _ => false,
    }
}

fn legacy_literal_uses_xy_url(node: &TransactionXmlNode) -> bool {
    node.attributes.get("srsName").is_some_and(|name| {
        matches!((tastegeo_crs::parse_ogc_crs(name), tastegeo_crs::parse_gml_crs(name)),
            (Ok((_, query_axis)), Ok((_, literal_axis))) if query_axis != literal_axis)
    }) || node.children.iter().any(legacy_literal_uses_xy_url)
}

fn transaction_value(
    node: &TransactionXmlNode,
    data_type: DataType,
    schema_crs: Option<tastegeo_crs::CrsId>,
    limits: TransactionXmlLimits,
    version: Version,
) -> Result<Value, WfsError> {
    if node
        .attributes
        .get("nil")
        .is_some_and(|value| value.eq_ignore_ascii_case("true") || value == "1")
    {
        if !node.children.is_empty() || !node.text.is_empty() {
            return Err(WfsError::InvalidQuery);
        }
        return Ok(Value::Null);
    }
    if node
        .attributes
        .keys()
        .any(|name| !matches!(name.as_str(), "nil" | "codeSpace"))
        || node.text.len() > limits.max_value_bytes
    {
        return Err(WfsError::InvalidQuery);
    }
    if matches!(data_type, DataType::Geometry | DataType::Geography) {
        if node.children.len() != 1 || !node.text.is_empty() {
            return Err(WfsError::InvalidQuery);
        }
        let mut xml = String::new();
        write_transaction_node(&mut xml, &node.children[0]);
        let (geometry, crs) = tastegeo_filter::parse_gml_geometry(
            xml.as_bytes(),
            FilterLimits {
                max_input_bytes: limits.max_input_bytes,
                max_nodes: limits.max_nodes,
                max_depth: limits.max_depth,
                ..FilterLimits::default()
            },
        )
        .map_err(|_| WfsError::InvalidQuery)?;
        // Match the WFS1.x legacy-URL reprojector's degree-domain failure without
        // imposing that protocol-specific validation on WFS2 or ordinary XY literals.
        if version.major == 1
            && crs.is_some_and(|crs| {
                crs.coordinate_unit() == Some(tastegeo_crs::CoordinateUnit::Degree)
            })
            && legacy_literal_uses_xy_url(&node.children[0])
            && geometry
                .envelope()
                .is_some_and(|bounds| bounds.min_y < -90.0 || bounds.max_y > 90.0)
        {
            return Err(WfsError::InvalidQuery);
        }
        // A geometry in another known system is moved into the layer's own; unknown pairs are refused.
        return match (crs, schema_crs) {
            (Some(source), Some(target)) if source != target => tastegeo_crs::transform_geometry(
                &geometry,
                source,
                target,
                tastegeo_crs::TransformLimits::default(),
            )
            .map(Value::Geometry)
            .map_err(|_| WfsError::InvalidQuery),
            (Some(_), None) => Err(WfsError::InvalidQuery),
            _ => Ok(Value::Geometry(geometry)),
        };
    }
    if !node.children.is_empty() {
        return Err(WfsError::InvalidQuery);
    }
    let value = node.text.trim();
    match data_type {
        DataType::Boolean => match value {
            "true" | "1" => Ok(Value::Boolean(true)),
            "false" | "0" => Ok(Value::Boolean(false)),
            _ => Err(WfsError::InvalidQuery),
        },
        DataType::Int32 => value
            .parse::<i32>()
            .map(Value::Int32)
            .map_err(|_| WfsError::InvalidQuery),
        DataType::Int64 => value
            .parse::<i64>()
            .map(Value::Int64)
            .map_err(|_| WfsError::InvalidQuery),
        DataType::Decimal => value
            .parse()
            .map(Value::Decimal)
            .map_err(|_| WfsError::InvalidQuery),
        DataType::Float64 => value
            .parse::<f64>()
            .ok()
            .filter(|value| value.is_finite())
            .map(Value::Float64)
            .ok_or(WfsError::InvalidQuery),
        DataType::String => Ok(Value::String(value.to_owned())),
        DataType::Date if tastegeo_datastore_api::is_valid_date_literal(value) => {
            Ok(Value::Date(value.to_owned()))
        }
        DataType::DateTime => normalize_transaction_datetime(value)
            .map(Value::DateTime)
            .ok_or(WfsError::InvalidQuery),
        DataType::Binary | DataType::Date => Err(WfsError::InvalidQuery),
        DataType::Geometry | DataType::Geography => unreachable!(),
    }
}

fn normalize_transaction_datetime(value: &str) -> Option<String> {
    if tastegeo_datastore_api::is_valid_datetime_literal(value) {
        return Some(value.to_owned());
    }
    let bytes = value.as_bytes();
    if bytes.len() < 13 || bytes.get(10) != Some(&b' ') {
        return None;
    }
    let mut normalized = value.to_owned();
    normalized.replace_range(10..11, "T");
    let normalized_bytes = normalized.as_bytes();
    if normalized_bytes.len() >= 3
        && matches!(normalized_bytes[normalized_bytes.len() - 3], b'+' | b'-')
        && normalized_bytes[normalized_bytes.len() - 2..]
            .iter()
            .all(u8::is_ascii_digit)
    {
        normalized.push_str(":00");
    }
    tastegeo_datastore_api::is_valid_datetime_literal(&normalized).then_some(normalized)
}

fn parse_transaction_xml_tree(
    input: &[u8],
    limits: TransactionXmlLimits,
) -> Result<TransactionXmlNode, WfsError> {
    if input.is_empty()
        || input.len() > limits.max_input_bytes
        || contains_xml_declaration_hazard(input)
    {
        return Err(WfsError::InvalidQuery);
    }
    // Text is trimmed once per element (at its end), so spaces next to `&lt;` and friends stay.
    let mut reader = Reader::from_reader(input);
    reader.config_mut().trim_text(false);
    let mut stack = Vec::<TransactionXmlNode>::new();
    let mut root = None;
    let mut nodes = 0_usize;
    let mut declaration_seen = false;
    loop {
        match reader.read_event().map_err(|_| WfsError::InvalidQuery)? {
            Event::Start(element) => {
                nodes = nodes.checked_add(1).ok_or(WfsError::InvalidQuery)?;
                if nodes > limits.max_nodes || stack.len() >= limits.max_depth {
                    return Err(WfsError::InvalidQuery);
                }
                stack.push(transaction_xml_node(&reader, &element)?);
            }
            Event::Empty(element) => {
                nodes = nodes.checked_add(1).ok_or(WfsError::InvalidQuery)?;
                if nodes > limits.max_nodes || stack.len() >= limits.max_depth {
                    return Err(WfsError::InvalidQuery);
                }
                attach_transaction_node(
                    transaction_xml_node(&reader, &element)?,
                    &mut stack,
                    &mut root,
                )?;
            }
            Event::End(_) => {
                let mut node = stack.pop().ok_or(WfsError::InvalidQuery)?;
                let end = node.text.trim_end().len();
                node.text.truncate(end);
                let start = node.text.len() - node.text.trim_start().len();
                node.text.drain(..start);
                attach_transaction_node(node, &mut stack, &mut root)?;
            }
            Event::GeneralRef(reference) => {
                let character = general_reference_char(&reference)?;
                let node = stack.last_mut().ok_or(WfsError::InvalidQuery)?;
                if node.text.len().saturating_add(character.len_utf8()) > limits.max_value_bytes {
                    return Err(WfsError::InvalidQuery);
                }
                node.text.push(character);
            }
            Event::Text(text) => {
                let value = text.decode().map_err(|_| WfsError::InvalidQuery)?;
                if let Some(node) = stack.last_mut() {
                    if node.text.len().saturating_add(value.len()) > limits.max_value_bytes {
                        return Err(WfsError::InvalidQuery);
                    }
                    node.text.push_str(&value);
                } else if !value.trim().is_empty() {
                    return Err(WfsError::InvalidQuery);
                }
            }
            Event::CData(text) => {
                let value = text.decode().map_err(|_| WfsError::InvalidQuery)?;
                let node = stack.last_mut().ok_or(WfsError::InvalidQuery)?;
                if node.text.len().saturating_add(value.len()) > limits.max_value_bytes {
                    return Err(WfsError::InvalidQuery);
                }
                node.text.push_str(&value);
            }
            Event::Comment(_) => {}
            Event::Decl(_) if !declaration_seen && stack.is_empty() && root.is_none() => {
                declaration_seen = true;
            }
            Event::Decl(_) | Event::PI(_) | Event::DocType(_) => {
                return Err(WfsError::InvalidQuery);
            }
            Event::Eof => break,
        }
    }
    if !stack.is_empty() {
        return Err(WfsError::InvalidQuery);
    }
    root.ok_or(WfsError::InvalidQuery)
}

/// The five predefined entities and character references (`&lt;`, `&#39;`) in text; any other
/// entity is refused.
fn general_reference_char(reference: &quick_xml::events::BytesRef<'_>) -> Result<char, WfsError> {
    let name = reference.decode().map_err(|_| WfsError::InvalidQuery)?;
    Ok(match name.as_ref() {
        "lt" => '<',
        "gt" => '>',
        "amp" => '&',
        "quot" => '"',
        "apos" => '\'',
        _ => reference
            .resolve_char_ref()
            .map_err(|_| WfsError::InvalidQuery)?
            .ok_or(WfsError::InvalidQuery)?,
    })
}

fn own_default_namespace(
    reader: &Reader<&[u8]>,
    element: &BytesStart<'_>,
) -> Result<Option<String>, WfsError> {
    element
        .try_get_attribute("xmlns")
        .map_err(|_| WfsError::InvalidQuery)?
        .map(|attribute| {
            attribute
                .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())
                .map(std::borrow::Cow::into_owned)
                .map_err(|_| WfsError::InvalidQuery)
        })
        .transpose()
}

/// The prefix the request context binds to the namespace a feature element declares for itself
/// (`<roads xmlns="…">`, as QGIS and `OpenLayers` write them).
fn own_namespace_prefix(namespace: &str) -> String {
    use std::hash::{Hash as _, Hasher as _};
    let mut hasher = std::hash::DefaultHasher::new();
    namespace.hash(&mut hasher);
    format!("_own{:x}", hasher.finish())
}

impl TransactionXmlNode {
    /// The type a feature element names, as the request context has bound it.
    fn type_name(&self, context: Option<&RequestContext>) -> String {
        match &self.own_default_namespace {
            Some(namespace) if context.is_some() && !self.raw_name.contains(':') => {
                format!("{}:{}", own_namespace_prefix(namespace), self.raw_name)
            }
            _ => self.raw_name.clone(),
        }
    }
}

fn transaction_xml_node(
    reader: &Reader<&[u8]>,
    element: &quick_xml::events::BytesStart<'_>,
) -> Result<TransactionXmlNode, WfsError> {
    let mut attributes = std::collections::BTreeMap::new();
    let mut has_unqualified_fid = false;
    for attribute in element.attributes() {
        let attribute = attribute.map_err(|_| WfsError::InvalidQuery)?;
        let raw_name = raw_xml_name(attribute.key.as_ref())?;
        if raw_name.starts_with("xmlns") {
            continue;
        }
        has_unqualified_fid |= raw_name == "fid";
        let name = local_xml_name(attribute.key.as_ref())?;
        // `xsi:schemaLocation` only tells where schemas are.
        if name == "schemaLocation" {
            continue;
        }
        let value = attribute
            .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())
            .map_err(|_| WfsError::InvalidQuery)?
            .into_owned();
        if attributes.insert(name, value).is_some() || attributes.len() > 32 {
            return Err(WfsError::InvalidQuery);
        }
    }
    Ok(TransactionXmlNode {
        name: local_xml_name(element.name().as_ref())?,
        raw_name: raw_xml_name(element.name().as_ref())?.to_owned(),
        own_default_namespace: own_default_namespace(reader, element)?,
        attributes,
        has_unqualified_fid,
        text: String::new(),
        children: Vec::new(),
    })
}

fn attach_transaction_node(
    node: TransactionXmlNode,
    stack: &mut [TransactionXmlNode],
    root: &mut Option<TransactionXmlNode>,
) -> Result<(), WfsError> {
    if let Some(parent) = stack.last_mut() {
        parent.children.push(node);
        Ok(())
    } else if root.replace(node).is_none() {
        Ok(())
    } else {
        Err(WfsError::InvalidQuery)
    }
}

fn write_transaction_node(output: &mut String, node: &TransactionXmlNode) {
    output.push('<');
    output.push_str(&node.name);
    for (name, value) in &node.attributes {
        output.push(' ');
        output.push_str(name);
        output.push_str("=\"");
        escape_xml(output, value);
        output.push('"');
    }
    if node.text.is_empty() && node.children.is_empty() {
        output.push_str("/>");
        return;
    }
    output.push('>');
    escape_xml(output, &node.text);
    for child in &node.children {
        write_transaction_node(output, child);
    }
    output.push_str("</");
    output.push_str(&node.name);
    output.push('>');
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TransactionSummary {
    /// Per feature type, the extent of the geometries before and after the edit, in the CRS of the
    /// type. A type is missing when the old geometries were not read.
    #[serde(skip)]
    pub edited: std::collections::BTreeMap<String, Envelope>,
    /// Optional labels are part of the original durable result; old records omit them.
    #[serde(default, skip_serializing_if = "TransactionHandles::is_empty")]
    pub handles: TransactionHandles,
    pub inserted: u64,
    pub updated: u64,
    pub replaced: u64,
    pub deleted: u64,
    pub inserted_ids: Vec<String>,
    pub inserted_versions: Vec<TransactionVersionResult>,
    pub updated_versions: Vec<TransactionVersionResult>,
    pub replaced_versions: Vec<TransactionVersionResult>,
    /// The datastore commit succeeded, but immediate `releaseAction=ALL`
    /// could not be confirmed. The bounded durable lease remains fail-closed
    /// until expiry; this must not turn the committed mutation into a client
    /// error that invites a duplicate retry.
    pub lock_release_deferred: bool,
    /// The datastore commit succeeded, but the internal mutation reservation
    /// could not be released immediately. Its bounded expiry remains
    /// fail-closed without turning the committed mutation into a client error.
    pub mutation_permit_release_deferred: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TransactionVersionResult {
    pub rid: String,
    pub previous_rid: Option<String>,
    pub version: u64,
}

/// Serializes the bounded WFS 2.0 transaction result after a successful commit.
///
/// # Errors
/// Returns an output-limit error without returning a partial XML document.
pub fn transaction_response(
    summary: &TransactionSummary,
    max_output_bytes: usize,
) -> Result<FeatureResponse, WfsError> {
    transaction_response_for_version(summary, V200, max_output_bytes)
}

/// Serializes a transaction result using the negotiated WFS 2.0 corrigendum version.
///
/// # Errors
/// Returns an unsupported-version or output-limit error before returning partial XML.
pub fn transaction_response_for_version(
    summary: &TransactionSummary,
    version: Version,
    max_output_bytes: usize,
) -> Result<FeatureResponse, WfsError> {
    transaction_handles::validate_response(summary, version, max_output_bytes)?;
    if matches!(version, V100 | V110) {
        return legacy_write::transaction_response(summary, version, max_output_bytes);
    }
    if !is_wfs20(version) {
        return Err(WfsError::UnsupportedVersion);
    }
    let mut xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><wfs:TransactionResponse xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:fes="http://www.opengis.net/fes/2.0" version="{version}"><wfs:TransactionSummary><wfs:totalInserted>{}</wfs:totalInserted><wfs:totalUpdated>{}</wfs:totalUpdated><wfs:totalReplaced>{}</wfs:totalReplaced><wfs:totalDeleted>{}</wfs:totalDeleted></wfs:TransactionSummary>"#,
        summary.inserted, summary.updated, summary.replaced, summary.deleted,
    );
    if !summary.inserted_versions.is_empty() || !summary.inserted_ids.is_empty() {
        xml.push_str("<wfs:InsertResults>");
        for (index, result) in summary.inserted_versions.iter().enumerate() {
            write_transaction_version_result_with_handle(
                &mut xml,
                result,
                summary.handles.insertion(index),
            )?;
        }
        if summary.inserted_versions.is_empty() {
            for (index, id) in summary.inserted_ids.iter().enumerate() {
                xml.push_str("<wfs:Feature");
                transaction_handles::write_attribute(&mut xml, summary.handles.insertion(index))?;
                xml.push_str("><fes:ResourceId rid=\"");
                escape_xml(&mut xml, id);
                xml.push_str("\"/></wfs:Feature>");
            }
        }
        xml.push_str("</wfs:InsertResults>");
    }
    if !summary.updated_versions.is_empty() {
        xml.push_str("<wfs:UpdateResults>");
        for result in &summary.updated_versions {
            write_transaction_version_result(&mut xml, result);
        }
        xml.push_str("</wfs:UpdateResults>");
    }
    if !summary.replaced_versions.is_empty() {
        xml.push_str("<wfs:ReplaceResults>");
        for result in &summary.replaced_versions {
            write_transaction_version_result(&mut xml, result);
        }
        xml.push_str("</wfs:ReplaceResults>");
    }
    xml.push_str("</wfs:TransactionResponse>");
    Ok(FeatureResponse {
        content_type: "application/xml",
        body: bounded(xml, max_output_bytes)?,
    })
}

fn write_transaction_version_result(xml: &mut String, result: &TransactionVersionResult) {
    write_transaction_version_result_with_handle(xml, result, None)
        .expect("no handle needs validation");
}

fn write_transaction_version_result_with_handle(
    xml: &mut String,
    result: &TransactionVersionResult,
    handle: Option<&str>,
) -> Result<(), WfsError> {
    xml.push_str("<wfs:Feature");
    transaction_handles::write_attribute(xml, handle)?;
    xml.push_str("><fes:ResourceId rid=\"");
    escape_xml(xml, &result.rid);
    xml.push_str("\" version=\"");
    write!(xml, "{}", result.version).expect("writing to String cannot fail");
    if let Some(previous_rid) = &result.previous_rid {
        xml.push_str("\" previousRid=\"");
        escape_xml(xml, previous_rid);
    }
    xml.push_str("\"/></wfs:Feature>");
    Ok(())
}

#[derive(Clone, Debug)]
struct FeatureLease {
    token: String,
    owner: String,
    expires_at: Instant,
}

#[derive(Clone, Debug)]
struct TokenLease {
    owner: String,
    expires_at: Instant,
    duration: Duration,
}

#[derive(Default)]
struct FeatureLockState {
    leases: std::collections::BTreeMap<(String, String), FeatureLease>,
    tokens: std::collections::BTreeMap<String, TokenLease>,
    mutation_permits: std::collections::BTreeMap<(String, String), MutationReservation>,
}

#[derive(Clone, Debug)]
struct MutationReservation {
    permit_id: String,
    expires_at: Instant,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LockLeaseAcquisition {
    pub token: String,
    pub locked_features: Vec<FeatureLockKey>,
    pub not_locked_features: Vec<FeatureLockKey>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FeatureLockKey {
    pub type_name: String,
    pub feature_id: String,
}

/// Opaque backend-issued reservation held across a datastore mutation transaction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeatureMutationPermit {
    id: String,
}

/// Extent of the geometries per feature type; `None` when they are all empty.
type ExtentsByType = std::collections::BTreeMap<String, Option<Envelope>>;

struct TransactionMutationPermit {
    permit: FeatureMutationPermit,
    keys: Vec<FeatureLockKey>,
    /// Of the features before the edit.
    extents: ExtentsByType,
}

impl FeatureMutationPermit {
    /// Backend integration hook. Callers must treat the identifier as opaque.
    #[doc(hidden)]
    #[must_use]
    pub fn backend_issued(id: String) -> Self {
        Self { id }
    }

    /// Backend integration hook returning the opaque reservation identifier.
    #[doc(hidden)]
    #[must_use]
    pub fn backend_id(&self) -> &str {
        &self.id
    }
}

const MUTATION_PERMIT_DURATION: Duration = Duration::from_secs(60);

/// Backend boundary for replaceable process-local or durable feature leases.
#[async_trait]
#[expect(
    clippy::double_must_use,
    reason = "async-trait generates must_use on boxed Future methods"
)]
pub trait FeatureLockBackend: Send + Sync {
    /// Acquires all requested features or the available subset according to `action`.
    ///
    /// # Errors
    /// Returns a stable lock error for invalid, conflicting, expired, or over-limit requests.
    async fn acquire_features(
        &self,
        owner: &str,
        type_name: &str,
        feature_ids: &[String],
        duration: Duration,
        action: LockAction,
    ) -> Result<LockLeaseAcquisition, WfsError> {
        let features = feature_ids
            .iter()
            .map(|feature_id| FeatureLockKey {
                type_name: type_name.to_owned(),
                feature_id: feature_id.clone(),
            })
            .collect::<Vec<_>>();
        self.acquire_feature_keys(owner, &features, duration, action)
            .await
    }

    async fn acquire_feature_keys(
        &self,
        owner: &str,
        features: &[FeatureLockKey],
        duration: Duration,
        action: LockAction,
    ) -> Result<LockLeaseAcquisition, WfsError>;

    async fn refresh_token(&self, token: &str, owner: &str) -> bool;

    /// Returns every active feature held by an owner-bound token without extending its expiry.
    ///
    /// # Errors
    /// Fails closed for an unsafe, missing, expired, foreign, empty, or backend-failed token.
    async fn token_feature_keys(
        &self,
        _token: &str,
        _owner: &str,
    ) -> Result<Vec<FeatureLockKey>, WfsError> {
        Err(WfsError::InvalidQuery)
    }

    /// Confirms that an owner may mutate every supplied feature under an optional token.
    /// Without a token this succeeds only when none of the features has an active lease.
    async fn authorizes_features(
        &self,
        token: Option<&str>,
        owner: &str,
        features: &[FeatureLockKey],
    ) -> bool;

    /// Atomically authorizes and reserves all mutation targets until the caller
    /// completes or rolls back its datastore transaction.
    async fn begin_mutation(
        &self,
        token: Option<&str>,
        owner: &str,
        features: &[FeatureLockKey],
        _duration: Duration,
    ) -> Result<FeatureMutationPermit, WfsError> {
        if self.authorizes_features(token, owner, features).await {
            Ok(FeatureMutationPermit { id: String::new() })
        } else {
            Err(WfsError::InvalidQuery)
        }
    }

    /// Releases a previously issued mutation reservation.
    async fn end_mutation(&self, _permit: &FeatureMutationPermit) -> Result<(), WfsError> {
        Ok(())
    }

    async fn release_token(&self, token: &str, owner: &str) -> bool;

    /// Releases a token while preserving the distinction between a missing or
    /// non-owned token and an operational backend failure.
    ///
    /// # Errors
    /// Returns a stable backend error when release could not be attempted or
    /// its durable outcome could not be determined.
    async fn release_token_checked(&self, token: &str, owner: &str) -> Result<bool, WfsError> {
        Ok(self.release_token(token, owner).await)
    }

    /// Releases only the supplied features from an owner-bound token while
    /// retaining every unused lease under that token.
    async fn release_features_checked(
        &self,
        _token: &str,
        _owner: &str,
        _features: &[FeatureLockKey],
    ) -> Result<bool, WfsError> {
        Err(WfsError::InvalidQuery)
    }
}

/// Process-local all-or-nothing feature lock registry used by the initial locking contract.
pub struct FeatureLockManager {
    state: Mutex<FeatureLockState>,
    next_token: AtomicU64,
    max_features_per_lock: usize,
    max_active_features: usize,
    max_duration: Duration,
}

impl FeatureLockManager {
    #[must_use]
    pub fn new(
        max_features_per_lock: usize,
        max_active_features: usize,
        max_duration: Duration,
    ) -> Self {
        Self {
            state: Mutex::new(FeatureLockState::default()),
            next_token: AtomicU64::new(1),
            max_features_per_lock,
            max_active_features,
            max_duration,
        }
    }

    /// Atomically acquires every requested feature for one authenticated owner.
    ///
    /// # Errors
    /// Returns a stable error for empty/oversized requests, unsafe owner/type/identifier values,
    /// invalid expiry, capacity exhaustion, duplicate features, or any conflicting active lease.
    pub fn acquire(
        &self,
        owner: &str,
        type_name: &str,
        feature_ids: &[String],
        duration: Duration,
    ) -> Result<String, WfsError> {
        self.acquire_at(owner, type_name, feature_ids, duration, Instant::now())
    }

    fn acquire_at(
        &self,
        owner: &str,
        type_name: &str,
        feature_ids: &[String],
        duration: Duration,
        now: Instant,
    ) -> Result<String, WfsError> {
        self.acquire_with_action_at(
            owner,
            type_name,
            feature_ids,
            duration,
            LockAction::All,
            now,
        )
        .map(|result| result.token)
    }

    fn acquire_with_action_at(
        &self,
        owner: &str,
        type_name: &str,
        feature_ids: &[String],
        duration: Duration,
        action: LockAction,
        now: Instant,
    ) -> Result<LockLeaseAcquisition, WfsError> {
        let features = feature_ids
            .iter()
            .map(|feature_id| FeatureLockKey {
                type_name: type_name.to_owned(),
                feature_id: feature_id.clone(),
            })
            .collect::<Vec<_>>();
        self.acquire_keys_with_action_at(owner, &features, duration, action, now)
    }

    fn acquire_keys_with_action_at(
        &self,
        owner: &str,
        features: &[FeatureLockKey],
        duration: Duration,
        action: LockAction,
        now: Instant,
    ) -> Result<LockLeaseAcquisition, WfsError> {
        if owner.is_empty()
            || owner.len() > 256
            || features.len() > self.max_features_per_lock
            || duration.is_zero()
            || duration > self.max_duration
            || !safe_lock_component(owner)
        {
            return Err(WfsError::InvalidQuery);
        }
        let mut unique = std::collections::BTreeSet::new();
        for feature in features {
            if feature.type_name.is_empty()
                || feature.type_name.len() > 256
                || !safe_lock_component(&feature.type_name)
                || feature.feature_id.is_empty()
                || feature.feature_id.len() > 512
                || !tastegeo_datastore_api::valid_resource_id(&feature.feature_id)
                || !unique.insert(feature)
            {
                return Err(WfsError::InvalidQuery);
            }
        }
        let expires_at = now.checked_add(duration).ok_or(WfsError::InvalidQuery)?;
        let mut state = self.state.lock().map_err(|_| WfsError::InvalidQuery)?;
        purge_expired_locks(&mut state, now);
        let conflicts = features
            .iter()
            .filter(|feature| {
                state
                    .leases
                    .contains_key(&(feature.type_name.clone(), feature.feature_id.clone()))
                    || state
                        .mutation_permits
                        .contains_key(&(feature.type_name.clone(), feature.feature_id.clone()))
            })
            .cloned()
            .collect::<std::collections::BTreeSet<_>>();
        if state.tokens.len() >= self.max_active_features {
            return Err(WfsError::InvalidQuery);
        }
        if action == LockAction::All
            && (state.leases.len().saturating_add(features.len()) > self.max_active_features
                || !conflicts.is_empty())
        {
            return Err(WfsError::CannotLockAllFeatures);
        }
        let sequence = self
            .next_token
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |value| {
                value.checked_add(1)
            })
            .map_err(|_| WfsError::InvalidQuery)?;
        let token = format!("urn:uuid:00000000-0000-0000-0000-{sequence:012x}");
        let mut locked_features = Vec::new();
        let mut not_locked_features = Vec::new();
        for feature in features {
            if conflicts.contains(feature) || state.leases.len() >= self.max_active_features {
                not_locked_features.push(feature.clone());
                continue;
            }
            state.leases.insert(
                (feature.type_name.clone(), feature.feature_id.clone()),
                FeatureLease {
                    token: token.clone(),
                    owner: owner.to_owned(),
                    expires_at,
                },
            );
            locked_features.push(feature.clone());
        }
        state.tokens.insert(
            token.clone(),
            TokenLease {
                owner: owner.to_owned(),
                expires_at,
                duration,
            },
        );
        Ok(LockLeaseAcquisition {
            token,
            locked_features,
            not_locked_features,
        })
    }

    /// Confirms that one owner still holds every requested feature under the supplied token.
    pub fn validates(
        &self,
        token: &str,
        owner: &str,
        type_name: &str,
        feature_ids: &[String],
    ) -> bool {
        self.validates_at(token, owner, type_name, feature_ids, Instant::now())
    }

    fn validates_at(
        &self,
        token: &str,
        owner: &str,
        type_name: &str,
        feature_ids: &[String],
        now: Instant,
    ) -> bool {
        if feature_ids.is_empty() {
            return false;
        }
        let Ok(mut state) = self.state.lock() else {
            return false;
        };
        purge_expired_locks(&mut state, now);
        if state
            .tokens
            .get(token)
            .is_none_or(|lease| lease.owner != owner)
        {
            return false;
        }
        feature_ids.iter().all(|feature_id| {
            state
                .leases
                .get(&(type_name.to_owned(), feature_id.clone()))
                .is_some_and(|lease| lease.token == token && lease.owner == owner)
        })
    }

    /// Releases every feature in a token only when the authenticated owner matches.
    pub fn release(&self, token: &str, owner: &str) -> bool {
        let Ok(mut state) = self.state.lock() else {
            return false;
        };
        if state
            .tokens
            .get(token)
            .is_none_or(|lease| lease.owner != owner)
        {
            return false;
        }
        state.tokens.remove(token);
        state
            .leases
            .retain(|_, lease| !(lease.token == token && lease.owner == owner));
        true
    }

    fn release_features(&self, token: &str, owner: &str, features: &[FeatureLockKey]) -> bool {
        let Ok(mut state) = self.state.lock() else {
            return false;
        };
        if features.is_empty()
            || state
                .tokens
                .get(token)
                .is_none_or(|lease| lease.owner != owner)
            || features.iter().any(|feature| {
                state
                    .leases
                    .get(&(feature.type_name.clone(), feature.feature_id.clone()))
                    .is_none_or(|lease| lease.token != token || lease.owner != owner)
            })
        {
            return false;
        }
        for feature in features {
            state
                .leases
                .remove(&(feature.type_name.clone(), feature.feature_id.clone()));
        }
        if !state
            .leases
            .values()
            .any(|lease| lease.token == token && lease.owner == owner)
        {
            state.tokens.remove(token);
        }
        true
    }

    /// Extends one active token using its original bounded duration.
    pub fn refresh(&self, token: &str, owner: &str) -> bool {
        self.refresh_existing_at(token, owner, Instant::now())
    }

    fn refresh_existing_at(&self, token: &str, owner: &str, now: Instant) -> bool {
        let duration = {
            let Ok(mut state) = self.state.lock() else {
                return false;
            };
            purge_expired_locks(&mut state, now);
            let Some(token_lease) = state.tokens.get(token) else {
                return false;
            };
            if token_lease.owner != owner {
                return false;
            }
            token_lease.duration
        };
        self.refresh_at(token, owner, duration, now)
    }

    /// Extends one active token with a new bounded duration.
    pub fn refresh_with_duration(&self, token: &str, owner: &str, duration: Duration) -> bool {
        self.refresh_at(token, owner, duration, Instant::now())
    }

    fn refresh_at(&self, token: &str, owner: &str, duration: Duration, now: Instant) -> bool {
        if duration.is_zero() || duration > self.max_duration {
            return false;
        }
        let Some(expires_at) = now.checked_add(duration) else {
            return false;
        };
        let Ok(mut state) = self.state.lock() else {
            return false;
        };
        purge_expired_locks(&mut state, now);
        let Some(token_lease) = state.tokens.get_mut(token) else {
            return false;
        };
        if token_lease.owner != owner {
            return false;
        }
        token_lease.expires_at = expires_at;
        token_lease.duration = duration;
        for lease in state
            .leases
            .values_mut()
            .filter(|lease| lease.token == token && lease.owner == owner)
        {
            lease.expires_at = expires_at;
        }
        true
    }
}

#[async_trait]
impl FeatureLockBackend for FeatureLockManager {
    async fn acquire_feature_keys(
        &self,
        owner: &str,
        features: &[FeatureLockKey],
        duration: Duration,
        action: LockAction,
    ) -> Result<LockLeaseAcquisition, WfsError> {
        self.acquire_keys_with_action_at(owner, features, duration, action, Instant::now())
    }

    async fn refresh_token(&self, token: &str, owner: &str) -> bool {
        self.refresh(token, owner)
    }

    async fn token_feature_keys(
        &self,
        token: &str,
        owner: &str,
    ) -> Result<Vec<FeatureLockKey>, WfsError> {
        if !safe_lock_component(token) || owner.is_empty() || !safe_lock_component(owner) {
            return Err(WfsError::InvalidQuery);
        }
        let mut state = self.state.lock().map_err(|_| WfsError::InvalidQuery)?;
        purge_expired_locks(&mut state, Instant::now());
        if state
            .tokens
            .get(token)
            .is_none_or(|lease| lease.owner != owner)
        {
            return Err(WfsError::InvalidQuery);
        }
        let features = state
            .leases
            .iter()
            .filter(|(_, lease)| lease.token == token && lease.owner == owner)
            .map(|((type_name, feature_id), _)| FeatureLockKey {
                type_name: type_name.clone(),
                feature_id: feature_id.clone(),
            })
            .collect::<Vec<_>>();
        if features.is_empty() || features.len() > self.max_features_per_lock {
            return Err(WfsError::InvalidQuery);
        }
        Ok(features)
    }

    async fn authorizes_features(
        &self,
        token: Option<&str>,
        owner: &str,
        features: &[FeatureLockKey],
    ) -> bool {
        if token.is_some_and(|value| !safe_lock_component(value))
            || (!owner.is_empty() && !safe_lock_component(owner))
        {
            return false;
        }
        let Ok(mut state) = self.state.lock() else {
            return false;
        };
        purge_expired_locks(&mut state, Instant::now());
        match token {
            Some(token) => {
                if owner.is_empty()
                    || state
                        .tokens
                        .get(token)
                        .is_none_or(|lease| lease.owner != owner)
                {
                    return false;
                }
                features.iter().all(|feature| {
                    state
                        .leases
                        .get(&(feature.type_name.clone(), feature.feature_id.clone()))
                        .is_some_and(|lease| lease.token == token && lease.owner == owner)
                })
            }
            None => features.iter().all(|feature| {
                !state
                    .leases
                    .contains_key(&(feature.type_name.clone(), feature.feature_id.clone()))
            }),
        }
    }

    async fn begin_mutation(
        &self,
        token: Option<&str>,
        owner: &str,
        features: &[FeatureLockKey],
        duration: Duration,
    ) -> Result<FeatureMutationPermit, WfsError> {
        if duration.is_zero()
            || duration > self.max_duration
            || features.len() > self.max_features_per_lock
            || token.is_some_and(|value| !safe_lock_component(value))
            || (!owner.is_empty() && !safe_lock_component(owner))
        {
            return Err(WfsError::InvalidQuery);
        }
        let expires_at = Instant::now()
            .checked_add(duration)
            .ok_or(WfsError::InvalidQuery)?;
        let mut unique = std::collections::BTreeSet::new();
        if features.iter().any(|feature| {
            !safe_lock_component(&feature.type_name)
                || !tastegeo_datastore_api::valid_resource_id(&feature.feature_id)
                || !unique.insert(feature)
        }) {
            return Err(WfsError::InvalidQuery);
        }
        let mut state = self.state.lock().map_err(|_| WfsError::InvalidQuery)?;
        purge_expired_locks(&mut state, Instant::now());
        let authorized = if let Some(token) = token {
            !owner.is_empty()
                && state
                    .tokens
                    .get(token)
                    .is_some_and(|lease| lease.owner == owner)
                && features.iter().all(|feature| {
                    state
                        .leases
                        .get(&(feature.type_name.clone(), feature.feature_id.clone()))
                        .is_some_and(|lease| lease.token == token && lease.owner == owner)
                })
        } else {
            if features.iter().any(|feature| {
                state
                    .leases
                    .contains_key(&(feature.type_name.clone(), feature.feature_id.clone()))
            }) {
                return Err(WfsError::MissingParameter("LOCKID"));
            }
            true
        };
        if !authorized
            || features.iter().any(|feature| {
                state
                    .mutation_permits
                    .contains_key(&(feature.type_name.clone(), feature.feature_id.clone()))
            })
        {
            return Err(WfsError::InvalidQuery);
        }
        let sequence = self
            .next_token
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |value| {
                value.checked_add(1)
            })
            .map_err(|_| WfsError::InvalidQuery)?;
        let permit_id = format!("mutation-{sequence:016x}");
        for feature in features {
            state.mutation_permits.insert(
                (feature.type_name.clone(), feature.feature_id.clone()),
                MutationReservation {
                    permit_id: permit_id.clone(),
                    expires_at,
                },
            );
        }
        Ok(FeatureMutationPermit { id: permit_id })
    }

    async fn end_mutation(&self, permit: &FeatureMutationPermit) -> Result<(), WfsError> {
        let mut state = self.state.lock().map_err(|_| WfsError::InvalidQuery)?;
        state
            .mutation_permits
            .retain(|_, reservation| reservation.permit_id != permit.id);
        Ok(())
    }

    async fn release_token(&self, token: &str, owner: &str) -> bool {
        self.release(token, owner)
    }

    async fn release_features_checked(
        &self,
        token: &str,
        owner: &str,
        features: &[FeatureLockKey],
    ) -> Result<bool, WfsError> {
        Ok(self.release_features(token, owner, features))
    }
}

fn purge_expired_locks(state: &mut FeatureLockState, now: Instant) {
    state.tokens.retain(|_, lease| lease.expires_at > now);
    state
        .leases
        .retain(|_, lease| lease.expires_at > now && state.tokens.contains_key(&lease.token));
    state
        .mutation_permits
        .retain(|_, reservation| reservation.expires_at > now);
}

/// Resolves a bounded lock query, then atomically leases every matched feature
/// to the already authenticated owner.
///
/// # Errors
/// Returns a stable error for missing owner identity, unsupported store query
/// capabilities, schema/query failures, cancellation, limits, empty matches, or
/// any conflicting lease. No partial lease remains after an error.
pub async fn execute_lock_feature<S: VectorStore + ?Sized, L: FeatureLockBackend + ?Sized>(
    store: &S,
    manager: &L,
    context: &QueryContext,
    owner: &str,
    plan: &LockFeaturePlan,
) -> Result<LockFeatureResult, WfsError> {
    if owner.is_empty() {
        return Err(WfsError::InvalidQuery);
    }
    if let Some(lock_id) = &plan.lock_id {
        if !plan.queries.is_empty() || !manager.refresh_token(lock_id, owner).await {
            return Err(WfsError::LockHasExpired);
        }
        return Ok(LockFeatureResult {
            lock_id: lock_id.clone(),
            resource_ids: Vec::new(),
            not_locked_resource_ids: Vec::new(),
        });
    }
    if plan.queries.is_empty() {
        return Err(WfsError::InvalidQuery);
    }
    let requested = resolve_lock_feature_keys(store, context, &plan.queries).await?;
    let acquisition = manager
        .acquire_feature_keys(owner, &requested, plan.duration, plan.action)
        .await?;
    let verified = match resolve_lock_feature_keys(store, context, &plan.queries).await {
        Ok(keys) => keys,
        Err(error) => {
            let _ = release_token_bounded(manager, &acquisition.token, owner).await;
            return Err(error);
        }
    };
    let requested_set = requested
        .iter()
        .cloned()
        .collect::<std::collections::BTreeSet<_>>();
    let verified_set = verified
        .into_iter()
        .collect::<std::collections::BTreeSet<_>>();
    if requested_set != verified_set {
        let _ = release_token_bounded(manager, &acquisition.token, owner).await;
        return Err(WfsError::InvalidQuery);
    }
    let resource_ids = acquisition
        .locked_features
        .iter()
        .map(|feature| store_public_feature_id(store, &feature.type_name, &feature.feature_id))
        .collect();
    let not_locked_resource_ids = acquisition
        .not_locked_features
        .iter()
        .map(|feature| store_public_feature_id(store, &feature.type_name, &feature.feature_id))
        .collect();
    Ok(LockFeatureResult {
        lock_id: acquisition.token,
        resource_ids,
        not_locked_resource_ids,
    })
}

async fn resolve_lock_feature_keys<S: VectorStore + ?Sized>(
    store: &S,
    context: &QueryContext,
    queries: &[Query],
) -> Result<Vec<FeatureLockKey>, WfsError> {
    let mut requested = Vec::new();
    let mut unique = std::collections::BTreeSet::new();
    for query in queries {
        let schema = store
            .schema(context, &query.type_name)
            .await
            .map_err(|_| WfsError::UnknownType)?;
        schema.validate().map_err(|_| WfsError::InvalidQuery)?;
        query
            .validate(&schema)
            .map_err(|_| WfsError::InvalidQuery)?;
        query
            .negotiate(&store.capabilities())
            .map_err(|_| WfsError::InvalidQuery)?;
        let stream = store
            .query(context, query.clone())
            .await
            .map_err(|_| WfsError::InvalidQuery)?;
        let mut stream = BoundedFeatureStream::new(stream, context);
        while let Some(feature) = stream
            .try_next()
            .await
            .map_err(|_| WfsError::InvalidQuery)?
        {
            feature
                .validate(&schema, GeometryLimits::default())
                .map_err(|_| WfsError::InvalidQuery)?;
            let key = FeatureLockKey {
                type_name: query.type_name.clone(),
                feature_id: feature.id,
            };
            if !unique.insert(key.clone())
                || requested.len() >= usize::try_from(context.max_features).unwrap_or(usize::MAX)
            {
                return Err(WfsError::InvalidQuery);
            }
            requested.push(key);
        }
    }
    Ok(requested)
}

/// Serializes the bounded WFS 2.0 lock response.
///
/// # Errors
/// Returns an output-limit error without returning a partial XML document.
pub fn lock_feature_response(
    result: &LockFeatureResult,
    max_output_bytes: usize,
) -> Result<FeatureResponse, WfsError> {
    lock_feature_response_for_version(result, V200, max_output_bytes)
}

/// Serializes an owner-bound lease using the negotiated wire version.
/// # Errors
/// Rejects unsupported versions and over-limit output before returning XML.
pub fn lock_feature_response_for_version(
    result: &LockFeatureResult,
    version: Version,
    max_output_bytes: usize,
) -> Result<FeatureResponse, WfsError> {
    if matches!(version, V100 | V110) {
        return legacy_write::lock_response(result, version, max_output_bytes);
    }
    if !is_wfs20(version) {
        return Err(WfsError::UnsupportedVersion);
    }
    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?><wfs:LockFeatureResponse xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:fes="http://www.opengis.net/fes/2.0" lockId=""#,
    );
    escape_xml(&mut xml, &result.lock_id);
    xml.push_str("\">");
    for (name, ids) in [
        ("FeaturesLocked", &result.resource_ids),
        ("FeaturesNotLocked", &result.not_locked_resource_ids),
    ] {
        // Either part must hold a feature when it is written.
        if ids.is_empty() {
            continue;
        }
        write!(xml, "<wfs:{name}>").expect("writing to String cannot fail");
        for id in ids {
            xml.push_str("<fes:ResourceId rid=\"");
            escape_xml(&mut xml, id);
            xml.push_str("\"/>");
        }
        write!(xml, "</wfs:{name}>").expect("writing to String cannot fail");
    }
    xml.push_str("</wfs:LockFeatureResponse>");
    Ok(FeatureResponse {
        content_type: "application/xml",
        body: bounded(xml, max_output_bytes)?,
    })
}

/// Reads a bounded candidate feature set, leases every returned key, then
/// revalidates and returns the lease-protected current snapshot.
///
/// # Errors
/// Returns a stable error for an empty owner/result, unsupported query
/// capabilities, invalid features, lease conflicts, cancellation, or output
/// limits. A lease acquired before serialization failure is released on the
/// best-effort cleanup path.
pub async fn execute_get_feature_with_lock<
    S: VectorStore + ?Sized,
    L: FeatureLockBackend + ?Sized,
>(
    store: &S,
    manager: &L,
    context: &QueryContext,
    owner: &str,
    plan: &GetFeatureWithLockPlan,
    max_output_bytes: usize,
) -> Result<FeatureResponse, WfsError> {
    if owner.is_empty()
        || plan.queries.is_empty()
        || plan.limit == 0
        || plan
            .queries
            .iter()
            .any(|query| !legacy_write::supported(query.feature.version) || query.feature.hits_only)
    {
        return Err(WfsError::InvalidQuery);
    }
    let candidate = read_get_feature_with_lock_snapshot(store, context, plan).await?;
    let acquisition = manager
        .acquire_feature_keys(owner, &candidate.keys, plan.duration, plan.action)
        .await?;
    let candidate_set = candidate
        .keys
        .iter()
        .cloned()
        .collect::<std::collections::BTreeSet<_>>();
    let locked_set = acquisition
        .locked_features
        .iter()
        .cloned()
        .collect::<std::collections::BTreeSet<_>>();
    let not_locked_set = acquisition
        .not_locked_features
        .iter()
        .cloned()
        .collect::<std::collections::BTreeSet<_>>();
    let acquisition_is_complete = locked_set.len() == acquisition.locked_features.len()
        && not_locked_set.len() == acquisition.not_locked_features.len()
        && locked_set.is_disjoint(&not_locked_set)
        && locked_set
            .union(&not_locked_set)
            .cloned()
            .collect::<std::collections::BTreeSet<_>>()
            == candidate_set
        && (plan.action == LockAction::Some || not_locked_set.is_empty());
    if !acquisition_is_complete {
        let _ = release_token_bounded(manager, &acquisition.token, owner).await;
        return Err(WfsError::InvalidQuery);
    }
    let mut verified = match read_get_feature_with_lock_snapshot(store, context, plan).await {
        Ok(snapshot) => snapshot,
        Err(error) => {
            let _ = release_token_bounded(manager, &acquisition.token, owner).await;
            return Err(error);
        }
    };
    let verified_set = verified
        .keys
        .iter()
        .cloned()
        .collect::<std::collections::BTreeSet<_>>();
    let revalidation_matches = match plan.action {
        LockAction::All => locked_set == verified_set,
        LockAction::Some => locked_set.is_subset(&verified_set),
    };
    if !revalidation_matches {
        let _ = release_token_bounded(manager, &acquisition.token, owner).await;
        return Err(WfsError::InvalidQuery);
    }
    let mut selected = 0_usize;
    for group in &mut verified.groups {
        let pairs = std::mem::take(&mut group.features)
            .into_iter()
            .zip(std::mem::take(&mut group.keys))
            .filter(|(_, key)| locked_set.contains(key))
            .collect::<Vec<_>>();
        selected = selected.saturating_add(pairs.len());
        (group.features, group.keys) = pairs.into_iter().unzip();
    }
    verified.groups.retain(|group| !group.features.is_empty());
    if selected != locked_set.len() {
        let _ = release_token_bounded(manager, &acquisition.token, owner).await;
        return Err(WfsError::InvalidQuery);
    }
    let version = plan.queries[0].feature.version;
    match serialize_gml_with_lock(
        version,
        &verified.groups,
        &acquisition.token,
        max_output_bytes,
    ) {
        Ok(response) => Ok(response),
        Err(error) => {
            let _ = release_token_bounded(manager, &acquisition.token, owner).await;
            Err(error)
        }
    }
}

struct GetFeatureWithLockSnapshot {
    groups: Vec<GetFeatureWithLockSnapshotGroup>,
    keys: Vec<FeatureLockKey>,
}

struct GetFeatureWithLockSnapshotGroup {
    feature: GetFeaturePlan,
    schema: FeatureType,
    features: Vec<Feature>,
    keys: Vec<FeatureLockKey>,
}

async fn read_get_feature_with_lock_snapshot<S: VectorStore + ?Sized>(
    store: &S,
    context: &QueryContext,
    plan: &GetFeatureWithLockPlan,
) -> Result<GetFeatureWithLockSnapshot, WfsError> {
    let mut groups = Vec::new();
    let mut keys = Vec::new();
    let mut unique = std::collections::BTreeSet::new();
    let mut scanned = 0_u64;
    let mut skip = plan.offset;
    let mut remaining = plan.limit;
    if skip
        .checked_add(remaining)
        .is_none_or(|needed| needed > context.max_features)
    {
        return Err(WfsError::ResourceLimit);
    }
    for planned in &plan.queries {
        if remaining == 0 {
            break;
        }
        let schema = store
            .schema(context, &planned.query.type_name)
            .await
            .map_err(|error| schema_store_error(&error))?;
        schema.validate().map_err(|_| WfsError::InvalidQuery)?;
        let public_schema = planned.feature.public_schema.as_ref().unwrap_or(&schema);
        public_schema
            .validate()
            .map_err(|_| WfsError::InvalidQuery)?;
        let validation_schema =
            projected_schema(public_schema, planned.feature.properties.as_deref())?;
        let mut execution_query = planned.query.clone();
        execution_query.limit = Some(skip.saturating_add(remaining));
        if execution_query.properties.is_none() {
            execution_query.properties = Some(
                validation_schema
                    .attributes
                    .iter()
                    .map(|attribute| attribute.name.clone())
                    .collect(),
            );
        }
        execution_query
            .validate(&schema)
            .map_err(|_| WfsError::InvalidQuery)?;
        execution_query
            .negotiate(&store.capabilities())
            .map_err(|_| WfsError::InvalidQuery)?;
        let stream = store
            .query(context, execution_query)
            .await
            .map_err(|error| store_error(&error))?;
        let mut stream = BoundedFeatureStream::new(stream, context);
        let mut group_features = Vec::new();
        let mut group_keys = Vec::new();
        while let Some(mut feature) = stream
            .try_next()
            .await
            .map_err(|error| store_error(&error))?
        {
            scanned = scanned.checked_add(1).ok_or(WfsError::ResourceLimit)?;
            if scanned > context.max_features {
                return Err(WfsError::ResourceLimit);
            }
            let key = FeatureLockKey {
                type_name: planned.query.type_name.clone(),
                feature_id: feature.id.clone(),
            };
            if !unique.insert(key.clone()) {
                return Err(WfsError::InvalidQuery);
            }
            feature.id = store_public_feature_id(store, &planned.query.type_name, &feature.id);
            validate_public_feature(
                &mut feature,
                &planned.feature,
                &validation_schema,
                schema.crs,
            )?;
            if skip > 0 {
                skip -= 1;
                continue;
            }
            if remaining == 0 {
                continue;
            }
            group_keys.push(key.clone());
            group_features.push(feature);
            keys.push(key);
            remaining -= 1;
        }
        if !group_features.is_empty() {
            groups.push(GetFeatureWithLockSnapshotGroup {
                feature: planned.feature.clone(),
                schema: validation_schema,
                features: group_features,
                keys: group_keys,
            });
        }
    }
    Ok(GetFeatureWithLockSnapshot { groups, keys })
}

async fn release_token_bounded<L: FeatureLockBackend + ?Sized>(
    manager: &L,
    token: &str,
    owner: &str,
) -> Result<bool, WfsError> {
    const MAX_ATTEMPTS: usize = 3;
    let mut last_error = None;
    for _ in 0..MAX_ATTEMPTS {
        match manager.release_token_checked(token, owner).await {
            Ok(released) => return Ok(released),
            Err(error) => last_error = Some(error),
        }
    }
    Err(last_error.unwrap_or(WfsError::InvalidQuery))
}

async fn release_features_bounded<L: FeatureLockBackend + ?Sized>(
    manager: &L,
    token: &str,
    owner: &str,
    features: &[FeatureLockKey],
) -> Result<bool, WfsError> {
    const MAX_ATTEMPTS: usize = 3;
    for attempt in 0..MAX_ATTEMPTS {
        match manager
            .release_features_checked(token, owner, features)
            .await
        {
            Ok(result) => return Ok(result),
            Err(error) if attempt + 1 == MAX_ATTEMPTS => return Err(error),
            Err(_) => {}
        }
    }
    Err(WfsError::InvalidQuery)
}

async fn end_mutation_bounded<L: FeatureLockBackend + ?Sized>(
    manager: &L,
    permit: &FeatureMutationPermit,
) -> Result<(), WfsError> {
    const MAX_ATTEMPTS: usize = 3;
    for attempt in 0..MAX_ATTEMPTS {
        match manager.end_mutation(permit).await {
            Ok(()) => return Ok(()),
            Err(error) if attempt + 1 == MAX_ATTEMPTS => return Err(error),
            Err(_) => {}
        }
    }
    Err(WfsError::InvalidQuery)
}

fn safe_lock_component(value: &str) -> bool {
    value.chars().all(|character| {
        character.is_alphanumeric() || matches!(character, ':' | '_' | '-' | '.' | '@')
    })
}

/// Executes all planned WFS mutations in one datastore transaction.
///
/// Capability checks happen before `begin`, and every failure after `begin` explicitly rolls the
/// transaction back. The caller must still pass through the HTTP write-authorization boundary.
///
/// # Errors
/// Returns a stable query error when the store cannot provide every required atomic capability,
/// a mutation fails, cancellation is observed, rollback fails, or commit cannot be completed.
pub async fn execute_transaction<S: VectorStore + ?Sized>(
    store: &S,
    context: &QueryContext,
    plan: &TransactionPlan,
) -> Result<TransactionSummary, WfsError> {
    execute_transaction_internal(store, context, plan, None, None).await
}

/// Executes a WFS transaction and records immutable feature snapshots after the datastore commit.
///
/// # Errors
/// Returns a stable query error when mutation, history bounds, or commit processing fails.
pub async fn execute_transaction_versioned<S: VectorStore + ?Sized>(
    store: &S,
    versions: &FeatureVersionManager,
    context: &QueryContext,
    plan: &TransactionPlan,
) -> Result<TransactionSummary, WfsError> {
    execute_transaction_internal(store, context, plan, None, Some(versions)).await
}

/// Executes a transaction while enforcing active owner-bound feature leases.
///
/// Update and delete targets are resolved inside the datastore transaction before any mutation.
/// A supplied token must own every target; without a token no target may have an active lease.
/// After a successful commit, `releaseAction=ALL` releases the supplied token.
/// If immediate release cannot be confirmed, the successful commit is returned
/// with `lock_release_deferred=true`; the bounded durable lease remains
/// fail-closed until expiry instead of inviting a duplicate client retry.
///
/// # Errors
/// Returns a stable query error for capability, target resolution, lease authorization, mutation,
/// rollback, or commit failures. Post-commit release failure is reported in the summary.
pub async fn execute_transaction_with_locks<S: VectorStore + ?Sized>(
    store: &S,
    locks: &dyn FeatureLockBackend,
    context: &QueryContext,
    owner: &str,
    plan: &TransactionPlan,
) -> Result<TransactionSummary, WfsError> {
    if owner.is_empty() || !safe_lock_component(owner) {
        return Err(WfsError::InvalidQuery);
    }
    execute_transaction_internal(store, context, plan, Some((locks, owner)), None).await
}

/// Executes a versioned transaction while enforcing owner-bound locks.
///
/// # Errors
/// Returns a stable error for lease, mutation, history, rollback, or commit failures.
pub async fn execute_transaction_versioned_with_locks<S: VectorStore + ?Sized>(
    store: &S,
    locks: &dyn FeatureLockBackend,
    versions: &FeatureVersionManager,
    context: &QueryContext,
    owner: &str,
    plan: &TransactionPlan,
) -> Result<TransactionSummary, WfsError> {
    if owner.is_empty() || !safe_lock_component(owner) {
        return Err(WfsError::InvalidQuery);
    }
    execute_transaction_internal(store, context, plan, Some((locks, owner)), Some(versions)).await
}

#[derive(Clone, Debug)]
enum PendingVersionMutation {
    Insert {
        type_name: String,
        feature: Feature,
    },
    Update {
        type_name: String,
        before: Feature,
        after: Feature,
    },
    Replace {
        type_name: String,
        before: Feature,
        after: Feature,
    },
    Delete {
        type_name: String,
        before: Feature,
    },
}

#[allow(
    clippy::too_many_lines,
    reason = "one transaction loop preserves the explicit rollback and post-commit boundaries"
)]
async fn execute_transaction_internal<S: VectorStore + ?Sized>(
    store: &S,
    context: &QueryContext,
    plan: &TransactionPlan,
    lock_authorization: Option<(&dyn FeatureLockBackend, &str)>,
    versions: Option<&FeatureVersionManager>,
) -> Result<TransactionSummary, WfsError> {
    transaction_handles::validate_plan(plan)?;
    // Existing recovery keys are global to one writable backend. Do not partition
    // their uniqueness by silently selecting a different database for the same key.
    if context.edit_intent.is_some()
        && !context.edit_target_bound
        && !store
            .transaction_capabilities(&[])
            .is_ok_and(|caps| caps.supports(Capability::Transactions))
    {
        return Err(WfsError::InvalidParameter("EDIT_TARGET"));
    }
    if plan.operations.is_empty() {
        let (Some((locks, owner)), Some(lock_id)) = (lock_authorization, plan.lock_id.as_deref())
        else {
            return Err(WfsError::InvalidQuery);
        };
        if plan.release_action != LockAction::All {
            return Err(WfsError::InvalidQuery);
        }
        let summary = TransactionSummary {
            handles: plan.handles.clone(),
            ..TransactionSummary::default()
        };
        transaction_handles::check_before_commit(&summary, plan, false)?;
        return match release_token_bounded(locks, lock_id, owner).await {
            Ok(true) => Ok(summary),
            Err(WfsError::StoreUnavailable) => Err(WfsError::StoreUnavailable),
            Ok(false) | Err(_) => Err(WfsError::LockHasExpired),
        };
    }
    if plan.lock_id.is_some() && lock_authorization.is_none() {
        return Err(WfsError::InvalidQuery);
    }
    let targets = plan.target_types();
    let capabilities = store
        .transaction_capabilities(&targets)
        .map_err(|_| WfsError::InvalidQuery)?;
    if !capabilities.supports(Capability::Transactions)
        || plan.operations.iter().any(|operation| match operation {
            TransactionOperation::Insert { .. } => !capabilities.supports(Capability::Insert),
            TransactionOperation::Update { .. } => !capabilities.supports(Capability::Update),
            TransactionOperation::Delete { .. } => !capabilities.supports(Capability::Delete),
            TransactionOperation::Replace { .. } => {
                !capabilities.supports(Capability::Delete)
                    || !capabilities.supports(Capability::Insert)
            }
        })
    {
        return Err(WfsError::InvalidQuery);
    }
    let mut transaction = store
        .begin_for_types(context, TransactionMode::ReadWrite, &targets)
        .await
        .map_err(edit_error)?;
    if let Some(intent) = &context.edit_intent {
        let claim = transaction.claim_edit(intent).await;
        match claim {
            Ok(Some(receipt)) => {
                transaction.rollback().await.map_err(edit_error)?;
                if receipt.scope != intent.scope {
                    return Err(WfsError::InvalidParameter("EDIT_SCOPE"));
                }
                if receipt.digest != intent.digest {
                    return Err(WfsError::InvalidParameter("EDIT_DIGEST"));
                }
                let mut summary: TransactionSummary =
                    serde_json::from_str(&receipt.result).map_err(|_| WfsError::InvalidQuery)?;
                if let (Some((locks, owner)), Some(token)) =
                    (lock_authorization, plan.lock_id.as_deref())
                    && !matches!(release_token_bounded(locks, token, owner).await, Ok(true))
                {
                    summary.lock_release_deferred = true;
                }
                return Ok(summary);
            }
            Ok(None) => {}
            Err(error) => {
                let _ = transaction.rollback().await;
                return Err(edit_error(error));
            }
        }
    }
    if let Err(error) = transaction_handles::validate_plan_budget(plan) {
        transaction.rollback().await.map_err(edit_error)?;
        return Err(error);
    }
    let mutation_permit = match begin_transaction_mutation_permit(
        transaction.as_mut(),
        context,
        plan,
        lock_authorization,
    )
    .await
    {
        Ok(permit) => permit,
        Err(error) => {
            transaction.rollback().await.map_err(edit_error)?;
            return Err(error);
        }
    };
    let mut summary = TransactionSummary {
        handles: plan.handles.clone(),
        ..TransactionSummary::default()
    };
    let mut version_mutations = Vec::new();
    let mut inserted_version_targets = Vec::<(String, Vec<String>)>::new();
    for operation in &plan.operations {
        let result: Result<(), WfsError> = match operation {
            TransactionOperation::Insert {
                type_name,
                features,
                identity,
            } => transaction
                .insert(
                    &QueryContext {
                        insert_identity: *identity,
                        ..context.clone()
                    },
                    type_name,
                    features.clone(),
                )
                .await
                .and_then(|ids| {
                    // The published type prefix is part of the identifier budget.
                    // Reject before commit even when the backend's native ID fits.
                    if ids.len() != features.len()
                        || !inserted_identifiers_fit(store, type_name, &ids)
                    {
                        return Err(tastegeo_datastore_api::StoreError::InvalidFeature);
                    }
                    summary.inserted = summary
                        .inserted
                        .saturating_add(u64::try_from(ids.len()).unwrap_or(u64::MAX));
                    // Ids as GetFeature shows them (`type.id`), so a later filter finds them.
                    summary.inserted_ids.extend(
                        ids.iter()
                            .map(|id| store_public_feature_id(store, type_name, id)),
                    );
                    if versions.is_some() {
                        inserted_version_targets.push((type_name.clone(), ids.clone()));
                        for (index, id) in ids.into_iter().enumerate() {
                            let mut feature =
                                features.get(index).cloned().unwrap_or_else(|| Feature {
                                    id: id.clone(),
                                    values: std::collections::BTreeMap::default(),
                                });
                            feature.id = id;
                            version_mutations.push(PendingVersionMutation::Insert {
                                type_name: type_name.clone(),
                                feature,
                            });
                        }
                    }
                    Ok(())
                })
                .map_err(edit_error),
            TransactionOperation::Update { query, values } => {
                let before = if versions.is_some() {
                    transaction_features(transaction.as_mut(), context, query).await
                } else {
                    Ok(Vec::new())
                };
                match before {
                    Err(error) => Err(error),
                    Ok(before) if before.is_empty() => {
                        let retired = versions.and_then(|manager| {
                            manager.retired_snapshot_for_explicit_mutation(query)
                        });
                        if let Some(original) = retired {
                            let mut after = original.clone();
                            after.values.extend(values.clone());
                            transaction
                                .insert(context, &query.type_name, vec![after.clone()])
                                .await
                                .map_err(edit_error)
                                .and_then(|ids| {
                                    if ids.len() != 1
                                        || !inserted_identifiers_fit(store, &query.type_name, &ids)
                                    {
                                        return Err(WfsError::InvalidQuery);
                                    }
                                    after.id.clone_from(&ids[0]);
                                    summary.updated = summary.updated.saturating_add(1);
                                    version_mutations.push(PendingVersionMutation::Update {
                                        type_name: query.type_name.clone(),
                                        before: original,
                                        after,
                                    });
                                    Ok(())
                                })
                        } else {
                            transaction
                                .update(context, query.clone(), values.clone())
                                .await
                                .map(|count| {
                                    summary.updated = summary.updated.saturating_add(count);
                                })
                                .map_err(edit_error)
                        }
                    }
                    Ok(before) => transaction
                        .update(context, query.clone(), values.clone())
                        .await
                        .map_err(edit_error)
                        .and_then(|count| {
                            if usize::try_from(count).ok() != Some(before.len()) {
                                return Err(WfsError::InvalidQuery);
                            }
                            summary.updated = summary.updated.saturating_add(count);
                            for mut after in before {
                                let original = after.clone();
                                after.values.extend(values.clone());
                                version_mutations.push(PendingVersionMutation::Update {
                                    type_name: query.type_name.clone(),
                                    before: original,
                                    after,
                                });
                            }
                            Ok(())
                        }),
                }
            }
            TransactionOperation::Delete { query } => {
                let before = if versions.is_some() {
                    transaction_features(transaction.as_mut(), context, query).await
                } else {
                    Ok(Vec::new())
                };
                match before {
                    Err(error) => Err(error),
                    Ok(before) => transaction
                        .delete(context, query.clone())
                        .await
                        .map(|count| {
                            summary.deleted = summary.deleted.saturating_add(count);
                            version_mutations.extend(before.into_iter().map(|before| {
                                PendingVersionMutation::Delete {
                                    type_name: query.type_name.clone(),
                                    before,
                                }
                            }));
                        })
                        .map_err(edit_error),
                }
            }
            TransactionOperation::Replace {
                query,
                type_name,
                feature,
                gml_identifier,
            } => match transaction_features(transaction.as_mut(), context, query).await {
                Err(error) => Err(error),
                Ok(before) if before.is_empty() => {
                    let retired = versions
                        .and_then(|manager| manager.retired_snapshot_for_explicit_mutation(query));
                    if let Some(original) = retired {
                        transaction
                            .insert(context, type_name, vec![feature.clone()])
                            .await
                            .map_err(edit_error)
                            .and_then(|ids| {
                                if ids.len() != 1 {
                                    return Err(WfsError::InvalidQuery);
                                }
                                let mut after = feature.clone();
                                after.id.clone_from(&ids[0]);
                                if let Some(identifier) = gml_identifier {
                                    after.values.insert(
                                        HISTORY_GML_IDENTIFIER.to_owned(),
                                        Value::String(identifier.clone()),
                                    );
                                }
                                summary.replaced = summary.replaced.saturating_add(1);
                                version_mutations.push(PendingVersionMutation::Replace {
                                    type_name: type_name.clone(),
                                    before: original,
                                    after,
                                });
                                Ok(())
                            })
                    } else {
                        Err(WfsError::InvalidQuery)
                    }
                }
                Ok(before) if before.len() != 1 => Err(WfsError::InvalidQuery),
                Ok(before) => match transaction.delete(context, query.clone()).await {
                    Ok(1) => transaction
                        .insert(context, type_name, vec![feature.clone()])
                        .await
                        .map_err(edit_error)
                        .and_then(|ids| {
                            if ids.len() != 1 || !inserted_identifiers_fit(store, type_name, &ids) {
                                return Err(WfsError::InvalidQuery);
                            }
                            let mut after = feature.clone();
                            after.id.clone_from(&ids[0]);
                            if let Some(identifier) = gml_identifier {
                                after.values.insert(
                                    HISTORY_GML_IDENTIFIER.to_owned(),
                                    Value::String(identifier.clone()),
                                );
                            }
                            summary.replaced = summary.replaced.saturating_add(1);
                            version_mutations.push(PendingVersionMutation::Replace {
                                type_name: type_name.clone(),
                                before: before[0].clone(),
                                after,
                            });
                            Ok(())
                        }),
                    Ok(_) => Err(WfsError::InvalidQuery),
                    Err(error) => Err(edit_error(error)),
                },
            },
        };
        if let Err(error) = result {
            let rollback_result = transaction.rollback().await;
            let permit_result = match (lock_authorization, mutation_permit.as_ref()) {
                (Some((locks, _)), Some(guard)) => end_mutation_bounded(locks, &guard.permit).await,
                _ => Ok(()),
            };
            return Err(match (error, rollback_result, permit_result) {
                (WfsError::StoreUnavailable, ..) => WfsError::StoreUnavailable,
                _ => WfsError::InvalidQuery,
            });
        }
    }
    if let Err(error) = transaction_handles::check_before_commit(
        &summary,
        plan,
        versions.is_some() && context.edit_intent.is_none(),
    ) {
        let rollback_result = transaction.rollback().await;
        let permit_result = match (lock_authorization, mutation_permit.as_ref()) {
            (Some((locks, _)), Some(guard)) => end_mutation_bounded(locks, &guard.permit).await,
            _ => Ok(()),
        };
        if rollback_result.is_err() || permit_result.is_err() {
            return Err(WfsError::InvalidQuery);
        }
        return Err(error);
    }
    if let Some(intent) = &context.edit_intent {
        let result = serde_json::to_string(&summary).map_err(|_| WfsError::InvalidQuery)?;
        if let Err(error) = transaction.record_edit(intent, &result).await {
            let _ = transaction.rollback().await;
            if let (Some((locks, _)), Some(guard)) = (lock_authorization, mutation_permit.as_ref())
            {
                let _ = end_mutation_bounded(locks, &guard.permit).await;
            }
            return Err(edit_error(error));
        }
    }
    if transaction.commit().await.is_err() {
        if let (Some((locks, _)), Some(guard)) = (lock_authorization, mutation_permit.as_ref()) {
            let _ = end_mutation_bounded(locks, &guard.permit).await;
        }
        return Err(WfsError::InvalidQuery);
    }
    summary.edited = edited_extents(plan, mutation_permit.as_ref());
    if let Some(versions) = versions {
        versions.apply(version_mutations)?;
        // Recoverable replies use only the summary committed with the data.
        // Post-commit history annotations cannot be part of that durable result.
        if context.edit_intent.is_none() {
            append_version_results(versions, plan, &inserted_version_targets, &mut summary);
        }
    }
    if let (Some((locks, _)), Some(guard)) = (lock_authorization, mutation_permit.as_ref())
        && end_mutation_bounded(locks, &guard.permit).await.is_err()
    {
        summary.mutation_permit_release_deferred = true;
    }
    release_transaction_locks(
        lock_authorization,
        plan,
        mutation_permit.as_ref(),
        &mut summary,
    )
    .await;
    Ok(summary)
}

fn extend_extent<'a>(extent: &mut Option<Envelope>, values: impl IntoIterator<Item = &'a Value>) {
    for value in values {
        if let Value::Geometry(geometry) = value
            && let Some(next) = geometry.envelope()
        {
            *extent = Some(extent.map_or(next, |extent| {
                extent
                    .expand(next.min_x, next.min_y)
                    .expand(next.max_x, next.max_y)
            }));
        }
    }
}

/// See [`TransactionSummary::edited`].
fn edited_extents(
    plan: &TransactionPlan,
    permit: Option<&TransactionMutationPermit>,
) -> std::collections::BTreeMap<String, Envelope> {
    let mut extents = permit
        .map(|permit| permit.extents.clone())
        .unwrap_or_default();
    let mut unread = std::collections::BTreeSet::new();
    for operation in &plan.operations {
        let (type_name, replaces) = match operation {
            TransactionOperation::Insert {
                type_name,
                features,
                ..
            } => {
                let extent = extents.entry(type_name.clone()).or_default();
                for feature in features {
                    extend_extent(extent, feature.values.values());
                }
                (type_name, false)
            }
            TransactionOperation::Update { query, values } => {
                extend_extent(
                    extents.entry(query.type_name.clone()).or_default(),
                    values.values(),
                );
                (&query.type_name, true)
            }
            TransactionOperation::Replace {
                type_name, feature, ..
            } => {
                extend_extent(
                    extents.entry(type_name.clone()).or_default(),
                    feature.values.values(),
                );
                (type_name, true)
            }
            TransactionOperation::Delete { query } => (&query.type_name, true),
        };
        if replaces && permit.is_none() {
            unread.insert(type_name.clone());
        }
    }
    extents
        .into_iter()
        .filter(|(type_name, _)| !unread.contains(type_name))
        .filter_map(|(type_name, extent)| Some((type_name, extent?)))
        .collect()
}

fn inserted_identifiers_fit<S: VectorStore + ?Sized>(
    store: &S,
    type_name: &str,
    ids: &[String],
) -> bool {
    ids.iter().all(|id| {
        let public = store_public_feature_id(store, type_name, id);
        !id.is_empty() && public.len() <= 512
    })
}

async fn transaction_features(
    transaction: &mut dyn tastegeo_datastore_api::Transaction,
    context: &QueryContext,
    query: &Query,
) -> Result<Vec<Feature>, WfsError> {
    let stream = transaction
        .query(context, query.clone())
        .await
        .map_err(edit_error)?;
    let mut stream = BoundedFeatureStream::new(stream, context);
    let mut features = Vec::new();
    while let Some(feature) = stream.try_next().await.map_err(edit_error)? {
        features.push(feature);
    }
    Ok(features)
}

async fn release_transaction_locks(
    lock_authorization: Option<(&dyn FeatureLockBackend, &str)>,
    plan: &TransactionPlan,
    guard: Option<&TransactionMutationPermit>,
    summary: &mut TransactionSummary,
) {
    let (Some((locks, owner)), Some(lock_id), Some(guard)) =
        (lock_authorization, plan.lock_id.as_deref(), guard)
    else {
        return;
    };
    let released = match plan.release_action {
        LockAction::All => release_token_bounded(locks, lock_id, owner).await,
        LockAction::Some if guard.keys.is_empty() => Ok(true),
        LockAction::Some => release_features_bounded(locks, lock_id, owner, &guard.keys).await,
    };
    if !matches!(released, Ok(true)) {
        summary.lock_release_deferred = true;
    }
}

async fn begin_transaction_mutation_permit(
    transaction: &mut dyn tastegeo_datastore_api::Transaction,
    context: &QueryContext,
    plan: &TransactionPlan,
    lock_authorization: Option<(&dyn FeatureLockBackend, &str)>,
) -> Result<Option<TransactionMutationPermit>, WfsError> {
    let Some((locks, owner)) = lock_authorization else {
        return Ok(None);
    };
    let (keys, extents) = transaction_mutation_keys(transaction, context, plan).await?;
    let permit = locks
        .begin_mutation(
            plan.lock_id.as_deref(),
            owner,
            &keys,
            MUTATION_PERMIT_DURATION,
        )
        .await?;
    Ok(Some(TransactionMutationPermit {
        permit,
        keys,
        extents,
    }))
}

async fn transaction_mutation_keys(
    transaction: &mut dyn tastegeo_datastore_api::Transaction,
    context: &QueryContext,
    plan: &TransactionPlan,
) -> Result<(Vec<FeatureLockKey>, ExtentsByType), WfsError> {
    let mut keys = std::collections::BTreeSet::new();
    let mut extents = ExtentsByType::new();
    for operation in &plan.operations {
        let query = match operation {
            TransactionOperation::Update { query, .. }
            | TransactionOperation::Delete { query }
            | TransactionOperation::Replace { query, .. } => query,
            TransactionOperation::Insert { .. } => continue,
        };
        let stream = transaction
            .query(context, query.clone())
            .await
            .map_err(edit_error)?;
        let mut stream = BoundedFeatureStream::new(stream, context);
        while let Some(feature) = stream.try_next().await.map_err(edit_error)? {
            extend_extent(
                extents.entry(query.type_name.clone()).or_default(),
                feature.values.values(),
            );
            let key = FeatureLockKey {
                type_name: query.type_name.clone(),
                feature_id: feature.id,
            };
            keys.insert(key);
            if keys.len() > usize::try_from(context.max_features).unwrap_or(usize::MAX) {
                return Err(WfsError::InvalidQuery);
            }
        }
    }
    Ok((keys.into_iter().collect(), extents))
}

impl WfsCatalog {
    /// Validates published names, namespace URIs, schemas, and uniqueness.
    ///
    /// # Errors
    ///
    /// Returns an invalid-catalog error when public metadata is unsafe or inconsistent.
    pub fn validate(&self) -> Result<(), WfsError> {
        if self.title.trim().is_empty()
            || self.title.len() > 1024
            || self.abstract_text.len() > 16 * 1024
            || self.title.chars().any(char::is_control)
            || self.abstract_text.chars().any(unsafe_in_text)
        {
            return Err(WfsError::InvalidCatalog);
        }
        if self.keywords.len() > 64
            || self.keywords.iter().any(|keyword| {
                keyword.trim().is_empty()
                    || keyword.len() > 1024
                    || keyword.chars().any(char::is_control)
            })
            || self.provider.as_ref().is_some_and(|provider| {
                [
                    (&provider.name, 1024),
                    (&provider.individual_name, 1024),
                    (&provider.position_name, 1024),
                    (&provider.voice, 256),
                    (&provider.facsimile, 256),
                    (&provider.delivery_point, 2048),
                    (&provider.city, 1024),
                    (&provider.administrative_area, 1024),
                    (&provider.postal_code, 256),
                    (&provider.country, 1024),
                    (&provider.email, 1024),
                ]
                .iter()
                .any(|(value, limit)| value.len() > *limit || value.chars().any(char::is_control))
            })
        {
            return Err(WfsError::InvalidCatalog);
        }
        let mut names = std::collections::BTreeSet::new();
        let mut prefixes = std::collections::BTreeSet::new();
        for namespace in &self.namespace_imports {
            if namespace.prefix.is_empty()
                || namespace.prefix.len() > 128
                || namespace.namespace_uri.is_empty()
                || namespace.namespace_uri.len() > 2048
                || namespace.type_names.is_empty()
                || namespace.type_names.len() > 1024
                || namespace
                    .type_names
                    .iter()
                    .any(|name| name.len() > 256 || !valid_public_qname(name))
                || !valid_xml_ncname(&namespace.prefix)
                || reserved_schema_prefix(&namespace.prefix)
                || namespace.namespace_uri.chars().any(char::is_control)
                || !prefixes.insert(namespace.prefix.as_str())
            {
                return Err(WfsError::InvalidCatalog);
            }
        }
        for feature_type in &self.feature_types {
            if feature_type.name.is_empty()
                || feature_type.name.len() > 256
                || feature_type.title.is_empty()
                || feature_type.title.len() > 1024
                || feature_type.abstract_text.as_ref().is_some_and(|value| {
                    value.is_empty() || value.len() > 4096 || value.chars().any(unsafe_in_text)
                })
                || feature_type.keywords.len() > 64
                || feature_type.keywords.iter().any(|value| {
                    value.is_empty() || value.len() > 1024 || value.chars().any(char::is_control)
                })
                || feature_type
                    .wgs84_bounds
                    .is_some_and(|(min_x, min_y, max_x, max_y)| {
                        !min_x.is_finite()
                            || !min_y.is_finite()
                            || !max_x.is_finite()
                            || !max_y.is_finite()
                            || min_x > max_x
                            || min_y > max_y
                    })
                || feature_type.namespace_uri.is_empty()
                || feature_type.namespace_uri.len() > 2048
                || !names.insert(feature_type.name.as_str())
                || !valid_public_qname(&feature_type.name)
                || !valid_public_qname(&feature_type.schema.name)
                || feature_type
                    .schema
                    .attributes
                    .iter()
                    .any(|attribute| !valid_xml_ncname(&attribute.name))
                || feature_type.schema.validate().is_err()
            {
                return Err(WfsError::InvalidCatalog);
            }
        }
        Ok(())
    }
}

/// Control characters XML text cannot carry; an abstract may have several lines.
fn unsafe_in_text(character: char) -> bool {
    character.is_control() && !matches!(character, '\t' | '\n' | '\r')
}

fn valid_xml_ncname(value: &str) -> bool {
    let mut characters = value.chars();
    characters
        .next()
        .is_some_and(|character| character == '_' || character.is_alphabetic())
        && characters
            .all(|character| character.is_alphanumeric() || matches!(character, '_' | '-' | '.'))
}

fn valid_public_qname(value: &str) -> bool {
    let mut components = value.split(':');
    let first = components.next().unwrap_or_default();
    let second = components.next();
    components.next().is_none() && valid_xml_ncname(first) && second.is_none_or(valid_xml_ncname)
}

fn reserved_schema_prefix(prefix: &str) -> bool {
    ["xml", "xmlns", "xsd", "gml", "wfs", "xsi"]
        .iter()
        .any(|reserved| prefix.eq_ignore_ascii_case(reserved))
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum WfsError {
    #[error("request is not a supported WFS operation")]
    InvalidOperation,
    #[error("WFS version is unsupported")]
    UnsupportedVersion,
    #[error("WFS parameter is missing or repeated: {0}")]
    InvalidParameter(&'static str),
    #[error("{first} and {second} both specified but are mutually exclusive")]
    ConflictingSelectors {
        first: &'static str,
        second: &'static str,
        operation: &'static str,
    },
    #[error("stored query identifier already exists: {0}")]
    DuplicateStoredQueryId(String),
    #[error("required WFS parameter is missing: {0}")]
    MissingParameter(&'static str),
    #[error("published feature type is unknown")]
    UnknownType,
    #[error("No such attribute: {0}")]
    NoSuchAttribute(String),
    #[error("Illegal property name: {property} for feature type {type_name}")]
    IllegalSortProperty { property: String, type_name: String },
    #[error("no feature matching the requested id was found")]
    FeatureNotFound,
    #[error("Could not find feature with specified id")]
    StoredQueryFeatureNotFound,
    #[error("WFS catalog is invalid")]
    InvalidCatalog,
    #[error("WFS response exceeds the configured limit")]
    OutputLimit,
    #[error("WFS query or feature stream is invalid")]
    InvalidQuery,
    #[error("The data store is unavailable for now")]
    StoreUnavailable,
    #[error("indexed feature record is unavailable")]
    UnavailableFeatureRecord,
    #[error("WFS query exceeds the configured resource limit")]
    ResourceLimit,
    #[error("CQL filter syntax is invalid")]
    InvalidCql,
    #[error("WFS filter syntax is invalid")]
    InvalidFilter,
    #[error("not every requested feature could be locked")]
    CannotLockAllFeatures,
    #[error("the requested lock is missing, foreign, or expired")]
    LockHasExpired,
    #[error("the WFS 2.0.2 operation combines mutually exclusive request members")]
    OperationParsingFailed,
}

fn store_error(error: &StoreError) -> WfsError {
    match error {
        StoreError::FeatureLimitExceeded
        | StoreError::ScanLimitExceeded
        | StoreError::RasterLimitExceeded => WfsError::ResourceLimit,
        StoreError::UnavailableFeatureRecord => WfsError::UnavailableFeatureRecord,
        StoreError::Unavailable => WfsError::StoreUnavailable,
        _ => WfsError::InvalidQuery,
    }
}

/// Of a transaction's statements before its commit.
#[allow(clippy::needless_pass_by_value)] // for `map_err`
fn edit_error(error: StoreError) -> WfsError {
    match error {
        StoreError::Unavailable => WfsError::StoreUnavailable,
        _ => WfsError::InvalidQuery,
    }
}

fn schema_store_error(error: &StoreError) -> WfsError {
    if matches!(error, StoreError::TypeNotFound) {
        WfsError::UnknownType
    } else {
        store_error(error)
    }
}

struct XmlAdHocQuery {
    type_name: String,
    aliases: Option<String>,
    srs_name: Option<String>,
    properties: Vec<String>,
    filter_xml: Option<String>,
    sort_entries: Vec<String>,
}

/// Parses the bounded XML encoding of the core WFS read operations into the
/// same request context used by KVP requests.
///
/// The core XML profile accepts root attributes plus 1..32 `Query` elements containing
/// query-local projection elements, one bounded FES `Filter`, and `SortBy`.
/// Unknown executable children are rejected instead of being silently ignored.
///
/// # Errors
///
/// Returns a stable request error for malformed XML, entities, unsupported
/// elements, duplicate values, or an input exceeding `max_input_bytes`.
#[allow(clippy::too_many_lines)]
pub fn request_context_from_xml(
    request_id: String,
    input: &[u8],
    max_input_bytes: usize,
) -> Result<RequestContext, WfsError> {
    if input.is_empty() || input.len() > max_input_bytes || contains_xml_declaration_hazard(input) {
        return Err(WfsError::InvalidQuery);
    }
    if let Some(context) = mutation_request_context(&request_id, input)? {
        return Ok(context);
    }
    let mut reader = Reader::from_reader(input);
    reader.config_mut().trim_text(true);
    let mut root: Option<String> = None;
    let mut root_attributes = Vec::<(String, String)>::new();
    let mut xml_namespaces = std::collections::BTreeMap::<String, String>::new();
    let mut type_name: Option<String> = None;
    let mut aliases: Option<String> = None;
    let mut srs_name: Option<String> = None;
    let mut properties = Vec::<String>::new();
    let mut described_type_names = Vec::<String>::new();
    let mut stored_query_ids = Vec::<String>::new();
    let mut accepted_versions = Vec::<String>::new();
    let mut requested_sections = Vec::<String>::new();
    let mut get_feature_stored_query_id: Option<String> = None;
    let mut get_feature_stored_parameter_name: Option<String> = None;
    let mut get_feature_stored_parameters = std::collections::BTreeMap::<String, String>::new();
    let mut text_target: Option<String> = None;
    let mut text_value = String::new();
    let mut filter_writer: Option<Writer<Vec<u8>>> = None;
    let mut filter_xml: Option<String> = None;
    let mut sort_property: Option<String> = None;
    let mut sort_order: Option<String> = None;
    let mut sort_entries = Vec::<String>::new();
    let mut filter_seen = false;
    let mut sort_seen = false;
    let mut completed_queries = Vec::<XmlAdHocQuery>::new();
    let mut depth = 0_usize;
    let mut query_count = 0_usize;
    loop {
        let event = reader
            .read_event()
            .map_err(|_| WfsError::InvalidQuery)?
            .into_owned();
        if let Some(writer) = &mut filter_writer {
            match event {
                Event::Start(element) => {
                    depth = depth.checked_add(1).ok_or(WfsError::InvalidQuery)?;
                    if depth > 16 {
                        return Err(WfsError::InvalidQuery);
                    }
                    writer
                        .write_event(Event::Start(element))
                        .map_err(|_| WfsError::InvalidQuery)?;
                }
                Event::Empty(element) => {
                    writer
                        .write_event(Event::Empty(element))
                        .map_err(|_| WfsError::InvalidQuery)?;
                }
                Event::Text(text) => writer
                    .write_event(Event::Text(text))
                    .map_err(|_| WfsError::InvalidQuery)?,
                Event::CData(text) => writer
                    .write_event(Event::CData(text))
                    .map_err(|_| WfsError::InvalidQuery)?,
                Event::GeneralRef(reference) => writer
                    .write_event(Event::GeneralRef(reference))
                    .map_err(|_| WfsError::InvalidQuery)?,
                Event::Comment(comment) => writer
                    .write_event(Event::Comment(comment))
                    .map_err(|_| WfsError::InvalidQuery)?,
                Event::End(element) => {
                    writer
                        .write_event(Event::End(element))
                        .map_err(|_| WfsError::InvalidQuery)?;
                    if depth == 3 {
                        let bytes = filter_writer
                            .take()
                            .ok_or(WfsError::InvalidQuery)?
                            .into_inner();
                        parse_filter_xml(&bytes, FilterLimits::default())
                            .map_err(|_| WfsError::InvalidQuery)?;
                        filter_xml =
                            Some(String::from_utf8(bytes).map_err(|_| WfsError::InvalidQuery)?);
                    }
                    depth = depth.checked_sub(1).ok_or(WfsError::InvalidQuery)?;
                }
                Event::Decl(_) | Event::PI(_) | Event::DocType(_) | Event::Eof => {
                    return Err(WfsError::InvalidQuery);
                }
            }
            continue;
        }
        match event {
            Event::Start(element) => {
                depth = depth.checked_add(1).ok_or(WfsError::InvalidQuery)?;
                if depth > 16 {
                    return Err(WfsError::InvalidQuery);
                }
                let name = local_xml_name(element.name().as_ref())?;
                if depth == 1 {
                    if !matches!(
                        name.as_str(),
                        "GetFeature"
                            | "GetPropertyValue"
                            | "DescribeFeatureType"
                            | "GetCapabilities"
                            | "ListStoredQueries"
                            | "DescribeStoredQueries"
                    ) {
                        return Err(WfsError::InvalidOperation);
                    }
                    root = Some(name);
                    for attribute in element.attributes() {
                        let attribute = attribute.map_err(|_| WfsError::InvalidQuery)?;
                        let raw_key = raw_xml_name(attribute.key.as_ref())?;
                        let key = local_xml_name(attribute.key.as_ref())?;
                        let value = attribute
                            .decoded_and_normalized_value(
                                quick_xml::XmlVersion::Implicit1_0,
                                reader.decoder(),
                            )
                            .map_err(|_| WfsError::InvalidQuery)?
                            .into_owned();
                        if record_xml_namespace(&mut xml_namespaces, raw_key, &value)? {
                            continue;
                        }
                        root_attributes.push((key, value));
                    }
                } else if depth == 2 && name == "StoredQuery" {
                    if root.as_deref() != Some("GetFeature")
                        || query_count != 0
                        || get_feature_stored_query_id.is_some()
                    {
                        return Err(WfsError::InvalidQuery);
                    }
                    for attribute in element.attributes() {
                        let attribute = attribute.map_err(|_| WfsError::InvalidQuery)?;
                        let key = local_xml_name(attribute.key.as_ref())?;
                        let value = attribute
                            .decoded_and_normalized_value(
                                quick_xml::XmlVersion::Implicit1_0,
                                reader.decoder(),
                            )
                            .map_err(|_| WfsError::InvalidQuery)?
                            .into_owned();
                        if key != "id" || get_feature_stored_query_id.replace(value).is_some() {
                            return Err(WfsError::InvalidParameter("STOREDQUERY_ID"));
                        }
                    }
                    if get_feature_stored_query_id.is_none() {
                        return Err(WfsError::InvalidParameter("STOREDQUERY_ID"));
                    }
                } else if depth == 2 && name == "StoredQueryId" {
                    if root.as_deref() != Some("DescribeStoredQueries") {
                        return Err(WfsError::InvalidQuery);
                    }
                    text_target = Some(name);
                    text_value.clear();
                } else if depth == 2
                    && matches!(name.as_str(), "AcceptVersions" | "Sections")
                    && root.as_deref() == Some("GetCapabilities")
                {
                    // OWS common request containers are structural; their bounded text children
                    // are collected below in client preference order.
                } else if depth == 3
                    && ((name == "Version" && accepted_versions.len() < 16)
                        || (name == "Section" && requested_sections.len() < 16))
                    && root.as_deref() == Some("GetCapabilities")
                {
                    text_target = Some(name);
                    text_value.clear();
                } else if depth == 2 && name == "TypeName" {
                    if root.as_deref() != Some("DescribeFeatureType")
                        || described_type_names.len() >= 64
                    {
                        return Err(WfsError::InvalidParameter("TYPENAMES"));
                    }
                    text_target = Some(name);
                    text_value.clear();
                } else if depth == 2 && name == "Query" {
                    query_count += 1;
                    if query_count > 32
                        || get_feature_stored_query_id.is_some()
                        || type_name.is_some()
                    {
                        return Err(WfsError::InvalidParameter("TYPENAMES"));
                    }
                    for attribute in element.attributes() {
                        let attribute = attribute.map_err(|_| WfsError::InvalidQuery)?;
                        let raw_key = raw_xml_name(attribute.key.as_ref())?;
                        let key = local_xml_name(attribute.key.as_ref())?;
                        let value = attribute
                            .decoded_and_normalized_value(
                                quick_xml::XmlVersion::Implicit1_0,
                                reader.decoder(),
                            )
                            .map_err(|_| WfsError::InvalidQuery)?
                            .into_owned();
                        if record_xml_namespace(&mut xml_namespaces, raw_key, &value)? {
                            continue;
                        }
                        if matches!(key.as_str(), "typeNames" | "typeName") {
                            if type_name.replace(value).is_some() {
                                return Err(WfsError::InvalidParameter("TYPENAMES"));
                            }
                        } else if matches!(key.as_str(), "aliases" | "alias") {
                            if aliases.replace(value).is_some() {
                                return Err(WfsError::InvalidParameter("ALIASES"));
                            }
                        } else if key == "srsName" {
                            if srs_name.replace(value).is_some() {
                                return Err(WfsError::InvalidParameter("SRSNAME"));
                            }
                        } else if key == "featureVersion" && value == "ALL" {
                            // WFS 1.1 permits the passive version selector. TasteGeo currently
                            // exposes non-versioned feature types, for which ALL is equivalent to
                            // the sole available version.
                        } else {
                            return Err(WfsError::InvalidQuery);
                        }
                    }
                } else if depth == 3 && name == "Parameter" {
                    if get_feature_stored_query_id.is_none()
                        || get_feature_stored_parameter_name.is_some()
                    {
                        return Err(WfsError::InvalidParameter("STOREDQUERY_ID"));
                    }
                    let mut parameter_name = None;
                    for attribute in element.attributes() {
                        let attribute = attribute.map_err(|_| WfsError::InvalidQuery)?;
                        let key = local_xml_name(attribute.key.as_ref())?;
                        let value = attribute
                            .decoded_and_normalized_value(
                                quick_xml::XmlVersion::Implicit1_0,
                                reader.decoder(),
                            )
                            .map_err(|_| WfsError::InvalidQuery)?
                            .into_owned();
                        if key != "name" || parameter_name.replace(value).is_some() {
                            return Err(WfsError::InvalidParameter("STOREDQUERY_ID"));
                        }
                    }
                    let parameter_name = parameter_name
                        .filter(|name| safe_stored_query_parameter(name))
                        .ok_or(WfsError::InvalidParameter("STOREDQUERY_ID"))?;
                    if get_feature_stored_parameters
                        .keys()
                        .any(|known| known.eq_ignore_ascii_case(&parameter_name))
                    {
                        return Err(WfsError::InvalidParameter("STOREDQUERY_ID"));
                    }
                    get_feature_stored_parameter_name = Some(parameter_name);
                    text_target = Some(name);
                    text_value.clear();
                } else if depth == 3 && matches!(name.as_str(), "PropertyName" | "ValueReference") {
                    text_target = Some(name);
                    text_value.clear();
                } else if depth == 3 && name == "Filter" {
                    if std::mem::replace(&mut filter_seen, true) {
                        return Err(WfsError::InvalidQuery);
                    }
                    if root_attributes
                        .iter()
                        .any(|(key, value)| key == "version" && value == "1.0.0")
                        && !xml_namespaces.contains_key("gml")
                    {
                        // The pinned WFS 1.0 CITE engine serializes some legacy POST bodies with
                        // gml:PropertyName text before the otherwise standard GML declaration on
                        // the geometry literal. Bind only the fixed standard prefix; a later
                        // conflicting declaration is still rejected by record_xml_namespace.
                        xml_namespaces
                            .insert("gml".to_owned(), "http://www.opengis.net/gml".to_owned());
                    }
                    let element = filter_with_inherited_namespaces(element, &xml_namespaces)?;
                    let mut writer = Writer::new(Vec::new());
                    writer
                        .write_event(Event::Start(element))
                        .map_err(|_| WfsError::InvalidQuery)?;
                    filter_writer = Some(writer);
                } else if depth == 3 && name == "SortBy" {
                    if std::mem::replace(&mut sort_seen, true) {
                        return Err(WfsError::InvalidQuery);
                    }
                } else if depth == 4 && sort_seen && name == "SortProperty" {
                    sort_property = None;
                    sort_order = None;
                } else if depth == 5
                    && matches!(
                        name.as_str(),
                        "ValueReference" | "PropertyName" | "Literal" | "SortOrder"
                    )
                {
                    text_target = Some(name);
                    text_value.clear();
                } else {
                    return Err(WfsError::InvalidQuery);
                }
            }
            Event::Text(text) => {
                if text_target.is_some() {
                    let value = text.decode().map_err(|_| WfsError::InvalidQuery)?;
                    if text_value.len().saturating_add(value.len()) > 1024 {
                        return Err(WfsError::InvalidParameter(match text_target.as_deref() {
                            Some("StoredQueryId" | "Parameter") => "STOREDQUERY_ID",
                            Some("TypeName") => "TYPENAMES",
                            _ => "PROPERTYNAME",
                        }));
                    }
                    text_value.push_str(&value);
                } else if !text
                    .decode()
                    .map_err(|_| WfsError::InvalidQuery)?
                    .trim()
                    .is_empty()
                {
                    return Err(WfsError::InvalidQuery);
                }
            }
            Event::End(element) => {
                let name = local_xml_name(element.name().as_ref())?;
                if text_target.as_deref() == Some(name.as_str()) {
                    let value = text_value.trim();
                    if value.is_empty() {
                        return Err(WfsError::InvalidQuery);
                    }
                    if depth == 2 && name == "StoredQueryId" {
                        stored_query_ids.push(value.to_owned());
                    } else if depth == 3 && name == "Version" {
                        accepted_versions.push(value.to_owned());
                    } else if depth == 3 && name == "Section" {
                        requested_sections.push(value.to_owned());
                    } else if depth == 2 && name == "TypeName" {
                        described_type_names.push(value.to_owned());
                    } else if depth == 3 && name == "Parameter" {
                        let parameter_name = get_feature_stored_parameter_name
                            .take()
                            .ok_or(WfsError::InvalidParameter("STOREDQUERY_ID"))?;
                        get_feature_stored_parameters.insert(parameter_name, value.to_owned());
                    } else if depth == 3 {
                        properties.push(value.to_owned());
                    } else if name == "SortOrder" {
                        if sort_order.replace(value.to_owned()).is_some() {
                            return Err(WfsError::InvalidQuery);
                        }
                    } else if depth == 5 && sort_property.replace(value.to_owned()).is_some() {
                        return Err(WfsError::InvalidQuery);
                    }
                    text_target = None;
                    text_value.clear();
                } else if depth == 4 && name == "SortProperty" {
                    let property = sort_property.take().ok_or(WfsError::InvalidQuery)?;
                    let direction = match sort_order.take().as_deref() {
                        None | Some("A" | "ASC") => "A",
                        Some("D" | "DESC") => "D",
                        Some(_) => return Err(WfsError::InvalidQuery),
                    };
                    sort_entries.push(format!("{property} {direction}"));
                } else if depth == 2 && name == "Query" {
                    let query_type = type_name
                        .take()
                        .filter(|value| !value.is_empty())
                        .ok_or(WfsError::InvalidParameter("TYPENAMES"))?;
                    completed_queries.push(XmlAdHocQuery {
                        type_name: query_type,
                        aliases: aliases.take(),
                        srs_name: srs_name.take(),
                        properties: std::mem::take(&mut properties),
                        filter_xml: filter_xml.take(),
                        sort_entries: std::mem::take(&mut sort_entries),
                    });
                    filter_seen = false;
                    sort_seen = false;
                }
                depth = depth.checked_sub(1).ok_or(WfsError::InvalidQuery)?;
            }
            Event::Empty(element) => {
                let name = local_xml_name(element.name().as_ref())?;
                if depth == 0
                    && matches!(
                        name.as_str(),
                        "GetCapabilities"
                            | "DescribeFeatureType"
                            | "ListStoredQueries"
                            | "DescribeStoredQueries"
                    )
                {
                    root = Some(name);
                    for attribute in element.attributes() {
                        let attribute = attribute.map_err(|_| WfsError::InvalidQuery)?;
                        if raw_xml_name(attribute.key.as_ref())?.starts_with("xmlns") {
                            continue;
                        }
                        root_attributes.push((
                            local_xml_name(attribute.key.as_ref())?,
                            attribute
                                .decoded_and_normalized_value(
                                    quick_xml::XmlVersion::Implicit1_0,
                                    reader.decoder(),
                                )
                                .map_err(|_| WfsError::InvalidQuery)?
                                .into_owned(),
                        ));
                    }
                } else if depth == 1
                    && name == "Query"
                    && matches!(root.as_deref(), Some("GetFeature" | "GetPropertyValue"))
                {
                    query_count += 1;
                    if query_count > 32 || get_feature_stored_query_id.is_some() {
                        return Err(WfsError::InvalidParameter("TYPENAMES"));
                    }
                    let mut query_type = None;
                    let mut query_aliases = None;
                    let mut query_srs = None;
                    for attribute in element.attributes() {
                        let attribute = attribute.map_err(|_| WfsError::InvalidQuery)?;
                        let raw_key = raw_xml_name(attribute.key.as_ref())?;
                        let key = local_xml_name(attribute.key.as_ref())?;
                        let value = attribute
                            .decoded_and_normalized_value(
                                quick_xml::XmlVersion::Implicit1_0,
                                reader.decoder(),
                            )
                            .map_err(|_| WfsError::InvalidQuery)?
                            .into_owned();
                        if record_xml_namespace(&mut xml_namespaces, raw_key, &value)? {
                            continue;
                        }
                        if matches!(key.as_str(), "typeNames" | "typeName") {
                            if query_type.replace(value).is_some() {
                                return Err(WfsError::InvalidParameter("TYPENAMES"));
                            }
                        } else if matches!(key.as_str(), "aliases" | "alias") {
                            if query_aliases.replace(value).is_some() {
                                return Err(WfsError::InvalidParameter("ALIASES"));
                            }
                        } else if key == "srsName" {
                            if query_srs.replace(value).is_some() {
                                return Err(WfsError::InvalidParameter("SRSNAME"));
                            }
                        } else if key == "featureVersion" && value == "ALL" {
                            // See the non-empty Query branch above.
                        } else {
                            return Err(WfsError::InvalidQuery);
                        }
                    }
                    completed_queries.push(XmlAdHocQuery {
                        type_name: query_type
                            .filter(|value| !value.is_empty())
                            .ok_or(WfsError::InvalidParameter("TYPENAMES"))?,
                        aliases: query_aliases,
                        srs_name: query_srs,
                        properties: Vec::new(),
                        filter_xml: None,
                        sort_entries: Vec::new(),
                    });
                } else if depth == 1
                    && name == "StoredQuery"
                    && root.as_deref() == Some("GetFeature")
                    && query_count == 0
                    && get_feature_stored_query_id.is_none()
                {
                    for attribute in element.attributes() {
                        let attribute = attribute.map_err(|_| WfsError::InvalidQuery)?;
                        let key = local_xml_name(attribute.key.as_ref())?;
                        let value = attribute
                            .decoded_and_normalized_value(
                                quick_xml::XmlVersion::Implicit1_0,
                                reader.decoder(),
                            )
                            .map_err(|_| WfsError::InvalidQuery)?
                            .into_owned();
                        if key != "id" || get_feature_stored_query_id.replace(value).is_some() {
                            return Err(WfsError::InvalidParameter("STOREDQUERY_ID"));
                        }
                    }
                    if get_feature_stored_query_id.is_none() {
                        return Err(WfsError::InvalidParameter("STOREDQUERY_ID"));
                    }
                } else {
                    return Err(WfsError::InvalidQuery);
                }
            }
            Event::Decl(_) | Event::Comment(_) => {}
            Event::Eof => break,
            Event::CData(_) | Event::PI(_) | Event::DocType(_) | Event::GeneralRef(_) => {
                return Err(WfsError::InvalidQuery);
            }
        }
    }
    if depth != 0 || filter_writer.is_some() {
        return Err(WfsError::InvalidQuery);
    }
    let operation = root.ok_or(WfsError::InvalidQuery)?;
    if matches!(operation.as_str(), "GetFeature" | "GetPropertyValue") {
        let ad_hoc = query_count > 0
            && completed_queries.len() == query_count
            && get_feature_stored_query_id.is_none()
            && get_feature_stored_parameters.is_empty();
        let stored = query_count == 0
            && completed_queries.is_empty()
            && get_feature_stored_query_id.is_some();
        if !ad_hoc && !stored {
            return Err(WfsError::InvalidParameter("TYPENAMES"));
        }
        if operation == "GetPropertyValue"
            && (query_count != 1
                || completed_queries
                    .first()
                    .is_some_and(|query| !query.properties.is_empty()))
        {
            return Err(WfsError::InvalidParameter("TYPENAMES"));
        }
    }
    let mut serializer = form_urlencoded::Serializer::new(String::new());
    serializer.append_pair("SERVICE", "WFS");
    serializer.append_pair("REQUEST", &operation);
    let has_explicit_version = root_attributes.iter().any(|(key, _)| key == "version");
    for (key, value) in root_attributes {
        let parameter = match key.as_str() {
            "service" if value.eq_ignore_ascii_case("WFS") => continue,
            "handle" => continue,
            "version" => "VERSION",
            "acceptVersions" => "ACCEPTVERSIONS",
            "outputFormat" => "OUTPUTFORMAT",
            "resultType" => "RESULTTYPE",
            "count" => "COUNT",
            "maxFeatures" => "MAXFEATURES",
            "startIndex" => "STARTINDEX",
            "formatOptions" if operation == "GetFeature" => "FORMAT_OPTIONS",
            "valueReference" if operation == "GetPropertyValue" => "VALUEREFERENCE",
            "resolve" if matches!(operation.as_str(), "GetFeature" | "GetPropertyValue") => {
                "RESOLVE"
            }
            "resolveDepth" if matches!(operation.as_str(), "GetFeature" | "GetPropertyValue") => {
                "RESOLVEDEPTH"
            }
            "resolveTimeout" if matches!(operation.as_str(), "GetFeature" | "GetPropertyValue") => {
                "RESOLVETIMEOUT"
            }
            _ => return Err(WfsError::InvalidQuery),
        };
        serializer.append_pair(parameter, &value);
    }
    if !has_explicit_version && operation != "GetCapabilities" {
        // The WFS 1.1 XML schema declares version="1.1.0" as its default. XML requests use the
        // schema default; KVP requests are validated independently and never enter this parser.
        serializer.append_pair("VERSION", "1.1.0");
    }
    for (prefix, namespace) in xml_namespaces {
        serializer.append_pair("XMLNS", &format!("{prefix}={namespace}"));
    }
    if completed_queries.len() == 1 {
        let query = completed_queries
            .pop()
            .ok_or(WfsError::InvalidParameter("TYPENAMES"))?;
        serializer.append_pair("TYPENAMES", &query.type_name);
        if let Some(aliases) = query.aliases {
            serializer.append_pair("ALIASES", &aliases);
        }
        if let Some(srs_name) = query.srs_name {
            serializer.append_pair("SRSNAME", &srs_name);
        }
        if !query.properties.is_empty() {
            serializer.append_pair("PROPERTYNAME", &query.properties.join(","));
        }
        if let Some(filter) = query.filter_xml {
            serializer.append_pair("FILTER_XML", &filter);
        }
        if !query.sort_entries.is_empty() {
            serializer.append_pair("SORTBY", &query.sort_entries.join(","));
        }
    } else if !completed_queries.is_empty() {
        if completed_queries
            .iter()
            .any(|query| query.aliases.is_some())
        {
            return Err(WfsError::InvalidParameter("ALIASES"));
        }
        for query in &completed_queries {
            serializer.append_pair("TYPENAMES", &query.type_name);
        }
        if completed_queries
            .iter()
            .any(|query| query.srs_name.is_some())
        {
            for query in &completed_queries {
                serializer.append_pair("SRSNAME", query.srs_name.as_deref().unwrap_or(""));
            }
        }
        if completed_queries
            .iter()
            .any(|query| !query.properties.is_empty())
        {
            for query in &completed_queries {
                serializer.append_pair("PROPERTYNAME", &query.properties.join(","));
            }
        }
        if completed_queries
            .iter()
            .any(|query| query.filter_xml.is_some())
        {
            for query in &completed_queries {
                serializer.append_pair("FILTER_XML", query.filter_xml.as_deref().unwrap_or(""));
            }
        }
        if completed_queries
            .iter()
            .any(|query| !query.sort_entries.is_empty())
        {
            for query in &completed_queries {
                serializer.append_pair("SORTBY", &query.sort_entries.join(","));
            }
        }
    }
    for stored_query_id in stored_query_ids {
        serializer.append_pair("STOREDQUERY_ID", &stored_query_id);
    }
    if !accepted_versions.is_empty() {
        serializer.append_pair("ACCEPTVERSIONS", &accepted_versions.join(","));
    }
    if !requested_sections.is_empty() {
        serializer.append_pair("SECTIONS", &requested_sections.join(","));
    }
    if !described_type_names.is_empty() {
        serializer.append_pair("TYPENAMES", &described_type_names.join(","));
    }
    if let Some(stored_query_id) = get_feature_stored_query_id {
        serializer.append_pair("STOREDQUERY_ID", &stored_query_id);
    }
    for (name, value) in get_feature_stored_parameters {
        serializer.append_pair(&name.to_ascii_uppercase(), &value);
    }
    let mut context = RequestContext::from_query(request_id, serializer.finish().as_bytes())
        .map_err(|_| WfsError::InvalidQuery)?;
    context.encoding = RequestEncoding::Xml;
    Ok(context)
}

fn safe_stored_query_parameter(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
}

/// Extracts only the bounded request envelope for mutation operations.
///
/// Mutation semantics are intentionally left to the authorized service handler;
/// this pass exists so authentication and write authorization happen before any
/// feature values or filters are interpreted.
#[allow(
    clippy::too_many_lines,
    reason = "the single bounded event loop keeps mutation pre-authorization parsing auditable"
)]
fn mutation_request_context(
    request_id: &str,
    input: &[u8],
) -> Result<Option<RequestContext>, WfsError> {
    let mut reader = Reader::from_reader(input);
    reader.config_mut().trim_text(true);
    let mut operation = None::<String>;
    let mut service = None::<String>;
    let mut version = None::<String>;
    let mut lock_id = None::<String>;
    let mut release_action = None::<String>;
    let mut identities = MutationIdentityEnvelope::default();
    let mut depth = 0_usize;
    let mut nodes = 0_usize;
    loop {
        match reader
            .read_event()
            .map_err(|_| WfsError::InvalidQuery)?
            .into_owned()
        {
            Event::Start(element) => {
                increment_mutation_node(&mut nodes)?;
                if depth == 0 {
                    let Some(parsed) = mutation_envelope_root(&reader, &element)? else {
                        return Ok(None);
                    };
                    record_mutation_envelope_namespaces(
                        &reader,
                        &element,
                        &mut identities.xml_namespaces,
                    )?;
                    operation = Some(parsed.operation);
                    service = parsed.service;
                    version = parsed.version;
                    lock_id = parsed.lock_id;
                    release_action = parsed.release_action;
                } else if let Some(operation) = operation.as_deref() {
                    record_mutation_child_identity(
                        &reader,
                        &element,
                        operation,
                        depth,
                        true,
                        &mut identities,
                    )?;
                }
                depth = depth.checked_add(1).ok_or(WfsError::InvalidQuery)?;
                if depth > 32 {
                    return Err(WfsError::InvalidQuery);
                }
            }
            Event::Empty(element) => {
                increment_mutation_node(&mut nodes)?;
                if depth == 0 {
                    let Some(parsed) = mutation_envelope_root(&reader, &element)? else {
                        return Ok(None);
                    };
                    operation = Some(parsed.operation);
                    service = parsed.service;
                    version = parsed.version;
                    lock_id = parsed.lock_id;
                    release_action = parsed.release_action;
                    record_mutation_envelope_namespaces(
                        &reader,
                        &element,
                        &mut identities.xml_namespaces,
                    )?;
                } else if let Some(operation) = operation.as_deref() {
                    record_mutation_child_identity(
                        &reader,
                        &element,
                        operation,
                        depth,
                        false,
                        &mut identities,
                    )?;
                }
            }
            Event::End(_) => {
                if depth == 2 {
                    identities.direct_transaction_operation = None;
                }
                depth = depth.checked_sub(1).ok_or(WfsError::InvalidQuery)?;
            }
            Event::Text(_) | Event::Comment(_) | Event::Decl(_) => {}
            Event::GeneralRef(reference) => {
                general_reference_char(&reference)?;
            }
            Event::Eof => break,
            Event::CData(_) | Event::PI(_) | Event::DocType(_) => {
                return Err(WfsError::InvalidQuery);
            }
        }
    }
    let Some(operation) = operation else {
        return Ok(None);
    };
    if operation == "Transaction" && matches!(version.as_deref(), Some("1.0.0" | "1.1.0")) {
        let mut root = parse_transaction_xml_tree(input, TransactionXmlLimits::default())?;
        let v = lock_feature_version(&root)?;
        legacy_write::normalize_transaction(&mut root, v)?;
        if let Some(value) = root.attributes.get("lockId")
            && lock_id.replace(value.clone()).is_some()
        {
            return Err(WfsError::InvalidParameter("LOCKID"));
        }
    }
    validate_mutation_envelope(depth, service.as_deref())?;
    build_mutation_request_context(
        request_id,
        &operation,
        version,
        lock_id,
        release_action,
        identities,
    )
    .map(Some)
}

#[derive(Default)]
struct MutationIdentityEnvelope {
    type_names: Vec<String>,
    xml_namespaces: std::collections::BTreeMap<String, String>,
    direct_transaction_operation: Option<String>,
}

fn validate_mutation_envelope(depth: usize, service: Option<&str>) -> Result<(), WfsError> {
    (depth == 0 && service.is_none_or(|value| value.eq_ignore_ascii_case("WFS")))
        .then_some(())
        .ok_or(WfsError::InvalidQuery)
}

fn increment_mutation_node(nodes: &mut usize) -> Result<(), WfsError> {
    *nodes = nodes.checked_add(1).ok_or(WfsError::InvalidQuery)?;
    (*nodes <= 4096).then_some(()).ok_or(WfsError::InvalidQuery)
}

fn record_mutation_child_identity(
    reader: &Reader<&[u8]>,
    element: &BytesStart<'_>,
    operation: &str,
    depth: usize,
    starts_scope: bool,
    identities: &mut MutationIdentityEnvelope,
) -> Result<(), WfsError> {
    let local_name = local_xml_name(element.name().as_ref())?;
    if depth == 1
        && matches!(operation, "LockFeature" | "GetFeatureWithLock")
        && (local_name == "Query" || (operation == "LockFeature" && local_name == "Lock"))
    {
        return record_mutation_envelope_query(
            reader,
            element,
            &mut identities.xml_namespaces,
            &mut identities.type_names,
        );
    }
    if operation == "GetFeatureWithLock" && depth == 1 && local_name == "StoredQuery" {
        return Err(WfsError::InvalidParameter("STOREDQUERY_ID"));
    }
    if operation != "Transaction" {
        return Ok(());
    }
    if depth == 1 {
        record_mutation_envelope_namespaces(reader, element, &mut identities.xml_namespaces)?;
        match local_name.as_str() {
            "Update" | "Delete" => {
                record_transaction_envelope_type(reader, element, &mut identities.type_names)?;
            }
            "Insert" | "Replace" if starts_scope => {
                identities.direct_transaction_operation = Some(local_name.clone());
            }
            _ => {}
        }
    } else if depth == 2
        && matches!(
            identities.direct_transaction_operation.as_deref(),
            Some("Insert" | "Replace")
        )
        && local_name != "Filter"
    {
        // Its own `xmlns` replaces the one of the request inside this element only.
        for attribute in element.attributes() {
            let attribute = attribute.map_err(|_| WfsError::InvalidQuery)?;
            let raw_key = raw_xml_name(attribute.key.as_ref())?;
            if raw_key == "xmlns" {
                continue;
            }
            let value = attribute
                .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())
                .map_err(|_| WfsError::InvalidQuery)?;
            record_xml_namespace(&mut identities.xml_namespaces, raw_key, &value)?;
        }
        let mut type_name = raw_xml_name(element.name().as_ref())?.to_owned();
        if !type_name.contains(':')
            && let Some(namespace) = own_default_namespace(reader, element)?
        {
            let prefix = own_namespace_prefix(&namespace);
            record_xml_namespace(
                &mut identities.xml_namespaces,
                &format!("xmlns:{prefix}"),
                &namespace,
            )?;
            type_name = format!("{prefix}:{type_name}");
        }
        push_mutation_type_name(&mut identities.type_names, type_name)?;
    }
    Ok(())
}

fn record_transaction_envelope_type(
    reader: &Reader<&[u8]>,
    element: &BytesStart<'_>,
    type_names: &mut Vec<String>,
) -> Result<(), WfsError> {
    let mut selected = None;
    for attribute in element.attributes() {
        let attribute = attribute.map_err(|_| WfsError::InvalidQuery)?;
        if local_xml_name(attribute.key.as_ref())? != "typeName" {
            continue;
        }
        let value = attribute
            .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())
            .map_err(|_| WfsError::InvalidQuery)?
            .into_owned();
        if selected.replace(value).is_some() {
            return Err(WfsError::InvalidQuery);
        }
    }
    push_mutation_type_name(
        type_names,
        selected.ok_or(WfsError::InvalidParameter("TYPENAME"))?,
    )
}

fn push_mutation_type_name(
    type_names: &mut Vec<String>,
    type_name: String,
) -> Result<(), WfsError> {
    if type_names.len() == TransactionXmlLimits::default().max_operations
        || type_name.is_empty()
        || type_name.len() > TransactionXmlLimits::default().max_value_bytes
    {
        return Err(WfsError::ResourceLimit);
    }
    type_names.push(type_name);
    Ok(())
}

fn build_mutation_request_context(
    request_id: &str,
    operation: &str,
    version: Option<String>,
    lock_id: Option<String>,
    release_action: Option<String>,
    identities: MutationIdentityEnvelope,
) -> Result<RequestContext, WfsError> {
    let mut serializer = form_urlencoded::Serializer::new(String::new());
    serializer.append_pair("SERVICE", "WFS");
    serializer.append_pair("REQUEST", operation);
    if let Some(version) = version {
        serializer.append_pair("VERSION", &version);
    }
    if let Some(lock_id) = lock_id {
        serializer.append_pair("LOCKID", &lock_id);
    }
    if let Some(release_action) = release_action {
        serializer.append_pair("RELEASEACTION", &release_action);
    }
    for (prefix, namespace) in identities.xml_namespaces {
        serializer.append_pair("XMLNS", &format!("{prefix}={namespace}"));
    }
    for type_name in identities.type_names {
        serializer.append_pair("TYPENAMES", &type_name);
    }
    let mut context =
        RequestContext::from_query(request_id.to_owned(), serializer.finish().as_bytes())
            .map_err(|_| WfsError::InvalidQuery)?;
    context.encoding = RequestEncoding::Xml;
    Ok(context)
}

fn record_mutation_envelope_namespaces(
    reader: &Reader<&[u8]>,
    element: &BytesStart<'_>,
    namespaces: &mut std::collections::BTreeMap<String, String>,
) -> Result<(), WfsError> {
    record_xml_namespaces_from_element(reader, element, namespaces)
}

fn record_xml_namespaces_from_element(
    reader: &Reader<&[u8]>,
    element: &BytesStart<'_>,
    namespaces: &mut std::collections::BTreeMap<String, String>,
) -> Result<(), WfsError> {
    for attribute in element.attributes() {
        let attribute = attribute.map_err(|_| WfsError::InvalidQuery)?;
        let raw_key = raw_xml_name(attribute.key.as_ref())?;
        let value = attribute
            .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())
            .map_err(|_| WfsError::InvalidQuery)?;
        record_xml_namespace(namespaces, raw_key, &value)?;
    }
    Ok(())
}

fn record_mutation_envelope_query(
    reader: &Reader<&[u8]>,
    element: &BytesStart<'_>,
    namespaces: &mut std::collections::BTreeMap<String, String>,
    type_names: &mut Vec<String>,
) -> Result<(), WfsError> {
    if type_names.len() == TransactionXmlLimits::default().max_operations {
        return Err(WfsError::ResourceLimit);
    }
    let mut selected = None;
    for attribute in element.attributes() {
        let attribute = attribute.map_err(|_| WfsError::InvalidQuery)?;
        let raw_key = raw_xml_name(attribute.key.as_ref())?;
        let key = local_xml_name(attribute.key.as_ref())?;
        let value = attribute
            .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())
            .map_err(|_| WfsError::InvalidQuery)?
            .into_owned();
        if record_xml_namespace(namespaces, raw_key, &value)? {
            continue;
        }
        if matches!(key.as_str(), "typeNames" | "typeName") && selected.replace(value).is_some() {
            return Err(WfsError::InvalidParameter("TYPENAMES"));
        }
    }
    type_names.push(
        selected
            .filter(|value| !value.is_empty())
            .ok_or(WfsError::InvalidParameter("TYPENAMES"))?,
    );
    Ok(())
}

struct MutationEnvelopeRoot {
    operation: String,
    service: Option<String>,
    version: Option<String>,
    lock_id: Option<String>,
    release_action: Option<String>,
}

fn mutation_envelope_root(
    reader: &Reader<&[u8]>,
    element: &BytesStart<'_>,
) -> Result<Option<MutationEnvelopeRoot>, WfsError> {
    let name = local_xml_name(element.name().as_ref())?;
    if !matches!(
        name.as_str(),
        "Transaction"
            | "LockFeature"
            | "GetFeatureWithLock"
            | "CreateStoredQuery"
            | "DropStoredQuery"
    ) {
        return Ok(None);
    }
    let mut service = None;
    let mut version = None;
    let mut lock_id = None;
    let mut release_action = None;
    for attribute in element.attributes() {
        let attribute = attribute.map_err(|_| WfsError::InvalidQuery)?;
        if raw_xml_name(attribute.key.as_ref())?.starts_with("xmlns") {
            continue;
        }
        let key = local_xml_name(attribute.key.as_ref())?;
        let value = attribute
            .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())
            .map_err(|_| WfsError::InvalidQuery)?
            .into_owned();
        match key.as_str() {
            "service" => service = Some(value),
            "version" => version = Some(value),
            "lockId" => {
                if lock_id.replace(value).is_some() {
                    return Err(WfsError::InvalidParameter("LOCKID"));
                }
            }
            "releaseAction" => {
                if release_action.replace(value).is_some() {
                    return Err(WfsError::InvalidParameter("RELEASEACTION"));
                }
            }
            "handle" | "expiry" | "lockAction" | "outputFormat" | "count" | "startIndex"
            | "resultType" | "resolve" | "resolveDepth" | "resolveTimeout" | "id" | "language"
            | "schemaLocation" => {}
            _ => return Err(WfsError::InvalidQuery),
        }
    }
    Ok(Some(MutationEnvelopeRoot {
        operation: name,
        service,
        version,
        lock_id,
        release_action,
    }))
}

fn local_xml_name(name: &[u8]) -> Result<String, WfsError> {
    let name = raw_xml_name(name)?;
    Ok(name.rsplit(':').next().unwrap_or(name).to_owned())
}

fn raw_xml_name(name: &[u8]) -> Result<&str, WfsError> {
    std::str::from_utf8(name).map_err(|_| WfsError::InvalidQuery)
}

fn record_xml_namespace(
    namespaces: &mut std::collections::BTreeMap<String, String>,
    raw_key: &str,
    value: &str,
) -> Result<bool, WfsError> {
    let prefix = if raw_key == "xmlns" {
        ""
    } else if let Some(prefix) = raw_key.strip_prefix("xmlns:") {
        prefix
    } else {
        return Ok(false);
    };
    let safe_prefix = prefix.is_empty()
        || (prefix.len() <= 64
            && prefix
                .chars()
                .next()
                .is_some_and(|value| value == '_' || value.is_alphabetic())
            && prefix
                .chars()
                .all(|value| value.is_alphanumeric() || matches!(value, '_' | '-' | '.')));
    if !safe_prefix
        || value.is_empty()
        || value.len() > 2_048
        || value.chars().any(char::is_control)
        || (namespaces.len() >= 64 && !namespaces.contains_key(prefix))
    {
        return Err(WfsError::InvalidQuery);
    }
    if namespaces
        .insert(prefix.to_owned(), value.to_owned())
        .is_some_and(|existing| existing != value)
    {
        return Err(WfsError::InvalidQuery);
    }
    Ok(true)
}

fn filter_with_inherited_namespaces(
    mut element: BytesStart<'static>,
    namespaces: &std::collections::BTreeMap<String, String>,
) -> Result<BytesStart<'static>, WfsError> {
    let declared = element
        .attributes()
        .map(|attribute| {
            let attribute = attribute.map_err(|_| WfsError::InvalidQuery)?;
            raw_xml_name(attribute.key.as_ref()).map(str::to_owned)
        })
        .collect::<Result<std::collections::BTreeSet<_>, _>>()?;
    for (prefix, namespace) in namespaces {
        let key = if prefix.is_empty() {
            "xmlns".to_owned()
        } else {
            format!("xmlns:{prefix}")
        };
        if !declared.contains(&key) {
            element.push_attribute((key.as_str(), namespace.as_str()));
        }
    }
    Ok(element)
}

fn contains_xml_declaration_hazard(input: &[u8]) -> bool {
    let lowercase = input.iter().map(u8::to_ascii_lowercase).collect::<Vec<_>>();
    lowercase.windows(9).any(|window| window == b"<!doctype")
        || lowercase.windows(8).any(|window| window == b"<!entity")
}

/// Parses a bounded WFS `GetFeature` KVP request into a datastore-neutral plan.
///
/// # Errors
///
/// Returns a stable error for missing, repeated, malformed, or over-limit parameters.
pub fn plan_get_feature(
    context: &RequestContext,
    max_count: u64,
) -> Result<GetFeaturePlan, WfsError> {
    plan_feature_request(context, max_count, "GetFeature")
}

/// Parses a bounded WFS 2.0 `GetPropertyValue` request over one direct property or `@gml:id`.
///
/// # Errors
/// Returns a stable error for unsupported versions, missing or unsupported value references,
/// invalid query parameters, or requests exceeding the shared feature bound.
pub fn plan_get_property_value(
    context: &RequestContext,
    max_count: u64,
) -> Result<GetPropertyValuePlan, WfsError> {
    if !context.parameters.values("STOREDQUERY_ID").is_empty()
        || !context.parameters.values("ID").is_empty()
    {
        return Err(WfsError::InvalidParameter("STOREDQUERY_ID"));
    }
    let feature = plan_feature_request(context, max_count, "GetPropertyValue")?;
    let value_reference = request_value_reference(context)?;
    let feature_id = value_reference == "@gml:id";
    Ok(GetPropertyValuePlan {
        feature,
        value_reference,
        value_prefix: None,
        feature_id,
    })
}

/// Returns whether a WFS 2.0 KVP request contains one multi-type join query.
#[must_use]
pub fn is_get_feature_join(context: &RequestContext) -> bool {
    context.parameters.values("TYPENAMES").len() == 1
        && context
            .parameters
            .first("TYPENAMES")
            .is_some_and(|value| split_join_values(value).len() > 1)
}

/// Resolves every join type name to its canonical published catalog name.
///
/// # Errors
/// Rejects non-join shapes, unknown or ambiguous local names, spoofed XML namespace bindings, and
/// source counts outside the bounded native join profile.
pub fn canonical_get_feature_join_type_names(
    context: &RequestContext,
    catalog: &WfsCatalog,
) -> Result<Vec<String>, WfsError> {
    require_operation(context, "GetFeature")?;
    catalog.validate()?;
    let version = negotiate_version(context)?;
    if !is_wfs20(version) {
        return Err(WfsError::UnsupportedVersion);
    }
    let requested = split_join_values(
        scalar(context, "TYPENAMES")?.ok_or(WfsError::InvalidParameter("TYPENAMES"))?,
    );
    if !(2..=8).contains(&requested.len()) {
        return Err(WfsError::InvalidParameter("TYPENAMES"));
    }
    requested
        .iter()
        .map(|type_name| {
            resolve_context_published_type(context, catalog, type_name)
                .map(|published| published.name.clone())
                .map_err(|_| WfsError::InvalidParameter("TYPENAMES"))
        })
        .collect()
}

/// Resolves every ad-hoc `GetFeature` selection to canonical public catalog identities.
///
/// The returned order follows the request and is suitable for conjunctive authorization. XML
/// `QName` prefixes are identities only through their captured namespace declarations; KVP requests
/// without declarations continue to require a published qualified name or an unambiguous local
/// name.
///
/// # Errors
/// Rejects unknown, ambiguous, spoofed, malformed, or over-limit selections before authorization
/// or datastore access.
pub fn canonical_get_feature_type_names(
    context: &RequestContext,
    catalog: &WfsCatalog,
) -> Result<Vec<String>, WfsError> {
    require_operation(context, "GetFeature")?;
    catalog.validate()?;
    negotiate_version(context)?;
    let values = if context.parameters.values("TYPENAMES").is_empty() {
        context.parameters.values("TYPENAME")
    } else {
        context.parameters.values("TYPENAMES")
    };
    if values.is_empty() {
        return Ok(Vec::new());
    }
    if values.len() > 32 {
        return Err(WfsError::InvalidParameter("TYPENAMES"));
    }
    if values.len() == 1 && is_get_feature_join(context) {
        return canonical_get_feature_join_type_names(context, catalog);
    }
    let requested = if values.len() == 1 && values[0].starts_with('(') {
        parse_parenthesized_groups(&values[0], "TYPENAMES", 32, false)?
    } else if values.len() == 1 && values[0].contains(',') {
        parse_name_list(&values[0], "TYPENAMES")?
    } else {
        values.to_vec()
    };
    requested
        .iter()
        .map(|type_name| {
            if type_name.contains(char::is_whitespace) {
                return Err(WfsError::InvalidParameter("TYPENAMES"));
            }
            resolve_context_published_type(context, catalog, type_name)
                .map(|published| published.name.clone())
                .map_err(|_| WfsError::InvalidParameter("TYPENAMES"))
        })
        .collect()
}

/// Resolves the single WFS 2.0 `GetPropertyValue` type selection before authorization.
///
/// # Errors
/// Rejects unsupported versions and unknown, ambiguous, grouped, or spoofed type identities.
pub fn canonical_get_property_value_type_names(
    context: &RequestContext,
    catalog: &WfsCatalog,
) -> Result<Vec<String>, WfsError> {
    require_operation(context, "GetPropertyValue")?;
    catalog.validate()?;
    if !is_wfs20(negotiate_version(context)?) {
        return Err(WfsError::UnsupportedVersion);
    }
    let values = if context.parameters.values("TYPENAMES").is_empty() {
        context.parameters.values("TYPENAME")
    } else {
        context.parameters.values("TYPENAMES")
    };
    let [type_name] = values else {
        return Err(WfsError::InvalidParameter("TYPENAMES"));
    };
    if type_name.contains(char::is_whitespace)
        || type_name.contains([',', '(', ')'])
        || is_get_feature_join(context)
    {
        return Err(WfsError::InvalidParameter("TYPENAMES"));
    }
    resolve_context_published_type(context, catalog, type_name)
        .map(|published| vec![published.name.clone()])
        .map_err(|_| WfsError::InvalidParameter("TYPENAMES"))
}

/// Resolves the bounded `GetFeatureWithLock` selection to canonical public catalog identities.
///
/// # Errors
/// Rejects unsupported versions, joins/grouping, unknown or ambiguous names, spoofed XML namespace
/// bindings, and selections beyond the bounded lock-operation ceiling before lock acquisition.
/// Type-less resource identifiers are resolved to their canonical public type before authorization.
/// Stored queries are rejected to match the reference operation boundary.
pub fn canonical_get_feature_with_lock_type_names(
    context: &RequestContext,
    catalog: &WfsCatalog,
) -> Result<Vec<String>, WfsError> {
    require_operation(context, "GetFeatureWithLock")?;
    catalog.validate()?;
    legacy_write::request_version(context)?;
    let values = if context.parameters.values("TYPENAMES").is_empty() {
        context.parameters.values("TYPENAME")
    } else {
        context.parameters.values("TYPENAMES")
    };
    if values.is_empty() {
        if !context.parameters.values("STOREDQUERY_ID").is_empty() {
            return Err(WfsError::InvalidParameter("STOREDQUERY_ID"));
        }
        if !context.parameters.values("RESOURCEID").is_empty()
            || !context.parameters.values("FEATUREID").is_empty()
        {
            let requested = plan_feature_type_name(context, negotiate_version(context)?)?;
            let published = resolve_context_published_type(context, catalog, &requested)
                .map_err(|_| WfsError::InvalidParameter("TYPENAMES"))?;
            return Ok(vec![published.name.clone()]);
        }
        return Ok(Vec::new());
    }
    if values.len() > 32 {
        return Err(WfsError::InvalidParameter("TYPENAMES"));
    }
    let requested = if matches!(values, [value] if value.starts_with('(')) {
        parse_parenthesized_groups(&values[0], "TYPENAMES", 32, false)?
    } else {
        values.to_vec()
    };
    requested
        .iter()
        .map(|type_name| {
            let names = parse_name_list(type_name, "TYPENAMES")?;
            if names.len() != 1 || names[0].len() > 1024 || !safe_lock_component(&names[0]) {
                return Err(WfsError::InvalidParameter("TYPENAMES"));
            }
            resolve_context_published_type(context, catalog, &names[0])
                .map(|published| published.name.clone())
                .map_err(|_| WfsError::InvalidParameter("TYPENAMES"))
        })
        .collect()
}

/// Resolves bounded `LockFeature` query selections to canonical public catalog identities.
///
/// A token refresh has no query resource and therefore returns an empty list. Query-bearing XML
/// requests reject unknown, ambiguous, or spoofed namespace bindings before lock acquisition.
///
/// # Errors
/// Rejects unsupported versions, unsafe query shapes, unknown types, and untrusted namespace use.
pub fn canonical_lock_feature_type_names(
    context: &RequestContext,
    catalog: &WfsCatalog,
) -> Result<Vec<String>, WfsError> {
    require_operation(context, "LockFeature")?;
    catalog.validate()?;
    legacy_write::request_version(context)?;
    let values = if context.parameters.values("TYPENAMES").is_empty() {
        context.parameters.values("TYPENAME")
    } else {
        context.parameters.values("TYPENAMES")
    };
    if values.len() > TransactionXmlLimits::default().max_operations {
        return Err(WfsError::InvalidParameter("TYPENAMES"));
    }
    values
        .iter()
        .map(|type_name| {
            if type_name.is_empty()
                || type_name.contains(char::is_whitespace)
                || type_name.contains([',', '(', ')'])
            {
                return Err(WfsError::InvalidParameter("TYPENAMES"));
            }
            resolve_context_published_type(context, catalog, type_name)
                .map(|published| published.name.clone())
                .map_err(|_| WfsError::InvalidParameter("TYPENAMES"))
        })
        .collect()
}

/// Resolves bounded `Transaction` operation type `QNames` to canonical catalog identities.
///
/// # Errors
/// Rejects unsupported versions, missing or unsafe type names, ambiguous catalog matches, and
/// spoofed namespace bindings before transaction value or filter processing.
pub fn canonical_transaction_type_names(
    context: &RequestContext,
    catalog: &WfsCatalog,
) -> Result<Vec<String>, WfsError> {
    require_operation(context, "Transaction")?;
    catalog.validate()?;
    legacy_write::request_version(context)?;
    let values = context.parameters.values("TYPENAMES");
    if values.is_empty() {
        return match context.parameters.values("LOCKID") {
            [lock_id] if !lock_id.is_empty() && lock_id.len() <= 256 => Ok(Vec::new()),
            _ => Err(WfsError::InvalidParameter("TYPENAMES")),
        };
    }
    if values.len() > TransactionXmlLimits::default().max_operations {
        return Err(WfsError::InvalidParameter("TYPENAMES"));
    }
    values
        .iter()
        .map(|type_name| {
            if type_name.is_empty()
                || type_name.contains(char::is_whitespace)
                || type_name.contains([',', '(', ')'])
            {
                return Err(WfsError::InvalidParameter("TYPENAMES"));
            }
            resolve_context_published_type(context, catalog, type_name)
                .map(|published| published.name.clone())
        })
        .collect()
}

/// Plans the bounded WFS 2.0 scalar/spatial property join profile.
///
/// # Errors
/// Rejects legacy versions, unknown types, missing aliases/filter, disconnected products,
/// unsupported local predicates/formats and all values outside fixed source/paging bounds.
#[allow(
    clippy::too_many_lines,
    reason = "join request parsing and catalog binding remain one fail-closed preflight contract"
)]
pub fn plan_get_feature_join(
    context: &RequestContext,
    catalog: &WfsCatalog,
    max_count: u64,
) -> Result<GetFeatureJoinPlan, WfsError> {
    require_operation(context, "GetFeature")?;
    validate_resolve_profile(context, "GetFeature")?;
    catalog.validate()?;
    let version = negotiate_version(context)?;
    if !is_wfs20(version) {
        return Err(WfsError::UnsupportedVersion);
    }
    let type_names = split_join_values(
        scalar(context, "TYPENAMES")?.ok_or(WfsError::InvalidParameter("TYPENAMES"))?,
    );
    if !(2..=8).contains(&type_names.len()) {
        return Err(WfsError::InvalidParameter("TYPENAMES"));
    }
    let canonical_type_names = canonical_get_feature_join_type_names(context, catalog)?;
    let explicit_aliases = scalar(context, "ALIASES")?.map(split_join_values);
    let aliases = explicit_aliases
        .clone()
        .unwrap_or_else(|| implicit_join_aliases(&canonical_type_names));
    if aliases.len() != type_names.len() {
        return Err(WfsError::InvalidParameter("ALIASES"));
    }
    let filter = scalar(context, "FILTER")?;
    let internal_filter = scalar(context, "FILTER_XML")?;
    if filter.is_some() == internal_filter.is_some() {
        return Err(WfsError::InvalidParameter("FILTER"));
    }
    for unsupported in [
        "CQL_FILTER",
        "BBOX",
        "RESOURCEID",
        "FEATUREID",
        "STOREDQUERY_ID",
    ] {
        if !context.parameters.values(unsupported).is_empty() {
            return Err(WfsError::InvalidParameter(unsupported));
        }
    }
    let expression = parse_filter_xml(
        filter.or(internal_filter).unwrap_or_default().as_bytes(),
        FilterLimits::default(),
    )
    .map_err(|_| WfsError::InvalidFilter)?;
    validate_join_expression_namespaces(
        &expression,
        &aliases,
        &canonical_type_names,
        catalog,
        context,
    )?;
    let mut predicate = lower_join_expression(&expression)?;
    if explicit_aliases.is_none() {
        rewrite_implicit_join_predicate(&mut predicate, &canonical_type_names, &aliases)?;
    }
    let mut requested_properties = scalar(context, "PROPERTYNAME")?
        .map(|value| {
            split_join_values(value)
                .into_iter()
                .map(|value| {
                    validate_join_property_namespace(
                        &value,
                        &aliases,
                        &canonical_type_names,
                        catalog,
                        context,
                    )?;
                    parse_join_property(&value)
                })
                .collect::<Result<Vec<_>, _>>()
        })
        .transpose()?
        .unwrap_or_default();
    if explicit_aliases.is_none() {
        rewrite_implicit_property_sequence(
            &mut requested_properties,
            &canonical_type_names,
            &aliases,
        )?;
    }
    if requested_properties.len() > 1024 {
        return Err(WfsError::InvalidParameter("PROPERTYNAME"));
    }
    let mut sources = Vec::with_capacity(type_names.len());
    let mut schemas = Vec::with_capacity(type_names.len());
    let mut schema_encodings = Vec::with_capacity(type_names.len());
    let mut namespaces = Vec::<(String, String)>::new();
    for (type_name, alias) in canonical_type_names
        .iter()
        .cloned()
        .zip(aliases.iter().cloned())
    {
        let published = resolve_published_type(catalog, &type_name)
            .map_err(|_| WfsError::InvalidParameter("TYPENAMES"))?;
        let prefix = published
            .name
            .split_once(':')
            .map_or("feature", |(prefix, _)| prefix);
        if reserved_schema_prefix(prefix)
            || namespaces.iter().any(|(existing_prefix, namespace)| {
                existing_prefix == prefix && namespace != &published.namespace_uri
            })
        {
            return Err(WfsError::InvalidParameter("TYPENAMES"));
        }
        if !namespaces.iter().any(|(existing_prefix, namespace)| {
            existing_prefix == prefix && namespace == &published.namespace_uri
        }) {
            namespaces.push((prefix.to_owned(), published.namespace_uri.clone()));
        }
        let properties = requested_properties
            .iter()
            .filter(|property| property.source == alias)
            .map(|property| property.property.clone())
            .collect::<Vec<_>>();
        sources.push(JoinSource {
            type_name: published.name.clone(),
            alias,
            properties: (!requested_properties.is_empty()).then_some(properties),
        });
        let mut schema = published.schema.clone();
        schema.name.clone_from(&published.name);
        schemas.push(schema);
        schema_encodings.push(published.schema_encoding);
    }
    if requested_properties
        .iter()
        .any(|property| !sources.iter().any(|source| source.alias == property.source))
    {
        return Err(WfsError::InvalidParameter("PROPERTYNAME"));
    }
    let mut sort = scalar(context, "SORTBY")?
        .map(|value| {
            parse_sort(value)?
                .into_iter()
                .map(|sort| {
                    validate_join_property_namespace(
                        &sort.property,
                        &aliases,
                        &canonical_type_names,
                        catalog,
                        context,
                    )?;
                    Ok(JoinSortBy {
                        property: parse_join_property(&sort.property)?,
                        direction: sort.direction,
                    })
                })
                .collect::<Result<Vec<_>, WfsError>>()
        })
        .transpose()?
        .unwrap_or_default();
    if explicit_aliases.is_none() {
        let mut properties = sort
            .iter()
            .map(|item| item.property.clone())
            .collect::<Vec<_>>();
        rewrite_implicit_property_sequence(&mut properties, &canonical_type_names, &aliases)?;
        for (item, property) in sort.iter_mut().zip(properties) {
            item.property = property;
        }
    }
    let offset = scalar(context, "STARTINDEX")?
        .map(|value| {
            value
                .parse::<u64>()
                .map_err(|_| WfsError::InvalidParameter("STARTINDEX"))
        })
        .transpose()?
        .unwrap_or(0);
    let limit = scalar(context, "COUNT")?
        .map(|value| {
            value
                .parse::<u64>()
                .map(|value| value.min(max_count))
                .map_err(|_| WfsError::InvalidParameter("COUNT"))
        })
        .transpose()?;
    let result_type = scalar(context, "RESULTTYPE")?.unwrap_or("results");
    if !result_type.eq_ignore_ascii_case("results") && !result_type.eq_ignore_ascii_case("hits") {
        return Err(WfsError::InvalidParameter("RESULTTYPE"));
    }
    let output_format = scalar(context, "OUTPUTFORMAT")?
        .unwrap_or("application/gml+xml")
        .to_ascii_lowercase();
    let output_format = match output_format.as_str() {
        "application/json" | "json" => FeatureOutputFormat::GeoJson,
        gml if is_gml_format(gml) => FeatureOutputFormat::Gml,
        "csv" | "text/csv" => FeatureOutputFormat::Csv,
        other => download_output_format(other).ok_or(WfsError::InvalidParameter("OUTPUTFORMAT"))?,
    };
    let csv_separator = parse_csv_separator(context, output_format)?;
    let output_srs_name = scalar(context, "SRSNAME")?;
    let output_crs = output_srs_name
        .map(|value| {
            value
                .parse::<tastegeo_crs::CrsId>()
                .map_err(|_| WfsError::InvalidParameter("SRSNAME"))
        })
        .transpose()?;
    if let Some(target) = output_crs {
        for (source, schema) in sources.iter().zip(&schemas) {
            let geometry_selected = source.properties.as_ref().map_or_else(
                || schema.geometry_attribute.is_some(),
                |properties| {
                    schema
                        .geometry_attribute
                        .as_ref()
                        .is_some_and(|geometry| properties.contains(geometry))
                },
            );
            if geometry_selected {
                let source = schema.crs.ok_or(WfsError::InvalidParameter("SRSNAME"))?;
                if !tastegeo_crs::supports_transform(source, target) {
                    return Err(WfsError::InvalidParameter("SRSNAME"));
                }
            }
        }
    }
    let query = JoinQuery {
        sources,
        predicate,
        sort,
        offset,
        limit,
    };
    query
        .validate(&schemas)
        .map_err(|_| WfsError::InvalidQuery)?;
    Ok(GetFeatureJoinPlan {
        version,
        query,
        schemas,
        schema_encodings,
        namespaces,
        output_crs,
        gml_crs: output_crs.map(|crs| gml_crs_profile(crs, version, output_srs_name)),
        hits_only: result_type.eq_ignore_ascii_case("hits"),
        output_format,
        csv_separator,
        feature_bounding: false,
    })
}

fn split_join_values(value: &str) -> Vec<String> {
    value
        .split([',', ' ', '\t', '\r', '\n'])
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .collect()
}

fn parse_join_property(value: &str) -> Result<JoinProperty, WfsError> {
    let (source, property) = value
        .split_once('/')
        .ok_or(WfsError::InvalidParameter("FILTER"))?;
    if source.is_empty() || property.is_empty() || property.contains('/') {
        return Err(WfsError::InvalidParameter("FILTER"));
    }
    Ok(JoinProperty {
        source: source.to_owned(),
        property: property.rsplit(':').next().unwrap_or(property).to_owned(),
    })
}

fn validate_join_expression_namespaces(
    expression: &Expression,
    aliases: &[String],
    type_names: &[String],
    catalog: &WfsCatalog,
    context: &RequestContext,
) -> Result<(), WfsError> {
    match expression {
        Expression::Compare { property, .. }
        | Expression::ArithmeticCompare { property, .. }
        | Expression::FunctionCompare { property, .. }
        | Expression::Between { property, .. }
        | Expression::Like { property, .. }
        | Expression::IsNull { property }
        | Expression::In { property, .. }
        | Expression::Bbox { property, .. }
        | Expression::Spatial { property, .. }
        | Expression::Distance { property, .. } => {
            validate_join_property_namespace(property, aliases, type_names, catalog, context)
        }
        Expression::PropertyCompare { left, right, .. }
        | Expression::SpatialJoin { left, right, .. }
        | Expression::TemporalJoin { left, right, .. } => {
            validate_join_property_namespace(left, aliases, type_names, catalog, context)?;
            validate_join_property_namespace(right, aliases, type_names, catalog, context)
        }
        Expression::And(children) | Expression::Or(children) => {
            for child in children {
                validate_join_expression_namespaces(child, aliases, type_names, catalog, context)?;
            }
            Ok(())
        }
        Expression::Not(child) => {
            validate_join_expression_namespaces(child, aliases, type_names, catalog, context)
        }
        Expression::Value(value) => value.clone().properties_mut(&mut |property| {
            validate_join_property_namespace(property, aliases, type_names, catalog, context)
        }),
        Expression::ResourceId(_) | Expression::Include | Expression::Exclude => Ok(()),
    }
}

fn validate_join_property_namespace(
    value: &str,
    aliases: &[String],
    type_names: &[String],
    catalog: &WfsCatalog,
    context: &RequestContext,
) -> Result<(), WfsError> {
    let (source, property) = value
        .split_once('/')
        .ok_or(WfsError::InvalidParameter("FILTER"))?;
    let index = aliases
        .iter()
        .position(|alias| alias == source)
        .or_else(|| {
            type_names.iter().position(|type_name| {
                type_name == source
                    || type_name
                        .rsplit(':')
                        .next()
                        .is_some_and(|local| local == source)
            })
        })
        .or_else(|| {
            let (prefix, local_name) = source.split_once(':')?;
            let namespace = request_namespace_for_prefix(context, prefix)
                .ok()
                .flatten()?;
            type_names.iter().position(|type_name| {
                resolve_published_type(catalog, type_name).is_ok_and(|published| {
                    published.namespace_uri == namespace
                        && published
                            .name
                            .rsplit(':')
                            .next()
                            .is_some_and(|local| local == local_name)
                })
            })
        })
        .ok_or(WfsError::InvalidParameter("FILTER"))?;
    let published = resolve_published_type(
        catalog,
        type_names
            .get(index)
            .ok_or(WfsError::InvalidParameter("TYPENAMES"))?,
    )?;
    let Some((prefix, local_name)) = property.split_once(':') else {
        return (!property.is_empty() && !property.contains(['/', '{', '}']))
            .then_some(())
            .ok_or(WfsError::InvalidParameter("FILTER"));
    };
    let published_prefix = published
        .name
        .split_once(':')
        .map_or("feature", |(prefix, _)| prefix);
    let declared = request_namespace_for_prefix(context, prefix)?;
    if prefix.is_empty()
        || local_name.is_empty()
        || local_name.contains([':', '/', '{', '}'])
        || !(declared.as_deref() == Some(published.namespace_uri.as_str())
            || (declared.is_none() && prefix == published_prefix))
    {
        return Err(WfsError::InvalidParameter("FILTER"));
    }
    Ok(())
}

fn implicit_join_aliases(type_names: &[String]) -> Vec<String> {
    type_names
        .iter()
        .enumerate()
        .map(|(index, type_name)| {
            if type_names
                .iter()
                .filter(|candidate| *candidate == type_name)
                .count()
                > 1
            {
                format!("_join{index}")
            } else {
                type_name.clone()
            }
        })
        .collect()
}

fn rewrite_implicit_property_sequence(
    properties: &mut [JoinProperty],
    type_names: &[String],
    aliases: &[String],
) -> Result<(), WfsError> {
    let mut occurrences = std::collections::BTreeMap::<String, usize>::new();
    for property in properties {
        let occurrence = occurrences.entry(property.source.clone()).or_default();
        property.source = implicit_join_alias(&property.source, *occurrence, type_names, aliases)?;
        *occurrence = occurrence.saturating_add(1);
    }
    Ok(())
}

fn rewrite_implicit_join_predicate(
    predicate: &mut JoinPredicate,
    type_names: &[String],
    aliases: &[String],
) -> Result<(), WfsError> {
    match predicate {
        JoinPredicate::Compare { left, right, .. }
        | JoinPredicate::Spatial { left, right, .. }
        | JoinPredicate::Temporal { left, right, .. } => {
            let same_source = left.source == right.source;
            left.source = implicit_join_alias(&left.source, 0, type_names, aliases)?;
            right.source =
                implicit_join_alias(&right.source, usize::from(same_source), type_names, aliases)?;
        }
        JoinPredicate::CompareLiteral { property, .. }
        | JoinPredicate::SpatialLiteral { property, .. } => {
            property.source = implicit_join_alias(&property.source, 0, type_names, aliases)?;
        }
        JoinPredicate::And(children) | JoinPredicate::Or(children) => {
            for child in children {
                rewrite_implicit_join_predicate(child, type_names, aliases)?;
            }
        }
        JoinPredicate::Not(child) => {
            rewrite_implicit_join_predicate(child, type_names, aliases)?;
        }
    }
    Ok(())
}

fn implicit_join_alias(
    source: &str,
    occurrence: usize,
    type_names: &[String],
    aliases: &[String],
) -> Result<String, WfsError> {
    let source_local = source.rsplit(':').next().unwrap_or(source);
    let candidates = type_names
        .iter()
        .enumerate()
        .filter(|(_, type_name)| {
            source == type_name.as_str()
                || type_name
                    .rsplit(':')
                    .next()
                    .is_some_and(|local| source_local == local)
        })
        .map(|(index, _)| index)
        .collect::<Vec<_>>();
    let index = candidates
        .get(occurrence)
        .or_else(|| (candidates.len() == 1).then(|| &candidates[0]))
        .ok_or(WfsError::InvalidParameter("FILTER"))?;
    aliases
        .get(*index)
        .cloned()
        .ok_or(WfsError::InvalidParameter("ALIASES"))
}

fn lower_join_expression(expression: &Expression) -> Result<JoinPredicate, WfsError> {
    Ok(match expression {
        Expression::Compare {
            property,
            operator,
            literal,
        } => JoinPredicate::CompareLiteral {
            property: parse_join_property(property)?,
            operator: join_comparison(*operator),
            literal: match literal {
                LiteralValue::Boolean(value) => Literal::Boolean(*value),
                LiteralValue::Int64(value) => Literal::Int64(*value),
                LiteralValue::Float64(value) => Literal::Float64(*value),
                LiteralValue::Decimal(value) => Literal::Decimal(value.clone()),
                LiteralValue::String(value) | LiteralValue::Temporal(value) => {
                    Literal::String(value.clone())
                }
            },
        },
        Expression::PropertyCompare {
            left,
            operator,
            right,
        } => JoinPredicate::Compare {
            left: parse_join_property(left)?,
            operator: join_comparison(*operator),
            right: parse_join_property(right)?,
        },
        Expression::Spatial {
            property,
            operator,
            geometry,
            crs,
        } => JoinPredicate::SpatialLiteral {
            property: parse_join_property(property)?,
            relation: (*operator).into(),
            geometry: geometry.clone(),
            crs: crs.ok_or(WfsError::InvalidFilter)?,
        },
        Expression::SpatialJoin {
            left,
            operator,
            right,
        } => JoinPredicate::Spatial {
            left: parse_join_property(left)?,
            relation: (*operator).into(),
            right: parse_join_property(right)?,
        },
        Expression::TemporalJoin {
            left,
            operator,
            right,
        } => JoinPredicate::Temporal {
            left: parse_join_property(left)?,
            relation: match operator {
                TemporalOperator::Before => TemporalRelation::Before,
                TemporalOperator::After => TemporalRelation::After,
                TemporalOperator::Equals => TemporalRelation::Equals,
            },
            right: parse_join_property(right)?,
        },
        Expression::And(children) => JoinPredicate::And(
            children
                .iter()
                .map(lower_join_expression)
                .collect::<Result<Vec<_>, _>>()?,
        ),
        Expression::Or(children) => JoinPredicate::Or(
            children
                .iter()
                .map(lower_join_expression)
                .collect::<Result<Vec<_>, _>>()?,
        ),
        Expression::Not(child) => JoinPredicate::Not(Box::new(lower_join_expression(child)?)),
        _ => return Err(WfsError::InvalidFilter),
    })
}

const fn join_comparison(operator: ComparisonOperator) -> Comparison {
    match operator {
        ComparisonOperator::Equal => Comparison::Equal,
        ComparisonOperator::NotEqual => Comparison::NotEqual,
        ComparisonOperator::Less => Comparison::Less,
        ComparisonOperator::LessOrEqual => Comparison::LessOrEqual,
        ComparisonOperator::Greater => Comparison::Greater,
        ComparisonOperator::GreaterOrEqual => Comparison::GreaterOrEqual,
    }
}

/// Plans GeoServer-compatible WFS 2.0 nested KVP groups or repeated XML query types.
///
/// One query-level value is replicated across all type groups. Parenthesized values align by
/// position, missing trailing values become unconstrained, and excess values fail closed. A type
/// group containing multiple names is a join and remains unsupported by the core profile.
///
/// # Errors
/// Returns a stable parameter error for malformed/unbounded grouping, joins, legacy grouping, or
/// query-level values that cannot be aligned and planned independently.
pub fn plan_get_feature_query_set(
    context: &RequestContext,
    max_count: u64,
) -> Result<GetFeatureQuerySetPlan, WfsError> {
    const MAX_QUERY_GROUPS: usize = 32;

    require_operation(context, "GetFeature")?;
    validate_resolve_profile(context, "GetFeature")?;
    let plural_type_name_values = context.parameters.values("TYPENAMES");
    let singular_type_name_values = context.parameters.values("TYPENAME");
    if !plural_type_name_values.is_empty() && !singular_type_name_values.is_empty() {
        return Err(WfsError::InvalidParameter("TYPENAMES"));
    }
    let type_name_values = if plural_type_name_values.is_empty() {
        singular_type_name_values
    } else {
        plural_type_name_values
    };
    let parenthesized = matches!(type_name_values, [value] if value.starts_with('('));
    let repeated = type_name_values.len() > 1;
    let comma_separated = matches!(type_name_values, [value] if value.contains(','));
    if !parenthesized && !repeated && !comma_separated {
        let mut query = plan_get_feature(context, max_count)?;
        let plan = GetFeatureQuerySetPlan {
            offset: query.offset,
            limit: query.limit,
            hits_only: query.hits_only,
            output_format: query.output_format,
            csv_separator: query.csv_separator,
            queries: Vec::new(),
        };
        query.offset = 0;
        query.limit = None;
        return Ok(GetFeatureQuerySetPlan {
            queries: vec![query],
            ..plan
        });
    }
    let version = negotiate_version(context)?;
    if (parenthesized && !is_wfs20(version))
        || (is_wfs20(version) && scalar(context, "TYPENAME")?.is_some())
        || scalar(context, "RESOURCEID")?.is_some()
        || scalar(context, "FEATUREID")?.is_some()
        || scalar(context, "STOREDQUERY_ID")?.is_some()
    {
        return Err(WfsError::InvalidParameter("TYPENAMES"));
    }

    let type_groups = if parenthesized {
        parse_parenthesized_groups(
            type_name_values
                .first()
                .ok_or(WfsError::InvalidParameter("TYPENAMES"))?,
            "TYPENAMES",
            MAX_QUERY_GROUPS,
            false,
        )?
    } else if comma_separated {
        parse_name_list(&type_name_values[0], "TYPENAMES")?
    } else if repeated && type_name_values.len() <= MAX_QUERY_GROUPS {
        type_name_values.to_vec()
    } else {
        return Err(WfsError::InvalidParameter("TYPENAMES"));
    };
    let mut types = Vec::with_capacity(type_groups.len());
    for group in type_groups {
        let mut names = parse_name_list(&group, "TYPENAMES")?;
        if names.len() != 1 || names[0].len() > 1024 || !safe_lock_component(&names[0]) {
            return Err(WfsError::InvalidParameter("TYPENAMES"));
        }
        types.push(names.remove(0));
    }
    let query_count = types.len();
    let properties = aligned_query_values(context, "PROPERTYNAME", query_count, None)?;
    let (has_cql_filter, has_xml_filter, filters) = aligned_query_filters(context, query_count)?;
    let sorts = aligned_query_values(context, "SORTBY", query_count, None)?;
    let output_crs = aligned_query_values(context, "SRSNAME", query_count, None)?;

    let mut queries = Vec::with_capacity(query_count);
    for index in 0..query_count {
        let grouped = grouped_get_feature_context(
            context,
            &types[index],
            properties[index].as_deref(),
            if has_cql_filter {
                filters[index].as_deref()
            } else {
                None
            },
            if has_xml_filter {
                filters[index].as_deref()
            } else {
                None
            },
            sorts[index].as_deref(),
            output_crs[index].as_deref(),
        )?;
        let mut query = plan_get_feature(&grouped, max_count)?;
        query.offset = 0;
        query.limit = None;
        queries.push(query);
    }
    let request = plan_request_paging_and_format(context, max_count)?;
    Ok(query_set_plan(queries, &request))
}

fn query_set_plan(
    queries: Vec<GetFeaturePlan>,
    request: &GetFeaturePlan,
) -> GetFeatureQuerySetPlan {
    GetFeatureQuerySetPlan {
        queries,
        offset: request.offset,
        limit: request.limit,
        hits_only: request.hits_only,
        output_format: request.output_format,
        csv_separator: request.csv_separator,
    }
}

fn parse_parenthesized_groups(
    value: &str,
    parameter: &'static str,
    maximum: usize,
    allow_empty: bool,
) -> Result<Vec<String>, WfsError> {
    if value.len() > 64 * 1024 || !value.starts_with('(') || !value.ends_with(')') {
        return Err(WfsError::InvalidParameter(parameter));
    }
    let inner = &value[1..value.len() - 1];
    let mut groups = Vec::new();
    for group in inner.split(")(") {
        if (!allow_empty && group.is_empty()) || groups.len() == maximum {
            return Err(WfsError::InvalidParameter(parameter));
        }
        groups.push(group.to_owned());
    }
    if groups.is_empty() {
        return Err(WfsError::InvalidParameter(parameter));
    }
    Ok(groups)
}

fn aligned_query_values(
    context: &RequestContext,
    parameter: &'static str,
    query_count: usize,
    fallback_delimiter: Option<char>,
) -> Result<Vec<Option<String>>, WfsError> {
    let parameter_values = context.parameters.values(parameter);
    let Some(value) = parameter_values.first() else {
        return Ok(vec![None; query_count]);
    };
    let values = if parameter_values.len() > 1 {
        parameter_values.to_vec()
    } else if value.starts_with('(') {
        parse_parenthesized_groups(value, parameter, query_count, true)?
    } else if let Some(delimiter) = fallback_delimiter {
        value.split(delimiter).map(str::to_owned).collect()
    } else {
        vec![value.to_owned()]
    };
    align_values(values, query_count, parameter, true)
}

fn aligned_query_filters(
    context: &RequestContext,
    query_count: usize,
) -> Result<(bool, bool, Vec<Option<String>>), WfsError> {
    let cql_filter = scalar(context, "CQL_FILTER")?;
    let has_public_filter = !context.parameters.values("FILTER").is_empty();
    let has_internal_filter = !context.parameters.values("FILTER_XML").is_empty();
    if usize::from(cql_filter.is_some())
        + usize::from(has_public_filter)
        + usize::from(has_internal_filter)
        > 1
    {
        return Err(WfsError::InvalidParameter("FILTER"));
    }
    if let Some(value) = cql_filter {
        let values = split_cql_filter_list(value)?;
        return Ok((
            true,
            false,
            align_values(values, query_count, "CQL_FILTER", false)?,
        ));
    }
    let parameter = if has_public_filter {
        "FILTER"
    } else {
        "FILTER_XML"
    };
    let filters = if has_public_filter {
        aligned_public_filter_values(context, query_count)?
    } else {
        aligned_query_values(context, parameter, query_count, None)?
    };
    Ok((false, has_public_filter || has_internal_filter, filters))
}

fn aligned_public_filter_values(
    context: &RequestContext,
    query_count: usize,
) -> Result<Vec<Option<String>>, WfsError> {
    let values = context.parameters.values("FILTER");
    let Some(value) = values.first() else {
        return Ok(vec![None; query_count]);
    };
    let groups = if values.len() > 1 {
        values.to_vec()
    } else if value.starts_with('(') {
        parse_parenthesized_xml_groups(value, query_count)?
    } else {
        vec![value.to_owned()]
    };
    align_values(groups, query_count, "FILTER", true)
}

fn parse_parenthesized_xml_groups(value: &str, maximum: usize) -> Result<Vec<String>, WfsError> {
    if value.len() > 64 * 1024 {
        return Err(WfsError::InvalidParameter("FILTER"));
    }
    let mut remaining = value;
    let mut groups = Vec::new();
    while !remaining.is_empty() {
        if !remaining.starts_with('(') || groups.len() == maximum {
            return Err(WfsError::InvalidParameter("FILTER"));
        }
        let document = &remaining[1..];
        let mut reader = Reader::from_str(document);
        let mut depth = 0_usize;
        let mut root_seen = false;
        let document_end = loop {
            match reader.read_event() {
                Ok(Event::Start(_)) => {
                    root_seen = true;
                    depth = depth
                        .checked_add(1)
                        .ok_or(WfsError::InvalidParameter("FILTER"))?;
                }
                Ok(Event::Empty(_)) if !root_seen => break reader.buffer_position(),
                Ok(Event::End(_)) if root_seen => {
                    depth = depth
                        .checked_sub(1)
                        .ok_or(WfsError::InvalidParameter("FILTER"))?;
                    if depth == 0 {
                        break reader.buffer_position();
                    }
                }
                Ok(Event::Eof) | Err(_) => return Err(WfsError::InvalidParameter("FILTER")),
                Ok(_) => {}
            }
        };
        let document_end =
            usize::try_from(document_end).map_err(|_| WfsError::InvalidParameter("FILTER"))?;
        let suffix = &document[document_end..];
        let Some(after_group) = suffix.strip_prefix(')') else {
            return Err(WfsError::InvalidParameter("FILTER"));
        };
        groups.push(document[..document_end].to_owned());
        remaining = after_group;
    }
    if groups.is_empty() {
        return Err(WfsError::InvalidParameter("FILTER"));
    }
    Ok(groups)
}

fn align_values(
    values: Vec<String>,
    query_count: usize,
    parameter: &'static str,
    allow_empty: bool,
) -> Result<Vec<Option<String>>, WfsError> {
    if values.is_empty()
        || (!allow_empty && values.iter().any(String::is_empty))
        || values.len() > query_count
    {
        return Err(WfsError::InvalidParameter(parameter));
    }
    if values.len() == 1 {
        let value = values.first().filter(|value| !value.is_empty()).cloned();
        return Ok(vec![value; query_count]);
    }
    let mut aligned = values
        .into_iter()
        .map(|value| (!value.is_empty()).then_some(value))
        .collect::<Vec<_>>();
    aligned.resize(query_count, None);
    Ok(aligned)
}

fn split_cql_filter_list(value: &str) -> Result<Vec<String>, WfsError> {
    let mut values = Vec::new();
    let mut start = 0;
    let mut quoted = false;
    let bytes = value.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'\'' if quoted && bytes.get(index + 1) == Some(&b'\'') => index += 1,
            b'\'' => quoted = !quoted,
            b';' if !quoted => {
                values.push(value[start..index].to_owned());
                start = index + 1;
            }
            _ => {}
        }
        index += 1;
    }
    if quoted {
        return Err(WfsError::InvalidFilter);
    }
    values.push(value[start..].to_owned());
    Ok(values)
}

fn grouped_get_feature_context(
    source: &RequestContext,
    type_name: &str,
    property_name: Option<&str>,
    cql_filter: Option<&str>,
    filter_xml: Option<&str>,
    sort_by: Option<&str>,
    srs_name: Option<&str>,
) -> Result<RequestContext, WfsError> {
    let mut serializer = form_urlencoded::Serializer::new(String::new());
    serializer.append_pair("SERVICE", "WFS");
    serializer.append_pair("REQUEST", "GetFeature");
    serializer.append_pair("VERSION", &negotiate_version(source)?.to_string());
    serializer.append_pair("TYPENAMES", type_name);
    for (name, value) in [
        ("PROPERTYNAME", property_name),
        ("CQL_FILTER", cql_filter),
        ("FILTER_XML", filter_xml),
        ("SORTBY", sort_by),
        ("SRSNAME", srs_name),
    ] {
        if let Some(value) = value {
            serializer.append_pair(name, value);
        }
    }
    for name in ["BBOX", "OUTPUTFORMAT", "RESULTTYPE", "FORMAT_OPTIONS"] {
        if let Some(value) = scalar(source, name)? {
            serializer.append_pair(name, value);
        }
    }
    RequestContext::from_query(source.request_id.clone(), serializer.finish().as_bytes())
        .map_err(|_| WfsError::InvalidQuery)
}

fn plan_request_paging_and_format(
    context: &RequestContext,
    max_count: u64,
) -> Result<GetFeaturePlan, WfsError> {
    let type_names = if context.parameters.values("TYPENAMES").is_empty() {
        context.parameters.values("TYPENAME")
    } else {
        context.parameters.values("TYPENAMES")
    };
    let first_type = if type_names.len() > 1 {
        type_names[0].clone()
    } else if type_names
        .first()
        .is_some_and(|value| value.starts_with('('))
    {
        parse_parenthesized_groups(
            type_names
                .first()
                .ok_or(WfsError::InvalidParameter("TYPENAMES"))?,
            "TYPENAMES",
            32,
            false,
        )?
        .into_iter()
        .next()
        .ok_or(WfsError::InvalidParameter("TYPENAMES"))?
    } else {
        parse_name_list(
            type_names
                .first()
                .ok_or(WfsError::InvalidParameter("TYPENAMES"))?,
            "TYPENAMES",
        )?
        .into_iter()
        .next()
        .ok_or(WfsError::InvalidParameter("TYPENAMES"))?
    };
    let version = negotiate_version(context)?;
    let grouped = grouped_get_feature_context(context, &first_type, None, None, None, None, None)?;
    let mut serializer = form_urlencoded::Serializer::new(String::new());
    serializer.append_pair("SERVICE", "WFS");
    serializer.append_pair("REQUEST", "GetFeature");
    serializer.append_pair("VERSION", &version.to_string());
    serializer.append_pair("TYPENAMES", &first_type);
    let count_name = if is_wfs20(version) {
        "COUNT"
    } else {
        "MAXFEATURES"
    };
    for name in [
        "STARTINDEX",
        count_name,
        "OUTPUTFORMAT",
        "RESULTTYPE",
        "FORMAT_OPTIONS",
    ] {
        if let Some(value) = scalar(context, name)? {
            serializer.append_pair(name, value);
        }
    }
    let paging = RequestContext::from_query(grouped.request_id, serializer.finish().as_bytes())
        .map_err(|_| WfsError::InvalidQuery)?;
    plan_get_feature(&paging, max_count)
}

/// Serializes the fixed WFS 2.0 stored-query inventory exposed by the core profile.
///
/// # Errors
/// Returns a stable operation/version/size error for unsupported or oversized requests.
pub fn list_stored_queries(
    context: &RequestContext,
    catalog: &WfsCatalog,
    max_output_bytes: usize,
) -> Result<Vec<u8>, WfsError> {
    list_stored_queries_with_managed(context, catalog, &[], max_output_bytes)
}

/// Serializes the fixed and bounded managed WFS 2.0 stored-query inventory.
///
/// # Errors
/// Returns a stable operation/version/catalog/size error for invalid requests.
pub fn list_stored_queries_with_managed(
    context: &RequestContext,
    catalog: &WfsCatalog,
    managed: &[ManagedStoredQueryDefinition],
    max_output_bytes: usize,
) -> Result<Vec<u8>, WfsError> {
    require_operation(context, "ListStoredQueries")?;
    if !is_wfs20(negotiate_version(context)?) {
        return Err(WfsError::UnsupportedVersion);
    }
    catalog.validate()?;
    let selected = catalog.feature_types.iter().collect::<Vec<_>>();
    let namespaces = describe_selected_namespace_imports(&selected)?;
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><wfs:ListStoredQueriesResponse xmlns:wfs=\"http://www.opengis.net/wfs/2.0\" xmlns:ows=\"http://www.opengis.net/ows/1.1\"",
    );
    for namespace in namespaces {
        xml.push_str(" xmlns:");
        escape_xml(&mut xml, &namespace.prefix);
        xml.push_str("=\"");
        escape_xml(&mut xml, &namespace.namespace_uri);
        xml.push('"');
    }
    xml.push_str("><wfs:StoredQuery id=\"");
    xml.push_str(GET_FEATURE_BY_ID);
    xml.push_str("\"><wfs:Title>Get feature by identifier</wfs:Title>");
    for feature_type in &catalog.feature_types {
        xml.push_str("<wfs:ReturnFeatureType>");
        escape_xml(&mut xml, &feature_type.name);
        xml.push_str("</wfs:ReturnFeatureType>");
    }
    xml.push_str("</wfs:StoredQuery>");
    for definition in managed {
        xml.push_str("<wfs:StoredQuery id=\"");
        escape_xml(&mut xml, &definition.id);
        xml.push_str("\"><wfs:Title>");
        escape_xml(&mut xml, &definition.title);
        xml.push_str("</wfs:Title>");
        if let ManagedStoredQueryKind::FeatureByPropertyLike { type_name, .. } = &definition.kind {
            xml.push_str("<wfs:ReturnFeatureType>");
            escape_xml(&mut xml, type_name);
            xml.push_str("</wfs:ReturnFeatureType>");
        }
        xml.push_str("</wfs:StoredQuery>");
    }
    xml.push_str("</wfs:ListStoredQueriesResponse>");
    bounded(xml, max_output_bytes)
}

/// Describes the fixed WFS 2.0 `GetFeatureById` stored query.
///
/// # Errors
/// Returns `STOREDQUERY_ID` for unknown/repeated identifiers and a size error for oversized output.
pub fn describe_stored_queries(
    context: &RequestContext,
    max_output_bytes: usize,
) -> Result<Vec<u8>, WfsError> {
    describe_stored_queries_with_managed(context, &[], max_output_bytes)
}

/// Describes the fixed query and any selected bounded managed query definitions.
///
/// # Errors
/// Returns a stable identifier/version/size error for invalid requests.
pub fn describe_stored_queries_with_managed(
    context: &RequestContext,
    managed: &[ManagedStoredQueryDefinition],
    max_output_bytes: usize,
) -> Result<Vec<u8>, WfsError> {
    require_operation(context, "DescribeStoredQueries")?;
    if !is_wfs20(negotiate_version(context)?) {
        return Err(WfsError::UnsupportedVersion);
    }
    let selected_id = scalar(context, "STOREDQUERY_ID")?;
    let include_fixed = selected_id.is_none_or(|id| {
        id.eq_ignore_ascii_case(GET_FEATURE_BY_ID) || id == GET_FEATURE_BY_ID_DEPRECATED
    });
    let selected_managed = managed
        .iter()
        .filter(|definition| selected_id.is_none_or(|id| id == definition.id))
        .collect::<Vec<_>>();
    if !include_fixed && selected_managed.is_empty() {
        return Err(WfsError::InvalidParameter("STOREDQUERY_ID"));
    }
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><wfs:DescribeStoredQueriesResponse xmlns:wfs=\"http://www.opengis.net/wfs/2.0\" xmlns:xsd=\"http://www.w3.org/2001/XMLSchema\">",
    );
    if include_fixed {
        xml.push_str("<wfs:StoredQueryDescription id=\"");
        // A client looks for the identifier it asked for, which may be the one of WFS 2.0.0.
        xml.push_str(if selected_id == Some(GET_FEATURE_BY_ID_DEPRECATED) {
            GET_FEATURE_BY_ID_DEPRECATED
        } else {
            GET_FEATURE_BY_ID
        });
        xml.push_str("\"><wfs:Title>Get feature by identifier</wfs:Title><wfs:Parameter name=\"ID\" type=\"xsd:string\"/><wfs:QueryExpressionText returnFeatureTypes=\"\" language=\"urn:ogc:def:queryLanguage:OGC-WFS::WFSQueryExpression\" isPrivate=\"true\"/></wfs:StoredQueryDescription>");
    }
    for definition in selected_managed {
        write_managed_stored_query_description(&mut xml, definition);
    }
    xml.push_str("</wfs:DescribeStoredQueriesResponse>");
    bounded(xml, max_output_bytes)
}

fn write_managed_stored_query_description(
    xml: &mut String,
    definition: &ManagedStoredQueryDefinition,
) {
    xml.push_str("<wfs:StoredQueryDescription id=\"");
    escape_xml(xml, &definition.id);
    xml.push_str("\"><wfs:Title>");
    escape_xml(xml, &definition.title);
    xml.push_str("</wfs:Title><wfs:Parameter name=\"");
    escape_xml(xml, &definition.parameter);
    let parameter_type = if matches!(definition.kind, ManagedStoredQueryKind::FeatureByTypeName) {
        "xsd:QName"
    } else {
        "xsd:string"
    };
    xml.push_str("\" type=\"");
    xml.push_str(parameter_type);
    xml.push_str("\"/><wfs:QueryExpressionText returnFeatureTypes=\"");
    if let ManagedStoredQueryKind::FeatureByPropertyLike { type_name, .. } = &definition.kind {
        escape_xml(xml, type_name);
    }
    xml.push_str("\" language=\"");
    xml.push_str(WFS_QUERY_EXPRESSION_LANGUAGE);
    xml.push_str("\" isPrivate=\"false\"/></wfs:StoredQueryDescription>");
}

pub const WFS_QUERY_EXPRESSION_LANGUAGE: &str =
    "urn:ogc:def:queryLanguage:OGC-WFS::WFSQueryExpression";

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ManagedStoredQueryDefinition {
    pub id: String,
    pub title: String,
    pub parameter: String,
    pub kind: ManagedStoredQueryKind,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ManagedStoredQueryKind {
    FeatureByTypeName,
    FeatureByPropertyLike {
        type_name: String,
        property: String,
        literal_template: String,
    },
}

/// Parses the bounded WFS query-expression subset used by managed stored queries.
///
/// The accepted templates are a parameterized feature type query and a parameterized
/// `PropertyIsLike` query. Arbitrary executable languages and expression extensions fail closed.
///
/// # Errors
/// Returns a stable query or language error for unsafe XML, unsupported templates, invalid
/// identifiers, or resource-limit violations.
pub fn parse_create_stored_query(
    input: &[u8],
    limits: TransactionXmlLimits,
) -> Result<ManagedStoredQueryDefinition, WfsError> {
    let root = parse_transaction_xml_tree(input, limits)?;
    if root.name != "CreateStoredQuery"
        || root.children.len() != 1
        || root
            .attributes
            .get("service")
            .is_some_and(|service| !service.eq_ignore_ascii_case("WFS"))
        || !stored_query_management_version(&root)
    {
        return Err(WfsError::InvalidQuery);
    }
    let definition = &root.children[0];
    if definition.name != "StoredQueryDefinition"
        || definition
            .attributes
            .keys()
            .any(|attribute| attribute != "id")
    {
        return Err(WfsError::InvalidQuery);
    }
    let id = definition
        .attributes
        .get("id")
        .filter(|id| safe_stored_query_id(id))
        .cloned()
        .ok_or(WfsError::InvalidParameter("id"))?;
    if id.eq_ignore_ascii_case(GET_FEATURE_BY_ID) || id == GET_FEATURE_BY_ID_DEPRECATED {
        return Err(WfsError::InvalidParameter("id"));
    }
    let title = definition
        .children
        .iter()
        .find(|child| child.name == "Title")
        .map(|child| child.text.trim())
        .filter(|title| !title.is_empty() && title.len() <= 1024)
        .ok_or(WfsError::InvalidQuery)?
        .to_owned();
    let parameters = definition
        .children
        .iter()
        .filter(|child| child.name == "Parameter")
        .collect::<Vec<_>>();
    if parameters.len() != 1 {
        return Err(WfsError::InvalidQuery);
    }
    let parameter = parameters[0]
        .attributes
        .get("name")
        .filter(|name| safe_stored_query_parameter(name))
        .cloned()
        .ok_or(WfsError::InvalidParameter("id"))?;
    let expression = definition
        .children
        .iter()
        .filter(|child| child.name == "QueryExpressionText")
        .collect::<Vec<_>>();
    if expression.len() != 1
        || expression[0].attributes.get("language").map(String::as_str)
            != Some(WFS_QUERY_EXPRESSION_LANGUAGE)
        || expression[0].children.len() != 1
    {
        return Err(WfsError::InvalidParameter("language"));
    }
    let query = &expression[0].children[0];
    if query.name != "Query" {
        return Err(WfsError::InvalidQuery);
    }
    let type_names = query
        .attributes
        .get("typeNames")
        .or_else(|| query.attributes.get("typeName"))
        .ok_or(WfsError::InvalidQuery)?;
    let placeholder = format!("${{{parameter}}}");
    let kind = if type_names == &placeholder && query.children.is_empty() {
        ManagedStoredQueryKind::FeatureByTypeName
    } else {
        parse_managed_property_like(query, type_names, &placeholder)?
    };
    Ok(ManagedStoredQueryDefinition {
        id,
        title,
        parameter,
        kind,
    })
}

fn parse_managed_property_like(
    query: &TransactionXmlNode,
    type_name: &str,
    placeholder: &str,
) -> Result<ManagedStoredQueryKind, WfsError> {
    if type_name.len() > 512 || !valid_public_qname(type_name) || query.children.len() != 1 {
        return Err(WfsError::InvalidQuery);
    }
    let filter = &query.children[0];
    if filter.name != "Filter" || filter.children.len() != 1 {
        return Err(WfsError::InvalidQuery);
    }
    let comparison = &filter.children[0];
    if comparison.name != "PropertyIsLike"
        || comparison.attributes.get("wildCard").map(String::as_str) != Some("*")
        || comparison.attributes.get("singleChar").map(String::as_str) != Some("?")
        || comparison.attributes.get("escapeChar").map(String::as_str) != Some("\\")
        || comparison.children.len() != 2
    {
        return Err(WfsError::InvalidQuery);
    }
    let property = comparison.children[0].text.trim();
    let literal = comparison.children[1].text.trim();
    if comparison.children[0].name != "ValueReference"
        || comparison.children[1].name != "Literal"
        || property.is_empty()
        || property.len() > 512
        || literal.is_empty()
        || literal.len() > 4096
        || (!literal.contains(placeholder) && !bounded_stored_query_literal(literal))
    {
        return Err(WfsError::InvalidQuery);
    }
    Ok(ManagedStoredQueryKind::FeatureByPropertyLike {
        type_name: type_name.to_owned(),
        property: property.to_owned(),
        literal_template: literal.to_owned(),
    })
}

fn bounded_stored_query_literal(value: &str) -> bool {
    value.starts_with('*')
        && value.ends_with('*')
        && value.len() > 2
        && !value.chars().any(char::is_control)
}

fn safe_stored_query_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 1024
        && !value.chars().any(char::is_control)
        && !value.chars().any(char::is_whitespace)
}

/// Serializes the empty WFS 2.0 management success envelope.
///
/// # Errors
/// Returns an output-limit error when the fixed response exceeds the configured bound.
pub fn stored_query_management_response(
    operation: &str,
    max_output_bytes: usize,
) -> Result<Vec<u8>, WfsError> {
    let element = match operation {
        "CreateStoredQuery" => "CreateStoredQueryResponse",
        "DropStoredQuery" => "DropStoredQueryResponse",
        _ => return Err(WfsError::InvalidOperation),
    };
    bounded(
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><wfs:{element} xmlns:wfs=\"http://www.opengis.net/wfs/2.0\"/>"
        ),
        max_output_bytes,
    )
}

/// Parses a bounded WFS 2.0 `DropStoredQuery` request and returns its identifier.
///
/// # Errors
/// Returns a stable query or identifier error for malformed requests and protected queries.
pub fn parse_drop_stored_query(
    input: &[u8],
    limits: TransactionXmlLimits,
) -> Result<String, WfsError> {
    let root = parse_transaction_xml_tree(input, limits)?;
    if root.name != "DropStoredQuery"
        || !root.children.is_empty()
        || root
            .attributes
            .get("service")
            .is_some_and(|service| !service.eq_ignore_ascii_case("WFS"))
        || !stored_query_management_version(&root)
        || root
            .attributes
            .keys()
            .any(|name| !matches!(name.as_str(), "service" | "version" | "id"))
    {
        return Err(WfsError::InvalidQuery);
    }
    let id = root
        .attributes
        .get("id")
        .filter(|id| safe_stored_query_id(id))
        .cloned()
        .ok_or(WfsError::InvalidParameter("id"))?;
    if is_fixed_stored_query_id(&id) {
        return Err(WfsError::InvalidParameter("id"));
    }
    Ok(id)
}

/// Returns whether an identifier names the immutable standard `GetFeatureById` query.
#[must_use]
pub fn is_fixed_stored_query_id(id: &str) -> bool {
    id.eq_ignore_ascii_case(GET_FEATURE_BY_ID) || id == GET_FEATURE_BY_ID_DEPRECATED
}

fn stored_query_management_version(root: &TransactionXmlNode) -> bool {
    root.attributes
        .get("version")
        .and_then(|version| version.parse::<Version>().ok())
        .is_some_and(is_wfs20)
}

/// Expands one bounded managed stored-query invocation into the ordinary `GetFeature` path.
///
/// # Errors
/// Returns a stable parameter error for missing, repeated, unsafe, or conflicting inputs.
pub fn expand_managed_stored_query(
    context: &RequestContext,
    definition: &ManagedStoredQueryDefinition,
) -> Result<RequestContext, WfsError> {
    require_operation(context, "GetFeature")?;
    let version = negotiate_version(context)?;
    if !is_wfs20(version) || scalar(context, "STOREDQUERY_ID")? != Some(definition.id.as_str()) {
        return Err(WfsError::InvalidParameter("STOREDQUERY_ID"));
    }
    for name in [
        "TYPENAMES",
        "TYPENAME",
        "RESOURCEID",
        "FEATUREID",
        "CQL_FILTER",
        "FILTER",
        "FILTER_XML",
        "BBOX",
        "PROPERTYNAME",
        "SORTBY",
    ] {
        if !name.eq_ignore_ascii_case(&definition.parameter)
            && !context.parameters.values(name).is_empty()
        {
            return Err(WfsError::InvalidParameter("STOREDQUERY_ID"));
        }
    }
    let parameter_values = context.parameters.values(&definition.parameter);
    let value = (parameter_values.len() == 1)
        .then(|| parameter_values[0].as_str())
        .filter(|value| !value.is_empty() && value.len() <= 4096)
        .ok_or(WfsError::InvalidParameter("id"))?;
    if value.chars().any(char::is_control) {
        return Err(WfsError::InvalidParameter("id"));
    }

    let mut serializer = form_urlencoded::Serializer::new(String::new());
    serializer.append_pair("SERVICE", "WFS");
    serializer.append_pair("REQUEST", "GetFeature");
    serializer.append_pair("VERSION", &version.to_string());
    match &definition.kind {
        ManagedStoredQueryKind::FeatureByTypeName => {
            let names = parse_name_list(value, "TYPENAMES")?;
            if names.len() != 1 || !valid_public_qname(&names[0]) {
                return Err(WfsError::InvalidParameter("id"));
            }
            serializer.append_pair("TYPENAMES", &names[0]);
        }
        ManagedStoredQueryKind::FeatureByPropertyLike {
            type_name,
            property,
            literal_template,
        } => {
            serializer.append_pair("TYPENAMES", type_name);
            let expanded_literal =
                if literal_template.contains(&format!("${{{}}}", definition.parameter)) {
                    literal_template.replace(&format!("${{{}}}", definition.parameter), value)
                } else {
                    literal_template.clone()
                };
            let mut pattern = String::new();
            for character in expanded_literal.chars() {
                match character {
                    '*' => pattern.push('%'),
                    '?' => pattern.push('_'),
                    '%' | '_' | '\\' => {
                        pattern.push('\\');
                        pattern.push(character);
                    }
                    '\'' => pattern.push_str("''"),
                    _ => pattern.push(character),
                }
            }
            serializer.append_pair("CQL_FILTER", &format!("{property} ILIKE '{pattern}'"));
        }
    }
    for name in [
        "COUNT",
        "STARTINDEX",
        "OUTPUTFORMAT",
        "RESULTTYPE",
        "FORMAT_OPTIONS",
        "SRSNAME",
        "RESOLVE",
        "RESOLVEDEPTH",
        "RESOLVETIMEOUT",
    ] {
        if let Some(value) = scalar(context, name)? {
            serializer.append_pair(name, value);
        }
    }
    for name in ["NAMESPACE", "NAMESPACES", "XMLNS"] {
        for value in context.parameters.values(name) {
            serializer.append_pair(name, value);
        }
    }
    let mut expanded =
        RequestContext::from_query(context.request_id.clone(), serializer.finish().as_bytes())
            .map_err(|_| WfsError::InvalidQuery)?;
    expanded.encoding = context.encoding;
    Ok(expanded)
}

fn plan_feature_request(
    context: &RequestContext,
    max_count: u64,
    operation: &str,
) -> Result<GetFeaturePlan, WfsError> {
    require_operation(context, operation)?;
    validate_resolve_profile(context, operation)?;
    let version = negotiate_version(context)?;
    if operation == "GetPropertyValue" && !is_wfs20(version) {
        return Err(WfsError::UnsupportedVersion);
    }
    let type_name = plan_feature_type_name(context, version)?;
    let properties = request_properties(context, operation)?;
    let filter = parse_request_filter(context)?;
    let bbox = scalar(context, "BBOX")?
        .map(|value| parse_bbox(value, version))
        .transpose()?;
    let output_srs_name = scalar(context, "SRSNAME")?;
    let output_crs = output_srs_name
        .map(|value| {
            value
                .parse::<tastegeo_crs::CrsId>()
                .map_err(|_| WfsError::InvalidParameter("SRSNAME"))
        })
        .transpose()?;
    let sort = scalar(context, "SORTBY")?
        .map(parse_sort)
        .transpose()?
        .unwrap_or_default();
    let start_index = scalar(context, "STARTINDEX")?;
    let paging_requested = start_index.is_some();
    let offset = start_index
        .map(|value| {
            if is_negative_integer(value) {
                Ok(None)
            } else {
                value
                    .parse::<u64>()
                    .map(Some)
                    .map_err(|_| WfsError::InvalidParameter("STARTINDEX"))
            }
        })
        .transpose()?
        .flatten()
        .unwrap_or(0);
    let count_name = if is_wfs20(version) {
        "COUNT"
    } else {
        "MAXFEATURES"
    };
    let limit = scalar(context, count_name)?
        .map(|value| {
            if is_negative_integer(value) {
                Ok(None)
            } else {
                value
                    .parse::<u64>()
                    .map(Some)
                    .map_err(|_| WfsError::InvalidParameter(count_name))
            }
        })
        .transpose()?
        .flatten()
        .map(|value| value.min(max_count));
    let hits_only =
        scalar(context, "RESULTTYPE")?.is_some_and(|value| value.eq_ignore_ascii_case("hits"));
    if operation == "GetPropertyValue" && scalar(context, "RESULTTYPE")?.is_some() {
        return Err(WfsError::InvalidParameter("RESULTTYPE"));
    }
    if scalar(context, "RESULTTYPE")?.is_some_and(|value| {
        !value.eq_ignore_ascii_case("hits") && !value.eq_ignore_ascii_case("results")
    }) {
        return Err(WfsError::InvalidParameter("RESULTTYPE"));
    }
    let get_feature_by_id = parse_get_feature_by_id(context, version)?.is_some();
    let output_format = request_output_format(context, version, operation)?;
    let csv_separator = parse_csv_separator(context, output_format)?;
    Ok(GetFeaturePlan {
        schema_encoding: SchemaEncodingProfile::ExplicitApplicationSchema,
        version,
        type_name,
        properties,
        filter,
        bbox,
        output_crs,
        gml_crs: output_crs.map(|crs| gml_crs_profile(crs, version, output_srs_name)),
        sort,
        offset,
        paging_requested,
        limit,
        hits_only,
        get_feature_by_id,
        output_format,
        csv_separator,
        feature_namespace_uri: None,
        public_schema: None,
        application_schema_url: None,
        hits_next_url: None,
        previous_url: None,
        feature_bounding: false,
    })
}

fn request_properties(
    context: &RequestContext,
    operation: &str,
) -> Result<Option<Vec<String>>, WfsError> {
    if operation != "GetPropertyValue" {
        // `*` asks for every property; OWSLib sends it by default.
        return scalar(context, "PROPERTYNAME")?
            .filter(|value| value.trim() != "*")
            .map(|value| {
                // One group in parentheses, as for several types.
                let value = value.trim();
                let value = value
                    .strip_prefix('(')
                    .and_then(|value| value.strip_suffix(')'))
                    .unwrap_or(value);
                parse_name_list(value, "PROPERTYNAME")
            })
            .transpose();
    }
    let value = request_value_reference(context)?;
    if value == "@gml:id" {
        return Ok(None);
    }
    Ok(Some(vec![value]))
}

fn request_value_reference(context: &RequestContext) -> Result<String, WfsError> {
    if scalar(context, "PROPERTYNAME")?.is_some() {
        return Err(WfsError::InvalidParameter("PROPERTYNAME"));
    }
    let value =
        scalar(context, "VALUEREFERENCE")?.ok_or(WfsError::InvalidParameter("VALUEREFERENCE"))?;
    let values = parse_name_list(value, "VALUEREFERENCE")?;
    let [value] = values.as_slice() else {
        return Err(WfsError::InvalidParameter("VALUEREFERENCE"));
    };
    if value.len() > 1024
        || value.chars().any(char::is_control)
        || (value.starts_with('@') && value != "@gml:id")
    {
        return Err(WfsError::InvalidParameter("VALUEREFERENCE"));
    }
    Ok(value.clone())
}

fn request_output_format(
    context: &RequestContext,
    version: Version,
    operation: &str,
) -> Result<FeatureOutputFormat, WfsError> {
    let requested = scalar(context, "OUTPUTFORMAT")?;
    if operation == "GetPropertyValue" {
        // GeoServer's flat property-value profile treats this as a passive hint
        // and always emits its GML ValueCollection, even for unknown aliases.
        return Ok(FeatureOutputFormat::Gml);
    }
    let requested = requested.unwrap_or(if is_wfs20(version) {
        "application/gml+xml"
    } else {
        "text/xml"
    });
    let requested = requested.to_ascii_lowercase();
    match requested.as_str() {
        "application/json" | "json" => Ok(FeatureOutputFormat::GeoJson),
        "text/csv" | "csv" => Ok(FeatureOutputFormat::Csv),
        gml if is_gml_format(gml) => Ok(FeatureOutputFormat::Gml),
        other => download_output_format(other).ok_or(WfsError::InvalidParameter("OUTPUTFORMAT")),
    }
}

/// The names of GML output; the response is in the GML of the request's WFS version.
fn is_gml_format(requested: &str) -> bool {
    matches!(
        requested
            // `+` in a query string arrives as a space.
            .replace("gml xml", "gml+xml")
            .replace("; ", ";")
            .as_str(),
        "application/gml+xml"
            | "application/gml+xml;version=3.2"
            | "text/xml"
            | "text/xml;subtype=gml/2.1.2"
            | "text/xml;subtype=gml/3.1.1"
            | "text/xml;subtype=gml/3.2"
            | "gml2"
            | "gml3"
            | "gml32"
    )
}

/// `FORMAT_OPTIONS` is `name:value` pairs joined by `;`. As in `GeoServer`, options that do not
/// apply are passed over.
fn parse_csv_separator(
    context: &RequestContext,
    output_format: FeatureOutputFormat,
) -> Result<char, WfsError> {
    let Some(options) = scalar(context, "FORMAT_OPTIONS")? else {
        return Ok(',');
    };
    if output_format != FeatureOutputFormat::Csv {
        return Ok(',');
    }
    let Some(value) = options.split(';').find_map(|option| {
        let (name, value) = option.split_once(':')?;
        name.trim()
            .eq_ignore_ascii_case("CSVSEPARATOR")
            .then_some(value)
    }) else {
        return Ok(',');
    };
    match value.to_ascii_lowercase().as_str() {
        "comma" | "," => Ok(','),
        "space" => Ok(' '),
        "tab" => Ok('\t'),
        // The separator of the options splits off a bare `;`.
        "semicolon" | "" => Ok(';'),
        one if one.chars().count() == 1 && !one.contains(['"', '\r', '\n']) => {
            Ok(value.chars().next().unwrap_or(','))
        }
        _ => Err(WfsError::InvalidParameter("FORMAT_OPTIONS")),
    }
}

fn validate_resolve_profile(context: &RequestContext, operation: &str) -> Result<(), WfsError> {
    if operation == "GetPropertyValue" {
        // GeoServer accepts resolve hints for flat property-value reads even when the
        // advertised profile is `none`. Preserve duplicate-parameter rejection, but
        // treat the bounded scalar values as passive hints: this core profile never
        // dereferences local or remote feature associations.
        for parameter in ["RESOLVE", "RESOLVEDEPTH", "RESOLVETIMEOUT"] {
            let _ = scalar(context, parameter)?;
        }
        return Ok(());
    }
    if scalar(context, "RESOLVE")?.is_some_and(|value| {
        !value.eq_ignore_ascii_case("none") && !value.eq_ignore_ascii_case("local")
    }) {
        return Err(WfsError::InvalidParameter("RESOLVE"));
    }
    for parameter in ["RESOLVEDEPTH", "RESOLVETIMEOUT"] {
        if !context.parameters.values(parameter).is_empty() {
            return Err(WfsError::InvalidParameter(parameter));
        }
    }
    Ok(())
}

fn plan_feature_type_name(context: &RequestContext, version: Version) -> Result<String, WfsError> {
    let plural_type = scalar(context, "TYPENAMES")?;
    let singular_type = scalar(context, "TYPENAME")?;
    if plural_type.is_some() && singular_type.is_some() {
        return Err(WfsError::InvalidParameter("TYPENAMES"));
    }
    let feature_ids = parse_feature_ids(context, version)?;
    let stored_query_id = parse_get_feature_by_id(context, version)?;
    let requested_type = plural_type.or(singular_type);
    let inferred_type = stored_query_id
        .as_deref()
        .or_else(|| {
            feature_ids
                .as_deref()
                .and_then(|ids| ids.first().map(String::as_str))
        })
        .and_then(|id| feature_id_type_name(id, requested_type));
    let inferred_type = match scalar(context, ID_TYPE_NAME)? {
        Some(name) if stored_query_id.is_some() => Some(name),
        _ => inferred_type,
    };
    if stored_query_id.is_some() && inferred_type.is_none() {
        return Err(WfsError::StoredQueryFeatureNotFound);
    }
    if let (Some(requested), Some(inferred)) = (requested_type, inferred_type)
        && !same_public_type_name(requested, inferred)
    {
        return Err(WfsError::InvalidParameter(if stored_query_id.is_some() {
            "ID"
        } else if is_wfs20(version) {
            "RESOURCEID"
        } else {
            "FEATUREID"
        }));
    }
    Ok(requested_type
        .or(inferred_type)
        .filter(|value| !value.is_empty() && !value.contains(','))
        .ok_or(WfsError::InvalidParameter("TYPENAMES"))?
        .to_owned())
}

fn is_negative_integer(value: &str) -> bool {
    value.strip_prefix('-').is_some_and(|digits| {
        !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
    })
}

/// Binds the published namespace needed by GML output after request planning.
///
/// # Errors
/// Returns `TYPENAMES` for an unpublished ordinary type, or a request-scoped not-found
/// error when the fixed stored query cannot identify its published target.
pub fn bind_get_feature_namespace(
    plan: &mut GetFeaturePlan,
    catalog: &WfsCatalog,
) -> Result<(), WfsError> {
    let published = catalog
        .feature_types
        .iter()
        .find(|published| published.name == plan.type_name)
        .ok_or(if plan.get_feature_by_id {
            WfsError::StoredQueryFeatureNotFound
        } else {
            WfsError::InvalidParameter("TYPENAMES")
        })?;
    plan.feature_namespace_uri = Some(published.namespace_uri.clone());
    plan.public_schema = Some(published.schema.clone());
    plan.schema_encoding = published.schema_encoding;
    Ok(())
}

/// Canonicalizes an XML/KVP type selection and binds its published namespace after planning.
///
/// # Errors
/// Returns `TYPENAMES` for invalid ordinary type bindings or ambiguous selections.
/// A missing fixed stored-query target produces a request-scoped not-found error;
/// its literal ID prefix is independent of XML/KVP namespace hints.
pub fn bind_get_feature_namespace_with_context(
    plan: &mut GetFeaturePlan,
    catalog: &WfsCatalog,
    context: &RequestContext,
) -> Result<(), WfsError> {
    let resolved = if plan.get_feature_by_id {
        // The stored-query parameter is a literal FID, not an XML QName. A namespace
        // hint must not redirect its type prefix to another published resource.
        if context.encoding == RequestEncoding::Kvp {
            parse_kvp_namespace_bindings(context)
                .map_err(|_| WfsError::InvalidParameter("TYPENAMES"))?;
        }
        resolve_published_type(catalog, &plan.type_name)
    } else {
        resolve_context_published_type(context, catalog, &plan.type_name)
    };
    let published = resolved.map_err(|error| {
        if plan.get_feature_by_id && error == WfsError::UnknownType {
            WfsError::StoredQueryFeatureNotFound
        } else {
            WfsError::InvalidParameter("TYPENAMES")
        }
    })?;
    plan.type_name.clone_from(&published.name);
    plan.feature_namespace_uri = Some(published.namespace_uri.clone());
    plan.public_schema = Some(published.schema.clone());
    plan.schema_encoding = published.schema_encoding;
    let published_prefix = published
        .name
        .split_once(':')
        .map_or("feature", |(prefix, _)| prefix);
    if let Some(properties) = &mut plan.properties {
        for property in properties {
            canonicalize_feature_property(
                property,
                published_prefix,
                &published.namespace_uri,
                &published.schema,
                context,
            )?;
        }
    }
    for sort in &mut plan.sort {
        canonicalize_feature_property(
            &mut sort.property,
            published_prefix,
            &published.namespace_uri,
            &published.schema,
            context,
        )?;
    }
    if let Some(cql) = scalar(context, "CQL_FILTER")?
        && let Some(crs) = scalar(context, CQL_CRS)?
    {
        plan.filter = Some(cql_in_layer_crs(cql, crs, &published.schema)?);
    // As in GeoServer, WFS 1.1 and later write CQL geometries in the axis order of the layer.
    } else if let Some(cql) = scalar(context, "CQL_FILTER")?
        && plan.filter.is_some()
        && published
            .schema
            .crs
            .map(tastegeo_crs::CrsId::authority_axis_order)
            == Some(tastegeo_crs::AxisOrder::NorthEast)
        && negotiate_version(context)? != V100
    {
        plan.filter = Some(
            parse_cql_with_axes(
                cql,
                FilterLimits::default(),
                tastegeo_crs::AxisOrder::NorthEast,
            )
            .map_err(|_| WfsError::InvalidCql)?,
        );
    }
    if let Some(filter) = &mut plan.filter {
        canonicalize_feature_expression(
            filter,
            published_prefix,
            &published.namespace_uri,
            &published.schema,
            context,
        )?;
    }
    Ok(())
}

/// Names the CRS of the `CQL_FILTER` geometries that name none (`filter-crs` of OGC API -
/// Features); without it they are in the CRS of the layer.
pub const CQL_CRS: &str = "CQL_CRS";

fn cql_in_layer_crs(cql: &str, crs: &str, schema: &FeatureType) -> Result<Expression, WfsError> {
    let (crs, order) =
        tastegeo_crs::parse_ogc_crs(crs).map_err(|_| WfsError::InvalidParameter(CQL_CRS))?;
    let layer = schema
        .crs
        .filter(|layer| tastegeo_crs::supports_transform(crs, *layer))
        .ok_or(WfsError::InvalidParameter(CQL_CRS))?;
    let mut filter = parse_cql_with_axes(cql, FilterLimits::default(), order)
        .map_err(|_| WfsError::InvalidCql)?;
    let mut pending = vec![&mut filter];
    while let Some(expression) = pending.pop() {
        match expression {
            Expression::And(children) | Expression::Or(children) => pending.extend(children),
            Expression::Not(child) => pending.push(child),
            Expression::Spatial {
                geometry,
                crs: None,
                ..
            }
            | Expression::Distance {
                geometry,
                crs: None,
                ..
            } => move_geometry(geometry, crs, layer)?,
            Expression::Bbox {
                envelope,
                crs: named @ None,
                ..
            } => {
                if order == tastegeo_crs::AxisOrder::NorthEast {
                    *envelope = Envelope::new(
                        envelope.min_y,
                        envelope.min_x,
                        envelope.max_y,
                        envelope.max_x,
                    );
                }
                *named = Some(crs);
            }
            Expression::Value(value) => move_value_geometries(value, crs, layer)?,
            _ => {}
        }
    }
    Ok(filter)
}

fn move_value_geometries(
    value: &mut ValueExpression,
    from: tastegeo_crs::CrsId,
    to: tastegeo_crs::CrsId,
) -> Result<(), WfsError> {
    match value {
        ValueExpression::Geometry(geometry) => move_geometry(geometry, from, to),
        ValueExpression::Call(_, arguments) => arguments
            .iter_mut()
            .try_for_each(|argument| move_value_geometries(argument, from, to)),
        _ => Ok(()),
    }
}

fn move_geometry(
    geometry: &mut tastegeo_geometry::Geometry,
    from: tastegeo_crs::CrsId,
    to: tastegeo_crs::CrsId,
) -> Result<(), WfsError> {
    *geometry = tastegeo_crs::transform_geometry(
        geometry,
        from,
        to,
        tastegeo_crs::TransformLimits::default(),
    )
    .map_err(|_| WfsError::InvalidCql)?;
    Ok(())
}

fn canonicalize_feature_property(
    property: &mut String,
    published_prefix: &str,
    published_namespace: &str,
    public_schema: &FeatureType,
    context: &RequestContext,
) -> Result<(), WfsError> {
    if let Some(expanded) = property.strip_prefix('{') {
        let (namespace, local_name) = expanded
            .split_once('}')
            .ok_or(WfsError::InvalidParameter("PROPERTYNAME"))?;
        let published_property = namespace == published_namespace;
        let global_gml_property = is_gml_namespace(namespace)
            && (materialized_gml_intrinsic_property(local_name, public_schema)
                || public_schema.attributes.iter().any(|attribute| {
                    attribute.name == local_name
                        && gml_100_global_property_reference(attribute).is_some()
                }));
        if (!published_property && !global_gml_property)
            || local_name.is_empty()
            || local_name.contains([':', '/', '{', '}'])
        {
            return Err(WfsError::InvalidParameter("PROPERTYNAME"));
        }
        *property = local_name.to_owned();
        return Ok(());
    }
    let Some((prefix, local_name)) = property.split_once(':') else {
        return Ok(());
    };
    let declared_namespace = request_namespace_for_prefix(context, prefix)?;
    let global_gml_property = declared_namespace.as_deref().is_some_and(is_gml_namespace)
        && (materialized_gml_intrinsic_property(local_name, public_schema)
            || public_schema.attributes.iter().any(|attribute| {
                attribute.name == local_name
                    && gml_100_global_property_reference(attribute).is_some()
            }));
    if prefix.is_empty()
        || local_name.is_empty()
        || local_name.contains([':', '/'])
        || !(global_gml_property
            || declared_namespace.as_deref() == Some(published_namespace)
            || (declared_namespace.is_none() && prefix == published_prefix))
    {
        return Err(WfsError::InvalidParameter("PROPERTYNAME"));
    }
    *property = local_name.to_owned();
    Ok(())
}

fn canonicalize_feature_expression(
    expression: &mut Expression,
    published_prefix: &str,
    published_namespace: &str,
    public_schema: &FeatureType,
    context: &RequestContext,
) -> Result<(), WfsError> {
    if let Expression::IsNull { property } = expression
        && is_gml_name_reference(property, context)?
        && !materialized_gml_intrinsic_property("name", public_schema)
    {
        // `gml:name` is optional in AbstractFeatureType and this bounded core profile never
        // materializes it. It is therefore null for every published feature.
        *expression = Expression::Include;
        return Ok(());
    }
    let canonicalize = |property: &mut String| {
        canonicalize_feature_property(
            property,
            published_prefix,
            published_namespace,
            public_schema,
            context,
        )
    };
    match expression {
        Expression::Compare { property, .. }
        | Expression::ArithmeticCompare { property, .. }
        | Expression::FunctionCompare { property, .. }
        | Expression::Between { property, .. }
        | Expression::Like { property, .. }
        | Expression::IsNull { property }
        | Expression::In { property, .. }
        | Expression::Spatial { property, .. }
        | Expression::Distance { property, .. } => {
            if is_gml_bounded_by_reference(property, context)? {
                return Err(WfsError::NoSuchAttribute(property.clone()));
            }
            canonicalize(property)?;
        }
        Expression::Bbox {
            property,
            envelope,
            crs,
        } => {
            normalize_cql_bbox_axis(envelope, crs, public_schema, context)?;
            if !property.is_empty() {
                canonicalize(property)?;
                let geometry_operand = public_schema.attributes.iter().any(|attribute| {
                    attribute.name == *property
                        && matches!(
                            attribute.data_type,
                            DataType::Geometry | DataType::Geography
                        )
                });
                if !geometry_operand {
                    return Err(WfsError::InvalidParameter("FILTER"));
                }
            }
        }
        Expression::PropertyCompare { left, right, .. }
        | Expression::SpatialJoin { left, right, .. }
        | Expression::TemporalJoin { left, right, .. } => {
            canonicalize(left)?;
            canonicalize(right)?;
        }
        Expression::And(children) | Expression::Or(children) => {
            for child in children {
                canonicalize_feature_expression(
                    child,
                    published_prefix,
                    published_namespace,
                    public_schema,
                    context,
                )?;
            }
        }
        Expression::Not(child) => {
            canonicalize_feature_expression(
                child,
                published_prefix,
                published_namespace,
                public_schema,
                context,
            )?;
        }
        Expression::Value(value) => value.properties_mut(&mut |property| {
            if is_gml_bounded_by_reference(property, context)? {
                return Err(WfsError::NoSuchAttribute(property.clone()));
            }
            canonicalize(property)
        })?,
        Expression::ResourceId(_) | Expression::Include | Expression::Exclude => {}
    }
    Ok(())
}

fn is_gml_namespace(namespace: &str) -> bool {
    matches!(
        namespace,
        "http://www.opengis.net/gml" | "http://www.opengis.net/gml/3.2"
    )
}

fn normalize_cql_bbox_axis(
    envelope: &mut Envelope,
    crs: &mut Option<tastegeo_crs::CrsId>,
    schema: &FeatureType,
    context: &RequestContext,
) -> Result<(), WfsError> {
    // Explicit ECQL CRS syntax was already normalized by the filter parser.
    // An unqualified ECQL BBOX uses the declared feature CRS, independently
    // of output SRSNAME. Binding the CRS makes repeated namespace binding safe.
    if scalar(context, "CQL_FILTER")?.is_none() {
        return Ok(());
    }
    let Some(source) = schema.crs else {
        return Ok(());
    };
    if crs.is_none() {
        if negotiate_version(context)? != V100
            && source.authority_axis_order() == tastegeo_crs::AxisOrder::NorthEast
        {
            *envelope = Envelope::new(
                envelope.min_y,
                envelope.min_x,
                envelope.max_y,
                envelope.max_x,
            );
        }
        *crs = Some(source);
    }
    let (normalized, reference) =
        bbox_in_layer_crs((*envelope, crs.unwrap_or(source)), Some(source))?;
    *envelope = normalized;
    *crs = Some(reference);
    Ok(())
}

fn is_gml_bounded_by_reference(property: &str, context: &RequestContext) -> Result<bool, WfsError> {
    if let Some(expanded) = property.strip_prefix('{') {
        let Some((namespace, local_name)) = expanded.split_once('}') else {
            return Err(WfsError::InvalidParameter("PROPERTYNAME"));
        };
        return Ok(local_name == "boundedBy"
            && matches!(
                namespace,
                "http://www.opengis.net/gml" | "http://www.opengis.net/gml/3.2"
            ));
    }
    let Some((prefix, local_name)) = property.split_once(':') else {
        return Ok(false);
    };
    if local_name != "boundedBy" {
        return Ok(false);
    }
    Ok(
        request_namespace_for_prefix(context, prefix)?.is_some_and(|namespace| {
            matches!(
                namespace.as_str(),
                "http://www.opengis.net/gml" | "http://www.opengis.net/gml/3.2"
            )
        }),
    )
}

fn is_gml_name_reference(property: &str, context: &RequestContext) -> Result<bool, WfsError> {
    if let Some(expanded) = property.strip_prefix('{') {
        let Some((namespace, local_name)) = expanded.split_once('}') else {
            return Err(WfsError::InvalidParameter("PROPERTYNAME"));
        };
        return Ok(local_name == "name"
            && matches!(
                namespace,
                "http://www.opengis.net/gml" | "http://www.opengis.net/gml/3.2"
            ));
    }
    let Some((prefix, local_name)) = property.split_once(':') else {
        return Ok(false);
    };
    if local_name != "name" {
        return Ok(false);
    }
    Ok(
        request_namespace_for_prefix(context, prefix)?.is_some_and(|namespace| {
            matches!(
                namespace.as_str(),
                "http://www.opengis.net/gml" | "http://www.opengis.net/gml/3.2"
            )
        }),
    )
}

/// Canonicalizes the selected feature and an optional direct property `QName`.
///
/// # Errors
/// Rejects unknown/spoofed type or property prefixes and properties outside the published feature
/// or GML namespace before datastore projection.
pub fn bind_get_property_value_namespace_with_context(
    plan: &mut GetPropertyValuePlan,
    catalog: &WfsCatalog,
    context: &RequestContext,
) -> Result<(), WfsError> {
    bind_get_feature_namespace_with_context(&mut plan.feature, catalog, context)?;
    if plan.feature_id {
        return Ok(());
    }
    let requested_reference = plan.value_reference.clone();
    let published = catalog
        .feature_types
        .iter()
        .find(|published| published.name == plan.feature.type_name)
        .ok_or(WfsError::InvalidParameter("TYPENAMES"))?;
    if requested_reference.contains('/') {
        return Err(WfsError::NoSuchAttribute(requested_reference));
    }
    let Some((prefix, local_name)) = plan.value_reference.split_once(':') else {
        if published
            .schema
            .attributes
            .iter()
            .any(|attribute| attribute.name == requested_reference)
        {
            return Ok(());
        }
        return Err(WfsError::NoSuchAttribute(requested_reference));
    };
    if prefix.is_empty() || local_name.is_empty() || local_name.contains(':') {
        return Err(WfsError::InvalidParameter("VALUEREFERENCE"));
    }
    let feature_prefix = feature_prefix(&plan.feature);
    let feature_namespace = plan
        .feature
        .feature_namespace_uri
        .as_deref()
        .ok_or(WfsError::InvalidParameter("TYPENAMES"))?;
    let declared = request_namespace_for_prefix(context, prefix)?;
    let canonical_prefix = if declared.as_deref() == Some(feature_namespace)
        || (declared.is_none() && prefix == feature_prefix)
    {
        feature_prefix
    } else {
        return Err(WfsError::InvalidParameter("VALUEREFERENCE"));
    };
    let local_name = local_name.to_owned();
    if !published
        .schema
        .attributes
        .iter()
        .any(|attribute| attribute.name == local_name)
    {
        return Err(WfsError::NoSuchAttribute(requested_reference));
    }
    let canonical_prefix = canonical_prefix.to_owned();
    plan.value_reference.clone_from(&local_name);
    plan.value_prefix = Some(canonical_prefix);
    plan.feature.properties = Some(vec![local_name]);
    Ok(())
}

/// Binds and validates every published namespace used by a grouped request.
///
/// # Errors
/// Rejects unknown types, reserved prefixes, or one prefix mapped to multiple namespace URIs.
pub fn bind_get_feature_query_set_namespaces(
    plan: &mut GetFeatureQuerySetPlan,
    catalog: &WfsCatalog,
) -> Result<(), WfsError> {
    let mut namespaces = std::collections::BTreeMap::<String, String>::new();
    for query in &mut plan.queries {
        bind_get_feature_namespace(query, catalog)?;
        let prefix = feature_prefix(query).to_owned();
        let namespace = query
            .feature_namespace_uri
            .clone()
            .ok_or(WfsError::InvalidParameter("TYPENAMES"))?;
        if matches!(prefix.as_str(), "wfs" | "gml" | "xsi")
            || namespaces
                .insert(prefix, namespace.clone())
                .is_some_and(|existing| existing != namespace)
        {
            return Err(WfsError::InvalidParameter("TYPENAMES"));
        }
    }
    Ok(())
}

/// Canonicalizes and binds every XML/KVP query-set type through captured namespace declarations.
///
/// # Errors
/// Rejects unknown, ambiguous, spoofed, reserved, or conflicting published namespaces.
pub fn bind_get_feature_query_set_namespaces_with_context(
    plan: &mut GetFeatureQuerySetPlan,
    catalog: &WfsCatalog,
    context: &RequestContext,
) -> Result<(), WfsError> {
    let mut namespaces = std::collections::BTreeMap::<String, String>::new();
    for query in &mut plan.queries {
        bind_get_feature_namespace_with_context(query, catalog, context)?;
        let prefix = feature_prefix(query).to_owned();
        let namespace = query
            .feature_namespace_uri
            .clone()
            .ok_or(WfsError::InvalidParameter("TYPENAMES"))?;
        if matches!(prefix.as_str(), "wfs" | "gml" | "xsi")
            || namespaces
                .insert(prefix, namespace.clone())
                .is_some_and(|existing| existing != namespace)
        {
            return Err(WfsError::InvalidParameter("TYPENAMES"));
        }
    }
    Ok(())
}

/// Binds the WFS 2.0 continuation URL used by an aggregate hits response.
///
/// # Errors
/// Rejects an unsafe endpoint or an empty query set.
pub fn bind_get_feature_query_set_links(
    plan: &mut GetFeatureQuerySetPlan,
    online_resource: &str,
) -> Result<(), WfsError> {
    validate_online_resource(online_resource)?;
    let mut namespace_types = std::collections::BTreeMap::<String, Vec<String>>::new();
    for query in &plan.queries {
        let namespace = query
            .feature_namespace_uri
            .clone()
            .ok_or(WfsError::InvalidQuery)?;
        namespace_types
            .entry(namespace)
            .or_default()
            .push(query.type_name.clone());
    }
    for query in &mut plan.queries {
        let namespace = query
            .feature_namespace_uri
            .as_ref()
            .ok_or(WfsError::InvalidQuery)?;
        let type_names = namespace_types
            .get(namespace)
            .ok_or(WfsError::InvalidQuery)?;
        query.application_schema_url = Some(describe_feature_types_url(
            query.version,
            type_names,
            online_resource,
        ));
    }
    if !plan.hits_only {
        return Ok(());
    }
    if plan.queries.is_empty() {
        return Err(WfsError::InvalidQuery);
    }
    let mut grouped_types = String::new();
    for query in &plan.queries {
        write!(grouped_types, "({})", query.type_name).expect("writing to String cannot fail");
    }
    let mut query = form_urlencoded::Serializer::new(String::new());
    query.append_pair("RESULTTYPE", "results");
    query.append_pair("REQUEST", "GetFeature");
    query.append_pair("VERSION", "2.0.0");
    query.append_pair("TYPENAMES", &grouped_types);
    query.append_pair("SERVICE", "WFS");
    query.append_pair("STARTINDEX", "0");
    let separator = if online_resource.contains('?') {
        '&'
    } else {
        '?'
    };
    plan.queries[0].hits_next_url = Some(format!("{online_resource}{separator}{}", query.finish()));
    Ok(())
}

/// Binds externally visible WFS 2.0 result continuation links.
///
/// # Errors
/// Rejects empty, oversized, or control-character-bearing endpoints.
pub fn bind_get_feature_links(
    plan: &mut GetFeaturePlan,
    online_resource: &str,
) -> Result<(), WfsError> {
    let request = format!(
        "SERVICE=WFS&REQUEST=GetFeature&VERSION={}&TYPENAMES={}",
        plan.version, plan.type_name
    );
    let context = RequestContext::from_query("wfs-result-links".to_owned(), request.as_bytes())
        .map_err(|_| WfsError::InvalidQuery)?;
    bind_get_feature_links_with_context(plan, online_resource, &context)
}

/// Binds result links while preserving validated selectors from the original request.
///
/// # Errors
/// Rejects an unsafe endpoint or any repeated selector that cannot be represented safely.
pub fn bind_get_feature_links_with_context(
    plan: &mut GetFeaturePlan,
    online_resource: &str,
    context: &RequestContext,
) -> Result<(), WfsError> {
    validate_online_resource(online_resource)?;
    plan.application_schema_url = Some(describe_feature_type_url(plan, online_resource));
    if !is_wfs20(plan.version) {
        return Ok(());
    }
    plan.paging_requested |= plan.output_format == FeatureOutputFormat::Gml
        && context.parameters.values("CQL_FILTER").is_empty();
    let mut query = form_urlencoded::Serializer::new(String::new());
    append_get_feature_link_parameter(&mut query, context, "PROPERTYNAME", "PROPERTYNAME");
    query.append_pair("REQUEST", "GetFeature");
    append_get_feature_link_parameter(&mut query, context, "OUTPUTFORMAT", "OUTPUTFORMAT");
    query.append_pair("VERSION", "2.0.0");
    query.append_pair("TYPENAMES", &plan.type_name);
    query.append_pair("SERVICE", "WFS");
    if plan.hits_only {
        query.append_pair("RESULTTYPE", "results");
    }
    let page_size = plan.limit.unwrap_or(0);
    if page_size > 0 {
        query.append_pair("COUNT", &page_size.to_string());
    }
    append_get_feature_link_trailing_selectors(&mut query, context);
    let next_offset = if plan.hits_only {
        0
    } else {
        plan.offset.saturating_add(page_size)
    };
    query.append_pair("STARTINDEX", &next_offset.to_string());
    let separator = if online_resource.contains('?') {
        '&'
    } else {
        '?'
    };
    plan.hits_next_url = Some(format!("{online_resource}{separator}{}", query.finish()));
    if !plan.hits_only && plan.paging_requested && plan.offset > 0 && page_size > 0 {
        let mut previous = form_urlencoded::Serializer::new(String::new());
        append_get_feature_link_parameter(&mut previous, context, "PROPERTYNAME", "PROPERTYNAME");
        previous.append_pair("REQUEST", "GetFeature");
        append_get_feature_link_parameter(&mut previous, context, "OUTPUTFORMAT", "OUTPUTFORMAT");
        previous.append_pair("VERSION", "2.0.0");
        previous.append_pair("TYPENAMES", &plan.type_name);
        previous.append_pair("SERVICE", "WFS");
        previous.append_pair("COUNT", &page_size.min(plan.offset).to_string());
        append_get_feature_link_trailing_selectors(&mut previous, context);
        previous.append_pair(
            "STARTINDEX",
            &plan.offset.saturating_sub(page_size).to_string(),
        );
        plan.previous_url = Some(format!("{online_resource}{separator}{}", previous.finish()));
    }
    Ok(())
}

fn append_get_feature_link_parameter(
    query: &mut form_urlencoded::Serializer<'_, String>,
    context: &RequestContext,
    source: &str,
    target: &str,
) {
    for value in context.parameters.values(source) {
        query.append_pair(target, value);
    }
}

fn append_get_feature_link_trailing_selectors(
    query: &mut form_urlencoded::Serializer<'_, String>,
    context: &RequestContext,
) {
    for parameter in [
        "CQL_FILTER",
        "BBOX",
        "SORTBY",
        "SRSNAME",
        "FORMAT_OPTIONS",
        "NAMESPACES",
        "XMLNS",
        "RESOLVE",
        "RESOLVEDEPTH",
        "RESOLVETIMEOUT",
        "RESOURCEID",
        "FEATUREID",
        "STOREDQUERY_ID",
        "ID",
    ] {
        append_get_feature_link_parameter(query, context, parameter, parameter);
    }
    for value in context
        .parameters
        .values("FILTER")
        .iter()
        .chain(context.parameters.values("FILTER_XML"))
    {
        query.append_pair("FILTER", value);
    }
}

fn validate_online_resource(online_resource: &str) -> Result<(), WfsError> {
    if online_resource.is_empty()
        || online_resource.len() > 4096
        || online_resource.chars().any(char::is_control)
    {
        return Err(WfsError::InvalidQuery);
    }
    Ok(())
}

fn describe_feature_type_url(plan: &GetFeaturePlan, online_resource: &str) -> String {
    describe_feature_types_url(
        plan.version,
        std::slice::from_ref(&plan.type_name),
        online_resource,
    )
}

fn describe_feature_types_url(
    version: Version,
    type_names: &[String],
    online_resource: &str,
) -> String {
    let version = if version == V100 {
        "1.0.0"
    } else if version == V110 {
        "1.1.0"
    } else {
        "2.0.0"
    };
    let mut query = form_urlencoded::Serializer::new(String::new());
    query.append_pair("service", "WFS");
    query.append_pair("version", version);
    query.append_pair("request", "DescribeFeatureType");
    query.append_pair("typeName", &type_names.join(","));
    let separator = if online_resource.contains('?') {
        '&'
    } else {
        '?'
    };
    format!("{online_resource}{separator}{}", query.finish())
}

/// Validates only the filter portion of a `GetFeature` request. Service adapters use this before
/// namespace resolution to preserve `GeoServer`'s observable validation order.
///
/// # Errors
/// Returns a stable parameter or filter-syntax error without executing a datastore query.
pub fn validate_get_feature_filter(context: &RequestContext) -> Result<(), WfsError> {
    parse_request_filter(context).map(|_| ())
}

/// Validates mutually exclusive KVP selectors without querying a catalog or
/// obtaining a lock. XML query-local filters retain their separate grammar.
///
/// # Errors
/// Returns the first conflicting pair in the fixed `GeoServer` reader key order.
pub fn validate_feature_selectors(context: &RequestContext) -> Result<(), WfsError> {
    // Match BaseFeatureKvpRequestReader's fixed key order, independent of the
    // client's parameter order. A bbox and an attribute condition belong in
    // one XML/CQL filter, rather than separate competing selector parameters.
    if context.encoding == tastegeo_ogc_common::RequestEncoding::Kvp {
        let selectors = [
            ("FEATUREID", "featureId"),
            ("RESOURCEID", "resourceId"),
            ("FILTER", "filter"),
            ("BBOX", "bbox"),
            ("CQL_FILTER", "cql_filter"),
        ];
        let mut first = None;
        for (key, name) in selectors {
            if !context.parameters.values(key).is_empty() {
                if let Some(first) = first {
                    return Err(WfsError::ConflictingSelectors {
                        first,
                        second: name,
                        operation: if context.operation.eq_ignore_ascii_case("LockFeature") {
                            "LockFeature"
                        } else {
                            "GetFeature"
                        },
                    });
                }
                first = Some(name);
            }
        }
    }
    Ok(())
}

fn parse_request_filter(context: &RequestContext) -> Result<Option<Expression>, WfsError> {
    validate_feature_selectors(context)?;
    let cql_filter = scalar(context, "CQL_FILTER")?;
    let public_filter = scalar(context, "FILTER")?;
    let internal_filter = scalar(context, "FILTER_XML")?;
    if public_filter.is_some() && internal_filter.is_some() {
        return Err(WfsError::InvalidParameter("FILTER"));
    }
    let xml_filter = public_filter.or(internal_filter);
    let version = negotiate_version(context)?;
    let feature_ids = parse_feature_ids(context, version)?;
    let stored_query_id = parse_get_feature_by_id(context, version)?;
    if (cql_filter.is_some() && xml_filter.is_some())
        || (feature_ids.is_some()
            && (cql_filter.is_some() || xml_filter.is_some() || scalar(context, "BBOX")?.is_some()))
    {
        return Err(WfsError::InvalidParameter("FILTER"));
    }
    if let Some(id) = stored_query_id {
        return Ok(Some(Expression::ResourceId(id)));
    }
    if let Some(feature_ids) = feature_ids {
        let mut expressions = feature_ids.into_iter().map(Expression::ResourceId);
        let first = expressions
            .next()
            .ok_or(WfsError::InvalidParameter("FILTER"))?;
        return Ok(Some(expressions.next().map_or(first.clone(), |second| {
            Expression::Or(
                std::iter::once(first)
                    .chain(std::iter::once(second))
                    .chain(expressions)
                    .collect(),
            )
        })));
    }
    if let Some(value) = cql_filter {
        return parse_cql(value, FilterLimits::default())
            .map(Some)
            .map_err(|_| WfsError::InvalidCql);
    }
    if let Some(value) = xml_filter {
        return parse_filter_xml(value.as_bytes(), FilterLimits::default())
            .map(Some)
            .map_err(|_| WfsError::InvalidFilter);
    }
    Ok(None)
}

const GET_FEATURE_BY_ID: &str = "http://www.opengis.net/def/query/OGC-WFS/0/GetFeatureById";
const GET_FEATURE_BY_ID_DEPRECATED: &str = "urn:ogc:def:query:OGC-WFS::GetFeatureById";

/// The full type name of the `ID` of `GetFeatureById`, which only the server sets: the `ID` itself
/// stays as written, since its prefix is compared literally.
pub const ID_TYPE_NAME: &str = "ID_TYPENAME";

fn parse_get_feature_by_id(
    context: &RequestContext,
    version: Version,
) -> Result<Option<String>, WfsError> {
    let stored_query = scalar(context, "STOREDQUERY_ID")?;
    let id = scalar(context, "ID")?;
    let Some(stored_query) = stored_query else {
        return if id.is_some() {
            Err(WfsError::InvalidParameter("ID"))
        } else {
            Ok(None)
        };
    };
    if !is_wfs20(version) {
        return Err(WfsError::InvalidParameter("STOREDQUERY_ID"));
    }
    if !stored_query.eq_ignore_ascii_case(GET_FEATURE_BY_ID)
        && stored_query != GET_FEATURE_BY_ID_DEPRECATED
    {
        return Err(WfsError::InvalidParameter("STOREDQUERY_ID"));
    }
    for parameter in [
        "TYPENAMES",
        "TYPENAME",
        "RESOURCEID",
        "FEATUREID",
        "CQL_FILTER",
        "FILTER",
        "FILTER_XML",
        "BBOX",
        "PROPERTYNAME",
        "SORTBY",
        "SRSNAME",
    ] {
        if !context.parameters.values(parameter).is_empty() {
            return Err(WfsError::InvalidParameter("STOREDQUERY_ID"));
        }
    }
    let id = id.ok_or(WfsError::InvalidParameter("ID"))?;
    validate_feature_id(id, "ID")?;
    Ok(Some(id.to_owned()))
}

fn parse_feature_ids(
    context: &RequestContext,
    version: Version,
) -> Result<Option<Vec<String>>, WfsError> {
    let resource_ids = scalar(context, "RESOURCEID")?;
    let legacy_ids = scalar(context, "FEATUREID")?;
    if resource_ids.is_some() && legacy_ids.is_some() {
        return Err(WfsError::InvalidParameter("FILTER"));
    }
    let (parameter, value) = match (version, resource_ids, legacy_ids) {
        (V200 | V202, Some(value), None) => ("RESOURCEID", value),
        // GeoServer 3.x retains FEATUREID as a WFS 2.x KVP alias. Use the same
        // identifier validation and type binding, including composite key tails.
        (_, Some(_), None) => return Err(WfsError::InvalidParameter("RESOURCEID")),
        (_, None, Some(value)) => ("FEATUREID", value),
        (_, None, None) => return Ok(None),
        _ => unreachable!("mutually exclusive identifier parameters checked above"),
    };
    let ids = parse_name_list(value, parameter)?;
    let requested = scalar(context, "TYPENAMES")?.or(scalar(context, "TYPENAME")?);
    let mut inferred_type = None;
    for id in &ids {
        if let Some(type_name) = validate_feature_id(id, parameter)? {
            let type_name = feature_id_type_name(id, requested).unwrap_or(type_name);
            if let Some(expected) = inferred_type
                && !same_public_type_name(expected, type_name)
            {
                return Err(WfsError::InvalidParameter(parameter));
            }
            inferred_type = Some(type_name);
        }
    }
    Ok(Some(ids))
}

fn feature_id_type_name<'a>(id: &'a str, requested: Option<&str>) -> Option<&'a str> {
    if let Some(requested) = requested {
        let local = requested.rsplit(':').next().unwrap_or(requested);
        for candidate in [requested, local] {
            if id
                .strip_prefix(candidate)
                .is_some_and(|suffix| suffix.starts_with('.'))
            {
                return Some(&id[..candidate.len()]);
            }
        }
    }
    id.split_once('.').map(|(name, _)| name)
}

fn validate_feature_id<'a>(
    id: &'a str,
    parameter: &'static str,
) -> Result<Option<&'a str>, WfsError> {
    if id.is_empty() || id.len() > 512 || !tastegeo_datastore_api::valid_resource_id(id) {
        return Err(WfsError::InvalidParameter(parameter));
    }
    let Some((type_name, local_id)) = id.split_once('.') else {
        return Ok(None);
    };
    if type_name.is_empty() || local_id.is_empty() {
        return Err(WfsError::InvalidParameter(parameter));
    }
    Ok(Some(type_name))
}

fn same_public_type_name(left: &str, right: &str) -> bool {
    left == right
        || left
            .rsplit(':')
            .next()
            .is_some_and(|local| right.rsplit(':').next().is_some_and(|other| local == other))
}

/// Executes a `GetFeature` plan through a capability-negotiated bounded feature stream.
///
/// # Errors
///
/// Returns a stable query/output error for schema mismatches, store failures, invalid features,
/// cancellation, or response limits.
pub async fn execute_get_feature<S: VectorStore + ?Sized>(
    store: &S,
    context: &QueryContext,
    plan: &GetFeaturePlan,
    max_output_bytes: usize,
) -> Result<FeatureResponse, WfsError> {
    let counts = count_get_feature_match_profile(store, context, plan).await?;
    if plan.hits_only {
        return serialize_hits(
            plan,
            counts.reported,
            context.max_features,
            max_output_bytes,
        );
    }
    let (source_schema, validation_schema, mut stream) =
        prepare_get_feature(store, context, plan).await?;
    let mut features = Vec::new();
    while let Some(mut feature) = stream
        .try_next()
        .await
        .map_err(|error| store_error(&error))?
    {
        validate_public_feature(&mut feature, plan, &validation_schema, source_schema.crs)?;
        features.push(feature);
    }
    serialize_features(
        plan,
        &validation_schema,
        &features,
        counts.reported,
        max_output_bytes,
    )
}

/// A `BBOX` given in another CRS than the layer's, as the layer CRS envelope of its corners.
fn bbox_in_layer_crs(
    (envelope, crs): (Envelope, tastegeo_crs::CrsId),
    layer: Option<tastegeo_crs::CrsId>,
) -> Result<(Envelope, tastegeo_crs::CrsId), WfsError> {
    let Some(layer) = layer.filter(|layer| *layer != crs) else {
        return Ok((envelope, crs));
    };
    if !tastegeo_crs::supports_transform(crs, layer) {
        return Ok((envelope, crs));
    }
    let corners = [
        tastegeo_geometry::Coordinate::xy(envelope.min_x, envelope.min_y),
        tastegeo_geometry::Coordinate::xy(envelope.max_x, envelope.min_y),
        tastegeo_geometry::Coordinate::xy(envelope.max_x, envelope.max_y),
        tastegeo_geometry::Coordinate::xy(envelope.min_x, envelope.max_y),
    ];
    let moved = tastegeo_crs::transform_coordinates(
        &corners,
        crs,
        layer,
        tastegeo_crs::TransformLimits::default(),
    )
    .map_err(|_| WfsError::InvalidParameter("BBOX"))?;
    let first = moved.first().ok_or(WfsError::InvalidParameter("BBOX"))?;
    let envelope = moved.iter().fold(
        Envelope::new(first.x, first.y, first.x, first.y),
        |envelope, point| envelope.expand(point.x, point.y),
    );
    Ok((envelope, layer))
}

async fn prepare_get_feature<S: VectorStore + ?Sized>(
    store: &S,
    context: &QueryContext,
    plan: &GetFeaturePlan,
) -> Result<(FeatureType, FeatureType, BoundedFeatureStream), WfsError> {
    let (schema, validation, stream, _) =
        prepare_get_feature_with_query(store, context, plan, false).await?;
    Ok((schema, validation, stream))
}

async fn prepare_get_feature_query<S: VectorStore + ?Sized>(
    store: &S,
    context: &QueryContext,
    plan: &GetFeaturePlan,
    counting: bool,
) -> Result<(FeatureType, FeatureType, Query), WfsError> {
    let schema = store
        .schema(context, &plan.type_name)
        .await
        .map_err(|error| schema_store_error(&error))?;
    schema.validate().map_err(|_| WfsError::InvalidQuery)?;
    let public_schema = plan.public_schema.as_ref().unwrap_or(&schema);
    public_schema
        .validate()
        .map_err(|_| WfsError::InvalidQuery)?;
    validate_sort_fields(&schema, &plan.sort, &plan.type_name)?;
    if let Some(target) = plan.output_crs {
        let source = schema.crs.ok_or(WfsError::InvalidParameter("SRSNAME"))?;
        if !tastegeo_crs::supports_transform(source, target) {
            return Err(WfsError::InvalidParameter("SRSNAME"));
        }
    }
    if let Some(properties) = &plan.properties
        && properties.iter().any(|property| {
            !public_schema
                .attributes
                .iter()
                .any(|attribute| attribute.name == *property)
        })
    {
        return Err(WfsError::InvalidParameter("PROPERTYNAME"));
    }
    let normalized_filter = plan
        .filter
        .as_ref()
        .map(|filter| normalize_resource_ids(filter, &plan.type_name));
    let predicate = normalized_filter
        .as_ref()
        .map(|filter| lower(filter, public_schema).map_err(|_| WfsError::InvalidQuery))
        .transpose()?;
    let effective_properties = plan.properties.as_ref().map(|requested| {
        public_schema
            .attributes
            .iter()
            .filter(|attribute| !attribute.nullable || requested.contains(&attribute.name))
            .map(|attribute| attribute.name.clone())
            .collect::<Vec<_>>()
    });
    let query = Query {
        type_name: plan.type_name.clone(),
        properties: effective_properties.clone().or_else(|| {
            plan.public_schema.as_ref().map(|schema| {
                schema
                    .attributes
                    .iter()
                    .map(|attribute| attribute.name.clone())
                    .collect()
            })
        }),
        predicate,
        bbox: plan
            .bbox
            .map(|bbox| bbox_in_layer_crs(bbox, schema.crs))
            .transpose()?,
        sort: if counting {
            Vec::new()
        } else {
            plan.sort.clone()
        },
        offset: plan.offset,
        limit: plan.limit,
    };
    if !query
        .required_capabilities()
        .iter()
        .all(|capability| store.capabilities().supports(*capability))
    {
        return Err(WfsError::InvalidQuery);
    }
    query
        .validate(&schema)
        .map_err(|error| store_error(&error))?;
    let mut validation_schema = projected_schema(public_schema, effective_properties.as_deref())?;
    if let Some(output_crs) = plan.output_crs {
        validation_schema.crs = Some(output_crs);
    }
    Ok((schema, validation_schema, query))
}

async fn open_get_feature_stream<S: VectorStore + ?Sized>(
    store: &S,
    context: &QueryContext,
    plan: &GetFeaturePlan,
    query: Query,
) -> Result<BoundedFeatureStream, WfsError> {
    let stream = store
        .query(context, query.clone())
        .await
        .map_err(|error| store_error(&error))?;
    let stream: tastegeo_datastore_api::FeatureStream =
        if store.feature_ids_are_native(&plan.type_name) {
            let local_type = plan
                .type_name
                .rsplit(':')
                .next()
                .unwrap_or(&plan.type_name)
                .to_owned();
            Box::pin(stream.map_ok(move |mut feature| {
                feature.id = format!("{local_type}.{}", feature.id);
                feature
            }))
        } else {
            stream
        };
    let stream = BoundedFeatureStream::new(stream, context);
    Ok(stream)
}

async fn prepare_get_feature_with_query<S: VectorStore + ?Sized>(
    store: &S,
    context: &QueryContext,
    plan: &GetFeaturePlan,
    counting: bool,
) -> Result<(FeatureType, FeatureType, BoundedFeatureStream, Query), WfsError> {
    let (schema, validation, query) =
        prepare_get_feature_query(store, context, plan, counting).await?;
    let stream = open_get_feature_stream(store, context, plan, query.clone()).await?;
    Ok((schema, validation, stream, query))
}

fn validate_sort_fields(
    schema: &FeatureType,
    sort: &[SortBy],
    type_name: &str,
) -> Result<(), WfsError> {
    for field in sort {
        if !schema
            .attributes
            .iter()
            .any(|attribute| attribute.name == field.property)
        {
            return Err(WfsError::IllegalSortProperty {
                property: field.property.clone(),
                type_name: type_name.to_owned(),
            });
        }
    }
    Ok(())
}

fn validate_public_feature(
    feature: &mut Feature,
    plan: &GetFeaturePlan,
    validation_schema: &FeatureType,
    source_crs: Option<tastegeo_crs::CrsId>,
) -> Result<(), WfsError> {
    let kml_default = (plan.output_crs.is_none() && plan.output_format == FeatureOutputFormat::Kml)
        .then_some(tastegeo_crs::CrsId::Crs84);
    if !plan.hits_only
        && let Some(target) = plan.output_crs.or(kml_default)
    {
        // A KML layer without a declared CRS is taken as already longitude, latitude.
        let source = match source_crs {
            Some(source) => source,
            None if kml_default.is_some() => target,
            None => return Err(WfsError::InvalidParameter("SRSNAME")),
        };
        if source != target {
            for value in feature.values.values_mut() {
                if let Value::Geometry(geometry) = value {
                    *geometry = tastegeo_crs::transform_geometry(
                        geometry,
                        source,
                        target,
                        tastegeo_crs::TransformLimits::default(),
                    )
                    .map_err(|_| WfsError::InvalidQuery)?;
                }
            }
        }
    }
    feature.id = public_feature_id(&plan.type_name, &feature.id);
    // Read-only WFS output preserves structurally safe legacy source geometry. Requiring valid
    // topology here rejects otherwise serializable GeoServer data (for example a self-touching
    // polygon) before the response is committed. Mutation paths retain their strict validation.
    feature
        .validate_structure(validation_schema, GeometryLimits::default())
        .map_err(|_| WfsError::InvalidQuery)
}

struct StreamingState {
    source: BoundedFeatureStream,
    source_crs: Option<tastegeo_crs::CrsId>,
    validation_schema: FeatureType,
    plan: GetFeaturePlan,
    stage: StreamingStage,
    returned: usize,
    matched: usize,
    timestamp: String,
    emitted_bytes: usize,
    limit: usize,
}

struct QueryStreamingSource {
    source: BoundedFeatureStream,
    source_crs: Option<tastegeo_crs::CrsId>,
    validation_schema: FeatureType,
    plan: GetFeaturePlan,
}

struct QuerySetStreamingState {
    sources: Vec<QueryStreamingSource>,
    source_index: usize,
    response_plan: GetFeatureQuerySetPlan,
    stage: StreamingStage,
    returned: usize,
    matched: usize,
    timestamp: String,
    emitted_bytes: usize,
    limit: usize,
}

struct JoinStreamingState {
    source: JoinStream,
    native_id_sources: std::collections::BTreeSet<String>,
    plan: GetFeatureJoinPlan,
    stage: StreamingStage,
    returned: usize,
    timestamp: String,
    emitted_bytes: usize,
    limit: usize,
}

/// Starts a bounded WFS 2.0 `wfs:Tuple` stream for one native multi-type join.
///
/// # Errors
/// Returns before response commitment when join capabilities, schemas, query bounds, or the
/// datastore stream do not satisfy the advertised contract. Invalid tuples and output overruns
/// terminate the stream fail closed.
#[allow(
    clippy::too_many_lines,
    reason = "the join stream keeps all format branches under one shared bounded state machine"
)]
pub async fn execute_get_feature_join_stream<S: VectorStore + ?Sized>(
    store: &S,
    context: &QueryContext,
    plan: &GetFeatureJoinPlan,
    max_output_bytes: usize,
) -> Result<StreamingFeatureResponse, WfsError> {
    if plan.hits_only {
        return Err(WfsError::InvalidParameter("RESULTTYPE"));
    }
    if !matches!(
        plan.output_format,
        FeatureOutputFormat::Csv | FeatureOutputFormat::Gml | FeatureOutputFormat::GeoJson
    ) {
        return Err(WfsError::InvalidParameter("OUTPUTFORMAT"));
    }
    prepare_get_feature_join(store, context, plan).await?;
    let source = store
        .join(context, plan.query.clone())
        .await
        .map_err(|error| store_error(&error))?;
    let state = JoinStreamingState {
        source,
        native_id_sources: plan
            .query
            .sources
            .iter()
            .filter(|source| store.feature_ids_are_native(&source.type_name))
            .map(|source| source.alias.clone())
            .collect(),
        plan: plan.clone(),
        stage: StreamingStage::Prefix,
        returned: 0,
        timestamp: chrono::Utc::now().to_rfc3339(),
        emitted_bytes: 0,
        limit: max_output_bytes,
    };
    let max_features = context.max_features;
    let body = stream::try_unfold(state, move |mut state| async move {
        loop {
            let chunk = match state.stage {
                StreamingStage::Prefix => {
                    state.stage = StreamingStage::Features;
                    match state.plan.output_format {
                        FeatureOutputFormat::Csv => join_csv_header(&state.plan)?.into_bytes(),
                        FeatureOutputFormat::Gml => {
                            join_gml_prefix(&state.plan, &state.timestamp).into_bytes()
                        }
                        FeatureOutputFormat::GeoJson => {
                            join_geojson_prefix(&state.timestamp)?.into_bytes()
                        }
                        FeatureOutputFormat::Kml
                        | FeatureOutputFormat::ShapeZip
                        | FeatureOutputFormat::GeoPackage
                        | FeatureOutputFormat::Excel
                        | FeatureOutputFormat::Dxf
                        | FeatureOutputFormat::FlatGeobuf
                        | FeatureOutputFormat::GeoParquet => unreachable!("rejected above"),
                    }
                }
                StreamingStage::Features => {
                    if let Some(mut tuple) = state
                        .source
                        .try_next()
                        .await
                        .map_err(|error| store_error(&error))?
                    {
                        state.returned =
                            state.returned.checked_add(1).ok_or(WfsError::OutputLimit)?;
                        if u64::try_from(state.returned).unwrap_or(u64::MAX) > max_features {
                            return Err(WfsError::ResourceLimit);
                        }
                        validate_public_joined_feature(
                            &mut tuple,
                            &state.plan,
                            &state.native_id_sources,
                        )?;
                        match state.plan.output_format {
                            FeatureOutputFormat::Csv => {
                                encode_joined_csv_feature(&state.plan, &tuple, state.returned)?
                                    .into_bytes()
                            }
                            FeatureOutputFormat::Gml => {
                                encode_joined_feature(&state.plan, &tuple)?.into_bytes()
                            }
                            FeatureOutputFormat::GeoJson => {
                                let mut encoded = encode_joined_geojson_feature(
                                    &state.plan,
                                    &tuple,
                                    state.returned,
                                )?;
                                if state.returned > 1 {
                                    encoded.insert(0, b',');
                                }
                                encoded
                            }
                            FeatureOutputFormat::Kml
                            | FeatureOutputFormat::ShapeZip
                            | FeatureOutputFormat::GeoPackage
                            | FeatureOutputFormat::Excel
                            | FeatureOutputFormat::Dxf
                            | FeatureOutputFormat::FlatGeobuf
                            | FeatureOutputFormat::GeoParquet => unreachable!("rejected above"),
                        }
                    } else {
                        state.stage = StreamingStage::Suffix;
                        continue;
                    }
                }
                StreamingStage::Suffix => {
                    state.stage = StreamingStage::Done;
                    match state.plan.output_format {
                        FeatureOutputFormat::Csv => Vec::new(),
                        FeatureOutputFormat::Gml => b"</wfs:FeatureCollection>".to_vec(),
                        FeatureOutputFormat::GeoJson => {
                            format!("],\"numberReturned\":{}}}", state.returned).into_bytes()
                        }
                        FeatureOutputFormat::Kml
                        | FeatureOutputFormat::ShapeZip
                        | FeatureOutputFormat::GeoPackage
                        | FeatureOutputFormat::Excel
                        | FeatureOutputFormat::Dxf
                        | FeatureOutputFormat::FlatGeobuf
                        | FeatureOutputFormat::GeoParquet => unreachable!("rejected above"),
                    }
                }
                StreamingStage::Done => return Ok(None),
            };
            state.emitted_bytes = state
                .emitted_bytes
                .checked_add(chunk.len())
                .filter(|length| *length <= state.limit)
                .ok_or(WfsError::OutputLimit)?;
            return Ok(Some((chunk, state)));
        }
    });
    Ok(StreamingFeatureResponse {
        content_type: match plan.output_format {
            FeatureOutputFormat::Csv => "text/csv",
            FeatureOutputFormat::Gml => "application/gml+xml",
            FeatureOutputFormat::GeoJson => "application/json",
            FeatureOutputFormat::Kml
            | FeatureOutputFormat::ShapeZip
            | FeatureOutputFormat::GeoPackage
            | FeatureOutputFormat::Excel
            | FeatureOutputFormat::Dxf
            | FeatureOutputFormat::FlatGeobuf
            | FeatureOutputFormat::GeoParquet => unreachable!("rejected above"),
        },
        body: Box::pin(body),
    })
}

/// Counts a bounded native join and emits the WFS 2.0 hits document.
///
/// # Errors
/// Returns a resource or query error when the store exceeds the scan ceiling or emits an invalid
/// tuple, and an output error when the hits document exceeds the configured byte limit.
pub async fn execute_get_feature_join_hits<S: VectorStore + ?Sized>(
    store: &S,
    context: &QueryContext,
    plan: &GetFeatureJoinPlan,
    max_output_bytes: usize,
) -> Result<FeatureResponse, WfsError> {
    if !plan.hits_only {
        return Err(WfsError::InvalidParameter("RESULTTYPE"));
    }
    prepare_get_feature_join(store, context, plan).await?;
    let mut count_query = plan.query.clone();
    count_query.offset = 0;
    count_query.limit = Some(context.max_scan_features);
    let mut source = store
        .join(context, count_query)
        .await
        .map_err(|error| store_error(&error))?;
    let native_id_sources = plan
        .query
        .sources
        .iter()
        .filter(|source| store.feature_ids_are_native(&source.type_name))
        .map(|source| source.alias.clone())
        .collect();
    let mut matched = 0_usize;
    while let Some(mut tuple) = source
        .try_next()
        .await
        .map_err(|error| store_error(&error))?
    {
        validate_public_joined_feature(&mut tuple, plan, &native_id_sources)?;
        matched = matched.checked_add(1).ok_or(WfsError::OutputLimit)?;
        if u64::try_from(matched).unwrap_or(u64::MAX) > context.max_scan_features {
            return Err(WfsError::ResourceLimit);
        }
    }
    let body = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><wfs:FeatureCollection xmlns:wfs=\"http://www.opengis.net/wfs/2.0\" numberMatched=\"{matched}\" numberReturned=\"0\" timeStamp=\"{}\"/>",
        chrono::Utc::now().to_rfc3339()
    );
    Ok(FeatureResponse {
        content_type: "application/gml+xml",
        body: bounded(body, max_output_bytes)?,
    })
}

async fn prepare_get_feature_join<S: VectorStore + ?Sized>(
    store: &S,
    context: &QueryContext,
    plan: &GetFeatureJoinPlan,
) -> Result<(), WfsError> {
    if plan.schemas.len() != plan.query.sources.len()
        || plan.schema_encodings.len() != plan.query.sources.len()
    {
        return Err(WfsError::InvalidQuery);
    }
    plan.query
        .negotiate(&store.capabilities())
        .map_err(|error| store_error(&error))?;
    let mut store_schemas = Vec::with_capacity(plan.query.sources.len());
    for (source, published_schema) in plan.query.sources.iter().zip(&plan.schemas) {
        let mut schema = store
            .schema(context, &source.type_name)
            .await
            .map_err(|error| schema_store_error(&error))?;
        schema.name.clone_from(&source.type_name);
        if !join_store_schema_satisfies_public_contract(&schema, published_schema) {
            return Err(WfsError::InvalidQuery);
        }
        store_schemas.push(schema);
    }
    plan.query
        .validate(&store_schemas)
        .map_err(|_| WfsError::InvalidQuery)
}

fn join_store_schema_satisfies_public_contract(
    store_schema: &FeatureType,
    public_schema: &FeatureType,
) -> bool {
    store_schema.name == public_schema.name
        && store_schema.crs == public_schema.crs
        && store_schema.geometry_attribute == public_schema.geometry_attribute
        && public_schema.attributes.iter().all(|public_attribute| {
            store_schema.attributes.iter().any(|store_attribute| {
                store_attribute.name == public_attribute.name
                    && store_attribute.data_type == public_attribute.data_type
            })
        })
}

fn validate_public_joined_feature(
    tuple: &mut JoinedFeature,
    plan: &GetFeatureJoinPlan,
    native_id_sources: &std::collections::BTreeSet<String>,
) -> Result<(), WfsError> {
    tuple
        .validate(
            &plan.query.sources,
            &plan.schemas,
            GeometryLimits::default(),
        )
        .map_err(|_| WfsError::InvalidQuery)?;
    for ((member, source), schema) in tuple
        .members
        .iter_mut()
        .zip(&plan.query.sources)
        .zip(&plan.schemas)
    {
        if !plan.hits_only
            && let Some(target) = plan.output_crs
        {
            let source_crs = schema.crs.ok_or(WfsError::InvalidParameter("SRSNAME"))?;
            if source_crs != target {
                for value in member.feature.values.values_mut() {
                    if let Value::Geometry(geometry) = value {
                        *geometry = tastegeo_crs::transform_geometry(
                            geometry,
                            source_crs,
                            target,
                            tastegeo_crs::TransformLimits::default(),
                        )
                        .map_err(|_| WfsError::InvalidQuery)?;
                    }
                }
            }
        }
        member.feature.id = if native_id_sources.contains(&source.alias) {
            let local = source
                .type_name
                .rsplit(':')
                .next()
                .unwrap_or(&source.type_name);
            format!("{local}.{}", member.feature.id)
        } else {
            public_feature_id(&source.type_name, &member.feature.id)
        };
    }
    Ok(())
}

fn join_gml_prefix(plan: &GetFeatureJoinPlan, timestamp: &str) -> String {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><wfs:FeatureCollection xmlns:wfs=\"http://www.opengis.net/wfs/2.0\" xmlns:gml=\"http://www.opengis.net/gml/3.2\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"",
    );
    for (prefix, namespace) in &plan.namespaces {
        xml.push_str(" xmlns:");
        escape_xml(&mut xml, prefix);
        xml.push_str("=\"");
        escape_xml(&mut xml, namespace);
        xml.push('"');
    }
    xml.push_str(" numberMatched=\"unknown\" numberReturned=\"unknown\" timeStamp=\"");
    escape_xml(&mut xml, timestamp);
    xml.push_str("\" xsi:schemaLocation=\"http://www.opengis.net/wfs/2.0 https://schemas.opengis.net/wfs/2.0/wfs.xsd\">");
    xml
}

fn join_geojson_prefix(timestamp: &str) -> Result<String, WfsError> {
    let timestamp = serde_json::to_string(timestamp).map_err(|_| WfsError::InvalidQuery)?;
    Ok(format!(
        "{{\"type\":\"FeatureCollection\",\"timeStamp\":{timestamp},\"numberMatched\":\"unknown\",\"features\":["
    ))
}

fn encode_joined_geojson_feature(
    plan: &GetFeatureJoinPlan,
    tuple: &JoinedFeature,
    ordinal: usize,
) -> Result<Vec<u8>, WfsError> {
    if plan.schema_encodings.len() != plan.schemas.len() {
        return Err(WfsError::InvalidQuery);
    }
    let mut members = serde_json::Map::new();
    for (((member, source), schema), encoding) in tuple
        .members
        .iter()
        .zip(&plan.query.sources)
        .zip(&plan.schemas)
        .zip(&plan.schema_encodings)
    {
        let mut output_schema = projected_join_schema(source, schema)?;
        if output_schema.geometry_attribute.is_some()
            && let Some(output_crs) = plan.output_crs
        {
            output_schema.crs = Some(output_crs);
        }
        let encoded = encode_geojson_feature(
            &output_schema,
            &member.feature,
            *encoding,
            plan.feature_bounding,
        )?;
        let document = serde_json::from_slice(&encoded).map_err(|_| WfsError::InvalidQuery)?;
        members.insert(source.alias.clone(), document);
    }
    serde_json::to_vec(&serde_json::json!({
        "type": "Feature",
        "id": format!("Tuple.{ordinal}"),
        "geometry": null,
        "properties": members
    }))
    .map_err(|_| WfsError::InvalidQuery)
}

fn encode_joined_feature(
    plan: &GetFeatureJoinPlan,
    tuple: &JoinedFeature,
) -> Result<String, WfsError> {
    let mut xml = String::from("<wfs:member><wfs:Tuple>");
    for (((member, source), schema), encoding) in tuple
        .members
        .iter()
        .zip(&plan.query.sources)
        .zip(&plan.schemas)
        .zip(&plan.schema_encodings)
    {
        let namespace = plan
            .namespaces
            .iter()
            .find(|(prefix, _)| source.type_name.starts_with(&format!("{prefix}:")))
            .map(|(_, namespace)| namespace.clone());
        let member_plan = GetFeaturePlan {
            schema_encoding: *encoding,
            version: plan.version,
            type_name: source.type_name.clone(),
            properties: source.properties.clone(),
            filter: None,
            bbox: None,
            output_crs: None,
            gml_crs: plan.gml_crs.clone(),
            sort: Vec::new(),
            offset: 0,
            paging_requested: false,
            limit: None,
            hits_only: false,
            get_feature_by_id: false,
            output_format: FeatureOutputFormat::Gml,
            csv_separator: ',',
            feature_namespace_uri: namespace,
            public_schema: None,
            application_schema_url: None,
            hits_next_url: None,
            previous_url: None,
            feature_bounding: plan.feature_bounding,
        };
        let mut output_schema = projected_join_schema(source, schema)?;
        if output_schema.geometry_attribute.is_some()
            && let Some(output_crs) = plan.output_crs
        {
            output_schema.crs = Some(output_crs);
        }
        let encoded = encode_gml_feature(&member_plan, &output_schema, &member.feature)?;
        let feature = encoded
            .strip_prefix("<wfs:member>")
            .and_then(|value| value.strip_suffix("</wfs:member>"))
            .ok_or(WfsError::InvalidQuery)?;
        xml.push_str("<wfs:member>");
        xml.push_str(feature);
        xml.push_str("</wfs:member>");
    }
    xml.push_str("</wfs:Tuple></wfs:member>");
    Ok(xml)
}

fn join_csv_header(plan: &GetFeatureJoinPlan) -> Result<String, WfsError> {
    let mut csv = String::from("FID");
    for (source, schema) in plan.query.sources.iter().zip(&plan.schemas) {
        let schema = projected_join_schema(source, schema)?;
        for attribute in schema.attributes {
            csv.push(plan.csv_separator);
            csv_escape(&mut csv, &format!("{}.{}", source.alias, attribute.name));
        }
    }
    csv.push_str("\r\n");
    Ok(csv)
}

fn encode_joined_csv_feature(
    plan: &GetFeatureJoinPlan,
    tuple: &JoinedFeature,
    ordinal: usize,
) -> Result<String, WfsError> {
    let mut csv = String::new();
    csv_escape(&mut csv, &format!("Tuple.{ordinal}"));
    for ((member, source), schema) in tuple
        .members
        .iter()
        .zip(&plan.query.sources)
        .zip(&plan.schemas)
    {
        let schema = projected_join_schema(source, schema)?;
        for attribute in &schema.attributes {
            csv.push(plan.csv_separator);
            let text = csv_value(
                member
                    .feature
                    .values
                    .get(&attribute.name)
                    .unwrap_or(&Value::Null),
            )?;
            csv_escape(&mut csv, &text);
        }
    }
    csv.push_str("\r\n");
    Ok(csv)
}

fn csv_value(value: &Value) -> Result<String, WfsError> {
    match value {
        Value::Null => Ok(String::new()),
        Value::Geometry(geometry) => tastegeo_geometry::to_wkt(
            geometry,
            tastegeo_geometry::WktOptions::default(),
            GeometryLimits::default(),
        )
        .map_err(|_| WfsError::InvalidQuery),
        value => json_value(value)?.as_str().map_or_else(
            || json_value(value).map(|value| value.to_string()),
            |value| Ok(value.to_owned()),
        ),
    }
}

fn projected_join_schema(
    source: &JoinSource,
    schema: &FeatureType,
) -> Result<FeatureType, WfsError> {
    let Some(properties) = &source.properties else {
        return Ok(schema.clone());
    };
    let attributes = schema
        .attributes
        .iter()
        .filter(|attribute| properties.contains(&attribute.name))
        .cloned()
        .collect::<Vec<_>>();
    if attributes.len() != properties.len() {
        return Err(WfsError::InvalidQuery);
    }
    let geometry_attribute = schema
        .geometry_attribute
        .as_ref()
        .filter(|geometry| properties.contains(geometry))
        .cloned();
    Ok(FeatureType {
        name: schema.name.clone(),
        attributes,
        crs: geometry_attribute.as_ref().and(schema.crs),
        geometry_attribute,
    })
}

#[derive(Clone, Copy)]
enum StreamingStage {
    Prefix,
    Features,
    Suffix,
    Done,
}

/// Starts a bounded HTTP-ready feature stream after a bounded count preflight.
///
/// `GeoJSON`, CSV, and GML are streamed one validated feature per chunk. The preflight count makes
/// GML's leading `numberMatched`/`numberReturned` attributes exact without retaining features.
///
/// # Errors
/// Returns before committing response headers when schema, query, capability, or format
/// preflight fails. Errors encountered after streaming begins terminate the body fail-closed.
#[allow(
    clippy::too_many_lines,
    reason = "the single streaming state machine keeps prefix/member/suffix limits auditable"
)]
pub async fn execute_get_feature_stream<S: VectorStore + ?Sized>(
    store: &S,
    context: &QueryContext,
    plan: &GetFeaturePlan,
    max_output_bytes: usize,
) -> Result<StreamingFeatureResponse, WfsError> {
    if plan.hits_only || !plan.output_format.streams() {
        return Err(WfsError::InvalidParameter("OUTPUTFORMAT"));
    }
    let counts = count_get_feature_match_profile(store, context, plan).await?;
    let matched = counts.reported;
    if plan.get_feature_by_id {
        validate_get_feature_by_id_result(plan, counts.actual.ok_or(WfsError::InvalidQuery)?)?;
    }
    let (source_schema, validation_schema, source) =
        prepare_get_feature(store, context, plan).await?;
    let content_type = match plan.output_format {
        FeatureOutputFormat::GeoJson => "application/json",
        FeatureOutputFormat::Csv => "text/csv",
        FeatureOutputFormat::Gml if is_wfs20(plan.version) => "application/gml+xml",
        FeatureOutputFormat::Gml if plan.version == V110 => "text/xml; subtype=gml/3.1.1",
        FeatureOutputFormat::Gml => "text/xml",
        FeatureOutputFormat::Kml => export::KML_CONTENT_TYPE,
        FeatureOutputFormat::ShapeZip
        | FeatureOutputFormat::GeoPackage
        | FeatureOutputFormat::Excel
        | FeatureOutputFormat::Dxf
        | FeatureOutputFormat::FlatGeobuf
        | FeatureOutputFormat::GeoParquet => {
            unreachable!("rejected above")
        }
    };
    let state = StreamingState {
        source,
        source_crs: source_schema.crs,
        validation_schema,
        plan: plan.clone(),
        stage: StreamingStage::Prefix,
        returned: 0,
        matched,
        timestamp: chrono::Utc::now().to_rfc3339(),
        emitted_bytes: 0,
        limit: max_output_bytes,
    };
    let body = stream::try_unfold(state, |mut state| async move {
        loop {
            let chunk = match state.stage {
                StreamingStage::Prefix => {
                    state.stage = StreamingStage::Features;
                    match state.plan.output_format {
                        FeatureOutputFormat::GeoJson => geojson_stream_prefix(
                            &state.validation_schema,
                            state.matched,
                            &state.timestamp,
                        )?,
                        FeatureOutputFormat::Csv => {
                            csv_header(&state.validation_schema, state.plan.csv_separator)
                                .into_bytes()
                        }
                        FeatureOutputFormat::Gml => {
                            gml_stream_prefix(&state.plan, state.matched, &state.timestamp)
                                .into_bytes()
                        }
                        FeatureOutputFormat::Kml => {
                            export::kml_prefix(&state.plan.type_name).into_bytes()
                        }
                        FeatureOutputFormat::ShapeZip
                        | FeatureOutputFormat::GeoPackage
                        | FeatureOutputFormat::Excel
                        | FeatureOutputFormat::Dxf
                        | FeatureOutputFormat::FlatGeobuf
                        | FeatureOutputFormat::GeoParquet => {
                            unreachable!("rejected above")
                        }
                    }
                }
                StreamingStage::Features => {
                    if let Some(mut feature) = state
                        .source
                        .try_next()
                        .await
                        .map_err(|_| WfsError::InvalidQuery)?
                    {
                        validate_public_feature(
                            &mut feature,
                            &state.plan,
                            &state.validation_schema,
                            state.source_crs,
                        )?;
                        let mut encoded = match state.plan.output_format {
                            FeatureOutputFormat::GeoJson => encode_geojson_feature(
                                &state.validation_schema,
                                &feature,
                                state.plan.schema_encoding,
                                state.plan.feature_bounding,
                            )?,
                            FeatureOutputFormat::Csv => encode_csv_feature(
                                &state.validation_schema,
                                &feature,
                                state.plan.csv_separator,
                            )?
                            .into_bytes(),
                            FeatureOutputFormat::Gml => {
                                encode_gml_feature(&state.plan, &state.validation_schema, &feature)?
                                    .into_bytes()
                            }
                            FeatureOutputFormat::Kml => {
                                export::kml_placemark(&state.validation_schema, &feature)?
                                    .into_bytes()
                            }
                            FeatureOutputFormat::ShapeZip
                            | FeatureOutputFormat::GeoPackage
                            | FeatureOutputFormat::Excel
                            | FeatureOutputFormat::Dxf
                            | FeatureOutputFormat::FlatGeobuf
                            | FeatureOutputFormat::GeoParquet => {
                                unreachable!("rejected above")
                            }
                        };
                        if state.plan.output_format == FeatureOutputFormat::GeoJson
                            && state.returned > 0
                        {
                            encoded.insert(0, b',');
                        }
                        state.returned =
                            state.returned.checked_add(1).ok_or(WfsError::OutputLimit)?;
                        encoded
                    } else {
                        state.stage = StreamingStage::Suffix;
                        continue;
                    }
                }
                StreamingStage::Suffix => {
                    state.stage = StreamingStage::Done;
                    match state.plan.output_format {
                        FeatureOutputFormat::GeoJson => {
                            geojson_stream_suffix(&state.plan, state.matched, state.returned)?
                        }
                        FeatureOutputFormat::Csv => Vec::new(),
                        FeatureOutputFormat::Gml => {
                            gml_stream_suffix(&state.plan).as_bytes().to_vec()
                        }
                        FeatureOutputFormat::Kml => export::KML_SUFFIX.as_bytes().to_vec(),
                        FeatureOutputFormat::ShapeZip
                        | FeatureOutputFormat::GeoPackage
                        | FeatureOutputFormat::Excel
                        | FeatureOutputFormat::Dxf
                        | FeatureOutputFormat::FlatGeobuf
                        | FeatureOutputFormat::GeoParquet => {
                            unreachable!("rejected above")
                        }
                    }
                }
                StreamingStage::Done => return Ok(None),
            };
            state.emitted_bytes = state
                .emitted_bytes
                .checked_add(chunk.len())
                .filter(|length| *length <= state.limit)
                .ok_or(WfsError::OutputLimit)?;
            if chunk.is_empty() {
                continue;
            }
            return Ok(Some((chunk, state)));
        }
    });
    Ok(StreamingFeatureResponse {
        content_type,
        body: Box::pin(body),
    })
}

/// Streams a WFS 2.0 `ValueCollection` over the shared bounded feature query path.
///
/// The implementation supports one direct property reference and GML 3.2 output. A preflight
/// count makes the collection cardinalities exact without retaining feature rows.
///
/// # Errors
/// Returns before response commitment for invalid schemas, properties, capabilities, or limits.
/// Errors after streaming begins terminate the body fail-closed.
pub async fn execute_get_property_value_stream<S: VectorStore + ?Sized>(
    store: &S,
    context: &QueryContext,
    plan: &GetPropertyValuePlan,
    max_output_bytes: usize,
) -> Result<StreamingFeatureResponse, WfsError> {
    if !is_wfs20(plan.feature.version)
        || plan.feature.hits_only
        || plan.feature.output_format != FeatureOutputFormat::Gml
    {
        return Err(WfsError::InvalidParameter("OUTPUTFORMAT"));
    }
    count_get_feature_matches(store, context, &plan.feature).await?;
    let (source_schema, validation_schema, source) =
        prepare_get_feature(store, context, &plan.feature).await?;
    let state = PropertyValueStreamingState {
        source,
        source_crs: source_schema.crs,
        validation_schema,
        plan: plan.clone(),
        stage: StreamingStage::Prefix,
        returned: 0,
        emitted_bytes: 0,
        limit: max_output_bytes,
    };
    let body = stream::try_unfold(state, |mut state| async move {
        loop {
            let chunk = match state.stage {
                StreamingStage::Prefix => {
                    state.stage = StreamingStage::Features;
                    property_value_prefix(&state.plan.feature).into_bytes()
                }
                StreamingStage::Features => {
                    if let Some(mut feature) = state
                        .source
                        .try_next()
                        .await
                        .map_err(|error| store_error(&error))?
                    {
                        validate_public_feature(
                            &mut feature,
                            &state.plan.feature,
                            &state.validation_schema,
                            state.source_crs,
                        )?;
                        state.returned =
                            state.returned.checked_add(1).ok_or(WfsError::OutputLimit)?;
                        encode_property_value_member(
                            &state.plan,
                            &state.validation_schema,
                            &feature,
                        )?
                        .into_bytes()
                    } else {
                        state.stage = StreamingStage::Suffix;
                        continue;
                    }
                }
                StreamingStage::Suffix => {
                    state.stage = StreamingStage::Done;
                    b"</wfs:ValueCollection>".to_vec()
                }
                StreamingStage::Done => return Ok(None),
            };
            state.emitted_bytes = state
                .emitted_bytes
                .checked_add(chunk.len())
                .filter(|length| *length <= state.limit)
                .ok_or(WfsError::OutputLimit)?;
            return Ok(Some((chunk, state)));
        }
    });
    Ok(StreamingFeatureResponse {
        content_type: "text/xml",
        body: Box::pin(body),
    })
}

struct PropertyValueStreamingState {
    source: BoundedFeatureStream,
    source_crs: Option<tastegeo_crs::CrsId>,
    validation_schema: FeatureType,
    plan: GetPropertyValuePlan,
    stage: StreamingStage,
    returned: usize,
    emitted_bytes: usize,
    limit: usize,
}

fn property_value_prefix(plan: &GetFeaturePlan) -> String {
    let prefix = feature_prefix(plan);
    let namespace = plan
        .feature_namespace_uri
        .as_deref()
        .unwrap_or("urn:geoserver-rs");
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><wfs:ValueCollection xmlns:wfs=\"http://www.opengis.net/wfs/2.0\" xmlns:gml=\"http://www.opengis.net/gml/3.2\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xmlns:",
    );
    escape_xml(&mut xml, prefix);
    xml.push_str("=\"");
    escape_xml(&mut xml, namespace);
    xml.push_str("\" xsi:schemaLocation=\"http://www.opengis.net/wfs/2.0 https://schemas.opengis.net/wfs/2.0/wfs.xsd\">");
    xml
}

fn encode_property_value_member(
    plan: &GetPropertyValuePlan,
    schema: &FeatureType,
    feature: &Feature,
) -> Result<String, WfsError> {
    if plan.feature_id {
        let mut xml = String::from("<wfs:member><gml:identifier>");
        escape_xml(&mut xml, &feature.id);
        xml.push_str("</gml:identifier></wfs:member>");
        return Ok(xml);
    }
    let value = feature
        .values
        .get(&plan.value_reference)
        .ok_or(WfsError::InvalidQuery)?;
    let mut xml = String::from("<wfs:member>");
    let prefix = plan
        .value_prefix
        .as_deref()
        .unwrap_or_else(|| feature_prefix(&plan.feature));
    xml.push('<');
    xml.push_str(prefix);
    xml.push(':');
    xml.push_str(&plan.value_reference);
    if matches!(value, Value::Null) {
        xml.push_str(" xsi:nil=\"true\"/>");
        xml.push_str("</wfs:member>");
        return Ok(xml);
    }
    xml.push('>');
    match value {
        Value::Null => unreachable!("null property values return above"),
        Value::Boolean(value) => xml.push_str(if *value { "true" } else { "false" }),
        Value::Int32(value) => write!(xml, "{value}").expect("writing to String cannot fail"),
        Value::Int64(value) => write!(xml, "{value}").expect("writing to String cannot fail"),
        Value::Float64(value) => write!(xml, "{value}").expect("writing to String cannot fail"),
        Value::Decimal(value) => write!(xml, "{value}").expect("writing to String cannot fail"),
        Value::String(value) => {
            write_xml_string(&mut xml, value, plan.feature.schema_encoding)?;
        }
        Value::Date(value) => write_xml_date(&mut xml, value),
        Value::DateTime(value) => escape_xml(
            &mut xml,
            normalize_transaction_datetime(value)
                .as_deref()
                .unwrap_or(value),
        ),
        Value::Binary(value) => xml.push_str(&BASE64.encode(value)),
        Value::Geometry(geometry) => {
            let geometry_start = xml.len();
            encode_gml_geometry(&mut xml, &plan.feature, schema, geometry, None)?;
            if let tastegeo_geometry::Geometry::MultiLineString(_) = geometry {
                let dimension = geometry_dimension(geometry);
                let encoded = xml[geometry_start..].replace(
                    "<gml:LineString>",
                    &format!("<gml:LineString srsDimension=\"{dimension}\">"),
                );
                xml.truncate(geometry_start);
                xml.push_str(&encoded);
            }
        }
    }
    xml.push_str("</");
    xml.push_str(prefix);
    xml.push(':');
    xml.push_str(&plan.value_reference);
    xml.push('>');
    xml.push_str("</wfs:member>");
    Ok(xml)
}

/// Starts an ordered bounded stream for a nested KVP query set with request-wide paging.
///
/// `GeoJSON` and versioned GML preserve query order without retaining feature rows. For reference
/// compatibility, multi-query CSV serializes only the first feature collection; an offset beyond
/// that collection therefore produces its header without rows.
///
/// # Errors
/// Returns before response commitment for unsupported formats, aggregate scan limits, schema/query
/// failures, or namespace errors. Streaming failures terminate the body fail closed.
#[allow(
    clippy::too_many_lines,
    reason = "the aggregate streaming state machine keeps paging and output ceilings auditable"
)]
pub async fn execute_get_feature_query_set_stream<S: VectorStore + ?Sized>(
    store: &S,
    context: &QueryContext,
    plan: &GetFeatureQuerySetPlan,
    max_output_bytes: usize,
) -> Result<StreamingFeatureResponse, WfsError> {
    if plan.queries.is_empty() || plan.hits_only {
        return Err(WfsError::InvalidParameter("RESULTTYPE"));
    }
    if plan.queries.len() == 1 {
        let mut query = plan.queries[0].clone();
        query.offset = plan.offset;
        query.limit = plan.limit;
        return execute_get_feature_stream(store, context, &query, max_output_bytes).await;
    }
    if !matches!(
        plan.output_format,
        FeatureOutputFormat::GeoJson | FeatureOutputFormat::Gml
    ) {
        let mut first_query = plan.queries[0].clone();
        first_query.offset = plan.offset;
        first_query.limit = plan.limit;
        return execute_get_feature_stream(store, context, &first_query, max_output_bytes).await;
    }
    let version = plan.queries[0].version;
    if plan
        .queries
        .iter()
        .any(|query| query.version != version || query.get_feature_by_id)
    {
        return Err(WfsError::InvalidParameter("OUTPUTFORMAT"));
    }

    let mut matched_counts = Vec::with_capacity(plan.queries.len());
    let mut scanned = 0_usize;
    for query in &plan.queries {
        let count = count_get_feature_match_profile(store, context, query).await?;
        scanned = scanned
            .checked_add(count.reported)
            .ok_or(WfsError::OutputLimit)?;
        if u64::try_from(scanned).unwrap_or(u64::MAX) > context.max_scan_features {
            return Err(WfsError::ResourceLimit);
        }
        matched_counts.push(count.reported);
    }
    let mut matched = 0_usize;
    let mut remaining_offset = plan.offset;
    let mut remaining_limit = plan
        .limit
        .unwrap_or(context.max_features)
        .min(context.max_features);
    let mut sources = Vec::new();
    for (index, (query, count)) in plan.queries.iter().zip(matched_counts).enumerate() {
        if index > 0 && remaining_limit == 0 {
            break;
        }
        matched = matched.checked_add(count).ok_or(WfsError::OutputLimit)?;
        let count = u64::try_from(count).unwrap_or(u64::MAX);
        let take = remaining_limit.min(count.saturating_sub(remaining_offset));
        if take == 0 {
            remaining_offset = remaining_offset.saturating_sub(count.min(remaining_limit));
            continue;
        }
        let mut paged = query.clone();
        paged.offset = remaining_offset;
        paged.limit = Some(take);
        let (source_schema, validation_schema, source) =
            prepare_get_feature(store, context, &paged).await?;
        sources.push(QueryStreamingSource {
            source,
            source_crs: source_schema.crs,
            validation_schema,
            plan: paged,
        });
        remaining_offset = 0;
        remaining_limit -= take;
    }
    if sources.is_empty() {
        let mut empty = plan.queries[0].clone();
        empty.offset = 0;
        empty.limit = Some(0);
        let (source_schema, validation_schema, source) =
            prepare_get_feature(store, context, &empty).await?;
        sources.push(QueryStreamingSource {
            source,
            source_crs: source_schema.crs,
            validation_schema,
            plan: empty,
        });
    }

    let content_type = match plan.output_format {
        FeatureOutputFormat::GeoJson => "application/json",
        FeatureOutputFormat::Gml if is_wfs20(version) => "application/gml+xml",
        FeatureOutputFormat::Gml if version == V110 => "text/xml; subtype=gml/3.1.1",
        FeatureOutputFormat::Gml => "text/xml",
        FeatureOutputFormat::Csv
        | FeatureOutputFormat::Kml
        | FeatureOutputFormat::ShapeZip
        | FeatureOutputFormat::GeoPackage
        | FeatureOutputFormat::Excel
        | FeatureOutputFormat::Dxf
        | FeatureOutputFormat::FlatGeobuf
        | FeatureOutputFormat::GeoParquet => unreachable!("handled above"),
    };
    let mut response_plan = plan.clone();
    response_plan.limit = Some(
        plan.limit
            .unwrap_or(context.max_features)
            .min(context.max_features),
    );
    let state = QuerySetStreamingState {
        sources,
        source_index: 0,
        response_plan,
        stage: StreamingStage::Prefix,
        returned: 0,
        matched,
        timestamp: chrono::Utc::now().to_rfc3339(),
        emitted_bytes: 0,
        limit: max_output_bytes,
    };
    let body = stream::try_unfold(state, |mut state| async move {
        loop {
            let chunk = match state.stage {
                StreamingStage::Prefix => {
                    state.stage = StreamingStage::Features;
                    match state.response_plan.output_format {
                        FeatureOutputFormat::GeoJson => geojson_stream_prefix(
                            &state.sources[0].validation_schema,
                            state.matched,
                            &state.timestamp,
                        )?,
                        FeatureOutputFormat::Gml => query_set_gml_prefix(
                            &state.response_plan,
                            state.matched,
                            &state.timestamp,
                        )?
                        .into_bytes(),
                        FeatureOutputFormat::Csv
                        | FeatureOutputFormat::Kml
                        | FeatureOutputFormat::ShapeZip
                        | FeatureOutputFormat::GeoPackage
                        | FeatureOutputFormat::Excel
                        | FeatureOutputFormat::Dxf
                        | FeatureOutputFormat::FlatGeobuf
                        | FeatureOutputFormat::GeoParquet => unreachable!("handled above"),
                    }
                }
                StreamingStage::Features => {
                    let Some(group) = state.sources.get_mut(state.source_index) else {
                        state.stage = StreamingStage::Suffix;
                        continue;
                    };
                    if let Some(mut feature) = group
                        .source
                        .try_next()
                        .await
                        .map_err(|error| store_error(&error))?
                    {
                        validate_public_feature(
                            &mut feature,
                            &group.plan,
                            &group.validation_schema,
                            group.source_crs,
                        )?;
                        let mut encoded = match state.response_plan.output_format {
                            FeatureOutputFormat::GeoJson => encode_geojson_feature(
                                &group.validation_schema,
                                &feature,
                                group.plan.schema_encoding,
                                group.plan.feature_bounding,
                            )?,
                            FeatureOutputFormat::Gml => {
                                encode_gml_feature(&group.plan, &group.validation_schema, &feature)?
                                    .into_bytes()
                            }
                            FeatureOutputFormat::Csv
                            | FeatureOutputFormat::Kml
                            | FeatureOutputFormat::ShapeZip
                            | FeatureOutputFormat::GeoPackage
                            | FeatureOutputFormat::Excel
                            | FeatureOutputFormat::Dxf
                            | FeatureOutputFormat::FlatGeobuf
                            | FeatureOutputFormat::GeoParquet => unreachable!("handled above"),
                        };
                        if state.response_plan.output_format == FeatureOutputFormat::GeoJson
                            && state.returned > 0
                        {
                            encoded.insert(0, b',');
                        }
                        state.returned =
                            state.returned.checked_add(1).ok_or(WfsError::OutputLimit)?;
                        encoded
                    } else {
                        state.source_index += 1;
                        continue;
                    }
                }
                StreamingStage::Suffix => {
                    state.stage = StreamingStage::Done;
                    match state.response_plan.output_format {
                        FeatureOutputFormat::GeoJson => {
                            format!("],\"numberReturned\":{}}}", state.returned).into_bytes()
                        }
                        FeatureOutputFormat::Gml => {
                            query_set_gml_suffix(state.response_plan.queries[0].version)
                                .as_bytes()
                                .to_vec()
                        }
                        FeatureOutputFormat::Csv
                        | FeatureOutputFormat::Kml
                        | FeatureOutputFormat::ShapeZip
                        | FeatureOutputFormat::GeoPackage
                        | FeatureOutputFormat::Excel
                        | FeatureOutputFormat::Dxf
                        | FeatureOutputFormat::FlatGeobuf
                        | FeatureOutputFormat::GeoParquet => unreachable!("handled above"),
                    }
                }
                StreamingStage::Done => return Ok(None),
            };
            state.emitted_bytes = state
                .emitted_bytes
                .checked_add(chunk.len())
                .filter(|length| *length <= state.limit)
                .ok_or(WfsError::OutputLimit)?;
            if chunk.is_empty() {
                continue;
            }
            return Ok(Some((chunk, state)));
        }
    });
    Ok(StreamingFeatureResponse {
        content_type,
        body: Box::pin(body),
    })
}

/// Counts every grouped query and emits one versioned aggregate hits document.
///
/// # Errors
/// Returns a bounded store, scan-ceiling, or output error before response commitment.
pub async fn execute_get_feature_query_set_hits<S: VectorStore + ?Sized>(
    store: &S,
    context: &QueryContext,
    plan: &GetFeatureQuerySetPlan,
    max_output_bytes: usize,
) -> Result<FeatureResponse, WfsError> {
    if plan.queries.is_empty() || !plan.hits_only {
        return Err(WfsError::InvalidParameter("RESULTTYPE"));
    }
    let mut matched = 0_usize;
    for query in &plan.queries {
        matched = matched
            .checked_add(count_get_feature_matches(store, context, query).await?)
            .ok_or(WfsError::OutputLimit)?;
        if u64::try_from(matched).unwrap_or(u64::MAX) > context.max_scan_features {
            return Err(WfsError::ResourceLimit);
        }
    }
    serialize_hits(
        &plan.queries[0],
        matched,
        context.max_features,
        max_output_bytes,
    )
}

fn query_set_gml_prefix(
    plan: &GetFeatureQuerySetPlan,
    matched: usize,
    timestamp: &str,
) -> Result<String, WfsError> {
    let version = plan
        .queries
        .first()
        .ok_or(WfsError::InvalidParameter("TYPENAMES"))?
        .version;
    let mut namespaces = std::collections::BTreeMap::<String, String>::new();
    let mut application_schemas = std::collections::BTreeMap::<String, String>::new();
    for query in &plan.queries {
        if query.version != version {
            return Err(WfsError::InvalidParameter("VERSION"));
        }
        let prefix = feature_prefix(query).to_owned();
        let namespace = query
            .feature_namespace_uri
            .clone()
            .ok_or(WfsError::InvalidParameter("TYPENAMES"))?;
        if matches!(prefix.as_str(), "wfs" | "gml" | "xsi")
            || namespaces
                .insert(prefix, namespace.clone())
                .is_some_and(|existing| existing != namespace)
        {
            return Err(WfsError::InvalidParameter("TYPENAMES"));
        }
        if let Some(schema_url) = &query.application_schema_url
            && application_schemas
                .insert(namespace, schema_url.clone())
                .is_some_and(|existing| existing != *schema_url)
        {
            return Err(WfsError::InvalidParameter("TYPENAMES"));
        }
    }
    let available = u64::try_from(matched)
        .unwrap_or(u64::MAX)
        .saturating_sub(plan.offset);
    let returned = plan.limit.map_or(available, |limit| limit.min(available));
    let mut xml = if is_wfs20(version) {
        String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><wfs:FeatureCollection xmlns:wfs=\"http://www.opengis.net/wfs/2.0\" xmlns:gml=\"http://www.opengis.net/gml/3.2\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"",
        )
    } else {
        String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><wfs:FeatureCollection xmlns:wfs=\"http://www.opengis.net/wfs\" xmlns:gml=\"http://www.opengis.net/gml\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"",
        )
    };
    for (prefix, namespace) in namespaces {
        xml.push_str(" xmlns:");
        escape_xml(&mut xml, &prefix);
        xml.push_str("=\"");
        escape_xml(&mut xml, &namespace);
        xml.push('"');
    }
    if version == V100 {
        xml.push_str(" xsi:schemaLocation=\"");
        for (namespace, schema_url) in application_schemas {
            escape_xml(&mut xml, &namespace);
            xml.push(' ');
            escape_xml(&mut xml, &schema_url);
            xml.push(' ');
        }
        xml.push_str("http://www.opengis.net/wfs https://schemas.opengis.net/wfs/1.0.0/WFS-basic.xsd\"><gml:boundedBy><gml:null>unknown</gml:null></gml:boundedBy>");
    } else if version == V110 {
        write!(xml, " numberOfFeatures=\"{returned}\" timeStamp=\"")
            .expect("writing to String cannot fail");
        escape_xml(&mut xml, timestamp);
        xml.push_str("\" xsi:schemaLocation=\"http://www.opengis.net/wfs https://schemas.opengis.net/wfs/1.1.0/wfs.xsd\"><gml:featureMembers>");
    } else {
        write!(
            xml,
            " numberMatched=\"{matched}\" numberReturned=\"{returned}\" timeStamp=\""
        )
        .expect("writing to String cannot fail");
        escape_xml(&mut xml, timestamp);
        xml.push_str("\" xsi:schemaLocation=\"http://www.opengis.net/wfs/2.0 https://schemas.opengis.net/wfs/2.0/wfs.xsd\">");
    }
    Ok(xml)
}

fn query_set_gml_suffix(version: Version) -> &'static str {
    if version == V110 {
        "</gml:featureMembers></wfs:FeatureCollection>"
    } else {
        "</wfs:FeatureCollection>"
    }
}

fn page_returned(plan: &GetFeaturePlan, actual: usize) -> u64 {
    let available = u64::try_from(actual)
        .unwrap_or(u64::MAX)
        .saturating_sub(plan.offset);
    plan.limit.map_or(available, |limit| limit.min(available))
}

fn gml_stream_prefix(plan: &GetFeaturePlan, matched: usize, timestamp: &str) -> String {
    gml_stream_prefix_counts(plan, matched, page_returned(plan, matched), timestamp)
}

fn gml_stream_prefix_counts(
    plan: &GetFeaturePlan,
    matched: usize,
    returned: u64,
    timestamp: &str,
) -> String {
    if plan.get_feature_by_id && is_wfs20(plan.version) {
        return String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>");
    }
    let prefix = feature_prefix(plan);
    let namespace = plan
        .feature_namespace_uri
        .as_deref()
        .unwrap_or("urn:geoserver-rs");
    let mut xml = if is_wfs20(plan.version) {
        String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><wfs:FeatureCollection xmlns:wfs=\"http://www.opengis.net/wfs/2.0\" xmlns:gml=\"http://www.opengis.net/gml/3.2\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xmlns:",
        )
    } else {
        String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><wfs:FeatureCollection xmlns:wfs=\"http://www.opengis.net/wfs\" xmlns:gml=\"http://www.opengis.net/gml\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xmlns:",
        )
    };
    escape_xml(&mut xml, prefix);
    xml.push_str("=\"");
    escape_xml(&mut xml, namespace);
    if plan.version == V100 {
        xml.push('"');
    } else if plan.version == V110 {
        write!(xml, "\" numberOfFeatures=\"{returned}\" timeStamp=\"")
            .expect("writing to String cannot fail");
    } else {
        write!(
            xml,
            "\" numberMatched=\"{matched}\" numberReturned=\"{returned}\""
        )
        .expect("writing to String cannot fail");
        if let Some(next) = &plan.hits_next_url
            && should_emit_next_link(plan, matched, returned)
        {
            xml.push_str(" next=\"");
            escape_xml(&mut xml, next);
            xml.push('"');
        }
        if let Some(previous) = &plan.previous_url {
            xml.push_str(" previous=\"");
            escape_xml(&mut xml, previous);
            xml.push('"');
        }
        xml.push_str(" timeStamp=\"");
    }
    if plan.version != V100 {
        escape_xml(&mut xml, timestamp);
    }
    if plan.version == V100 {
        xml.push_str(" xsi:schemaLocation=\"");
        if let Some(schema_url) = &plan.application_schema_url {
            escape_xml(&mut xml, namespace);
            xml.push(' ');
            escape_xml(&mut xml, schema_url);
            xml.push(' ');
        }
        xml.push_str("http://www.opengis.net/wfs https://schemas.opengis.net/wfs/1.0.0/WFS-basic.xsd\"><gml:boundedBy><gml:null>unknown</gml:null></gml:boundedBy>");
    } else if plan.version == V110 {
        xml.push_str("\" xsi:schemaLocation=\"http://www.opengis.net/wfs https://schemas.opengis.net/wfs/1.1.0/wfs.xsd\"><gml:featureMembers>");
    } else {
        xml.push_str("\" xsi:schemaLocation=\"http://www.opengis.net/wfs/2.0 https://schemas.opengis.net/wfs/2.0/wfs.xsd\">");
    }
    xml
}

fn gml_stream_suffix(plan: &GetFeaturePlan) -> &'static str {
    if plan.get_feature_by_id && is_wfs20(plan.version) {
        ""
    } else if plan.version == V110 {
        "</gml:featureMembers></wfs:FeatureCollection>"
    } else {
        "</wfs:FeatureCollection>"
    }
}

fn should_emit_next_link(plan: &GetFeaturePlan, matched: usize, returned: u64) -> bool {
    plan.hits_only
        || (plan.paging_requested
            && plan.offset.saturating_add(returned) < u64::try_from(matched).unwrap_or(u64::MAX))
}

#[derive(Clone, Copy)]
struct FeatureMatchCount {
    actual: Option<usize>,
    reported: usize,
}

async fn count_get_feature_matches<S: VectorStore + ?Sized>(
    store: &S,
    context: &QueryContext,
    plan: &GetFeaturePlan,
) -> Result<usize, WfsError> {
    Ok(count_get_feature_match_profile(store, context, plan)
        .await?
        .reported)
}

async fn count_get_feature_match_profile<S: VectorStore + ?Sized>(
    store: &S,
    context: &QueryContext,
    plan: &GetFeaturePlan,
) -> Result<FeatureMatchCount, WfsError> {
    // Counting returns no feature payload. Keep the original scan ceiling,
    // cancellation, view parameters and recovery fences, while separating the
    // output row cap from the work budget needed to report the total.
    let mut count_context = context.clone();
    count_context.max_features = context.max_scan_features;
    let context = &count_context;
    let mut count_plan = plan.clone();
    count_plan.hits_only = true;
    count_plan.offset = 0;
    count_plan.limit = Some(context.max_features);
    let (source_schema, validation_schema, mut query) =
        prepare_get_feature_query(store, context, &count_plan, true).await?;
    if !plan.get_feature_by_id {
        let mut metadata_query = query.clone();
        metadata_query.sort.clone_from(&plan.sort);
        if let Some(reported) = store
            .metadata_feature_count(context, metadata_query)
            .await
            .map_err(|error| store_error(&error))?
        {
            return Ok(FeatureMatchCount {
                actual: None,
                reported: usize::try_from(reported).map_err(|_| WfsError::OutputLimit)?,
            });
        }
    }
    let mut stream = open_get_feature_stream(store, context, &count_plan, query.clone()).await?;
    let mut matched = 0usize;
    while let Some(mut feature) = stream
        .try_next()
        .await
        .map_err(|error| store_error(&error))?
    {
        validate_public_feature(
            &mut feature,
            &count_plan,
            &validation_schema,
            source_schema.crs,
        )?;
        matched = matched.checked_add(1).ok_or(WfsError::OutputLimit)?;
    }
    // Enumeration need not sort, but the backend's compatibility count strategy
    // must see the original ordering (GeoServer's bounded-BBOX path differs).
    query.sort.clone_from(&plan.sort);
    let reported = store
        .reported_feature_count(context, query)
        .await
        .map_err(|error| store_error(&error))?
        .map(|count| usize::try_from(count).map_err(|_| WfsError::OutputLimit))
        .transpose()?
        .unwrap_or(matched);
    if reported < matched
        || u64::try_from(reported).unwrap_or(u64::MAX) > context.max_features
        || u64::try_from(reported).unwrap_or(u64::MAX) > context.max_scan_features
    {
        return Err(WfsError::ResourceLimit);
    }
    Ok(FeatureMatchCount {
        actual: Some(matched),
        reported,
    })
}

fn geojson_stream_prefix(
    schema: &FeatureType,
    matched: usize,
    timestamp: &str,
) -> Result<Vec<u8>, WfsError> {
    let mut document = serde_json::json!({
        "type": "FeatureCollection",
        "totalFeatures": matched,
        "numberMatched": matched,
        "timeStamp": timestamp,
        "crs": serde_json::Value::Null,
    });
    if let Some(crs) = schema.crs {
        let name = match crs {
            tastegeo_crs::CrsId::Epsg(code) => format!("urn:ogc:def:crs:EPSG::{code}"),
            tastegeo_crs::CrsId::Crs84 => "urn:ogc:def:crs:OGC:1.3:CRS84".to_owned(),
            tastegeo_crs::CrsId::UserDefinedTm(_) => crs.canonical(),
        };
        document["crs"] = serde_json::json!({"type": "name", "properties": {"name": name}});
    }
    let mut prefix = serde_json::to_vec(&document).map_err(|_| WfsError::InvalidQuery)?;
    let Some(b'}') = prefix.pop() else {
        return Err(WfsError::InvalidQuery);
    };
    prefix.extend_from_slice(b",\"features\":[");
    Ok(prefix)
}

fn public_feature_id(type_name: &str, store_id: &str) -> String {
    let local_type = type_name.rsplit(':').next().unwrap_or(type_name);
    if store_id
        .strip_prefix(local_type)
        .is_some_and(|suffix| suffix.starts_with('.'))
    {
        store_id.to_owned()
    } else {
        format!("{local_type}.{store_id}")
    }
}

fn store_public_feature_id<S: VectorStore + ?Sized>(
    store: &S,
    type_name: &str,
    id: &str,
) -> String {
    if store.feature_ids_are_native(type_name) {
        let local = type_name.rsplit(':').next().unwrap_or(type_name);
        format!("{local}.{id}")
    } else {
        public_feature_id(type_name, id)
    }
}

fn parse_name_list(value: &str, parameter: &'static str) -> Result<Vec<String>, WfsError> {
    let names = value
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect::<Vec<_>>();
    if names.is_empty() || names.len() > 256 {
        Err(WfsError::InvalidParameter(parameter))
    } else {
        Ok(names)
    }
}

fn projected_schema(
    schema: &FeatureType,
    properties: Option<&[String]>,
) -> Result<FeatureType, WfsError> {
    let Some(properties) = properties else {
        return Ok(schema.clone());
    };
    let attributes = properties
        .iter()
        .map(|property| {
            schema
                .attributes
                .iter()
                .find(|attribute| attribute.name == *property)
                .cloned()
                .ok_or(WfsError::InvalidParameter("PROPERTYNAME"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let geometry_attribute = schema
        .geometry_attribute
        .as_ref()
        .filter(|geometry| properties.contains(geometry))
        .cloned();
    Ok(FeatureType {
        name: schema.name.clone(),
        attributes,
        crs: geometry_attribute.as_ref().and(schema.crs),
        geometry_attribute,
    })
}

fn parse_bbox(value: &str, version: Version) -> Result<(Envelope, tastegeo_crs::CrsId), WfsError> {
    let parts = value.split(',').map(str::trim).collect::<Vec<_>>();
    if !matches!(parts.len(), 4 | 5) {
        return Err(WfsError::InvalidParameter("BBOX"));
    }
    let coordinates = parts[..4]
        .iter()
        .map(|value| value.parse::<f64>().ok().filter(|value| value.is_finite()))
        .collect::<Option<Vec<_>>>()
        .ok_or(WfsError::InvalidParameter("BBOX"))?;
    let (crs, order) = if parts.len() == 5 {
        tastegeo_crs::parse_ogc_crs(parts[4]).map_err(|_| WfsError::InvalidParameter("BBOX"))?
    } else {
        let crs = tastegeo_crs::CrsId::Epsg(4326);
        (
            crs,
            tastegeo_crs::axis_order(
                tastegeo_crs::OgcProtocol::Wfs,
                tastegeo_crs::ProtocolVersion(version.major, version.minor, version.patch),
                crs,
            ),
        )
    };
    let minimum = order.decode(coordinates[0], coordinates[1]);
    let maximum = order.decode(coordinates[2], coordinates[3]);
    // A box may be a line or a point: the bounds of a single point are.
    if minimum.x > maximum.x || minimum.y > maximum.y {
        return Err(WfsError::InvalidParameter("BBOX"));
    }
    Ok((
        Envelope::new(minimum.x, minimum.y, maximum.x, maximum.y),
        crs,
    ))
}

fn parse_sort(value: &str) -> Result<Vec<SortBy>, WfsError> {
    parse_name_list(value, "SORTBY")?
        .into_iter()
        .map(|entry| {
            let mut parts = entry.split_ascii_whitespace();
            let property = parts.next().ok_or(WfsError::InvalidParameter("SORTBY"))?;
            let direction = match parts.next().map(str::to_ascii_uppercase).as_deref() {
                None | Some("A" | "ASC") => SortDirection::Ascending,
                Some("D" | "DESC") => SortDirection::Descending,
                Some(_) => return Err(WfsError::InvalidParameter("SORTBY")),
            };
            if parts.next().is_some() {
                return Err(WfsError::InvalidParameter("SORTBY"));
            }
            Ok(SortBy {
                property: property.to_owned(),
                direction,
            })
        })
        .collect()
}

fn serialize_features(
    plan: &GetFeaturePlan,
    schema: &FeatureType,
    features: &[Feature],
    matched: usize,
    max_output_bytes: usize,
) -> Result<FeatureResponse, WfsError> {
    debug_assert!(!plan.hits_only);
    match plan.output_format {
        FeatureOutputFormat::GeoJson => {
            serialize_geojson(plan, schema, features, matched, max_output_bytes)
        }
        FeatureOutputFormat::Csv => {
            serialize_csv(schema, features, max_output_bytes, plan.csv_separator)
        }
        FeatureOutputFormat::Gml => {
            serialize_gml_with_count(plan, schema, features, matched, max_output_bytes)
        }
        FeatureOutputFormat::Kml => {
            let mut kml = export::kml_prefix(&plan.type_name);
            for feature in features {
                kml.push_str(&export::kml_placemark(schema, feature)?);
                if kml.len() > max_output_bytes {
                    return Err(WfsError::OutputLimit);
                }
            }
            kml.push_str(export::KML_SUFFIX);
            Ok(FeatureResponse {
                content_type: export::KML_CONTENT_TYPE,
                body: bounded(kml, max_output_bytes)?,
            })
        }
        FeatureOutputFormat::ShapeZip => Ok(FeatureResponse {
            content_type: export::SHAPE_ZIP_CONTENT_TYPE,
            body: export::shape_zip(
                &plan.type_name,
                schema,
                features,
                plan.output_crs.or(schema.crs),
                max_output_bytes,
            )?,
        }),
        FeatureOutputFormat::Excel => Ok(FeatureResponse {
            content_type: formats::XLSX_CONTENT_TYPE,
            body: formats::xlsx(&plan.type_name, schema, features, max_output_bytes)?,
        }),
        FeatureOutputFormat::Dxf => Ok(FeatureResponse {
            content_type: formats::DXF_CONTENT_TYPE,
            body: formats::dxf(&plan.type_name, schema, features, max_output_bytes)?,
        }),
        FeatureOutputFormat::FlatGeobuf => Ok(FeatureResponse {
            content_type: formats::FLATGEOBUF_CONTENT_TYPE,
            body: formats::flatgeobuf(
                &plan.type_name,
                schema,
                features,
                plan.output_crs.or(schema.crs),
                max_output_bytes,
            )?,
        }),
        FeatureOutputFormat::GeoParquet => Ok(FeatureResponse {
            content_type: geoparquet::GEOPARQUET_CONTENT_TYPE,
            body: geoparquet::geoparquet(
                schema,
                features,
                plan.output_crs.or(schema.crs),
                max_output_bytes,
            )?,
        }),
        FeatureOutputFormat::GeoPackage => Ok(FeatureResponse {
            content_type: export::GEOPACKAGE_CONTENT_TYPE,
            body: export::geopackage(
                &plan.type_name,
                schema,
                features,
                plan.output_crs.or(schema.crs),
                max_output_bytes,
            )?,
        }),
    }
}

fn serialize_hits(
    plan: &GetFeaturePlan,
    matched: usize,
    max_features: u64,
    max_output_bytes: usize,
) -> Result<FeatureResponse, WfsError> {
    let timestamp = chrono::Utc::now().to_rfc3339();
    let body = if is_wfs20(plan.version) {
        let next = plan.hits_next_url.as_deref().unwrap_or("");
        let mut body = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><wfs:FeatureCollection xmlns:wfs=\"http://www.opengis.net/wfs/2.0\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" next=\"",
        );
        escape_xml(&mut body, next);
        write!(
            body,
            "\" numberMatched=\"{matched}\" numberReturned=\"0\" timeStamp=\""
        )
        .expect("writing to String cannot fail");
        escape_xml(&mut body, &timestamp);
        body.push_str("\" xsi:schemaLocation=\"http://www.opengis.net/wfs/2.0 https://schemas.opengis.net/wfs/2.0/wfs.xsd\"/>");
        body
    } else {
        let count = if plan.version == V110 {
            page_returned(plan, matched).min(max_features)
        } else {
            0
        };
        let mut body = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><wfs:FeatureCollection xmlns:wfs=\"http://www.opengis.net/wfs\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" numberOfFeatures=\"{count}\" timeStamp=\""
        );
        escape_xml(&mut body, &timestamp);
        body.push_str("\" xsi:schemaLocation=\"http://www.opengis.net/wfs https://schemas.opengis.net/wfs/1.1.0/wfs.xsd\"/>");
        body
    };
    Ok(FeatureResponse {
        content_type: if plan.version == V110 {
            "text/xml; subtype=gml/3.1.1"
        } else {
            "text/xml"
        },
        body: bounded(body, max_output_bytes)?,
    })
}

fn serialize_geojson(
    plan: &GetFeaturePlan,
    schema: &FeatureType,
    features: &[Feature],
    matched: usize,
    limit: usize,
) -> Result<FeatureResponse, WfsError> {
    let mut body = geojson_stream_prefix(schema, matched, &chrono::Utc::now().to_rfc3339())?;
    if body.len() > limit {
        return Err(WfsError::OutputLimit);
    }
    for (index, feature) in features.iter().enumerate() {
        let encoded =
            encode_geojson_feature(schema, feature, plan.schema_encoding, plan.feature_bounding)?;
        if index > 0 {
            append_bounded(&mut body, b",", limit)?;
        }
        append_bounded(&mut body, &encoded, limit)?;
    }
    let suffix = geojson_stream_suffix(plan, matched, features.len())?;
    append_bounded(&mut body, &suffix, limit)?;
    Ok(FeatureResponse {
        content_type: "application/json",
        body,
    })
}

fn geojson_stream_suffix(
    plan: &GetFeaturePlan,
    matched: usize,
    returned: usize,
) -> Result<Vec<u8>, WfsError> {
    let returned_u64 = u64::try_from(returned).map_err(|_| WfsError::OutputLimit)?;
    let mut links = Vec::new();
    if let Some(previous) = &plan.previous_url {
        links.push(serde_json::json!({
            "title": "previous page",
            "type": "application/json",
            "rel": "previous",
            "href": previous,
        }));
    }
    if let Some(next) = &plan.hits_next_url
        && should_emit_next_link(plan, matched, returned_u64)
    {
        links.push(serde_json::json!({
            "title": "next page",
            "type": "application/json",
            "rel": "next",
            "href": next,
        }));
    }
    let mut suffix = format!("],\"numberReturned\":{returned}");
    if !links.is_empty() {
        suffix.push_str(",\"links\":");
        suffix.push_str(&serde_json::to_string(&links).map_err(|_| WfsError::InvalidQuery)?);
    }
    suffix.push('}');
    Ok(suffix.into_bytes())
}

fn encode_geojson_feature(
    schema: &FeatureType,
    feature: &Feature,
    profile: SchemaEncodingProfile,
    bounding: bool,
) -> Result<Vec<u8>, WfsError> {
    let geometry = schema
        .geometry_attribute
        .as_ref()
        .and_then(|name| feature.values.get(name))
        .and_then(|value| match value {
            Value::Geometry(geometry) => Some(geometry),
            _ => None,
        })
        .map(|geometry| tastegeo_geometry::to_geojson(geometry, GeometryLimits::default()))
        .transpose()
        .map_err(|_| WfsError::InvalidQuery)?
        .map(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes))
        .transpose()
        .map_err(|_| WfsError::InvalidQuery)?
        .unwrap_or(serde_json::Value::Null);
    let mut properties = serde_json::Map::new();
    for attribute in &schema.attributes {
        if schema.geometry_attribute.as_deref() != Some(&attribute.name)
            && let Some(value) = feature.values.get(&attribute.name)
        {
            let encoded = if profile == SchemaEncodingProfile::GeoServerSimpleFeatures
                && matches!(value, Value::String(text) if text == "null")
            {
                serde_json::Value::Null
            } else {
                json_value(value)?
            };
            properties.insert(attribute.name.clone(), encoded);
        }
    }
    let mut document = serde_json::json!({
        "type": "Feature",
        "id": feature.id,
        "geometry": geometry,
        "properties": properties
    });
    if let Some(name) = &schema.geometry_attribute {
        document["geometry_name"] = name.clone().into();
    }
    if bounding && let Some(bounds) = feature_bounds(schema, feature) {
        document["bbox"] =
            serde_json::json!([bounds.min_x, bounds.min_y, bounds.max_x, bounds.max_y]);
    }
    serde_json::to_vec(&document).map_err(|_| WfsError::InvalidQuery)
}

fn append_bounded(output: &mut Vec<u8>, value: &[u8], limit: usize) -> Result<(), WfsError> {
    output
        .len()
        .checked_add(value.len())
        .filter(|length| *length <= limit)
        .ok_or(WfsError::OutputLimit)?;
    output.extend_from_slice(value);
    Ok(())
}

fn json_value(value: &Value) -> Result<serde_json::Value, WfsError> {
    Ok(match value {
        Value::Null => serde_json::Value::Null,
        Value::Boolean(value) => (*value).into(),
        Value::Int32(value) => (*value).into(),
        Value::Int64(value) => (*value).into(),
        Value::Float64(value) => serde_json::Number::from_f64(*value)
            .map(serde_json::Value::Number)
            .ok_or(WfsError::InvalidQuery)?,
        Value::Decimal(value) => value
            .to_string()
            .parse::<serde_json::Number>()
            .map(serde_json::Value::Number)
            .map_err(|_| WfsError::InvalidQuery)?,
        Value::String(value) | Value::Date(value) | Value::DateTime(value) => value.clone().into(),
        Value::Binary(value) => value
            .iter()
            .map(u8::to_string)
            .collect::<Vec<_>>()
            .join(",")
            .into(),
        Value::Geometry(_) => return Err(WfsError::InvalidQuery),
    })
}

fn serialize_csv(
    schema: &FeatureType,
    features: &[Feature],
    limit: usize,
    separator: char,
) -> Result<FeatureResponse, WfsError> {
    let mut csv = csv_header(schema, separator);
    for feature in features {
        csv.push_str(&encode_csv_feature(schema, feature, separator)?);
        if csv.len() > limit {
            return Err(WfsError::OutputLimit);
        }
    }
    Ok(FeatureResponse {
        content_type: "text/csv",
        body: bounded(csv, limit)?,
    })
}

fn csv_header(schema: &FeatureType, separator: char) -> String {
    let mut csv = String::from("id");
    for attribute in &schema.attributes {
        csv.push(separator);
        csv_escape(&mut csv, &attribute.name);
    }
    csv.push_str("\r\n");
    csv
}

fn encode_csv_feature(
    schema: &FeatureType,
    feature: &Feature,
    separator: char,
) -> Result<String, WfsError> {
    let mut csv = String::new();
    csv_escape(&mut csv, &feature.id);
    for attribute in &schema.attributes {
        csv.push(separator);
        let text = csv_value(feature.values.get(&attribute.name).unwrap_or(&Value::Null))?;
        csv_escape(&mut csv, &text);
    }
    csv.push_str("\r\n");
    Ok(csv)
}

fn csv_escape(output: &mut String, value: &str) {
    output.push('"');
    output.push_str(&value.replace('"', "\"\""));
    output.push('"');
}

#[cfg(test)]
fn serialize_gml(
    plan: &GetFeaturePlan,
    schema: &FeatureType,
    features: &[Feature],
    limit: usize,
) -> Result<FeatureResponse, WfsError> {
    serialize_gml_with_count(plan, schema, features, features.len(), limit)
}

fn serialize_gml_with_count(
    plan: &GetFeaturePlan,
    schema: &FeatureType,
    features: &[Feature],
    matched: usize,
    limit: usize,
) -> Result<FeatureResponse, WfsError> {
    validate_get_feature_by_id_result(plan, features.len())?;
    let mut xml = gml_stream_prefix(plan, matched, &chrono::Utc::now().to_rfc3339());
    for feature in features {
        xml.push_str(&encode_gml_feature(plan, schema, feature)?);
        if xml.len() > limit {
            return Err(WfsError::OutputLimit);
        }
    }
    xml.push_str(gml_stream_suffix(plan));
    Ok(FeatureResponse {
        content_type: if is_wfs20(plan.version) {
            "application/gml+xml"
        } else if plan.version == V110 {
            "text/xml; subtype=gml/3.1.1"
        } else {
            "text/xml"
        },
        body: bounded(xml, limit)?,
    })
}

/// Serializes retained WFS 2.0 feature versions, including the normative member state.
///
/// # Errors
/// Returns an output or schema error without exposing a partial document.
pub fn serialize_feature_versions(
    plan: &GetFeaturePlan,
    schema: &FeatureType,
    records: &[FeatureVersionRecord],
    limit: usize,
) -> Result<FeatureResponse, WfsError> {
    if !is_wfs20(plan.version) || plan.output_format != FeatureOutputFormat::Gml {
        return Err(WfsError::InvalidQuery);
    }
    let mut xml = gml_stream_prefix(plan, records.len(), &chrono::Utc::now().to_rfc3339());
    for record in records {
        let encoded = encode_gml_feature(plan, schema, &record.feature)?;
        let member = encoded.replacen(
            "<wfs:member>",
            &format!("<wfs:member state=\"{}\">", record.state.as_str()),
            1,
        );
        xml.push_str(&member);
        if xml.len() > limit {
            return Err(WfsError::OutputLimit);
        }
    }
    xml.push_str(gml_stream_suffix(plan));
    Ok(FeatureResponse {
        content_type: "application/gml+xml",
        body: bounded(xml, limit)?,
    })
}

fn validate_get_feature_by_id_result(
    plan: &GetFeaturePlan,
    feature_count: usize,
) -> Result<(), WfsError> {
    if !plan.get_feature_by_id || plan.output_format != FeatureOutputFormat::Gml || plan.hits_only {
        return Ok(());
    }
    match feature_count {
        1 => Ok(()),
        0 => Err(WfsError::FeatureNotFound),
        _ => Err(WfsError::InvalidQuery),
    }
}

fn serialize_gml_with_lock(
    version: Version,
    groups: &[GetFeatureWithLockSnapshotGroup],
    lock_id: &str,
    limit: usize,
) -> Result<FeatureResponse, WfsError> {
    if lock_id.is_empty() || !safe_lock_component(lock_id) {
        return Err(WfsError::InvalidQuery);
    }
    if matches!(version, V100 | V110) {
        return legacy_write::locked_features(version, groups, lock_id, limit);
    }
    let mut namespaces = std::collections::BTreeMap::<String, String>::new();
    let mut feature_count = 0_usize;
    for group in groups {
        if !is_wfs20(group.feature.version) || group.features.is_empty() {
            return Err(WfsError::InvalidQuery);
        }
        feature_count = feature_count
            .checked_add(group.features.len())
            .ok_or(WfsError::OutputLimit)?;
        let prefix = feature_prefix(&group.feature).to_owned();
        let namespace = group
            .feature
            .feature_namespace_uri
            .clone()
            .unwrap_or_else(|| "urn:geoserver-rs".to_owned());
        if matches!(prefix.as_str(), "wfs" | "gml" | "xsi")
            || namespaces
                .insert(prefix.clone(), namespace.clone())
                .is_some_and(|existing| existing != namespace)
        {
            return Err(WfsError::InvalidQuery);
        }
    }
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><wfs:FeatureCollection xmlns:wfs=\"http://www.opengis.net/wfs/2.0\" xmlns:gml=\"http://www.opengis.net/gml/3.2\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"",
    );
    for (prefix, namespace) in namespaces {
        xml.push_str(" xmlns:");
        escape_xml(&mut xml, &prefix);
        xml.push_str("=\"");
        escape_xml(&mut xml, &namespace);
        xml.push('"');
    }
    write!(
        xml,
        " numberMatched=\"{feature_count}\" numberReturned=\"{feature_count}\" timeStamp=\""
    )
    .expect("writing to String cannot fail");
    escape_xml(&mut xml, &chrono::Utc::now().to_rfc3339());
    xml.push_str("\" lockId=\"");
    escape_xml(&mut xml, lock_id);
    xml.push_str("\" xsi:schemaLocation=\"http://www.opengis.net/wfs/2.0 https://schemas.opengis.net/wfs/2.0/wfs.xsd\">");
    for group in groups {
        for feature in &group.features {
            xml.push_str(&encode_gml_feature(&group.feature, &group.schema, feature)?);
            if xml.len() > limit {
                return Err(WfsError::OutputLimit);
            }
        }
    }
    xml.push_str("</wfs:FeatureCollection>");
    Ok(FeatureResponse {
        content_type: "application/gml+xml",
        body: bounded(xml, limit)?,
    })
}

#[allow(clippy::too_many_lines)]
fn encode_gml_feature(
    plan: &GetFeaturePlan,
    schema: &FeatureType,
    feature: &Feature,
) -> Result<String, WfsError> {
    let local = plan
        .type_name
        .rsplit(':')
        .next()
        .ok_or(WfsError::InvalidQuery)?;
    let prefix = feature_prefix(plan);
    let bare_feature = plan.get_feature_by_id && is_wfs20(plan.version);
    let mut xml = if bare_feature {
        String::from("<")
    } else if plan.version == V100 {
        String::from("<gml:featureMember><")
    } else if plan.version == V110 {
        String::from("<")
    } else {
        String::from("<wfs:member><")
    };
    escape_xml(&mut xml, prefix);
    xml.push(':');
    escape_xml(&mut xml, local);
    if explicit_gml_nulls(plan) && feature_has_nillable_null(schema, feature) {
        // TEAM Engine detaches application features before validating them. Keep the
        // namespace used by xsi:nil on the feature itself instead of relying on the
        // surrounding FeatureCollection declaration.
        xml.push_str(" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"");
    }
    if bare_feature {
        xml.push_str(" xmlns:");
        escape_xml(&mut xml, prefix);
        xml.push_str("=\"");
        escape_xml(
            &mut xml,
            plan.feature_namespace_uri
                .as_deref()
                .unwrap_or("urn:geoserver-rs"),
        );
        xml.push_str("\" xmlns:gml=\"http://www.opengis.net/gml/3.2\" gml:id=\"");
    } else if plan.version == V100 {
        xml.push_str(" fid=\"");
    } else {
        xml.push_str(" gml:id=\"");
    }
    escape_xml(&mut xml, &feature.id);
    xml.push_str("\">");
    if !schema
        .attributes
        .iter()
        .any(|attribute| attribute.name == HISTORY_GML_IDENTIFIER)
        && let Some(Value::String(identifier)) = feature.values.get(HISTORY_GML_IDENTIFIER)
    {
        xml.push_str("<gml:identifier>");
        escape_xml(&mut xml, identifier);
        xml.push_str("</gml:identifier>");
    }
    let uses_gml_intrinsics = schema_uses_gml_intrinsics(schema);
    // GeoServer's generated GML 3 feature binding emits the inherited name before
    // application properties. Keep the source schema/order intact for JSON and
    // writes; explicit application schemas retain their declared sequence.
    // The GML base type puts `boundedBy` after the inherited properties and before the
    // application's own. A null `boundedBy` column is filled in, a set one is kept.
    let declared_bounds = schema.attributes.iter().any(|one| one.name == "boundedBy")
        && !matches!(feature.values.get("boundedBy"), None | Some(Value::Null));
    let mut bounds = (plan.feature_bounding && !declared_bounds)
        .then(|| feature_bounds(schema, feature))
        .flatten();
    for attribute in ordered_gml_attributes(plan, schema) {
        let inherited = generated_gml_name(plan, attribute)
            || (uses_gml_intrinsics && gml_intrinsic_property(&attribute.name));
        if let Some(own) = bounds.take_if(|_| !inherited || attribute.name == "boundedBy") {
            write_gml_bounded_by(&mut xml, plan, schema, own);
            if attribute.name == "boundedBy" {
                continue;
            }
        }
        if attribute.nullable
            && matches!(
                feature.values.get(&attribute.name),
                None | Some(Value::Null)
            )
        {
            // Generated GeoServer simple-feature schemas omit optional null values.
            // Explicit application schemas retain their nillable WFS2 contract.
            if explicit_gml_nulls(plan) {
                write_nillable_gml_attribute(&mut xml, prefix, uses_gml_intrinsics, attribute);
            }
            continue;
        }
        let attribute_prefix = if inherited
            || (plan.version == V100 && gml_100_global_property_reference(attribute).is_some())
        {
            "gml"
        } else {
            prefix
        };
        xml.push('<');
        escape_xml(&mut xml, attribute_prefix);
        xml.push(':');
        escape_xml(&mut xml, &attribute.name);
        xml.push('>');
        encode_gml_attribute_value(&mut xml, plan, schema, feature, attribute)?;
        xml.push_str("</");
        escape_xml(&mut xml, attribute_prefix);
        xml.push(':');
        escape_xml(&mut xml, &attribute.name);
        xml.push('>');
    }
    xml.push_str("</");
    escape_xml(&mut xml, prefix);
    xml.push(':');
    escape_xml(&mut xml, local);
    if bare_feature {
        xml.push('>');
    } else if plan.version == V100 {
        xml.push_str("></gml:featureMember>");
    } else if plan.version == V110 {
        xml.push('>');
    } else {
        xml.push_str("></wfs:member>");
    }
    Ok(xml)
}

/// The bounds of every geometry a feature publishes, in the output CRS's XY order.
fn feature_bounds(schema: &FeatureType, feature: &Feature) -> Option<Envelope> {
    schema
        .attributes
        .iter()
        .filter_map(|attribute| match feature.values.get(&attribute.name) {
            Some(Value::Geometry(geometry)) => geometry.envelope(),
            _ => None,
        })
        .reduce(|all, one| {
            all.expand(one.min_x, one.min_y)
                .expand(one.max_x, one.max_y)
        })
}

fn write_gml_bounded_by(
    xml: &mut String,
    plan: &GetFeaturePlan,
    schema: &FeatureType,
    bounds: Envelope,
) {
    let profile = effective_gml_crs(plan, schema.crs);
    let axis = profile
        .as_ref()
        .map_or(tastegeo_crs::AxisOrder::EastNorth, |profile| {
            profile.axis_order
        });
    xml.push_str("<gml:boundedBy>");
    if plan.version == V100 {
        gml2_box(xml, bounds, plan.output_crs.or(schema.crs), axis);
    } else {
        xml.push_str("<gml:Envelope");
        if let Some(profile) = &profile {
            xml.push_str(" srsName=\"");
            escape_xml(xml, &profile.srs_name);
            xml.push('"');
        }
        xml.push_str(" srsDimension=\"2\">");
        for (name, x, y) in [
            ("lowerCorner", bounds.min_x, bounds.min_y),
            ("upperCorner", bounds.max_x, bounds.max_y),
        ] {
            let (first, second) = axis.encode(tastegeo_geometry::Coordinate::xy(x, y));
            write!(
                xml,
                "<gml:{name}>{} {}</gml:{name}>",
                gml_ordinate(first),
                gml_ordinate(second)
            )
            .expect("writing to String cannot fail");
        }
        xml.push_str("</gml:Envelope>");
    }
    xml.push_str("</gml:boundedBy>");
}

fn explicit_gml_nulls(plan: &GetFeaturePlan) -> bool {
    is_wfs20(plan.version)
        && plan.schema_encoding == SchemaEncodingProfile::ExplicitApplicationSchema
}

fn generated_gml_name(
    plan: &GetFeaturePlan,
    attribute: &tastegeo_datastore_api::AttributeDescriptor,
) -> bool {
    inherited_generated_name(plan.version, plan.schema_encoding, attribute)
}

fn ordered_gml_attributes<'a>(
    plan: &'a GetFeaturePlan,
    schema: &'a FeatureType,
) -> impl Iterator<Item = &'a tastegeo_datastore_api::AttributeDescriptor> {
    schema
        .attributes
        .iter()
        .filter(move |attribute| generated_gml_name(plan, attribute))
        .chain(
            schema
                .attributes
                .iter()
                .filter(move |attribute| !generated_gml_name(plan, attribute)),
        )
}

fn inherited_generated_name(
    version: Version,
    profile: SchemaEncodingProfile,
    attribute: &tastegeo_datastore_api::AttributeDescriptor,
) -> bool {
    version != V100
        && profile == SchemaEncodingProfile::GeoServerSimpleFeatures
        && attribute.name == "name"
        && attribute.data_type == DataType::String
}

fn feature_has_nillable_null(schema: &FeatureType, feature: &Feature) -> bool {
    schema.attributes.iter().any(|attribute| {
        attribute.nullable
            && matches!(
                feature.values.get(&attribute.name),
                None | Some(Value::Null)
            )
    })
}

fn write_nillable_gml_attribute(
    xml: &mut String,
    feature_prefix: &str,
    uses_gml_intrinsics: bool,
    attribute: &tastegeo_datastore_api::AttributeDescriptor,
) {
    let prefix = if uses_gml_intrinsics && gml_intrinsic_property(&attribute.name) {
        "gml"
    } else {
        feature_prefix
    };
    xml.push('<');
    escape_xml(xml, prefix);
    xml.push(':');
    escape_xml(xml, &attribute.name);
    xml.push_str(" xsi:nil=\"true\"/>");
}

fn encode_gml_attribute_value(
    xml: &mut String,
    plan: &GetFeaturePlan,
    schema: &FeatureType,
    feature: &Feature,
    attribute: &tastegeo_datastore_api::AttributeDescriptor,
) -> Result<(), WfsError> {
    match feature.values.get(&attribute.name).unwrap_or(&Value::Null) {
        Value::Null if plan.version == V100 && attribute.name == "boundedBy" => {
            xml.push_str("<gml:null>unknown</gml:null>");
        }
        Value::Null => {}
        Value::Geometry(geometry) if plan.version == V100 && attribute.name == "boundedBy" => {
            let profile = effective_gml_crs(plan, schema.crs);
            let axis = profile
                .as_ref()
                .map_or(tastegeo_crs::AxisOrder::EastNorth, |profile| {
                    profile.axis_order
                });
            gml2_bounded_by(xml, geometry, plan.output_crs.or(schema.crs), axis);
        }
        Value::Geometry(geometry) => {
            let geometry_id = format!("{}.{}", feature.id, attribute.name);
            encode_gml_geometry(
                xml,
                plan,
                schema,
                geometry,
                is_wfs20(plan.version).then_some(geometry_id.as_str()),
            )?;
        }
        Value::Date(value) => write_xml_date(xml, value),
        Value::DateTime(value) => escape_xml(
            xml,
            normalize_transaction_datetime(value)
                .as_deref()
                .unwrap_or(value),
        ),
        Value::String(value) => write_xml_string(xml, value, plan.schema_encoding)?,
        value => escape_xml(xml, json_value(value)?.to_string().trim_matches('"')),
    }
    Ok(())
}

fn feature_prefix(plan: &GetFeaturePlan) -> &str {
    plan.type_name
        .split_once(':')
        .map_or("feature", |(prefix, _)| prefix)
}

fn write_xml_date(output: &mut String, value: &str) {
    escape_xml(output, value);
    if value.len() == 10 && tastegeo_datastore_api::is_valid_date_literal(value) {
        output.push('Z');
    }
}

fn write_xml_string(
    output: &mut String,
    value: &str,
    profile: SchemaEncodingProfile,
) -> Result<(), WfsError> {
    if value.chars().any(|character| !matches!(character,
        '\u{9}' | '\u{a}' | '\u{d}' | '\u{20}'..='\u{d7ff}' | '\u{e000}'..='\u{fffd}' | '\u{10000}'..='\u{10ffff}')) {
        return Err(WfsError::InvalidQuery);
    }
    for (index, part) in value.split('\r').enumerate() {
        if index > 0 {
            output.push_str("&#13;");
        }
        // The pinned GeoTools simple-feature XML writer omits UTF-16 surrogate pairs.
        // Keep the source value and explicit application schemas lossless; only the
        // compatibility representation follows that observed wire contract.
        for fragment in part.split(|character: char| {
            profile == SchemaEncodingProfile::GeoServerSimpleFeatures && character > '\u{ffff}'
        }) {
            escape_xml(output, fragment);
        }
    }
    Ok(())
}

fn gml_srs_name(crs: Option<tastegeo_crs::CrsId>, version: Version) -> Option<String> {
    crs.map(|crs| match crs {
        tastegeo_crs::CrsId::Epsg(code) if version == V100 => {
            format!("http://www.opengis.net/gml/srs/epsg.xml#{code}")
        }
        tastegeo_crs::CrsId::Epsg(code) if version == V110 => {
            format!("urn:x-ogc:def:crs:EPSG:{code}")
        }
        tastegeo_crs::CrsId::Epsg(code) => format!("urn:ogc:def:crs:EPSG::{code}"),
        tastegeo_crs::CrsId::Crs84 if version == V100 => {
            "http://www.opengis.net/gml/srs/epsg.xml#4326".to_owned()
        }
        tastegeo_crs::CrsId::Crs84 if version == V110 => {
            "urn:x-ogc:def:crs:OGC:1.3:CRS84".to_owned()
        }
        tastegeo_crs::CrsId::Crs84 => "urn:ogc:def:crs:OGC:1.3:CRS84".to_owned(),
        tastegeo_crs::CrsId::UserDefinedTm(_) => crs.canonical(),
    })
}

fn gml_crs_profile(
    crs: tastegeo_crs::CrsId,
    version: Version,
    requested: Option<&str>,
) -> GmlOutputCrs {
    if let tastegeo_crs::CrsId::UserDefinedTm(_) = crs {
        return GmlOutputCrs {
            srs_name: crs.canonical(),
            axis_order: tastegeo_crs::AxisOrder::EastNorth,
        };
    }
    let short = requested.is_some_and(|name| {
        name.trim()
            .get(..5)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("EPSG:"))
    });
    let xy = short || crs == tastegeo_crs::CrsId::Crs84;
    let axis_order = if xy {
        tastegeo_crs::AxisOrder::EastNorth
    } else if requested.is_some() {
        crs.authority_axis_order()
    } else {
        tastegeo_crs::axis_order(
            tastegeo_crs::OgcProtocol::Wfs,
            tastegeo_crs::ProtocolVersion(version.major, version.minor, version.patch),
            crs,
        )
    };
    let legacy_ogc_url = requested.is_some_and(|name| {
        name.trim()
            .eq_ignore_ascii_case("http://www.opengis.net/def/crs/OGC/1.3/CRS84")
            || name
                .trim()
                .eq_ignore_ascii_case("http://www.opengis.net/gml/srs/ogc.xml#84")
    });
    let srs_name = if version == V100 && legacy_ogc_url {
        "http://www.opengis.net/gml/srs/ogc.xml#84".to_owned()
    } else if requested.is_some() && xy {
        let code = match crs {
            tastegeo_crs::CrsId::Epsg(code) => code,
            tastegeo_crs::CrsId::Crs84 => 4326,
            tastegeo_crs::CrsId::UserDefinedTm(_) => {
                return GmlOutputCrs {
                    srs_name: crs.canonical(),
                    axis_order: tastegeo_crs::AxisOrder::EastNorth,
                };
            }
        };
        format!("http://www.opengis.net/gml/srs/epsg.xml#{code}")
    } else {
        gml_srs_name(Some(crs), version).expect("a supplied CRS always has a GML name")
    };
    GmlOutputCrs {
        srs_name,
        axis_order,
    }
}

fn effective_gml_crs(
    plan: &GetFeaturePlan,
    schema_crs: Option<tastegeo_crs::CrsId>,
) -> Option<GmlOutputCrs> {
    plan.gml_crs.clone().or_else(|| {
        plan.output_crs
            .or(schema_crs)
            .map(|crs| gml_crs_profile(crs, plan.version, None))
    })
}

fn encode_gml_geometry(
    output: &mut String,
    plan: &GetFeaturePlan,
    schema: &FeatureType,
    geometry: &tastegeo_geometry::Geometry,
    id: Option<&str>,
) -> Result<(), WfsError> {
    let profile = effective_gml_crs(plan, schema.crs);
    let axis = profile
        .as_ref()
        .map_or(tastegeo_crs::AxisOrder::EastNorth, |profile| {
            profile.axis_order
        });
    gml_geometry(
        output,
        geometry,
        profile.as_ref().map(|profile| profile.srs_name.as_str()),
        id,
        plan.version,
        axis,
        plan.schema_encoding,
    )
}

fn gml2_bounded_by(
    output: &mut String,
    geometry: &tastegeo_geometry::Geometry,
    crs: Option<tastegeo_crs::CrsId>,
    axis: tastegeo_crs::AxisOrder,
) {
    let Some(envelope) = geometry.envelope() else {
        output.push_str("<gml:null>unknown</gml:null>");
        return;
    };
    gml2_box(output, envelope, crs, axis);
}

fn gml2_box(
    output: &mut String,
    envelope: Envelope,
    crs: Option<tastegeo_crs::CrsId>,
    axis: tastegeo_crs::AxisOrder,
) {
    output.push_str("<gml:Box");
    if let Some(srs_name) = gml_srs_name(crs, V100) {
        output.push_str(" srsName=\"");
        escape_xml(output, &srs_name);
        output.push('"');
    }
    output.push_str("><gml:coordinates decimal=\".\" cs=\",\" ts=\" \"");
    output.push('>');
    let (min_x, min_y) = axis.encode(tastegeo_geometry::Coordinate::xy(
        envelope.min_x,
        envelope.min_y,
    ));
    let (max_x, max_y) = axis.encode(tastegeo_geometry::Coordinate::xy(
        envelope.max_x,
        envelope.max_y,
    ));
    output.push_str(&gml_ordinate(min_x));
    output.push(',');
    output.push_str(&gml_ordinate(min_y));
    output.push(' ');
    output.push_str(&gml_ordinate(max_x));
    output.push(',');
    output.push_str(&gml_ordinate(max_y));
    output.push_str("</gml:coordinates></gml:Box>");
}

fn geometry_dimension(geometry: &tastegeo_geometry::Geometry) -> usize {
    let has_z = match geometry {
        tastegeo_geometry::Geometry::Point(point) => point.is_some_and(|point| point.z.is_some()),
        tastegeo_geometry::Geometry::LineString(points) => {
            points.iter().any(|point| point.z.is_some())
        }
        tastegeo_geometry::Geometry::Polygon(rings) => {
            rings.iter().flatten().any(|point| point.z.is_some())
        }
        tastegeo_geometry::Geometry::MultiPoint(points) => {
            points.iter().flatten().any(|point| point.z.is_some())
        }
        tastegeo_geometry::Geometry::MultiLineString(lines) => {
            lines.iter().flatten().any(|point| point.z.is_some())
        }
        tastegeo_geometry::Geometry::MultiPolygon(polygons) => polygons
            .iter()
            .flatten()
            .flatten()
            .any(|point| point.z.is_some()),
        tastegeo_geometry::Geometry::GeometryCollection(geometries) => geometries
            .iter()
            .any(|geometry| geometry_dimension(geometry) == 3),
    };
    if has_z { 3 } else { 2 }
}

#[allow(
    clippy::too_many_lines,
    reason = "all geometry variants share one audited GML identifier and CRS policy"
)]
fn gml_geometry(
    output: &mut String,
    geometry: &tastegeo_geometry::Geometry,
    srs_name: Option<&str>,
    geometry_id: Option<&str>,
    version: Version,
    axis: tastegeo_crs::AxisOrder,
    schema_encoding: SchemaEncodingProfile,
) -> Result<(), WfsError> {
    let dimension = geometry_dimension(geometry);
    let root_dimension = (version != V100).then_some(dimension);
    match geometry {
        tastegeo_geometry::Geometry::Point(Some(point)) => {
            open_gml_geometry(output, "Point", srs_name, root_dimension, geometry_id);
            if version == V100 {
                output.push_str("<gml:coordinates decimal=\".\" cs=\",\" ts=\" \">");
                gml2_position(output, point, axis);
                output.push_str("</gml:coordinates></gml:Point>");
            } else {
                output.push_str("<gml:pos>");
                position(output, point, axis);
                output.push_str("</gml:pos></gml:Point>");
            }
        }
        tastegeo_geometry::Geometry::Point(None) => {
            output.push_str("<gml:Point");
            if let Some(srs_name) = srs_name {
                output.push_str(" srsName=\"");
                escape_xml(output, srs_name);
                output.push('"');
                if version != V100 {
                    write!(output, " srsDimension=\"{dimension}\"")
                        .expect("writing to String cannot fail");
                }
            }
            if let Some(geometry_id) = geometry_id {
                output.push_str(" gml:id=\"");
                escape_xml(output, geometry_id);
                output.push('"');
            }
            output.push_str("/>");
        }
        tastegeo_geometry::Geometry::LineString(points) => {
            open_gml_geometry(output, "LineString", srs_name, root_dimension, geometry_id);
            if version == V100 {
                output.push_str("<gml:coordinates decimal=\".\" cs=\",\" ts=\" \">");
                gml2_positions(output, points, axis);
                output.push_str("</gml:coordinates></gml:LineString>");
            } else {
                output.push_str("<gml:posList>");
                positions(output, points, axis);
                output.push_str("</gml:posList></gml:LineString>");
            }
        }
        tastegeo_geometry::Geometry::Polygon(rings) => {
            gml_polygon(
                output,
                rings,
                srs_name,
                root_dimension,
                geometry_id,
                version,
                axis,
            );
        }
        tastegeo_geometry::Geometry::MultiPoint(points) => {
            open_gml_geometry(output, "MultiPoint", srs_name, root_dimension, geometry_id);
            for (index, point) in points.iter().enumerate() {
                output.push_str("<gml:pointMember>");
                let member_id = geometry_id.map(|id| format!("{id}.{}", index + 1));
                gml_geometry(
                    output,
                    &tastegeo_geometry::Geometry::Point(*point),
                    None,
                    member_id.as_deref(),
                    version,
                    axis,
                    schema_encoding,
                )?;
                output.push_str("</gml:pointMember>");
            }
            output.push_str("</gml:MultiPoint>");
        }
        tastegeo_geometry::Geometry::MultiLineString(lines) => {
            open_gml_geometry(
                output,
                if is_wfs20(version) {
                    "MultiCurve"
                } else {
                    "MultiLineString"
                },
                srs_name,
                root_dimension,
                geometry_id,
            );
            for (index, line) in lines.iter().enumerate() {
                if is_wfs20(version) {
                    output.push_str("<gml:curveMember>");
                } else {
                    output.push_str("<gml:lineStringMember>");
                }
                let member_id = geometry_id.map(|id| format!("{id}.{}", index + 1));
                gml_geometry(
                    output,
                    &tastegeo_geometry::Geometry::LineString(line.clone()),
                    None,
                    member_id.as_deref(),
                    version,
                    axis,
                    schema_encoding,
                )?;
                if is_wfs20(version) {
                    output.push_str("</gml:curveMember>");
                } else {
                    output.push_str("</gml:lineStringMember>");
                }
            }
            if is_wfs20(version) {
                output.push_str("</gml:MultiCurve>");
            } else {
                output.push_str("</gml:MultiLineString>");
            }
        }
        tastegeo_geometry::Geometry::MultiPolygon(polygons) => {
            let multi_surface = is_wfs20(version)
                || (version == V110
                    && schema_encoding == SchemaEncodingProfile::GeoServerSimpleFeatures);
            open_gml_geometry(
                output,
                if multi_surface {
                    "MultiSurface"
                } else {
                    "MultiPolygon"
                },
                srs_name,
                root_dimension,
                geometry_id,
            );
            for (index, polygon) in polygons.iter().enumerate() {
                if multi_surface {
                    output.push_str("<gml:surfaceMember>");
                } else {
                    output.push_str("<gml:polygonMember>");
                }
                let member_id = geometry_id.map(|id| format!("{id}.{}", index + 1));
                gml_polygon(
                    output,
                    polygon,
                    None,
                    None,
                    member_id.as_deref(),
                    version,
                    axis,
                );
                if multi_surface {
                    output.push_str("</gml:surfaceMember>");
                } else {
                    output.push_str("</gml:polygonMember>");
                }
            }
            if multi_surface {
                output.push_str("</gml:MultiSurface>");
            } else {
                output.push_str("</gml:MultiPolygon>");
            }
        }
        tastegeo_geometry::Geometry::GeometryCollection(geometries) => {
            open_gml_geometry(
                output,
                "MultiGeometry",
                srs_name,
                root_dimension,
                geometry_id,
            );
            for (index, member) in geometries.iter().enumerate() {
                output.push_str("<gml:geometryMember>");
                let member_id = geometry_id.map(|id| format!("{id}.{}", index + 1));
                gml_geometry(
                    output,
                    member,
                    None,
                    member_id.as_deref(),
                    version,
                    axis,
                    schema_encoding,
                )?;
                output.push_str("</gml:geometryMember>");
            }
            output.push_str("</gml:MultiGeometry>");
        }
    }
    Ok(())
}

fn open_gml_geometry(
    output: &mut String,
    name: &str,
    srs_name: Option<&str>,
    dimension: Option<usize>,
    geometry_id: Option<&str>,
) {
    output.push_str("<gml:");
    output.push_str(name);
    if let Some(srs_name) = srs_name {
        output.push_str(" srsName=\"");
        escape_xml(output, srs_name);
        output.push('"');
    }
    if let Some(dimension) = dimension {
        write!(output, " srsDimension=\"{dimension}\"").expect("writing to String cannot fail");
    }
    if let Some(geometry_id) = geometry_id {
        output.push_str(" gml:id=\"");
        escape_xml(output, geometry_id);
        output.push('"');
    }
    output.push('>');
}

fn gml_polygon(
    output: &mut String,
    rings: &[tastegeo_geometry::LineString],
    srs_name: Option<&str>,
    dimension: Option<usize>,
    geometry_id: Option<&str>,
    version: Version,
    axis: tastegeo_crs::AxisOrder,
) {
    open_gml_geometry(output, "Polygon", srs_name, dimension, geometry_id);
    for (index, ring) in rings.iter().enumerate() {
        let (open, close) = if version == V100 && index == 0 {
            ("<gml:outerBoundaryIs>", "</gml:outerBoundaryIs>")
        } else if version == V100 {
            ("<gml:innerBoundaryIs>", "</gml:innerBoundaryIs>")
        } else if index == 0 {
            ("<gml:exterior>", "</gml:exterior>")
        } else {
            ("<gml:interior>", "</gml:interior>")
        };
        output.push_str(open);
        if version == V100 {
            output.push_str("<gml:LinearRing><gml:coordinates decimal=\".\" cs=\",\" ts=\" \">");
            gml2_positions(output, ring, axis);
            output.push_str("</gml:coordinates></gml:LinearRing>");
        } else {
            output.push_str("<gml:LinearRing><gml:posList>");
            positions(output, ring, axis);
            output.push_str("</gml:posList></gml:LinearRing>");
        }
        output.push_str(close);
    }
    output.push_str("</gml:Polygon>");
}

fn gml2_positions(
    output: &mut String,
    points: &[tastegeo_geometry::Coordinate],
    axis: tastegeo_crs::AxisOrder,
) {
    for (index, point) in points.iter().enumerate() {
        if index > 0 {
            output.push(' ');
        }
        gml2_position(output, point, axis);
    }
}

fn gml2_position(
    output: &mut String,
    point: &tastegeo_geometry::Coordinate,
    axis: tastegeo_crs::AxisOrder,
) {
    let (x, y) = axis.encode(*point);
    output.push_str(&gml_ordinate(x));
    output.push(',');
    output.push_str(&gml_ordinate(y));
    if let Some(z) = point.z {
        output.push(',');
        output.push_str(&gml_ordinate(z));
    }
}

fn positions(
    output: &mut String,
    points: &[tastegeo_geometry::Coordinate],
    axis: tastegeo_crs::AxisOrder,
) {
    for (index, point) in points.iter().enumerate() {
        if index > 0 {
            output.push(' ');
        }
        position(output, point, axis);
    }
}

fn position(
    output: &mut String,
    point: &tastegeo_geometry::Coordinate,
    axis: tastegeo_crs::AxisOrder,
) {
    let (x, y) = axis.encode(*point);
    output.push_str(&gml_ordinate(x));
    output.push(' ');
    output.push_str(&gml_ordinate(y));
    if let Some(z) = point.z {
        output.push(' ');
        output.push_str(&gml_ordinate(z));
    }
}

fn gml_ordinate(value: f64) -> String {
    let mut encoded = format!("{value:.8}");
    if encoded.contains('.') {
        while encoded.ends_with('0') {
            encoded.pop();
        }
        if encoded.ends_with('.') {
            encoded.pop();
        }
    }
    if encoded == "-0" {
        String::from("0")
    } else {
        encoded
    }
}

fn write_wfs_service_provider(
    xml: &mut String,
    provider: Option<&ServiceProvider>,
    fallback_name: &str,
) {
    let Some(provider) = provider else {
        xml.push_str("<ows:ServiceProvider><ows:ProviderName>");
        escape_xml(xml, fallback_name);
        xml.push_str("</ows:ProviderName><ows:ServiceContact/></ows:ServiceProvider>");
        return;
    };
    xml.push_str("<ows:ServiceProvider><ows:ProviderName>");
    escape_xml(xml, &provider.name);
    xml.push_str("</ows:ProviderName><ows:ServiceContact><ows:IndividualName>");
    escape_xml(xml, &provider.individual_name);
    xml.push_str("</ows:IndividualName><ows:PositionName>");
    escape_xml(xml, &provider.position_name);
    xml.push_str("</ows:PositionName><ows:ContactInfo><ows:Phone><ows:Voice>");
    escape_xml(xml, &provider.voice);
    xml.push_str("</ows:Voice><ows:Facsimile>");
    escape_xml(xml, &provider.facsimile);
    xml.push_str("</ows:Facsimile></ows:Phone><ows:Address><ows:DeliveryPoint>");
    escape_xml(xml, &provider.delivery_point);
    xml.push_str("</ows:DeliveryPoint><ows:City>");
    escape_xml(xml, &provider.city);
    xml.push_str("</ows:City><ows:AdministrativeArea>");
    escape_xml(xml, &provider.administrative_area);
    xml.push_str("</ows:AdministrativeArea><ows:PostalCode>");
    escape_xml(xml, &provider.postal_code);
    xml.push_str("</ows:PostalCode><ows:Country>");
    escape_xml(xml, &provider.country);
    xml.push_str("</ows:Country><ows:ElectronicMailAddress>");
    escape_xml(xml, &provider.email);
    xml.push_str("</ows:ElectronicMailAddress></ows:Address></ows:ContactInfo></ows:ServiceContact></ows:ServiceProvider>");
}

fn write_wfs_operations(
    xml: &mut String,
    version: Version,
    online_resource: &str,
    profile: WfsOperationProfile,
    count_default: Option<u64>,
) {
    xml.push_str("<ows:OperationsMetadata>");
    let mut operations = vec!["GetCapabilities", "DescribeFeatureType", "GetFeature"];
    if is_wfs20(version) {
        operations.push("GetPropertyValue");
        operations.push("ListStoredQueries");
        operations.push("DescribeStoredQueries");
        if profile.manage_stored_queries {
            operations.push("CreateStoredQuery");
            operations.push("DropStoredQuery");
        }
    }
    if profile.transactional {
        operations.push("Transaction");
    }
    if profile.locking {
        operations.push("GetFeatureWithLock");
        operations.push("LockFeature");
    }
    for operation in operations {
        xml.push_str("<ows:Operation name=\"");
        xml.push_str(operation);
        xml.push_str("\"><ows:DCP><ows:HTTP>");
        if operation != "Transaction" || version == V110 {
            xml.push_str("<ows:Get xlink:href=\"");
            escape_xml(xml, online_resource);
            xml.push_str("\"/>");
        }
        xml.push_str("<ows:Post xlink:href=\"");
        escape_xml(xml, online_resource);
        xml.push_str("\"/></ows:HTTP></ows:DCP>");
        if is_wfs20(version) {
            write_wfs_operation_parameters(xml, operation, profile.corrigendum_202);
            if operation == "GetFeature"
                && let Some(count_default) = count_default
            {
                write!(
                    xml,
                    "<ows:Constraint name=\"CountDefault\"><ows:NoValues/><ows:DefaultValue>{count_default}</ows:DefaultValue></ows:Constraint>"
                )
                .expect("writing to a String cannot fail");
            }
        }
        xml.push_str("</ows:Operation>");
    }
    if is_wfs20(version) {
        write_wfs_global_constraints(xml, profile);
    }
    xml.push_str("</ows:OperationsMetadata>");
}

fn write_wfs_global_constraints(xml: &mut String, profile: WfsOperationProfile) {
    for (name, value) in [
        ("ImplementsBasicWFS", "TRUE"),
        (
            "ImplementsTransactionalWFS",
            if profile.transactional {
                "TRUE"
            } else {
                "FALSE"
            },
        ),
        (
            "ImplementsLockingWFS",
            if profile.locking { "TRUE" } else { "FALSE" },
        ),
        ("KVPEncoding", "TRUE"),
        ("XMLEncoding", "TRUE"),
        ("SOAPEncoding", "FALSE"),
        ("ImplementsInheritance", "FALSE"),
        ("ImplementsRemoteResolve", "FALSE"),
        ("ImplementsResultPaging", "TRUE"),
        (
            "ImplementsStandardJoins",
            if profile.joins.standard {
                "TRUE"
            } else {
                "FALSE"
            },
        ),
        (
            "ImplementsSpatialJoins",
            if profile.joins.spatial {
                "TRUE"
            } else {
                "FALSE"
            },
        ),
        (
            "ImplementsTemporalJoins",
            if profile.joins.temporal {
                "TRUE"
            } else {
                "FALSE"
            },
        ),
        (
            "ImplementsFeatureVersioning",
            if profile.feature_versioning {
                "TRUE"
            } else {
                "FALSE"
            },
        ),
        (
            "ManageStoredQueries",
            if profile.manage_stored_queries {
                "TRUE"
            } else {
                "FALSE"
            },
        ),
        ("PagingIsTransactionSafe", "FALSE"),
    ] {
        xml.push_str("<ows:Constraint name=\"");
        xml.push_str(name);
        xml.push_str("\"><ows:NoValues/><ows:DefaultValue>");
        xml.push_str(value);
        xml.push_str("</ows:DefaultValue></ows:Constraint>");
    }
    xml.push_str("<ows:Constraint name=\"QueryExpressions\"><ows:AllowedValues><ows:Value>wfs:Query</ows:Value><ows:Value>wfs:StoredQuery</ows:Value></ows:AllowedValues></ows:Constraint>");
}

fn write_wfs_operation_parameters(xml: &mut String, operation: &str, corrigendum_202: bool) {
    match operation {
        "GetCapabilities" => {
            xml.push_str("<ows:Parameter name=\"AcceptVersions\"><ows:AllowedValues><ows:Value>1.0.0</ows:Value><ows:Value>1.1.0</ows:Value><ows:Value>2.0.0</ows:Value>");
            if corrigendum_202 {
                xml.push_str("<ows:Value>2.0.2</ows:Value>");
            }
            xml.push_str("</ows:AllowedValues></ows:Parameter><ows:Parameter name=\"AcceptFormats\"><ows:AllowedValues><ows:Value>text/xml</ows:Value></ows:AllowedValues></ows:Parameter><ows:Parameter name=\"Sections\"><ows:AllowedValues><ows:Value>ServiceIdentification</ows:Value><ows:Value>ServiceProvider</ows:Value><ows:Value>OperationsMetadata</ows:Value><ows:Value>FeatureTypeList</ows:Value><ows:Value>Filter_Capabilities</ows:Value></ows:AllowedValues></ows:Parameter>");
        }
        "DescribeFeatureType" => xml.push_str("<ows:Parameter name=\"outputFormat\"><ows:AllowedValues><ows:Value>application/gml+xml; version=3.2</ows:Value></ows:AllowedValues></ows:Parameter>"),
        "ListStoredQueries" | "DropStoredQuery" => {}
        "DescribeStoredQueries" => xml.push_str("<ows:Parameter name=\"storedQueryId\"><ows:AnyValue/></ows:Parameter>"),
        "GetFeature" => xml.push_str("<ows:Parameter name=\"resultType\"><ows:AllowedValues><ows:Value>results</ows:Value><ows:Value>hits</ows:Value></ows:AllowedValues></ows:Parameter><ows:Parameter name=\"outputFormat\"><ows:AllowedValues><ows:Value>application/gml+xml</ows:Value><ows:Value>application/gml+xml; version=3.2</ows:Value><ows:Value>application/json</ows:Value><ows:Value>csv</ows:Value><ows:Value>gml2</ows:Value><ows:Value>gml3</ows:Value><ows:Value>json</ows:Value><ows:Value>text/csv</ows:Value><ows:Value>text/xml</ows:Value><ows:Value>application/vnd.google-earth.kml+xml</ows:Value><ows:Value>SHAPE-ZIP</ows:Value><ows:Value>application/geopackage+sqlite3</ows:Value><ows:Value>excel2007</ows:Value><ows:Value>dxf</ows:Value><ows:Value>application/flatgeobuf</ows:Value><ows:Value>geoparquet</ows:Value></ows:AllowedValues></ows:Parameter><ows:Parameter name=\"resolve\"><ows:AllowedValues><ows:Value>none</ows:Value><ows:Value>local</ows:Value></ows:AllowedValues></ows:Parameter><ows:Constraint name=\"PagingIsTransactionSafe\"><ows:NoValues/><ows:DefaultValue>FALSE</ows:DefaultValue></ows:Constraint>"),
        "GetPropertyValue" => xml.push_str("<ows:Parameter name=\"resolve\"><ows:AllowedValues><ows:Value>none</ows:Value><ows:Value>local</ows:Value></ows:AllowedValues></ows:Parameter><ows:Parameter name=\"outputFormat\"><ows:AllowedValues><ows:Value>application/gml+xml; version=3.2</ows:Value></ows:AllowedValues></ows:Parameter>"),
        "Transaction" => xml.push_str("<ows:Parameter name=\"inputFormat\"><ows:AllowedValues><ows:Value>application/gml+xml; version=3.2</ows:Value></ows:AllowedValues></ows:Parameter><ows:Parameter name=\"releaseAction\"><ows:AllowedValues><ows:Value>ALL</ows:Value><ows:Value>SOME</ows:Value></ows:AllowedValues></ows:Parameter>"),
        "GetFeatureWithLock" => xml.push_str("<ows:Parameter name=\"outputFormat\"><ows:AllowedValues><ows:Value>application/gml+xml; version=3.2</ows:Value></ows:AllowedValues></ows:Parameter><ows:Parameter name=\"lockAction\"><ows:AllowedValues><ows:Value>ALL</ows:Value><ows:Value>SOME</ows:Value></ows:AllowedValues></ows:Parameter><ows:Parameter name=\"resolve\"><ows:AllowedValues><ows:Value>none</ows:Value><ows:Value>local</ows:Value></ows:AllowedValues></ows:Parameter><ows:Parameter name=\"count\"><ows:AnyValue/></ows:Parameter><ows:Parameter name=\"startIndex\"><ows:AnyValue/></ows:Parameter>"),
        "LockFeature" => xml.push_str("<ows:Parameter name=\"lockAction\"><ows:AllowedValues><ows:Value>ALL</ows:Value><ows:Value>SOME</ows:Value></ows:AllowedValues></ows:Parameter>"),
        "CreateStoredQuery" => xml.push_str("<ows:Parameter name=\"language\"><ows:AllowedValues><ows:Value>urn:ogc:def:queryLanguage:OGC-WFS::WFSQueryExpression</ows:Value></ows:AllowedValues></ows:Parameter>"),
        _ => unreachable!("bounded WFS operation list"),
    }
}

/// Serializes bounded WFS capabilities for the negotiated 1.0/1.1/2.0 profile.
///
/// # Errors
///
/// Returns a stable WFS error for invalid requests, catalogs, versions, or output limits.
pub fn get_capabilities(
    context: &RequestContext,
    catalog: &WfsCatalog,
    online_resource: &str,
    max_output_bytes: usize,
) -> Result<Vec<u8>, WfsError> {
    get_capabilities_with_profile(
        context,
        catalog,
        online_resource,
        max_output_bytes,
        WfsOperationProfile::default(),
    )
}

/// Serializes bounded WFS capabilities with runtime-verified optional operations.
///
/// # Errors
///
/// Returns a stable WFS error for invalid requests, catalogs, versions, or output limits.
pub fn get_capabilities_with_profile(
    context: &RequestContext,
    catalog: &WfsCatalog,
    online_resource: &str,
    max_output_bytes: usize,
    profile: WfsOperationProfile,
) -> Result<Vec<u8>, WfsError> {
    get_capabilities_with_profile_and_count(
        context,
        catalog,
        online_resource,
        max_output_bytes,
        profile,
        None,
    )
}

/// Serializes bounded WFS capabilities with runtime operations and the effective feature limit.
///
/// # Errors
///
/// Returns a stable WFS error for invalid requests, catalogs, versions, or output limits.
pub fn get_capabilities_with_profile_and_count(
    context: &RequestContext,
    catalog: &WfsCatalog,
    online_resource: &str,
    max_output_bytes: usize,
    profile: WfsOperationProfile,
    count_default: Option<u64>,
) -> Result<Vec<u8>, WfsError> {
    require_operation(context, "GetCapabilities")?;
    catalog.validate()?;
    let version = negotiate_capabilities_version(context, profile.corrigendum_202)?;
    if version == V100 {
        return get_capabilities_100(catalog, online_resource, max_output_bytes, profile);
    }
    let version_text = version.to_string();
    let root = if is_wfs20(version) {
        format!(
            "<wfs:WFS_Capabilities version=\"{version_text}\" xmlns=\"http://www.opengis.net/wfs/2.0\" xmlns:wfs=\"http://www.opengis.net/wfs/2.0\" xmlns:ows=\"http://www.opengis.net/ows/1.1\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" xmlns:fes=\"http://www.opengis.net/fes/2.0\" xmlns:gml=\"http://www.opengis.net/gml/3.2\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:schemaLocation=\"http://www.opengis.net/wfs/2.0 http://schemas.opengis.net/wfs/2.0/wfs.xsd\">"
        )
    } else {
        format!(
            "<wfs:WFS_Capabilities version=\"{version_text}\" xmlns:wfs=\"http://www.opengis.net/wfs\" xmlns:ows=\"http://www.opengis.net/ows\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" xmlns:ogc=\"http://www.opengis.net/ogc\" xmlns:gml=\"http://www.opengis.net/gml\">"
        )
    };
    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>");
    xml.push_str(&root);
    xml.push_str("<ows:ServiceIdentification><ows:Title>");
    escape_xml(&mut xml, &catalog.title);
    xml.push_str("</ows:Title>");
    if !catalog.abstract_text.is_empty() {
        xml.push_str("<ows:Abstract>");
        escape_xml(&mut xml, &catalog.abstract_text);
        xml.push_str("</ows:Abstract>");
    }
    if !catalog.keywords.is_empty() {
        xml.push_str("<ows:Keywords>");
        for keyword in &catalog.keywords {
            xml.push_str("<ows:Keyword>");
            escape_xml(&mut xml, keyword);
            xml.push_str("</ows:Keyword>");
        }
        xml.push_str("</ows:Keywords>");
    }
    xml.push_str("<ows:ServiceType>WFS</ows:ServiceType><ows:ServiceTypeVersion>");
    escape_xml(&mut xml, &version_text);
    xml.push_str("</ows:ServiceTypeVersion><ows:Fees>NONE</ows:Fees><ows:AccessConstraints>NONE</ows:AccessConstraints></ows:ServiceIdentification>");
    write_wfs_service_provider(&mut xml, catalog.provider.as_ref(), "TasteGeo");
    write_wfs_operations(&mut xml, version, online_resource, profile, count_default);
    xml.push_str("<wfs:FeatureTypeList>");
    if version == V110 {
        legacy_write::feature_operations(&mut xml, version, profile);
    }

    for feature_type in &catalog.feature_types {
        xml.push_str("<wfs:FeatureType>");
        write_published_feature_name(&mut xml, feature_type);
        xml.push_str("<wfs:Title>");
        escape_xml(&mut xml, &feature_type.title);
        xml.push_str("</wfs:Title>");
        if let Some(abstract_text) = &feature_type.abstract_text {
            xml.push_str("<wfs:Abstract>");
            escape_xml(&mut xml, abstract_text);
            xml.push_str("</wfs:Abstract>");
        }
        if !feature_type.keywords.is_empty() {
            xml.push_str("<ows:Keywords>");
            for keyword in &feature_type.keywords {
                xml.push_str("<ows:Keyword>");
                escape_xml(&mut xml, keyword);
                xml.push_str("</ows:Keyword>");
            }
            xml.push_str("</ows:Keywords>");
        }
        if let Some(native_crs) = feature_type.schema.crs {
            write_feature_type_crs(&mut xml, native_crs, version)?;
        }
        if let Some((min_x, min_y, max_x, max_y)) = feature_type.wgs84_bounds {
            write!(xml, "<ows:WGS84BoundingBox><ows:LowerCorner>{min_x} {min_y}</ows:LowerCorner><ows:UpperCorner>{max_x} {max_y}</ows:UpperCorner></ows:WGS84BoundingBox>")
                .expect("writing to a String cannot fail");
        }
        xml.push_str("</wfs:FeatureType>");
    }
    xml.push_str("</wfs:FeatureTypeList>");
    write_wfs_filter_capabilities(&mut xml, version, profile.filters);
    xml.push_str("</wfs:WFS_Capabilities>");
    bounded(xml, max_output_bytes)
}

fn write_feature_type_crs(
    xml: &mut String,
    native_crs: tastegeo_crs::CrsId,
    version: Version,
) -> Result<(), WfsError> {
    let (default_element, other_element) = if is_wfs20(version) {
        ("DefaultCRS", "OtherCRS")
    } else {
        ("DefaultSRS", "OtherSRS")
    };
    let advertised = if is_wfs20(version) {
        gml_srs_name(Some(native_crs), version).ok_or(WfsError::InvalidQuery)?
    } else {
        native_crs.canonical()
    };
    write_wfs_crs_element(xml, default_element, &advertised);

    let alternative = if native_crs == tastegeo_crs::CrsId::Epsg(3857) {
        tastegeo_crs::CrsId::Epsg(4326)
    } else {
        tastegeo_crs::CrsId::Epsg(3857)
    };
    if tastegeo_crs::supports_transform(native_crs, alternative) {
        let advertised = if is_wfs20(version) {
            gml_srs_name(Some(alternative), version).ok_or(WfsError::InvalidQuery)?
        } else {
            alternative.canonical()
        };
        write_wfs_crs_element(xml, other_element, &advertised);
    }
    Ok(())
}

fn write_wfs_crs_element(xml: &mut String, element: &str, advertised: &str) {
    xml.push_str("<wfs:");
    xml.push_str(element);
    xml.push('>');
    escape_xml(xml, advertised);
    xml.push_str("</wfs:");
    xml.push_str(element);
    xml.push('>');
}

fn write_published_feature_name(xml: &mut String, feature_type: &PublishedFeatureType) {
    xml.push_str("<wfs:Name");
    if let Some((prefix, _)) = feature_type.name.split_once(':') {
        xml.push_str(" xmlns:");
        xml.push_str(prefix);
        xml.push_str("=\"");
        escape_xml(xml, &feature_type.namespace_uri);
        xml.push('"');
    }
    xml.push('>');
    escape_xml(xml, &feature_type.name);
    xml.push_str("</wfs:Name>");
}

fn get_capabilities_100(
    catalog: &WfsCatalog,
    online_resource: &str,
    max_output_bytes: usize,
    profile: WfsOperationProfile,
) -> Result<Vec<u8>, WfsError> {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><wfs:WFS_Capabilities version=\"1.0.0\" xmlns:wfs=\"http://www.opengis.net/wfs\" xmlns:ogc=\"http://www.opengis.net/ogc\" xmlns:gml=\"http://www.opengis.net/gml\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:schemaLocation=\"http://www.opengis.net/wfs http://schemas.opengis.net/wfs/1.0.0/WFS-capabilities.xsd\"><wfs:Service><wfs:Name>WFS</wfs:Name><wfs:Title>",
    );
    escape_xml(&mut xml, &catalog.title);
    xml.push_str("</wfs:Title><wfs:Abstract>");
    escape_xml(&mut xml, &catalog.abstract_text);
    xml.push_str("</wfs:Abstract><wfs:OnlineResource>");
    escape_xml(&mut xml, online_resource);
    xml.push_str("</wfs:OnlineResource><wfs:Fees>NONE</wfs:Fees><wfs:AccessConstraints>NONE</wfs:AccessConstraints></wfs:Service><wfs:Capability><wfs:Request>");
    let mut operations = vec!["GetCapabilities", "DescribeFeatureType", "GetFeature"];
    if profile.transactional {
        operations.push("Transaction");
    }
    if profile.locking {
        operations.extend(["LockFeature", "GetFeatureWithLock"]);
    }
    for operation in operations {
        xml.push_str("<wfs:");
        xml.push_str(operation);
        xml.push('>');
        if operation == "DescribeFeatureType" {
            xml.push_str(
                "<wfs:SchemaDescriptionLanguage><wfs:XMLSCHEMA/></wfs:SchemaDescriptionLanguage>",
            );
        } else if matches!(operation, "GetFeature" | "GetFeatureWithLock") {
            xml.push_str("<wfs:ResultFormat><wfs:GML2/></wfs:ResultFormat>");
        }
        xml.push_str("<wfs:DCPType><wfs:HTTP>");
        xml.push_str("<wfs:Get onlineResource=\"");
        escape_xml(
            &mut xml,
            &format!(
                "{online_resource}{}request={operation}",
                if online_resource.contains('?') {
                    "&"
                } else {
                    "?"
                }
            ),
        );
        xml.push_str("\"/>");
        xml.push_str("<wfs:Post onlineResource=\"");
        escape_xml(&mut xml, online_resource);
        xml.push_str("\"/></wfs:HTTP></wfs:DCPType></wfs:");
        xml.push_str(operation);
        xml.push('>');
    }
    xml.push_str("</wfs:Request></wfs:Capability><wfs:FeatureTypeList>");
    legacy_write::feature_operations(&mut xml, V100, profile);
    for feature_type in &catalog.feature_types {
        xml.push_str("<wfs:FeatureType>");
        write_published_feature_name(&mut xml, feature_type);
        xml.push_str("<wfs:Title>");
        escape_xml(&mut xml, &feature_type.title);
        xml.push_str("</wfs:Title>");
        if let Some(abstract_text) = &feature_type.abstract_text {
            xml.push_str("<wfs:Abstract>");
            escape_xml(&mut xml, abstract_text);
            xml.push_str("</wfs:Abstract>");
        }
        if let Some(crs) = feature_type.schema.crs {
            xml.push_str("<wfs:SRS>");
            escape_xml(&mut xml, &crs.canonical());
            xml.push_str("</wfs:SRS>");
        }
        if let Some((min_x, min_y, max_x, max_y)) = feature_type.wgs84_bounds {
            write!(xml, "<wfs:LatLongBoundingBox minx=\"{min_x}\" miny=\"{min_y}\" maxx=\"{max_x}\" maxy=\"{max_y}\"/>")
                .expect("writing to a String cannot fail");
        }
        xml.push_str("</wfs:FeatureType>");
    }
    xml.push_str("</wfs:FeatureTypeList>");
    write_wfs_100_filter_capabilities(&mut xml);
    xml.push_str("</wfs:WFS_Capabilities>");
    bounded(xml, max_output_bytes)
}

fn write_wfs_filter_capabilities(xml: &mut String, version: Version, profile: WfsFilterProfile) {
    if is_wfs20(version) {
        xml.push_str("<fes:Filter_Capabilities><fes:Conformance>");
        for (name, value) in [
            ("ImplementsQuery", "TRUE"),
            ("ImplementsAdHocQuery", "TRUE"),
            ("ImplementsFunctions", "TRUE"),
            ("ImplementsResourceId", "TRUE"),
            ("ImplementsMinStandardFilter", "TRUE"),
            ("ImplementsStandardFilter", "TRUE"),
            ("ImplementsMinSpatialFilter", "TRUE"),
            (
                "ImplementsSpatialFilter",
                if profile.spatial { "TRUE" } else { "FALSE" },
            ),
            ("ImplementsMinTemporalFilter", "TRUE"),
            (
                "ImplementsTemporalFilter",
                if profile.temporal { "TRUE" } else { "FALSE" },
            ),
            (
                "ImplementsVersionNav",
                if profile.version_navigation {
                    "TRUE"
                } else {
                    "FALSE"
                },
            ),
            ("ImplementsSorting", "TRUE"),
            ("ImplementsExtendedOperators", "FALSE"),
            ("ImplementsMinimumXPath", "TRUE"),
        ] {
            xml.push_str("<fes:Constraint name=\"");
            xml.push_str(name);
            xml.push_str("\"><ows:NoValues/><ows:DefaultValue>");
            xml.push_str(value);
            xml.push_str("</ows:DefaultValue></fes:Constraint>");
        }
        xml.push_str("</fes:Conformance><fes:Id_Capabilities><fes:ResourceIdentifier name=\"fes:ResourceId\"/></fes:Id_Capabilities><fes:Scalar_Capabilities><fes:LogicalOperators/><fes:ComparisonOperators>");
        for operator in [
            "PropertyIsEqualTo",
            "PropertyIsNotEqualTo",
            "PropertyIsLessThan",
            "PropertyIsGreaterThan",
            "PropertyIsLessThanOrEqualTo",
            "PropertyIsGreaterThanOrEqualTo",
            "PropertyIsLike",
            "PropertyIsNull",
            "PropertyIsBetween",
        ] {
            xml.push_str("<fes:ComparisonOperator name=\"");
            xml.push_str(operator);
            xml.push_str("\"/>");
        }
        xml.push_str("</fes:ComparisonOperators></fes:Scalar_Capabilities><fes:Spatial_Capabilities><fes:GeometryOperands><fes:GeometryOperand name=\"gml:Envelope\"/><fes:GeometryOperand name=\"gml:Point\"/><fes:GeometryOperand name=\"gml:LineString\"/><fes:GeometryOperand name=\"gml:Curve\"/><fes:GeometryOperand name=\"gml:Polygon\"/></fes:GeometryOperands><fes:SpatialOperators>");
        for operator in [
            "BBOX",
            "Intersects",
            "Disjoint",
            "Within",
            "Contains",
            "Touches",
            "Crosses",
            "Overlaps",
            "Equals",
            "DWithin",
            "Beyond",
        ] {
            xml.push_str("<fes:SpatialOperator name=\"");
            xml.push_str(operator);
            xml.push_str("\"/>");
        }
        xml.push_str("</fes:SpatialOperators></fes:Spatial_Capabilities><fes:Temporal_Capabilities><fes:TemporalOperands><fes:TemporalOperand name=\"gml:TimeInstant\"/><fes:TemporalOperand name=\"gml:TimePeriod\"/></fes:TemporalOperands><fes:TemporalOperators><fes:TemporalOperator name=\"During\"/><fes:TemporalOperator name=\"Before\"/><fes:TemporalOperator name=\"After\"/><fes:TemporalOperator name=\"TEquals\"/></fes:TemporalOperators></fes:Temporal_Capabilities><fes:Functions>");
        for (name, function, fewest, _) in FUNCTIONS {
            let returns = match function.returns() {
                ValueKind::Boolean => "xs:boolean",
                ValueKind::Number => "xs:double",
                _ => "xs:string",
            };
            let _ = write!(
                xml,
                "<fes:Function name=\"{name}\"><fes:Returns>{returns}</fes:Returns><fes:Arguments>"
            );
            for index in 1..=*fewest {
                let _ = write!(
                    xml,
                    "<fes:Argument name=\"arg{index}\"><fes:Type>xs:string</fes:Type></fes:Argument>"
                );
            }
            xml.push_str("</fes:Arguments></fes:Function>");
        }
        xml.push_str("</fes:Functions></fes:Filter_Capabilities>");
    } else if version == V110 {
        write_wfs_110_filter_capabilities(xml);
    } else {
        write_wfs_100_filter_capabilities(xml);
    }
}

fn write_wfs_100_filter_capabilities(xml: &mut String) {
    xml.push_str("<ogc:Filter_Capabilities><ogc:Spatial_Capabilities><ogc:Spatial_Operators>");
    for operator in [
        "Disjoint",
        "DWithin",
        "Beyond",
        "Intersect",
        "Within",
        "Contains",
        "Touches",
        "Crosses",
        "Overlaps",
        "Equals",
        "BBOX",
    ] {
        xml.push_str("<ogc:");
        xml.push_str(operator);
        xml.push_str("/>");
    }
    xml.push_str("</ogc:Spatial_Operators></ogc:Spatial_Capabilities><ogc:Scalar_Capabilities><ogc:Logical_Operators/><ogc:Comparison_Operators><ogc:Simple_Comparisons/><ogc:Between/><ogc:Like/><ogc:NullCheck/></ogc:Comparison_Operators><ogc:Arithmetic_Operators><ogc:Simple_Arithmetic/><ogc:Functions><ogc:Function_Names>");
    for (name, _, fewest, _) in FUNCTIONS {
        let _ = write!(
            xml,
            "<ogc:Function_Name nArgs=\"{fewest}\">{name}</ogc:Function_Name>"
        );
    }
    xml.push_str("</ogc:Function_Names></ogc:Functions></ogc:Arithmetic_Operators></ogc:Scalar_Capabilities></ogc:Filter_Capabilities>");
}

fn write_wfs_110_filter_capabilities(xml: &mut String) {
    xml.push_str("<ogc:Filter_Capabilities><ogc:Spatial_Capabilities><ogc:GeometryOperands>");
    for operand in ["Envelope", "Point", "LineString", "Polygon"] {
        xml.push_str("<ogc:GeometryOperand>gml:");
        xml.push_str(operand);
        xml.push_str("</ogc:GeometryOperand>");
    }
    xml.push_str("</ogc:GeometryOperands><ogc:SpatialOperators>");
    for operator in [
        "Disjoint",
        "DWithin",
        "Beyond",
        "Intersects",
        "Within",
        "Contains",
        "Touches",
        "Crosses",
        "Overlaps",
        "Equals",
        "BBOX",
    ] {
        xml.push_str("<ogc:SpatialOperator name=\"");
        xml.push_str(operator);
        xml.push_str("\"/>");
    }
    xml.push_str("</ogc:SpatialOperators></ogc:Spatial_Capabilities><ogc:Scalar_Capabilities><ogc:LogicalOperators/><ogc:ComparisonOperators>");
    for operator in [
        "LessThan",
        "GreaterThan",
        "LessThanEqualTo",
        "GreaterThanEqualTo",
        "EqualTo",
        "NotEqualTo",
        "Like",
        "Between",
        "NullCheck",
    ] {
        xml.push_str("<ogc:ComparisonOperator>");
        xml.push_str(operator);
        xml.push_str("</ogc:ComparisonOperator>");
    }
    xml.push_str("</ogc:ComparisonOperators><ogc:ArithmeticOperators><ogc:SimpleArithmetic/><ogc:Functions><ogc:FunctionNames>");
    for (name, _, fewest, _) in FUNCTIONS {
        let _ = write!(
            xml,
            "<ogc:FunctionName nArgs=\"{fewest}\">{name}</ogc:FunctionName>"
        );
    }
    xml.push_str("</ogc:FunctionNames></ogc:Functions></ogc:ArithmeticOperators></ogc:Scalar_Capabilities><ogc:Id_Capabilities><ogc:FID/><ogc:EID/></ogc:Id_Capabilities></ogc:Filter_Capabilities>");
}

/// `GeoServer`'s KVP `DescribeFeatureType` resolves a prefix that names a catalog workspace before
/// any `NAMESPACES` binding; the binding only maps prefixes the catalog does not know.
fn describe_catalog_prefixed_type<'a>(
    context: &RequestContext,
    catalog: &'a WfsCatalog,
    requested: &str,
) -> Option<Result<&'a PublishedFeatureType, WfsError>> {
    if context.encoding != RequestEncoding::Kvp {
        return None;
    }
    let (prefix, _) = requested.split_once(':')?;
    let known = catalog.feature_types.iter().any(|published| {
        published
            .name
            .split_once(':')
            .is_some_and(|(owner, _)| owner == prefix)
    });
    known.then(|| {
        parse_kvp_namespace_bindings(context)?;
        resolve_published_type(catalog, requested)
    })
}

/// Resolves named schema selections to the same published identities used for execution.
///
/// # Errors
/// Rejects ambiguous aliases, unknown names, duplicate selections, invalid namespaces or limits.
pub fn canonical_describe_feature_type_names(
    context: &RequestContext,
    catalog: &WfsCatalog,
) -> Result<Vec<String>, WfsError> {
    require_operation(context, "DescribeFeatureType")?;
    catalog.validate()?;
    negotiate_version(context)?;
    let plural = scalar(context, "TYPENAMES")?;
    let singular = scalar(context, "TYPENAME")?;
    // QGIS sends both names with the same value.
    if plural.is_some() && singular.is_some() && plural != singular {
        return Err(WfsError::InvalidParameter("TYPENAMES"));
    }
    let Some(requested) = plural.or(singular) else {
        return Ok(Vec::new());
    };
    let names = requested.split(',').map(str::trim).collect::<Vec<_>>();
    if names.is_empty() || names.len() > 64 {
        return Err(WfsError::InvalidParameter("DescribeFeatureType"));
    }
    let mut seen = std::collections::BTreeSet::new();
    names
        .into_iter()
        .map(|n| {
            if n.is_empty() {
                return Err(WfsError::InvalidParameter("DescribeFeatureType"));
            }
            let p = describe_catalog_prefixed_type(context, catalog, n)
                .unwrap_or_else(|| resolve_context_published_type(context, catalog, n))
                .map_err(|_| WfsError::InvalidParameter("DescribeFeatureType"))?;
            if !seen.insert(p.name.clone()) {
                return Err(WfsError::InvalidParameter("DescribeFeatureType"));
            }
            Ok(p.name.clone())
        })
        .collect()
}

/// Serializes a bounded XML Schema for selected or all published feature types.
///
/// # Errors
///
/// Returns a stable error for invalid versions, duplicate/unknown type names, or limits.
#[allow(
    clippy::too_many_lines,
    reason = "versioned schema envelope and ordered type emission form one bounded XML contract"
)]
pub fn describe_feature_type(
    context: &RequestContext,
    catalog: &WfsCatalog,
    online_resource: &str,
    max_output_bytes: usize,
) -> Result<Vec<u8>, WfsError> {
    describe_feature_type_with_identifiers(
        context,
        catalog,
        online_resource,
        max_output_bytes,
        &std::collections::BTreeMap::new(),
    )
}

/// Serializes the schema with optional immutable identity annotations for editing clients.
///
/// # Errors
/// Returns the same bounded request/catalog errors as [`describe_feature_type`].
#[allow(clippy::too_many_lines)]
pub fn describe_feature_type_with_identifiers(
    context: &RequestContext,
    catalog: &WfsCatalog,
    online_resource: &str,
    max_output_bytes: usize,
    identifiers: &std::collections::BTreeMap<String, Vec<String>>,
) -> Result<Vec<u8>, WfsError> {
    require_operation(context, "DescribeFeatureType")?;
    catalog.validate()?;
    validate_online_resource(online_resource)?;
    let version = negotiate_version(context)?;
    validate_describe_feature_type_output_format(context, version)?;
    let plural = scalar(context, "TYPENAMES")?;
    let singular = scalar(context, "TYPENAME")?;
    // QGIS sends both names with the same value.
    if plural.is_some() && singular.is_some() && plural != singular {
        return Err(WfsError::InvalidParameter("TYPENAMES"));
    }
    let requested = plural.or(singular);
    if requested.is_none() && !catalog.namespace_imports.is_empty() {
        return describe_namespace_imports(
            &catalog.namespace_imports,
            None,
            version,
            online_resource,
            max_output_bytes,
        );
    }
    let selected = if requested.is_some() {
        canonical_describe_feature_type_names(context, catalog)?
            .into_iter()
            .map(|name| {
                catalog
                    .feature_types
                    .iter()
                    .find(|p| p.name == name)
                    .ok_or(WfsError::InvalidParameter("DescribeFeatureType"))
            })
            .collect::<Result<Vec<_>, _>>()?
    } else {
        catalog.feature_types.iter().collect()
    };
    let namespace_imports = describe_selected_namespace_imports(&selected)?;
    if namespace_imports.len() > 1 {
        return describe_namespace_imports(
            &namespace_imports,
            None,
            version,
            online_resource,
            max_output_bytes,
        );
    }
    let target_namespace = selected.first().map_or("urn:geoserver-rs", |feature_type| {
        feature_type.namespace_uri.as_str()
    });
    let prefix = selected
        .first()
        .and_then(|feature_type| feature_type.name.split_once(':'))
        .map_or("feature", |(prefix, _)| prefix);
    let gml_namespace = if is_wfs20(version) {
        "http://www.opengis.net/gml/3.2"
    } else {
        "http://www.opengis.net/gml"
    };
    let mut xml =
        String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?><xsd:schema xmlns:gml=\"");
    xml.push_str(gml_namespace);
    xml.push_str("\" xmlns:");
    escape_xml(&mut xml, prefix);
    xml.push_str("=\"");
    escape_xml(&mut xml, target_namespace);
    if is_wfs20(version) {
        xml.push_str("\" xmlns:wfs=\"http://www.opengis.net/wfs/2.0");
    }
    xml.push_str("\" xmlns:xsd=\"http://www.w3.org/2001/XMLSchema\" elementFormDefault=\"qualified\" targetNamespace=\"");
    escape_xml(&mut xml, target_namespace);
    xml.push_str("\"><xsd:import namespace=\"");
    xml.push_str(gml_namespace);
    xml.push_str("\" schemaLocation=\"");
    escape_xml(&mut xml, &gml_schema_location(online_resource, version));
    xml.push_str("\"/>");
    for feature_type in selected {
        let local = feature_type
            .name
            .rsplit(':')
            .next()
            .ok_or(WfsError::InvalidCatalog)?;
        xml.push_str("<xsd:complexType name=\"");
        escape_xml(&mut xml, &format!("{local}Type"));
        xml.push_str("\">");
        // GML 3 inherits name from AbstractFeatureType. Keep a bounded native
        // descriptor in valid XSD appinfo so Admin does not lose an editable or
        // identity-bearing datastore column when the local declaration is absent.
        for attribute in &feature_type.schema.attributes {
            if !inherited_generated_name(version, feature_type.schema_encoding, attribute) {
                continue;
            }
            let identity = identifiers
                .get(&feature_type.name)
                .is_some_and(|columns| columns.contains(&attribute.name));
            xml.push_str("<xsd:annotation><xsd:appinfo source=\"urn:tastegeo:inherited-attributes\"><tg:attribute xmlns:tg=\"urn:tastegeo:attribute-schema\" name=\"name\" type=\"xsd:string\" nillable=\"");
            xml.push_str(if attribute.nullable { "true" } else { "false" });
            xml.push_str("\" minOccurs=\"");
            xml.push_str(
                if identity
                    || attribute.nullable
                    || attribute.write_mode != tastegeo_datastore_api::AttributeWriteMode::Required
                {
                    "0"
                } else {
                    "1"
                },
            );
            xml.push_str("\" writeMode=\"");
            xml.push_str(
                if attribute.write_mode
                    == tastegeo_datastore_api::AttributeWriteMode::GeneratedAlways
                {
                    "GeneratedAlways"
                } else if identity {
                    "GeneratedOnInsert"
                } else if attribute.write_mode
                    == tastegeo_datastore_api::AttributeWriteMode::Defaulted
                {
                    "Defaulted"
                } else {
                    "Required"
                },
            );
            xml.push_str("\" identity=\"");
            xml.push_str(if identity { "PrimaryKey" } else { "None" });
            xml.push_str("\"/></xsd:appinfo></xsd:annotation>");
        }
        xml.push_str(
            "<xsd:complexContent><xsd:extension base=\"gml:AbstractFeatureType\"><xsd:sequence>",
        );
        let uses_gml_intrinsics = schema_uses_gml_intrinsics(&feature_type.schema);
        for attribute in &feature_type.schema.attributes {
            if (uses_gml_intrinsics && gml_intrinsic_property(&attribute.name))
                || inherited_generated_name(version, feature_type.schema_encoding, attribute)
            {
                continue;
            }
            if version == V100
                && let Some(reference) = gml_100_global_property_reference(attribute)
            {
                xml.push_str("<xsd:element ref=\"gml:");
                xml.push_str(reference);
                if attribute.nullable {
                    xml.push_str("\" minOccurs=\"0");
                }
                xml.push_str("\"/>");
            } else {
                xml.push_str("<xsd:element name=\"");
                escape_xml(&mut xml, &attribute.name);
                xml.push_str("\" type=\"");
                xml.push_str(xsd_type_for_version(
                    attribute.data_type,
                    feature_type.schema_type_hints.get(&attribute.name).copied(),
                    version,
                    feature_type.schema_encoding,
                ));
                xml.push_str("\" maxOccurs=\"1\" minOccurs=\"");
                // DB 기본값/자동 생성 속성은 INSERT에서 생략 가능하지만 NULL 허용과는 다르다.
                xml.push_str(
                    if identifiers
                        .get(&feature_type.name)
                        .is_some_and(|columns| columns.contains(&attribute.name))
                        || attribute.nullable
                        || attribute.write_mode
                            != tastegeo_datastore_api::AttributeWriteMode::Required
                    {
                        "0"
                    } else {
                        "1"
                    },
                );
                xml.push_str("\" nillable=\"");
                xml.push_str(if attribute.nullable { "true" } else { "false" });
                let generated = attribute.write_mode
                    == tastegeo_datastore_api::AttributeWriteMode::GeneratedAlways;
                let identity = identifiers
                    .get(&feature_type.name)
                    .is_some_and(|columns| columns.contains(&attribute.name));
                if generated || identity {
                    xml.push_str("\"><xsd:annotation>");
                    if generated {
                        xml.push_str("<xsd:appinfo source=\"urn:tastegeo:attribute-write-mode\">GeneratedAlways</xsd:appinfo>");
                    }
                    if identity {
                        xml.push_str("<xsd:appinfo source=\"urn:tastegeo:attribute-identity\">PrimaryKey</xsd:appinfo>");
                        xml.push_str("<xsd:appinfo source=\"urn:tastegeo:attribute-write-mode\">GeneratedOnInsert</xsd:appinfo>");
                    }
                    xml.push_str("</xsd:annotation></xsd:element>");
                } else {
                    xml.push_str("\"/>");
                }
            }
        }
        xml.push_str("</xsd:sequence></xsd:extension></xsd:complexContent></xsd:complexType>");
        xml.push_str("<xsd:element name=\"");
        escape_xml(&mut xml, local);
        xml.push_str(if is_wfs20(version) {
            "\" substitutionGroup=\"gml:AbstractFeature\" type=\""
        } else {
            "\" substitutionGroup=\"gml:_Feature\" type=\""
        });
        escape_xml(&mut xml, prefix);
        xml.push(':');
        escape_xml(&mut xml, &format!("{local}Type"));
        xml.push_str("\"/>");
    }
    xml.push_str("</xsd:schema>");
    bounded(xml, max_output_bytes)
}

fn validate_describe_feature_type_output_format(
    context: &RequestContext,
    version: Version,
) -> Result<(), WfsError> {
    let Some(requested) = scalar(context, "OUTPUTFORMAT")? else {
        return Ok(());
    };
    let supported = if version == V100 {
        requested.eq_ignore_ascii_case("XMLSCHEMA")
    } else if version == V110 {
        requested.eq_ignore_ascii_case("text/xml; subtype=gml/3.1.1")
            || requested.eq_ignore_ascii_case("XMLSCHEMA")
            || requested.eq_ignore_ascii_case("text/xml")
    } else {
        requested.eq_ignore_ascii_case("application/gml+xml; version=3.2")
            || requested.eq_ignore_ascii_case("application/gml+xml")
            || requested.eq_ignore_ascii_case("application/xml")
            || requested.eq_ignore_ascii_case("text/xml")
    };
    if supported {
        Ok(())
    } else {
        Err(WfsError::InvalidParameter("OUTPUTFORMAT"))
    }
}

fn gml_schema_location(online_resource: &str, version: Version) -> String {
    let endpoint = online_resource
        .split(['?', '#'])
        .next()
        .unwrap_or(online_resource)
        .trim_end_matches('/');
    let service_root = endpoint
        .strip_suffix("/ows")
        .or_else(|| endpoint.strip_suffix("/wfs"))
        .unwrap_or(endpoint);
    let schema = if is_wfs20(version) {
        "3.2.1/gml.xsd"
    } else if version == V110 {
        "3.1.1/base/gml.xsd"
    } else {
        "2.1.2/feature.xsd"
    };
    format!("{service_root}/schemas/gml/{schema}")
}

fn xsd_type_for_version(
    data_type: DataType,
    hint: Option<SchemaTypeHint>,
    version: Version,
    profile: SchemaEncodingProfile,
) -> &'static str {
    if version == V100
        && data_type == DataType::Int32
        && profile == SchemaEncodingProfile::ExplicitApplicationSchema
        && !matches!(
            hint,
            Some(SchemaTypeHint::Integer8 | SchemaTypeHint::Integer16)
        )
    {
        return "xsd:integer";
    }
    if version == V110
        && hint == Some(SchemaTypeHint::MultiSurface)
        && profile == SchemaEncodingProfile::GeoServerSimpleFeatures
    {
        return "gml:MultiSurfacePropertyType";
    }
    if !is_wfs20(version) {
        return match hint {
            Some(SchemaTypeHint::Curve) => "gml:LineStringPropertyType",
            Some(SchemaTypeHint::MultiCurve) => "gml:MultiLineStringPropertyType",
            Some(SchemaTypeHint::Surface) => "gml:PolygonPropertyType",
            Some(SchemaTypeHint::MultiSurface) => "gml:MultiPolygonPropertyType",
            _ => xsd_type(data_type, hint),
        };
    }
    xsd_type(data_type, hint)
}

fn gml_100_global_property_reference(
    attribute: &tastegeo_datastore_api::AttributeDescriptor,
) -> Option<&'static str> {
    if !matches!(
        attribute.data_type,
        DataType::Geometry | DataType::Geography
    ) {
        return None;
    }
    match attribute.name.as_str() {
        "pointProperty" => Some("pointProperty"),
        "lineStringProperty" => Some("lineStringProperty"),
        "polygonProperty" => Some("polygonProperty"),
        "multiPointProperty" => Some("multiPointProperty"),
        "multiLineStringProperty" => Some("multiLineStringProperty"),
        "multiPolygonProperty" => Some("multiPolygonProperty"),
        _ => None,
    }
}

fn gml_intrinsic_property(name: &str) -> bool {
    matches!(
        name,
        "metaDataProperty" | "description" | "name" | "boundedBy"
    )
}

fn schema_uses_gml_intrinsics(schema: &FeatureType) -> bool {
    schema
        .attributes
        .iter()
        .any(|attribute| attribute.name == "boundedBy")
        || matches!(
            schema.attributes.as_slice(),
            [description, name, ..]
                if description.name == "description" && name.name == "name"
        )
}

fn materialized_gml_intrinsic_property(name: &str, schema: &FeatureType) -> bool {
    schema_uses_gml_intrinsics(schema)
        && gml_intrinsic_property(name)
        && schema
            .attributes
            .iter()
            .any(|attribute| attribute.name == name)
}

/// Returns the negotiated `DescribeFeatureType` response media type.
///
/// # Errors
/// Returns the same version negotiation error as schema serialization.
pub fn describe_feature_type_media_type(
    context: &RequestContext,
) -> Result<&'static str, WfsError> {
    let version = negotiate_version(context)?;
    Ok(if is_wfs20(version) {
        "application/gml+xml; version=3.2"
    } else {
        "text/xml"
    })
}

fn describe_selected_namespace_imports(
    selected: &[&PublishedFeatureType],
) -> Result<Vec<NamespaceImport>, WfsError> {
    let mut imports = Vec::<NamespaceImport>::new();
    let mut prefix_namespaces = std::collections::BTreeMap::<&str, &str>::new();
    for feature_type in selected {
        let prefix = feature_type
            .name
            .split_once(':')
            .map_or("feature", |(prefix, _)| prefix);
        if reserved_schema_prefix(prefix)
            || prefix_namespaces
                .insert(prefix, &feature_type.namespace_uri)
                .is_some_and(|existing| existing != feature_type.namespace_uri)
        {
            return Err(WfsError::InvalidCatalog);
        }
        if let Some(namespace) = imports
            .iter_mut()
            .find(|namespace| namespace.namespace_uri == feature_type.namespace_uri)
        {
            if namespace.prefix != prefix {
                return Err(WfsError::InvalidCatalog);
            }
            namespace.type_names.push(feature_type.name.clone());
        } else {
            imports.push(NamespaceImport {
                prefix: prefix.to_owned(),
                namespace_uri: feature_type.namespace_uri.clone(),
                type_names: vec![feature_type.name.clone()],
            });
        }
    }
    Ok(imports)
}

fn describe_namespace_imports(
    imports: &[NamespaceImport],
    target_namespace: Option<&str>,
    version: Version,
    online_resource: &str,
    max_output_bytes: usize,
) -> Result<Vec<u8>, WfsError> {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><xsd:schema xmlns:xsd=\"http://www.w3.org/2001/XMLSchema\" elementFormDefault=\"qualified\"",
    );
    let target_namespace =
        target_namespace.or(is_wfs20(version).then_some(WFS20_SCHEMA_WRAPPER_NAMESPACE));
    if let Some(target_namespace) = target_namespace {
        xml.push_str(" targetNamespace=\"");
        escape_xml(&mut xml, target_namespace);
        xml.push('"');
    }
    for namespace in imports {
        xml.push_str(" xmlns:");
        escape_xml(&mut xml, &namespace.prefix);
        xml.push_str("=\"");
        escape_xml(&mut xml, &namespace.namespace_uri);
        xml.push('"');
    }
    xml.push('>');
    for namespace in imports {
        let mut serializer = form_urlencoded::Serializer::new(String::new());
        serializer
            .append_pair("request", "DescribeFeatureType")
            .append_pair("version", &version.to_string())
            .append_pair("service", "WFS");
        if is_wfs20(version) {
            serializer.append_pair("outputFormat", "application/gml+xml; version=3.2");
        }
        let query = serializer
            .append_pair("typeName", &namespace.type_names.join(","))
            .finish()
            // GeoServer uses RFC 3986 space escapes in schemaLocation values.
            // Form encoding's `+` is request-equivalent but not XML byte-compatible.
            .replace('+', "%20");
        xml.push_str("<xsd:import namespace=\"");
        escape_xml(&mut xml, &namespace.namespace_uri);
        xml.push_str("\" schemaLocation=\"");
        escape_xml(&mut xml, online_resource);
        xml.push_str(if online_resource.contains('?') {
            "&amp;"
        } else {
            "?"
        });
        escape_xml(&mut xml, &query);
        xml.push_str("\"/>");
    }
    xml.push_str("</xsd:schema>");
    bounded(xml, max_output_bytes)
}

fn require_operation(context: &RequestContext, operation: &str) -> Result<(), WfsError> {
    if context.service == Service::Wfs && context.operation.eq_ignore_ascii_case(operation) {
        Ok(())
    } else {
        Err(WfsError::InvalidOperation)
    }
}

/// Enforces the WFS common KVP/XML envelope after path-based service routing.
///
/// Service-specific HTTP paths may provide a parsing hint, but that transport convenience must
/// not synthesize mandatory WFS KVP parameters. XML requests already apply their schema defaults
/// in [`request_context_from_xml`]. `VERSION` remains optional for KVP `GetCapabilities`, where
/// OWS version negotiation applies.
///
/// # Errors
/// Returns a parameter-specific missing-value error.
pub fn validate_common_parameters(context: &RequestContext) -> Result<(), WfsError> {
    if context.encoding == RequestEncoding::Xml {
        return Ok(());
    }
    if context.parameters.first("SERVICE").is_none() {
        return Err(WfsError::MissingParameter("SERVICE"));
    }
    if !context.operation.eq_ignore_ascii_case("GetCapabilities")
        && context.parameters.first("VERSION").is_none()
    {
        return Err(WfsError::MissingParameter("VERSION"));
    }
    Ok(())
}

fn negotiate_version(context: &RequestContext) -> Result<Version, WfsError> {
    if let Some(accepted) = scalar(context, "ACCEPTVERSIONS")? {
        return accepted
            .split(',')
            .filter_map(|value| value.parse::<Version>().ok())
            .find(|version| [V202, V200, V110, V100].contains(version))
            .ok_or(WfsError::UnsupportedVersion);
    }
    match context.version {
        None => Ok(V200),
        Some(version) if [V202, V200, V110, V100].contains(&version) => Ok(version),
        Some(version) if version > V202 => Ok(V202),
        Some(_) => Ok(V100),
    }
}

fn negotiate_capabilities_version(
    context: &RequestContext,
    corrigendum_202: bool,
) -> Result<Version, WfsError> {
    let maximum = if corrigendum_202 { V202 } else { V200 };
    if let Some(accepted) = scalar(context, "ACCEPTVERSIONS")? {
        return accepted
            .split(',')
            .filter_map(|value| value.parse::<Version>().ok())
            .find(|version| {
                [V200, V110, V100].contains(version) || (corrigendum_202 && *version == V202)
            })
            .ok_or(WfsError::UnsupportedVersion);
    }
    match context.version {
        None => Ok(maximum),
        Some(version) if [V200, V110, V100].contains(&version) => Ok(version),
        Some(version) if corrigendum_202 && version == V202 => Ok(version),
        Some(version) if version > maximum => Ok(maximum),
        Some(_) => Ok(V100),
    }
}

fn scalar<'a>(
    context: &'a RequestContext,
    name: &'static str,
) -> Result<Option<&'a str>, WfsError> {
    let values = context.parameters.values(name);
    if values.len() > 1 {
        Err(WfsError::InvalidParameter(name))
    } else {
        Ok(values.first().map(String::as_str))
    }
}

const fn xsd_type(data_type: DataType, hint: Option<SchemaTypeHint>) -> &'static str {
    match hint {
        Some(SchemaTypeHint::Integer8) => return "xsd:byte",
        Some(SchemaTypeHint::Integer16) => return "xsd:short",
        Some(SchemaTypeHint::Integer64) => return "xsd:long",
        Some(SchemaTypeHint::Point) => return "gml:PointPropertyType",
        Some(SchemaTypeHint::MultiPoint) => return "gml:MultiPointPropertyType",
        Some(SchemaTypeHint::Curve) => return "gml:CurvePropertyType",
        Some(SchemaTypeHint::MultiCurve) => return "gml:MultiCurvePropertyType",
        Some(SchemaTypeHint::Surface) => return "gml:SurfacePropertyType",
        Some(SchemaTypeHint::MultiSurface) => return "gml:MultiSurfacePropertyType",
        None => {}
    }
    match data_type {
        DataType::Boolean => "xsd:boolean",
        DataType::Int32 => "xsd:int",
        DataType::Int64 => "xsd:long",
        DataType::Float64 => "xsd:double",
        DataType::Decimal => "xsd:decimal",
        DataType::String => "xsd:string",
        DataType::Date => "xsd:date",
        DataType::DateTime => "xsd:dateTime",
        DataType::Binary => "xsd:base64Binary",
        DataType::Geometry | DataType::Geography => "gml:GeometryPropertyType",
    }
}

fn escape_xml(output: &mut String, value: &str) {
    for character in value.chars() {
        output.push_str(match character {
            '&' => "&amp;",
            '<' => "&lt;",
            '>' => "&gt;",
            '"' => "&quot;",
            '\'' => "&apos;",
            _ => {
                output.push(character);
                continue;
            }
        });
    }
}

fn bounded(value: String, limit: usize) -> Result<Vec<u8>, WfsError> {
    (value.len() <= limit)
        .then(|| value.into_bytes())
        .ok_or(WfsError::OutputLimit)
}

#[cfg(test)]
mod tests {
    mod reported_count_profiles {
        include!("reported_count_tests.rs");
    }
    mod cql_bbox_axis_profiles {
        include!("cql_bbox_axis_tests.rs");
    }

    mod query_metadata_profiles {
        include!("query_metadata_profiles_tests.rs");
    }
    #[tokio::test]
    async fn invalid_sort_field_is_reported_before_backend_query() {
        let mut schema = catalog().feature_types[0].schema.clone();
        schema.name = "demo:roads".into();
        let store = MockStore {
            schema,
            features: Vec::new(),
        };
        for version in ["1.0.0", "1.1.0", "2.0.0"] {
            let raw = format!(
                "SERVICE=WFS&REQUEST=GetFeature&VERSION={version}&TYPENAME=demo:roads&SORTBY=NAME+A&OUTPUTFORMAT=application/json"
            );
            let request = context(raw.as_bytes());
            let plan = plan_get_feature(&request, 10).unwrap();
            let result =
                prepare_get_feature(&store, &QueryContext::new("invalid-sort", 10), &plan).await;
            assert!(
                matches!(result, Err(WfsError::IllegalSortProperty { property, type_name }) if property == "NAME" && type_name == "demo:roads")
            );
        }
    }

    mod gml_axis_profiles {
        include!("gml_axis_profiles_tests.rs");
    }
    mod transaction_handle_profiles {
        include!("transaction_handle_tests.rs");
    }
    use std::collections::{BTreeMap, VecDeque};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    use async_trait::async_trait;
    use futures_util::stream;
    use tastegeo_datastore_api::{
        AttributeDescriptor, Capabilities, Capability, DataType, FeatureStream, StoreError,
        Transaction, TransactionMode,
    };
    use tastegeo_geometry::{Coordinate, Geometry};

    use super::*;

    #[test]
    fn bbox_in_another_crs_moves_to_the_layer_crs() {
        let box84 = (
            Envelope::new(-1.0, 50.0, 1.0, 51.0),
            tastegeo_crs::CrsId::Crs84,
        );
        let (envelope, crs) =
            bbox_in_layer_crs(box84, Some(tastegeo_crs::CrsId::Epsg(4326))).unwrap();
        assert_eq!((envelope, crs), (box84.0, tastegeo_crs::CrsId::Epsg(4326)));
        let (envelope, crs) =
            bbox_in_layer_crs(box84, Some(tastegeo_crs::CrsId::Epsg(3857))).unwrap();
        assert_eq!(crs, tastegeo_crs::CrsId::Epsg(3857));
        assert!((envelope.max_x - 111_319.49).abs() < 1.0, "{envelope:?}");
        assert!(envelope.min_y > 6_400_000.0 && envelope.max_y < 6_700_000.0);
        assert_eq!(bbox_in_layer_crs(box84, None).unwrap(), box84);
    }

    fn context(query: &[u8]) -> RequestContext {
        RequestContext::from_query("wfs-test".into(), query).unwrap()
    }

    #[test]
    fn describe_schema_aliases_share_canonical_identity_and_reject_ambiguity() {
        let catalog = catalog();
        for name in ["roads", "demo:roads", "other:roads"] {
            let raw = format!(
                "SERVICE=WFS&REQUEST=DescribeFeatureType&VERSION=2.0.0&TYPENAMES={name}&NAMESPACES=xmlns(other,urn:demo%26roads)"
            );
            let context = context(raw.as_bytes());
            assert_eq!(
                canonical_describe_feature_type_names(&context, &catalog).unwrap(),
                vec!["demo:roads"]
            );
            assert!(
                describe_feature_type(&context, &catalog, "https://example.invalid/wfs", 16384)
                    .is_ok()
            );
        }
        let mut ambiguous = catalog.clone();
        let mut second = catalog.feature_types[0].clone();
        second.name = "second:roads".into();
        second.namespace_uri = "urn:second".into();
        ambiguous.feature_types.push(second);
        let local =
            context(b"SERVICE=WFS&REQUEST=DescribeFeatureType&VERSION=2.0.0&TYPENAMES=roads");
        assert!(canonical_describe_feature_type_names(&local, &ambiguous).is_err());
        // Like GeoServer, a catalog prefix wins over a conflicting NAMESPACES binding.
        let rebound=context(b"SERVICE=WFS&REQUEST=DescribeFeatureType&VERSION=2.0.0&TYPENAMES=demo:roads&NAMESPACES=xmlns(demo,urn:wrong)");
        assert_eq!(
            canonical_describe_feature_type_names(&rebound, &catalog).unwrap(),
            vec!["demo:roads"]
        );
        let unknown=context(b"SERVICE=WFS&REQUEST=DescribeFeatureType&VERSION=2.0.0&TYPENAMES=demo:rivers&NAMESPACES=xmlns(demo,urn:demo%26roads)");
        assert!(canonical_describe_feature_type_names(&unknown, &catalog).is_err());
        let malformed=context(b"SERVICE=WFS&REQUEST=DescribeFeatureType&VERSION=2.0.0&TYPENAMES=demo:roads&NAMESPACES=xmlns(demo");
        assert!(canonical_describe_feature_type_names(&malformed, &catalog).is_err());
    }

    #[test]
    fn schema_and_gml_keep_declared_property_order_when_geometry_is_last() {
        let mut catalog = catalog();
        catalog.feature_types[0].schema.attributes.swap(0, 1);
        let schema = &catalog.feature_types[0].schema;
        let feature = Feature {
            id: "roads.7".into(),
            values: BTreeMap::from([
                ("name".into(), Value::String("declared-order".into())),
                (
                    "geom".into(),
                    Value::Geometry(Geometry::Point(Some(Coordinate::xy(127.0, 37.0)))),
                ),
            ]),
        };
        for version in ["1.0.0", "1.1.0", "2.0.0"] {
            let request = context(
                format!(
                    "SERVICE=WFS&VERSION={version}&REQUEST=DescribeFeatureType&TYPENAME=demo:roads"
                )
                .as_bytes(),
            );
            let xml = String::from_utf8(
                describe_feature_type(&request, &catalog, "http://localhost/ows", 32768).unwrap(),
            )
            .unwrap();
            assert!(
                xml.find("<xsd:element name=\"name\"").unwrap()
                    < xml.find("<xsd:element name=\"geom\"").unwrap()
            );
            let request = context(
                format!("SERVICE=WFS&VERSION={version}&REQUEST=GetFeature&TYPENAME=demo:roads")
                    .as_bytes(),
            );
            let mut plan = plan_get_feature(&request, 10).unwrap();
            for published in [false, true] {
                plan.public_schema = published.then(|| schema.clone());
                let gml = encode_gml_feature(&plan, schema, &feature).unwrap();
                assert!(gml.find("<demo:name>").unwrap() < gml.find("<demo:geom>").unwrap());
            }
        }
    }

    fn catalog() -> WfsCatalog {
        WfsCatalog {
            title: "GeoServer-RS WFS".into(),
            abstract_text: "bounded features".into(),
            keywords: vec!["VECTOR".into(), "WFS".into(), "GEOSERVER".into()],
            provider: Some(ServiceProvider {
                name: "OSGeo & contributors".into(),
                individual_name: "Map <operator>".into(),
                position_name: "Geographer".into(),
                voice: String::new(),
                facsimile: String::new(),
                delivery_point: String::new(),
                city: "Alexandria".into(),
                administrative_area: "Egypt".into(),
                postal_code: String::new(),
                country: "Roman Empire".into(),
                email: "operator@example.invalid".into(),
            }),
            namespace_imports: Vec::new(),
            feature_types: vec![PublishedFeatureType {
                schema_encoding: SchemaEncodingProfile::ExplicitApplicationSchema,
                identifier_attributes: Vec::new(),
                name: "demo:roads".into(),
                title: "Roads & routes".into(),
                abstract_text: Some("Public <roads>".into()),
                keywords: vec!["roads & routes".into()],
                wgs84_bounds: Some((-1.0, -2.0, 3.0, 4.0)),
                namespace_uri: "urn:demo&roads".into(),
                schema: FeatureType {
                    name: "roads".into(),
                    attributes: vec![
                        AttributeDescriptor {
                            name: "geom".into(),
                            data_type: DataType::Geometry,
                            nullable: false,
                            write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
                        },
                        AttributeDescriptor {
                            name: "name".into(),
                            data_type: DataType::String,
                            nullable: true,
                            write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
                        },
                    ],
                    geometry_attribute: Some("geom".into()),
                    crs: Some(tastegeo_crs::CrsId::Epsg(4326)),
                },
                schema_type_hints: SchemaTypeHints::new(),
            }],
        }
    }

    struct FlakyReleaseBackend {
        failures: usize,
        attempts: AtomicUsize,
    }

    struct DeferredReleaseBackend {
        inner: FeatureLockManager,
        release_attempts: AtomicUsize,
    }

    struct DeferredMutationPermitBackend {
        inner: FeatureLockManager,
        failures: usize,
        end_attempts: AtomicUsize,
    }

    #[async_trait]
    impl FeatureLockBackend for DeferredMutationPermitBackend {
        async fn acquire_feature_keys(
            &self,
            owner: &str,
            features: &[FeatureLockKey],
            duration: Duration,
            action: LockAction,
        ) -> Result<LockLeaseAcquisition, WfsError> {
            self.inner
                .acquire_feature_keys(owner, features, duration, action)
                .await
        }

        async fn refresh_token(&self, token: &str, owner: &str) -> bool {
            self.inner.refresh_token(token, owner).await
        }

        async fn authorizes_features(
            &self,
            token: Option<&str>,
            owner: &str,
            features: &[FeatureLockKey],
        ) -> bool {
            self.inner.authorizes_features(token, owner, features).await
        }

        async fn begin_mutation(
            &self,
            token: Option<&str>,
            owner: &str,
            features: &[FeatureLockKey],
            duration: Duration,
        ) -> Result<FeatureMutationPermit, WfsError> {
            self.inner
                .begin_mutation(token, owner, features, duration)
                .await
        }

        async fn end_mutation(&self, permit: &FeatureMutationPermit) -> Result<(), WfsError> {
            let attempt = self.end_attempts.fetch_add(1, Ordering::SeqCst);
            if attempt < self.failures {
                Err(WfsError::InvalidQuery)
            } else {
                self.inner.end_mutation(permit).await
            }
        }

        async fn release_token(&self, token: &str, owner: &str) -> bool {
            self.inner.release_token(token, owner).await
        }
    }

    #[async_trait]
    impl FeatureLockBackend for DeferredReleaseBackend {
        async fn acquire_feature_keys(
            &self,
            owner: &str,
            features: &[FeatureLockKey],
            duration: Duration,
            action: LockAction,
        ) -> Result<LockLeaseAcquisition, WfsError> {
            self.inner
                .acquire_feature_keys(owner, features, duration, action)
                .await
        }

        async fn refresh_token(&self, token: &str, owner: &str) -> bool {
            self.inner.refresh_token(token, owner).await
        }

        async fn authorizes_features(
            &self,
            token: Option<&str>,
            owner: &str,
            features: &[FeatureLockKey],
        ) -> bool {
            self.inner.authorizes_features(token, owner, features).await
        }

        async fn release_token(&self, _token: &str, _owner: &str) -> bool {
            false
        }

        async fn release_token_checked(
            &self,
            _token: &str,
            _owner: &str,
        ) -> Result<bool, WfsError> {
            self.release_attempts.fetch_add(1, Ordering::SeqCst);
            Err(WfsError::InvalidQuery)
        }
    }

    #[async_trait]
    impl FeatureLockBackend for FlakyReleaseBackend {
        async fn acquire_feature_keys(
            &self,
            _owner: &str,
            _features: &[FeatureLockKey],
            _duration: Duration,
            _action: LockAction,
        ) -> Result<LockLeaseAcquisition, WfsError> {
            Err(WfsError::InvalidQuery)
        }

        async fn refresh_token(&self, _token: &str, _owner: &str) -> bool {
            false
        }

        async fn authorizes_features(
            &self,
            _token: Option<&str>,
            _owner: &str,
            _features: &[FeatureLockKey],
        ) -> bool {
            false
        }

        async fn release_token(&self, _token: &str, _owner: &str) -> bool {
            false
        }

        async fn release_token_checked(
            &self,
            _token: &str,
            _owner: &str,
        ) -> Result<bool, WfsError> {
            let attempt = self.attempts.fetch_add(1, Ordering::SeqCst);
            if attempt < self.failures {
                Err(WfsError::InvalidQuery)
            } else {
                Ok(true)
            }
        }
    }

    #[tokio::test]
    async fn lock_release_retries_only_bounded_backend_failures() {
        let transient = FlakyReleaseBackend {
            failures: 2,
            attempts: AtomicUsize::new(0),
        };
        assert_eq!(
            release_token_bounded(&transient, "lock-1", "owner").await,
            Ok(true)
        );
        assert_eq!(transient.attempts.load(Ordering::SeqCst), 3);

        let persistent = FlakyReleaseBackend {
            failures: usize::MAX,
            attempts: AtomicUsize::new(0),
        };
        assert!(
            release_token_bounded(&persistent, "lock-1", "owner")
                .await
                .is_err()
        );
        assert_eq!(persistent.attempts.load(Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn mutation_permit_cleanup_retries_only_to_the_bounded_limit() {
        let backend = DeferredMutationPermitBackend {
            inner: FeatureLockManager::new(2, 4, Duration::from_secs(60)),
            failures: 2,
            end_attempts: AtomicUsize::new(0),
        };
        let feature = FeatureLockKey {
            type_name: "demo:roads".to_owned(),
            feature_id: "1".to_owned(),
        };
        let permit = backend
            .begin_mutation(
                None,
                "writer-a",
                std::slice::from_ref(&feature),
                Duration::from_secs(30),
            )
            .await
            .unwrap();

        assert_eq!(end_mutation_bounded(&backend, &permit).await, Ok(()));
        assert_eq!(backend.end_attempts.load(Ordering::SeqCst), 3);
        assert!(
            backend
                .acquire_feature_keys(
                    "owner-b",
                    &[feature],
                    Duration::from_secs(30),
                    LockAction::All,
                )
                .await
                .is_ok()
        );
    }

    #[test]
    fn component_identifier_is_stable() {
        assert_eq!(COMPONENT, "wfs");
    }

    #[test]
    fn negotiates_and_serializes_bounded_capabilities() {
        let response = get_capabilities(
            &context(b"SERVICE=WFS&REQUEST=GetCapabilities&ACCEPTVERSIONS=9.0.0,2.0.0"),
            &catalog(),
            "https://example.invalid/wfs?a=1&b=2",
            64 * 1024,
        )
        .unwrap();
        let xml = String::from_utf8(response).unwrap();
        assert!(xml.contains("version=\"2.0.0\""));
        assert!(xml.contains("demo:roads"));
        assert!(xml.contains("Roads &amp; routes"));
        assert!(xml.contains("<wfs:Abstract>Public &lt;roads&gt;</wfs:Abstract>"));
        assert!(xml.contains("<ows:Keyword>roads &amp; routes</ows:Keyword>"));
        assert!(xml.contains(
            "<ows:WGS84BoundingBox><ows:LowerCorner>-1 -2</ows:LowerCorner><ows:UpperCorner>3 4</ows:UpperCorner></ows:WGS84BoundingBox>"
        ));
        assert!(xml.contains("a=1&amp;b=2"));
        assert!(xml.contains("<ows:Keywords><ows:Keyword>VECTOR</ows:Keyword>"));
        assert!(xml.contains("<ows:ServiceProvider><ows:ProviderName>OSGeo &amp; contributors"));
        assert!(xml.contains("<ows:IndividualName>Map &lt;operator&gt;</ows:IndividualName>"));
        assert!(xml.contains("<ows:Parameter name=\"AcceptVersions\">"));
        assert!(xml.contains("<ows:Operation name=\"GetPropertyValue\">"));
        assert!(xml.contains("<ows:Constraint name=\"ImplementsBasicWFS\">"));
        assert!(xml.contains("<ows:Constraint name=\"QueryExpressions\"><ows:AllowedValues><ows:Value>wfs:Query</ows:Value><ows:Value>wfs:StoredQuery</ows:Value></ows:AllowedValues></ows:Constraint>"));
        assert!(xml.contains("<fes:Constraint name=\"ImplementsSorting\">"));
        assert!(xml.contains("Filter_Capabilities"));
        assert!(xml.contains("<fes:Function name=\"strLength\">"));
        assert!(xml.contains("<fes:Returns>xs:double</fes:Returns>"));
        assert!(xml.contains("<fes:SpatialOperator name=\"Touches\"/>"));
        assert!(xml.contains("<fes:ResourceIdentifier name=\"fes:ResourceId\"/>"));
        assert!(xml.contains("<fes:ComparisonOperator name=\"PropertyIsBetween\"/>"));
        assert!(xml.contains("<fes:SpatialOperator name=\"DWithin\"/>"));
        assert!(xml.contains("<fes:Temporal_Capabilities>"));
        assert!(xml.contains(
            "name=\"ImplementsMinTemporalFilter\"><ows:NoValues/><ows:DefaultValue>TRUE"
        ));
        assert!(xml.contains("<fes:TemporalOperator name=\"During\"/>"));
        assert!(xml.contains("<fes:TemporalOperator name=\"Before\"/>"));
        assert!(xml.contains("<wfs:DefaultCRS>urn:ogc:def:crs:EPSG::4326</wfs:DefaultCRS>"));
        assert!(xml.contains("<wfs:OtherCRS>urn:ogc:def:crs:EPSG::3857</wfs:OtherCRS>"));
        for operand in ["gml:LineString", "gml:Curve", "gml:Polygon"] {
            assert!(xml.contains(&format!("<fes:GeometryOperand name=\"{operand}\"/>")));
        }

        let legacy = String::from_utf8(
            get_capabilities(
                &context(b"SERVICE=WFS&REQUEST=GetCapabilities&VERSION=1.1.0"),
                &catalog(),
                "https://example.invalid/wfs",
                64 * 1024,
            )
            .unwrap(),
        )
        .unwrap();
        assert!(legacy.contains("<ogc:GeometryOperand>gml:Polygon</ogc:GeometryOperand>"));
        assert!(legacy.contains("<ogc:SpatialOperator name=\"DWithin\"/>"));
        assert!(legacy.contains("<ogc:LogicalOperators/>"));
        assert!(legacy.contains("<ogc:ComparisonOperator>NullCheck</ogc:ComparisonOperator>"));
        assert!(legacy.contains("<ogc:SimpleArithmetic/>"));
        assert!(legacy.contains("<ogc:FID/><ogc:EID/>"));
        assert!(legacy.contains("<ogc:SpatialOperator name=\"Touches\"/>"));

        let legacy_100 = String::from_utf8(
            get_capabilities(
                &context(b"SERVICE=WFS&REQUEST=GetCapabilities&VERSION=1.0.0"),
                &catalog(),
                "https://example.invalid/wfs",
                64 * 1024,
            )
            .unwrap(),
        )
        .unwrap();
        assert!(legacy_100.contains("<ogc:Spatial_Operators><ogc:Disjoint/>"));
        assert!(legacy_100.contains("<ogc:Simple_Comparisons/>"));
        assert!(legacy_100.contains("<ogc:Simple_Arithmetic/>"));
        assert!(
            legacy_100.contains("<ogc:Function_Name nArgs=\"1\">strLength</ogc:Function_Name>")
        );
        assert!(legacy_100.contains("<ogc:Intersect/>"));
        assert!(legacy_100.contains("<ogc:Touches/>"));
        assert!(!legacy_100.contains("<ogc:Id_Capabilities>"));
        assert!(legacy_100.contains("<wfs:Capability><wfs:Request>"));
        assert!(legacy_100.contains(
            "<wfs:Get onlineResource=\"https://example.invalid/wfs?request=GetCapabilities\"/>"
        ));
        assert!(legacy_100.contains("<wfs:Post onlineResource=\"https://example.invalid/wfs\"/>"));
        assert!(legacy_100.contains("<wfs:SchemaDescriptionLanguage><wfs:XMLSCHEMA/>"));
        assert!(legacy_100.contains("<wfs:ResultFormat><wfs:GML2/>"));
        assert!(legacy_100.contains("<wfs:Operations><wfs:Query/>"));
        let higher = get_capabilities(
            &context(b"SERVICE=WFS&REQUEST=GetCapabilities&VERSION=3.0.0"),
            &catalog(),
            "/wfs",
            64 * 1024,
        )
        .unwrap();
        assert!(
            String::from_utf8(higher)
                .unwrap()
                .contains("version=\"2.0.0\"")
        );
    }

    #[test]
    fn serializes_schema_complete_provider_without_contact_configuration() {
        let mut catalog = catalog();
        catalog.provider = None;

        let response = get_capabilities(
            &context(b"SERVICE=WFS&REQUEST=GetCapabilities&VERSION=1.1.0"),
            &catalog,
            "https://example.invalid/wfs",
            64 * 1024,
        )
        .unwrap();
        let xml = String::from_utf8(response).unwrap();

        assert!(xml.contains(
            "<ows:ServiceProvider><ows:ProviderName>TasteGeo</ows:ProviderName><ows:ServiceContact/></ows:ServiceProvider>"
        ));
        assert!(!xml.contains("<ows:IndividualName>"));
    }

    #[test]
    fn capabilities_matches_captured_reference_core_structure() {
        let reference =
            include_str!("../../../tests/fixtures/reference/wfs-200-capabilities/body.normalized");
        let actual = String::from_utf8(
            get_capabilities(
                &context(b"SERVICE=WFS&REQUEST=GetCapabilities&VERSION=2.0.0"),
                &catalog(),
                "https://example.invalid/wfs",
                64 * 1024,
            )
            .unwrap(),
        )
        .unwrap();
        for marker in [
            "<wfs:WFS_Capabilities",
            "xmlns=\"http://www.opengis.net/wfs/2.0\"",
            "xmlns:wfs=\"http://www.opengis.net/wfs/2.0\"",
            "xmlns:ows=\"http://www.opengis.net/ows/1.1\"",
            "xmlns:fes=\"http://www.opengis.net/fes/2.0\"",
            "xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"",
            "xsi:schemaLocation=",
            "<ows:ServiceIdentification>",
            "<ows:Fees>NONE</ows:Fees>",
            "<ows:AccessConstraints>NONE</ows:AccessConstraints>",
            "<ows:Operation name=\"GetCapabilities\">",
            "<ows:Operation name=\"DescribeFeatureType\">",
            "<ows:Operation name=\"GetFeature\">",
            "<ows:Operation name=\"GetPropertyValue\">",
            "<fes:Filter_Capabilities>",
        ] {
            assert!(reference.contains(marker), "reference lacks {marker}");
            assert!(actual.contains(marker), "implementation lacks {marker}");
        }
        assert!(reference.contains("<FeatureTypeList>"));
        assert!(actual.contains("<wfs:FeatureTypeList>"));
        assert!(reference.contains("<ows:Operation name=\"Transaction\">"));
        assert!(reference.contains("<ows:Operation name=\"LockFeature\">"));
        assert!(!actual.contains("<ows:Operation name=\"Transaction\">"));
        assert!(!actual.contains("<ows:Operation name=\"LockFeature\">"));
        let get_feature = actual
            .split_once("<ows:Operation name=\"GetFeature\">")
            .unwrap()
            .1
            .split_once("</ows:Operation>")
            .unwrap()
            .0;
        assert!(get_feature.contains("<ows:Value>application/gml+xml; version=3.2</ows:Value>"));
        assert!(get_feature.contains(
            "name=\"resolve\"><ows:AllowedValues><ows:Value>none</ows:Value><ows:Value>local</ows:Value></ows:AllowedValues>"
        ));
        let get_property_value = actual
            .split_once("<ows:Operation name=\"GetPropertyValue\">")
            .unwrap()
            .1
            .split_once("</ows:Operation>")
            .unwrap()
            .0;
        let property_parameters = "<ows:Parameter name=\"resolve\"><ows:AllowedValues><ows:Value>none</ows:Value><ows:Value>local</ows:Value></ows:AllowedValues></ows:Parameter><ows:Parameter name=\"outputFormat\"><ows:AllowedValues><ows:Value>application/gml+xml; version=3.2</ows:Value></ows:AllowedValues></ows:Parameter>";
        assert!(reference.contains(property_parameters));
        assert!(get_property_value.contains(property_parameters));
    }

    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "one capability document must prove all optional conformance switches together"
    )]
    fn capabilities_advertise_only_runtime_enabled_wfs_200_write_operations() {
        let profile = WfsOperationProfile {
            corrigendum_202: false,
            transactional: true,
            locking: true,
            joins: WfsJoinProfile {
                standard: true,
                spatial: true,
                temporal: true,
            },
            filters: WfsFilterProfile {
                spatial: true,
                temporal: true,
                version_navigation: true,
            },
            manage_stored_queries: true,
            feature_versioning: true,
        };
        let actual = String::from_utf8(
            get_capabilities_with_profile(
                &context(b"SERVICE=WFS&REQUEST=GetCapabilities&VERSION=2.0.0"),
                &catalog(),
                "https://example.invalid/wfs",
                64 * 1024,
                profile,
            )
            .unwrap(),
        )
        .unwrap();
        assert!(actual.contains("<ows:Operation name=\"Transaction\">"));
        assert!(actual.contains("<ows:Operation name=\"GetFeatureWithLock\">"));
        assert!(actual.contains("<ows:Operation name=\"LockFeature\">"));
        assert!(actual.contains("<ows:Operation name=\"CreateStoredQuery\">"));
        assert!(actual.contains("<ows:Operation name=\"DropStoredQuery\">"));
        assert!(actual.contains(
            "name=\"ImplementsFeatureVersioning\"><ows:NoValues/><ows:DefaultValue>TRUE"
        ));
        assert!(
            actual.contains("name=\"ManageStoredQueries\"><ows:NoValues/><ows:DefaultValue>TRUE")
        );
        assert!(
            actual
                .contains("name=\"ImplementsSpatialFilter\"><ows:NoValues/><ows:DefaultValue>TRUE")
        );
        assert!(
            actual.contains("name=\"ImplementsVersionNav\"><ows:NoValues/><ows:DefaultValue>TRUE")
        );
        let transaction = actual
            .split_once("<ows:Operation name=\"Transaction\">")
            .unwrap()
            .1
            .split_once("</ows:Operation>")
            .unwrap()
            .0;
        assert!(!transaction.contains("<ows:Get"));
        assert!(transaction.contains("<ows:Post"));
        assert!(transaction.contains("name=\"inputFormat\""));
        assert!(transaction.contains(
            "name=\"releaseAction\"><ows:AllowedValues><ows:Value>ALL</ows:Value><ows:Value>SOME</ows:Value></ows:AllowedValues>"
        ));
        let get_with_lock = actual
            .split_once("<ows:Operation name=\"GetFeatureWithLock\">")
            .unwrap()
            .1
            .split_once("</ows:Operation>")
            .unwrap()
            .0;
        assert!(get_with_lock.contains("<ows:Get"));
        assert!(get_with_lock.contains("<ows:Post"));
        assert!(get_with_lock.contains("application/gml+xml; version=3.2"));
        assert!(get_with_lock.contains("<ows:Value>ALL</ows:Value>"));
        assert!(get_with_lock.contains("<ows:Value>SOME</ows:Value>"));
        assert!(get_with_lock.contains(
            "name=\"resolve\"><ows:AllowedValues><ows:Value>none</ows:Value><ows:Value>local</ows:Value></ows:AllowedValues>"
        ));
        let locking = actual
            .split_once("<ows:Operation name=\"LockFeature\">")
            .unwrap()
            .1
            .split_once("</ows:Operation>")
            .unwrap()
            .0;
        assert!(locking.contains("<ows:Get"));
        assert!(locking.contains("<ows:Post"));
        assert!(locking.contains("name=\"lockAction\""));
        assert!(locking.contains("<ows:Value>SOME</ows:Value>"));
        assert!(
            actual.contains(
                "name=\"ImplementsTransactionalWFS\"><ows:NoValues/><ows:DefaultValue>TRUE"
            )
        );
        assert!(
            actual.contains("name=\"ImplementsLockingWFS\"><ows:NoValues/><ows:DefaultValue>TRUE")
        );
        assert!(
            actual
                .contains("name=\"ImplementsStandardJoins\"><ows:NoValues/><ows:DefaultValue>TRUE")
        );
        assert!(
            actual
                .contains("name=\"ImplementsSpatialJoins\"><ows:NoValues/><ows:DefaultValue>TRUE")
        );
        assert!(
            actual
                .contains("name=\"ImplementsTemporalJoins\"><ows:NoValues/><ows:DefaultValue>TRUE")
        );

        let legacy = String::from_utf8(
            get_capabilities_with_profile(
                &context(b"SERVICE=WFS&REQUEST=GetCapabilities&VERSION=1.1.0"),
                &catalog(),
                "/wfs",
                64 * 1024,
                profile,
            )
            .unwrap(),
        )
        .unwrap();
        assert!(legacy.contains("<ows:Operation name=\"Transaction\">"));
        assert!(legacy.contains("<ows:Operation name=\"GetFeatureWithLock\">"));
        assert!(legacy.contains("<ows:Operation name=\"LockFeature\">"));
    }

    #[test]
    fn wfs_202_profile_is_opt_in_and_preserves_client_selected_200() {
        let profile = WfsOperationProfile {
            corrigendum_202: true,
            ..WfsOperationProfile::default()
        };
        let defaulted = String::from_utf8(
            get_capabilities_with_profile(
                &context(b"SERVICE=WFS&REQUEST=GetCapabilities"),
                &catalog(),
                "https://example.invalid/wfs",
                64 * 1024,
                profile,
            )
            .unwrap(),
        )
        .unwrap();
        assert!(defaulted.contains("version=\"2.0.2\""));
        assert!(defaulted.contains("<ows:ServiceTypeVersion>2.0.2</ows:ServiceTypeVersion>"));
        assert!(defaulted.contains("<ows:Value>2.0.0</ows:Value>"));
        assert!(defaulted.contains("<ows:Value>2.0.2</ows:Value>"));

        let selected_200 = String::from_utf8(
            get_capabilities_with_profile(
                &context(
                    b"SERVICE=WFS&REQUEST=GetCapabilities&ACCEPTVERSIONS=10.0.0%2C2.0.0%2C1.1.0",
                ),
                &catalog(),
                "https://example.invalid/wfs",
                64 * 1024,
                profile,
            )
            .unwrap(),
        )
        .unwrap();
        assert!(selected_200.contains("version=\"2.0.0\""));

        let legacy_profile = String::from_utf8(
            get_capabilities(
                &context(b"SERVICE=WFS&REQUEST=GetCapabilities"),
                &catalog(),
                "https://example.invalid/wfs",
                64 * 1024,
            )
            .unwrap(),
        )
        .unwrap();
        assert!(legacy_profile.contains("version=\"2.0.0\""));
        assert!(!legacy_profile.contains("<ows:Value>2.0.2</ows:Value>"));
    }

    #[test]
    fn capabilities_advertise_the_effective_get_feature_count_default() {
        let actual = String::from_utf8(
            get_capabilities_with_profile_and_count(
                &context(b"SERVICE=WFS&REQUEST=GetCapabilities&VERSION=2.0.0"),
                &catalog(),
                "https://example.invalid/wfs",
                64 * 1024,
                WfsOperationProfile::default(),
                Some(257),
            )
            .unwrap(),
        )
        .unwrap();
        let get_feature = actual
            .split_once("<ows:Operation name=\"GetFeature\">")
            .unwrap()
            .1
            .split_once("</ows:Operation>")
            .unwrap()
            .0;
        assert!(get_feature.contains(
            "name=\"CountDefault\"><ows:NoValues/><ows:DefaultValue>257</ows:DefaultValue>"
        ));
        assert_eq!(actual.matches("name=\"CountDefault\"").count(), 1);
    }

    #[test]
    fn describes_generated_and_defaulted_nonnull_attributes_as_omittable() {
        use tastegeo_datastore_api::AttributeWriteMode;
        for write_mode in [
            AttributeWriteMode::GeneratedAlways,
            AttributeWriteMode::Defaulted,
        ] {
            let mut described = catalog();
            let attribute = described.feature_types[0]
                .schema
                .attributes
                .iter_mut()
                .find(|attribute| attribute.name == "name")
                .unwrap();
            attribute.nullable = false;
            attribute.write_mode = write_mode;
            let xml = String::from_utf8(
                describe_feature_type(
                    &context(b"SERVICE=WFS&REQUEST=DescribeFeatureType&VERSION=2.0.0"),
                    &described,
                    "https://example.invalid/wfs",
                    64 * 1024,
                )
                .unwrap(),
            )
            .unwrap();
            assert!(xml.contains("name=\"name\" type=\"xsd:string\" maxOccurs=\"1\" minOccurs=\"0\" nillable=\"false\""));
            assert_eq!(
                xml.contains("urn:tastegeo:attribute-write-mode"),
                write_mode == AttributeWriteMode::GeneratedAlways
            );
            assert!(xml.contains("name=\"geom\" type=\"gml:GeometryPropertyType\" maxOccurs=\"1\" minOccurs=\"1\" nillable=\"false\""));
        }
    }

    #[test]
    fn describes_immutable_keys_independently_of_generated_values() {
        let described = catalog();
        let keys = std::collections::BTreeMap::from([(
            described.feature_types[0].name.clone(),
            vec!["name".into()],
        )]);
        let request = context(b"SERVICE=WFS&REQUEST=DescribeFeatureType&VERSION=2.0.0");
        let xml = String::from_utf8(
            describe_feature_type_with_identifiers(
                &request,
                &described,
                "https://example.invalid/wfs",
                65536,
                &keys,
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(xml.matches("PrimaryKey").count(), 1);
        assert!(!xml.contains("GeneratedAlways"));
        assert!(xml.contains("name=\"name\" type=\"xsd:string\""));
        let original = String::from_utf8(
            describe_feature_type(&request, &described, "https://example.invalid/wfs", 65536)
                .unwrap(),
        )
        .unwrap();
        assert!(!original.contains("PrimaryKey"));
    }

    #[test]
    fn decimal_properties_keep_exact_json_numbers_and_schema_types() {
        let mut described = catalog();
        described.feature_types[0].schema.attributes.push(
            tastegeo_datastore_api::AttributeDescriptor {
                name: "amount".into(),
                data_type: DataType::Decimal,
                nullable: false,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            },
        );
        for text in [
            "9007199254740993",
            "18446744073709551617.1234567890123456789",
        ] {
            let feature = Feature {
                id: "roads.north.7".into(),
                values: std::collections::BTreeMap::from([(
                    "amount".into(),
                    Value::Decimal(text.parse().unwrap()),
                )]),
            };
            let encoded = encode_geojson_feature(
                &described.feature_types[0].schema,
                &feature,
                SchemaEncodingProfile::ExplicitApplicationSchema,
                false,
            )
            .unwrap();
            let decoded: serde_json::Value = serde_json::from_slice(&encoded).unwrap();
            assert!(decoded["properties"]["amount"].is_number());
            assert_eq!(decoded["properties"]["amount"].to_string(), text);
        }
        for version in ["1.0.0", "1.1.0", "2.0.0"] {
            let request = format!("SERVICE=WFS&REQUEST=DescribeFeatureType&VERSION={version}");
            let xml = describe_feature_type(
                &context(request.as_bytes()),
                &described,
                "https://example.invalid/wfs",
                65536,
            )
            .unwrap();
            assert!(
                String::from_utf8(xml)
                    .unwrap()
                    .contains("name=\"amount\" type=\"xsd:decimal\"")
            );
        }
    }

    #[test]
    fn generated_gml_name_schema_preserves_native_edit_and_identity_metadata() {
        let mut fixture = catalog();
        for version in ["1.0.0", "1.1.0", "2.0.0"] {
            for profile in [
                SchemaEncodingProfile::GeoServerSimpleFeatures,
                SchemaEncodingProfile::ExplicitApplicationSchema,
            ] {
                fixture.feature_types[0].schema_encoding = profile;
                let request = format!(
                    "SERVICE=WFS&REQUEST=DescribeFeatureType&VERSION={version}&TYPENAME=demo:roads"
                );
                for identity in [false, true] {
                    let identifiers = if identity {
                        BTreeMap::from([("demo:roads".into(), vec!["name".into()])])
                    } else {
                        BTreeMap::new()
                    };
                    let xml = String::from_utf8(
                        describe_feature_type_with_identifiers(
                            &context(request.as_bytes()),
                            &fixture,
                            "https://example.invalid/wfs",
                            65536,
                            &identifiers,
                        )
                        .unwrap(),
                    )
                    .unwrap();
                    let inherited = version != "1.0.0"
                        && profile == SchemaEncodingProfile::GeoServerSimpleFeatures;
                    assert_eq!(
                        xml.contains("<xsd:element name=\"name\""),
                        !inherited,
                        "{version}/{profile:?}: {xml}"
                    );
                    assert_eq!(
                        xml.contains("source=\"urn:tastegeo:inherited-attributes\""),
                        inherited
                    );
                    if inherited {
                        assert!(xml.contains("xmlns:tg=\"urn:tastegeo:attribute-schema\" name=\"name\" type=\"xsd:string\""));
                        assert!(xml.contains(if identity {
                            "writeMode=\"GeneratedOnInsert\" identity=\"PrimaryKey\""
                        } else {
                            "writeMode=\"Required\" identity=\"None\""
                        }));
                        assert!(
                            xml.find("<xsd:annotation>").unwrap()
                                < xml.find("<xsd:complexContent>").unwrap()
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn generated_gml_name_precedes_application_properties_without_changing_source_order() {
        let mut fixture = catalog();
        let original_schema = fixture.feature_types[0].schema.clone();
        let feature = Feature {
            id: "roads.1".into(),
            values: BTreeMap::from([
                (
                    "geom".into(),
                    Value::Geometry(Geometry::Point(Some(Coordinate::xy(1.0, 2.0)))),
                ),
                ("name".into(), Value::String("road & river".into())),
            ]),
        };
        for version in ["1.0.0", "1.1.0", "2.0.0"] {
            for profile in [
                SchemaEncodingProfile::GeoServerSimpleFeatures,
                SchemaEncodingProfile::ExplicitApplicationSchema,
            ] {
                fixture.feature_types[0].schema_encoding = profile;
                let request =
                    format!("SERVICE=WFS&REQUEST=GetFeature&VERSION={version}&TYPENAME=demo:roads");
                let mut plan = plan_get_feature(&context(request.as_bytes()), 10).unwrap();
                bind_get_feature_namespace(&mut plan, &fixture).unwrap();
                let inherited =
                    version != "1.0.0" && profile == SchemaEncodingProfile::GeoServerSimpleFeatures;
                let xml = encode_gml_feature(&plan, &original_schema, &feature).unwrap();
                let tag = if inherited {
                    "<gml:name>road &amp; river</gml:name>"
                } else {
                    "<demo:name>road &amp; river</demo:name>"
                };
                assert_eq!(xml.matches(tag).count(), 1, "{version}/{profile:?}: {xml}");
                assert_eq!(
                    xml.find(tag).unwrap() < xml.find("<demo:geom>").unwrap(),
                    inherited
                );
                assert!(!xml.contains(if inherited {
                    "<demo:name>"
                } else {
                    "<gml:name>"
                }));

                // Optional null names are absent, never duplicated as an empty inherited property.
                let mut nullable = original_schema.clone();
                nullable.attributes[1].nullable = true;
                let mut missing = feature.clone();
                missing.values.remove("name");
                let empty = encode_gml_feature(&plan, &nullable, &missing).unwrap();
                assert!(!empty.contains("<gml:name>"));
                if inherited {
                    assert!(!empty.contains("<demo:name"));
                }
                assert_eq!(fixture.feature_types[0].schema, original_schema);
                assert_eq!(feature.values["name"], Value::String("road & river".into()));
            }
        }
    }

    #[test]
    fn generated_gml_supplementary_characters_follow_reference_without_changing_json_or_source() {
        let mut fixture = catalog();
        let text = "서울 café 😀 & <끝>\r𐐀";
        let feature = Feature {
            id: "roads.1".into(),
            values: BTreeMap::from([
                (
                    "geom".into(),
                    Value::Geometry(Geometry::Point(Some(Coordinate::xy(1.0, 2.0)))),
                ),
                ("name".into(), Value::String(text.into())),
            ]),
        };
        for version in ["1.0.0", "1.1.0", "2.0.0"] {
            for profile in [
                SchemaEncodingProfile::GeoServerSimpleFeatures,
                SchemaEncodingProfile::ExplicitApplicationSchema,
            ] {
                fixture.feature_types[0].schema_encoding = profile;
                let request =
                    format!("SERVICE=WFS&REQUEST=GetFeature&VERSION={version}&TYPENAME=demo:roads");
                let mut plan = plan_get_feature(&context(request.as_bytes()), 10).unwrap();
                bind_get_feature_namespace(&mut plan, &fixture).unwrap();
                let body = serialize_gml(
                    &plan,
                    &fixture.feature_types[0].schema,
                    std::slice::from_ref(&feature),
                    8192,
                )
                .unwrap()
                .body;
                let xml = String::from_utf8(body).unwrap();
                let expected = if profile == SchemaEncodingProfile::GeoServerSimpleFeatures {
                    "서울 café  &amp; &lt;끝&gt;&#13;"
                } else {
                    "서울 café 😀 &amp; &lt;끝&gt;&#13;𐐀"
                };
                assert!(xml.contains(expected), "{version}: {xml}");
                let json = serialize_geojson(
                    &plan,
                    &fixture.feature_types[0].schema,
                    std::slice::from_ref(&feature),
                    1,
                    8192,
                )
                .unwrap();
                let document: serde_json::Value = serde_json::from_slice(&json.body).unwrap();
                assert_eq!(document["features"][0]["properties"]["name"], text);
                assert_eq!(feature.values["name"], Value::String(text.into()));
            }
        }
    }

    #[test]
    fn generated_geojson_null_literal_preserves_original_values_and_explicit_profiles() {
        let mut fixture = catalog();
        for profile in [
            SchemaEncodingProfile::GeoServerSimpleFeatures,
            SchemaEncodingProfile::ExplicitApplicationSchema,
        ] {
            fixture.feature_types[0].schema_encoding = profile;
            let mut plan=plan_get_feature(&context(b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=demo:roads&OUTPUTFORMAT=application/json"),10).unwrap();
            bind_get_feature_namespace(&mut plan, &fixture).unwrap();
            for text in ["null", "NULL", " null", "null ", "true", "0"] {
                let feature = Feature {
                    id: "roads.1".into(),
                    values: BTreeMap::from([
                        (
                            "geom".into(),
                            Value::Geometry(Geometry::Point(Some(Coordinate::xy(1.0, 2.0)))),
                        ),
                        ("name".into(), Value::String(text.into())),
                    ]),
                };
                let response = serialize_geojson(
                    &plan,
                    &fixture.feature_types[0].schema,
                    std::slice::from_ref(&feature),
                    1,
                    8192,
                )
                .unwrap();
                let document: serde_json::Value = serde_json::from_slice(&response.body).unwrap();
                let name = &document["features"][0]["properties"]["name"];
                if profile == SchemaEncodingProfile::GeoServerSimpleFeatures && text == "null" {
                    assert!(name.is_null());
                } else {
                    assert_eq!(name.as_str(), Some(text));
                }
                assert_eq!(feature.values["name"], Value::String(text.into()));
                if text == "null" {
                    let response = serialize_gml(
                        &plan,
                        &fixture.feature_types[0].schema,
                        std::slice::from_ref(&feature),
                        8192,
                    )
                    .unwrap();
                    let expected = if profile == SchemaEncodingProfile::GeoServerSimpleFeatures {
                        "<gml:name>null</gml:name>"
                    } else {
                        "<demo:name>null</demo:name>"
                    };
                    assert!(String::from_utf8(response.body).unwrap().contains(expected));
                }
            }
        }
    }

    #[test]
    fn describes_default_and_selected_types_with_safe_schema() {
        let mut described_catalog = catalog();
        described_catalog.feature_types[0]
            .schema_type_hints
            .insert("geom".to_owned(), SchemaTypeHint::MultiCurve);
        let response = describe_feature_type(
            &context(b"SERVICE=WFS&REQUEST=DescribeFeatureType&VERSION=2.0.0"),
            &described_catalog,
            "https://example.invalid/wfs",
            64 * 1024,
        )
        .unwrap();
        let xml = String::from_utf8(response).unwrap();
        assert!(xml.contains("targetNamespace=\"urn:demo&amp;roads\""));
        assert!(xml.contains("name=\"roads\""));
        assert!(xml.contains(
            "name=\"geom\" type=\"gml:MultiCurvePropertyType\" maxOccurs=\"1\" minOccurs=\"1\" nillable=\"false\""
        ));
        assert!(xml.contains(
            "name=\"name\" type=\"xsd:string\" maxOccurs=\"1\" minOccurs=\"0\" nillable=\"true\""
        ));
        for (version, schema_location) in [
            (
                "1.1.0",
                "https://example.invalid/schemas/gml/3.1.1/base/gml.xsd",
            ),
            (
                "1.0.0",
                "https://example.invalid/schemas/gml/2.1.2/feature.xsd",
            ),
        ] {
            let request = format!(
                "SERVICE=WFS&REQUEST=DescribeFeatureType&VERSION={version}&TYPENAME=demo:roads"
            );
            let response = describe_feature_type(
                &context(request.as_bytes()),
                &described_catalog,
                "https://example.invalid/wfs",
                64 * 1024,
            )
            .unwrap();
            let xml = String::from_utf8(response).unwrap();
            assert!(xml.contains("xmlns:gml=\"http://www.opengis.net/gml\""));
            assert!(xml.contains(schema_location));
            assert!(xml.contains("substitutionGroup=\"gml:_Feature\""));
            assert!(xml.contains("type=\"gml:MultiLineStringPropertyType\""));
            assert!(xml.contains(
                "name=\"name\" type=\"xsd:string\" maxOccurs=\"1\" minOccurs=\"0\" nillable=\"true\""
            ));
            assert_eq!(
                describe_feature_type_media_type(&context(request.as_bytes())).unwrap(),
                "text/xml"
            );
        }
        assert_eq!(
            describe_feature_type(
                &context(b"SERVICE=WFS&REQUEST=DescribeFeatureType&TYPENAMES=demo:missing"),
                &catalog(),
                "https://example.invalid/wfs",
                64 * 1024,
            ),
            Err(WfsError::InvalidParameter("DescribeFeatureType"))
        );
        assert_eq!(
            describe_feature_type(
                &context(b"SERVICE=WFS&REQUEST=DescribeFeatureType"),
                &catalog(),
                "https://example.invalid/wfs",
                10,
            ),
            Err(WfsError::OutputLimit)
        );
    }

    #[test]
    fn describes_precise_curve_and_surface_property_hints() {
        assert_eq!(
            xsd_type(DataType::Geometry, Some(SchemaTypeHint::Curve)),
            "gml:CurvePropertyType"
        );
        assert_eq!(
            xsd_type(DataType::Geometry, Some(SchemaTypeHint::Surface)),
            "gml:SurfacePropertyType"
        );
    }

    #[test]
    fn wfs_100_enforces_schema_and_feature_output_formats() {
        let supported = context(
            b"SERVICE=WFS&REQUEST=DescribeFeatureType&VERSION=1.0.0&TYPENAME=demo%3Aroads&OUTPUTFORMAT=XMLSCHEMA",
        );
        assert!(
            describe_feature_type(
                &supported,
                &catalog(),
                "https://example.invalid/wfs",
                64 * 1024,
            )
            .is_ok()
        );

        let unsupported = context(
            b"SERVICE=WFS&REQUEST=DescribeFeatureType&VERSION=1.0.0&TYPENAME=demo%3Aroads&OUTPUTFORMAT=DUMMYFORMAT",
        );
        assert_eq!(
            describe_feature_type(
                &unsupported,
                &catalog(),
                "https://example.invalid/wfs",
                64 * 1024,
            ),
            Err(WfsError::InvalidParameter("OUTPUTFORMAT"))
        );

        for version in ["1.0.0", "1.1.0"] {
            let request = format!(
                "SERVICE=WFS&REQUEST=GetFeature&VERSION={version}&TYPENAME=demo%3Aroads&OUTPUTFORMAT=DUMMYFORMAT"
            );
            assert_eq!(
                plan_get_feature(&context(request.as_bytes()), 100),
                Err(WfsError::InvalidParameter("OUTPUTFORMAT"))
            );
        }
    }

    #[test]
    fn default_description_imports_each_configured_feature_namespace() {
        let mut catalog = catalog();
        catalog.namespace_imports = vec![NamespaceImport {
            prefix: "demo".to_owned(),
            namespace_uri: "urn:demo&roads".to_owned(),
            type_names: vec!["demo:roads".to_owned()],
        }];
        let response = describe_feature_type(
            &context(b"SERVICE=WFS&REQUEST=DescribeFeatureType&VERSION=2.0.0"),
            &catalog,
            "https://example.invalid/wfs",
            64 * 1024,
        )
        .unwrap();
        let xml = String::from_utf8(response).unwrap();
        assert!(xml.contains("xmlns:demo=\"urn:demo&amp;roads\""));
        assert!(xml.contains("<xsd:import namespace=\"urn:demo&amp;roads\""));
        assert!(xml.contains("typeName=demo%3Aroads"));
    }

    #[test]
    fn describes_selected_types_across_namespaces_with_versioned_imports() {
        let mut catalog = catalog();
        let mut branches = catalog.feature_types[0].clone();
        branches.name = "aux:branches".to_owned();
        branches.title = "Branches".to_owned();
        branches.namespace_uri = "urn:aux/branches".to_owned();
        branches.schema.name = "branches".to_owned();
        catalog.feature_types.push(branches);

        for (version, has_output_format) in [("1.0.0", false), ("1.1.0", false), ("2.0.0", true)] {
            let request = format!(
                "SERVICE=WFS&REQUEST=DescribeFeatureType&VERSION={version}&TYPENAMES=demo:roads,aux:branches"
            );
            let response = describe_feature_type(
                &context(request.as_bytes()),
                &catalog,
                "https://example.invalid/wfs?tenant=safe",
                64 * 1024,
            )
            .unwrap();
            let xml = String::from_utf8(response).unwrap();
            assert_eq!(xml.matches("<xsd:import namespace=").count(), 2);
            assert_eq!(
                xml.contains(&format!(
                    " targetNamespace=\"{WFS20_SCHEMA_WRAPPER_NAMESPACE}\""
                )),
                version == "2.0.0"
            );
            assert!(xml.contains("xmlns:demo=\"urn:demo&amp;roads\""));
            assert!(xml.contains("xmlns:aux=\"urn:aux/branches\""));
            assert!(xml.contains(&format!("version={version}")));
            assert!(xml.contains("typeName=demo%3Aroads"));
            assert!(xml.contains("typeName=aux%3Abranches"));
            assert_eq!(
                xml.contains("outputFormat=application%2Fgml%2Bxml%3B%20version%3D3.2"),
                has_output_format
            );
            assert!(xml.contains("tenant=safe&amp;request=DescribeFeatureType"));
        }

        let both = b"SERVICE=WFS&REQUEST=DescribeFeatureType&VERSION=2.0.0&TYPENAME=demo:roads&TYPENAMES=demo:roads";
        assert!(
            describe_feature_type(
                &context(both),
                &catalog,
                "https://example.invalid/wfs",
                64 * 1024
            )
            .is_ok()
        );
        for request in [
            b"SERVICE=WFS&REQUEST=DescribeFeatureType&TYPENAME=demo:roads&TYPENAMES=aux:branches"
                .as_slice(),
            b"SERVICE=WFS&REQUEST=DescribeFeatureType&TYPENAME=demo:roads&TYPENAME=aux:branches"
                .as_slice(),
            b"SERVICE=WFS&REQUEST=DescribeFeatureType&TYPENAMES=demo:roads,demo:roads".as_slice(),
            b"SERVICE=WFS&REQUEST=DescribeFeatureType&TYPENAMES=demo:roads,".as_slice(),
        ] {
            assert!(
                describe_feature_type(
                    &context(request),
                    &catalog,
                    "https://example.invalid/wfs",
                    64 * 1024,
                )
                .is_err()
            );
        }
        assert_eq!(
            describe_feature_type(
                &context(
                    b"SERVICE=WFS&REQUEST=DescribeFeatureType&TYPENAMES=demo:roads,aux:branches"
                ),
                &catalog,
                "https://example.invalid/wfs",
                64,
            ),
            Err(WfsError::OutputLimit)
        );
    }

    #[test]
    fn parses_describe_feature_type_xml_type_name_list() {
        let xml = br#"<wfs:DescribeFeatureType xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:demo="urn:demo&amp;roads" xmlns:aux="urn:aux/branches" service="WFS" version="2.0.0"><wfs:TypeName>demo:roads</wfs:TypeName><wfs:TypeName>aux:branches</wfs:TypeName></wfs:DescribeFeatureType>"#;
        let parsed = request_context_from_xml("describe-xml".to_owned(), xml, 4096).unwrap();
        assert_eq!(
            parsed.parameters.first("TYPENAMES"),
            Some("demo:roads,aux:branches")
        );
        assert_eq!(parsed.operation, "DescribeFeatureType");

        let repeated_empty = br#"<wfs:DescribeFeatureType xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0"><wfs:TypeName>demo:roads</wfs:TypeName><wfs:TypeName/></wfs:DescribeFeatureType>"#;
        assert!(
            request_context_from_xml("describe-empty".to_owned(), repeated_empty, 4096).is_err()
        );
    }

    #[test]
    fn abstracts_may_have_several_lines() {
        let mut lines = catalog();
        lines.abstract_text = "one\r\n\ttwo".to_owned();
        lines.feature_types[0].abstract_text = Some("one\r\n\ttwo".to_owned());
        assert_eq!(lines.validate(), Ok(()));
        lines.feature_types[0].abstract_text = Some("one\u{1}two".to_owned());
        assert_eq!(lines.validate(), Err(WfsError::InvalidCatalog));
    }

    #[test]
    fn rejects_catalog_names_that_cannot_form_safe_schema_qnames() {
        for invalid_name in ["1bad:roads", "demo:bad:name", "demo:-roads"] {
            let mut invalid = catalog();
            invalid.feature_types[0].name = invalid_name.to_owned();
            assert_eq!(invalid.validate(), Err(WfsError::InvalidCatalog));
        }

        let mut invalid_attribute = catalog();
        invalid_attribute.feature_types[0].schema.attributes[0].name = "1geom".to_owned();
        assert_eq!(invalid_attribute.validate(), Err(WfsError::InvalidCatalog));

        let mut reserved_import = catalog();
        reserved_import.namespace_imports = vec![NamespaceImport {
            prefix: "XSD".to_owned(),
            namespace_uri: "urn:unsafe".to_owned(),
            type_names: vec!["XSD:roads".to_owned()],
        }];
        assert_eq!(reserved_import.validate(), Err(WfsError::InvalidCatalog));
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn plans_typed_get_feature_parameters_and_axis_order() {
        let plan = plan_get_feature(
            &context(b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=demo:roads&CQL_FILTER=name%3D%27Main%27&SRSNAME=EPSG%3A3857&SORTBY=name%20D&STARTINDEX=2&COUNT=5&OUTPUTFORMAT=application/json"),
            100,
        )
        .unwrap();
        assert_eq!(plan.type_name, "demo:roads");
        assert!(plan.filter.is_some());
        assert_eq!(plan.offset, 2);
        assert_eq!(plan.limit, Some(5));
        assert_eq!(plan.output_format, FeatureOutputFormat::GeoJson);
        assert_eq!(plan.output_crs, Some(tastegeo_crs::CrsId::Epsg(3857)));
        assert!(plan.bbox.is_none());
        let spatial = plan_get_feature(
            &context(b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=demo:roads&BBOX=126,37,127,38,EPSG:4326"),
            100,
        ).unwrap();
        assert_eq!(
            spatial.bbox.unwrap().0,
            Envelope::new(126.0, 37.0, 127.0, 38.0)
        );
        assert_eq!(plan.sort[0].direction, SortDirection::Descending);
        let legacy = plan_get_feature(
            &context(b"SERVICE=WFS&REQUEST=GetFeature&VERSION=1.0.0&TYPENAME=demo:roads&BBOX=126,37,127,38,EPSG:4326"),
            100,
        )
        .unwrap();
        assert_eq!(
            legacy.bbox.unwrap().0,
            Envelope::new(126.0, 37.0, 127.0, 38.0)
        );
        assert_eq!(
            plan_get_feature(
                &context(b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0"),
                100,
            ),
            Err(WfsError::InvalidParameter("TYPENAMES"))
        );

        let negative_paging = plan_get_feature(
            &context(b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=demo:roads&STARTINDEX=-1&COUNT=-1"),
            100,
        )
        .unwrap();
        assert_eq!(negative_paging.offset, 0);
        assert_eq!(negative_paging.limit, None);
        assert_eq!(
            plan_get_feature(
                &context(
                    b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=demo:roads&COUNT=--1"
                ),
                100,
            ),
            Err(WfsError::InvalidParameter("COUNT"))
        );

        let resolve_none = plan_get_feature(
            &context(
                b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=demo:roads&RESOLVE=none",
            ),
            100,
        )
        .unwrap();
        assert_eq!(resolve_none.type_name, "demo:roads");
        let resolve_local = plan_get_feature(
            &context(
                b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=demo:roads&RESOLVE=local",
            ),
            100,
        )
        .unwrap();
        assert_eq!(resolve_local.type_name, "demo:roads");
        let semicolon = plan_get_feature(
            &context(b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=demo:roads&OUTPUTFORMAT=csv&FORMAT_OPTIONS=CSVSEPARATOR%3Asemicolon"),
            100,
        )
        .unwrap();
        assert_eq!(semicolon.csv_separator, ';');
        for query in [
            b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=demo:roads&RESOLVE=all"
                .as_slice(),
            b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=demo:roads&RESOLVEDEPTH=1"
                .as_slice(),
            b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=demo:roads&RESOLVETIMEOUT=30"
                .as_slice(),
            b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=demo:roads&OUTPUTFORMAT=csv&FORMAT_OPTIONS=CSVSEPARATOR%3A%22"
                .as_slice(),
        ] {
            assert!(plan_get_feature(&context(query), 100).is_err());
        }
        // Options that do not apply are passed over, and `;` ends an option.
        for (query, separator) in [
            ("FORMAT_OPTIONS=CSVSEPARATOR%3Asemicolon", ','),
            ("OUTPUTFORMAT=csv&FORMAT_OPTIONS=filename:a.csv", ','),
            (
                "OUTPUTFORMAT=csv&FORMAT_OPTIONS=x:y;csvSeparator:%7C;charset:UTF-8",
                '|',
            ),
            ("OUTPUTFORMAT=csv&FORMAT_OPTIONS=csvSeparator:;", ';'),
            (
                "OUTPUTFORMAT=text/xml;%20subtype=gml/3.1.1&PROPERTYNAME=(name)",
                ',',
            ),
        ] {
            let query = format!(
                "SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=demo:roads&{query}"
            );
            let plan = plan_get_feature(&context(query.as_bytes()), 100).unwrap();
            assert_eq!(plan.csv_separator, separator, "{query}");
        }
    }

    #[test]
    fn accepts_the_fixed_xml_namespace_binding_emitted_by_the_wfs20_suite() {
        let suite_context = context(
            b"SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&COUNT=25&TYPENAMES=ns64%3Apostgis_fixture&NAMESPACES=xmlns%28xml%2Chttp%3A%2F%2Fwww.w3.org%2FXML%2F1998%2Fnamespace%29%2Cxmlns%28ns64%2Curn%3Atastegeo%3Adiff%29%2Cxmlns%28wfs%2Chttp%3A%2F%2Fwww.opengis.net%2Fwfs%2F2.0%29",
        );
        let bindings = parse_kvp_namespace_bindings(&suite_context).unwrap();
        assert_eq!(bindings.len(), 3);
        assert_eq!(
            request_namespace_for_prefix(&suite_context, "ns64").unwrap(),
            Some("urn:tastegeo:diff".to_owned())
        );

        let spoofed = context(
            b"SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES=ns64%3Apostgis_fixture&NAMESPACES=xmlns%28xml%2Curn%3Aspoofed%29%2Cxmlns%28ns64%2Curn%3Atastegeo%3Adiff%29",
        );
        assert_eq!(
            parse_kvp_namespace_bindings(&spoofed),
            Err(WfsError::InvalidParameter("NAMESPACES"))
        );
    }

    #[test]
    fn plans_bounded_nested_kvp_queries_with_geoserver_alignment() {
        let plan = plan_get_feature_query_set(
            &context(b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=%28demo%3Aroads%29%28demo%3Alakes%29&PROPERTYNAME=%28name%2Cid%29%28title%29&CQL_FILTER=name%3D%27A%3BB%27%3Bdepth%3E3&SORTBY=%28name%20D%29%28depth%20A%29&SRSNAME=%28EPSG%3A3857%29%28EPSG%3A4326%29&STARTINDEX=2&COUNT=5&OUTPUTFORMAT=application%2Fjson"),
            100,
        )
        .unwrap();
        assert_eq!(plan.offset, 2);
        assert_eq!(plan.limit, Some(5));
        assert_eq!(plan.output_format, FeatureOutputFormat::GeoJson);
        assert_eq!(plan.queries.len(), 2);
        assert_eq!(plan.queries[0].type_name, "demo:roads");
        assert_eq!(
            plan.queries[0].output_crs,
            Some(tastegeo_crs::CrsId::Epsg(3857))
        );
        assert_eq!(
            plan.queries[0].properties.as_deref(),
            Some(["name".to_owned(), "id".to_owned()].as_slice())
        );
        assert_eq!(plan.queries[0].sort[0].direction, SortDirection::Descending);
        assert_eq!(plan.queries[1].type_name, "demo:lakes");
        assert_eq!(
            plan.queries[1].output_crs,
            Some(tastegeo_crs::CrsId::Epsg(4326))
        );
        assert_eq!(
            plan.queries[1].properties.as_deref(),
            Some(["title".to_owned()].as_slice())
        );
        assert_eq!(plan.queries[1].sort[0].direction, SortDirection::Ascending);
        assert!(plan.queries.iter().all(|query| {
            query.offset == 0
                && query.limit.is_none()
                && query.filter.is_some()
                && query.output_format == FeatureOutputFormat::GeoJson
        }));

        let replicated = plan_get_feature_query_set(
            &context(b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=%28demo%3Aroads%29%28demo%3Alakes%29&PROPERTYNAME=name&CQL_FILTER=name%3D%27Main%27"),
            100,
        )
        .unwrap();
        assert!(replicated.queries.iter().all(|query| {
            query.properties.as_deref() == Some(["name".to_owned()].as_slice())
                && query.filter.is_some()
        }));
    }

    #[test]
    fn plans_standard_filter_kvp_for_single_and_grouped_queries() {
        let name_filter = r#"<fes:Filter xmlns:fes="http://www.opengis.net/fes/2.0"><fes:PropertyIsEqualTo><fes:ValueReference>name</fes:ValueReference><fes:Literal>Main)(Road</fes:Literal></fes:PropertyIsEqualTo></fes:Filter>"#;
        let mut single = form_urlencoded::Serializer::new(String::new());
        single
            .append_pair("SERVICE", "WFS")
            .append_pair("REQUEST", "GetFeature")
            .append_pair("VERSION", "2.0.0")
            .append_pair("TYPENAMES", "demo:roads")
            .append_pair("FILTER", name_filter);
        let single = plan_get_feature(&context(single.finish().as_bytes()), 100).unwrap();
        assert!(single.filter.is_some());

        let resource_filter = r#"<fes:Filter xmlns:fes="http://www.opengis.net/fes/2.0"><fes:ResourceId rid="roads.1" previousRid="roads.0" version="LAST"/></fes:Filter>"#;
        let mut resource = form_urlencoded::Serializer::new(String::new());
        resource
            .append_pair("SERVICE", "WFS")
            .append_pair("REQUEST", "GetFeature")
            .append_pair("VERSION", "2.0.0")
            .append_pair("TYPENAMES", "demo:roads")
            .append_pair("FILTER", resource_filter);
        let resource = plan_get_feature(&context(resource.finish().as_bytes()), 100).unwrap();
        assert_eq!(
            resource.filter,
            Some(Expression::ResourceId("roads.1".to_owned()))
        );

        let legacy_filter = r#"<ogc:Filter xmlns:ogc="http://www.opengis.net/ogc"><ogc:FeatureId fid="roads.1"/><ogc:FeatureId fid="roads.2"/></ogc:Filter>"#;
        for version in ["1.0.0", "1.1.0"] {
            let mut legacy = form_urlencoded::Serializer::new(String::new());
            legacy
                .append_pair("SERVICE", "WFS")
                .append_pair("REQUEST", "GetFeature")
                .append_pair("VERSION", version)
                .append_pair("TYPENAME", "demo:roads")
                .append_pair("FILTER", legacy_filter);
            let legacy = plan_get_feature(&context(legacy.finish().as_bytes()), 100).unwrap();
            assert!(matches!(
                legacy.filter,
                Some(Expression::Or(children)) if children.len() == 2
            ));
        }

        let depth_filter = r#"<fes:Filter xmlns:fes="http://www.opengis.net/fes/2.0"><fes:PropertyIsGreaterThan><fes:ValueReference>depth</fes:ValueReference><fes:Literal>3</fes:Literal></fes:PropertyIsGreaterThan></fes:Filter>"#;
        let mut grouped = form_urlencoded::Serializer::new(String::new());
        grouped
            .append_pair("SERVICE", "WFS")
            .append_pair("REQUEST", "GetFeature")
            .append_pair("VERSION", "2.0.0")
            .append_pair("TYPENAMES", "(demo:roads)(demo:lakes)")
            .append_pair("FILTER", &format!("({name_filter})({depth_filter})"));
        let grouped =
            plan_get_feature_query_set(&context(grouped.finish().as_bytes()), 100).unwrap();
        assert_eq!(grouped.queries.len(), 2);
        assert!(grouped.queries.iter().all(|query| query.filter.is_some()));

        let mut malformed_group = form_urlencoded::Serializer::new(String::new());
        malformed_group
            .append_pair("SERVICE", "WFS")
            .append_pair("REQUEST", "GetFeature")
            .append_pair("VERSION", "2.0.0")
            .append_pair("TYPENAMES", "(demo:roads)(demo:lakes)")
            .append_pair("FILTER", &format!("({name_filter})({depth_filter}"));
        assert_eq!(
            plan_get_feature_query_set(&context(malformed_group.finish().as_bytes()), 100),
            Err(WfsError::InvalidParameter("FILTER"))
        );

        for conflicting in [("CQL_FILTER", "name='Main'"), ("FILTER_XML", name_filter)] {
            let mut query = form_urlencoded::Serializer::new(String::new());
            query
                .append_pair("SERVICE", "WFS")
                .append_pair("REQUEST", "GetFeature")
                .append_pair("VERSION", "2.0.0")
                .append_pair("TYPENAMES", "demo:roads")
                .append_pair("FILTER", name_filter)
                .append_pair(conflicting.0, conflicting.1);
            assert_eq!(
                plan_get_feature(&context(query.finish().as_bytes()), 100),
                Err(if conflicting.0 == "CQL_FILTER" {
                    WfsError::ConflictingSelectors {
                        first: "filter",
                        second: "cql_filter",
                        operation: "GetFeature",
                    }
                } else {
                    WfsError::InvalidParameter("FILTER")
                })
            );
        }
    }

    #[test]
    fn nested_kvp_query_planner_rejects_joins_misalignment_and_unsafe_shapes() {
        for query in [
            "SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=%28demo%3Aroads%2Cdemo%3Alakes%29",
            "SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=%28demo%3Aroads%29%28demo%3Alakes%29&PROPERTYNAME=%28a%29%28b%29%28c%29",
            "SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=%28demo%3Aroads%29oops%28demo%3Alakes%29",
            "SERVICE=WFS&REQUEST=GetFeature&VERSION=1.1.0&TYPENAMES=%28demo%3Aroads%29%28demo%3Alakes%29",
            "SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=%28demo%3Aroads%29%28demo%3Alakes%29&CQL_FILTER=name%3D%27unterminated",
        ] {
            assert!(
                plan_get_feature_query_set(&context(query.as_bytes()), 100).is_err(),
                "unexpectedly accepted {query}"
            );
        }

        let mut groups = String::new();
        for index in 0..33 {
            write!(groups, "(demo:layer{index})").expect("writing to String cannot fail");
        }
        let query = form_urlencoded::Serializer::new(String::new())
            .append_pair("SERVICE", "WFS")
            .append_pair("REQUEST", "GetFeature")
            .append_pair("VERSION", "2.0.0")
            .append_pair("TYPENAMES", &groups)
            .finish();
        assert!(plan_get_feature_query_set(&context(query.as_bytes()), 100).is_err());
    }

    fn join_catalog() -> WfsCatalog {
        let mut catalog = catalog();
        catalog.feature_types[0]
            .schema
            .attributes
            .push(AttributeDescriptor {
                name: "opened".into(),
                data_type: DataType::DateTime,
                nullable: false,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            });
        let mut lakes = catalog.feature_types[0].clone();
        lakes.name = "water:lakes".into();
        lakes.title = "Lakes".into();
        lakes.namespace_uri = "urn:water".into();
        lakes.schema.name = "lakes".into();
        catalog.feature_types.push(lakes);
        catalog
    }

    fn join_request(result_type: &str) -> RequestContext {
        join_request_options(result_type, None, None)
    }

    fn join_request_format(result_type: &str, output_format: Option<&str>) -> RequestContext {
        join_request_options(result_type, output_format, None)
    }

    fn join_request_options(
        result_type: &str,
        output_format: Option<&str>,
        format_options: Option<&str>,
    ) -> RequestContext {
        let filter = "<fes:Filter xmlns:fes=\"http://www.opengis.net/fes/2.0\" xmlns:gml=\"http://www.opengis.net/gml/3.2\"><fes:And><fes:Intersects><fes:ValueReference>r/geom</fes:ValueReference><fes:ValueReference>l/geom</fes:ValueReference></fes:Intersects><fes:PropertyIsEqualTo><fes:ValueReference>r/name</fes:ValueReference><fes:ValueReference>l/name</fes:ValueReference></fes:PropertyIsEqualTo><fes:TEquals><fes:ValueReference>r/opened</fes:ValueReference><fes:ValueReference>l/opened</fes:ValueReference></fes:TEquals><fes:PropertyIsEqualTo><fes:ValueReference>r/name</fes:ValueReference><fes:Literal>shared</fes:Literal></fes:PropertyIsEqualTo><fes:Intersects><fes:ValueReference>l/geom</fes:ValueReference><gml:Point srsName=\"EPSG:4326\"><gml:pos>127 37</gml:pos></gml:Point></fes:Intersects></fes:And></fes:Filter>";
        let mut serializer = form_urlencoded::Serializer::new(String::new());
        serializer
            .append_pair("SERVICE", "WFS")
            .append_pair("REQUEST", "GetFeature")
            .append_pair("VERSION", "2.0.0")
            .append_pair("TYPENAMES", "demo:roads,water:lakes")
            .append_pair("ALIASES", "r,l")
            .append_pair("FILTER", filter)
            .append_pair("PROPERTYNAME", "r/name,l/geom")
            .append_pair("SRSNAME", "EPSG:3857")
            .append_pair("SORTBY", "r/name D")
            .append_pair("STARTINDEX", "1")
            .append_pair("COUNT", "4")
            .append_pair("RESULTTYPE", result_type);
        if let Some(output_format) = output_format {
            serializer.append_pair("OUTPUTFORMAT", output_format);
        }
        if let Some(format_options) = format_options {
            serializer.append_pair("FORMAT_OPTIONS", format_options);
        }
        let query = serializer.finish();
        context(query.as_bytes())
    }

    #[test]
    fn plans_bounded_scalar_and_spatial_join() {
        let plan = plan_get_feature_join(&join_request("results"), &join_catalog(), 3).unwrap();
        assert_eq!(plan.query.sources.len(), 2);
        assert_eq!(plan.query.sources[0].alias, "r");
        assert_eq!(plan.query.sources[1].type_name, "water:lakes");
        assert_eq!(plan.query.offset, 1);
        assert_eq!(plan.query.limit, Some(3));
        assert_eq!(plan.output_crs, Some(tastegeo_crs::CrsId::Epsg(3857)));
        assert_eq!(plan.output_format, FeatureOutputFormat::Gml);
        assert_eq!(plan.query.sources[0].properties, Some(vec!["name".into()]));
        assert_eq!(plan.query.sources[1].properties, Some(vec!["geom".into()]));
        assert_eq!(plan.namespaces.len(), 2);
        assert!(
            matches!(plan.query.predicate, JoinPredicate::And(ref predicates) if predicates.len() == 5 && matches!(predicates[2], JoinPredicate::Temporal { relation: TemporalRelation::Equals, .. }) && matches!(predicates[3], JoinPredicate::CompareLiteral { .. }) && matches!(predicates[4], JoinPredicate::SpatialLiteral { .. }))
        );

        let legacy = form_urlencoded::Serializer::new(String::new())
            .append_pair("SERVICE", "WFS")
            .append_pair("REQUEST", "GetFeature")
            .append_pair("VERSION", "1.1.0")
            .append_pair("TYPENAMES", "demo:roads,water:lakes")
            .append_pair("ALIASES", "r,l")
            .append_pair("FILTER", "<Filter/>")
            .finish();
        assert!(plan_get_feature_join(&context(legacy.as_bytes()), &join_catalog(), 3).is_err());

        let self_filter = "<fes:Filter xmlns:fes=\"http://www.opengis.net/fes/2.0\"><fes:PropertyIsEqualTo><fes:ValueReference>demo:roads/name</fes:ValueReference><fes:ValueReference>demo:roads/name</fes:ValueReference></fes:PropertyIsEqualTo></fes:Filter>";
        let self_query = form_urlencoded::Serializer::new(String::new())
            .append_pair("SERVICE", "WFS")
            .append_pair("REQUEST", "GetFeature")
            .append_pair("VERSION", "2.0.0")
            .append_pair("TYPENAMES", "demo:roads,demo:roads")
            .append_pair("FILTER", self_filter)
            .finish();
        let self_plan =
            plan_get_feature_join(&context(self_query.as_bytes()), &join_catalog(), 10).unwrap();
        assert_eq!(self_plan.query.sources[0].alias, "_join0");
        assert_eq!(self_plan.query.sources[1].alias, "_join1");
        assert!(matches!(
            self_plan.query.predicate,
            JoinPredicate::Compare { ref left, ref right, .. }
                if left.source == "_join0" && right.source == "_join1"
        ));

        let qname_self_join = br#"<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:fes="http://www.opengis.net/fes/2.0" service="WFS" version="2.0.2"><wfs:Query xmlns:alternate="urn:demo&amp;roads" typeNames="alternate:roads alternate:roads"><fes:Filter><fes:Intersects><fes:ValueReference>alternate:roads/alternate:geom</fes:ValueReference><fes:ValueReference>alternate:roads/alternate:geom</fes:ValueReference></fes:Intersects></fes:Filter></wfs:Query></wfs:GetFeature>"#;
        let qname_self_join =
            request_context_from_xml("xml-qname-self-join".into(), qname_self_join, 16 * 1024)
                .unwrap();
        let qname_self_plan = plan_get_feature_join(&qname_self_join, &join_catalog(), 10).unwrap();
        assert_eq!(qname_self_plan.query.sources[0].alias, "_join0");
        assert_eq!(qname_self_plan.query.sources[1].alias, "_join1");

        let mixed_name_filter = "<fes:Filter xmlns:fes=\"http://www.opengis.net/fes/2.0\"><fes:PropertyIsEqualTo><fes:ValueReference>r/demo:name</fes:ValueReference><fes:ValueReference>l/demo:name</fes:ValueReference></fes:PropertyIsEqualTo></fes:Filter>";
        let mixed_name_query = form_urlencoded::Serializer::new(String::new())
            .append_pair("SERVICE", "WFS")
            .append_pair("REQUEST", "GetFeature")
            .append_pair("VERSION", "2.0.0")
            .append_pair("TYPENAMES", "demo:roads,roads")
            .append_pair("ALIASES", "r,l")
            .append_pair("FILTER", mixed_name_filter)
            .finish();
        let mixed_name_plan =
            plan_get_feature_join(&context(mixed_name_query.as_bytes()), &join_catalog(), 10)
                .unwrap();
        assert!(
            mixed_name_plan
                .query
                .sources
                .iter()
                .all(|source| source.type_name == "demo:roads")
        );
    }

    #[test]
    fn self_join_canonicalizes_namespace_equivalent_source_prefixes() {
        let xml = br#"<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:fes="http://www.opengis.net/fes/2.0" xmlns:value="urn:demo&amp;roads" service="WFS" version="2.0.2"><wfs:Query xmlns:left="urn:demo&amp;roads" xmlns:right="urn:demo&amp;roads" typeNames="left:roads right:roads"><fes:Filter><fes:Intersects><fes:ValueReference>value:roads/value:surfaceProperty</fes:ValueReference><fes:ValueReference>value:roads/value:curveProperty</fes:ValueReference></fes:Intersects></fes:Filter></wfs:Query></wfs:GetFeature>"#;
        let context =
            request_context_from_xml("xml-alternate-prefix-self-join".into(), xml, 16 * 1024)
                .unwrap();
        let mut catalog = join_catalog();
        catalog.feature_types[0].schema.attributes.extend([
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
        let plan = plan_get_feature_join(&context, &catalog, 10).unwrap();
        assert!(matches!(
            plan.query.predicate,
            JoinPredicate::Spatial { ref left, ref right, .. }
                if left.source == "_join0"
                    && left.property == "surfaceProperty"
                    && right.source == "_join1"
                    && right.property == "curveProperty"
        ));
    }

    #[test]
    fn join_public_schema_accepts_declared_projection_and_nullability_metadata() {
        let mut store_schema = join_catalog().feature_types[0].schema.clone();
        store_schema.name = "demo:roads".into();
        store_schema.attributes.push(AttributeDescriptor {
            name: "native_only".into(),
            data_type: DataType::String,
            nullable: true,
            write_mode: tastegeo_datastore_api::AttributeWriteMode::Defaulted,
        });
        let mut public_schema = store_schema.clone();
        public_schema
            .attributes
            .retain(|attribute| attribute.name != "native_only");
        public_schema.attributes[0].nullable = !public_schema.attributes[0].nullable;
        assert!(join_store_schema_satisfies_public_contract(
            &store_schema,
            &public_schema
        ));

        public_schema.attributes[0].data_type = DataType::Boolean;
        assert!(!join_store_schema_satisfies_public_contract(
            &store_schema,
            &public_schema
        ));
    }

    #[test]
    fn xml_post_preserves_join_type_names_aliases_and_filter() {
        let xml = br#"<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:fes="http://www.opengis.net/fes/2.0" service="WFS" version="2.0.0"><wfs:Query typeNames="demo:roads water:lakes" aliases="r l"><fes:Filter><fes:Intersects><fes:ValueReference>r/geom</fes:ValueReference><fes:ValueReference>l/geom</fes:ValueReference></fes:Intersects></fes:Filter></wfs:Query></wfs:GetFeature>"#;
        let context = request_context_from_xml("xml-join".into(), xml, 16 * 1024).unwrap();
        assert!(is_get_feature_join(&context));
        let plan = plan_get_feature_join(&context, &join_catalog(), 10).unwrap();
        assert_eq!(plan.query.sources[0].alias, "r");
        assert_eq!(plan.query.sources[1].alias, "l");
        assert!(matches!(
            plan.query.predicate,
            JoinPredicate::Spatial { .. }
        ));

        let resolve_none = br#"<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:fes="http://www.opengis.net/fes/2.0" service="WFS" version="2.0.0" resolve="none"><wfs:Query typeNames="demo:roads water:lakes" aliases="r l"><fes:Filter><fes:Intersects><fes:ValueReference>r/geom</fes:ValueReference><fes:ValueReference>l/geom</fes:ValueReference></fes:Intersects></fes:Filter></wfs:Query></wfs:GetFeature>"#;
        let context =
            request_context_from_xml("xml-join-resolve".into(), resolve_none, 16 * 1024).unwrap();
        assert!(plan_get_feature_join(&context, &join_catalog(), 10).is_ok());

        let resolve_all = String::from_utf8(resolve_none.to_vec())
            .unwrap()
            .replace("resolve=\"none\"", "resolve=\"all\"");
        let context = request_context_from_xml(
            "xml-join-resolve-rejected".into(),
            resolve_all.as_bytes(),
            16 * 1024,
        )
        .unwrap();
        assert_eq!(
            plan_get_feature_join(&context, &join_catalog(), 10),
            Err(WfsError::InvalidParameter("RESOLVE"))
        );

        let local_namespace = br#"<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:fes="http://www.opengis.net/fes/2.0" service="WFS" version="2.0.0"><wfs:Query xmlns:alternate="urn:demo&amp;roads" typeNames="alternate:roads roads" aliases="r l"><fes:Filter><fes:PropertyIsEqualTo><fes:ValueReference>r/alternate:name</fes:ValueReference><fes:ValueReference>l/alternate:name</fes:ValueReference></fes:PropertyIsEqualTo></fes:Filter></wfs:Query></wfs:GetFeature>"#;
        let context =
            request_context_from_xml("xml-join-local-type".into(), local_namespace, 16 * 1024)
                .unwrap();
        let plan = plan_get_feature_join(&context, &join_catalog(), 10).unwrap();
        assert!(
            plan.query
                .sources
                .iter()
                .all(|source| source.type_name == "demo:roads")
        );
        let spoofed_namespace = String::from_utf8(local_namespace.to_vec())
            .unwrap()
            .replace("urn:demo&amp;roads", "urn:other");
        let context = request_context_from_xml(
            "xml-join-spoofed-type".into(),
            spoofed_namespace.as_bytes(),
            16 * 1024,
        )
        .unwrap();
        assert!(plan_get_feature_join(&context, &join_catalog(), 10).is_err());
    }

    #[test]
    fn xml_get_feature_canonicalizes_single_and_query_set_qnames() {
        let catalog = join_catalog();
        let single = br#"<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0" outputFormat="application/json"><wfs:Query xmlns:alternate="urn:demo&amp;roads" typeNames="alternate:roads"/></wfs:GetFeature>"#;
        let context = request_context_from_xml("xml-single-qname".into(), single, 4096).unwrap();
        assert_eq!(
            canonical_get_feature_type_names(&context, &catalog).unwrap(),
            ["demo:roads"]
        );
        let mut plan = plan_get_feature(&context, 10).unwrap();
        bind_get_feature_namespace_with_context(&mut plan, &catalog, &context).unwrap();
        assert_eq!(plan.type_name, "demo:roads");
        assert_eq!(
            plan.feature_namespace_uri.as_deref(),
            Some("urn:demo&roads")
        );

        let multiple = br#"<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0"><wfs:Query xmlns:alternate="urn:demo&amp;roads" typeNames="alternate:roads"/><wfs:Query xmlns:wet="urn:water" typeNames="wet:lakes"/></wfs:GetFeature>"#;
        let context =
            request_context_from_xml("xml-query-set-qname".into(), multiple, 4096).unwrap();
        assert_eq!(
            canonical_get_feature_type_names(&context, &catalog).unwrap(),
            ["demo:roads", "water:lakes"]
        );
        let mut plan = plan_get_feature_query_set(&context, 10).unwrap();
        bind_get_feature_query_set_namespaces_with_context(&mut plan, &catalog, &context).unwrap();
        assert_eq!(
            plan.queries
                .iter()
                .map(|query| query.type_name.as_str())
                .collect::<Vec<_>>(),
            ["demo:roads", "water:lakes"]
        );

        let spoofed = br#"<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0"><wfs:Query xmlns:demo="urn:spoofed" typeNames="demo:roads"/></wfs:GetFeature>"#;
        let context =
            request_context_from_xml("xml-spoofed-canonical-prefix".into(), spoofed, 4096).unwrap();
        assert_eq!(
            canonical_get_feature_type_names(&context, &catalog),
            Err(WfsError::InvalidParameter("TYPENAMES"))
        );
        let mut plan = plan_get_feature(&context, 10).unwrap();
        assert!(bind_get_feature_namespace_with_context(&mut plan, &catalog, &context).is_err());

        let kvp = form_urlencoded::Serializer::new(String::new())
            .append_pair("SERVICE", "WFS")
            .append_pair("REQUEST", "GetFeature")
            .append_pair("VERSION", "2.0.0")
            .append_pair("TYPENAMES", "alternate:roads")
            .append_pair("XMLNS", "alternate=urn:demo&roads")
            .finish();
        let context =
            RequestContext::from_query("kvp-cannot-forge-xml-namespace".into(), kvp.as_bytes())
                .unwrap();
        assert_eq!(context.encoding, RequestEncoding::Kvp);
        assert_eq!(
            canonical_get_feature_type_names(&context, &catalog),
            Err(WfsError::InvalidParameter("TYPENAMES"))
        );

        let mut ambiguous_catalog = catalog.clone();
        let mut duplicate_local = ambiguous_catalog.feature_types[0].clone();
        duplicate_local.name = "other:roads".into();
        duplicate_local.namespace_uri = "urn:other".into();
        duplicate_local.schema.name = "other_roads".into();
        ambiguous_catalog.feature_types.push(duplicate_local);
        let context = RequestContext::from_query(
            "ambiguous-local-type".into(),
            b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=roads",
        )
        .unwrap();
        assert_eq!(
            canonical_get_feature_type_names(&context, &ambiguous_catalog),
            Err(WfsError::InvalidParameter("TYPENAMES"))
        );
    }

    #[test]
    fn legacy_comma_separated_types_share_a_complete_application_schema_url() {
        let catalog = catalog();
        let context =
            context(b"SERVICE=WFS&REQUEST=GetFeature&VERSION=1.0.0&TYPENAME=demo:roads,demo:roads");
        assert_eq!(
            canonical_get_feature_type_names(&context, &catalog).unwrap(),
            ["demo:roads", "demo:roads"]
        );
        let mut plan = plan_get_feature_query_set(&context, 10).unwrap();
        bind_get_feature_query_set_namespaces_with_context(&mut plan, &catalog, &context).unwrap();
        bind_get_feature_query_set_links(&mut plan, "https://example.invalid/wfs").unwrap();
        assert_eq!(plan.queries.len(), 2);
        assert!(plan.queries.iter().all(|query| {
            query.application_schema_url.as_deref().is_some_and(|url| {
                url.contains("version=1.0.0")
                    && url.contains("typeName=demo%3Aroads%2Cdemo%3Aroads")
            })
        }));
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn kvp_namespaces_canonicalize_types_without_trusting_xmlns() {
        let catalog = catalog();
        let request = |namespaces: &str| {
            form_urlencoded::Serializer::new(String::new())
                .append_pair("SERVICE", "WFS")
                .append_pair("REQUEST", "GetPropertyValue")
                .append_pair("VERSION", "2.0.0")
                .append_pair("TYPENAMES", "alternate:roads")
                .append_pair("NAMESPACES", namespaces)
                .append_pair("VALUEREFERENCE", "alternate:name")
                .finish()
        };
        let query = request("xmlns(alternate,urn:demo&roads)");
        let context =
            RequestContext::from_query("kvp-standard-namespace".into(), query.as_bytes()).unwrap();
        assert_eq!(
            canonical_get_property_value_type_names(&context, &catalog).unwrap(),
            ["demo:roads"]
        );
        let mut plan = plan_get_property_value(&context, 10).unwrap();
        bind_get_property_value_namespace_with_context(&mut plan, &catalog, &context).unwrap();
        assert_eq!(plan.feature.type_name, "demo:roads");
        assert_eq!(plan.feature.properties, Some(vec!["name".to_owned()]));
        assert_eq!(plan.value_reference, "name");
        assert_eq!(plan.value_prefix.as_deref(), Some("demo"));

        let legacy_query = form_urlencoded::Serializer::new(String::new())
            .append_pair("SERVICE", "WFS")
            .append_pair("REQUEST", "GetFeature")
            .append_pair("VERSION", "1.1.0")
            .append_pair("TYPENAME", "alternate:roads")
            .append_pair("NAMESPACE", "xmlns(alternate=urn:demo&roads)")
            .finish();
        let legacy_context = RequestContext::from_query(
            "kvp-legacy-standard-namespace".into(),
            legacy_query.as_bytes(),
        )
        .unwrap();
        assert_eq!(
            canonical_get_feature_type_names(&legacy_context, &catalog).unwrap(),
            ["demo:roads"]
        );

        let legacy_filter = r#"<ogc:Filter xmlns:ogc="http://www.opengis.net/ogc" xmlns:alternate="urn:demo&amp;roads"><ogc:PropertyIsEqualTo><ogc:PropertyName>alternate:name</ogc:PropertyName><ogc:Literal>Main</ogc:Literal></ogc:PropertyIsEqualTo></ogc:Filter>"#;
        let legacy_query = form_urlencoded::Serializer::new(String::new())
            .append_pair("SERVICE", "WFS")
            .append_pair("REQUEST", "GetFeature")
            .append_pair("VERSION", "1.1.0")
            .append_pair("TYPENAME", "alternate:roads")
            .append_pair("NAMESPACE", "xmlns(alternate=urn:demo&roads)")
            .append_pair("FILTER", legacy_filter)
            .finish();
        let legacy_context =
            RequestContext::from_query("kvp-legacy-filter-qname".into(), legacy_query.as_bytes())
                .unwrap();
        let mut legacy_plan = plan_get_feature(&legacy_context, 100).unwrap();
        bind_get_feature_namespace_with_context(&mut legacy_plan, &catalog, &legacy_context)
            .unwrap();
        assert!(matches!(
            legacy_plan.filter,
            Some(Expression::Compare { ref property, .. }) if property == "name"
        ));

        for value in [
            "xmlns(alternate,urn:demo&roads",
            "xmlns(alternate,urn:demo&roads),xmlns(alternate,urn:other)",
            "xmlns(xml,urn:demo&roads)",
            "xmlns(alternate,urn:spoofed)",
        ] {
            let query = request(value);
            let context =
                RequestContext::from_query("kvp-invalid-namespace".into(), query.as_bytes())
                    .unwrap();
            assert!(canonical_get_property_value_type_names(&context, &catalog).is_err());
        }

        let invalid_property = form_urlencoded::Serializer::new(String::new())
            .append_pair("SERVICE", "WFS")
            .append_pair("REQUEST", "GetPropertyValue")
            .append_pair("VERSION", "2.0.0")
            .append_pair("TYPENAMES", "demo:roads")
            .append_pair("VALUEREFERENCE", "gml:name")
            .finish();
        let context = RequestContext::from_query(
            "kvp-foreign-property-prefix".into(),
            invalid_property.as_bytes(),
        )
        .unwrap();
        let mut plan = plan_get_property_value(&context, 10).unwrap();
        assert!(
            bind_get_property_value_namespace_with_context(&mut plan, &catalog, &context).is_err()
        );

        for missing in ["missing", "name/child", "name/text()"] {
            let query = form_urlencoded::Serializer::new(String::new())
                .append_pair("SERVICE", "WFS")
                .append_pair("REQUEST", "GetPropertyValue")
                .append_pair("VERSION", "2.0.0")
                .append_pair("TYPENAMES", "demo:roads")
                .append_pair("VALUEREFERENCE", missing)
                .finish();
            let context =
                RequestContext::from_query("kvp-missing-property".into(), query.as_bytes())
                    .unwrap();
            let mut plan = plan_get_property_value(&context, 10).unwrap();
            assert_eq!(
                bind_get_property_value_namespace_with_context(&mut plan, &catalog, &context),
                Err(WfsError::NoSuchAttribute(missing.to_owned()))
            );
        }
    }

    #[tokio::test]
    #[allow(
        clippy::too_many_lines,
        reason = "one fixture verifies the shared join stream contract across GML, GeoJSON, CSV, and hits"
    )]
    async fn join_stream_emits_validated_public_tuple_and_hits() {
        let catalog = join_catalog();
        let entries = catalog
            .feature_types
            .iter()
            .map(|published| {
                let mut schema = published.schema.clone();
                schema.name.clone_from(&published.name);
                let feature = Feature {
                    id: "1".into(),
                    values: BTreeMap::from([
                        (
                            "geom".into(),
                            Value::Geometry(Geometry::Point(Some(Coordinate::xy(127.0, 37.0)))),
                        ),
                        ("name".into(), Value::String("shared".into())),
                        (
                            "opened".into(),
                            Value::DateTime("2026-08-11T00:00:00Z".into()),
                        ),
                    ]),
                };
                (published.name.clone(), (schema, vec![feature]))
            })
            .collect();
        let store = MultiTypeMockStore { entries };
        let query_context = QueryContext::new("join-stream", 10);

        let plan = plan_get_feature_join(&join_request("results"), &catalog, 10).unwrap();
        let response = execute_get_feature_join_stream(&store, &query_context, &plan, 64 * 1024)
            .await
            .unwrap();
        let chunks = response.body.try_collect::<Vec<_>>().await.unwrap();
        let body = String::from_utf8(chunks.concat()).unwrap();
        assert!(body.contains("<wfs:Tuple>"));
        assert!(body.contains("<demo:roads gml:id=\"roads.1\">"));
        assert!(body.contains("<water:lakes gml:id=\"lakes.1\">"));
        assert!(body.contains("xmlns:demo=\"urn:demo&amp;roads\""));
        assert!(!body.contains("<demo:geom>"));
        assert!(!body.contains("<water:name>"));
        assert!(body.contains("srsName=\"http://www.opengis.net/gml/srs/epsg.xml#3857\""));

        let geojson_plan = plan_get_feature_join(
            &join_request_format("results", Some("application/json")),
            &catalog,
            10,
        )
        .unwrap();
        let response =
            execute_get_feature_join_stream(&store, &query_context, &geojson_plan, 64 * 1024)
                .await
                .unwrap();
        assert_eq!(response.content_type, "application/json");
        let body = response
            .body
            .try_collect::<Vec<_>>()
            .await
            .unwrap()
            .concat();
        let document: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(document["type"], "FeatureCollection");
        assert_eq!(document["numberMatched"], "unknown");
        assert_eq!(document["numberReturned"], 1);
        assert_eq!(document["features"][0]["id"], "Tuple.1");
        assert!(document["features"][0]["geometry"].is_null());
        assert_eq!(
            document["features"][0]["properties"]["r"]["properties"]["name"],
            "shared"
        );
        assert!(document["features"][0]["properties"]["r"]["geometry"].is_null());
        assert_eq!(
            document["features"][0]["properties"]["l"]["geometry"]["type"],
            "Point"
        );
        assert!(
            document["features"][0]["properties"]["l"]["properties"]
                .as_object()
                .unwrap()
                .is_empty()
        );

        let csv_plan =
            plan_get_feature_join(&join_request_format("results", Some("csv")), &catalog, 10)
                .unwrap();
        assert_eq!(csv_plan.output_format, FeatureOutputFormat::Csv);
        let response =
            execute_get_feature_join_stream(&store, &query_context, &csv_plan, 64 * 1024)
                .await
                .unwrap();
        assert_eq!(response.content_type, "text/csv");
        let body = String::from_utf8(
            response
                .body
                .try_collect::<Vec<_>>()
                .await
                .unwrap()
                .concat(),
        )
        .unwrap();
        assert!(body.starts_with("FID,\"r.name\",\"l.geom\"\r\n"));
        assert!(body.contains("\"Tuple.1\",\"shared\","));
        assert!(!body.contains("<wfs:"));

        let semicolon_plan = plan_get_feature_join(
            &join_request_options("results", Some("csv"), Some("CSVSEPARATOR:semicolon")),
            &catalog,
            10,
        )
        .unwrap();
        let response =
            execute_get_feature_join_stream(&store, &query_context, &semicolon_plan, 64 * 1024)
                .await
                .unwrap();
        let body = String::from_utf8(
            response
                .body
                .try_collect::<Vec<_>>()
                .await
                .unwrap()
                .concat(),
        )
        .unwrap();
        assert!(body.starts_with("FID;\"r.name\";\"l.geom\"\r\n"));
        assert!(body.contains("\"Tuple.1\";\"shared\";"));

        let hits_plan = plan_get_feature_join(&join_request("hits"), &catalog, 10).unwrap();
        let hits = execute_get_feature_join_hits(&store, &query_context, &hits_plan, 4096)
            .await
            .unwrap();
        let body = String::from_utf8(hits.body).unwrap();
        assert!(body.contains("numberMatched=\"1\""));
        assert!(body.contains("numberReturned=\"0\""));
    }

    #[test]
    fn plans_versioned_feature_ids_with_type_inference_and_strict_exclusivity() {
        let inferred = plan_get_feature(
            &context(b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&RESOURCEID=demo%3Aroads.1%2Cdemo%3Aroads.2"),
            100,
        )
        .unwrap();
        assert_eq!(inferred.type_name, "demo:roads");
        assert!(matches!(
            inferred.filter,
            Some(Expression::Or(ref ids))
                if ids == &vec![
                    Expression::ResourceId("demo:roads.1".into()),
                    Expression::ResourceId("demo:roads.2".into()),
                ]
        ));

        let explicit = plan_get_feature(
            &context(b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=demo%3Aroads&RESOURCEID=roads.1"),
            100,
        )
        .unwrap();
        assert_eq!(explicit.type_name, "demo:roads");
        assert!(matches!(
            explicit.filter,
            Some(Expression::ResourceId(ref id)) if id == "roads.1"
        ));
        let opaque_unknown = plan_get_feature(
            &context(b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=demo%3Aroads&RESOURCEID=test-opaque-identifier"),
            100,
        )
        .unwrap();
        assert!(matches!(
            opaque_unknown.filter,
            Some(Expression::ResourceId(ref id)) if id == "test-opaque-identifier"
        ));

        for version in ["1.0.0", "1.1.0", "2.0.0"] {
            let request = format!(
                "SERVICE=WFS&REQUEST=GetFeature&VERSION={version}&FEATUREID=demo%3Aroads.1%2Cdemo%3Aroads.2"
            );
            let legacy = plan_get_feature(&context(request.as_bytes()), 100).unwrap();
            assert_eq!(legacy.type_name, "demo:roads");
            assert!(matches!(legacy.filter, Some(Expression::Or(ref ids)) if ids.len() == 2));
        }

        for query in [
            "SERVICE=WFS&REQUEST=GetFeature&VERSION=1.1.0&RESOURCEID=roads.1",
            "SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&FEATUREID=roads.1&RESOURCEID=roads.1",
            "SERVICE=WFS&REQUEST=GetFeature&VERSION=1.1.0&FEATUREID=roads.1&RESOURCEID=roads.1",
            "SERVICE=WFS&REQUEST=GetFeature&VERSION=1.1.0&FEATUREID=roads.1%2Clakes.2",
            "SERVICE=WFS&REQUEST=GetFeature&VERSION=1.1.0&FEATUREID=roads.1&CQL_FILTER=INCLUDE",
            "SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&RESOURCEID=roads.1%2Clakes.2",
            "SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&RESOURCEID=roads",
            "SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&RESOURCEID=roads.%2Fsecret",
            "SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=demo%3Alakes&RESOURCEID=roads.1",
            "SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&RESOURCEID=roads.1&CQL_FILTER=INCLUDE",
            "SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&RESOURCEID=roads.1&BBOX=0%2C0%2C1%2C1",
            "SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=roads&TYPENAME=roads",
        ] {
            assert!(plan_get_feature(&context(query.as_bytes()), 100).is_err());
        }
    }

    #[test]
    fn plans_only_the_standard_get_feature_by_id_stored_query() {
        for stored_query in [
            "http%3A%2F%2Fwww.opengis.net%2Fdef%2Fquery%2FOGC-WFS%2F0%2FGetFeatureById",
            "urn%3Aogc%3Adef%3Aquery%3AOGC-WFS%3A%3AGetFeatureById",
        ] {
            let request = format!(
                "SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&STOREDQUERY_ID={stored_query}&ID=demo%3Aroads.2&OUTPUTFORMAT=application%2Fjson"
            );
            let plan = plan_get_feature(&context(request.as_bytes()), 100).unwrap();
            assert_eq!(plan.type_name, "demo:roads");
            assert!(plan.get_feature_by_id);
            assert_eq!(
                plan.filter,
                Some(Expression::ResourceId("demo:roads.2".into()))
            );
        }

        let unknown_opaque = context(
            b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&STOREDQUERY_ID=urn%3Aogc%3Adef%3Aquery%3AOGC-WFS%3A%3AGetFeatureById&ID=uuid-unknown",
        );
        assert!(matches!(
            plan_get_feature(&unknown_opaque, 100),
            Err(WfsError::StoredQueryFeatureNotFound)
        ));

        for query in [
            "SERVICE=WFS&REQUEST=GetFeature&VERSION=1.1.0&STOREDQUERY_ID=urn%3Aogc%3Adef%3Aquery%3AOGC-WFS%3A%3AGetFeatureById&ID=roads.1",
            "SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&STOREDQUERY_ID=unknown&ID=roads.1",
            "SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&STOREDQUERY_ID=urn%3Aogc%3Adef%3Aquery%3AOGC-WFS%3A%3AGetFeatureById",
            "SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&ID=roads.1",
            "SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&STOREDQUERY_ID=urn%3Aogc%3Adef%3Aquery%3AOGC-WFS%3A%3AGetFeatureById&ID=roads",
            "SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&STOREDQUERY_ID=urn%3Aogc%3Adef%3Aquery%3AOGC-WFS%3A%3AGetFeatureById&ID=roads.1&RESOURCEID=roads.1",
            "SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&STOREDQUERY_ID=urn%3Aogc%3Adef%3Aquery%3AOGC-WFS%3A%3AGetFeatureById&ID=roads.1&TYPENAMES=roads",
            "SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&STOREDQUERY_ID=urn%3Aogc%3Adef%3Aquery%3AOGC-WFS%3A%3AGetFeatureById&ID=roads.1&CQL_FILTER=INCLUDE",
        ] {
            assert!(plan_get_feature(&context(query.as_bytes()), 100).is_err());
        }

        let xml_context = request_context_from_xml(
            "stored-get-xml".into(),
            br#"<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0"><wfs:StoredQuery id="urn:ogc:def:query:OGC-WFS::GetFeatureById"><wfs:Parameter name="id">demo:roads.2</wfs:Parameter></wfs:StoredQuery></wfs:GetFeature>"#,
            4096,
        )
        .unwrap();
        let xml_plan = plan_get_feature(&xml_context, 100).unwrap();
        assert!(xml_plan.get_feature_by_id);
        assert_eq!(xml_plan.type_name, "demo:roads");
        assert_eq!(
            xml_plan.filter,
            Some(Expression::ResourceId("demo:roads.2".into()))
        );
        let missing_id = request_context_from_xml(
            "empty-stored-get".into(),
            br#"<GetFeature service="WFS" version="2.0.0"><StoredQuery id="urn:ogc:def:query:OGC-WFS::GetFeatureById"/></GetFeature>"#,
            4096,
        )
        .unwrap();
        assert!(matches!(
            plan_get_feature(&missing_id, 100),
            Err(WfsError::InvalidParameter("ID"))
        ));
        let wrong_fixed_parameter = request_context_from_xml(
            "bad-fixed-parameter".into(),
            br#"<GetFeature><StoredQuery id="urn:ogc:def:query:OGC-WFS::GetFeatureById"><Parameter name="other">roads.1</Parameter></StoredQuery></GetFeature>"#,
            4096,
        )
        .unwrap();
        assert!(plan_get_feature(&wrong_fixed_parameter, 100).is_err());
        assert!(request_context_from_xml(
            "duplicate-stored-parameter".into(),
            br#"<GetFeature><StoredQuery id="urn:ogc:def:query:OGC-WFS::GetFeatureById"><Parameter name="ID">roads.1</Parameter><Parameter name="ID">roads.2</Parameter></StoredQuery></GetFeature>"#,
            4096,
        )
        .is_err());
    }

    #[test]
    fn xml_stored_query_envelope_preserves_bounded_named_parameters() {
        let parsed = request_context_from_xml(
            "managed-parameter".to_owned(),
            br#"<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0"><wfs:StoredQuery id="urn:example:wfs2-query:GetFeatureByTypeName"><wfs:Parameter name="typeName">demo:roads</wfs:Parameter></wfs:StoredQuery></wfs:GetFeature>"#,
            64 * 1024,
        )
        .unwrap();
        assert_eq!(
            parsed.parameters.first("STOREDQUERY_ID"),
            Some("urn:example:wfs2-query:GetFeatureByTypeName")
        );
        assert_eq!(parsed.parameters.first("TYPENAME"), Some("demo:roads"));
        for invalid in ["", "bad/name", "bad:name", "bad name"] {
            let body = format!(
                r#"<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0"><wfs:StoredQuery id="custom"><wfs:Parameter name="{invalid}">value</wfs:Parameter></wfs:StoredQuery></wfs:GetFeature>"#
            );
            assert!(
                request_context_from_xml(
                    "invalid-parameter".to_owned(),
                    body.as_bytes(),
                    64 * 1024
                )
                .is_err()
            );
        }
    }

    #[test]
    fn lists_and_describes_only_the_fixed_standard_stored_query() {
        let catalog = catalog();
        let listed = list_stored_queries(
            &context(b"SERVICE=WFS&REQUEST=ListStoredQueries&VERSION=2.0.0"),
            &catalog,
            16 * 1024,
        )
        .unwrap();
        let listed = String::from_utf8(listed).unwrap();
        assert_eq!(listed.matches("<wfs:StoredQuery id=").count(), 1);
        assert!(listed.contains(GET_FEATURE_BY_ID));
        assert!(!listed.contains(GET_FEATURE_BY_ID_DEPRECATED));
        assert!(listed.contains("<wfs:ReturnFeatureType>demo:roads</wfs:ReturnFeatureType>"));
        assert!(listed.contains("xmlns:demo=\"urn:demo&amp;roads\""));

        let described = describe_stored_queries(
            &context(b"SERVICE=WFS&REQUEST=DescribeStoredQueries&VERSION=2.0.0&STOREDQUERY_ID=urn%3Aogc%3Adef%3Aquery%3AOGC-WFS%3A%3AGetFeatureById"),
            16 * 1024,
        )
        .unwrap();
        let described = String::from_utf8(described).unwrap();
        assert!(described.contains("<wfs:Parameter name=\"ID\" type=\"xsd:string\"/>"));
        assert!(described.contains("isPrivate=\"true\""));
        assert!(described.contains(GET_FEATURE_BY_ID_DEPRECATED));

        assert!(describe_stored_queries(
            &context(b"SERVICE=WFS&REQUEST=DescribeStoredQueries&VERSION=2.0.0&STOREDQUERY_ID=custom"),
            16 * 1024,
        )
        .is_err());
        assert!(
            list_stored_queries(
                &context(b"SERVICE=WFS&REQUEST=ListStoredQueries&VERSION=1.1.0"),
                &catalog,
                16 * 1024,
            )
            .is_err()
        );

        let listed_xml = request_context_from_xml(
            "list-xml".into(),
            br#"<wfs:ListStoredQueries xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0"/>"#,
            4096,
        )
        .unwrap();
        assert!(list_stored_queries(&listed_xml, &catalog, 16 * 1024).is_ok());
        let described_xml = request_context_from_xml(
            "describe-xml".into(),
            br#"<wfs:DescribeStoredQueries xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0"><wfs:StoredQueryId>urn:ogc:def:query:OGC-WFS::GetFeatureById</wfs:StoredQueryId></wfs:DescribeStoredQueries>"#,
            4096,
        )
        .unwrap();
        assert!(describe_stored_queries(&described_xml, 16 * 1024).is_ok());
        assert!(
            request_context_from_xml(
                "bad-stored-query-xml".into(),
                br"<DescribeStoredQueries><Query/></DescribeStoredQueries>",
                4096,
            )
            .is_err()
        );
    }

    #[test]
    fn parses_bounded_managed_stored_query_templates_and_rejects_languages() {
        let by_type = br#"<?xml version="1.0" encoding="UTF-8"?><CreateStoredQuery version="2.0.0" service="WFS" xmlns="http://www.opengis.net/wfs/2.0"><StoredQueryDefinition id="urn:example:GetFeatureByType" xmlns:xsd="http://www.w3.org/2001/XMLSchema"><Title>By type</Title><Abstract>Returns features by type.</Abstract><Parameter name="typeName" type="xsd:QName"><Abstract>Qualified type name.</Abstract></Parameter><QueryExpressionText returnFeatureTypes="" language="urn:ogc:def:queryLanguage:OGC-WFS::WFSQueryExpression" isPrivate="false"><Query typeNames="${typeName}"/></QueryExpressionText></StoredQueryDefinition></CreateStoredQuery>"#;
        let parsed = parse_create_stored_query(by_type, TransactionXmlLimits::default()).unwrap();
        assert_eq!(parsed.id, "urn:example:GetFeatureByType");
        assert_eq!(parsed.parameter, "typeName");
        assert_eq!(parsed.kind, ManagedStoredQueryKind::FeatureByTypeName);
        let by_type_202 = String::from_utf8(by_type.to_vec())
            .unwrap()
            .replace("version=\"2.0.0\"", "version=\"2.0.2\"");
        assert!(
            parse_create_stored_query(by_type_202.as_bytes(), TransactionXmlLimits::default())
                .is_ok()
        );

        let by_name = br#"<CreateStoredQuery version="2.0.0" service="WFS" xmlns="http://www.opengis.net/wfs/2.0"><StoredQueryDefinition id="urn:example:GetFeatureByName"><Title>By name</Title><Parameter name="name" type="xsd:string"/><QueryExpressionText returnFeatureTypes="demo:roads" language="urn:ogc:def:queryLanguage:OGC-WFS::WFSQueryExpression" isPrivate="false"><Query typeNames="demo:roads"><fes:Filter xmlns:fes="http://www.opengis.net/fes/2.0"><fes:PropertyIsLike wildCard="*" singleChar="?" escapeChar="\"><fes:ValueReference>gml:name</fes:ValueReference><fes:Literal>*${name}*</fes:Literal></fes:PropertyIsLike></fes:Filter></Query></QueryExpressionText></StoredQueryDefinition></CreateStoredQuery>"#;
        let parsed = parse_create_stored_query(by_name, TransactionXmlLimits::default()).unwrap();
        assert_eq!(
            parsed.kind,
            ManagedStoredQueryKind::FeatureByPropertyLike {
                type_name: "demo:roads".to_owned(),
                property: "gml:name".to_owned(),
                literal_template: "*${name}*".to_owned(),
            }
        );

        let cite_fixed_literal = br#"<wfs:CreateStoredQuery xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:fes="http://www.opengis.net/fes/2.0" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:sf="http://cite.opengeospatial.org/gmlsf" service="WFS" version="2.0.0"><wfs:StoredQueryDefinition id="urn:example:CiteByName"><wfs:Title>CITE by name</wfs:Title><wfs:Abstract>bounded definition</wfs:Abstract><wfs:Parameter name="name" type="xsd:string"><wfs:Abstract>name value</wfs:Abstract></wfs:Parameter><wfs:QueryExpressionText returnFeatureTypes="sf:PrimitiveGeoFeature" language="urn:ogc:def:queryLanguage:OGC-WFS::WFSQueryExpression" isPrivate="false"><wfs:Query typeNames="sf:PrimitiveGeoFeature"><fes:Filter><fes:PropertyIsLike wildCard="*" singleChar="?" escapeChar="\"><fes:ValueReference>gml:name</fes:ValueReference><fes:Literal>*WFS 2.0 (ISO 19142:2010) Conformance Test Suite*</fes:Literal></fes:PropertyIsLike></fes:Filter></wfs:Query></wfs:QueryExpressionText></wfs:StoredQueryDefinition></wfs:CreateStoredQuery>"#;
        let parsed =
            parse_create_stored_query(cite_fixed_literal, TransactionXmlLimits::default()).unwrap();
        assert!(matches!(
            parsed.kind,
            ManagedStoredQueryKind::FeatureByPropertyLike { ref literal_template, .. }
                if literal_template == "*WFS 2.0 (ISO 19142:2010) Conformance Test Suite*"
        ));

        let unsupported = String::from_utf8(by_type.to_vec()).unwrap().replace(
            WFS_QUERY_EXPRESSION_LANGUAGE,
            "https://example.invalid/query",
        );
        assert_eq!(
            parse_create_stored_query(unsupported.as_bytes(), TransactionXmlLimits::default()),
            Err(WfsError::InvalidParameter("language"))
        );
        assert!(
            String::from_utf8(stored_query_management_response("CreateStoredQuery", 4096).unwrap())
                .unwrap()
                .contains("CreateStoredQueryResponse")
        );
    }

    #[test]
    fn manages_and_expands_bounded_stored_query_definitions() {
        let create = br#"<wfs:CreateStoredQuery xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0"><wfs:StoredQueryDefinition id="urn:example:GetFeatureByName"><wfs:Title>By name</wfs:Title><wfs:Parameter name="name" type="xsd:string"/><wfs:QueryExpressionText returnFeatureTypes="demo:roads" language="urn:ogc:def:queryLanguage:OGC-WFS::WFSQueryExpression" isPrivate="false"><wfs:Query typeNames="demo:roads"><fes:Filter xmlns:fes="http://www.opengis.net/fes/2.0"><fes:PropertyIsLike wildCard="*" singleChar="?" escapeChar="\"><fes:ValueReference>name</fes:ValueReference><fes:Literal>*${name}*</fes:Literal></fes:PropertyIsLike></fes:Filter></wfs:Query></wfs:QueryExpressionText></wfs:StoredQueryDefinition></wfs:CreateStoredQuery>"#;
        let definition =
            parse_create_stored_query(create, TransactionXmlLimits::default()).unwrap();
        let envelope = request_context_from_xml("create-managed".into(), create, 8192).unwrap();
        assert_eq!(envelope.operation, "CreateStoredQuery");

        let invocation = context(
            b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&STOREDQUERY_ID=urn%3Aexample%3AGetFeatureByName&name=Main%20%26%20First&COUNT=5",
        );
        let expanded = expand_managed_stored_query(&invocation, &definition).unwrap();
        assert_eq!(expanded.parameters.first("TYPENAMES"), Some("demo:roads"));
        assert_eq!(expanded.parameters.first("COUNT"), Some("5"));
        let filter = expanded.parameters.first("CQL_FILTER").unwrap();
        assert!(filter.contains("Main & First"));
        let plan = plan_get_feature(&expanded, 10).unwrap();
        assert_eq!(plan.type_name, "demo:roads");
        assert!(matches!(plan.filter, Some(Expression::Like { .. })));

        let listed = String::from_utf8(
            list_stored_queries_with_managed(
                &context(b"SERVICE=WFS&REQUEST=ListStoredQueries&VERSION=2.0.0"),
                &catalog(),
                std::slice::from_ref(&definition),
                16 * 1024,
            )
            .unwrap(),
        )
        .unwrap();
        assert!(listed.contains("urn:example:GetFeatureByName"));
        let described = String::from_utf8(
            describe_stored_queries_with_managed(
                &context(b"SERVICE=WFS&REQUEST=DescribeStoredQueries&VERSION=2.0.0&STOREDQUERY_ID=urn%3Aexample%3AGetFeatureByName"),
                std::slice::from_ref(&definition),
                16 * 1024,
            )
            .unwrap(),
        )
        .unwrap();
        assert!(described.contains("<wfs:Parameter name=\"name\" type=\"xsd:string\"/>"));

        let drop_request = br#"<wfs:DropStoredQuery xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0" id="urn:example:GetFeatureByName"/>"#;
        assert_eq!(
            parse_drop_stored_query(drop_request, TransactionXmlLimits::default()).unwrap(),
            "urn:example:GetFeatureByName"
        );
        let drop_request_202 = String::from_utf8(drop_request.to_vec())
            .unwrap()
            .replace("version=\"2.0.0\"", "version=\"2.0.2\"");
        assert_eq!(
            parse_drop_stored_query(drop_request_202.as_bytes(), TransactionXmlLimits::default())
                .unwrap(),
            "urn:example:GetFeatureByName"
        );

        let invocation_202 = context(
            b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.2&STOREDQUERY_ID=urn%3Aexample%3AGetFeatureByName&name=Main",
        );
        let expanded_202 = expand_managed_stored_query(&invocation_202, &definition).unwrap();
        assert_eq!(expanded_202.version, Some(V202));
        let drop_envelope =
            request_context_from_xml("drop-managed".into(), drop_request, 4096).unwrap();
        assert_eq!(drop_envelope.operation, "DropStoredQuery");
        assert!(parse_drop_stored_query(
            br#"<DropStoredQuery service="WFS" version="2.0.0" id="urn:ogc:def:query:OGC-WFS::GetFeatureById"/>"#,
            TransactionXmlLimits::default()
        )
        .is_err());
    }

    #[test]
    fn parses_wfs_200_get_capabilities_ows_children_and_passive_handle() {
        let context = request_context_from_xml(
            "capabilities-xml".into(),
            br#"<wfs:GetCapabilities xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:ows="http://www.opengis.net/ows/1.1" service="WFS" handle="h1"><ows:AcceptVersions><ows:Version>2.0.0</ows:Version><ows:Version>1.1.0</ows:Version></ows:AcceptVersions><ows:Sections><ows:Section>ServiceIdentification</ows:Section></ows:Sections></wfs:GetCapabilities>"#,
            4096,
        )
        .unwrap();
        assert_eq!(
            context.parameters.first("ACCEPTVERSIONS"),
            Some("2.0.0,1.1.0")
        );
        assert_eq!(
            context.parameters.first("SECTIONS"),
            Some("ServiceIdentification")
        );
        assert_eq!(negotiate_version(&context), Ok(V200));

        let listed = request_context_from_xml(
            "list-stored-xml".into(),
            br#"<wfs:ListStoredQueries xmlns:wfs="http://www.opengis.net/wfs/2.0" handle="h1" service="WFS" version="2.0.0"/>"#,
            4096,
        )
        .unwrap();
        assert_eq!(listed.operation, "ListStoredQueries");
    }

    #[test]
    fn parses_bounded_xml_post_into_shared_get_feature_plan() {
        let xml = br#"<?xml version="1.0"?>
            <wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0"
                xmlns:fes="http://www.opengis.net/fes/2.0"
                service="WFS" version="2.0.0" outputFormat="application/json"
                count="5" startIndex="2">
              <wfs:Query typeNames="demo:roads">
                <wfs:PropertyName>name</wfs:PropertyName>
                <fes:Filter>
                  <fes:PropertyIsEqualTo>
                    <fes:ValueReference>name</fes:ValueReference>
                    <fes:Literal>O'Brien</fes:Literal>
                  </fes:PropertyIsEqualTo>
                </fes:Filter>
                <fes:SortBy>
                  <fes:SortProperty>
                    <fes:ValueReference>name</fes:ValueReference>
                    <fes:SortOrder>DESC</fes:SortOrder>
                  </fes:SortProperty>
                </fes:SortBy>
              </wfs:Query>
            </wfs:GetFeature>"#;
        let context = request_context_from_xml("xml-1".into(), xml, 4096).unwrap();
        assert_eq!(context.request_id, "xml-1");
        let plan = plan_get_feature(&context, 100).unwrap();
        assert_eq!(plan.type_name, "demo:roads");
        assert_eq!(plan.properties, Some(vec!["name".into()]));
        assert!(plan.filter.is_some());
        assert_eq!(plan.sort.len(), 1);
        assert_eq!(plan.sort[0].property, "name");
        assert_eq!(plan.sort[0].direction, SortDirection::Descending);
        assert_eq!(plan.offset, 2);
        assert_eq!(plan.limit, Some(5));
        assert_eq!(plan.output_format, FeatureOutputFormat::GeoJson);
    }

    #[test]
    fn plans_bounded_get_property_value_kvp_and_xml_profiles() {
        let query = b"SERVICE=WFS&REQUEST=GetPropertyValue&VERSION=2.0.0&TYPENAMES=demo%3Aroads&VALUEREFERENCE=name&COUNT=2&STARTINDEX=1&RESOLVE=none&OUTPUTFORMAT=application%2Fgml%2Bxml%3B%20version%3D3.2";
        let plan = plan_get_property_value(&context(query), 10).unwrap();
        assert_eq!(plan.value_reference, "name");
        assert!(!plan.feature_id);
        assert_eq!(plan.feature.properties, Some(vec!["name".to_owned()]));
        assert_eq!(plan.feature.offset, 1);
        assert_eq!(plan.feature.limit, Some(2));
        let text_xml = plan_get_property_value(
            &context(b"SERVICE=WFS&REQUEST=GetPropertyValue&VERSION=2.0.0&TYPENAMES=demo%3Aroads&VALUEREFERENCE=name&OUTPUTFORMAT=text%2Fxml"),
            10,
        )
        .unwrap();
        assert_eq!(text_xml.feature.output_format, FeatureOutputFormat::Gml);
        for passive_hint in [
            "RESOLVE=local",
            "RESOLVE=all",
            "RESOLVE=remote",
            "RESOLVE=local&RESOLVEDEPTH=-1",
            "RESOLVE=local&RESOLVETIMEOUT=-1",
            "RESOLVE=local&RESOLVEDEPTH=1&RESOLVETIMEOUT=30",
        ] {
            let query = format!(
                "SERVICE=WFS&REQUEST=GetPropertyValue&VERSION=2.0.0&TYPENAMES=demo%3Aroads&VALUEREFERENCE=name&{passive_hint}"
            );
            assert!(plan_get_property_value(&context(query.as_bytes()), 10).is_ok());
        }
        for duplicate_hint in [
            "RESOLVE=none&RESOLVE=all",
            "RESOLVEDEPTH=1&RESOLVEDEPTH=2",
            "RESOLVETIMEOUT=1&RESOLVETIMEOUT=2",
        ] {
            let query = format!(
                "SERVICE=WFS&REQUEST=GetPropertyValue&VERSION=2.0.0&TYPENAMES=demo%3Aroads&VALUEREFERENCE=name&{duplicate_hint}"
            );
            assert!(plan_get_property_value(&context(query.as_bytes()), 10).is_err());
        }
        assert_eq!(
            canonical_get_property_value_type_names(&context(query), &catalog()).unwrap(),
            vec!["demo:roads"]
        );

        let xml = br#"<wfs:GetPropertyValue xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:alternate="urn:demo&amp;roads" service="WFS" version="2.0.0" valueReference="alternate:name" count="2"><wfs:Query typeNames="alternate:roads"/></wfs:GetPropertyValue>"#;
        let xml_context = request_context_from_xml("property-xml".into(), xml, 4096).unwrap();
        let mut xml_plan = plan_get_property_value(&xml_context, 10).unwrap();
        bind_get_property_value_namespace_with_context(&mut xml_plan, &catalog(), &xml_context)
            .unwrap();
        assert_eq!(xml_plan.value_reference, "name");
        assert_eq!(xml_plan.value_prefix.as_deref(), Some("demo"));
        assert_eq!(xml_plan.feature.limit, Some(2));

        let passive_xml = br#"<wfs:GetPropertyValue xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0" valueReference="name" outputFormat="application/json" resolve="all" resolveDepth="1" resolveTimeout="30"><wfs:Query typeNames="demo:roads"/></wfs:GetPropertyValue>"#;
        let passive_xml_context =
            request_context_from_xml("property-resolve-xml".into(), passive_xml, 4096).unwrap();
        assert!(plan_get_property_value(&passive_xml_context, 10).is_ok());

        for request in [
            b"SERVICE=WFS&REQUEST=GetPropertyValue&VERSION=2.0.0&TYPENAMES=demo%3Aroads&VALUEREFERENCE=%40gml%3Aid".as_slice(),
            br#"<wfs:GetPropertyValue xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0" valueReference="@gml:id"><wfs:Query typeNames="demo:roads"/></wfs:GetPropertyValue>"#,
        ] {
            let request_context = if request.starts_with(b"<") {
                request_context_from_xml("property-id-xml".into(), request, 4096).unwrap()
            } else {
                context(request)
            };
            let id_plan = plan_get_property_value(&request_context, 10).unwrap();
            assert!(id_plan.feature_id);
            assert_eq!(id_plan.value_reference, "@gml:id");
            assert_eq!(id_plan.feature.properties, None);
        }

        for invalid in [
            "SERVICE=WFS&REQUEST=GetPropertyValue&VERSION=1.1.0&TYPENAMES=demo%3Aroads&VALUEREFERENCE=name",
            "SERVICE=WFS&REQUEST=GetPropertyValue&VERSION=2.0.0&TYPENAMES=demo%3Aroads",
            "SERVICE=WFS&REQUEST=GetPropertyValue&VERSION=2.0.0&TYPENAMES=demo%3Aroads&VALUEREFERENCE=%40feature%3Aid",
            "SERVICE=WFS&REQUEST=GetPropertyValue&VERSION=2.0.0&STOREDQUERY_ID=http%3A%2F%2Fwww.opengis.net%2Fdef%2Fquery%2FOGC-WFS%2F0%2FGetFeatureById&ID=demo%3Aroads.1&VALUEREFERENCE=name",
            "SERVICE=WFS&REQUEST=GetPropertyValue&VERSION=2.0.0&TYPENAMES=demo%3Aroads&VALUEREFERENCE=name&PROPERTYNAME=name",
            "SERVICE=WFS&REQUEST=GetPropertyValue&VERSION=2.0.0&TYPENAMES=demo%3Aroads&VALUEREFERENCE=name&OUTPUTFORMAT=json&OUTPUTFORMAT=csv",
        ] {
            assert!(plan_get_property_value(&context(invalid.as_bytes()), 10).is_err());
        }
        let oversized = "x".repeat(1025);
        let query = form_urlencoded::Serializer::new(String::new())
            .append_pair("SERVICE", "WFS")
            .append_pair("REQUEST", "GetPropertyValue")
            .append_pair("VERSION", "2.0.0")
            .append_pair("TYPENAMES", "demo:roads")
            .append_pair("VALUEREFERENCE", &oversized)
            .finish();
        assert_eq!(
            plan_get_property_value(&context(query.as_bytes()), 10),
            Err(WfsError::InvalidParameter("VALUEREFERENCE"))
        );
    }

    #[test]
    fn get_property_value_treats_output_format_as_a_passive_hint() {
        for passive_format in [
            "application%2Fjson",
            "json",
            "csv",
            "text%2Fcsv",
            "gml3",
            "application%2Fx-unsupported",
        ] {
            let query = format!(
                "SERVICE=WFS&REQUEST=GetPropertyValue&VERSION=2.0.0&TYPENAMES=demo%3Aroads&VALUEREFERENCE=name&OUTPUTFORMAT={passive_format}"
            );
            assert_eq!(
                plan_get_property_value(&context(query.as_bytes()), 10)
                    .unwrap()
                    .feature
                    .output_format,
                FeatureOutputFormat::Gml
            );
        }
        let duplicate = context(b"SERVICE=WFS&REQUEST=GetPropertyValue&VERSION=2.0.0&TYPENAMES=demo%3Aroads&VALUEREFERENCE=name&OUTPUTFORMAT=json&OUTPUTFORMAT=csv");
        assert_eq!(
            plan_get_property_value(&duplicate, 10),
            Err(WfsError::InvalidParameter("OUTPUTFORMAT"))
        );
    }

    #[test]
    fn mutation_xml_envelope_is_bounded_before_semantic_parsing() {
        let xml = br#"<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0"><wfs:Delete typeName="demo:roads"><fes:Filter xmlns:fes="http://www.opengis.net/fes/2.0"><fes:ResourceId rid="roads.1"/></fes:Filter></wfs:Delete></wfs:Transaction>"#;
        let context = request_context_from_xml("mutation-envelope".into(), xml, 4096).unwrap();
        assert_eq!(context.operation, "Transaction");
        assert_eq!(context.service, Service::Wfs);
        assert_eq!(context.version, Some(V200));

        let lock = br#"<wfs:GetFeatureWithLock xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0" count="10" expiry="20" lockAction="ALL" resultType="results"><wfs:Query xmlns:demo="urn:demo" typeNames="demo:roads"/></wfs:GetFeatureWithLock>"#;
        let context = request_context_from_xml("lock-envelope".into(), lock, 4096).unwrap();
        assert_eq!(context.operation, "GetFeatureWithLock");
        assert_eq!(context.parameters.first("TYPENAMES"), Some("demo:roads"));

        let hits = br#"<wfs:GetFeatureWithLock xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0" resultType="hits"><wfs:Query xmlns:demo="urn:demo" typeNames="demo:roads"/></wfs:GetFeatureWithLock>"#;
        let context = request_context_from_xml("lock-hits-envelope".into(), hits, 4096).unwrap();
        assert_eq!(context.operation, "GetFeatureWithLock");

        let stored = br#"<wfs:GetFeatureWithLock xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0" expiry="5"><wfs:StoredQuery id="urn:ogc:def:query:OGC-WFS::GetFeatureById"><wfs:Parameter name="id">demo:roads.2</wfs:Parameter></wfs:StoredQuery></wfs:GetFeatureWithLock>"#;
        assert_eq!(
            request_context_from_xml("stored-lock-envelope".into(), stored, 4096),
            Err(WfsError::InvalidParameter("STOREDQUERY_ID"))
        );

        assert!(
            request_context_from_xml(
                "unsafe".into(),
                br#"<!DOCTYPE x [<!ENTITY e SYSTEM "file:///secret">]><Transaction/>"#,
                4096,
            )
            .is_err()
        );
        assert!(
            request_context_from_xml(
                "deep".into(),
                format!("<Transaction>{}</Transaction>", "<x>".repeat(33)).as_bytes(),
                4096,
            )
            .is_err()
        );
    }

    #[test]
    fn serializes_transaction_response_only_within_limit() {
        let summary = TransactionSummary {
            handles: TransactionHandles::default(),
            inserted: 1,
            updated: 2,
            replaced: 4,
            deleted: 3,
            inserted_ids: vec!["roads.1&amp;unsafe".into()],
            lock_release_deferred: false,
            edited: BTreeMap::new(),
            mutation_permit_release_deferred: false,
            inserted_versions: Vec::new(),
            updated_versions: Vec::new(),
            replaced_versions: Vec::new(),
        };
        let response = transaction_response(&summary, 4096).unwrap();
        let xml = String::from_utf8(response.body.clone()).unwrap();
        assert!(xml.contains("<wfs:totalInserted>1</wfs:totalInserted>"));
        assert!(xml.contains("rid=\"roads.1&amp;amp;unsafe\""));
        let mut deferred = summary.clone();
        deferred.lock_release_deferred = true;
        assert_eq!(
            transaction_response(&deferred, 4096).unwrap().body,
            response.body,
            "deferred release must not change the committed WFS response contract"
        );
        assert_eq!(
            transaction_response(&summary, 32),
            Err(WfsError::OutputLimit)
        );
    }

    #[test]
    fn xml_post_preserves_logical_like_and_spatial_filter_ast() {
        let xml = br#"
          <wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0"
              xmlns:fes="http://www.opengis.net/fes/2.0"
              xmlns:gml="http://www.opengis.net/gml/3.2"
              service="WFS" version="2.0.0">
            <wfs:Query typeNames="demo:roads">
              <fes:Filter>
                <fes:And>
                  <fes:PropertyIsLike wildCard="*" singleChar="?" escapeChar="!">
                    <fes:ValueReference>name</fes:ValueReference>
                    <fes:Literal>Main*</fes:Literal>
                  </fes:PropertyIsLike>
                  <fes:BBOX>
                    <fes:ValueReference>geom</fes:ValueReference>
                    <gml:Envelope srsName="EPSG:4326">
                      <gml:lowerCorner>0 1</gml:lowerCorner>
                      <gml:upperCorner>2 3</gml:upperCorner>
                    </gml:Envelope>
                  </fes:BBOX>
                </fes:And>
              </fes:Filter>
            </wfs:Query>
          </wfs:GetFeature>"#;
        let context = request_context_from_xml("xml-filter".into(), xml, 16 * 1024).unwrap();
        let plan = plan_get_feature(&context, 100).unwrap();
        assert!(matches!(plan.filter, Some(Expression::And(ref children)) if children.len() == 2));
    }

    #[test]
    fn xml_post_binds_filter_local_namespace_declarations_and_optional_gml_name() {
        let application = br#"<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0"><wfs:Query xmlns:alternate="urn:demo&amp;roads" typeNames="alternate:roads"><Filter xmlns="http://www.opengis.net/fes/2.0"><PropertyIsLike wildCard="*" singleChar="?" escapeChar="\"><ValueReference xmlns:tns="urn:demo&amp;roads">tns:name</ValueReference><Literal>*ain</Literal></PropertyIsLike></Filter></wfs:Query></wfs:GetFeature>"#;
        let context =
            request_context_from_xml("nested-filter-namespace".into(), application, 4096).unwrap();
        let mut plan = plan_get_feature(&context, 100).unwrap();
        bind_get_feature_namespace_with_context(&mut plan, &catalog(), &context).unwrap();
        assert!(matches!(
            plan.filter,
            Some(Expression::Like { ref property, .. }) if property == "name"
        ));

        let gml_name = br#"<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0"><wfs:Query xmlns:alternate="urn:demo&amp;roads" typeNames="alternate:roads"><Filter xmlns="http://www.opengis.net/fes/2.0"><PropertyIsNull><ValueReference xmlns:gml="http://www.opengis.net/gml/3.2">gml:name</ValueReference></PropertyIsNull></Filter></wfs:Query></wfs:GetFeature>"#;
        let context = request_context_from_xml("optional-gml-name".into(), gml_name, 4096).unwrap();
        let mut plan = plan_get_feature(&context, 100).unwrap();
        bind_get_feature_namespace_with_context(&mut plan, &catalog(), &context).unwrap();
        assert_eq!(plan.filter, Some(Expression::Include));

        let mut intrinsic_catalog = catalog();
        intrinsic_catalog.feature_types[0]
            .schema
            .attributes
            .push(AttributeDescriptor {
                name: "boundedBy".into(),
                data_type: DataType::Geometry,
                nullable: true,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            });
        intrinsic_catalog.feature_types[0]
            .schema
            .attributes
            .push(AttributeDescriptor {
                name: "description".into(),
                data_type: DataType::String,
                nullable: true,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            });
        let mut plan = plan_get_feature(&context, 100).unwrap();
        bind_get_feature_namespace_with_context(&mut plan, &intrinsic_catalog, &context).unwrap();
        assert!(matches!(
            plan.filter,
            Some(Expression::IsNull { ref property }) if property == "name"
        ));

        let gml_description = br#"<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0"><wfs:Query xmlns:alternate="urn:demo&amp;roads" typeNames="alternate:roads"><Filter xmlns="http://www.opengis.net/fes/2.0"><PropertyIsLike wildCard="*" singleChar="?" escapeChar="\"><ValueReference xmlns:gml="http://www.opengis.net/gml/3.2">gml:description</ValueReference><Literal>*road*</Literal></PropertyIsLike></Filter></wfs:Query></wfs:GetFeature>"#;
        let context =
            request_context_from_xml("materialized-gml-description".into(), gml_description, 4096)
                .unwrap();
        let mut plan = plan_get_feature(&context, 100).unwrap();
        bind_get_feature_namespace_with_context(&mut plan, &intrinsic_catalog, &context).unwrap();
        assert!(matches!(
            plan.filter,
            Some(Expression::Like { ref property, .. }) if property == "description"
        ));

        let bounded_by = br#"<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0"><wfs:Query typeNames="demo:roads"><Filter xmlns="http://www.opengis.net/fes/2.0"><PropertyIsNull><ValueReference xmlns:gml="http://www.opengis.net/gml/3.2">gml:boundedBy</ValueReference></PropertyIsNull></Filter></wfs:Query></wfs:GetFeature>"#;
        let context =
            request_context_from_xml("unsupported-gml-property".into(), bounded_by, 4096).unwrap();
        let mut plan = plan_get_feature(&context, 100).unwrap();
        assert!(matches!(
            bind_get_feature_namespace_with_context(&mut plan, &catalog(), &context),
            Err(WfsError::NoSuchAttribute(_))
        ));
    }

    #[test]
    fn wfs20_bbox_decodes_fes_authority_order_and_rejects_scalar_operands() {
        let bbox = br#"<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0"><wfs:Query xmlns:alternate="urn:demo&amp;roads" typeNames="alternate:roads"><fes:Filter xmlns:fes="http://www.opengis.net/fes/2.0"><fes:BBOX><fes:ValueReference xmlns:tns="urn:demo&amp;roads">tns:geom</fes:ValueReference><gml:Envelope xmlns:gml="http://www.opengis.net/gml/3.2" srsName="urn:ogc:def:crs:EPSG::4326"><gml:lowerCorner>29.84 68.86</gml:lowerCorner><gml:upperCorner>32.19 71.97</gml:upperCorner></gml:Envelope></fes:BBOX></fes:Filter></wfs:Query></wfs:GetFeature>"#;
        let context = request_context_from_xml("wfs20-bbox-axis".into(), bbox, 8192).unwrap();
        let mut plan = plan_get_feature(&context, 100).unwrap();
        bind_get_feature_namespace_with_context(&mut plan, &catalog(), &context).unwrap();
        assert!(matches!(
            plan.filter,
            Some(Expression::Bbox {
                ref property,
                envelope,
                crs: Some(tastegeo_crs::CrsId::Epsg(4326)),
            }) if property == "geom"
                && envelope == Envelope::new(68.86, 29.84, 71.97, 32.19)
        ));

        let scalar = br#"<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0"><wfs:Query xmlns:alternate="urn:demo&amp;roads" typeNames="alternate:roads"><fes:Filter xmlns:fes="http://www.opengis.net/fes/2.0"><fes:BBOX><fes:ValueReference xmlns:tns="urn:demo&amp;roads">tns:name</fes:ValueReference><gml:Envelope xmlns:gml="http://www.opengis.net/gml/3.2" srsName="urn:ogc:def:crs:EPSG::4326"><gml:lowerCorner>-90.01 -180.01</gml:lowerCorner><gml:upperCorner>90.01 180.01</gml:upperCorner></gml:Envelope></fes:BBOX></fes:Filter></wfs:Query></wfs:GetFeature>"#;
        let context = request_context_from_xml("wfs20-bbox-scalar".into(), scalar, 8192).unwrap();
        let mut plan = plan_get_feature(&context, 100).unwrap();
        assert_eq!(
            bind_get_feature_namespace_with_context(&mut plan, &catalog(), &context),
            Err(WfsError::InvalidParameter("FILTER"))
        );
    }

    #[test]
    fn wfs10_xml_post_recovers_only_the_fixed_legacy_gml_prefix() {
        let legacy = br#"<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs" outputFormat="GML2" version="1.0.0" service="WFS"><wfs:Query typeName="cgf:Points"><ogc:Filter xmlns:ogc="http://www.opengis.net/ogc"><ogc:BBOX><ogc:PropertyName>gml:pointProperty</ogc:PropertyName><gml:Box xmlns:gml="http://www.opengis.net/gml" srsName="EPSG:32615"><gml:coordinates>500000,500000 500100,500100</gml:coordinates></gml:Box></ogc:BBOX></ogc:Filter></wfs:Query></wfs:GetFeature>"#;
        let context = request_context_from_xml("legacy-cite-gml".into(), legacy, 4096).unwrap();
        assert_eq!(context.parameters.first("TYPENAMES"), Some("cgf:Points"));
        assert!(
            context
                .parameters
                .values("XMLNS")
                .iter()
                .any(|value| value == "gml=http://www.opengis.net/gml")
        );
        assert!(context.parameters.first("FILTER_XML").is_some());

        let spoofed = String::from_utf8(legacy.to_vec()).unwrap().replace(
            "xmlns:gml=\"http://www.opengis.net/gml\"",
            "xmlns:gml=\"urn:spoofed-gml\"",
        );
        assert_eq!(
            request_context_from_xml("legacy-cite-gml-spoof".into(), spoofed.as_bytes(), 4096),
            Err(WfsError::InvalidQuery)
        );
    }

    #[test]
    fn kvp_filter_binds_value_reference_local_namespace_by_uri() {
        let mut serializer = form_urlencoded::Serializer::new(String::new());
        serializer
            .append_pair("SERVICE", "WFS")
            .append_pair("REQUEST", "GetFeature")
            .append_pair("VERSION", "2.0.0")
            .append_pair("TYPENAMES", "demo:roads")
            .append_pair(
                "FILTER",
                r#"<Filter xmlns="http://www.opengis.net/fes/2.0"><PropertyIsGreaterThan><Literal>10</Literal><ValueReference xmlns:tns="urn:demo&amp;roads">tns:lanes</ValueReference></PropertyIsGreaterThan></Filter>"#,
            );
        let request_context = context(serializer.finish().as_bytes());
        let mut plan = plan_get_feature(&request_context, 100).unwrap();
        bind_get_feature_namespace_with_context(&mut plan, &catalog(), &request_context).unwrap();
        assert!(matches!(
            plan.filter,
            Some(Expression::Compare { ref property, .. }) if property == "lanes"
        ));

        let mut spoofed = form_urlencoded::Serializer::new(String::new());
        spoofed
            .append_pair("SERVICE", "WFS")
            .append_pair("REQUEST", "GetFeature")
            .append_pair("VERSION", "2.0.0")
            .append_pair("TYPENAMES", "demo:roads")
            .append_pair(
                "FILTER",
                r#"<Filter xmlns="http://www.opengis.net/fes/2.0"><PropertyIsEqualTo><ValueReference xmlns:tns="urn:spoofed">tns:name</ValueReference><Literal>Main</Literal></PropertyIsEqualTo></Filter>"#,
            );
        let spoofed = context(spoofed.finish().as_bytes());
        let mut plan = plan_get_feature(&spoofed, 100).unwrap();
        assert!(bind_get_feature_namespace_with_context(&mut plan, &catalog(), &spoofed).is_err());
    }

    #[test]
    fn xml_post_preserves_scalar_temporal_literal_filter_ast() {
        let xml = br#"
          <wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0"
              xmlns:fes="http://www.opengis.net/fes/2.0"
              xmlns:gml="http://www.opengis.net/gml/3.2"
              service="WFS" version="2.0.0">
            <wfs:Query typeNames="demo:roads">
              <fes:Filter>
                <fes:During>
                  <fes:ValueReference>opened</fes:ValueReference>
                  <gml:TimePeriod gml:id="period-1">
                    <gml:begin><gml:TimeInstant><gml:timePosition>2024-01-01</gml:timePosition></gml:TimeInstant></gml:begin>
                    <gml:end><gml:TimeInstant><gml:timePosition>2025-01-01</gml:timePosition></gml:TimeInstant></gml:end>
                  </gml:TimePeriod>
                </fes:During>
              </fes:Filter>
            </wfs:Query>
          </wfs:GetFeature>"#;
        let context = request_context_from_xml("temporal-filter".into(), xml, 16 * 1024).unwrap();
        let plan = plan_get_feature(&context, 100).unwrap();
        assert!(matches!(
            plan.filter,
            Some(Expression::And(ref children))
                if children.len() == 2
                    && matches!(children[0], Expression::Compare { operator: ComparisonOperator::Greater, .. })
                    && matches!(children[1], Expression::Compare { operator: ComparisonOperator::Less, .. })
        ));
    }

    #[test]
    fn xml_post_accepts_resource_ids_and_normalizes_the_public_type_prefix() {
        let xml = br#"<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:fes="http://www.opengis.net/fes/2.0" service="WFS" version="2.0.0"><wfs:Query typeNames="demo:roads"><fes:Filter><fes:ResourceId rid="roads.1"/></fes:Filter></wfs:Query></wfs:GetFeature>"#;
        let context = request_context_from_xml("resource-id".into(), xml, 4096).unwrap();
        let plan = plan_get_feature(&context, 100).unwrap();
        let normalized = normalize_resource_ids(plan.filter.as_ref().unwrap(), &plan.type_name);
        assert_eq!(normalized, Expression::ResourceId("1".to_owned()));
        assert_eq!(
            normalize_resource_ids(
                &Expression::ResourceId("other.7".to_owned()),
                &plan.type_name,
            ),
            Expression::Exclude
        );
        // As in GeoServer, an identifier without a type is one of the requested type.
        assert_eq!(
            normalize_resource_ids(&Expression::ResourceId("7".to_owned()), &plan.type_name),
            Expression::ResourceId("7".to_owned())
        );
        assert_eq!(public_feature_id(&plan.type_name, "1"), "roads.1");
        assert_eq!(public_feature_id(&plan.type_name, "roads.1"), "roads.1");
    }

    #[test]
    fn composite_resource_ids_keep_every_component_across_wfs_versions() {
        for (version, parameter) in [
            ("1.0.0", "FEATUREID"),
            ("1.1.0", "FEATUREID"),
            ("2.0.0", "RESOURCEID"),
            ("2.0.0", "FEATUREID"),
        ] {
            let request = format!(
                "SERVICE=WFS&REQUEST=GetFeature&VERSION={version}&{parameter}=roads.north.7"
            );
            let plan = plan_get_feature(&context(request.as_bytes()), 100).unwrap();
            assert_eq!(plan.type_name, "roads");
            assert_eq!(
                normalize_resource_ids(plan.filter.as_ref().unwrap(), &plan.type_name),
                Expression::ResourceId("north.7".into())
            );
        }
        assert_eq!(
            normalize_resource_ids(
                &Expression::ResourceId("roads.roads.7".into()),
                "demo:roads"
            ),
            Expression::ResourceId("roads.7".into())
        );
        assert_eq!(
            normalize_resource_ids(
                &Expression::ResourceId("other.north.7".into()),
                "demo:roads"
            ),
            Expression::Exclude
        );
        assert_eq!(
            normalize_resource_ids(
                &Expression::ResourceId("road.parts.north.7".into()),
                "demo:road.parts"
            ),
            Expression::ResourceId("north.7".into())
        );
    }

    #[test]
    fn feature_id_alias_preserves_lock_authorization_type_binding() {
        let request = context(
            b"SERVICE=WFS&REQUEST=GetFeatureWithLock&VERSION=2.0.0&FEATUREID=demo%3Aroads.north.7",
        );
        assert_eq!(
            canonical_get_feature_with_lock_type_names(&request, &catalog()).unwrap(),
            vec!["demo:roads"]
        );
        let ambiguous = context(b"SERVICE=WFS&REQUEST=GetFeatureWithLock&VERSION=2.0.0&FEATUREID=demo%3Aroads.north.7&RESOURCEID=demo%3Aroads.south.7");
        assert!(canonical_get_feature_with_lock_type_names(&ambiguous, &catalog()).is_err());
    }

    #[test]
    fn xml_post_preserves_distance_filter_for_shared_lowering() {
        let xml = br#"<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:fes="http://www.opengis.net/fes/2.0" xmlns:gml="http://www.opengis.net/gml/3.2" service="WFS" version="2.0.0" outputFormat="application/json"><wfs:Query typeNames="demo:roads"><fes:Filter><fes:DWithin><fes:ValueReference>geom</fes:ValueReference><gml:Point srsName="EPSG:4326"><gml:pos>127 37</gml:pos></gml:Point><fes:Distance uom="degree">0.25</fes:Distance></fes:DWithin></fes:Filter></wfs:Query></wfs:GetFeature>"#;
        let context = request_context_from_xml("distance-filter".into(), xml, 4096).unwrap();
        let plan = plan_get_feature(&context, 100).unwrap();
        let Some(Expression::Distance {
            operator: tastegeo_filter::DistanceOperator::Within,
            distance,
            unit: tastegeo_datastore_api::DistanceUnit::Degree,
            ..
        }) = plan.filter.as_ref()
        else {
            panic!("distance expression expected");
        };
        assert!((*distance - 0.25).abs() < f64::EPSILON);
        assert!(
            tastegeo_filter::lower(
                plan.filter.as_ref().unwrap(),
                &catalog().feature_types[0].schema
            )
            .is_ok()
        );
    }

    #[test]
    fn cql_filter_takes_distance_conditions_like_xml() {
        let plan = plan_get_feature(
            &context(b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=demo:roads&CQL_FILTER=DWITHIN%28geom%2C%20POINT%28127%2037%29%2C%200.25%2C%20degrees%29"),
            100,
        )
        .unwrap();
        assert!(matches!(
            plan.filter.as_ref(),
            Some(Expression::Distance {
                operator: tastegeo_filter::DistanceOperator::Within,
                unit: tastegeo_datastore_api::DistanceUnit::Degree,
                ..
            })
        ));
        assert!(
            tastegeo_filter::lower(
                plan.filter.as_ref().unwrap(),
                &catalog().feature_types[0].schema
            )
            .is_ok()
        );
    }

    #[test]
    fn xml_post_preserves_allowlisted_function_filter_for_shared_lowering() {
        let xml = br#"<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:fes="http://www.opengis.net/fes/2.0" service="WFS" version="2.0.0"><wfs:Query typeNames="demo:roads"><fes:Filter><fes:PropertyIsEqualTo><fes:Function name="strToLowerCase"><fes:ValueReference>name</fes:ValueReference></fes:Function><fes:Literal>main</fes:Literal></fes:PropertyIsEqualTo></fes:Filter></wfs:Query></wfs:GetFeature>"#;
        let context = request_context_from_xml("function-filter".into(), xml, 4096).unwrap();
        let plan = plan_get_feature(&context, 100).unwrap();
        assert!(matches!(
            plan.filter.as_ref(),
            Some(Expression::FunctionCompare {
                function: tastegeo_filter::StringFunctionOperator::LowerCase,
                ..
            })
        ));
        assert!(
            tastegeo_filter::lower(
                plan.filter.as_ref().unwrap(),
                &catalog().feature_types[0].schema
            )
            .is_ok()
        );
    }

    #[test]
    fn xml_post_plans_multiple_ad_hoc_queries_through_the_shared_query_set() {
        let xml = br#"<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:fes="http://www.opengis.net/fes/2.0" service="WFS" version="2.0.0" startIndex="1" count="2" outputFormat="application/json"><wfs:Query typeNames="demo:roads" srsName="EPSG:3857"><wfs:ValueReference>name</wfs:ValueReference><fes:Filter><fes:PropertyIsEqualTo><fes:ValueReference>name</fes:ValueReference><fes:Literal>Main)(Branch</fes:Literal></fes:PropertyIsEqualTo></fes:Filter></wfs:Query><wfs:Query typeNames="water:lakes"><wfs:SortBy><wfs:SortProperty><wfs:ValueReference>name</wfs:ValueReference><wfs:SortOrder>D</wfs:SortOrder></wfs:SortProperty></wfs:SortBy></wfs:Query></wfs:GetFeature>"#;
        let context = request_context_from_xml("multi-query-xml".into(), xml, 16 * 1024).unwrap();
        let plan = plan_get_feature_query_set(&context, 100).unwrap();
        assert_eq!(plan.offset, 1);
        assert_eq!(plan.limit, Some(2));
        assert_eq!(plan.queries.len(), 2);
        assert_eq!(plan.queries[0].type_name, "demo:roads");
        assert_eq!(
            plan.queries[0].output_crs,
            Some(tastegeo_crs::CrsId::Epsg(3857))
        );
        assert_eq!(
            plan.queries[0].properties.as_deref(),
            Some(["name".to_owned()].as_slice())
        );
        assert!(matches!(
            plan.queries[0].filter.as_ref(),
            Some(Expression::Compare {
                literal: tastegeo_filter::LiteralValue::String(value),
                ..
            }) if value == "Main)(Branch"
        ));
        assert_eq!(plan.queries[1].type_name, "water:lakes");
        assert_eq!(plan.queries[1].output_crs, None);
        assert!(plan.queries[1].properties.is_none());
        assert_eq!(plan.queries[1].sort[0].direction, SortDirection::Descending);

        let empty = request_context_from_xml(
            "multi-query-empty".into(),
            br#"<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0"><wfs:Query typeNames="demo:roads"/><wfs:Query typeNames="water:lakes"/></wfs:GetFeature>"#,
            4096,
        )
        .unwrap();
        assert_eq!(
            plan_get_feature_query_set(&empty, 100)
                .unwrap()
                .queries
                .len(),
            2
        );

        for version in ["1.0.0", "1.1.0"] {
            let legacy = format!(
                r#"<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs" service="WFS" version="{version}"><wfs:Query typeName="demo:roads"/><wfs:Query typeName="water:lakes"/></wfs:GetFeature>"#
            );
            let context =
                request_context_from_xml("legacy-multi-query".into(), legacy.as_bytes(), 4096)
                    .unwrap();
            let plan = plan_get_feature_query_set(&context, 100).unwrap();
            assert_eq!(plan.queries.len(), 2);
            assert!(
                plan.queries
                    .iter()
                    .all(|query| query.version.to_string() == version)
            );
        }
    }

    #[test]
    fn wfs_110_xml_applies_schema_defaults_and_accepts_feature_version_all() {
        let xml = br#"<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs"><wfs:Query xmlns:alternate="urn:demo&amp;roads" typeName="alternate:roads" featureVersion="ALL"/></wfs:GetFeature>"#;
        let context = request_context_from_xml("legacy-schema-defaults".into(), xml, 4096).unwrap();
        assert_eq!(context.encoding, RequestEncoding::Xml);
        assert_eq!(context.version, Some(V110));
        validate_common_parameters(&context).unwrap();
        assert_eq!(
            canonical_get_feature_type_names(&context, &catalog()).unwrap(),
            ["demo:roads"]
        );

        let describe = br#"<wfs:DescribeFeatureType xmlns:wfs="http://www.opengis.net/wfs"/>"#;
        let context =
            request_context_from_xml("legacy-describe-defaults".into(), describe, 4096).unwrap();
        assert_eq!(context.version, Some(V110));
        validate_common_parameters(&context).unwrap();

        let invalid = br#"<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs"><wfs:Query typeName="demo:roads" featureVersion="LATEST"/></wfs:GetFeature>"#;
        assert!(
            request_context_from_xml("unsupported-feature-version".into(), invalid, 4096).is_err()
        );
    }

    #[test]
    fn xml_post_rejects_entities_and_unimplemented_children() {
        for xml in [
            br#"<!DOCTYPE x [<!ENTITY leak SYSTEM "file:///x">]><GetFeature/>"#.as_slice(),
            br#"<GetFeature service="WFS" version="2.0.0"><Query typeNames="a"><Filter><PropertyIsEqualTo><ValueReference>x</ValueReference></PropertyIsEqualTo></Filter></Query></GetFeature>"#,
            br#"<GetFeature service="WFS" version="2.0.0"><Query typeNames="a"><SortBy><SortProperty><ValueReference>x</ValueReference><SortOrder>SIDEWAYS</SortOrder></SortProperty></SortBy></Query></GetFeature>"#,
            br#"<GetFeature service="WFS" version="2.0.0"><Query typeNames="a"><Filter><DWithin><ValueReference>geom</ValueReference></DWithin></Filter></Query></GetFeature>"#,
        ] {
            assert!(request_context_from_xml("bad".into(), xml, 4096).is_err());
        }
        assert!(request_context_from_xml("large".into(), b"<GetCapabilities/>", 4).is_err());
    }

    #[test]
    fn insert_identity_is_versioned_and_complete_without_trusting_key_attributes() {
        let mut keyed = catalog();
        keyed.feature_types[0].identifier_attributes = vec!["name".into()];
        keyed.feature_types[0].schema.attributes[0].nullable = true;
        keyed.feature_types[0].schema.attributes[1].nullable = false;
        for (version, namespace, idgen, expected) in [
            (
                "1.0.0",
                "http://www.opengis.net/wfs",
                "",
                InsertIdentity::GenerateNew,
            ),
            (
                "1.1.0",
                "http://www.opengis.net/wfs",
                "",
                InsertIdentity::GenerateNew,
            ),
            (
                "1.1.0",
                "http://www.opengis.net/wfs",
                " idgen=\"UseExisting\"",
                InsertIdentity::UseExisting,
            ),
            (
                "2.0.0",
                "http://www.opengis.net/wfs/2.0",
                " idgen=\"UseExisting\"",
                InsertIdentity::GenerateNew,
            ),
        ] {
            let xml = format!(
                "<wfs:Transaction xmlns:wfs=\"{namespace}\" xmlns:gml=\"http://www.opengis.net/gml/3.2\" xmlns:demo=\"urn:demo\" service=\"WFS\" version=\"{version}\"><wfs:Insert{idgen}><demo:roads gml:id=\"roads.supplied\"/></wfs:Insert></wfs:Transaction>"
            );
            let plan =
                parse_transaction_xml(xml.as_bytes(), &keyed, TransactionXmlLimits::default())
                    .unwrap();
            let TransactionOperation::Insert {
                identity, features, ..
            } = &plan.operations[0]
            else {
                panic!("insert expected")
            };
            assert_eq!(*identity, expected);
            assert!(!features[0].values.contains_key("name"));
            assert_eq!(
                features[0].id,
                if expected == InsertIdentity::UseExisting {
                    "supplied"
                } else {
                    "roads.supplied"
                }
            );
        }
        let xml = br#"<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs" xmlns:demo="urn:demo" service="WFS" version="1.1.0"><wfs:Insert idgen="UseExisting"><demo:roads/></wfs:Insert></wfs:Transaction>"#;
        assert!(parse_transaction_xml(xml, &keyed, TransactionXmlLimits::default()).is_err());
    }

    #[test]
    fn parses_schema_aware_bounded_wfs_transaction_xml() {
        let xml = br#"<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:fes="http://www.opengis.net/fes/2.0" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:demo="urn:demo" service="WFS" version="2.0.0"><wfs:Insert><demo:roads gml:id="roads.new"><demo:geom><gml:Point srsName="EPSG:4326"><gml:pos>127 37</gml:pos></gml:Point></demo:geom><demo:name codeSpace="http://cite.opengeospatial.org/">New road</demo:name></demo:roads></wfs:Insert><wfs:Update typeName="demo:roads"><wfs:Property><wfs:ValueReference>name</wfs:ValueReference><wfs:Value>Renamed</wfs:Value></wfs:Property><fes:Filter><fes:ResourceId rid="roads.1"/></fes:Filter></wfs:Update><wfs:Delete typeName="demo:roads"><fes:Filter><fes:ResourceId rid="roads.2"/></fes:Filter></wfs:Delete></wfs:Transaction>"#;
        let plan = parse_transaction_xml(xml, &catalog(), TransactionXmlLimits::default()).unwrap();
        assert_eq!(plan.version, V200);
        assert_eq!(plan.lock_id, None);
        assert_eq!(plan.operations.len(), 3);
        let TransactionOperation::Insert {
            type_name,
            features,
            ..
        } = &plan.operations[0]
        else {
            panic!("insert expected");
        };
        assert_eq!(type_name, "demo:roads");
        assert_eq!(features[0].id, "roads.new");
        assert_eq!(
            features[0].values.get("name"),
            Some(&Value::String("New road".into()))
        );
        assert!(matches!(
            features[0].values.get("geom"),
            Some(Value::Geometry(Geometry::Point(Some(_))))
        ));

        let multi_curve = br#"<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:demo="urn:demo" service="WFS" version="2.0.0"><wfs:Insert><demo:roads gml:id="roads.multi"><demo:geom><gml:MultiCurve srsName="EPSG:4326"><gml:curveMember><gml:LineString><gml:posList>127 37 128 38</gml:posList></gml:LineString></gml:curveMember></gml:MultiCurve></demo:geom><demo:name>Aggregate geometry</demo:name></demo:roads></wfs:Insert></wfs:Transaction>"#;
        let multi_plan =
            parse_transaction_xml(multi_curve, &catalog(), TransactionXmlLimits::default())
                .unwrap();
        let TransactionOperation::Insert { features, .. } = &multi_plan.operations[0] else {
            panic!("insert expected");
        };
        assert!(matches!(
            features[0].values.get("geom"),
            Some(Value::Geometry(Geometry::MultiLineString(lines))) if lines.len() == 1
        ));
        assert!(matches!(
            &plan.operations[1],
            TransactionOperation::Update { query, values }
                if query.type_name == "demo:roads"
                    && matches!(query.predicate, Some(tastegeo_datastore_api::Predicate::ResourceId(ref id)) if id == "1")
                    && values.get("name") == Some(&Value::String("Renamed".into()))
        ));
        assert!(matches!(
            &plan.operations[2],
            TransactionOperation::Delete { query }
                if matches!(query.predicate, Some(tastegeo_datastore_api::Predicate::ResourceId(ref id)) if id == "2")
        ));
    }

    #[test]
    fn transaction_geometry_in_another_system_moves_into_the_layer_system() {
        let xml = br#"<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:demo="urn:demo" service="WFS" version="2.0.0"><wfs:Insert><demo:roads><demo:geom><gml:Point srsName="EPSG:3857"><gml:pos>14137575.330745745 4439106.787250583</gml:pos></gml:Point></demo:geom><demo:name>Mercator</demo:name></demo:roads></wfs:Insert></wfs:Transaction>"#;
        let plan = parse_transaction_xml(xml, &catalog(), TransactionXmlLimits::default()).unwrap();
        let TransactionOperation::Insert { features, .. } = &plan.operations[0] else {
            panic!("insert expected");
        };
        let Some(Value::Geometry(Geometry::Point(Some(point)))) = features[0].values.get("geom")
        else {
            panic!("point expected");
        };
        assert!(
            (point.x - 127.0).abs() < 1e-6 && (point.y - 37.0).abs() < 1e-6,
            "{point:?}"
        );
    }

    /// The admin console's feature editor sends this shape (map coordinates, empty values as nil).
    #[test]
    fn parses_the_admin_feature_editor_transaction() {
        let xml = br#"<?xml version="1.0" encoding="UTF-8"?><wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:fes="http://www.opengis.net/fes/2.0" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:f="urn:demo&amp;roads" service="WFS" version="2.0.0" handle="tastegeo-admin"><wfs:Delete typeName="f:roads"><fes:Filter><fes:ResourceId rid="roads.2"/></fes:Filter></wfs:Delete><wfs:Update typeName="f:roads"><wfs:Property><wfs:ValueReference>geom</wfs:ValueReference><wfs:Value><gml:Point srsName="EPSG:3857"><gml:pos>14137575.330745745 4439106.787250583</gml:pos></gml:Point></wfs:Value></wfs:Property><wfs:Property><wfs:ValueReference>name</wfs:ValueReference><wfs:Value xsi:nil="true"/></wfs:Property><fes:Filter><fes:ResourceId rid="roads.1"/></fes:Filter></wfs:Update><wfs:Insert><f:roads><f:geom><gml:Point srsName="EPSG:3857"><gml:pos>14137575.330745745 4439106.787250583</gml:pos></gml:Point></f:geom><f:name>New &lt;road&gt;</f:name></f:roads></wfs:Insert></wfs:Transaction>"#;
        let context = request_context_from_xml("admin-edit".into(), xml, 16_384).unwrap();
        let plan = parse_transaction_xml_with_context(
            xml,
            &catalog(),
            Some(&context),
            TransactionXmlLimits::default(),
        )
        .unwrap();
        assert_eq!(plan.operations.len(), 3);
        let TransactionOperation::Update { query, values } = &plan.operations[1] else {
            panic!("update expected");
        };
        assert!(
            matches!(query.predicate, Some(tastegeo_datastore_api::Predicate::ResourceId(ref id)) if id == "1")
        );
        assert_eq!(values.get("name"), Some(&Value::Null));
        let Some(Value::Geometry(Geometry::Point(Some(point)))) = values.get("geom") else {
            panic!("point expected");
        };
        assert!((point.x - 127.0).abs() < 1e-6 && (point.y - 37.0).abs() < 1e-6);
        let TransactionOperation::Insert { features, .. } = &plan.operations[2] else {
            panic!("insert expected");
        };
        assert_eq!(
            features[0].values.get("name"),
            Some(&Value::String("New <road>".into()))
        );
    }

    #[test]
    fn transaction_filters_resolve_qualified_property_names() {
        let mut with_gml_name = catalog();
        let attributes = &mut with_gml_name.feature_types[0].schema.attributes;
        attributes.sort_by_key(|attribute| attribute.name != "name");
        let mut description = attributes[0].clone();
        description.name = "description".to_owned();
        attributes.insert(0, description);
        let parse = |catalog: &WfsCatalog, filter: &str| {
            let xml = format!(
                r#"<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs" xmlns:ogc="http://www.opengis.net/ogc" xmlns:gml="http://www.opengis.net/gml" xmlns:f="urn:demo&amp;roads" xmlns:o="urn:other" service="WFS" version="1.0.0"><wfs:Delete typeName="f:roads"><ogc:Filter>{filter}</ogc:Filter></wfs:Delete></wfs:Transaction>"#
            );
            let context = request_context_from_xml("qualified".into(), xml.as_bytes(), 16_384)?;
            parse_transaction_xml_with_context(
                xml.as_bytes(),
                catalog,
                Some(&context),
                TransactionXmlLimits::default(),
            )
        };
        let equal = |name: &str| {
            format!(
                "<ogc:PropertyIsEqualTo><ogc:PropertyName>{name}</ogc:PropertyName><ogc:Literal>A</ogc:Literal></ogc:PropertyIsEqualTo>"
            )
        };
        let plain = parse(&with_gml_name, &equal("name")).unwrap();
        assert_eq!(parse(&with_gml_name, &equal("f:name")).unwrap(), plain);
        assert_eq!(parse(&with_gml_name, &equal("gml:name")).unwrap(), plain);
        assert!(parse(&with_gml_name, &equal("o:name")).is_err());
        assert!(parse(&with_gml_name, &equal("f:missing")).is_err());
        // Without a GML name the condition would hold for every row, so a delete refuses it.
        let null = "<ogc:PropertyIsNull><ogc:PropertyName>gml:name</ogc:PropertyName></ogc:PropertyIsNull>";
        assert!(parse(&with_gml_name, null).is_ok());
        assert!(parse(&catalog(), null).is_err());
    }

    /// QGIS and `OpenLayers` declare the namespace of a feature on its own element.
    #[test]
    fn parses_an_insert_whose_feature_declares_its_own_default_namespace() {
        let parse = |namespace: &str| {
            let xml = format!(
                r#"<Transaction xmlns="http://www.opengis.net/wfs" xmlns:gml="http://www.opengis.net/gml" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:schemaLocation="{namespace} http://localhost/wfs" service="WFS" version="1.1.0"><Insert xmlns="http://www.opengis.net/wfs"><roads xmlns="{namespace}"><name xmlns="{namespace}">New road</name><geom xmlns="{namespace}"><Point xmlns="http://www.opengis.net/gml" srsName="EPSG:4326"><pos>127 37</pos></Point></geom></roads></Insert></Transaction>"#
            );
            let context = request_context_from_xml("own".into(), xml.as_bytes(), 16_384)?;
            assert_eq!(
                canonical_transaction_type_names(&context, &catalog())?,
                ["demo:roads"]
            );
            parse_transaction_xml_with_context(
                xml.as_bytes(),
                &catalog(),
                Some(&context),
                TransactionXmlLimits::default(),
            )
        };
        let plan = parse("urn:demo&amp;roads").unwrap();
        let TransactionOperation::Insert {
            type_name,
            features,
            ..
        } = &plan.operations[0]
        else {
            panic!("insert expected");
        };
        assert_eq!(type_name, "demo:roads");
        assert_eq!(
            features[0].values.get("name"),
            Some(&Value::String("New road".into()))
        );
        assert!(parse("urn:another").is_err());
    }

    #[test]
    fn parses_one_insert_containing_multiple_feature_types_as_atomic_groups() {
        let mut mixed_catalog = catalog();
        let mut lakes = mixed_catalog.feature_types[0].clone();
        lakes.name = "demo:lakes".into();
        lakes.schema.name = "lakes".into();
        mixed_catalog.feature_types.push(lakes);
        let xml = br#"<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:demo="urn:demo&amp;roads" service="WFS" version="2.0.0"><wfs:Insert><demo:roads gml:id="roads.restored"><demo:geom><gml:Point srsName="EPSG:4326"><gml:pos>127 37</gml:pos></gml:Point></demo:geom><demo:name>Restored road</demo:name></demo:roads><demo:lakes gml:id="lakes.restored"><demo:geom><gml:Point srsName="EPSG:4326"><gml:pos>128 38</gml:pos></gml:Point></demo:geom><demo:name>Restored lake</demo:name></demo:lakes></wfs:Insert></wfs:Transaction>"#;
        let context = request_context_from_xml("mixed-insert".into(), xml, 16_384).unwrap();
        assert_eq!(
            canonical_transaction_type_names(&context, &mixed_catalog).unwrap(),
            ["demo:roads", "demo:lakes"]
        );

        let plan = parse_transaction_xml_with_context(
            xml,
            &mixed_catalog,
            Some(&context),
            TransactionXmlLimits::default(),
        )
        .unwrap();
        assert_eq!(plan.operations.len(), 2);
        assert!(matches!(
            &plan.operations[0],
            TransactionOperation::Insert { type_name, features, .. }
                if type_name == "demo:roads" && features.len() == 1
                    && features[0].id == "roads.restored"
        ));
        assert!(matches!(
            &plan.operations[1],
            TransactionOperation::Insert { type_name, features, .. }
                if type_name == "demo:lakes" && features.len() == 1
                    && features[0].id == "lakes.restored"
        ));

        assert_eq!(
            parse_transaction_xml_with_context(
                xml,
                &mixed_catalog,
                Some(&context),
                TransactionXmlLimits {
                    max_operations: 1,
                    ..TransactionXmlLimits::default()
                },
            ),
            Err(WfsError::InvalidQuery)
        );
    }

    #[test]
    fn transaction_canonicalizes_insert_update_and_delete_qnames_from_xml_context() {
        let xml = br#"<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:fes="http://www.opengis.net/fes/2.0" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:alternate="urn:demo&amp;roads" service="WFS" version="2.0.0"><wfs:Insert><alternate:roads gml:id="roads.new"><alternate:geom><gml:Point srsName="EPSG:4326"><gml:pos>127 37</gml:pos></gml:Point></alternate:geom><alternate:name>New road</alternate:name></alternate:roads></wfs:Insert><wfs:Update typeName="alternate:roads"><wfs:Property><wfs:ValueReference>name</wfs:ValueReference><wfs:Value>Renamed</wfs:Value></wfs:Property><fes:Filter><fes:ResourceId rid="roads.1"/></fes:Filter></wfs:Update><wfs:Delete typeName="alternate:roads"><fes:Filter><fes:ResourceId rid="roads.2"/></fes:Filter></wfs:Delete></wfs:Transaction>"#;
        let context = request_context_from_xml("transaction-qname".into(), xml, 16_384).unwrap();
        assert_eq!(
            canonical_transaction_type_names(&context, &catalog()).unwrap(),
            vec!["demo:roads", "demo:roads", "demo:roads"]
        );
        let plan = parse_transaction_xml_with_context(
            xml,
            &catalog(),
            Some(&context),
            TransactionXmlLimits::default(),
        )
        .unwrap();
        assert_eq!(plan.operations.len(), 3);

        let spoofed = String::from_utf8(xml.to_vec())
            .unwrap()
            .replace("urn:demo&amp;roads", "urn:spoofed");
        let context =
            request_context_from_xml("transaction-spoof".into(), spoofed.as_bytes(), 16_384)
                .unwrap();
        assert!(canonical_transaction_type_names(&context, &catalog()).is_err());
        assert!(
            parse_transaction_xml_with_context(
                spoofed.as_bytes(),
                &catalog(),
                Some(&context),
                TransactionXmlLimits::default(),
            )
            .is_err()
        );
    }

    #[test]
    fn transaction_xml_rejects_unsafe_unbounded_or_mistyped_mutations() {
        for xml in [
            br#"<!DOCTYPE Transaction [<!ENTITY x SYSTEM "file:///secret">]><Transaction>&x;</Transaction>"#.as_slice(),
            br#"<?xml version="1.0"?><?xml version="1.0"?><Transaction service="WFS" version="2.0.0"/>"#.as_slice(),
            br#"<Transaction service="WFS" version="2.0.0"><?xml version="1.0"?></Transaction>"#.as_slice(),
            br#"<Transaction service="WFS" version="2.0.0"><Delete typeName="demo:roads"/></Transaction>"#.as_slice(),
            br#"<Transaction service="WFS" version="2.0.0"><Update typeName="demo:roads"><Property><ValueReference>missing</ValueReference><Value>x</Value></Property><Filter><ResourceId rid="roads.1"/></Filter></Update></Transaction>"#.as_slice(),
            br#"<Transaction service="WFS" version="2.0.0"><Insert><roads><geom><Point srsName="EPSG:2154"><pos>0 0</pos></Point></geom></roads></Insert></Transaction>"#.as_slice(),
            br#"<Transaction service="WFS" version="2.0.0" lockId="unsafe/token"><Delete typeName="demo:roads"><Filter><ResourceId rid="roads.1"/></Filter></Delete></Transaction>"#.as_slice(),
        ] {
            assert!(parse_transaction_xml(xml, &catalog(), TransactionXmlLimits::default()).is_err());
        }
        let locked = parse_transaction_xml(
            br#"<Transaction service="WFS" version="2.0.0" lockId="lock-0000000000000001" releaseAction="ALL"><Delete typeName="demo:roads"><Filter><ResourceId rid="roads.1"/></Filter></Delete></Transaction>"#,
            &catalog(),
            TransactionXmlLimits::default(),
        )
        .unwrap();
        assert_eq!(locked.lock_id.as_deref(), Some("lock-0000000000000001"));
        assert_eq!(locked.release_action, LockAction::All);
        let partial_release = parse_transaction_xml(
            br#"<Transaction service="WFS" version="2.0.0" lockId="lock-0000000000000001" releaseAction="SOME"><Delete typeName="demo:roads"><Filter><ResourceId rid="roads.1"/></Filter></Delete></Transaction>"#,
            &catalog(),
            TransactionXmlLimits::default(),
        )
        .unwrap();
        assert_eq!(partial_release.release_action, LockAction::Some);
        let empty_release = parse_transaction_xml(
            br#"<Transaction service="WFS" version="2.0.0" lockId="lock-0000000000000001" releaseAction="ALL"/>"#,
            &catalog(),
            TransactionXmlLimits::default(),
        )
        .unwrap();
        assert_eq!(empty_release.operations, [] as [TransactionOperation; 0]);
        assert_eq!(
            empty_release.lock_id.as_deref(),
            Some("lock-0000000000000001")
        );
        assert!(
            parse_transaction_xml(
                b"<Transaction/>",
                &catalog(),
                TransactionXmlLimits {
                    max_input_bytes: 4,
                    ..TransactionXmlLimits::default()
                }
            )
            .is_err()
        );
    }

    #[test]
    fn parses_bounded_owner_neutral_lock_feature_plan() {
        let kvp = context(
            b"SERVICE=WFS&REQUEST=LockFeature&VERSION=2.0.0&TYPENAMES=demo%3Aroads&EXPIRY=20&LOCKACTION=ALL",
        );
        let kvp_plan = plan_lock_feature(&kvp, &catalog(), 100).unwrap();
        assert_eq!(kvp_plan.duration, Duration::from_secs(20));
        assert_eq!(kvp_plan.action, LockAction::All);
        assert_eq!(kvp_plan.queries[0].type_name, "demo:roads");

        let xml = br#"<?xml version="1.0" encoding="UTF-8"?><wfs:LockFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:fes="http://www.opengis.net/fes/2.0" service="WFS" version="2.0.0" expiry="5" lockAction="ALL"><wfs:Query xmlns:alternate="urn:demo&amp;roads" typeNames="alternate:roads"><fes:Filter><fes:ResourceId rid="roads.1"/></fes:Filter></wfs:Query></wfs:LockFeature>"#;
        let request = request_context_from_xml("cite-lock".into(), xml, 16_384).unwrap();
        let plan = parse_lock_feature_xml_with_context(
            xml,
            &catalog(),
            Some(&request),
            TransactionXmlLimits::default(),
        )
        .unwrap();
        assert_eq!(plan.version, V200);
        assert_eq!(plan.duration, Duration::from_secs(5));
        assert_eq!(plan.action, LockAction::All);
        let query = &plan.queries[0];
        assert_eq!(query.type_name, "demo:roads");
        assert!(matches!(
            query.predicate,
            Some(tastegeo_datastore_api::Predicate::ResourceId(ref id)) if id == "1"
        ));

        let some = parse_lock_feature_xml(
            br#"<LockFeature version="2.0.0" expiry="5" lockAction="SOME"><Query typeNames="demo:roads"/></LockFeature>"#,
            &catalog(),
            TransactionXmlLimits::default(),
        )
        .unwrap();
        assert_eq!(some.action, LockAction::Some);
        let multiple = parse_lock_feature_xml(
            br#"<LockFeature version="2.0.0" expiry="5"><Query typeNames="demo:roads"><Filter><ResourceId rid="roads.1"/></Filter></Query><Query typeNames="demo:roads"><Filter><ResourceId rid="roads.2"/></Filter></Query></LockFeature>"#,
            &catalog(),
            TransactionXmlLimits::default(),
        )
        .unwrap();
        assert_eq!(multiple.queries.len(), 2);
        assert!(parse_lock_feature_xml(
            br#"<LockFeature version="2.0.0" expiry="5"><Query typeNames="demo:roads"/><Query typeNames="demo:roads"/></LockFeature>"#,
            &catalog(),
            TransactionXmlLimits { max_operations: 1, ..TransactionXmlLimits::default() },
        ).is_err());
        let refresh = parse_lock_feature_xml(
            br#"<LockFeature service="WFS" version="2.0.0" lockId="lock-0000000000000001"/>"#,
            &catalog(),
            TransactionXmlLimits::default(),
        )
        .unwrap();
        assert_eq!(refresh.queries, [] as [tastegeo_datastore_api::Query; 0]);
        assert_eq!(refresh.lock_id.as_deref(), Some("lock-0000000000000001"));

        let defaulted = parse_lock_feature_xml(
            br#"<LockFeature version="2.0.0"><Query typeNames="demo:roads"/></LockFeature>"#,
            &catalog(),
            TransactionXmlLimits::default(),
        )
        .unwrap();
        assert_eq!(defaulted.duration, Duration::from_secs(300));
        let stored = parse_lock_feature_xml(
            br#"<LockFeature version="2.0.0"><StoredQuery id="urn:ogc:def:query:OGC-WFS::GetFeatureById"><Parameter name="id">demo:roads.2</Parameter></StoredQuery></LockFeature>"#,
            &catalog(),
            TransactionXmlLimits::default(),
        )
        .unwrap();
        assert_eq!(
            stored.queries[0].predicate,
            Some(tastegeo_datastore_api::Predicate::Exclude)
        );
        let stored_202 = parse_lock_feature_xml(
            br#"<wfs:LockFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.2"><wfs:StoredQuery id="http://www.opengis.net/def/query/OGC-WFS/0/GetFeatureById"><wfs:Parameter name="id"> demo:roads.2 </wfs:Parameter></wfs:StoredQuery></wfs:LockFeature>"#,
            &catalog(),
            TransactionXmlLimits::default(),
        )
        .unwrap();
        assert_eq!(stored_202.version, V202);
        assert_eq!(
            stored_202.queries[0].predicate,
            Some(tastegeo_datastore_api::Predicate::Exclude)
        );

        for invalid in [
            br#"<LockFeature version="2.0.0" expiry="0"><Query typeNames="demo:roads"/></LockFeature>"#.as_slice(),
            br#"<LockFeature version="2.0.0" expiry="5" lockAction="MAYBE"><Query typeNames="demo:roads"/></LockFeature>"#.as_slice(),
            br#"<LockFeature version="2.0.0" lockId="unsafe/token"/>"#.as_slice(),
            br#"<LockFeature version="2.0.0" lockId="lock-1"><Query typeNames="demo:roads"/></LockFeature>"#.as_slice(),
            br#"<!DOCTYPE x><LockFeature version="2.0.0" expiry="5"><Query typeNames="demo:roads"/></LockFeature>"#.as_slice(),
        ] {
            assert!(parse_lock_feature_xml(
                invalid,
                &catalog(),
                TransactionXmlLimits::default()
            )
            .is_err());
        }
    }

    #[test]
    fn wfs_202_lock_id_with_query_uses_operation_parsing_failed() {
        let combined_202 = br#"<LockFeature service="WFS" version="2.0.2" lockId="lock-0000000000000001"><Query typeNames="demo:roads"/></LockFeature>"#;
        assert_eq!(
            parse_lock_feature_xml(combined_202, &catalog(), TransactionXmlLimits::default(),),
            Err(WfsError::OperationParsingFailed),
        );

        let combined_200 = br#"<LockFeature service="WFS" version="2.0.0" lockId="lock-0000000000000001"><Query typeNames="demo:roads"/></LockFeature>"#;
        assert_eq!(
            parse_lock_feature_xml(combined_200, &catalog(), TransactionXmlLimits::default(),),
            Err(WfsError::InvalidParameter("LOCKID")),
        );

        let query_202 = br#"<LockFeature service="WFS" version="2.0.2"><Query typeNames="demo:roads"/></LockFeature>"#;
        let plan =
            parse_lock_feature_xml(query_202, &catalog(), TransactionXmlLimits::default()).unwrap();
        assert_eq!(plan.version, V202);
    }

    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "one table-driven test keeps the complete XML lock contract together"
    )]
    fn parses_bounded_get_feature_with_lock_all_gml_profile() {
        let plan = parse_get_feature_with_lock_xml(
            br#"<wfs:GetFeatureWithLock xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:fes="http://www.opengis.net/fes/2.0" service="WFS" version="2.0.0" expiry="5" lockAction="ALL" outputFormat="application/gml+xml; version=3.2"><wfs:Query typeNames="demo:roads"><fes:Filter><fes:ResourceId rid="roads.1"/></fes:Filter></wfs:Query></wfs:GetFeatureWithLock>"#,
            &catalog(),
            TransactionXmlLimits::default(),
            10,
        )
        .unwrap();
        assert_eq!(plan.queries.len(), 1);
        assert_eq!(plan.queries[0].feature.version, V200);
        assert_eq!(plan.queries[0].feature.type_name, "demo:roads");
        assert_eq!(plan.offset, 0);
        assert_eq!(plan.limit, 10);
        assert_eq!(plan.duration, Duration::from_secs(5));
        assert_eq!(plan.action, LockAction::All);
        assert!(matches!(
            plan.queries[0].query.predicate,
            Some(tastegeo_datastore_api::Predicate::ResourceId(ref id)) if id == "1"
        ));
        let partial = parse_get_feature_with_lock_xml(
            br#"<GetFeatureWithLock version="2.0.0" expiry="5" lockAction="SOME" resolve="none"><Query typeNames="demo:roads"/></GetFeatureWithLock>"#,
            &catalog(),
            TransactionXmlLimits::default(),
            10,
        )
        .unwrap();
        assert_eq!(partial.action, LockAction::Some);
        let local = parse_get_feature_with_lock_xml(
            br#"<GetFeatureWithLock version="2.0.0" expiry="5" resolve="local"><Query typeNames="demo:roads"/></GetFeatureWithLock>"#,
            &catalog(),
            TransactionXmlLimits::default(),
            10,
        )
        .unwrap();
        assert_eq!(local.queries.len(), 1);
        let defaulted = parse_get_feature_with_lock_xml(
            br#"<GetFeatureWithLock version="2.0.0"><Query typeNames="demo:roads"/></GetFeatureWithLock>"#,
            &catalog(),
            TransactionXmlLimits::default(),
            10,
        )
        .unwrap();
        assert_eq!(defaulted.duration, Duration::from_secs(300));
        assert_eq!(
            parse_get_feature_with_lock_xml(
                br#"<GetFeatureWithLock version="2.0.0" resultType="hits"><Query typeNames="demo:roads"/></GetFeatureWithLock>"#,
                &catalog(),
                TransactionXmlLimits::default(),
                10,
            ),
            Err(WfsError::InvalidParameter("RESULTTYPE"))
        );
        let shaped = parse_get_feature_with_lock_xml(
            br#"<GetFeatureWithLock version="2.0.0" expiry="5" count="7" startIndex="2"><Query typeNames="demo:roads"><ValueReference>name</ValueReference><SortBy><SortProperty><ValueReference>name</ValueReference><SortOrder>D</SortOrder></SortProperty></SortBy></Query></GetFeatureWithLock>"#,
            &catalog(),
            TransactionXmlLimits::default(),
            5,
        )
        .unwrap();
        assert_eq!(shaped.offset, 2);
        assert_eq!(shaped.limit, 5);
        assert_eq!(
            shaped.queries[0].query.properties,
            Some(vec!["name".to_owned()])
        );
        assert_eq!(
            shaped.queries[0].feature.properties,
            shaped.queries[0].query.properties
        );
        assert_eq!(
            shaped.queries[0].query.sort,
            vec![SortBy {
                property: "name".to_owned(),
                direction: SortDirection::Descending,
            }]
        );
        for invalid in [
            br#"<GetFeatureWithLock version="2.0.0" expiry="5" lockAction="MAYBE"><Query typeNames="demo:roads"/></GetFeatureWithLock>"#.as_slice(),
            br#"<GetFeatureWithLock version="2.0.0" expiry="5" outputFormat="application/json"><Query typeNames="demo:roads"/></GetFeatureWithLock>"#.as_slice(),
            br#"<GetFeatureWithLock version="1.2.0" expiry="5"><Query typeNames="demo:roads"/></GetFeatureWithLock>"#.as_slice(),
            br#"<GetFeatureWithLock version="2.0.0" expiry="0"><Query typeNames="demo:roads"/></GetFeatureWithLock>"#.as_slice(),
            br#"<GetFeatureWithLock version="2.0.0" expiry="5" count="0"><Query typeNames="demo:roads"/></GetFeatureWithLock>"#.as_slice(),
            br#"<GetFeatureWithLock version="2.0.0" expiry="5" startIndex="-1"><Query typeNames="demo:roads"/></GetFeatureWithLock>"#.as_slice(),
            br#"<GetFeatureWithLock version="2.0.0" expiry="5" resolve="all"><Query typeNames="demo:roads"/></GetFeatureWithLock>"#.as_slice(),
            br#"<GetFeatureWithLock version="2.0.0" expiry="5" resolveDepth="1"><Query typeNames="demo:roads"/></GetFeatureWithLock>"#.as_slice(),
            br#"<GetFeatureWithLock version="2.0.0" expiry="5" resolveTimeout="30"><Query typeNames="demo:roads"/></GetFeatureWithLock>"#.as_slice(),
            br#"<GetFeatureWithLock version="2.0.0" expiry="5"><Query typeNames="demo:roads"><ValueReference>missing</ValueReference></Query></GetFeatureWithLock>"#.as_slice(),
            br#"<GetFeatureWithLock version="2.0.0" expiry="5"><Query typeNames="demo:roads"><SortBy><SortProperty><ValueReference>name</ValueReference><SortOrder>SIDEWAYS</SortOrder></SortProperty></SortBy></Query></GetFeatureWithLock>"#.as_slice(),
        ] {
            assert!(parse_get_feature_with_lock_xml(
                invalid,
                &catalog(),
                TransactionXmlLimits::default(),
                10,
            )
            .is_err());
        }
        let multi = parse_get_feature_with_lock_xml(
            br#"<GetFeatureWithLock version="2.0.0" expiry="5"><Query typeNames="demo:roads"><Filter><ResourceId rid="roads.1"/></Filter></Query><Query typeNames="demo:roads"><Filter><ResourceId rid="roads.2"/></Filter></Query></GetFeatureWithLock>"#,
            &catalog(),
            TransactionXmlLimits::default(),
            10,
        )
        .unwrap();
        assert_eq!(multi.queries.len(), 2);
    }

    #[test]
    fn rejects_get_feature_with_lock_xml_stored_query_like_reference() {
        let stored_xml = br#"<wfs:GetFeatureWithLock xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0" expiry="5"><wfs:StoredQuery id="urn:ogc:def:query:OGC-WFS::GetFeatureById"><wfs:Parameter name="ID">demo:roads.2</wfs:Parameter></wfs:StoredQuery></wfs:GetFeatureWithLock>"#;
        assert_eq!(
            request_context_from_xml("stored-lock".into(), stored_xml, 4096),
            Err(WfsError::InvalidParameter("STOREDQUERY_ID"))
        );
        assert_eq!(
            parse_get_feature_with_lock_xml(
                stored_xml,
                &catalog(),
                TransactionXmlLimits::default(),
                10,
            ),
            Err(WfsError::InvalidParameter("STOREDQUERY_ID"))
        );

        for invalid in [
            br#"<GetFeatureWithLock version="2.0.0" expiry="5"><StoredQuery id="custom"><Parameter name="ID">demo:roads.2</Parameter></StoredQuery></GetFeatureWithLock>"#.as_slice(),
            br#"<GetFeatureWithLock version="2.0.0" expiry="5"><StoredQuery id="urn:ogc:def:query:OGC-WFS::GetFeatureById"/></GetFeatureWithLock>"#.as_slice(),
            br#"<GetFeatureWithLock version="2.0.0" expiry="5"><StoredQuery id="urn:ogc:def:query:OGC-WFS::GetFeatureById"><Parameter name="OTHER">demo:roads.2</Parameter></StoredQuery></GetFeatureWithLock>"#.as_slice(),
            br#"<GetFeatureWithLock version="2.0.0" expiry="5"><StoredQuery id="urn:ogc:def:query:OGC-WFS::GetFeatureById"><Parameter name="ID">demo:roads.1</Parameter><Parameter name="ID">demo:roads.2</Parameter></StoredQuery></GetFeatureWithLock>"#.as_slice(),
            br#"<GetFeatureWithLock version="2.0.0" expiry="5"><StoredQuery id="urn:ogc:def:query:OGC-WFS::GetFeatureById"><Parameter name="ID">demo:roads.2</Parameter></StoredQuery><Query typeNames="demo:roads"/></GetFeatureWithLock>"#.as_slice(),
        ] {
            assert_eq!(
                request_context_from_xml("invalid-stored-lock".into(), invalid, 4096),
                Err(WfsError::InvalidParameter("STOREDQUERY_ID"))
            );
        }
    }

    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "one table-driven test keeps the complete KVP lock contract together"
    )]
    fn plans_bounded_get_feature_with_lock_kvp_gml_profile() {
        let context = RequestContext::from_query(
            "kvp-lock".into(),
            b"SERVICE=WFS&REQUEST=GetFeatureWithLock&VERSION=2.0.0&TYPENAMES=demo%3Aroads&PROPERTYNAME=name&CQL_FILTER=name%3D%27Main%20Road%27&SORTBY=name%20D&STARTINDEX=2&COUNT=7&EXPIRY=5&LOCKACTION=SOME&OUTPUTFORMAT=application%2Fgml%2Bxml%3B%20version%3D3.2",
        )
        .unwrap();
        let plan = plan_get_feature_with_lock(&context, &catalog(), 5).unwrap();

        assert_eq!(plan.queries.len(), 1);
        assert_eq!(plan.offset, 2);
        assert_eq!(plan.limit, 5);
        assert_eq!(plan.duration, Duration::from_secs(5));
        assert_eq!(plan.action, LockAction::Some);
        assert_eq!(plan.queries[0].feature.type_name, "demo:roads");
        assert_eq!(
            plan.queries[0].feature.feature_namespace_uri.as_deref(),
            Some("urn:demo&roads")
        );
        assert_eq!(
            plan.queries[0].query.properties,
            Some(vec!["name".to_owned()])
        );
        assert!(plan.queries[0].query.predicate.is_some());
        assert_eq!(
            plan.queries[0].query.sort,
            vec![SortBy {
                property: "name".to_owned(),
                direction: SortDirection::Descending,
            }]
        );
        assert_eq!(plan.queries[0].query.offset, 0);
        assert_eq!(plan.queries[0].query.limit, None);

        let inferred = RequestContext::from_query(
            "kvp-lock-resource".into(),
            b"SERVICE=WFS&REQUEST=GetFeatureWithLock&VERSION=2.0.0&RESOURCEID=demo%3Aroads.1&EXPIRY=5",
        )
        .unwrap();
        let inferred = plan_get_feature_with_lock(&inferred, &catalog(), 10).unwrap();
        assert_eq!(inferred.queries[0].feature.type_name, "demo:roads");
        assert_eq!(
            inferred.queries[0].query.predicate,
            Some(tastegeo_datastore_api::Predicate::Exclude)
        );
        let local = RequestContext::from_query(
            "kvp-lock-local-resource".into(),
            b"SERVICE=WFS&REQUEST=GetFeatureWithLock&VERSION=2.0.0&RESOURCEID=roads.1&EXPIRY=5",
        )
        .unwrap();
        let local = plan_get_feature_with_lock(&local, &catalog(), 10).unwrap();
        assert_eq!(local.queries[0].feature.type_name, "demo:roads");
        assert_eq!(
            local.queries[0].query.predicate,
            Some(tastegeo_datastore_api::Predicate::ResourceId("1".into()))
        );

        let mut multi_catalog = catalog();
        let mut lakes = multi_catalog.feature_types[0].clone();
        lakes.name = "water:lakes".into();
        lakes.title = "Lakes".into();
        lakes.namespace_uri = "urn:water".into();
        lakes.schema.name = "lakes".into();
        multi_catalog.feature_types.push(lakes);
        let mut serializer = form_urlencoded::Serializer::new(String::new());
        serializer.append_pair("SERVICE", "WFS");
        serializer.append_pair("REQUEST", "GetFeatureWithLock");
        serializer.append_pair("VERSION", "2.0.0");
        serializer.append_pair("TYPENAMES", "(demo:roads)(water:lakes)");
        serializer.append_pair("PROPERTYNAME", "(name)(name)");
        serializer.append_pair("SORTBY", "(name A)(name D)");
        serializer.append_pair("STARTINDEX", "1");
        serializer.append_pair("COUNT", "2");
        serializer.append_pair("EXPIRY", "5");
        let multi_context =
            RequestContext::from_query("kvp-lock-multi".into(), serializer.finish().as_bytes())
                .unwrap();
        let multi = plan_get_feature_with_lock(&multi_context, &multi_catalog, 10).unwrap();
        assert_eq!(multi.queries.len(), 2);
        assert_eq!(multi.offset, 1);
        assert_eq!(multi.limit, 2);
        assert_eq!(multi.queries[0].feature.type_name, "demo:roads");
        assert_eq!(multi.queries[1].feature.type_name, "water:lakes");
        assert_eq!(
            multi.queries[1].query.sort,
            vec![SortBy {
                property: "name".into(),
                direction: SortDirection::Descending,
            }]
        );
        assert_eq!(
            canonical_get_feature_with_lock_type_names(&multi_context, &multi_catalog).unwrap(),
            vec!["demo:roads", "water:lakes"]
        );

        for query in [
            "SERVICE=WFS&REQUEST=GetFeatureWithLock&VERSION=1.2.0&TYPENAMES=demo%3Aroads&EXPIRY=5",
            "SERVICE=WFS&REQUEST=GetFeatureWithLock&VERSION=2.0.0&TYPENAMES=demo%3Aroads&EXPIRY=0",
            "SERVICE=WFS&REQUEST=GetFeatureWithLock&VERSION=2.0.0&TYPENAMES=demo%3Aroads&EXPIRY=5&LOCKACTION=MAYBE",
            "SERVICE=WFS&REQUEST=GetFeatureWithLock&VERSION=2.0.0&TYPENAMES=demo%3Aroads&EXPIRY=5&COUNT=0",
            "SERVICE=WFS&REQUEST=GetFeatureWithLock&VERSION=2.0.0&TYPENAMES=demo%3Aroads&EXPIRY=5&OUTPUTFORMAT=application%2Fjson",
            "SERVICE=WFS&REQUEST=GetFeatureWithLock&VERSION=2.0.0&TYPENAMES=demo%3Aroads&EXPIRY=5&RESULTTYPE=hits",
            "SERVICE=WFS&REQUEST=GetFeatureWithLock&VERSION=2.0.0&TYPENAMES=demo%3Aroads&EXPIRY=5&EXPIRY=6",
            "SERVICE=WFS&REQUEST=GetFeatureWithLock&VERSION=2.0.0&TYPENAMES=demo%3Aroads&EXPIRY=5&RESOLVE=all",
            "SERVICE=WFS&REQUEST=GetFeatureWithLock&VERSION=2.0.0&TYPENAMES=demo%3Aroads&EXPIRY=5&RESOLVEDEPTH=1",
            "SERVICE=WFS&REQUEST=GetFeatureWithLock&VERSION=2.0.0&TYPENAMES=demo%3Aroads&EXPIRY=5&RESOLVETIMEOUT=30",
        ] {
            let context =
                RequestContext::from_query("invalid-kvp-lock".into(), query.as_bytes()).unwrap();
            assert!(
                plan_get_feature_with_lock(&context, &catalog(), 10).is_err(),
                "unexpectedly accepted {query}"
            );
        }
        let defaulted = RequestContext::from_query(
            "default-kvp-lock".into(),
            b"SERVICE=WFS&REQUEST=GetFeatureWithLock&VERSION=2.0.0&TYPENAMES=demo%3Aroads",
        )
        .unwrap();
        assert_eq!(
            plan_get_feature_with_lock(&defaulted, &catalog(), 10)
                .unwrap()
                .duration,
            Duration::from_secs(300)
        );
    }

    #[test]
    fn rejects_excessive_or_joined_get_feature_with_lock_kvp_groups() {
        let passive_resolve = RequestContext::from_query(
            "kvp-lock-resolve-none".into(),
            b"SERVICE=WFS&REQUEST=GetFeatureWithLock&VERSION=2.0.0&TYPENAMES=demo%3Aroads&EXPIRY=5&RESOLVE=none",
        )
        .unwrap();
        assert!(plan_get_feature_with_lock(&passive_resolve, &catalog(), 10).is_ok());
        let local_resolve = RequestContext::from_query(
            "kvp-lock-resolve-local".into(),
            b"SERVICE=WFS&REQUEST=GetFeatureWithLock&VERSION=2.0.0&TYPENAMES=demo%3Aroads&EXPIRY=5&RESOLVE=local",
        )
        .unwrap();
        assert!(plan_get_feature_with_lock(&local_resolve, &catalog(), 10).is_ok());

        let mut excessive = form_urlencoded::Serializer::new(String::new());
        excessive.append_pair("SERVICE", "WFS");
        excessive.append_pair("REQUEST", "GetFeatureWithLock");
        excessive.append_pair("VERSION", "2.0.0");
        for _ in 0..33 {
            excessive.append_pair("TYPENAMES", "demo:roads");
        }
        excessive.append_pair("EXPIRY", "5");
        let excessive =
            RequestContext::from_query("kvp-lock-excessive".into(), excessive.finish().as_bytes())
                .unwrap();
        assert_eq!(
            canonical_get_feature_with_lock_type_names(&excessive, &catalog()),
            Err(WfsError::InvalidParameter("TYPENAMES"))
        );
        assert_eq!(
            plan_get_feature_with_lock(&excessive, &catalog(), 10),
            Err(WfsError::InvalidParameter("TYPENAMES"))
        );

        let mut multi_catalog = catalog();
        let mut lakes = multi_catalog.feature_types[0].clone();
        lakes.name = "water:lakes".into();
        lakes.namespace_uri = "urn:water".into();
        multi_catalog.feature_types.push(lakes);
        let joined = RequestContext::from_query(
            "kvp-lock-join".into(),
            b"SERVICE=WFS&REQUEST=GetFeatureWithLock&VERSION=2.0.0&TYPENAMES=%28demo%3Aroads%2Cwater%3Alakes%29&EXPIRY=5",
        )
        .unwrap();
        assert_eq!(
            canonical_get_feature_with_lock_type_names(&joined, &multi_catalog),
            Err(WfsError::InvalidParameter("TYPENAMES"))
        );
        assert!(plan_get_feature_with_lock(&joined, &multi_catalog, 10).is_err());

        let stored = RequestContext::from_query(
            "kvp-lock-stored".into(),
            b"SERVICE=WFS&REQUEST=GetFeatureWithLock&VERSION=2.0.0&STOREDQUERY_ID=urn%3Aogc%3Adef%3Aquery%3AOGC-WFS%3A%3AGetFeatureById&ID=demo%3Aroads.2&EXPIRY=5",
        )
        .unwrap();
        assert_eq!(
            canonical_get_feature_with_lock_type_names(&stored, &catalog()),
            Err(WfsError::InvalidParameter("STOREDQUERY_ID"))
        );
        assert_eq!(
            plan_get_feature_with_lock(&stored, &catalog(), 10),
            Err(WfsError::InvalidParameter("STOREDQUERY_ID"))
        );
    }

    struct MockStore {
        schema: FeatureType,
        features: Vec<Feature>,
    }

    struct MultiTypeMockStore {
        entries: BTreeMap<String, (FeatureType, Vec<Feature>)>,
    }

    struct SequencedStore {
        schema: FeatureType,
        snapshots: Mutex<VecDeque<Vec<Feature>>>,
    }

    #[async_trait]
    impl VectorStore for SequencedStore {
        fn capabilities(&self) -> Capabilities {
            Capabilities::new([
                Capability::Streaming,
                Capability::Projection,
                Capability::Filter,
                Capability::Bbox,
                Capability::Sort,
                Capability::Paging,
            ])
        }

        async fn feature_types(
            &self,
            _context: &QueryContext,
        ) -> Result<Vec<FeatureType>, StoreError> {
            Ok(vec![self.schema.clone()])
        }

        async fn schema(
            &self,
            _context: &QueryContext,
            type_name: &str,
        ) -> Result<FeatureType, StoreError> {
            (type_name == self.schema.name)
                .then(|| self.schema.clone())
                .ok_or(StoreError::TypeNotFound)
        }

        async fn query(
            &self,
            _context: &QueryContext,
            _query: Query,
        ) -> Result<FeatureStream, StoreError> {
            let snapshot = self
                .snapshots
                .lock()
                .map_err(|_| StoreError::TransactionFailed)?
                .pop_front()
                .ok_or(StoreError::TransactionFailed)?;
            Ok(Box::pin(stream::iter(snapshot.into_iter().map(Ok))))
        }

        async fn begin(
            &self,
            _context: &QueryContext,
            _mode: TransactionMode,
        ) -> Result<Box<dyn Transaction>, StoreError> {
            Err(StoreError::TransactionFailed)
        }
    }

    struct AtomicStore {
        schema: FeatureType,
        committed: Arc<Mutex<Vec<Feature>>>,
        fail_delete: bool,
        writable: bool,
    }

    fn atomic_store(
        schema: FeatureType,
        committed: Arc<Mutex<Vec<Feature>>>,
        fail_delete: bool,
        writable: bool,
    ) -> AtomicStore {
        AtomicStore {
            schema,
            committed,
            fail_delete,
            writable,
        }
    }

    #[async_trait]
    impl VectorStore for AtomicStore {
        fn capabilities(&self) -> Capabilities {
            if self.writable {
                Capabilities::new([
                    Capability::Transactions,
                    Capability::Insert,
                    Capability::Update,
                    Capability::Delete,
                ])
            } else {
                Capabilities::default()
            }
        }

        async fn feature_types(
            &self,
            _context: &QueryContext,
        ) -> Result<Vec<FeatureType>, StoreError> {
            Ok(vec![self.schema.clone()])
        }

        async fn schema(
            &self,
            _context: &QueryContext,
            type_name: &str,
        ) -> Result<FeatureType, StoreError> {
            (type_name == self.schema.name)
                .then(|| self.schema.clone())
                .ok_or(StoreError::TypeNotFound)
        }

        async fn query(
            &self,
            _context: &QueryContext,
            _query: Query,
        ) -> Result<FeatureStream, StoreError> {
            Ok(Box::pin(stream::iter(
                self.committed.lock().unwrap().clone().into_iter().map(Ok),
            )))
        }

        async fn begin(
            &self,
            _context: &QueryContext,
            mode: TransactionMode,
        ) -> Result<Box<dyn Transaction>, StoreError> {
            if !self.writable || mode != TransactionMode::ReadWrite {
                return Err(StoreError::TransactionFailed);
            }
            Ok(Box::new(AtomicTransaction {
                schema: self.schema.clone(),
                staged: self.committed.lock().unwrap().clone(),
                committed: Arc::clone(&self.committed),
                fail_delete: self.fail_delete,
            }))
        }
    }

    struct AtomicTransaction {
        schema: FeatureType,
        staged: Vec<Feature>,
        committed: Arc<Mutex<Vec<Feature>>>,
        fail_delete: bool,
    }

    #[async_trait]
    impl Transaction for AtomicTransaction {
        async fn query(
            &mut self,
            _context: &QueryContext,
            _query: Query,
        ) -> Result<FeatureStream, StoreError> {
            Ok(Box::pin(stream::iter(
                self.staged.clone().into_iter().map(Ok),
            )))
        }

        async fn insert(
            &mut self,
            _context: &QueryContext,
            type_name: &str,
            features: Vec<Feature>,
        ) -> Result<Vec<String>, StoreError> {
            if type_name != self.schema.name {
                return Err(StoreError::TypeNotFound);
            }
            for feature in &features {
                feature.validate(&self.schema, GeometryLimits::default())?;
            }
            let ids = features.iter().map(|feature| feature.id.clone()).collect();
            self.staged.extend(features);
            Ok(ids)
        }

        async fn update(
            &mut self,
            _context: &QueryContext,
            query: Query,
            values: BTreeMap<String, Value>,
        ) -> Result<u64, StoreError> {
            query.validate(&self.schema)?;
            for feature in &mut self.staged {
                feature.values.extend(values.clone());
            }
            u64::try_from(self.staged.len()).map_err(|_| StoreError::TransactionFailed)
        }

        async fn delete(
            &mut self,
            _context: &QueryContext,
            query: Query,
        ) -> Result<u64, StoreError> {
            query.validate(&self.schema)?;
            if self.fail_delete {
                return Err(StoreError::TransactionFailed);
            }
            let count =
                u64::try_from(self.staged.len()).map_err(|_| StoreError::TransactionFailed)?;
            self.staged.clear();
            Ok(count)
        }

        async fn commit(self: Box<Self>) -> Result<(), StoreError> {
            *self.committed.lock().unwrap() = self.staged;
            Ok(())
        }

        async fn rollback(self: Box<Self>) -> Result<(), StoreError> {
            Ok(())
        }
    }

    #[async_trait]
    impl VectorStore for MockStore {
        fn capabilities(&self) -> Capabilities {
            Capabilities::new([
                Capability::Streaming,
                Capability::Projection,
                Capability::Filter,
                Capability::Bbox,
                Capability::Sort,
                Capability::Paging,
            ])
        }

        async fn feature_types(
            &self,
            _context: &QueryContext,
        ) -> Result<Vec<FeatureType>, StoreError> {
            Ok(vec![self.schema.clone()])
        }

        async fn schema(
            &self,
            _context: &QueryContext,
            type_name: &str,
        ) -> Result<FeatureType, StoreError> {
            (type_name == self.schema.name)
                .then(|| self.schema.clone())
                .ok_or(StoreError::TypeNotFound)
        }

        async fn query(
            &self,
            _context: &QueryContext,
            query: Query,
        ) -> Result<FeatureStream, StoreError> {
            let mut features = self.features.clone();
            for ordering in query.sort.iter().rev() {
                features.sort_by(|left, right| {
                    let order = format!("{:?}", left.values.get(&ordering.property))
                        .cmp(&format!("{:?}", right.values.get(&ordering.property)));
                    match ordering.direction {
                        SortDirection::Ascending => order,
                        SortDirection::Descending => order.reverse(),
                    }
                });
            }
            let limit = query.limit.map_or(usize::MAX, |value| {
                usize::try_from(value).unwrap_or(usize::MAX)
            });
            let properties = query.properties;
            let offset = usize::try_from(query.offset).unwrap_or(usize::MAX);
            let features = features
                .into_iter()
                .skip(offset)
                .take(limit)
                .map(move |mut feature| {
                    if let Some(properties) = &properties {
                        feature
                            .values
                            .retain(|name, _| properties.iter().any(|property| property == name));
                    }
                    Ok(feature)
                });
            Ok(Box::pin(stream::iter(features)))
        }

        async fn begin(
            &self,
            _context: &QueryContext,
            _mode: TransactionMode,
        ) -> Result<Box<dyn Transaction>, StoreError> {
            Err(StoreError::TransactionFailed)
        }
    }

    #[async_trait]
    impl VectorStore for MultiTypeMockStore {
        fn capabilities(&self) -> Capabilities {
            Capabilities::new([
                Capability::Streaming,
                Capability::Projection,
                Capability::Filter,
                Capability::Sort,
                Capability::Paging,
                Capability::StandardJoins,
                Capability::SpatialJoins,
                Capability::TemporalJoins,
            ])
        }

        async fn feature_types(
            &self,
            _context: &QueryContext,
        ) -> Result<Vec<FeatureType>, StoreError> {
            Ok(self
                .entries
                .values()
                .map(|(schema, _)| schema.clone())
                .collect())
        }

        async fn schema(
            &self,
            _context: &QueryContext,
            type_name: &str,
        ) -> Result<FeatureType, StoreError> {
            self.entries
                .get(type_name)
                .map(|(schema, _)| schema.clone())
                .ok_or(StoreError::TypeNotFound)
        }

        async fn query(
            &self,
            _context: &QueryContext,
            query: Query,
        ) -> Result<FeatureStream, StoreError> {
            let (schema, stored) = self
                .entries
                .get(&query.type_name)
                .ok_or(StoreError::TypeNotFound)?;
            query.validate(schema)?;
            let limit = query.limit.map_or(usize::MAX, |value| {
                usize::try_from(value).unwrap_or(usize::MAX)
            });
            let offset = usize::try_from(query.offset).unwrap_or(usize::MAX);
            Ok(Box::pin(stream::iter(
                stored.clone().into_iter().skip(offset).take(limit).map(Ok),
            )))
        }

        async fn join(
            &self,
            _context: &QueryContext,
            query: JoinQuery,
        ) -> Result<JoinStream, StoreError> {
            let schemas = query
                .sources
                .iter()
                .map(|source| {
                    self.entries
                        .get(&source.type_name)
                        .map(|(schema, _)| schema.clone())
                        .ok_or(StoreError::TypeNotFound)
                })
                .collect::<Result<Vec<_>, _>>()?;
            query.validate(&schemas)?;
            let members = query
                .sources
                .iter()
                .map(|source| {
                    let mut feature = self
                        .entries
                        .get(&source.type_name)
                        .and_then(|(_, features)| features.first())
                        .cloned()
                        .ok_or(StoreError::InvalidFeature)?;
                    if let Some(properties) = &source.properties {
                        feature
                            .values
                            .retain(|name, _| properties.iter().any(|property| property == name));
                    }
                    Ok(tastegeo_datastore_api::JoinedFeatureMember {
                        source: source.alias.clone(),
                        type_name: source.type_name.clone(),
                        feature,
                    })
                })
                .collect::<Result<Vec<_>, StoreError>>()?;
            Ok(Box::pin(stream::iter([Ok(JoinedFeature { members })])))
        }

        async fn begin(
            &self,
            _context: &QueryContext,
            _mode: TransactionMode,
        ) -> Result<Box<dyn Transaction>, StoreError> {
            Err(StoreError::TransactionFailed)
        }
    }

    #[tokio::test]
    async fn lock_execution_is_bounded_atomic_and_owner_bound() {
        let mut schema = catalog().feature_types[0].schema.clone();
        schema.name = "demo:roads".into();
        let features = ["1", "2"]
            .into_iter()
            .map(|id| Feature {
                id: id.into(),
                values: BTreeMap::from([
                    (
                        "geom".into(),
                        Value::Geometry(Geometry::Point(Some(Coordinate::xy(127.0, 37.0)))),
                    ),
                    ("name".into(), Value::String(format!("Road {id}"))),
                ]),
            })
            .collect();
        let store = MockStore { schema, features };
        let plan = parse_lock_feature_xml(
            br#"<LockFeature service="WFS" version="2.0.0" expiry="5"><Query typeNames="demo:roads"/></LockFeature>"#,
            &catalog(),
            TransactionXmlLimits::default(),
        )
        .unwrap();
        let manager = FeatureLockManager::new(2, 4, Duration::from_secs(10));
        let context = QueryContext::new("lock-query", 2);
        let result = execute_lock_feature(&store, &manager, &context, "owner-a", &plan)
            .await
            .unwrap();
        assert_eq!(result.resource_ids, vec!["roads.1", "roads.2"]);
        assert_eq!(
            result.not_locked_resource_ids,
            [] as [std::string::String; 0]
        );
        assert!(manager.validates(
            &result.lock_id,
            "owner-a",
            "demo:roads",
            &["1".into(), "2".into()]
        ));
        let refresh_plan = LockFeaturePlan {
            version: V200,
            queries: Vec::new(),
            lock_id: Some(result.lock_id.clone()),
            duration: Duration::ZERO,
            action: LockAction::All,
        };
        assert!(
            execute_lock_feature(&store, &manager, &context, "owner-b", &refresh_plan,)
                .await
                .is_err()
        );
        let refreshed = execute_lock_feature(&store, &manager, &context, "owner-a", &refresh_plan)
            .await
            .unwrap();
        assert_eq!(refreshed.lock_id, result.lock_id);
        assert_eq!(refreshed.resource_ids, [] as [std::string::String; 0]);
        assert!(
            execute_lock_feature(&store, &manager, &context, "owner-b", &plan)
                .await
                .is_err()
        );
        let mut some_plan = plan.clone();
        some_plan.action = LockAction::Some;
        let partial = execute_lock_feature(&store, &manager, &context, "owner-b", &some_plan)
            .await
            .unwrap();
        assert_eq!(partial.resource_ids, [] as [std::string::String; 0]);
        assert_eq!(partial.not_locked_resource_ids, ["roads.1", "roads.2"]);
        let partial_response = lock_feature_response(&partial, 4096).unwrap();
        assert!(
            String::from_utf8(partial_response.body)
                .unwrap()
                .contains("<wfs:FeaturesNotLocked>")
        );
        assert!(manager.release(&partial.lock_id, "owner-b"));
        assert!(!manager.release(&result.lock_id, "owner-b"));

        let response = lock_feature_response(&result, 4096).unwrap();
        let xml = String::from_utf8(response.body).unwrap();
        assert!(xml.contains("lockId=\"urn:uuid:"));
        assert_eq!(xml.matches("<fes:ResourceId").count(), 2);
        assert_eq!(
            lock_feature_response(&result, 32),
            Err(WfsError::OutputLimit)
        );
    }

    #[tokio::test]
    async fn lock_feature_revalidates_ids_and_releases_stale_acquisition() {
        for action in [LockAction::All, LockAction::Some] {
            let mut schema = catalog().feature_types[0].schema.clone();
            schema.name = "demo:roads".into();
            let feature = |id: &str| Feature {
                id: id.to_owned(),
                values: BTreeMap::from([
                    (
                        "geom".into(),
                        Value::Geometry(Geometry::Point(Some(Coordinate::xy(127.0, 37.0)))),
                    ),
                    ("name".into(), Value::String(format!("Road {id}"))),
                ]),
            };
            let store = SequencedStore {
                schema,
                snapshots: Mutex::new(VecDeque::from([vec![feature("1")], vec![feature("2")]])),
            };
            let plan = LockFeaturePlan {
                version: V200,
                queries: vec![Query {
                    type_name: "demo:roads".into(),
                    properties: None,
                    predicate: None,
                    bbox: None,
                    sort: Vec::new(),
                    offset: 0,
                    limit: Some(10),
                }],
                lock_id: None,
                duration: Duration::from_secs(5),
                action,
            };
            let manager = FeatureLockManager::new(2, 4, Duration::from_secs(10));
            assert_eq!(
                execute_lock_feature(
                    &store,
                    &manager,
                    &QueryContext::new("lock-revalidate", 10),
                    "owner-a",
                    &plan,
                )
                .await,
                Err(WfsError::InvalidQuery)
            );
            assert!(
                manager
                    .acquire_features(
                        "owner-b",
                        "demo:roads",
                        &["1".to_owned()],
                        Duration::from_secs(5),
                        LockAction::All,
                    )
                    .await
                    .is_ok(),
                "stale {action:?} acquisition must be cleaned"
            );
        }
    }

    #[tokio::test]
    async fn get_feature_with_lock_returns_the_leased_snapshot_and_cleans_output_failure() {
        let mut schema = catalog().feature_types[0].schema.clone();
        schema.name = "demo:roads".into();
        let feature = Feature {
            id: "1".into(),
            values: BTreeMap::from([
                (
                    "geom".into(),
                    Value::Geometry(Geometry::Point(Some(Coordinate::xy(127.0, 37.0)))),
                ),
                ("name".into(), Value::String("Main Road".into())),
            ]),
        };
        let store = MockStore {
            schema,
            features: vec![feature],
        };
        let plan = parse_get_feature_with_lock_xml(
            br#"<GetFeatureWithLock service="WFS" version="2.0.0" expiry="5"><Query typeNames="demo:roads"><Filter><ResourceId rid="roads.1"/></Filter></Query></GetFeatureWithLock>"#,
            &catalog(),
            TransactionXmlLimits::default(),
            10,
        )
        .unwrap();
        let manager = FeatureLockManager::new(2, 4, Duration::from_secs(10));
        let context = QueryContext::new("get-with-lock", 10);
        let response =
            execute_get_feature_with_lock(&store, &manager, &context, "owner-a", &plan, 16 * 1024)
                .await
                .unwrap();
        let xml = String::from_utf8(response.body).unwrap();
        let token = xml
            .split_once("lockId=\"")
            .and_then(|(_, tail)| tail.split_once('"'))
            .map(|(value, _)| value)
            .unwrap();
        assert!(xml.contains("gml:id=\"roads.1\""));
        assert!(manager.validates(token, "owner-a", "demo:roads", &["1".into()]));
        assert!(
            execute_get_feature_with_lock(&store, &manager, &context, "owner-b", &plan, 16 * 1024,)
                .await
                .is_err()
        );
        assert!(manager.release(token, "owner-a"));

        assert_eq!(
            execute_get_feature_with_lock(&store, &manager, &context, "owner-a", &plan, 32).await,
            Err(WfsError::OutputLimit)
        );
        assert!(
            execute_get_feature_with_lock(&store, &manager, &context, "owner-b", &plan, 16 * 1024,)
                .await
                .is_ok(),
            "serialization failure must not retain a lease"
        );
    }

    #[tokio::test]
    async fn get_feature_with_lock_revalidates_snapshot_after_lease_acquisition() {
        let mut schema = catalog().feature_types[0].schema.clone();
        schema.name = "demo:roads".into();
        let feature = |name: &str| Feature {
            id: "1".into(),
            values: BTreeMap::from([
                (
                    "geom".into(),
                    Value::Geometry(Geometry::Point(Some(Coordinate::xy(127.0, 37.0)))),
                ),
                ("name".into(), Value::String(name.to_owned())),
            ]),
        };
        let store = SequencedStore {
            schema,
            snapshots: Mutex::new(VecDeque::from([
                vec![feature("Before concurrent commit")],
                vec![feature("After concurrent commit")],
            ])),
        };
        let plan = parse_get_feature_with_lock_xml(
            br#"<GetFeatureWithLock service="WFS" version="2.0.0" expiry="5"><Query typeNames="demo:roads"><Filter><ResourceId rid="roads.1"/></Filter></Query></GetFeatureWithLock>"#,
            &catalog(),
            TransactionXmlLimits::default(),
            10,
        )
        .unwrap();
        let manager = FeatureLockManager::new(2, 4, Duration::from_secs(10));
        let response = execute_get_feature_with_lock(
            &store,
            &manager,
            &QueryContext::new("get-with-lock-revalidate", 10),
            "owner-a",
            &plan,
            16 * 1024,
        )
        .await
        .unwrap();
        let xml = String::from_utf8(response.body).unwrap();

        assert!(xml.contains("After concurrent commit"));
        assert!(!xml.contains("Before concurrent commit"));
        assert!(store.snapshots.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn get_feature_with_lock_some_returns_only_the_revalidated_locked_subset() {
        let mut schema = catalog().feature_types[0].schema.clone();
        schema.name = "demo:roads".into();
        let feature = |id: &str| Feature {
            id: id.to_owned(),
            values: BTreeMap::from([
                (
                    "geom".into(),
                    Value::Geometry(Geometry::Point(Some(Coordinate::xy(127.0, 37.0)))),
                ),
                ("name".into(), Value::String(format!("Road {id}"))),
            ]),
        };
        let store = MockStore {
            schema,
            features: vec![feature("1"), feature("2")],
        };
        let plan = parse_get_feature_with_lock_xml(
            br#"<GetFeatureWithLock service="WFS" version="2.0.0" expiry="5" lockAction="SOME"><Query typeNames="demo:roads"/></GetFeatureWithLock>"#,
            &catalog(),
            TransactionXmlLimits::default(),
            10,
        )
        .unwrap();
        let manager = FeatureLockManager::new(4, 8, Duration::from_secs(10));
        let conflicting = manager
            .acquire_features(
                "owner-b",
                "demo:roads",
                &["2".to_owned()],
                Duration::from_secs(5),
                LockAction::All,
            )
            .await
            .unwrap();
        let response = execute_get_feature_with_lock(
            &store,
            &manager,
            &QueryContext::new("get-with-lock-some", 10),
            "owner-a",
            &plan,
            16 * 1024,
        )
        .await
        .unwrap();
        let xml = String::from_utf8(response.body).unwrap();
        let token = xml
            .split_once("lockId=\"")
            .and_then(|(_, tail)| tail.split_once('"'))
            .map(|(value, _)| value)
            .unwrap();

        assert!(xml.contains("gml:id=\"roads.1\""));
        assert!(!xml.contains("gml:id=\"roads.2\""));
        assert!(manager.validates(token, "owner-a", "demo:roads", &["1".into()]));
        assert!(manager.validates(&conflicting.token, "owner-b", "demo:roads", &["2".into()]));
    }

    #[tokio::test]
    async fn get_feature_with_lock_applies_sort_paging_and_projection_before_leasing() {
        let mut schema = catalog().feature_types[0].schema.clone();
        schema.name = "demo:roads".into();
        let feature = |id: &str, name: &str| Feature {
            id: id.to_owned(),
            values: BTreeMap::from([
                (
                    "geom".into(),
                    Value::Geometry(Geometry::Point(Some(Coordinate::xy(127.0, 37.0)))),
                ),
                ("name".into(), Value::String(name.to_owned())),
            ]),
        };
        let store = MockStore {
            schema,
            features: vec![
                feature("1", "Charlie"),
                feature("2", "Alpha"),
                feature("3", "Bravo"),
            ],
        };
        let plan = parse_get_feature_with_lock_xml(
            br#"<GetFeatureWithLock service="WFS" version="2.0.0" expiry="5" count="1" startIndex="1"><Query typeNames="demo:roads"><ValueReference>name</ValueReference><SortBy><SortProperty><ValueReference>name</ValueReference><SortOrder>A</SortOrder></SortProperty></SortBy></Query></GetFeatureWithLock>"#,
            &catalog(),
            TransactionXmlLimits::default(),
            10,
        )
        .unwrap();
        let manager = FeatureLockManager::new(4, 8, Duration::from_secs(10));
        let candidate = read_get_feature_with_lock_snapshot(
            &store,
            &QueryContext::new("get-with-lock-shaped-candidate", 10),
            &plan,
        )
        .await
        .unwrap();
        assert_eq!(candidate.keys.len(), 1);
        assert_eq!(candidate.keys[0].feature_id, "3");
        assert!(serialize_gml_with_lock(V200, &candidate.groups, "lock-test", 16 * 1024).is_ok());
        let probe = manager
            .acquire_feature_keys(
                "probe-owner",
                &candidate.keys,
                Duration::from_secs(5),
                LockAction::All,
            )
            .await
            .unwrap();
        assert!(manager.release(&probe.token, "probe-owner"));
        let verified = read_get_feature_with_lock_snapshot(
            &store,
            &QueryContext::new("get-with-lock-shaped-verified", 10),
            &plan,
        )
        .await
        .unwrap();
        assert_eq!(candidate.keys, verified.keys);
        let response = execute_get_feature_with_lock(
            &store,
            &manager,
            &QueryContext::new("get-with-lock-shaped", 10),
            "owner-a",
            &plan,
            16 * 1024,
        )
        .await
        .unwrap();
        let xml = String::from_utf8(response.body).unwrap();
        let token = xml
            .split_once("lockId=\"")
            .and_then(|(_, tail)| tail.split_once('"'))
            .map(|(value, _)| value)
            .unwrap();

        assert!(xml.contains("gml:id=\"roads.3\""));
        assert!(xml.contains("numberReturned=\"1\""));
        assert!(xml.contains("<demo:name>Bravo</demo:name>"));
        assert!(!xml.contains("demo:geom"));
        assert!(!xml.contains("roads.1"));
        assert!(!xml.contains("roads.2"));
        assert!(manager.validates(token, "owner-a", "demo:roads", &["3".into()]));
    }

    #[test]
    fn lock_responses_leave_out_an_empty_part() {
        let result = LockFeatureResult {
            lock_id: "lock-1".into(),
            resource_ids: Vec::new(),
            not_locked_resource_ids: vec!["roads.1".into()],
        };
        for version in [V100, V110, V200] {
            let response = lock_feature_response_for_version(&result, version, 4096).unwrap();
            let xml = String::from_utf8(response.body).unwrap();
            assert!(!xml.contains("<wfs:FeaturesLocked>"), "{xml}");
            assert!(xml.contains("<wfs:FeaturesNotLocked>"), "{xml}");
        }
    }

    #[test]
    fn a_box_may_be_a_point_but_not_turned_around() {
        let point = parse_bbox("2,1,2,1,urn:ogc:def:crs:OGC:1.3:CRS84", V200).unwrap();
        assert_eq!(point.0, Envelope::new(2.0, 1.0, 2.0, 1.0));
        assert!(parse_bbox("3,1,2,1,urn:ogc:def:crs:OGC:1.3:CRS84", V200).is_err());
    }

    #[tokio::test]
    async fn legacy_locked_collections_keep_their_version_with_or_without_features() {
        let mut schema = catalog().feature_types[0].schema.clone();
        schema.name = "demo:roads".into();
        let road = Feature {
            id: "1".into(),
            values: BTreeMap::from([
                (
                    "geom".into(),
                    Value::Geometry(Geometry::Point(Some(Coordinate::xy(127.0, 37.0)))),
                ),
                ("name".into(), Value::String("Main Road".into())),
            ]),
        };
        for (version, bounds) in [("1.0.0", 1), ("1.1.0", 0)] {
            for features in [vec![road.clone()], Vec::new()] {
                let found = features.len();
                let store = MockStore {
                    schema: schema.clone(),
                    features,
                };
                let request = format!(
                    r#"<wfs:GetFeatureWithLock xmlns:wfs="http://www.opengis.net/wfs" service="WFS" version="{version}" expiry="1"><wfs:Query typeName="demo:roads"/></wfs:GetFeatureWithLock>"#
                );
                let limits = TransactionXmlLimits::default();
                let plan =
                    parse_get_feature_with_lock_xml(request.as_bytes(), &catalog(), limits, 10)
                        .unwrap();
                let manager = FeatureLockManager::new(4, 8, Duration::from_secs(120));
                let context = QueryContext::new("legacy-lock", 10);
                let response =
                    execute_get_feature_with_lock(&store, &manager, &context, "a", &plan, 16384)
                        .await
                        .unwrap();
                let xml = String::from_utf8(response.body).unwrap();
                assert!(
                    xml.contains("xmlns:wfs=\"http://www.opengis.net/wfs\""),
                    "{xml}"
                );
                assert_eq!(xml.matches("<demo:roads ").count(), found, "{xml}");
                // GML 2 requires the bounds of a collection.
                let unknown = "><gml:boundedBy><gml:null>unknown</gml:null></gml:boundedBy><";
                assert_eq!(xml.matches(unknown).count(), bounds, "{xml}");
            }
        }
    }

    #[tokio::test]
    async fn get_feature_with_lock_returns_an_empty_locked_collection_for_no_matches() {
        let mut schema = catalog().feature_types[0].schema.clone();
        schema.name = "demo:roads".into();
        let store = MockStore {
            schema,
            features: Vec::new(),
        };
        let plan = parse_get_feature_with_lock_xml(
            br#"<wfs:GetFeatureWithLock xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:fes="http://www.opengis.net/fes/2.0" service="WFS" version="2.0.2" expiry="60" lockAction="ALL" count="10" resultType="results"><wfs:Query typeNames="demo:roads"><fes:Filter><fes:ResourceId rid="roads.missing"/></fes:Filter></wfs:Query></wfs:GetFeatureWithLock>"#,
            &catalog(),
            TransactionXmlLimits::default(),
            10,
        )
        .unwrap();
        let manager = FeatureLockManager::new(4, 8, Duration::from_secs(120));
        let response = execute_get_feature_with_lock(
            &store,
            &manager,
            &QueryContext::new("get-with-lock-empty", 10),
            "owner-a",
            &plan,
            16 * 1024,
        )
        .await
        .unwrap();
        let xml = String::from_utf8(response.body).unwrap();
        let token = xml
            .split_once("lockId=\"")
            .and_then(|(_, tail)| tail.split_once('"'))
            .map(|(value, _)| value)
            .unwrap();

        assert!(xml.contains("numberMatched=\"0\""));
        assert!(xml.contains("numberReturned=\"0\""));
        assert!(!xml.contains("<wfs:member>"));
        assert!(manager.release(token, "owner-a"));
    }

    #[tokio::test]
    #[allow(
        clippy::too_many_lines,
        reason = "cross-type ALL/SOME, duplicate and aggregate-limit assertions share one lease lifecycle"
    )]
    async fn get_feature_with_lock_multi_query_leases_cross_type_all_and_some() {
        let mut multi_catalog = catalog();
        multi_catalog.feature_types[0].namespace_uri = "urn:demo".into();
        let mut roads_schema = multi_catalog.feature_types[0].schema.clone();
        roads_schema.name = "demo:roads".into();
        let mut lakes_schema = roads_schema.clone();
        lakes_schema.name = "water:lakes".into();
        multi_catalog.feature_types.push(PublishedFeatureType {
            schema_encoding: SchemaEncodingProfile::ExplicitApplicationSchema,
            identifier_attributes: Vec::new(),
            name: "water:lakes".into(),
            title: "Lakes".into(),
            abstract_text: None,
            keywords: Vec::new(),
            wgs84_bounds: None,
            namespace_uri: "urn:water".into(),
            schema: lakes_schema.clone(),
            schema_type_hints: SchemaTypeHints::new(),
        });
        let feature = |id: &str, name: &str| Feature {
            id: id.to_owned(),
            values: BTreeMap::from([
                (
                    "geom".into(),
                    Value::Geometry(Geometry::Point(Some(Coordinate::xy(127.0, 37.0)))),
                ),
                ("name".into(), Value::String(name.to_owned())),
            ]),
        };
        let store = MultiTypeMockStore {
            entries: BTreeMap::from([
                (
                    "demo:roads".into(),
                    (roads_schema, vec![feature("1", "Road")]),
                ),
                (
                    "water:lakes".into(),
                    (lakes_schema, vec![feature("7", "Lake")]),
                ),
            ]),
        };
        let plan = parse_get_feature_with_lock_xml(
            br#"<wfs:GetFeatureWithLock xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:demo="urn:demo" xmlns:water="urn:water" service="WFS" version="2.0.0" expiry="5" lockAction="ALL"><wfs:Query typeNames="demo:roads"/><wfs:Query typeNames="water:lakes"/></wfs:GetFeatureWithLock>"#,
            &multi_catalog,
            TransactionXmlLimits::default(),
            10,
        )
        .unwrap();
        let manager = FeatureLockManager::new(8, 16, Duration::from_secs(10));
        let context = QueryContext::new("get-with-lock-multi", 10);
        let all =
            execute_get_feature_with_lock(&store, &manager, &context, "owner-a", &plan, 16 * 1024)
                .await
                .unwrap();
        let all_xml = String::from_utf8(all.body).unwrap();
        let all_token = all_xml
            .split_once("lockId=\"")
            .and_then(|(_, tail)| tail.split_once('"'))
            .map(|(value, _)| value)
            .unwrap();
        assert!(all_xml.contains("xmlns:demo=\"urn:demo\""));
        assert!(all_xml.contains("xmlns:water=\"urn:water\""));
        assert!(all_xml.contains("gml:id=\"roads.1\""));
        assert!(all_xml.contains("gml:id=\"lakes.7\""));
        assert!(all_xml.contains("numberReturned=\"2\""));
        assert!(manager.validates(all_token, "owner-a", "demo:roads", &["1".into()]));
        assert!(manager.validates(all_token, "owner-a", "water:lakes", &["7".into()]));
        assert!(manager.release(all_token, "owner-a"));

        let conflict = manager
            .acquire_features(
                "owner-b",
                "water:lakes",
                &["7".into()],
                Duration::from_secs(5),
                LockAction::All,
            )
            .await
            .unwrap();
        let mut some_plan = plan.clone();
        some_plan.action = LockAction::Some;
        let some = execute_get_feature_with_lock(
            &store,
            &manager,
            &QueryContext::new("get-with-lock-multi-some", 10),
            "owner-a",
            &some_plan,
            16 * 1024,
        )
        .await
        .unwrap();
        let some_xml = String::from_utf8(some.body).unwrap();
        assert!(some_xml.contains("gml:id=\"roads.1\""));
        assert!(!some_xml.contains("gml:id=\"lakes.7\""));
        assert!(some_xml.contains("numberReturned=\"1\""));
        let some_token = some_xml
            .split_once("lockId=\"")
            .and_then(|(_, tail)| tail.split_once('"'))
            .map(|(value, _)| value)
            .unwrap();
        assert!(manager.validates(&conflict.token, "owner-b", "water:lakes", &["7".into()]));
        assert!(manager.release(some_token, "owner-a"));
        assert!(manager.release(&conflict.token, "owner-b"));

        let duplicate = parse_get_feature_with_lock_xml(
            br#"<GetFeatureWithLock version="2.0.0" expiry="5"><Query typeNames="demo:roads"/><Query typeNames="demo:roads"/></GetFeatureWithLock>"#,
            &multi_catalog,
            TransactionXmlLimits::default(),
            10,
        )
        .unwrap();
        assert_eq!(
            execute_get_feature_with_lock(
                &store,
                &manager,
                &QueryContext::new("get-with-lock-multi-duplicate", 10),
                "owner-a",
                &duplicate,
                16 * 1024,
            )
            .await,
            Err(WfsError::InvalidQuery)
        );
        let mut over_limit = plan;
        over_limit.offset = 9;
        over_limit.limit = 2;
        assert_eq!(
            execute_get_feature_with_lock(
                &store,
                &manager,
                &QueryContext::new("get-with-lock-multi-limit", 10),
                "owner-a",
                &over_limit,
                16 * 1024,
            )
            .await,
            Err(WfsError::ResourceLimit)
        );
    }

    #[tokio::test]
    async fn get_feature_with_lock_releases_lease_when_revalidated_ids_change() {
        let mut schema = catalog().feature_types[0].schema.clone();
        schema.name = "demo:roads".into();
        let feature = |id: &str| Feature {
            id: id.to_owned(),
            values: BTreeMap::from([
                (
                    "geom".into(),
                    Value::Geometry(Geometry::Point(Some(Coordinate::xy(127.0, 37.0)))),
                ),
                ("name".into(), Value::String(format!("Road {id}"))),
            ]),
        };
        let store = SequencedStore {
            schema,
            snapshots: Mutex::new(VecDeque::from([vec![feature("1")], vec![feature("2")]])),
        };
        let plan = parse_get_feature_with_lock_xml(
            br#"<GetFeatureWithLock service="WFS" version="2.0.0" expiry="5"><Query typeNames="demo:roads"/></GetFeatureWithLock>"#,
            &catalog(),
            TransactionXmlLimits::default(),
            10,
        )
        .unwrap();
        let manager = FeatureLockManager::new(2, 4, Duration::from_secs(10));
        assert_eq!(
            execute_get_feature_with_lock(
                &store,
                &manager,
                &QueryContext::new("get-with-lock-id-change", 10),
                "owner-a",
                &plan,
                16 * 1024,
            )
            .await,
            Err(WfsError::InvalidQuery)
        );

        assert!(
            manager
                .acquire_features(
                    "owner-b",
                    "demo:roads",
                    &["1".to_owned()],
                    Duration::from_secs(5),
                    LockAction::All,
                )
                .await
                .is_ok(),
            "snapshot mismatch must release the initially acquired lease"
        );
    }

    #[tokio::test]
    #[allow(clippy::too_many_lines)]
    async fn executes_bounded_store_stream_to_geojson_csv_and_gml() {
        let schema = catalog().feature_types[0].schema.clone();
        let feature = Feature {
            id: "1".into(),
            values: BTreeMap::from([
                (
                    "geom".into(),
                    Value::Geometry(Geometry::Point(Some(Coordinate::xy(127.0, 37.0)))),
                ),
                ("name".into(), Value::String("Main, \"Road\"".into())),
            ]),
        };
        let store = MockStore {
            schema,
            features: vec![feature],
        };
        let query_context = QueryContext::new("wfs-query", 10);
        for (format, content_type, marker) in [
            ("application/json", "application/json", "FeatureCollection"),
            ("text/csv", "text/csv", "Main, \"\"Road\"\""),
            (
                "application/gml+xml",
                "application/gml+xml",
                "<gml:Point srsName=\"urn:ogc:def:crs:EPSG::4326\" srsDimension=\"2\"",
            ),
        ] {
            let encoded_format = format.replace('+', "%2B");
            let request = format!(
                "SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=roads&OUTPUTFORMAT={encoded_format}"
            );
            let plan = plan_get_feature(&context(request.as_bytes()), 10).unwrap();
            let response = execute_get_feature(&store, &query_context, &plan, 64 * 1024)
                .await
                .unwrap();
            assert_eq!(response.content_type, content_type);
            assert!(String::from_utf8(response.body).unwrap().contains(marker));
        }
        let plan = plan_get_feature(
            &context(
                b"SERVICE=WFS&REQUEST=GetFeature&TYPENAMES=roads&OUTPUTFORMAT=application/json",
            ),
            10,
        )
        .unwrap();
        assert_eq!(
            execute_get_feature(&store, &query_context, &plan, 10).await,
            Err(WfsError::OutputLimit)
        );

        let mut hits_plan = plan_get_feature(
            &context(
                b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=roads&RESULTTYPE=hits&COUNT=1",
            ),
            10,
        )
        .unwrap();
        bind_get_feature_links(&mut hits_plan, "https://example.invalid/wfs").unwrap();
        let hits = execute_get_feature(&store, &query_context, &hits_plan, 1024)
            .await
            .unwrap();
        let hits_xml = String::from_utf8(hits.body).unwrap();
        assert_eq!(hits.content_type, "text/xml");
        assert!(hits_xml.contains("numberMatched=\"1\" numberReturned=\"0\""));
        assert!(hits_xml.contains("next=\"https://example.invalid/wfs?"));
        assert!(hits_xml.contains("COUNT=1"));
        assert!(!hits_xml.contains("Main"));

        let mut count_only = plan_get_feature(
            &context(b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=roads&COUNT=1"),
            10,
        )
        .unwrap();
        bind_get_feature_links(&mut count_only, "https://example.invalid/wfs").unwrap();
        assert!(should_emit_next_link(&count_only, 2, 1));
        let count_only_response = execute_get_feature(&store, &query_context, &count_only, 4096)
            .await
            .unwrap();
        assert!(
            !String::from_utf8(count_only_response.body)
                .unwrap()
                .contains(" next=\"")
        );

        let navigation_context = context(
            b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=roads&COUNT=1&STARTINDEX=0&CQL_FILTER=name%3D%27Main%27&PROPERTYNAME=name",
        );
        let mut filtered_page = plan_get_feature(&navigation_context, 10).unwrap();
        bind_get_feature_links_with_context(
            &mut filtered_page,
            "https://example.invalid/wfs",
            &navigation_context,
        )
        .unwrap();
        let filtered_next = filtered_page.hits_next_url.as_deref().unwrap();
        assert!(filtered_next.contains("CQL_FILTER=name%3D%27Main%27"));
        assert!(filtered_next.contains("PROPERTYNAME=name"));
        assert!(filtered_next.contains("STARTINDEX=1"));
        assert!(!filtered_next.contains("RESULTTYPE="));

        let mut second_page = plan_get_feature(
            &context(
                b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=roads&COUNT=1&STARTINDEX=1",
            ),
            10,
        )
        .unwrap();
        bind_get_feature_links(&mut second_page, "https://example.invalid/wfs").unwrap();
        assert!(should_emit_next_link(&second_page, 3, 1));
        assert!(
            second_page
                .hits_next_url
                .as_deref()
                .is_some_and(|value| value.contains("STARTINDEX=2") && value.contains("COUNT=1"))
        );
        assert!(
            second_page
                .previous_url
                .as_deref()
                .is_some_and(|value| value.contains("STARTINDEX=0") && value.contains("COUNT=1"))
        );

        let last_page = execute_get_feature(&store, &query_context, &second_page, 4096)
            .await
            .unwrap();
        let last_page_xml = String::from_utf8(last_page.body).unwrap();
        assert!(!last_page_xml.contains(" next=\""));
        assert!(last_page_xml.contains(" previous=\""));
    }

    #[test]
    fn gml_ordinates_retain_geoserver_compatible_precision() {
        assert_eq!(gml_ordinate(1.234_567_89), "1.23456789");
        assert_eq!(gml_ordinate(-0.000_000_001), "0");
    }

    #[test]
    fn serializes_version_specific_gml_profiles() {
        let schema = catalog().feature_types[0].schema.clone();
        let feature = Feature {
            id: "roads.1".to_owned(),
            values: BTreeMap::from([
                (
                    "geom".to_owned(),
                    Value::Geometry(Geometry::MultiLineString(vec![vec![
                        Coordinate::xy(127.0, 37.0),
                        Coordinate::xy(128.0, 38.0),
                    ]])),
                ),
                ("name".to_owned(), Value::String("Road".to_owned())),
            ]),
        };
        let mut plan_11 = plan_get_feature(
            &context(b"SERVICE=WFS&REQUEST=GetFeature&VERSION=1.1.0&TYPENAME=demo:roads"),
            10,
        )
        .unwrap();
        bind_get_feature_namespace(&mut plan_11, &catalog()).unwrap();
        let response_11 =
            serialize_gml(&plan_11, &schema, std::slice::from_ref(&feature), 8192).unwrap();
        let xml_11 = String::from_utf8(response_11.body).unwrap();
        assert_eq!(response_11.content_type, "text/xml; subtype=gml/3.1.1");
        for marker in [
            "xmlns:wfs=\"http://www.opengis.net/wfs\"",
            "<gml:featureMembers>",
            "numberOfFeatures=\"1\"",
            "gml:id=\"roads.1\"",
            "<gml:MultiLineString srsName=\"urn:x-ogc:def:crs:EPSG:4326\" srsDimension=\"2\">",
            "<gml:lineStringMember>",
            "<gml:posList>37 127 38 128</gml:posList>",
        ] {
            assert!(xml_11.contains(marker), "missing {marker}: {xml_11}");
        }

        let mut plan_10 = plan_get_feature(
            &context(b"SERVICE=WFS&REQUEST=GetFeature&VERSION=1.0.0&TYPENAME=demo:roads"),
            10,
        )
        .unwrap();
        bind_get_feature_namespace(&mut plan_10, &catalog()).unwrap();
        let response_10 = serialize_gml(&plan_10, &schema, &[feature], 8192).unwrap();
        let xml_10 = String::from_utf8(response_10.body).unwrap();
        assert_eq!(response_10.content_type, "text/xml");
        for marker in [
            "<gml:boundedBy><gml:null>unknown</gml:null></gml:boundedBy>",
            "<gml:featureMember>",
            "fid=\"roads.1\"",
            "<gml:MultiLineString srsName=\"http://www.opengis.net/gml/srs/epsg.xml#4326\">",
            "<gml:coordinates decimal=\".\" cs=\",\" ts=\" \">127,37 128,38</gml:coordinates>",
        ] {
            assert!(xml_10.contains(marker), "missing {marker}: {xml_10}");
        }
    }

    #[test]
    fn wfs_100_uses_declared_global_gml_properties_and_integer_schema_types() {
        let mut fixture = catalog();
        let published = &mut fixture.feature_types[0];
        published.name = "cdf:Other".into();
        published.namespace_uri = "http://www.opengis.net/cite/data".into();
        published.schema.name = "Other".into();
        published.schema.attributes = vec![
            AttributeDescriptor {
                name: "id".into(),
                data_type: DataType::String,
                nullable: false,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            },
            AttributeDescriptor {
                name: "pointProperty".into(),
                data_type: DataType::Geometry,
                nullable: true,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            },
            AttributeDescriptor {
                name: "integers".into(),
                data_type: DataType::Int32,
                nullable: true,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            },
        ];
        published.schema.geometry_attribute = Some("pointProperty".into());
        let schema = published.schema.clone();

        let describe = String::from_utf8(
            describe_feature_type(
                &context(
                    b"SERVICE=WFS&REQUEST=DescribeFeatureType&VERSION=1.0.0&TYPENAME=cdf:Other",
                ),
                &fixture,
                "https://example.invalid/wfs",
                8192,
            )
            .unwrap(),
        )
        .unwrap();
        assert!(describe.contains("<xsd:element ref=\"gml:pointProperty\" minOccurs=\"0\"/>"));
        assert!(describe.contains(
            "name=\"integers\" type=\"xsd:integer\" maxOccurs=\"1\" minOccurs=\"0\" nillable=\"true\"/>"
        ));
        assert!(!describe.contains("name=\"pointProperty\""));
        assert!(
            describe.find("name=\"id\"").unwrap()
                < describe.find("ref=\"gml:pointProperty\"").unwrap(),
            "declared application-schema order was not preserved: {describe}"
        );

        let mut plan = plan_get_feature(
            &context(b"SERVICE=WFS&REQUEST=GetFeature&VERSION=1.0.0&TYPENAME=cdf:Other"),
            10,
        )
        .unwrap();
        bind_get_feature_namespace(&mut plan, &fixture).unwrap();
        bind_get_feature_links(&mut plan, "https://example.invalid/wfs?tenant=safe").unwrap();
        let feature = Feature {
            id: "Other.1".into(),
            values: BTreeMap::from([
                ("id".into(), Value::String("t0000".into())),
                (
                    "pointProperty".into(),
                    Value::Geometry(Geometry::Point(Some(Coordinate::xy(1.0, 2.0)))),
                ),
                ("integers".into(), Value::Int32(7)),
            ]),
        };
        let response = serialize_gml(&plan, &schema, &[feature], 8192).unwrap();
        let document = String::from_utf8(response.body).unwrap();
        assert!(document.contains("<gml:pointProperty>"));
        assert!(!document.contains("<cdf:pointProperty>"));
        assert!(document.contains("<cdf:integers>7</cdf:integers>"));
        assert!(
            document.find("<cdf:id>t0000</cdf:id>").unwrap()
                < document.find("<gml:pointProperty>").unwrap(),
            "declared application-schema order was not preserved: {document}"
        );
        assert!(document.contains(
            "xsi:schemaLocation=\"http://www.opengis.net/cite/data https://example.invalid/wfs?tenant=safe&amp;service=WFS&amp;version=1.0.0&amp;request=DescribeFeatureType&amp;typeName=cdf%3AOther http://www.opengis.net/wfs"
        ));
    }

    #[test]
    fn wfs_100_downgrades_curve_and_surface_schema_hints_to_gml2_types() {
        let mut fixture = catalog();
        let published = &mut fixture.feature_types[0];
        published.name = "sf:PrimitiveGeoFeature".into();
        published.namespace_uri = "http://cite.opengeospatial.org/gmlsf".into();
        published.schema.name = "PrimitiveGeoFeature".into();
        published.schema.attributes = vec![
            AttributeDescriptor {
                name: "curveProperty".into(),
                data_type: DataType::Geometry,
                nullable: true,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            },
            AttributeDescriptor {
                name: "surfaceProperty".into(),
                data_type: DataType::Geometry,
                nullable: true,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            },
        ];
        published.schema.geometry_attribute = Some("curveProperty".into());
        published
            .schema_type_hints
            .insert("curveProperty".into(), SchemaTypeHint::Curve);
        published
            .schema_type_hints
            .insert("surfaceProperty".into(), SchemaTypeHint::Surface);

        let describe = String::from_utf8(
            describe_feature_type(
                &context(
                    b"SERVICE=WFS&REQUEST=DescribeFeatureType&VERSION=1.0.0&TYPENAME=sf:PrimitiveGeoFeature",
                ),
                &fixture,
                "https://example.invalid/wfs",
                8192,
            )
            .unwrap(),
        )
        .unwrap();
        assert!(describe.contains("type=\"gml:LineStringPropertyType\""));
        assert!(describe.contains("type=\"gml:PolygonPropertyType\""));
        assert!(!describe.contains("type=\"gml:CurvePropertyType\""));
        assert!(!describe.contains("type=\"gml:SurfacePropertyType\""));
    }

    #[test]
    fn generated_multi_surface_schema_uses_gml31_without_changing_explicit_profiles() {
        use tastegeo_geometry::{Coordinate, Geometry};
        let ring = vec![
            Coordinate::xy(0.0, 0.0),
            Coordinate::xy(1.0, 0.0),
            Coordinate::xy(1.0, 1.0),
            Coordinate::xy(0.0, 0.0),
        ];
        let geometry = Geometry::GeometryCollection(vec![Geometry::MultiPolygon(vec![vec![ring]])]);
        for (profile, version, expected) in [
            (
                SchemaEncodingProfile::GeoServerSimpleFeatures,
                V100,
                "gml:MultiPolygonPropertyType",
            ),
            (
                SchemaEncodingProfile::GeoServerSimpleFeatures,
                V110,
                "gml:MultiSurfacePropertyType",
            ),
            (
                SchemaEncodingProfile::GeoServerSimpleFeatures,
                V200,
                "gml:MultiSurfacePropertyType",
            ),
            (
                SchemaEncodingProfile::ExplicitApplicationSchema,
                V110,
                "gml:MultiPolygonPropertyType",
            ),
        ] {
            assert_eq!(
                xsd_type_for_version(
                    DataType::Geometry,
                    Some(SchemaTypeHint::MultiSurface),
                    version,
                    profile
                ),
                expected
            );
            let mut xml = String::new();
            gml_geometry(
                &mut xml,
                &geometry,
                None,
                None,
                version,
                tastegeo_crs::AxisOrder::EastNorth,
                profile,
            )
            .unwrap();
            let (geometry_type, member_type) = if expected == "gml:MultiSurfacePropertyType" {
                ("MultiSurface", "surfaceMember")
            } else {
                ("MultiPolygon", "polygonMember")
            };
            assert!(xml.contains(&format!("<gml:{geometry_type}")), "{xml}");
            assert!(xml.contains(&format!("<gml:{member_type}>")), "{xml}");
        }
    }

    #[test]
    fn bounded_integer_hints_preserve_byte_and_short_across_versions_and_profiles() {
        for version in [V100, V110, V200] {
            for profile in [
                SchemaEncodingProfile::ExplicitApplicationSchema,
                SchemaEncodingProfile::GeoServerSimpleFeatures,
            ] {
                for (hint, expected) in [
                    (SchemaTypeHint::Integer8, "xsd:byte"),
                    (SchemaTypeHint::Integer16, "xsd:short"),
                ] {
                    assert_eq!(
                        xsd_type_for_version(DataType::Int32, Some(hint), version, profile),
                        expected
                    );
                }
            }
        }
    }

    #[test]
    fn wfs_100_omits_optional_null_properties_instead_of_emitting_xsi_nil() {
        let mut fixture = catalog();
        let published = &mut fixture.feature_types[0];
        published.name = "cdf:Nulls".into();
        published.namespace_uri = "http://www.opengis.net/cite/data".into();
        published.schema.name = "Nulls".into();
        published.schema.attributes = vec![
            AttributeDescriptor {
                name: "name".into(),
                data_type: DataType::String,
                nullable: true,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            },
            AttributeDescriptor {
                name: "integers".into(),
                data_type: DataType::Int32,
                nullable: true,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            },
            AttributeDescriptor {
                name: "dates".into(),
                data_type: DataType::Date,
                nullable: true,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            },
            AttributeDescriptor {
                name: "pointProperty".into(),
                data_type: DataType::Geometry,
                nullable: true,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            },
        ];
        published.schema.geometry_attribute = Some("pointProperty".into());
        let schema = published.schema.clone();
        let mut plan = plan_get_feature(
            &context(b"SERVICE=WFS&REQUEST=GetFeature&VERSION=1.0.0&TYPENAME=cdf:Nulls"),
            10,
        )
        .unwrap();
        bind_get_feature_namespace(&mut plan, &fixture).unwrap();
        let feature = Feature {
            id: "Nulls.1".into(),
            values: BTreeMap::from([
                ("name".into(), Value::Null),
                ("integers".into(), Value::Null),
                ("dates".into(), Value::Null),
                ("pointProperty".into(), Value::Null),
            ]),
        };

        let response = serialize_gml(&plan, &schema, &[feature], 8192).unwrap();
        let document = String::from_utf8(response.body).unwrap();
        assert!(document.contains("<cdf:Nulls fid=\"Nulls.1\"></cdf:Nulls>"));
        assert!(!document.contains("xsi:nil"));
        for absent in ["gml:name", "cdf:integers", "cdf:dates", "gml:pointProperty"] {
            assert!(
                !document.contains(absent),
                "unexpected {absent}: {document}"
            );
        }
    }

    #[tokio::test]
    async fn streams_geojson_csv_and_gml_one_feature_per_chunk_with_exact_counts() {
        let schema = catalog().feature_types[0].schema.clone();
        let features = (1..=2)
            .map(|id| Feature {
                id: id.to_string(),
                values: BTreeMap::from([
                    (
                        "geom".into(),
                        Value::Geometry(Geometry::Point(Some(Coordinate::xy(
                            126.0 + f64::from(id),
                            37.0,
                        )))),
                    ),
                    ("name".into(), Value::String(format!("road-{id}"))),
                ]),
            })
            .collect();
        let store = MockStore { schema, features };
        let query_context = QueryContext::new("wfs-stream", 10);

        for (format, expected_chunks) in [
            ("application/json", 4),
            ("text/csv", 3),
            ("application/gml+xml", 4),
        ] {
            let request = format!(
                "SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=roads&OUTPUTFORMAT={}",
                format.replace('+', "%2B")
            );
            let plan = plan_get_feature(&context(request.as_bytes()), 10).unwrap();
            let response = execute_get_feature_stream(&store, &query_context, &plan, 64 * 1024)
                .await
                .unwrap();
            let chunks = response.body.try_collect::<Vec<_>>().await.unwrap();
            assert_eq!(chunks.len(), expected_chunks);
            let body = chunks.concat();
            if format == "application/json" {
                let document: serde_json::Value = serde_json::from_slice(&body).unwrap();
                assert_eq!(document["numberMatched"], 2);
                assert_eq!(document["numberReturned"], 2);
                assert_eq!(document["features"].as_array().unwrap().len(), 2);
            } else if format == "text/csv" {
                let text = String::from_utf8(body).unwrap();
                assert_eq!(text.lines().count(), 3);
                assert_eq!(text.matches("\r\n").count(), 3);
                assert_eq!(text.replace("\r\n", "").matches('\n').count(), 0);
                assert!(text.contains("road-1"));
                assert!(text.contains("road-2"));
            } else {
                let text = String::from_utf8(body).unwrap();
                assert!(text.contains("numberMatched=\"2\" numberReturned=\"2\""));
                assert_eq!(text.matches("<wfs:member>").count(), 2);
                assert!(text.ends_with("</wfs:FeatureCollection>"));
            }
        }
    }

    #[tokio::test]
    async fn streams_property_values_with_exact_counts_escaping_and_nulls() {
        let schema = catalog().feature_types[0].schema.clone();
        let store = MockStore {
            schema,
            features: vec![
                Feature {
                    id: "1".to_owned(),
                    values: BTreeMap::from([
                        (
                            "geom".to_owned(),
                            Value::Geometry(Geometry::Point(Some(Coordinate::xy(127.0, 37.0)))),
                        ),
                        ("name".to_owned(), Value::String("A&B <road>".to_owned())),
                    ]),
                },
                Feature {
                    id: "2".to_owned(),
                    values: BTreeMap::from([
                        (
                            "geom".to_owned(),
                            Value::Geometry(Geometry::Point(Some(Coordinate::xy(128.0, 38.0)))),
                        ),
                        ("name".to_owned(), Value::Null),
                    ]),
                },
            ],
        };
        let plan = plan_get_property_value(
            &context(b"SERVICE=WFS&REQUEST=GetPropertyValue&VERSION=2.0.0&TYPENAMES=roads&VALUEREFERENCE=name"),
            10,
        )
        .unwrap();
        let response = execute_get_property_value_stream(
            &store,
            &QueryContext::new("property-stream", 10),
            &plan,
            64 * 1024,
        )
        .await
        .unwrap();
        assert_eq!(response.content_type, "text/xml");
        let chunks = response.body.try_collect::<Vec<_>>().await.unwrap();
        assert_eq!(chunks.len(), 4);
        let xml = String::from_utf8(chunks.concat()).unwrap();
        assert!(!xml.contains("numberMatched="));
        assert!(xml.contains(
            "<wfs:member><feature:name>A&amp;B &lt;road&gt;</feature:name></wfs:member>"
        ));
        assert!(xml.contains("<wfs:member><feature:name xsi:nil=\"true\"/></wfs:member>"));
        assert!(xml.ends_with("</wfs:ValueCollection>"));

        let id_plan = plan_get_property_value(
            &context(b"SERVICE=WFS&REQUEST=GetPropertyValue&VERSION=2.0.0&TYPENAMES=roads&VALUEREFERENCE=%40gml%3Aid"),
            10,
        )
        .unwrap();
        let response = execute_get_property_value_stream(
            &store,
            &QueryContext::new("property-id-stream", 10),
            &id_plan,
            64 * 1024,
        )
        .await
        .unwrap();
        let xml = String::from_utf8(
            response
                .body
                .try_collect::<Vec<_>>()
                .await
                .unwrap()
                .concat(),
        )
        .unwrap();
        assert_eq!(xml.matches("<gml:identifier>").count(), 2);
        assert!(xml.contains("<gml:identifier>roads.1</gml:identifier>"));
        assert!(xml.contains("<gml:identifier>roads.2</gml:identifier>"));
    }

    #[test]
    fn generated_simple_schema_uses_int_without_changing_explicit_legacy_integer() {
        let mut fixture = catalog();
        fixture.feature_types[0].schema.attributes[1].data_type = DataType::Int32;
        fixture.feature_types[0].schema.attributes[1].name = "small".into();
        for (profile, expected) in [
            (
                SchemaEncodingProfile::ExplicitApplicationSchema,
                "xsd:integer",
            ),
            (SchemaEncodingProfile::GeoServerSimpleFeatures, "xsd:int"),
        ] {
            fixture.feature_types[0].schema_encoding = profile;
            let body = describe_feature_type(
                &context(
                    b"SERVICE=WFS&REQUEST=DescribeFeatureType&VERSION=1.0.0&TYPENAME=demo:roads",
                ),
                &fixture,
                "https://example.invalid/wfs",
                8192,
            )
            .unwrap();
            let xml = String::from_utf8(body).unwrap();
            assert!(xml.contains(&format!("name=\"small\" type=\"{expected}\"")));
        }
    }

    #[test]
    fn bound_simple_features_omit_optional_nulls_and_explicit_schema_keeps_nil() {
        let mut fixture = catalog();
        let schema = fixture.feature_types[0].schema.clone();
        let feature = Feature {
            id: "roads.nil".into(),
            values: BTreeMap::from([
                (
                    "geom".into(),
                    Value::Geometry(Geometry::Point(Some(Coordinate::xy(127.0, 37.0)))),
                ),
                ("name".into(), Value::Null),
            ]),
        };
        for profile in [
            SchemaEncodingProfile::GeoServerSimpleFeatures,
            SchemaEncodingProfile::ExplicitApplicationSchema,
        ] {
            fixture.feature_types[0].schema_encoding = profile;
            let mut plan = plan_get_feature(
                &context(b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=demo:roads"),
                10,
            )
            .unwrap();
            bind_get_feature_namespace(&mut plan, &fixture).unwrap();
            assert_eq!(plan.schema_encoding, profile);
            let response =
                serialize_gml(&plan, &schema, std::slice::from_ref(&feature), 8192).unwrap();
            let xml = String::from_utf8(response.body).unwrap();
            assert_eq!(
                xml.contains("<demo:name xsi:nil=\"true\"/>"),
                profile == SchemaEncodingProfile::ExplicitApplicationSchema
            );
        }
    }

    #[test]
    fn joined_sources_retain_their_independent_schema_encoding_profiles() {
        let mut fixture = join_catalog();
        fixture.feature_types[0].schema_encoding = SchemaEncodingProfile::GeoServerSimpleFeatures;
        let mut plan = plan_get_feature_join(&join_request("results"), &fixture, 10).unwrap();
        assert_eq!(
            plan.schema_encodings,
            [
                SchemaEncodingProfile::GeoServerSimpleFeatures,
                SchemaEncodingProfile::ExplicitApplicationSchema
            ]
        );
        for source in &mut plan.query.sources {
            source.properties = None;
        }
        let feature = Feature {
            id: "1".into(),
            values: BTreeMap::from([
                ("geom".into(), Value::Null),
                ("name".into(), Value::Null),
                (
                    "opened".into(),
                    Value::DateTime("2026-08-11T00:00:00Z".into()),
                ),
            ]),
        };
        let xml = encode_joined_feature(
            &plan,
            &JoinedFeature {
                members: plan
                    .query
                    .sources
                    .iter()
                    .map(|source| tastegeo_datastore_api::JoinedFeatureMember {
                        source: source.alias.clone(),
                        type_name: source.type_name.clone(),
                        feature: feature.clone(),
                    })
                    .collect(),
            },
        )
        .unwrap();
        assert!(!xml.contains("<demo:name xsi:nil=\"true\"/>"));
        assert!(xml.contains("<water:name xsi:nil=\"true\"/>"));
        let mut literal = feature.clone();
        literal
            .values
            .insert("name".into(), Value::String("null".into()));
        let tuple = JoinedFeature {
            members: plan
                .query
                .sources
                .iter()
                .map(|source| tastegeo_datastore_api::JoinedFeatureMember {
                    source: source.alias.clone(),
                    type_name: source.type_name.clone(),
                    feature: literal.clone(),
                })
                .collect(),
        };
        let document: serde_json::Value =
            serde_json::from_slice(&encode_joined_geojson_feature(&plan, &tuple, 1).unwrap())
                .unwrap();
        assert!(
            document["properties"][&plan.query.sources[0].alias]["properties"]["name"].is_null()
        );
        assert_eq!(
            document["properties"][&plan.query.sources[1].alias]["properties"]["name"].as_str(),
            Some("null")
        );
        plan.schema_encodings.pop();
        assert_eq!(
            encode_joined_geojson_feature(&plan, &tuple, 1),
            Err(WfsError::InvalidQuery)
        );
    }

    #[test]
    fn serializes_nillable_null_feature_properties_explicitly() {
        let fixture = catalog();
        let schema = fixture.feature_types[0].schema.clone();
        let mut plan = plan_get_feature(
            &context(b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=demo:roads"),
            10,
        )
        .unwrap();
        bind_get_feature_namespace(&mut plan, &fixture).unwrap();
        let feature = Feature {
            id: "roads.nil".into(),
            values: BTreeMap::from([
                (
                    "geom".into(),
                    Value::Geometry(Geometry::Point(Some(Coordinate::xy(127.0, 37.0)))),
                ),
                ("name".into(), Value::Null),
            ]),
        };

        let response = serialize_gml(&plan, &schema, &[feature], 8192).unwrap();
        let document = String::from_utf8(response.body).unwrap();
        let feature_start = document
            .find("<demo:roads ")
            .expect("application feature start must be present");
        let feature_end = document[feature_start..]
            .find('>')
            .map(|offset| feature_start + offset + 1)
            .expect("application feature start tag must terminate");
        let detached_feature_start = &document[feature_start..feature_end];
        assert!(
            detached_feature_start
                .contains("xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\""),
            "detached nullable feature must bind xsi locally: {detached_feature_start}"
        );
        assert!(
            document.contains("<demo:name xsi:nil=\"true\"/>"),
            "missing explicit nil property: {document}"
        );
    }

    #[tokio::test]
    #[allow(
        clippy::too_many_lines,
        reason = "GeoJSON, multi-namespace GML and default aggregate ceiling share one routed fixture"
    )]
    async fn streams_nested_queries_in_order_with_one_global_page_and_multi_namespace_gml() {
        let mut multi_catalog = catalog();
        multi_catalog.feature_types[0].name = "demo:roads".into();
        multi_catalog.feature_types[0].namespace_uri = "urn:demo".into();
        multi_catalog.feature_types[0].schema.name = "demo:roads".into();
        let mut lakes = multi_catalog.feature_types[0].clone();
        lakes.name = "water:lakes".into();
        lakes.namespace_uri = "urn:water".into();
        lakes.schema.name = "water:lakes".into();
        multi_catalog.feature_types.push(lakes.clone());
        let feature = |id: &str, name: &str| Feature {
            id: id.to_owned(),
            values: BTreeMap::from([
                (
                    "geom".into(),
                    Value::Geometry(Geometry::Point(Some(Coordinate::xy(127.0, 37.0)))),
                ),
                ("name".into(), Value::String(name.to_owned())),
            ]),
        };
        let store = MultiTypeMockStore {
            entries: BTreeMap::from([
                (
                    "demo:roads".into(),
                    (
                        multi_catalog.feature_types[0].schema.clone(),
                        vec![feature("1", "Road one"), feature("2", "Road two")],
                    ),
                ),
                (
                    "water:lakes".into(),
                    (
                        lakes.schema,
                        vec![feature("7", "Lake seven"), feature("8", "Lake eight")],
                    ),
                ),
            ]),
        };
        for (format, content_type) in [
            ("application%2Fjson", "application/json"),
            ("application%2Fgml%2Bxml", "application/gml+xml"),
        ] {
            let request = format!(
                "SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=%28demo%3Aroads%29%28water%3Alakes%29&STARTINDEX=1&COUNT=2&OUTPUTFORMAT={format}"
            );
            let mut plan = plan_get_feature_query_set(&context(request.as_bytes()), 10).unwrap();
            bind_get_feature_query_set_namespaces(&mut plan, &multi_catalog).unwrap();
            let response = execute_get_feature_query_set_stream(
                &store,
                &QueryContext::new("nested-stream", 10),
                &plan,
                64 * 1024,
            )
            .await
            .unwrap();
            assert_eq!(response.content_type, content_type);
            let body = response
                .body
                .try_collect::<Vec<_>>()
                .await
                .unwrap()
                .concat();
            let text = String::from_utf8(body).unwrap();
            assert!(!text.contains("Road one"));
            assert!(text.contains("Road two"));
            assert!(text.contains("Lake seven"));
            assert!(!text.contains("Lake eight"));
            if content_type == "application/json" {
                let document: serde_json::Value = serde_json::from_str(&text).unwrap();
                assert_eq!(document["numberMatched"], 4);
                assert_eq!(document["numberReturned"], 2);
            } else {
                assert!(text.contains("xmlns:demo=\"urn:demo\""));
                assert!(text.contains("xmlns:water=\"urn:water\""));
                assert!(text.contains("numberMatched=\"4\" numberReturned=\"2\""));
                assert_eq!(text.matches("<wfs:member>").count(), 2);
            }
        }

        for version in ["1.0.0", "1.1.0"] {
            let xml = format!(
                r#"<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs" service="WFS" version="{version}" startIndex="1" maxFeatures="2"><wfs:Query typeName="demo:roads"/><wfs:Query typeName="water:lakes"/></wfs:GetFeature>"#
            );
            let context =
                request_context_from_xml("legacy-query-set".into(), xml.as_bytes(), 4096).unwrap();
            let mut plan = plan_get_feature_query_set(&context, 10).unwrap();
            bind_get_feature_query_set_namespaces(&mut plan, &multi_catalog).unwrap();
            let response = execute_get_feature_query_set_stream(
                &store,
                &QueryContext::new("legacy-query-set", 10),
                &plan,
                64 * 1024,
            )
            .await
            .unwrap();
            assert_eq!(
                response.content_type,
                if version == "1.1.0" {
                    "text/xml; subtype=gml/3.1.1"
                } else {
                    "text/xml"
                }
            );
            let text = String::from_utf8(
                response
                    .body
                    .try_collect::<Vec<_>>()
                    .await
                    .unwrap()
                    .concat(),
            )
            .unwrap();
            assert!(!text.contains("Road one"));
            assert!(text.contains("Road two"));
            assert!(text.contains("Lake seven"));
            assert!(!text.contains("Lake eight"));
            assert!(text.contains("xmlns:demo=\"urn:demo\""));
            assert!(text.contains("xmlns:water=\"urn:water\""));
            if version == "1.0.0" {
                assert!(text.contains("<gml:boundedBy><gml:null>unknown</gml:null>"));
                assert_eq!(text.matches("<gml:featureMember>").count(), 2);
                assert!(text.contains("fid=\"roads.2\""));
            } else {
                assert!(text.contains("numberOfFeatures=\"2\""));
                assert!(text.contains("<gml:featureMembers>"));
                assert!(text.contains("gml:id=\"roads.2\""));
                assert!(text.ends_with("</gml:featureMembers></wfs:FeatureCollection>"));
            }
        }

        let reproject_xml = br#"<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0" count="3"><wfs:Query typeNames="demo:roads" srsName="EPSG:3857"/><wfs:Query typeNames="water:lakes" srsName="EPSG:4326"/></wfs:GetFeature>"#;
        let reproject_context =
            request_context_from_xml("query-set-reproject".into(), reproject_xml, 4096).unwrap();
        let mut plan = plan_get_feature_query_set(&reproject_context, 10).unwrap();
        bind_get_feature_query_set_namespaces(&mut plan, &multi_catalog).unwrap();
        let response = execute_get_feature_query_set_stream(
            &store,
            &QueryContext::new("query-set-reproject", 10),
            &plan,
            64 * 1024,
        )
        .await
        .unwrap();
        let text = String::from_utf8(
            response
                .body
                .try_collect::<Vec<_>>()
                .await
                .unwrap()
                .concat(),
        )
        .unwrap();
        assert!(text.contains("srsName=\"http://www.opengis.net/gml/srs/epsg.xml#3857\""));
        assert!(
            text.contains("14137575"),
            "projected easting missing: {text}"
        );
        assert!(text.contains("srsName=\"http://www.opengis.net/gml/srs/epsg.xml#4326\""));
        assert!(text.contains("<gml:pos>127 37</gml:pos>"));

        let mut unsupported = plan_get_feature_query_set(
            &context(b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=%28demo%3Aroads%29%28water%3Alakes%29&SRSNAME=EPSG%3A9999"),
            10,
        )
        .unwrap();
        bind_get_feature_query_set_namespaces(&mut unsupported, &multi_catalog).unwrap();
        assert!(matches!(
            execute_get_feature_query_set_stream(
                &store,
                &QueryContext::new("query-set-unsupported-crs", 10),
                &unsupported,
                64 * 1024,
            )
            .await,
            Err(WfsError::InvalidParameter("SRSNAME"))
        ));

        for (start_index, expected_rows) in [(0, 2), (2, 0)] {
            let request = format!(
                "SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=%28demo%3Aroads%29%28water%3Alakes%29&STARTINDEX={start_index}&COUNT=3&OUTPUTFORMAT=text%2Fcsv"
            );
            let mut plan = plan_get_feature_query_set(&context(request.as_bytes()), 10).unwrap();
            bind_get_feature_query_set_namespaces(&mut plan, &multi_catalog).unwrap();
            let response = execute_get_feature_query_set_stream(
                &store,
                &QueryContext::new("nested-stream-csv", 10),
                &plan,
                64 * 1024,
            )
            .await
            .unwrap();
            assert_eq!(response.content_type, "text/csv");
            let text = String::from_utf8(
                response
                    .body
                    .try_collect::<Vec<_>>()
                    .await
                    .unwrap()
                    .concat(),
            )
            .unwrap();
            assert_eq!(text.lines().skip(1).count(), expected_rows);
            assert!(!text.contains("Lake seven"));
            assert!(!text.contains("Lake eight"));
        }

        let mut bounded = plan_get_feature_query_set(
            &context(b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=%28demo%3Aroads%29%28water%3Alakes%29&OUTPUTFORMAT=application%2Fgml%2Bxml"),
            1,
        )
        .unwrap();
        bind_get_feature_query_set_namespaces(&mut bounded, &multi_catalog).unwrap();
        let response = execute_get_feature_query_set_stream(
            &store,
            &QueryContext::new("nested-stream-ceiling", 1),
            &bounded,
            64 * 1024,
        )
        .await
        .unwrap();
        let text = String::from_utf8(
            response
                .body
                .try_collect::<Vec<_>>()
                .await
                .unwrap()
                .concat(),
        )
        .unwrap();
        assert!(text.contains("numberMatched=\"2\" numberReturned=\"1\""));
        assert_eq!(text.matches("<wfs:member>").count(), 1);
    }

    #[tokio::test]
    async fn streaming_output_limit_terminates_before_emitting_oversized_feature() {
        let schema = catalog().feature_types[0].schema.clone();
        let store = MockStore {
            schema,
            features: vec![Feature {
                id: "1".into(),
                values: BTreeMap::from([
                    (
                        "geom".into(),
                        Value::Geometry(Geometry::Point(Some(Coordinate::xy(127.0, 37.0)))),
                    ),
                    ("name".into(), Value::String("x".repeat(1024))),
                ]),
            }],
        };
        let plan = plan_get_feature(
            &context(
                b"SERVICE=WFS&REQUEST=GetFeature&TYPENAMES=roads&OUTPUTFORMAT=application/json",
            ),
            10,
        )
        .unwrap();
        let query_context = QueryContext::new("wfs-stream-limit", 10);
        let response = execute_get_feature_stream(&store, &query_context, &plan, 256)
            .await
            .unwrap();
        let mut body = response.body;
        assert!(body.try_next().await.unwrap().is_some());
        assert_eq!(body.try_next().await, Err(WfsError::OutputLimit));
    }

    #[tokio::test]
    async fn transaction_commits_all_operations_or_rolls_back_everything() {
        let schema = catalog().feature_types[0].schema.clone();
        let initial = Feature {
            id: "1".into(),
            values: BTreeMap::from([
                (
                    "geom".into(),
                    Value::Geometry(Geometry::Point(Some(Coordinate::xy(127.0, 37.0)))),
                ),
                ("name".into(), Value::String("Initial".into())),
            ]),
        };
        let inserted = Feature {
            id: "2".into(),
            values: BTreeMap::from([
                (
                    "geom".into(),
                    Value::Geometry(Geometry::Point(Some(Coordinate::xy(128.0, 38.0)))),
                ),
                ("name".into(), Value::String("Inserted".into())),
            ]),
        };
        let query = Query {
            type_name: "roads".into(),
            properties: None,
            predicate: None,
            bbox: None,
            sort: Vec::new(),
            offset: 0,
            limit: None,
        };
        let plan = TransactionPlan {
            handles: TransactionHandles::default(),
            response_limit: None,
            version: V200,
            lock_id: None,
            release_action: LockAction::All,
            operations: vec![
                TransactionOperation::Insert {
                    identity: tastegeo_datastore_api::InsertIdentity::ProvidedAttributes,
                    type_name: "roads".into(),
                    features: vec![inserted.clone()],
                },
                TransactionOperation::Update {
                    query: query.clone(),
                    values: BTreeMap::from([("name".into(), Value::String("Committed".into()))]),
                },
            ],
        };
        let committed = Arc::new(Mutex::new(vec![initial.clone()]));
        let store = atomic_store(schema.clone(), Arc::clone(&committed), false, true);
        let summary = execute_transaction(&store, &QueryContext::new("tx", 10), &plan)
            .await
            .unwrap();
        assert_eq!(summary.inserted, 1);
        assert_eq!(summary.updated, 2);
        assert_eq!(summary.inserted_ids, vec!["roads.2"]);
        assert_eq!(committed.lock().unwrap().len(), 2);
        assert!(committed.lock().unwrap().iter().all(|feature| {
            feature.values.get("name") == Some(&Value::String("Committed".into()))
        }));

        let failed_committed = Arc::new(Mutex::new(vec![initial.clone()]));
        let failing = atomic_store(schema.clone(), Arc::clone(&failed_committed), true, true);
        let failing_plan = TransactionPlan {
            handles: TransactionHandles::default(),
            response_limit: None,
            version: V200,
            lock_id: None,
            release_action: LockAction::All,
            operations: vec![
                TransactionOperation::Insert {
                    identity: tastegeo_datastore_api::InsertIdentity::ProvidedAttributes,
                    type_name: "roads".into(),
                    features: vec![inserted],
                },
                TransactionOperation::Delete { query },
            ],
        };
        assert_eq!(
            execute_transaction(
                &failing,
                &QueryContext::new("tx-rollback", 10),
                &failing_plan
            )
            .await,
            Err(WfsError::InvalidQuery)
        );
        assert_eq!(*failed_committed.lock().unwrap(), vec![initial]);

        let read_only = atomic_store(schema, Arc::new(Mutex::new(Vec::new())), false, false);
        assert_eq!(
            execute_transaction(&read_only, &QueryContext::new("tx-denied", 10), &plan).await,
            Err(WfsError::InvalidQuery)
        );
    }

    struct AwayStore {
        inner: AtomicStore,
        at: &'static str,
    }

    struct AwayTransaction {
        inner: Box<dyn Transaction>,
        at: &'static str,
    }

    impl AwayStore {
        fn answer(at: &str, step: &str) -> Result<(), StoreError> {
            if at == step {
                Err(StoreError::Unavailable)
            } else {
                Ok(())
            }
        }
    }

    #[async_trait]
    impl VectorStore for AwayStore {
        fn capabilities(&self) -> Capabilities {
            self.inner.capabilities()
        }
        async fn feature_types(&self, c: &QueryContext) -> Result<Vec<FeatureType>, StoreError> {
            self.inner.feature_types(c).await
        }
        async fn schema(&self, c: &QueryContext, name: &str) -> Result<FeatureType, StoreError> {
            self.inner.schema(c, name).await
        }
        async fn query(&self, c: &QueryContext, q: Query) -> Result<FeatureStream, StoreError> {
            self.inner.query(c, q).await
        }
        async fn begin(
            &self,
            c: &QueryContext,
            mode: TransactionMode,
        ) -> Result<Box<dyn Transaction>, StoreError> {
            Self::answer(self.at, "begin")?;
            Ok(Box::new(AwayTransaction {
                inner: self.inner.begin(c, mode).await?,
                at: self.at,
            }))
        }
    }

    #[async_trait]
    impl Transaction for AwayTransaction {
        async fn query(&mut self, c: &QueryContext, q: Query) -> Result<FeatureStream, StoreError> {
            self.inner.query(c, q).await
        }
        async fn insert(
            &mut self,
            c: &QueryContext,
            name: &str,
            features: Vec<Feature>,
        ) -> Result<Vec<String>, StoreError> {
            self.inner.insert(c, name, features).await
        }
        async fn update(
            &mut self,
            c: &QueryContext,
            q: Query,
            values: BTreeMap<String, Value>,
        ) -> Result<u64, StoreError> {
            self.inner.update(c, q, values).await
        }
        async fn delete(&mut self, c: &QueryContext, q: Query) -> Result<u64, StoreError> {
            AwayStore::answer(self.at, "delete")?;
            self.inner.delete(c, q).await
        }
        async fn commit(self: Box<Self>) -> Result<(), StoreError> {
            // What a backend answers when the connection is lost during the commit.
            if self.at == "commit" {
                return Err(StoreError::TransactionFailed);
            }
            self.inner.commit().await
        }
        async fn rollback(self: Box<Self>) -> Result<(), StoreError> {
            Err(StoreError::Unavailable)
        }
    }

    #[tokio::test]
    async fn only_an_edit_that_was_not_saved_is_answered_as_a_store_that_is_away() {
        let schema = catalog().feature_types[0].schema.clone();
        let plan = TransactionPlan {
            handles: TransactionHandles::default(),
            response_limit: None,
            version: V200,
            lock_id: None,
            release_action: LockAction::All,
            operations: vec![TransactionOperation::Delete {
                query: Query {
                    type_name: "roads".to_owned(),
                    properties: None,
                    predicate: None,
                    bbox: None,
                    sort: Vec::new(),
                    offset: 0,
                    limit: None,
                },
            }],
        };
        for (at, expected) in [
            ("begin", WfsError::StoreUnavailable),
            ("delete", WfsError::StoreUnavailable),
            // It may have been saved: sending it again could apply it twice.
            ("commit", WfsError::InvalidQuery),
        ] {
            let store = AwayStore {
                inner: atomic_store(schema.clone(), Arc::default(), false, true),
                at,
            };
            assert_eq!(
                execute_transaction(&store, &QueryContext::new("away", 10), &plan).await,
                Err(expected),
                "{at}"
            );
        }
    }

    #[tokio::test]
    #[allow(clippy::too_many_lines)]
    async fn transaction_enforces_owner_bound_locks_before_mutation_and_releases_after_commit() {
        let schema = catalog().feature_types[0].schema.clone();
        let initial = Feature {
            id: "1".to_owned(),
            values: BTreeMap::from([
                (
                    "geom".to_owned(),
                    Value::Geometry(Geometry::Point(Some(Coordinate::xy(127.0, 37.0)))),
                ),
                ("name".to_owned(), Value::String("Initial".to_owned())),
            ]),
        };
        let query = Query {
            type_name: "roads".to_owned(),
            properties: None,
            predicate: None,
            bbox: None,
            sort: Vec::new(),
            offset: 0,
            limit: None,
        };
        let manager = FeatureLockManager::new(10, 100, Duration::from_secs(60));
        let token = manager
            .acquire(
                "owner-a",
                "roads",
                &["1".to_owned()],
                Duration::from_secs(30),
            )
            .unwrap();
        let committed = Arc::new(Mutex::new(vec![initial.clone()]));
        let store = AtomicStore {
            schema: schema.clone(),
            committed: Arc::clone(&committed),
            fail_delete: false,
            writable: true,
        };
        let plan = TransactionPlan {
            handles: TransactionHandles::default(),
            response_limit: None,
            version: V200,
            operations: vec![TransactionOperation::Update {
                query: query.clone(),
                values: BTreeMap::from([(
                    "name".to_owned(),
                    Value::String("Authorized".to_owned()),
                )]),
            }],
            lock_id: Some(token.clone()),
            release_action: LockAction::All,
        };
        assert_eq!(
            execute_transaction_with_locks(
                &store,
                &manager,
                &QueryContext::new("wrong-owner", 10),
                "owner-b",
                &plan,
            )
            .await,
            Err(WfsError::InvalidQuery)
        );
        assert_eq!(*committed.lock().unwrap(), vec![initial.clone()]);
        let summary = execute_transaction_with_locks(
            &store,
            &manager,
            &QueryContext::new("right-owner", 10),
            "owner-a",
            &plan,
        )
        .await
        .unwrap();
        assert_eq!(summary.updated, 1);
        let edited = summary.edited["roads"];
        assert_eq!((edited.min_x, edited.max_y), (127.0, 37.0));
        assert_eq!(
            committed.lock().unwrap()[0].values.get("name"),
            Some(&Value::String("Authorized".to_owned()))
        );
        assert!(!manager.release(&token, "owner-a"));

        let conflicting_manager = FeatureLockManager::new(10, 100, Duration::from_secs(60));
        conflicting_manager
            .acquire(
                "owner-a",
                "roads",
                &["1".to_owned()],
                Duration::from_secs(30),
            )
            .unwrap();
        let conflict_committed = Arc::new(Mutex::new(vec![initial.clone()]));
        let conflict_store = AtomicStore {
            schema,
            committed: Arc::clone(&conflict_committed),
            fail_delete: false,
            writable: true,
        };
        let unlocked_plan = TransactionPlan {
            handles: TransactionHandles::default(),
            response_limit: None,
            lock_id: None,
            ..plan
        };
        assert_eq!(
            execute_transaction_with_locks(
                &conflict_store,
                &conflicting_manager,
                &QueryContext::new("missing-token", 10),
                "owner-b",
                &unlocked_plan,
            )
            .await,
            Err(WfsError::MissingParameter("LOCKID"))
        );
        assert_eq!(*conflict_committed.lock().unwrap(), vec![initial]);
    }

    #[tokio::test]
    async fn empty_transaction_releases_the_owner_bound_lock_without_opening_a_store_transaction() {
        let manager = FeatureLockManager::new(10, 100, Duration::from_secs(60));
        let token = manager
            .acquire(
                "owner-a",
                "roads",
                &["1".to_owned()],
                Duration::from_secs(30),
            )
            .unwrap();
        let plan = TransactionPlan {
            handles: TransactionHandles::default(),
            response_limit: None,
            version: V200,
            operations: Vec::new(),
            lock_id: Some(token.clone()),
            release_action: LockAction::All,
        };
        let store = atomic_store(
            catalog().feature_types[0].schema.clone(),
            Arc::new(Mutex::new(Vec::new())),
            false,
            false,
        );

        let summary = execute_transaction_with_locks(
            &store,
            &manager,
            &QueryContext::new("empty-lock-release", 10),
            "owner-a",
            &plan,
        )
        .await
        .unwrap();
        assert_eq!(summary, TransactionSummary::default());
        assert!(!manager.release(&token, "owner-a"));
        assert_eq!(
            execute_transaction_with_locks(
                &store,
                &manager,
                &QueryContext::new("empty-lock-release-repeat", 10),
                "owner-a",
                &plan,
            )
            .await,
            Err(WfsError::LockHasExpired)
        );
    }

    #[tokio::test]
    async fn transaction_some_releases_only_mutated_features_from_the_token() {
        let schema = catalog().feature_types[0].schema.clone();
        let feature = |id: &str| Feature {
            id: id.to_owned(),
            values: BTreeMap::from([("name".to_owned(), Value::String(format!("Road {id}")))]),
        };
        let committed = Arc::new(Mutex::new(vec![feature("1"), feature("2")]));
        let store = AtomicStore {
            schema,
            committed: Arc::clone(&committed),
            fail_delete: false,
            writable: true,
        };
        let manager = FeatureLockManager::new(10, 100, Duration::from_secs(60));
        let acquisition = manager
            .acquire_features(
                "owner-a",
                "roads",
                &["1".to_owned(), "2".to_owned(), "3".to_owned()],
                Duration::from_secs(30),
                LockAction::All,
            )
            .await
            .unwrap();
        let plan = TransactionPlan {
            handles: TransactionHandles::default(),
            response_limit: None,
            version: V200,
            operations: vec![TransactionOperation::Update {
                query: Query {
                    type_name: "roads".to_owned(),
                    properties: None,
                    predicate: None,
                    bbox: None,
                    sort: Vec::new(),
                    offset: 0,
                    limit: None,
                },
                values: BTreeMap::from([("name".to_owned(), Value::String("Updated".to_owned()))]),
            }],
            lock_id: Some(acquisition.token.clone()),
            release_action: LockAction::Some,
        };

        let summary = execute_transaction_with_locks(
            &store,
            &manager,
            &QueryContext::new("release-some", 10),
            "owner-a",
            &plan,
        )
        .await
        .unwrap();

        assert_eq!(summary.updated, 2);
        assert!(!summary.lock_release_deferred);
        assert!(!manager.validates(&acquisition.token, "owner-a", "roads", &["1".to_owned()]));
        assert!(!manager.validates(&acquisition.token, "owner-a", "roads", &["2".to_owned()]));
        assert!(manager.validates(&acquisition.token, "owner-a", "roads", &["3".to_owned()]));
        assert!(
            manager
                .acquire_features(
                    "owner-b",
                    "roads",
                    &["1".to_owned()],
                    Duration::from_secs(30),
                    LockAction::All,
                )
                .await
                .is_ok()
        );
        assert!(manager.release(&acquisition.token, "owner-a"));
    }

    #[tokio::test]
    async fn committed_transaction_reports_deferred_release_without_inviting_retry() {
        let schema = catalog().feature_types[0].schema.clone();
        let initial = Feature {
            id: "1".to_owned(),
            values: BTreeMap::from([
                (
                    "geom".to_owned(),
                    Value::Geometry(Geometry::Point(Some(Coordinate::xy(127.0, 37.0)))),
                ),
                ("name".to_owned(), Value::String("Initial".to_owned())),
            ]),
        };
        let backend = DeferredReleaseBackend {
            inner: FeatureLockManager::new(10, 100, Duration::from_secs(60)),
            release_attempts: AtomicUsize::new(0),
        };
        let acquisition = backend
            .acquire_features(
                "owner-a",
                "roads",
                &["1".to_owned()],
                Duration::from_secs(30),
                LockAction::All,
            )
            .await
            .unwrap();
        let committed = Arc::new(Mutex::new(vec![initial]));
        let store = AtomicStore {
            schema,
            committed: Arc::clone(&committed),
            fail_delete: false,
            writable: true,
        };
        let plan = TransactionPlan {
            handles: TransactionHandles::default(),
            response_limit: None,
            version: V200,
            operations: vec![TransactionOperation::Update {
                query: Query {
                    type_name: "roads".to_owned(),
                    properties: None,
                    predicate: None,
                    bbox: None,
                    sort: Vec::new(),
                    offset: 0,
                    limit: None,
                },
                values: BTreeMap::from([(
                    "name".to_owned(),
                    Value::String("Committed once".to_owned()),
                )]),
            }],
            lock_id: Some(acquisition.token.clone()),
            release_action: LockAction::All,
        };
        let summary = execute_transaction_with_locks(
            &store,
            &backend,
            &QueryContext::new("deferred-release", 10),
            "owner-a",
            &plan,
        )
        .await
        .unwrap();
        assert_eq!(summary.updated, 1);
        assert!(summary.lock_release_deferred);
        assert_eq!(backend.release_attempts.load(Ordering::SeqCst), 3);
        assert_eq!(
            committed.lock().unwrap()[0].values.get("name"),
            Some(&Value::String("Committed once".to_owned()))
        );
        assert!(
            backend
                .authorizes_features(
                    Some(&acquisition.token),
                    "owner-a",
                    &[FeatureLockKey {
                        type_name: "roads".to_owned(),
                        feature_id: "1".to_owned(),
                    }],
                )
                .await,
            "failed immediate release must leave the bounded lease fail-closed"
        );
        assert!(
            !backend.inner.validates_at(
                &acquisition.token,
                "owner-a",
                "roads",
                &["1".to_owned()],
                Instant::now() + Duration::from_secs(31),
            ),
            "the deferred lease must recover through its durable bounded expiry"
        );
    }

    #[tokio::test]
    async fn committed_transaction_defers_failed_mutation_permit_cleanup() {
        let schema = catalog().feature_types[0].schema.clone();
        let committed = Arc::new(Mutex::new(vec![Feature {
            id: "1".to_owned(),
            values: BTreeMap::from([("name".to_owned(), Value::String("Initial".to_owned()))]),
        }]));
        let store = AtomicStore {
            schema,
            committed: Arc::clone(&committed),
            fail_delete: false,
            writable: true,
        };
        let backend = DeferredMutationPermitBackend {
            inner: FeatureLockManager::new(10, 100, Duration::from_secs(60)),
            failures: usize::MAX,
            end_attempts: AtomicUsize::new(0),
        };
        let plan = TransactionPlan {
            handles: TransactionHandles::default(),
            response_limit: None,
            version: V200,
            operations: vec![TransactionOperation::Update {
                query: Query {
                    type_name: "roads".to_owned(),
                    properties: None,
                    predicate: None,
                    bbox: None,
                    sort: Vec::new(),
                    offset: 0,
                    limit: None,
                },
                values: BTreeMap::from([(
                    "name".to_owned(),
                    Value::String("Committed".to_owned()),
                )]),
            }],
            lock_id: None,
            release_action: LockAction::All,
        };

        let summary = execute_transaction_with_locks(
            &store,
            &backend,
            &QueryContext::new("deferred-permit", 10),
            "writer-a",
            &plan,
        )
        .await
        .unwrap();

        assert_eq!(summary.updated, 1);
        assert!(summary.mutation_permit_release_deferred);
        assert_eq!(backend.end_attempts.load(Ordering::SeqCst), 3);
        assert_eq!(
            committed.lock().unwrap()[0].values.get("name"),
            Some(&Value::String("Committed".to_owned()))
        );
        assert!(
            backend
                .acquire_features(
                    "owner-b",
                    "roads",
                    &["1".to_owned()],
                    Duration::from_secs(30),
                    LockAction::All,
                )
                .await
                .is_err()
        );
    }

    #[test]
    fn feature_locks_are_atomic_owner_bound_bounded_and_expiring() {
        let manager = FeatureLockManager::new(3, 4, Duration::from_secs(60));
        let now = Instant::now();
        let first = vec!["roads.1".to_owned(), "roads.2".to_owned()];
        let token = manager
            .acquire_at(
                "writer@example.test",
                "demo:roads",
                &first,
                Duration::from_secs(30),
                now,
            )
            .unwrap();
        assert!(manager.validates_at(&token, "writer@example.test", "demo:roads", &first, now));
        assert!(!manager.validates_at(&token, "other@example.test", "demo:roads", &first, now));

        let conflicting = vec!["roads.2".to_owned(), "roads.3".to_owned()];
        assert_eq!(
            manager.acquire_at(
                "other@example.test",
                "demo:roads",
                &conflicting,
                Duration::from_secs(30),
                now
            ),
            Err(WfsError::CannotLockAllFeatures)
        );
        assert!(!manager.validates_at(
            &token,
            "writer@example.test",
            "demo:roads",
            &["roads.3".to_owned()],
            now
        ));
        assert!(!manager.release(&token, "other@example.test"));
        assert!(manager.release(&token, "writer@example.test"));

        let short = manager
            .acquire_at(
                "writer@example.test",
                "demo:roads",
                &["roads.1".to_owned()],
                Duration::from_secs(1),
                now,
            )
            .unwrap();
        assert!(!manager.validates_at(
            &short,
            "writer@example.test",
            "demo:roads",
            &["roads.1".to_owned()],
            now + Duration::from_secs(2)
        ));
        assert!(
            manager
                .acquire_at(
                    "writer@example.test",
                    "demo:roads",
                    &["roads.1".to_owned()],
                    Duration::from_secs(61),
                    now
                )
                .is_err()
        );

        assert!(
            manager
                .acquire_at(
                    "writer@example.test",
                    "demo:roads",
                    &["dup".to_owned(), "dup".to_owned()],
                    Duration::from_secs(1),
                    now
                )
                .is_err()
        );
    }

    #[test]
    fn feature_lock_some_reports_conflicts_and_refreshes_for_owner() {
        let manager = FeatureLockManager::new(3, 4, Duration::from_secs(60));
        let now = Instant::now();
        let held = manager
            .acquire_at(
                "owner-a",
                "demo:roads",
                &["held".to_owned()],
                Duration::from_secs(10),
                now,
            )
            .unwrap();
        let partial = manager
            .acquire_with_action_at(
                "owner-b",
                "demo:roads",
                &["held".to_owned(), "available".to_owned()],
                Duration::from_secs(10),
                LockAction::Some,
                now,
            )
            .unwrap();
        assert_eq!(partial.locked_features[0].feature_id, "available");
        assert_eq!(partial.not_locked_features[0].feature_id, "held");
        assert!(manager.validates_at(
            &partial.token,
            "owner-b",
            "demo:roads",
            &["available".to_owned()],
            now
        ));
        assert!(!manager.refresh_at(&partial.token, "owner-a", Duration::from_secs(20), now));
        assert!(manager.refresh_at(&partial.token, "owner-b", Duration::from_secs(20), now));
        assert!(manager.release(&held, "owner-a"));
        assert!(manager.validates_at(
            &partial.token,
            "owner-b",
            "demo:roads",
            &["available".to_owned()],
            now + Duration::from_secs(15)
        ));
    }

    #[tokio::test]
    async fn feature_lock_backend_is_atomic_across_multiple_types() {
        let manager = FeatureLockManager::new(4, 8, Duration::from_secs(60));
        let first = vec![
            FeatureLockKey {
                type_name: "demo:roads".into(),
                feature_id: "1".into(),
            },
            FeatureLockKey {
                type_name: "demo:buildings".into(),
                feature_id: "1".into(),
            },
        ];
        let acquired = manager
            .acquire_feature_keys("owner-a", &first, Duration::from_secs(30), LockAction::All)
            .await
            .unwrap();
        assert_eq!(acquired.locked_features, first);

        let second = vec![
            FeatureLockKey {
                type_name: "demo:buildings".into(),
                feature_id: "1".into(),
            },
            FeatureLockKey {
                type_name: "demo:roads".into(),
                feature_id: "2".into(),
            },
        ];
        assert!(
            manager
                .acquire_feature_keys("owner-b", &second, Duration::from_secs(30), LockAction::All)
                .await
                .is_err()
        );
        let partial = manager
            .acquire_feature_keys(
                "owner-b",
                &second,
                Duration::from_secs(30),
                LockAction::Some,
            )
            .await
            .unwrap();
        assert_eq!(partial.not_locked_features, second[..1]);
        assert_eq!(partial.locked_features, second[1..]);
    }

    #[tokio::test]
    async fn mutation_permit_closes_authorization_to_commit_lease_race() {
        let manager = FeatureLockManager::new(4, 8, Duration::from_secs(60));
        let feature = FeatureLockKey {
            type_name: "demo:roads".into(),
            feature_id: "1".into(),
        };
        let permit = manager
            .begin_mutation(
                None,
                "writer-a",
                std::slice::from_ref(&feature),
                Duration::from_secs(30),
            )
            .await
            .unwrap();

        assert!(
            manager
                .acquire_feature_keys(
                    "owner-b",
                    std::slice::from_ref(&feature),
                    Duration::from_secs(30),
                    LockAction::All,
                )
                .await
                .is_err()
        );
        assert!(
            manager
                .begin_mutation(
                    None,
                    "writer-b",
                    std::slice::from_ref(&feature),
                    Duration::from_secs(30),
                )
                .await
                .is_err()
        );

        manager.end_mutation(&permit).await.unwrap();
        manager
            .acquire_feature_keys(
                "owner-b",
                std::slice::from_ref(&feature),
                Duration::from_secs(30),
                LockAction::All,
            )
            .await
            .unwrap();
        assert_eq!(
            manager
                .begin_mutation(
                    None,
                    "writer-b",
                    std::slice::from_ref(&feature),
                    Duration::from_secs(30),
                )
                .await,
            Err(WfsError::MissingParameter("LOCKID"))
        );
    }

    #[test]
    fn serializes_multi_and_collection_geometries_as_gml_32() {
        let point = Coordinate {
            x: 1.0,
            y: 2.0,
            z: Some(3.0),
        };
        let line = vec![Coordinate::xy(0.0, 0.0), Coordinate::xy(1.0, 1.0)];
        let ring = vec![
            Coordinate::xy(0.0, 0.0),
            Coordinate::xy(1.0, 0.0),
            Coordinate::xy(1.0, 1.0),
            Coordinate::xy(0.0, 0.0),
        ];
        let geometry = Geometry::GeometryCollection(vec![
            Geometry::MultiPoint(vec![Some(point), None]),
            Geometry::MultiLineString(vec![line]),
            Geometry::MultiPolygon(vec![vec![ring]]),
        ]);
        let mut xml = String::new();
        gml_geometry(
            &mut xml,
            &geometry,
            None,
            None,
            V200,
            tastegeo_crs::AxisOrder::EastNorth,
            SchemaEncodingProfile::ExplicitApplicationSchema,
        )
        .unwrap();
        for marker in [
            "<gml:MultiGeometry srsDimension=\"3\">",
            "<gml:MultiPoint srsDimension=\"3\">",
            "<gml:pos>1 2 3</gml:pos>",
            "<gml:Point/>",
            "<gml:MultiCurve srsDimension=\"2\">",
            "<gml:MultiSurface srsDimension=\"2\">",
            "<gml:Polygon>",
        ] {
            assert!(xml.contains(marker), "missing {marker}: {xml}");
        }
    }

    #[test]
    fn serializes_declared_abstract_feature_properties_in_the_gml_namespace() {
        let attribute = |name: &str, data_type| tastegeo_datastore_api::AttributeDescriptor {
            name: name.to_owned(),
            data_type,
            nullable: true,
            write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
        };
        let schema = FeatureType {
            name: "roads".to_owned(),
            attributes: vec![
                attribute("description", tastegeo_datastore_api::DataType::String),
                attribute("name", tastegeo_datastore_api::DataType::String),
                attribute("geom", tastegeo_datastore_api::DataType::Geometry),
            ],
            geometry_attribute: Some("geom".to_owned()),
            crs: Some(tastegeo_crs::CrsId::Epsg(4326)),
        };
        let feature = Feature {
            id: "roads.1".to_owned(),
            values: BTreeMap::from([
                (
                    "description".to_owned(),
                    Value::String("declared abstract feature".to_owned()),
                ),
                ("name".to_owned(), Value::String("renamed".to_owned())),
                (
                    "geom".to_owned(),
                    Value::Geometry(Geometry::Point(Some(Coordinate::xy(1.0, 2.0)))),
                ),
            ]),
        };
        let mut plan = plan_get_feature(
            &context(b"SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES=demo%3Aroads"),
            10,
        )
        .unwrap();
        bind_get_feature_namespace(&mut plan, &catalog()).unwrap();
        let xml = encode_gml_feature(&plan, &schema, &feature).unwrap();
        assert!(xml.contains("<gml:description>declared abstract feature</gml:description>"));
        assert!(xml.contains("<gml:name>renamed</gml:name>"));
        assert!(!xml.contains("<demo:name>"));
    }

    #[test]
    fn public_read_preserves_structurally_safe_legacy_topology() {
        let schema = catalog().feature_types[0].schema.clone();
        let plan = plan_get_feature(
            &context(b"SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES=demo%3Aroads"),
            10,
        )
        .unwrap();
        let bow_tie = Geometry::Polygon(vec![vec![
            Coordinate::xy(0.0, 0.0),
            Coordinate::xy(1.0, 1.0),
            Coordinate::xy(0.0, 1.0),
            Coordinate::xy(1.0, 0.0),
            Coordinate::xy(0.0, 0.0),
        ]]);
        let mut feature = Feature {
            id: "44".into(),
            values: BTreeMap::from([
                ("geom".into(), Value::Geometry(bow_tie)),
                ("name".into(), Value::String("legacy".into())),
            ]),
        };
        assert_eq!(
            feature.validate(&schema, GeometryLimits::default()),
            Err(StoreError::InvalidFeature)
        );
        validate_public_feature(&mut feature, &plan, &schema, schema.crs).unwrap();
        assert_eq!(feature.id, "roads.44");

        let Some(Value::Geometry(Geometry::Polygon(rings))) = feature.values.get_mut("geom") else {
            unreachable!()
        };
        rings[0][0].x = f64::NAN;
        assert_eq!(
            validate_public_feature(&mut feature, &plan, &schema, schema.crs),
            Err(WfsError::InvalidQuery)
        );
    }

    #[test]
    fn maps_store_scan_and_output_limits_to_resource_limit() {
        for error in [
            StoreError::FeatureLimitExceeded,
            StoreError::ScanLimitExceeded,
            StoreError::RasterLimitExceeded,
        ] {
            assert_eq!(store_error(&error), WfsError::ResourceLimit);
        }
        assert_eq!(
            store_error(&StoreError::InvalidQuery),
            WfsError::InvalidQuery
        );
        assert_eq!(
            schema_store_error(&StoreError::TypeNotFound),
            WfsError::UnknownType
        );
        assert_eq!(
            schema_store_error(&StoreError::Backend),
            WfsError::InvalidQuery
        );
    }

    #[test]
    fn feature_version_history_tracks_state_and_navigation() {
        let manager = FeatureVersionManager::new(8, 8);
        let feature = Feature {
            id: "1".into(),
            values: BTreeMap::from([("name".into(), Value::String("first".into()))]),
        };
        manager
            .apply(vec![PendingVersionMutation::Insert {
                type_name: "demo:roads".into(),
                feature: feature.clone(),
            }])
            .unwrap();
        let first = manager.resolve("demo:roads", "roads.1", FeatureVersionNavigation::Last);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].version, 1);
        assert_eq!(first[0].state, FeatureVersionState::Valid);
        assert_eq!(first[0].previous_rid, None);

        let mut updated = feature.clone();
        updated
            .values
            .insert("name".into(), Value::String("second".into()));
        manager
            .apply(vec![PendingVersionMutation::Update {
                type_name: "demo:roads".into(),
                before: feature.clone(),
                after: updated.clone(),
            }])
            .unwrap();
        let last = manager.resolve("demo:roads", "roads.1", FeatureVersionNavigation::Last);
        assert_eq!(last[0].version, 2);
        assert_eq!(last[0].previous_rid.as_deref(), Some("roads.1"));
        assert_eq!(
            manager.resolve("demo:roads", "roads.1", FeatureVersionNavigation::Number(2))[0].rid,
            last[0].rid
        );
        assert_eq!(
            manager.resolve("demo:roads", "roads.1", FeatureVersionNavigation::Exact)[0].state,
            FeatureVersionState::Superseded
        );
        assert_eq!(
            manager.resolve("demo:roads", &last[0].rid, FeatureVersionNavigation::Next),
            [] as [FeatureVersionRecord; 0]
        );
        assert_eq!(
            manager.resolve(
                "demo:roads",
                &last[0].rid,
                FeatureVersionNavigation::Previous
            )[0]
            .rid,
            "roads.1"
        );

        manager
            .apply(vec![PendingVersionMutation::Delete {
                type_name: "demo:roads".into(),
                before: updated,
            }])
            .unwrap();
        assert_eq!(
            manager.resolve("demo:roads", "roads.1", FeatureVersionNavigation::Last)[0].state,
            FeatureVersionState::Retired
        );
    }

    #[test]
    fn durable_feature_version_history_survives_reopen_and_rejects_corruption() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("feature-history.json");
        let feature = Feature {
            id: "7".into(),
            values: BTreeMap::from([("name".into(), Value::String("before".into()))]),
        };
        let mut after = feature.clone();
        after
            .values
            .insert("name".into(), Value::String("after".into()));
        {
            let manager = FeatureVersionManager::open_file(path.clone(), 8, 8, 64 * 1024).unwrap();
            manager
                .apply(vec![PendingVersionMutation::Update {
                    type_name: "demo:roads".into(),
                    before: feature,
                    after,
                }])
                .unwrap();
        }
        let recovered = FeatureVersionManager::open_file(path.clone(), 8, 8, 64 * 1024).unwrap();
        let records = recovered.resolve("demo:roads", "roads.7", FeatureVersionNavigation::All);
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].state, FeatureVersionState::Superseded);
        assert_eq!(records[1].state, FeatureVersionState::Valid);
        assert_eq!(records[1].previous_rid.as_deref(), Some("roads.7"));
        assert!(!recovered.contains_immutable_rid("demo:roads", "roads.7"));
        assert!(recovered.contains_immutable_rid("demo:roads", "roads.7-v2"));

        std::fs::write(&path, br#"{"schema_version":1,"chains":[]}"#).unwrap();
        assert!(FeatureVersionManager::open_file(path, 8, 8, 8).is_err());
    }

    #[test]
    fn durable_retired_feature_reactivation_survives_reopen() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("feature-history.json");
        let feature = Feature {
            id: "7".into(),
            values: BTreeMap::from([("name".into(), Value::String("before".into()))]),
        };
        let query = transaction_query(
            "demo:roads",
            Some(tastegeo_datastore_api::Predicate::ResourceId(
                "roads.7".into(),
            )),
        );

        {
            let manager = FeatureVersionManager::open_file(path.clone(), 8, 8, 64 * 1024).unwrap();
            manager
                .apply(vec![PendingVersionMutation::Insert {
                    type_name: "demo:roads".into(),
                    feature: feature.clone(),
                }])
                .unwrap();
            manager
                .apply(vec![PendingVersionMutation::Delete {
                    type_name: "demo:roads".into(),
                    before: feature,
                }])
                .unwrap();

            let restored = manager
                .retired_snapshot_for_explicit_mutation(&query)
                .expect("an explicit root ResourceId may reactivate its retired feature");
            assert_eq!(restored.id, "7");
            let mut updated = restored.clone();
            updated
                .values
                .insert("name".into(), Value::String("after".into()));
            manager
                .apply(vec![PendingVersionMutation::Update {
                    type_name: "demo:roads".into(),
                    before: restored,
                    after: updated,
                }])
                .unwrap();
        }

        let recovered = FeatureVersionManager::open_file(path, 8, 8, 64 * 1024).unwrap();
        let records = recovered.resolve("demo:roads", "roads.7", FeatureVersionNavigation::All);
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].rid, "roads.7");
        assert_eq!(records[0].state, FeatureVersionState::Superseded);
        assert_eq!(records[1].rid, "roads.7-v2");
        assert_eq!(records[1].version, 2);
        assert_eq!(records[1].state, FeatureVersionState::Valid);
        assert_eq!(records[1].previous_rid.as_deref(), Some("roads.7"));
        assert_eq!(
            records[1].feature.values.get("name"),
            Some(&Value::String("after".into()))
        );
    }

    #[test]
    fn mixed_insert_version_results_remain_bound_to_their_feature_type() {
        let manager = FeatureVersionManager::new(8, 8);
        for type_name in ["demo:roads", "demo:lakes"] {
            manager
                .apply(vec![PendingVersionMutation::Insert {
                    type_name: type_name.into(),
                    feature: Feature {
                        id: "1".into(),
                        values: BTreeMap::new(),
                    },
                }])
                .unwrap();
        }
        let plan = TransactionPlan {
            handles: TransactionHandles::default(),
            response_limit: None,
            version: V200,
            operations: vec![
                TransactionOperation::Insert {
                    identity: tastegeo_datastore_api::InsertIdentity::ProvidedAttributes,
                    type_name: "demo:roads".into(),
                    features: Vec::new(),
                },
                TransactionOperation::Insert {
                    identity: tastegeo_datastore_api::InsertIdentity::ProvidedAttributes,
                    type_name: "demo:lakes".into(),
                    features: Vec::new(),
                },
            ],
            lock_id: None,
            release_action: LockAction::All,
        };
        let mut summary = TransactionSummary {
            inserted: 2,
            inserted_ids: vec!["1".into(), "1".into()],
            ..TransactionSummary::default()
        };
        append_version_results(
            &manager,
            &plan,
            &[
                ("demo:roads".into(), vec!["1".into()]),
                ("demo:lakes".into(), vec!["1".into()]),
            ],
            &mut summary,
        );
        assert_eq!(summary.inserted_versions.len(), 2);
        assert_eq!(summary.inserted_versions[0].rid, "roads.1");
        assert_eq!(summary.inserted_versions[1].rid, "lakes.1");
    }

    #[test]
    fn version_selector_and_transaction_response_match_wfs20_contract() {
        let xml = br#"<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:fes="http://www.opengis.net/fes/2.0" service="WFS" version="2.0.0"><wfs:Query typeNames="demo:roads"><fes:Filter><fes:ResourceId rid="roads.2-v3" version="PREVIOUS"/></fes:Filter></wfs:Query></wfs:GetFeature>"#;
        let request = request_context_from_xml("version-selector".into(), xml, 4096).unwrap();
        assert_eq!(
            feature_version_request(&request).unwrap(),
            Some(FeatureVersionRequest {
                rid: "roads.2-v3".into(),
                navigation: FeatureVersionNavigation::Previous,
                resource_id_filter: true,
            })
        );

        let stored = context(
            b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&STOREDQUERY_ID=urn%3Aogc%3Adef%3Aquery%3AOGC-WFS%3A%3AGetFeatureById&ID=roads.2-v3",
        );
        assert_eq!(
            feature_version_request(&stored).unwrap(),
            Some(FeatureVersionRequest {
                rid: "roads.2-v3".into(),
                navigation: FeatureVersionNavigation::Exact,
                resource_id_filter: false,
            })
        );

        let summary = TransactionSummary {
            inserted: 1,
            inserted_ids: vec!["2".into()],
            inserted_versions: vec![TransactionVersionResult {
                rid: "roads.2".into(),
                previous_rid: None,
                version: 1,
            }],
            updated: 1,
            updated_versions: vec![TransactionVersionResult {
                rid: "roads.2-v2".into(),
                previous_rid: Some("roads.2".into()),
                version: 2,
            }],
            ..TransactionSummary::default()
        };
        let response =
            String::from_utf8(transaction_response(&summary, 4096).unwrap().body).unwrap();
        assert_eq!(response.matches("<wfs:InsertResults>").count(), 1);
        assert_eq!(response.matches("rid=\"roads.2\"").count(), 1);
        assert!(response.contains("rid=\"roads.2-v2\" version=\"2\" previousRid=\"roads.2\""));
    }

    #[test]
    fn parses_wfs20_replace_with_resource_filter() {
        let xml = br#"<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:fes="http://www.opengis.net/fes/2.0" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:demo="urn:demo&amp;roads" service="WFS" version="2.0.0"><wfs:Replace><demo:roads gml:id="roads.replacement"><demo:geom><gml:Point srsName="EPSG:4326"><gml:pos>127 37</gml:pos></gml:Point></demo:geom><demo:name>Replacement</demo:name></demo:roads><fes:Filter><fes:ResourceId rid="roads.1"/></fes:Filter></wfs:Replace></wfs:Transaction>"#;
        let context = request_context_from_xml("replace".into(), xml, 16_384).unwrap();
        assert_eq!(context.parameters.values("TYPENAMES"), vec!["demo:roads"]);
        assert_eq!(
            canonical_transaction_type_names(&context, &catalog()).unwrap(),
            vec!["demo:roads"]
        );
        let plan = parse_transaction_xml_with_context(
            xml,
            &catalog(),
            Some(&context),
            TransactionXmlLimits::default(),
        )
        .unwrap();
        assert!(matches!(
            &plan.operations[0],
            TransactionOperation::Replace { query, type_name, feature, .. }
                if type_name == "demo:roads"
                    && feature.id == "roads.replacement"
                    && matches!(query.predicate, Some(tastegeo_datastore_api::Predicate::ResourceId(ref id)) if id == "1")
        ));
    }

    #[test]
    fn wfs20_replace_preserves_materialized_gml_description_and_name() {
        let mut intrinsic_catalog = catalog();
        intrinsic_catalog.feature_types[0].schema.attributes = vec![
            AttributeDescriptor {
                name: "description".into(),
                data_type: DataType::String,
                nullable: true,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            },
            AttributeDescriptor {
                name: "name".into(),
                data_type: DataType::String,
                nullable: true,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            },
            AttributeDescriptor {
                name: "identifier".into(),
                data_type: DataType::String,
                nullable: true,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Defaulted,
            },
            AttributeDescriptor {
                name: "geom".into(),
                data_type: DataType::Geometry,
                nullable: false,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            },
        ];
        let xml = br#"<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:fes="http://www.opengis.net/fes/2.0" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:demo="urn:demo&amp;roads" service="WFS" version="2.0.0"><wfs:Replace><demo:roads gml:id="roads.replacement"><gml:description>Lorem ipsum dolor sit amet.</gml:description><gml:identifier>cite-replacement-identifier</gml:identifier><gml:name>Replacement name</gml:name><demo:identifier>application-identifier</demo:identifier><demo:geom><gml:Point srsName="EPSG:4326"><gml:pos>127 37</gml:pos></gml:Point></demo:geom></demo:roads><fes:Filter><fes:ResourceId rid="roads.1"/></fes:Filter></wfs:Replace></wfs:Transaction>"#;
        let context =
            request_context_from_xml("replace-gml-intrinsics".into(), xml, 16_384).unwrap();
        let plan = parse_transaction_xml_with_context(
            xml,
            &intrinsic_catalog,
            Some(&context),
            TransactionXmlLimits::default(),
        )
        .unwrap();
        let TransactionOperation::Replace {
            feature,
            gml_identifier,
            ..
        } = &plan.operations[0]
        else {
            panic!("replace expected");
        };
        assert_eq!(
            gml_identifier.as_deref(),
            Some("cite-replacement-identifier")
        );
        assert_eq!(
            feature.values.get("description"),
            Some(&Value::String("Lorem ipsum dolor sit amet.".into()))
        );
        assert_eq!(
            feature.values.get("name"),
            Some(&Value::String("Replacement name".into()))
        );
        assert_eq!(
            feature.values.get("identifier"),
            Some(&Value::String("application-identifier".into()))
        );
    }

    #[test]
    fn versioned_replace_serializes_gml_and_application_identifiers_separately() {
        let mut response_catalog = catalog();
        response_catalog.feature_types[0].schema.attributes.insert(
            0,
            AttributeDescriptor {
                name: "identifier".into(),
                data_type: DataType::String,
                nullable: false,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            },
        );
        let published = &response_catalog.feature_types[0];
        let request =
            context(b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=demo%3Aroads");
        let mut plan = plan_get_feature(&request, 10).unwrap();
        bind_get_feature_namespace_with_context(&mut plan, &response_catalog, &request).unwrap();
        let feature = Feature {
            id: "roads.1-v2".into(),
            values: BTreeMap::from([
                (
                    HISTORY_GML_IDENTIFIER.into(),
                    Value::String("gml-identifier".into()),
                ),
                (
                    "identifier".into(),
                    Value::String("application-identifier".into()),
                ),
                (
                    "geom".into(),
                    Value::Geometry(Geometry::Point(Some(Coordinate::xy(127.0, 37.0)))),
                ),
            ]),
        };

        let xml = encode_gml_feature(&plan, &published.schema, &feature).unwrap();
        assert!(xml.contains("<gml:identifier>gml-identifier</gml:identifier>"));
        assert!(xml.contains("<demo:identifier>application-identifier</demo:identifier>"));
    }

    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "the exact CITE feature schema and payload remain together as one regression fixture"
    )]
    fn parses_cite_insert_without_confusing_gml_metadata_with_application_properties() {
        let mut cite_catalog = catalog();
        let published = &mut cite_catalog.feature_types[0];
        published.name = "sf:PrimitiveGeoFeature".into();
        published.namespace_uri = "http://cite.opengeospatial.org/gmlsf".into();
        published.schema.name = "PrimitiveGeoFeature".into();
        published.schema.attributes = vec![
            AttributeDescriptor {
                name: "description".into(),
                data_type: DataType::String,
                nullable: true,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            },
            AttributeDescriptor {
                name: "name".into(),
                data_type: DataType::String,
                nullable: true,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            },
            AttributeDescriptor {
                name: "pointProperty".into(),
                data_type: DataType::Geometry,
                nullable: true,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            },
            AttributeDescriptor {
                name: "intProperty".into(),
                data_type: DataType::Int32,
                nullable: false,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            },
            AttributeDescriptor {
                name: "uriProperty".into(),
                data_type: DataType::String,
                nullable: true,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            },
            AttributeDescriptor {
                name: "measurand".into(),
                data_type: DataType::Float64,
                nullable: false,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            },
            AttributeDescriptor {
                name: "dateProperty".into(),
                data_type: DataType::DateTime,
                nullable: true,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            },
            AttributeDescriptor {
                name: "decimalProperty".into(),
                data_type: DataType::Float64,
                nullable: false,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            },
            AttributeDescriptor {
                name: "identifier".into(),
                data_type: DataType::String,
                nullable: true,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            },
            AttributeDescriptor {
                name: "id".into(),
                data_type: DataType::String,
                nullable: false,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            },
        ];
        published.schema.geometry_attribute = Some("pointProperty".into());
        let cite_schema = published.schema.clone();

        let xml = br#"<?xml version="1.0" encoding="UTF-8"?><wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:gml="http://www.opengis.net/gml/3.2" service="WFS" version="2.0.0"><wfs:Insert><sf:PrimitiveGeoFeature xmlns:sf="http://cite.opengeospatial.org/gmlsf" gml:id="id-cite"><gml:identifier codeSpace="http://cite.opengeospatial.org/">metadata-only</gml:identifier><sf:description>description-f001</sf:description><sf:name>name-f001</sf:name><sf:pointProperty><gml:Point gml:id="point-cite" srsDimension="2" srsName="urn:ogc:def:crs:EPSG::4326"><gml:pos>2.00342 39.73245</gml:pos></gml:Point></sf:pointProperty><sf:intProperty>155</sf:intProperty><sf:uriProperty>http://www.opengeospatial.org/</sf:uriProperty><sf:measurand>12765.0</sf:measurand><sf:dateProperty>2006-10-25 00:00:00+00</sf:dateProperty><sf:decimalProperty>5.03</sf:decimalProperty><sf:identifier>PrimitiveGeoFeature.f001</sf:identifier></sf:PrimitiveGeoFeature></wfs:Insert></wfs:Transaction>"#;
        let request = request_context_from_xml("cite-insert".into(), xml, 64 * 1024).unwrap();
        let plan = parse_transaction_xml_with_context(
            xml,
            &cite_catalog,
            Some(&request),
            TransactionXmlLimits::default(),
        )
        .unwrap();
        let TransactionOperation::Insert { features, .. } = &plan.operations[0] else {
            panic!("insert expected");
        };
        assert_eq!(features.len(), 1);
        assert_eq!(features[0].values.len(), 10);
        assert_eq!(
            features[0].values.get("id"),
            Some(&Value::String("id-cite".into()))
        );
        assert_eq!(
            features[0].values.get("identifier"),
            Some(&Value::String("PrimitiveGeoFeature.f001".into()))
        );
        assert_eq!(
            features[0].values.get("dateProperty"),
            Some(&Value::DateTime("2006-10-25T00:00:00+00:00".into()))
        );

        let response_plan = GetFeaturePlan {
            schema_encoding: SchemaEncodingProfile::ExplicitApplicationSchema,
            version: V200,
            type_name: "sf:PrimitiveGeoFeature".into(),
            properties: None,
            filter: None,
            bbox: None,
            output_crs: None,
            gml_crs: None,
            sort: Vec::new(),
            offset: 0,
            paging_requested: false,
            limit: None,
            hits_only: false,
            get_feature_by_id: false,
            output_format: FeatureOutputFormat::Gml,
            csv_separator: ',',
            feature_namespace_uri: Some("http://cite.opengeospatial.org/gmlsf".into()),
            public_schema: None,
            application_schema_url: None,
            hits_next_url: None,
            previous_url: None,
            feature_bounding: false,
        };
        let mut postgis_feature = features[0].clone();
        postgis_feature.values.insert(
            "dateProperty".into(),
            Value::DateTime("2006-10-25 00:00:00+00".into()),
        );
        let gml = encode_gml_feature(&response_plan, &cite_schema, &postgis_feature).unwrap();
        assert!(gml.contains("<sf:dateProperty>2006-10-25T00:00:00+00:00</sf:dateProperty>"));
        postgis_feature
            .values
            .insert("dateProperty".into(), Value::Date("2006-10-25".into()));
        let gml = encode_gml_feature(&response_plan, &cite_schema, &postgis_feature).unwrap();
        assert!(gml.contains("<sf:dateProperty>2006-10-25Z</sf:dateProperty>"));
    }

    #[test]
    fn serializes_timezone_free_database_dates_with_explicit_utc_offset() {
        let mut output = String::new();
        write_xml_date(&mut output, "2006-10-25");
        assert_eq!(output, "2006-10-25Z");

        output.clear();
        write_xml_date(&mut output, "2006-10-25+09:00");
        assert_eq!(output, "2006-10-25+09:00");
    }
    #[test]
    fn legacy_write_profiles_parse_bound_identities_and_wire_results() {
        for version in [V100, V110] {
            let xml = format!(
                r#"<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs" xmlns:demo="urn:demo&amp;roads" xmlns:ogc="http://www.opengis.net/ogc" service="WFS" version="{version}"><wfs:Update typeName="demo:roads"><wfs:Property><wfs:Name>name</wfs:Name><wfs:Value>Renamed</wfs:Value></wfs:Property><ogc:Filter><ogc:FeatureId fid="roads.1"/></ogc:Filter></wfs:Update></wfs:Transaction>"#
            );
            let c = request_context_from_xml("legacy".into(), xml.as_bytes(), 64 * 1024).unwrap();
            assert_eq!(
                canonical_transaction_type_names(&c, &catalog()).unwrap(),
                vec!["demo:roads"]
            );
            let plan = parse_transaction_xml_with_context(
                xml.as_bytes(),
                &catalog(),
                Some(&c),
                TransactionXmlLimits::default(),
            )
            .unwrap();
            assert_eq!(plan.version, version);
            assert_eq!(plan.operations.len(), 1);
            let result = transaction_response_for_version(
                &TransactionSummary {
                    inserted: 1,
                    inserted_ids: vec!["roads.3".into()],
                    ..TransactionSummary::default()
                },
                version,
                4096,
            )
            .unwrap();
            let body = String::from_utf8(result.body).unwrap();
            assert!(body.contains("http://www.opengis.net/wfs"));
            assert!(body.contains("ogc:FeatureId"));
            assert!(!body.contains("fes:ResourceId"));
            assert_eq!(
                legacy_write::duration(Some("2"), version).unwrap(),
                Duration::from_secs(120)
            );
        }
        assert!(legacy_write::duration(Some("18446744073709551615"), V110).is_err());
    }

    #[test]
    fn legacy_lock_xml_and_token_transport_preserve_authorization_identity() {
        for version in [V100, V110] {
            let lock = format!(
                r#"<wfs:LockFeature xmlns:wfs="http://www.opengis.net/wfs" xmlns:demo="urn:demo&amp;roads" xmlns:ogc="http://www.opengis.net/ogc" service="WFS" version="{version}" expiry="2"><wfs:Lock typeName="demo:roads"><ogc:Filter><ogc:FeatureId fid="roads.1"/></ogc:Filter></wfs:Lock></wfs:LockFeature>"#
            );
            let c = request_context_from_xml("lock".into(), lock.as_bytes(), 64 * 1024).unwrap();
            assert_eq!(
                canonical_lock_feature_type_names(&c, &catalog()).unwrap(),
                vec!["demo:roads"]
            );
            let p = parse_lock_feature_xml_with_context(
                lock.as_bytes(),
                &catalog(),
                Some(&c),
                TransactionXmlLimits::default(),
            )
            .unwrap();
            assert_eq!(p.version, version);
            assert_eq!(p.duration, Duration::from_secs(120));
            assert_eq!(p.queries.len(), 1);
            let release = format!(
                r#"<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs" service="WFS" version="{version}" releaseAction="ALL"><wfs:LockId>urn:uuid:lease</wfs:LockId></wfs:Transaction>"#
            );
            let c =
                request_context_from_xml("release".into(), release.as_bytes(), 64 * 1024).unwrap();
            assert_eq!(c.parameters.first("LOCKID"), Some("urn:uuid:lease"));
            let p = parse_transaction_xml_with_context(
                release.as_bytes(),
                &catalog(),
                Some(&c),
                TransactionXmlLimits::default(),
            )
            .unwrap();
            assert_eq!(p.operations, [] as [TransactionOperation; 0]);
            assert_eq!(p.lock_id.as_deref(), Some("urn:uuid:lease"));
            let duplicate = release.replace(
                "</wfs:LockId>",
                "</wfs:LockId><wfs:LockId>other</wfs:LockId>",
            );
            assert!(
                request_context_from_xml("duplicate".into(), duplicate.as_bytes(), 64 * 1024)
                    .is_err()
            );
        }
    }
    include!("fixed_stored_query_tests.rs");
    include!("legacy_feature_id_attribute_tests.rs");
}

mod legacy_write;
