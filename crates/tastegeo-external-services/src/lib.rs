#![doc = "Bounded external WMS and WFS capabilities discovery."]
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use async_trait::async_trait;
use futures_util::{StreamExt, stream};
use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};
use serde::Deserialize;
use serde_json::Value as JsonValue;
use tastegeo_datastore_api::{
    Arithmetic, AttributeDescriptor, AttributeWriteMode, Capabilities, Capability, Comparison,
    CoverageSchema, DataType, DistanceUnit, Feature, FeatureStream, FeatureType, Literal,
    Predicate, Query, QueryContext, RasterBand, RasterChunk, RasterDataType,
    RasterFeatureInfoFormat, RasterFeatureInfoQuery, RasterQuery, RasterStore, RasterStream,
    ResamplingMethod, SortDirection, SpatialRelation, StoreError, StringFunction, Transaction,
    TransactionMode, Value, VectorStore,
};
use tastegeo_outbound_http::{
    OutboundHttpClient, OutboundHttpError, OutboundHttpMetricsHandle, OutboundHttpMetricsSnapshot,
    OutboundTransport, is_outage_status,
};
use thiserror::Error;
use url::Url;

const MAX_CAPABILITIES_BYTES: usize = 4 * 1024 * 1024;
const MAX_XML_DEPTH: usize = 32;
const MAX_XML_NODES: usize = 20_000;
const MAX_ATTRIBUTES: usize = 32;
const MAX_ATTRIBUTE_BYTES: usize = 8_192;
const MAX_LAYERS: usize = 4_096;
const MAX_CRS_PER_LAYER: usize = 256;
const MAX_FORMATS: usize = 128;
const MAX_FEATURE_RESPONSE_BYTES: usize = 16 * 1024 * 1024;
const MAX_GET_FEATURE_URL_BYTES: usize = 8_192;
const MAX_FILTER_DEPTH: usize = 16;
const MAX_FILTER_NODES: usize = 128;
const MAX_FILTER_COORDINATES: usize = 256;
const MAX_FILTER_GEOMETRY_DEPTH: usize = 8;
const MAX_RUNTIME_FEATURE_TYPES: usize = 64;
const MAX_FEATURE_INFO_LAYERS: usize = 64;
const MAX_EXTERNAL_MAP_PIXELS: u64 = 4_194_304;
const MAX_EXTERNAL_MAP_DECODE_BYTES: usize = 16 * 1024 * 1024;
const XML_SCHEMA_NAMESPACE: &str = "http://www.w3.org/2001/XMLSchema";
const GML_NAMESPACES: [&str; 3] = [
    "http://www.opengis.net/gml",
    "http://www.opengis.net/gml/3.2",
    "http://www.opengis.net/gml/3.2.1",
];

#[derive(Debug, Clone, PartialEq)]
pub struct ExternalWmsLayer {
    pub name: String,
    pub title: String,
    pub queryable: bool,
    pub crs: BTreeSet<String>,
    pub bounds: BTreeMap<String, tastegeo_geometry::Envelope>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExternalWmsCapabilities {
    pub version: String,
    pub service_title: Option<String>,
    pub map_formats: BTreeSet<String>,
    pub feature_info_formats: BTreeSet<String>,
    pub layers: Vec<ExternalWmsLayer>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalWfsFeatureType {
    pub name: String,
    pub title: String,
    pub default_crs: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalWfsCapabilities {
    pub version: String,
    pub service_title: Option<String>,
    pub output_formats: BTreeSet<String>,
    pub feature_types: Vec<ExternalWfsFeatureType>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalWfsSchemaSet {
    pub capabilities: ExternalWfsCapabilities,
    pub schemas: BTreeMap<String, FeatureType>,
}

#[derive(Debug, Clone, Copy, Error, PartialEq, Eq)]
pub enum ExternalServiceError {
    #[error("external service request was denied or failed")]
    Request,
    #[error("external service did not answer")]
    Unavailable,
    #[error("external service returned an unsuccessful status")]
    HttpStatus,
    #[error("external service media type is unsupported")]
    MediaType,
    #[error("external service capabilities are invalid or unsupported")]
    InvalidCapabilities,
    #[error("external service capabilities exceed resource limits")]
    ResourceLimit,
    #[error("external service catalog publication failed")]
    CatalogPublication,
}

impl From<OutboundHttpError> for ExternalServiceError {
    fn from(error: OutboundHttpError) -> Self {
        if error.is_outage() {
            Self::Unavailable
        } else {
            Self::Request
        }
    }
}

/// A request for data that brought no response.
const fn request_store_error(error: OutboundHttpError) -> StoreError {
    if error.is_outage() {
        StoreError::Unavailable
    } else {
        StoreError::Backend
    }
}

/// A response that is not the data asked for.
const fn response_store_error(status: u16) -> StoreError {
    if is_outage_status(status) {
        StoreError::Unavailable
    } else {
        StoreError::Backend
    }
}

pub struct ExternalServiceClient<T> {
    http: Arc<OutboundHttpClient<T>>,
}

impl<T: OutboundTransport> ExternalServiceClient<T> {
    #[must_use]
    pub fn new(http: OutboundHttpClient<T>) -> Self {
        Self {
            http: Arc::new(http),
        }
    }

    /// Returns secret-free aggregate outbound counters without endpoint labels.
    #[must_use]
    pub fn metrics_snapshot(&self) -> OutboundHttpMetricsSnapshot {
        self.http.metrics_snapshot()
    }

    /// Returns a read-only metrics handle for ownership by the active server snapshot.
    #[must_use]
    pub fn metrics_handle(&self) -> OutboundHttpMetricsHandle {
        self.http.metrics_handle()
    }

    /// Fetches and validates one WMS capabilities document.
    ///
    /// # Errors
    /// Returns a stable error for outbound-policy, HTTP, media-type, XML, or semantic failure.
    pub async fn fetch_wms<F>(
        &self,
        location: &str,
        url_check: F,
    ) -> Result<ExternalWmsCapabilities, ExternalServiceError>
    where
        F: FnMut(&str) -> bool + Send,
    {
        let response = self.http.get(location, url_check).await?;
        validate_response(
            response.status,
            response.content_type.as_deref(),
            &response.body,
            true,
        )?;
        parse_wms_capabilities(&response.body)
    }

    /// Discovers a WMS runtime profile that can return bounded PNG or JPEG maps.
    ///
    /// # Errors
    /// Rejects services without PNG/JPEG output or without any layer having a supported bounded CRS
    /// extent. A caller selecting a specific layer still validates that layer when constructing
    /// its store, so an unrelated incomplete layer cannot disable the whole remote service.
    pub async fn discover_wms_runtime(
        &self,
        location: &str,
        url_check: Arc<dyn Fn(&str) -> bool + Send + Sync>,
    ) -> Result<ExternalWmsCapabilities, ExternalServiceError> {
        let capabilities = self
            .fetch_wms(location, move |candidate| url_check(candidate))
            .await?;
        if preferred_wms_map_format(&capabilities.map_formats).is_none()
            || !capabilities
                .layers
                .iter()
                .any(|layer| preferred_wms_bounds(&layer.bounds).is_some())
        {
            return Err(ExternalServiceError::InvalidCapabilities);
        }
        Ok(capabilities)
    }

    /// Builds one read-only external WMS raster adapter from discovered layer metadata.
    ///
    /// # Errors
    /// Rejects invalid layer names, versions, endpoints, or missing supported bounds.
    pub fn wms_store(
        &self,
        endpoint: impl Into<String>,
        version: impl Into<String>,
        layer: ExternalWmsLayer,
        capabilities: &ExternalWmsCapabilities,
        url_check: Arc<dyn Fn(&str) -> bool + Send + Sync>,
    ) -> Result<ExternalWmsStore<T>, StoreError> {
        ExternalWmsStore::new_shared(
            Arc::clone(&self.http),
            endpoint,
            version,
            layer,
            capabilities,
            url_check,
        )
    }

    /// Builds one grouped read-only WMS adapter for atomically published sibling layers.
    ///
    /// # Errors
    /// Rejects empty, duplicate, or individually invalid layer profiles.
    pub fn wms_group_store(
        &self,
        endpoint: impl Into<String>,
        version: impl Into<String>,
        layers: Vec<ExternalWmsLayer>,
        capabilities: &ExternalWmsCapabilities,
        url_check: &Arc<dyn Fn(&str) -> bool + Send + Sync>,
    ) -> Result<ExternalWmsGroupStore<T>, StoreError> {
        let endpoint = endpoint.into();
        let version = version.into();
        let mut stores = BTreeMap::new();
        for layer in layers {
            let name = layer.name.clone();
            let store = ExternalWmsStore::new_shared(
                Arc::clone(&self.http),
                endpoint.clone(),
                version.clone(),
                layer,
                capabilities,
                Arc::clone(url_check),
            )?;
            if stores.insert(name, store).is_some() {
                return Err(StoreError::InvalidSchema);
            }
        }
        if stores.is_empty() {
            return Err(StoreError::InvalidSchema);
        }
        Ok(ExternalWmsGroupStore { stores })
    }

    /// Fetches and validates one WFS capabilities document.
    ///
    /// # Errors
    /// Returns a stable error for outbound-policy, HTTP, media-type, XML, or semantic failure.
    pub async fn fetch_wfs<F>(
        &self,
        location: &str,
        url_check: F,
    ) -> Result<ExternalWfsCapabilities, ExternalServiceError>
    where
        F: FnMut(&str) -> bool + Send,
    {
        let response = self.http.get(location, url_check).await?;
        validate_response(
            response.status,
            response.content_type.as_deref(),
            &response.body,
            false,
        )?;
        parse_wfs_capabilities(&response.body)
    }

    /// Fetches and validates one WFS 2.0 `DescribeFeatureType` schema.
    ///
    /// # Errors
    /// Returns a stable error for policy, HTTP, media-type, XSD, type, or CRS failure.
    pub async fn fetch_wfs_schema<F>(
        &self,
        location: &str,
        native_type: &str,
        default_crs: &str,
        url_check: F,
    ) -> Result<FeatureType, ExternalServiceError>
    where
        F: FnMut(&str) -> bool + Send,
    {
        let request = wfs_describe_feature_type_url(location, native_type)?;
        let response = self.http.get(&request, url_check).await?;
        validate_response(
            response.status,
            response.content_type.as_deref(),
            &response.body,
            false,
        )?;
        parse_wfs_feature_type_schema(&response.body, native_type, default_crs)
    }

    /// Discovers a bounded WFS 2.0 `GeoJSON` runtime schema set atomically.
    ///
    /// # Errors
    /// No schema set is returned unless capabilities and every advertised feature schema pass.
    pub async fn discover_wfs_schemas(
        &self,
        location: &str,
        url_check: Arc<dyn Fn(&str) -> bool + Send + Sync>,
    ) -> Result<ExternalWfsSchemaSet, ExternalServiceError> {
        let capabilities = self
            .fetch_wfs(location, {
                let url_check = Arc::clone(&url_check);
                move |candidate| url_check(candidate)
            })
            .await?;
        if capabilities.version != "2.0.0"
            || capabilities.feature_types.len() > MAX_RUNTIME_FEATURE_TYPES
            || !capabilities
                .output_formats
                .iter()
                .any(|format| is_geojson_format(format))
        {
            return Err(ExternalServiceError::InvalidCapabilities);
        }
        let mut schemas = BTreeMap::new();
        for feature_type in &capabilities.feature_types {
            let schema = self
                .fetch_wfs_schema(location, &feature_type.name, &feature_type.default_crs, {
                    let url_check = Arc::clone(&url_check);
                    move |candidate| url_check(candidate)
                })
                .await?;
            if schemas.insert(feature_type.name.clone(), schema).is_some() {
                return Err(ExternalServiceError::InvalidCapabilities);
            }
        }
        Ok(ExternalWfsSchemaSet {
            capabilities,
            schemas,
        })
    }

    /// Builds one runtime adapter from a schema returned by [`Self::discover_wfs_schemas`].
    ///
    /// # Errors
    /// Rejects an invalid endpoint or schema before the adapter is activated.
    pub fn wfs_store(
        &self,
        endpoint: impl Into<String>,
        schema: FeatureType,
        url_check: Arc<dyn Fn(&str) -> bool + Send + Sync>,
    ) -> Result<ExternalWfsStore<T>, StoreError> {
        ExternalWfsStore::new_shared(Arc::clone(&self.http), endpoint, schema, url_check)
    }
}

fn is_geojson_format(format: &str) -> bool {
    matches!(
        format
            .split(';')
            .next()
            .map(str::trim)
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str(),
        "application/json" | "application/geo+json" | "json"
    )
}

fn is_png_format(format: &str) -> bool {
    format
        .split(';')
        .next()
        .map(str::trim)
        .is_some_and(|essence| essence.eq_ignore_ascii_case("image/png"))
}

fn is_jpeg_format(format: &str) -> bool {
    format
        .split(';')
        .next()
        .map(str::trim)
        .is_some_and(|essence| {
            essence.eq_ignore_ascii_case("image/jpeg") || essence.eq_ignore_ascii_case("image/jpg")
        })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExternalWmsMapFormat {
    Png,
    Jpeg,
}

impl ExternalWmsMapFormat {
    const fn media_type(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
        }
    }
}

fn preferred_wms_map_format(formats: &BTreeSet<String>) -> Option<ExternalWmsMapFormat> {
    if formats.iter().any(|format| is_png_format(format)) {
        Some(ExternalWmsMapFormat::Png)
    } else if formats.iter().any(|format| is_jpeg_format(format)) {
        Some(ExternalWmsMapFormat::Jpeg)
    } else {
        None
    }
}

fn wfs_describe_feature_type_url(
    location: &str,
    native_type: &str,
) -> Result<String, ExternalServiceError> {
    if !safe_native_name(native_type) {
        return Err(ExternalServiceError::InvalidCapabilities);
    }
    let mut endpoint = Url::parse(location).map_err(|_| ExternalServiceError::Request)?;
    endpoint.set_query(None);
    endpoint.set_fragment(None);
    endpoint
        .query_pairs_mut()
        .append_pair("service", "WFS")
        .append_pair("version", "2.0.0")
        .append_pair("request", "DescribeFeatureType")
        .append_pair("typeNames", native_type);
    let request: String = endpoint.into();
    if request.len() > MAX_GET_FEATURE_URL_BYTES {
        return Err(ExternalServiceError::ResourceLimit);
    }
    Ok(request)
}

/// Parses a bounded WFS `DescribeFeatureType` XSD into the datastore schema contract.
///
/// # Errors
/// Rejects namespace spoofing, ambiguous declarations, unsupported list/custom types, and
/// inconsistent geometry/CRS metadata.
pub fn parse_wfs_feature_type_schema(
    input: &[u8],
    native_type: &str,
    default_crs: &str,
) -> Result<FeatureType, ExternalServiceError> {
    if !safe_native_name(native_type) {
        return Err(ExternalServiceError::InvalidCapabilities);
    }
    let root = parse_xml(input)?;
    require_node_namespace(&root, &root, XML_SCHEMA_NAMESPACE)?;
    if root.name != "schema" || has_descendant_namespace_declaration(&root) {
        return Err(ExternalServiceError::InvalidCapabilities);
    }
    let target_namespace = required_attribute(&root, "targetNamespace", 2_048)?;
    let local_type = native_type
        .rsplit_once(':')
        .map_or(native_type, |(_, local)| local);
    let declaration = unique_named_child(&root, "element", local_type)?;
    require_node_namespace(&root, declaration, XML_SCHEMA_NAMESPACE)?;
    let declared_type = required_attribute(declaration, "type", 512)?;
    let (type_namespace, complex_type_name) = resolve_qname(&root, &declared_type)?;
    if type_namespace != target_namespace || !safe_local_name(complex_type_name) {
        return Err(ExternalServiceError::InvalidCapabilities);
    }
    let complex_type = unique_named_child(&root, "complexType", complex_type_name)?;
    require_node_namespace(&root, complex_type, XML_SCHEMA_NAMESPACE)?;
    visit(complex_type, &mut |node, _| {
        require_node_namespace(&root, node, XML_SCHEMA_NAMESPACE)
    })?;
    let sequence = unique_descendant(&root, complex_type, "sequence")?;
    let mut attributes = Vec::new();
    let mut geometry_attribute = None;
    let mut names = BTreeSet::new();
    for element in children(sequence, "element") {
        require_node_namespace(&root, element, XML_SCHEMA_NAMESPACE)?;
        if !element.children.is_empty() || attributes.len() >= 1_024 {
            return Err(ExternalServiceError::ResourceLimit);
        }
        let name = required_attribute(element, "name", 256)?;
        if !safe_local_name(&name) || !names.insert(name.clone()) {
            return Err(ExternalServiceError::InvalidCapabilities);
        }
        let maximum = element
            .attributes
            .get("maxOccurs")
            .map_or("1", String::as_str);
        if maximum != "1" {
            return Err(ExternalServiceError::InvalidCapabilities);
        }
        let minimum = parse_occurs(element.attributes.get("minOccurs"), 1)?;
        if minimum > 1 {
            return Err(ExternalServiceError::InvalidCapabilities);
        }
        let nillable = element
            .attributes
            .get("nillable")
            .map(|value| parse_bool(value))
            .transpose()?
            .unwrap_or(false);
        let type_name = required_attribute(element, "type", 512)?;
        let (namespace, local) = resolve_qname(&root, &type_name)?;
        let data_type = schema_data_type(namespace, local)?;
        if matches!(data_type, DataType::Geometry | DataType::Geography)
            && geometry_attribute.replace(name.clone()).is_some()
        {
            return Err(ExternalServiceError::InvalidCapabilities);
        }
        attributes.push(AttributeDescriptor {
            name,
            data_type,
            nullable: minimum == 0 || nillable,
            write_mode: AttributeWriteMode::Required,
        });
    }
    if attributes.is_empty() {
        return Err(ExternalServiceError::InvalidCapabilities);
    }
    let crs = if geometry_attribute.is_some() {
        Some(
            default_crs
                .parse::<tastegeo_crs::CrsId>()
                .map_err(|_| ExternalServiceError::InvalidCapabilities)?,
        )
    } else {
        None
    };
    let schema = FeatureType {
        name: native_type.to_owned(),
        attributes,
        geometry_attribute,
        crs,
    };
    schema
        .validate()
        .map_err(|_| ExternalServiceError::InvalidCapabilities)?;
    Ok(schema)
}

fn has_descendant_namespace_declaration(node: &XmlNode) -> bool {
    node.children
        .iter()
        .any(|child| !child.namespaces.is_empty() || has_descendant_namespace_declaration(child))
}

fn parse_occurs(value: Option<&String>, default: u64) -> Result<u64, ExternalServiceError> {
    value.map_or(Ok(default), |value| {
        value
            .parse::<u64>()
            .map_err(|_| ExternalServiceError::InvalidCapabilities)
    })
}

fn safe_local_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 256
        && name
            .chars()
            .all(|character| character.is_alphanumeric() || matches!(character, '_' | '-'))
}

fn unique_named_child<'a>(
    root: &'a XmlNode,
    name: &str,
    declared_name: &str,
) -> Result<&'a XmlNode, ExternalServiceError> {
    let mut matches = root.children.iter().filter(|child| {
        child.name == name
            && child.attributes.get("name").map(String::as_str) == Some(declared_name)
    });
    let first = matches
        .next()
        .ok_or(ExternalServiceError::InvalidCapabilities)?;
    if matches.next().is_some() {
        return Err(ExternalServiceError::InvalidCapabilities);
    }
    Ok(first)
}

fn unique_descendant<'a>(
    root: &XmlNode,
    node: &'a XmlNode,
    name: &str,
) -> Result<&'a XmlNode, ExternalServiceError> {
    fn collect<'a>(node: &'a XmlNode, name: &str, output: &mut Vec<&'a XmlNode>) {
        if node.name == name {
            output.push(node);
        }
        for child in &node.children {
            collect(child, name, output);
        }
    }
    let mut matches = Vec::new();
    collect(node, name, &mut matches);
    if matches.len() != 1 {
        return Err(ExternalServiceError::InvalidCapabilities);
    }
    require_node_namespace(root, matches[0], XML_SCHEMA_NAMESPACE)?;
    Ok(matches[0])
}

fn require_node_namespace(
    root: &XmlNode,
    node: &XmlNode,
    expected: &str,
) -> Result<(), ExternalServiceError> {
    let prefix = node
        .qualified_name
        .split_once(':')
        .map_or("", |(prefix, _)| prefix);
    (root.namespaces.get(prefix).map(String::as_str) == Some(expected))
        .then_some(())
        .ok_or(ExternalServiceError::InvalidCapabilities)
}

fn resolve_qname<'a>(
    root: &'a XmlNode,
    value: &'a str,
) -> Result<(&'a str, &'a str), ExternalServiceError> {
    let (prefix, local) = value
        .split_once(':')
        .ok_or(ExternalServiceError::InvalidCapabilities)?;
    if !safe_local_name(prefix) || !safe_local_name(local) {
        return Err(ExternalServiceError::InvalidCapabilities);
    }
    let namespace = root
        .namespaces
        .get(prefix)
        .map(String::as_str)
        .ok_or(ExternalServiceError::InvalidCapabilities)?;
    Ok((namespace, local))
}

