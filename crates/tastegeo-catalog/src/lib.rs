#![doc = "Workspace, store, resource, layer, style, and service catalog domain models."]
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use arc_swap::ArcSwap;
use quick_xml::{Reader, events::Event};
use serde::{Deserialize, Serialize};
pub use tastegeo_config::SecretReference;
use tastegeo_config::Validate;
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Workspace {
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Namespace {
    pub prefix: String,
    pub uri: String,
    pub workspace: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum StoreEndpoint {
    Database {
        connection: SecretReference,
    },
    File {
        root: String,
    },
    Remote {
        endpoint: String,
        credential: Option<SecretReference>,
    },
    ExternalWms {
        capabilities: String,
        credential: Option<SecretReference>,
        #[serde(default)]
        discovered_layers: Vec<String>,
        #[serde(default)]
        disabled_layers: Vec<String>,
    },
    ExternalWfs {
        capabilities: String,
        credential: Option<SecretReference>,
    },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StoreKind {
    #[default]
    Vector,
    Raster,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceKind {
    #[default]
    Feature,
    Coverage,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Store {
    pub name: String,
    pub workspace: String,
    pub endpoint: StoreEndpoint,
    #[serde(default)]
    pub kind: StoreKind,
    #[serde(default)]
    pub native_schema: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expose_primary_keys: Option<bool>,
}

/// Explicit Shapefile decoding settings; absence retains the source's defaults.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileStoreOptions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub charset: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timezone: Option<String>,
    /// Explicit local-write consent; the backend still requires an externally trusted fence.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub writable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resource {
    pub name: String,
    pub store: String,
    pub native_crs: Option<String>,
    #[serde(default)]
    pub kind: ResourceKind,
    #[serde(default)]
    pub native_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogBounds {
    pub min_x: String,
    pub min_y: String,
    pub max_x: String,
    pub max_y: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crs: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceMetadata {
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abstract_text: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keywords: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native_bounds: Option<CatalogBounds>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub geographic_bounds: Option<CatalogBounds>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub metadata_links: Vec<MetadataLink>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub declared_attributes: Vec<ResourceAttributeMetadata>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub coverage_band_names: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coverage_output_transparent_color: Option<[u8; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coverage_native_format: Option<String>,
    /// Time and elevation of an indexed mosaic, read from its store when the server starts;
    /// never stored.
    #[serde(skip)]
    pub dimensions: Vec<ResourceDimension>,
    /// A `PostGIS` SQL view behind this feature type (`GeoServer`'s `JDBC_VIRTUAL_TABLE`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub virtual_table: Option<VirtualTable>,
    /// Time and elevation of a feature type, taken from its attributes (`GeoServer`'s `time` and
    /// `elevation` metadata entries).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub vector_dimensions: Vec<VectorDimension>,
}

/// A WMS dimension of a feature type: `time` or `elevation`, read from an attribute (and, for a
/// range per feature, an end attribute).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VectorDimension {
    pub name: String,
    pub attribute: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_attribute: Option<String>,
}

impl VectorDimension {
    /// Checks the name (`time` or `elevation`) and attribute names.
    ///
    /// # Errors
    /// Returns a catalog error for another name or an unsafe attribute name.
    pub fn validate(&self) -> Result<(), CatalogError> {
        let attribute = |value: &str| valid_native_identifier(value) && value.len() <= 128;
        if !matches!(self.name.as_str(), "time" | "elevation")
            || !attribute(&self.attribute)
            || self
                .end_attribute
                .as_deref()
                .is_some_and(|end| !attribute(end))
        {
            return Err(CatalogError::InvalidName("vector dimension"));
        }
        Ok(())
    }
}

/// A feature type defined by SQL (`GeoServer` "SQL view"): `%name%` placeholders are filled per
/// request from `VIEWPARAMS`, checked by each parameter's validator.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VirtualTable {
    pub name: String,
    pub sql: String,
    #[serde(default)]
    pub escape_sql: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_column: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub geometry: Option<VirtualTableGeometry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parameters: Vec<VirtualTableParameter>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VirtualTableGeometry {
    pub name: String,
    /// `Point`, `LineString`, `Polygon`, `MultiPolygon`, … or `Geometry`.
    pub geometry_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub srid: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VirtualTableParameter {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub regexp_validator: Option<String>,
}

impl VirtualTable {
    /// Bounds sizes and names; the `PostGIS` store checks the SQL and validators when it opens.
    ///
    /// # Errors
    /// Returns a catalog error for an empty or oversized definition or an unsafe name.
    pub fn validate(&self) -> Result<(), CatalogError> {
        let identifier = |value: &str| valid_native_identifier(value) && value.len() <= 63;
        if !identifier(&self.name)
            || self.sql.trim().is_empty()
            || self.sql.len() > 64 * 1024
            || self.parameters.len() > 64
            || self
                .key_column
                .as_deref()
                .is_some_and(|key| !identifier(key))
            || self.geometry.as_ref().is_some_and(|geometry| {
                !identifier(&geometry.name) || geometry.geometry_type.len() > 64
            })
            || self.parameters.iter().any(|parameter| {
                !identifier(&parameter.name)
                    || parameter
                        .default_value
                        .as_ref()
                        .is_some_and(|value| value.len() > 1024)
                    || parameter
                        .regexp_validator
                        .as_ref()
                        .is_some_and(|value| value.len() > 1024)
            })
        {
            return Err(CatalogError::InvalidName("virtual table"));
        }
        Ok(())
    }
}

/// A WMS dimension of a resource (`time` in ISO 8601, `elevation` in metres).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ResourceDimension {
    pub name: String,
    pub units: String,
    pub unit_symbol: Option<String>,
    pub default_value: String,
    pub values: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceAttributeMetadata {
    pub name: String,
    pub min_occurs: u8,
    pub max_occurs: u8,
    pub nillable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetadataLink {
    pub mime_type: String,
    pub metadata_type: String,
    pub location: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WmtsSampleDimension {
    pub identifier: String,
    pub values: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
    #[serde(default)]
    pub current: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Style {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abstract_text: Option<String>,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Layer {
    pub name: String,
    pub resource: String,
    pub default_style: Option<String>,
    #[serde(default = "default_queryable")]
    pub queryable: bool,
}

const fn default_queryable() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayerGroup {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abstract_text: Option<String>,
    #[serde(default)]
    pub mode: LayerGroupMode,
    pub layers: Vec<String>,
    pub styles: Vec<Option<String>>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum LayerGroupMode {
    #[default]
    Named,
    Single,
}

pub const MAX_URL_CHECKS: usize = 256;
pub const MAX_URL_CHECK_NAME_BYTES: usize = 128;
pub const MAX_URL_CHECK_DESCRIPTION_BYTES: usize = 1_024;
pub const MAX_URL_CHECK_REGEX_BYTES: usize = 4_096;
pub const MAX_URL_CHECK_LOCATION_BYTES: usize = 8_192;

/// One runtime-configurable, full-location regular-expression URL check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UrlCheck {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default)]
    pub enabled: bool,
    pub regex: String,
}

/// Ordered URL-check policy. An enabled policy is fail-closed when no rule matches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UrlChecksConfiguration {
    #[serde(default = "default_url_checks_enabled")]
    pub enabled: bool,
    #[serde(default)]
    pub checks: Vec<UrlCheck>,
}

const fn default_url_checks_enabled() -> bool {
    true
}

impl Default for UrlChecksConfiguration {
    fn default() -> Self {
        Self {
            enabled: true,
            checks: Vec::new(),
        }
    }
}

impl UrlChecksConfiguration {
    /// Validates bounded names, descriptions, uniqueness, and regex compilation.
    ///
    /// # Errors
    /// Returns a stable catalog validation error without exposing rule contents.
    pub fn validate(&self) -> Result<(), CatalogError> {
        if self.checks.len() > MAX_URL_CHECKS {
            return Err(CatalogError::UrlCheckLimit);
        }
        let mut names = std::collections::BTreeSet::new();
        for check in &self.checks {
            if !valid_url_check_name(&check.name) {
                return Err(CatalogError::InvalidUrlCheckName);
            }
            if !names.insert(check.name.as_str()) {
                return Err(CatalogError::DuplicateUrlCheckName);
            }
            if check.description.as_ref().is_some_and(|description| {
                description.len() > MAX_URL_CHECK_DESCRIPTION_BYTES
                    || description.chars().any(char::is_control)
            }) {
                return Err(CatalogError::InvalidUrlCheckDescription);
            }
            bounded_url_check_regex(&check.regex)?;
        }
        Ok(())
    }

    /// Applies `GeoServer`'s ordered enabled-rule policy with full-string regex matching.
    #[must_use]
    pub fn confirms(&self, location: &str) -> bool {
        if !self.enabled {
            return true;
        }
        if location.is_empty() || location.len() > MAX_URL_CHECK_LOCATION_BYTES {
            return false;
        }
        self.checks
            .iter()
            .filter(|check| check.enabled)
            .any(|check| {
                bounded_url_check_regex(&check.regex).is_ok_and(|regex| regex.is_match(location))
            })
    }
}

fn valid_url_check_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_URL_CHECK_NAME_BYTES
        && !name.chars().any(char::is_control)
        && !name.contains(['/', '\\'])
        && name != "."
        && name != ".."
}

fn bounded_url_check_regex(pattern: &str) -> Result<regex::Regex, CatalogError> {
    if pattern.is_empty() || pattern.len() > MAX_URL_CHECK_REGEX_BYTES {
        return Err(CatalogError::InvalidUrlCheckRegex);
    }
    regex::RegexBuilder::new(&format!("^(?:{pattern})$"))
        .size_limit(512 * 1024)
        .dfa_size_limit(512 * 1024)
        .build()
        .map_err(|_| CatalogError::InvalidUrlCheckRegex)
}

/// An operator-defined WMTS tile matrix set (GWC REST `/gwc/rest/gridsets/{name}`) of 256-pixel
/// tiles. The catalog checks its shape; the WMTS layer also checks the CRS and matrix sizes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TileGridSet {
    pub name: String,
    pub epsg: u32,
    /// Lower left corner of the level 0 matrix (east, north) in CRS units.
    pub origin_x: f64,
    pub origin_y: f64,
    /// Matrix width and height at level 0.
    pub tiles_wide: u32,
    pub tiles_high: u32,
    /// Size of one pixel at level 0 in CRS units; each level halves it.
    pub resolution: f64,
    pub max_level: u8,
}

// Validation keeps every float finite, so equality is reflexive.
impl Eq for TileGridSet {}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Catalog {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub workspace_services: BTreeMap<String, BTreeMap<String, ServiceSettings>>,
    pub workspaces: BTreeMap<String, Workspace>,
    /// `GeoServer`'s default workspace also scopes unqualified WMS style names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_workspace: Option<String>,
    pub namespaces: BTreeMap<String, Namespace>,
    pub stores: BTreeMap<String, Store>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub file_store_options: BTreeMap<String, FileStoreOptions>,
    pub resources: BTreeMap<String, Resource>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub resource_metadata: BTreeMap<String, ResourceMetadata>,
    pub styles: BTreeMap<String, Style>,
    pub layers: BTreeMap<String, Layer>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub layer_styles: BTreeMap<String, Vec<String>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub wmts_sample_dimensions: BTreeMap<String, Vec<WmtsSampleDimension>>,
    /// Operator-defined WMTS tile matrix sets, by name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tile_gridsets: BTreeMap<String, TileGridSet>,
    pub layer_groups: BTreeMap<String, LayerGroup>,
    #[serde(default)]
    pub url_checks: UrlChecksConfiguration,
    /// Who runs the server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contact: Option<ImportedContactMetadata>,
    /// When a layer or layer group last changed, by name; see [`Catalog::note_changes`].
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub modified: BTreeMap<String, String>,
    /// When a layer or layer group first appeared, by name; see [`Catalog::note_changes`].
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub created: BTreeMap<String, String>,
}

impl Catalog {
    fn validate_workspaces(&self) -> Result<(), CatalogError> {
        if let Some(name) = &self.default_workspace {
            require(&self.workspaces, name, "default workspace")?;
        }
        for (key, workspace) in &self.workspaces {
            validate_entry(key, &workspace.name, "workspace")?;
        }
        Ok(())
    }

    fn validate_services(&self) -> Result<(), CatalogError> {
        service_settings::validate(self)?;
        contact::validate(self)?;
        modified::validate(self)
    }

    /// Validates only the operator-defined WMTS gridsets (a gridset change touches nothing else).
    ///
    /// # Errors
    /// Returns [`CatalogError::InvalidTileGridSet`] or a key/name mismatch.
    pub fn validate_tile_gridsets(&self) -> Result<(), CatalogError> {
        validate_tile_gridsets(self)
    }

    /// Validates names and every catalog reference as one immutable graph.
    ///
    /// # Errors
    ///
    /// Returns the first stable integrity error without activating the graph.
    pub fn validate(&self) -> Result<(), CatalogError> {
        self.validate_workspaces()?;
        self.validate_services()?;
        for (key, namespace) in &self.namespaces {
            validate_entry(key, &namespace.prefix, "namespace")?;
            if namespace.uri.trim().is_empty() {
                return Err(CatalogError::EmptyValue("namespace URI"));
            }
            require(
                &self.workspaces,
                &namespace.workspace,
                "namespace workspace",
            )?;
        }
        for (key, store) in &self.stores {
            validate_entry(key, &store.name, "store")?;
            require(&self.workspaces, &store.workspace, "store workspace")?;
            if store
                .native_schema
                .as_deref()
                .is_some_and(|value| !valid_native_identifier(value))
            {
                return Err(CatalogError::InvalidName("store native schema"));
            }
            validate_store_endpoint(store)?;
        }
        validate_file_store_options(self)?;
        for (key, resource) in &self.resources {
            validate_entry(key, &resource.name, "resource")?;
            require(&self.stores, &resource.store, "resource store")?;
            let store = &self.stores[&resource.store];
            if !matches!(
                (store.kind, resource.kind),
                (StoreKind::Vector, ResourceKind::Feature)
                    | (StoreKind::Raster, ResourceKind::Coverage)
            ) {
                return Err(CatalogError::ResourceStoreKind);
            }
            if resource.native_name.as_deref().is_some_and(|value| {
                let external = matches!(
                    &store.endpoint,
                    StoreEndpoint::ExternalWms { .. } | StoreEndpoint::ExternalWfs { .. }
                );
                if external {
                    !valid_external_native_name(value)
                } else {
                    !valid_native_identifier(value)
                }
            }) {
                return Err(CatalogError::InvalidName("resource native name"));
            }
        }
        for (resource, metadata) in &self.resource_metadata {
            require(&self.resources, resource, "resource metadata resource")?;
            validate_resource_metadata(metadata)?;
        }
        for (key, style) in &self.styles {
            validate_entry(key, &style.name, "style")?;
            validate_style(style)?;
        }
        for (key, layer) in &self.layers {
            validate_entry(key, &layer.name, "layer")?;
            require(&self.resources, &layer.resource, "layer resource")?;
            if let Some(style) = &layer.default_style {
                require(&self.styles, style, "layer style")?;
            }
        }
        for (layer, styles) in &self.layer_styles {
            require(&self.layers, layer, "layer styles layer")?;
            if styles.len() > 64 {
                return Err(CatalogError::InvalidLayerStyles);
            }
            let mut unique = BTreeSet::new();
            for style in styles {
                require(&self.styles, style, "layer style")?;
                if !unique.insert(style) {
                    return Err(CatalogError::InvalidLayerStyles);
                }
            }
        }
        validate_wmts_dimension_catalog(self)?;
        validate_tile_gridsets(self)?;
        for (key, group) in &self.layer_groups {
            validate_entry(key, &group.name, "layer group")?;
            validate_layer_group_metadata(group)?;
            if group.layers.is_empty() {
                return Err(CatalogError::EmptyLayerGroup);
            }
            if !group.styles.is_empty() && group.styles.len() != group.layers.len() {
                return Err(CatalogError::LayerGroupStyleCount);
            }
            for layer in &group.layers {
                require(&self.layers, layer, "group layer")?;
            }
            for style in group.styles.iter().flatten() {
                require(&self.styles, style, "group style")?;
            }
        }
        self.url_checks.validate()?;
        Ok(())
    }
}

fn validate_file_store_options(catalog: &Catalog) -> Result<(), CatalogError> {
    for (name, options) in &catalog.file_store_options {
        require(&catalog.stores, name, "file options store")?;
        let store = &catalog.stores[name];
        if store.kind != StoreKind::Vector || !matches!(store.endpoint, StoreEndpoint::File { .. })
        {
            return Err(CatalogError::InvalidName("file options store"));
        }
        if options.writable
            && !matches!(&store.endpoint, StoreEndpoint::File { root }
            if std::path::Path::new(root).extension().is_some_and(|v| v.eq_ignore_ascii_case("gpkg") || v.eq_ignore_ascii_case("shp")))
        {
            return Err(CatalogError::InvalidName("writable file store"));
        }
        if options.writable
            && (options.charset.is_some() || options.timezone.is_some())
            && !matches!(&store.endpoint,StoreEndpoint::File{root} if std::path::Path::new(root).extension().is_some_and(|v|v.eq_ignore_ascii_case("shp")))
        {
            return Err(CatalogError::InvalidName("writable file decoding options"));
        }
        for value in [&options.charset, &options.timezone].into_iter().flatten() {
            if value.trim().is_empty() || value.len() > 128 || value.chars().any(char::is_control) {
                return Err(CatalogError::InvalidName("file decoding option"));
            }
        }
    }
    Ok(())
}

fn validate_style(style: &Style) -> Result<(), CatalogError> {
    if style.source.trim().is_empty() {
        return Err(CatalogError::EmptyValue("style source"));
    }
    if style.title.as_ref().is_some_and(|title| {
        title.trim().is_empty() || title.len() > 1_024 || title.chars().any(char::is_control)
    }) || style.abstract_text.as_ref().is_some_and(|value| {
        value.len() > 8_192
            || value
                .chars()
                .any(|character| character.is_control() && !character.is_whitespace())
    }) {
        return Err(CatalogError::InvalidName("style title"));
    }
    Ok(())
}

fn validate_layer_group_metadata(group: &LayerGroup) -> Result<(), CatalogError> {
    for value in [&group.title, &group.abstract_text].into_iter().flatten() {
        if value.is_empty() || value.len() > 8192 || value.chars().any(char::is_control) {
            return Err(CatalogError::InvalidLayerGroupMetadata);
        }
    }
    Ok(())
}

fn validate_store_endpoint(store: &Store) -> Result<(), CatalogError> {
    match &store.endpoint {
        StoreEndpoint::Database { connection } => connection
            .validate()
            .map_err(|_| CatalogError::InvalidSecretReference),
        StoreEndpoint::File { root } if root.trim().is_empty() => {
            Err(CatalogError::EmptyValue("file root"))
        }
        StoreEndpoint::Remote {
            endpoint,
            credential,
        } => {
            if endpoint.trim().is_empty() {
                return Err(CatalogError::EmptyValue("remote endpoint"));
            }
            validate_optional_credential(credential.as_ref())
        }
        StoreEndpoint::ExternalWms {
            capabilities,
            credential,
            discovered_layers,
            disabled_layers,
        } => {
            validate_external_capabilities_location(capabilities)?;
            validate_optional_credential(credential.as_ref())?;
            if store.kind != StoreKind::Raster {
                return Err(CatalogError::ExternalStoreKind);
            }
            if discovered_layers.len() > 256
                || discovered_layers
                    .iter()
                    .any(|name| !valid_external_native_name(name))
                || discovered_layers
                    .iter()
                    .collect::<std::collections::BTreeSet<_>>()
                    .len()
                    != discovered_layers.len()
            {
                return Err(CatalogError::InvalidExternalLayerInventory);
            }
            if disabled_layers.len() > 256
                || disabled_layers
                    .iter()
                    .any(|name| !valid_external_native_name(name))
                || disabled_layers
                    .iter()
                    .collect::<std::collections::BTreeSet<_>>()
                    .len()
                    != disabled_layers.len()
            {
                return Err(CatalogError::InvalidExternalLayerInventory);
            }
            Ok(())
        }
        StoreEndpoint::ExternalWfs {
            capabilities,
            credential,
        } => {
            validate_external_capabilities_location(capabilities)?;
            validate_optional_credential(credential.as_ref())?;
            if store.kind == StoreKind::Vector {
                Ok(())
            } else {
                Err(CatalogError::ExternalStoreKind)
            }
        }
        StoreEndpoint::File { .. } => Ok(()),
    }
}

fn validate_resource_metadata(metadata: &ResourceMetadata) -> Result<(), CatalogError> {
    if let Some(virtual_table) = &metadata.virtual_table {
        virtual_table.validate()?;
    }
    for dimension in &metadata.vector_dimensions {
        dimension.validate()?;
    }
    if metadata.vector_dimensions.len() > 2
        || metadata.vector_dimensions.len() == 2
            && metadata.vector_dimensions[0].name == metadata.vector_dimensions[1].name
    {
        return Err(CatalogError::InvalidName("vector dimension"));
    }
    if metadata.title.trim().is_empty()
        || metadata.title.len() > 1_024
        || metadata
            .abstract_text
            .as_ref()
            .is_some_and(|value| value.len() > 8_192)
        || metadata.keywords.len() > 64
        || metadata
            .keywords
            .iter()
            .any(|value| value.trim().is_empty() || value.len() > 256)
        || metadata
            .native_bounds
            .as_ref()
            .is_some_and(|bounds| !valid_catalog_bounds(bounds))
        || metadata
            .geographic_bounds
            .as_ref()
            .is_some_and(|bounds| !valid_catalog_bounds(bounds))
        || metadata
            .coverage_native_format
            .as_ref()
            .is_some_and(|format| {
                format.len() > 256 || format.is_empty() || format.chars().any(char::is_control)
            })
        || metadata.coverage_band_names.len() > 256
        || metadata
            .coverage_band_names
            .iter()
            .any(|name| name.is_empty() || name.len() > 256 || name.chars().any(char::is_control))
        || metadata.metadata_links.len() > 64
        || metadata.metadata_links.iter().any(|link| {
            link.mime_type != "text/html"
                || link.metadata_type != "Other"
                || !valid_metadata_location(&link.location)
        })
        || metadata.declared_attributes.len() > 256
        || metadata.declared_attributes.iter().any(|attribute| {
            !valid_native_identifier(&attribute.name)
                || attribute.min_occurs > 1
                || attribute.max_occurs != 1
                || attribute.min_occurs > attribute.max_occurs
        })
        || metadata
            .declared_attributes
            .iter()
            .map(|attribute| &attribute.name)
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            != metadata.declared_attributes.len()
    {
        return Err(CatalogError::InvalidResourceMetadata);
    }
    Ok(())
}

fn validate_wmts_sample_dimensions(dimensions: &[WmtsSampleDimension]) -> Result<(), CatalogError> {
    if dimensions.is_empty() || dimensions.len() > 64 {
        return Err(CatalogError::InvalidWmtsSampleDimensions);
    }
    let mut identifiers = BTreeSet::new();
    for dimension in dimensions {
        let identifier = dimension.identifier.as_str();
        let mut characters = identifier.chars();
        if identifier.len() > 128
            || !characters
                .next()
                .is_some_and(|value| value.is_ascii_alphabetic() || value == '_')
            || !characters.all(|value| value.is_ascii_alphanumeric() || matches!(value, '_' | '-'))
            || !identifiers.insert(identifier)
            || dimension.values.is_empty()
            || dimension.values.len() > 10_000
        {
            return Err(CatalogError::InvalidWmtsSampleDimensions);
        }
        let values = dimension.values.iter().collect::<BTreeSet<_>>();
        if values.len() != dimension.values.len()
            || dimension.values.iter().any(|value| {
                value.is_empty() || value.len() > 256 || value.chars().any(char::is_control)
            })
            || dimension
                .default
                .as_ref()
                .is_some_and(|value| !values.contains(value))
        {
            return Err(CatalogError::InvalidWmtsSampleDimensions);
        }
    }
    Ok(())
}

fn validate_tile_gridsets(catalog: &Catalog) -> Result<(), CatalogError> {
    for (key, grid) in &catalog.tile_gridsets {
        if key != &grid.name {
            return Err(CatalogError::KeyNameMismatch("tile grid set"));
        }
        let name_ok = !grid.name.is_empty()
            && grid.name.len() <= 64
            && grid
                .name
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || "_.:-".contains(character));
        let shape_ok = name_ok
            && grid.origin_x.is_finite()
            && grid.origin_y.is_finite()
            && grid.resolution.is_finite()
            && grid.resolution > 0.0
            && (1..=1024).contains(&grid.tiles_wide)
            && (1..=1024).contains(&grid.tiles_high)
            && grid.max_level <= 30;
        if !shape_ok {
            return Err(CatalogError::InvalidTileGridSet);
        }
    }
    Ok(())
}

fn validate_wmts_dimension_catalog(catalog: &Catalog) -> Result<(), CatalogError> {
    for (layer, dimensions) in &catalog.wmts_sample_dimensions {
        require(&catalog.layers, layer, "WMTS sample dimension layer")?;
        validate_wmts_sample_dimensions(dimensions)?;
    }
    Ok(())
}

fn valid_metadata_location(location: &str) -> bool {
    if location.is_empty() || location.len() > 2_048 {
        return false;
    }
    let Ok(parsed) = url::Url::parse(location) else {
        return false;
    };
    parsed.scheme() == "https"
        && parsed.host_str().is_some()
        && parsed.username().is_empty()
        && parsed.password().is_none()
        && parsed.fragment().is_none()
}

fn valid_catalog_bounds(bounds: &CatalogBounds) -> bool {
    let values = [
        bounds.min_x.parse::<f64>(),
        bounds.min_y.parse::<f64>(),
        bounds.max_x.parse::<f64>(),
        bounds.max_y.parse::<f64>(),
    ];
    let [Ok(min_x), Ok(min_y), Ok(max_x), Ok(max_y)] = values else {
        return false;
    };
    [min_x, min_y, max_x, max_y]
        .iter()
        .all(|value| value.is_finite())
        && min_x <= max_x
        && min_y <= max_y
        && bounds
            .crs
            .as_deref()
            .is_none_or(|crs| !crs.trim().is_empty() && crs.len() <= 512)
}

fn validate_optional_credential(credential: Option<&SecretReference>) -> Result<(), CatalogError> {
    credential.map_or(Ok(()), |credential| {
        credential
            .validate()
            .map_err(|_| CatalogError::InvalidSecretReference)
    })
}

fn validate_external_capabilities_location(location: &str) -> Result<(), CatalogError> {
    if location.is_empty() || location.len() > MAX_URL_CHECK_LOCATION_BYTES {
        return Err(CatalogError::InvalidExternalEndpoint);
    }
    let parsed = url::Url::parse(location).map_err(|_| CatalogError::InvalidExternalEndpoint)?;
    if parsed.scheme() != "https"
        || parsed.host_str().is_none()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.fragment().is_some()
    {
        return Err(CatalogError::InvalidExternalEndpoint);
    }
    Ok(())
}

fn valid_external_native_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 512
        && value.matches(':').count() <= 1
        && !value.starts_with(':')
        && !value.ends_with(':')
        && value
            .chars()
            .all(|character| name_character(character) || matches!(character, '-' | '.' | ':'))
}

fn validate_entry(key: &str, name: &str, kind: &'static str) -> Result<(), CatalogError> {
    if key != name {
        return Err(CatalogError::KeyNameMismatch(kind));
    }
    if !valid_catalog_name(name) {
        return Err(CatalogError::InvalidName(kind));
    }
    Ok(())
}

/// A letter or digit of any script, or `_`, that an XML element name may hold: layers and columns
/// become elements in WFS. The excluded block holds circled letters, which are alphabetic.
fn name_character(character: char) -> bool {
    character == '_'
        || character.is_ascii_alphanumeric()
        || (character >= '\u{c0}'
            && character.is_alphanumeric()
            && !('\u{2190}'..='\u{2bff}').contains(&character))
}

fn valid_catalog_name(name: &str) -> bool {
    if name.is_empty() || name.len() > 128 {
        return false;
    }
    let mut colons = 0_usize;
    for character in name.chars() {
        if character == ':' {
            colons += 1;
        } else if !(name_character(character) || matches!(character, '-' | '.')) {
            return false;
        }
    }
    colons <= 1 && !name.starts_with(':') && !name.ends_with(':')
}

fn require<T>(
    entries: &BTreeMap<String, T>,
    name: &str,
    relation: &'static str,
) -> Result<(), CatalogError> {
    if entries.contains_key(name) {
        Ok(())
    } else {
        Err(CatalogError::MissingReference(relation))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogImportIssue {
    pub relative_path: String,
    pub code: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportedServiceMetadata {
    #[serde(default)]
    pub service_level: Option<String>,
    #[serde(default)]
    pub feature_bounding: bool,
    pub enabled: Option<bool>,
    pub disabled_versions: Vec<String>,
    pub title: String,
    pub abstract_text: String,
    pub keywords: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportedContactMetadata {
    pub organization: String,
    pub person: String,
    pub position: String,
    pub voice: String,
    pub facsimile: String,
    pub delivery_point: String,
    pub city: String,
    pub administrative_area: String,
    pub postal_code: String,
    pub country: String,
    pub email: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogImport {
    pub catalog: Catalog,
    pub issues: Vec<CatalogImportIssue>,
    pub service_metadata: BTreeMap<String, ImportedServiceMetadata>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WmtsDimensionFixture {
    schema_version: u8,
    layers: BTreeMap<String, Vec<WmtsSampleDimension>>,
}

/// Imports the bounded core of a migrated `GeoServer` data directory.
///
/// The importer reads workspace, namespace, core datastore, feature type, layer,
/// and SLD metadata. Database credentials are never read into the catalog; a
/// `PostGIS` store is represented by the `POSTGIS_URL` secret reference. Unknown
/// stores are reported and skipped rather than guessed.
///
/// # Errors
///
/// Returns a stable error for malformed/unsafe XML, excessive input, invalid
/// names, broken references, or unreadable files.
pub fn import_geoserver_data_dir(
    root: &Path,
    max_xml_bytes: usize,
) -> Result<CatalogImport, CatalogImportError> {
    if max_xml_bytes == 0 {
        return Err(CatalogImportError::InvalidLimit);
    }
    let root = root
        .canonicalize()
        .map_err(|_| CatalogImportError::InvalidRoot)?;
    if !root.is_dir() {
        return Err(CatalogImportError::InvalidRoot);
    }
    let analysis = tastegeo_config::observe_data_dir(&root)?;
    let mut catalog = Catalog::default();
    let mut issues = Vec::new();
    let service_metadata = import_service_metadata(&root, &analysis, max_xml_bytes, &mut issues)?;
    contact::import(&root, &analysis, max_xml_bytes, &mut catalog)?;
    import_url_checks(&root, &analysis, max_xml_bytes, &mut catalog)?;
    import_styles(&root, &analysis, max_xml_bytes, &mut catalog, &mut issues)?;
    let style_ids = import_style_ids(&root, &analysis, max_xml_bytes, &catalog, &mut issues)?;
    import_workspaces(&root, &analysis, max_xml_bytes, &mut catalog, &mut issues)?;
    service_settings::import(&root, &analysis, max_xml_bytes, &mut catalog)?;
    import_stores(&root, &analysis, max_xml_bytes, &mut catalog, &mut issues)?;
    import_coverage_stores(&root, &analysis, max_xml_bytes, &mut catalog, &mut issues)?;
    import_feature_types(
        &root,
        &analysis,
        max_xml_bytes,
        &style_ids,
        &mut catalog,
        &mut issues,
    )?;
    import_coverages(
        &root,
        &analysis,
        max_xml_bytes,
        &style_ids,
        &mut catalog,
        &mut issues,
    )
    .map_err(|source| CatalogImportError::Stage {
        stage: "coverages",
        source: Box::new(source),
    })?;
    import_layer_groups(
        &root,
        &analysis,
        max_xml_bytes,
        &style_ids,
        &mut catalog,
        &mut issues,
    )?;
    import_wmts_sample_dimensions(&root, max_xml_bytes, &mut catalog)?;
    issues.sort_by(|left, right| {
        left.relative_path
            .cmp(&right.relative_path)
            .then(left.code.cmp(&right.code))
    });
    catalog.validate()?;
    Ok(CatalogImport {
        catalog,
        issues,
        service_metadata,
    })
}

fn import_wmts_sample_dimensions(
    root: &Path,
    max_bytes: usize,
    catalog: &mut Catalog,
) -> Result<(), CatalogImportError> {
    let path = root.join("tastegeo-wmts-dimensions.json");
    if !path.exists() {
        return Ok(());
    }
    let bytes = read_bounded(&path, max_bytes)?;
    let fixture: WmtsDimensionFixture =
        serde_json::from_slice(&bytes).map_err(|_| CatalogImportError::MalformedConfiguration)?;
    if fixture.schema_version != 1 || fixture.layers.is_empty() {
        return Err(CatalogImportError::MalformedConfiguration);
    }
    catalog.wmts_sample_dimensions = fixture.layers;
    Ok(())
}

#[derive(Default)]
struct UrlCheckXmlNode {
    name: String,
    text: String,
    children: Vec<Self>,
}

fn import_url_checks(
    root: &Path,
    analysis: &tastegeo_config::DataDirAnalysis,
    max_bytes: usize,
    catalog: &mut Catalog,
) -> Result<(), CatalogImportError> {
    let Some(entry) = analysis
        .entries
        .iter()
        .find(|entry| entry.relative_path == "security/urlchecks.xml")
    else {
        return Ok(());
    };
    let bytes = read_bounded(&root.join(&entry.relative_path), max_bytes)?;
    let document = parse_url_checks_xml(&bytes)?;
    catalog.url_checks = document;
    Ok(())
}

fn parse_url_checks_xml(bytes: &[u8]) -> Result<UrlChecksConfiguration, CatalogImportError> {
    const MAX_NODES: usize = 2 + MAX_URL_CHECKS * 5;
    let mut reader = Reader::from_reader(bytes);
    reader.config_mut().trim_text(false);
    let mut stack = Vec::<UrlCheckXmlNode>::new();
    let mut root = None;
    let mut nodes = 0_usize;
    let mut declaration_seen = false;
    loop {
        match reader
            .read_event()
            .map_err(|_| CatalogImportError::MalformedXml)?
        {
            Event::Start(element) => {
                nodes = nodes
                    .checked_add(1)
                    .ok_or(CatalogImportError::LimitExceeded)?;
                if nodes > MAX_NODES || stack.len() >= 3 || element.attributes().next().is_some() {
                    return Err(CatalogImportError::MalformedXml);
                }
                stack.push(UrlCheckXmlNode {
                    name: local_name(element.name().as_ref())?,
                    ..UrlCheckXmlNode::default()
                });
            }
            Event::Empty(element) => {
                nodes = nodes
                    .checked_add(1)
                    .ok_or(CatalogImportError::LimitExceeded)?;
                if nodes > MAX_NODES || stack.len() >= 3 || element.attributes().next().is_some() {
                    return Err(CatalogImportError::MalformedXml);
                }
                attach_url_check_node(
                    &mut stack,
                    &mut root,
                    UrlCheckXmlNode {
                        name: local_name(element.name().as_ref())?,
                        ..UrlCheckXmlNode::default()
                    },
                )?;
            }
            Event::End(element) => {
                let name = local_name(element.name().as_ref())?;
                let node = stack.pop().ok_or(CatalogImportError::MalformedXml)?;
                if node.name != name {
                    return Err(CatalogImportError::MalformedXml);
                }
                attach_url_check_node(&mut stack, &mut root, node)?;
            }
            Event::Text(text) => {
                let value = text
                    .decode()
                    .map_err(|_| CatalogImportError::MalformedXml)?;
                stack
                    .last_mut()
                    .ok_or(CatalogImportError::MalformedXml)?
                    .text
                    .push_str(&value);
            }
            Event::CData(text) => {
                let value = text
                    .decode()
                    .map_err(|_| CatalogImportError::MalformedXml)?;
                stack
                    .last_mut()
                    .ok_or(CatalogImportError::MalformedXml)?
                    .text
                    .push_str(&value);
            }
            Event::GeneralRef(reference) => {
                let reference = reference
                    .decode()
                    .map_err(|_| CatalogImportError::MalformedXml)?;
                let value = match reference.as_ref() {
                    "amp" => "&",
                    "lt" => "<",
                    "gt" => ">",
                    "apos" => "'",
                    "quot" => "\"",
                    _ => return Err(CatalogImportError::MalformedXml),
                };
                stack
                    .last_mut()
                    .ok_or(CatalogImportError::MalformedXml)?
                    .text
                    .push_str(value);
            }
            Event::Decl(_) if !declaration_seen && stack.is_empty() && root.is_none() => {
                declaration_seen = true;
            }
            Event::Comment(_) => {}
            Event::PI(_) | Event::DocType(_) | Event::Decl(_) => {
                return Err(CatalogImportError::MalformedXml);
            }
            Event::Eof => break,
        }
    }
    if !stack.is_empty() {
        return Err(CatalogImportError::MalformedXml);
    }
    url_checks_from_node(root.ok_or(CatalogImportError::MalformedXml)?)
}

fn attach_url_check_node(
    stack: &mut [UrlCheckXmlNode],
    root: &mut Option<UrlCheckXmlNode>,
    node: UrlCheckXmlNode,
) -> Result<(), CatalogImportError> {
    if let Some(parent) = stack.last_mut() {
        parent.children.push(node);
    } else if root.replace(node).is_some() {
        return Err(CatalogImportError::MalformedXml);
    }
    Ok(())
}

fn url_checks_from_node(
    root: UrlCheckXmlNode,
) -> Result<UrlChecksConfiguration, CatalogImportError> {
    if root.name != "checks" || !root.text.trim().is_empty() {
        return Err(CatalogImportError::MalformedXml);
    }
    let mut enabled = None;
    let mut checks = Vec::new();
    for child in root.children {
        match child.name.as_str() {
            "enabled" => {
                if enabled.is_some() || !child.children.is_empty() {
                    return Err(CatalogImportError::MalformedXml);
                }
                enabled = Some(parse_url_check_bool(&child.text)?);
            }
            "regex" => {
                if checks.len() >= MAX_URL_CHECKS {
                    return Err(CatalogImportError::LimitExceeded);
                }
                if !child.text.trim().is_empty() {
                    return Err(CatalogImportError::MalformedXml);
                }
                checks.push(url_check_from_node(child)?);
            }
            _ => return Err(CatalogImportError::MalformedXml),
        }
    }
    let configuration = UrlChecksConfiguration {
        enabled: enabled.unwrap_or(true),
        checks,
    };
    configuration.validate()?;
    Ok(configuration)
}

fn url_check_from_node(node: UrlCheckXmlNode) -> Result<UrlCheck, CatalogImportError> {
    let mut fields = BTreeMap::new();
    for child in node.children {
        if !matches!(
            child.name.as_str(),
            "name" | "description" | "regex" | "enabled"
        ) || !child.children.is_empty()
            || fields.insert(child.name, child.text).is_some()
        {
            return Err(CatalogImportError::MalformedXml);
        }
    }
    let name = fields
        .remove("name")
        .filter(|value| !value.is_empty())
        .ok_or(CatalogImportError::MalformedXml)?;
    let regex = fields
        .remove("regex")
        .filter(|value| !value.is_empty())
        .ok_or(CatalogImportError::MalformedXml)?;
    let enabled = fields
        .remove("enabled")
        .map(|value| parse_url_check_bool(&value))
        .transpose()?
        .unwrap_or(true);
    Ok(UrlCheck {
        name,
        description: fields.remove("description"),
        enabled,
        regex,
    })
}

fn parse_url_check_bool(value: &str) -> Result<bool, CatalogImportError> {
    match value {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(CatalogImportError::MalformedXml),
    }
}

fn import_service_metadata(
    root: &Path,
    analysis: &tastegeo_config::DataDirAnalysis,
    max_bytes: usize,
    issues: &mut Vec<CatalogImportIssue>,
) -> Result<BTreeMap<String, ImportedServiceMetadata>, CatalogImportError> {
    let mut services = BTreeMap::new();
    for entry in &analysis.entries {
        let service = match entry.relative_path.as_str() {
            "wms.xml" => "WMS",
            "wfs.xml" => "WFS",
            "wcs.xml" => "WCS",
            _ => continue,
        };
        let values = xml_leaf_values(&root.join(&entry.relative_path), max_bytes)?;
        let disabled_versions =
            import_service_disabled_versions(&root.join(&entry.relative_path), max_bytes)?;
        let enabled = values
            .get("enabled")
            .map(|v| match v.as_str() {
                "true" => Ok(true),
                "false" => Ok(false),
                _ => Err(CatalogImportError::MalformedXml),
            })
            .transpose()?;
        let title = if let Some(title) = bounded_service_text(values.get("title"), 1024) {
            title
        } else {
            issues.push(issue(entry, "service-title-missing-or-invalid"));
            if disabled_versions.is_empty() && enabled != Some(false) && service != "WFS" {
                continue;
            }
            service.to_owned()
        };
        let abstract_text = import_service_abstract(&values)?;
        let keywords = import_service_keywords(&root.join(&entry.relative_path), max_bytes)?;
        services.insert(
            service.to_owned(),
            ImportedServiceMetadata {
                feature_bounding: service == "WFS"
                    && values.get("featureBounding").map(String::as_str) == Some("true"),
                service_level: if service == "WFS" {
                    match values.get("serviceLevel").map(String::as_str) {
                        None => None,
                        Some(level @ ("BASIC" | "TRANSACTIONAL" | "COMPLETE")) => {
                            Some(level.to_owned())
                        }
                        Some(_) => return Err(CatalogImportError::MalformedXml),
                    }
                } else {
                    None
                },
                enabled,
                disabled_versions,
                title,
                abstract_text,
                keywords,
            },
        );
    }
    Ok(services)
}

fn import_service_abstract(
    values: &BTreeMap<String, String>,
) -> Result<String, CatalogImportError> {
    let canonical = values
        .get("abstract")
        .and_then(|value| bounded_service_text(Some(value), 16 * 1024));
    let geoserver_legacy = values
        .get("abstrct")
        .and_then(|value| bounded_service_text(Some(value), 16 * 1024));

    match (canonical, geoserver_legacy) {
        (Some(canonical), Some(legacy)) if canonical != legacy => {
            Err(CatalogImportError::MalformedXml)
        }
        (Some(canonical), _) => Ok(canonical),
        (_, Some(legacy)) => Ok(legacy),
        (None, None) => Ok(String::new()),
    }
}

fn import_service_disabled_versions(
    path: &Path,
    max_bytes: usize,
) -> Result<Vec<String>, CatalogImportError> {
    let bytes = read_safe_xml(path, max_bytes)?;
    let mut reader = Reader::from_reader(bytes.as_slice());
    reader.config_mut().trim_text(false);
    let mut stack = Vec::<String>::new();
    let mut entries = 0;
    let mut containers = 0;
    let mut capture = None::<(usize, String)>;
    let mut keywords = Vec::new();
    loop {
        match reader
            .read_event()
            .map_err(|_| CatalogImportError::MalformedXml)?
        {
            Event::Start(element) => {
                if stack.len() >= 32 {
                    return Err(CatalogImportError::LimitExceeded);
                }
                stack.push(local_name(element.name().as_ref())?);
                if stack.len() == 2 && stack[1] == "disabledVersions" {
                    containers += 1;
                    if containers > 1 {
                        return Err(CatalogImportError::MalformedXml);
                    }
                }
                if stack.get(1).is_some_and(|n| n == "disabledVersions") && stack.len() > 2 {
                    match stack.len() {
                        3 if stack[2] == "org.geotools.util.Version" => entries += 1,
                        4 if stack[3] == "version" => {}
                        _ => return Err(CatalogImportError::MalformedXml),
                    }
                }
                if capture.is_none()
                    && matches!(stack.as_slice(), [_, parent, entry, child] if parent == "disabledVersions" && entry == "org.geotools.util.Version" && child == "version")
                {
                    capture = Some((stack.len(), String::new()));
                }
            }
            Event::Text(text) => {
                let fragment = text
                    .decode()
                    .map_err(|_| CatalogImportError::MalformedXml)?;
                append_disabled_version_fragment(&mut capture, &stack, &fragment)?;
            }
            Event::CData(text) => {
                let fragment = text
                    .decode()
                    .map_err(|_| CatalogImportError::MalformedXml)?;
                append_disabled_version_fragment(&mut capture, &stack, &fragment)?;
            }
            Event::GeneralRef(reference) => {
                let reference = reference
                    .decode()
                    .map_err(|_| CatalogImportError::MalformedXml)?;
                if capture.is_none() && stack.get(1).is_some_and(|n| n == "disabledVersions") {
                    return Err(CatalogImportError::MalformedXml);
                }
                let character = decode_xml_reference(reference.as_ref())
                    .ok_or(CatalogImportError::MalformedXml)?;
                if let Some((_, value)) = capture.as_mut() {
                    append_resource_metadata_fragment(value, &character.to_string())?;
                }
            }
            Event::End(_) => {
                if capture
                    .as_ref()
                    .is_some_and(|(depth, _)| *depth == stack.len())
                {
                    let (_, value) = capture.take().expect("capture is present");
                    push_disabled_version(&mut keywords, &value)?;
                }
                stack.pop().ok_or(CatalogImportError::MalformedXml)?;
            }
            Event::Empty(element) => {
                if stack.get(1).is_some_and(|n| n == "disabledVersions") {
                    return Err(CatalogImportError::MalformedXml);
                }
                if stack.len() == 1 && local_name(element.name().as_ref())? == "disabledVersions" {
                    containers += 1;
                    if containers > 1 {
                        return Err(CatalogImportError::MalformedXml);
                    }
                }
            }
            Event::Decl(_) | Event::Comment(_) => {}
            Event::Eof => break,
            Event::PI(_) | Event::DocType(_) => return Err(CatalogImportError::MalformedXml),
        }
    }
    if !stack.is_empty() || capture.is_some() || entries != keywords.len() {
        return Err(CatalogImportError::MalformedXml);
    }
    Ok(keywords)
}

fn push_disabled_version(
    versions: &mut Vec<String>,
    value: &str,
) -> Result<(), CatalogImportError> {
    let value = value.trim();
    if value.len() > 64 || versions.len() >= 16 {
        return Err(CatalogImportError::LimitExceeded);
    }
    if !value.is_empty() {
        versions.push(value.to_owned());
    }
    Ok(())
}

fn append_disabled_version_fragment(
    capture: &mut Option<(usize, String)>,
    stack: &[String],
    fragment: &str,
) -> Result<(), CatalogImportError> {
    if capture.is_none()
        && stack.get(1).is_some_and(|n| n == "disabledVersions")
        && !fragment.trim().is_empty()
    {
        return Err(CatalogImportError::MalformedXml);
    }
    if let Some((_, value)) = capture.as_mut() {
        append_resource_metadata_fragment(value, fragment)?;
    }
    Ok(())
}

fn import_service_keywords(
    path: &Path,
    max_bytes: usize,
) -> Result<Vec<String>, CatalogImportError> {
    let bytes = read_safe_xml(path, max_bytes)?;
    let mut reader = Reader::from_reader(bytes.as_slice());
    reader.config_mut().trim_text(false);
    let mut stack = Vec::<String>::new();
    let mut capture = None::<(usize, String)>;
    let mut keywords = Vec::new();
    loop {
        match reader
            .read_event()
            .map_err(|_| CatalogImportError::MalformedXml)?
        {
            Event::Start(element) => {
                if stack.len() >= 32 {
                    return Err(CatalogImportError::LimitExceeded);
                }
                stack.push(local_name(element.name().as_ref())?);
                if capture.is_none()
                    && matches!(stack.as_slice(), [.., parent, child] if parent == "keywords" && child == "string")
                {
                    capture = Some((stack.len(), String::new()));
                }
            }
            Event::Text(text) => {
                if let Some((_, value)) = capture.as_mut() {
                    let fragment = text
                        .decode()
                        .map_err(|_| CatalogImportError::MalformedXml)?;
                    append_resource_metadata_fragment(value, &fragment)?;
                }
            }
            Event::CData(text) => {
                if let Some((_, value)) = capture.as_mut() {
                    let fragment = text
                        .decode()
                        .map_err(|_| CatalogImportError::MalformedXml)?;
                    append_resource_metadata_fragment(value, &fragment)?;
                }
            }
            Event::GeneralRef(reference) => {
                let reference = reference
                    .decode()
                    .map_err(|_| CatalogImportError::MalformedXml)?;
                let character = decode_xml_reference(reference.as_ref())
                    .ok_or(CatalogImportError::MalformedXml)?;
                if let Some((_, value)) = capture.as_mut() {
                    append_resource_metadata_fragment(value, &character.to_string())?;
                }
            }
            Event::End(_) => {
                if capture
                    .as_ref()
                    .is_some_and(|(depth, _)| *depth == stack.len())
                {
                    let (_, value) = capture.take().expect("capture is present");
                    let value = value.trim();
                    if !value.is_empty() {
                        if keywords.len() >= 64 {
                            return Err(CatalogImportError::LimitExceeded);
                        }
                        keywords.push(value.to_owned());
                    }
                }
                stack.pop().ok_or(CatalogImportError::MalformedXml)?;
            }
            Event::Decl(_) | Event::Comment(_) | Event::Empty(_) => {}
            Event::Eof => break,
            Event::PI(_) | Event::DocType(_) => return Err(CatalogImportError::MalformedXml),
        }
    }
    if !stack.is_empty() || capture.is_some() {
        return Err(CatalogImportError::MalformedXml);
    }
    Ok(keywords)
}

fn xml_contact_values(
    path: &Path,
    max_bytes: usize,
) -> Result<BTreeMap<String, String>, CatalogImportError> {
    let bytes = read_bounded(path, max_bytes)?;
    let lowercase = bytes.iter().map(u8::to_ascii_lowercase).collect::<Vec<_>>();
    if lowercase.windows(9).any(|window| window == b"<!doctype")
        || lowercase.windows(8).any(|window| window == b"<!entity")
    {
        return Err(CatalogImportError::MalformedXml);
    }
    let mut reader = Reader::from_reader(bytes.as_slice());
    reader.config_mut().trim_text(true);
    let mut stack = Vec::<String>::new();
    let mut values = BTreeMap::new();
    let mut nodes = 0_usize;
    loop {
        match reader
            .read_event()
            .map_err(|_| CatalogImportError::MalformedXml)?
        {
            Event::Start(element) => {
                nodes = nodes
                    .checked_add(1)
                    .ok_or(CatalogImportError::LimitExceeded)?;
                if stack.len() >= 32 || nodes > 65_536 {
                    return Err(CatalogImportError::LimitExceeded);
                }
                stack.push(local_name(element.name().as_ref())?);
            }
            Event::Text(text) => {
                if let Some(name) = captured_contact_name(&stack) {
                    let value = text
                        .decode()
                        .map_err(|_| CatalogImportError::MalformedXml)?;
                    append_leaf_value(&mut values, name, value.as_ref())?;
                }
            }
            Event::CData(text) => {
                if let Some(name) = captured_contact_name(&stack) {
                    let value = text
                        .decode()
                        .map_err(|_| CatalogImportError::MalformedXml)?;
                    append_leaf_value(&mut values, name, value.as_ref())?;
                }
            }
            Event::GeneralRef(reference) => {
                if let Some(name) = captured_contact_name(&stack) {
                    let reference = reference
                        .decode()
                        .map_err(|_| CatalogImportError::MalformedXml)?;
                    let value = match reference.as_ref() {
                        "amp" => "&",
                        "lt" => "<",
                        "gt" => ">",
                        "apos" => "'",
                        "quot" => "\"",
                        _ => return Err(CatalogImportError::MalformedXml),
                    };
                    append_leaf_value(&mut values, name, value)?;
                }
            }
            Event::End(_) => {
                stack.pop().ok_or(CatalogImportError::MalformedXml)?;
            }
            Event::Decl(_) | Event::Comment(_) | Event::Empty(_) => {}
            Event::Eof => break,
            Event::PI(_) | Event::DocType(_) => {
                return Err(CatalogImportError::MalformedXml);
            }
        }
    }
    if !stack.is_empty() {
        return Err(CatalogImportError::MalformedXml);
    }
    Ok(values)
}

fn captured_contact_name(stack: &[String]) -> Option<&str> {
    const FIELDS: &[&str] = &[
        "contactOrganization",
        "contactPerson",
        "contactPosition",
        "contactVoice",
        "contactFacsimile",
        "addressDeliveryPoint",
        "addressCity",
        "addressState",
        "addressPostalCode",
        "addressCountry",
        "contactEmail",
    ];
    let [.., parent, name] = stack else {
        return None;
    };
    (parent == "contact" && FIELDS.contains(&name.as_str())).then_some(name)
}

fn bounded_optional_service_text(value: &str, max_bytes: usize) -> Option<String> {
    let value = value.trim();
    (value.len() <= max_bytes && !value.chars().any(char::is_control)).then(|| value.to_owned())
}

fn bounded_service_text(value: Option<&String>, max_bytes: usize) -> Option<String> {
    value
        .map(|value| value.trim())
        .filter(|value| {
            !value.is_empty() && value.len() <= max_bytes && !value.chars().any(char::is_control)
        })
        .map(str::to_owned)
}

#[allow(clippy::too_many_lines)]
fn import_styles(
    root: &Path,
    analysis: &tastegeo_config::DataDirAnalysis,
    max_bytes: usize,
    catalog: &mut Catalog,
    issues: &mut Vec<CatalogImportIssue>,
) -> Result<(), CatalogImportError> {
    let mut declared_names = BTreeMap::<String, String>::new();
    // GeoServer CSS and YSLD styles, converted to SLD after the SLD files are read.
    let mut converted = Vec::<(
        &tastegeo_config::DataDirEntry,
        String,
        String,
        std::path::PathBuf,
    )>::new();
    for entry in &analysis.entries {
        let path = Path::new(&entry.relative_path);
        if !path
            .extension()
            .and_then(std::ffi::OsStr::to_str)
            .is_some_and(|extension| extension.eq_ignore_ascii_case("xml"))
        {
            continue;
        }
        let parts = path_components(path)?;
        let workspace = if parts.len() == 2 && parts[0] == "styles" {
            None
        } else if parts.len() == 4 && parts[0] == "workspaces" && parts[2] == "styles" {
            Some(parts[1].as_str())
        } else {
            continue;
        };
        let values = xml_leaf_values(&root.join(path), max_bytes)?;
        let (Some(local_name), Some(filename)) = (values.get("name"), values.get("filename"))
        else {
            continue;
        };
        let filename_path = Path::new(filename);
        let extension = filename_path
            .extension()
            .and_then(std::ffi::OsStr::to_str)
            .map(str::to_ascii_lowercase)
            .unwrap_or_default();
        let convertible = matches!(extension.as_str(), "css" | "ysld" | "yaml" | "yml" | "json");
        if filename_path.file_name().and_then(std::ffi::OsStr::to_str) != Some(filename)
            || (extension != "sld" && !convertible)
            || !valid_catalog_name(local_name)
            || local_name.contains(':')
        {
            issues.push(issue(entry, "invalid-style-metadata"));
            continue;
        }
        let name = workspace.map_or_else(
            || local_name.clone(),
            |workspace| format!("{workspace}:{local_name}"),
        );
        let source_path = path
            .parent()
            .ok_or(CatalogImportError::InvalidName)?
            .join(filename);
        if convertible {
            converted.push((entry, name, extension, source_path));
            continue;
        }
        let source_key = source_path.to_string_lossy().replace('\\', "/");
        if declared_names.insert(source_key, name).is_some() {
            issues.push(issue(entry, "duplicate-style-source"));
        }
    }
    for entry in &analysis.entries {
        let path = Path::new(&entry.relative_path);
        let is_sld = path
            .extension()
            .and_then(std::ffi::OsStr::to_str)
            .is_some_and(|extension| extension.eq_ignore_ascii_case("sld"));
        if !is_sld {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(std::ffi::OsStr::to_str) else {
            return Err(CatalogImportError::InvalidName);
        };
        let parts = path_components(path)?;
        let fallback_name = if parts.first().is_some_and(|part| part == "workspaces")
            && parts.len() >= 4
            && parts.get(2).is_some_and(|part| part == "styles")
        {
            format!("{}:{stem}", parts[1])
        } else if parts.first().is_some_and(|part| part == "styles") {
            stem.to_owned()
        } else {
            issues.push(issue(entry, "sld-outside-supported-style-directory"));
            continue;
        };
        let name = declared_names
            .get(&entry.relative_path.replace('\\', "/"))
            .cloned()
            .unwrap_or(fallback_name);
        if !valid_catalog_name(&name) {
            issues.push(issue(entry, "invalid-style-name"));
            continue;
        }
        let bytes = read_bounded(&root.join(path), max_bytes)?;
        let source = String::from_utf8(bytes).map_err(|_| CatalogImportError::MalformedXml)?;
        let title = parse_sld_metadata(source.as_bytes(), "Title", 1_024, false)?;
        let abstract_text = parse_sld_metadata(source.as_bytes(), "Abstract", 8_192, true)?;
        catalog.styles.insert(
            name.clone(),
            Style {
                name,
                title,
                abstract_text,
                source,
            },
        );
    }
    for (entry, name, extension, source_path) in converted {
        // Older GeoServer CSS styles keep the generated SLD next to the CSS; that SLD wins.
        if catalog.styles.contains_key(&name) {
            continue;
        }
        let Ok(bytes) = read_bounded(&root.join(&source_path), max_bytes) else {
            issues.push(issue(entry, "missing-style-source"));
            continue;
        };
        let Ok(text) = String::from_utf8(bytes) else {
            issues.push(issue(entry, "style-conversion-failed"));
            continue;
        };
        let local_name = name.rsplit(':').next().unwrap_or(&name);
        let result = match extension.as_str() {
            "css" => tastegeo_style::css_to_sld(local_name, &text),
            // `GeoServer` keeps MBStyle styles as `.json`.
            "json" => tastegeo_style::mbstyle_to_sld(local_name, &text),
            _ => tastegeo_style::ysld_to_sld(local_name, &text),
        };
        let Ok(result) = result else {
            issues.push(issue(entry, "style-conversion-failed"));
            continue;
        };
        if !result.warnings.is_empty() {
            issues.push(issue(entry, "style-converted-with-warnings"));
        }
        let title = parse_sld_metadata(result.sld.as_bytes(), "Title", 1_024, false)?;
        let abstract_text = parse_sld_metadata(result.sld.as_bytes(), "Abstract", 8_192, true)?;
        catalog.styles.insert(
            name.clone(),
            Style {
                name,
                title,
                abstract_text,
                source: result.sld,
            },
        );
    }
    Ok(())
}

fn parse_sld_metadata(
    bytes: &[u8],
    leaf_name: &str,
    max_bytes: usize,
    preserve_empty: bool,
) -> Result<Option<String>, CatalogImportError> {
    let lowercase = bytes.iter().map(u8::to_ascii_lowercase).collect::<Vec<_>>();
    if lowercase.windows(9).any(|window| window == b"<!doctype")
        || lowercase.windows(8).any(|window| window == b"<!entity")
    {
        return Err(CatalogImportError::MalformedXml);
    }
    let mut reader = Reader::from_reader(bytes);
    reader.config_mut().trim_text(false);
    let mut stack = Vec::<String>::new();
    let mut capture = None::<(usize, String)>;
    let mut value = None;
    let mut found = false;
    loop {
        match reader
            .read_event()
            .map_err(|_| CatalogImportError::MalformedXml)?
        {
            Event::Start(element) => {
                if stack.len() >= 64 {
                    return Err(CatalogImportError::LimitExceeded);
                }
                stack.push(local_name(element.name().as_ref())?);
                if capture.is_none()
                    && matches!(stack.as_slice(), [.., parent, leaf] if parent == "UserStyle" && leaf == leaf_name)
                {
                    capture = Some((stack.len(), String::new()));
                }
            }
            Event::Text(text) => {
                if let Some((_, value)) = capture.as_mut() {
                    let fragment = text
                        .decode()
                        .map_err(|_| CatalogImportError::MalformedXml)?;
                    append_resource_metadata_fragment(value, &fragment)?;
                }
            }
            Event::CData(text) => {
                if let Some((_, value)) = capture.as_mut() {
                    let fragment = text
                        .decode()
                        .map_err(|_| CatalogImportError::MalformedXml)?;
                    append_resource_metadata_fragment(value, &fragment)?;
                }
            }
            Event::GeneralRef(reference) => {
                let reference = reference
                    .decode()
                    .map_err(|_| CatalogImportError::MalformedXml)?;
                let character = decode_xml_reference(reference.as_ref())
                    .ok_or(CatalogImportError::MalformedXml)?;
                if let Some((_, value)) = capture.as_mut() {
                    append_resource_metadata_fragment(value, &character.to_string())?;
                }
            }
            Event::End(_) => {
                if capture
                    .as_ref()
                    .is_some_and(|(depth, _)| *depth == stack.len())
                {
                    let (_, captured) = capture.take().expect("capture is present");
                    if captured
                        .chars()
                        .any(|character| character.is_control() && !character.is_whitespace())
                    {
                        return Err(CatalogImportError::MalformedXml);
                    }
                    let captured = captured.trim().to_owned();
                    if found || captured.len() > max_bytes {
                        return Err(CatalogImportError::MalformedXml);
                    }
                    found = true;
                    if preserve_empty || !captured.is_empty() {
                        value = Some(captured);
                    }
                }
                stack.pop().ok_or(CatalogImportError::MalformedXml)?;
            }
            Event::Decl(_) | Event::Comment(_) | Event::Empty(_) => {}
            Event::Eof => break,
            Event::PI(_) | Event::DocType(_) => return Err(CatalogImportError::MalformedXml),
        }
    }
    if !stack.is_empty() || capture.is_some() {
        return Err(CatalogImportError::MalformedXml);
    }
    Ok(value)
}

fn import_style_ids(
    root: &Path,
    analysis: &tastegeo_config::DataDirAnalysis,
    max_bytes: usize,
    catalog: &Catalog,
    issues: &mut Vec<CatalogImportIssue>,
) -> Result<BTreeMap<String, String>, CatalogImportError> {
    let mut ids = BTreeMap::new();
    for entry in &analysis.entries {
        let path = Path::new(&entry.relative_path);
        if !path
            .extension()
            .and_then(std::ffi::OsStr::to_str)
            .is_some_and(|extension| extension.eq_ignore_ascii_case("xml"))
        {
            continue;
        }
        let parts = path_components(path)?;
        let workspace = if parts.len() == 2 && parts[0] == "styles" {
            None
        } else if parts.len() == 4 && parts[0] == "workspaces" && parts[2] == "styles" {
            Some(parts[1].as_str())
        } else {
            continue;
        };
        let values = xml_leaf_values(&root.join(path), max_bytes)?;
        let (Some(id), Some(local_name)) = (values.get("id"), values.get("name")) else {
            issues.push(issue(entry, "style-metadata-id-or-name-missing"));
            continue;
        };
        if id.is_empty()
            || id.len() > 256
            || id.chars().any(char::is_control)
            || !valid_catalog_name(local_name)
            || local_name.contains(':')
        {
            issues.push(issue(entry, "invalid-style-metadata"));
            continue;
        }
        let name = workspace.map_or_else(
            || local_name.clone(),
            |workspace| format!("{workspace}:{local_name}"),
        );
        if !catalog.styles.contains_key(&name) {
            issues.push(issue(entry, "style-metadata-source-unavailable"));
            continue;
        }
        if ids
            .insert(id.clone(), name.clone())
            .is_some_and(|old| old != name)
        {
            return Err(CatalogImportError::MalformedXml);
        }
    }
    Ok(ids)
}

fn import_workspaces(
    root: &Path,
    analysis: &tastegeo_config::DataDirAnalysis,
    max_bytes: usize,
    catalog: &mut Catalog,
    issues: &mut Vec<CatalogImportIssue>,
) -> Result<(), CatalogImportError> {
    for entry in &analysis.entries {
        let parts = path_components(Path::new(&entry.relative_path))?;
        if parts.len() != 3 || parts[0] != "workspaces" {
            continue;
        }
        let workspace = parts[1].clone();
        if parts[2] == "workspace.xml" {
            let values = xml_leaf_values(&root.join(&entry.relative_path), max_bytes)?;
            let name = values.get("name").cloned().unwrap_or(workspace.clone());
            if name != workspace || !valid_catalog_name(&name) || name.contains(':') {
                issues.push(issue(entry, "invalid-workspace-name"));
                continue;
            }
            catalog.workspaces.insert(name.clone(), Workspace { name });
        } else if parts[2] == "namespace.xml" {
            let values = xml_leaf_values(&root.join(&entry.relative_path), max_bytes)?;
            let Some(prefix) = values.get("prefix").cloned() else {
                issues.push(issue(entry, "namespace-prefix-missing"));
                continue;
            };
            let Some(uri) = values.get("uri").cloned() else {
                issues.push(issue(entry, "namespace-uri-missing"));
                continue;
            };
            if prefix != workspace || uri.trim().is_empty() {
                issues.push(issue(entry, "unsupported-namespace-mapping"));
                continue;
            }
            catalog.namespaces.insert(
                prefix.clone(),
                Namespace {
                    prefix,
                    uri,
                    workspace,
                },
            );
        }
    }
    if let Some(entry) = analysis
        .entries
        .iter()
        .find(|entry| Path::new(&entry.relative_path) == Path::new("workspaces/default.xml"))
    {
        let values = xml_leaf_values(&root.join(&entry.relative_path), max_bytes)?;
        if let Some(name) = values
            .get("name")
            .filter(|name| catalog.workspaces.contains_key(*name))
        {
            catalog.default_workspace = Some(name.clone());
        } else {
            issues.push(issue(entry, "default-workspace-unavailable"));
        }
    }
    Ok(())
}

// Without explicit secret references, several different source connections must not
// collapse onto POSTGIS_URL. Endpoint hints are compared only in memory, never persisted.
fn ambiguous_default_postgis_connections(
    root: &Path,
    analysis: &tastegeo_config::DataDirAnalysis,
    max_bytes: usize,
) -> Result<bool, CatalogImportError> {
    let mut identities = BTreeSet::new();
    for entry in &analysis.entries {
        let parts = path_components(Path::new(&entry.relative_path))?;
        if parts.len() != 4 || parts[0] != "workspaces" || parts[3] != "datastore.xml" {
            continue;
        }
        let path = root.join(&entry.relative_path);
        let values = xml_leaf_values(&path, max_bytes)?;
        let kind = match values.get("type") {
            Some(kind) => kind.clone(),
            None => xml_allowlisted_entry(&path, max_bytes, "dbtype")?.unwrap_or_default(),
        };
        if !kind.to_ascii_lowercase().contains("postgis")
            || xml_allowlisted_entry(&path, max_bytes, "secretReference")?.is_some()
        {
            continue;
        }
        let identity = ["host", "port", "database", "user"]
            .into_iter()
            .map(|key| xml_allowlisted_entry(&path, max_bytes, key))
            .collect::<Result<Vec<_>, _>>()?;
        identities.insert(identity);
    }
    Ok(identities.len() > 1)
}

fn untyped_store_kind(
    root: &Path,
    document: &Path,
    max_bytes: usize,
) -> Result<String, CatalogImportError> {
    if let Some(kind) = xml_allowlisted_entry(document, max_bytes, "dbtype")? {
        return Ok(kind);
    }
    // Old GeoServer directories name no type for a shapefile store, only its file or folder.
    let source = xml_allowlisted_entry(document, max_bytes, "url")?;
    Ok(vector_file_endpoint(root, source.as_deref())
        .map(|_| "shapefile".to_owned())
        .unwrap_or_default())
}

fn import_stores(
    root: &Path,
    analysis: &tastegeo_config::DataDirAnalysis,
    max_bytes: usize,
    catalog: &mut Catalog,
    issues: &mut Vec<CatalogImportIssue>,
) -> Result<(), CatalogImportError> {
    let ambiguous_default = ambiguous_default_postgis_connections(root, analysis, max_bytes)?;
    for entry in &analysis.entries {
        let parts = path_components(Path::new(&entry.relative_path))?;
        if parts.len() != 4 || parts[0] != "workspaces" || parts[3] != "datastore.xml" {
            continue;
        }
        let workspace = &parts[1];
        if !catalog.workspaces.contains_key(workspace) {
            issues.push(issue(entry, "store-workspace-not-imported"));
            continue;
        }
        let values = xml_leaf_values(&root.join(&entry.relative_path), max_bytes)?;
        let local_name = values
            .get("name")
            .cloned()
            .unwrap_or_else(|| parts[2].clone());
        let Ok(qualified) = qualify_name(workspace, &local_name) else {
            issues.push(issue(entry, "invalid-store-name"));
            continue;
        };
        let document = root.join(&entry.relative_path);
        let kind = match values.get("type") {
            Some(kind) => kind.clone(),
            None => untyped_store_kind(root, &document, max_bytes)?,
        }
        .to_ascii_lowercase();
        let endpoint = if kind.contains("postgis") {
            let reference = xml_allowlisted_entry(&document, max_bytes, "secretReference")?;
            if reference.is_none() && ambiguous_default {
                issues.push(issue(entry, "postgis-connection-mapping-required"));
                continue;
            }
            let Ok(connection) =
                SecretReference::environment(reference.as_deref().unwrap_or("POSTGIS_URL"))
            else {
                issues.push(issue(entry, "invalid-store-secret-reference"));
                continue;
            };
            StoreEndpoint::Database { connection }
        } else if kind.contains("shape") || kind.contains("geopackage") {
            let mut source = xml_allowlisted_entry(&document, max_bytes, "url")?;
            if source.is_none() && kind.contains("geopackage") {
                source = xml_allowlisted_entry(&document, max_bytes, "database")?;
            }
            vector_file_endpoint(root, source.as_deref()).unwrap_or_else(|| {
                issues.push(issue(entry, "unsafe-or-unavailable-datastore-url"));
                StoreEndpoint::File {
                    root: root
                        .join("workspaces")
                        .join(workspace)
                        .join(&parts[2])
                        .to_string_lossy()
                        .into_owned(),
                }
            })
        } else {
            issues.push(issue(entry, "unsupported-datastore-type"));
            continue;
        };
        let native_schema = if matches!(endpoint, StoreEndpoint::Database { .. }) {
            let value =
                xml_allowlisted_entry(&root.join(&entry.relative_path), max_bytes, "schema")?;
            if value
                .as_deref()
                .is_some_and(|value| !valid_native_identifier(value))
            {
                issues.push(issue(entry, "invalid-native-store-schema"));
                continue;
            }
            Some(value.unwrap_or_else(|| "public".to_owned()))
        } else {
            None
        };
        let Ok(expose_primary_keys) =
            primary_key_exposure(&root.join(&entry.relative_path), max_bytes, &endpoint)?
        else {
            issues.push(issue(entry, "invalid-primary-key-exposure"));
            continue;
        };
        if kind.contains("shape") {
            import_file_store_options(&document, max_bytes, &qualified, catalog)?;
        }
        catalog.stores.insert(
            qualified.clone(),
            Store {
                name: qualified,
                workspace: workspace.clone(),
                endpoint,
                kind: StoreKind::Vector,
                native_schema,
                expose_primary_keys,
            },
        );
    }
    Ok(())
}

fn import_file_store_options(
    document: &Path,
    max_bytes: usize,
    qualified: &str,
    catalog: &mut Catalog,
) -> Result<(), CatalogImportError> {
    let charset = xml_allowlisted_entry(document, max_bytes, "charset")?;
    let timezone = xml_allowlisted_entry(document, max_bytes, "timezone")?;
    if charset.is_some() || timezone.is_some() {
        catalog.file_store_options.insert(
            qualified.to_owned(),
            FileStoreOptions {
                charset,
                timezone,
                writable: false,
            },
        );
    }
    Ok(())
}

fn primary_key_exposure(
    path: &Path,
    max_bytes: usize,
    endpoint: &StoreEndpoint,
) -> Result<Result<Option<bool>, ()>, CatalogImportError> {
    Ok(
        match xml_allowlisted_entry(path, max_bytes, "Expose primary keys")? {
            Some(value) if value.trim().eq_ignore_ascii_case("true") => Ok(Some(true)),
            Some(value) if value.trim().eq_ignore_ascii_case("false") => Ok(Some(false)),
            Some(_) => Err(()),
            None => Ok(matches!(endpoint, StoreEndpoint::Database { .. }).then_some(false)),
        },
    )
}

fn vector_file_endpoint(root: &Path, source: Option<&str>) -> Option<StoreEndpoint> {
    let root = root.canonicalize().ok()?;
    let source = source?.trim();
    let relative = source
        .strip_prefix("file:")?
        .trim_start_matches(['/', '\\']);
    let candidate = root.join(relative).canonicalize().ok()?;
    if !candidate.starts_with(root) {
        return None;
    }
    let supported_file = candidate.is_file()
        && candidate.extension().is_some_and(|extension| {
            extension.eq_ignore_ascii_case("shp") || extension.eq_ignore_ascii_case("gpkg")
        });
    if !candidate.is_dir() && !supported_file {
        return None;
    }
    Some(StoreEndpoint::File {
        root: candidate.to_string_lossy().into_owned(),
    })
}

fn import_feature_types(
    root: &Path,
    analysis: &tastegeo_config::DataDirAnalysis,
    max_bytes: usize,
    style_ids: &BTreeMap<String, String>,
    catalog: &mut Catalog,
    issues: &mut Vec<CatalogImportIssue>,
) -> Result<(), CatalogImportError> {
    for entry in &analysis.entries {
        let parts = path_components(Path::new(&entry.relative_path))?;
        if parts.len() != 5 || parts[0] != "workspaces" || parts[4] != "featuretype.xml" {
            continue;
        }
        let workspace = &parts[1];
        let Ok(store) = qualify_name(workspace, &parts[2]) else {
            issues.push(issue(entry, "invalid-feature-type-store-name"));
            continue;
        };
        if !catalog.stores.contains_key(&store) {
            issues.push(issue(entry, "feature-type-store-not-imported"));
            continue;
        }
        let values = xml_leaf_values(&root.join(&entry.relative_path), max_bytes)?;
        let local_name = values
            .get("name")
            .cloned()
            .unwrap_or_else(|| parts[3].clone());
        let Ok(name) = qualify_name(workspace, &local_name) else {
            issues.push(issue(entry, "invalid-feature-type-name"));
            continue;
        };
        let native_crs = values
            .get("srs")
            .or_else(|| values.get("nativeCRS"))
            .cloned();
        let virtual_table = parse_virtual_table(&root.join(&entry.relative_path), max_bytes)?;
        let native_name = virtual_table
            .as_ref()
            .map(|table| table.name.clone())
            .or_else(|| values.get("nativeName").cloned())
            .unwrap_or_else(|| local_name.clone());
        if !valid_native_identifier(&native_name) {
            issues.push(issue(entry, "invalid-native-feature-type-name"));
            continue;
        }
        let mut metadata =
            parse_resource_metadata(&root.join(&entry.relative_path), max_bytes, &local_name)?;
        if let Some(table) = virtual_table {
            if table.validate().is_err() {
                issues.push(issue(entry, "invalid-virtual-table"));
                continue;
            }
            metadata.virtual_table = Some(table);
        }
        let dimensions = parse_vector_dimensions(&root.join(&entry.relative_path), max_bytes)?;
        if dimensions
            .iter()
            .any(|dimension| dimension.validate().is_err())
        {
            issues.push(issue(entry, "invalid-vector-dimension"));
            continue;
        }
        metadata.vector_dimensions = dimensions;
        catalog.resources.insert(
            name.clone(),
            Resource {
                name: name.clone(),
                store,
                native_crs,
                kind: ResourceKind::Feature,
                native_name: Some(native_name),
            },
        );
        catalog.resource_metadata.insert(name.clone(), metadata);
        let layer_path = root
            .join("workspaces")
            .join(workspace)
            .join(&parts[2])
            .join(&parts[3])
            .join("layer.xml");
        let (default_style, alternate_styles) = if layer_path.is_file() {
            let layer_values = xml_leaf_values(&layer_path, max_bytes)?;
            modified::import(catalog, &name, &layer_values);
            (
                resolve_layer_default_style(&layer_values, workspace, catalog, style_ids)
                    .or_else(|| resolve_implicit_default_style(workspace, catalog, "generic")),
                resolve_layer_styles(&layer_path, max_bytes, style_ids)?,
            )
        } else {
            (
                resolve_implicit_default_style(workspace, catalog, "generic"),
                Vec::new(),
            )
        };
        catalog.layers.insert(
            name.clone(),
            Layer {
                name: name.clone(),
                resource: name.clone(),
                default_style,
                queryable: true,
            },
        );
        if !alternate_styles.is_empty() {
            catalog.layer_styles.insert(name, alternate_styles);
        }
    }
    Ok(())
}

fn import_coverage_stores(
    root: &Path,
    analysis: &tastegeo_config::DataDirAnalysis,
    max_bytes: usize,
    catalog: &mut Catalog,
    issues: &mut Vec<CatalogImportIssue>,
) -> Result<(), CatalogImportError> {
    for entry in &analysis.entries {
        let parts = path_components(Path::new(&entry.relative_path))?;
        if parts.len() != 4 || parts[0] != "workspaces" || parts[3] != "coveragestore.xml" {
            continue;
        }
        let workspace = &parts[1];
        if !catalog.workspaces.contains_key(workspace) {
            issues.push(issue(entry, "coverage-store-workspace-not-imported"));
            continue;
        }
        let values = xml_leaf_values(&root.join(&entry.relative_path), max_bytes)?;
        let local_name = values
            .get("name")
            .cloned()
            .unwrap_or_else(|| parts[2].clone());
        let Ok(name) = qualify_name(workspace, &local_name) else {
            issues.push(issue(entry, "invalid-coverage-store-name"));
            continue;
        };
        let kind = values
            .get("type")
            .map(|value| value.to_ascii_lowercase())
            .unwrap_or_default();
        if !["geotiff", "cog", "imagemosaic", "arcgrid", "worldimage"]
            .iter()
            .any(|known| kind.contains(known))
        {
            issues.push(issue(entry, "unsupported-coverage-store-type"));
            continue;
        }
        let Some(source) = values.get("url") else {
            issues.push(issue(entry, "coverage-store-url-missing"));
            continue;
        };
        if values
            .get("rangeReaderSettings")
            .is_some_and(|value| value != "HTTP")
            || values
                .get("useCachingStream")
                .is_some_and(|value| value == "true")
        {
            issues.push(issue(entry, "cog-provider-or-cache-unsupported"));
            continue;
        }
        if ["user", "username", "password"]
            .iter()
            .any(|name| values.get(*name).is_some_and(|value| !value.is_empty()))
        {
            issues.push(issue(
                entry,
                "literal-cog-credentials-require-secret-reference",
            ));
            continue;
        }
        let Some(mut endpoint) = coverage_endpoint(root, source, kind.contains("imagemosaic"))
        else {
            issues.push(issue(entry, "unsafe-or-unavailable-coverage-store-url"));
            continue;
        };
        if let Some(reference) = values.get("credentialReference") {
            let Ok(reference) = SecretReference::environment(reference) else {
                issues.push(issue(entry, "invalid-cog-credential-reference"));
                continue;
            };
            let StoreEndpoint::Remote { credential, .. } = &mut endpoint else {
                issues.push(issue(entry, "cog-credentials-require-remote-source"));
                continue;
            };
            *credential = Some(reference);
        }
        catalog.stores.insert(
            name.clone(),
            Store {
                name,
                workspace: workspace.clone(),
                endpoint,
                kind: StoreKind::Raster,
                native_schema: None,
                expose_primary_keys: None,
            },
        );
    }
    Ok(())
}

/// TIFF files or, when there are none, PNG and JPEG files: the granules the mosaic store opens.
fn mosaic_tile_count(directory: &Path) -> Option<usize> {
    let (mut tiffs, mut images) = (0, 0);
    for entry in fs::read_dir(directory).ok()?.filter_map(Result::ok) {
        let path = entry.path();
        let extension = path.extension().and_then(|value| value.to_str());
        match extension.map(str::to_ascii_lowercase).as_deref() {
            Some("tif" | "tiff") => tiffs += 1,
            Some("png" | "jpg" | "jpeg") => images += 1,
            _ => {}
        }
    }
    Some(if tiffs > 0 { tiffs } else { images })
}

fn coverage_endpoint(root: &Path, source: &str, image_mosaic: bool) -> Option<StoreEndpoint> {
    let source = source.strip_prefix("cog://").unwrap_or(source);
    let source = source.trim();
    if let Some(relative) = source.strip_prefix("file:") {
        let canonical_root = root.canonicalize().ok()?;
        let relative = relative.trim_start_matches(['/', '\\']);
        let stripped = relative
            .strip_prefix("data/")
            .or_else(|| relative.strip_prefix("data\\"));
        for candidate in std::iter::once(relative).chain(stripped) {
            let Ok(candidate) = root.join(candidate).canonicalize() else {
                continue;
            };
            // A mosaic URL names its directory or a file inside it (the index shapefile).
            let usable = candidate.is_file() || (image_mosaic && candidate.is_dir());
            if usable && candidate.starts_with(&canonical_root) {
                let endpoint = if image_mosaic {
                    let directory = if candidate.is_dir() {
                        candidate.clone()
                    } else {
                        candidate.parent()?.canonicalize().ok()?
                    };
                    if !(1..=256).contains(&mosaic_tile_count(&directory)?) {
                        return None;
                    }
                    directory
                } else {
                    candidate
                };
                return Some(StoreEndpoint::File {
                    root: endpoint.to_string_lossy().into_owned(),
                });
            }
        }
        return None;
    }
    if source.starts_with("https://")
        && !source.contains('@')
        && !source.contains('?')
        && !source.contains('#')
    {
        return Some(StoreEndpoint::Remote {
            endpoint: source.to_owned(),
            credential: None,
        });
    }
    None
}

fn import_coverages(
    root: &Path,
    analysis: &tastegeo_config::DataDirAnalysis,
    max_bytes: usize,
    style_ids: &BTreeMap<String, String>,
    catalog: &mut Catalog,
    issues: &mut Vec<CatalogImportIssue>,
) -> Result<(), CatalogImportError> {
    for entry in &analysis.entries {
        let parts = path_components(Path::new(&entry.relative_path))?;
        if parts.len() != 5 || parts[0] != "workspaces" || parts[4] != "coverage.xml" {
            continue;
        }
        let workspace = &parts[1];
        let Ok(store) = qualify_name(workspace, &parts[2]) else {
            issues.push(issue(entry, "invalid-coverage-store-name"));
            continue;
        };
        if catalog
            .stores
            .get(&store)
            .is_none_or(|store| store.kind != StoreKind::Raster)
        {
            issues.push(issue(entry, "coverage-store-not-imported"));
            continue;
        }
        let values =
            xml_leaf_values(&root.join(&entry.relative_path), max_bytes).map_err(|source| {
                CatalogImportError::Stage {
                    stage: "coverage-values",
                    source: Box::new(source),
                }
            })?;
        let local_name = values
            .get("name")
            .cloned()
            .unwrap_or_else(|| parts[3].clone());
        let Ok(name) = qualify_name(workspace, &local_name) else {
            issues.push(issue(entry, "invalid-coverage-name"));
            continue;
        };
        let native_name = values
            .get("nativeName")
            .cloned()
            .unwrap_or_else(|| local_name.clone());
        if !valid_native_identifier(&native_name) {
            issues.push(issue(entry, "invalid-native-coverage-name"));
            continue;
        }
        let metadata =
            parse_resource_metadata(&root.join(&entry.relative_path), max_bytes, &local_name)
                .map_err(|source| CatalogImportError::Stage {
                    stage: "coverage-resource-metadata",
                    source: Box::new(source),
                })?;
        catalog.resources.insert(
            name.clone(),
            Resource {
                name: name.clone(),
                store,
                native_crs: values
                    .get("srs")
                    .or_else(|| values.get("nativeCRS"))
                    .cloned(),
                kind: ResourceKind::Coverage,
                native_name: Some(native_name),
            },
        );
        catalog.resource_metadata.insert(name.clone(), metadata);
        let layer_path = root
            .join("workspaces")
            .join(workspace)
            .join(&parts[2])
            .join(&parts[3])
            .join("layer.xml");
        let (default_style, alternate_styles) = if layer_path.is_file() {
            let layer_values = xml_leaf_values(&layer_path, max_bytes)?;
            modified::import(catalog, &name, &layer_values);
            (
                resolve_layer_default_style(&layer_values, workspace, catalog, style_ids),
                resolve_layer_styles(&layer_path, max_bytes, style_ids).map_err(|source| {
                    CatalogImportError::Stage {
                        stage: "coverage-layer-styles",
                        source: Box::new(source),
                    }
                })?,
            )
        } else {
            (None, Vec::new())
        };
        catalog.layers.insert(
            name.clone(),
            Layer {
                name: name.clone(),
                resource: name.clone(),
                default_style,
                queryable: true,
            },
        );
        if !alternate_styles.is_empty() {
            catalog.layer_styles.insert(name, alternate_styles);
        }
    }
    Ok(())
}

fn resolve_layer_default_style(
    values: &BTreeMap<String, String>,
    workspace: &str,
    catalog: &Catalog,
    style_ids: &BTreeMap<String, String>,
) -> Option<String> {
    if let Some(style) = values.get("defaultStyleName") {
        let qualified = qualify_name(workspace, style).ok()?;
        if catalog.styles.contains_key(&qualified) {
            return Some(qualified);
        }
        if catalog.styles.contains_key(style) {
            return Some(style.clone());
        }
    }
    values
        .get("defaultStyleId")
        .and_then(|id| style_ids.get(id))
        .cloned()
}

fn resolve_implicit_default_style(
    workspace: &str,
    catalog: &Catalog,
    fallback: &str,
) -> Option<String> {
    let qualified = qualify_name(workspace, fallback).ok()?;
    if catalog.styles.contains_key(&qualified) {
        Some(qualified)
    } else if catalog.styles.contains_key(fallback) {
        Some(fallback.to_owned())
    } else {
        None
    }
}

fn resolve_layer_styles(
    path: &Path,
    max_bytes: usize,
    style_ids: &BTreeMap<String, String>,
) -> Result<Vec<String>, CatalogImportError> {
    let bytes = read_safe_xml(path, max_bytes)?;
    let mut reader = Reader::from_reader(bytes.as_slice());
    reader.config_mut().trim_text(true);
    let mut stack = Vec::<String>::new();
    let mut styles = Vec::new();
    loop {
        match reader
            .read_event()
            .map_err(|_| CatalogImportError::MalformedXml)?
        {
            Event::Start(element) => {
                if stack.len() >= 32 {
                    return Err(CatalogImportError::LimitExceeded);
                }
                stack.push(local_name(element.name().as_ref())?);
            }
            Event::Text(text) => {
                if matches!(stack.as_slice(), [root, styles_node, style, field]
                    if root == "layer" && styles_node == "styles" && style == "style" && field == "id")
                {
                    let id = text
                        .decode()
                        .map_err(|_| CatalogImportError::MalformedXml)?;
                    let id = id.trim();
                    let resolved = style_ids.get(id).ok_or(CatalogImportError::MalformedXml)?;
                    if styles.len() >= 64 || styles.contains(resolved) {
                        return Err(CatalogImportError::LimitExceeded);
                    }
                    styles.push(resolved.clone());
                }
            }
            Event::End(_) => {
                stack.pop().ok_or(CatalogImportError::MalformedXml)?;
            }
            Event::GeneralRef(reference) => {
                let reference = reference
                    .decode()
                    .map_err(|_| CatalogImportError::MalformedXml)?;
                if decode_xml_reference(reference.as_ref()).is_none() {
                    return Err(CatalogImportError::MalformedXml);
                }
            }
            Event::Decl(_) | Event::Comment(_) | Event::CData(_) | Event::Empty(_) => {}
            Event::Eof => break,
            Event::PI(_) | Event::DocType(_) => return Err(CatalogImportError::MalformedXml),
        }
    }
    if !stack.is_empty() {
        return Err(CatalogImportError::MalformedXml);
    }
    Ok(styles)
}

#[derive(Clone, Copy)]
enum ResourceMetadataField {
    CoverageNativeFormat,
    CoverageBandName,
    CoverageParameter,
    Title,
    Abstract,
    Keyword,
    NativeMinX,
    NativeMinY,
    NativeMaxX,
    NativeMaxY,
    NativeCrs,
    GeographicMinX,
    GeographicMinY,
    GeographicMaxX,
    GeographicMaxY,
    GeographicCrs,
    MetadataLinkType,
    MetadataType,
    MetadataContent,
    AttributeName,
    AttributeMinOccurs,
    AttributeMaxOccurs,
    AttributeNillable,
}

#[derive(Default)]
struct ParsedResourceMetadata {
    coverage_native_format: Option<String>,
    coverage_parameter: Option<String>,
    coverage_output_transparent_color: Option<[u8; 3]>,
    coverage_band_names: Vec<String>,
    title: Option<String>,
    abstract_text: Option<String>,
    keywords: Vec<String>,
    native: [Option<String>; 5],
    geographic: [Option<String>; 5],
    metadata_links: Vec<MetadataLink>,
    pending_metadata_link: PendingMetadataLink,
    declared_attributes: Vec<ResourceAttributeMetadata>,
    pending_attribute: PendingResourceAttribute,
}

#[derive(Default)]
struct PendingMetadataLink {
    mime_type: Option<String>,
    metadata_type: Option<String>,
    location: Option<String>,
}

#[derive(Default)]
struct PendingResourceAttribute {
    name: Option<String>,
    min_occurs: Option<u8>,
    max_occurs: Option<u8>,
    nillable: Option<bool>,
}

#[allow(
    clippy::too_many_lines,
    reason = "one pass reads every metadata field and the element bounds"
)]
fn parse_resource_metadata(
    path: &Path,
    max_bytes: usize,
    fallback_title: &str,
) -> Result<ResourceMetadata, CatalogImportError> {
    let bytes = read_bounded(path, max_bytes)?;
    let lowercase = bytes.iter().map(u8::to_ascii_lowercase).collect::<Vec<_>>();
    if lowercase.windows(9).any(|window| window == b"<!doctype")
        || lowercase.windows(8).any(|window| window == b"<!entity")
    {
        return Err(CatalogImportError::MalformedXml);
    }
    let mut reader = Reader::from_reader(bytes.as_slice());
    reader.config_mut().trim_text(false);
    let mut stack = Vec::<String>::new();
    let mut capture = None::<(usize, ResourceMetadataField, String)>;
    let mut parsed = ParsedResourceMetadata::default();
    loop {
        match reader
            .read_event()
            .map_err(|_| CatalogImportError::MalformedXml)?
        {
            Event::Start(element) => {
                if stack.len() >= 32 {
                    return Err(CatalogImportError::LimitExceeded);
                }
                stack.push(local_name(element.name().as_ref())?);
                if stack.ends_with(&["parameters".into(), "entry".into()]) {
                    parsed.coverage_parameter = None;
                }

                if capture.is_none()
                    && let Some(field) = resource_metadata_field(&stack)
                {
                    capture = Some((stack.len(), field, String::new()));
                }
            }
            Event::Text(text) => {
                if let Some((_, _, value)) = capture.as_mut() {
                    let fragment = text
                        .decode()
                        .map_err(|_| CatalogImportError::MalformedXml)?;
                    append_resource_metadata_fragment(value, &fragment)?;
                }
            }
            Event::CData(text) => {
                if let Some((_, _, value)) = capture.as_mut() {
                    let fragment = text
                        .decode()
                        .map_err(|_| CatalogImportError::MalformedXml)?;
                    append_resource_metadata_fragment(value, &fragment)?;
                }
            }
            Event::GeneralRef(reference) => {
                let reference = reference
                    .decode()
                    .map_err(|_| CatalogImportError::MalformedXml)?;
                let character = decode_xml_reference(reference.as_ref())
                    .ok_or(CatalogImportError::MalformedXml)?;
                if let Some((_, _, value)) = capture.as_mut() {
                    append_resource_metadata_fragment(value, &character.to_string())?;
                }
            }
            Event::End(_) => {
                if capture
                    .as_ref()
                    .is_some_and(|(depth, _, _)| *depth == stack.len())
                {
                    let (_, field, value) = capture.take().expect("capture is present");
                    store_resource_metadata_field(&mut parsed, field, value.trim())?;
                }
                if stack.last().is_some_and(|name| name == "metadataLink") {
                    finish_metadata_link(&mut parsed)?;
                }
                // Only declared attributes (`<attributes><attribute>`); a dimension's `<attribute>`
                // in the metadata map names a column instead.
                if let [.., parent, name] = stack.as_slice()
                    && parent == "attributes"
                    && name == "attribute"
                {
                    finish_resource_attribute(&mut parsed)?;
                }
                stack.pop().ok_or(CatalogImportError::MalformedXml)?;
            }
            Event::Empty(element) => {
                let name = local_name(element.name().as_ref())?;
                record_empty_resource_metadata_element(&mut parsed, &stack, &name)?;
            }
            Event::Decl(_) | Event::Comment(_) => {}
            Event::Eof => break,
            Event::PI(_) | Event::DocType(_) => {
                return Err(CatalogImportError::MalformedXml);
            }
        }
    }
    if !stack.is_empty() || capture.is_some() {
        return Err(CatalogImportError::MalformedXml);
    }
    let metadata = ResourceMetadata {
        coverage_band_names: parsed.coverage_band_names,
        coverage_output_transparent_color: parsed.coverage_output_transparent_color,
        coverage_native_format: parsed.coverage_native_format,
        title: parsed.title.unwrap_or_else(|| fallback_title.to_owned()),
        abstract_text: parsed.abstract_text,
        keywords: parsed.keywords,
        native_bounds: parsed_bounds(parsed.native)?,
        geographic_bounds: parsed_bounds(parsed.geographic)?,
        metadata_links: parsed.metadata_links,
        declared_attributes: parsed.declared_attributes,
        dimensions: Vec::new(),
        virtual_table: None,
        vector_dimensions: Vec::new(),
    };
    validate_resource_metadata(&metadata).map_err(CatalogImportError::Catalog)?;
    Ok(metadata)
}

fn record_empty_resource_metadata_element(
    parsed: &mut ParsedResourceMetadata,
    stack: &[String],
    name: &str,
) -> Result<(), CatalogImportError> {
    if name == "abstract"
        && stack
            .last()
            .is_some_and(|parent| parent == "featureType" || parent == "coverage")
    {
        if parsed.abstract_text.is_some() {
            return Err(CatalogImportError::MalformedXml);
        }
        parsed.abstract_text = Some(String::new());
    }
    Ok(())
}

fn resource_metadata_field(stack: &[String]) -> Option<ResourceMetadataField> {
    let [.., parent, field] = stack else {
        return None;
    };
    match (parent.as_str(), field.as_str()) {
        ("featureType" | "coverage", "title") => Some(ResourceMetadataField::Title),
        ("featureType" | "coverage", "abstract") => Some(ResourceMetadataField::Abstract),
        ("keywords", "string") => Some(ResourceMetadataField::Keyword),
        ("entry", "string")
            if stack.iter().any(|name| name == "coverage")
                && stack.iter().any(|name| name == "parameters") =>
        {
            Some(ResourceMetadataField::CoverageParameter)
        }
        ("nativeBoundingBox", "minx") => Some(ResourceMetadataField::NativeMinX),
        ("nativeBoundingBox", "miny") => Some(ResourceMetadataField::NativeMinY),
        ("nativeBoundingBox", "maxx") => Some(ResourceMetadataField::NativeMaxX),
        ("nativeBoundingBox", "maxy") => Some(ResourceMetadataField::NativeMaxY),
        ("nativeBoundingBox", "crs") => Some(ResourceMetadataField::NativeCrs),
        ("latLonBoundingBox", "minx") => Some(ResourceMetadataField::GeographicMinX),
        ("latLonBoundingBox", "miny") => Some(ResourceMetadataField::GeographicMinY),
        ("latLonBoundingBox", "maxx") => Some(ResourceMetadataField::GeographicMaxX),
        ("latLonBoundingBox", "maxy") => Some(ResourceMetadataField::GeographicMaxY),
        ("latLonBoundingBox", "crs") => Some(ResourceMetadataField::GeographicCrs),
        ("metadataLink", "type") => Some(ResourceMetadataField::MetadataLinkType),
        ("metadataLink", "metadataType") => Some(ResourceMetadataField::MetadataType),
        ("metadataLink", "content") => Some(ResourceMetadataField::MetadataContent),
        ("coverage", "nativeFormat") => Some(ResourceMetadataField::CoverageNativeFormat),
        ("coverageDimension", "name") => Some(ResourceMetadataField::CoverageBandName),
        ("attribute", "name") => Some(ResourceMetadataField::AttributeName),
        ("attribute", "minOccurs") => Some(ResourceMetadataField::AttributeMinOccurs),
        ("attribute", "maxOccurs") => Some(ResourceMetadataField::AttributeMaxOccurs),
        ("attribute", "nillable") => Some(ResourceMetadataField::AttributeNillable),
        _ => None,
    }
}

fn store_resource_metadata_field(
    parsed: &mut ParsedResourceMetadata,
    field: ResourceMetadataField,
    value: &str,
) -> Result<(), CatalogImportError> {
    if value.len() > 8_192 {
        return Err(CatalogImportError::LimitExceeded);
    }
    match field {
        ResourceMetadataField::CoverageNativeFormat => {
            if value.len() > 256 || value.chars().any(char::is_control) {
                return Err(CatalogImportError::LimitExceeded);
            }
            if !value.is_empty() {
                parsed.coverage_native_format = Some(value.to_owned());
            }
        }
        ResourceMetadataField::CoverageParameter => store_coverage_parameter(parsed, value)?,
        ResourceMetadataField::CoverageBandName => {
            if parsed.coverage_band_names.len() >= 256 || value.len() > 256 || value.is_empty() {
                return Err(CatalogImportError::LimitExceeded);
            }
            parsed.coverage_band_names.push(value.replace(' ', "_"));
        }
        ResourceMetadataField::Title => parsed.title = Some(value.to_owned()),
        ResourceMetadataField::Abstract => parsed.abstract_text = Some(value.to_owned()),
        ResourceMetadataField::Keyword => {
            if parsed.keywords.len() >= 64 {
                return Err(CatalogImportError::LimitExceeded);
            }
            if !value.is_empty() {
                parsed.keywords.push(value.to_owned());
            }
        }
        ResourceMetadataField::NativeMinX => parsed.native[0] = Some(value.to_owned()),
        ResourceMetadataField::NativeMinY => parsed.native[1] = Some(value.to_owned()),
        ResourceMetadataField::NativeMaxX => parsed.native[2] = Some(value.to_owned()),
        ResourceMetadataField::NativeMaxY => parsed.native[3] = Some(value.to_owned()),
        ResourceMetadataField::NativeCrs => {
            if !value.is_empty() {
                parsed.native[4] = Some(value.to_owned());
            }
        }
        ResourceMetadataField::GeographicMinX => parsed.geographic[0] = Some(value.to_owned()),
        ResourceMetadataField::GeographicMinY => parsed.geographic[1] = Some(value.to_owned()),
        ResourceMetadataField::GeographicMaxX => parsed.geographic[2] = Some(value.to_owned()),
        ResourceMetadataField::GeographicMaxY => parsed.geographic[3] = Some(value.to_owned()),
        ResourceMetadataField::GeographicCrs => {
            if !value.is_empty() {
                parsed.geographic[4] = Some(value.to_owned());
            }
        }
        ResourceMetadataField::MetadataLinkType => {
            parsed.pending_metadata_link.mime_type = Some(value.to_owned());
        }
        ResourceMetadataField::MetadataType => {
            parsed.pending_metadata_link.metadata_type = Some(value.to_owned());
        }
        ResourceMetadataField::MetadataContent => {
            parsed.pending_metadata_link.location = Some(value.to_owned());
        }
        ResourceMetadataField::AttributeName => {
            parsed.pending_attribute.name = Some(value.to_owned());
        }
        ResourceMetadataField::AttributeMinOccurs => {
            parsed.pending_attribute.min_occurs = Some(
                value
                    .parse::<u8>()
                    .map_err(|_| CatalogImportError::MalformedXml)?,
            );
        }
        ResourceMetadataField::AttributeMaxOccurs => {
            parsed.pending_attribute.max_occurs = Some(
                value
                    .parse::<u8>()
                    .map_err(|_| CatalogImportError::MalformedXml)?,
            );
        }
        ResourceMetadataField::AttributeNillable => {
            parsed.pending_attribute.nillable = Some(
                value
                    .parse::<bool>()
                    .map_err(|_| CatalogImportError::MalformedXml)?,
            );
        }
    }
    Ok(())
}

fn finish_resource_attribute(
    parsed: &mut ParsedResourceMetadata,
) -> Result<(), CatalogImportError> {
    let pending = std::mem::take(&mut parsed.pending_attribute);
    let (Some(name), Some(min_occurs), Some(max_occurs), Some(nillable)) = (
        pending.name,
        pending.min_occurs,
        pending.max_occurs,
        pending.nillable,
    ) else {
        return Err(CatalogImportError::MalformedXml);
    };
    if parsed.declared_attributes.len() >= 256 {
        return Err(CatalogImportError::LimitExceeded);
    }
    let attribute = ResourceAttributeMetadata {
        name,
        min_occurs,
        max_occurs,
        nillable,
    };
    if !valid_native_identifier(&attribute.name)
        || attribute.min_occurs > 1
        || attribute.max_occurs != 1
        || attribute.min_occurs > attribute.max_occurs
        || parsed
            .declared_attributes
            .iter()
            .any(|existing| existing.name == attribute.name)
    {
        return Err(CatalogImportError::MalformedXml);
    }
    parsed.declared_attributes.push(attribute);
    Ok(())
}

fn finish_metadata_link(parsed: &mut ParsedResourceMetadata) -> Result<(), CatalogImportError> {
    let pending = std::mem::take(&mut parsed.pending_metadata_link);
    let (Some(mime_type), Some(metadata_type), Some(location)) =
        (pending.mime_type, pending.metadata_type, pending.location)
    else {
        return Ok(());
    };
    if mime_type != "text/html" || !metadata_type.eq_ignore_ascii_case("other") {
        return Ok(());
    }
    if parsed.metadata_links.len() >= 64 || !valid_metadata_location(&location) {
        return Err(CatalogImportError::MalformedXml);
    }
    parsed.metadata_links.push(MetadataLink {
        mime_type,
        metadata_type: "Other".to_owned(),
        location,
    });
    Ok(())
}

fn parsed_bounds(values: [Option<String>; 5]) -> Result<Option<CatalogBounds>, CatalogImportError> {
    let [min_x, min_y, max_x, max_y, crs] = values;
    if min_x.is_none() && min_y.is_none() && max_x.is_none() && max_y.is_none() && crs.is_none() {
        return Ok(None);
    }
    let bounds = CatalogBounds {
        min_x: min_x.ok_or(CatalogImportError::MalformedXml)?,
        min_y: min_y.ok_or(CatalogImportError::MalformedXml)?,
        max_x: max_x.ok_or(CatalogImportError::MalformedXml)?,
        max_y: max_y.ok_or(CatalogImportError::MalformedXml)?,
        crs,
    };
    // GeoTools' null ReferencedEnvelope is serialized for an empty feature type
    // as [0,-1] on both axes. It means "no computed extent", not an inverted
    // data rectangle. Preserve the source XML; omit this absent catalog extent.
    if [
        bounds.min_x.parse::<f64>(),
        bounds.min_y.parse::<f64>(),
        bounds.max_x.parse::<f64>(),
        bounds.max_y.parse::<f64>(),
    ] == [Ok(0.0), Ok(0.0), Ok(-1.0), Ok(-1.0)]
    {
        return Ok(None);
    }
    valid_catalog_bounds(&bounds)
        .then_some(Some(bounds))
        .ok_or(CatalogImportError::MalformedXml)
}

#[cfg(test)]
mod empty_import_bounds_tests {
    use super::*;
    fn bounds(values: [&str; 4]) -> [Option<String>; 5] {
        [
            Some(values[0].into()),
            Some(values[1].into()),
            Some(values[2].into()),
            Some(values[3].into()),
            Some("EPSG:4326".into()),
        ]
    }
    #[test]
    fn null_geotools_extent_is_absent_but_arbitrary_inversion_still_fails() {
        assert_eq!(parsed_bounds(bounds(["0", "0", "-1", "-1"])).unwrap(), None);
        assert_eq!(
            parsed_bounds(bounds(["0.0", "0.0", "-1.0", "-1.0"])).unwrap(),
            None
        );
        assert!(parsed_bounds(bounds(["10", "0", "9", "1"])).is_err());
        assert!(parsed_bounds(bounds(["0", "0", "-1", "1"])).is_err());
        assert!(parsed_bounds(bounds(["NaN", "0", "-1", "-1"])).is_err());
        let point = parsed_bounds(bounds(["0", "0", "0", "0"]))
            .unwrap()
            .unwrap();
        assert_eq!(point.max_x, "0");
    }
}

fn import_layer_groups(
    root: &Path,
    analysis: &tastegeo_config::DataDirAnalysis,
    max_bytes: usize,
    style_ids: &BTreeMap<String, String>,
    catalog: &mut Catalog,
    issues: &mut Vec<CatalogImportIssue>,
) -> Result<(), CatalogImportError> {
    let mut layer_ids = BTreeMap::new();
    for entry in &analysis.entries {
        let parts = path_components(Path::new(&entry.relative_path))?;
        if parts.len() != 5 || parts[0] != "workspaces" || parts[4] != "layer.xml" {
            continue;
        }
        let values = xml_leaf_values(&root.join(&entry.relative_path), max_bytes)?;
        let Some(id) = values.get("id") else { continue };
        let local_name = values
            .get("name")
            .cloned()
            .unwrap_or_else(|| parts[3].clone());
        let Ok(name) = qualify_name(&parts[1], &local_name) else {
            continue;
        };
        if catalog.layers.contains_key(&name) {
            layer_ids.insert(id.clone(), name);
        }
    }

    for entry in &analysis.entries {
        let parts = path_components(Path::new(&entry.relative_path))?;
        let workspace = if parts.len() == 4 && parts[0] == "workspaces" && parts[2] == "layergroups"
        {
            Some(parts[1].as_str())
        } else if parts.len() == 2 && parts[0] == "layergroups" {
            None
        } else {
            continue;
        };
        let document = parse_layer_group_document(&root.join(&entry.relative_path), max_bytes)?;
        let mode = match document.mode.as_str() {
            "NAMED" => LayerGroupMode::Named,
            "SINGLE" => LayerGroupMode::Single,
            _ => {
                issues.push(issue(entry, "unsupported-layer-group-mode"));
                continue;
            }
        };
        let name = workspace.map_or_else(
            || valid_catalog_name(&document.name).then(|| document.name.clone()),
            |workspace| qualify_name(workspace, &document.name).ok(),
        );
        let Some(name) = name else {
            issues.push(issue(entry, "invalid-layer-group-name"));
            continue;
        };
        let Some(layers) = document
            .layer_ids
            .iter()
            .map(|id| layer_ids.get(id).cloned())
            .collect::<Option<Vec<_>>>()
        else {
            issues.push(issue(entry, "layer-group-layer-not-imported"));
            continue;
        };
        let Some(styles) = document
            .style_ids
            .iter()
            .map(|id| {
                id.as_ref()
                    .map_or(Some(None), |id| style_ids.get(id).cloned().map(Some))
            })
            .collect::<Option<Vec<_>>>()
        else {
            issues.push(issue(entry, "layer-group-style-not-imported"));
            continue;
        };
        if layers.is_empty() || (!styles.is_empty() && styles.len() != layers.len()) {
            issues.push(issue(entry, "invalid-layer-group-members"));
            continue;
        }
        if catalog.layer_groups.contains_key(&name) {
            issues.push(issue(entry, "duplicate-layer-group-name"));
            continue;
        }
        let path = root.join(&entry.relative_path);
        modified::import(catalog, &name, &xml_leaf_values(&path, max_bytes)?);
        catalog.layer_groups.insert(
            name.clone(),
            LayerGroup {
                name,
                title: document.title,
                abstract_text: document.abstract_text,
                mode,
                layers,
                styles,
            },
        );
    }
    Ok(())
}

struct LayerGroupDocument {
    name: String,
    title: Option<String>,
    abstract_text: Option<String>,
    mode: String,
    layer_ids: Vec<String>,
    style_ids: Vec<Option<String>>,
}

fn parse_layer_group_document(
    path: &Path,
    max_bytes: usize,
) -> Result<LayerGroupDocument, CatalogImportError> {
    let bytes = read_safe_xml(path, max_bytes)?;
    let mut reader = Reader::from_reader(bytes.as_slice());
    reader.config_mut().trim_text(true);
    let mut stack = Vec::<String>::new();
    let (mut name, mut title, mut abstract_text) = (None, None, None);
    let mut mode = None;
    let mut layer_ids = Vec::new();
    let mut style_ids = Vec::new();
    loop {
        match reader
            .read_event()
            .map_err(|_| CatalogImportError::MalformedXml)?
        {
            Event::Start(element) => {
                push_layer_group_element(&mut stack, &mut style_ids, element.name().as_ref())?;
            }
            Event::Empty(element) => {
                record_empty_layer_group_element(&stack, &mut style_ids, element.name().as_ref())?;
            }
            Event::Text(text) => {
                let value = text
                    .decode()
                    .map_err(|_| CatalogImportError::MalformedXml)?;
                let value = value.trim();
                if value.is_empty() || value.len() > 8192 {
                    continue;
                }
                let normalized = value.split_whitespace().collect::<Vec<_>>().join(" ");
                let value = normalized.as_str();
                if capture_layer_group_metadata(
                    &stack,
                    value,
                    &mut name,
                    &mut title,
                    &mut abstract_text,
                    &mut mode,
                ) {
                    continue;
                }
                match stack.as_slice() {
                    [root, publishables, published, field]
                        if root == "layerGroup"
                            && publishables == "publishables"
                            && published == "published"
                            && field == "id" =>
                    {
                        if layer_ids.len() >= 256 {
                            return Err(CatalogImportError::LimitExceeded);
                        }
                        layer_ids.push(value.to_owned());
                    }
                    [root, styles, style, field]
                        if root == "layerGroup"
                            && styles == "styles"
                            && style == "style"
                            && field == "id" =>
                    {
                        let Some(slot) = style_ids.last_mut() else {
                            return Err(CatalogImportError::MalformedXml);
                        };
                        *slot = Some(value.to_owned());
                    }
                    _ => {}
                }
            }
            Event::End(_) => {
                stack.pop().ok_or(CatalogImportError::MalformedXml)?;
            }
            Event::GeneralRef(reference) => {
                let reference = reference
                    .decode()
                    .map_err(|_| CatalogImportError::MalformedXml)?;
                capture_layer_group_reference(
                    &stack,
                    reference.as_ref(),
                    &mut name,
                    &mut title,
                    &mut abstract_text,
                    &mut mode,
                )?;
            }
            Event::Decl(_) | Event::Comment(_) | Event::CData(_) => {}
            Event::Eof => break,
            Event::PI(_) | Event::DocType(_) => {
                return Err(CatalogImportError::MalformedXml);
            }
        }
    }
    finish_layer_group_document(
        &stack,
        name,
        title,
        abstract_text,
        mode,
        layer_ids,
        style_ids,
    )
}

fn push_layer_group_element(
    stack: &mut Vec<String>,
    style_ids: &mut Vec<Option<String>>,
    name: &[u8],
) -> Result<(), CatalogImportError> {
    if stack.len() >= 32 {
        return Err(CatalogImportError::LimitExceeded);
    }
    let element = local_name(name)?;
    if element == "style" && stack.last().is_some_and(|parent| parent == "styles") {
        style_ids.push(None);
    }
    stack.push(element);
    Ok(())
}

fn record_empty_layer_group_element(
    stack: &[String],
    style_ids: &mut Vec<Option<String>>,
    name: &[u8],
) -> Result<(), CatalogImportError> {
    let element = local_name(name)?;
    if element == "style" && stack.last().is_some_and(|parent| parent == "styles") {
        style_ids.push(None);
    }
    Ok(())
}

fn finish_layer_group_document(
    stack: &[String],
    name: Option<String>,
    title: Option<String>,
    abstract_text: Option<String>,
    mode: Option<String>,
    layer_ids: Vec<String>,
    style_ids: Vec<Option<String>>,
) -> Result<LayerGroupDocument, CatalogImportError> {
    if !stack.is_empty() || style_ids.len() > 256 {
        return Err(CatalogImportError::MalformedXml);
    }
    Ok(LayerGroupDocument {
        name: name.ok_or(CatalogImportError::MalformedXml)?,
        title,
        abstract_text,
        mode: mode.ok_or(CatalogImportError::MalformedXml)?,
        layer_ids,
        style_ids,
    })
}

fn capture_layer_group_metadata(
    stack: &[String],
    value: &str,
    name: &mut Option<String>,
    title: &mut Option<String>,
    abstract_text: &mut Option<String>,
    mode: &mut Option<String>,
) -> bool {
    let [root, field] = stack else { return false };
    if root != "layerGroup" {
        return false;
    }
    let target = match field.as_str() {
        "name" => name,
        "title" => title,
        "abstractTxt" => abstract_text,
        "mode" => {
            *mode = Some(value.to_ascii_uppercase());
            return true;
        }
        _ => return false,
    };
    let target = target.get_or_insert_with(String::new);
    if !target.is_empty() {
        target.push(' ');
    }
    target.push_str(value);
    true
}

fn capture_layer_group_reference(
    stack: &[String],
    reference: &str,
    name: &mut Option<String>,
    title: &mut Option<String>,
    abstract_text: &mut Option<String>,
    mode: &mut Option<String>,
) -> Result<(), CatalogImportError> {
    let character = decode_xml_reference(reference).ok_or(CatalogImportError::MalformedXml)?;
    let fragment = if character.is_whitespace() {
        " ".to_owned()
    } else {
        character.to_string()
    };
    if capture_layer_group_metadata(stack, &fragment, name, title, abstract_text, mode) {
        Ok(())
    } else {
        Err(CatalogImportError::MalformedXml)
    }
}

fn decode_xml_reference(reference: &str) -> Option<char> {
    match reference {
        "amp" => return Some('&'),
        "lt" => return Some('<'),
        "gt" => return Some('>'),
        "apos" => return Some('\''),
        "quot" => return Some('"'),
        _ => {}
    }
    let value = reference.strip_prefix("#x").map_or_else(
        || {
            reference
                .strip_prefix('#')
                .and_then(|digits| digits.parse::<u32>().ok())
        },
        |digits| u32::from_str_radix(digits, 16).ok(),
    );
    value.and_then(char::from_u32).filter(|character| {
        matches!(character, '\u{9}' | '\u{a}' | '\u{d}')
            || ('\u{20}'..='\u{d7ff}').contains(character)
            || ('\u{e000}'..='\u{fffd}').contains(character)
            || ('\u{10000}'..='\u{10ffff}').contains(character)
    })
}

fn xml_leaf_values(
    path: &Path,
    max_bytes: usize,
) -> Result<BTreeMap<String, String>, CatalogImportError> {
    let bytes = read_safe_xml(path, max_bytes)?;
    let mut reader = Reader::from_reader(bytes.as_slice());
    reader.config_mut().trim_text(true);
    let mut stack = Vec::<String>::new();
    let mut values = BTreeMap::new();
    loop {
        match reader
            .read_event()
            .map_err(|_| CatalogImportError::MalformedXml)?
        {
            Event::Start(element) => {
                if stack.len() >= 32 {
                    return Err(CatalogImportError::LimitExceeded);
                }
                stack.push(local_name(element.name().as_ref())?);
            }
            Event::Text(text) => {
                if let Some(name) = captured_leaf_name(&stack) {
                    let value = text
                        .decode()
                        .map_err(|_| CatalogImportError::MalformedXml)?;
                    let value = value.trim();
                    if !value.is_empty() && value.len() <= 8192 {
                        append_leaf_value(&mut values, name, value)?;
                    }
                }
            }
            Event::CData(text) => {
                if let Some(name) = captured_leaf_name(&stack) {
                    let value = text
                        .decode()
                        .map_err(|_| CatalogImportError::MalformedXml)?;
                    let value = value.trim();
                    if !value.is_empty() && value.len() <= 8192 {
                        append_leaf_value(&mut values, name, value)?;
                    }
                }
            }
            Event::GeneralRef(reference) => {
                let reference = reference
                    .decode()
                    .map_err(|_| CatalogImportError::MalformedXml)?;
                let value = decode_xml_reference(reference.as_ref())
                    .ok_or(CatalogImportError::MalformedXml)?;
                if let Some(name) = captured_leaf_name(&stack) {
                    append_leaf_value(&mut values, name, &value.to_string())?;
                }
            }
            Event::End(_) => {
                stack.pop().ok_or(CatalogImportError::MalformedXml)?;
            }
            Event::Decl(_) | Event::Comment(_) | Event::Empty(_) => {}
            Event::Eof => break,
            Event::PI(_) | Event::DocType(_) => {
                return Err(CatalogImportError::MalformedXml);
            }
        }
    }
    if !stack.is_empty() {
        return Err(CatalogImportError::MalformedXml);
    }
    Ok(values)
}

/// The enabled `time` and `elevation` metadata entries of a `featuretype.xml`
/// (`<entry key="time"><dimensionInfo><enabled>true</enabled><attribute>…`).
fn parse_vector_dimensions(
    path: &Path,
    max_bytes: usize,
) -> Result<Vec<VectorDimension>, CatalogImportError> {
    let bytes = read_safe_xml(path, max_bytes)?;
    let mut reader = Reader::from_reader(bytes.as_slice());
    reader.config_mut().trim_text(true);
    let mut stack = Vec::<String>::new();
    let mut current = None::<(VectorDimension, bool)>;
    let mut dimensions = Vec::new();
    let mut text = String::new();
    loop {
        match reader
            .read_event()
            .map_err(|_| CatalogImportError::MalformedXml)?
        {
            Event::Start(element) => {
                if stack.len() >= 32 {
                    return Err(CatalogImportError::LimitExceeded);
                }
                let name = local_name(element.name().as_ref())?;
                if name == "entry" && stack.last().is_some_and(|parent| parent == "metadata") {
                    let key = element
                        .attributes()
                        .flatten()
                        .find(|attribute| attribute.key.local_name().as_ref() == b"key")
                        .map(|attribute| {
                            String::from_utf8_lossy(attribute.value.as_ref()).into_owned()
                        });
                    current = key
                        .filter(|key| key == "time" || key == "elevation")
                        .map(|key| {
                            (
                                VectorDimension {
                                    name: key,
                                    ..VectorDimension::default()
                                },
                                false,
                            )
                        });
                }
                stack.push(name);
                text.clear();
            }
            Event::Text(value) => text.push_str(
                &value
                    .decode()
                    .map_err(|_| CatalogImportError::MalformedXml)?,
            ),
            Event::End(_) => {
                let name = stack.pop().ok_or(CatalogImportError::MalformedXml)?;
                let parent = stack.last().map(String::as_str);
                if let Some((dimension, enabled)) = current.as_mut()
                    && parent == Some("dimensionInfo")
                {
                    let value = text.trim();
                    match name.as_str() {
                        "enabled" => *enabled = value.eq_ignore_ascii_case("true"),
                        "attribute" => value.clone_into(&mut dimension.attribute),
                        "endAttribute" if !value.is_empty() => {
                            dimension.end_attribute = Some(value.to_owned());
                        }
                        _ => {}
                    }
                }
                if name == "entry"
                    && let Some((dimension, enabled)) = current.take()
                    && enabled
                    && !dimension.attribute.is_empty()
                {
                    dimensions.push(dimension);
                }
                text.clear();
            }
            Event::Eof => break,
            Event::PI(_) | Event::DocType(_) => return Err(CatalogImportError::MalformedXml),
            _ => {}
        }
    }
    Ok(dimensions)
}

/// The `JDBC_VIRTUAL_TABLE` metadata entry of a `featuretype.xml`, if it has one.
#[allow(
    clippy::too_many_lines,
    reason = "one pass over the XML maps every virtualTable field"
)]
fn parse_virtual_table(
    path: &Path,
    max_bytes: usize,
) -> Result<Option<VirtualTable>, CatalogImportError> {
    let bytes = read_safe_xml(path, max_bytes)?;
    let mut reader = Reader::from_reader(bytes.as_slice());
    let mut stack = Vec::<String>::new();
    let mut table = None::<VirtualTable>;
    let mut text = String::new();
    loop {
        match reader
            .read_event()
            .map_err(|_| CatalogImportError::MalformedXml)?
        {
            Event::Start(element) => {
                if stack.len() >= 32 {
                    return Err(CatalogImportError::LimitExceeded);
                }
                let name = local_name(element.name().as_ref())?;
                let parent = stack.last().map(String::as_str);
                match (parent, name.as_str()) {
                    (Some("entry"), "virtualTable") => table = Some(VirtualTable::default()),
                    (Some("virtualTable"), "geometry") => {
                        if let Some(table) = table.as_mut() {
                            table.geometry = Some(VirtualTableGeometry::default());
                        }
                    }
                    (Some("virtualTable"), "parameter") => {
                        if let Some(table) = table.as_mut() {
                            if table.parameters.len() >= 64 {
                                return Err(CatalogImportError::LimitExceeded);
                            }
                            table.parameters.push(VirtualTableParameter::default());
                        }
                    }
                    _ => {}
                }
                stack.push(name);
                text.clear();
            }
            Event::Text(value) => text.push_str(
                &value
                    .decode()
                    .map_err(|_| CatalogImportError::MalformedXml)?,
            ),
            Event::CData(value) => text.push_str(
                &value
                    .decode()
                    .map_err(|_| CatalogImportError::MalformedXml)?,
            ),
            Event::GeneralRef(reference) => {
                let reference = reference
                    .decode()
                    .map_err(|_| CatalogImportError::MalformedXml)?;
                text.push(
                    decode_xml_reference(reference.as_ref())
                        .ok_or(CatalogImportError::MalformedXml)?,
                );
            }
            Event::End(_) => {
                if text.len() > 64 * 1024 {
                    return Err(CatalogImportError::LimitExceeded);
                }
                let name = stack.pop().ok_or(CatalogImportError::MalformedXml)?;
                let parent = stack.last().map(String::as_str);
                if let Some(table) = table
                    .as_mut()
                    .filter(|_| stack.iter().any(|one| one == "virtualTable"))
                {
                    let value = text.trim().to_owned();
                    match (parent, name.as_str()) {
                        (Some("virtualTable"), "name") => table.name = value,
                        (Some("virtualTable"), "sql") => table.sql = value,
                        (Some("virtualTable"), "escapeSql") => {
                            table.escape_sql = value.eq_ignore_ascii_case("true");
                        }
                        (Some("virtualTable"), "keyColumn") => {
                            table.key_column = Some(value).filter(|key| !key.is_empty());
                        }
                        (Some("geometry"), field) => {
                            if let Some(geometry) = table.geometry.as_mut() {
                                match field {
                                    "name" => geometry.name = value,
                                    "type" => geometry.geometry_type = value,
                                    "srid" => {
                                        geometry.srid = value
                                            .parse::<i64>()
                                            .ok()
                                            .and_then(|srid| u32::try_from(srid).ok())
                                            .filter(|srid| *srid > 0);
                                    }
                                    _ => {}
                                }
                            }
                        }
                        (Some("parameter"), field) => {
                            if let Some(parameter) = table.parameters.last_mut() {
                                match field {
                                    "name" => parameter.name = value,
                                    "defaultValue" => parameter.default_value = Some(value),
                                    "regexpValidator" => {
                                        parameter.regexp_validator =
                                            Some(value).filter(|pattern| !pattern.is_empty());
                                    }
                                    _ => {}
                                }
                            }
                        }
                        _ => {}
                    }
                }
                text.clear();
            }
            Event::Empty(_) | Event::Decl(_) | Event::Comment(_) => {}
            Event::Eof => break,
            Event::PI(_) | Event::DocType(_) => return Err(CatalogImportError::MalformedXml),
        }
    }
    Ok(table.filter(|table| !table.name.is_empty()))
}

fn read_safe_xml(path: &Path, max_bytes: usize) -> Result<Vec<u8>, CatalogImportError> {
    let bytes = read_bounded(path, max_bytes)?;
    let lowercase = bytes.iter().map(u8::to_ascii_lowercase).collect::<Vec<_>>();
    if lowercase.windows(9).any(|window| window == b"<!doctype")
        || lowercase.windows(8).any(|window| window == b"<!entity")
    {
        return Err(CatalogImportError::MalformedXml);
    }
    Ok(bytes)
}

fn captured_leaf_name(stack: &[String]) -> Option<&str> {
    match stack {
        [_, name] => Some(name),
        [_, parent, name] if parent == "defaultStyle" && name == "name" => Some("defaultStyleName"),
        [_, parent, name] if parent == "defaultStyle" && name == "id" => Some("defaultStyleId"),
        _ => None,
    }
}

fn xml_allowlisted_entry(
    path: &Path,
    max_bytes: usize,
    allowed_key: &str,
) -> Result<Option<String>, CatalogImportError> {
    let bytes = read_bounded(path, max_bytes)?;
    let lowercase = bytes.iter().map(u8::to_ascii_lowercase).collect::<Vec<_>>();
    if lowercase.windows(9).any(|window| window == b"<!doctype")
        || lowercase.windows(8).any(|window| window == b"<!entity")
    {
        return Err(CatalogImportError::MalformedXml);
    }
    let mut reader = Reader::from_reader(bytes.as_slice());
    reader.config_mut().trim_text(true);
    let mut depth = 0_usize;
    let mut capture_depth = None;
    let mut captured = String::new();
    let mut result = None;
    loop {
        match reader
            .read_event()
            .map_err(|_| CatalogImportError::MalformedXml)?
        {
            Event::Start(element) => {
                depth = depth
                    .checked_add(1)
                    .ok_or(CatalogImportError::LimitExceeded)?;
                if depth > 32 {
                    return Err(CatalogImportError::LimitExceeded);
                }
                if local_name(element.name().as_ref())? == "entry"
                    && entry_key_matches(&element, reader.decoder(), allowed_key)?
                {
                    if capture_depth.is_some() || result.is_some() {
                        return Err(CatalogImportError::MalformedXml);
                    }
                    capture_depth = Some(depth);
                    captured.clear();
                }
            }
            Event::Text(text) if capture_depth.is_some() => {
                let fragment = text
                    .decode()
                    .map_err(|_| CatalogImportError::MalformedXml)?;
                append_bounded_fragment(&mut captured, fragment.as_ref())?;
            }
            Event::CData(text) if capture_depth.is_some() => {
                let fragment = text
                    .decode()
                    .map_err(|_| CatalogImportError::MalformedXml)?;
                append_bounded_fragment(&mut captured, fragment.as_ref())?;
            }
            Event::GeneralRef(reference) if capture_depth.is_some() => {
                let reference = reference
                    .decode()
                    .map_err(|_| CatalogImportError::MalformedXml)?;
                let fragment = match reference.as_ref() {
                    "amp" => "&",
                    "lt" => "<",
                    "gt" => ">",
                    "apos" => "'",
                    "quot" => "\"",
                    _ => return Err(CatalogImportError::MalformedXml),
                };
                append_bounded_fragment(&mut captured, fragment)?;
            }
            Event::End(_) => {
                if capture_depth == Some(depth) {
                    let value = captured.trim();
                    if !value.is_empty() {
                        result = Some(value.to_owned());
                    }
                    capture_depth = None;
                    captured.clear();
                }
                depth = depth
                    .checked_sub(1)
                    .ok_or(CatalogImportError::MalformedXml)?;
            }
            Event::Decl(_)
            | Event::Comment(_)
            | Event::Text(_)
            | Event::CData(_)
            | Event::GeneralRef(_)
            | Event::Empty(_) => {}
            Event::Eof => break,
            Event::PI(_) | Event::DocType(_) => return Err(CatalogImportError::MalformedXml),
        }
    }
    if depth != 0 || capture_depth.is_some() {
        return Err(CatalogImportError::MalformedXml);
    }
    Ok(result)
}

fn entry_key_matches(
    element: &quick_xml::events::BytesStart<'_>,
    decoder: quick_xml::encoding::Decoder,
    allowed_key: &str,
) -> Result<bool, CatalogImportError> {
    for attribute in element.attributes() {
        let attribute = attribute.map_err(|_| CatalogImportError::MalformedXml)?;
        if local_name(attribute.key.as_ref())? == "key" {
            return attribute
                .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, decoder)
                .map(|value| value.as_ref() == allowed_key)
                .map_err(|_| CatalogImportError::MalformedXml);
        }
    }
    Ok(false)
}

fn append_bounded_fragment(target: &mut String, fragment: &str) -> Result<(), CatalogImportError> {
    if target.len().saturating_add(fragment.len()) > 256 {
        return Err(CatalogImportError::LimitExceeded);
    }
    target.push_str(fragment);
    Ok(())
}

fn append_resource_metadata_fragment(
    target: &mut String,
    fragment: &str,
) -> Result<(), CatalogImportError> {
    if target.len().saturating_add(fragment.len()) > 8192 {
        return Err(CatalogImportError::LimitExceeded);
    }
    target.push_str(fragment);
    Ok(())
}

fn append_leaf_value(
    values: &mut BTreeMap<String, String>,
    name: &str,
    fragment: &str,
) -> Result<(), CatalogImportError> {
    let value = values.entry(name.to_owned()).or_default();
    if value.len().saturating_add(fragment.len()) > 8192 {
        return Err(CatalogImportError::LimitExceeded);
    }
    value.push_str(fragment);
    Ok(())
}

fn read_bounded(path: &Path, max_bytes: usize) -> Result<Vec<u8>, CatalogImportError> {
    let metadata = fs::symlink_metadata(path).map_err(|_| CatalogImportError::ReadFailed)?;
    if !metadata.is_file()
        || metadata.file_type().is_symlink()
        || metadata.len() > u64::try_from(max_bytes).unwrap_or(u64::MAX)
    {
        return Err(CatalogImportError::LimitExceeded);
    }
    fs::read(path).map_err(|_| CatalogImportError::ReadFailed)
}

fn path_components(path: &Path) -> Result<Vec<String>, CatalogImportError> {
    path.components()
        .map(|component| match component {
            std::path::Component::Normal(value) => value
                .to_str()
                .map(str::to_owned)
                .ok_or(CatalogImportError::InvalidName),
            _ => Err(CatalogImportError::InvalidName),
        })
        .collect()
}

fn local_name(name: &[u8]) -> Result<String, CatalogImportError> {
    let name = std::str::from_utf8(name).map_err(|_| CatalogImportError::MalformedXml)?;
    Ok(name.rsplit(':').next().unwrap_or(name).to_owned())
}

fn qualify_name(workspace: &str, name: &str) -> Result<String, CatalogImportError> {
    let qualified = if let Some((prefix, _)) = name.split_once(':') {
        if prefix != workspace || name.matches(':').count() != 1 {
            return Err(CatalogImportError::InvalidName);
        }
        name.to_owned()
    } else {
        format!("{workspace}:{name}")
    };
    if valid_catalog_name(&qualified) {
        Ok(qualified)
    } else {
        Err(CatalogImportError::InvalidName)
    }
}

fn valid_native_identifier(value: &str) -> bool {
    value.chars().count() <= 63
        && value.chars().all(name_character)
        && value.starts_with(|first: char| first == '_' || first.is_alphabetic())
}

fn issue(entry: &tastegeo_config::DataDirEntry, code: &'static str) -> CatalogImportIssue {
    CatalogImportIssue {
        relative_path: entry.relative_path.clone(),
        code: code.into(),
    }
}

#[derive(Debug, Error)]
pub enum CatalogImportError {
    #[error("catalog import stage {stage} failed: {source}")]
    Stage {
        stage: &'static str,
        source: Box<CatalogImportError>,
    },
    #[error(transparent)]
    Analysis(#[from] tastegeo_config::DataDirError),
    #[error(transparent)]
    Catalog(#[from] CatalogError),
    #[error("catalog import root is invalid")]
    InvalidRoot,
    #[error("catalog import size limit is invalid")]
    InvalidLimit,
    #[error("catalog import exceeded a configured limit")]
    LimitExceeded,
    #[error("catalog import file could not be read")]
    ReadFailed,
    #[error("catalog import XML is malformed or unsafe")]
    MalformedXml,
    #[error("catalog import configuration is malformed or unsafe")]
    MalformedConfiguration,
    #[error("catalog import name is invalid")]
    InvalidName,
    #[error("catalog import secret reference could not be created")]
    SecretReference,
}

#[derive(Debug)]
pub struct CatalogSnapshot {
    pub generation: u64,
    pub catalog: Catalog,
}

pub struct CatalogManager {
    active: ArcSwap<CatalogSnapshot>,
    generation: AtomicU64,
}

impl CatalogManager {
    /// Creates a manager after validating the full initial graph.
    ///
    /// # Errors
    ///
    /// Returns an integrity error for an invalid initial catalog.
    pub fn new(catalog: Catalog) -> Result<Self, CatalogError> {
        catalog.validate()?;
        Ok(Self {
            active: ArcSwap::from_pointee(CatalogSnapshot {
                generation: 0,
                catalog,
            }),
            generation: AtomicU64::new(0),
        })
    }

    #[must_use]
    pub fn snapshot(&self) -> Arc<CatalogSnapshot> {
        self.active.load_full()
    }

    /// Validates a replacement graph before one atomic activation.
    ///
    /// # Errors
    ///
    /// Returns an integrity error and preserves the previous snapshot on failure.
    pub fn reload(&self, catalog: Catalog) -> Result<Arc<CatalogSnapshot>, CatalogError> {
        catalog.validate()?;
        let generation = self.generation.fetch_add(1, Ordering::AcqRel) + 1;
        let snapshot = Arc::new(CatalogSnapshot {
            generation,
            catalog,
        });
        self.active.store(Arc::clone(&snapshot));
        Ok(snapshot)
    }
}

#[derive(Debug, Clone, Copy, Error, PartialEq, Eq)]
pub enum CatalogError {
    #[error("catalog key and object name differ for {0}")]
    KeyNameMismatch(&'static str),
    #[error("catalog name is invalid for {0}")]
    InvalidName(&'static str),
    #[error("catalog value is empty: {0}")]
    EmptyValue(&'static str),
    #[error("catalog reference is missing: {0}")]
    MissingReference(&'static str),
    #[error("catalog resource and store kinds differ")]
    ResourceStoreKind,
    #[error("catalog resource metadata is invalid")]
    InvalidResourceMetadata,
    #[error("external service store kind is invalid")]
    ExternalStoreKind,
    #[error("external service endpoint is invalid")]
    InvalidExternalEndpoint,
    #[error("external WMS layer inventory is invalid")]
    InvalidExternalLayerInventory,
    #[error("catalog secret reference is invalid")]
    InvalidSecretReference,
    #[error("layer group must contain at least one layer")]
    EmptyLayerGroup,
    #[error("layer group style count must be zero or match layer count")]
    LayerGroupStyleCount,
    #[error("layer group metadata is invalid")]
    InvalidLayerGroupMetadata,
    #[error("layer style set is invalid")]
    InvalidLayerStyles,
    #[error("WMTS sample dimension configuration is invalid")]
    InvalidWmtsSampleDimensions,
    #[error("WMTS tile grid set is invalid")]
    InvalidTileGridSet,
    #[error("URL check count exceeds the configured limit")]
    UrlCheckLimit,
    #[error("URL check name is invalid")]
    InvalidUrlCheckName,
    #[error("URL check name is duplicated")]
    DuplicateUrlCheckName,
    #[error("URL check description is invalid")]
    InvalidUrlCheckDescription,
    #[error("URL check regex is invalid")]
    InvalidUrlCheckRegex,
}

/// Reads `#RRGGBB` (or `0xRRGGBB`), the form `GeoServer` writes colours in.
#[must_use]
pub fn parse_hex_color(value: &str) -> Option<[u8; 3]> {
    let hex = value
        .strip_prefix('#')
        .or_else(|| value.strip_prefix("0x"))?;
    if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let packed = u32::from_str_radix(hex, 16).ok()?.to_be_bytes();
    Some([packed[1], packed[2], packed[3]])
}

fn store_coverage_parameter(
    parsed: &mut ParsedResourceMetadata,
    value: &str,
) -> Result<(), CatalogImportError> {
    if let Some(key) = parsed.coverage_parameter.take() {
        // A `GeoTIFF` only has the input colour; a mosaic's output colour wins. Empty is unset.
        let output = key == "OutputTransparentColor";
        if (output || key == "InputTransparentColor") && !value.is_empty() {
            let color = parse_hex_color(value).ok_or(CatalogImportError::MalformedXml)?;
            if output || parsed.coverage_output_transparent_color.is_none() {
                parsed.coverage_output_transparent_color = Some(color);
            }
        }
    } else {
        parsed.coverage_parameter = Some(value.to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_hold_letters_of_any_script_but_nothing_an_xml_name_refuses() {
        for name in [
            "서울시",
            "서울시:도로_중심선",
            "道路",
            "Straße-2",
            "2024_지적",
        ] {
            assert!(valid_catalog_name(name), "{name}");
        }
        for name in [
            "도로 1",
            "①구역",
            "도로/1",
            "도로%",
            ":도로",
            "가:나:다",
            "도로\u{200b}",
        ] {
            assert!(!valid_catalog_name(name), "{name}");
        }
        assert!(valid_catalog_name(&"가".repeat(42)));
        assert!(!valid_catalog_name(&"가".repeat(43)));
    }

    #[test]
    fn a_coverage_takes_its_transparent_color_from_either_parameter() {
        let color = |entries: &[(&str, &str)]| {
            let mut parsed = ParsedResourceMetadata::default();
            for (key, value) in entries {
                store_coverage_parameter(&mut parsed, key)?;
                store_coverage_parameter(&mut parsed, value)?;
            }
            Ok::<_, CatalogImportError>(parsed.coverage_output_transparent_color)
        };
        let (input, output) = ("InputTransparentColor", "OutputTransparentColor");
        assert_eq!(
            color(&[(input, "#0a0B0c"), (output, "")]).unwrap(),
            Some([10, 11, 12])
        );
        assert_eq!(
            color(&[(output, "0xffffff"), (input, "#000000")]).unwrap(),
            Some([255; 3])
        );
        assert_eq!(color(&[(output, ""), ("Filter", "#000000")]).unwrap(), None);
        assert!(color(&[(input, "#+00000")]).is_err());
    }

    #[test]
    fn tile_gridsets_validate_and_round_trip() {
        let grid = TileGridSet {
            name: "city-5186".into(),
            epsg: 5186,
            origin_x: -30_000.0,
            origin_y: -60_000.0,
            tiles_wide: 1,
            tiles_high: 1,
            resolution: 2048.0,
            max_level: 12,
        };
        let mut catalog = Catalog::default();
        catalog
            .tile_gridsets
            .insert(grid.name.clone(), grid.clone());
        assert!(catalog.validate().is_ok());
        let text = serde_json::to_string(&catalog).unwrap();
        assert!(text.contains("\"tileGridsets\"") || text.contains("\"tile_gridsets\""));
        assert!(text.contains("\"originX\":-30000.0"));
        assert_eq!(serde_json::from_str::<Catalog>(&text).unwrap(), catalog);
        // Older documents without the field still load.
        let older = serde_json::to_string(&Catalog::default()).unwrap();
        assert!(!older.contains("gridsets"));
        for broken in [
            TileGridSet {
                resolution: 0.0,
                ..grid.clone()
            },
            TileGridSet {
                tiles_wide: 0,
                ..grid.clone()
            },
            TileGridSet {
                max_level: 31,
                ..grid.clone()
            },
            TileGridSet {
                name: "bad name".into(),
                ..grid.clone()
            },
        ] {
            let mut catalog = Catalog::default();
            catalog.tile_gridsets.insert(broken.name.clone(), broken);
            assert_eq!(
                catalog.validate_tile_gridsets(),
                Err(CatalogError::InvalidTileGridSet)
            );
        }
        let mut renamed = Catalog::default();
        renamed.tile_gridsets.insert("other".into(), grid);
        assert!(renamed.validate_tile_gridsets().is_err());
    }

    #[test]
    fn shapefile_import_preserves_explicit_charset_and_timezone() {
        let root = tempfile::tempdir().unwrap();
        let workspace = root.path().join("workspaces/demo");
        std::fs::create_dir_all(workspace.join("shape")).unwrap();
        std::fs::create_dir_all(root.path().join("data")).unwrap();
        std::fs::write(
            workspace.join("workspace.xml"),
            "<workspace><name>demo</name></workspace>",
        )
        .unwrap();
        std::fs::write(
            workspace.join("namespace.xml"),
            "<namespace><prefix>demo</prefix><uri>urn:demo</uri></namespace>",
        )
        .unwrap();
        std::fs::write(root.path().join("data/shape.shp"), []).unwrap();
        std::fs::write(workspace.join("shape/datastore.xml"),
            r#"<dataStore><name>shape</name><type>Shapefile</type><connectionParameters><entry key="url">file:data/shape.shp</entry><entry key="charset">UTF-8</entry><entry key="timezone">UTC</entry></connectionParameters></dataStore>"#).unwrap();
        let imported = import_geoserver_data_dir(root.path(), 65536).unwrap();
        assert_eq!(
            imported.catalog.file_store_options.get("demo:shape"),
            Some(&FileStoreOptions {
                charset: Some("UTF-8".into()),
                timezone: Some("UTC".into()),
                writable: false,
            })
        );
        // Directories written by old GeoServer versions name no store type.
        for (url, imports) in [("file:data/shape.shp", true), ("file:data/none.shp", false)] {
            std::fs::write(workspace.join("shape/datastore.xml"), format!(r#"<dataStore><name>shape</name><connectionParameters><entry key="url">{url}</entry></connectionParameters></dataStore>"#)).unwrap();
            let imported = import_geoserver_data_dir(root.path(), 65536).unwrap();
            assert_eq!(imported.catalog.stores.contains_key("demo:shape"), imports);
        }
    }

    #[test]
    fn file_decoding_options_are_bounded_and_refer_to_vector_files() {
        let mut catalog = valid_catalog("options");
        let options = FileStoreOptions {
            charset: Some("UTF-8".into()),
            timezone: Some("Asia/Seoul".into()),
            writable: false,
        };
        assert!(
            serde_json::to_value(&catalog)
                .unwrap()
                .get("file_store_options")
                .is_none()
        );
        catalog
            .file_store_options
            .insert("storeoptions".into(), options.clone());
        assert!(catalog.validate().is_ok());
        assert_eq!(
            serde_json::from_value::<Catalog>(serde_json::to_value(&catalog).unwrap()).unwrap(),
            catalog
        );
        for bad in [
            String::new(),
            " ".to_owned(),
            "UTF-8\n".to_owned(),
            "x".repeat(129),
        ] {
            catalog
                .file_store_options
                .get_mut("storeoptions")
                .unwrap()
                .charset = Some(bad);
            assert!(catalog.validate().is_err());
        }
        catalog
            .file_store_options
            .insert("storeoptions".into(), options.clone());
        catalog.stores.get_mut("storeoptions").unwrap().endpoint = StoreEndpoint::Database {
            connection: SecretReference::environment("TEST_DB").unwrap(),
        };
        assert!(catalog.validate().is_err());
        catalog.file_store_options.insert("missing".into(), options);
        assert!(catalog.validate().is_err());
    }

    #[test]
    fn write_consent_accepts_exact_shapefile_with_decoding_but_not_directory_or_gpkg_decoding() {
        let mut catalog = valid_catalog("write");
        catalog.stores.get_mut("storewrite").unwrap().endpoint = StoreEndpoint::File {
            root: "data.shp".into(),
        };
        catalog.file_store_options.insert(
            "storewrite".into(),
            FileStoreOptions {
                writable: true,
                charset: Some("windows-1252".into()),
                timezone: Some("Asia/Seoul".into()),
            },
        );
        catalog.validate().unwrap();
        catalog.stores.get_mut("storewrite").unwrap().endpoint = StoreEndpoint::File {
            root: "data.gpkg".into(),
        };
        assert!(catalog.validate().is_err());
        let options = catalog.file_store_options.get_mut("storewrite").unwrap();
        options.charset = None;
        options.timezone = None;
        catalog.validate().unwrap();
        catalog.stores.get_mut("storewrite").unwrap().endpoint = StoreEndpoint::File {
            root: "directory".into(),
        };
        assert!(catalog.validate().is_err());
    }

    fn valid_catalog(suffix: &str) -> Catalog {
        let workspace = format!("ws{suffix}");
        let store = format!("store{suffix}");
        let resource = format!("resource{suffix}");
        let style = format!("style{suffix}");
        let layer = format!("layer{suffix}");
        Catalog {
            workspaces: BTreeMap::from([(
                workspace.clone(),
                Workspace {
                    name: workspace.clone(),
                },
            )]),
            namespaces: BTreeMap::from([(
                workspace.clone(),
                Namespace {
                    prefix: workspace.clone(),
                    uri: format!("urn:{workspace}"),
                    workspace: workspace.clone(),
                },
            )]),
            stores: BTreeMap::from([(
                store.clone(),
                Store {
                    name: store.clone(),
                    workspace,
                    endpoint: StoreEndpoint::File {
                        root: "data".to_owned(),
                    },
                    kind: StoreKind::Vector,
                    native_schema: None,
                    expose_primary_keys: None,
                },
            )]),
            resources: BTreeMap::from([(
                resource.clone(),
                Resource {
                    name: resource.clone(),
                    store,
                    native_crs: Some("EPSG:4326".to_owned()),
                    kind: ResourceKind::Feature,
                    native_name: None,
                },
            )]),
            styles: BTreeMap::from([(
                style.clone(),
                Style {
                    name: style.clone(),
                    title: None,
                    abstract_text: None,
                    source: "style.sld".to_owned(),
                },
            )]),
            layers: BTreeMap::from([(
                layer.clone(),
                Layer {
                    name: layer.clone(),
                    resource,
                    default_style: Some(style.clone()),
                    queryable: true,
                },
            )]),
            layer_groups: BTreeMap::from([(
                format!("group{suffix}"),
                LayerGroup {
                    name: format!("group{suffix}"),
                    title: None,
                    abstract_text: None,
                    mode: LayerGroupMode::Named,
                    layers: vec![layer],
                    styles: vec![Some(style)],
                },
            )]),
            ..Catalog::default()
        }
    }

    #[test]
    fn imports_default_workspace_and_keeps_legacy_catalog_serialization_compatible() {
        let directory = tempfile::tempdir().unwrap();
        let workspaces = directory.path().join("workspaces");
        std::fs::create_dir_all(workspaces.join("ne")).unwrap();
        std::fs::write(
            workspaces.join("ne/workspace.xml"),
            "<workspace><name>ne</name></workspace>",
        )
        .unwrap();
        std::fs::write(
            workspaces.join("default.xml"),
            "<workspace><name>ne</name></workspace>",
        )
        .unwrap();
        let imported = import_geoserver_data_dir(directory.path(), 4096).unwrap();
        assert_eq!(imported.catalog.default_workspace.as_deref(), Some("ne"));
        assert_eq!(imported.issues, [] as [CatalogImportIssue; 0]);
        let mut value = serde_json::to_value(&imported.catalog).unwrap();
        value.as_object_mut().unwrap().remove("default_workspace");
        let legacy: Catalog = serde_json::from_value(value).unwrap();
        assert_eq!(legacy.default_workspace, None);
        assert!(
            serde_json::to_value(legacy)
                .unwrap()
                .get("default_workspace")
                .is_none()
        );
        std::fs::write(
            workspaces.join("default.xml"),
            "<workspace><name>missing</name></workspace>",
        )
        .unwrap();
        let invalid = import_geoserver_data_dir(directory.path(), 4096).unwrap();
        assert_eq!(invalid.catalog.default_workspace, None);
        assert_eq!(invalid.issues.len(), 1);
    }

    #[test]
    fn imports_bounded_wmts_sample_dimension_fixture() {
        let directory = tempfile::tempdir().unwrap();
        let mut catalog = valid_catalog("dimension");
        let layer = catalog.layers.keys().next().unwrap().clone();
        let document = serde_json::json!({
            "schema_version": 1,
            "layers": {
                (layer.clone()): [{
                    "identifier": "TIME",
                    "values": ["2026-01-01", "2026-01-02"],
                    "default": "2026-01-01",
                    "current": true
                }]
            }
        });
        std::fs::write(
            directory.path().join("tastegeo-wmts-dimensions.json"),
            serde_json::to_vec(&document).unwrap(),
        )
        .unwrap();

        import_wmts_sample_dimensions(directory.path(), 4096, &mut catalog).unwrap();
        catalog.validate().unwrap();
        assert_eq!(catalog.wmts_sample_dimensions[&layer][0].identifier, "TIME");

        let dimensions = catalog.wmts_sample_dimensions.get_mut(&layer).unwrap();
        dimensions[0].default = Some("missing".to_owned());
        assert_eq!(
            catalog.validate(),
            Err(CatalogError::InvalidWmtsSampleDimensions)
        );
    }

    #[test]
    fn url_checks_are_bounded_unique_and_fail_closed() {
        let mut configuration = UrlChecksConfiguration {
            enabled: true,
            checks: vec![
                UrlCheck {
                    name: "web".to_owned(),
                    description: Some("approved web endpoint".to_owned()),
                    enabled: true,
                    regex: "https?://example\\.com/.*".to_owned(),
                },
                UrlCheck {
                    name: "disabled".to_owned(),
                    description: None,
                    enabled: false,
                    regex: "file:///data/.*".to_owned(),
                },
            ],
        };
        assert_eq!(configuration.validate(), Ok(()));
        assert!(configuration.confirms("https://example.com/map"));
        assert!(!configuration.confirms("https://example.com.evil/map"));
        assert!(!configuration.confirms("file:///data/map.tif"));
        assert!(!UrlChecksConfiguration::default().confirms("https://example.com"));

        configuration.enabled = false;
        assert!(configuration.confirms("https://unlisted.invalid"));
        configuration.enabled = true;
        configuration.checks[1].name = "web".to_owned();
        assert_eq!(
            configuration.validate(),
            Err(CatalogError::DuplicateUrlCheckName)
        );
        configuration.checks[1].name = "disabled".to_owned();
        configuration.checks[1].regex = "(".to_owned();
        assert_eq!(
            configuration.validate(),
            Err(CatalogError::InvalidUrlCheckRegex)
        );
    }

    #[test]
    fn imports_bounded_url_checks_from_read_only_data_dir_policy() {
        let directory = tempfile::tempdir().unwrap();
        let security = directory.path().join("security");
        fs::create_dir_all(&security).unwrap();
        let source = b"<checks><regex><name>web</name><description>Approved &amp; reviewed</description><regex>https?://example\\.com/.*</regex><enabled>true</enabled></regex><regex><name>disabled-file</name><regex>file:///data/.*</regex><enabled>false</enabled></regex><enabled>true</enabled></checks>";
        let path = security.join("urlchecks.xml");
        fs::write(&path, source).unwrap();

        let imported = import_geoserver_data_dir(directory.path(), 4096).unwrap();
        assert_eq!(imported.catalog.url_checks.checks.len(), 2);
        assert_eq!(
            imported.catalog.url_checks.checks[0].description.as_deref(),
            Some("Approved & reviewed")
        );
        assert!(
            imported
                .catalog
                .url_checks
                .confirms("https://example.com/map")
        );
        assert!(!imported.catalog.url_checks.confirms("file:///data/map.tif"));
        assert_eq!(fs::read(path).unwrap(), source);

        let globally_disabled =
            parse_url_checks_xml(b"<checks><enabled>false</enabled></checks>").unwrap();
        assert!(globally_disabled.confirms("https://unlisted.invalid"));
        let default_enabled = parse_url_checks_xml(
            b"<checks><regex><name>web</name><regex>https://example\\.com</regex></regex></checks>",
        )
        .unwrap();
        assert!(default_enabled.checks[0].enabled);
    }

    #[test]
    fn url_check_import_rejects_unsafe_ambiguous_and_invalid_documents() {
        for invalid in [
            b"<!DOCTYPE checks><checks></checks>".as_slice(),
            b"<checks><unknown/></checks>".as_slice(),
            b"<checks><enabled>true</enabled><enabled>false</enabled></checks>".as_slice(),
            b"<checks><regex><name>web</name><name>other</name><regex>.*</regex></regex></checks>"
                .as_slice(),
            b"<checks><regex><name>web</name><regex>(</regex></regex></checks>".as_slice(),
            b"<checks><regex><name>../escape</name><regex>.*</regex></regex></checks>".as_slice(),
        ] {
            assert!(parse_url_checks_xml(invalid).is_err());
        }
    }

    #[test]
    fn validates_complete_reference_graph() {
        assert!(valid_catalog("one").validate().is_ok());
    }

    #[test]
    fn implicit_vector_default_style_prefers_workspace_then_global_generic() {
        let mut catalog = Catalog::default();
        catalog.styles.insert(
            "generic".into(),
            Style {
                name: "generic".into(),
                title: None,
                abstract_text: None,
                source: "<StyledLayerDescriptor/>".into(),
            },
        );
        assert_eq!(
            resolve_implicit_default_style("demo", &catalog, "generic").as_deref(),
            Some("generic")
        );
        catalog.styles.insert(
            "demo:generic".into(),
            Style {
                name: "demo:generic".into(),
                title: None,
                abstract_text: None,
                source: "<StyledLayerDescriptor/>".into(),
            },
        );
        assert_eq!(
            resolve_implicit_default_style("demo", &catalog, "generic").as_deref(),
            Some("demo:generic")
        );
    }

    #[test]
    fn imports_vector_time_and_elevation_dimensions() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("featuretype.xml");
        fs::write(
            &path,
            br#"<featureType><name>quakes</name><metadata><entry key="cachingEnabled">false</entry><entry key="time"><dimensionInfo><enabled>true</enabled><attribute>obs_date</attribute><endAttribute>end_date</endAttribute><presentation>LIST</presentation></dimensionInfo></entry><entry key="elevation"><dimensionInfo><enabled>false</enabled><attribute>depth</attribute></dimensionInfo></entry></metadata></featureType>"#,
        )
        .unwrap();
        assert_eq!(
            parse_vector_dimensions(&path, 4096).unwrap(),
            [VectorDimension {
                name: "time".into(),
                attribute: "obs_date".into(),
                end_attribute: Some("end_date".into()),
            }],
            "a disabled dimension is skipped"
        );
        let bad = VectorDimension {
            name: "colour".into(),
            attribute: "c".into(),
            end_attribute: None,
        };
        assert!(bad.validate().is_err());
    }

    #[test]
    fn imports_sql_view_feature_types() {
        let directory = tempfile::tempdir().unwrap();
        let workspace = directory.path().join("workspaces/demo");
        fs::create_dir_all(workspace.join("pg/big_cities")).unwrap();
        fs::write(
            workspace.join("workspace.xml"),
            b"<workspace><name>demo</name></workspace>",
        )
        .unwrap();
        fs::write(
            workspace.join("namespace.xml"),
            b"<namespace><prefix>demo</prefix><uri>urn:demo</uri></namespace>",
        )
        .unwrap();
        fs::write(
            workspace.join("pg/datastore.xml"),
            b"<dataStore><name>pg</name><connectionParameters><entry key=\"dbtype\">postgis</entry><entry key=\"schema\">public</entry></connectionParameters></dataStore>",
        )
        .unwrap();
        fs::write(
            workspace.join("pg/big_cities/featuretype.xml"),
            br#"<featureType><name>big_cities</name><nativeName>big_cities</nativeName><srs>EPSG:4326</srs><metadata><entry key="JDBC_VIRTUAL_TABLE"><virtualTable><name>big_cities_view</name><sql>select id, name, geom from cities where population &gt; %low%
and name like 'A%'</sql><escapeSql>false</escapeSql><keyColumn>id</keyColumn><geometry><name>geom</name><type>Point</type><srid>4326</srid></geometry><parameter><name>low</name><defaultValue>1000</defaultValue><regexpValidator>^[\d]+$</regexpValidator></parameter></virtualTable></entry></metadata></featureType>"#,
        )
        .unwrap();
        let imported = import_geoserver_data_dir(directory.path(), 4096).unwrap();
        assert_eq!(imported.issues, [] as [CatalogImportIssue; 0]);
        let resource = &imported.catalog.resources["demo:big_cities"];
        assert_eq!(resource.native_name.as_deref(), Some("big_cities_view"));
        let table = imported.catalog.resource_metadata["demo:big_cities"]
            .virtual_table
            .clone()
            .unwrap();
        assert_eq!(
            table,
            VirtualTable {
                name: "big_cities_view".into(),
                sql:
                    "select id, name, geom from cities where population > %low%\nand name like 'A%'"
                        .into(),
                escape_sql: false,
                key_column: Some("id".into()),
                geometry: Some(VirtualTableGeometry {
                    name: "geom".into(),
                    geometry_type: "Point".into(),
                    srid: Some(4326),
                }),
                parameters: vec![VirtualTableParameter {
                    name: "low".into(),
                    default_value: Some("1000".into()),
                    regexp_validator: Some(r"^[\d]+$".into()),
                }],
            }
        );
        // The definition survives the catalog's own JSON state.
        let json =
            serde_json::to_string(&imported.catalog.resource_metadata["demo:big_cities"]).unwrap();
        let back: ResourceMetadata = serde_json::from_str(&json).unwrap();
        assert_eq!(back.virtual_table, Some(table));
    }

    #[test]
    fn postgis_import_requires_explicit_mapping_for_distinct_endpoints() {
        let directory = tempfile::tempdir().unwrap();
        let workspace = directory.path().join("workspaces/demo");
        fs::create_dir_all(workspace.join("a")).unwrap();
        fs::create_dir_all(workspace.join("b")).unwrap();
        fs::write(
            workspace.join("workspace.xml"),
            b"<workspace><name>demo</name></workspace>",
        )
        .unwrap();
        let xml = |name: &str, reference: &str| {
            format!(
                "<dataStore><name>{name}</name><connectionParameters><entry key=\"dbtype\">postgis</entry><entry key=\"database\">{name}-db</entry>{reference}</connectionParameters></dataStore>"
            )
        };
        fs::write(workspace.join("a/datastore.xml"), xml("a", "")).unwrap();
        fs::write(workspace.join("b/datastore.xml"), xml("b", "")).unwrap();
        let imported = import_geoserver_data_dir(directory.path(), 4096).unwrap();
        assert!(imported.catalog.stores.is_empty());
        assert_eq!(
            imported
                .issues
                .iter()
                .filter(|issue| issue.code == "postgis-connection-mapping-required")
                .count(),
            2
        );
        fs::write(
            workspace.join("b/datastore.xml"),
            xml("b", "<entry key=\"secretReference\">POSTGIS_B_URL</entry>"),
        )
        .unwrap();
        let imported = import_geoserver_data_dir(directory.path(), 4096).unwrap();
        for (store, expected) in [("demo:a", "POSTGIS_URL"), ("demo:b", "POSTGIS_B_URL")] {
            let StoreEndpoint::Database { connection } = &imported.catalog.stores[store].endpoint
            else {
                panic!("Expected a mapped database");
            };
            assert_eq!(connection.variable_name(), Some(expected));
        }
        let json = serde_json::to_string(&imported.catalog).unwrap();
        assert!(!json.contains("a-db") && !json.contains("b-db"));
        fs::write(
            workspace.join("b/datastore.xml"),
            xml(
                "b",
                "<entry key=\"secretReference\">postgres://invalid</entry>",
            ),
        )
        .unwrap();
        let imported = import_geoserver_data_dir(directory.path(), 4096).unwrap();
        assert!(!imported.catalog.stores.contains_key("demo:b"));
        assert!(
            imported
                .issues
                .iter()
                .any(|issue| issue.code == "invalid-store-secret-reference")
        );
    }

    #[test]
    fn imports_bounded_geoserver_workspace_store_feature_and_style() {
        let directory = tempfile::tempdir().unwrap();
        let workspace = directory.path().join("workspaces/demo");
        fs::create_dir_all(workspace.join("pg/roads")).unwrap();
        fs::create_dir_all(workspace.join("raster/elevation")).unwrap();
        fs::create_dir_all(workspace.join("styles")).unwrap();
        write_layer_group_fixtures(directory.path(), &workspace);
        fs::write(
            workspace.join("workspace.xml"),
            b"<workspace><name>demo</name></workspace>",
        )
        .unwrap();
        fs::write(
            workspace.join("namespace.xml"),
            b"<namespace><prefix>demo</prefix><uri>urn:demo</uri></namespace>",
        )
        .unwrap();
        fs::write(
            workspace.join("pg/datastore.xml"),
            b"<dataStore><name>pg</name><connectionParameters><entry key=\"dbtype\">postgisng</entry><entry key=\"schema\">public</entry><entry key=\"passwd\">discard-me</entry></connectionParameters></dataStore>",
        )
        .unwrap();
        fs::write(
            workspace.join("pg/roads/featuretype.xml"),
            b"<featureType><name>roads</name><nativeName>road_table</nativeName><srs>EPSG:4326</srs></featureType>",
        )
        .unwrap();
        fs::write(
            workspace.join("pg/roads/layer.xml"),
            b"<layer><id>layer-roads-id</id><name>roads</name><defaultStyle><id>style-roads-id</id></defaultStyle><styles><style><id>style-alt-id</id></style></styles></layer>",
        )
        .unwrap();
        fs::write(
            workspace.join("styles/roads.sld"),
            b"<StyledLayerDescriptor><NamedLayer><UserStyle><Title>Roads &amp; paths</Title><Abstract>Public transport</Abstract><FeatureTypeStyle><Rule/></FeatureTypeStyle></UserStyle></NamedLayer></StyledLayerDescriptor>",
        )
        .unwrap();
        fs::write(
            workspace.join("styles/roads.xml"),
            b"<style><id>style-roads-id</id><name>roads</name><filename>roads.sld</filename></style>",
        )
        .unwrap();
        write_alternate_style_fixture(&workspace);
        fs::write(
            directory.path().join("elevation.tif"),
            b"synthetic-placeholder",
        )
        .unwrap();
        fs::write(
            workspace.join("raster/coveragestore.xml"),
            b"<coverageStore><name>raster</name><type>GeoTIFF</type><url>file:data/elevation.tif</url></coverageStore>",
        )
        .unwrap();
        fs::write(
            workspace.join("raster/elevation/coverage.xml"),
            b"<coverage><name>elevation</name><nativeName>elevation</nativeName><srs>EPSG:4326</srs></coverage>",
        )
        .unwrap();
        let imported = import_geoserver_data_dir(directory.path(), 4096).unwrap();
        assert_eq!(imported.issues, [] as [CatalogImportIssue; 0]);
        assert!(imported.catalog.workspaces.contains_key("demo"));
        assert!(imported.catalog.stores.contains_key("demo:pg"));
        assert!(imported.catalog.resources.contains_key("demo:roads"));
        assert_eq!(
            imported.catalog.stores["demo:raster"].kind,
            StoreKind::Raster
        );
        assert_eq!(
            imported.catalog.resources["demo:elevation"].kind,
            ResourceKind::Coverage
        );
        assert_eq!(
            imported.catalog.stores["demo:pg"].native_schema.as_deref(),
            Some("public")
        );
        assert_eq!(
            imported.catalog.resources["demo:roads"]
                .native_name
                .as_deref(),
            Some("road_table")
        );
        assert_eq!(
            imported.catalog.layers["demo:roads"]
                .default_style
                .as_deref(),
            Some("demo:roads")
        );
        assert_eq!(
            imported.catalog.layer_styles["demo:roads"],
            ["demo:alternate"]
        );
        assert_imported_style(&imported.catalog);
        assert_imported_layer_group(&imported.catalog);
        assert_eq!(
            imported.catalog.layer_groups["all"].mode,
            LayerGroupMode::Single
        );
        let serialized = serde_json::to_string(&imported).unwrap();
        assert!(!serialized.contains("discard-me"));
        assert!(serialized.contains("env:POSTGIS_URL"));
    }

    #[test]
    fn coverage_endpoint_prefers_existing_literal_data_subdirectory() {
        let directory = tempfile::tempdir().unwrap();
        let nested = directory.path().join("data/elevation.tif");
        fs::create_dir_all(nested.parent().unwrap()).unwrap();
        fs::write(&nested, b"nested").unwrap();
        fs::write(directory.path().join("elevation.tif"), b"fallback").unwrap();

        let StoreEndpoint::File { root } =
            coverage_endpoint(directory.path(), "file:data/elevation.tif", false).unwrap()
        else {
            panic!("expected file endpoint");
        };
        assert_eq!(Path::new(&root), nested.canonicalize().unwrap());

        let mosaic = directory.path().join("mosaic");
        fs::create_dir_all(&mosaic).unwrap();
        fs::write(mosaic.join("index.shp"), b"index").unwrap();
        fs::write(mosaic.join("tile.tif"), b"tile").unwrap();
        let StoreEndpoint::File { root } =
            coverage_endpoint(directory.path(), "file:mosaic/index.shp", true).unwrap()
        else {
            panic!("expected mosaic directory endpoint");
        };
        assert_eq!(Path::new(&root), mosaic.canonicalize().unwrap());

        // Images beside TIFF granules do not count; without TIFF files they are the granules.
        for index in 0..257 {
            fs::write(mosaic.join(format!("{index}.png")), b"tile").unwrap();
        }
        let source = "file:mosaic/index.shp";
        assert!(coverage_endpoint(directory.path(), source, true).is_some());
        fs::remove_file(mosaic.join("tile.tif")).unwrap();
        assert!(coverage_endpoint(directory.path(), source, true).is_none());
        fs::remove_file(mosaic.join("0.png")).unwrap();
        assert!(coverage_endpoint(directory.path(), source, true).is_some());
    }

    fn write_layer_group_fixtures(root: &Path, workspace: &Path) {
        fs::create_dir_all(workspace.join("layergroups")).unwrap();
        fs::create_dir_all(root.join("layergroups")).unwrap();
        fs::write(
            workspace.join("layergroups/transport.xml"),
            b"<layerGroup><name>transport</name><title>Transport &amp; roads</title><abstractTxt>Public roads</abstractTxt><mode>NAMED</mode><publishables><published><id>layer-roads-id</id></published></publishables><styles><style><id>style-roads-id</id></style></styles></layerGroup>",
        )
        .unwrap();
        fs::write(
            root.join("layergroups/all.xml"),
            b"<layerGroup><name>all</name><mode>SINGLE</mode><publishables><published><id>layer-roads-id</id></published></publishables><styles><style/></styles></layerGroup>",
        )
        .unwrap();
    }

    fn write_alternate_style_fixture(workspace: &Path) {
        fs::write(
            workspace.join("styles/alt-file.sld"),
            b"<StyledLayerDescriptor><Rule/></StyledLayerDescriptor>",
        )
        .unwrap();
        fs::write(
            workspace.join("styles/alternate.xml"),
            b"<style><id>style-alt-id</id><name>alternate</name><filename>alt-file.sld</filename></style>",
        )
        .unwrap();
    }

    fn assert_imported_layer_group(catalog: &Catalog) {
        assert_eq!(
            catalog.layer_groups["demo:transport"],
            LayerGroup {
                name: "demo:transport".into(),
                title: Some("Transport & roads".into()),
                abstract_text: Some("Public roads".into()),
                mode: LayerGroupMode::Named,
                layers: vec!["demo:roads".into()],
                styles: vec![Some("demo:roads".into())],
            }
        );
    }

    fn assert_imported_style(catalog: &Catalog) {
        assert_eq!(
            catalog.styles["demo:roads"].title.as_deref(),
            Some("Roads & paths")
        );
        assert_eq!(
            catalog.styles["demo:roads"].abstract_text.as_deref(),
            Some("Public transport")
        );
    }

    #[test]
    fn resolves_vector_file_store_url_only_within_data_directory() {
        let directory = tempfile::tempdir().unwrap();
        let data = directory.path().join("data/vectors");
        fs::create_dir_all(&data).unwrap();
        fs::write(data.join("roads.shp"), b"placeholder").unwrap();
        let endpoint =
            vector_file_endpoint(directory.path(), Some("file:data/vectors/roads.shp")).unwrap();
        assert_eq!(
            endpoint,
            StoreEndpoint::File {
                root: data
                    .join("roads.shp")
                    .canonicalize()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            }
        );
        fs::write(data.join("roads.gpkg"), b"placeholder").unwrap();
        assert_eq!(
            vector_file_endpoint(directory.path(), Some("file:data/vectors/roads.gpkg")).unwrap(),
            StoreEndpoint::File {
                root: data
                    .join("roads.gpkg")
                    .canonicalize()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            }
        );
        fs::write(data.join("unsupported.txt"), b"placeholder").unwrap();
        assert!(
            vector_file_endpoint(directory.path(), Some("file:data/vectors/unsupported.txt"))
                .is_none()
        );
        assert!(vector_file_endpoint(directory.path(), Some("file:data/../outside.shp")).is_none());
        assert!(
            vector_file_endpoint(directory.path(), Some("https://example.test/a.shp")).is_none()
        );
    }

    #[test]
    fn imports_bounded_resource_metadata_and_rejects_partial_bounds() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("featuretype.xml");
        fs::write(
            &path,
            b"<featureType><title>Roads &amp; paths</title><abstract>Public roads</abstract><keywords><string>roads</string><string>transport</string></keywords><nativeBoundingBox><minx>1</minx><miny>2</miny><maxx>3</maxx><maxy>4</maxy><crs>EPSG:4326</crs></nativeBoundingBox><latLonBoundingBox><minx>-1</minx><miny>-2</miny><maxx>5</maxx><maxy>6</maxy><crs>EPSG:4326</crs></latLonBoundingBox><attributes><attribute><name>geom</name><minOccurs>0</minOccurs><maxOccurs>1</maxOccurs><nillable>false</nillable></attribute><attribute><name>label</name><minOccurs>1</minOccurs><maxOccurs>1</maxOccurs><nillable>false</nillable></attribute></attributes><metadataLinks><metadataLink><type>text/html</type><metadataType>other</metadataType><content>https://example.invalid/roads?view=full&amp;safe=true</content><about>ignored</about></metadataLink><metadataLink><type>undef</type><metadataType>other</metadataType><about>ignored</about></metadataLink></metadataLinks></featureType>",
        )
        .unwrap();
        let metadata = parse_resource_metadata(&path, 4096, "fallback").unwrap();
        assert_eq!(metadata.title, "Roads & paths");
        assert_eq!(metadata.keywords, ["roads", "transport"]);
        assert_eq!(
            metadata.metadata_links,
            [MetadataLink {
                mime_type: "text/html".into(),
                metadata_type: "Other".into(),
                location: "https://example.invalid/roads?view=full&safe=true".into(),
            }]
        );
        assert_eq!(metadata.native_bounds.unwrap().max_y, "4");
        assert_eq!(metadata.geographic_bounds.unwrap().min_x, "-1");
        assert_eq!(
            metadata.declared_attributes,
            [
                ResourceAttributeMetadata {
                    name: "geom".into(),
                    min_occurs: 0,
                    max_occurs: 1,
                    nillable: false,
                },
                ResourceAttributeMetadata {
                    name: "label".into(),
                    min_occurs: 1,
                    max_occurs: 1,
                    nillable: false,
                },
            ]
        );

        fs::write(
            &path,
            b"<coverage><title>Elevation</title><nativeBoundingBox><minx>1</minx><miny>2</miny><maxx>3</maxx><maxy>4</maxy><crs class=\"projected\"><null/></crs></nativeBoundingBox></coverage>",
        )
        .unwrap();
        let metadata = parse_resource_metadata(&path, 4096, "fallback").unwrap();
        assert_eq!(metadata.native_bounds.unwrap().crs, None);

        fs::write(
            &path,
            b"<coverage><title>Elevation</title><abstract></abstract></coverage>",
        )
        .unwrap();
        let metadata = parse_resource_metadata(&path, 4096, "fallback").unwrap();
        assert_eq!(metadata.abstract_text.as_deref(), Some(""));

        fs::write(
            &path,
            b"<featureType><title>Roads</title><nativeBoundingBox><minx>1</minx></nativeBoundingBox></featureType>",
        )
        .unwrap();
        assert!(matches!(
            parse_resource_metadata(&path, 4096, "fallback"),
            Err(CatalogImportError::MalformedXml)
        ));

        fs::write(
            &path,
            b"<featureType><title>Roads</title><attributes><attribute><name>geom</name><minOccurs>0</minOccurs><maxOccurs>1</maxOccurs><nillable>false</nillable></attribute><attribute><name>geom</name><minOccurs>0</minOccurs><maxOccurs>1</maxOccurs><nillable>false</nillable></attribute></attributes></featureType>",
        )
        .unwrap();
        assert!(matches!(
            parse_resource_metadata(&path, 4096, "fallback"),
            Err(CatalogImportError::MalformedXml)
        ));

        fs::write(
            &path,
            b"<featureType><title>Roads</title><metadataLinks><metadataLink><type>text/html</type><metadataType>other</metadataType><content>https://user:secret@example.invalid/metadata</content></metadataLink></metadataLinks></featureType>",
        )
        .unwrap();
        assert!(matches!(
            parse_resource_metadata(&path, 4096, "fallback"),
            Err(CatalogImportError::MalformedXml)
        ));
    }

    #[test]
    fn imports_geopackage_database_parameter_within_data_directory() {
        let directory = tempfile::tempdir().unwrap();
        let workspace = directory.path().join("workspaces/demo");
        fs::create_dir_all(workspace.join("package")).unwrap();
        fs::create_dir_all(directory.path().join("data/vectors")).unwrap();
        fs::write(
            workspace.join("workspace.xml"),
            b"<workspace><name>demo</name></workspace>",
        )
        .unwrap();
        fs::write(
            workspace.join("namespace.xml"),
            b"<namespace><prefix>demo</prefix><uri>urn:demo</uri></namespace>",
        )
        .unwrap();
        fs::write(
            directory.path().join("data/vectors/demo.gpkg"),
            b"placeholder",
        )
        .unwrap();
        fs::write(
            workspace.join("package/datastore.xml"),
            b"<dataStore><name>package</name><type>GeoPackage</type><connectionParameters><entry key=\"dbtype\">geopkg</entry><entry key=\"database\">file:data/vectors/demo.gpkg</entry></connectionParameters></dataStore>",
        )
        .unwrap();

        let imported = import_geoserver_data_dir(directory.path(), 4096).unwrap();
        assert_eq!(imported.issues, [] as [CatalogImportIssue; 0]);
        assert_eq!(
            imported.catalog.stores["demo:package"].endpoint,
            StoreEndpoint::File {
                root: directory
                    .path()
                    .join("data/vectors/demo.gpkg")
                    .canonicalize()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            }
        );
    }

    #[test]
    fn imports_postgis_primary_key_visibility_with_original_hidden_default() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("datastore.xml");
        let endpoint = StoreEndpoint::Database {
            connection: SecretReference::environment("POSTGIS_URL").unwrap(),
        };
        for (value, expected) in [
            (None, Some(false)),
            (Some("true"), Some(true)),
            (Some("false"), Some(false)),
        ] {
            let entry = value.map_or_else(String::new, |value| {
                format!("<entry key=\"Expose primary keys\">{value}</entry>")
            });
            fs::write(&path, format!("<dataStore><name>pg</name><type>PostGIS</type><connectionParameters>{entry}</connectionParameters></dataStore>")).unwrap();
            assert_eq!(
                primary_key_exposure(&path, 4096, &endpoint)
                    .unwrap()
                    .unwrap(),
                expected
            );
        }
        fs::write(&path, "<dataStore><connectionParameters><entry key=\"Expose primary keys\">invalid</entry></connectionParameters></dataStore>").unwrap();
        assert!(
            primary_key_exposure(&path, 4096, &endpoint)
                .unwrap()
                .is_err()
        );
    }

    #[test]
    fn imports_and_persists_file_primary_key_visibility_without_changing_old_catalogs() {
        let directory = tempfile::tempdir().unwrap();
        let workspace = directory.path().join("workspaces/demo");
        fs::create_dir_all(workspace.join("file")).unwrap();
        fs::create_dir_all(directory.path().join("data")).unwrap();
        fs::write(directory.path().join("data/sample.gpkg"), b"fixture").unwrap();
        fs::write(
            workspace.join("workspace.xml"),
            "<workspace><name>demo</name></workspace>",
        )
        .unwrap();
        let path = workspace.join("file/datastore.xml");
        for (entry, expected) in [("", None), ("false", Some(false)), ("true", Some(true))] {
            let parameter = if entry.is_empty() {
                String::new()
            } else {
                format!("<entry key=\"Expose primary keys\">{entry}</entry>")
            };
            fs::write(&path, format!("<dataStore><name>file</name><type>GeoPackage</type><connectionParameters><entry key=\"database\">file:data/sample.gpkg</entry>{parameter}</connectionParameters></dataStore>")).unwrap();
            let imported = import_geoserver_data_dir(directory.path(), 4096).unwrap();
            let store = &imported.catalog.stores["demo:file"];
            assert_eq!(store.expose_primary_keys, expected);
            let encoded = serde_json::to_vec(store).unwrap();
            let decoded: Store = serde_json::from_slice(&encoded).unwrap();
            assert_eq!(decoded.expose_primary_keys, expected);
        }
        let old: Store = serde_json::from_str(r#"{"name":"demo:file","workspace":"demo","endpoint":{"kind":"file","root":"safe"},"kind":"vector","native_schema":null}"#).unwrap();
        assert_eq!(old.expose_primary_keys, None);
        fs::write(path, "<dataStore><name>file</name><type>GeoPackage</type><connectionParameters><entry key=\"database\">file:data/sample.gpkg</entry><entry key=\"Expose primary keys\">invalid</entry></connectionParameters></dataStore>").unwrap();
        let imported = import_geoserver_data_dir(directory.path(), 4096).unwrap();
        assert!(!imported.catalog.stores.contains_key("demo:file"));
        assert!(
            imported
                .issues
                .iter()
                .any(|issue| issue.code == "invalid-primary-key-exposure")
        );
    }

    #[test]
    fn data_dir_import_rejects_unsafe_xml() {
        let directory = tempfile::tempdir().unwrap();
        let workspace = directory.path().join("workspaces/demo");
        fs::create_dir_all(&workspace).unwrap();
        fs::write(
            workspace.join("workspace.xml"),
            b"<!DOCTYPE x [<!ENTITY e SYSTEM 'file:///x'>]><workspace><name>&e;</name></workspace>",
        )
        .unwrap();
        assert!(matches!(
            import_geoserver_data_dir(directory.path(), 4096),
            Err(CatalogImportError::MalformedXml)
        ));
    }

    #[test]
    fn imports_only_bounded_global_service_metadata() {
        let directory = tempfile::tempdir().unwrap();
        fs::write(
            directory.path().join("wms.xml"),
            b"<wms><title>Maps&amp;Tiles</title><abstract>Public maps</abstract></wms>",
        )
        .unwrap();
        fs::write(
            directory.path().join("wfs.xml"),
            b"<wfs><title>Feature service</title><abstrct>Public features</abstrct></wfs>",
        )
        .unwrap();
        fs::write(
            directory.path().join("wcs.xml"),
            b"<wcs><title>Coverage service</title><abstract>Public rasters</abstract><keywords><string>WCS &amp; coverage</string><string>raster</string></keywords></wcs>",
        )
        .unwrap();
        fs::write(
            directory.path().join("global.xml"),
            b"<global><settings><contact><contactOrganization>OSGeo&amp;Friends</contactOrganization><contactPerson>Map Operator</contactPerson><contactPosition>Geographer</contactPosition><addressCity>Alexandria</addressCity><addressState>Egypt</addressState><addressCountry>Roman Empire</addressCountry><contactEmail>operator@example.invalid</contactEmail></contact></settings></global>",
        )
        .unwrap();
        let imported = import_geoserver_data_dir(directory.path(), 4096).unwrap();
        assert_eq!(imported.service_metadata["WMS"].title, "Maps&Tiles");
        assert_eq!(
            imported.service_metadata["WMS"].abstract_text,
            "Public maps"
        );
        let provider = imported.catalog.contact.as_ref().unwrap();
        assert_eq!(provider.organization, "OSGeo&Friends");
        assert_eq!(provider.person, "Map Operator");
        assert_eq!(provider.city, "Alexandria");
        assert_eq!(provider.email, "operator@example.invalid");
        assert_eq!(imported.service_metadata["WCS"].title, "Coverage service");
        assert_eq!(
            imported.service_metadata["WCS"].abstract_text,
            "Public rasters"
        );
        assert_eq!(imported.service_metadata["WFS"].title, "Feature service");
        assert_eq!(
            imported.service_metadata["WFS"].abstract_text,
            "Public features"
        );
        assert_eq!(
            imported.service_metadata["WCS"].keywords,
            ["WCS & coverage", "raster"]
        );
        assert_eq!(imported.issues, [] as [CatalogImportIssue; 0]);

        fs::write(
            directory.path().join("wms.xml"),
            format!("<wms><title>{}</title></wms>", "x".repeat(1025)),
        )
        .unwrap();
        let imported = import_geoserver_data_dir(directory.path(), 4096).unwrap();
        assert!(!imported.service_metadata.contains_key("WMS"));
    }

    #[test]
    fn rejects_conflicting_service_abstract_spellings() {
        let directory = tempfile::tempdir().unwrap();
        fs::write(
            directory.path().join("wfs.xml"),
            b"<wfs><title>Feature service</title><abstract>Canonical</abstract><abstrct>Legacy</abstrct></wfs>",
        )
        .unwrap();

        assert!(matches!(
            import_geoserver_data_dir(directory.path(), 4096),
            Err(CatalogImportError::MalformedXml)
        ));
    }

    #[test]
    #[ignore = "requires GEOSERVER_DATA_DIR and imports only an isolated migrated copy"]
    fn integration_imports_migrated_existing_data_dir_deterministically() {
        let source =
            std::env::var_os("GEOSERVER_DATA_DIR").expect("GEOSERVER_DATA_DIR is required");
        let temporary = tempfile::tempdir().unwrap();
        let migrated = temporary.path().join("migrated");
        let report = tastegeo_config::migrate_data_dir(
            Path::new(&source),
            &migrated,
            tastegeo_config::MigrationOptions::default(),
        )
        .unwrap();
        assert_eq!(report.state, tastegeo_config::MigrationState::Complete);
        let first = import_geoserver_data_dir(&migrated, 8 * 1024 * 1024).unwrap();
        let second = import_geoserver_data_dir(&migrated, 8 * 1024 * 1024).unwrap();
        assert_eq!(first, second);
        first.catalog.validate().unwrap();
        for store in first.catalog.stores.values() {
            if let StoreEndpoint::Database { connection } = &store.endpoint {
                assert_eq!(connection.variable_name(), Some("POSTGIS_URL"));
            }
        }
        tastegeo_config::rollback_data_dir_migration(&migrated).unwrap();
        assert!(!migrated.exists());
    }

    #[test]
    #[ignore = "requires an isolated authoritative WFS 1.0 CITE data directory"]
    fn integration_imports_exact_wfs10_cite_catalog() {
        let source = std::env::var_os("TASTEGEO_WFS10_CITE_DATA_DIR")
            .expect("TASTEGEO_WFS10_CITE_DATA_DIR is required");
        let imported = import_geoserver_data_dir(Path::new(&source), 8 * 1024 * 1024).unwrap();
        let expected_stores = ["cdf:cdf", "cgf:cgf"];
        let expected_resources = [
            "cdf:Fifteen",
            "cdf:Nulls",
            "cdf:Other",
            "cdf:Seven",
            "cgf:Lines",
            "cgf:MLines",
            "cgf:MPoints",
            "cgf:MPolygons",
            "cgf:Points",
            "cgf:Polygons",
        ];
        let actual_stores = imported
            .catalog
            .stores
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>();
        let actual_resources = imported
            .catalog
            .resources
            .keys()
            .filter(|name| expected_resources.contains(&name.as_str()))
            .map(String::as_str)
            .collect::<Vec<_>>();
        let issue_codes = imported
            .issues
            .iter()
            .map(|issue| issue.code.as_str())
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(
            actual_stores, expected_stores,
            "issue codes: {issue_codes:?}"
        );
        assert_eq!(actual_resources, expected_resources);
        for store in expected_stores {
            assert_eq!(
                imported.catalog.stores[store].native_schema.as_deref(),
                Some("public")
            );
        }
        imported.catalog.validate().unwrap();
    }

    #[test]
    #[ignore = "requires an isolated authoritative WFS 2.0 CITE data directory"]
    fn integration_imports_wfs20_cite_implicit_generic_styles() {
        let source = std::env::var_os("TASTEGEO_WFS20_CITE_DATA_DIR")
            .expect("TASTEGEO_WFS20_CITE_DATA_DIR is required");
        let imported = import_geoserver_data_dir(Path::new(&source), 8 * 1024 * 1024).unwrap();
        for layer in ["sf:PrimitiveGeoFeature", "sf:AggregateGeoFeature"] {
            assert_eq!(
                imported.catalog.layers[layer].default_style.as_deref(),
                Some("generic"),
                "missing implicit generic style for {layer}"
            );
        }
    }

    #[test]
    fn rejects_missing_layer_resource() {
        let mut catalog = valid_catalog("one");
        catalog.layers.get_mut("layerone").unwrap().resource = "missing".to_owned();
        assert_eq!(
            catalog.validate(),
            Err(CatalogError::MissingReference("layer resource"))
        );
    }

    #[test]
    fn rejects_deserialized_literal_database_secret() {
        let mut catalog = valid_catalog("secret");
        let store = catalog.stores.get_mut("storesecret").unwrap();
        store.endpoint =
            serde_json::from_str(r#"{"kind":"database","connection":"literal-password"}"#).unwrap();

        assert_eq!(
            catalog.validate(),
            Err(CatalogError::InvalidSecretReference)
        );
    }

    #[test]
    fn external_wms_discovery_inventory_is_bounded_unique_and_backward_compatible() {
        let legacy: StoreEndpoint = serde_json::from_str(
            r#"{"kind":"external-wms","capabilities":"https://example.invalid/wms","credential":null}"#,
        )
        .unwrap();
        let StoreEndpoint::ExternalWms {
            discovered_layers,
            disabled_layers,
            ..
        } = legacy
        else {
            unreachable!();
        };
        assert_eq!(discovered_layers, [] as [std::string::String; 0]);
        assert_eq!(disabled_layers, [] as [std::string::String; 0]);

        let mut catalog = Catalog::default();
        catalog.workspaces.insert(
            "demo".to_owned(),
            Workspace {
                name: "demo".to_owned(),
            },
        );
        catalog.stores.insert(
            "demo:remote".to_owned(),
            Store {
                name: "demo:remote".to_owned(),
                workspace: "demo".to_owned(),
                endpoint: StoreEndpoint::ExternalWms {
                    capabilities: "https://example.invalid/wms".to_owned(),
                    credential: None,
                    discovered_layers: vec!["remote:roads".to_owned(), "remote:roads".to_owned()],
                    disabled_layers: Vec::new(),
                },
                kind: StoreKind::Raster,
                native_schema: None,
                expose_primary_keys: None,
            },
        );
        assert_eq!(
            catalog.validate(),
            Err(CatalogError::InvalidExternalLayerInventory)
        );
    }

    #[test]
    fn failed_reload_preserves_previous_catalog() {
        let manager = CatalogManager::new(valid_catalog("one")).unwrap();
        let mut invalid = valid_catalog("two");
        invalid.stores.clear();
        assert!(manager.reload(invalid).is_err());
        assert!(manager.snapshot().catalog.workspaces.contains_key("wsone"));
        assert_eq!(manager.snapshot().generation, 0);
    }

    #[test]
    fn concurrent_readers_only_observe_complete_snapshots() {
        let manager = Arc::new(CatalogManager::new(valid_catalog("one")).unwrap());
        let readers = (0..4)
            .map(|_| {
                let manager = Arc::clone(&manager);
                std::thread::spawn(move || {
                    for _ in 0..500 {
                        manager.snapshot().catalog.validate().unwrap();
                    }
                })
            })
            .collect::<Vec<_>>();
        for index in 0..50 {
            manager.reload(valid_catalog(&format!("x{index}"))).unwrap();
        }
        for reader in readers {
            reader.join().unwrap();
        }
        assert_eq!(manager.snapshot().generation, 50);
    }
}

#[cfg(test)]
mod service_versions_tests;

mod service_settings;

mod contact;
mod modified;
pub use service_settings::ServiceSettings;
