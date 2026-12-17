#![doc = "OGC Filter and CQL syntax, typed expressions, validation, and query planning."]
#![forbid(unsafe_code)]

use std::collections::BTreeMap;

use chrono::{DateTime, NaiveDate, NaiveDateTime};
use quick_xml::events::Event;
use quick_xml::name::{QName, ResolveResult};
use quick_xml::reader::NsReader;
use serde::{Deserialize, Serialize};
use tastegeo_crs::CrsId;
use tastegeo_datastore_api::{
    Arithmetic, Comparison, DataType, DistanceUnit, Feature, FeatureType, Literal, Predicate,
    Query, SortBy, SpatialRelation, StoreError, StringFunction,
};
use tastegeo_geometry::{Envelope, Geometry, GeometryLimits};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FilterLimits {
    pub max_input_bytes: usize,
    pub max_tokens: usize,
    pub max_nodes: usize,
    pub max_depth: usize,
    pub max_literal_bytes: usize,
    pub max_in_values: usize,
}

impl Default for FilterLimits {
    fn default() -> Self {
        Self {
            max_input_bytes: 64 * 1024,
            max_tokens: 4096,
            max_nodes: 1024,
            max_depth: 32,
            max_literal_bytes: 8192,
            max_in_values: 256,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ComparisonOperator {
    Equal,
    NotEqual,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArithmeticOperator {
    Add,
    Subtract,
    Multiply,
    Divide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StringFunctionOperator {
    LowerCase,
    UpperCase,
    Length,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpatialOperator {
    Intersects,
    Disjoint,
    Within,
    Contains,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DistanceOperator {
    Within,
    Beyond,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TemporalOperator {
    Before,
    After,
    Equals,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum LiteralValue {
    Boolean(bool),
    Int64(i64),
    Float64(f64),
    Decimal(tastegeo_datastore_api::Decimal),
    String(String),
    /// A validated GML temporal position whose target scalar type is resolved during lowering.
    Temporal(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Expression {
    ResourceId(String),
    Compare {
        property: String,
        operator: ComparisonOperator,
        literal: LiteralValue,
    },
    PropertyCompare {
        left: String,
        operator: ComparisonOperator,
        right: String,
    },
    ArithmeticCompare {
        property: String,
        arithmetic: ArithmeticOperator,
        operand: LiteralValue,
        comparison: ComparisonOperator,
        target: LiteralValue,
    },
    FunctionCompare {
        property: String,
        function: StringFunctionOperator,
        comparison: ComparisonOperator,
        literal: LiteralValue,
    },
    Between {
        property: String,
        lower: LiteralValue,
        upper: LiteralValue,
    },
    Like {
        property: String,
        pattern: String,
        case_sensitive: bool,
    },
    IsNull {
        property: String,
    },
    In {
        property: String,
        values: Vec<LiteralValue>,
    },
    Bbox {
        property: String,
        envelope: Envelope,
        crs: Option<CrsId>,
    },
    Spatial {
        property: String,
        operator: SpatialOperator,
        geometry: Geometry,
        crs: Option<CrsId>,
    },
    SpatialJoin {
        left: String,
        operator: SpatialOperator,
        right: String,
    },
    TemporalJoin {
        left: String,
        operator: TemporalOperator,
        right: String,
    },
    Distance {
        property: String,
        operator: DistanceOperator,
        geometry: Geometry,
        crs: Option<CrsId>,
        distance: f64,
        unit: DistanceUnit,
    },
    And(Vec<Self>),
    Or(Vec<Self>),
    Not(Box<Self>),
    Include,
    Exclude,
}

/// Parses bounded CQL/ECQL boolean, comparison, null, pattern, set, and BBOX expressions.
///
/// # Errors
///
/// Returns a stable syntax, unsupported-operation, or resource-limit error.
pub fn parse_cql(input: &str, limits: FilterLimits) -> Result<Expression, FilterError> {
    if input.len() > limits.max_input_bytes {
        return Err(FilterError::LimitExceeded);
    }
    // Spatial predicates (alone or inside a larger expression) are read on their own and stand in
    // the token stream as placeholder words.
    let (input, spatial) = extract_spatial_predicates(input, limits)?;
    let tokens = tokenize(&input, limits)?;
    let mut parser = Parser {
        tokens: &tokens,
        position: 0,
        nodes: 0,
        depth: 0,
        limits,
        spatial: &spatial,
    };
    let expression = parser.parse_or()?;
    if parser.position != tokens.len() {
        return Err(FilterError::Syntax);
    }
    Ok(expression)
}

const SPATIAL_PLACEHOLDER: &str = "__tastegeo_spatial_";
const SPATIAL_OPERATORS: [&str; 6] = [
    "INTERSECTS",
    "DISJOINT",
    "WITHIN",
    "CONTAINS",
    "DWITHIN",
    "BEYOND",
];

/// Replaces each spatial predicate (`INTERSECTS(geom, POINT(1 1))`, …) outside quotes with a
/// placeholder word (`__tastegeo_spatial_0__`) and returns the predicates in order.
fn extract_spatial_predicates(
    input: &str,
    limits: FilterLimits,
) -> Result<(String, Vec<Expression>), FilterError> {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut predicates = Vec::new();
    let mut index = 0;
    let mut copied = 0;
    while index < bytes.len() {
        match bytes[index] {
            quote @ (b'\'' | b'"') => {
                index += 1;
                while index < bytes.len() {
                    if bytes[index] == quote {
                        // A doubled quote stays inside the string.
                        if bytes.get(index + 1) == Some(&quote) {
                            index += 2;
                            continue;
                        }
                        break;
                    }
                    index += 1;
                }
                index += 1;
            }
            byte if byte.is_ascii_alphabetic() && (index == 0 || !word_byte(bytes[index - 1])) => {
                let end = bytes[index..]
                    .iter()
                    .position(|byte| !word_byte(*byte))
                    .map_or(bytes.len(), |length| index + length);
                let word = &input[index..end];
                let open = end
                    + bytes[end..]
                        .iter()
                        .take_while(|byte| byte.is_ascii_whitespace())
                        .count();
                if SPATIAL_OPERATORS
                    .iter()
                    .any(|operator| operator.eq_ignore_ascii_case(word))
                    && bytes.get(open) == Some(&b'(')
                {
                    let mut depth = 0_usize;
                    let mut close = None;
                    for (offset, byte) in bytes[open..].iter().enumerate() {
                        match byte {
                            b'(' => depth += 1,
                            b')' => {
                                depth -= 1;
                                if depth == 0 {
                                    close = Some(open + offset);
                                    break;
                                }
                            }
                            _ => {}
                        }
                    }
                    let close = close.ok_or(FilterError::Syntax)?;
                    let expression = parse_spatial_cql(&input[index..=close], limits)?
                        .ok_or(FilterError::Syntax)?;
                    out.push_str(&input[copied..index]);
                    out.push_str(SPATIAL_PLACEHOLDER);
                    out.push_str(&predicates.len().to_string());
                    out.push_str("__");
                    predicates.push(expression);
                    index = close + 1;
                    copied = index;
                } else {
                    index = end;
                }
            }
            _ => index += 1,
        }
    }
    out.push_str(&input[copied..]);
    Ok((out, predicates))
}

/// A byte of an unquoted word; every byte of a non-ASCII character belongs to it.
fn word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || !byte.is_ascii()
}

fn parse_spatial_cql(input: &str, limits: FilterLimits) -> Result<Option<Expression>, FilterError> {
    let input = input.trim();
    let Some(open) = input.find('(') else {
        return Ok(None);
    };
    // `Err` is a distance operator, which takes a distance and a unit after the geometry.
    let operator = match input[..open].trim().to_ascii_uppercase().as_str() {
        "INTERSECTS" => Ok(SpatialOperator::Intersects),
        "DISJOINT" => Ok(SpatialOperator::Disjoint),
        "WITHIN" => Ok(SpatialOperator::Within),
        "CONTAINS" => Ok(SpatialOperator::Contains),
        "DWITHIN" => Err(DistanceOperator::Within),
        "BEYOND" => Err(DistanceOperator::Beyond),
        _ => return Ok(None),
    };
    if !input.ends_with(')') {
        return Err(FilterError::Syntax);
    }
    let arguments = &input[open + 1..input.len() - 1];
    let mut depth = 0_usize;
    let mut parts = Vec::new();
    let mut start = 0;
    for (index, character) in arguments.char_indices() {
        match character {
            '(' => {
                depth = depth.checked_add(1).ok_or(FilterError::LimitExceeded)?;
                if depth > limits.max_depth {
                    return Err(FilterError::LimitExceeded);
                }
            }
            ')' => depth = depth.checked_sub(1).ok_or(FilterError::Syntax)?,
            ',' if depth == 0 => {
                parts.push(arguments[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    parts.push(arguments[start..].trim());
    let wanted = if operator.is_ok() { 2 } else { 4 };
    if parts.len() != wanted {
        return Err(FilterError::Syntax);
    }
    let property = parts[0];
    let property = property
        .strip_prefix('"')
        .and_then(|quoted| quoted.strip_suffix('"'))
        .unwrap_or(property);
    if property.is_empty()
        || property.len() > 256
        || !property
            .chars()
            .all(|value| value == '_' || value == ':' || value.is_alphanumeric())
    {
        return Err(FilterError::Syntax);
    }
    let decoded = tastegeo_geometry::from_wkt(
        parts[1],
        GeometryLimits {
            max_input_bytes: limits.max_input_bytes,
            max_coordinates: limits.max_nodes.saturating_mul(1024),
            max_collection_depth: limits.max_depth,
        },
    )
    .map_err(|_| FilterError::Syntax)?;
    let crs = decoded.srid.map(CrsId::Epsg);
    Ok(Some(match operator {
        Ok(operator) => Expression::Spatial {
            property: property.to_owned(),
            operator,
            geometry: decoded.geometry,
            crs,
        },
        Err(operator) => {
            let distance = parts[2]
                .parse::<f64>()
                .ok()
                .filter(|distance| distance.is_finite() && *distance >= 0.0)
                .ok_or(FilterError::Syntax)?;
            Expression::Distance {
                property: property.to_owned(),
                operator,
                geometry: decoded.geometry,
                crs,
                distance,
                unit: distance_unit(parts[3]).ok_or(FilterError::Syntax)?,
            }
        }
    }))
}

/// Parses a bounded OGC Filter XML document into the shared filter expression tree.
///
/// DTD, processing instructions, general references, excessive nesting, and excessive text are
/// rejected. External entities are never resolved.
///
/// # Errors
///
/// Returns a stable syntax, unsupported-operation, security, or resource-limit error.
pub fn parse_filter_xml(input: &[u8], limits: FilterLimits) -> Result<Expression, FilterError> {
    if input.len() > limits.max_input_bytes {
        return Err(FilterError::LimitExceeded);
    }
    let root = parse_xml_tree(input, limits)?;
    if !root.name.eq_ignore_ascii_case("Filter") || root.children.is_empty() {
        return Err(FilterError::Syntax);
    }
    validate_filter_namespaces(&root)?;
    if root.children.len() > 1 {
        if root.children.iter().all(is_xml_identity) {
            return root
                .children
                .iter()
                .map(|child| xml_expression(child, limits, 0))
                .collect::<Result<Vec<_>, _>>()
                .map(Expression::Or);
        }
        return Err(FilterError::Syntax);
    }
    xml_expression(&root.children[0], limits, 0)
}

/// Parses one bounded GML geometry element using the same profile accepted by spatial filters.
///
/// # Errors
/// Returns a syntax, type, security, or resource-limit error for malformed or unsupported input.
pub fn parse_gml_geometry(
    input: &[u8],
    limits: FilterLimits,
) -> Result<(Geometry, Option<CrsId>), FilterError> {
    if input.is_empty() || input.len() > limits.max_input_bytes {
        return Err(FilterError::LimitExceeded);
    }
    let root = parse_xml_tree(input, limits)?;
    if !matches!(
        root.namespace.as_deref(),
        None | Some("http://www.opengis.net/gml" | "http://www.opengis.net/gml/3.2")
    ) {
        return Err(FilterError::Syntax);
    }
    let (root, crs) = gml_axis::normalized(&root)?;
    Ok((xml_geometry(&root)?, crs))
}

mod gml_axis;

#[derive(Clone, Debug)]
struct XmlNode {
    name: String,
    namespace: Option<String>,
    text_qname_namespace: Option<String>,
    attributes: BTreeMap<String, String>,
    attribute_namespaces: BTreeMap<String, Option<String>>,
    text: String,
    children: Vec<Self>,
}

fn parse_xml_tree(input: &[u8], limits: FilterLimits) -> Result<XmlNode, FilterError> {
    let mut reader = NsReader::from_reader(input);
    // Text is gathered untrimmed (entity references split it into pieces) and trimmed once when
    // its element ends; whitespace between child elements is dropped.
    reader.config_mut().trim_text(false);
    let mut buffer = Vec::new();
    let mut stack: Vec<XmlNode> = Vec::new();
    let mut root = None;
    let mut nodes = 0;
    loop {
        let (namespace, event) = reader
            .read_resolved_event_into(&mut buffer)
            .map_err(|_| FilterError::Syntax)?;
        let namespace = resolved_namespace(&namespace)?;
        match event {
            Event::Start(event) => {
                nodes += 1;
                if nodes > limits.max_nodes || stack.len() >= limits.max_depth {
                    return Err(FilterError::LimitExceeded);
                }
                stack.push(xml_node(&reader, &event, namespace)?);
            }
            Event::Empty(event) => {
                nodes += 1;
                if nodes > limits.max_nodes || stack.len() >= limits.max_depth {
                    return Err(FilterError::LimitExceeded);
                }
                append_xml_node(xml_node(&reader, &event, namespace)?, &mut stack, &mut root)?;
            }
            Event::End(_) => {
                let mut node = stack.pop().ok_or(FilterError::Syntax)?;
                let end = node.text.trim_end().len();
                node.text.truncate(end);
                let start = node.text.len() - node.text.trim_start().len();
                node.text.drain(..start);
                append_xml_node(node, &mut stack, &mut root)?;
            }
            Event::Text(event) => {
                let decoded = event.decode().map_err(|_| FilterError::Syntax)?;
                let text =
                    quick_xml::escape::unescape(&decoded).map_err(|_| FilterError::Syntax)?;
                let Some(current) = stack.last_mut() else {
                    // Whitespace around the root element.
                    if text.trim().is_empty() {
                        buffer.clear();
                        continue;
                    }
                    return Err(FilterError::Syntax);
                };
                if text.trim().is_empty()
                    && (current.text.is_empty() || !current.children.is_empty())
                {
                    buffer.clear();
                    continue;
                }
                if current.text.len().saturating_add(text.len()) > limits.max_literal_bytes {
                    return Err(FilterError::LimitExceeded);
                }
                current.text.push_str(&text);
                record_text_qname_namespace(&reader, current)?;
            }
            Event::CData(event) => {
                let text = event.decode().map_err(|_| FilterError::Syntax)?;
                let current = stack.last_mut().ok_or(FilterError::Syntax)?;
                if current.text.len().saturating_add(text.len()) > limits.max_literal_bytes {
                    return Err(FilterError::LimitExceeded);
                }
                current.text.push_str(&text);
                record_text_qname_namespace(&reader, current)?;
            }
            Event::Decl(_) | Event::Comment(_) => {}
            // The predefined entities and character references (`&apos;`, `&#39;`) in literals; any
            // other entity is refused.
            Event::GeneralRef(reference) => {
                let name = reference.decode().map_err(|_| FilterError::Syntax)?;
                let text = match name.as_ref() {
                    "lt" => '<',
                    "gt" => '>',
                    "amp" => '&',
                    "quot" => '"',
                    "apos" => '\'',
                    _ => reference
                        .resolve_char_ref()
                        .map_err(|_| FilterError::Syntax)?
                        .ok_or(FilterError::Security)?,
                };
                let current = stack.last_mut().ok_or(FilterError::Syntax)?;
                if current.text.len().saturating_add(text.len_utf8()) > limits.max_literal_bytes {
                    return Err(FilterError::LimitExceeded);
                }
                current.text.push(text);
            }
            Event::DocType(_) | Event::PI(_) => {
                return Err(FilterError::Security);
            }
            Event::Eof => break,
        }
        buffer.clear();
    }
    if !stack.is_empty() {
        return Err(FilterError::Syntax);
    }
    root.ok_or(FilterError::Syntax)
}

fn resolved_namespace(namespace: &ResolveResult<'_>) -> Result<Option<String>, FilterError> {
    match namespace {
        ResolveResult::Unbound => Ok(None),
        ResolveResult::Bound(namespace) => {
            let encoded =
                std::str::from_utf8(namespace.as_ref()).map_err(|_| FilterError::Syntax)?;
            quick_xml::escape::unescape(encoded)
                .map(|value| Some(value.into_owned()))
                .map_err(|_| FilterError::Syntax)
        }
        ResolveResult::Unknown(_) => Err(FilterError::Syntax),
    }
}

fn xml_node(
    reader: &NsReader<&[u8]>,
    event: &quick_xml::events::BytesStart<'_>,
    namespace: Option<String>,
) -> Result<XmlNode, FilterError> {
    let name =
        String::from_utf8(event.local_name().as_ref().to_vec()).map_err(|_| FilterError::Syntax)?;
    let mut attributes = BTreeMap::new();
    let mut attribute_namespaces = BTreeMap::new();
    for attribute in event.attributes() {
        let attribute = attribute.map_err(|_| FilterError::Syntax)?;
        let raw_key =
            String::from_utf8(attribute.key.as_ref().to_vec()).map_err(|_| FilterError::Syntax)?;
        if raw_key == "xmlns" || raw_key.starts_with("xmlns:") {
            continue;
        }
        let key = String::from_utf8(attribute.key.local_name().as_ref().to_vec())
            .map_err(|_| FilterError::Syntax)?;
        let (namespace, _) = reader.resolver().resolve_attribute(attribute.key);
        let namespace = resolved_namespace(&namespace)?;
        let value = attribute
            .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())
            .map_err(|_| FilterError::Syntax)?
            .into_owned();
        if attributes.insert(key, value).is_some() {
            return Err(FilterError::Syntax);
        }
        attribute_namespaces.insert(
            String::from_utf8(attribute.key.local_name().as_ref().to_vec())
                .map_err(|_| FilterError::Syntax)?,
            namespace,
        );
    }
    Ok(XmlNode {
        name,
        namespace,
        text_qname_namespace: None,
        attributes,
        attribute_namespaces,
        text: String::new(),
        children: Vec::new(),
    })
}

fn record_text_qname_namespace(
    reader: &NsReader<&[u8]>,
    node: &mut XmlNode,
) -> Result<(), FilterError> {
    if !matches!(node.name.as_str(), "ValueReference" | "PropertyName")
        || !node.text.contains(':')
        || node.text.contains('/')
    {
        return Ok(());
    }
    let (namespace, _) = reader
        .resolver()
        .resolve_attribute(QName(node.text.as_bytes()));
    if let Some(namespace) = resolved_namespace(&namespace)?
        && node
            .text_qname_namespace
            .replace(namespace.clone())
            .is_some_and(|existing| existing != namespace)
    {
        return Err(FilterError::Syntax);
    }
    Ok(())
}

fn validate_filter_namespaces(root: &XmlNode) -> Result<(), FilterError> {
    const FES20: &str = "http://www.opengis.net/fes/2.0";
    const OGC: &str = "http://www.opengis.net/ogc";
    let filter_namespace = root.namespace.as_deref();
    if !matches!(filter_namespace, None | Some(FES20 | OGC)) {
        return Err(FilterError::Syntax);
    }
    validate_filter_node_namespace(root, filter_namespace)
}

fn validate_filter_node_namespace(
    node: &XmlNode,
    filter_namespace: Option<&str>,
) -> Result<(), FilterError> {
    const FES20: &str = "http://www.opengis.net/fes/2.0";
    const OGC: &str = "http://www.opengis.net/ogc";
    const GML: &str = "http://www.opengis.net/gml";
    const GML32: &str = "http://www.opengis.net/gml/3.2";

    let is_gml_node = matches!(
        node.name.as_str(),
        "GmlObjectId"
            | "Envelope"
            | "Box"
            | "lowerCorner"
            | "upperCorner"
            | "Point"
            | "LineString"
            | "Polygon"
            | "MultiPoint"
            | "MultiLineString"
            | "MultiPolygon"
            | "MultiCurve"
            | "MultiSurface"
            | "pos"
            | "posList"
            | "coordinates"
            | "exterior"
            | "interior"
            | "outerBoundaryIs"
            | "innerBoundaryIs"
            | "LinearRing"
            | "pointMember"
            | "lineStringMember"
            | "polygonMember"
            | "curveMember"
            | "surfaceMember"
            | "TimeInstant"
            | "TimePeriod"
            | "timePosition"
            | "begin"
            | "end"
            | "beginPosition"
            | "endPosition"
    );
    let valid = if is_gml_node {
        match filter_namespace {
            Some(FES20) => node.namespace.as_deref() == Some(GML32),
            // Filter 1.1 declares this element itself; only its identifier is of GML.
            Some(OGC) if node.name == "GmlObjectId" => {
                matches!(node.namespace.as_deref(), Some(OGC | GML))
            }
            Some(OGC) => node.namespace.as_deref() == Some(GML),
            None => matches!(node.namespace.as_deref(), None | Some(GML | GML32)),
            Some(_) => false,
        }
    } else {
        node.namespace.as_deref() == filter_namespace
    };
    if !valid {
        return Err(FilterError::Syntax);
    }
    validate_filter_attribute_namespaces(node, filter_namespace)?;
    if filter_namespace == Some(FES20)
        && matches!(
            node.name.as_str(),
            "PropertyName" | "FeatureId" | "GmlObjectId"
        )
    {
        return Err(FilterError::Syntax);
    }
    if filter_namespace == Some(OGC)
        && matches!(node.name.as_str(), "ValueReference" | "ResourceId")
    {
        return Err(FilterError::Syntax);
    }
    node.children
        .iter()
        .try_for_each(|child| validate_filter_node_namespace(child, filter_namespace))
}

fn validate_filter_attribute_namespaces(
    node: &XmlNode,
    filter_namespace: Option<&str>,
) -> Result<(), FilterError> {
    const GML: &str = "http://www.opengis.net/gml";
    const GML32: &str = "http://www.opengis.net/gml/3.2";
    for (name, namespace) in &node.attribute_namespaces {
        let valid = if name == "id" && matches!(node.namespace.as_deref(), Some(GML | GML32)) {
            namespace == &node.namespace
        } else if node.name == "GmlObjectId" && name == "id" && node.namespace.is_some() {
            namespace.as_deref() == Some(GML)
        } else if node.name == "GmlObjectId" && name == "id" && filter_namespace.is_none() {
            matches!(namespace.as_deref(), None | Some(GML | GML32))
        } else {
            namespace.is_none()
        };
        if !valid {
            return Err(FilterError::Syntax);
        }
    }
    Ok(())
}

fn append_xml_node(
    node: XmlNode,
    stack: &mut [XmlNode],
    root: &mut Option<XmlNode>,
) -> Result<(), FilterError> {
    if let Some(parent) = stack.last_mut() {
        parent.children.push(node);
    } else if root.replace(node).is_some() {
        return Err(FilterError::Syntax);
    }
    Ok(())
}

fn xml_expression(
    node: &XmlNode,
    limits: FilterLimits,
    depth: usize,
) -> Result<Expression, FilterError> {
    if depth > limits.max_depth {
        return Err(FilterError::LimitExceeded);
    }
    match node.name.as_str() {
        "ResourceId" | "FeatureId" | "GmlObjectId" => xml_resource_id(node),
        "And" | "Or" => {
            if node.children.len() < 2 {
                return Err(FilterError::Syntax);
            }
            let children = node
                .children
                .iter()
                .map(|child| xml_expression(child, limits, depth + 1))
                .collect::<Result<Vec<_>, _>>()?;
            if node.name == "And" {
                Ok(Expression::And(children))
            } else {
                Ok(Expression::Or(children))
            }
        }
        "Not" => {
            let child = only_child(node)?;
            Ok(Expression::Not(Box::new(xml_expression(
                child,
                limits,
                depth + 1,
            )?)))
        }
        "PropertyIsEqualTo"
        | "PropertyIsNotEqualTo"
        | "PropertyIsLessThan"
        | "PropertyIsLessThanOrEqualTo"
        | "PropertyIsGreaterThan"
        | "PropertyIsGreaterThanOrEqualTo" => xml_comparison(node),
        "PropertyIsBetween" => xml_between(node),
        "PropertyIsLike" => xml_like(node),
        "PropertyIsNull" | "PropertyIsNil" => Ok(Expression::IsNull {
            property: xml_property(only_child(node)?)?,
        }),
        "BBOX" => xml_bbox(node),
        "Intersects" | "Disjoint" | "Within" | "Contains" => xml_spatial(node),
        "Before" | "After" | "During" | "TEquals" => xml_temporal(node),
        "DWithin" | "Beyond" => xml_distance(node),
        "Include" => Ok(Expression::Include),
        "Exclude" => Ok(Expression::Exclude),
        _ => Err(FilterError::Unsupported),
    }
}

fn xml_temporal(node: &XmlNode) -> Result<Expression, FilterError> {
    if node.children.len() != 2 || !node.attributes.is_empty() || !node.text.is_empty() {
        return Err(FilterError::Syntax);
    }
    let property = xml_property(&node.children[0])?;
    if node.children[1].name == "ValueReference" {
        return Ok(Expression::TemporalJoin {
            left: property,
            operator: match node.name.as_str() {
                "Before" => TemporalOperator::Before,
                "After" => TemporalOperator::After,
                "TEquals" => TemporalOperator::Equals,
                _ => return Err(FilterError::Unsupported),
            },
            right: xml_property(&node.children[1])?,
        });
    }

    match node.children[1].name.as_str() {
        "TimeInstant" => {
            let instant = xml_time_instant(&node.children[1])?;
            let operator = match node.name.as_str() {
                "Before" => ComparisonOperator::Less,
                "After" => ComparisonOperator::Greater,
                "TEquals" => ComparisonOperator::Equal,
                _ => return Err(FilterError::Unsupported),
            };
            Ok(Expression::Compare {
                property,
                operator,
                literal: LiteralValue::Temporal(instant),
            })
        }
        "TimePeriod" if node.name == "During" => {
            let (begin, end) = xml_time_period(&node.children[1])?;
            Ok(Expression::And(vec![
                Expression::Compare {
                    property: property.clone(),
                    operator: ComparisonOperator::Greater,
                    literal: LiteralValue::Temporal(begin),
                },
                Expression::Compare {
                    property,
                    operator: ComparisonOperator::Less,
                    literal: LiteralValue::Temporal(end),
                },
            ]))
        }
        "TimePeriod" => {
            let (begin, end) = xml_time_period(&node.children[1])?;
            let (operator, literal) = match node.name.as_str() {
                "Before" => (ComparisonOperator::Less, begin),
                "After" => (ComparisonOperator::Greater, end),
                _ => return Err(FilterError::Unsupported),
            };
            Ok(Expression::Compare {
                property,
                operator,
                literal: LiteralValue::Temporal(literal),
            })
        }
        _ => Err(FilterError::Unsupported),
    }
}

fn xml_time_instant(node: &XmlNode) -> Result<String, FilterError> {
    if node.name != "TimeInstant"
        || node
            .attributes
            .keys()
            .any(|key| !matches!(key.as_str(), "id" | "frame"))
        || !node.text.is_empty()
        || node.children.len() != 1
    {
        return Err(FilterError::Syntax);
    }
    let position = &node.children[0];
    if position.name != "timePosition"
        || position.attributes.keys().any(|key| key != "frame")
        || !position.children.is_empty()
    {
        return Err(FilterError::Syntax);
    }
    let value = position.text.trim();
    if value.is_empty() || parse_temporal_position(value).is_none() {
        return Err(FilterError::Type);
    }
    Ok(value.to_owned())
}

fn xml_time_period(node: &XmlNode) -> Result<(String, String), FilterError> {
    if node.name != "TimePeriod"
        || node
            .attributes
            .keys()
            .any(|key| !matches!(key.as_str(), "id" | "frame"))
        || !node.text.is_empty()
        || node.children.len() != 2
    {
        return Err(FilterError::Syntax);
    }
    let begin = xml_time_period_boundary(&node.children[0], "begin", "beginPosition")?;
    let end = xml_time_period_boundary(&node.children[1], "end", "endPosition")?;
    let ordered = match (
        parse_temporal_position(&begin),
        parse_temporal_position(&end),
    ) {
        (Some(TemporalPosition::Date(begin)), Some(TemporalPosition::Date(end))) => begin < end,
        (Some(TemporalPosition::DateTime(begin)), Some(TemporalPosition::DateTime(end))) => {
            begin < end
        }
        _ => false,
    };
    if !ordered {
        return Err(FilterError::Type);
    }
    Ok((begin, end))
}

fn xml_time_period_boundary(
    node: &XmlNode,
    wrapped_name: &str,
    position_name: &str,
) -> Result<String, FilterError> {
    if node.name == wrapped_name {
        return xml_time_boundary(node);
    }
    if node.name != position_name
        || node.attributes.keys().any(|key| key != "frame")
        || !node.children.is_empty()
    {
        return Err(FilterError::Syntax);
    }
    let value = node.text.trim();
    if value.is_empty() || parse_temporal_position(value).is_none() {
        return Err(FilterError::Type);
    }
    Ok(value.to_owned())
}

fn xml_time_boundary(node: &XmlNode) -> Result<String, FilterError> {
    if !node.attributes.is_empty()
        || !node.text.is_empty()
        || node.children.len() != 1
        || node.children[0].name != "TimeInstant"
    {
        return Err(FilterError::Syntax);
    }
    xml_time_instant(&node.children[0])
}

enum TemporalPosition {
    Date(NaiveDate),
    DateTime(i64),
}

fn parse_temporal_position(value: &str) -> Option<TemporalPosition> {
    if let Ok(value) = NaiveDate::parse_from_str(value, "%Y-%m-%d") {
        return Some(TemporalPosition::Date(value));
    }
    if let Ok(value) = DateTime::parse_from_rfc3339(value) {
        return Some(TemporalPosition::DateTime(value.timestamp_micros()));
    }
    for format in ["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%d %H:%M:%S%.f"] {
        if let Ok(value) = NaiveDateTime::parse_from_str(value, format) {
            return Some(TemporalPosition::DateTime(
                value.and_utc().timestamp_micros(),
            ));
        }
    }
    None
}

fn xml_distance(node: &XmlNode) -> Result<Expression, FilterError> {
    if node.children.len() != 3 {
        return Err(FilterError::Syntax);
    }
    let property = xml_property(&node.children[0])?;
    let (geometry_node, crs) = gml_axis::normalized(&node.children[1])?;
    let measure = &node.children[2];
    if measure.name != "Distance" || !measure.children.is_empty() {
        return Err(FilterError::Syntax);
    }
    if measure.attributes.len() != 1 {
        return Err(FilterError::Syntax);
    }
    let unit = measure
        .attributes
        .get("uom")
        .or_else(|| measure.attributes.get("units"))
        .and_then(|value| distance_unit(value))
        .ok_or(FilterError::Type)?;
    let distance = measure.text.parse::<f64>().map_err(|_| FilterError::Type)?;
    if !distance.is_finite() || distance < 0.0 {
        return Err(FilterError::Type);
    }
    Ok(Expression::Distance {
        property,
        operator: if node.name == "DWithin" {
            DistanceOperator::Within
        } else {
            DistanceOperator::Beyond
        },
        geometry: xml_geometry(&geometry_node)?,
        crs,
        distance,
        unit,
    })
}

fn distance_unit(value: &str) -> Option<DistanceUnit> {
    match value.to_ascii_lowercase().as_str() {
        "crs" => Some(DistanceUnit::Crs),
        "deg" | "degree" | "degrees" => Some(DistanceUnit::Degree),
        "m"
        | "metre"
        | "meter"
        | "metres"
        | "meters"
        | "#metre"
        | "urn:ogc:def:uom:ogc:1.0:metre"
        | "http://www.opengis.net/def/uom/ogc/1.0/metre" => Some(DistanceUnit::Metre),
        "km" | "kilometre" | "kilometer" | "kilometres" | "kilometers" => {
            Some(DistanceUnit::Kilometre)
        }
        "ft" | "foot" | "feet" => Some(DistanceUnit::Foot),
        _ => None,
    }
}

fn xml_resource_id(node: &XmlNode) -> Result<Expression, FilterError> {
    if !node.children.is_empty() || !node.text.is_empty() {
        return Err(FilterError::Syntax);
    }
    let attribute = match node.name.as_str() {
        "ResourceId" => {
            validate_resource_id_version_attributes(node)?;
            "rid"
        }
        "FeatureId" => "fid",
        "GmlObjectId" => "id",
        _ => return Err(FilterError::Unsupported),
    };
    if node.name != "ResourceId" && node.attributes.len() != 1 {
        return Err(FilterError::Syntax);
    }
    let wire = node.attributes.get(attribute).ok_or(FilterError::Syntax)?;
    let resource_id = if node.name == "FeatureId" {
        decode_legacy_feature_uri(wire)?
    } else {
        wire.clone()
    };
    if !safe_resource_identifier(&resource_id) {
        return Err(FilterError::Syntax);
    }
    Ok(Expression::ResourceId(resource_id))
}

// Legacy ogc:FeatureId is an anyURI. Decode its URI representation once,
// never reinterpret '+' and never allow another percent-decoding alias.
fn decode_legacy_feature_uri(value: &str) -> Result<String, FilterError> {
    if value.len() > 1536 {
        return Err(FilterError::Syntax);
    }
    let mut result = Vec::with_capacity(value.len());
    let mut bytes = value.bytes();
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let high = bytes
                .next()
                .and_then(|b| char::from(b).to_digit(16))
                .ok_or(FilterError::Syntax)?;
            let low = bytes
                .next()
                .and_then(|b| char::from(b).to_digit(16))
                .ok_or(FilterError::Syntax)?;
            result.push(u8::try_from(high * 16 + low).map_err(|_| FilterError::Syntax)?);
        } else {
            result.push(byte);
        }
    }
    String::from_utf8(result).map_err(|_| FilterError::Syntax)
}

fn validate_resource_id_version_attributes(node: &XmlNode) -> Result<(), FilterError> {
    if node.attributes.is_empty()
        || node.attributes.len() > 5
        || node.attributes.keys().any(|attribute| {
            !matches!(
                attribute.as_str(),
                "rid" | "previousRid" | "version" | "startDate" | "endDate"
            )
        })
    {
        return Err(FilterError::Syntax);
    }
    if let Some(previous) = node.attributes.get("previousRid")
        && !safe_resource_identifier(previous)
    {
        return Err(FilterError::Syntax);
    }
    if let Some(version) = node.attributes.get("version")
        && !valid_resource_version(version)
    {
        return Err(FilterError::Syntax);
    }
    let start = node.attributes.get("startDate");
    let end = node.attributes.get("endDate");
    if start.is_some() != end.is_some()
        || (start.is_some() && node.attributes.contains_key("version"))
        || start.is_some_and(|value| !tastegeo_datastore_api::is_valid_datetime_literal(value))
        || end.is_some_and(|value| !tastegeo_datastore_api::is_valid_datetime_literal(value))
        || matches!((start, end), (Some(start), Some(end)) if !ordered_version_dates(start, end))
    {
        return Err(FilterError::Syntax);
    }
    Ok(())
}

fn ordered_version_dates(start: &str, end: &str) -> bool {
    matches!(
        (parse_temporal_position(start), parse_temporal_position(end)),
        (
            Some(TemporalPosition::DateTime(start)),
            Some(TemporalPosition::DateTime(end))
        ) if start <= end
    )
}

fn valid_resource_version(value: &str) -> bool {
    matches!(value, "FIRST" | "LAST" | "PREVIOUS" | "NEXT" | "ALL")
        || (value.bytes().all(|byte| byte.is_ascii_digit())
            && !value.starts_with('0')
            && value.parse::<u64>().is_ok())
        || tastegeo_datastore_api::is_valid_datetime_literal(value)
}

fn safe_resource_identifier(value: &str) -> bool {
    tastegeo_datastore_api::valid_resource_id(value)
}

fn is_xml_identity(node: &XmlNode) -> bool {
    matches!(
        node.name.as_str(),
        "ResourceId" | "FeatureId" | "GmlObjectId"
    )
}

fn xml_spatial(node: &XmlNode) -> Result<Expression, FilterError> {
    if node.children.len() != 2 {
        return Err(FilterError::Syntax);
    }
    let property = xml_property(&node.children[0])?;
    let geometry_node = &node.children[1];
    if matches!(
        geometry_node.name.as_str(),
        "ValueReference" | "PropertyName"
    ) {
        return Ok(Expression::SpatialJoin {
            left: property,
            operator: match node.name.as_str() {
                "Intersects" => SpatialOperator::Intersects,
                "Disjoint" => SpatialOperator::Disjoint,
                "Within" => SpatialOperator::Within,
                "Contains" => SpatialOperator::Contains,
                _ => return Err(FilterError::Unsupported),
            },
            right: xml_property(geometry_node)?,
        });
    }
    let (geometry_node, crs) = gml_axis::normalized(geometry_node)?;
    Ok(Expression::Spatial {
        property,
        operator: match node.name.as_str() {
            "Intersects" => SpatialOperator::Intersects,
            "Disjoint" => SpatialOperator::Disjoint,
            "Within" => SpatialOperator::Within,
            "Contains" => SpatialOperator::Contains,
            _ => return Err(FilterError::Unsupported),
        },
        geometry: xml_geometry(&geometry_node)?,
        crs,
    })
}

fn xml_geometry(node: &XmlNode) -> Result<Geometry, FilterError> {
    let geometry = match node.name.as_str() {
        "Point" if node.children.len() == 1 && node.children[0].name == "pos" => {
            let coordinates = xml_coordinate_list(
                &node.children[0].text,
                gml_axis::dimension(&node.children[0])?,
            )?;
            if coordinates.len() == 1 {
                Ok(Geometry::Point(coordinates.into_iter().next()))
            } else {
                Err(FilterError::Syntax)
            }
        }
        "Point" if node.children.len() == 1 && node.children[0].name == "coordinates" => {
            let coordinates = xml_gml2_coordinates(&node.children[0])?;
            if coordinates.len() == 1 {
                Ok(Geometry::Point(coordinates.into_iter().next()))
            } else {
                Err(FilterError::Syntax)
            }
        }
        "LineString" if node.children.len() == 1 && node.children[0].name == "posList" => {
            Ok(Geometry::LineString(xml_coordinate_list(
                &node.children[0].text,
                gml_axis::dimension(&node.children[0])?,
            )?))
        }
        "LineString" if node.children.len() == 1 && node.children[0].name == "coordinates" => Ok(
            Geometry::LineString(xml_gml2_coordinates(&node.children[0])?),
        ),
        "Polygon" => xml_polygon(node),
        "MultiPoint" => Ok(Geometry::MultiPoint(
            xml_geometry_members(node, "pointMember", "Point")?
                .into_iter()
                .map(|geometry| match geometry {
                    Geometry::Point(point) => Ok(point),
                    _ => Err(FilterError::Syntax),
                })
                .collect::<Result<Vec<_>, _>>()?,
        )),
        "MultiLineString" => Ok(Geometry::MultiLineString(
            xml_geometry_members(node, "lineStringMember", "LineString")?
                .into_iter()
                .map(|geometry| match geometry {
                    Geometry::LineString(line) => Ok(line),
                    _ => Err(FilterError::Syntax),
                })
                .collect::<Result<Vec<_>, _>>()?,
        )),
        "MultiCurve" => Ok(Geometry::MultiLineString(
            xml_geometry_members(node, "curveMember", "LineString")?
                .into_iter()
                .map(|geometry| match geometry {
                    Geometry::LineString(line) => Ok(line),
                    _ => Err(FilterError::Syntax),
                })
                .collect::<Result<Vec<_>, _>>()?,
        )),
        "MultiPolygon" => Ok(Geometry::MultiPolygon(
            xml_geometry_members(node, "polygonMember", "Polygon")?
                .into_iter()
                .map(|geometry| match geometry {
                    Geometry::Polygon(polygon) => Ok(polygon),
                    _ => Err(FilterError::Syntax),
                })
                .collect::<Result<Vec<_>, _>>()?,
        )),
        "MultiSurface" => Ok(Geometry::MultiPolygon(
            xml_geometry_members(node, "surfaceMember", "Polygon")?
                .into_iter()
                .map(|geometry| match geometry {
                    Geometry::Polygon(polygon) => Ok(polygon),
                    _ => Err(FilterError::Syntax),
                })
                .collect::<Result<Vec<_>, _>>()?,
        )),
        "MultiGeometry" => Ok(Geometry::GeometryCollection(
            node.children
                .iter()
                .map(|member| {
                    if member.name != "geometryMember" {
                        return Err(FilterError::Syntax);
                    }
                    xml_geometry(only_child(member)?)
                })
                .collect::<Result<Vec<_>, _>>()?,
        )),
        _ => Err(FilterError::Unsupported),
    }?;
    geometry
        .validate_structure(GeometryLimits::default())
        .map_err(|_| FilterError::Syntax)?;
    Ok(geometry)
}

fn xml_polygon(node: &XmlNode) -> Result<Geometry, FilterError> {
    let mut rings = Vec::new();
    for boundary in &node.children {
        if !matches!(
            boundary.name.as_str(),
            "exterior" | "interior" | "outerBoundaryIs" | "innerBoundaryIs"
        ) {
            return Err(FilterError::Unsupported);
        }
        let ring = only_child(boundary)?;
        if ring.name != "LinearRing" {
            return Err(FilterError::Syntax);
        }
        let positions = only_child(ring)?;
        rings.push(match positions.name.as_str() {
            "posList" => xml_coordinate_list(&positions.text, gml_axis::dimension(positions)?)?,
            "coordinates" => xml_gml2_coordinates(positions)?,
            _ => return Err(FilterError::Unsupported),
        });
    }
    Ok(Geometry::Polygon(rings))
}

fn xml_geometry_members(
    node: &XmlNode,
    member_name: &str,
    geometry_name: &str,
) -> Result<Vec<Geometry>, FilterError> {
    if node.children.is_empty() {
        return Err(FilterError::Syntax);
    }
    node.children
        .iter()
        .map(|member| {
            if member.name != member_name {
                return Err(FilterError::Unsupported);
            }
            let geometry = only_child(member)?;
            if geometry.name != geometry_name {
                return Err(FilterError::Syntax);
            }
            xml_geometry(geometry)
        })
        .collect()
}

fn xml_gml2_coordinates(node: &XmlNode) -> Result<Vec<tastegeo_geometry::Coordinate>, FilterError> {
    if node.name != "coordinates" || !node.children.is_empty() {
        return Err(FilterError::Syntax);
    }
    if node
        .attributes
        .keys()
        .any(|name| !matches!(name.as_str(), "decimal" | "cs" | "ts"))
    {
        return Err(FilterError::Syntax);
    }
    let decimal = node.attributes.get("decimal").map_or(".", String::as_str);
    let coordinate_separator = node.attributes.get("cs").map_or(",", String::as_str);
    let tuple_separator = node.attributes.get("ts").map_or(" ", String::as_str);
    if decimal != "."
        || coordinate_separator.chars().count() != 1
        || tuple_separator.chars().count() != 1
        || coordinate_separator == tuple_separator
    {
        return Err(FilterError::Unsupported);
    }
    let tuples = if tuple_separator == " " {
        node.text.split_whitespace().collect::<Vec<_>>()
    } else {
        node.text
            .split(tuple_separator)
            .filter(|tuple| !tuple.is_empty())
            .collect::<Vec<_>>()
    };
    if tuples.is_empty() {
        return Err(FilterError::Syntax);
    }
    tuples
        .into_iter()
        .map(|tuple| {
            let ordinates = tuple
                .split(coordinate_separator)
                .map(|value| value.parse::<f64>().map_err(|_| FilterError::Syntax))
                .collect::<Result<Vec<_>, _>>()?;
            if !matches!(ordinates.len(), 2 | 3) || ordinates.iter().any(|value| !value.is_finite())
            {
                return Err(FilterError::Syntax);
            }
            Ok(tastegeo_geometry::Coordinate {
                x: ordinates[0],
                y: ordinates[1],
                z: ordinates.get(2).copied(),
            })
        })
        .collect()
}

fn xml_coordinate_list(
    input: &str,
    dimension: usize,
) -> Result<Vec<tastegeo_geometry::Coordinate>, FilterError> {
    let values = input
        .split_whitespace()
        .map(|value| value.parse::<f64>().map_err(|_| FilterError::Syntax))
        .collect::<Result<Vec<_>, _>>()?;
    if !matches!(dimension, 2 | 3)
        || values.is_empty()
        || !values.len().is_multiple_of(dimension)
        || values.iter().any(|value| !value.is_finite())
    {
        return Err(FilterError::Syntax);
    }
    Ok(values
        .chunks_exact(dimension)
        .map(|value| tastegeo_geometry::Coordinate {
            x: value[0],
            y: value[1],
            z: value.get(2).copied(),
        })
        .collect())
}

fn xml_comparison(node: &XmlNode) -> Result<Expression, FilterError> {
    if node.children.len() != 2 {
        return Err(FilterError::Syntax);
    }
    let operator = match node.name.as_str() {
        "PropertyIsEqualTo" => ComparisonOperator::Equal,
        "PropertyIsNotEqualTo" => ComparisonOperator::NotEqual,
        "PropertyIsLessThan" => ComparisonOperator::Less,
        "PropertyIsLessThanOrEqualTo" => ComparisonOperator::LessOrEqual,
        "PropertyIsGreaterThan" => ComparisonOperator::Greater,
        "PropertyIsGreaterThanOrEqualTo" => ComparisonOperator::GreaterOrEqual,
        _ => return Err(FilterError::Unsupported),
    };
    let left_is_property = matches!(
        node.children[0].name.as_str(),
        "ValueReference" | "PropertyName"
    );
    let right_is_property = matches!(
        node.children[1].name.as_str(),
        "ValueReference" | "PropertyName"
    );
    if left_is_property && right_is_property {
        return Ok(Expression::PropertyCompare {
            left: xml_property(&node.children[0])?,
            operator,
            right: xml_property(&node.children[1])?,
        });
    }
    if right_is_property && node.children[0].name == "Literal" {
        return Ok(Expression::Compare {
            property: xml_property(&node.children[1])?,
            operator: reverse_comparison_operator(operator),
            literal: xml_literal(&node.children[0])?,
        });
    }
    if matches!(
        node.children[0].name.as_str(),
        "Add" | "Sub" | "Mul" | "Div"
    ) {
        let arithmetic = &node.children[0];
        if arithmetic.children.len() != 2 {
            return Err(FilterError::Syntax);
        }
        return Ok(Expression::ArithmeticCompare {
            property: xml_property(&arithmetic.children[0])?,
            arithmetic: match arithmetic.name.as_str() {
                "Add" => ArithmeticOperator::Add,
                "Sub" => ArithmeticOperator::Subtract,
                "Mul" => ArithmeticOperator::Multiply,
                "Div" => ArithmeticOperator::Divide,
                _ => return Err(FilterError::Unsupported),
            },
            operand: xml_numeric_literal(&arithmetic.children[1])?,
            comparison: operator,
            target: xml_numeric_literal(&node.children[1])?,
        });
    }
    if node.children[0].name == "Function" {
        let function = &node.children[0];
        if function.attributes.len() != 1
            || function.children.len() != 1
            || !function.text.is_empty()
        {
            return Err(FilterError::Syntax);
        }
        let function = match function.attributes.get("name").map(String::as_str) {
            Some("strToLowerCase") => StringFunctionOperator::LowerCase,
            Some("strToUpperCase") => StringFunctionOperator::UpperCase,
            Some("strLength") => StringFunctionOperator::Length,
            Some(_) => return Err(FilterError::Unsupported),
            None => return Err(FilterError::Syntax),
        };
        let literal = xml_literal(&node.children[1])?;
        if matches!(function, StringFunctionOperator::Length)
            && !matches!(literal, LiteralValue::Int64(_))
        {
            return Err(FilterError::Type);
        }
        if !matches!(function, StringFunctionOperator::Length)
            && !matches!(literal, LiteralValue::String(_))
        {
            return Err(FilterError::Type);
        }
        return Ok(Expression::FunctionCompare {
            property: xml_property(function_node_child(&node.children[0])?)?,
            function,
            comparison: operator,
            literal,
        });
    }
    Ok(Expression::Compare {
        property: xml_property(&node.children[0])?,
        operator,
        literal: xml_literal(&node.children[1])?,
    })
}

const fn reverse_comparison_operator(operator: ComparisonOperator) -> ComparisonOperator {
    match operator {
        ComparisonOperator::Less => ComparisonOperator::Greater,
        ComparisonOperator::LessOrEqual => ComparisonOperator::GreaterOrEqual,
        ComparisonOperator::Greater => ComparisonOperator::Less,
        ComparisonOperator::GreaterOrEqual => ComparisonOperator::LessOrEqual,
        ComparisonOperator::Equal | ComparisonOperator::NotEqual => operator,
    }
}

fn function_node_child(node: &XmlNode) -> Result<&XmlNode, FilterError> {
    node.children.first().ok_or(FilterError::Syntax)
}

fn xml_numeric_literal(node: &XmlNode) -> Result<LiteralValue, FilterError> {
    match xml_literal(node)? {
        value @ (LiteralValue::Int64(_) | LiteralValue::Float64(_) | LiteralValue::Decimal(_)) => {
            Ok(value)
        }
        _ => Err(FilterError::Type),
    }
}

fn xml_between(node: &XmlNode) -> Result<Expression, FilterError> {
    if node.children.len() != 3 {
        return Err(FilterError::Syntax);
    }
    Ok(Expression::Between {
        property: xml_property(&node.children[0])?,
        lower: xml_boundary(&node.children[1], "LowerBoundary")?,
        upper: xml_boundary(&node.children[2], "UpperBoundary")?,
    })
}

fn xml_boundary(node: &XmlNode, expected: &str) -> Result<LiteralValue, FilterError> {
    if node.name != expected {
        return Err(FilterError::Syntax);
    }
    xml_literal(only_child(node)?)
}

fn xml_like(node: &XmlNode) -> Result<Expression, FilterError> {
    if node.children.len() != 2 {
        return Err(FilterError::Syntax);
    }
    let wildcard = one_character_attribute(node, "wildCard")?;
    let single = one_character_attribute(node, "singleChar")?;
    let escape = if node.attributes.contains_key("escapeChar") {
        one_character_attribute(node, "escapeChar")?
    } else {
        one_character_attribute(node, "escape")?
    };
    let raw = xml_literal_text(&node.children[1])?;
    let pattern = normalize_like_pattern(&raw, wildcard, single, escape)?;
    Ok(Expression::Like {
        property: xml_property(&node.children[0])?,
        pattern,
        case_sensitive: node
            .attributes
            .get("matchCase")
            .is_none_or(|value| !value.eq_ignore_ascii_case("false")),
    })
}

fn one_character_attribute(node: &XmlNode, name: &str) -> Result<char, FilterError> {
    let value = node.attributes.get(name).ok_or(FilterError::Syntax)?;
    let mut characters = value.chars();
    let value = characters.next().ok_or(FilterError::Syntax)?;
    if characters.next().is_some() {
        Err(FilterError::Syntax)
    } else {
        Ok(value)
    }
}

fn normalize_like_pattern(
    input: &str,
    wildcard: char,
    single: char,
    escape: char,
) -> Result<String, FilterError> {
    let mut output = String::new();
    let mut escaped = false;
    for character in input.chars() {
        if escaped {
            if matches!(character, '%' | '_' | '\\') {
                output.push('\\');
            }
            output.push(character);
            escaped = false;
        } else if character == escape {
            escaped = true;
        } else if character == wildcard {
            output.push('%');
        } else if character == single {
            output.push('_');
        } else {
            if matches!(character, '%' | '_' | '\\') {
                output.push('\\');
            }
            output.push(character);
        }
    }
    if escaped {
        Err(FilterError::Syntax)
    } else {
        Ok(output)
    }
}

fn xml_bbox(node: &XmlNode) -> Result<Expression, FilterError> {
    if !matches!(node.children.len(), 1 | 2) {
        return Err(FilterError::Syntax);
    }
    let (property, envelope) = if node.children.len() == 1 {
        (String::new(), &node.children[0])
    } else {
        (xml_property(&node.children[0])?, &node.children[1])
    };
    let (envelope, crs) = gml_axis::normalized(envelope)?;
    let (lower, upper) = match envelope.name.as_str() {
        "Envelope" if envelope.children.len() == 2 => (
            xml_corner(&envelope.children[0], "lowerCorner")?,
            xml_corner(&envelope.children[1], "upperCorner")?,
        ),
        "Box" if envelope.children.len() == 1 => {
            let coordinates = xml_gml2_coordinates(&envelope.children[0])?;
            if coordinates.len() != 2 {
                return Err(FilterError::Syntax);
            }
            (
                (coordinates[0].x, coordinates[0].y),
                (coordinates[1].x, coordinates[1].y),
            )
        }
        _ => return Err(FilterError::Syntax),
    };
    Ok(Expression::Bbox {
        property,
        envelope: Envelope::new(lower.0, lower.1, upper.0, upper.1),
        crs,
    })
}

fn xml_corner(node: &XmlNode, expected: &str) -> Result<(f64, f64), FilterError> {
    if node.name != expected {
        return Err(FilterError::Syntax);
    }
    let values = node
        .text
        .split_whitespace()
        .map(|value| value.parse::<f64>().map_err(|_| FilterError::Syntax))
        .collect::<Result<Vec<_>, _>>()?;
    if values.len() == 2 && values.iter().all(|value| value.is_finite()) {
        Ok((values[0], values[1]))
    } else {
        Err(FilterError::Syntax)
    }
}

fn xml_property(node: &XmlNode) -> Result<String, FilterError> {
    if matches!(node.name.as_str(), "ValueReference" | "PropertyName")
        && !node.text.is_empty()
        && node.children.is_empty()
    {
        if let Some(namespace) = &node.text_qname_namespace {
            let (_, local_name) = node.text.split_once(':').ok_or(FilterError::Syntax)?;
            if local_name.is_empty() || local_name.contains([':', '/', '{', '}']) {
                return Err(FilterError::Syntax);
            }
            Ok(format!("{{{namespace}}}{local_name}"))
        } else {
            Ok(node.text.clone())
        }
    } else {
        Err(FilterError::Syntax)
    }
}

fn xml_literal(node: &XmlNode) -> Result<LiteralValue, FilterError> {
    let text = xml_literal_text(node)?;
    if text.eq_ignore_ascii_case("true") {
        Ok(LiteralValue::Boolean(true))
    } else if text.eq_ignore_ascii_case("false") {
        Ok(LiteralValue::Boolean(false))
    } else if let Ok(value) = text.parse::<i64>() {
        Ok(LiteralValue::Int64(value))
    } else if text.parse::<f64>().is_ok() {
        numeric_literal_text(&text)
    } else {
        Ok(LiteralValue::String(text))
    }
}

fn numeric_literal_text(text: &str) -> Result<LiteralValue, FilterError> {
    if let Ok(integer) = text.parse::<i64>() {
        return Ok(LiteralValue::Int64(integer));
    }
    let exact = text
        .parse::<tastegeo_datastore_api::Decimal>()
        .map_err(|_| FilterError::Syntax)?;
    if let Ok(number) = text.parse::<f64>()
        && number.is_finite()
        && number
            .to_string()
            .parse::<tastegeo_datastore_api::Decimal>()
            .ok()
            .as_ref()
            == Some(&exact)
    {
        Ok(LiteralValue::Float64(number))
    } else {
        Ok(LiteralValue::Decimal(exact))
    }
}

fn xml_literal_text(node: &XmlNode) -> Result<String, FilterError> {
    if node.name == "Literal" && node.children.is_empty() {
        Ok(node.text.clone())
    } else {
        Err(FilterError::Syntax)
    }
}

fn only_child(node: &XmlNode) -> Result<&XmlNode, FilterError> {
    if node.children.len() == 1 {
        Ok(&node.children[0])
    } else {
        Err(FilterError::Syntax)
    }
}

/// Type-checks and lowers a parsed filter into the datastore predicate contract.
///
/// # Errors
///
/// Returns an error for unknown properties, incompatible literals, missing CRS, or invalid BBOX.
pub fn lower(expression: &Expression, schema: &FeatureType) -> Result<Predicate, FilterError> {
    let predicate = lower_inner(expression, schema)?;
    let query = Query {
        type_name: schema.name.clone(),
        properties: None,
        predicate: Some(predicate.clone()),
        bbox: None,
        sort: Vec::<SortBy>::new(),
        offset: 0,
        limit: None,
    };
    query.validate(schema).map_err(FilterError::from_store)?;
    Ok(predicate)
}

/// Evaluates the supported filter profile against one schema-conforming feature.
///
/// This is the fallback path for stores that do not advertise filter pushdown. It uses the same
/// schema validation and null/string/spatial semantics as lowering.
///
/// # Errors
///
/// Returns a type error for an invalid expression, missing value, or incompatible feature value.
pub fn evaluate(
    expression: &Expression,
    feature: &Feature,
    schema: &FeatureType,
) -> Result<bool, FilterError> {
    let predicate = lower(expression, schema)?;
    tastegeo_datastore_api::evaluate_predicate(&predicate, feature, schema)
        .map_err(FilterError::from_store)
}

#[allow(clippy::too_many_lines)]
fn lower_inner(expression: &Expression, schema: &FeatureType) -> Result<Predicate, FilterError> {
    Ok(match expression {
        Expression::ResourceId(resource_id) => Predicate::ResourceId(resource_id.clone()),
        Expression::Compare {
            property,
            operator,
            literal,
        } => Predicate::Compare {
            property: property.clone(),
            operator: match operator {
                ComparisonOperator::Equal => Comparison::Equal,
                ComparisonOperator::NotEqual => Comparison::NotEqual,
                ComparisonOperator::Less => Comparison::Less,
                ComparisonOperator::LessOrEqual => Comparison::LessOrEqual,
                ComparisonOperator::Greater => Comparison::Greater,
                ComparisonOperator::GreaterOrEqual => Comparison::GreaterOrEqual,
            },
            literal: lower_comparison_literal(property, literal, schema)?,
        },
        Expression::PropertyCompare { .. }
        | Expression::SpatialJoin { .. }
        | Expression::TemporalJoin { .. } => {
            return Err(FilterError::Unsupported);
        }
        Expression::ArithmeticCompare {
            property,
            arithmetic,
            operand,
            comparison,
            target,
        } => Predicate::ArithmeticCompare {
            property: property.clone(),
            arithmetic: match arithmetic {
                ArithmeticOperator::Add => Arithmetic::Add,
                ArithmeticOperator::Subtract => Arithmetic::Subtract,
                ArithmeticOperator::Multiply => Arithmetic::Multiply,
                ArithmeticOperator::Divide => Arithmetic::Divide,
            },
            operand: lower_literal(operand),
            comparison: lower_comparison(*comparison),
            target: lower_literal(target),
        },
        Expression::FunctionCompare {
            property,
            function,
            comparison,
            literal,
        } => Predicate::FunctionCompare {
            property: property.clone(),
            function: match function {
                StringFunctionOperator::LowerCase => StringFunction::LowerCase,
                StringFunctionOperator::UpperCase => StringFunction::UpperCase,
                StringFunctionOperator::Length => StringFunction::Length,
            },
            comparison: lower_comparison(*comparison),
            literal: lower_literal(literal),
        },
        Expression::Between {
            property,
            lower,
            upper,
        } => Predicate::Between {
            property: property.clone(),
            lower: lower_literal(lower),
            upper: lower_literal(upper),
        },
        Expression::Like {
            property,
            pattern,
            case_sensitive,
        } => Predicate::Like {
            property: property.clone(),
            pattern: pattern.clone(),
            case_sensitive: *case_sensitive,
        },
        Expression::IsNull { property } => Predicate::IsNull {
            property: property.clone(),
        },
        Expression::In { property, values } => Predicate::Or(
            values
                .iter()
                .map(|literal| Predicate::Compare {
                    property: property.clone(),
                    operator: Comparison::Equal,
                    literal: lower_literal(literal),
                })
                .collect(),
        ),
        Expression::Bbox {
            property,
            envelope,
            crs,
        } => {
            let crs = crs.or(schema.crs).ok_or(FilterError::Type)?;
            if property.is_empty() {
                let geometry_properties = schema
                    .attributes
                    .iter()
                    .filter(|attribute| {
                        matches!(
                            attribute.data_type,
                            DataType::Geometry | DataType::Geography
                        )
                    })
                    .map(|attribute| attribute.name.clone())
                    .collect::<Vec<_>>();
                match geometry_properties.as_slice() {
                    [] => return Err(FilterError::Type),
                    [property] => Predicate::Bbox {
                        property: property.clone(),
                        envelope: *envelope,
                        crs,
                    },
                    _ => Predicate::Or(
                        geometry_properties
                            .into_iter()
                            .map(|property| Predicate::Bbox {
                                property,
                                envelope: *envelope,
                                crs,
                            })
                            .collect(),
                    ),
                }
            } else {
                Predicate::Bbox {
                    property: property.clone(),
                    envelope: *envelope,
                    crs,
                }
            }
        }
        Expression::Spatial {
            property,
            operator,
            geometry,
            crs,
        } => Predicate::Spatial {
            property: property.clone(),
            relation: match operator {
                SpatialOperator::Intersects => SpatialRelation::Intersects,
                SpatialOperator::Disjoint => SpatialRelation::Disjoint,
                SpatialOperator::Within => SpatialRelation::Within,
                SpatialOperator::Contains => SpatialRelation::Contains,
            },
            geometry: geometry.clone(),
            crs: crs.or(schema.crs).ok_or(FilterError::Type)?,
        },
        Expression::Distance {
            property,
            operator,
            geometry,
            crs,
            distance,
            unit,
        } => Predicate::Distance {
            property: property.clone(),
            within: *operator == DistanceOperator::Within,
            geometry: geometry.clone(),
            crs: crs.or(schema.crs).ok_or(FilterError::Type)?,
            distance: *distance,
            unit: *unit,
        },
        Expression::And(children) => Predicate::And(
            children
                .iter()
                .map(|child| lower_inner(child, schema))
                .collect::<Result<_, _>>()?,
        ),
        Expression::Or(children) => Predicate::Or(
            children
                .iter()
                .map(|child| lower_inner(child, schema))
                .collect::<Result<_, _>>()?,
        ),
        Expression::Not(child) => Predicate::Not(Box::new(lower_inner(child, schema)?)),
        Expression::Include => Predicate::Include,
        Expression::Exclude => Predicate::Exclude,
    })
}

fn lower_literal(literal: &LiteralValue) -> Literal {
    match literal {
        LiteralValue::Boolean(value) => Literal::Boolean(*value),
        LiteralValue::Int64(value) => Literal::Int64(*value),
        LiteralValue::Float64(value) => Literal::Float64(*value),
        LiteralValue::Decimal(value) => Literal::Decimal(value.clone()),
        LiteralValue::String(value) | LiteralValue::Temporal(value) => {
            Literal::String(value.clone())
        }
    }
}

fn lower_comparison_literal(
    property: &str,
    literal: &LiteralValue,
    schema: &FeatureType,
) -> Result<Literal, FilterError> {
    let LiteralValue::Temporal(value) = literal else {
        return Ok(lower_literal(literal));
    };
    let data_type = schema
        .attributes
        .iter()
        .find(|attribute| attribute.name == property)
        .map(|attribute| attribute.data_type)
        .ok_or(FilterError::Type)?;
    let normalized = match (data_type, parse_temporal_position(value)) {
        (DataType::Date, Some(TemporalPosition::Date(value))) => value.to_string(),
        (DataType::Date, Some(TemporalPosition::DateTime(value))) => {
            DateTime::from_timestamp_micros(value)
                .ok_or(FilterError::Type)?
                .date_naive()
                .to_string()
        }
        (DataType::DateTime, Some(TemporalPosition::Date(value))) => {
            format!("{value}T00:00:00Z")
        }
        (DataType::DateTime, Some(TemporalPosition::DateTime(value))) => {
            DateTime::from_timestamp_micros(value)
                .ok_or(FilterError::Type)?
                .to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true)
        }
        _ => return Err(FilterError::Type),
    };
    Ok(Literal::String(normalized))
}

const fn lower_comparison(operator: ComparisonOperator) -> Comparison {
    match operator {
        ComparisonOperator::Equal => Comparison::Equal,
        ComparisonOperator::NotEqual => Comparison::NotEqual,
        ComparisonOperator::Less => Comparison::Less,
        ComparisonOperator::LessOrEqual => Comparison::LessOrEqual,
        ComparisonOperator::Greater => Comparison::Greater,
        ComparisonOperator::GreaterOrEqual => Comparison::GreaterOrEqual,
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Word(String),
    String(String),
    Number(String),
    Left,
    Right,
    Comma,
    Equal,
    NotEqual,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
    Plus,
    Minus,
    Star,
    Slash,
}

fn tokenize(input: &str, limits: FilterLimits) -> Result<Vec<Token>, FilterError> {
    let bytes = input.as_bytes();
    let mut position = 0;
    let mut tokens = Vec::new();
    while position < bytes.len() {
        if tokens.len() >= limits.max_tokens {
            return Err(FilterError::LimitExceeded);
        }
        let byte = bytes[position];
        if byte.is_ascii_whitespace() {
            position += 1;
            continue;
        }
        let single = match byte {
            b'(' => Some(Token::Left),
            b')' => Some(Token::Right),
            b',' => Some(Token::Comma),
            b'=' => Some(Token::Equal),
            b'+' => Some(Token::Plus),
            b'-' => Some(Token::Minus),
            b'*' => Some(Token::Star),
            b'/' => Some(Token::Slash),
            _ => None,
        };
        if let Some(token) = single {
            tokens.push(token);
            position += 1;
            continue;
        }
        if matches!(byte, b'<' | b'>' | b'!') {
            let (token, consumed) = match (byte, bytes.get(position + 1).copied()) {
                (b'<', Some(b'=')) => (Token::LessOrEqual, 2),
                (b'>', Some(b'=')) => (Token::GreaterOrEqual, 2),
                (b'<', Some(b'>')) | (b'!', Some(b'=')) => (Token::NotEqual, 2),
                (b'<', _) => (Token::Less, 1),
                (b'>', _) => (Token::Greater, 1),
                _ => return Err(FilterError::Syntax),
            };
            tokens.push(token);
            position += consumed;
            continue;
        }
        if byte == b'\'' {
            let (value, next) = quoted(input, position, b'\'', limits.max_literal_bytes)?;
            tokens.push(Token::String(value));
            position = next;
            continue;
        }
        if byte == b'"' {
            let (value, next) = quoted(input, position, b'"', 256)?;
            tokens.push(Token::Word(value));
            position = next;
            continue;
        }
        let rest = input.get(position..).ok_or(FilterError::Syntax)?;
        if rest.starts_with(|first: char| first == '_' || first.is_alphabetic()) {
            let length = rest
                .find(|next: char| !(next.is_alphanumeric() || matches!(next, '_' | '.' | ':')))
                .unwrap_or(rest.len());
            tokens.push(Token::Word(rest[..length].to_owned()));
            position += length;
            continue;
        }
        if byte.is_ascii_digit() || byte == b'.' {
            let start = position;
            position += 1;
            let mut exponent = false;
            while position < bytes.len() {
                if bytes[position].is_ascii_digit() || bytes[position] == b'.' {
                    position += 1;
                } else if !exponent && matches!(bytes[position], b'e' | b'E') {
                    exponent = true;
                    position += 1;
                    if matches!(bytes.get(position), Some(b'+' | b'-')) {
                        position += 1;
                    }
                } else {
                    break;
                }
            }
            let number = input.get(start..position).ok_or(FilterError::Syntax)?;
            let parsed = number.parse::<f64>().map_err(|_| FilterError::Syntax)?;
            if !parsed.is_finite() {
                return Err(FilterError::Syntax);
            }
            tokens.push(Token::Number(number.to_owned()));
            continue;
        }
        return Err(FilterError::Syntax);
    }
    Ok(tokens)
}

fn quoted(
    input: &str,
    start: usize,
    delimiter: u8,
    max_bytes: usize,
) -> Result<(String, usize), FilterError> {
    let bytes = input.as_bytes();
    let mut position = start + 1;
    let mut output = String::new();
    while position < bytes.len() {
        if bytes[position] == delimiter {
            if bytes.get(position + 1) == Some(&delimiter) {
                output.push(char::from(delimiter));
                position += 2;
            } else {
                return Ok((output, position + 1));
            }
        } else {
            let remainder = input.get(position..).ok_or(FilterError::Syntax)?;
            let character = remainder.chars().next().ok_or(FilterError::Syntax)?;
            output.push(character);
            position += character.len_utf8();
        }
        if output.len() > max_bytes {
            return Err(FilterError::LimitExceeded);
        }
    }
    Err(FilterError::Syntax)
}

struct Parser<'a> {
    tokens: &'a [Token],
    position: usize,
    nodes: usize,
    depth: usize,
    limits: FilterLimits,
    /// Spatial predicates standing in the tokens as placeholder words.
    spatial: &'a [Expression],
}

impl Parser<'_> {
    fn parse_or(&mut self) -> Result<Expression, FilterError> {
        let mut children = vec![self.parse_and()?];
        while self.consume_word("OR") {
            children.push(self.parse_and()?);
        }
        if children.len() == 1 {
            Ok(children.pop().expect("one child"))
        } else {
            self.node(Expression::Or(children))
        }
    }

    fn parse_and(&mut self) -> Result<Expression, FilterError> {
        let mut children = vec![self.parse_not()?];
        while self.consume_word("AND") {
            children.push(self.parse_not()?);
        }
        if children.len() == 1 {
            Ok(children.pop().expect("one child"))
        } else {
            self.node(Expression::And(children))
        }
    }

    fn parse_not(&mut self) -> Result<Expression, FilterError> {
        if self.consume_word("NOT") {
            self.enter()?;
            let child = self.parse_not()?;
            self.leave();
            self.node(Expression::Not(Box::new(child)))
        } else {
            self.parse_primary()
        }
    }

    fn parse_primary(&mut self) -> Result<Expression, FilterError> {
        if self.consume(&Token::Left) {
            self.enter()?;
            let expression = self.parse_or()?;
            self.expect(&Token::Right)?;
            self.leave();
            return Ok(expression);
        }
        if self.consume_word("INCLUDE") {
            return self.node(Expression::Include);
        }
        if self.consume_word("EXCLUDE") {
            return self.node(Expression::Exclude);
        }
        if self.peek_word("BBOX") {
            return self.parse_bbox();
        }
        if let Some(Token::Word(word)) = self.tokens.get(self.position)
            && let Some(index) = word
                .strip_prefix(SPATIAL_PLACEHOLDER)
                .and_then(|rest| rest.strip_suffix("__"))
                .and_then(|index| index.parse::<usize>().ok())
            && let Some(expression) = self.spatial.get(index)
        {
            self.position += 1;
            return self.node(expression.clone());
        }
        if matches!(self.tokens.get(self.position), Some(Token::Word(_)))
            && self.tokens.get(self.position + 1) == Some(&Token::Left)
        {
            return Err(FilterError::Unsupported);
        }
        self.parse_property_predicate()
    }

    fn parse_bbox(&mut self) -> Result<Expression, FilterError> {
        self.position += 1;
        self.expect(&Token::Left)?;
        let property = self.property()?;
        self.expect(&Token::Comma)?;
        let min_x = self.number()?;
        self.expect(&Token::Comma)?;
        let min_y = self.number()?;
        self.expect(&Token::Comma)?;
        let max_x = self.number()?;
        self.expect(&Token::Comma)?;
        let max_y = self.number()?;
        let (crs, axis) = if self.consume(&Token::Comma) {
            let value = match self.next().ok_or(FilterError::Syntax)? {
                Token::String(value) | Token::Word(value) => value.clone(),
                _ => return Err(FilterError::Syntax),
            };
            let (crs, axis) = tastegeo_crs::parse_ogc_crs(&value).map_err(|_| FilterError::Type)?;
            (Some(crs), axis)
        } else {
            (None, tastegeo_crs::AxisOrder::EastNorth)
        };
        self.expect(&Token::Right)?;
        self.node(Expression::Bbox {
            property,
            envelope: if axis == tastegeo_crs::AxisOrder::NorthEast {
                Envelope::new(min_y, min_x, max_y, max_x)
            } else {
                Envelope::new(min_x, min_y, max_x, max_y)
            },
            crs,
        })
    }

    fn parse_property_predicate(&mut self) -> Result<Expression, FilterError> {
        let property = self.property()?;
        if let Some(arithmetic) = self.arithmetic_operator() {
            let operand = self.numeric_literal()?;
            let comparison = self.comparison_operator()?;
            let target = self.numeric_literal()?;
            return self.node(Expression::ArithmeticCompare {
                property,
                arithmetic,
                operand,
                comparison,
                target,
            });
        }
        if self.consume_word("IS") {
            let negated = self.consume_word("NOT");
            self.expect_word("NULL")?;
            let expression = self.node(Expression::IsNull { property })?;
            return if negated {
                self.node(Expression::Not(Box::new(expression)))
            } else {
                Ok(expression)
            };
        }
        let negated = self.consume_word("NOT");
        let expression = if self.consume_word("BETWEEN") {
            let lower = self.literal()?;
            self.expect_word("AND")?;
            let upper = self.literal()?;
            self.node(Expression::Between {
                property,
                lower,
                upper,
            })?
        } else if self.consume_word("LIKE") || self.consume_word("ILIKE") {
            let case_sensitive = self.tokens[self.position - 1] == Token::Word("LIKE".to_owned());
            let Token::String(pattern) = self.next().ok_or(FilterError::Syntax)? else {
                return Err(FilterError::Syntax);
            };
            let pattern = pattern.clone();
            self.node(Expression::Like {
                property,
                pattern,
                case_sensitive,
            })?
        } else if self.consume_word("IN") {
            self.expect(&Token::Left)?;
            let mut values = vec![self.literal()?];
            while self.consume(&Token::Comma) {
                if values.len() >= self.limits.max_in_values {
                    return Err(FilterError::LimitExceeded);
                }
                values.push(self.literal()?);
            }
            self.expect(&Token::Right)?;
            self.node(Expression::In { property, values })?
        } else {
            if negated {
                return Err(FilterError::Syntax);
            }
            let operator = self.comparison_operator()?;
            let literal = self.literal()?;
            return self.node(Expression::Compare {
                property,
                operator,
                literal,
            });
        };
        if negated {
            self.node(Expression::Not(Box::new(expression)))
        } else {
            Ok(expression)
        }
    }

    fn literal(&mut self) -> Result<LiteralValue, FilterError> {
        let sign = if self.consume(&Token::Minus) {
            Some(true)
        } else if self.consume(&Token::Plus) {
            Some(false)
        } else {
            None
        };
        let negative = sign == Some(true);
        let token = self.next().ok_or(FilterError::Syntax)?.clone();
        match token {
            Token::String(value) if sign.is_none() => Ok(LiteralValue::String(value)),
            Token::Number(value) => {
                // ECQL in the fixed GeoServer runtime uses Double for decimal
                // lexemes and Long for integer lexemes. Preserve that parser
                // contract independently of exact database attribute values.
                if value.contains(['.', 'e', 'E']) {
                    let mut value = value.parse::<f64>().map_err(|_| FilterError::Syntax)?;
                    if negative {
                        value = -value;
                    }
                    if value.is_finite() {
                        Ok(LiteralValue::Float64(value))
                    } else {
                        Err(FilterError::Syntax)
                    }
                } else {
                    let value = value.parse::<i64>().map_err(|_| FilterError::Syntax)?;
                    Ok(LiteralValue::Int64(if negative {
                        value.checked_neg().ok_or(FilterError::Syntax)?
                    } else {
                        value
                    }))
                }
            }
            Token::Word(value) if sign.is_none() && value.eq_ignore_ascii_case("TRUE") => {
                Ok(LiteralValue::Boolean(true))
            }
            Token::Word(value) if sign.is_none() && value.eq_ignore_ascii_case("FALSE") => {
                Ok(LiteralValue::Boolean(false))
            }
            Token::Word(kind)
                if sign.is_none()
                    && (kind.eq_ignore_ascii_case("DATE")
                        || kind.eq_ignore_ascii_case("TIMESTAMP")) =>
            {
                let Token::String(value) = self.next().ok_or(FilterError::Syntax)? else {
                    return Err(FilterError::Syntax);
                };
                let valid = if kind.eq_ignore_ascii_case("DATE") {
                    tastegeo_datastore_api::is_valid_date_literal(value)
                } else {
                    tastegeo_datastore_api::is_valid_datetime_literal(value)
                };
                if valid {
                    Ok(LiteralValue::String(value.clone()))
                } else {
                    Err(FilterError::Syntax)
                }
            }
            _ => Err(FilterError::Syntax),
        }
    }

    fn property(&mut self) -> Result<String, FilterError> {
        let Token::Word(value) = self.next().ok_or(FilterError::Syntax)? else {
            return Err(FilterError::Syntax);
        };
        if value.len() > 256 {
            Err(FilterError::LimitExceeded)
        } else {
            Ok(value.clone())
        }
    }

    fn number(&mut self) -> Result<f64, FilterError> {
        let negative = if self.consume(&Token::Minus) {
            true
        } else {
            self.consume(&Token::Plus);
            false
        };
        let Token::Number(value) = self.next().ok_or(FilterError::Syntax)? else {
            return Err(FilterError::Syntax);
        };
        let mut value = value.parse::<f64>().map_err(|_| FilterError::Syntax)?;
        if negative {
            value = -value;
        }
        if value.is_finite() {
            Ok(value)
        } else {
            Err(FilterError::Syntax)
        }
    }

    fn numeric_literal(&mut self) -> Result<LiteralValue, FilterError> {
        match self.literal()? {
            value @ (LiteralValue::Int64(_)
            | LiteralValue::Float64(_)
            | LiteralValue::Decimal(_)) => Ok(value),
            _ => Err(FilterError::Type),
        }
    }

    fn arithmetic_operator(&mut self) -> Option<ArithmeticOperator> {
        let value = match self.tokens.get(self.position)? {
            Token::Plus => ArithmeticOperator::Add,
            Token::Minus => ArithmeticOperator::Subtract,
            Token::Star => ArithmeticOperator::Multiply,
            Token::Slash => ArithmeticOperator::Divide,
            _ => return None,
        };
        self.position += 1;
        Some(value)
    }

    fn comparison_operator(&mut self) -> Result<ComparisonOperator, FilterError> {
        match self.next().ok_or(FilterError::Syntax)? {
            Token::Equal => Ok(ComparisonOperator::Equal),
            Token::NotEqual => Ok(ComparisonOperator::NotEqual),
            Token::Less => Ok(ComparisonOperator::Less),
            Token::LessOrEqual => Ok(ComparisonOperator::LessOrEqual),
            Token::Greater => Ok(ComparisonOperator::Greater),
            Token::GreaterOrEqual => Ok(ComparisonOperator::GreaterOrEqual),
            _ => Err(FilterError::Syntax),
        }
    }

    fn node(&mut self, expression: Expression) -> Result<Expression, FilterError> {
        self.nodes += 1;
        if self.nodes > self.limits.max_nodes {
            Err(FilterError::LimitExceeded)
        } else {
            Ok(expression)
        }
    }

    fn enter(&mut self) -> Result<(), FilterError> {
        self.depth += 1;
        if self.depth > self.limits.max_depth {
            Err(FilterError::LimitExceeded)
        } else {
            Ok(())
        }
    }

    fn leave(&mut self) {
        self.depth -= 1;
    }

    fn peek_word(&self, expected: &str) -> bool {
        matches!(self.tokens.get(self.position), Some(Token::Word(value)) if value.eq_ignore_ascii_case(expected))
    }

    fn consume_word(&mut self, expected: &str) -> bool {
        if self.peek_word(expected) {
            self.position += 1;
            true
        } else {
            false
        }
    }

    fn expect_word(&mut self, expected: &str) -> Result<(), FilterError> {
        if self.consume_word(expected) {
            Ok(())
        } else {
            Err(FilterError::Syntax)
        }
    }

    fn consume(&mut self, expected: &Token) -> bool {
        if self.tokens.get(self.position) == Some(expected) {
            self.position += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, expected: &Token) -> Result<(), FilterError> {
        if self.consume(expected) {
            Ok(())
        } else {
            Err(FilterError::Syntax)
        }
    }

    fn next(&mut self) -> Option<&Token> {
        let token = self.tokens.get(self.position);
        self.position += usize::from(token.is_some());
        token
    }
}

#[derive(Debug, Clone, Copy, Error, PartialEq, Eq)]
pub enum FilterError {
    #[error("filter syntax is invalid")]
    Syntax,
    #[error("filter operation is unsupported")]
    Unsupported,
    #[error("filter does not match the feature schema")]
    Type,
    #[error("filter exceeds a configured resource limit")]
    LimitExceeded,
    #[error("filter XML contains a prohibited construct")]
    Security,
}

impl FilterError {
    const fn from_store(_error: StoreError) -> Self {
        Self::Type
    }
}

#[cfg(test)]
mod tests {
    use tastegeo_datastore_api::{AttributeDescriptor, DataType, Value};
    use tastegeo_store_postgis::{Relation, plan_query};

    use super::*;

    fn schema() -> FeatureType {
        FeatureType {
            name: "roads".to_owned(),
            attributes: vec![
                AttributeDescriptor {
                    name: "name".to_owned(),
                    data_type: DataType::String,
                    nullable: false,
                    write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
                },
                AttributeDescriptor {
                    name: "lanes".to_owned(),
                    data_type: DataType::Int32,
                    nullable: true,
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

    #[test]
    fn reads_property_names_of_any_script() {
        let limits = FilterLimits::default();
        let plain = parse_cql("도로명 LIKE '세종%' AND 차로수 >= 3", limits).unwrap();
        assert_eq!(
            plain,
            parse_cql("\"도로명\" LIKE '세종%' AND \"차로수\" >= 3", limits).unwrap()
        );
        assert!(parse_cql("INTERSECTS(도형, POINT(1 2)) AND 차로수 > 2", limits).is_ok());
        assert!(parse_cql("도로명 '세종'", limits).is_err());
    }

    #[test]
    fn parses_precedence_between_null_and_escaped_literal() {
        let expression = parse_cql(
            "name = 'O''Brien' OR lanes BETWEEN 2 AND 4 AND lanes IS NOT NULL",
            FilterLimits::default(),
        )
        .unwrap();
        let Expression::Or(children) = expression else {
            panic!("OR expected");
        };
        assert_eq!(children.len(), 2);
        let Expression::Compare { literal, .. } = &children[0] else {
            panic!("comparison expected");
        };
        assert_eq!(literal, &LiteralValue::String("O'Brien".to_owned()));
        assert!(lower(&Expression::Or(children), &schema()).is_ok());
    }

    #[test]
    fn parses_bbox_ilike_in_and_include_exclude() {
        for input in [
            "BBOX(geom, 0, 1, 2, 3, 'EPSG:4326')",
            "name ILIKE 'main%'",
            "lanes IN (1, 2, 3)",
            "INCLUDE OR EXCLUDE",
        ] {
            let expression = parse_cql(input, FilterLimits::default()).unwrap();
            assert!(lower(&expression, &schema()).is_ok());
        }
    }

    #[test]
    fn rejects_unknown_property_type_mismatch_and_reversed_bbox() {
        for input in [
            "missing = 1",
            "lanes = 'two'",
            "BBOX(geom, 2, 0, 1, 1)",
            "name BETWEEN 1 AND 2",
        ] {
            let expression = parse_cql(input, FilterLimits::default()).unwrap();
            assert_eq!(lower(&expression, &schema()), Err(FilterError::Type));
        }
    }

    #[test]
    fn enforces_token_depth_node_literal_and_in_limits() {
        let limits = FilterLimits {
            max_tokens: 3,
            ..FilterLimits::default()
        };
        assert_eq!(
            parse_cql("name = 'a' AND lanes = 1", limits),
            Err(FilterError::LimitExceeded)
        );

        let limits = FilterLimits {
            max_depth: 1,
            ..FilterLimits::default()
        };
        assert_eq!(
            parse_cql("((name = 'a'))", limits),
            Err(FilterError::LimitExceeded)
        );

        let limits = FilterLimits {
            max_literal_bytes: 2,
            ..FilterLimits::default()
        };
        assert_eq!(
            parse_cql("name = 'long'", limits),
            Err(FilterError::LimitExceeded)
        );

        let limits = FilterLimits {
            max_in_values: 2,
            ..FilterLimits::default()
        };
        assert_eq!(
            parse_cql("lanes IN (1, 2, 3)", limits),
            Err(FilterError::LimitExceeded)
        );
    }

    #[test]
    fn injection_text_remains_a_literal_and_trailing_syntax_is_rejected() {
        let expression = parse_cql("name = 'x'' OR 1=1 --'", FilterLimits::default()).unwrap();
        let Predicate::Compare { literal, .. } = lower(&expression, &schema()).unwrap() else {
            panic!("comparison expected");
        };
        assert_eq!(literal, Literal::String("x' OR 1=1 --".to_owned()));
        let query = Query {
            type_name: "roads".to_owned(),
            properties: None,
            predicate: Some(Predicate::Compare {
                property: "name".to_owned(),
                operator: Comparison::Equal,
                literal,
            }),
            bbox: None,
            sort: Vec::new(),
            offset: 0,
            limit: None,
        };
        let plan = plan_query(
            &Relation::new("public", "roads", "name").unwrap(),
            &schema(),
            &query,
        )
        .unwrap();
        assert_eq!(plan.parameter_count(), 1);
        assert!(!plan.sql().contains("OR 1=1"));
        assert_eq!(
            parse_cql("name = 'x' garbage", FilterLimits::default()),
            Err(FilterError::Syntax)
        );
    }

    #[test]
    fn combines_spatial_predicates_with_other_conditions() {
        let parse = |text: &str| parse_cql(text, FilterLimits::default());
        let combined =
            parse("(A > 1) AND INTERSECTS(geom, SRID=4326;POLYGON((0 0,1 0,1 1,0 0)))").unwrap();
        let Expression::And(children) = combined else {
            panic!("an AND of two conditions");
        };
        assert!(
            matches!(children[1], Expression::Spatial { ref property, operator: SpatialOperator::Intersects, crs: Some(CrsId::Epsg(4326)), .. } if property == "geom")
        );
        assert!(matches!(
            parse("NOT WITHIN(geom, POINT(1 1)) OR name = 'INTERSECTS(x, POINT(1 1))'").unwrap(),
            Expression::Or(_)
        ));
        assert!(parse("CONTAINS (geom, POINT(1 1)) AND A = 1").is_ok());
        assert_eq!(
            parse("A = 1 AND INTERSECTS(geom, POINT(1 1)"),
            Err(FilterError::Syntax)
        );
    }

    #[test]
    fn reads_predefined_entities_in_literals_and_refuses_others() {
        let xml = br#"<Filter xmlns="http://www.opengis.net/fes/2.0"><PropertyIsEqualTo><ValueReference>name</ValueReference><Literal>Tom &amp; Jerry&apos;s &#45824;</Literal></PropertyIsEqualTo></Filter>"#;
        assert_eq!(
            parse_filter_xml(xml, FilterLimits::default()).unwrap(),
            Expression::Compare {
                property: "name".to_owned(),
                operator: ComparisonOperator::Equal,
                literal: LiteralValue::String("Tom & Jerry's 대".to_owned()),
            }
        );
        let custom = br#"<Filter xmlns="http://www.opengis.net/fes/2.0"><PropertyIsEqualTo><ValueReference>name</ValueReference><Literal>&secret;</Literal></PropertyIsEqualTo></Filter>"#;
        assert_eq!(
            parse_filter_xml(custom, FilterLimits::default()),
            Err(FilterError::Security)
        );
    }

    #[test]
    fn reverses_literal_first_fes_comparison_operands_without_changing_meaning() {
        let xml = br#"<Filter xmlns="http://www.opengis.net/fes/2.0"><PropertyIsLessThan matchAction="All" matchCase="true"><Literal>10</Literal><ValueReference>lanes</ValueReference></PropertyIsLessThan></Filter>"#;
        assert_eq!(
            parse_filter_xml(xml, FilterLimits::default()).unwrap(),
            Expression::Compare {
                property: "lanes".to_owned(),
                operator: ComparisonOperator::Greater,
                literal: LiteralValue::Int64(10),
            }
        );
    }

    #[test]
    fn preserves_locally_declared_value_reference_namespace() {
        let xml = br#"<Filter xmlns="http://www.opengis.net/fes/2.0"><PropertyIsGreaterThan><Literal>10</Literal><ValueReference xmlns:tns="urn:published">tns:height</ValueReference></PropertyIsGreaterThan></Filter>"#;
        let parsed = parse_filter_xml(xml, FilterLimits::default()).unwrap();
        assert!(matches!(
            parsed,
            Expression::Compare {
                ref property,
                operator: ComparisonOperator::Less,
                ..
            } if property == "{urn:published}height"
        ));
    }

    #[test]
    fn parses_fes_property_is_nil_as_nullable_property_predicate() {
        let xml = br#"<fes:Filter xmlns:fes="http://www.opengis.net/fes/2.0"><fes:PropertyIsNil><fes:ValueReference>identifier</fes:ValueReference></fes:PropertyIsNil></fes:Filter>"#;
        assert_eq!(
            parse_filter_xml(xml, FilterLimits::default()).unwrap(),
            Expression::IsNull {
                property: "identifier".to_owned(),
            }
        );
    }

    #[test]
    fn decimal_xml_precision_and_cql_numeric_types_follow_frozen_reference() {
        let cql = parse_cql("amount = 9007199254740993.0", FilterLimits::default()).unwrap();
        assert!(
            matches!(cql,Expression::Compare { literal:LiteralValue::Float64(value),.. } if value.to_bits() == 9_007_199_254_740_992.0_f64.to_bits())
        );
        assert!(parse_cql("amount = 18446744073709551617", FilterLimits::default()).is_err());
        assert!(parse_cql("amount = -9223372036854775808", FilterLimits::default()).is_err());
        let xml=br#"<fes:Filter xmlns:fes="http://www.opengis.net/fes/2.0"><fes:PropertyIsEqualTo><fes:ValueReference>amount</fes:ValueReference><fes:Literal>9007199254740993.0000000000000001</fes:Literal></fes:PropertyIsEqualTo></fes:Filter>"#;
        let expression = parse_filter_xml(xml, FilterLimits::default()).unwrap();
        let Expression::Compare {
            literal: LiteralValue::Decimal(value),
            ..
        } = expression
        else {
            panic!("expected exact FES decimal literal")
        };
        assert_eq!(value.to_string(), "9007199254740993.0000000000000001");
    }

    #[test]
    fn parses_namespaced_ogc_filter_xml_and_lowers_shared_ast() {
        let xml = br#"<fes:Filter xmlns:fes="http://www.opengis.net/fes/2.0" xmlns:gml="http://www.opengis.net/gml/3.2"><fes:And><fes:PropertyIsLike wildCard="*" singleChar="?" escapeChar="!" matchCase="false"><fes:ValueReference>name</fes:ValueReference><fes:Literal>Main*</fes:Literal></fes:PropertyIsLike><fes:BBOX><fes:ValueReference>geom</fes:ValueReference><gml:Envelope srsName="EPSG:4326"><gml:lowerCorner>0 1</gml:lowerCorner><gml:upperCorner>2 3</gml:upperCorner></gml:Envelope></fes:BBOX></fes:And></fes:Filter>"#;
        let expression = parse_filter_xml(xml, FilterLimits::default()).unwrap();
        let predicate = lower(&expression, &schema()).unwrap();
        let Predicate::And(children) = predicate else {
            panic!("AND expected");
        };
        assert_eq!(children.len(), 2);
        assert!(matches!(
            &children[0],
            Predicate::Like {
                pattern,
                case_sensitive: false,
                ..
            } if pattern == "Main%"
        ));

        let nonspecific = br#"<fes:Filter xmlns:fes="http://www.opengis.net/fes/2.0" xmlns:gml="http://www.opengis.net/gml/3.2"><fes:BBOX><gml:Envelope srsName="EPSG:4326"><gml:lowerCorner>0 1</gml:lowerCorner><gml:upperCorner>2 3</gml:upperCorner></gml:Envelope></fes:BBOX></fes:Filter>"#;
        assert!(matches!(
            lower(
                &parse_filter_xml(nonspecific, FilterLimits::default()).unwrap(),
                &schema()
            )
            .unwrap(),
            Predicate::Bbox { property, .. } if property == "geom"
        ));

        let mut aggregate_schema = schema();
        aggregate_schema.attributes.push(AttributeDescriptor {
            name: "secondary_geom".to_owned(),
            data_type: DataType::Geometry,
            nullable: true,
            write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
        });
        let Predicate::Or(predicates) = lower(
            &parse_filter_xml(nonspecific, FilterLimits::default()).unwrap(),
            &aggregate_schema,
        )
        .unwrap() else {
            panic!("a non-specific BBOX must test every spatial property");
        };
        assert_eq!(predicates.len(), 2);
        assert!(matches!(&predicates[0], Predicate::Bbox { property, .. } if property == "geom"));
        assert!(
            matches!(&predicates[1], Predicate::Bbox { property, .. } if property == "secondary_geom")
        );
    }

    #[test]
    fn parses_property_to_property_join_operands_without_single_feature_lowering() {
        let xml = br#"<fes:Filter xmlns:fes="http://www.opengis.net/fes/2.0"><fes:And><fes:PropertyIsEqualTo><fes:ValueReference>r/code</fes:ValueReference><fes:ValueReference>l/code</fes:ValueReference></fes:PropertyIsEqualTo><fes:Intersects><fes:ValueReference>r/geom</fes:ValueReference><fes:ValueReference>l/geom</fes:ValueReference></fes:Intersects><fes:TEquals><fes:ValueReference>r/opened</fes:ValueReference><fes:ValueReference>l/opened</fes:ValueReference></fes:TEquals></fes:And></fes:Filter>"#;
        let expression = parse_filter_xml(xml, FilterLimits::default()).unwrap();
        let Expression::And(children) = &expression else {
            panic!("AND expected");
        };
        assert!(matches!(
            &children[0],
            Expression::PropertyCompare { left, right, .. }
                if left == "r/code" && right == "l/code"
        ));
        assert!(matches!(
            &children[1],
            Expression::SpatialJoin { left, right, .. }
                if left == "r/geom" && right == "l/geom"
        ));
        assert!(matches!(
            &children[2],
            Expression::TemporalJoin { left, right, .. }
                if left == "r/opened" && right == "l/opened"
        ));
        assert_eq!(lower(&expression, &schema()), Err(FilterError::Unsupported));
    }

    #[test]
    fn parses_versioned_xml_feature_identities_and_evaluates_feature_identity() {
        let single = parse_filter_xml(
            br#"<fes:Filter xmlns:fes="http://www.opengis.net/fes/2.0"><fes:ResourceId rid="1"/></fes:Filter>"#,
            FilterLimits::default(),
        )
        .unwrap();
        assert_eq!(single, Expression::ResourceId("1".to_owned()));
        let mut feature = Feature {
            id: "1".to_owned(),
            values: BTreeMap::new(),
        };
        for attribute in &schema().attributes {
            feature.values.insert(attribute.name.clone(), Value::Null);
        }
        assert!(evaluate(&single, &feature, &schema()).unwrap());

        for versioned in [
            br#"<Filter><ResourceId rid="roads.1" previousRid="roads.0" version="LAST"/></Filter>"#.as_slice(),
            br#"<Filter><ResourceId rid="roads.1" version="3"/></Filter>"#.as_slice(),
            br#"<Filter><ResourceId rid="roads.1" startDate="2024-01-01T00:00:00Z" endDate="2024-02-01T00:00:00Z"/></Filter>"#.as_slice(),
        ] {
            assert_eq!(
                parse_filter_xml(versioned, FilterLimits::default()).unwrap(),
                Expression::ResourceId("roads.1".to_owned())
            );
        }

        let many = parse_filter_xml(
            br#"<ogc:Filter xmlns:ogc="http://www.opengis.net/ogc" xmlns:gml="http://www.opengis.net/gml"><ogc:FeatureId fid="roads.1"/><gml:GmlObjectId gml:id="roads.2"/></ogc:Filter>"#,
            FilterLimits::default(),
        )
        .unwrap();
        assert!(matches!(many, Expression::Or(children) if children.len() == 2));
        assert_eq!(
            parse_filter_xml(
                br#"<ogc:Filter xmlns:ogc="http://www.opengis.net/ogc" xmlns:gml="http://www.opengis.net/gml"><ogc:GmlObjectId gml:id="roads.2"/></ogc:Filter>"#,
                FilterLimits::default(),
            ),
            Ok(Expression::ResourceId("roads.2".to_owned()))
        );
        for invalid in [
            br#"<ogc:Filter xmlns:ogc="http://www.opengis.net/ogc"><ogc:GmlObjectId id="roads.1"/></ogc:Filter>"#.as_slice(),
            br#"<Filter><ResourceId rid="../secret"/></Filter>"#.as_slice(),
            br#"<Filter><FeatureId rid="roads.1"/></Filter>"#.as_slice(),
            br#"<Filter><GmlObjectId fid="roads.1"/></Filter>"#.as_slice(),
            br#"<Filter><FeatureId fid="roads.1" unexpected="x"/></Filter>"#.as_slice(),
            br#"<Filter xmlns:x="urn:ambiguous"><FeatureId fid="roads.1" x:fid="roads.2"/></Filter>"#.as_slice(),
            br#"<Filter><ResourceId rid="roads.1" version="0"/></Filter>"#.as_slice(),
            br#"<Filter><ResourceId rid="roads.1" version="LATEST"/></Filter>"#.as_slice(),
            br#"<Filter><ResourceId rid="roads.1" startDate="2024-01-01T00:00:00Z"/></Filter>"#.as_slice(),
            br#"<Filter><ResourceId rid="roads.1" startDate="2024-02-01T00:00:00Z" endDate="2024-01-01T00:00:00Z"/></Filter>"#.as_slice(),
            br#"<Filter><ResourceId rid="roads.1" version="LAST" startDate="2024-01-01T00:00:00Z" endDate="2024-02-01T00:00:00Z"/></Filter>"#.as_slice(),
            br#"<Filter><ResourceId rid="roads.1" unexpected="x"/></Filter>"#.as_slice(),
            br#"<Filter xmlns:x="urn:foreign"><ResourceId x:rid="roads.1"/></Filter>"#.as_slice(),
            br#"<ogc:Filter xmlns:ogc="http://www.opengis.net/ogc" xmlns:gml="http://www.opengis.net/gml" xmlns:x="urn:foreign"><gml:GmlObjectId x:id="roads.1"/></ogc:Filter>"#.as_slice(),
        ] {
            assert_eq!(
                parse_filter_xml(invalid, FilterLimits::default()),
                Err(FilterError::Syntax)
            );
        }
    }

    #[test]
    fn parses_distance_xml_and_applies_explicit_projected_units() {
        let xml = br#"<fes:Filter xmlns:fes="http://www.opengis.net/fes/2.0" xmlns:gml="http://www.opengis.net/gml/3.2"><fes:DWithin><fes:ValueReference>geom</fes:ValueReference><gml:Point srsName="EPSG:3857"><gml:pos>0 0</gml:pos></gml:Point><fes:Distance uom="km">1.5</fes:Distance></fes:DWithin></fes:Filter>"#;
        let expression = parse_filter_xml(xml, FilterLimits::default()).unwrap();
        let mut projected = schema();
        projected.crs = Some(CrsId::Epsg(3857));
        let feature = Feature {
            id: "roads.1".to_owned(),
            values: BTreeMap::from([
                ("name".to_owned(), Value::String("near".to_owned())),
                ("lanes".to_owned(), Value::Null),
                ("opened".to_owned(), Value::Null),
                ("observed_at".to_owned(), Value::Null),
                (
                    "geom".to_owned(),
                    Value::Geometry(Geometry::Point(Some(tastegeo_geometry::Coordinate::xy(
                        1_000.0, 0.0,
                    )))),
                ),
            ]),
        };
        assert_eq!(evaluate(&expression, &feature, &projected), Ok(true));

        let Predicate::Distance { distance, unit, .. } = lower(&expression, &projected).unwrap()
        else {
            panic!("distance predicate expected");
        };
        assert!((distance - 1.5).abs() < f64::EPSILON);
        assert_eq!(unit, DistanceUnit::Kilometre);

        let legacy_metres = br##"<ogc:Filter xmlns:ogc="http://www.opengis.net/ogc" xmlns:gml="http://www.opengis.net/gml"><ogc:DWithin><ogc:PropertyName>geom</ogc:PropertyName><gml:Point srsName="EPSG:3857"><gml:coordinates>0,0</gml:coordinates></gml:Point><ogc:Distance units="#metre">1000</ogc:Distance></ogc:DWithin></ogc:Filter>"##;
        assert_eq!(
            evaluate(
                &parse_filter_xml(legacy_metres, FilterLimits::default()).unwrap(),
                &feature,
                &projected
            ),
            Ok(true)
        );

        let beyond = br#"<Filter xmlns:gml="http://www.opengis.net/gml/3.2"><Beyond><PropertyName>geom</PropertyName><gml:Point srsName="EPSG:3857"><gml:pos>0 0</gml:pos></gml:Point><Distance units="m">500</Distance></Beyond></Filter>"#;
        assert_eq!(
            evaluate(
                &parse_filter_xml(beyond, FilterLimits::default()).unwrap(),
                &feature,
                &projected
            ),
            Ok(true)
        );
    }

    #[test]
    fn parses_wfs10_gml2_box_and_geometry_literals() {
        let bbox = br#"<ogc:Filter xmlns:ogc="http://www.opengis.net/ogc" xmlns:gml="http://www.opengis.net/gml"><ogc:BBOX><ogc:PropertyName>geom</ogc:PropertyName><gml:Box srsName="EPSG:32615"><gml:coordinates>0,1 2,3</gml:coordinates></gml:Box></ogc:BBOX></ogc:Filter>"#;
        assert!(matches!(
            parse_filter_xml(bbox, FilterLimits::default()).unwrap(),
            Expression::Bbox {
                envelope: Envelope {
                    min_x: 0.0,
                    min_y: 1.0,
                    max_x: 2.0,
                    max_y: 3.0
                },
                crs: Some(CrsId::Epsg(32615)),
                ..
            }
        ));

        let literals = [
            (
                "<gml:Point><gml:coordinates>1,2</gml:coordinates></gml:Point>",
                "Point",
            ),
            (
                "<gml:LineString><gml:coordinates>0,0 1,1</gml:coordinates></gml:LineString>",
                "LineString",
            ),
            (
                "<gml:Polygon><gml:outerBoundaryIs><gml:LinearRing><gml:coordinates>0,0 2,0 2,2 0,0</gml:coordinates></gml:LinearRing></gml:outerBoundaryIs></gml:Polygon>",
                "Polygon",
            ),
            (
                "<gml:MultiPoint><gml:pointMember><gml:Point><gml:coordinates>1,2</gml:coordinates></gml:Point></gml:pointMember></gml:MultiPoint>",
                "MultiPoint",
            ),
            (
                "<gml:MultiLineString><gml:lineStringMember><gml:LineString><gml:coordinates>0,0 1,1</gml:coordinates></gml:LineString></gml:lineStringMember></gml:MultiLineString>",
                "MultiLineString",
            ),
            (
                "<gml:MultiCurve><gml:curveMember><gml:LineString><gml:posList>0 0 1 1</gml:posList></gml:LineString></gml:curveMember></gml:MultiCurve>",
                "MultiLineString",
            ),
            (
                "<gml:MultiPolygon><gml:polygonMember><gml:Polygon><gml:outerBoundaryIs><gml:LinearRing><gml:coordinates>0,0 2,0 2,2 0,0</gml:coordinates></gml:LinearRing></gml:outerBoundaryIs></gml:Polygon></gml:polygonMember></gml:MultiPolygon>",
                "MultiPolygon",
            ),
            (
                "<gml:MultiSurface><gml:surfaceMember><gml:Polygon><gml:exterior><gml:LinearRing><gml:posList>0 0 2 0 2 2 0 0</gml:posList></gml:LinearRing></gml:exterior></gml:Polygon></gml:surfaceMember></gml:MultiSurface>",
                "MultiPolygon",
            ),
        ];
        for (literal, expected) in literals {
            let xml = format!(
                "<ogc:Filter xmlns:ogc=\"http://www.opengis.net/ogc\" xmlns:gml=\"http://www.opengis.net/gml\"><ogc:Intersects><ogc:PropertyName>geom</ogc:PropertyName>{literal}</ogc:Intersects></ogc:Filter>"
            );
            let Expression::Spatial { geometry, .. } =
                parse_filter_xml(xml.as_bytes(), FilterLimits::default()).unwrap()
            else {
                panic!("spatial expression expected");
            };
            let actual = match geometry {
                Geometry::Point(_) => "Point",
                Geometry::LineString(_) => "LineString",
                Geometry::Polygon(_) => "Polygon",
                Geometry::MultiPoint(_) => "MultiPoint",
                Geometry::MultiLineString(_) => "MultiLineString",
                Geometry::MultiPolygon(_) => "MultiPolygon",
                Geometry::GeometryCollection(_) => "GeometryCollection",
            };
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn distance_xml_rejects_ambiguous_or_unsafe_unit_semantics() {
        for xml in [
            br#"<Filter xmlns:gml="http://www.opengis.net/gml/3.2"><DWithin><PropertyName>geom</PropertyName><gml:Point srsName="EPSG:4326"><gml:pos>0 0</gml:pos></gml:Point><Distance uom="parsec">1</Distance></DWithin></Filter>"#.as_slice(),
            br#"<Filter xmlns:gml="http://www.opengis.net/gml/3.2"><DWithin><PropertyName>geom</PropertyName><gml:Point srsName="EPSG:4326"><gml:pos>0 0</gml:pos></gml:Point><Distance uom="m">-1</Distance></DWithin></Filter>"#.as_slice(),
            br#"<Filter xmlns:gml="http://www.opengis.net/gml/3.2"><DWithin><PropertyName>geom</PropertyName><gml:Point srsName="EPSG:4326"><gml:pos>0 0</gml:pos></gml:Point><Distance uom="m" units="m">1</Distance></DWithin></Filter>"#.as_slice(),
        ] {
            assert!(parse_filter_xml(xml, FilterLimits::default()).is_err());
        }

        let metres_on_degrees = br#"<Filter xmlns:gml="http://www.opengis.net/gml/3.2"><DWithin><PropertyName>geom</PropertyName><gml:Point srsName="EPSG:4326"><gml:pos>0 0</gml:pos></gml:Point><Distance uom="m">1</Distance></DWithin></Filter>"#;
        let expression = parse_filter_xml(metres_on_degrees, FilterLimits::default()).unwrap();
        assert_eq!(lower(&expression, &schema()), Err(FilterError::Type));
    }

    #[test]
    fn filter_xml_rejects_doctype_entity_and_resource_limits() {
        let attack = br#"<!DOCTYPE Filter [<!ENTITY x SYSTEM "file:///etc/passwd">]><Filter><PropertyIsEqualTo><ValueReference>name</ValueReference><Literal>&x;</Literal></PropertyIsEqualTo></Filter>"#;
        assert_eq!(
            parse_filter_xml(attack, FilterLimits::default()),
            Err(FilterError::Security)
        );
        let limits = FilterLimits {
            max_depth: 2,
            ..FilterLimits::default()
        };
        let deep = br"<Filter><And><And><Include/><Exclude/></And><Exclude/></And></Filter>";
        assert_eq!(
            parse_filter_xml(deep, limits),
            Err(FilterError::LimitExceeded)
        );
    }

    #[test]
    fn filter_xml_rejects_unknown_mixed_and_version_mismatched_namespaces() {
        let valid_default = br#"<Filter xmlns="http://www.opengis.net/fes/2.0"><PropertyIsEqualTo><ValueReference>name</ValueReference><Literal>Main</Literal></PropertyIsEqualTo></Filter>"#;
        assert!(parse_filter_xml(valid_default, FilterLimits::default()).is_ok());

        for invalid in [
            br#"<x:Filter xmlns:x="urn:foreign"><x:Include/></x:Filter>"#.as_slice(),
            br#"<fes:Filter xmlns:fes="http://www.opengis.net/fes/2.0" xmlns:x="urn:foreign"><x:Include/></fes:Filter>"#.as_slice(),
            br#"<fes:Filter xmlns:fes="http://www.opengis.net/fes/2.0"><fes:PropertyIsEqualTo><fes:PropertyName>name</fes:PropertyName><fes:Literal>Main</fes:Literal></fes:PropertyIsEqualTo></fes:Filter>"#.as_slice(),
            br#"<ogc:Filter xmlns:ogc="http://www.opengis.net/ogc"><ogc:ResourceId rid="roads.1"/></ogc:Filter>"#.as_slice(),
            br#"<fes:Filter xmlns:fes="http://www.opengis.net/fes/2.0" xmlns:gml="http://www.opengis.net/gml"><fes:BBOX><fes:ValueReference>geom</fes:ValueReference><gml:Envelope><gml:lowerCorner>0 0</gml:lowerCorner><gml:upperCorner>1 1</gml:upperCorner></gml:Envelope></fes:BBOX></fes:Filter>"#.as_slice(),
            br"<x:Filter><x:Include/></x:Filter>".as_slice(),
            br#"<fes:Filter xmlns:fes="http://www.opengis.net/fes/2.0" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:x="urn:foreign"><fes:BBOX><fes:ValueReference>geom</fes:ValueReference><gml:Envelope x:srsName="EPSG:4326"><gml:lowerCorner>0 0</gml:lowerCorner><gml:upperCorner>1 1</gml:upperCorner></gml:Envelope></fes:BBOX></fes:Filter>"#.as_slice(),
            br#"<fes:Filter xmlns:fes="http://www.opengis.net/fes/2.0" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:x="urn:foreign"><fes:DWithin><fes:ValueReference>geom</fes:ValueReference><gml:Point><gml:pos>0 0</gml:pos></gml:Point><fes:Distance x:uom="m">1</fes:Distance></fes:DWithin></fes:Filter>"#.as_slice(),
        ] {
            assert_eq!(
                parse_filter_xml(invalid, FilterLimits::default()),
                Err(FilterError::Syntax)
            );
        }

        assert_eq!(
            parse_gml_geometry(
                br#"<x:Point xmlns:x="urn:foreign"><x:pos>1 2</x:pos></x:Point>"#,
                FilterLimits::default()
            ),
            Err(FilterError::Syntax)
        );
    }

    #[test]
    fn unsupported_filter_operations_are_never_silently_ignored() {
        let xml = br#"<Filter xmlns="http://www.opengis.net/fes/2.0"><DWithin><ValueReference>geom</ValueReference><Literal>POINT (0 0)</Literal></DWithin></Filter>"#;
        assert!(parse_filter_xml(xml, FilterLimits::default()).is_err());
    }

    #[test]
    fn spatial_predicates_use_topology_not_only_envelopes() {
        let polygon = tastegeo_geometry::from_wkt(
            "POLYGON((0 0,10 0,10 10,0 10,0 0),(4 4,6 4,6 6,4 6,4 4))",
            GeometryLimits::default(),
        )
        .unwrap()
        .geometry;
        let feature = Feature {
            id: "area.1".to_owned(),
            values: BTreeMap::from([
                ("name".to_owned(), Value::String("area".to_owned())),
                ("lanes".to_owned(), Value::Null),
                ("opened".to_owned(), Value::Null),
                ("observed_at".to_owned(), Value::Null),
                ("geom".to_owned(), Value::Geometry(polygon)),
            ]),
        };
        for (input, expected) in [
            ("INTERSECTS(geom, SRID=4326;POINT(1 1))", true),
            ("INTERSECTS(geom, SRID=4326;POINT(5 5))", false),
            ("CONTAINS(geom, SRID=4326;POINT(1 1))", true),
            (
                "WITHIN(geom, SRID=4326;POLYGON((-1 -1,11 -1,11 11,-1 11,-1 -1)))",
                true,
            ),
            ("DISJOINT(geom, SRID=4326;POINT(20 20))", true),
            ("DWITHIN(geom, SRID=4326;POINT(12 5), 3, degrees)", true),
            ("DWITHIN(geom, SRID=4326;POINT(12 5), 1, degrees)", false),
            ("BEYOND(geom, SRID=4326;POINT(12 5), 1, degrees)", true),
            (
                "dwithin(geom, SRID=4326;POINT(12 5), 3, degrees) AND name = 'area'",
                true,
            ),
        ] {
            let expression = parse_cql(input, FilterLimits::default()).unwrap();
            assert_eq!(evaluate(&expression, &feature, &schema()), Ok(expected));
        }

        assert!(matches!(
            parse_cql("DWITHIN(geom, POINT(1 2), 2.5, kilometers)", FilterLimits::default()),
            Ok(Expression::Distance { operator: DistanceOperator::Within, distance, unit: DistanceUnit::Kilometre, crs: None, .. }) if (distance - 2.5).abs() < f64::EPSILON
        ));
        for wrong in [
            "DWITHIN(geom, POINT(1 2), 10)",
            "DWITHIN(geom, POINT(1 2), -1, meters)",
            "DWITHIN(geom, POINT(1 2), ten, meters)",
            "DWITHIN(geom, POINT(1 2), 10, parsecs)",
            "BEYOND(geom, POINT(1 2), 10, meters, 1)",
            "INTERSECTS(geom, POINT(1 2), 10)",
        ] {
            assert_eq!(
                parse_cql(wrong, FilterLimits::default()),
                Err(FilterError::Syntax),
                "{wrong}"
            );
        }

        let xml = br#"<fes:Filter xmlns:fes="http://www.opengis.net/fes/2.0" xmlns:gml="http://www.opengis.net/gml/3.2"><fes:Intersects><fes:ValueReference>geom</fes:ValueReference><gml:Point srsName="EPSG:4326"><gml:pos>1 1</gml:pos></gml:Point></fes:Intersects></fes:Filter>"#;
        let expression = parse_filter_xml(xml, FilterLimits::default()).unwrap();
        assert_eq!(evaluate(&expression, &feature, &schema()), Ok(true));
    }

    #[test]
    fn evaluator_matches_boolean_string_null_numeric_and_bbox_semantics() {
        let feature = Feature {
            id: "road.1".to_owned(),
            values: BTreeMap::from([
                ("name".to_owned(), Value::String("Main_Street".to_owned())),
                ("lanes".to_owned(), Value::Int32(3)),
                (
                    "geom".to_owned(),
                    Value::Geometry(tastegeo_geometry::Geometry::Point(Some(
                        tastegeo_geometry::Coordinate::xy(1.0, 2.0),
                    ))),
                ),
            ]),
        };
        for (input, expected) in [
            ("name ILIKE 'main\\_street' AND lanes BETWEEN 2 AND 4", true),
            ("name LIKE 'Main%' AND lanes IN (1, 3)", true),
            ("lanes IS NULL OR lanes > 10", false),
            ("BBOX(geom, 0, 1, 2, 3, 'EPSG:4326')", true),
            ("NOT EXCLUDE", true),
        ] {
            let expression = parse_cql(input, FilterLimits::default()).unwrap();
            assert_eq!(evaluate(&expression, &feature, &schema()), Ok(expected));
        }
    }

    #[test]
    fn arithmetic_cql_and_filter_xml_share_typed_semantics() {
        let feature = Feature {
            id: "road.arithmetic".to_owned(),
            values: BTreeMap::from([
                ("name".to_owned(), Value::String("Main".to_owned())),
                ("lanes".to_owned(), Value::Int32(3)),
                (
                    "geom".to_owned(),
                    Value::Geometry(tastegeo_geometry::Geometry::Point(None)),
                ),
            ]),
        };
        for (input, expected) in [
            ("lanes + 1 >= 4", true),
            ("lanes * -2 < -5", true),
            ("lanes / 2 = 1.5", true),
            ("lanes - 1 > 10", false),
        ] {
            let expression = parse_cql(input, FilterLimits::default()).unwrap();
            assert_eq!(evaluate(&expression, &feature, &schema()), Ok(expected));
        }

        let xml = br#"<fes:Filter xmlns:fes="http://www.opengis.net/fes/2.0"><fes:PropertyIsGreaterThanOrEqualTo><fes:Add><fes:ValueReference>lanes</fes:ValueReference><fes:Literal>1</fes:Literal></fes:Add><fes:Literal>4</fes:Literal></fes:PropertyIsGreaterThanOrEqualTo></fes:Filter>"#;
        let expression = parse_filter_xml(xml, FilterLimits::default()).unwrap();
        assert_eq!(evaluate(&expression, &feature, &schema()), Ok(true));
        assert!(matches!(
            lower(&expression, &schema()),
            Ok(Predicate::ArithmeticCompare {
                arithmetic: Arithmetic::Add,
                ..
            })
        ));

        let divide_by_zero = parse_cql("lanes / 0 > 1", FilterLimits::default()).unwrap();
        assert_eq!(lower(&divide_by_zero, &schema()), Err(FilterError::Type));
        assert_eq!(
            parse_cql("lanes + +'invalid' > 1", FilterLimits::default()),
            Err(FilterError::Syntax)
        );
    }

    #[test]
    fn bounded_string_functions_are_typed_evaluated_and_allowlisted() {
        let feature = Feature {
            id: "road.function".to_owned(),
            values: BTreeMap::from([
                ("name".to_owned(), Value::String("Main".to_owned())),
                ("lanes".to_owned(), Value::Int32(3)),
                (
                    "geom".to_owned(),
                    Value::Geometry(tastegeo_geometry::Geometry::Point(None)),
                ),
            ]),
        };
        for (name, literal, expected) in [
            ("strToLowerCase", "main", true),
            ("strToUpperCase", "MAIN", true),
            ("strLength", "4", true),
        ] {
            let xml = format!(
                "<Filter><PropertyIsEqualTo><Function name=\"{name}\"><ValueReference>name</ValueReference></Function><Literal>{literal}</Literal></PropertyIsEqualTo></Filter>"
            );
            let expression = parse_filter_xml(xml.as_bytes(), FilterLimits::default()).unwrap();
            assert_eq!(evaluate(&expression, &feature, &schema()), Ok(expected));
            assert!(matches!(
                lower(&expression, &schema()),
                Ok(Predicate::FunctionCompare { .. })
            ));
        }

        for xml in [
            b"<Filter><PropertyIsEqualTo><Function name=\"env\"><ValueReference>name</ValueReference></Function><Literal>secret</Literal></PropertyIsEqualTo></Filter>".as_slice(),
            b"<Filter><PropertyIsEqualTo><Function name=\"strLength\"><ValueReference>name</ValueReference><Literal>x</Literal></Function><Literal>4</Literal></PropertyIsEqualTo></Filter>".as_slice(),
            b"<Filter><PropertyIsEqualTo><Function name=\"strLength\"><ValueReference>name</ValueReference></Function><Literal>four</Literal></PropertyIsEqualTo></Filter>".as_slice(),
        ] {
            assert!(parse_filter_xml(xml, FilterLimits::default()).is_err());
        }

        let wrong_property = b"<Filter><PropertyIsEqualTo><Function name=\"strLength\"><ValueReference>lanes</ValueReference></Function><Literal>1</Literal></PropertyIsEqualTo></Filter>";
        let expression = parse_filter_xml(wrong_property, FilterLimits::default()).unwrap();
        assert_eq!(lower(&expression, &schema()), Err(FilterError::Type));
    }

    #[test]
    fn temporal_literals_validate_calendar_and_compare_on_timeline() {
        let feature = Feature {
            id: "road.temporal".to_owned(),
            values: BTreeMap::from([
                ("name".to_owned(), Value::String("Main".to_owned())),
                ("lanes".to_owned(), Value::Int32(2)),
                ("opened".to_owned(), Value::Date("2024-02-29".to_owned())),
                (
                    "observed_at".to_owned(),
                    Value::DateTime("2024-01-01T00:30:00+01:00".to_owned()),
                ),
                (
                    "geom".to_owned(),
                    Value::Geometry(tastegeo_geometry::Geometry::Point(None)),
                ),
            ]),
        };
        for (input, expected) in [
            ("opened = DATE '2024-02-29'", true),
            ("opened < DATE '2024-03-01'", true),
            ("observed_at = TIMESTAMP '2023-12-31T23:30:00Z'", true),
            ("observed_at > TIMESTAMP '2023-12-31T23:29:59Z'", true),
        ] {
            let expression = parse_cql(input, FilterLimits::default()).unwrap();
            assert_eq!(evaluate(&expression, &feature, &schema()), Ok(expected));
        }
        for invalid in [
            "opened = DATE '2023-02-29'",
            "opened = DATE '2024-13-01'",
            "observed_at = TIMESTAMP '2024-01-01T25:00:00Z'",
            "observed_at = TIMESTAMP 'not-a-time'",
        ] {
            assert_eq!(
                parse_cql(invalid, FilterLimits::default()),
                Err(FilterError::Syntax)
            );
        }

        let untyped_xml = br"<Filter><PropertyIsEqualTo><ValueReference>opened</ValueReference><Literal>2023-02-29</Literal></PropertyIsEqualTo></Filter>";
        let expression = parse_filter_xml(untyped_xml, FilterLimits::default()).unwrap();
        assert_eq!(lower(&expression, &schema()), Err(FilterError::Type));
    }

    #[test]
    fn parses_fes20_scalar_time_instant_and_period_predicates() {
        let feature = Feature {
            id: "road.temporal".to_owned(),
            values: BTreeMap::from([
                ("name".to_owned(), Value::String("Main".to_owned())),
                ("lanes".to_owned(), Value::Int32(2)),
                ("opened".to_owned(), Value::Date("2024-02-29".to_owned())),
                (
                    "observed_at".to_owned(),
                    Value::DateTime("2024-01-01T00:30:00+01:00".to_owned()),
                ),
                (
                    "geom".to_owned(),
                    Value::Geometry(tastegeo_geometry::Geometry::Point(None)),
                ),
            ]),
        };
        for (xml, expected) in [
            (
                br##"<Filter><Before><ValueReference>opened</ValueReference><TimeInstant id="t"><timePosition frame="#ISO-8601">2024-03-01</timePosition></TimeInstant></Before></Filter>"##.as_slice(),
                true,
            ),
            (
                br"<Filter><TEquals><ValueReference>observed_at</ValueReference><TimeInstant><timePosition>2023-12-31T23:30:00Z</timePosition></TimeInstant></TEquals></Filter>".as_slice(),
                true,
            ),
            (
                br#"<Filter><During><ValueReference>opened</ValueReference><TimePeriod id="p"><begin><TimeInstant><timePosition>2024-02-28</timePosition></TimeInstant></begin><end><TimeInstant><timePosition>2024-03-01</timePosition></TimeInstant></end></TimePeriod></During></Filter>"#.as_slice(),
                true,
            ),
            (
                br#"<Filter xmlns:gml="http://www.opengis.net/gml/3.2"><After><ValueReference>opened</ValueReference><gml:TimeInstant gml:id="T01" frame="http://www.iso.org/iso/iso8601"><gml:timePosition>2024-02-28</gml:timePosition></gml:TimeInstant></After></Filter>"#.as_slice(),
                true,
            ),
            (
                br#"<Filter xmlns:gml="http://www.opengis.net/gml/3.2"><During><ValueReference>opened</ValueReference><gml:TimePeriod gml:id="TP01" frame="http://www.iso.org/iso/iso8601"><gml:beginPosition>2024-02-28</gml:beginPosition><gml:endPosition>2024-03-01</gml:endPosition></gml:TimePeriod></During></Filter>"#.as_slice(),
                true,
            ),
            (
                br"<Filter><During><ValueReference>opened</ValueReference><TimePeriod><begin><TimeInstant><timePosition>2024-02-29</timePosition></TimeInstant></begin><end><TimeInstant><timePosition>2024-03-01</timePosition></TimeInstant></end></TimePeriod></During></Filter>".as_slice(),
                false,
            ),
            (
                br"<Filter><Before><ValueReference>opened</ValueReference><TimePeriod><begin><TimeInstant><timePosition>2024-03-01</timePosition></TimeInstant></begin><end><TimeInstant><timePosition>2024-03-02</timePosition></TimeInstant></end></TimePeriod></Before></Filter>".as_slice(),
                true,
            ),
        ] {
            let expression = parse_filter_xml(xml, FilterLimits::default()).unwrap();
            assert_eq!(evaluate(&expression, &feature, &schema()), Ok(expected));
            assert!(lower(&expression, &schema()).is_ok());
        }

        for invalid in [
            br"<Filter><During><ValueReference>opened</ValueReference><TimePeriod><begin><TimeInstant><timePosition>2024-03-01</timePosition></TimeInstant></begin><end><TimeInstant><timePosition>2024-02-28</timePosition></TimeInstant></end></TimePeriod></During></Filter>".as_slice(),
            br"<Filter><During><ValueReference>opened</ValueReference><TimePeriod><begin><TimeInstant><timePosition>2024-02-28</timePosition></TimeInstant></begin><end><TimeInstant><timePosition>2024-03-01T00:00:00Z</timePosition></TimeInstant></end></TimePeriod></During></Filter>".as_slice(),
            br"<Filter><During><ValueReference>opened</ValueReference><TimeInstant><timePosition>2024-02-29</timePosition></TimeInstant></During></Filter>".as_slice(),
            br"<Filter><TEquals><ValueReference>opened</ValueReference><TimePeriod><begin><TimeInstant><timePosition>2024-02-28</timePosition></TimeInstant></begin><end><TimeInstant><timePosition>2024-03-01</timePosition></TimeInstant></end></TimePeriod></TEquals></Filter>".as_slice(),
            br#"<Filter><Before><ValueReference>opened</ValueReference><TimeInstant><timePosition indeterminatePosition="unknown"/></TimeInstant></Before></Filter>"#.as_slice(),
            br"<Filter><Before><TimeInstant><timePosition>2024-03-01</timePosition></TimeInstant><ValueReference>opened</ValueReference></Before></Filter>".as_slice(),
            br"<Filter><During><ValueReference>left</ValueReference><ValueReference>right</ValueReference></During></Filter>".as_slice(),
        ] {
            assert!(
                parse_filter_xml(invalid, FilterLimits::default()).is_err(),
                "{}",
                String::from_utf8_lossy(invalid)
            );
        }

        let expression = parse_filter_xml(
            br"<Filter><During><ValueReference>opened</ValueReference><TimePeriod><begin><TimeInstant><timePosition>2024-02-28</timePosition></TimeInstant></begin><end><TimeInstant><timePosition>2024-03-01</timePosition></TimeInstant></end></TimePeriod></During></Filter>",
            FilterLimits::default(),
        )
        .unwrap();
        let query = Query {
            type_name: "roads".to_owned(),
            properties: None,
            predicate: Some(lower(&expression, &schema()).unwrap()),
            bbox: None,
            sort: Vec::new(),
            offset: 0,
            limit: None,
        };
        let plan = plan_query(
            &Relation::new("public", "roads", "name").unwrap(),
            &schema(),
            &query,
        )
        .unwrap();
        assert_eq!(plan.parameter_count(), 2);
        assert!(!plan.sql().contains("2024-02-28"));
        assert!(!plan.sql().contains("2024-03-01"));
    }

    #[test]
    fn fes_temporal_datetime_literals_use_utc_calendar_semantics_for_date_properties() {
        let feature = Feature {
            id: "road.temporal-date".to_owned(),
            values: BTreeMap::from([
                ("name".to_owned(), Value::String("Main".to_owned())),
                ("lanes".to_owned(), Value::Int32(2)),
                ("opened".to_owned(), Value::Date("2024-02-29".to_owned())),
                (
                    "observed_at".to_owned(),
                    Value::DateTime("2024-02-29T00:00:00Z".to_owned()),
                ),
                (
                    "geom".to_owned(),
                    Value::Geometry(tastegeo_geometry::Geometry::Point(None)),
                ),
            ]),
        };
        let offset_instant = br"<Filter><After><ValueReference>opened</ValueReference><TimeInstant><timePosition>2024-02-29T09:00:00+09:00</timePosition></TimeInstant></After></Filter>";
        let expression = parse_filter_xml(offset_instant, FilterLimits::default()).unwrap();
        assert_eq!(evaluate(&expression, &feature, &schema()), Ok(false));
        assert!(matches!(
            lower(&expression, &schema()),
            Ok(Predicate::Compare {
                literal: Literal::String(ref value),
                ..
            }) if value == "2024-02-29"
        ));

        let period = br"<Filter><During><ValueReference>opened</ValueReference><TimePeriod><begin><TimeInstant><timePosition>2024-02-27T23:00:00-01:00</timePosition></TimeInstant></begin><end><TimeInstant><timePosition>2024-03-01T09:00:00+09:00</timePosition></TimeInstant></end></TimePeriod></During></Filter>";
        let expression = parse_filter_xml(period, FilterLimits::default()).unwrap();
        assert_eq!(evaluate(&expression, &feature, &schema()), Ok(true));

        let datetime_property = br"<Filter><TEquals><ValueReference>observed_at</ValueReference><TimeInstant><timePosition>2024-02-29</timePosition></TimeInstant></TEquals></Filter>";
        let expression = parse_filter_xml(datetime_property, FilterLimits::default()).unwrap();
        assert_eq!(evaluate(&expression, &feature, &schema()), Ok(true));
    }

    #[test]
    fn evaluator_rejects_missing_values_and_treats_null_as_unknown_false() {
        let feature = Feature {
            id: "road.2".to_owned(),
            values: BTreeMap::from([
                ("name".to_owned(), Value::String("side".to_owned())),
                ("lanes".to_owned(), Value::Null),
                (
                    "geom".to_owned(),
                    Value::Geometry(tastegeo_geometry::Geometry::Point(None)),
                ),
            ]),
        };
        let is_null = parse_cql("lanes IS NULL", FilterLimits::default()).unwrap();
        let comparison = parse_cql("lanes = 2", FilterLimits::default()).unwrap();
        assert_eq!(evaluate(&is_null, &feature, &schema()), Ok(true));
        assert_eq!(evaluate(&comparison, &feature, &schema()), Ok(false));

        let incomplete = Feature {
            id: "road.3".to_owned(),
            values: BTreeMap::new(),
        };
        assert_eq!(
            evaluate(&is_null, &incomplete, &schema()),
            Err(FilterError::Type)
        );
    }

    #[test]
    fn deterministic_parser_fuzz_corpus_never_panics() {
        let alphabet =
            b"()=<>!,'\"_-.0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz%\\&;[]";
        let mut state = 0xD1FF_EA5E_CAFE_BABE_u64;
        for length in 0..4096_usize {
            let size = length % 257;
            let mut cql = String::with_capacity(size);
            let mut xml = Vec::with_capacity(size);
            for _ in 0..size {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                let bytes = state.to_le_bytes();
                cql.push(char::from(alphabet[usize::from(bytes[0]) % alphabet.len()]));
                xml.push(bytes[3]);
            }
            let _ = parse_cql(&cql, FilterLimits::default());
            let _ = parse_filter_xml(&xml, FilterLimits::default());
        }
    }
}

#[cfg(test)]
mod literal_feature_uri_tests {
    use super::*;

    #[test]
    fn legacy_uri_is_decoded_once_before_literal_identity_validation() {
        let xml = br#"<ogc:Filter xmlns:ogc="http://www.opengis.net/ogc"><ogc:FeatureId fid="assets.%EC%84%9C%EC%9A%B8%20a%2Cb%2Fc%3Ad.7"/></ogc:Filter>"#;
        assert_eq!(
            parse_filter_xml(xml, FilterLimits::default()).unwrap(),
            Expression::ResourceId("assets.서울 a,b/c:d.7".into())
        );
        for id in [
            "assets.a%2520b.7",
            "assets.a%2Bb.7",
            "assets.a+b.7",
            "assets.%00.7",
            "assets.%FF.7",
            "../secret",
        ] {
            let xml = format!("<Filter><FeatureId fid=\"{id}\"/></Filter>");
            assert!(
                parse_filter_xml(xml.as_bytes(), FilterLimits::default()).is_err(),
                "{id}"
            );
        }
    }
}