fn schema_data_type(namespace: &str, local: &str) -> Result<DataType, ExternalServiceError> {
    if namespace == XML_SCHEMA_NAMESPACE {
        return match local {
            "boolean" => Ok(DataType::Boolean),
            "byte" | "short" | "int" | "unsignedByte" | "unsignedShort" => Ok(DataType::Int32),
            "integer" | "long" | "unsignedInt" => Ok(DataType::Int64),
            "float" | "double" => Ok(DataType::Float64),
            "decimal" => Ok(DataType::Decimal),
            "string" | "normalizedString" | "token" | "anyURI" => Ok(DataType::String),
            "date" => Ok(DataType::Date),
            "dateTime" => Ok(DataType::DateTime),
            "base64Binary" | "hexBinary" => Ok(DataType::Binary),
            _ => Err(ExternalServiceError::InvalidCapabilities),
        };
    }
    if GML_NAMESPACES.contains(&namespace)
        && matches!(
            local,
            "GeometryPropertyType"
                | "PointPropertyType"
                | "MultiPointPropertyType"
                | "CurvePropertyType"
                | "LineStringPropertyType"
                | "MultiCurvePropertyType"
                | "MultiLineStringPropertyType"
                | "SurfacePropertyType"
                | "PolygonPropertyType"
                | "MultiSurfacePropertyType"
                | "MultiPolygonPropertyType"
        )
    {
        return Ok(DataType::Geometry);
    }
    Err(ExternalServiceError::InvalidCapabilities)
}

/// A bounded read-only external WMS PNG/JPEG raster adapter.
pub struct ExternalWmsStore<T> {
    http: Arc<OutboundHttpClient<T>>,
    endpoint: String,
    version: String,
    layer: String,
    map_format: ExternalWmsMapFormat,
    feature_info_formats: BTreeSet<String>,
    queryable: bool,
    schema: CoverageSchema,
    url_check: Arc<dyn Fn(&str) -> bool + Send + Sync>,
}

impl<T: OutboundTransport> ExternalWmsStore<T> {
    /// Returns secret-free aggregate outbound counters shared with discovery and sibling routes.
    #[must_use]
    pub fn metrics_snapshot(&self) -> OutboundHttpMetricsSnapshot {
        self.http.metrics_snapshot()
    }

    fn new_shared(
        http: Arc<OutboundHttpClient<T>>,
        endpoint: impl Into<String>,
        version: impl Into<String>,
        layer: ExternalWmsLayer,
        capabilities: &ExternalWmsCapabilities,
        url_check: Arc<dyn Fn(&str) -> bool + Send + Sync>,
    ) -> Result<Self, StoreError> {
        if !safe_native_name(&layer.name) {
            return Err(StoreError::InvalidSchema);
        }
        let endpoint = endpoint.into();
        let parsed = Url::parse(&endpoint).map_err(|_| StoreError::InvalidSchema)?;
        if parsed.scheme() != "https" || parsed.host_str().is_none() {
            return Err(StoreError::InvalidSchema);
        }
        let version = version.into();
        if !matches!(version.as_str(), "1.1.1" | "1.3.0") {
            return Err(StoreError::InvalidSchema);
        }
        let map_format =
            preferred_wms_map_format(&capabilities.map_formats).ok_or(StoreError::InvalidSchema)?;
        let (crs, envelope) =
            preferred_wms_bounds(&layer.bounds).ok_or(StoreError::InvalidSchema)?;
        let schema = CoverageSchema {
            name: layer.name.clone(),
            crs,
            envelope,
            width: 256,
            height: 256,
            bands: ["Red", "Green", "Blue", "Alpha"]
                .into_iter()
                .map(|name| RasterBand {
                    name: name.to_owned(),
                    data_type: RasterDataType::UInt8,
                    no_data: None,
                })
                .collect(),
        };
        schema.validate()?;
        Ok(Self {
            http,
            endpoint,
            version,
            layer: layer.name,
            map_format,
            feature_info_formats: capabilities.feature_info_formats.clone(),
            queryable: layer.queryable,
            schema,
            url_check,
        })
    }

    fn get_map_url(&self, query: &RasterQuery) -> Result<String, StoreError> {
        let mut endpoint = Url::parse(&self.endpoint).map_err(|_| StoreError::Backend)?;
        endpoint.set_query(None);
        endpoint.set_fragment(None);
        let protocol_version = if self.version == "1.3.0" {
            tastegeo_crs::ProtocolVersion(1, 3, 0)
        } else {
            tastegeo_crs::ProtocolVersion(1, 1, 1)
        };
        let order =
            tastegeo_crs::axis_order(tastegeo_crs::OgcProtocol::Wms, protocol_version, query.crs);
        let minimum = order.encode(tastegeo_geometry::Coordinate::xy(
            query.envelope.min_x,
            query.envelope.min_y,
        ));
        let maximum = order.encode(tastegeo_geometry::Coordinate::xy(
            query.envelope.max_x,
            query.envelope.max_y,
        ));
        let bbox = format!("{},{},{},{}", minimum.0, minimum.1, maximum.0, maximum.1);
        {
            let mut parameters = endpoint.query_pairs_mut();
            parameters
                .append_pair("service", "WMS")
                .append_pair("version", &self.version)
                .append_pair("request", "GetMap")
                .append_pair("layers", &self.layer)
                .append_pair("styles", "")
                .append_pair("bbox", &bbox)
                .append_pair("width", &query.width.to_string())
                .append_pair("height", &query.height.to_string())
                .append_pair("format", self.map_format.media_type())
                .append_pair(
                    "transparent",
                    if self.map_format == ExternalWmsMapFormat::Png {
                        "TRUE"
                    } else {
                        "FALSE"
                    },
                );
            if self.version == "1.3.0" {
                parameters.append_pair("crs", &query.crs.canonical());
            } else {
                parameters.append_pair("srs", &query.crs.canonical());
            }
        }
        let request: String = endpoint.into();
        if request.len() > MAX_GET_FEATURE_URL_BYTES {
            return Err(StoreError::InvalidQuery);
        }
        Ok(request)
    }

    fn advertised_feature_info_format(&self, format: RasterFeatureInfoFormat) -> Option<String> {
        self.feature_info_formats.iter().find_map(|advertised| {
            let essence = advertised
                .split(';')
                .next()
                .map(str::trim)
                .unwrap_or_default();
            let matches = match format {
                RasterFeatureInfoFormat::Text => essence.eq_ignore_ascii_case("text/plain"),
                RasterFeatureInfoFormat::Json => {
                    essence.eq_ignore_ascii_case("application/json")
                        || essence.eq_ignore_ascii_case("application/geo+json")
                }
                RasterFeatureInfoFormat::Gml => {
                    essence.eq_ignore_ascii_case("application/vnd.ogc.gml")
                        || essence.eq_ignore_ascii_case("application/gml+xml")
                }
                RasterFeatureInfoFormat::Html => false,
            };
            matches.then(|| advertised.clone())
        })
    }

    fn get_feature_info_url_for_layers(
        &self,
        query: &RasterFeatureInfoQuery,
        info_format: &str,
        layers: &str,
    ) -> Result<String, StoreError> {
        let mut endpoint = Url::parse(&self.endpoint).map_err(|_| StoreError::Backend)?;
        endpoint.set_query(None);
        endpoint.set_fragment(None);
        let protocol_version = if self.version == "1.3.0" {
            tastegeo_crs::ProtocolVersion(1, 3, 0)
        } else {
            tastegeo_crs::ProtocolVersion(1, 1, 1)
        };
        let order =
            tastegeo_crs::axis_order(tastegeo_crs::OgcProtocol::Wms, protocol_version, query.crs);
        let minimum = order.encode(tastegeo_geometry::Coordinate::xy(
            query.envelope.min_x,
            query.envelope.min_y,
        ));
        let maximum = order.encode(tastegeo_geometry::Coordinate::xy(
            query.envelope.max_x,
            query.envelope.max_y,
        ));
        let bbox = format!("{},{},{},{}", minimum.0, minimum.1, maximum.0, maximum.1);
        {
            let mut parameters = endpoint.query_pairs_mut();
            parameters
                .append_pair("service", "WMS")
                .append_pair("version", &self.version)
                .append_pair("request", "GetFeatureInfo")
                .append_pair("layers", layers)
                .append_pair("query_layers", layers)
                .append_pair("styles", "")
                .append_pair("bbox", &bbox)
                .append_pair("width", &query.width.to_string())
                .append_pair("height", &query.height.to_string())
                .append_pair("format", self.map_format.media_type())
                .append_pair("info_format", info_format)
                .append_pair("feature_count", &query.feature_count.to_string())
                .append_pair("buffer", &query.buffer.to_string());
            if !query.property_names.is_empty() {
                parameters.append_pair("propertyname", &query.property_names.join(","));
            }
            if self.version == "1.3.0" {
                parameters
                    .append_pair("crs", &query.crs.canonical())
                    .append_pair("i", &query.pixel_x.to_string())
                    .append_pair("j", &query.pixel_y.to_string());
            } else {
                parameters
                    .append_pair("srs", &query.crs.canonical())
                    .append_pair("x", &query.pixel_x.to_string())
                    .append_pair("y", &query.pixel_y.to_string());
            }
        }
        let request: String = endpoint.into();
        if request.len() > MAX_GET_FEATURE_URL_BYTES {
            return Err(StoreError::InvalidQuery);
        }
        Ok(request)
    }

    async fn execute_map(
        &self,
        context: &QueryContext,
        query: &RasterQuery,
    ) -> Result<Vec<RasterChunk>, StoreError> {
        query.validate(&self.schema, context)?;
        let pixels = u64::from(query.width)
            .checked_mul(u64::from(query.height))
            .ok_or(StoreError::RasterLimitExceeded)?;
        if pixels > MAX_EXTERNAL_MAP_PIXELS {
            return Err(StoreError::RasterLimitExceeded);
        }
        if !matches!(
            query.resampling,
            ResamplingMethod::Nearest
                | ResamplingMethod::NearestGrid
                | ResamplingMethod::NearestWarp
        ) {
            return Err(StoreError::UnsupportedCapability(Capability::Resampling));
        }
        let location = self.get_map_url(query)?;
        let request = self
            .http
            .get_stream(&location, |candidate| (self.url_check)(candidate));
        let response = tokio::select! {
            () = context.cancellation.cancelled() => return Err(StoreError::Cancelled),
            response = request => response.map_err(request_store_error)?,
        };
        let expected_media_type = match self.map_format {
            ExternalWmsMapFormat::Png => {
                is_png_format(response.content_type.as_deref().unwrap_or_default())
            }
            ExternalWmsMapFormat::Jpeg => {
                is_jpeg_format(response.content_type.as_deref().unwrap_or_default())
            }
        };
        if context.cancellation.is_cancelled() || response.status != 200 || !expected_media_type {
            return if context.cancellation.is_cancelled() {
                Err(StoreError::Cancelled)
            } else {
                Err(response_store_error(response.status))
            };
        }
        let body = collect_stream_body(
            context,
            response.body,
            MAX_EXTERNAL_MAP_DECODE_BYTES,
            StoreError::RasterLimitExceeded,
        )
        .await?;
        let rgba = match self.map_format {
            ExternalWmsMapFormat::Png => decode_png_rgba(&body, query.width, query.height)?,
            ExternalWmsMapFormat::Jpeg => decode_jpeg_rgba(&body, query.width, query.height)?,
        };
        query
            .bands
            .iter()
            .map(|&band| {
                let data = rgba
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|pixel| pixel[band])
                    .collect::<Vec<_>>();
                Ok(RasterChunk {
                    x: 0,
                    y: 0,
                    width: query.width,
                    height: query.height,
                    band,
                    data_type: RasterDataType::UInt8,
                    data,
                })
            })
            .collect()
    }

    async fn execute_feature_info(
        &self,
        context: &QueryContext,
        query: &RasterFeatureInfoQuery,
    ) -> Result<Vec<u8>, StoreError> {
        self.execute_feature_info_for_layers(context, query, &self.layer)
            .await
    }

    async fn execute_feature_info_for_layers(
        &self,
        context: &QueryContext,
        query: &RasterFeatureInfoQuery,
        layers: &str,
    ) -> Result<Vec<u8>, StoreError> {
        query.validate(&self.schema, context)?;
        if !self.queryable {
            return Err(StoreError::UnsupportedCapability(
                Capability::RasterFeatureInfo,
            ));
        }
        let info_format = self.advertised_feature_info_format(query.format).ok_or(
            StoreError::UnsupportedCapability(Capability::RasterFeatureInfo),
        )?;
        let location = self.get_feature_info_url_for_layers(query, &info_format, layers)?;
        let request = self
            .http
            .get_stream(&location, |candidate| (self.url_check)(candidate));
        let response = tokio::select! {
            () = context.cancellation.cancelled() => return Err(StoreError::Cancelled),
            response = request => response.map_err(request_store_error)?,
        };
        if response.status != 200
            || !feature_info_media_matches(query.format, response.content_type.as_deref())
        {
            return Err(response_store_error(response.status));
        }
        let body = collect_stream_body(
            context,
            response.body,
            query.max_output_bytes,
            StoreError::RasterLimitExceeded,
        )
        .await?;
        validate_feature_info_body(query.format, &body)?;
        Ok(body)
    }
}

#[async_trait]
impl<T: OutboundTransport> RasterStore for ExternalWmsStore<T> {
    fn capabilities(&self) -> Capabilities {
        let mut capabilities = vec![
            Capability::SchemaDiscovery,
            Capability::RasterWindow,
            Capability::BandSelection,
            Capability::Streaming,
            Capability::Cancellation,
        ];
        if self.queryable
            && [
                RasterFeatureInfoFormat::Text,
                RasterFeatureInfoFormat::Json,
                RasterFeatureInfoFormat::Gml,
            ]
            .into_iter()
            .any(|format| self.advertised_feature_info_format(format).is_some())
        {
            capabilities.push(Capability::RasterFeatureInfo);
        }
        Capabilities::new(capabilities)
    }

    async fn coverage_types(
        &self,
        context: &QueryContext,
    ) -> Result<Vec<CoverageSchema>, StoreError> {
        if context.cancellation.is_cancelled() {
            return Err(StoreError::Cancelled);
        }
        Ok(vec![self.schema.clone()])
    }

    async fn coverage_schema(
        &self,
        context: &QueryContext,
        name: &str,
    ) -> Result<CoverageSchema, StoreError> {
        if context.cancellation.is_cancelled() {
            return Err(StoreError::Cancelled);
        }
        (name == self.schema.name)
            .then(|| self.schema.clone())
            .ok_or(StoreError::TypeNotFound)
    }

    async fn query_raster(
        &self,
        context: &QueryContext,
        query: RasterQuery,
    ) -> Result<RasterStream, StoreError> {
        let chunks = self.execute_map(context, &query).await?;
        Ok(Box::pin(stream::iter(chunks.into_iter().map(Ok))))
    }

    async fn query_feature_info(
        &self,
        context: &QueryContext,
        query: RasterFeatureInfoQuery,
    ) -> Result<Vec<u8>, StoreError> {
        self.execute_feature_info(context, &query).await
    }
}

/// A sibling-layer WMS adapter that preserves upstream multi-layer feature-info semantics.
pub struct ExternalWmsGroupStore<T> {
    stores: BTreeMap<String, ExternalWmsStore<T>>,
}

fn batch_feature_info_context_matches(
    left: &RasterFeatureInfoQuery,
    right: &RasterFeatureInfoQuery,
) -> bool {
    left.envelope == right.envelope
        && left.crs == right.crs
        && left.width == right.width
        && left.height == right.height
        && left.pixel_x == right.pixel_x
        && left.pixel_y == right.pixel_y
        && left.feature_count == right.feature_count
        && left.buffer == right.buffer
        && left.format == right.format
        && left.property_names == right.property_names
        && left.max_output_bytes == right.max_output_bytes
}

#[async_trait]
impl<T: OutboundTransport> RasterStore for ExternalWmsGroupStore<T> {
    fn capabilities(&self) -> Capabilities {
        let Some(first) = self.stores.values().next() else {
            return Capabilities::default();
        };
        let mut shared = first.capabilities().values().clone();
        for store in self.stores.values().skip(1) {
            shared.retain(|capability| store.capabilities().supports(*capability));
        }
        Capabilities::new(shared)
    }

    async fn coverage_types(
        &self,
        context: &QueryContext,
    ) -> Result<Vec<CoverageSchema>, StoreError> {
        if context.cancellation.is_cancelled() {
            return Err(StoreError::Cancelled);
        }
        Ok(self
            .stores
            .values()
            .map(|store| store.schema.clone())
            .collect())
    }

    async fn coverage_schema(
        &self,
        context: &QueryContext,
        name: &str,
    ) -> Result<CoverageSchema, StoreError> {
        if context.cancellation.is_cancelled() {
            return Err(StoreError::Cancelled);
        }
        self.stores
            .get(name)
            .map(|store| store.schema.clone())
            .ok_or(StoreError::TypeNotFound)
    }

    async fn query_raster(
        &self,
        context: &QueryContext,
        query: RasterQuery,
    ) -> Result<RasterStream, StoreError> {
        let store = self
            .stores
            .get(&query.coverage_name)
            .ok_or(StoreError::TypeNotFound)?;
        store.query_raster(context, query).await
    }

    async fn query_feature_info(
        &self,
        context: &QueryContext,
        query: RasterFeatureInfoQuery,
    ) -> Result<Vec<u8>, StoreError> {
        let store = self
            .stores
            .get(&query.coverage_name)
            .ok_or(StoreError::TypeNotFound)?;
        store.query_feature_info(context, query).await
    }

    async fn query_feature_info_batch(
        &self,
        context: &QueryContext,
        queries: Vec<RasterFeatureInfoQuery>,
    ) -> Result<Vec<u8>, StoreError> {
        let first = queries.first().ok_or(StoreError::InvalidQuery)?;
        if queries.len() > MAX_FEATURE_INFO_LAYERS {
            return Err(StoreError::RasterLimitExceeded);
        }
        let mut layers = Vec::with_capacity(queries.len());
        let mut unique = BTreeSet::new();
        let mut advertised_format = None;
        for query in &queries {
            if !batch_feature_info_context_matches(first, query)
                || !unique.insert(query.coverage_name.clone())
            {
                return Err(StoreError::InvalidQuery);
            }
            let store = self
                .stores
                .get(&query.coverage_name)
                .ok_or(StoreError::TypeNotFound)?;
            query.validate(&store.schema, context)?;
            if !store.queryable {
                return Err(StoreError::UnsupportedCapability(
                    Capability::RasterFeatureInfo,
                ));
            }
            let current = store.advertised_feature_info_format(query.format).ok_or(
                StoreError::UnsupportedCapability(Capability::RasterFeatureInfo),
            )?;
            if advertised_format
                .as_ref()
                .is_some_and(|expected| expected != &current)
            {
                return Err(StoreError::UnsupportedCapability(
                    Capability::RasterFeatureInfo,
                ));
            }
            advertised_format.get_or_insert(current);
            layers.push(store.layer.clone());
        }
        let store = self
            .stores
            .get(&first.coverage_name)
            .ok_or(StoreError::TypeNotFound)?;
        store
            .execute_feature_info_for_layers(context, first, &layers.join(","))
            .await
    }
}

fn preferred_wms_bounds(
    bounds: &BTreeMap<String, tastegeo_geometry::Envelope>,
) -> Option<(tastegeo_crs::CrsId, tastegeo_geometry::Envelope)> {
    ["CRS:84", "EPSG:4326", "EPSG:3857", "EPSG:5179", "EPSG:5186"]
        .into_iter()
        .find_map(|identifier| {
            bounds.get(identifier).and_then(|envelope| {
                identifier
                    .parse::<tastegeo_crs::CrsId>()
                    .ok()
                    .map(|crs| (crs, *envelope))
            })
        })
}

fn decode_png_rgba(body: &[u8], width: u32, height: u32) -> Result<Vec<u8>, StoreError> {
    let mut decoder = png::Decoder::new_with_limits(
        std::io::Cursor::new(body),
        png::Limits {
            bytes: MAX_EXTERNAL_MAP_DECODE_BYTES,
        },
    );
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|_| StoreError::Backend)?;
    if reader.info().width != width || reader.info().height != height {
        return Err(StoreError::Backend);
    }
    let output_size = reader.output_buffer_size();
    if output_size == 0 || output_size > MAX_EXTERNAL_MAP_DECODE_BYTES {
        return Err(StoreError::RasterLimitExceeded);
    }
    let mut buffer = vec![0; output_size];
    let frame = reader
        .next_frame(&mut buffer)
        .map_err(|_| StoreError::Backend)?;
    if frame.width != width || frame.height != height || frame.bit_depth != png::BitDepth::Eight {
        return Err(StoreError::Backend);
    }
    let source = buffer
        .get(..frame.buffer_size())
        .ok_or(StoreError::Backend)?;
    let pixels = usize::try_from(width)
        .ok()
        .and_then(|width| {
            usize::try_from(height)
                .ok()
                .and_then(|height| width.checked_mul(height))
        })
        .ok_or(StoreError::RasterLimitExceeded)?;
    let mut rgba = Vec::with_capacity(
        pixels
            .checked_mul(4)
            .ok_or(StoreError::RasterLimitExceeded)?,
    );
    match frame.color_type {
        png::ColorType::Grayscale => {
            for &gray in source {
                rgba.extend_from_slice(&[gray, gray, gray, 255]);
            }
        }
        png::ColorType::GrayscaleAlpha => {
            for pixel in source.as_chunks::<2>().0 {
                rgba.extend_from_slice(&[pixel[0], pixel[0], pixel[0], pixel[1]]);
            }
        }
        png::ColorType::Rgb => {
            for pixel in source.as_chunks::<3>().0 {
                rgba.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
            }
        }
        png::ColorType::Rgba => rgba.extend_from_slice(source),
        png::ColorType::Indexed => return Err(StoreError::Backend),
    }
    if rgba.len() != pixels * 4 {
        return Err(StoreError::Backend);
    }
    Ok(rgba)
}

