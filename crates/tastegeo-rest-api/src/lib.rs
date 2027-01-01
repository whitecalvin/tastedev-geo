#![doc = "JSON and XML administrative API contracts and atomic catalog mutations."]
#![forbid(unsafe_code)]

mod description;
mod service_versions;
pub use description::{BoundingBox, CoverageParameters, Keywords, ResourceDescription};
pub use service_versions::{VersionList, VersionValue};

use std::collections::BTreeMap;
use std::fmt::Write as _;

use quick_xml::{Reader, events::Event};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WorkspaceRef {
    pub name: String,
    pub href: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WorkspaceItems {
    pub workspace: Vec<WorkspaceRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WorkspaceList {
    pub workspaces: WorkspaceItems,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceBody {
    pub workspace: WorkspaceName,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceName {
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NamespaceRef {
    pub name: String,
    pub href: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NamespaceItems {
    pub namespace: Vec<NamespaceRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NamespaceList {
    pub namespaces: NamespaceItems,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NamespaceBody {
    pub namespace: NamespaceDocument,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NamespaceDocument {
    pub prefix: String,
    pub uri: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DataStoreRef {
    pub name: String,
    pub href: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DataStoreItems {
    #[serde(rename = "dataStore")]
    pub data_store: Vec<DataStoreRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DataStoreList {
    #[serde(rename = "dataStores")]
    pub data_stores: DataStoreItems,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct RedactedConnectionParameters {
    pub redacted: bool,
    #[serde(skip_serializing_if = "Option::is_none", rename = "exposePrimaryKeys")]
    pub expose_primary_keys: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub charset: Option<StringParameter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timezone: Option<StringParameter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub writable: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DataStoreViewBody {
    #[serde(rename = "dataStore")]
    pub data_store: DataStoreView,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DataStoreView {
    pub name: String,
    pub workspace: WorkspaceName,
    #[serde(rename = "type")]
    pub store_type: String,
    pub enabled: bool,
    #[serde(rename = "connectionParameters")]
    pub connection_parameters: RedactedConnectionParameters,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum WorkspaceInput {
    Name(String),
    Reference(WorkspaceName),
}

impl WorkspaceInput {
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Name(name) => name,
            Self::Reference(reference) => &reference.name,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StringParameter {
    pub string: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct DataStoreConnectionInput {
    #[serde(default, rename = "secretReference")]
    pub secret_reference: Option<StringParameter>,
    #[serde(default)]
    pub schema: Option<StringParameter>,
    #[serde(default)]
    pub url: Option<StringParameter>,
    #[serde(default, rename = "exposePrimaryKeys", alias = "Expose primary keys")]
    pub expose_primary_keys: Option<bool>,
    #[serde(default)]
    pub charset: Option<StringParameter>,
    #[serde(default)]
    pub timezone: Option<StringParameter>,
    #[serde(default)]
    pub writable: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DataStoreInputBody {
    #[serde(rename = "dataStore")]
    pub data_store: DataStoreInput,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DataStoreInput {
    pub name: String,
    #[serde(default)]
    pub workspace: Option<WorkspaceInput>,
    #[serde(default, rename = "type")]
    pub store_type: Option<String>,
    #[serde(default, rename = "connectionParameters")]
    pub connection_parameters: DataStoreConnectionInput,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FeatureTypeRef {
    pub name: String,
    pub href: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FeatureTypeItems {
    #[serde(rename = "featureType")]
    pub feature_type: Vec<FeatureTypeRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FeatureTypeList {
    #[serde(rename = "featureTypes")]
    pub feature_types: FeatureTypeItems,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FeatureTypeViewBody {
    #[serde(rename = "featureType")]
    pub feature_type: FeatureTypeView,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FeatureTypeView {
    pub name: String,
    #[serde(rename = "nativeName")]
    pub native_name: String,
    pub srs: String,
    pub enabled: bool,
    pub store: WorkspaceName,
    pub namespace: WorkspaceName,
    /// `GeoServer`'s metadata map; only the SQL view and the time and elevation entries are kept.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<FeatureTypeMetadata>,
    #[serde(flatten)]
    pub description: ResourceDescription,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FeatureTypeMetadata {
    pub entry: Vec<FeatureTypeMetadataEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FeatureTypeMetadataEntry {
    #[serde(rename = "@key")]
    pub key: String,
    #[serde(rename = "virtualTable", skip_serializing_if = "Option::is_none")]
    pub virtual_table: Option<VirtualTableDocument>,
    #[serde(rename = "dimensionInfo", skip_serializing_if = "Option::is_none")]
    pub dimension_info: Option<DimensionInfoDocument>,
}

impl FeatureTypeMetadata {
    #[must_use]
    pub fn virtual_table(table: VirtualTableDocument) -> Self {
        Self::of(Some(table), &[])
    }

    /// The metadata map of a SQL view and time and elevation dimensions; `None` when empty.
    #[must_use]
    pub fn new(
        table: Option<VirtualTableDocument>,
        dimensions: &[VectorDimensionDocument],
    ) -> Option<Self> {
        (table.is_some() || !dimensions.is_empty()).then(|| Self::of(table, dimensions))
    }

    fn of(table: Option<VirtualTableDocument>, dimensions: &[VectorDimensionDocument]) -> Self {
        let mut entry = Vec::new();
        if let Some(table) = table {
            entry.push(FeatureTypeMetadataEntry {
                key: VIRTUAL_TABLE_KEY.to_owned(),
                virtual_table: Some(table),
                dimension_info: None,
            });
        }
        for dimension in dimensions {
            entry.push(FeatureTypeMetadataEntry {
                key: dimension.name.clone(),
                virtual_table: None,
                dimension_info: Some(DimensionInfoDocument {
                    enabled: true,
                    attribute: dimension.attribute.clone(),
                    end_attribute: dimension.end_attribute.clone(),
                    presentation: "LIST",
                }),
            });
        }
        Self { entry }
    }
}

/// A `time` or `elevation` dimension read from a feature type's attributes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct VectorDimensionDocument {
    pub name: String,
    pub attribute: String,
    pub end_attribute: Option<String>,
}

/// `GeoServer`'s `dimensionInfo` metadata value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DimensionInfoDocument {
    pub enabled: bool,
    pub attribute: String,
    #[serde(rename = "endAttribute", skip_serializing_if = "Option::is_none")]
    pub end_attribute: Option<String>,
    pub presentation: &'static str,
}

/// Reads the `time` and `elevation` entries of `metadata.entry`. `None` when neither is present
/// (keep the current dimensions); a disabled entry or one without an attribute is left out of the
/// list (removes that dimension).
fn vector_dimensions_from_json(
    metadata: &serde_json::Value,
) -> Result<Option<Vec<VectorDimensionDocument>>, ContractError> {
    use serde_json::Value;
    let entries = match metadata.get("entry") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(items)) => items.clone(),
        Some(item) => vec![item.clone()],
    };
    let text = |value: Option<&Value>| match value {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => {
            Ok(Some(text.trim().to_owned()).filter(|text| !text.is_empty()))
        }
        Some(Value::Bool(flag)) => Ok(Some(flag.to_string())),
        Some(_) => Err(ContractError::InvalidDocument),
    };
    let mut found = false;
    let mut dimensions = Vec::<VectorDimensionDocument>::new();
    for entry in &entries {
        let Some(name) = entry
            .get("@key")
            .and_then(Value::as_str)
            .filter(|key| matches!(*key, "time" | "elevation"))
        else {
            continue;
        };
        found = true;
        let Some(info) = entry.get("dimensionInfo").filter(|info| info.is_object()) else {
            return Err(ContractError::InvalidDocument);
        };
        let enabled =
            text(info.get("enabled"))?.is_some_and(|flag| flag.eq_ignore_ascii_case("true"));
        if let Some(attribute) = text(info.get("attribute"))?.filter(|_| enabled) {
            if dimensions.iter().any(|dimension| dimension.name == name) {
                return Err(ContractError::InvalidDocument);
            }
            dimensions.push(VectorDimensionDocument {
                name: name.to_owned(),
                attribute,
                end_attribute: text(info.get("endAttribute"))?,
            });
        }
    }
    Ok(found.then_some(dimensions))
}

/// The metadata key `GeoServer` keeps SQL view definitions under.
pub const VIRTUAL_TABLE_KEY: &str = "JDBC_VIRTUAL_TABLE";

/// A `GeoServer` SQL view (`virtualTable`) as REST documents carry it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct VirtualTableDocument {
    pub name: String,
    pub sql: String,
    #[serde(rename = "escapeSql")]
    pub escape_sql: bool,
    #[serde(rename = "keyColumn", skip_serializing_if = "Option::is_none")]
    pub key_column: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub geometry: Option<VirtualTableGeometryDocument>,
    #[serde(rename = "parameter", skip_serializing_if = "Vec::is_empty")]
    pub parameters: Vec<VirtualTableParameterDocument>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct VirtualTableGeometryDocument {
    pub name: String,
    #[serde(rename = "type")]
    pub geometry_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub srid: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct VirtualTableParameterDocument {
    pub name: String,
    #[serde(rename = "defaultValue", skip_serializing_if = "Option::is_none")]
    pub default_value: Option<String>,
    #[serde(rename = "regexpValidator", skip_serializing_if = "Option::is_none")]
    pub regexp_validator: Option<String>,
}

/// Reads `metadata.entry` (one object or a list) for the `JDBC_VIRTUAL_TABLE` entry. `parameter`
/// may be one object or a list and `srid` a number or a string, as `GeoServer` writes them.
fn virtual_table_from_json(
    metadata: &serde_json::Value,
) -> Result<Option<VirtualTableDocument>, ContractError> {
    use serde_json::Value;
    let list = |value: Option<&Value>| match value {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(items)) => items.clone(),
        Some(item) => vec![item.clone()],
    };
    let text = |value: Option<&Value>| -> Result<Option<String>, ContractError> {
        match value {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(text)) => Ok(Some(text.clone())),
            Some(Value::Number(number)) => Ok(Some(number.to_string())),
            Some(Value::Bool(flag)) => Ok(Some(flag.to_string())),
            Some(_) => Err(ContractError::InvalidDocument),
        }
    };
    let Some(entry) = list(metadata.get("entry"))
        .into_iter()
        .find(|entry| entry.get("@key").and_then(Value::as_str) == Some(VIRTUAL_TABLE_KEY))
    else {
        return Ok(None);
    };
    let table = entry
        .get("virtualTable")
        .ok_or(ContractError::InvalidDocument)?;
    let geometry = match table.get("geometry") {
        None | Some(Value::Null) => None,
        Some(geometry) => Some(VirtualTableGeometryDocument {
            name: text(geometry.get("name"))?.ok_or(ContractError::InvalidDocument)?,
            geometry_type: text(geometry.get("type"))?.unwrap_or_else(|| "Geometry".to_owned()),
            srid: text(geometry.get("srid"))?
                .map(|srid| {
                    srid.trim()
                        .parse::<u32>()
                        .map_err(|_| ContractError::InvalidDocument)
                })
                .transpose()?,
        }),
    };
    let parameters = list(table.get("parameter"))
        .iter()
        .map(|parameter| {
            Ok(VirtualTableParameterDocument {
                name: text(parameter.get("name"))?.ok_or(ContractError::InvalidDocument)?,
                default_value: text(parameter.get("defaultValue"))?,
                regexp_validator: text(parameter.get("regexpValidator"))?
                    .filter(|pattern| !pattern.is_empty()),
            })
        })
        .collect::<Result<Vec<_>, ContractError>>()?;
    if parameters.len() > 64 {
        return Err(ContractError::InvalidDocument);
    }
    Ok(Some(VirtualTableDocument {
        name: text(table.get("name"))?.ok_or(ContractError::InvalidDocument)?,
        sql: text(table.get("sql"))?.ok_or(ContractError::InvalidDocument)?,
        escape_sql: text(table.get("escapeSql"))?
            .is_some_and(|flag| flag.eq_ignore_ascii_case("true")),
        key_column: text(table.get("keyColumn"))?.filter(|key| !key.is_empty()),
        geometry,
        parameters,
    }))
}

/// Parses a bounded `{"virtualTable": {...}}` document (a SQL view to run before saving it).
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for oversized or malformed input.
pub fn parse_virtual_table_json(
    input: &[u8],
    max_bytes: usize,
) -> Result<VirtualTableDocument, ContractError> {
    if input.len() > max_bytes {
        return Err(ContractError::InvalidDocument);
    }
    let raw: serde_json::Value =
        serde_json::from_slice(input).map_err(|_| ContractError::InvalidDocument)?;
    let table = raw
        .get("virtualTable")
        .ok_or(ContractError::InvalidDocument)?
        .clone();
    virtual_table_from_json(&serde_json::json!({
        "entry": { "@key": VIRTUAL_TABLE_KEY, "virtualTable": table }
    }))?
    .ok_or(ContractError::InvalidDocument)
}

fn virtual_table_xml(table: &VirtualTableDocument) -> String {
    let mut xml = format!(
        "<metadata><entry key=\"{VIRTUAL_TABLE_KEY}\"><virtualTable><name>{}</name><sql>{}</sql><escapeSql>{}</escapeSql>",
        xml_escape(&table.name),
        xml_escape(&table.sql),
        table.escape_sql
    );
    if let Some(key) = &table.key_column {
        let _ = write!(xml, "<keyColumn>{}</keyColumn>", xml_escape(key));
    }
    if let Some(geometry) = &table.geometry {
        let _ = write!(
            xml,
            "<geometry><name>{}</name><type>{}</type>",
            xml_escape(&geometry.name),
            xml_escape(&geometry.geometry_type)
        );
        if let Some(srid) = geometry.srid {
            let _ = write!(xml, "<srid>{srid}</srid>");
        }
        xml.push_str("</geometry>");
    }
    for parameter in &table.parameters {
        let _ = write!(
            xml,
            "<parameter><name>{}</name>",
            xml_escape(&parameter.name)
        );
        if let Some(value) = &parameter.default_value {
            let _ = write!(xml, "<defaultValue>{}</defaultValue>", xml_escape(value));
        }
        if let Some(value) = &parameter.regexp_validator {
            let _ = write!(
                xml,
                "<regexpValidator>{}</regexpValidator>",
                xml_escape(value)
            );
        }
        xml.push_str("</parameter>");
    }
    xml.push_str("</virtualTable></entry></metadata>");
    xml
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct FeatureTypeInputBody {
    #[serde(rename = "featureType")]
    pub feature_type: FeatureTypeInput,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct FeatureTypeInput {
    pub name: String,
    #[serde(default, rename = "nativeName")]
    pub native_name: Option<String>,
    #[serde(default)]
    pub srs: Option<String>,
    #[serde(default)]
    pub store: Option<WorkspaceInput>,
    #[serde(default)]
    pub namespace: Option<WorkspaceInput>,
    /// A SQL view definition from `metadata` (JSON documents only).
    #[serde(skip)]
    pub virtual_table: Option<VirtualTableDocument>,
    /// Time and elevation from `metadata` (JSON documents only); `None` keeps the current ones.
    #[serde(skip)]
    pub vector_dimensions: Option<Vec<VectorDimensionDocument>>,
    #[serde(skip)]
    pub description: ResourceDescription,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LayerRef {
    pub name: String,
    pub href: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LayerItems {
    pub layer: Vec<LayerRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LayerList {
    pub layers: LayerItems,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LayerViewBody {
    pub layer: LayerView,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LayerView {
    pub name: String,
    pub resource: WorkspaceName,
    #[serde(rename = "defaultStyle", skip_serializing_if = "Option::is_none")]
    pub default_style: Option<WorkspaceName>,
    pub queryable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LayerInputBody {
    pub layer: LayerInput,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LayerInput {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default, rename = "defaultStyle")]
    pub default_style: Option<WorkspaceInput>,
    #[serde(default)]
    pub queryable: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StyleRef {
    pub name: String,
    pub href: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StyleItems {
    pub style: Vec<StyleRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StyleList {
    pub styles: StyleItems,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StyleViewBody {
    pub style: StyleView,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StyleView {
    pub name: String,
    pub filename: String,
    /// `None` for a global style (`/rest/styles`), as `GeoServer` omits it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace: Option<WorkspaceName>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LayerGroupRef {
    pub name: String,
    pub href: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LayerGroupItems {
    #[serde(rename = "layerGroup")]
    pub layer_group: Vec<LayerGroupRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LayerGroupList {
    #[serde(rename = "layerGroups")]
    pub layer_groups: LayerGroupItems,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PublishedItems {
    pub published: Vec<WorkspaceName>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GroupStyleItems {
    pub style: Vec<Option<WorkspaceName>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LayerGroupViewBody {
    #[serde(rename = "layerGroup")]
    pub layer_group: LayerGroupView,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LayerGroupView {
    pub name: String,
    /// `None` for a global group (`/rest/layergroups`), as `GeoServer` omits it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace: Option<WorkspaceName>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub publishables: PublishedItems,
    pub styles: GroupStyleItems,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct PublishedInputItems {
    pub published: Vec<WorkspaceInput>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct GroupStyleInputItems {
    #[serde(default)]
    pub style: Vec<Option<WorkspaceInput>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LayerGroupInputBody {
    #[serde(rename = "layerGroup")]
    pub layer_group: LayerGroupInput,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LayerGroupInput {
    pub name: String,
    #[serde(default)]
    pub workspace: Option<WorkspaceInput>,
    #[serde(default)]
    pub title: Option<String>,
    pub publishables: PublishedInputItems,
    #[serde(default)]
    pub styles: GroupStyleInputItems,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WmsSettingsBody {
    pub wms: WmsSettingsView,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WmsSettingsView {
    #[serde(rename = "disabledVersions")]
    pub disabled_versions: VersionList,
    pub id: String,
    pub enabled: bool,
    pub name: String,
    pub title: String,
    #[serde(rename = "abstract")]
    pub abstract_text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct WmsSettingsInputBody {
    pub wms: WmsSettingsInput,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct WmsSettingsInput {
    #[serde(default, rename = "disabledVersions")]
    pub disabled_versions: Option<VersionList>,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default, rename = "abstract", alias = "abstrct")]
    pub abstract_text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WfsSettingsBody {
    pub wfs: WfsSettingsView,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WfsSettingsView {
    #[serde(rename = "disabledVersions")]
    pub disabled_versions: VersionList,
    pub id: String,
    pub enabled: bool,
    pub name: String,
    pub title: String,
    #[serde(rename = "abstract")]
    pub abstract_text: String,
    #[serde(rename = "serviceLevel", skip_serializing_if = "Option::is_none")]
    pub service_level: Option<String>,
    #[serde(rename = "maxFeatures")]
    pub max_features: u64,
    #[serde(rename = "featureBounding")]
    pub feature_bounding: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct WfsSettingsInputBody {
    pub wfs: WfsSettingsInput,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct WfsSettingsInput {
    #[serde(default, rename = "disabledVersions")]
    pub disabled_versions: Option<VersionList>,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default, rename = "abstract", alias = "abstrct")]
    pub abstract_text: Option<String>,
    #[serde(default, rename = "serviceLevel")]
    pub service_level: Option<String>,
    #[serde(default, rename = "maxFeatures")]
    pub max_features: Option<u64>,
    #[serde(default, rename = "featureBounding")]
    pub feature_bounding: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WmtsSettingsBody {
    pub wmts: BasicServiceSettingsView,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WcsSettingsBody {
    pub wcs: BasicServiceSettingsView,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BasicServiceSettingsView {
    #[serde(rename = "disabledVersions")]
    pub disabled_versions: VersionList,
    pub id: String,
    pub enabled: bool,
    pub name: String,
    pub title: String,
    #[serde(rename = "abstract")]
    pub abstract_text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct WmtsSettingsInputBody {
    pub wmts: BasicServiceSettingsInput,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct WcsSettingsInputBody {
    pub wcs: BasicServiceSettingsInput,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct BasicServiceSettingsInput {
    #[serde(default, rename = "disabledVersions")]
    pub disabled_versions: Option<VersionList>,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default, rename = "abstract", alias = "abstrct")]
    pub abstract_text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CoverageStoreRef {
    pub name: String,
    pub href: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CoverageStoreItems {
    #[serde(rename = "coverageStore")]
    pub coverage_store: Vec<CoverageStoreRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CoverageStoreList {
    #[serde(rename = "coverageStores")]
    pub coverage_stores: CoverageStoreItems,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CoverageStoreViewBody {
    #[serde(rename = "coverageStore")]
    pub coverage_store: CoverageStoreView,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CoverageStoreView {
    pub name: String,
    pub workspace: WorkspaceName,
    #[serde(rename = "type")]
    pub store_type: String,
    pub enabled: bool,
    pub url: String,
    pub coverages: String,
    #[serde(
        rename = "credentialReference",
        skip_serializing_if = "Option::is_none"
    )]
    pub credential_reference: Option<String>,
    #[serde(rename = "cogSettings", skip_serializing_if = "Option::is_none")]
    pub cog_settings: Option<CogSettingsInput>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct CoverageStoreInputBody {
    #[serde(rename = "coverageStore")]
    pub coverage_store: CoverageStoreInput,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct CoverageStoreInput {
    pub name: String,
    #[serde(default)]
    pub workspace: Option<WorkspaceInput>,
    #[serde(default, rename = "type")]
    pub store_type: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default, rename = "credentialReference")]
    pub credential_reference: Option<String>,
    #[serde(default, rename = "cogSettings")]
    pub cog_settings: Option<CogSettingsInput>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CogSettingsInput {
    #[serde(default, rename = "rangeReaderSettings")]
    pub range_reader_settings: Option<String>,
    #[serde(default, rename = "useCachingStream")]
    pub use_caching_stream: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WmsStoreRef {
    pub name: String,
    pub href: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WmsStoreItems {
    #[serde(rename = "wmsStore")]
    pub wms_store: Vec<WmsStoreRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WmsStoreList {
    #[serde(rename = "wmsStores")]
    pub wms_stores: WmsStoreItems,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WmsStoreViewBody {
    #[serde(rename = "wmsStore")]
    pub wms_store: WmsStoreView,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WmsStoreView {
    pub name: String,
    pub workspace: WorkspaceName,
    #[serde(rename = "type")]
    pub store_type: String,
    pub enabled: bool,
    #[serde(rename = "capabilitiesURL")]
    pub capabilities_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct WmsStoreInputBody {
    #[serde(rename = "wmsStore")]
    pub wms_store: WmsStoreInput,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WmsStoreInput {
    pub name: String,
    #[serde(default)]
    pub workspace: Option<WorkspaceInput>,
    #[serde(default, rename = "type")]
    pub store_type: Option<String>,
    #[serde(default, rename = "capabilitiesURL")]
    pub capabilities_url: Option<String>,
    #[serde(default, rename = "credentialReference")]
    pub credential_reference: Option<String>,
    #[serde(default)]
    pub enabled: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WmsLayerRef {
    pub name: String,
    pub href: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WmsLayerItems {
    #[serde(rename = "wmsLayer")]
    pub wms_layer: Vec<WmsLayerRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WmsLayerList {
    #[serde(rename = "wmsLayers")]
    pub wms_layers: WmsLayerItems,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WmsAvailableLayerList {
    pub list: WmsAvailableLayerItems,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WmsAvailableLayerItems {
    pub string: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WmsLayerViewBody {
    #[serde(rename = "wmsLayer")]
    pub wms_layer: WmsLayerView,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WmsLayerView {
    pub name: String,
    #[serde(rename = "nativeName")]
    pub native_name: String,
    pub namespace: WorkspaceName,
    pub store: String,
    pub enabled: bool,
    pub srs: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WmsLayerInputBody {
    #[serde(rename = "wmsLayer")]
    pub wms_layer: WmsLayerInput,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WmsLayerInput {
    pub name: String,
    #[serde(default, rename = "nativeName")]
    pub native_name: Option<String>,
    #[serde(default)]
    pub namespace: Option<WorkspaceInput>,
    #[serde(default)]
    pub store: Option<WorkspaceInput>,
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub srs: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WfsStoreRef {
    pub name: String,
    pub href: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WfsStoreItems {
    #[serde(rename = "wfsStore")]
    pub wfs_store: Vec<WfsStoreRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WfsStoreList {
    #[serde(rename = "wfsStores")]
    pub wfs_stores: WfsStoreItems,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WfsStoreViewBody {
    #[serde(rename = "wfsStore")]
    pub wfs_store: WfsStoreView,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WfsStoreView {
    pub name: String,
    pub workspace: WorkspaceName,
    #[serde(rename = "type")]
    pub store_type: String,
    pub enabled: bool,
    #[serde(rename = "capabilitiesURL")]
    pub capabilities_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct WfsStoreInputBody {
    #[serde(rename = "wfsStore")]
    pub wfs_store: WfsStoreInput,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WfsStoreInput {
    pub name: String,
    #[serde(default)]
    pub workspace: Option<WorkspaceInput>,
    #[serde(default, rename = "type")]
    pub store_type: Option<String>,
    #[serde(default, rename = "capabilitiesURL")]
    pub capabilities_url: Option<String>,
    #[serde(default, rename = "credentialReference")]
    pub credential_reference: Option<String>,
    #[serde(default)]
    pub enabled: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CoverageRef {
    pub name: String,
    pub href: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CoverageItems {
    pub coverage: Vec<CoverageRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CoverageList {
    pub coverages: CoverageItems,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CoverageViewBody {
    pub coverage: CoverageView,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CoverageView {
    pub name: String,
    #[serde(rename = "nativeName")]
    pub native_name: String,
    pub srs: String,
    pub enabled: bool,
    pub store: WorkspaceName,
    #[serde(flatten)]
    pub description: ResourceDescription,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct CoverageInputBody {
    pub coverage: CoverageInput,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct CoverageInput {
    pub name: String,
    #[serde(default, rename = "nativeName")]
    pub native_name: Option<String>,
    #[serde(default)]
    pub srs: Option<String>,
    #[serde(default)]
    pub store: Option<WorkspaceInput>,
    #[serde(skip)]
    pub description: ResourceDescription,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UrlCheckRef {
    pub name: String,
    pub href: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UrlCheckItems {
    #[serde(rename = "urlCheck")]
    pub url_check: Vec<UrlCheckRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UrlCheckList {
    #[serde(rename = "urlChecks")]
    pub url_checks: UrlCheckItems,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RegexUrlCheckBody {
    #[serde(rename = "regexUrlCheck")]
    pub regex_url_check: RegexUrlCheckView,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RegexUrlCheckView {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub enabled: bool,
    pub regex: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegexUrlCheckInput {
    pub name: Option<String>,
    pub description: Option<String>,
    pub enabled: bool,
    pub regex: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RegexUrlCheckInputBody {
    #[serde(rename = "regexUrlCheck")]
    regex_url_check: RegexUrlCheckJsonInput,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RegexUrlCheckJsonInput {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default, deserialize_with = "deserialize_rest_bool")]
    enabled: bool,
    #[serde(default)]
    regex: Option<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RestBool {
    Boolean(bool),
    String(String),
}

fn deserialize_rest_bool<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = RestBool::deserialize(deserializer)?;
    match value {
        RestBool::Boolean(value) => Ok(value),
        RestBool::String(value) if value.eq_ignore_ascii_case("true") => Ok(true),
        RestBool::String(value) if value.eq_ignore_ascii_case("false") => Ok(false),
        RestBool::String(_) => Err(serde::de::Error::custom("invalid boolean")),
    }
}

/// Parses a bounded `GeoServer` regex URL-check JSON envelope.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for malformed, oversized, or unknown-field input.
pub fn parse_url_check_json(
    input: &[u8],
    max_bytes: usize,
) -> Result<RegexUrlCheckInput, ContractError> {
    if input.is_empty() || input.len() > max_bytes {
        return Err(ContractError::InvalidDocument);
    }
    let body: RegexUrlCheckInputBody =
        serde_json::from_slice(input).map_err(|_| ContractError::InvalidDocument)?;
    Ok(RegexUrlCheckInput {
        name: body.regex_url_check.name,
        description: body.regex_url_check.description,
        enabled: body.regex_url_check.enabled,
        regex: body.regex_url_check.regex,
    })
}

/// Parses a bounded, non-extensible `GeoServer` regex URL-check XML envelope.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for malformed, unsafe, oversized, duplicate,
/// nested, attributed, unknown-field, or invalid-boolean input.
pub fn parse_url_check_xml(
    input: &[u8],
    max_bytes: usize,
) -> Result<RegexUrlCheckInput, ContractError> {
    let root = parse_bounded_xml_tree(input, max_bytes, 2, 5)?;
    if root.name != "regexUrlCheck" {
        return Err(ContractError::InvalidDocument);
    }
    validate_root_children(&root, &["name", "description", "enabled", "regex"])?;
    let leaf = |name| -> Result<Option<String>, ContractError> {
        optional_child(&root, name)?
            .map(|node| {
                if node.children.is_empty() {
                    Ok(node.text.clone())
                } else {
                    Err(ContractError::InvalidDocument)
                }
            })
            .transpose()
    };
    let name = leaf("name")?;
    let description = leaf("description")?;
    let enabled = match leaf("enabled")?.as_deref() {
        None => false,
        Some(value) if value.eq_ignore_ascii_case("true") => true,
        Some(value) if value.eq_ignore_ascii_case("false") => false,
        Some(_) => return Err(ContractError::InvalidDocument),
    };
    Ok(RegexUrlCheckInput {
        name,
        description,
        enabled,
        regex: leaf("regex")?,
    })
}

/// Parses a `GeoServer` contact document into its values by name. Fields that are not text are
/// left out, as `GeoServer` writes an identifier and nested documents along with the values.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for malformed or oversized input.
pub fn parse_contact_json(
    input: &[u8],
    max_bytes: usize,
) -> Result<Vec<(String, String)>, ContractError> {
    if input.len() > max_bytes {
        return Err(ContractError::InvalidDocument);
    }
    let document: serde_json::Value =
        serde_json::from_slice(input).map_err(|_| ContractError::InvalidDocument)?;
    let contact = document["contact"]
        .as_object()
        .ok_or(ContractError::InvalidDocument)?;
    Ok(contact
        .iter()
        .filter_map(|(name, value)| Some((name.clone(), value.as_str()?.to_owned())))
        .collect())
}

/// The same as [`parse_contact_json`] for XML.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for malformed, unsafe or oversized input.
pub fn parse_contact_xml(
    input: &[u8],
    max_bytes: usize,
) -> Result<Vec<(String, String)>, ContractError> {
    let root = parse_bounded_xml_tree(input, max_bytes, 4, 64)?;
    if root.name != "contact" {
        return Err(ContractError::InvalidDocument);
    }
    Ok(root
        .children
        .into_iter()
        .filter(|node| node.children.is_empty())
        .map(|node| (node.name, node.text))
        .collect())
}

#[must_use]
pub fn url_check_list(names: impl IntoIterator<Item = String>, base: &str) -> UrlCheckList {
    UrlCheckList {
        url_checks: UrlCheckItems {
            url_check: names
                .into_iter()
                .map(|name| UrlCheckRef {
                    href: web_address(format!("{base}/rest/urlchecks/{name}.json")),
                    name,
                })
                .collect(),
        },
    }
}

/// Encodes a bounded regex URL-check XML response.
///
/// # Errors
/// Returns [`ContractError::OutputLimit`] when the response exceeds the limit.
pub fn url_check_xml(
    check: &RegexUrlCheckView,
    max_bytes: usize,
) -> Result<Vec<u8>, ContractError> {
    let description = check
        .description
        .as_ref()
        .map_or_else(String::new, |value| {
            format!("<description>{}</description>", xml_escape(value))
        });
    bounded_xml_document(
        format!(
            "<regexUrlCheck><name>{}</name>{description}<enabled>{}</enabled><regex>{}</regex></regexUrlCheck>",
            xml_escape(&check.name),
            check.enabled,
            xml_escape(&check.regex),
        ),
        max_bytes,
    )
}

/// Encodes bounded URL-check collection members in `GeoServer` XML shape.
///
/// # Errors
/// Returns [`ContractError::OutputLimit`] when the response exceeds the limit.
pub fn url_check_list_xml(
    names: impl IntoIterator<Item = String>,
    base: &str,
    max_bytes: usize,
) -> Result<Vec<u8>, ContractError> {
    let mut document = String::from("<urlChecks xmlns:atom=\"http://www.w3.org/2005/Atom\">");
    for name in names {
        let escaped_name = xml_escape(&name);
        let href = xml_escape(&web_address(format!("{base}/rest/urlchecks/{name}.xml")));
        let _ = write!(
            document,
            "<urlCheck><name>{escaped_name}</name><atom:link href=\"{href}\"/></urlCheck>"
        );
    }
    document.push_str("</urlChecks>");
    bounded_xml_document(document, max_bytes)
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ContractError {
    #[error("invalid workspace document")]
    InvalidDocument,
    #[error("REST representation exceeds configured limit")]
    OutputLimit,
}

/// Parses the bounded `GeoServer` workspace JSON envelope.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for oversized or malformed input.
pub fn parse_workspace_json(input: &[u8], max_bytes: usize) -> Result<String, ContractError> {
    if input.len() > max_bytes {
        return Err(ContractError::InvalidDocument);
    }
    let body: WorkspaceBody =
        serde_json::from_slice(input).map_err(|_| ContractError::InvalidDocument)?;
    Ok(body.workspace.name)
}

/// Parses the bounded `GeoServer` workspace XML envelope.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for malformed, unsafe, oversized, duplicate,
/// nested, attributed, or unknown elements.
pub fn parse_workspace_xml(input: &[u8], max_bytes: usize) -> Result<String, ContractError> {
    let fields = parse_simple_xml(input, max_bytes, "workspace", &["name"])?;
    fields
        .get("name")
        .filter(|value| !value.trim().is_empty())
        .cloned()
        .ok_or(ContractError::InvalidDocument)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CatalogModeDocument {
    mode: String,
}

/// Parses a bounded catalog-mode JSON document.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for oversized, malformed, unknown-field, or empty
/// input.
pub fn parse_catalog_mode_json(input: &[u8], max_bytes: usize) -> Result<String, ContractError> {
    if input.is_empty() || input.len() > max_bytes {
        return Err(ContractError::InvalidDocument);
    }
    let document: CatalogModeDocument =
        serde_json::from_slice(input).map_err(|_| ContractError::InvalidDocument)?;
    (!document.mode.trim().is_empty())
        .then_some(document.mode)
        .ok_or(ContractError::InvalidDocument)
}

/// Parses a bounded catalog-mode XML document.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for malformed, unsafe, oversized, nested,
/// attributed, duplicate, unknown-field, or empty input.
pub fn parse_catalog_mode_xml(input: &[u8], max_bytes: usize) -> Result<String, ContractError> {
    let fields = parse_simple_xml(input, max_bytes, "catalog", &["mode"])?;
    fields
        .get("mode")
        .filter(|value| !value.trim().is_empty())
        .cloned()
        .ok_or(ContractError::InvalidDocument)
}

pub fn workspace_list(names: impl IntoIterator<Item = String>, base: &str) -> WorkspaceList {
    WorkspaceList {
        workspaces: WorkspaceItems {
            workspace: names
                .into_iter()
                .map(|name| WorkspaceRef {
                    href: web_address(format!("{base}/rest/workspaces/{name}.json")),
                    name,
                })
                .collect(),
        },
    }
}

/// Parses the bounded `GeoServer` namespace JSON envelope.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for oversized or malformed input.
pub fn parse_namespace_json(
    input: &[u8],
    max_bytes: usize,
) -> Result<NamespaceDocument, ContractError> {
    if input.len() > max_bytes {
        return Err(ContractError::InvalidDocument);
    }
    let body: NamespaceBody =
        serde_json::from_slice(input).map_err(|_| ContractError::InvalidDocument)?;
    Ok(body.namespace)
}

/// Parses the bounded `GeoServer` namespace XML envelope.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for malformed, unsafe, oversized, duplicate,
/// nested, attributed, or unknown elements.
pub fn parse_namespace_xml(
    input: &[u8],
    max_bytes: usize,
) -> Result<NamespaceDocument, ContractError> {
    let fields = parse_simple_xml(input, max_bytes, "namespace", &["prefix", "uri"])?;
    let prefix = fields
        .get("prefix")
        .filter(|value| !value.trim().is_empty())
        .cloned()
        .ok_or(ContractError::InvalidDocument)?;
    let uri = fields
        .get("uri")
        .filter(|value| !value.trim().is_empty())
        .cloned()
        .ok_or(ContractError::InvalidDocument)?;
    Ok(NamespaceDocument { prefix, uri })
}

/// Serializes one workspace XML document within an output limit.
///
/// # Errors
/// Returns [`ContractError::OutputLimit`] when the encoded document exceeds the limit.
pub fn workspace_xml(name: &str, max_bytes: usize) -> Result<Vec<u8>, ContractError> {
    bounded_xml_document(
        format!(
            "<workspace><name>{}</name><dataStores/></workspace>",
            xml_escape(name)
        ),
        max_bytes,
    )
}

/// Serializes a workspace list XML document within an output limit.
///
/// # Errors
/// Returns [`ContractError::OutputLimit`] when the encoded document exceeds the limit.
pub fn workspace_list_xml(
    names: impl IntoIterator<Item = String>,
    max_bytes: usize,
) -> Result<Vec<u8>, ContractError> {
    let mut xml = String::from("<workspaces>");
    for name in names {
        write!(xml, "<workspace>{}</workspace>", xml_escape(&name))
            .map_err(|_| ContractError::OutputLimit)?;
        if xml.len() > max_bytes {
            return Err(ContractError::OutputLimit);
        }
    }
    xml.push_str("</workspaces>");
    bounded_xml_document(xml, max_bytes)
}

/// Serializes one namespace XML document within an output limit.
///
/// # Errors
/// Returns [`ContractError::OutputLimit`] when the encoded document exceeds the limit.
pub fn namespace_xml(
    namespace: &NamespaceDocument,
    max_bytes: usize,
) -> Result<Vec<u8>, ContractError> {
    bounded_xml_document(
        format!(
            "<namespace><prefix>{}</prefix><uri>{}</uri></namespace>",
            xml_escape(&namespace.prefix),
            xml_escape(&namespace.uri)
        ),
        max_bytes,
    )
}

/// Serializes a namespace list XML document within an output limit.
///
/// # Errors
/// Returns [`ContractError::OutputLimit`] when the encoded document exceeds the limit.
pub fn namespace_list_xml(
    names: impl IntoIterator<Item = String>,
    max_bytes: usize,
) -> Result<Vec<u8>, ContractError> {
    let mut xml = String::from("<namespaces>");
    for name in names {
        write!(xml, "<namespace>{}</namespace>", xml_escape(&name))
            .map_err(|_| ContractError::OutputLimit)?;
        if xml.len() > max_bytes {
            return Err(ContractError::OutputLimit);
        }
    }
    xml.push_str("</namespaces>");
    bounded_xml_document(xml, max_bytes)
}

/// Parses the bounded secure datastore XML profile.
///
/// The profile accepts `secretReference`, `schema`, data-directory-confined `url`, and boolean `exposePrimaryKeys`
/// connection parameters. Literal database connection fields are rejected.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for malformed, unsafe, oversized, duplicate,
/// attributed, unknown, or literal-credential input.
pub fn parse_data_store_xml(
    input: &[u8],
    max_bytes: usize,
) -> Result<DataStoreInput, ContractError> {
    let root = parse_bounded_xml_tree(input, max_bytes, 5, 32)?;
    if root.name != "dataStore" {
        return Err(ContractError::InvalidDocument);
    }
    let name = required_leaf(&root, "name")?;
    let workspace = optional_child(&root, "workspace")?
        .map(|node| {
            if node.children.is_empty() {
                non_empty_text(node).map(WorkspaceInput::Name)
            } else {
                required_leaf(node, "name")
                    .map(|name| WorkspaceInput::Reference(WorkspaceName { name }))
            }
        })
        .transpose()?;
    let store_type = optional_leaf(&root, "type")?;
    let connection = optional_child(&root, "connectionParameters")?;
    let mut connection_parameters = DataStoreConnectionInput::default();
    if let Some(connection) = connection {
        if !connection.text.trim().is_empty() {
            return Err(ContractError::InvalidDocument);
        }
        for parameter in &connection.children {
            let leaf = if parameter.children.is_empty() {
                parameter
            } else if parameter.children.len() == 1
                && parameter.children[0].name == "string"
                && parameter.text.trim().is_empty()
            {
                &parameter.children[0]
            } else {
                return Err(ContractError::InvalidDocument);
            };
            let value = if matches!(parameter.name.as_str(), "charset" | "timezone")
                && leaf.children.is_empty()
            {
                leaf.text.clone()
            } else {
                non_empty_text(leaf)?
            };
            let value = StringParameter { string: value };
            match parameter.name.as_str() {
                "secretReference" if connection_parameters.secret_reference.is_none() => {
                    connection_parameters.secret_reference = Some(value);
                }
                "schema" if connection_parameters.schema.is_none() => {
                    connection_parameters.schema = Some(value);
                }
                "url" if connection_parameters.url.is_none() => {
                    connection_parameters.url = Some(value);
                }
                "charset" if connection_parameters.charset.is_none() => {
                    connection_parameters.charset = Some(value);
                }
                "timezone" if connection_parameters.timezone.is_none() => {
                    connection_parameters.timezone = Some(value);
                }
                "writable" if connection_parameters.writable.is_none() => {
                    connection_parameters.writable = Some(match value.string.as_str() {
                        "true" => true,
                        "false" => false,
                        _ => return Err(ContractError::InvalidDocument),
                    });
                }
                "exposePrimaryKeys" if connection_parameters.expose_primary_keys.is_none() => {
                    connection_parameters.expose_primary_keys = Some(match value.string.as_str() {
                        "true" => true,
                        "false" => false,
                        _ => return Err(ContractError::InvalidDocument),
                    });
                }
                _ => return Err(ContractError::InvalidDocument),
            }
        }
    }
    validate_root_children(
        &root,
        &["name", "workspace", "type", "connectionParameters"],
    )?;
    Ok(DataStoreInput {
        name,
        workspace,
        store_type,
        connection_parameters,
    })
}

/// Serializes a redacted datastore XML view.
///
/// # Errors
/// Returns [`ContractError::OutputLimit`] when the encoded document exceeds the limit.
pub fn data_store_xml(store: &DataStoreView, max_bytes: usize) -> Result<Vec<u8>, ContractError> {
    let mut decoding = String::new();
    if let Some(writable) = store.connection_parameters.writable {
        use std::fmt::Write as _;
        write!(decoding, "<writable>{writable}</writable>")
            .map_err(|_| ContractError::InvalidDocument)?;
    }
    for (key, value) in [
        ("charset", &store.connection_parameters.charset),
        ("timezone", &store.connection_parameters.timezone),
    ] {
        if let Some(value) = value {
            use std::fmt::Write as _;
            write!(
                decoding,
                "<{key}><string>{}</string></{key}>",
                xml_escape(&value.string)
            )
            .map_err(|_| ContractError::InvalidDocument)?;
        }
    }
    bounded_xml_document(
        format!(
            "<dataStore><name>{}</name><workspace><name>{}</name></workspace><type>{}</type><enabled>{}</enabled><connectionParameters><redacted>true</redacted>{}{decoding}</connectionParameters></dataStore>",
            xml_escape(&store.name),
            xml_escape(&store.workspace.name),
            xml_escape(&store.store_type),
            store.enabled,
            store
                .connection_parameters
                .expose_primary_keys
                .map(|value| format!("<exposePrimaryKeys>{value}</exposePrimaryKeys>"))
                .unwrap_or_default()
        ),
        max_bytes,
    )
}

/// Serializes a datastore list XML document.
///
/// # Errors
/// Returns [`ContractError::OutputLimit`] when the encoded document exceeds the limit.
pub fn data_store_list_xml(
    names: impl IntoIterator<Item = String>,
    max_bytes: usize,
) -> Result<Vec<u8>, ContractError> {
    let mut xml = String::from("<dataStores>");
    for name in names {
        write!(xml, "<dataStore>{}</dataStore>", xml_escape(&name))
            .map_err(|_| ContractError::OutputLimit)?;
        if xml.len() > max_bytes {
            return Err(ContractError::OutputLimit);
        }
    }
    xml.push_str("</dataStores>");
    bounded_xml_document(xml, max_bytes)
}

#[derive(Default)]
struct BoundedXmlNode {
    name: String,
    text: String,
    children: Vec<Self>,
}

fn parse_bounded_xml_tree(
    input: &[u8],
    max_bytes: usize,
    max_depth: usize,
    max_nodes: usize,
) -> Result<BoundedXmlNode, ContractError> {
    if input.is_empty() || input.len() > max_bytes {
        return Err(ContractError::InvalidDocument);
    }
    let mut reader = Reader::from_reader(input);
    reader.config_mut().trim_text(true);
    let mut stack = Vec::<BoundedXmlNode>::new();
    let mut root = None;
    let mut nodes = 0_usize;
    let mut declaration_seen = false;
    loop {
        match reader
            .read_event()
            .map_err(|_| ContractError::InvalidDocument)?
        {
            Event::Start(element) => {
                nodes = nodes.checked_add(1).ok_or(ContractError::InvalidDocument)?;
                if nodes > max_nodes
                    || stack.len() >= max_depth
                    || element.attributes().next().is_some()
                {
                    return Err(ContractError::InvalidDocument);
                }
                let name = std::str::from_utf8(element.local_name().as_ref())
                    .map_err(|_| ContractError::InvalidDocument)?
                    .to_owned();
                stack.push(BoundedXmlNode {
                    name,
                    ..BoundedXmlNode::default()
                });
            }
            Event::Empty(element) => {
                nodes = nodes.checked_add(1).ok_or(ContractError::InvalidDocument)?;
                if nodes > max_nodes
                    || stack.len() >= max_depth
                    || element.attributes().next().is_some()
                {
                    return Err(ContractError::InvalidDocument);
                }
                let node = BoundedXmlNode {
                    name: std::str::from_utf8(element.local_name().as_ref())
                        .map_err(|_| ContractError::InvalidDocument)?
                        .to_owned(),
                    ..BoundedXmlNode::default()
                };
                attach_xml_node(&mut stack, &mut root, node)?;
            }
            Event::End(element) => {
                let name = std::str::from_utf8(element.local_name().as_ref())
                    .map_err(|_| ContractError::InvalidDocument)?
                    .to_owned();
                let node = stack.pop().ok_or(ContractError::InvalidDocument)?;
                if node.name != name {
                    return Err(ContractError::InvalidDocument);
                }
                attach_xml_node(&mut stack, &mut root, node)?;
            }
            Event::Text(text) => {
                let value = text.decode().map_err(|_| ContractError::InvalidDocument)?;
                let node = stack.last_mut().ok_or(ContractError::InvalidDocument)?;
                node.text.push_str(&value);
            }
            Event::CData(text) => {
                let value = text.decode().map_err(|_| ContractError::InvalidDocument)?;
                let node = stack.last_mut().ok_or(ContractError::InvalidDocument)?;
                node.text.push_str(&value);
            }
            Event::GeneralRef(reference) => {
                let reference = reference
                    .decode()
                    .map_err(|_| ContractError::InvalidDocument)?;
                let value = match reference.as_ref() {
                    "amp" => "&",
                    "lt" => "<",
                    "gt" => ">",
                    "apos" => "'",
                    "quot" => "\"",
                    _ => return Err(ContractError::InvalidDocument),
                };
                stack
                    .last_mut()
                    .ok_or(ContractError::InvalidDocument)?
                    .text
                    .push_str(value);
            }
            Event::Decl(_) if !declaration_seen && stack.is_empty() && root.is_none() => {
                declaration_seen = true;
            }
            Event::Comment(_) => {}
            Event::PI(_) | Event::DocType(_) | Event::Decl(_) => {
                return Err(ContractError::InvalidDocument);
            }
            Event::Eof => break,
        }
    }
    if !stack.is_empty() {
        return Err(ContractError::InvalidDocument);
    }
    root.ok_or(ContractError::InvalidDocument)
}

fn attach_xml_node(
    stack: &mut [BoundedXmlNode],
    root: &mut Option<BoundedXmlNode>,
    node: BoundedXmlNode,
) -> Result<(), ContractError> {
    if let Some(parent) = stack.last_mut() {
        parent.children.push(node);
    } else if root.replace(node).is_some() {
        return Err(ContractError::InvalidDocument);
    }
    Ok(())
}

fn children_named<'a>(node: &'a BoundedXmlNode, name: &str) -> Vec<&'a BoundedXmlNode> {
    node.children
        .iter()
        .filter(|child| child.name == name)
        .collect()
}

fn optional_child<'a>(
    node: &'a BoundedXmlNode,
    name: &str,
) -> Result<Option<&'a BoundedXmlNode>, ContractError> {
    match children_named(node, name).as_slice() {
        [] => Ok(None),
        [child] => Ok(Some(*child)),
        _ => Err(ContractError::InvalidDocument),
    }
}

fn required_leaf(node: &BoundedXmlNode, name: &str) -> Result<String, ContractError> {
    optional_child(node, name)?
        .ok_or(ContractError::InvalidDocument)
        .and_then(non_empty_text)
}

fn optional_leaf(node: &BoundedXmlNode, name: &str) -> Result<Option<String>, ContractError> {
    optional_child(node, name)?.map(non_empty_text).transpose()
}

fn non_empty_text(node: &BoundedXmlNode) -> Result<String, ContractError> {
    if !node.children.is_empty() || node.text.trim().is_empty() {
        Err(ContractError::InvalidDocument)
    } else {
        Ok(node.text.clone())
    }
}

fn validate_root_children(root: &BoundedXmlNode, allowed: &[&str]) -> Result<(), ContractError> {
    if !root.text.trim().is_empty()
        || root
            .children
            .iter()
            .any(|child| !allowed.contains(&child.name.as_str()))
    {
        Err(ContractError::InvalidDocument)
    } else {
        Ok(())
    }
}

fn parse_simple_xml(
    input: &[u8],
    max_bytes: usize,
    expected_root: &str,
    allowed_fields: &[&str],
) -> Result<BTreeMap<String, String>, ContractError> {
    if input.is_empty() || input.len() > max_bytes {
        return Err(ContractError::InvalidDocument);
    }
    let mut reader = Reader::from_reader(input);
    reader.config_mut().trim_text(true);
    let mut stack = Vec::<String>::new();
    let mut fields = BTreeMap::new();
    let mut declaration_seen = false;
    loop {
        match reader
            .read_event()
            .map_err(|_| ContractError::InvalidDocument)?
        {
            Event::Start(element) => {
                if element.attributes().next().is_some() || stack.len() >= 2 {
                    return Err(ContractError::InvalidDocument);
                }
                let name = std::str::from_utf8(element.local_name().as_ref())
                    .map_err(|_| ContractError::InvalidDocument)?
                    .to_owned();
                if stack.is_empty() {
                    if name != expected_root {
                        return Err(ContractError::InvalidDocument);
                    }
                } else if stack.len() != 1
                    || !allowed_fields.contains(&name.as_str())
                    || fields.insert(name.clone(), String::new()).is_some()
                {
                    return Err(ContractError::InvalidDocument);
                }
                stack.push(name);
            }
            Event::End(element) => {
                let name = std::str::from_utf8(element.local_name().as_ref())
                    .map_err(|_| ContractError::InvalidDocument)?
                    .to_owned();
                if stack.pop().as_deref() != Some(name.as_str()) {
                    return Err(ContractError::InvalidDocument);
                }
            }
            Event::Text(text) => {
                let Some(field) = stack.get(1) else {
                    if text
                        .decode()
                        .map_err(|_| ContractError::InvalidDocument)?
                        .trim()
                        .is_empty()
                    {
                        continue;
                    }
                    return Err(ContractError::InvalidDocument);
                };
                let value = text.decode().map_err(|_| ContractError::InvalidDocument)?;
                fields
                    .get_mut(field)
                    .ok_or(ContractError::InvalidDocument)?
                    .push_str(&value);
            }
            Event::CData(text) => {
                let field = stack.get(1).ok_or(ContractError::InvalidDocument)?;
                let value = text.decode().map_err(|_| ContractError::InvalidDocument)?;
                fields
                    .get_mut(field)
                    .ok_or(ContractError::InvalidDocument)?
                    .push_str(&value);
            }
            Event::GeneralRef(reference) => {
                let field = stack.get(1).ok_or(ContractError::InvalidDocument)?;
                let reference = reference
                    .decode()
                    .map_err(|_| ContractError::InvalidDocument)?;
                let value = match reference.as_ref() {
                    "amp" => "&",
                    "lt" => "<",
                    "gt" => ">",
                    "apos" => "'",
                    "quot" => "\"",
                    _ => return Err(ContractError::InvalidDocument),
                };
                fields
                    .get_mut(field)
                    .ok_or(ContractError::InvalidDocument)?
                    .push_str(value);
            }
            Event::Decl(_) if !declaration_seen && stack.is_empty() && fields.is_empty() => {
                declaration_seen = true;
            }
            Event::Comment(_) => {}
            Event::Empty(_) | Event::PI(_) | Event::DocType(_) | Event::Decl(_) => {
                return Err(ContractError::InvalidDocument);
            }
            Event::Eof => break,
        }
    }
    if !stack.is_empty() || fields.len() != allowed_fields.len() {
        return Err(ContractError::InvalidDocument);
    }
    Ok(fields)
}

fn bounded_xml_document(xml: String, max_bytes: usize) -> Result<Vec<u8>, ContractError> {
    let body = xml.into_bytes();
    if body.len() > max_bytes {
        Err(ContractError::OutputLimit)
    } else {
        Ok(body)
    }
}

/// An address with the characters outside ASCII (names of any script) percent-encoded.
#[must_use]
pub fn web_address(address: String) -> String {
    if address.is_ascii() {
        return address;
    }
    let mut out = String::with_capacity(address.len() * 3);
    for byte in address.bytes() {
        if byte.is_ascii() {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

pub fn namespace_list(names: impl IntoIterator<Item = String>, base: &str) -> NamespaceList {
    NamespaceList {
        namespaces: NamespaceItems {
            namespace: names
                .into_iter()
                .map(|name| NamespaceRef {
                    href: web_address(format!("{base}/rest/namespaces/{name}.json")),
                    name,
                })
                .collect(),
        },
    }
}

/// Parses the bounded typed datastore JSON envelope without accepting literal connection strings.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for oversized or malformed input.
pub fn parse_data_store_json(
    input: &[u8],
    max_bytes: usize,
) -> Result<DataStoreInput, ContractError> {
    if input.len() > max_bytes {
        return Err(ContractError::InvalidDocument);
    }
    let body: DataStoreInputBody =
        serde_json::from_slice(input).map_err(|_| ContractError::InvalidDocument)?;
    Ok(body.data_store)
}

pub fn data_store_list(
    workspace: &str,
    names: impl IntoIterator<Item = String>,
    base: &str,
) -> DataStoreList {
    DataStoreList {
        data_stores: DataStoreItems {
            data_store: names
                .into_iter()
                .map(|name| DataStoreRef {
                    href: web_address(format!(
                        "{base}/rest/workspaces/{workspace}/datastores/{name}.json"
                    )),
                    name,
                })
                .collect(),
        },
    }
}

/// Parses a bounded `GeoServer` feature-type JSON envelope.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for oversized or malformed input.
pub fn parse_feature_type_json(
    input: &[u8],
    max_bytes: usize,
) -> Result<FeatureTypeInput, ContractError> {
    if input.len() > max_bytes {
        return Err(ContractError::InvalidDocument);
    }
    let raw: serde_json::Value =
        serde_json::from_slice(input).map_err(|_| ContractError::InvalidDocument)?;
    let metadata = raw
        .get("featureType")
        .and_then(|feature_type| feature_type.get("metadata"));
    let virtual_table = metadata.map(virtual_table_from_json).transpose()?.flatten();
    let vector_dimensions = metadata
        .map(vector_dimensions_from_json)
        .transpose()?
        .flatten();
    let description = raw
        .get("featureType")
        .map(description::from_json)
        .transpose()?
        .unwrap_or_default();
    let body: FeatureTypeInputBody =
        serde_json::from_value(raw).map_err(|_| ContractError::InvalidDocument)?;
    Ok(FeatureTypeInput {
        virtual_table,
        vector_dimensions,
        description,
        ..body.feature_type
    })
}

/// Parses a bounded feature-type XML document without resolving entities.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for unsupported or unsafe input.
pub fn parse_feature_type_xml(
    input: &[u8],
    max_bytes: usize,
) -> Result<FeatureTypeInput, ContractError> {
    if input.len() > max_bytes {
        return Err(ContractError::InvalidDocument);
    }
    // The metadata map has attributes (`<entry key="…">`); read the SQL view from it on its own.
    let (rest, virtual_table) = split_feature_type_metadata(input)?;
    let root = parse_bounded_xml_tree(&rest, max_bytes, 3, 100)?;
    if root.name != "featureType" {
        return Err(ContractError::InvalidDocument);
    }
    validate_root_children(
        &root,
        &[
            &["name", "nativeName", "srs", "store", "namespace"][..],
            &description::ELEMENTS,
        ]
        .concat(),
    )?;
    let reference = |name| {
        optional_child(&root, name)?
            .map(|node| {
                if node.children.is_empty() {
                    non_empty_text(node)
                } else {
                    validate_root_children(node, &["name"])?;
                    required_leaf(node, "name")
                }
            })
            .transpose()
            .map(|value| value.map(WorkspaceInput::Name))
    };
    Ok(FeatureTypeInput {
        name: required_leaf(&root, "name")?,
        native_name: optional_leaf(&root, "nativeName")?,
        srs: optional_leaf(&root, "srs")?,
        store: reference("store")?,
        namespace: reference("namespace")?,
        virtual_table,
        vector_dimensions: None,
        description: description::from_xml(&root)?,
    })
}

/// The feature type document without its `<metadata>` element, and the SQL view
/// (`<entry key="JDBC_VIRTUAL_TABLE"><virtualTable>`) that element holds, if any.
#[allow(
    clippy::too_many_lines,
    reason = "one pass reads every virtualTable field and the element bounds"
)]
fn split_feature_type_metadata(
    input: &[u8],
) -> Result<(Vec<u8>, Option<VirtualTableDocument>), ContractError> {
    let lowercase = input.to_ascii_lowercase();
    if lowercase.windows(9).any(|window| window == b"<!doctype")
        || lowercase.windows(8).any(|window| window == b"<!entity")
    {
        return Err(ContractError::InvalidDocument);
    }
    let mut reader = Reader::from_reader(input);
    let mut stack = Vec::<String>::new();
    let mut region = None::<(usize, usize)>;
    let mut table = None::<VirtualTableDocument>;
    let mut in_view_entry = false;
    let mut text = String::new();
    loop {
        let before = usize::try_from(reader.buffer_position())
            .map_err(|_| ContractError::InvalidDocument)?;
        match reader
            .read_event()
            .map_err(|_| ContractError::InvalidDocument)?
        {
            Event::Start(element) => {
                let name = String::from_utf8_lossy(element.local_name().as_ref()).into_owned();
                if stack.len() == 1 && name == "metadata" {
                    region = Some((before, before));
                }
                if name == "entry" && stack.last().is_some_and(|parent| parent == "metadata") {
                    in_view_entry = element.attributes().flatten().any(|attribute| {
                        attribute.key.local_name().as_ref() == b"key"
                            && attribute.value.as_ref() == VIRTUAL_TABLE_KEY.as_bytes()
                    });
                }
                if in_view_entry {
                    match (stack.last().map(String::as_str), name.as_str()) {
                        (Some("entry"), "virtualTable") => {
                            table = Some(VirtualTableDocument::default());
                        }
                        (Some("virtualTable"), "geometry") => {
                            if let Some(table) = table.as_mut() {
                                table.geometry = Some(VirtualTableGeometryDocument::default());
                            }
                        }
                        (Some("virtualTable"), "parameter") => {
                            if let Some(table) = table.as_mut() {
                                if table.parameters.len() >= 64 {
                                    return Err(ContractError::InvalidDocument);
                                }
                                table
                                    .parameters
                                    .push(VirtualTableParameterDocument::default());
                            }
                        }
                        _ => {}
                    }
                }
                if stack.len() >= 16 {
                    return Err(ContractError::InvalidDocument);
                }
                stack.push(name);
                text.clear();
            }
            Event::Text(value) => {
                text.push_str(&value.decode().map_err(|_| ContractError::InvalidDocument)?);
            }
            Event::CData(value) => {
                text.push_str(&value.decode().map_err(|_| ContractError::InvalidDocument)?);
            }
            Event::GeneralRef(reference) => {
                let name = String::from_utf8_lossy(reference.as_ref()).into_owned();
                text.push_str(match name.as_str() {
                    "lt" => "<",
                    "gt" => ">",
                    "amp" => "&",
                    "quot" => "\"",
                    "apos" => "'",
                    _ => return Err(ContractError::InvalidDocument),
                });
            }
            Event::End(_) => {
                let name = stack.pop().ok_or(ContractError::InvalidDocument)?;
                let parent = stack.last().map(String::as_str);
                if in_view_entry && let Some(table) = table.as_mut() {
                    let value = text.trim().to_owned();
                    match (parent, name.as_str()) {
                        (Some("virtualTable"), "name") => table.name = value,
                        (Some("virtualTable"), "sql") => table.sql = value,
                        (Some("virtualTable"), "escapeSql") => {
                            table.escape_sql = value.eq_ignore_ascii_case("true");
                        }
                        (Some("virtualTable"), "keyColumn") if !value.is_empty() => {
                            table.key_column = Some(value);
                        }
                        (Some("geometry"), field) => {
                            if let Some(geometry) = table.geometry.as_mut() {
                                match field {
                                    "name" => geometry.name = value,
                                    "type" => geometry.geometry_type = value,
                                    "srid" => {
                                        geometry.srid = Some(
                                            value
                                                .parse()
                                                .map_err(|_| ContractError::InvalidDocument)?,
                                        );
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
                                    "regexpValidator" if !value.is_empty() => {
                                        parameter.regexp_validator = Some(value);
                                    }
                                    _ => {}
                                }
                            }
                        }
                        _ => {}
                    }
                }
                if name == "entry" {
                    in_view_entry = false;
                }
                if stack.len() == 1
                    && name == "metadata"
                    && let Some((start, _)) = region
                {
                    let end = usize::try_from(reader.buffer_position())
                        .map_err(|_| ContractError::InvalidDocument)?;
                    region = Some((start, end));
                }
                text.clear();
            }
            Event::Eof => break,
            Event::DocType(_) => return Err(ContractError::InvalidDocument),
            _ => {}
        }
    }
    let mut rest = input.to_vec();
    if let Some((start, end)) = region.filter(|(start, end)| end > start) {
        rest.drain(start..end);
    }
    let table = table.filter(|table| !table.name.is_empty() || !table.sql.is_empty());
    if table
        .as_ref()
        .is_some_and(|table| table.name.is_empty() || table.sql.is_empty())
    {
        return Err(ContractError::InvalidDocument);
    }
    Ok((rest, table))
}

/// Encodes a bounded feature-type XML response.
///
/// # Errors
/// Returns [`ContractError::OutputLimit`] when the response exceeds the limit.
pub fn feature_type_xml(
    feature_type: &FeatureTypeView,
    max_bytes: usize,
) -> Result<Vec<u8>, ContractError> {
    bounded_xml_document(
        format!(
            "<featureType><name>{}</name><nativeName>{}</nativeName><srs>{}</srs><enabled>{}</enabled><store><name>{}</name></store><namespace><name>{}</name></namespace>{}{}</featureType>",
            xml_escape(&feature_type.name),
            xml_escape(&feature_type.native_name),
            xml_escape(&feature_type.srs),
            feature_type.enabled,
            xml_escape(&feature_type.store.name),
            xml_escape(&feature_type.namespace.name),
            description::to_xml(&feature_type.description),
            feature_type
                .metadata
                .as_ref()
                .map(metadata_xml)
                .unwrap_or_default()
        ),
        max_bytes,
    )
}

/// `<metadata>` with the SQL view and the time and elevation entries.
fn metadata_xml(metadata: &FeatureTypeMetadata) -> String {
    use std::fmt::Write as _;
    let mut xml = String::new();
    for entry in &metadata.entry {
        if let Some(table) = &entry.virtual_table {
            // `virtual_table_xml` writes a whole `<metadata>` element around the SQL view.
            let inner = virtual_table_xml(table);
            xml.push_str(
                inner
                    .strip_prefix("<metadata>")
                    .and_then(|rest| rest.strip_suffix("</metadata>"))
                    .unwrap_or(&inner),
            );
        }
        if let Some(info) = &entry.dimension_info {
            let _ = write!(
                xml,
                "<entry key=\"{}\"><dimensionInfo><enabled>{}</enabled><attribute>{}</attribute>{}<presentation>{}</presentation></dimensionInfo></entry>",
                xml_escape(&entry.key),
                info.enabled,
                xml_escape(&info.attribute),
                info.end_attribute
                    .as_deref()
                    .map(|end| format!("<endAttribute>{}</endAttribute>", xml_escape(end)))
                    .unwrap_or_default(),
                info.presentation,
            );
        }
    }
    if xml.is_empty() {
        xml
    } else {
        format!("<metadata>{xml}</metadata>")
    }
}

/// Encodes scalar feature-type collection members in `GeoServer` XML shape.
///
/// # Errors
/// Returns [`ContractError::OutputLimit`] when the response exceeds the limit.
pub fn feature_type_list_xml(
    names: impl IntoIterator<Item = String>,
    max_bytes: usize,
) -> Result<Vec<u8>, ContractError> {
    let mut document = String::from("<featureTypes>");
    for name in names {
        document.push_str("<featureType>");
        document.push_str(&xml_escape(&name));
        document.push_str("</featureType>");
    }
    document.push_str("</featureTypes>");
    bounded_xml_document(document, max_bytes)
}

pub fn feature_type_list(
    workspace: &str,
    store: &str,
    names: impl IntoIterator<Item = String>,
    base: &str,
) -> FeatureTypeList {
    FeatureTypeList {
        feature_types: FeatureTypeItems {
            feature_type: names
                .into_iter()
                .map(|name| FeatureTypeRef {
                    href: web_address(format!(
                        "{base}/rest/workspaces/{workspace}/datastores/{store}/featuretypes/{name}.json"
                    )),
                    name,
                })
                .collect(),
        },
    }
}

/// Parses a bounded `GeoServer` layer JSON envelope.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for oversized or malformed input.
pub fn parse_layer_json(input: &[u8], max_bytes: usize) -> Result<LayerInput, ContractError> {
    if input.len() > max_bytes {
        return Err(ContractError::InvalidDocument);
    }
    let body: LayerInputBody =
        serde_json::from_slice(input).map_err(|_| ContractError::InvalidDocument)?;
    Ok(body.layer)
}

/// Parses a bounded layer XML document without resolving entities.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for unsupported or unsafe input.
pub fn parse_layer_xml(input: &[u8], max_bytes: usize) -> Result<LayerInput, ContractError> {
    let root = parse_bounded_xml_tree(input, max_bytes, 3, 16)?;
    if root.name != "layer" {
        return Err(ContractError::InvalidDocument);
    }
    validate_root_children(&root, &["name", "defaultStyle", "queryable"])?;
    let default_style = optional_child(&root, "defaultStyle")?
        .map(|node| {
            if node.children.is_empty() {
                non_empty_text(node)
            } else {
                validate_root_children(node, &["name"])?;
                required_leaf(node, "name")
            }
        })
        .transpose()?
        .map(WorkspaceInput::Name);
    let queryable = optional_leaf(&root, "queryable")?
        .map(|value| match value.as_str() {
            "true" => Ok(true),
            "false" => Ok(false),
            _ => Err(ContractError::InvalidDocument),
        })
        .transpose()?;
    Ok(LayerInput {
        name: optional_leaf(&root, "name")?,
        default_style,
        queryable,
    })
}

/// Encodes a bounded layer XML response.
///
/// # Errors
/// Returns [`ContractError::OutputLimit`] when the response exceeds the limit.
pub fn layer_xml(layer: &LayerView, max_bytes: usize) -> Result<Vec<u8>, ContractError> {
    let default_style = layer
        .default_style
        .as_ref()
        .map_or_else(String::new, |style| {
            format!(
                "<defaultStyle><name>{}</name></defaultStyle>",
                xml_escape(&style.name)
            )
        });
    bounded_xml_document(
        format!(
            "<layer><name>{}</name><resource><name>{}</name></resource>{default_style}<queryable>{}</queryable></layer>",
            xml_escape(&layer.name),
            xml_escape(&layer.resource.name),
            layer.queryable
        ),
        max_bytes,
    )
}

/// Encodes scalar layer collection members in `GeoServer` XML shape.
///
/// # Errors
/// Returns [`ContractError::OutputLimit`] when the response exceeds the limit.
pub fn layer_list_xml(
    names: impl IntoIterator<Item = String>,
    max_bytes: usize,
) -> Result<Vec<u8>, ContractError> {
    let mut document = String::from("<layers>");
    for name in names {
        document.push_str("<layer>");
        document.push_str(&xml_escape(&name));
        document.push_str("</layer>");
    }
    document.push_str("</layers>");
    bounded_xml_document(document, max_bytes)
}

pub fn layer_list(
    workspace: &str,
    names: impl IntoIterator<Item = String>,
    base: &str,
) -> LayerList {
    LayerList {
        layers: LayerItems {
            layer: names
                .into_iter()
                .map(|name| LayerRef {
                    href: web_address(format!(
                        "{base}/rest/workspaces/{workspace}/layers/{name}.json"
                    )),
                    name,
                })
                .collect(),
        },
    }
}

pub fn style_list(
    workspace: &str,
    names: impl IntoIterator<Item = String>,
    base: &str,
) -> StyleList {
    StyleList {
        styles: StyleItems {
            style: names
                .into_iter()
                .map(|name| StyleRef {
                    href: web_address(if workspace.is_empty() {
                        format!("{base}/rest/styles/{name}.json")
                    } else {
                        format!("{base}/rest/workspaces/{workspace}/styles/{name}.json")
                    }),
                    name,
                })
                .collect(),
        },
    }
}

/// Encodes a bounded style metadata XML response.
///
/// # Errors
/// Returns [`ContractError::OutputLimit`] when the response exceeds the limit.
pub fn style_xml(style: &StyleView, max_bytes: usize) -> Result<Vec<u8>, ContractError> {
    bounded_xml_document(
        format!(
            "<style><name>{}</name><filename>{}</filename>{}</style>",
            xml_escape(&style.name),
            xml_escape(&style.filename),
            style
                .workspace
                .as_ref()
                .map_or_else(String::new, |workspace| format!(
                    "<workspace><name>{}</name></workspace>",
                    xml_escape(&workspace.name)
                ))
        ),
        max_bytes,
    )
}

/// Encodes scalar style collection members in `GeoServer` XML shape.
///
/// # Errors
/// Returns [`ContractError::OutputLimit`] when the response exceeds the limit.
pub fn style_list_xml(
    names: impl IntoIterator<Item = String>,
    max_bytes: usize,
) -> Result<Vec<u8>, ContractError> {
    let mut document = String::from("<styles>");
    for name in names {
        document.push_str("<style>");
        document.push_str(&xml_escape(&name));
        document.push_str("</style>");
    }
    document.push_str("</styles>");
    bounded_xml_document(document, max_bytes)
}

/// Parses a bounded `GeoServer` layer-group JSON envelope.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for oversized or malformed input.
pub fn parse_layer_group_json(
    input: &[u8],
    max_bytes: usize,
) -> Result<LayerGroupInput, ContractError> {
    if input.len() > max_bytes {
        return Err(ContractError::InvalidDocument);
    }
    let body: LayerGroupInputBody =
        serde_json::from_slice(input).map_err(|_| ContractError::InvalidDocument)?;
    Ok(body.layer_group)
}

/// Parses a bounded layer-group XML document without resolving entities.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for unsupported or unsafe input.
pub fn parse_layer_group_xml(
    input: &[u8],
    max_bytes: usize,
) -> Result<LayerGroupInput, ContractError> {
    let root = parse_bounded_xml_tree(input, max_bytes, 4, 1_024)?;
    if root.name != "layerGroup" {
        return Err(ContractError::InvalidDocument);
    }
    validate_root_children(
        &root,
        &["name", "workspace", "title", "publishables", "styles"],
    )?;
    let workspace = optional_child(&root, "workspace")?
        .map(reference_node_value)
        .transpose()?
        .map(WorkspaceInput::Name);
    let publishables =
        optional_child(&root, "publishables")?.ok_or(ContractError::InvalidDocument)?;
    validate_root_children(publishables, &["published"])?;
    let published = children_named(publishables, "published")
        .into_iter()
        .map(reference_node_value)
        .map(|value| value.map(WorkspaceInput::Name))
        .collect::<Result<Vec<_>, _>>()?;
    if published.is_empty() {
        return Err(ContractError::InvalidDocument);
    }
    let styles = optional_child(&root, "styles")?
        .map(|styles| {
            validate_root_children(styles, &["style"])?;
            children_named(styles, "style")
                .into_iter()
                .map(|style| {
                    if style.children.is_empty() && style.text.trim().is_empty() {
                        Ok(None)
                    } else {
                        reference_node_value(style).map(|value| Some(WorkspaceInput::Name(value)))
                    }
                })
                .collect::<Result<Vec<_>, ContractError>>()
        })
        .transpose()?
        .unwrap_or_default();
    Ok(LayerGroupInput {
        name: required_leaf(&root, "name")?,
        workspace,
        title: optional_leaf(&root, "title")?,
        publishables: PublishedInputItems { published },
        styles: GroupStyleInputItems { style: styles },
    })
}

fn reference_node_value(node: &BoundedXmlNode) -> Result<String, ContractError> {
    if node.children.is_empty() {
        non_empty_text(node)
    } else {
        validate_root_children(node, &["name"])?;
        required_leaf(node, "name")
    }
}

/// Encodes a bounded layer-group XML response.
///
/// # Errors
/// Returns [`ContractError::OutputLimit`] when the response exceeds the limit.
pub fn layer_group_xml(group: &LayerGroupView, max_bytes: usize) -> Result<Vec<u8>, ContractError> {
    let mut document = format!("<layerGroup><name>{}</name>", xml_escape(&group.name));
    if let Some(workspace) = &group.workspace {
        document.push_str("<workspace><name>");
        document.push_str(&xml_escape(&workspace.name));
        document.push_str("</name></workspace>");
    }
    if let Some(title) = &group.title {
        document.push_str("<title>");
        document.push_str(&xml_escape(title));
        document.push_str("</title>");
    }
    document.push_str("<publishables>");
    for published in &group.publishables.published {
        document.push_str("<published><name>");
        document.push_str(&xml_escape(&published.name));
        document.push_str("</name></published>");
    }
    document.push_str("</publishables><styles>");
    for style in &group.styles.style {
        if let Some(style) = style {
            document.push_str("<style><name>");
            document.push_str(&xml_escape(&style.name));
            document.push_str("</name></style>");
        } else {
            document.push_str("<style/>");
        }
    }
    document.push_str("</styles></layerGroup>");
    bounded_xml_document(document, max_bytes)
}

/// Encodes scalar layer-group collection members in `GeoServer` XML shape.
///
/// # Errors
/// Returns [`ContractError::OutputLimit`] when the response exceeds the limit.
pub fn layer_group_list_xml(
    names: impl IntoIterator<Item = String>,
    max_bytes: usize,
) -> Result<Vec<u8>, ContractError> {
    let mut document = String::from("<layerGroups>");
    for name in names {
        document.push_str("<layerGroup>");
        document.push_str(&xml_escape(&name));
        document.push_str("</layerGroup>");
    }
    document.push_str("</layerGroups>");
    bounded_xml_document(document, max_bytes)
}

pub fn layer_group_list(
    workspace: &str,
    names: impl IntoIterator<Item = String>,
    base: &str,
) -> LayerGroupList {
    LayerGroupList {
        layer_groups: LayerGroupItems {
            layer_group: names
                .into_iter()
                .map(|name| LayerGroupRef {
                    href: web_address(if workspace.is_empty() {
                        format!("{base}/rest/layergroups/{name}.json")
                    } else {
                        format!("{base}/rest/workspaces/{workspace}/layergroups/{name}.json")
                    }),
                    name,
                })
                .collect(),
        },
    }
}

/// Parses a bounded `GeoServer` WMS settings JSON envelope.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for oversized or malformed input.
pub fn parse_wms_settings_json(
    input: &[u8],
    max_bytes: usize,
) -> Result<WmsSettingsInput, ContractError> {
    if input.len() > max_bytes {
        return Err(ContractError::InvalidDocument);
    }
    let body: WmsSettingsInputBody =
        serde_json::from_slice(input).map_err(|_| ContractError::InvalidDocument)?;
    Ok(body.wms)
}

/// Parses bounded WMS service settings XML.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for unsupported or unsafe input.
pub fn parse_wms_settings_xml(
    input: &[u8],
    max_bytes: usize,
) -> Result<WmsSettingsInput, ContractError> {
    let fields = parse_basic_settings_xml(input, max_bytes, "wms", &[])?;
    Ok(WmsSettingsInput {
        id: fields.id,
        enabled: fields.enabled,
        name: fields.name,
        title: fields.title,
        abstract_text: fields.abstract_text,
        disabled_versions: fields.disabled_versions,
    })
}

/// Parses a bounded `GeoServer` WFS settings JSON envelope.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for oversized or malformed input.
pub fn parse_wfs_settings_json(
    input: &[u8],
    max_bytes: usize,
) -> Result<WfsSettingsInput, ContractError> {
    if input.len() > max_bytes {
        return Err(ContractError::InvalidDocument);
    }
    let body: WfsSettingsInputBody =
        serde_json::from_slice(input).map_err(|_| ContractError::InvalidDocument)?;
    Ok(body.wfs)
}

/// Parses bounded WFS service settings XML.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for unsupported or unsafe input.
pub fn parse_wfs_settings_xml(
    input: &[u8],
    max_bytes: usize,
) -> Result<WfsSettingsInput, ContractError> {
    let root = parse_bounded_xml_tree(input, max_bytes, 4, 64)?;
    validate_settings_root(
        &root,
        "wfs",
        &[
            "id",
            "enabled",
            "name",
            "title",
            "abstract",
            "abstrct",
            "serviceLevel",
            "maxFeatures",
            "featureBounding",
            "disabledVersions",
        ],
    )?;
    Ok(WfsSettingsInput {
        id: optional_leaf(&root, "id")?,
        enabled: optional_bool_leaf(&root, "enabled")?,
        name: optional_leaf(&root, "name")?,
        title: optional_leaf(&root, "title")?,
        abstract_text: optional_service_abstract(&root)?,
        disabled_versions: service_versions::parse(&root)?,
        service_level: optional_leaf(&root, "serviceLevel")?,
        max_features: optional_leaf(&root, "maxFeatures")?
            .map(|value| value.parse().map_err(|_| ContractError::InvalidDocument))
            .transpose()?,
        feature_bounding: optional_bool_leaf(&root, "featureBounding")?,
    })
}

/// Parses bounded `GeoServer` WMTS settings JSON.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for oversized or malformed input.
pub fn parse_wmts_settings_json(
    input: &[u8],
    max_bytes: usize,
) -> Result<BasicServiceSettingsInput, ContractError> {
    if input.len() > max_bytes {
        return Err(ContractError::InvalidDocument);
    }
    let body: WmtsSettingsInputBody =
        serde_json::from_slice(input).map_err(|_| ContractError::InvalidDocument)?;
    Ok(body.wmts)
}

/// Parses bounded WMTS service settings XML.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for unsupported or unsafe input.
pub fn parse_wmts_settings_xml(
    input: &[u8],
    max_bytes: usize,
) -> Result<BasicServiceSettingsInput, ContractError> {
    parse_basic_settings_xml(input, max_bytes, "wmts", &[])
}

/// Parses bounded `GeoServer` WCS settings JSON.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for oversized or malformed input.
pub fn parse_wcs_settings_json(
    input: &[u8],
    max_bytes: usize,
) -> Result<BasicServiceSettingsInput, ContractError> {
    if input.len() > max_bytes {
        return Err(ContractError::InvalidDocument);
    }
    let body: WcsSettingsInputBody =
        serde_json::from_slice(input).map_err(|_| ContractError::InvalidDocument)?;
    Ok(body.wcs)
}

/// Parses bounded WCS service settings XML.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for unsupported or unsafe input.
pub fn parse_wcs_settings_xml(
    input: &[u8],
    max_bytes: usize,
) -> Result<BasicServiceSettingsInput, ContractError> {
    parse_basic_settings_xml(input, max_bytes, "wcs", &[])
}

fn parse_basic_settings_xml(
    input: &[u8],
    max_bytes: usize,
    root_name: &str,
    extra_fields: &[&str],
) -> Result<BasicServiceSettingsInput, ContractError> {
    let root = parse_bounded_xml_tree(input, max_bytes, 4, 64)?;
    let mut allowed = vec![
        "id",
        "enabled",
        "name",
        "title",
        "abstract",
        "abstrct",
        "disabledVersions",
    ];
    allowed.extend_from_slice(extra_fields);
    validate_settings_root(&root, root_name, &allowed)?;
    Ok(BasicServiceSettingsInput {
        id: optional_leaf(&root, "id")?,
        enabled: optional_bool_leaf(&root, "enabled")?,
        name: optional_leaf(&root, "name")?,
        title: optional_leaf(&root, "title")?,
        abstract_text: optional_service_abstract(&root)?,
        disabled_versions: service_versions::parse(&root)?,
    })
}

fn validate_settings_root(
    root: &BoundedXmlNode,
    root_name: &str,
    allowed: &[&str],
) -> Result<(), ContractError> {
    if root.name != root_name {
        return Err(ContractError::InvalidDocument);
    }
    validate_root_children(root, allowed)
}

fn optional_bool_leaf(root: &BoundedXmlNode, name: &str) -> Result<Option<bool>, ContractError> {
    optional_leaf(root, name)?
        .map(|value| match value.as_str() {
            "true" => Ok(true),
            "false" => Ok(false),
            _ => Err(ContractError::InvalidDocument),
        })
        .transpose()
}

/// Encodes WMS service settings XML.
///
/// # Errors
/// Returns [`ContractError::OutputLimit`] when the response exceeds the limit.
pub fn wms_settings_xml(
    settings: &WmsSettingsView,
    max_bytes: usize,
) -> Result<Vec<u8>, ContractError> {
    basic_settings_xml(
        "wms",
        &settings.id,
        settings.enabled,
        &settings.name,
        &settings.title,
        &settings.abstract_text,
        &settings.disabled_versions.xml(),
        max_bytes,
    )
}

/// Encodes WFS service settings XML.
///
/// # Errors
/// Returns [`ContractError::OutputLimit`] when the response exceeds the limit.
pub fn wfs_settings_xml(
    settings: &WfsSettingsView,
    max_bytes: usize,
) -> Result<Vec<u8>, ContractError> {
    let extra = format!(
        "{}<maxFeatures>{}</maxFeatures><featureBounding>{}</featureBounding>{}",
        settings
            .service_level
            .as_ref()
            .map_or_else(String::new, |s| format!(
                "<serviceLevel>{}</serviceLevel>",
                xml_escape(s)
            )),
        settings.max_features,
        settings.feature_bounding,
        settings.disabled_versions.xml()
    );
    basic_settings_xml(
        "wfs",
        &settings.id,
        settings.enabled,
        &settings.name,
        &settings.title,
        &settings.abstract_text,
        &extra,
        max_bytes,
    )
}

/// Encodes basic service settings XML for WMTS or WCS.
///
/// # Errors
/// Returns [`ContractError::OutputLimit`] when the response exceeds the limit.
pub fn basic_service_settings_xml(
    root: &str,
    settings: &BasicServiceSettingsView,
    max_bytes: usize,
) -> Result<Vec<u8>, ContractError> {
    if !matches!(root, "wmts" | "wcs") {
        return Err(ContractError::InvalidDocument);
    }
    basic_settings_xml(
        root,
        &settings.id,
        settings.enabled,
        &settings.name,
        &settings.title,
        &settings.abstract_text,
        &settings.disabled_versions.xml(),
        max_bytes,
    )
}

#[allow(clippy::too_many_arguments)]
fn basic_settings_xml(
    root: &str,
    id: &str,
    enabled: bool,
    name: &str,
    title: &str,
    abstract_text: &str,
    extra: &str,
    max_bytes: usize,
) -> Result<Vec<u8>, ContractError> {
    bounded_xml_document(
        format!(
            "<{root}><id>{}</id><enabled>{enabled}</enabled><name>{}</name><title>{}</title><abstract>{}</abstract>{extra}</{root}>",
            xml_escape(id),
            xml_escape(name),
            xml_escape(title),
            xml_escape(abstract_text)
        ),
        max_bytes,
    )
}

/// Parses a bounded `GeoServer` coverage-store JSON envelope.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for oversized or malformed input.
pub fn parse_coverage_store_json(
    input: &[u8],
    max_bytes: usize,
) -> Result<CoverageStoreInput, ContractError> {
    if input.len() > max_bytes {
        return Err(ContractError::InvalidDocument);
    }
    let value: serde_json::Value =
        serde_json::from_slice(input).map_err(|_| ContractError::InvalidDocument)?;
    if value
        .get("coverageStore")
        .and_then(serde_json::Value::as_object)
        .is_some_and(|o| {
            ["user", "username", "password", "credentials"]
                .iter()
                .any(|k| o.contains_key(*k))
        })
    {
        return Err(ContractError::InvalidDocument);
    }
    let body: CoverageStoreInputBody =
        serde_json::from_slice(input).map_err(|_| ContractError::InvalidDocument)?;
    Ok(body.coverage_store)
}

/// Parses a bounded coverage-store XML document without resolving entities.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for unsupported or unsafe input.
pub fn parse_coverage_store_xml(
    input: &[u8],
    max_bytes: usize,
) -> Result<CoverageStoreInput, ContractError> {
    let root = parse_bounded_xml_tree(input, max_bytes, 3, 16)?;
    if root.name != "coverageStore" {
        return Err(ContractError::InvalidDocument);
    }
    validate_root_children(
        &root,
        &[
            "name",
            "workspace",
            "type",
            "url",
            "credentialReference",
            "cogSettings",
        ],
    )?;
    let workspace = optional_child(&root, "workspace")?
        .map(|node| {
            if node.children.is_empty() {
                non_empty_text(node)
            } else {
                validate_root_children(node, &["name"])?;
                required_leaf(node, "name")
            }
        })
        .transpose()?
        .map(WorkspaceInput::Name);
    Ok(CoverageStoreInput {
        credential_reference: optional_leaf(&root, "credentialReference")?,
        cog_settings: optional_child(&root, "cogSettings")?
            .map(|node| {
                validate_root_children(node, &["rangeReaderSettings", "useCachingStream"])?;
                let caching = optional_leaf(node, "useCachingStream")?
                    .map(|s| {
                        s.parse::<bool>()
                            .map_err(|_| ContractError::InvalidDocument)
                    })
                    .transpose()?;
                Ok::<_, ContractError>(CogSettingsInput {
                    range_reader_settings: optional_leaf(node, "rangeReaderSettings")?,
                    use_caching_stream: caching,
                })
            })
            .transpose()?,
        name: required_leaf(&root, "name")?,
        workspace,
        store_type: optional_leaf(&root, "type")?,
        url: optional_leaf(&root, "url")?,
    })
}

/// Encodes a redacted bounded coverage-store XML response.
///
/// # Errors
/// Returns [`ContractError::OutputLimit`] when the response exceeds the limit.
pub fn coverage_store_xml(
    store: &CoverageStoreView,
    max_bytes: usize,
) -> Result<Vec<u8>, ContractError> {
    let credential = store
        .credential_reference
        .as_ref()
        .map_or_else(String::new, |r| {
            format!(
                "<credentialReference>{}</credentialReference>",
                xml_escape(r)
            )
        });
    let settings = store.cog_settings.as_ref().map_or_else(String::new,|settings|format!("<cogSettings><rangeReaderSettings>{}</rangeReaderSettings><useCachingStream>{}</useCachingStream></cogSettings>",xml_escape(settings.range_reader_settings.as_deref().unwrap_or("HTTP")),settings.use_caching_stream.unwrap_or(false)));
    bounded_xml_document(
        format!(
            "<coverageStore><name>{}</name><workspace><name>{}</name></workspace><type>{}</type><enabled>{}</enabled><url>[redacted]</url><coverages>{}</coverages>{}{}</coverageStore>",
            xml_escape(&store.name),
            xml_escape(&store.workspace.name),
            xml_escape(&store.store_type),
            store.enabled,
            xml_escape(&store.coverages),
            credential,
            settings
        ),
        max_bytes,
    )
}

/// Encodes scalar coverage-store collection members in `GeoServer` XML shape.
///
/// # Errors
/// Returns [`ContractError::OutputLimit`] when the response exceeds the limit.
pub fn coverage_store_list_xml(
    names: impl IntoIterator<Item = String>,
    max_bytes: usize,
) -> Result<Vec<u8>, ContractError> {
    let mut document = String::from("<coverageStores>");
    for name in names {
        document.push_str("<coverageStore>");
        document.push_str(&xml_escape(&name));
        document.push_str("</coverageStore>");
    }
    document.push_str("</coverageStores>");
    bounded_xml_document(document, max_bytes)
}

pub fn coverage_store_list(
    workspace: &str,
    names: impl IntoIterator<Item = String>,
    base: &str,
) -> CoverageStoreList {
    CoverageStoreList {
        coverage_stores: CoverageStoreItems {
            coverage_store: names
                .into_iter()
                .map(|name| CoverageStoreRef {
                    href: web_address(format!(
                        "{base}/rest/workspaces/{workspace}/coveragestores/{name}.json"
                    )),
                    name,
                })
                .collect(),
        },
    }
}

/// Parses a bounded credential-free `GeoServer` WMS-store JSON envelope.
///
/// Unknown fields are rejected so username/password and connection extensions cannot be accepted
/// before their secret-reference contract is implemented.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for oversized or malformed input.
pub fn parse_wms_store_json(
    input: &[u8],
    max_bytes: usize,
) -> Result<WmsStoreInput, ContractError> {
    if input.len() > max_bytes {
        return Err(ContractError::InvalidDocument);
    }
    let body: WmsStoreInputBody =
        serde_json::from_slice(input).map_err(|_| ContractError::InvalidDocument)?;
    Ok(body.wms_store)
}

/// Parses the bounded credential-free WMS-store XML profile.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for entities, attributes, duplicate or unknown
/// fields, nested values, excessive structure, or malformed input.
pub fn parse_wms_store_xml(input: &[u8], max_bytes: usize) -> Result<WmsStoreInput, ContractError> {
    let root = parse_bounded_xml_tree(input, max_bytes, 3, 16)?;
    if root.name != "wmsStore" {
        return Err(ContractError::InvalidDocument);
    }
    validate_root_children(
        &root,
        &[
            "name",
            "workspace",
            "type",
            "capabilitiesURL",
            "credentialReference",
            "enabled",
        ],
    )?;
    let workspace = optional_child(&root, "workspace")?
        .map(|node| {
            if node.children.is_empty() {
                non_empty_text(node)
            } else {
                validate_root_children(node, &["name"])?;
                required_leaf(node, "name")
            }
        })
        .transpose()?
        .map(WorkspaceInput::Name);
    let enabled = optional_leaf(&root, "enabled")?
        .map(|value| match value.as_str() {
            "true" => Ok(true),
            "false" => Ok(false),
            _ => Err(ContractError::InvalidDocument),
        })
        .transpose()?;
    Ok(WmsStoreInput {
        name: required_leaf(&root, "name")?,
        workspace,
        store_type: optional_leaf(&root, "type")?,
        capabilities_url: optional_leaf(&root, "capabilitiesURL")?,
        credential_reference: optional_leaf(&root, "credentialReference")?,
        enabled,
    })
}

/// Encodes a redacted bounded WMS-store XML response.
///
/// # Errors
/// Returns [`ContractError::OutputLimit`] when the response exceeds the limit.
pub fn wms_store_xml(store: &WmsStoreView, max_bytes: usize) -> Result<Vec<u8>, ContractError> {
    bounded_xml_document(
        format!(
            "<wmsStore><name>{}</name><workspace><name>{}</name></workspace><type>{}</type><enabled>{}</enabled><capabilitiesURL>[redacted]</capabilitiesURL></wmsStore>",
            xml_escape(&store.name),
            xml_escape(&store.workspace.name),
            xml_escape(&store.store_type),
            store.enabled
        ),
        max_bytes,
    )
}

/// Encodes scalar WMS-store collection members in `GeoServer` XML shape.
///
/// # Errors
/// Returns [`ContractError::OutputLimit`] when the response exceeds the limit.
pub fn wms_store_list_xml(
    names: impl IntoIterator<Item = String>,
    max_bytes: usize,
) -> Result<Vec<u8>, ContractError> {
    let mut document = String::from("<wmsStores>");
    for name in names {
        document.push_str("<wmsStore>");
        document.push_str(&xml_escape(&name));
        document.push_str("</wmsStore>");
    }
    document.push_str("</wmsStores>");
    bounded_xml_document(document, max_bytes)
}

#[must_use]
pub fn wms_store_list(
    workspace: &str,
    names: impl IntoIterator<Item = String>,
    base: &str,
) -> WmsStoreList {
    WmsStoreList {
        wms_stores: WmsStoreItems {
            wms_store: names
                .into_iter()
                .map(|name| WmsStoreRef {
                    href: web_address(format!(
                        "{base}/rest/workspaces/{workspace}/wmsstores/{name}.json"
                    )),
                    name,
                })
                .collect(),
        },
    }
}

/// Encodes configured cascaded WMS layer collection members in `GeoServer` XML shape.
///
/// # Errors
/// Returns [`ContractError::OutputLimit`] when the response exceeds the limit.
pub fn wms_layer_list_xml(
    names: impl IntoIterator<Item = String>,
    max_bytes: usize,
) -> Result<Vec<u8>, ContractError> {
    let mut document = String::from("<wmsLayers>");
    for name in names {
        document.push_str("<wmsLayer><name>");
        document.push_str(&xml_escape(&name));
        document.push_str("</name></wmsLayer>");
    }
    document.push_str("</wmsLayers>");
    bounded_xml_document(document, max_bytes)
}

#[must_use]
pub fn wms_layer_list(
    workspace: &str,
    names: impl IntoIterator<Item = String>,
    base: &str,
) -> WmsLayerList {
    WmsLayerList {
        wms_layers: WmsLayerItems {
            wms_layer: names
                .into_iter()
                .map(|name| WmsLayerRef {
                    href: web_address(format!(
                        "{base}/rest/workspaces/{workspace}/wmslayers/{name}.json"
                    )),
                    name,
                })
                .collect(),
        },
    }
}

#[must_use]
pub fn wms_available_layer_list(names: impl IntoIterator<Item = String>) -> WmsAvailableLayerList {
    WmsAvailableLayerList {
        list: WmsAvailableLayerItems {
            string: names.into_iter().collect(),
        },
    }
}

/// Encodes unconfigured remote WMS layer names in the source controller XML shape.
///
/// # Errors
/// Returns [`ContractError::OutputLimit`] when the response exceeds the limit.
pub fn wms_available_layer_list_xml(
    names: impl IntoIterator<Item = String>,
    max_bytes: usize,
) -> Result<Vec<u8>, ContractError> {
    let mut document = String::from("<list>");
    for name in names {
        document.push_str("<wmsLayerName>");
        document.push_str(&xml_escape(&name));
        document.push_str("</wmsLayerName>");
    }
    document.push_str("</list>");
    bounded_xml_document(document, max_bytes)
}

/// Encodes one bounded configured cascaded WMS layer XML response.
///
/// # Errors
/// Returns [`ContractError::OutputLimit`] when the response exceeds the limit.
pub fn wms_layer_xml(layer: &WmsLayerView, max_bytes: usize) -> Result<Vec<u8>, ContractError> {
    bounded_xml_document(
        format!(
            "<wmsLayer><name>{}</name><nativeName>{}</nativeName><namespace><name>{}</name></namespace><store>{}</store><enabled>{}</enabled><srs>{}</srs></wmsLayer>",
            xml_escape(&layer.name),
            xml_escape(&layer.native_name),
            xml_escape(&layer.namespace.name),
            xml_escape(&layer.store),
            layer.enabled,
            xml_escape(&layer.srs),
        ),
        max_bytes,
    )
}

/// Parses a bounded configured cascaded WMS layer JSON envelope.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for oversized, malformed, or unknown-field input.
pub fn parse_wms_layer_json(
    input: &[u8],
    max_bytes: usize,
) -> Result<WmsLayerInput, ContractError> {
    if input.len() > max_bytes {
        return Err(ContractError::InvalidDocument);
    }
    let body: WmsLayerInputBody =
        serde_json::from_slice(input).map_err(|_| ContractError::InvalidDocument)?;
    Ok(body.wms_layer)
}

/// Parses a bounded configured cascaded WMS layer XML document without resolving entities.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for unsupported or unsafe input.
pub fn parse_wms_layer_xml(input: &[u8], max_bytes: usize) -> Result<WmsLayerInput, ContractError> {
    let root = parse_bounded_xml_tree(input, max_bytes, 3, 16)?;
    if root.name != "wmsLayer" {
        return Err(ContractError::InvalidDocument);
    }
    validate_root_children(
        &root,
        &["name", "nativeName", "namespace", "store", "enabled", "srs"],
    )?;
    let reference = |field| {
        optional_child(&root, field)?
            .map(|node| {
                if node.children.is_empty() {
                    non_empty_text(node)
                } else {
                    validate_root_children(node, &["name"])?;
                    required_leaf(node, "name")
                }
            })
            .transpose()
            .map(|value| value.map(WorkspaceInput::Name))
    };
    Ok(WmsLayerInput {
        name: required_leaf(&root, "name")?,
        native_name: optional_leaf(&root, "nativeName")?,
        namespace: reference("namespace")?,
        store: reference("store")?,
        enabled: optional_leaf(&root, "enabled")?
            .map(|value| match value.as_str() {
                "true" => Ok(true),
                "false" => Ok(false),
                _ => Err(ContractError::InvalidDocument),
            })
            .transpose()?,
        srs: optional_leaf(&root, "srs")?,
    })
}

/// Parses a bounded credential-free WFS-store JSON envelope.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for oversized, malformed, or unknown-field input.
pub fn parse_wfs_store_json(
    input: &[u8],
    max_bytes: usize,
) -> Result<WfsStoreInput, ContractError> {
    if input.len() > max_bytes {
        return Err(ContractError::InvalidDocument);
    }
    let body: WfsStoreInputBody =
        serde_json::from_slice(input).map_err(|_| ContractError::InvalidDocument)?;
    Ok(body.wfs_store)
}

/// Parses the bounded credential-free WFS-store XML profile.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for unsafe, duplicate, unknown, or malformed input.
pub fn parse_wfs_store_xml(input: &[u8], max_bytes: usize) -> Result<WfsStoreInput, ContractError> {
    let root = parse_bounded_xml_tree(input, max_bytes, 3, 16)?;
    if root.name != "wfsStore" {
        return Err(ContractError::InvalidDocument);
    }
    validate_root_children(
        &root,
        &[
            "name",
            "workspace",
            "type",
            "capabilitiesURL",
            "credentialReference",
            "enabled",
        ],
    )?;
    let workspace = optional_child(&root, "workspace")?
        .map(|node| {
            if node.children.is_empty() {
                non_empty_text(node)
            } else {
                validate_root_children(node, &["name"])?;
                required_leaf(node, "name")
            }
        })
        .transpose()?
        .map(WorkspaceInput::Name);
    let enabled = optional_leaf(&root, "enabled")?
        .map(|value| match value.as_str() {
            "true" => Ok(true),
            "false" => Ok(false),
            _ => Err(ContractError::InvalidDocument),
        })
        .transpose()?;
    Ok(WfsStoreInput {
        name: required_leaf(&root, "name")?,
        workspace,
        store_type: optional_leaf(&root, "type")?,
        capabilities_url: optional_leaf(&root, "capabilitiesURL")?,
        credential_reference: optional_leaf(&root, "credentialReference")?,
        enabled,
    })
}

/// Encodes a redacted bounded WFS-store XML response.
///
/// # Errors
/// Returns [`ContractError::OutputLimit`] when the response exceeds the limit.
pub fn wfs_store_xml(store: &WfsStoreView, max_bytes: usize) -> Result<Vec<u8>, ContractError> {
    bounded_xml_document(
        format!(
            "<wfsStore><name>{}</name><workspace><name>{}</name></workspace><type>{}</type><enabled>{}</enabled><capabilitiesURL>[redacted]</capabilitiesURL></wfsStore>",
            xml_escape(&store.name),
            xml_escape(&store.workspace.name),
            xml_escape(&store.store_type),
            store.enabled
        ),
        max_bytes,
    )
}

/// Encodes scalar WFS-store collection members in `GeoServer` XML shape.
///
/// # Errors
/// Returns [`ContractError::OutputLimit`] when the response exceeds the limit.
pub fn wfs_store_list_xml(
    names: impl IntoIterator<Item = String>,
    max_bytes: usize,
) -> Result<Vec<u8>, ContractError> {
    let mut document = String::from("<wfsStores>");
    for name in names {
        document.push_str("<wfsStore>");
        document.push_str(&xml_escape(&name));
        document.push_str("</wfsStore>");
    }
    document.push_str("</wfsStores>");
    bounded_xml_document(document, max_bytes)
}

#[must_use]
pub fn wfs_store_list(
    workspace: &str,
    names: impl IntoIterator<Item = String>,
    base: &str,
) -> WfsStoreList {
    WfsStoreList {
        wfs_stores: WfsStoreItems {
            wfs_store: names
                .into_iter()
                .map(|name| WfsStoreRef {
                    href: web_address(format!(
                        "{base}/rest/workspaces/{workspace}/wfsstores/{name}.json"
                    )),
                    name,
                })
                .collect(),
        },
    }
}

/// Parses a bounded `GeoServer` coverage JSON envelope.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for oversized or malformed input.
pub fn parse_coverage_json(input: &[u8], max_bytes: usize) -> Result<CoverageInput, ContractError> {
    if input.len() > max_bytes {
        return Err(ContractError::InvalidDocument);
    }
    let raw: serde_json::Value =
        serde_json::from_slice(input).map_err(|_| ContractError::InvalidDocument)?;
    let description = raw
        .get("coverage")
        .map(description::from_json)
        .transpose()?
        .unwrap_or_default();
    let body: CoverageInputBody =
        serde_json::from_value(raw).map_err(|_| ContractError::InvalidDocument)?;
    Ok(CoverageInput {
        description,
        ..body.coverage
    })
}

/// Parses a bounded coverage XML document without resolving entities.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for unsupported or unsafe input.
pub fn parse_coverage_xml(input: &[u8], max_bytes: usize) -> Result<CoverageInput, ContractError> {
    let root = parse_bounded_xml_tree(input, max_bytes, 4, 160)?;
    if root.name != "coverage" {
        return Err(ContractError::InvalidDocument);
    }
    validate_root_children(
        &root,
        &[
            &["name", "nativeName", "srs", "store", "parameters"][..],
            &description::ELEMENTS,
        ]
        .concat(),
    )?;
    let store = optional_child(&root, "store")?
        .map(|node| {
            if node.children.is_empty() {
                non_empty_text(node)
            } else {
                validate_root_children(node, &["name"])?;
                required_leaf(node, "name")
            }
        })
        .transpose()?
        .map(WorkspaceInput::Name);
    Ok(CoverageInput {
        name: required_leaf(&root, "name")?,
        native_name: optional_leaf(&root, "nativeName")?,
        srs: optional_leaf(&root, "srs")?,
        store,
        description: description::from_xml(&root)?,
    })
}

/// Encodes a bounded coverage XML response.
///
/// # Errors
/// Returns [`ContractError::OutputLimit`] when the response exceeds the limit.
pub fn coverage_xml(coverage: &CoverageView, max_bytes: usize) -> Result<Vec<u8>, ContractError> {
    bounded_xml_document(
        format!(
            "<coverage><name>{}</name><nativeName>{}</nativeName><srs>{}</srs><enabled>{}</enabled><store><name>{}</name></store>{}</coverage>",
            xml_escape(&coverage.name),
            xml_escape(&coverage.native_name),
            xml_escape(&coverage.srs),
            coverage.enabled,
            xml_escape(&coverage.store.name),
            description::to_xml(&coverage.description)
        ),
        max_bytes,
    )
}

/// Encodes scalar coverage collection members in `GeoServer` XML shape.
///
/// # Errors
/// Returns [`ContractError::OutputLimit`] when the response exceeds the limit.
pub fn coverage_list_xml(
    names: impl IntoIterator<Item = String>,
    max_bytes: usize,
) -> Result<Vec<u8>, ContractError> {
    let mut document = String::from("<coverages>");
    for name in names {
        document.push_str("<coverage>");
        document.push_str(&xml_escape(&name));
        document.push_str("</coverage>");
    }
    document.push_str("</coverages>");
    bounded_xml_document(document, max_bytes)
}

pub fn coverage_list(
    workspace: &str,
    store: &str,
    names: impl IntoIterator<Item = String>,
    base: &str,
) -> CoverageList {
    CoverageList {
        coverages: CoverageItems {
            coverage: names
                .into_iter()
                .map(|name| CoverageRef {
                    href: web_address(format!(
                        "{base}/rest/workspaces/{workspace}/coveragestores/{store}/coverages/{name}.json"
                    )),
                    name,
                })
                .collect(),
        },
    }
}

/// Most layer data-access rules one document may carry.
pub const MAX_LAYER_RULE_DOCUMENT_ENTRIES: usize = 10_000;

/// Parses `GeoServer` layer data-access rules JSON: `{"ws.layer.r": "ROLE_A,ROLE_B"}`.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for empty, oversized, non-object, non-string or
/// too many entries. Rule and role syntax is checked by the security crate.
pub fn parse_layer_rules_json(
    input: &[u8],
    max_bytes: usize,
) -> Result<BTreeMap<String, String>, ContractError> {
    if input.is_empty() || input.len() > max_bytes {
        return Err(ContractError::InvalidDocument);
    }
    let document = serde_json::from_slice::<serde_json::Map<String, serde_json::Value>>(input)
        .map_err(|_| ContractError::InvalidDocument)?;
    if document.len() > MAX_LAYER_RULE_DOCUMENT_ENTRIES {
        return Err(ContractError::InvalidDocument);
    }
    document
        .into_iter()
        .map(|(rule, roles)| match roles {
            serde_json::Value::String(roles) => Ok((rule, roles)),
            _ => Err(ContractError::InvalidDocument),
        })
        .collect()
}

/// Parses `GeoServer` layer data-access rules XML:
/// `<rules><rule resource="ws.layer.r">ROLE_A,ROLE_B</rule></rules>`.
///
/// # Errors
/// Returns [`ContractError::InvalidDocument`] for malformed, unsafe, oversized, unknown,
/// duplicate or too many entries.
pub fn parse_layer_rules_xml(
    input: &[u8],
    max_bytes: usize,
) -> Result<BTreeMap<String, String>, ContractError> {
    if input.is_empty() || input.len() > max_bytes {
        return Err(ContractError::InvalidDocument);
    }
    let mut reader = Reader::from_reader(input);
    reader.config_mut().trim_text(true);
    let mut rules = BTreeMap::new();
    let mut in_root = false;
    let mut current: Option<(String, String)> = None;
    let mut root_closed = false;
    loop {
        match reader
            .read_event()
            .map_err(|_| ContractError::InvalidDocument)?
        {
            Event::Decl(_) | Event::Comment(_) if !in_root && current.is_none() => {}
            Event::Start(element)
                if !in_root && !root_closed && element.name().as_ref() == b"rules" =>
            {
                in_root = true;
            }
            Event::Empty(element)
                if !in_root && !root_closed && element.name().as_ref() == b"rules" =>
            {
                root_closed = true;
            }
            Event::Start(element)
                if in_root && current.is_none() && element.name().as_ref() == b"rule" =>
            {
                let mut resource = None;
                for attribute in element.attributes() {
                    let attribute = attribute.map_err(|_| ContractError::InvalidDocument)?;
                    if attribute.key.as_ref() != b"resource" || resource.is_some() {
                        return Err(ContractError::InvalidDocument);
                    }
                    let value = attribute
                        .decoded_and_normalized_value(
                            quick_xml::XmlVersion::Implicit1_0,
                            reader.decoder(),
                        )
                        .map_err(|_| ContractError::InvalidDocument)?;
                    resource = Some(value.into_owned());
                }
                current = Some((
                    resource.ok_or(ContractError::InvalidDocument)?,
                    String::new(),
                ));
            }
            Event::Text(text) if current.is_some() => {
                let text = text.decode().map_err(|_| ContractError::InvalidDocument)?;
                if let Some((_, roles)) = current.as_mut() {
                    roles.push_str(&text);
                }
            }
            Event::GeneralRef(reference) if current.is_some() => {
                let reference = reference
                    .decode()
                    .map_err(|_| ContractError::InvalidDocument)?;
                let value = match reference.as_ref() {
                    "amp" => "&",
                    "lt" => "<",
                    "gt" => ">",
                    "apos" => "'",
                    "quot" => "\"",
                    _ => return Err(ContractError::InvalidDocument),
                };
                if let Some((_, roles)) = current.as_mut() {
                    roles.push_str(value);
                }
            }
            Event::End(element) if current.is_some() && element.name().as_ref() == b"rule" => {
                let Some((rule, role_list)) = current.take() else {
                    return Err(ContractError::InvalidDocument);
                };
                if rules.insert(rule, role_list).is_some()
                    || rules.len() > MAX_LAYER_RULE_DOCUMENT_ENTRIES
                {
                    return Err(ContractError::InvalidDocument);
                }
            }
            Event::End(element)
                if in_root && current.is_none() && element.name().as_ref() == b"rules" =>
            {
                in_root = false;
                root_closed = true;
            }
            Event::Eof if root_closed => return Ok(rules),
            _ => return Err(ContractError::InvalidDocument),
        }
    }
}

/// Encodes layer data-access rules in `GeoServer` XML shape.
///
/// # Errors
/// Returns [`ContractError::OutputLimit`] when the response exceeds the limit.
pub fn layer_rules_xml(
    rules: &BTreeMap<String, String>,
    max_bytes: usize,
) -> Result<Vec<u8>, ContractError> {
    let mut document = String::from("<rules>");
    for (rule, roles) in rules {
        let _ = write!(
            document,
            "<rule resource=\"{}\">{}</rule>",
            xml_escape(rule),
            xml_escape(roles)
        );
    }
    document.push_str("</rules>");
    bounded_xml_document(document, max_bytes)
}

#[cfg(test)]
mod tests {
    #[test]
    fn addresses_hold_ascii_only() {
        assert_eq!(
            super::web_address("http://h/rest/layers/도로:a.json?x=%20".to_owned()),
            "http://h/rest/layers/%EB%8F%84%EB%A1%9C:a.json?x=%20"
        );
    }

    #[test]
    fn file_primary_key_visibility_is_explicit_boolean_in_json_and_xml() {
        for value in [true, false] {
            let input = format!(
                r#"{{"dataStore":{{"name":"file","type":"GeoPackage","connectionParameters":{{"exposePrimaryKeys":{value}}}}}}}"#
            );
            let parsed = super::parse_data_store_json(input.as_bytes(), 4096).unwrap();
            assert_eq!(
                parsed.connection_parameters.expose_primary_keys,
                Some(value)
            );
            let xml = format!(
                "<dataStore><name>file</name><type>GeoPackage</type><connectionParameters><exposePrimaryKeys>{value}</exposePrimaryKeys></connectionParameters></dataStore>"
            );
            assert_eq!(
                super::parse_data_store_xml(xml.as_bytes(), 4096)
                    .unwrap()
                    .connection_parameters
                    .expose_primary_keys,
                Some(value)
            );
        }
        assert!(super::parse_data_store_json(br#"{"dataStore":{"name":"file","connectionParameters":{"exposePrimaryKeys":"false"}}}"#, 4096).is_err());
        assert!(super::parse_data_store_xml(b"<dataStore><name>file</name><connectionParameters><exposePrimaryKeys>invalid</exposePrimaryKeys></connectionParameters></dataStore>", 4096).is_err());
    }

    #[test]
    fn feature_type_xml_reads_sql_views_from_metadata() {
        let body = br#"<featureType><name>big</name><srs>EPSG:4326</srs><metadata><entry key="cachingEnabled">false</entry><entry key="JDBC_VIRTUAL_TABLE"><virtualTable><name>big_view</name><sql>select * from c where p &gt; %low%</sql><escapeSql>true</escapeSql><geometry><name>geom</name><type>Point</type><srid>4326</srid></geometry><parameter><name>low</name><defaultValue>10</defaultValue></parameter></virtualTable></entry></metadata></featureType>"#;
        let parsed = super::parse_feature_type_xml(body, 1 << 20).unwrap();
        assert_eq!(parsed.name, "big");
        let table = parsed.virtual_table.unwrap();
        assert_eq!(table.sql, "select * from c where p > %low%");
        assert!(table.escape_sql);
        assert_eq!(table.geometry.unwrap().srid, Some(4326));
        assert_eq!(table.parameters[0].default_value.as_deref(), Some("10"));
        // Without metadata the document reads as before; a view without SQL is refused.
        let plain =
            super::parse_feature_type_xml(b"<featureType><name>roads</name></featureType>", 4096)
                .unwrap();
        assert_eq!(plain.virtual_table, None);
        assert!(super::parse_feature_type_xml(br#"<featureType><name>x</name><metadata><entry key="JDBC_VIRTUAL_TABLE"><virtualTable><name>v</name></virtualTable></entry></metadata></featureType>"#, 4096).is_err());
        let view = super::parse_virtual_table_json(
            br#"{"virtualTable":{"name":"v","sql":"select 1"}}"#,
            4096,
        )
        .unwrap();
        assert_eq!(view.sql, "select 1");
    }

    #[test]
    fn feature_type_json_reads_time_and_elevation() {
        let body = br#"{"featureType":{"name":"quakes","metadata":{"entry":[{"@key":"time","dimensionInfo":{"enabled":true,"attribute":"obs","endAttribute":"until"}},{"@key":"elevation","dimensionInfo":{"enabled":false,"attribute":"depth"}}]}}}"#;
        let parsed = super::parse_feature_type_json(body, 4096).unwrap();
        assert_eq!(
            parsed.vector_dimensions,
            Some(vec![super::VectorDimensionDocument {
                name: "time".into(),
                attribute: "obs".into(),
                end_attribute: Some("until".into()),
            }]),
            "a disabled dimension is left out"
        );
        let metadata =
            super::FeatureTypeMetadata::new(None, &parsed.vector_dimensions.unwrap()).unwrap();
        assert_eq!(
            super::metadata_xml(&metadata),
            "<metadata><entry key=\"time\"><dimensionInfo><enabled>true</enabled><attribute>obs</attribute><endAttribute>until</endAttribute><presentation>LIST</presentation></dimensionInfo></entry></metadata>"
        );
        let missing = br#"{"featureType":{"name":"quakes","metadata":{"entry":{"@key":"time"}}}}"#;
        assert!(super::parse_feature_type_json(missing, 4096).is_err());
    }

    #[test]
    fn feature_type_json_reads_sql_views() {
        let body = br#"{"featureType":{"name":"big_cities","srs":"EPSG:4326","metadata":{"entry":{"@key":"JDBC_VIRTUAL_TABLE","virtualTable":{"name":"big_cities_view","sql":"select 1","escapeSql":false,"keyColumn":"id","geometry":{"name":"geom","type":"Point","srid":"4326"},"parameter":{"name":"low","defaultValue":"1000"}}}}}}"#;
        let raw: serde_json::Value = serde_json::from_slice(body).unwrap();
        let metadata = &raw["featureType"]["metadata"];
        let table = super::virtual_table_from_json(metadata).unwrap().unwrap();
        assert_eq!(super::vector_dimensions_from_json(metadata).unwrap(), None);
        assert_eq!(table.name, "big_cities_view");
        assert_eq!(table.geometry.unwrap().srid, Some(4326));
        let parsed = super::parse_feature_type_json(body, 1 << 20).unwrap();
        assert_eq!(
            parsed.virtual_table.unwrap().parameters[0]
                .default_value
                .as_deref(),
            Some("1000")
        );
    }

    #[test]
    fn layer_rules_round_trip_json_and_xml() {
        use super::{BTreeMap, layer_rules_xml, parse_layer_rules_json, parse_layer_rules_xml};
        let json = br#"{"topp.*.r":"ROLE_A,ROLE_B","*.*.r":"*"}"#;
        let rules = parse_layer_rules_json(json, 1024).unwrap();
        assert_eq!(rules["topp.*.r"], "ROLE_A,ROLE_B");
        let xml = String::from_utf8(layer_rules_xml(&rules, 1024).unwrap()).unwrap();
        assert_eq!(
            xml,
            "<rules><rule resource=\"*.*.r\">*</rule><rule resource=\"topp.*.r\">ROLE_A,ROLE_B</rule></rules>"
        );
        assert_eq!(parse_layer_rules_xml(xml.as_bytes(), 1024).unwrap(), rules);
        assert_eq!(
            parse_layer_rules_xml(b"<?xml version=\"1.0\"?><rules/>", 1024).unwrap(),
            BTreeMap::new()
        );
        for bad in [
            b"[1]".as_slice(),
            br#"{"a.b.r":1}"#.as_slice(),
            b"<rules><rule>x</rule></rules>".as_slice(),
            b"<rules><rule resource=\"a\" other=\"b\">x</rule></rules>".as_slice(),
            b"<rules><rule resource=\"a\">x</rule><rule resource=\"a\">y</rule></rules>".as_slice(),
            b"<!DOCTYPE rules><rules/>".as_slice(),
            b"<rules><other/></rules>".as_slice(),
        ] {
            assert!(
                parse_layer_rules_json(bad, 1024).is_err()
                    && parse_layer_rules_xml(bad, 1024).is_err(),
                "{}",
                String::from_utf8_lossy(bad)
            );
        }
    }

    use super::{
        BasicServiceSettingsView, ContractError, CoverageStoreView, CoverageView, FeatureTypeView,
        RegexUrlCheckView, WfsSettingsView, WfsStoreView, WmsLayerView, WmsSettingsView,
        WmsStoreView, WorkspaceInput, WorkspaceName, basic_service_settings_xml, coverage_list,
        coverage_list_xml, coverage_store_list, coverage_store_list_xml, coverage_store_xml,
        coverage_xml, data_store_list, data_store_list_xml, data_store_xml, feature_type_list,
        feature_type_list_xml, feature_type_xml, layer_group_list, layer_group_list_xml,
        layer_group_xml, layer_list, layer_list_xml, layer_xml, namespace_list, namespace_list_xml,
        namespace_xml, parse_coverage_json, parse_coverage_store_json, parse_coverage_store_xml,
        parse_coverage_xml, parse_data_store_json, parse_data_store_xml, parse_feature_type_json,
        parse_feature_type_xml, parse_layer_group_json, parse_layer_group_xml, parse_layer_json,
        parse_layer_xml, parse_namespace_json, parse_namespace_xml, parse_url_check_json,
        parse_url_check_xml, parse_wcs_settings_json, parse_wcs_settings_xml,
        parse_wfs_settings_json, parse_wfs_settings_xml, parse_wfs_store_json, parse_wfs_store_xml,
        parse_wms_layer_json, parse_wms_layer_xml, parse_wms_settings_json, parse_wms_settings_xml,
        parse_wms_store_json, parse_wms_store_xml, parse_wmts_settings_json,
        parse_wmts_settings_xml, parse_workspace_json, parse_workspace_xml, style_list,
        style_list_xml, style_xml, url_check_list, url_check_list_xml, url_check_xml,
        wfs_settings_xml, wfs_store_xml, wms_available_layer_list, wms_available_layer_list_xml,
        wms_layer_list, wms_layer_list_xml, wms_layer_xml, wms_settings_xml, wms_store_xml,
        workspace_list, workspace_list_xml, workspace_xml,
    };

    #[test]
    fn parses_geoserver_workspace_envelope_and_rejects_unknown_shape() {
        assert_eq!(
            parse_workspace_json(br#"{"workspace":{"name":"roads"}}"#, 128),
            Ok("roads".to_owned())
        );
        assert_eq!(
            parse_workspace_json(br#"{"name":"roads"}"#, 128),
            Err(ContractError::InvalidDocument)
        );
    }

    #[test]
    fn parses_and_serializes_bounded_safe_workspace_xml() {
        assert_eq!(
            parse_workspace_xml(b"<workspace><name>roads</name></workspace>", 128),
            Ok("roads".to_owned())
        );
        assert_eq!(
            parse_workspace_xml(
                b"<?xml version=\"1.0\"?><workspace><name>a&amp;b</name></workspace>",
                128
            ),
            Ok("a&b".to_owned())
        );
        for invalid in [
            b"<!DOCTYPE workspace><workspace><name>x</name></workspace>".as_slice(),
            b"<workspace><name>x</name><name>y</name></workspace>".as_slice(),
            b"<workspace><unknown>x</unknown></workspace>".as_slice(),
            b"<workspace><name><nested/></name></workspace>".as_slice(),
            b"<workspace id=\"x\"><name>x</name></workspace>".as_slice(),
        ] {
            assert_eq!(
                parse_workspace_xml(invalid, 256),
                Err(ContractError::InvalidDocument)
            );
        }
        assert_eq!(
            String::from_utf8(workspace_xml("a<&", 128).unwrap()).unwrap(),
            "<workspace><name>a&lt;&amp;</name><dataStores/></workspace>"
        );
        assert_eq!(
            String::from_utf8(workspace_list_xml(["a".to_owned(), "b".to_owned()], 128).unwrap())
                .unwrap(),
            "<workspaces><workspace>a</workspace><workspace>b</workspace></workspaces>"
        );
    }

    #[test]
    fn parses_and_serializes_bounded_url_checks() {
        let input = parse_url_check_json(
            br#"{"regexUrlCheck":{"name":"web","enabled":"true","regex":"https://example\\.com/.*"}}"#,
            256,
        )
        .unwrap();
        assert_eq!(input.name.as_deref(), Some("web"));
        assert!(input.enabled);
        assert_eq!(
            parse_url_check_json(br#"{"regexUrlCheck":{"enabled":"yes"}}"#, 128),
            Err(ContractError::InvalidDocument)
        );
        let empty_update = parse_url_check_xml(b"<regexUrlCheck></regexUrlCheck>", 128).unwrap();
        assert_eq!(empty_update.name, None);
        assert!(!empty_update.enabled);
        assert_eq!(
            parse_url_check_xml(
                b"<regexUrlCheck><enabled>true</enabled><enabled>false</enabled></regexUrlCheck>",
                256
            ),
            Err(ContractError::InvalidDocument)
        );

        let view = RegexUrlCheckView {
            name: "a<&".to_owned(),
            description: Some("safe <description>".to_owned()),
            enabled: true,
            regex: "https://example\\.com/.*&x".to_owned(),
        };
        let xml = String::from_utf8(url_check_xml(&view, 512).unwrap()).unwrap();
        assert!(xml.contains("<name>a&lt;&amp;</name>"));
        assert!(xml.contains("safe &lt;description&gt;"));
        assert!(xml.contains(".*&amp;x"));
        assert_eq!(
            url_check_list(["web".to_owned()], "").url_checks.url_check[0].href,
            "/rest/urlchecks/web.json"
        );
        let list_xml =
            String::from_utf8(url_check_list_xml(["web".to_owned()], "", 512).unwrap()).unwrap();
        assert!(list_xml.contains("href=\"/rest/urlchecks/web.xml\""));
    }

    #[test]
    fn parses_and_serializes_bounded_safe_namespace_xml() {
        let document = parse_namespace_xml(
            b"<namespace><prefix>roads</prefix><uri>urn:roads</uri></namespace>",
            128,
        )
        .unwrap();
        assert_eq!(document.prefix, "roads");
        assert_eq!(document.uri, "urn:roads");
        assert_eq!(
            parse_namespace_xml(
                b"<namespace><prefix>roads</prefix><uri>urn:a</uri><uri>urn:b</uri></namespace>",
                256
            ),
            Err(ContractError::InvalidDocument)
        );
        assert_eq!(
            String::from_utf8(namespace_xml(&document, 128).unwrap()).unwrap(),
            "<namespace><prefix>roads</prefix><uri>urn:roads</uri></namespace>"
        );
        assert!(namespace_list_xml(["roads".to_owned()], 8).is_err());
    }

    #[test]
    fn list_preserves_input_order_and_builds_links() {
        let value = workspace_list(["a".to_owned(), "b".to_owned()], "http://example.test");
        assert_eq!(value.workspaces.workspace[1].name, "b");
        assert_eq!(
            value.workspaces.workspace[0].href,
            "http://example.test/rest/workspaces/a.json"
        );
    }

    #[test]
    fn writable_file_settings_preserve_boolean_contract_and_reject_duplicates() {
        let json = super::parse_data_store_json(
            br#"{"dataStore":{"name":"file","connectionParameters":{"writable":true}}}"#,
            2048,
        )
        .unwrap();
        let xml = super::parse_data_store_xml(b"<dataStore><name>file</name><connectionParameters><writable>true</writable></connectionParameters></dataStore>", 2048).unwrap();
        assert_eq!(json, xml);
        assert_eq!(xml.connection_parameters.writable, Some(true));
        assert!(
            super::parse_data_store_json(
                br#"{"dataStore":{"name":"file","connectionParameters":{"writable":"true"}}}"#,
                2048
            )
            .is_err()
        );
        assert!(super::parse_data_store_xml(b"<dataStore><name>file</name><connectionParameters><writable>true</writable><writable>false</writable></connectionParameters></dataStore>", 2048).is_err());
    }

    #[test]
    fn file_decoding_settings_parse_both_representations_and_allow_explicit_reset() {
        let json=super::parse_data_store_json(br#"{"dataStore":{"name":"shape","connectionParameters":{"charset":{"string":"UTF-8"},"timezone":{"string":"UTC"}}}}"#,2048).unwrap();
        let xml=super::parse_data_store_xml(b"<dataStore><name>shape</name><connectionParameters><charset>UTF-8</charset><timezone><string>UTC</string></timezone></connectionParameters></dataStore>",2048).unwrap();
        assert_eq!(json, xml);
        let reset=super::parse_data_store_xml(b"<dataStore><name>shape</name><connectionParameters><charset><string></string></charset></connectionParameters></dataStore>",2048).unwrap();
        assert_eq!(
            reset.connection_parameters.charset.unwrap().string,
            String::new()
        );
        assert!(reset.connection_parameters.timezone.is_none());
        assert!(super::parse_data_store_xml(b"<dataStore><name>shape</name><connectionParameters><charset>UTF-8</charset><charset>ISO-8859-1</charset></connectionParameters></dataStore>",2048).is_err());
    }

    #[test]
    fn parses_and_lists_namespace_documents() {
        let document = parse_namespace_json(
            br#"{"namespace":{"prefix":"roads","uri":"urn:roads"}}"#,
            256,
        )
        .unwrap();
        assert_eq!(document.prefix, "roads");
        assert_eq!(document.uri, "urn:roads");
        let list = namespace_list(["roads".to_owned()], "http://example.test");
        assert_eq!(list.namespaces.namespace[0].name, "roads");
        assert_eq!(
            list.namespaces.namespace[0].href,
            "http://example.test/rest/namespaces/roads.json"
        );
    }

    #[test]
    fn parses_typed_datastore_without_literal_connection_values() {
        let document = parse_data_store_json(
            br#"{"dataStore":{"name":"roads","workspace":"demo","type":"PostGIS","connectionParameters":{"secretReference":{"string":"POSTGIS_URL"},"schema":{"string":"public"}}}}"#,
            512,
        )
        .unwrap();
        assert_eq!(document.name, "roads");
        assert_eq!(document.workspace.unwrap().name(), "demo");
        assert_eq!(
            document
                .connection_parameters
                .secret_reference
                .unwrap()
                .string,
            "POSTGIS_URL"
        );
        let list = data_store_list("demo", ["roads".to_owned()], "");
        assert_eq!(list.data_stores.data_store[0].name, "roads");
        assert_eq!(
            list.data_stores.data_store[0].href,
            "/rest/workspaces/demo/datastores/roads.json"
        );
    }

    #[test]
    fn parses_secure_datastore_xml_and_redacts_output() {
        let document = parse_data_store_xml(
            b"<dataStore><name>roads</name><workspace><name>demo</name></workspace><type>PostGIS</type><connectionParameters><secretReference><string>POSTGIS_URL</string></secretReference><schema><string>public</string></schema></connectionParameters></dataStore>",
            1024,
        )
        .unwrap();
        assert_eq!(document.name, "roads");
        assert_eq!(document.workspace.unwrap().name(), "demo");
        assert_eq!(document.store_type.as_deref(), Some("PostGIS"));
        assert_eq!(
            document
                .connection_parameters
                .secret_reference
                .unwrap()
                .string,
            "POSTGIS_URL"
        );
        for unsafe_document in [
            b"<dataStore><name>x</name><connectionParameters><password><string>secret</string></password></connectionParameters></dataStore>".as_slice(),
            b"<dataStore><name>x</name><connectionParameters><host><string>db</string></host></connectionParameters></dataStore>".as_slice(),
            b"<!DOCTYPE dataStore><dataStore><name>x</name></dataStore>".as_slice(),
            b"<dataStore><name>x</name><name>y</name></dataStore>".as_slice(),
        ] {
            assert_eq!(
                parse_data_store_xml(unsafe_document, 1024),
                Err(ContractError::InvalidDocument)
            );
        }
        let view = super::DataStoreView {
            name: "roads".to_owned(),
            workspace: super::WorkspaceName {
                name: "demo".to_owned(),
            },
            store_type: "PostGIS".to_owned(),
            enabled: true,
            connection_parameters: super::RedactedConnectionParameters {
                redacted: true,
                expose_primary_keys: None,
                ..Default::default()
            },
        };
        let xml = String::from_utf8(data_store_xml(&view, 1024).unwrap()).unwrap();
        assert!(xml.contains("<redacted>true</redacted>"));
        assert!(!xml.contains("POSTGIS_URL"));
        assert_eq!(
            String::from_utf8(data_store_list_xml(["roads".to_owned()], 128).unwrap()).unwrap(),
            "<dataStores><dataStore>roads</dataStore></dataStores>"
        );
    }

    #[test]
    fn parses_and_lists_feature_type_documents() {
        let document = parse_feature_type_json(
            br#"{"featureType":{"name":"roads","nativeName":"roads_native","srs":"EPSG:4326","store":{"name":"postgis"},"namespace":"demo"}}"#,
            512,
        )
        .unwrap();
        assert_eq!(document.name, "roads");
        assert_eq!(document.store.unwrap().name(), "postgis");
        let list = feature_type_list("demo", "postgis", ["roads".to_owned()], "");
        assert_eq!(list.feature_types.feature_type[0].name, "roads");
        assert_eq!(
            list.feature_types.feature_type[0].href,
            "/rest/workspaces/demo/datastores/postgis/featuretypes/roads.json"
        );
        let xml = parse_feature_type_xml(
            b"<featureType><name>roads</name><nativeName>roads_native</nativeName><srs>EPSG:4326</srs><store><name>postgis</name></store><namespace>demo</namespace></featureType>",
            512,
        )
        .unwrap();
        assert_eq!(xml.name, "roads");
        assert_eq!(xml.namespace.unwrap().name(), "demo");
        for unsafe_document in [
            b"<featureType><name>x</name><password>literal</password></featureType>".as_slice(),
            b"<!DOCTYPE featureType><featureType><name>x</name></featureType>".as_slice(),
            b"<featureType><name>x</name><name>y</name></featureType>".as_slice(),
        ] {
            assert_eq!(
                parse_feature_type_xml(unsafe_document, 512),
                Err(ContractError::InvalidDocument)
            );
        }
        let view = FeatureTypeView {
            name: "roads".to_owned(),
            native_name: "roads_native".to_owned(),
            srs: "EPSG:4326".to_owned(),
            enabled: true,
            store: WorkspaceName {
                name: "postgis".to_owned(),
            },
            namespace: WorkspaceName {
                name: "demo".to_owned(),
            },
            metadata: None,
            description: super::ResourceDescription::default(),
        };
        let output = String::from_utf8(feature_type_xml(&view, 512).unwrap()).unwrap();
        assert!(output.contains("<nativeName>roads_native</nativeName>"));
        assert!(output.contains("<namespace><name>demo</name></namespace>"));
        assert_eq!(
            String::from_utf8(feature_type_list_xml(["roads".to_owned()], 128).unwrap()).unwrap(),
            "<featureTypes><featureType>roads</featureType></featureTypes>"
        );
    }

    #[test]
    fn parses_and_lists_layer_documents() {
        let document = parse_layer_json(
            br#"{"layer":{"name":"roads","defaultStyle":{"name":"basic"},"queryable":false}}"#,
            256,
        )
        .unwrap();
        assert_eq!(document.name.as_deref(), Some("roads"));
        assert_eq!(document.default_style.unwrap().name(), "basic");
        assert_eq!(document.queryable, Some(false));
        let list = layer_list("demo", ["roads".to_owned()], "");
        assert_eq!(
            list.layers.layer[0].href,
            "/rest/workspaces/demo/layers/roads.json"
        );
        let xml = parse_layer_xml(
            b"<layer><name>roads</name><defaultStyle><name>basic</name></defaultStyle><queryable>false</queryable></layer>",
            512,
        )
        .unwrap();
        assert_eq!(xml.name.as_deref(), Some("roads"));
        assert_eq!(xml.default_style.unwrap().name(), "basic");
        assert_eq!(xml.queryable, Some(false));
        for unsafe_document in [
            b"<layer><name>x</name><resource>other</resource></layer>".as_slice(),
            b"<!DOCTYPE layer><layer><name>x</name></layer>".as_slice(),
            b"<layer><name>x</name><queryable>yes</queryable></layer>".as_slice(),
        ] {
            assert_eq!(
                parse_layer_xml(unsafe_document, 512),
                Err(ContractError::InvalidDocument)
            );
        }
        let view = super::LayerView {
            name: "roads".to_owned(),
            resource: WorkspaceName {
                name: "demo:roads".to_owned(),
            },
            default_style: Some(WorkspaceName {
                name: "basic".to_owned(),
            }),
            queryable: false,
        };
        let output = String::from_utf8(layer_xml(&view, 512).unwrap()).unwrap();
        assert!(output.contains("<resource><name>demo:roads</name></resource>"));
        assert!(output.contains("<defaultStyle><name>basic</name></defaultStyle>"));
        assert_eq!(
            String::from_utf8(layer_list_xml(["roads".to_owned()], 128).unwrap()).unwrap(),
            "<layers><layer>roads</layer></layers>"
        );
    }

    #[test]
    fn parses_and_lists_coverage_store_documents() {
        let document = parse_coverage_store_json(
            br#"{"coverageStore":{"name":"elevation","type":"GeoTIFF","url":"file:data/elevation.tif","workspace":"demo"}}"#,
            256,
        )
        .unwrap();
        assert_eq!(document.name, "elevation");
        assert_eq!(document.workspace.unwrap().name(), "demo");
        let list = coverage_store_list("demo", ["elevation".to_owned()], "");
        assert_eq!(
            list.coverage_stores.coverage_store[0].href,
            "/rest/workspaces/demo/coveragestores/elevation.json"
        );
        let xml = parse_coverage_store_xml(
            b"<coverageStore><name>elevation</name><workspace><name>demo</name></workspace><type>GeoTIFF</type><url>file:data/elevation.tif</url></coverageStore>",
            512,
        )
        .unwrap();
        assert_eq!(xml.name, "elevation");
        assert_eq!(xml.workspace.unwrap().name(), "demo");
        for unsafe_document in [
            b"<coverageStore><name>x</name><password>literal</password></coverageStore>".as_slice(),
            b"<!DOCTYPE coverageStore><coverageStore><name>x</name></coverageStore>".as_slice(),
        ] {
            assert_eq!(
                parse_coverage_store_xml(unsafe_document, 512),
                Err(ContractError::InvalidDocument)
            );
        }
        let view = CoverageStoreView {
            credential_reference: None,
            cog_settings: None,
            name: "elevation".to_owned(),
            workspace: WorkspaceName {
                name: "demo".to_owned(),
            },
            store_type: "GeoTIFF".to_owned(),
            enabled: true,
            url: "sensitive".to_owned(),
            coverages: "/coverages.xml".to_owned(),
        };
        let output = String::from_utf8(coverage_store_xml(&view, 512).unwrap()).unwrap();
        assert!(output.contains("<url>[redacted]</url>"));
        assert!(!output.contains("sensitive"));
        assert_eq!(
            String::from_utf8(coverage_store_list_xml(["elevation".to_owned()], 128).unwrap())
                .unwrap(),
            "<coverageStores><coverageStore>elevation</coverageStore></coverageStores>"
        );
    }

    #[test]
    fn parses_and_lists_coverage_documents() {
        let document = parse_coverage_json(
            br#"{"coverage":{"name":"elevation","nativeName":"source","srs":"EPSG:4326","store":{"name":"raster"}}}"#,
            256,
        )
        .unwrap();
        assert_eq!(document.name, "elevation");
        assert_eq!(document.store.unwrap().name(), "raster");
        let list = coverage_list("demo", "raster", ["elevation".to_owned()], "");
        assert_eq!(
            list.coverages.coverage[0].href,
            "/rest/workspaces/demo/coveragestores/raster/coverages/elevation.json"
        );
        let xml = parse_coverage_xml(
            b"<coverage><name>elevation</name><nativeName>source</nativeName><srs>EPSG:4326</srs><store><name>raster</name></store></coverage>",
            512,
        )
        .unwrap();
        assert_eq!(xml.name, "elevation");
        assert_eq!(xml.store.unwrap().name(), "raster");
        for unsafe_document in [
            b"<coverage><name>x</name><password>literal</password></coverage>".as_slice(),
            b"<!DOCTYPE coverage><coverage><name>x</name></coverage>".as_slice(),
            b"<coverage><name>x</name><name>y</name></coverage>".as_slice(),
        ] {
            assert_eq!(
                parse_coverage_xml(unsafe_document, 512),
                Err(ContractError::InvalidDocument)
            );
        }
        let view = CoverageView {
            name: "elevation".to_owned(),
            native_name: "source".to_owned(),
            srs: "EPSG:4326".to_owned(),
            enabled: true,
            store: WorkspaceName {
                name: "raster".to_owned(),
            },
            description: super::ResourceDescription::default(),
        };
        let output = String::from_utf8(coverage_xml(&view, 512).unwrap()).unwrap();
        assert!(output.contains("<nativeName>source</nativeName>"));
        assert!(output.contains("<store><name>raster</name></store>"));
        assert_eq!(
            String::from_utf8(coverage_list_xml(["elevation".to_owned()], 128).unwrap()).unwrap(),
            "<coverages><coverage>elevation</coverage></coverages>"
        );
    }

    #[test]
    fn lists_workspace_styles() {
        let list = style_list("demo", ["roads".to_owned()], "");
        assert_eq!(list.styles.style[0].name, "roads");
        assert_eq!(
            list.styles.style[0].href,
            "/rest/workspaces/demo/styles/roads.json"
        );
        let view = super::StyleView {
            name: "roads".to_owned(),
            filename: "roads.sld".to_owned(),
            workspace: Some(WorkspaceName {
                name: "demo".to_owned(),
            }),
        };
        let global = super::StyleView {
            name: "point".to_owned(),
            filename: "point.sld".to_owned(),
            workspace: None,
        };
        assert_eq!(
            String::from_utf8(style_xml(&global, 256).unwrap()).unwrap(),
            "<style><name>point</name><filename>point.sld</filename></style>"
        );
        assert_eq!(
            style_list("", ["point".to_owned()], "").styles.style[0].href,
            "/rest/styles/point.json"
        );
        assert_eq!(
            String::from_utf8(style_xml(&view, 256).unwrap()).unwrap(),
            "<style><name>roads</name><filename>roads.sld</filename><workspace><name>demo</name></workspace></style>"
        );
        assert_eq!(
            String::from_utf8(style_list_xml(["roads".to_owned()], 128).unwrap()).unwrap(),
            "<styles><style>roads</style></styles>"
        );
    }

    #[test]
    fn parses_and_lists_layer_groups() {
        let document = parse_layer_group_json(
            br#"{"layerGroup":{"name":"transport","workspace":"demo","publishables":{"published":["roads"]},"styles":{"style":[null]}}}"#,
            512,
        )
        .unwrap();
        assert_eq!(document.publishables.published[0].name(), "roads");
        assert_eq!(document.styles.style, vec![None]);
        let list = layer_group_list("demo", ["transport".to_owned()], "");
        assert_eq!(
            list.layer_groups.layer_group[0].href,
            "/rest/workspaces/demo/layergroups/transport.json"
        );
        let xml = parse_layer_group_xml(
            b"<layerGroup><name>transport</name><workspace>demo</workspace><publishables><published><name>roads</name></published><published>bridges</published></publishables><styles><style><name>line</name></style><style/></styles></layerGroup>",
            1024,
        )
        .unwrap();
        assert_eq!(xml.publishables.published[1].name(), "bridges");
        assert_eq!(xml.styles.style[0].as_ref().unwrap().name(), "line");
        assert_eq!(xml.styles.style[1], None);
        for unsafe_document in [
            b"<layerGroup><name>x</name><publishables><published>roads</published></publishables><mode>SINGLE</mode></layerGroup>".as_slice(),
            b"<!DOCTYPE layerGroup><layerGroup><name>x</name></layerGroup>".as_slice(),
            b"<layerGroup><name>x</name><publishables/></layerGroup>".as_slice(),
        ] {
            assert_eq!(
                parse_layer_group_xml(unsafe_document, 1024),
                Err(ContractError::InvalidDocument)
            );
        }
        let view = super::LayerGroupView {
            name: "transport".to_owned(),
            workspace: Some(WorkspaceName {
                name: "demo".to_owned(),
            }),
            title: Some("Transport & roads".to_owned()),
            publishables: super::PublishedItems {
                published: vec![WorkspaceName {
                    name: "demo:roads".to_owned(),
                }],
            },
            styles: super::GroupStyleItems { style: vec![None] },
        };
        let output = String::from_utf8(layer_group_xml(&view, 1024).unwrap()).unwrap();
        assert!(output.contains("<published><name>demo:roads</name></published>"));
        assert!(output.contains("<styles><style/></styles>"));
        assert!(output.contains("<title>Transport &amp; roads</title>"));
        assert_eq!(
            String::from_utf8(layer_group_list_xml(["transport".to_owned()], 128).unwrap())
                .unwrap(),
            "<layerGroups><layerGroup>transport</layerGroup></layerGroups>"
        );
    }

    #[test]
    fn parses_wms_settings_non_destructively() {
        let document = parse_wms_settings_json(
            br#"{"wms":{"id":"wms","name":"WMS","enabled":false,"title":"Maps"}}"#,
            256,
        )
        .unwrap();
        assert_eq!(document.enabled, Some(false));
        assert_eq!(document.title.as_deref(), Some("Maps"));
        assert_eq!(document.abstract_text, None);
        let xml = parse_wms_settings_xml(
            b"<wms><id>wms</id><enabled>false</enabled><title>Maps</title></wms>",
            256,
        )
        .unwrap();
        assert_eq!(xml.enabled, Some(false));
        assert_eq!(xml.title.as_deref(), Some("Maps"));
        let view = WmsSettingsView {
            disabled_versions: crate::VersionList::default(),
            id: "wms".to_owned(),
            enabled: true,
            name: "WMS".to_owned(),
            title: "Maps".to_owned(),
            abstract_text: "Map service".to_owned(),
        };
        assert!(
            String::from_utf8(wms_settings_xml(&view, 512).unwrap())
                .unwrap()
                .contains("<abstract>Map service</abstract>")
        );
    }

    #[test]
    fn parses_wfs_settings_limits() {
        let document = parse_wfs_settings_json(
            br#"{"wfs":{"serviceLevel":"BASIC","maxFeatures":250}}"#,
            256,
        )
        .unwrap();
        assert_eq!(document.service_level.as_deref(), Some("BASIC"));
        assert_eq!(document.max_features, Some(250));
        let xml = parse_wfs_settings_xml(
            b"<wfs><serviceLevel>BASIC</serviceLevel><maxFeatures>250</maxFeatures></wfs>",
            256,
        )
        .unwrap();
        assert_eq!(xml.service_level.as_deref(), Some("BASIC"));
        assert_eq!(xml.max_features, Some(250));
        let view = WfsSettingsView {
            disabled_versions: crate::VersionList::default(),
            id: "wfs".to_owned(),
            enabled: true,
            name: "WFS".to_owned(),
            title: "Features".to_owned(),
            abstract_text: "Feature service".to_owned(),
            service_level: Some("BASIC".to_owned()),
            max_features: 250,
            feature_bounding: true,
        };
        let output = String::from_utf8(wfs_settings_xml(&view, 512).unwrap()).unwrap();
        assert!(output.contains("<maxFeatures>250</maxFeatures>"));
        assert_eq!(
            crate::parse_wfs_settings_xml(output.as_bytes(), 1024)
                .unwrap()
                .feature_bounding,
            Some(true)
        );
    }

    #[test]
    fn parses_wmts_and_wcs_settings() {
        assert_eq!(
            parse_wmts_settings_json(br#"{"wmts":{"enabled":false}}"#, 128)
                .unwrap()
                .enabled,
            Some(false)
        );
        assert_eq!(
            parse_wcs_settings_json(br#"{"wcs":{"title":"Coverages"}}"#, 128)
                .unwrap()
                .title
                .as_deref(),
            Some("Coverages")
        );
        assert_eq!(
            parse_wmts_settings_xml(b"<wmts><enabled>false</enabled></wmts>", 128)
                .unwrap()
                .enabled,
            Some(false)
        );
        assert_eq!(
            parse_wcs_settings_xml(b"<wcs><title>Coverages</title></wcs>", 128)
                .unwrap()
                .title
                .as_deref(),
            Some("Coverages")
        );
        for unsafe_document in [
            b"<!DOCTYPE wcs><wcs><title>x</title></wcs>".as_slice(),
            b"<wmts><enabled>yes</enabled></wmts>".as_slice(),
        ] {
            let rejected = if unsafe_document.starts_with(b"<wmts") {
                parse_wmts_settings_xml(unsafe_document, 256)
            } else {
                parse_wcs_settings_xml(unsafe_document, 256)
            };
            assert_eq!(rejected, Err(ContractError::InvalidDocument));
        }
        let view = BasicServiceSettingsView {
            disabled_versions: crate::VersionList::default(),
            id: "wcs".to_owned(),
            enabled: true,
            name: "WCS".to_owned(),
            title: "Coverages".to_owned(),
            abstract_text: "Coverage service".to_owned(),
        };
        assert!(
            String::from_utf8(basic_service_settings_xml("wcs", &view, 512).unwrap())
                .unwrap()
                .contains("<title>Coverages</title>")
        );
    }

    #[test]
    fn wms_store_contract_is_bounded_credential_free_and_redacted() {
        let json = parse_wms_store_json(
            br#"{"wmsStore":{"name":"remote","workspace":{"name":"demo"},"type":"Web Map Server","capabilitiesURL":"https://example.invalid/wms","credentialReference":"EXTERNAL_WMS_AUTH","enabled":true}}"#,
            1024,
        )
        .unwrap();
        assert_eq!(json.name, "remote");
        assert_eq!(
            json.credential_reference.as_deref(),
            Some("EXTERNAL_WMS_AUTH")
        );
        assert_eq!(json.workspace.unwrap().name(), "demo");
        assert!(
            parse_wms_store_json(
                br#"{"wmsStore":{"name":"remote","capabilitiesURL":"https://example.invalid/wms","username":"literal"}}"#,
                1024,
            )
            .is_err()
        );
        let xml = parse_wms_store_xml(
            b"<wmsStore><name>remote</name><workspace><name>demo</name></workspace><capabilitiesURL>https://example.invalid/wms</capabilitiesURL><enabled>false</enabled></wmsStore>",
            1024,
        )
        .unwrap();
        assert_eq!(xml.enabled, Some(false));
        assert_eq!(
            parse_wms_store_xml(
                b"<!DOCTYPE wmsStore><wmsStore><name>remote</name></wmsStore>",
                1024,
            ),
            Err(ContractError::InvalidDocument)
        );
        let view = WmsStoreView {
            name: "remote".to_owned(),
            workspace: WorkspaceName {
                name: "demo".to_owned(),
            },
            store_type: "Web Map Server".to_owned(),
            enabled: true,
            capabilities_url: "must-not-appear".to_owned(),
        };
        let output = String::from_utf8(wms_store_xml(&view, 1024).unwrap()).unwrap();
        assert!(output.contains("<capabilitiesURL>[redacted]</capabilitiesURL>"));
        assert!(!output.contains("must-not-appear"));
    }

    #[test]
    fn wms_layer_read_contract_is_bounded_and_escaped() {
        let list = wms_layer_list(
            "demo",
            ["roads".to_owned()],
            "https://public.invalid/geoserver",
        );
        assert_eq!(list.wms_layers.wms_layer[0].name, "roads");
        assert_eq!(
            list.wms_layers.wms_layer[0].href,
            "https://public.invalid/geoserver/rest/workspaces/demo/wmslayers/roads.json"
        );

        let list_xml =
            String::from_utf8(wms_layer_list_xml(["roads & rails".to_owned()], 256).unwrap())
                .unwrap();
        assert!(list_xml.contains("<name>roads &amp; rails</name>"));
        assert_eq!(
            wms_layer_list_xml(["roads".repeat(128)], 32),
            Err(ContractError::OutputLimit)
        );

        let layer = WmsLayerView {
            name: "roads & rails".to_owned(),
            native_name: "remote<roads>".to_owned(),
            namespace: WorkspaceName {
                name: "demo".to_owned(),
            },
            store: "remote".to_owned(),
            enabled: true,
            srs: "EPSG:4326".to_owned(),
        };
        let layer_xml = String::from_utf8(wms_layer_xml(&layer, 512).unwrap()).unwrap();
        assert!(layer_xml.contains("<name>roads &amp; rails</name>"));
        assert!(layer_xml.contains("<nativeName>remote&lt;roads&gt;</nativeName>"));
        assert!(layer_xml.contains("<srs>EPSG:4326</srs>"));
        assert_eq!(wms_layer_xml(&layer, 32), Err(ContractError::OutputLimit));

        let available = wms_available_layer_list(["remote:trails".to_owned()]);
        assert_eq!(available.list.string, ["remote:trails"]);
        let available_xml = String::from_utf8(
            wms_available_layer_list_xml(["remote:<trails>".to_owned()], 256).unwrap(),
        )
        .unwrap();
        assert_eq!(
            available_xml,
            "<list><wmsLayerName>remote:&lt;trails&gt;</wmsLayerName></list>"
        );

        let input = parse_wms_layer_json(
            br#"{"wmsLayer":{"name":"roads","nativeName":"remote:roads","namespace":{"name":"demo"},"store":"remote","enabled":true,"srs":"CRS:84"}}"#,
            512,
        )
        .unwrap();
        assert_eq!(
            input.store.as_ref().map(WorkspaceInput::name),
            Some("remote")
        );
        assert_eq!(input.enabled, Some(true));
        assert!(
            parse_wms_layer_json(
                br#"{"wmsLayer":{"name":"roads","capabilitiesURL":"must-not-accept"}}"#,
                512,
            )
            .is_err()
        );
        let input = parse_wms_layer_xml(
            b"<wmsLayer><name>roads</name><nativeName>remote:roads</nativeName><namespace><name>demo</name></namespace><store>remote</store><enabled>true</enabled><srs>CRS:84</srs></wmsLayer>",
            512,
        )
        .unwrap();
        assert_eq!(
            input.namespace.as_ref().map(WorkspaceInput::name),
            Some("demo")
        );
        assert!(
            parse_wms_layer_xml(
                b"<!DOCTYPE wmsLayer><wmsLayer><name>roads</name></wmsLayer>",
                512,
            )
            .is_err()
        );
    }

    #[test]
    fn wfs_store_contract_is_bounded_credential_free_and_redacted() {
        let json = parse_wfs_store_json(
            br#"{"wfsStore":{"name":"remote","workspace":"demo","type":"Web Feature Server","capabilitiesURL":"https://example.invalid/wfs","credentialReference":"EXTERNAL_WFS_AUTH"}}"#,
            1024,
        )
        .unwrap();
        assert_eq!(json.workspace.unwrap().name(), "demo");
        assert_eq!(
            json.credential_reference.as_deref(),
            Some("EXTERNAL_WFS_AUTH")
        );
        assert!(
            parse_wfs_store_json(
                br#"{"wfsStore":{"name":"remote","password":"literal"}}"#,
                1024
            )
            .is_err()
        );
        assert!(
            parse_wfs_store_xml(
                b"<!DOCTYPE wfsStore><wfsStore><name>remote</name></wfsStore>",
                1024
            )
            .is_err()
        );
        let view = WfsStoreView {
            name: "remote".to_owned(),
            workspace: WorkspaceName {
                name: "demo".to_owned(),
            },
            store_type: "Web Feature Server".to_owned(),
            enabled: true,
            capabilities_url: "must-not-appear".to_owned(),
        };
        let output = String::from_utf8(wfs_store_xml(&view, 1024).unwrap()).unwrap();
        assert!(output.contains("<capabilitiesURL>[redacted]</capabilitiesURL>"));
        assert!(!output.contains("must-not-appear"));
    }
}

fn optional_service_abstract(root: &BoundedXmlNode) -> Result<Option<String>, ContractError> {
    let current = optional_leaf(root, "abstract")?;
    let legacy = optional_leaf(root, "abstrct")?;
    if current.is_some() && legacy.is_some() {
        return Err(ContractError::InvalidDocument);
    }
    Ok(current.or(legacy))
}
#[cfg(test)]
mod service_settings_tests;