fn decode_jpeg_rgba(body: &[u8], width: u32, height: u32) -> Result<Vec<u8>, StoreError> {
    if body.len() < 4 || body[..2] != [0xff, 0xd8] || body[body.len() - 2..] != [0xff, 0xd9] {
        return Err(StoreError::Backend);
    }
    let pixels = usize::try_from(width)
        .ok()
        .and_then(|width| {
            usize::try_from(height)
                .ok()
                .and_then(|height| width.checked_mul(height))
        })
        .ok_or(StoreError::RasterLimitExceeded)?;
    let rgba_size = pixels
        .checked_mul(4)
        .ok_or(StoreError::RasterLimitExceeded)?;
    if rgba_size == 0 || rgba_size > MAX_EXTERNAL_MAP_DECODE_BYTES {
        return Err(StoreError::RasterLimitExceeded);
    }
    let mut decoder = zune_jpeg::JpegDecoder::new(std::io::Cursor::new(body));
    let options = decoder
        .options()
        .set_max_width(usize::try_from(width).map_err(|_| StoreError::RasterLimitExceeded)?)
        .set_max_height(usize::try_from(height).map_err(|_| StoreError::RasterLimitExceeded)?);
    decoder.set_options(options);
    let rgb = decoder.decode().map_err(|_| StoreError::Backend)?;
    let info = decoder.info().ok_or(StoreError::Backend)?;
    if u32::from(info.width) != width
        || u32::from(info.height) != height
        || rgb.len()
            != pixels
                .checked_mul(3)
                .ok_or(StoreError::RasterLimitExceeded)?
    {
        return Err(StoreError::Backend);
    }
    let mut rgba = Vec::with_capacity(rgba_size);
    for pixel in rgb.as_chunks::<3>().0 {
        rgba.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
    }
    Ok(rgba)
}

fn feature_info_media_matches(format: RasterFeatureInfoFormat, content_type: Option<&str>) -> bool {
    let essence = content_type
        .and_then(|value| value.split(';').next())
        .map(str::trim)
        .unwrap_or_default();
    match format {
        RasterFeatureInfoFormat::Text => essence.eq_ignore_ascii_case("text/plain"),
        RasterFeatureInfoFormat::Json => {
            essence.eq_ignore_ascii_case("application/json")
                || essence.eq_ignore_ascii_case("application/geo+json")
        }
        RasterFeatureInfoFormat::Gml => {
            essence.eq_ignore_ascii_case("application/vnd.ogc.gml")
                || essence.eq_ignore_ascii_case("application/gml+xml")
        }
        RasterFeatureInfoFormat::Html => false,
    }
}

fn validate_feature_info_body(
    format: RasterFeatureInfoFormat,
    body: &[u8],
) -> Result<(), StoreError> {
    if body.is_empty() {
        return Err(StoreError::Backend);
    }
    match format {
        RasterFeatureInfoFormat::Text => {
            let text = std::str::from_utf8(body).map_err(|_| StoreError::Backend)?;
            if text.chars().any(|character| character == '\0') {
                return Err(StoreError::Backend);
            }
        }
        RasterFeatureInfoFormat::Json => {
            serde_json::from_slice::<JsonValue>(body).map_err(|_| StoreError::Backend)?;
        }
        RasterFeatureInfoFormat::Gml => {
            parse_xml(body).map_err(|_| StoreError::Backend)?;
        }
        RasterFeatureInfoFormat::Html => {
            return Err(StoreError::UnsupportedCapability(
                Capability::RasterFeatureInfo,
            ));
        }
    }
    Ok(())
}

/// A bounded read-only WFS 2.0 `GeoJSON` adapter.
///
/// The schema is supplied by a separately validated discovery/configuration step. The adapter
/// intentionally advertises only the query operations that are lowered without semantic loss.
pub struct ExternalWfsStore<T> {
    http: Arc<OutboundHttpClient<T>>,
    endpoint: String,
    schema: FeatureType,
    url_check: Arc<dyn Fn(&str) -> bool + Send + Sync>,
}

impl<T: OutboundTransport> ExternalWfsStore<T> {
    /// Returns secret-free aggregate outbound counters shared with discovery and sibling routes.
    #[must_use]
    pub fn metrics_snapshot(&self) -> OutboundHttpMetricsSnapshot {
        self.http.metrics_snapshot()
    }

    /// Creates a read-only WFS 2.0 store with one native feature type.
    ///
    /// # Errors
    /// Rejects invalid schemas, unsafe type names, or malformed endpoint URLs before activation.
    pub fn new(
        http: OutboundHttpClient<T>,
        endpoint: impl Into<String>,
        schema: FeatureType,
        url_check: Arc<dyn Fn(&str) -> bool + Send + Sync>,
    ) -> Result<Self, StoreError> {
        Self::new_shared(Arc::new(http), endpoint, schema, url_check)
    }

    fn new_shared(
        http: Arc<OutboundHttpClient<T>>,
        endpoint: impl Into<String>,
        schema: FeatureType,
        url_check: Arc<dyn Fn(&str) -> bool + Send + Sync>,
    ) -> Result<Self, StoreError> {
        schema.validate()?;
        if !safe_native_name(&schema.name) {
            return Err(StoreError::InvalidSchema);
        }
        let endpoint = endpoint.into();
        let parsed = Url::parse(&endpoint).map_err(|_| StoreError::InvalidSchema)?;
        if parsed.scheme() != "https" || parsed.host_str().is_none() {
            return Err(StoreError::InvalidSchema);
        }
        Ok(Self {
            http,
            endpoint,
            schema,
            url_check,
        })
    }

    fn get_feature_url(&self, query: &Query, count: u64) -> Result<String, StoreError> {
        let mut endpoint = Url::parse(&self.endpoint).map_err(|_| StoreError::Backend)?;
        endpoint.set_query(None);
        endpoint.set_fragment(None);
        {
            let mut parameters = endpoint.query_pairs_mut();
            parameters
                .append_pair("service", "WFS")
                .append_pair("version", "2.0.0")
                .append_pair("request", "GetFeature")
                .append_pair("typeNames", &query.type_name)
                .append_pair("outputFormat", "application/json")
                .append_pair("startIndex", &query.offset.to_string())
                .append_pair("count", &count.to_string());
            if let Some(properties) = &query.properties {
                parameters.append_pair("propertyName", &properties.join(","));
            }
            if query.predicate.is_none()
                && let Some((envelope, bbox_crs)) = query.bbox
            {
                let order = tastegeo_crs::axis_order(
                    tastegeo_crs::OgcProtocol::Wfs,
                    tastegeo_crs::ProtocolVersion(2, 0, 0),
                    bbox_crs,
                );
                let lower = order.encode(tastegeo_geometry::Coordinate::xy(
                    envelope.min_x,
                    envelope.min_y,
                ));
                let upper = order.encode(tastegeo_geometry::Coordinate::xy(
                    envelope.max_x,
                    envelope.max_y,
                ));
                parameters.append_pair(
                    "bbox",
                    &format!(
                        "{},{},{},{},{}",
                        lower.0,
                        lower.1,
                        upper.0,
                        upper.1,
                        bbox_crs.canonical()
                    ),
                );
            }
            if !query.sort.is_empty() {
                let sort_by = query
                    .sort
                    .iter()
                    .map(|sort| {
                        let direction = match sort.direction {
                            SortDirection::Ascending => 'A',
                            SortDirection::Descending => 'D',
                        };
                        format!("{}+{direction}", sort.property)
                    })
                    .collect::<Vec<_>>()
                    .join(",");
                parameters.append_pair("sortBy", &sort_by);
            }
            let combined_predicate = match (&query.predicate, query.bbox) {
                (Some(predicate), Some((envelope, crs))) => {
                    let property = self
                        .schema
                        .geometry_attribute
                        .clone()
                        .ok_or(StoreError::InvalidQuery)?;
                    let bbox = Predicate::Bbox {
                        property,
                        envelope,
                        crs,
                    };
                    Some(if matches!(predicate, Predicate::Include) {
                        bbox
                    } else {
                        Predicate::And(vec![predicate.clone(), bbox])
                    })
                }
                _ => None,
            };
            if let Some(predicate) = combined_predicate.as_ref().or(query.predicate.as_ref())
                && let Some(filter) = serialize_fes_filter(predicate)?
            {
                parameters.append_pair("filter", &filter);
            }
        }
        let request: String = endpoint.into();
        if request.len() > MAX_GET_FEATURE_URL_BYTES {
            return Err(StoreError::InvalidQuery);
        }
        Ok(request)
    }

    async fn execute(
        &self,
        context: &QueryContext,
        query: Query,
    ) -> Result<Vec<Feature>, StoreError> {
        query.negotiate(&self.capabilities())?;
        query.validate(&self.schema)?;
        let requested = query.limit.unwrap_or(context.max_features);
        if requested > context.max_features {
            return Err(StoreError::FeatureLimitExceeded);
        }
        let location = self.get_feature_url(&query, requested)?;
        let request = self
            .http
            .get_stream(&location, |candidate| (self.url_check)(candidate));
        let response = tokio::select! {
            () = context.cancellation.cancelled() => return Err(StoreError::Cancelled),
            response = request => response.map_err(request_store_error)?,
        };
        if context.cancellation.is_cancelled() {
            return Err(StoreError::Cancelled);
        }
        if response.status != 200 || !is_geojson_media_type(response.content_type.as_deref()) {
            return Err(response_store_error(response.status));
        }
        let body = collect_stream_body(
            context,
            response.body,
            MAX_FEATURE_RESPONSE_BYTES,
            StoreError::FeatureLimitExceeded,
        )
        .await?;
        if body.is_empty() {
            return Err(StoreError::Backend);
        }
        decode_feature_collection(&body, &self.schema, query.properties.as_deref(), requested)
    }
}

fn serialize_fes_filter(predicate: &Predicate) -> Result<Option<String>, StoreError> {
    if matches!(predicate, Predicate::Include) {
        return Ok(None);
    }
    let mut output = String::from(
        r#"<fes:Filter xmlns:fes="http://www.opengis.net/fes/2.0" xmlns:gml="http://www.opengis.net/gml/3.2">"#,
    );
    let mut nodes = 0_usize;
    write_fes_predicate(&mut output, predicate, 0, &mut nodes)?;
    output.push_str("</fes:Filter>");
    Ok(Some(output))
}

fn write_fes_predicate(
    output: &mut String,
    predicate: &Predicate,
    depth: usize,
    nodes: &mut usize,
) -> Result<(), StoreError> {
    if depth >= MAX_FILTER_DEPTH {
        return Err(StoreError::InvalidQuery);
    }
    *nodes = nodes.checked_add(1).ok_or(StoreError::InvalidQuery)?;
    if *nodes > MAX_FILTER_NODES {
        return Err(StoreError::InvalidQuery);
    }
    match predicate {
        Predicate::ResourceId(id) => {
            output.push_str("<fes:ResourceId rid=\"");
            push_xml_escaped(output, id);
            output.push_str("\"/>");
        }
        Predicate::Compare {
            property,
            operator,
            literal,
        } => write_fes_comparison(output, property, *operator, literal),
        Predicate::ArithmeticCompare {
            property,
            arithmetic,
            operand,
            comparison,
            target,
        } => write_fes_arithmetic_comparison(
            output,
            property,
            *arithmetic,
            operand,
            *comparison,
            target,
        ),
        Predicate::FunctionCompare {
            property,
            function,
            comparison,
            literal,
        } => write_fes_function_comparison(output, property, *function, *comparison, literal),
        Predicate::Between {
            property,
            lower,
            upper,
        } => {
            output.push_str("<fes:PropertyIsBetween>");
            write_fes_property(output, property);
            output.push_str("<fes:LowerBoundary>");
            write_fes_literal(output, lower);
            output.push_str("</fes:LowerBoundary><fes:UpperBoundary>");
            write_fes_literal(output, upper);
            output.push_str("</fes:UpperBoundary></fes:PropertyIsBetween>");
        }
        Predicate::Like {
            property,
            pattern,
            case_sensitive,
        } => write_fes_like(output, property, pattern, *case_sensitive),
        Predicate::IsNull { property } => {
            output.push_str("<fes:PropertyIsNull>");
            write_fes_property(output, property);
            output.push_str("</fes:PropertyIsNull>");
        }
        Predicate::Bbox {
            property,
            envelope,
            crs,
        } => write_fes_bbox(output, property, *envelope, *crs)?,
        Predicate::Spatial {
            property,
            relation,
            geometry,
            crs,
        } => write_fes_spatial(output, property, *relation, geometry, *crs)?,
        Predicate::Distance {
            property,
            within,
            geometry,
            crs,
            distance,
            unit,
        } => write_fes_distance(output, property, *within, geometry, *crs, *distance, *unit)?,
        Predicate::Expression(expression) => expression.write_filter_xml(output, "fes")?,
        Predicate::And(children) | Predicate::Or(children) => {
            write_fes_logical(output, predicate, children, depth, nodes)?;
        }
        Predicate::Not(child)
            if !matches!(child.as_ref(), Predicate::Include | Predicate::Exclude) =>
        {
            output.push_str("<fes:Not>");
            write_fes_predicate(output, child, depth + 1, nodes)?;
            output.push_str("</fes:Not>");
        }
        Predicate::Include | Predicate::Exclude | Predicate::Not(_) => {
            return Err(StoreError::InvalidQuery);
        }
    }
    Ok(())
}

fn write_fes_logical(
    output: &mut String,
    predicate: &Predicate,
    children: &[Predicate],
    depth: usize,
    nodes: &mut usize,
) -> Result<(), StoreError> {
    if children.is_empty()
        || children
            .iter()
            .any(|child| matches!(child, Predicate::Include | Predicate::Exclude))
    {
        return Err(StoreError::InvalidQuery);
    }
    let element = if matches!(predicate, Predicate::And(_)) {
        "And"
    } else {
        "Or"
    };
    write_fes_start(output, element);
    for child in children {
        write_fes_predicate(output, child, depth + 1, nodes)?;
    }
    write_fes_end(output, element);
    Ok(())
}

fn write_fes_like(output: &mut String, property: &str, pattern: &str, case_sensitive: bool) {
    output.push_str(
        "<fes:PropertyIsLike wildCard=\"%\" singleChar=\"_\" escapeChar=\"\\\" matchCase=\"",
    );
    output.push_str(if case_sensitive { "true" } else { "false" });
    output.push_str("\">");
    write_fes_property(output, property);
    output.push_str("<fes:Literal>");
    push_xml_escaped(output, pattern);
    output.push_str("</fes:Literal></fes:PropertyIsLike>");
}

fn write_fes_spatial(
    output: &mut String,
    property: &str,
    relation: SpatialRelation,
    geometry: &tastegeo_geometry::Geometry,
    crs_id: tastegeo_crs::CrsId,
) -> Result<(), StoreError> {
    validate_gml_geometry(geometry)?;
    let element = match relation {
        SpatialRelation::Intersects => "Intersects",
        SpatialRelation::Disjoint => "Disjoint",
        SpatialRelation::Within => "Within",
        SpatialRelation::Contains => "Contains",
        SpatialRelation::Touches => "Touches",
        SpatialRelation::Crosses => "Crosses",
        SpatialRelation::Overlaps => "Overlaps",
        SpatialRelation::Equals => "Equals",
    };
    write_fes_geometry_operation(output, property, element, geometry, crs_id)
}

fn write_fes_distance(
    output: &mut String,
    property: &str,
    within: bool,
    geometry: &tastegeo_geometry::Geometry,
    crs_id: tastegeo_crs::CrsId,
    distance: f64,
    unit: DistanceUnit,
) -> Result<(), StoreError> {
    validate_gml_geometry(geometry)?;
    if !distance.is_finite() || distance < 0.0 {
        return Err(StoreError::InvalidQuery);
    }
    let element = if within { "DWithin" } else { "Beyond" };
    output.push_str("<fes:");
    output.push_str(element);
    output.push('>');
    write_fes_property(output, property);
    write_gml_geometry(output, geometry, crs_id, 0)?;
    output.push_str("<fes:Distance uom=\"");
    output.push_str(match unit {
        DistanceUnit::Crs => "crs",
        DistanceUnit::Degree => "deg",
        DistanceUnit::Metre => "m",
        DistanceUnit::Kilometre => "km",
        DistanceUnit::Foot => "ft",
    });
    output.push_str("\">");
    output.push_str(&distance.to_string());
    output.push_str("</fes:Distance></fes:");
    output.push_str(element);
    output.push('>');
    Ok(())
}

fn validate_gml_geometry(geometry: &tastegeo_geometry::Geometry) -> Result<(), StoreError> {
    geometry
        .validate(tastegeo_geometry::GeometryLimits {
            max_input_bytes: 64 * 1024,
            max_coordinates: MAX_FILTER_COORDINATES,
            max_collection_depth: MAX_FILTER_GEOMETRY_DEPTH,
        })
        .map_err(|_| StoreError::InvalidQuery)?;
    if geometry.coordinate_count() == 0 || !geometry_is_xy(geometry) {
        return Err(StoreError::InvalidQuery);
    }
    Ok(())
}

fn write_fes_geometry_operation(
    output: &mut String,
    property: &str,
    element: &str,
    geometry: &tastegeo_geometry::Geometry,
    crs_id: tastegeo_crs::CrsId,
) -> Result<(), StoreError> {
    output.push_str("<fes:");
    output.push_str(element);
    output.push('>');
    write_fes_property(output, property);
    write_gml_geometry(output, geometry, crs_id, 0)?;
    output.push_str("</fes:");
    output.push_str(element);
    output.push('>');
    Ok(())
}

fn geometry_is_xy(geometry: &tastegeo_geometry::Geometry) -> bool {
    use tastegeo_geometry::Geometry;
    match geometry {
        Geometry::Point(coordinate) => coordinate.is_some_and(|value| value.z.is_none()),
        Geometry::LineString(line) => line.iter().all(|value| value.z.is_none()),
        Geometry::Polygon(polygon) => polygon.iter().flatten().all(|value| value.z.is_none()),
        Geometry::MultiPoint(points) => points
            .iter()
            .all(|value| value.is_some_and(|value| value.z.is_none())),
        Geometry::MultiLineString(lines) => lines.iter().flatten().all(|value| value.z.is_none()),
        Geometry::MultiPolygon(polygons) => polygons
            .iter()
            .flatten()
            .flatten()
            .all(|value| value.z.is_none()),
        Geometry::GeometryCollection(geometries) => {
            !geometries.is_empty() && geometries.iter().all(geometry_is_xy)
        }
    }
}

fn write_gml_geometry(
    output: &mut String,
    geometry: &tastegeo_geometry::Geometry,
    crs_id: tastegeo_crs::CrsId,
    depth: usize,
) -> Result<(), StoreError> {
    use tastegeo_geometry::Geometry;
    if depth >= MAX_FILTER_GEOMETRY_DEPTH {
        return Err(StoreError::InvalidQuery);
    }
    match geometry {
        Geometry::Point(Some(coordinate)) => {
            write_gml_start(output, "Point", crs_id);
            output.push_str("<gml:pos>");
            write_gml_coordinate(output, *coordinate, crs_id);
            output.push_str("</gml:pos></gml:Point>");
        }
        Geometry::LineString(line) => write_gml_line(output, "LineString", line, crs_id),
        Geometry::Polygon(polygon) => write_gml_polygon(output, polygon, crs_id),
        Geometry::MultiPoint(points) => {
            let members = points
                .iter()
                .map(|point| {
                    point
                        .map(|coordinate| Geometry::Point(Some(coordinate)))
                        .ok_or(StoreError::InvalidQuery)
                })
                .collect::<Result<Vec<_>, _>>()?;
            write_gml_collection(output, "MultiPoint", "pointMember", &members, crs_id, depth)?;
        }
        Geometry::MultiLineString(lines) => {
            let members = lines
                .iter()
                .cloned()
                .map(Geometry::LineString)
                .collect::<Vec<_>>();
            write_gml_collection(output, "MultiCurve", "curveMember", &members, crs_id, depth)?;
        }
        Geometry::MultiPolygon(polygons) => {
            let members = polygons
                .iter()
                .cloned()
                .map(Geometry::Polygon)
                .collect::<Vec<_>>();
            write_gml_collection(
                output,
                "MultiSurface",
                "surfaceMember",
                &members,
                crs_id,
                depth,
            )?;
        }
        Geometry::GeometryCollection(geometries) if !geometries.is_empty() => {
            write_gml_collection(
                output,
                "MultiGeometry",
                "geometryMember",
                geometries,
                crs_id,
                depth,
            )?;
        }
        Geometry::Point(None) | Geometry::GeometryCollection(_) => {
            return Err(StoreError::InvalidQuery);
        }
    }
    Ok(())
}

fn write_gml_start(output: &mut String, element: &str, crs_id: tastegeo_crs::CrsId) {
    output.push_str("<gml:");
    output.push_str(element);
    output.push_str(" srsName=\"");
    push_xml_escaped(output, &crs_id.canonical());
    output.push_str("\">");
}

fn write_gml_line(
    output: &mut String,
    element: &str,
    line: &[tastegeo_geometry::Coordinate],
    crs_id: tastegeo_crs::CrsId,
) {
    write_gml_start(output, element, crs_id);
    output.push_str("<gml:posList>");
    write_gml_coordinates(output, line, crs_id);
    output.push_str("</gml:posList></gml:");
    output.push_str(element);
    output.push('>');
}

fn write_gml_polygon(
    output: &mut String,
    polygon: &tastegeo_geometry::Polygon,
    crs_id: tastegeo_crs::CrsId,
) {
    write_gml_start(output, "Polygon", crs_id);
    for (index, ring) in polygon.iter().enumerate() {
        let boundary = if index == 0 { "exterior" } else { "interior" };
        output.push_str("<gml:");
        output.push_str(boundary);
        output.push_str("><gml:LinearRing><gml:posList>");
        write_gml_coordinates(output, ring, crs_id);
        output.push_str("</gml:posList></gml:LinearRing></gml:");
        output.push_str(boundary);
        output.push('>');
    }
    output.push_str("</gml:Polygon>");
}

fn write_gml_collection(
    output: &mut String,
    collection_element: &str,
    member_element: &str,
    geometries: &[tastegeo_geometry::Geometry],
    crs_id: tastegeo_crs::CrsId,
    depth: usize,
) -> Result<(), StoreError> {
    if geometries.is_empty() {
        return Err(StoreError::InvalidQuery);
    }
    write_gml_start(output, collection_element, crs_id);
    for geometry in geometries {
        output.push_str("<gml:");
        output.push_str(member_element);
        output.push('>');
        write_gml_geometry(output, geometry, crs_id, depth + 1)?;
        output.push_str("</gml:");
        output.push_str(member_element);
        output.push('>');
    }
    output.push_str("</gml:");
    output.push_str(collection_element);
    output.push('>');
    Ok(())
}

fn write_gml_coordinates(
    output: &mut String,
    coordinates: &[tastegeo_geometry::Coordinate],
    crs_id: tastegeo_crs::CrsId,
) {
    for (index, coordinate) in coordinates.iter().enumerate() {
        if index > 0 {
            output.push(' ');
        }
        write_gml_coordinate(output, *coordinate, crs_id);
    }
}

fn write_gml_coordinate(
    output: &mut String,
    coordinate: tastegeo_geometry::Coordinate,
    crs_id: tastegeo_crs::CrsId,
) {
    use std::fmt::Write as _;

    let encoded = tastegeo_crs::axis_order(
        tastegeo_crs::OgcProtocol::Wfs,
        tastegeo_crs::ProtocolVersion(2, 0, 0),
        crs_id,
    )
    .encode(coordinate);
    let _ = write!(output, "{} {}", encoded.0, encoded.1);
}

fn write_fes_bbox(
    output: &mut String,
    property: &str,
    envelope: tastegeo_geometry::Envelope,
    crs_id: tastegeo_crs::CrsId,
) -> Result<(), StoreError> {
    use std::fmt::Write as _;

    if !envelope.min_x.is_finite()
        || !envelope.min_y.is_finite()
        || !envelope.max_x.is_finite()
        || !envelope.max_y.is_finite()
        || envelope.min_x > envelope.max_x
        || envelope.min_y > envelope.max_y
    {
        return Err(StoreError::InvalidQuery);
    }
    let order = tastegeo_crs::axis_order(
        tastegeo_crs::OgcProtocol::Wfs,
        tastegeo_crs::ProtocolVersion(2, 0, 0),
        crs_id,
    );
    let lower = order.encode(tastegeo_geometry::Coordinate::xy(
        envelope.min_x,
        envelope.min_y,
    ));
    let upper = order.encode(tastegeo_geometry::Coordinate::xy(
        envelope.max_x,
        envelope.max_y,
    ));
    output.push_str("<fes:BBOX>");
    write_fes_property(output, property);
    output.push_str("<gml:Envelope srsName=\"");
    push_xml_escaped(output, &crs_id.canonical());
    output.push_str("\"><gml:lowerCorner>");
    let _ = write!(output, "{} {}", lower.0, lower.1);
    output.push_str("</gml:lowerCorner><gml:upperCorner>");
    let _ = write!(output, "{} {}", upper.0, upper.1);
    output.push_str("</gml:upperCorner></gml:Envelope></fes:BBOX>");
    Ok(())
}

fn write_fes_comparison(
    output: &mut String,
    property: &str,
    operator: Comparison,
    literal: &Literal,
) {
    let element = match operator {
        Comparison::Equal => "PropertyIsEqualTo",
        Comparison::NotEqual => "PropertyIsNotEqualTo",
        Comparison::Less => "PropertyIsLessThan",
        Comparison::LessOrEqual => "PropertyIsLessThanOrEqualTo",
        Comparison::Greater => "PropertyIsGreaterThan",
        Comparison::GreaterOrEqual => "PropertyIsGreaterThanOrEqualTo",
    };
    output.push_str("<fes:");
    output.push_str(element);
    output.push('>');
    write_fes_property(output, property);
    write_fes_literal(output, literal);
    output.push_str("</fes:");
    output.push_str(element);
    output.push('>');
}

fn write_fes_arithmetic_comparison(
    output: &mut String,
    property: &str,
    arithmetic: Arithmetic,
    operand: &Literal,
    comparison: Comparison,
    target: &Literal,
) {
    let comparison_element = fes_comparison_element(comparison);
    let arithmetic_element = match arithmetic {
        Arithmetic::Add => "Add",
        Arithmetic::Subtract => "Sub",
        Arithmetic::Multiply => "Mul",
        Arithmetic::Divide => "Div",
    };
    write_fes_start(output, comparison_element);
    write_fes_start(output, arithmetic_element);
    write_fes_property(output, property);
    write_fes_literal(output, operand);
    write_fes_end(output, arithmetic_element);
    write_fes_literal(output, target);
    write_fes_end(output, comparison_element);
}

fn write_fes_function_comparison(
    output: &mut String,
    property: &str,
    function: StringFunction,
    comparison: Comparison,
    literal: &Literal,
) {
    let comparison_element = fes_comparison_element(comparison);
    let function_name = match function {
        StringFunction::LowerCase => "strToLowerCase",
        StringFunction::UpperCase => "strToUpperCase",
        StringFunction::Length => "strLength",
    };
    write_fes_start(output, comparison_element);
    output.push_str("<fes:Function name=\"");
    output.push_str(function_name);
    output.push_str("\">");
    write_fes_property(output, property);
    output.push_str("</fes:Function>");
    write_fes_literal(output, literal);
    write_fes_end(output, comparison_element);
}

fn fes_comparison_element(operator: Comparison) -> &'static str {
    match operator {
        Comparison::Equal => "PropertyIsEqualTo",
        Comparison::NotEqual => "PropertyIsNotEqualTo",
        Comparison::Less => "PropertyIsLessThan",
        Comparison::LessOrEqual => "PropertyIsLessThanOrEqualTo",
        Comparison::Greater => "PropertyIsGreaterThan",
        Comparison::GreaterOrEqual => "PropertyIsGreaterThanOrEqualTo",
    }
}

fn write_fes_start(output: &mut String, element: &str) {
    output.push_str("<fes:");
    output.push_str(element);
    output.push('>');
}

fn write_fes_end(output: &mut String, element: &str) {
    output.push_str("</fes:");
    output.push_str(element);
    output.push('>');
}

fn write_fes_property(output: &mut String, property: &str) {
    output.push_str("<fes:ValueReference>");
    push_xml_escaped(output, property);
    output.push_str("</fes:ValueReference>");
}

fn write_fes_literal(output: &mut String, literal: &Literal) {
    output.push_str("<fes:Literal>");
    match literal {
        Literal::Boolean(value) => output.push_str(if *value { "true" } else { "false" }),
        Literal::Int64(value) => output.push_str(&value.to_string()),
        Literal::Float64(value) => output.push_str(&value.to_string()),
        Literal::Decimal(value) => output.push_str(&value.to_string()),
        Literal::String(value) => push_xml_escaped(output, value),
    }
    output.push_str("</fes:Literal>");
}

fn push_xml_escaped(output: &mut String, value: &str) {
    for character in value.chars() {
        match character {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            '\"' => output.push_str("&quot;"),
            '\'' => output.push_str("&apos;"),
            _ => output.push(character),
        }
    }
}

async fn collect_stream_body(
    context: &QueryContext,
    mut body: tastegeo_outbound_http::OutboundBodyStream,
    maximum: usize,
    limit_error: StoreError,
) -> Result<Vec<u8>, StoreError> {
    let mut output = Vec::new();
    loop {
        let chunk = tokio::select! {
            () = context.cancellation.cancelled() => return Err(StoreError::Cancelled),
            chunk = body.next() => chunk,
        };
        let Some(chunk) = chunk else {
            return Ok(output);
        };
        let chunk = chunk.map_err(|error| match error {
            OutboundHttpError::ResponseLimit => limit_error.clone(),
            error => request_store_error(error),
        })?;
        if output.len().saturating_add(chunk.len()) > maximum {
            return Err(limit_error);
        }
        output.extend_from_slice(&chunk);
    }
}

#[async_trait]
impl<T: OutboundTransport> tastegeo_datastore_api::VectorStore for ExternalWfsStore<T> {
    fn capabilities(&self) -> Capabilities {
        Capabilities::new([
            Capability::SchemaDiscovery,
            Capability::Projection,
            Capability::Bbox,
            Capability::Filter,
            Capability::Sort,
            Capability::Paging,
            Capability::Streaming,
            Capability::Cancellation,
        ])
    }

    async fn feature_types(&self, context: &QueryContext) -> Result<Vec<FeatureType>, StoreError> {
        if context.cancellation.is_cancelled() {
            return Err(StoreError::Cancelled);
        }
        Ok(vec![self.schema.clone()])
    }

    async fn schema(
        &self,
        context: &QueryContext,
        type_name: &str,
    ) -> Result<FeatureType, StoreError> {
        if context.cancellation.is_cancelled() {
            return Err(StoreError::Cancelled);
        }
        (type_name == self.schema.name)
            .then(|| self.schema.clone())
            .ok_or(StoreError::TypeNotFound)
    }

    async fn query(
        &self,
        context: &QueryContext,
        query: Query,
    ) -> Result<FeatureStream, StoreError> {
        let features = self.execute(context, query).await?;
        Ok(stream::iter(features.into_iter().map(Ok)).boxed())
    }

    async fn begin(
        &self,
        _context: &QueryContext,
        _mode: TransactionMode,
    ) -> Result<Box<dyn Transaction>, StoreError> {
        Err(StoreError::UnsupportedCapability(Capability::Transactions))
    }
}

fn safe_native_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 512
        && !name.contains("..")
        && name.chars().all(|character| {
            character.is_alphanumeric() || matches!(character, '_' | '-' | '.' | ':')
        })
}

fn is_geojson_media_type(content_type: Option<&str>) -> bool {
    let Some(content_type) = content_type else {
        return false;
    };
    matches!(
        content_type
            .split(';')
            .next()
            .map(str::trim)
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str(),
        "application/json" | "application/geo+json"
    )
}

#[derive(Deserialize)]
struct GeoJsonCollection {
    #[serde(rename = "type")]
    kind: String,
    features: Vec<GeoJsonFeature>,
}

#[derive(Deserialize)]
struct GeoJsonFeature {
    #[serde(rename = "type")]
    kind: String,
    id: Option<JsonValue>,
    #[serde(default)]
    geometry: Option<JsonValue>,
    #[serde(default)]
    properties: BTreeMap<String, JsonValue>,
}

fn decode_feature_collection(
    body: &[u8],
    schema: &FeatureType,
    projection: Option<&[String]>,
    requested: u64,
) -> Result<Vec<Feature>, StoreError> {
    let collection: GeoJsonCollection =
        serde_json::from_slice(body).map_err(|_| StoreError::Backend)?;
    if collection.kind != "FeatureCollection"
        || u64::try_from(collection.features.len()).map_err(|_| StoreError::FeatureLimitExceeded)?
            > requested
    {
        return Err(StoreError::FeatureLimitExceeded);
    }
    let selected =
        projection.map(|names| names.iter().map(String::as_str).collect::<BTreeSet<_>>());
    let projected_schema = FeatureType {
        name: schema.name.clone(),
        attributes: schema
            .attributes
            .iter()
            .filter(|attribute| {
                selected
                    .as_ref()
                    .is_none_or(|names| names.contains(attribute.name.as_str()))
            })
            .cloned()
            .collect(),
        geometry_attribute: schema
            .geometry_attribute
            .as_ref()
            .filter(|name| {
                selected
                    .as_ref()
                    .is_none_or(|names| names.contains(name.as_str()))
            })
            .cloned(),
        crs: schema.crs.filter(|_| {
            schema.geometry_attribute.as_ref().is_some_and(|name| {
                selected
                    .as_ref()
                    .is_none_or(|names| names.contains(name.as_str()))
            })
        }),
    };
    collection
        .features
        .into_iter()
        .map(|feature| decode_feature(feature, &projected_schema))
        .collect()
}

fn decode_feature(feature: GeoJsonFeature, schema: &FeatureType) -> Result<Feature, StoreError> {
    if feature.kind != "Feature" {
        return Err(StoreError::Backend);
    }
    let id = match feature.id.ok_or(StoreError::Backend)? {
        JsonValue::String(value) => value,
        JsonValue::Number(value) => value.to_string(),
        _ => return Err(StoreError::Backend),
    };
    let mut values = BTreeMap::new();
    for attribute in &schema.attributes {
        if schema.geometry_attribute.as_deref() == Some(attribute.name.as_str()) {
            let value = match feature.geometry.as_ref() {
                None | Some(JsonValue::Null) => Value::Null,
                Some(geometry) => Value::Geometry(
                    tastegeo_geometry::from_geojson(
                        &serde_json::to_vec(geometry).map_err(|_| StoreError::Backend)?,
                        tastegeo_geometry::GeometryLimits::default(),
                    )
                    .map_err(|_| StoreError::Backend)?,
                ),
            };
            values.insert(attribute.name.clone(), value);
            continue;
        }
        let value = feature
            .properties
            .get(&attribute.name)
            .map(|value| decode_property(value, attribute.data_type))
            .transpose()?
            .unwrap_or(Value::Null);
        values.insert(attribute.name.clone(), value);
    }
    if feature.properties.keys().any(|name| {
        !schema.attributes.iter().any(|attribute| {
            attribute.name == *name && schema.geometry_attribute.as_deref() != Some(name)
        })
    }) {
        return Err(StoreError::Backend);
    }
    let decoded = Feature { id, values };
    decoded
        .validate(schema, tastegeo_geometry::GeometryLimits::default())
        .map_err(|_| StoreError::Backend)?;
    Ok(decoded)
}

fn decode_property(value: &JsonValue, data_type: DataType) -> Result<Value, StoreError> {
    if value.is_null() {
        return Ok(Value::Null);
    }
    match data_type {
        DataType::Boolean => value.as_bool().map(Value::Boolean),
        DataType::Int32 => value
            .as_i64()
            .and_then(|number| i32::try_from(number).ok())
            .map(Value::Int32),
        DataType::Int64 => value.as_i64().map(Value::Int64),
        DataType::Decimal => value
            .as_number()
            .and_then(|number| number.to_string().parse().ok())
            .map(Value::Decimal),
        DataType::Float64 => value
            .as_f64()
            .filter(|number| number.is_finite())
            .map(Value::Float64),
        DataType::String => value.as_str().map(|text| Value::String(text.to_owned())),
        DataType::Date => value.as_str().map(|text| Value::Date(text.to_owned())),
        DataType::DateTime => value.as_str().map(|text| Value::DateTime(text.to_owned())),
        DataType::Binary | DataType::Geometry | DataType::Geography => None,
    }
    .ok_or(StoreError::Backend)
}

fn validate_response(
    status: u16,
    content_type: Option<&str>,
    body: &[u8],
    wms: bool,
) -> Result<(), ExternalServiceError> {
    if is_outage_status(status) {
        return Err(ExternalServiceError::Unavailable);
    }
    if status != 200 {
        return Err(ExternalServiceError::HttpStatus);
    }
    if body.is_empty() || body.len() > MAX_CAPABILITIES_BYTES {
        return Err(ExternalServiceError::ResourceLimit);
    }
    let Some(content_type) = content_type else {
        return Err(ExternalServiceError::MediaType);
    };
    let essence = content_type
        .split(';')
        .next()
        .map(str::trim)
        .unwrap_or_default()
        .to_ascii_lowercase();
    let vendor = if wms {
        "application/vnd.ogc.wms_xml"
    } else {
        "application/vnd.ogc.wfs_xml"
    };
    if !matches!(essence.as_str(), "application/xml" | "text/xml") && essence != vendor {
        return Err(ExternalServiceError::MediaType);
    }
    Ok(())
}

/// Parses WMS 1.1.1 or 1.3.0 capabilities into a bounded discovery model.
///
/// # Errors
/// Rejects unsafe XML, unsupported versions, duplicate named layers, and excessive documents.
pub fn parse_wms_capabilities(
    input: &[u8],
) -> Result<ExternalWmsCapabilities, ExternalServiceError> {
    let root = parse_xml(input)?;
    let version = required_attribute(&root, "version", 16)?;
    if !matches!(
        (root.name.as_str(), version.as_str()),
        ("WMS_Capabilities", "1.3.0") | ("WMT_MS_Capabilities", "1.1.1")
    ) {
        return Err(ExternalServiceError::InvalidCapabilities);
    }
    let service_title = match unique_child(&root, "Service")? {
        Some(service) => unique_child(service, "Title")?
            .map(|node| bounded_text(node, 1_024))
            .transpose()?,
        None => None,
    };
    let capability = required_child(&root, "Capability")?;
    let request = required_child(capability, "Request")?;
    let get_map = required_child(request, "GetMap")?;
    let map_formats = direct_text_set(get_map, "Format", MAX_FORMATS, 128)?;
    if map_formats.is_empty() {
        return Err(ExternalServiceError::InvalidCapabilities);
    }
    let feature_info_formats = unique_child(request, "GetFeatureInfo")?
        .map(|operation| direct_text_set(operation, "Format", MAX_FORMATS, 128))
        .transpose()?
        .unwrap_or_default();
    let mut layers = Vec::new();
    let mut names = BTreeSet::new();
    for layer in children(capability, "Layer") {
        collect_wms_layers(
            layer,
            &version,
            false,
            &BTreeSet::new(),
            &BTreeMap::new(),
            &mut layers,
            &mut names,
        )?;
    }
    if layers.is_empty() {
        return Err(ExternalServiceError::InvalidCapabilities);
    }
    Ok(ExternalWmsCapabilities {
        version,
        service_title,
        map_formats,
        feature_info_formats,
        layers,
    })
}

fn collect_wms_layers(
    node: &XmlNode,
    version: &str,
    inherited_queryable: bool,
    inherited_crs: &BTreeSet<String>,
    inherited_bounds: &BTreeMap<String, tastegeo_geometry::Envelope>,
    output: &mut Vec<ExternalWmsLayer>,
    names: &mut BTreeSet<String>,
) -> Result<(), ExternalServiceError> {
    let queryable = node
        .attributes
        .get("queryable")
        .map(|value| parse_bool(value))
        .transpose()?
        .unwrap_or(inherited_queryable);
    let mut crs = inherited_crs.clone();
    for value in children(node, "CRS").chain(children(node, "SRS")) {
        crs.insert(bounded_text(value, 128)?);
        if crs.len() > MAX_CRS_PER_LAYER {
            return Err(ExternalServiceError::ResourceLimit);
        }
    }
    let mut bounds = inherited_bounds.clone();
    let mut direct_bounds = BTreeSet::new();
    for bounding_box in children(node, "BoundingBox") {
        let (identifier, envelope) = parse_wms_bounding_box(bounding_box, version)?;
        if !direct_bounds.insert(identifier.clone()) {
            return Err(ExternalServiceError::InvalidCapabilities);
        }
        bounds.insert(identifier, envelope);
    }
    if let Some(envelope) = parse_wms_geographic_bounds(node, version)? {
        let identifier = if version == "1.3.0" && crs.contains("CRS:84") {
            Some("CRS:84")
        } else if crs.iter().any(|value| {
            value
                .parse::<tastegeo_crs::CrsId>()
                .is_ok_and(|identifier| identifier == tastegeo_crs::CrsId::Epsg(4326))
        }) {
            Some("EPSG:4326")
        } else {
            None
        };
        if let Some(identifier) = identifier {
            bounds.entry(identifier.to_owned()).or_insert(envelope);
        }
    }
    if let Some(name) = unique_child(node, "Name")? {
        let name = bounded_text(name, 512)?;
        if !names.insert(name.clone()) {
            return Err(ExternalServiceError::InvalidCapabilities);
        }
        let title = unique_child(node, "Title")?
            .map(|title| bounded_text(title, 1_024))
            .transpose()?
            .unwrap_or_else(|| name.clone());
        output.push(ExternalWmsLayer {
            name,
            title,
            queryable,
            crs: crs.clone(),
            bounds: bounds.clone(),
        });
        if output.len() > MAX_LAYERS {
            return Err(ExternalServiceError::ResourceLimit);
        }
    }
    for nested in children(node, "Layer") {
        collect_wms_layers(nested, version, queryable, &crs, &bounds, output, names)?;
    }
    Ok(())
}

fn parse_wms_bounding_box(
    node: &XmlNode,
    version: &str,
) -> Result<(String, tastegeo_geometry::Envelope), ExternalServiceError> {
    let identifier = match (node.attributes.get("CRS"), node.attributes.get("SRS")) {
        (Some(identifier), None) if version == "1.3.0" => identifier,
        (None, Some(identifier)) if version == "1.1.1" => identifier,
        _ => return Err(ExternalServiceError::InvalidCapabilities),
    };
    let crs = identifier
        .parse::<tastegeo_crs::CrsId>()
        .map_err(|_| ExternalServiceError::InvalidCapabilities)?;
    let min_x = finite_attribute(node, "minx")?;
    let min_y = finite_attribute(node, "miny")?;
    let max_x = finite_attribute(node, "maxx")?;
    let max_y = finite_attribute(node, "maxy")?;
    let protocol_version = if version == "1.3.0" {
        tastegeo_crs::ProtocolVersion(1, 3, 0)
    } else {
        tastegeo_crs::ProtocolVersion(1, 1, 1)
    };
    let order = tastegeo_crs::axis_order(tastegeo_crs::OgcProtocol::Wms, protocol_version, crs);
    let minimum = order.decode(min_x, min_y);
    let maximum = order.decode(max_x, max_y);
    let envelope = tastegeo_geometry::Envelope::new(minimum.x, minimum.y, maximum.x, maximum.y);
    if envelope.min_x >= envelope.max_x || envelope.min_y >= envelope.max_y {
        return Err(ExternalServiceError::InvalidCapabilities);
    }
    Ok((crs.canonical(), envelope))
}

fn parse_wms_geographic_bounds(
    node: &XmlNode,
    version: &str,
) -> Result<Option<tastegeo_geometry::Envelope>, ExternalServiceError> {
    if version == "1.3.0" {
        let Some(bounds) = unique_child(node, "EX_GeographicBoundingBox")? else {
            return Ok(None);
        };
        let envelope = tastegeo_geometry::Envelope::new(
            finite_text(required_child(bounds, "westBoundLongitude")?)?,
            finite_text(required_child(bounds, "southBoundLatitude")?)?,
            finite_text(required_child(bounds, "eastBoundLongitude")?)?,
            finite_text(required_child(bounds, "northBoundLatitude")?)?,
        );
        if envelope.min_x >= envelope.max_x || envelope.min_y >= envelope.max_y {
            return Err(ExternalServiceError::InvalidCapabilities);
        }
        return Ok(Some(envelope));
    }
    let Some(bounds) = unique_child(node, "LatLonBoundingBox")? else {
        return Ok(None);
    };
    let envelope = tastegeo_geometry::Envelope::new(
        finite_attribute(bounds, "minx")?,
        finite_attribute(bounds, "miny")?,
        finite_attribute(bounds, "maxx")?,
        finite_attribute(bounds, "maxy")?,
    );
    if envelope.min_x >= envelope.max_x || envelope.min_y >= envelope.max_y {
        return Err(ExternalServiceError::InvalidCapabilities);
    }
    Ok(Some(envelope))
}

fn finite_attribute(node: &XmlNode, name: &str) -> Result<f64, ExternalServiceError> {
    node.attributes
        .get(name)
        .ok_or(ExternalServiceError::InvalidCapabilities)
        .and_then(|value| finite_number(value))
}

fn finite_text(node: &XmlNode) -> Result<f64, ExternalServiceError> {
    finite_number(node.text.trim())
}

fn finite_number(value: &str) -> Result<f64, ExternalServiceError> {
    value
        .parse::<f64>()
        .ok()
        .filter(|number| number.is_finite())
        .ok_or(ExternalServiceError::InvalidCapabilities)
}

/// Parses WFS 1.0.0, 1.1.0, or 2.0.0 capabilities into a bounded discovery model.
///
/// # Errors
/// Rejects unsafe XML, unsupported versions, duplicate feature types, and excessive documents.
pub fn parse_wfs_capabilities(
    input: &[u8],
) -> Result<ExternalWfsCapabilities, ExternalServiceError> {
    let root = parse_xml(input)?;
    let version = required_attribute(&root, "version", 16)?;
    if root.name != "WFS_Capabilities" || !matches!(version.as_str(), "1.0.0" | "1.1.0" | "2.0.0") {
        return Err(ExternalServiceError::InvalidCapabilities);
    }
    let service = if version == "1.0.0" {
        unique_child(&root, "Service")?
    } else {
        unique_child(&root, "ServiceIdentification")?
    };
    let service_title = match service {
        Some(service) => unique_child(service, "Title")?
            .map(|node| bounded_text(node, 1_024))
            .transpose()?,
        None => None,
    };
    let feature_list = required_child(&root, "FeatureTypeList")?;
    let mut feature_types = Vec::new();
    let mut names = BTreeSet::new();
    for feature in children(feature_list, "FeatureType") {
        let name = bounded_text(required_child(feature, "Name")?, 512)?;
        if !names.insert(name.clone()) {
            return Err(ExternalServiceError::InvalidCapabilities);
        }
        let title = unique_child(feature, "Title")?
            .map(|node| bounded_text(node, 1_024))
            .transpose()?
            .unwrap_or_else(|| name.clone());
        let mut crs_nodes = ["DefaultCRS", "DefaultSRS", "SRS"]
            .into_iter()
            .flat_map(|candidate| children(feature, candidate));
        let default_crs = crs_nodes
            .next()
            .ok_or(ExternalServiceError::InvalidCapabilities)
            .and_then(|node| bounded_text(node, 128))?;
        if crs_nodes.next().is_some() {
            return Err(ExternalServiceError::InvalidCapabilities);
        }
        feature_types.push(ExternalWfsFeatureType {
            name,
            title,
            default_crs,
        });
        if feature_types.len() > MAX_LAYERS {
            return Err(ExternalServiceError::ResourceLimit);
        }
    }
    if feature_types.is_empty() {
        return Err(ExternalServiceError::InvalidCapabilities);
    }
    let mut output_formats = BTreeSet::new();
    collect_wfs_output_formats(&root, &mut output_formats)?;
    Ok(ExternalWfsCapabilities {
        version,
        service_title,
        output_formats,
        feature_types,
    })
}

/// Builds a validated catalog snapshot containing one discovered external WMS store.
///
/// The input snapshot is never mutated. Named remote layers become coverage resources and layers
/// only when the complete resulting graph validates.
///
/// # Errors
/// Rejects missing workspaces, unsafe names/endpoints, collisions, and invalid catalog graphs.
pub fn catalog_with_external_wms(
    current: &tastegeo_catalog::Catalog,
    workspace: &str,
    store_name: &str,
    capabilities_location: &str,
    capabilities: &ExternalWmsCapabilities,
) -> Result<tastegeo_catalog::Catalog, ExternalServiceError> {
    current
        .validate()
        .map_err(|_| ExternalServiceError::CatalogPublication)?;
    if !current.workspaces.contains_key(workspace) || capabilities.layers.is_empty() {
        return Err(ExternalServiceError::CatalogPublication);
    }
    let store_id = qualified_catalog_name(workspace, store_name)?;
    if current.stores.contains_key(&store_id) {
        return Err(ExternalServiceError::CatalogPublication);
    }
    let mut next = current.clone();
    next.stores.insert(
        store_id.clone(),
        tastegeo_catalog::Store {
            name: store_id.clone(),
            workspace: workspace.to_owned(),
            endpoint: tastegeo_catalog::StoreEndpoint::ExternalWms {
                capabilities: capabilities_location.to_owned(),
                credential: None,
                discovered_layers: capabilities
                    .layers
                    .iter()
                    .map(|layer| layer.name.clone())
                    .collect(),
                disabled_layers: Vec::new(),
            },
            kind: tastegeo_catalog::StoreKind::Raster,
            native_schema: None,
            expose_primary_keys: None,
        },
    );
    for remote in &capabilities.layers {
        let public = qualified_catalog_name(workspace, native_local_name(&remote.name)?)?;
        if next.resources.contains_key(&public) || next.layers.contains_key(&public) {
            return Err(ExternalServiceError::CatalogPublication);
        }
        let native_crs = Some(
            preferred_wms_bounds(&remote.bounds)
                .ok_or(ExternalServiceError::CatalogPublication)?
                .0
                .canonical(),
        );
        next.resources.insert(
            public.clone(),
            tastegeo_catalog::Resource {
                name: public.clone(),
                store: store_id.clone(),
                native_crs,
                kind: tastegeo_catalog::ResourceKind::Coverage,
                native_name: Some(remote.name.clone()),
            },
        );
        next.layers.insert(
            public.clone(),
            tastegeo_catalog::Layer {
                name: public.clone(),
                resource: public,
                default_style: None,
                queryable: remote.queryable,
            },
        );
    }
    next.validate()
        .map_err(|_| ExternalServiceError::CatalogPublication)?;
    Ok(next)
}

/// Builds a validated catalog snapshot containing one discovered external WFS store.
///
/// The input snapshot is never mutated. Remote feature types become feature resources and layers
/// only when the complete resulting graph validates.
///
/// # Errors
/// Rejects missing workspaces, unsafe names/endpoints, collisions, and invalid catalog graphs.
pub fn catalog_with_external_wfs(
    current: &tastegeo_catalog::Catalog,
    workspace: &str,
    store_name: &str,
    capabilities_location: &str,
    capabilities: &ExternalWfsCapabilities,
) -> Result<tastegeo_catalog::Catalog, ExternalServiceError> {
    current
        .validate()
        .map_err(|_| ExternalServiceError::CatalogPublication)?;
    if !current.workspaces.contains_key(workspace) || capabilities.feature_types.is_empty() {
        return Err(ExternalServiceError::CatalogPublication);
    }
    let store_id = qualified_catalog_name(workspace, store_name)?;
    if current.stores.contains_key(&store_id) {
        return Err(ExternalServiceError::CatalogPublication);
    }
    let mut next = current.clone();
    next.stores.insert(
        store_id.clone(),
        tastegeo_catalog::Store {
            name: store_id.clone(),
            workspace: workspace.to_owned(),
            endpoint: tastegeo_catalog::StoreEndpoint::ExternalWfs {
                capabilities: capabilities_location.to_owned(),
                credential: None,
            },
            kind: tastegeo_catalog::StoreKind::Vector,
            native_schema: None,
            expose_primary_keys: None,
        },
    );
    for remote in &capabilities.feature_types {
        let public = qualified_catalog_name(workspace, native_local_name(&remote.name)?)?;
        if next.resources.contains_key(&public) || next.layers.contains_key(&public) {
            return Err(ExternalServiceError::CatalogPublication);
        }
        next.resources.insert(
            public.clone(),
            tastegeo_catalog::Resource {
                name: public.clone(),
                store: store_id.clone(),
                native_crs: Some(remote.default_crs.clone()),
                kind: tastegeo_catalog::ResourceKind::Feature,
                native_name: Some(remote.name.clone()),
            },
        );
        next.layers.insert(
            public.clone(),
            tastegeo_catalog::Layer {
                name: public.clone(),
                resource: public,
                default_style: None,
                queryable: true,
            },
        );
    }
    next.validate()
        .map_err(|_| ExternalServiceError::CatalogPublication)?;
    Ok(next)
}

fn native_local_name(name: &str) -> Result<&str, ExternalServiceError> {
    if name.matches(':').count() > 1 {
        return Err(ExternalServiceError::CatalogPublication);
    }
    let local = name.rsplit_once(':').map_or(name, |(_, local)| local);
    if local.is_empty() {
        return Err(ExternalServiceError::CatalogPublication);
    }
    Ok(local)
}

fn qualified_catalog_name(workspace: &str, local: &str) -> Result<String, ExternalServiceError> {
    if workspace.is_empty()
        || local.is_empty()
        || workspace.contains(':')
        || local.contains(':')
        || workspace
            .len()
            .saturating_add(local.len())
            .saturating_add(1)
            > 128
        || !workspace
            .chars()
            .chain(local.chars())
            .all(|character| character.is_alphanumeric() || matches!(character, '_' | '-' | '.'))
    {
        return Err(ExternalServiceError::CatalogPublication);
    }
    Ok(format!("{workspace}:{local}"))
}

fn collect_wfs_output_formats(
    root: &XmlNode,
    output: &mut BTreeSet<String>,
) -> Result<(), ExternalServiceError> {
    visit(root, &mut |node, ancestors| {
        let output_parameter = ancestors.iter().rev().any(|ancestor| {
            ancestor.name == "Parameter"
                && ancestor
                    .attributes
                    .get("name")
                    .is_some_and(|name| name.eq_ignore_ascii_case("outputFormat"))
        });
        let result_format = ancestors
            .iter()
            .rev()
            .any(|ancestor| ancestor.name == "ResultFormat");
        let feature_output = ancestors
            .iter()
            .rev()
            .any(|ancestor| ancestor.name == "OutputFormats");
        let value = if (output_parameter && node.name == "Value")
            || (feature_output && node.name == "Format")
        {
            Some(bounded_text(node, 128)?)
        } else if result_format && node.children.is_empty() {
            Some(if node.text.trim().is_empty() {
                node.name.clone()
            } else {
                bounded_text(node, 128)?
            })
        } else {
            None
        };
        if let Some(value) = value {
            output.insert(value);
            if output.len() > MAX_FORMATS {
                return Err(ExternalServiceError::ResourceLimit);
            }
        }
        Ok(())
    })
}

#[derive(Default)]
struct XmlNode {
    name: String,
    qualified_name: String,
    namespaces: BTreeMap<String, String>,
    attributes: BTreeMap<String, String>,
    text: String,
    children: Vec<Self>,
}

fn parse_xml(input: &[u8]) -> Result<XmlNode, ExternalServiceError> {
    if input.is_empty() || input.len() > MAX_CAPABILITIES_BYTES {
        return Err(ExternalServiceError::ResourceLimit);
    }
    let mut reader = Reader::from_reader(input);
    reader.config_mut().trim_text(true);
    let mut stack = Vec::<XmlNode>::new();
    let mut root = None;
    let mut nodes = 0_usize;
    let mut declaration_seen = false;
    loop {
        let event = reader
            .read_event()
            .map_err(|_| ExternalServiceError::InvalidCapabilities)?;
        match event {
            Event::Start(element) => {
                nodes = nodes
                    .checked_add(1)
                    .ok_or(ExternalServiceError::ResourceLimit)?;
                if nodes > MAX_XML_NODES || stack.len() >= MAX_XML_DEPTH {
                    return Err(ExternalServiceError::ResourceLimit);
                }
                stack.push(xml_node(&reader, &element)?);
            }
            Event::Empty(element) => {
                nodes = nodes
                    .checked_add(1)
                    .ok_or(ExternalServiceError::ResourceLimit)?;
                if nodes > MAX_XML_NODES || stack.len() >= MAX_XML_DEPTH {
                    return Err(ExternalServiceError::ResourceLimit);
                }
                attach(&mut stack, &mut root, xml_node(&reader, &element)?)?;
            }
            Event::End(element) => {
                let name = local_name(element.name().as_ref())?;
                let node = stack
                    .pop()
                    .ok_or(ExternalServiceError::InvalidCapabilities)?;
                if node.name != name {
                    return Err(ExternalServiceError::InvalidCapabilities);
                }
                attach(&mut stack, &mut root, node)?;
            }
            Event::Text(text) => {
                let value = text
                    .decode()
                    .map_err(|_| ExternalServiceError::InvalidCapabilities)?;
                append_text(&mut stack, &value)?;
            }
            Event::CData(text) => {
                let value = text
                    .decode()
                    .map_err(|_| ExternalServiceError::InvalidCapabilities)?;
                append_text(&mut stack, &value)?;
            }
            Event::GeneralRef(reference) => {
                let reference = reference
                    .decode()
                    .map_err(|_| ExternalServiceError::InvalidCapabilities)?;
                let value = match reference.as_ref() {
                    "amp" => "&",
                    "lt" => "<",
                    "gt" => ">",
                    "apos" => "'",
                    "quot" => "\"",
                    _ => return Err(ExternalServiceError::InvalidCapabilities),
                };
                stack
                    .last_mut()
                    .ok_or(ExternalServiceError::InvalidCapabilities)?
                    .text
                    .push_str(value);
            }
            Event::Decl(_) if !declaration_seen && stack.is_empty() && root.is_none() => {
                declaration_seen = true;
            }
            Event::Comment(_) => {}
            Event::PI(_) | Event::DocType(_) | Event::Decl(_) => {
                return Err(ExternalServiceError::InvalidCapabilities);
            }
            Event::Eof => break,
        }
    }
    if !stack.is_empty() {
        return Err(ExternalServiceError::InvalidCapabilities);
    }
    root.ok_or(ExternalServiceError::InvalidCapabilities)
}

fn append_text(stack: &mut [XmlNode], value: &str) -> Result<(), ExternalServiceError> {
    let node = stack
        .last_mut()
        .ok_or(ExternalServiceError::InvalidCapabilities)?;
    node.text.push_str(value);
    if node.text.len() > MAX_CAPABILITIES_BYTES {
        return Err(ExternalServiceError::ResourceLimit);
    }
    Ok(())
}

fn xml_node(
    reader: &Reader<&[u8]>,
    element: &BytesStart<'_>,
) -> Result<XmlNode, ExternalServiceError> {
    let mut attributes = BTreeMap::new();
    let mut namespaces = BTreeMap::new();
    let mut count = 0_usize;
    for attribute in element.attributes() {
        let attribute = attribute.map_err(|_| ExternalServiceError::InvalidCapabilities)?;
        let raw = std::str::from_utf8(attribute.key.as_ref())
            .map_err(|_| ExternalServiceError::InvalidCapabilities)?;
        count = count
            .checked_add(1)
            .ok_or(ExternalServiceError::ResourceLimit)?;
        if count > MAX_ATTRIBUTES || raw.len() > 256 {
            return Err(ExternalServiceError::ResourceLimit);
        }
        let value = attribute
            .decoded_and_normalized_value(XmlVersion::Implicit1_0, reader.decoder())
            .map_err(|_| ExternalServiceError::InvalidCapabilities)?
            .into_owned();
        if value.len() > MAX_ATTRIBUTE_BYTES {
            return Err(ExternalServiceError::ResourceLimit);
        }
        if raw == "xmlns" || raw.starts_with("xmlns:") {
            let prefix = raw.strip_prefix("xmlns:").unwrap_or("").to_owned();
            if value.is_empty()
                || value.chars().any(char::is_control)
                || namespaces.insert(prefix, value).is_some()
            {
                return Err(ExternalServiceError::InvalidCapabilities);
            }
            continue;
        }
        let name = local_name(attribute.key.as_ref())?;
        if attributes.insert(name, value).is_some() {
            return Err(ExternalServiceError::ResourceLimit);
        }
    }
    let qualified_name = std::str::from_utf8(element.name().as_ref())
        .map_err(|_| ExternalServiceError::InvalidCapabilities)?
        .to_owned();
    Ok(XmlNode {
        name: local_name(element.name().as_ref())?,
        qualified_name,
        namespaces,
        attributes,
        ..XmlNode::default()
    })
}

fn attach(
    stack: &mut [XmlNode],
    root: &mut Option<XmlNode>,
    node: XmlNode,
) -> Result<(), ExternalServiceError> {
    if let Some(parent) = stack.last_mut() {
        parent.children.push(node);
    } else if root.replace(node).is_some() {
        return Err(ExternalServiceError::InvalidCapabilities);
    }
    Ok(())
}

fn local_name(value: &[u8]) -> Result<String, ExternalServiceError> {
    let value =
        std::str::from_utf8(value).map_err(|_| ExternalServiceError::InvalidCapabilities)?;
    let value = value.rsplit_once(':').map_or(value, |(_, local)| local);
    if value.is_empty() || value.len() > 256 || value.chars().any(char::is_control) {
        return Err(ExternalServiceError::InvalidCapabilities);
    }
    Ok(value.to_owned())
}

fn required_attribute(
    node: &XmlNode,
    name: &str,
    maximum: usize,
) -> Result<String, ExternalServiceError> {
    let value = node
        .attributes
        .get(name)
        .ok_or(ExternalServiceError::InvalidCapabilities)?;
    bounded_value(value, maximum)
}

fn bounded_text(node: &XmlNode, maximum: usize) -> Result<String, ExternalServiceError> {
    bounded_value(node.text.trim(), maximum)
}

fn bounded_value(value: &str, maximum: usize) -> Result<String, ExternalServiceError> {
    if value.is_empty() || value.len() > maximum || value.chars().any(char::is_control) {
        return Err(ExternalServiceError::InvalidCapabilities);
    }
    Ok(value.to_owned())
}

fn parse_bool(value: &str) -> Result<bool, ExternalServiceError> {
    match value {
        "1" | "true" => Ok(true),
        "0" | "false" => Ok(false),
        _ => Err(ExternalServiceError::InvalidCapabilities),
    }
}

fn unique_child<'a>(
    node: &'a XmlNode,
    name: &str,
) -> Result<Option<&'a XmlNode>, ExternalServiceError> {
    let mut matches = node.children.iter().filter(|child| child.name == name);
    let first = matches.next();
    if matches.next().is_some() {
        return Err(ExternalServiceError::InvalidCapabilities);
    }
    Ok(first)
}

fn required_child<'a>(node: &'a XmlNode, name: &str) -> Result<&'a XmlNode, ExternalServiceError> {
    unique_child(node, name)?.ok_or(ExternalServiceError::InvalidCapabilities)
}

fn children<'a>(node: &'a XmlNode, name: &'a str) -> impl Iterator<Item = &'a XmlNode> {
    node.children.iter().filter(move |child| child.name == name)
}

fn direct_text_set(
    node: &XmlNode,
    name: &str,
    maximum_count: usize,
    maximum_bytes: usize,
) -> Result<BTreeSet<String>, ExternalServiceError> {
    let mut output = BTreeSet::new();
    for child in children(node, name) {
        output.insert(bounded_text(child, maximum_bytes)?);
        if output.len() > maximum_count {
            return Err(ExternalServiceError::ResourceLimit);
        }
    }
    Ok(output)
}

fn visit<'a>(
    node: &'a XmlNode,
    callback: &mut impl FnMut(&'a XmlNode, &[&'a XmlNode]) -> Result<(), ExternalServiceError>,
) -> Result<(), ExternalServiceError> {
    fn recurse<'a>(
        node: &'a XmlNode,
        ancestors: &mut Vec<&'a XmlNode>,
        callback: &mut impl FnMut(&'a XmlNode, &[&'a XmlNode]) -> Result<(), ExternalServiceError>,
    ) -> Result<(), ExternalServiceError> {
        callback(node, ancestors)?;
        ancestors.push(node);
        for child in &node.children {
            recurse(child, ancestors, callback)?;
        }
        ancestors.pop();
        Ok(())
    }
    recurse(node, &mut Vec::new(), callback)
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::net::{IpAddr, SocketAddr};
    use std::sync::Mutex;

    use async_trait::async_trait;
    use tastegeo_outbound_http::{OutboundHttpLimits, TransportResponse};
    use tastegeo_security::OutboundEndpointPolicy;
    use url::Url;

    use super::*;

    struct FakeTransport {
        responses: Mutex<VecDeque<TransportResponse>>,
    }

    #[async_trait]
    impl OutboundTransport for FakeTransport {
        async fn resolve(&self, _host: &str, _port: u16) -> Result<Vec<IpAddr>, OutboundHttpError> {
            Ok(vec!["8.8.8.8".parse().unwrap()])
        }

        async fn get(
            &self,
            _url: &Url,
            _hostname: &str,
            _pinned: SocketAddr,
            _limits: OutboundHttpLimits,
            _authorization: Option<&str>,
        ) -> Result<TransportResponse, OutboundHttpError> {
            self.responses
                .lock()
                .unwrap()
                .pop_front()
                .ok_or(OutboundHttpError::RequestFailed)
        }
    }

    fn service_client(response: TransportResponse) -> ExternalServiceClient<FakeTransport> {
        service_client_responses(vec![response])
    }

    fn service_client_responses(
        responses: Vec<TransportResponse>,
    ) -> ExternalServiceClient<FakeTransport> {
        let http = OutboundHttpClient::new(
            OutboundEndpointPolicy::new(
                BTreeSet::from(["maps.example.com".to_owned()]),
                BTreeSet::from([443]),
                false,
            )
            .unwrap(),
            FakeTransport {
                responses: Mutex::new(VecDeque::from(responses)),
            },
            OutboundHttpLimits {
                max_response_bytes: MAX_CAPABILITIES_BYTES,
                ..OutboundHttpLimits::default()
            },
        )
        .unwrap();
        ExternalServiceClient::new(http)
    }

    fn wfs_store(response: TransportResponse) -> ExternalWfsStore<FakeTransport> {
        let http = OutboundHttpClient::new(
            OutboundEndpointPolicy::new(
                BTreeSet::from(["maps.example.com".to_owned()]),
                BTreeSet::from([443]),
                false,
            )
            .unwrap(),
            FakeTransport {
                responses: Mutex::new(VecDeque::from([response])),
            },
            OutboundHttpLimits {
                max_response_bytes: MAX_FEATURE_RESPONSE_BYTES,
                ..OutboundHttpLimits::default()
            },
        )
        .unwrap();
        ExternalWfsStore::new(
            http,
            "https://maps.example.com/wfs?request=GetCapabilities",
            FeatureType {
                name: "remote:roads".to_owned(),
                attributes: vec![tastegeo_datastore_api::AttributeDescriptor {
                    name: "name".to_owned(),
                    data_type: DataType::String,
                    nullable: false,
                    write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
                }],
                geometry_attribute: None,
                crs: None,
            },
            Arc::new(|_| true),
        )
        .unwrap()
    }

    fn rgba_png(width: u32, height: u32, pixels: &[u8]) -> Vec<u8> {
        let mut encoded = Vec::new();
        {
            let mut configuration = png::Encoder::new(&mut encoded, width, height);
            configuration.set_color(png::ColorType::Rgba);
            configuration.set_depth(png::BitDepth::Eight);
            configuration
                .write_header()
                .unwrap()
                .write_image_data(pixels)
                .unwrap();
        }
        encoded
    }

    fn rgb_jpeg(width: u16, height: u16, pixels: &[u8]) -> Vec<u8> {
        let mut encoded = Vec::new();
        jpeg_encoder::Encoder::new(&mut encoded, 100)
            .encode(pixels, width, height, jpeg_encoder::ColorType::Rgb)
            .unwrap();
        encoded
    }

    #[test]
    fn parses_wms_versions_layer_inheritance_and_formats() {
        let document = br#"<?xml version="1.0"?>
            <WMS_Capabilities version="1.3.0" xmlns="http://www.opengis.net/wms">
              <Service><Title>Remote maps</Title></Service>
              <Capability>
                <Request><GetMap><Format>image/png</Format><Format>image/jpeg</Format></GetMap>
                  <GetFeatureInfo><Format>application/json</Format></GetFeatureInfo></Request>
                <Layer queryable="1"><Title>root</Title><CRS>EPSG:4326</CRS>
                  <Layer><Name>roads</Name><Title>Roads</Title><CRS>EPSG:3857</CRS>
                    <BoundingBox CRS="EPSG:4326" minx="-90" miny="-180" maxx="90" maxy="180"/>
                  </Layer>
                </Layer>
              </Capability>
            </WMS_Capabilities>"#;
        let parsed = parse_wms_capabilities(document).unwrap();
        assert_eq!(parsed.version, "1.3.0");
        assert_eq!(parsed.service_title.as_deref(), Some("Remote maps"));
        assert_eq!(parsed.layers.len(), 1);
        assert_eq!(parsed.layers[0].name, "roads");
        assert!(parsed.layers[0].queryable);
        assert_eq!(
            parsed.layers[0].bounds["EPSG:4326"],
            tastegeo_geometry::Envelope::new(-180.0, -90.0, 180.0, 90.0)
        );
        assert_eq!(
            parsed.layers[0].crs,
            BTreeSet::from(["EPSG:3857".to_owned(), "EPSG:4326".to_owned()])
        );
        assert!(parsed.map_formats.contains("image/png"));
        assert!(parsed.feature_info_formats.contains("application/json"));

        let legacy = document.to_vec();
        let legacy = String::from_utf8(legacy)
            .unwrap()
            .replace("WMS_Capabilities", "WMT_MS_Capabilities")
            .replace("1.3.0", "1.1.1")
            .replace("<CRS>", "<SRS>")
            .replace("</CRS>", "</SRS>")
            .replace("CRS=\"", "SRS=\"");
        assert_eq!(
            parse_wms_capabilities(legacy.as_bytes()).unwrap().version,
            "1.1.1"
        );
    }

    #[tokio::test]
    async fn wfs20_runtime_reads_bounded_typed_geojson_and_rejects_overproduction() {
        let response = |features: &str| TransportResponse {
            status: 200,
            content_type: Some("application/geo+json; charset=UTF-8".to_owned()),
            location: None,
            body: format!(r#"{{"type":"FeatureCollection","features":{features}}}"#).into_bytes(),
        };
        let query = Query {
            type_name: "remote:roads".to_owned(),
            properties: Some(vec!["name".to_owned()]),
            predicate: None,
            bbox: None,
            sort: Vec::new(),
            offset: 2,
            limit: Some(1),
        };
        let store = wfs_store(response(
            r#"[{"type":"Feature","id":"roads.3","geometry":null,"properties":{"name":"Third"}}]"#,
        ));
        let mut features = store
            .query(&QueryContext::new("external-wfs", 1), query.clone())
            .await
            .unwrap();
        let feature = features.next().await.unwrap().unwrap();
        assert_eq!(feature.id, "roads.3");
        assert_eq!(feature.values["name"], Value::String("Third".to_owned()));
        assert!(features.next().await.is_none());

        let store = wfs_store(response(
            r#"[{"type":"Feature","id":"roads.1","geometry":null,"properties":{"name":"One"}},{"type":"Feature","id":"roads.2","geometry":null,"properties":{"name":"Two"}}]"#,
        ));
        assert_eq!(
            store
                .query(&QueryContext::new("external-wfs-limit", 1), query)
                .await
                .err(),
            Some(StoreError::FeatureLimitExceeded)
        );
    }

    #[tokio::test]
    async fn a_service_that_is_away_is_told_apart_from_one_that_fails() {
        let query = Query {
            type_name: "remote:roads".to_owned(),
            properties: None,
            predicate: None,
            bbox: None,
            sort: Vec::new(),
            offset: 0,
            limit: Some(1),
        };
        for (status, expected, discovery) in [
            (
                503,
                StoreError::Unavailable,
                ExternalServiceError::Unavailable,
            ),
            (500, StoreError::Backend, ExternalServiceError::HttpStatus),
        ] {
            let answer = || TransportResponse {
                status,
                content_type: Some("text/plain".to_owned()),
                location: None,
                body: b"no".to_vec(),
            };
            // After the one answer the connection fails, as when a proxy stops too.
            let error = wfs_store(answer())
                .query(&QueryContext::new("external-wfs-away", 1), query.clone())
                .await
                .err();
            assert_eq!(error, Some(expected), "{status}");
            let error = service_client_responses(vec![answer(), answer()])
                .fetch_wms("https://maps.example.com/wms", |_| true)
                .await
                .err();
            assert_eq!(error, Some(discovery), "{status}");
        }
    }

    #[tokio::test]
    async fn external_runtime_revalidates_wfs_and_wms_redirect_targets() {
        let redirect = || TransportResponse {
            status: 302,
            content_type: None,
            location: Some("https://internal.example/final".to_owned()),
            body: Vec::new(),
        };
        let query = Query {
            type_name: "remote:roads".to_owned(),
            properties: None,
            predicate: None,
            bbox: None,
            sort: Vec::new(),
            offset: 0,
            limit: Some(1),
        };
        let feature_store = wfs_store(redirect());
        assert_eq!(
            feature_store
                .query(&QueryContext::new("external-wfs-redirect", 1), query)
                .await
                .err(),
            Some(StoreError::Backend)
        );
        assert_eq!(
            feature_store.metrics_snapshot(),
            OutboundHttpMetricsSnapshot {
                logical_requests: 1,
                attempts: 1,
                ..OutboundHttpMetricsSnapshot::default()
            }
        );

        let capabilities =
            br#"<WMS_Capabilities version="1.3.0" xmlns="http://www.opengis.net/wms">
          <Service><Title>Maps</Title></Service><Capability><Request><GetMap>
          <Format>image/png</Format></GetMap></Request><Layer><Title>Root</Title>
          <CRS>EPSG:3857</CRS><Layer><Name>remote:map</Name><Title>Map</Title>
          <BoundingBox CRS="EPSG:3857" minx="0" miny="0" maxx="1" maxy="1"/>
          </Layer></Layer></Capability></WMS_Capabilities>"#;
        let client = service_client_responses(vec![
            TransportResponse {
                status: 200,
                content_type: Some("application/xml".to_owned()),
                location: None,
                body: capabilities.to_vec(),
            },
            redirect(),
        ]);
        let url_check: Arc<dyn Fn(&str) -> bool + Send + Sync> = Arc::new(|_| true);
        let discovered = client
            .discover_wms_runtime("https://maps.example.com/wms", Arc::clone(&url_check))
            .await
            .unwrap();
        let map_store = client
            .wms_store(
                "https://maps.example.com/wms",
                &discovered.version,
                discovered.layers[0].clone(),
                &discovered,
                url_check,
            )
            .unwrap();
        let context = QueryContext::new("external-wms-redirect", 1).with_max_pixels(1);
        let query = RasterQuery {
            coverage_name: "remote:map".to_owned(),
            envelope: tastegeo_geometry::Envelope::new(0.0, 0.0, 1.0, 1.0),
            crs: tastegeo_crs::CrsId::Epsg(3857),
            width: 1,
            height: 1,
            bands: vec![0],
            resampling: ResamplingMethod::Nearest,
        };
        assert_eq!(
            map_store.query_raster(&context, query).await.err(),
            Some(StoreError::Backend)
        );
        assert_eq!(
            client.metrics_snapshot(),
            OutboundHttpMetricsSnapshot {
                logical_requests: 2,
                attempts: 2,
                accepted_responses: 1,
                ..OutboundHttpMetricsSnapshot::default()
            }
        );
    }

    #[test]
    fn wfs20_pushes_bbox_axis_order_and_typed_sort_as_bounded_kvp() {
        let response = TransportResponse {
            status: 200,
            content_type: Some("application/geo+json".to_owned()),
            location: None,
            body: br#"{"type":"FeatureCollection","features":[]}"#.to_vec(),
        };
        let store = wfs_store(response);
        let query = Query {
            type_name: "remote:roads".to_owned(),
            properties: None,
            predicate: None,
            bbox: Some((
                tastegeo_geometry::Envelope::new(127.0, 37.0, 128.0, 38.0),
                tastegeo_crs::CrsId::Epsg(4326),
            )),
            sort: vec![tastegeo_datastore_api::SortBy {
                property: "name".to_owned(),
                direction: SortDirection::Descending,
            }],
            offset: 0,
            limit: Some(1),
        };
        let url = Url::parse(&store.get_feature_url(&query, 1).unwrap()).unwrap();
        let parameters = url.query_pairs().into_owned().collect::<BTreeMap<_, _>>();
        assert_eq!(parameters["bbox"], "37,127,38,128,EPSG:4326");
        assert_eq!(parameters["sortBy"], "name+D");
        assert!(store.capabilities().supports(Capability::Bbox));
        assert!(store.capabilities().supports(Capability::Sort));
    }

    #[test]
    fn wfs20_pushes_bounded_fes20_scalar_predicates_and_rejects_unsupported_variants() {
        let response = TransportResponse {
            status: 200,
            content_type: Some("application/geo+json".to_owned()),
            location: None,
            body: br#"{"type":"FeatureCollection","features":[]}"#.to_vec(),
        };
        let mut store = wfs_store(response);
        let mut query = Query {
            type_name: "remote:roads".to_owned(),
            properties: None,
            predicate: Some(Predicate::And(vec![
                Predicate::Compare {
                    property: "name".to_owned(),
                    operator: Comparison::Equal,
                    literal: Literal::String("A&B <road>".to_owned()),
                },
                Predicate::Like {
                    property: "name".to_owned(),
                    pattern: "main%".to_owned(),
                    case_sensitive: false,
                },
                Predicate::IsNull {
                    property: "name".to_owned(),
                },
            ])),
            bbox: None,
            sort: Vec::new(),
            offset: 0,
            limit: Some(1),
        };
        query.validate(&store.schema).unwrap();
        let url = Url::parse(&store.get_feature_url(&query, 1).unwrap()).unwrap();
        let parameters = url.query_pairs().into_owned().collect::<BTreeMap<_, _>>();
        let filter = &parameters["filter"];
        assert!(
            filter.starts_with(
                r#"<fes:Filter xmlns:fes="http://www.opengis.net/fes/2.0" xmlns:gml="http://www.opengis.net/gml/3.2"><fes:And>"#
            )
        );
        assert!(filter.contains("<fes:Literal>A&amp;B &lt;road&gt;</fes:Literal>"));
        assert!(filter.contains(
            r#"<fes:PropertyIsLike wildCard="%" singleChar="_" escapeChar="\" matchCase="false">"#
        ));
        assert!(filter.ends_with("</fes:And></fes:Filter>"));
        assert!(store.capabilities().supports(Capability::Filter));

        store.schema.attributes.push(AttributeDescriptor {
            name: "geom".to_owned(),
            data_type: DataType::Geometry,
            nullable: true,
            write_mode: AttributeWriteMode::Required,
        });
        store.schema.geometry_attribute = Some("geom".to_owned());
        store.schema.crs = Some(tastegeo_crs::CrsId::Epsg(4326));
        query.predicate = Some(Predicate::Compare {
            property: "name".to_owned(),
            operator: Comparison::Equal,
            literal: Literal::String("main".to_owned()),
        });
        query.bbox = Some((
            tastegeo_geometry::Envelope::new(127.0, 37.0, 128.0, 38.0),
            tastegeo_crs::CrsId::Epsg(4326),
        ));
        query.validate(&store.schema).unwrap();
        let url = Url::parse(&store.get_feature_url(&query, 1).unwrap()).unwrap();
        let parameters = url.query_pairs().into_owned().collect::<BTreeMap<_, _>>();
        assert!(!parameters.contains_key("bbox"));
        assert!(parameters["filter"].contains("<fes:And>"));
        assert!(parameters["filter"].contains(
            "<fes:BBOX><fes:ValueReference>geom</fes:ValueReference><gml:Envelope srsName=\"EPSG:4326\"><gml:lowerCorner>37 127</gml:lowerCorner><gml:upperCorner>38 128</gml:upperCorner>"
        ));

        query.bbox = None;
        query.predicate = Some(Predicate::Exclude);
        assert_eq!(
            store.get_feature_url(&query, 1),
            Err(StoreError::InvalidQuery)
        );
    }

    #[test]
    fn wfs20_pushes_lowered_scalar_temporal_period_with_url_encoding() {
        let response = TransportResponse {
            status: 200,
            content_type: Some("application/geo+json".to_owned()),
            location: None,
            body: br#"{"type":"FeatureCollection","features":[]}"#.to_vec(),
        };
        let mut store = wfs_store(response);
        store.schema.attributes.push(AttributeDescriptor {
            name: "occurred".to_owned(),
            data_type: DataType::Date,
            nullable: false,
            write_mode: AttributeWriteMode::Required,
        });
        let query = Query {
            type_name: "remote:roads".to_owned(),
            properties: None,
            predicate: Some(Predicate::And(vec![
                Predicate::Compare {
                    property: "occurred".to_owned(),
                    operator: Comparison::Greater,
                    literal: Literal::String("2024-02-28".to_owned()),
                },
                Predicate::Compare {
                    property: "occurred".to_owned(),
                    operator: Comparison::Less,
                    literal: Literal::String("2024-03-01".to_owned()),
                },
            ])),
            bbox: None,
            sort: Vec::new(),
            offset: 0,
            limit: Some(1),
        };
        query.validate(&store.schema).unwrap();
        let url = Url::parse(&store.get_feature_url(&query, 1).unwrap()).unwrap();
        let parameters = url.query_pairs().into_owned().collect::<BTreeMap<_, _>>();
        let filter = &parameters["filter"];
        assert!(filter.contains(
            "<fes:PropertyIsGreaterThan><fes:ValueReference>occurred</fes:ValueReference><fes:Literal>2024-02-28</fes:Literal></fes:PropertyIsGreaterThan>"
        ));
        assert!(filter.contains(
            "<fes:PropertyIsLessThan><fes:ValueReference>occurred</fes:ValueReference><fes:Literal>2024-03-01</fes:Literal></fes:PropertyIsLessThan>"
        ));
        assert!(!url.as_str().contains("<fes:"));
    }

    #[test]
    fn wfs20_pushes_typed_arithmetic_and_allowlisted_function_comparisons() {
        let response = TransportResponse {
            status: 200,
            content_type: Some("application/geo+json".to_owned()),
            location: None,
            body: br#"{"type":"FeatureCollection","features":[]}"#.to_vec(),
        };
        let mut store = wfs_store(response);
        store.schema.attributes.push(AttributeDescriptor {
            name: "lanes".to_owned(),
            data_type: DataType::Int32,
            nullable: false,
            write_mode: AttributeWriteMode::Required,
        });
        let mut query = Query {
            type_name: "remote:roads".to_owned(),
            properties: None,
            predicate: Some(Predicate::ArithmeticCompare {
                property: "lanes".to_owned(),
                arithmetic: Arithmetic::Add,
                operand: Literal::Int64(1),
                comparison: Comparison::GreaterOrEqual,
                target: Literal::Int64(4),
            }),
            bbox: None,
            sort: Vec::new(),
            offset: 0,
            limit: Some(1),
        };
        query.validate(&store.schema).unwrap();
        let url = Url::parse(&store.get_feature_url(&query, 1).unwrap()).unwrap();
        let parameters = url.query_pairs().into_owned().collect::<BTreeMap<_, _>>();
        assert!(parameters["filter"].contains(
            "<fes:PropertyIsGreaterThanOrEqualTo><fes:Add><fes:ValueReference>lanes</fes:ValueReference><fes:Literal>1</fes:Literal></fes:Add><fes:Literal>4</fes:Literal></fes:PropertyIsGreaterThanOrEqualTo>"
        ));

        query.predicate = Some(Predicate::FunctionCompare {
            property: "name".to_owned(),
            function: StringFunction::LowerCase,
            comparison: Comparison::Equal,
            literal: Literal::String("main".to_owned()),
        });
        query.validate(&store.schema).unwrap();
        let url = Url::parse(&store.get_feature_url(&query, 1).unwrap()).unwrap();
        let parameters = url.query_pairs().into_owned().collect::<BTreeMap<_, _>>();
        assert!(parameters["filter"].contains(
            "<fes:PropertyIsEqualTo><fes:Function name=\"strToLowerCase\"><fes:ValueReference>name</fes:ValueReference></fes:Function><fes:Literal>main</fes:Literal></fes:PropertyIsEqualTo>"
        ));
    }

    #[test]
    fn wfs20_pushes_xy_spatial_predicates_and_rejects_z_geometry() {
        let response = TransportResponse {
            status: 200,
            content_type: Some("application/geo+json".to_owned()),
            location: None,
            body: br#"{"type":"FeatureCollection","features":[]}"#.to_vec(),
        };
        let mut store = wfs_store(response);
        store.schema.attributes.push(AttributeDescriptor {
            name: "geom".to_owned(),
            data_type: DataType::Geometry,
            nullable: true,
            write_mode: AttributeWriteMode::Required,
        });
        store.schema.geometry_attribute = Some("geom".to_owned());
        store.schema.crs = Some(tastegeo_crs::CrsId::Epsg(4326));
        let mut query = Query {
            type_name: "remote:roads".to_owned(),
            properties: None,
            predicate: Some(Predicate::Spatial {
                property: "geom".to_owned(),
                relation: SpatialRelation::Intersects,
                geometry: tastegeo_geometry::Geometry::Point(Some(
                    tastegeo_geometry::Coordinate::xy(127.0, 37.0),
                )),
                crs: tastegeo_crs::CrsId::Epsg(4326),
            }),
            bbox: None,
            sort: Vec::new(),
            offset: 0,
            limit: Some(1),
        };
        query.validate(&store.schema).unwrap();
        let url = Url::parse(&store.get_feature_url(&query, 1).unwrap()).unwrap();
        let parameters = url.query_pairs().into_owned().collect::<BTreeMap<_, _>>();
        assert!(parameters["filter"].contains(
            "<fes:Intersects><fes:ValueReference>geom</fes:ValueReference><gml:Point srsName=\"EPSG:4326\"><gml:pos>37 127</gml:pos></gml:Point></fes:Intersects>"
        ));

        query.predicate = Some(Predicate::Spatial {
            property: "geom".to_owned(),
            relation: SpatialRelation::Contains,
            geometry: tastegeo_geometry::Geometry::MultiPoint(vec![
                Some(tastegeo_geometry::Coordinate::xy(127.0, 37.0)),
                Some(tastegeo_geometry::Coordinate::xy(128.0, 38.0)),
            ]),
            crs: tastegeo_crs::CrsId::Epsg(4326),
        });
        query.validate(&store.schema).unwrap();
        let url = Url::parse(&store.get_feature_url(&query, 1).unwrap()).unwrap();
        let parameters = url.query_pairs().into_owned().collect::<BTreeMap<_, _>>();
        assert!(parameters["filter"].contains(
            "<gml:MultiPoint srsName=\"EPSG:4326\"><gml:pointMember><gml:Point srsName=\"EPSG:4326\"><gml:pos>37 127</gml:pos></gml:Point></gml:pointMember>"
        ));

        query.predicate = Some(Predicate::Spatial {
            property: "geom".to_owned(),
            relation: SpatialRelation::Intersects,
            geometry: tastegeo_geometry::Geometry::Point(Some(tastegeo_geometry::Coordinate {
                x: 127.0,
                y: 37.0,
                z: Some(10.0),
            })),
            crs: tastegeo_crs::CrsId::Epsg(4326),
        });
        assert_eq!(
            store.get_feature_url(&query, 1),
            Err(StoreError::InvalidQuery)
        );

        query.predicate = Some(Predicate::Spatial {
            property: "geom".to_owned(),
            relation: SpatialRelation::Intersects,
            geometry: tastegeo_geometry::Geometry::LineString(
                (0_u16..=256_u16)
                    .map(|index| {
                        let value = f64::from(index);
                        tastegeo_geometry::Coordinate::xy(value, value)
                    })
                    .collect(),
            ),
            crs: tastegeo_crs::CrsId::Epsg(4326),
        });
        assert_eq!(
            store.get_feature_url(&query, 1),
            Err(StoreError::InvalidQuery)
        );
    }

    #[test]
    fn wfs20_pushes_bounded_distance_predicates_and_rejects_invalid_distance() {
        let response = TransportResponse {
            status: 200,
            content_type: Some("application/geo+json".to_owned()),
            location: None,
            body: br#"{"type":"FeatureCollection","features":[]}"#.to_vec(),
        };
        let mut store = wfs_store(response);
        store.schema.attributes.push(AttributeDescriptor {
            name: "geom".to_owned(),
            data_type: DataType::Geometry,
            nullable: true,
            write_mode: AttributeWriteMode::Required,
        });
        store.schema.geometry_attribute = Some("geom".to_owned());
        store.schema.crs = Some(tastegeo_crs::CrsId::Epsg(3857));
        let mut query = Query {
            type_name: "remote:roads".to_owned(),
            properties: None,
            predicate: Some(Predicate::Distance {
                property: "geom".to_owned(),
                within: true,
                geometry: tastegeo_geometry::Geometry::Point(Some(
                    tastegeo_geometry::Coordinate::xy(1.0, 2.0),
                )),
                crs: tastegeo_crs::CrsId::Epsg(3857),
                distance: 1.5,
                unit: DistanceUnit::Kilometre,
            }),
            bbox: None,
            sort: Vec::new(),
            offset: 0,
            limit: Some(1),
        };
        query.validate(&store.schema).unwrap();
        let url = Url::parse(&store.get_feature_url(&query, 1).unwrap()).unwrap();
        let parameters = url.query_pairs().into_owned().collect::<BTreeMap<_, _>>();
        assert!(parameters["filter"].contains(
            "<fes:DWithin><fes:ValueReference>geom</fes:ValueReference><gml:Point srsName=\"EPSG:3857\"><gml:pos>1 2</gml:pos></gml:Point><fes:Distance uom=\"km\">1.5</fes:Distance></fes:DWithin>"
        ));

        let Some(Predicate::Distance { distance, .. }) = query.predicate.as_mut() else {
            panic!("distance predicate expected");
        };
        *distance = -1.0;
        assert_eq!(
            store.get_feature_url(&query, 1),
            Err(StoreError::InvalidQuery)
        );
    }

    #[tokio::test]
    async fn wms_runtime_discovers_bounds_and_decodes_bounded_png_bands() {
        let capabilities =
            br#"<WMS_Capabilities version="1.3.0" xmlns="http://www.opengis.net/wms">
              <Service><Title>Maps</Title></Service><Capability><Request><GetMap>
                <Format>image/png</Format></GetMap></Request><Layer><Title>Root</Title>
                <CRS>EPSG:4326</CRS><Layer><Name>remote:map</Name><Title>Map</Title>
                  <BoundingBox CRS="EPSG:4326" minx="-90" miny="-180" maxx="90" maxy="180"/>
                </Layer></Layer></Capability></WMS_Capabilities>"#;
        let png = rgba_png(2, 1, &[10, 20, 30, 40, 50, 60, 70, 80]);
        let response = |content_type: &str, body: &[u8]| TransportResponse {
            status: 200,
            content_type: Some(content_type.to_owned()),
            location: None,
            body: body.to_vec(),
        };
        let client = service_client_responses(vec![
            response("application/xml", capabilities),
            response("image/png", &png),
        ]);
        let policy: Arc<dyn Fn(&str) -> bool + Send + Sync> = Arc::new(|_| true);
        let discovered = client
            .discover_wms_runtime(
                "https://maps.example.com/wms?request=GetCapabilities",
                Arc::clone(&policy),
            )
            .await
            .unwrap();
        let store = client
            .wms_store(
                "https://maps.example.com/wms",
                &discovered.version,
                discovered.layers[0].clone(),
                &discovered,
                Arc::clone(&policy),
            )
            .unwrap();
        let context = QueryContext::new("external-wms-map", 1).with_max_pixels(2);
        let schema = store.coverage_schema(&context, "remote:map").await.unwrap();
        assert_eq!(
            schema.envelope,
            tastegeo_geometry::Envelope::new(-180.0, -90.0, 180.0, 90.0)
        );
        let query = RasterQuery {
            coverage_name: "remote:map".to_owned(),
            envelope: schema.envelope,
            crs: schema.crs,
            width: 2,
            height: 1,
            bands: vec![0, 3],
            resampling: ResamplingMethod::Nearest,
        };
        let mut chunks = store.query_raster(&context, query).await.unwrap();
        assert_eq!(chunks.next().await.unwrap().unwrap().data, vec![10, 50]);
        assert_eq!(chunks.next().await.unwrap().unwrap().data, vec![40, 80]);
        assert!(chunks.next().await.is_none());
    }

    #[tokio::test]
    async fn wms_runtime_falls_back_to_bounded_jpeg_and_synthesizes_alpha() {
        let capabilities =
            br#"<WMS_Capabilities version="1.3.0" xmlns="http://www.opengis.net/wms">
              <Service><Title>Maps</Title></Service><Capability><Request><GetMap>
                <Format>image/jpeg</Format></GetMap></Request><Layer><Title>Root</Title>
                <CRS>EPSG:3857</CRS><Layer><Name>remote:map</Name><Title>Map</Title>
                  <BoundingBox CRS="EPSG:3857" minx="0" miny="0" maxx="2" maxy="1"/>
                </Layer></Layer></Capability></WMS_Capabilities>"#;
        let jpeg = rgb_jpeg(2, 1, &[90, 120, 150, 90, 120, 150]);
        let response = |content_type: &str, body: &[u8]| TransportResponse {
            status: 200,
            content_type: Some(content_type.to_owned()),
            location: None,
            body: body.to_vec(),
        };
        let client = service_client_responses(vec![
            response("application/xml", capabilities),
            response("image/jpeg", &jpeg),
        ]);
        let policy: Arc<dyn Fn(&str) -> bool + Send + Sync> = Arc::new(|_| true);
        let discovered = client
            .discover_wms_runtime("https://maps.example.com/wms", Arc::clone(&policy))
            .await
            .unwrap();
        let store = client
            .wms_store(
                "https://maps.example.com/wms",
                &discovered.version,
                discovered.layers[0].clone(),
                &discovered,
                Arc::clone(&policy),
            )
            .unwrap();
        let context = QueryContext::new("external-wms-jpeg", 1).with_max_pixels(2);
        let schema = store.coverage_schema(&context, "remote:map").await.unwrap();
        let query = RasterQuery {
            coverage_name: "remote:map".to_owned(),
            envelope: schema.envelope,
            crs: schema.crs,
            width: 2,
            height: 1,
            bands: vec![0, 1, 2, 3],
            resampling: ResamplingMethod::Nearest,
        };
        let url = Url::parse(&store.get_map_url(&query).unwrap()).unwrap();
        let parameters = url.query_pairs().into_owned().collect::<BTreeMap<_, _>>();
        assert_eq!(parameters["format"], "image/jpeg");
        assert_eq!(parameters["transparent"], "FALSE");
        let mut chunks = store.query_raster(&context, query).await.unwrap();
        for expected in [90_u8, 120, 150] {
            let data = chunks.next().await.unwrap().unwrap().data;
            assert!(data.iter().all(|value| value.abs_diff(expected) <= 3));
        }
        assert_eq!(chunks.next().await.unwrap().unwrap().data, vec![255, 255]);
        assert!(chunks.next().await.is_none());
    }

    #[tokio::test]
    async fn wms_runtime_executes_bounded_json_feature_info_with_axis_order() {
        let capabilities =
            br#"<WMS_Capabilities version="1.3.0" xmlns="http://www.opengis.net/wms">
              <Service><Title>Maps</Title></Service><Capability><Request>
                <GetMap><Format>image/png</Format></GetMap>
                <GetFeatureInfo><Format>application/json</Format></GetFeatureInfo></Request>
                <Layer><Title>Root</Title><CRS>EPSG:4326</CRS>
                  <Layer queryable="1"><Name>remote:map</Name><Title>Map</Title>
                    <BoundingBox CRS="EPSG:4326" minx="37" miny="127" maxx="38" maxy="128"/>
                  </Layer></Layer></Capability></WMS_Capabilities>"#;
        let body = br#"{"type":"FeatureCollection","features":[]}"#;
        let response = |content_type: &str, body: &[u8]| TransportResponse {
            status: 200,
            content_type: Some(content_type.to_owned()),
            location: None,
            body: body.to_vec(),
        };
        let client = service_client_responses(vec![
            response("application/xml", capabilities),
            response("application/json", body),
        ]);
        let policy: Arc<dyn Fn(&str) -> bool + Send + Sync> = Arc::new(|_| true);
        let discovered = client
            .discover_wms_runtime("https://maps.example.com/wms", Arc::clone(&policy))
            .await
            .unwrap();
        let store = client
            .wms_store(
                "https://maps.example.com/wms",
                &discovered.version,
                discovered.layers[0].clone(),
                &discovered,
                policy,
            )
            .unwrap();
        assert!(store.capabilities().supports(Capability::RasterFeatureInfo));
        let context = QueryContext::new("external-wms-feature-info", 2).with_max_pixels(100);
        let query = RasterFeatureInfoQuery {
            coverage_name: "remote:map".to_owned(),
            envelope: tastegeo_geometry::Envelope::new(127.0, 37.0, 128.0, 38.0),
            crs: tastegeo_crs::CrsId::Epsg(4326),
            width: 10,
            height: 10,
            pixel_x: 5,
            pixel_y: 4,
            feature_count: 2,
            buffer: 1,
            format: RasterFeatureInfoFormat::Json,
            property_names: vec!["name".to_owned()],
            max_output_bytes: 4_096,
        };
        let url = Url::parse(
            &store
                .get_feature_info_url_for_layers(&query, "application/json", &store.layer)
                .unwrap(),
        )
        .unwrap();
        let parameters = url.query_pairs().into_owned().collect::<BTreeMap<_, _>>();
        assert_eq!(parameters["bbox"], "37,127,38,128");
        assert_eq!(parameters["i"], "5");
        assert_eq!(parameters["propertyname"], "name");
        assert_eq!(
            store.query_feature_info(&context, query).await.unwrap(),
            body
        );
    }

    #[tokio::test]
    async fn wms_group_runtime_preserves_one_upstream_multi_layer_feature_info() {
        let capabilities =
            br#"<WMS_Capabilities version="1.3.0" xmlns="http://www.opengis.net/wms">
              <Service><Title>Maps</Title></Service><Capability><Request>
                <GetMap><Format>image/png</Format></GetMap>
                <GetFeatureInfo><Format>application/json</Format></GetFeatureInfo></Request>
                <Layer><Title>Root</Title><CRS>EPSG:3857</CRS>
                  <Layer queryable="1"><Name>remote:a</Name><Title>A</Title>
                    <BoundingBox CRS="EPSG:3857" minx="0" miny="0" maxx="10" maxy="10"/>
                  </Layer>
                  <Layer queryable="1"><Name>remote:b</Name><Title>B</Title>
                    <BoundingBox CRS="EPSG:3857" minx="0" miny="0" maxx="10" maxy="10"/>
                  </Layer>
                </Layer></Capability></WMS_Capabilities>"#;
        let body = br#"{"type":"FeatureCollection","features":[]}"#;
        let response = |content_type: &str, body: &[u8]| TransportResponse {
            status: 200,
            content_type: Some(content_type.to_owned()),
            location: None,
            body: body.to_vec(),
        };
        let client = service_client_responses(vec![
            response("application/xml", capabilities),
            response("application/json", body),
        ]);
        let policy: Arc<dyn Fn(&str) -> bool + Send + Sync> = Arc::new(|_| true);
        let discovered = client
            .discover_wms_runtime("https://maps.example.com/wms", Arc::clone(&policy))
            .await
            .unwrap();
        let store = client
            .wms_group_store(
                "https://maps.example.com/wms",
                &discovered.version,
                discovered.layers.clone(),
                &discovered,
                &policy,
            )
            .unwrap();
        let query = |coverage_name: &str| RasterFeatureInfoQuery {
            coverage_name: coverage_name.to_owned(),
            envelope: tastegeo_geometry::Envelope::new(0.0, 0.0, 10.0, 10.0),
            crs: tastegeo_crs::CrsId::Epsg(3857),
            width: 10,
            height: 10,
            pixel_x: 5,
            pixel_y: 4,
            feature_count: 2,
            buffer: 1,
            format: RasterFeatureInfoFormat::Json,
            property_names: vec!["name".to_owned()],
            max_output_bytes: 4_096,
        };
        let first = query("remote:a");
        let child = store.stores.get("remote:a").unwrap();
        let url = Url::parse(
            &child
                .get_feature_info_url_for_layers(&first, "application/json", "remote:a,remote:b")
                .unwrap(),
        )
        .unwrap();
        let parameters = url.query_pairs().into_owned().collect::<BTreeMap<_, _>>();
        assert_eq!(parameters["layers"], "remote:a,remote:b");
        assert_eq!(parameters["query_layers"], "remote:a,remote:b");
        let context = QueryContext::new("external-wms-group-feature-info", 2).with_max_pixels(100);
        assert_eq!(
            store
                .query_feature_info_batch(&context, vec![query("remote:a"), query("remote:a")],)
                .await,
            Err(StoreError::InvalidQuery)
        );
        let mut mismatched = query("remote:b");
        mismatched.pixel_x = 6;
        assert_eq!(
            store
                .query_feature_info_batch(&context, vec![query("remote:a"), mismatched])
                .await,
            Err(StoreError::InvalidQuery)
        );
        assert_eq!(
            store
                .query_feature_info_batch(
                    &context,
                    (0..=MAX_FEATURE_INFO_LAYERS)
                        .map(|_| query("remote:a"))
                        .collect(),
                )
                .await,
            Err(StoreError::RasterLimitExceeded)
        );
        assert_eq!(
            store
                .query_feature_info_batch(&context, vec![first, query("remote:b")])
                .await
                .unwrap(),
            body
        );
    }

    #[tokio::test]
    async fn wms111_runtime_uses_xy_and_accepts_bounded_text_and_gml() {
        let capabilities = br#"<WMT_MS_Capabilities version="1.1.1">
              <Service><Title>Maps</Title></Service><Capability><Request>
                <GetMap><Format>image/png</Format></GetMap>
                <GetFeatureInfo><Format>text/plain</Format>
                  <Format>application/vnd.ogc.gml</Format></GetFeatureInfo></Request>
                <Layer><Title>Root</Title><SRS>EPSG:4326</SRS>
                  <Layer queryable="1"><Name>remote:map</Name><Title>Map</Title>
                    <BoundingBox SRS="EPSG:4326" minx="127" miny="37" maxx="128" maxy="38"/>
                  </Layer></Layer></Capability></WMT_MS_Capabilities>"#;
        let text_body = b"name=sample";
        let gml_body = br#"<gml:FeatureCollection xmlns:gml="http://www.opengis.net/gml"/>"#;
        let response = |content_type: &str, body: &[u8]| TransportResponse {
            status: 200,
            content_type: Some(content_type.to_owned()),
            location: None,
            body: body.to_vec(),
        };
        let client = service_client_responses(vec![
            response("application/xml", capabilities),
            response("text/plain; charset=UTF-8", text_body),
            response("application/vnd.ogc.gml", gml_body),
        ]);
        let policy: Arc<dyn Fn(&str) -> bool + Send + Sync> = Arc::new(|_| true);
        let discovered = client
            .discover_wms_runtime("https://maps.example.com/wms", Arc::clone(&policy))
            .await
            .unwrap();
        let store = client
            .wms_store(
                "https://maps.example.com/wms",
                &discovered.version,
                discovered.layers[0].clone(),
                &discovered,
                policy,
            )
            .unwrap();
        let context = QueryContext::new("external-wms-111-feature-info", 2).with_max_pixels(100);
        let mut query = RasterFeatureInfoQuery {
            coverage_name: "remote:map".to_owned(),
            envelope: tastegeo_geometry::Envelope::new(127.0, 37.0, 128.0, 38.0),
            crs: tastegeo_crs::CrsId::Epsg(4326),
            width: 10,
            height: 10,
            pixel_x: 5,
            pixel_y: 4,
            feature_count: 2,
            buffer: 1,
            format: RasterFeatureInfoFormat::Text,
            property_names: Vec::new(),
            max_output_bytes: 4_096,
        };
        let url = Url::parse(
            &store
                .get_feature_info_url_for_layers(&query, "text/plain", &store.layer)
                .unwrap(),
        )
        .unwrap();
        let parameters = url.query_pairs().into_owned().collect::<BTreeMap<_, _>>();
        assert_eq!(parameters["bbox"], "127,37,128,38");
        assert_eq!(parameters["srs"], "EPSG:4326");
        assert_eq!(parameters["x"], "5");
        assert_eq!(parameters["y"], "4");
        assert!(!parameters.contains_key("crs"));
        assert!(!parameters.contains_key("i"));
        assert_eq!(
            store
                .query_feature_info(&context, query.clone())
                .await
                .unwrap(),
            text_body
        );
        query.format = RasterFeatureInfoFormat::Gml;
        assert_eq!(
            store.query_feature_info(&context, query).await.unwrap(),
            gml_body
        );
    }

    #[tokio::test]
    async fn wms_runtime_rejects_untrusted_html_feature_info_before_transport() {
        let capabilities =
            br#"<WMS_Capabilities version="1.3.0" xmlns="http://www.opengis.net/wms">
              <Service><Title>Maps</Title></Service><Capability><Request>
                <GetMap><Format>image/png</Format></GetMap>
                <GetFeatureInfo><Format>text/html</Format></GetFeatureInfo></Request>
                <Layer><Title>Root</Title><CRS>EPSG:3857</CRS>
                  <Layer queryable="1"><Name>remote:map</Name><Title>Map</Title>
                    <BoundingBox CRS="EPSG:3857" minx="0" miny="0" maxx="10" maxy="10"/>
                  </Layer></Layer></Capability></WMS_Capabilities>"#;
        let client = service_client(TransportResponse {
            status: 200,
            content_type: Some("application/xml".to_owned()),
            location: None,
            body: capabilities.to_vec(),
        });
        let policy: Arc<dyn Fn(&str) -> bool + Send + Sync> = Arc::new(|_| true);
        let discovered = client
            .discover_wms_runtime("https://maps.example.com/wms", Arc::clone(&policy))
            .await
            .unwrap();
        let store = client
            .wms_store(
                "https://maps.example.com/wms",
                &discovered.version,
                discovered.layers[0].clone(),
                &discovered,
                policy,
            )
            .unwrap();
        assert!(!store.capabilities().supports(Capability::RasterFeatureInfo));
        let query = RasterFeatureInfoQuery {
            coverage_name: "remote:map".to_owned(),
            envelope: tastegeo_geometry::Envelope::new(0.0, 0.0, 10.0, 10.0),
            crs: tastegeo_crs::CrsId::Epsg(3857),
            width: 10,
            height: 10,
            pixel_x: 5,
            pixel_y: 5,
            feature_count: 1,
            buffer: 0,
            format: RasterFeatureInfoFormat::Html,
            property_names: Vec::new(),
            max_output_bytes: 4_096,
        };
        let context = QueryContext::new("external-wms-html", 1).with_max_pixels(100);
        assert!(matches!(
            store.query_feature_info(&context, query).await,
            Err(StoreError::UnsupportedCapability(
                Capability::RasterFeatureInfo
            ))
        ));
    }

    #[tokio::test]
    async fn wms_runtime_rejects_gml_feature_info_with_document_type() {
        let capabilities =
            br#"<WMS_Capabilities version="1.3.0" xmlns="http://www.opengis.net/wms">
              <Service><Title>Maps</Title></Service><Capability><Request>
                <GetMap><Format>image/png</Format></GetMap>
                <GetFeatureInfo><Format>application/vnd.ogc.gml</Format></GetFeatureInfo></Request>
                <Layer><Title>Root</Title><CRS>EPSG:3857</CRS>
                  <Layer queryable="1"><Name>remote:map</Name><Title>Map</Title>
                    <BoundingBox CRS="EPSG:3857" minx="0" miny="0" maxx="10" maxy="10"/>
                  </Layer></Layer></Capability></WMS_Capabilities>"#;
        let response = |content_type: &str, body: &[u8]| TransportResponse {
            status: 200,
            content_type: Some(content_type.to_owned()),
            location: None,
            body: body.to_vec(),
        };
        let client = service_client_responses(vec![
            response("application/xml", capabilities),
            response(
                "application/vnd.ogc.gml",
                br#"<!DOCTYPE feature [<!ENTITY x "unsafe">]><feature>&x;</feature>"#,
            ),
        ]);
        let policy: Arc<dyn Fn(&str) -> bool + Send + Sync> = Arc::new(|_| true);
        let discovered = client
            .discover_wms_runtime("https://maps.example.com/wms", Arc::clone(&policy))
            .await
            .unwrap();
        let store = client
            .wms_store(
                "https://maps.example.com/wms",
                &discovered.version,
                discovered.layers[0].clone(),
                &discovered,
                policy,
            )
            .unwrap();
        let query = RasterFeatureInfoQuery {
            coverage_name: "remote:map".to_owned(),
            envelope: tastegeo_geometry::Envelope::new(0.0, 0.0, 10.0, 10.0),
            crs: tastegeo_crs::CrsId::Epsg(3857),
            width: 10,
            height: 10,
            pixel_x: 5,
            pixel_y: 5,
            feature_count: 1,
            buffer: 0,
            format: RasterFeatureInfoFormat::Gml,
            property_names: Vec::new(),
            max_output_bytes: 4_096,
        };
        let context = QueryContext::new("external-wms-gml", 1).with_max_pixels(100);
        assert!(matches!(
            store.query_feature_info(&context, query).await,
            Err(StoreError::Backend)
        ));
    }

    #[tokio::test]
    async fn wms_runtime_stops_feature_info_at_request_output_ceiling() {
        let capabilities =
            br#"<WMS_Capabilities version="1.3.0" xmlns="http://www.opengis.net/wms">
              <Service><Title>Maps</Title></Service><Capability><Request>
                <GetMap><Format>image/png</Format></GetMap>
                <GetFeatureInfo><Format>application/json</Format></GetFeatureInfo></Request>
                <Layer><Title>Root</Title><CRS>EPSG:3857</CRS>
                  <Layer queryable="1"><Name>remote:map</Name><Title>Map</Title>
                    <BoundingBox CRS="EPSG:3857" minx="0" miny="0" maxx="10" maxy="10"/>
                  </Layer></Layer></Capability></WMS_Capabilities>"#;
        let response = |content_type: &str, body: &[u8]| TransportResponse {
            status: 200,
            content_type: Some(content_type.to_owned()),
            location: None,
            body: body.to_vec(),
        };
        let client = service_client_responses(vec![
            response("application/xml", capabilities),
            response(
                "application/json",
                br#"{"type":"FeatureCollection","features":[]}"#,
            ),
        ]);
        let policy: Arc<dyn Fn(&str) -> bool + Send + Sync> = Arc::new(|_| true);
        let discovered = client
            .discover_wms_runtime("https://maps.example.com/wms", Arc::clone(&policy))
            .await
            .unwrap();
        let store = client
            .wms_store(
                "https://maps.example.com/wms",
                &discovered.version,
                discovered.layers[0].clone(),
                &discovered,
                policy,
            )
            .unwrap();
        let query = RasterFeatureInfoQuery {
            coverage_name: "remote:map".to_owned(),
            envelope: tastegeo_geometry::Envelope::new(0.0, 0.0, 10.0, 10.0),
            crs: tastegeo_crs::CrsId::Epsg(3857),
            width: 10,
            height: 10,
            pixel_x: 5,
            pixel_y: 5,
            feature_count: 1,
            buffer: 0,
            format: RasterFeatureInfoFormat::Json,
            property_names: Vec::new(),
            max_output_bytes: 8,
        };
        let context = QueryContext::new("external-wms-output-limit", 1).with_max_pixels(100);
        assert!(matches!(
            store.query_feature_info(&context, query).await,
            Err(StoreError::RasterLimitExceeded)
        ));
    }

    #[test]
    fn parses_wfs_versions_types_and_output_formats() {
        let document = br#"<wfs:WFS_Capabilities version="2.0.0"
              xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:ows="http://www.opengis.net/ows/1.1">
              <ows:ServiceIdentification><ows:Title>Remote features</ows:Title></ows:ServiceIdentification>
              <ows:OperationsMetadata><ows:Operation name="GetFeature">
                <ows:Parameter name="outputFormat"><ows:AllowedValues>
                  <ows:Value>application/json</ows:Value><ows:Value>application/gml+xml; version=3.2</ows:Value>
                </ows:AllowedValues></ows:Parameter>
              </ows:Operation></ows:OperationsMetadata>
              <wfs:FeatureTypeList><wfs:FeatureType><wfs:Name>ns:roads</wfs:Name>
                <wfs:Title>Roads</wfs:Title><wfs:DefaultCRS>urn:ogc:def:crs:EPSG::4326</wfs:DefaultCRS>
              </wfs:FeatureType></wfs:FeatureTypeList>
            </wfs:WFS_Capabilities>"#;
        let parsed = parse_wfs_capabilities(document).unwrap();
        assert_eq!(parsed.service_title.as_deref(), Some("Remote features"));
        assert_eq!(parsed.feature_types[0].name, "ns:roads");
        assert!(parsed.output_formats.contains("application/json"));
    }

    #[test]
    fn parses_namespace_validated_wfs_feature_type_schema() {
        let document = br#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema"
              xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:feature="urn:demo"
              targetNamespace="urn:demo" elementFormDefault="qualified">
              <xs:element name="roads" type="feature:roadsType" substitutionGroup="gml:AbstractFeature"/>
              <xs:complexType name="roadsType"><xs:complexContent>
                <xs:extension base="gml:AbstractFeatureType"><xs:sequence>
                  <xs:element name="name" type="xs:string" minOccurs="1" nillable="false"/>
                  <xs:element name="lanes" type="xs:int" minOccurs="0"/>
                  <xs:element name="the_geom" type="gml:MultiCurvePropertyType" minOccurs="0" nillable="true"/>
                </xs:sequence></xs:extension>
              </xs:complexContent></xs:complexType>
            </xs:schema>"#;
        let schema =
            parse_wfs_feature_type_schema(document, "feature:roads", "urn:ogc:def:crs:EPSG::4326")
                .unwrap();
        assert_eq!(schema.name, "feature:roads");
        assert_eq!(schema.attributes.len(), 3);
        assert_eq!(schema.attributes[0].data_type, DataType::String);
        assert_eq!(schema.attributes[1].data_type, DataType::Int32);
        assert!(schema.attributes[1].nullable);
        assert_eq!(schema.geometry_attribute.as_deref(), Some("the_geom"));
        assert_eq!(schema.crs, Some(tastegeo_crs::CrsId::Epsg(4326)));
    }

    #[test]
    fn rejects_spoofed_ambiguous_or_list_wfs_schemas() {
        let valid = r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema"
              xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:f="urn:demo"
              targetNamespace="urn:demo"><xs:element name="roads" type="f:roadsType"/>
              <xs:complexType name="roadsType"><xs:sequence>
                <xs:element name="name" type="xs:string"/>
              </xs:sequence></xs:complexType></xs:schema>"#;
        let spoofed_root = valid
            .replacen("<xs:schema", "<evil:schema xmlns:evil=\"urn:evil\"", 1)
            .replacen("</xs:schema>", "</evil:schema>", 1);
        for invalid in [
            spoofed_root,
            valid.replace("<xs:sequence>", "<xs:sequence xmlns:xs=\"urn:evil\">"),
            valid.replace(
                "</xs:sequence>",
                "</xs:sequence><xs:sequence><xs:element name=\"other\" type=\"xs:string\"/></xs:sequence>",
            ),
            valid.replace("type=\"xs:string\"", "type=\"xs:string\" maxOccurs=\"unbounded\""),
            valid.replace("type=\"xs:string\"", "type=\"evil:ExecutableType\""),
        ] {
            assert_eq!(
                parse_wfs_feature_type_schema(
                    invalid.as_bytes(),
                    "f:roads",
                    "urn:ogc:def:crs:EPSG::4326",
                )
                .err(),
                Some(ExternalServiceError::InvalidCapabilities)
            );
        }
    }

    #[tokio::test]
    async fn fetches_describe_feature_type_only_through_outbound_policy() {
        let schema = br#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema"
              xmlns:f="urn:demo" targetNamespace="urn:demo">
              <xs:element name="roads" type="f:roadsType"/>
              <xs:complexType name="roadsType"><xs:sequence>
                <xs:element name="name" type="xs:string"/>
              </xs:sequence></xs:complexType></xs:schema>"#;
        let client = service_client(TransportResponse {
            status: 200,
            content_type: Some("application/xml".to_owned()),
            location: None,
            body: schema.to_vec(),
        });
        let parsed = client
            .fetch_wfs_schema(
                "https://maps.example.com/wfs?request=GetCapabilities",
                "f:roads",
                "EPSG:4326",
                |_| true,
            )
            .await
            .unwrap();
        assert_eq!(parsed.attributes.len(), 1);
        assert_eq!(parsed.attributes[0].name, "name");
    }

    #[tokio::test]
    async fn discovers_all_wfs_schemas_before_building_a_runtime_store() {
        let capabilities = br#"<wfs:WFS_Capabilities version="2.0.0"
              xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:ows="http://www.opengis.net/ows/1.1">
              <ows:OperationsMetadata><ows:Operation name="GetFeature">
                <ows:Parameter name="outputFormat"><ows:AllowedValues>
                  <ows:Value>application/json</ows:Value>
                </ows:AllowedValues></ows:Parameter>
              </ows:Operation></ows:OperationsMetadata>
              <wfs:FeatureTypeList><wfs:FeatureType><wfs:Name>f:roads</wfs:Name>
                <wfs:Title>Roads</wfs:Title><wfs:DefaultCRS>EPSG:4326</wfs:DefaultCRS>
              </wfs:FeatureType></wfs:FeatureTypeList>
            </wfs:WFS_Capabilities>"#;
        let schema = br#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema"
              xmlns:f="urn:demo" targetNamespace="urn:demo">
              <xs:element name="roads" type="f:roadsType"/>
              <xs:complexType name="roadsType"><xs:sequence>
                <xs:element name="name" type="xs:string"/>
              </xs:sequence></xs:complexType></xs:schema>"#;
        let response = |content_type: &str, body: &[u8]| TransportResponse {
            status: 200,
            content_type: Some(content_type.to_owned()),
            location: None,
            body: body.to_vec(),
        };
        let client = service_client_responses(vec![
            response("application/xml", capabilities),
            response("application/xml", schema),
            response(
                "application/geo+json",
                br#"{"type":"FeatureCollection","features":[{"type":"Feature","id":"roads.1","geometry":null,"properties":{"name":"One"}}]}"#,
            ),
        ]);
        let policy: Arc<dyn Fn(&str) -> bool + Send + Sync> = Arc::new(|_| true);
        let discovered = client
            .discover_wfs_schemas(
                "https://maps.example.com/wfs?request=GetCapabilities",
                Arc::clone(&policy),
            )
            .await
            .unwrap();
        assert_eq!(discovered.schemas.len(), 1);
        let store = client
            .wfs_store(
                "https://maps.example.com/wfs",
                discovered.schemas["f:roads"].clone(),
                policy,
            )
            .unwrap();
        let query = Query {
            type_name: "f:roads".to_owned(),
            properties: None,
            predicate: None,
            bbox: None,
            sort: Vec::new(),
            offset: 0,
            limit: Some(1),
        };
        let mut features = store
            .query(&QueryContext::new("wfs-discovery-runtime", 1), query)
            .await
            .unwrap();
        assert_eq!(features.next().await.unwrap().unwrap().id, "roads.1");
    }

    #[test]
    fn rejects_unsafe_duplicate_and_excessive_capabilities() {
        let dtd =
            br#"<!DOCTYPE x [<!ENTITY e SYSTEM "file:///x">]><WMS_Capabilities version="1.3.0"/>"#;
        assert_eq!(
            parse_wms_capabilities(dtd).err(),
            Some(ExternalServiceError::InvalidCapabilities)
        );
        let duplicate = br#"<WMS_Capabilities version="1.3.0"><Capability>
          <Request><GetMap><Format>image/png</Format></GetMap></Request>
          <Layer><Layer><Name>same</Name><CRS>EPSG:4326</CRS></Layer>
          <Layer><Name>same</Name><CRS>EPSG:3857</CRS></Layer></Layer>
        </Capability></WMS_Capabilities>"#;
        assert_eq!(
            parse_wms_capabilities(duplicate).err(),
            Some(ExternalServiceError::InvalidCapabilities)
        );
        assert_eq!(
            parse_wfs_capabilities(&vec![b'x'; MAX_CAPABILITIES_BYTES + 1]).err(),
            Some(ExternalServiceError::ResourceLimit)
        );
    }

    #[tokio::test]
    async fn fetches_only_successful_xml_capabilities_through_outbound_policy() {
        let wms = br#"<WMS_Capabilities version="1.3.0"><Service><Title>Maps</Title></Service>
          <Capability><Request><GetMap><Format>image/png</Format></GetMap></Request>
          <Layer><Layer queryable="true"><Name>roads</Name><Title>Roads</Title><CRS>EPSG:4326</CRS></Layer></Layer>
          </Capability></WMS_Capabilities>"#;
        let parsed = service_client(TransportResponse {
            status: 200,
            content_type: Some("application/xml; charset=UTF-8".to_owned()),
            location: None,
            body: wms.to_vec(),
        })
        .fetch_wms("https://maps.example.com/wms?service=WMS", |_| true)
        .await
        .unwrap();
        assert_eq!(parsed.layers[0].name, "roads");

        let wrong_status = service_client(TransportResponse {
            status: 500,
            content_type: Some("application/xml".to_owned()),
            location: None,
            body: wms.to_vec(),
        })
        .fetch_wms("https://maps.example.com/wms", |_| true)
        .await;
        assert_eq!(wrong_status.err(), Some(ExternalServiceError::HttpStatus));

        let wrong_type = service_client(TransportResponse {
            status: 200,
            content_type: Some("text/html".to_owned()),
            location: None,
            body: wms.to_vec(),
        })
        .fetch_wms("https://maps.example.com/wms", |_| true)
        .await;
        assert_eq!(wrong_type.err(), Some(ExternalServiceError::MediaType));
    }

    #[test]
    fn publishes_discovery_as_one_validated_non_mutating_catalog_snapshot() {
        let current = tastegeo_catalog::Catalog {
            workspaces: BTreeMap::from([(
                "demo".to_owned(),
                tastegeo_catalog::Workspace {
                    name: "demo".to_owned(),
                },
            )]),
            ..tastegeo_catalog::Catalog::default()
        };
        let map_capabilities = ExternalWmsCapabilities {
            version: "1.3.0".to_owned(),
            service_title: Some("Maps".to_owned()),
            map_formats: BTreeSet::from(["image/png".to_owned()]),
            feature_info_formats: BTreeSet::from(["application/json".to_owned()]),
            layers: vec![ExternalWmsLayer {
                name: "remote:roads".to_owned(),
                title: "Roads".to_owned(),
                queryable: true,
                crs: BTreeSet::from(["EPSG:3857".to_owned(), "EPSG:4326".to_owned()]),
                bounds: BTreeMap::from([(
                    "EPSG:4326".to_owned(),
                    tastegeo_geometry::Envelope::new(-180.0, -90.0, 180.0, 90.0),
                )]),
            }],
        };
        let published = catalog_with_external_wms(
            &current,
            "demo",
            "maps",
            "https://maps.example.com/wms?service=WMS",
            &map_capabilities,
        )
        .unwrap();
        assert!(current.stores.is_empty());
        assert!(matches!(
            published.stores["demo:maps"].endpoint,
            tastegeo_catalog::StoreEndpoint::ExternalWms { .. }
        ));
        let tastegeo_catalog::StoreEndpoint::ExternalWms {
            discovered_layers, ..
        } = &published.stores["demo:maps"].endpoint
        else {
            unreachable!();
        };
        assert_eq!(discovered_layers, &["remote:roads"]);
        assert_eq!(
            published.resources["demo:roads"].native_name.as_deref(),
            Some("remote:roads")
        );
        assert_eq!(
            published.resources["demo:roads"].native_crs.as_deref(),
            Some("EPSG:4326")
        );
        assert!(published.layers["demo:roads"].queryable);
        published.validate().unwrap();

        let feature_capabilities = ExternalWfsCapabilities {
            version: "2.0.0".to_owned(),
            service_title: None,
            output_formats: BTreeSet::from(["application/json".to_owned()]),
            feature_types: vec![ExternalWfsFeatureType {
                name: "remote:parcels".to_owned(),
                title: "Parcels".to_owned(),
                default_crs: "urn:ogc:def:crs:EPSG::4326".to_owned(),
            }],
        };
        let published = catalog_with_external_wfs(
            &published,
            "demo",
            "features",
            "https://maps.example.com/wfs?service=WFS",
            &feature_capabilities,
        )
        .unwrap();
        assert!(matches!(
            published.stores["demo:features"].endpoint,
            tastegeo_catalog::StoreEndpoint::ExternalWfs { .. }
        ));
        assert_eq!(
            published.resources["demo:parcels"].kind,
            tastegeo_catalog::ResourceKind::Feature
        );
        published.validate().unwrap();
    }

    #[test]
    fn catalog_publication_rejects_collisions_and_unsafe_endpoints_atomically() {
        let current = tastegeo_catalog::Catalog {
            workspaces: BTreeMap::from([(
                "demo".to_owned(),
                tastegeo_catalog::Workspace {
                    name: "demo".to_owned(),
                },
            )]),
            ..tastegeo_catalog::Catalog::default()
        };
        let capabilities = ExternalWmsCapabilities {
            version: "1.3.0".to_owned(),
            service_title: None,
            map_formats: BTreeSet::from(["image/png".to_owned()]),
            feature_info_formats: BTreeSet::new(),
            layers: vec![
                ExternalWmsLayer {
                    name: "one:roads".to_owned(),
                    title: "One".to_owned(),
                    queryable: false,
                    crs: BTreeSet::new(),
                    bounds: BTreeMap::from([(
                        "EPSG:4326".to_owned(),
                        tastegeo_geometry::Envelope::new(-180.0, -90.0, 180.0, 90.0),
                    )]),
                },
                ExternalWmsLayer {
                    name: "two:roads".to_owned(),
                    title: "Two".to_owned(),
                    queryable: false,
                    crs: BTreeSet::new(),
                    bounds: BTreeMap::from([(
                        "EPSG:4326".to_owned(),
                        tastegeo_geometry::Envelope::new(-180.0, -90.0, 180.0, 90.0),
                    )]),
                },
            ],
        };
        assert_eq!(
            catalog_with_external_wms(
                &current,
                "demo",
                "maps",
                "https://maps.example.com/wms",
                &capabilities,
            )
            .err(),
            Some(ExternalServiceError::CatalogPublication)
        );
        assert_eq!(
            catalog_with_external_wms(
                &current,
                "demo",
                "maps",
                "http://maps.example.com/wms",
                &ExternalWmsCapabilities {
                    layers: capabilities.layers[..1].to_vec(),
                    ..capabilities
                },
            )
            .err(),
            Some(ExternalServiceError::CatalogPublication)
        );
        assert!(current.stores.is_empty());
        assert!(current.resources.is_empty());
    }
}
