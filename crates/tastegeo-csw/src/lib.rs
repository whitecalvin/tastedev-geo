#![doc = "A read-only CSW 2.0.2 catalogue of the layers of this server, as Dublin Core or ISO 19139 records."]
#![forbid(unsafe_code)]

//! `GetCapabilities`, `DescribeRecord`, `GetRecords` and `GetRecordById` over KVP and XML. The
//! caller hands in the records its user may see; nothing here reads a catalog or checks access.
//! Constraints are CQL or OGC filter documents over the Dublin Core queryables, `csw:AnyText` and
//! `ows:BoundingBox`; a record's bounding box meets spatial and distance (in degrees) conditions as
//! a rectangle.

mod iso;
mod request;

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::sync::Arc;

use tastegeo_crs::CrsId;
use tastegeo_datastore_api::{
    DistanceUnit, SpatialRelation, evaluate_spatial, planar_distance, sql_like_matches,
};
use tastegeo_filter::{
    ComparisonOperator, DistanceOperator, Expression, LiteralValue, SpatialOperator,
};
use tastegeo_geometry::{Coordinate, Geometry};
use tastegeo_ogc_common::ServiceProvider;

pub use request::{parse_kvp, parse_xml};

pub const NAMESPACE: &str = "http://www.opengis.net/cat/csw/2.0.2";
const VERSION: &str = "2.0.2";
const NAMESPACES: &str = "xmlns:csw=\"http://www.opengis.net/cat/csw/2.0.2\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:dct=\"http://purl.org/dc/terms/\" xmlns:ows=\"http://www.opengis.net/ows\" xmlns:ogc=\"http://www.opengis.net/ogc\" xmlns:gml=\"http://www.opengis.net/gml\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"";
const DISCOVERY_SCHEMA: &str = "xsi:schemaLocation=\"http://www.opengis.net/cat/csw/2.0.2 http://schemas.opengis.net/csw/2.0.2/CSW-discovery.xsd\"";

/// Most records one `GetRecords` answer holds.
pub const MAX_RECORDS: usize = 1000;

/// One catalogue entry.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Record {
    pub id: String,
    pub title: String,
    pub abstract_text: Option<String>,
    pub subjects: Vec<String>,
    /// Scheme (such as `OGC:WMS`, or a media type) and address.
    pub references: Vec<(String, String)>,
    /// West, south, east, north in degrees.
    pub bounds: Option<[f64; 4]>,
    /// The reference system of the data, such as `EPSG:5179`.
    pub crs: Option<String>,
    /// When the definition last changed, in RFC 3339 and UTC.
    pub modified: Option<String>,
    /// When the layer was added, in RFC 3339 and UTC.
    pub created: Option<String>,
    /// Who answers for the data.
    pub contact: Option<Arc<ServiceProvider>>,
}

impl Record {
    const TYPE: &'static str = "http://purl.org/dc/dcmitype/Dataset";

    fn values(&self, queryable: Queryable) -> Vec<&str> {
        match queryable {
            Queryable::Identifier => vec![&self.id],
            Queryable::Title => vec![&self.title],
            Queryable::Type => vec![Self::TYPE],
            Queryable::Subject => self.subjects.iter().map(String::as_str).collect(),
            Queryable::Abstract => self.abstract_text.iter().map(String::as_str).collect(),
            Queryable::References => self
                .references
                .iter()
                .map(|(_, url)| url.as_str())
                .collect(),
            Queryable::Modified | Queryable::Date => {
                self.modified.iter().map(String::as_str).collect()
            }
            Queryable::Created => self.created.iter().map(String::as_str).collect(),
            Queryable::Publisher | Queryable::Creator => self
                .contact
                .as_deref()
                .and_then(party)
                .into_iter()
                .collect(),
            Queryable::AnyText => [self.id.as_str(), &self.title]
                .into_iter()
                .chain(self.abstract_text.as_deref())
                .chain(self.subjects.iter().map(String::as_str))
                .collect(),
            Queryable::Unused => Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Queryable {
    Identifier,
    Title,
    Type,
    Subject,
    Modified,
    /// `dc:date`: the day of `Modified`, for a request that names this element.
    Date,
    Created,
    Abstract,
    Publisher,
    Creator,
    References,
    AnyText,
    /// A Dublin Core element the records never carry: valid to ask for, always empty.
    Unused,
}

impl Queryable {
    /// `dc:title`, `title`, `{http://purl.org/dc/elements/1.1/}title`, `csw:Record/dc:title`.
    fn parse(name: &str) -> Option<Self> {
        let local = name.rsplit(['}', ':', '/', '@']).next().unwrap_or(name);
        Some(match local.to_ascii_lowercase().as_str() {
            "identifier" => Self::Identifier,
            "title" => Self::Title,
            "type" => Self::Type,
            "subject" => Self::Subject,
            "abstract" | "description" => Self::Abstract,
            "references" | "uri" => Self::References,
            "anytext" => Self::AnyText,
            "modified" => Self::Modified,
            "date" => Self::Date,
            "created" | "creationdate" => Self::Created,
            "publisher" | "organisationname" => Self::Publisher,
            "creator" => Self::Creator,
            "contributor" | "format" | "language" | "rights" | "source" | "relation"
            | "coverage" | "spatial" => Self::Unused,
            _ => return None,
        })
    }
}

/// An `ows:ExceptionReport`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CswException {
    pub code: &'static str,
    pub locator: Option<String>,
    pub message: String,
}

impl CswException {
    pub(crate) fn new(code: &'static str, locator: &str, message: impl Into<String>) -> Self {
        Self {
            code,
            locator: Some(locator.to_owned()),
            message: message.into(),
        }
    }

    pub(crate) fn invalid(locator: &str, message: impl Into<String>) -> Self {
        Self::new("InvalidParameterValue", locator, message)
    }

    #[must_use]
    pub fn to_xml(&self) -> String {
        let locator = self
            .locator
            .as_deref()
            .map(|locator| format!(" locator=\"{}\"", escape(locator)))
            .unwrap_or_default();
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><ows:ExceptionReport xmlns:ows=\"http://www.opengis.net/ows\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:schemaLocation=\"http://www.opengis.net/ows http://schemas.opengis.net/ows/1.0.0/owsExceptionReport.xsd\" version=\"1.2.0\"><ows:Exception exceptionCode=\"{}\"{locator}><ows:ExceptionText>{}</ows:ExceptionText></ows:Exception></ows:ExceptionReport>",
            self.code,
            escape(&self.message),
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ElementSet {
    Brief,
    #[default]
    Summary,
    Full,
}

impl ElementSet {
    pub(crate) fn parse(text: &str) -> Result<Self, CswException> {
        match text {
            "brief" => Ok(Self::Brief),
            "summary" => Ok(Self::Summary),
            "full" => Ok(Self::Full),
            _ => Err(CswException::invalid(
                "ElementSetName",
                "ElementSetName is brief, summary or full",
            )),
        }
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Brief => "brief",
            Self::Summary => "summary",
            Self::Full => "full",
        }
    }

    const fn element(self) -> &'static str {
        match self {
            Self::Brief => "BriefRecord",
            Self::Summary => "SummaryRecord",
            Self::Full => "Record",
        }
    }
}

/// What the records are written as.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OutputSchema {
    #[default]
    DublinCore,
    /// ISO 19139. These records are always complete, whatever element set is asked for.
    Iso,
}

impl OutputSchema {
    const fn namespace(self) -> &'static str {
        match self {
            Self::DublinCore => NAMESPACE,
            Self::Iso => iso::NAMESPACE,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GetRecords {
    /// Return the records themselves and not only their number.
    pub results: bool,
    /// Counted from 1.
    pub start: usize,
    pub max: usize,
    pub element_set: ElementSet,
    pub schema: OutputSchema,
    /// Single elements to return in place of an element set.
    elements: BTreeSet<Queryable>,
    bounds_element: bool,
    pub constraint: Option<Expression>,
    /// Queryable and whether it is descending.
    sort: Vec<(Queryable, bool)>,
    /// The request as XML, when it is only to be checked (`resultType=validate`).
    echo: Option<String>,
}

impl GetRecords {
    pub(crate) fn add_element(&mut self, name: &str) -> Result<(), CswException> {
        if is_bounds(name) {
            self.bounds_element = true;
            return Ok(());
        }
        match Queryable::parse(name) {
            Some(Queryable::AnyText) | None => Err(CswException::invalid(
                "ElementName",
                format!("{name} is not an element of csw:Record"),
            )),
            Some(element) => {
                self.elements.insert(element);
                Ok(())
            }
        }
    }

    pub(crate) fn add_sort(&mut self, name: &str, descending: bool) -> Result<(), CswException> {
        let queryable = Queryable::parse(name).ok_or_else(|| {
            CswException::invalid("SortBy", format!("{name} is not a queryable property"))
        })?;
        self.sort.push((queryable, descending));
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum CswRequest {
    /// The sections asked for; empty for all.
    GetCapabilities(Vec<String>),
    /// Whether each of `csw:Record` and `gmd:MD_Metadata` is asked for.
    DescribeRecord {
        record: bool,
        metadata: bool,
    },
    GetRecords(Box<GetRecords>),
    GetRecordById {
        ids: Vec<String>,
        element_set: ElementSet,
        schema: OutputSchema,
    },
}

fn is_bounds(name: &str) -> bool {
    name.rsplit(['}', ':', '/'])
        .next()
        .is_some_and(|local| local.eq_ignore_ascii_case("BoundingBox"))
}

/// Records are described in degrees, so conditions are too.
fn in_degrees(crs: Option<CrsId>) -> Result<(), CswException> {
    if matches!(crs, None | Some(CrsId::Crs84 | CrsId::Epsg(4326))) {
        Ok(())
    } else {
        Err(CswException::invalid(
            "constraint",
            "spatial conditions are given in EPSG:4326 or CRS84",
        ))
    }
}

fn rectangle([west, south, east, north]: [f64; 4]) -> Geometry {
    Geometry::Polygon(vec![vec![
        Coordinate::xy(west, south),
        Coordinate::xy(east, south),
        Coordinate::xy(east, north),
        Coordinate::xy(west, north),
        Coordinate::xy(west, south),
    ]])
}

fn relates(
    record: &Record,
    operator: SpatialOperator,
    geometry: &Geometry,
) -> Result<bool, CswException> {
    let relation = SpatialRelation::from(operator);
    match record.bounds {
        // A record without a place lies apart from every geometry.
        None => Ok(relation == SpatialRelation::Disjoint),
        Some(bounds) => {
            evaluate_spatial(&rectangle(bounds), geometry, relation).map_err(unusable_geometry)
        }
    }
}

fn near(
    record: &Record,
    operator: DistanceOperator,
    geometry: &Geometry,
    distance: f64,
    unit: DistanceUnit,
) -> Result<bool, CswException> {
    if !matches!(unit, DistanceUnit::Degree | DistanceUnit::Crs)
        || !distance.is_finite()
        || distance < 0.0
    {
        return Err(CswException::invalid(
            "constraint",
            "distances are given in degrees",
        ));
    }
    let within = operator == DistanceOperator::Within;
    let actual = match record.bounds {
        None => None,
        Some(bounds) => planar_distance(&rectangle(bounds), geometry).map_err(unusable_geometry)?,
    };
    Ok(actual.map_or(!within, |actual| {
        if within {
            actual <= distance
        } else {
            actual > distance
        }
    }))
}

fn unusable_geometry(_: tastegeo_datastore_api::StoreError) -> CswException {
    CswException::invalid(
        "constraint",
        "the geometry of the constraint cannot be used",
    )
}

fn literal_text(literal: &LiteralValue) -> String {
    match literal {
        LiteralValue::Boolean(value) => value.to_string(),
        LiteralValue::Int64(value) => value.to_string(),
        LiteralValue::Float64(value) => value.to_string(),
        LiteralValue::Decimal(value) => value.to_string(),
        LiteralValue::String(value) | LiteralValue::Temporal(value) => value.clone(),
    }
}

/// Whether a record meets a constraint. A property with several values meets a comparison when any
/// of them does. Every branch is read, so a constraint is refused whatever the records are.
#[allow(clippy::too_many_lines)]
fn matches(expression: &Expression, record: &Record) -> Result<bool, CswException> {
    let values = |property: &str| {
        Queryable::parse(property)
            .map(|queryable| (record.values(queryable), queryable == Queryable::AnyText))
            .ok_or_else(|| {
                CswException::invalid(
                    "constraint",
                    format!("{property} is not a queryable property"),
                )
            })
    };
    let all = |list: &[Expression]| {
        list.iter()
            .map(|one| matches(one, record))
            .collect::<Result<Vec<_>, _>>()
    };
    Ok(match expression {
        Expression::Include => true,
        Expression::Exclude => false,
        Expression::And(list) => all(list)?.into_iter().all(|one| one),
        Expression::Or(list) => all(list)?.into_iter().any(|one| one),
        Expression::Not(one) => !matches(one, record)?,
        Expression::Compare {
            property,
            operator,
            literal,
        } => {
            let literal = literal_text(literal);
            values(property)?.0.into_iter().any(|value| {
                let order = value.cmp(literal.as_str());
                match operator {
                    ComparisonOperator::Equal => order.is_eq(),
                    ComparisonOperator::NotEqual => order.is_ne(),
                    ComparisonOperator::Less => order.is_lt(),
                    ComparisonOperator::LessOrEqual => order.is_le(),
                    ComparisonOperator::Greater => order.is_gt(),
                    ComparisonOperator::GreaterOrEqual => order.is_ge(),
                }
            })
        }
        Expression::Between {
            property,
            lower,
            upper,
        } => {
            let (lower, upper) = (literal_text(lower), literal_text(upper));
            values(property)?
                .0
                .into_iter()
                .any(|value| (lower.as_str()..=upper.as_str()).contains(&value))
        }
        Expression::Like {
            property,
            pattern,
            case_sensitive,
        } => {
            // A search over the whole record never depends on case.
            let (values, any_text) = values(property)?;
            values
                .into_iter()
                .any(|value| sql_like_matches(value, pattern, *case_sensitive && !any_text))
        }
        Expression::In {
            property,
            values: list,
        } => {
            let list = list.iter().map(literal_text).collect::<Vec<_>>();
            values(property)?
                .0
                .into_iter()
                .any(|value| list.iter().any(|one| one == value))
        }
        Expression::IsNull { property } if is_bounds(property) => record.bounds.is_none(),
        Expression::IsNull { property } => values(property)?.0.is_empty(),
        Expression::Bbox {
            property,
            envelope,
            crs,
        } if is_bounds(property) || property.is_empty() => {
            in_degrees(*crs)?;
            record.bounds.is_some_and(|[west, south, east, north]| {
                west <= envelope.max_x
                    && east >= envelope.min_x
                    && south <= envelope.max_y
                    && north >= envelope.min_y
            })
        }
        Expression::Spatial {
            property,
            operator,
            geometry,
            crs,
        } if is_bounds(property) || property.is_empty() => {
            in_degrees(*crs)?;
            relates(record, *operator, geometry)?
        }
        Expression::Distance {
            property,
            operator,
            geometry,
            crs,
            distance,
            unit,
        } if is_bounds(property) || property.is_empty() => {
            in_degrees(*crs)?;
            near(record, *operator, geometry, *distance, *unit)?
        }
        _ => {
            return Err(CswException::invalid(
                "constraint",
                "the constraint uses an operator this catalogue does not support",
            ));
        }
    })
}

/// Answers a request from the records its caller may see.
///
/// # Errors
/// Returns an exception for a constraint over unknown properties or with unsupported operators.
pub fn respond(
    request: &CswRequest,
    records: &[Record],
    contact: Option<&ServiceProvider>,
    online_resource: &str,
) -> Result<String, CswException> {
    match request {
        CswRequest::GetCapabilities(sections) => {
            Ok(capabilities(sections, contact, online_resource))
        }
        CswRequest::DescribeRecord { record, metadata } => Ok(describe_record(*record, *metadata)),
        CswRequest::GetRecords(query) => get_records(query, records),
        CswRequest::GetRecordById {
            ids,
            element_set,
            schema,
        } => {
            let mut xml = format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?><csw:GetRecordByIdResponse {NAMESPACES} {DISCOVERY_SCHEMA}>"
            );
            for record in records.iter().filter(|record| ids.contains(&record.id)) {
                write_record(&mut xml, record, *element_set, *schema);
            }
            xml.push_str("</csw:GetRecordByIdResponse>");
            Ok(xml)
        }
    }
}

fn get_records(query: &GetRecords, records: &[Record]) -> Result<String, CswException> {
    let mut found = Vec::new();
    if let Some(constraint) = &query.constraint {
        // An empty catalogue refuses a wrong constraint as well.
        matches(constraint, &Record::default())?;
        for record in records {
            if matches(constraint, record)? {
                found.push(record);
            }
        }
    } else {
        found.extend(records);
    }
    let now = chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now())
        .to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    if let Some(echo) = &query.echo {
        return Ok(format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><csw:Acknowledgement {NAMESPACES} {DISCOVERY_SCHEMA} timeStamp=\"{now}\"><csw:EchoedRequest>{echo}</csw:EchoedRequest></csw:Acknowledgement>"
        ));
    }
    for (queryable, descending) in query.sort.iter().rev() {
        found.sort_by(|left, right| {
            let order = left.values(*queryable).cmp(&right.values(*queryable));
            if *descending { order.reverse() } else { order }
        });
    }
    let start = query.start.max(1);
    let page = if query.results {
        found
            .iter()
            .skip(start - 1)
            .take(query.max.min(MAX_RECORDS))
            .copied()
            .collect()
    } else {
        Vec::new()
    };
    let next = start.saturating_add(page.len());
    let next = if next > found.len() { 0 } else { next };
    let custom = !query.elements.is_empty() || query.bounds_element;
    let mut xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><csw:GetRecordsResponse {NAMESPACES} {DISCOVERY_SCHEMA} version=\"{VERSION}\"><csw:SearchStatus timestamp=\"{now}\"/><csw:SearchResults numberOfRecordsMatched=\"{}\" numberOfRecordsReturned=\"{}\" nextRecord=\"{next}\" recordSchema=\"{}\"{}>",
        found.len(),
        page.len(),
        query.schema.namespace(),
        if custom {
            String::new()
        } else {
            format!(" elementSet=\"{}\"", query.element_set.name())
        },
    );
    for record in page {
        if custom {
            xml.push_str("<csw:Record>");
            for element in &query.elements {
                write_element(&mut xml, record, *element);
            }
            if query.bounds_element {
                write_bounds(&mut xml, record);
            }
            xml.push_str("</csw:Record>");
        } else {
            write_record(&mut xml, record, query.element_set, query.schema);
        }
    }
    xml.push_str("</csw:SearchResults></csw:GetRecordsResponse>");
    Ok(xml)
}

fn write_record(xml: &mut String, record: &Record, set: ElementSet, schema: OutputSchema) {
    use Queryable::{
        Abstract, Created, Creator, Identifier, Modified, Publisher, References, Subject, Title,
        Type,
    };
    if schema == OutputSchema::Iso {
        return iso::write_record(xml, record);
    }
    let elements: &[Queryable] = match set {
        ElementSet::Brief => &[Identifier, Title, Type],
        ElementSet::Summary => &[Identifier, Title, Type, Subject, Modified, Abstract],
        ElementSet::Full => &[
            Identifier, Title, Type, Subject, Modified, Created, Abstract, Creator, Publisher,
            References,
        ],
    };
    let _ = write!(xml, "<csw:{}>", set.element());
    for element in elements {
        write_element(xml, record, *element);
    }
    write_bounds(xml, record);
    let _ = write!(xml, "</csw:{}>", set.element());
}

fn write_element(xml: &mut String, record: &Record, element: Queryable) {
    if element == Queryable::References {
        for (scheme, url) in &record.references {
            let _ = write!(
                xml,
                "<dct:references scheme=\"{}\">{}</dct:references>",
                escape(scheme),
                escape(url)
            );
        }
        return;
    }
    let name = match element {
        Queryable::Identifier => "dc:identifier",
        Queryable::Title => "dc:title",
        Queryable::Type => "dc:type",
        Queryable::Subject => "dc:subject",
        Queryable::Modified => "dct:modified",
        Queryable::Date => "dc:date",
        Queryable::Created => "dct:created",
        Queryable::Creator => "dc:creator",
        Queryable::Abstract => "dct:abstract",
        Queryable::Publisher => "dc:publisher",
        Queryable::References | Queryable::AnyText | Queryable::Unused => return,
    };
    for mut value in record.values(element) {
        if element == Queryable::Date {
            value = value.split('T').next().unwrap_or(value);
        }
        let _ = write!(xml, "<{name}>{}</{name}>", escape(value));
    }
}

fn write_bounds(xml: &mut String, record: &Record) {
    if let Some([west, south, east, north]) = record.bounds {
        // This identifier is latitude first.
        let _ = write!(
            xml,
            "<ows:BoundingBox crs=\"urn:x-ogc:def:crs:EPSG:6.11:4326\"><ows:LowerCorner>{south} {west}</ows:LowerCorner><ows:UpperCorner>{north} {east}</ows:UpperCorner></ows:BoundingBox>"
        );
    }
}

/// Text for an element or attribute; characters XML does not allow are dropped.
fn escape(text: &str) -> String {
    let allowed = text
        .chars()
        .filter(|character| {
            matches!(character, '\t' | '\n' | '\r')
                || (*character >= ' ' && !matches!(character, '\u{fffe}' | '\u{ffff}'))
        })
        .collect::<String>();
    quick_xml::escape::escape(&allowed).into_owned()
}

fn describe_record(record: bool, metadata: bool) -> String {
    let mut xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><csw:DescribeRecordResponse {NAMESPACES} {DISCOVERY_SCHEMA}>"
    );
    for (wanted, namespace, schema) in [
        (
            record,
            NAMESPACE,
            include_str!("record.xsd").trim_end().to_owned(),
        ),
        (
            metadata,
            iso::NAMESPACE,
            format!("<xs:include schemaLocation=\"{}\"/>", iso::SCHEMA),
        ),
    ] {
        if wanted {
            let _ = write!(
                xml,
                "<csw:SchemaComponent targetNamespace=\"{namespace}\" schemaLanguage=\"http://www.w3.org/XML/Schema\"><xs:schema xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" targetNamespace=\"{namespace}\" elementFormDefault=\"qualified\">{schema}</xs:schema></csw:SchemaComponent>"
            );
        }
    }
    xml.push_str("</csw:DescribeRecordResponse>");
    xml
}

fn capabilities(
    sections: &[String],
    contact: Option<&ServiceProvider>,
    online_resource: &str,
) -> String {
    let wanted = |name: &str| {
        sections.is_empty()
            || sections
                .iter()
                .any(|one| one.eq_ignore_ascii_case(name) || one.eq_ignore_ascii_case("All"))
    };
    let mut xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><csw:Capabilities {NAMESPACES} {DISCOVERY_SCHEMA} version=\"{VERSION}\">"
    );
    if wanted("ServiceIdentification") {
        xml.push_str("<ows:ServiceIdentification><ows:Title>TASTEGEO Catalogue Service</ows:Title><ows:Abstract>The layers and layer groups of this server as Dublin Core and ISO 19139 records.</ows:Abstract><ows:Keywords><ows:Keyword>CSW</ows:Keyword><ows:Keyword>catalogue</ows:Keyword></ows:Keywords><ows:ServiceType>CSW</ows:ServiceType><ows:ServiceTypeVersion>2.0.2</ows:ServiceTypeVersion><ows:Fees>NONE</ows:Fees><ows:AccessConstraints>NONE</ows:AccessConstraints></ows:ServiceIdentification>");
    }
    if wanted("ServiceProvider") {
        write_provider(&mut xml, contact);
    }
    if wanted("OperationsMetadata") {
        write_operations(&mut xml, online_resource);
    }
    xml.push_str("<ogc:Filter_Capabilities><ogc:Spatial_Capabilities><ogc:GeometryOperands><ogc:GeometryOperand>gml:Envelope</ogc:GeometryOperand><ogc:GeometryOperand>gml:Point</ogc:GeometryOperand><ogc:GeometryOperand>gml:LineString</ogc:GeometryOperand><ogc:GeometryOperand>gml:Polygon</ogc:GeometryOperand></ogc:GeometryOperands><ogc:SpatialOperators><ogc:SpatialOperator name=\"BBOX\"/><ogc:SpatialOperator name=\"Disjoint\"/><ogc:SpatialOperator name=\"Intersects\"/><ogc:SpatialOperator name=\"Within\"/><ogc:SpatialOperator name=\"Contains\"/><ogc:SpatialOperator name=\"Beyond\"/><ogc:SpatialOperator name=\"DWithin\"/></ogc:SpatialOperators></ogc:Spatial_Capabilities><ogc:Scalar_Capabilities><ogc:LogicalOperators/><ogc:ComparisonOperators>");
    for operator in [
        "EqualTo",
        "NotEqualTo",
        "LessThan",
        "GreaterThan",
        "LessThanEqualTo",
        "GreaterThanEqualTo",
        "Like",
        "Between",
        "NullCheck",
    ] {
        let _ = write!(
            xml,
            "<ogc:ComparisonOperator>{operator}</ogc:ComparisonOperator>"
        );
    }
    xml.push_str("</ogc:ComparisonOperators></ogc:Scalar_Capabilities><ogc:Id_Capabilities><ogc:EID/><ogc:FID/></ogc:Id_Capabilities></ogc:Filter_Capabilities></csw:Capabilities>");
    xml
}

/// The name a provider goes by: the organization, or else the person.
fn party(contact: &ServiceProvider) -> Option<&str> {
    [&contact.name, &contact.individual_name]
        .into_iter()
        .map(String::as_str)
        .find(|name| !name.is_empty())
}

/// An element around the values that are there, or nothing without any.
fn group(xml: &mut String, name: &str, values: &[(&str, &str)]) {
    if values.iter().all(|(_, value)| value.is_empty()) {
        return;
    }
    let _ = write!(xml, "<{name}>");
    for (name, value) in values.iter().filter(|(_, value)| !value.is_empty()) {
        let _ = write!(xml, "<{name}>{}</{name}>", escape(value));
    }
    let _ = write!(xml, "</{name}>");
}

fn write_provider(xml: &mut String, contact: Option<&ServiceProvider>) {
    // The provider is a required part, so a server without contact details answers for itself.
    let unnamed = ServiceProvider::default();
    let contact = contact.unwrap_or(&unnamed);
    let name = party(contact).unwrap_or("TASTEGEO");
    let _ = write!(
        xml,
        "<ows:ServiceProvider><ows:ProviderName>{}</ows:ProviderName><ows:ServiceContact>",
        escape(name)
    );
    for (name, value) in [
        ("ows:IndividualName", &contact.individual_name),
        ("ows:PositionName", &contact.position_name),
    ] {
        if !value.is_empty() {
            let _ = write!(xml, "<{name}>{}</{name}>", escape(value));
        }
    }
    let mut info = String::new();
    group(
        &mut info,
        "ows:Phone",
        &[
            ("ows:Voice", &contact.voice),
            ("ows:Facsimile", &contact.facsimile),
        ],
    );
    group(
        &mut info,
        "ows:Address",
        &[
            ("ows:DeliveryPoint", &contact.delivery_point),
            ("ows:City", &contact.city),
            ("ows:AdministrativeArea", &contact.administrative_area),
            ("ows:PostalCode", &contact.postal_code),
            ("ows:Country", &contact.country),
            ("ows:ElectronicMailAddress", &contact.email),
        ],
    );
    if !info.is_empty() {
        let _ = write!(xml, "<ows:ContactInfo>{info}</ows:ContactInfo>");
    }
    xml.push_str("</ows:ServiceContact></ows:ServiceProvider>");
}

const DUBLIN_CORE_QUERYABLES: [&str; 12] = [
    "dc:identifier",
    "dc:title",
    "dc:type",
    "dc:subject",
    "dct:modified",
    "dct:created",
    "dct:abstract",
    "dc:creator",
    "dc:publisher",
    "dct:references",
    "csw:AnyText",
    "ows:BoundingBox",
];

fn write_operations(xml: &mut String, online_resource: &str) {
    const TYPES: [&str; 2] = ["csw:Record", "gmd:MD_Metadata"];
    const SCHEMAS: [&str; 2] = [NAMESPACE, iso::NAMESPACE];
    type Parameters = &'static [(&'static str, &'static [&'static str])];
    const OPERATIONS: [(&str, Parameters); 4] = [
        (
            "GetCapabilities",
            &[(
                "sections",
                &[
                    "ServiceIdentification",
                    "ServiceProvider",
                    "OperationsMetadata",
                    "Filter_Capabilities",
                ],
            )],
        ),
        (
            "DescribeRecord",
            &[
                ("typeName", &TYPES),
                ("outputFormat", &["application/xml"]),
                ("schemaLanguage", &["http://www.w3.org/XML/Schema"]),
            ],
        ),
        (
            "GetRecords",
            &[
                ("typeNames", &TYPES),
                ("outputSchema", &SCHEMAS),
                ("outputFormat", &["application/xml"]),
                ("resultType", &["hits", "results", "validate"]),
                ("ElementSetName", &["brief", "summary", "full"]),
                ("CONSTRAINTLANGUAGE", &["FILTER", "CQL_TEXT"]),
            ],
        ),
        (
            "GetRecordById",
            &[
                ("outputSchema", &SCHEMAS),
                ("outputFormat", &["application/xml"]),
                ("ElementSetName", &["brief", "summary", "full"]),
            ],
        ),
    ];
    let address = escape(online_resource);
    let values = |xml: &mut String, element: &str, name: &str, values: &[&str]| {
        let _ = write!(xml, "<ows:{element} name=\"{name}\">");
        for value in values {
            let _ = write!(xml, "<ows:Value>{value}</ows:Value>");
        }
        let _ = write!(xml, "</ows:{element}>");
    };
    xml.push_str("<ows:OperationsMetadata>");
    for (name, parameters) in OPERATIONS {
        let _ = write!(
            xml,
            "<ows:Operation name=\"{name}\"><ows:DCP><ows:HTTP><ows:Get xlink:type=\"simple\" xlink:href=\"{address}\"/><ows:Post xlink:type=\"simple\" xlink:href=\"{address}\"><ows:Constraint name=\"PostEncoding\"><ows:Value>XML</ows:Value></ows:Constraint></ows:Post></ows:HTTP></ows:DCP>"
        );
        for (parameter, list) in parameters {
            values(xml, "Parameter", parameter, list);
        }
        if name == "GetRecords" {
            values(
                xml,
                "Constraint",
                "SupportedDublinCoreQueryables",
                &DUBLIN_CORE_QUERYABLES,
            );
            values(
                xml,
                "Constraint",
                "SupportedISOQueryables",
                &[
                    "apiso:Identifier",
                    "apiso:Title",
                    "apiso:Subject",
                    "apiso:Modified",
                    "apiso:CreationDate",
                    "apiso:Abstract",
                    "apiso:OrganisationName",
                    "apiso:AnyText",
                    "apiso:BoundingBox",
                ],
            );
        }
        xml.push_str("</ows:Operation>");
    }
    values(xml, "Parameter", "service", &["CSW"]);
    values(xml, "Parameter", "version", &[VERSION]);
    values(xml, "Constraint", "IsoProfiles", &[iso::NAMESPACE]);
    xml.push_str("</ows:OperationsMetadata>");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contact() -> ServiceProvider {
        ServiceProvider {
            name: "지도 & 자료과".into(),
            individual_name: "Map Operator".into(),
            email: "map@example.invalid".into(),
            ..ServiceProvider::default()
        }
    }

    fn records() -> Vec<Record> {
        vec![
            Record {
                id: "sf:roads".into(),
                title: "Spearfish roads".into(),
                abstract_text: Some("Roads & tracks".into()),
                subjects: vec!["transport".into(), "features".into()],
                references: vec![(
                    "OGC:WMS".into(),
                    "http://h/wms?service=WMS&request=GetCapabilities".into(),
                )],
                bounds: Some([-103.9, 44.4, -103.6, 44.5]),
                crs: Some("EPSG:26713".into()),
                modified: Some("2026-04-08T22:05:57Z".into()),
                created: Some("2025-01-02T03:04:05Z".into()),
                contact: Some(Arc::new(contact())),
            },
            Record {
                id: "topp:states".into(),
                title: "USA Population".into(),
                subjects: vec!["census".into()],
                bounds: Some([-124.7, 24.9, -66.9, 49.4]),
                ..Record::default()
            },
            Record {
                id: "kr:sido".into(),
                title: "시도 경계".into(),
                bounds: Some([124.6, 33.1, 131.9, 38.6]),
                ..Record::default()
            },
        ]
    }

    fn ask(query: &str) -> Result<String, CswException> {
        respond(
            &parse_kvp(query.as_bytes())?,
            &records(),
            Some(&contact()),
            "http://h/csw?a=1&b=2",
        )
    }

    fn ids(xml: &str) -> Vec<&str> {
        xml.split("<dc:identifier>")
            .skip(1)
            .filter_map(|part| part.split('<').next())
            .collect()
    }

    fn found(constraint: &str) -> Vec<String> {
        let query = form_urlencoded::Serializer::new(String::new())
            .append_pair("service", "CSW")
            .append_pair("version", "2.0.2")
            .append_pair("request", "GetRecords")
            .append_pair("typeNames", "csw:Record")
            .append_pair("resultType", "results")
            .append_pair("constraintLanguage", "CQL_TEXT")
            .append_pair("constraint", constraint)
            .finish();
        let xml = ask(&query).unwrap();
        ids(&xml).into_iter().map(ToOwned::to_owned).collect()
    }

    fn posted(body: &str) -> Result<String, CswException> {
        respond(
            &parse_xml(body.as_bytes(), 1 << 20)?,
            &records(),
            None,
            "http://h/csw",
        )
    }

    #[test]
    fn capabilities_are_well_formed_and_cut_to_sections() {
        let all = ask("service=CSW&request=GetCapabilities").unwrap();
        assert!(all.contains("xlink:href=\"http://h/csw?a=1&amp;b=2\""));
        assert!(all.contains("<ows:Operation name=\"GetRecords\">"));
        let mut reader = quick_xml::Reader::from_str(&all);
        while !matches!(reader.read_event().unwrap(), quick_xml::events::Event::Eof) {}
        let one =
            ask("service=CSW&request=GetCapabilities&sections=ServiceIdentification").unwrap();
        assert!(one.contains("ServiceIdentification") && !one.contains("OperationsMetadata"));
        assert!(all.contains("</ows:ServiceIdentification><ows:ServiceProvider><ows:ProviderName>지도 &amp; 자료과</ows:ProviderName><ows:ServiceContact><ows:IndividualName>Map Operator</ows:IndividualName><ows:ContactInfo><ows:Address><ows:ElectronicMailAddress>map@example.invalid</ows:ElectronicMailAddress></ows:Address></ows:ContactInfo></ows:ServiceContact></ows:ServiceProvider><ows:OperationsMetadata>"), "{all}");
        let refused = ask("service=CSW&request=GetCapabilities&acceptVersions=3.0.0").unwrap_err();
        assert_eq!(refused.code, "VersionNegotiationFailed");
    }

    #[test]
    fn spatial_and_distance_conditions_meet_the_record_extent() {
        let korea = "POLYGON((124 33, 132 33, 132 39, 124 39, 124 33))";
        assert_eq!(
            found(&format!("INTERSECTS(ows:BoundingBox, {korea})")),
            ["kr:sido"]
        );
        assert_eq!(
            found(&format!("WITHIN(ows:BoundingBox, {korea})")),
            ["kr:sido"]
        );
        assert_eq!(
            found(&format!("DISJOINT(ows:BoundingBox, {korea})")),
            ["sf:roads", "topp:states"]
        );
        // Only the whole country holds the point in Spearfish.
        assert_eq!(
            found("CONTAINS(ows:BoundingBox, POINT(-100 40))"),
            ["topp:states"]
        );
        let xml = |condition: &str| {
            posted(&format!(
                r#"<csw:GetRecords xmlns:csw="http://www.opengis.net/cat/csw/2.0.2" xmlns:ogc="http://www.opengis.net/ogc" xmlns:gml="http://www.opengis.net/gml" service="CSW" version="2.0.2" resultType="results"><csw:Query typeNames="csw:Record"><csw:Constraint version="1.1.0"><ogc:Filter>{condition}</ogc:Filter></csw:Constraint></csw:Query></csw:GetRecords>"#
            ))
        };
        let near = |operator: &str, uom: &str| {
            format!(
                r#"<ogc:{operator}><ogc:PropertyName>ows:BoundingBox</ogc:PropertyName><gml:Point srsName="urn:ogc:def:crs:OGC:1.3:CRS84"><gml:pos>-103 44</gml:pos></gml:Point><ogc:Distance units="{uom}">1</ogc:Distance></ogc:{operator}>"#
            )
        };
        assert_eq!(
            ids(&xml(&near("DWithin", "deg")).unwrap()),
            ["sf:roads", "topp:states"]
        );
        assert_eq!(ids(&xml(&near("Beyond", "deg")).unwrap()), ["kr:sido"]);
        assert!(xml(&near("DWithin", "km")).is_err());
        assert_eq!(
            found("DWITHIN(ows:BoundingBox, POINT(-103 44), 1, degrees)"),
            ["sf:roads", "topp:states"]
        );
        assert_eq!(
            found("BEYOND(ows:BoundingBox, POINT(-103 44), 1, degrees)"),
            ["kr:sido"]
        );
        assert_eq!(
            ids(&xml(r#"<ogc:Intersects><ogc:PropertyName>ows:BoundingBox</ogc:PropertyName><gml:Point srsName="urn:ogc:def:crs:OGC:1.3:CRS84"><gml:pos>127 37</gml:pos></gml:Point></ogc:Intersects>"#).unwrap()),
            ["kr:sido"]
        );
        // A geometry in another reference system is refused, not compared as degrees.
        let query = form_urlencoded::Serializer::new(String::new())
            .append_pair("service", "CSW")
            .append_pair("request", "GetRecords")
            .append_pair("typeNames", "csw:Record")
            .append_pair("constraintLanguage", "CQL_TEXT")
            .append_pair(
                "constraint",
                "INTERSECTS(ows:BoundingBox, SRID=5179;POINT(950000 1950000))",
            )
            .finish();
        assert!(ask(&query).is_err());
        let capabilities = ask("service=CSW&request=GetCapabilities").unwrap();
        assert!(capabilities.contains("<ogc:SpatialOperator name=\"DWithin\"/>"));
    }

    #[test]
    fn cql_searches_text_keywords_and_extent() {
        assert_eq!(found("csw:AnyText LIKE '%ROAD%'"), ["sf:roads"]);
        assert_eq!(found("dc:title LIKE '%시도%'"), ["kr:sido"]);
        assert_eq!(found("dc:subject = 'features'"), ["sf:roads"]);
        assert_eq!(
            found("dct:abstract IS NULL AND BBOX(ows:BoundingBox, -130, 20, -60, 50)"),
            ["topp:states"]
        );
        assert_eq!(
            found("NOT (title = 'USA Population') AND identifier <> 'kr:sido'"),
            ["sf:roads"]
        );
        assert_eq!(found("modified >= '2026-04-08'"), ["sf:roads"]);
        assert_eq!(found("dc:publisher LIKE '%자료과'"), ["sf:roads"]);
        assert_eq!(found("dct:modified IS NULL"), ["topp:states", "kr:sido"]);
        assert_eq!(found("dct:created < '2025-06-01'"), ["sf:roads"]);
        assert_eq!(
            found("apiso:CreationDate IS NULL"),
            ["topp:states", "kr:sido"]
        );
        assert_eq!(found("dc:creator LIKE '지도%'"), ["sf:roads"]);
        for wrong in [
            "nothing = 'a'",
            "title = ",
            "INTERSECTS(dc:title, POINT(0 0))",
        ] {
            let query = format!(
                "service=CSW&request=GetRecords&version=2.0.2&typeNames=csw:Record&constraintLanguage=CQL_TEXT&constraint={wrong}"
            );
            assert_eq!(
                ask(&query).unwrap_err().code,
                "InvalidParameterValue",
                "{wrong}"
            );
        }
    }

    #[test]
    fn records_are_counted_paged_sorted_and_cut_to_elements() {
        let base = "service=CSW&version=2.0.2&request=GetRecords&typeNames=csw:Record";
        let hits = ask(base).unwrap();
        assert!(
            hits.contains("numberOfRecordsMatched=\"3\" numberOfRecordsReturned=\"0\""),
            "{hits}"
        );
        let first = ask(&format!(
            "{base}&resultType=results&maxRecords=2&SortBy=dc:identifier:D&ElementSetName=full"
        ))
        .unwrap();
        assert_eq!(ids(&first), ["topp:states", "sf:roads"]);
        assert!(first.contains("nextRecord=\"3\""));
        assert!(first.contains("<dct:references scheme=\"OGC:WMS\">http://h/wms?service=WMS&amp;request=GetCapabilities</dct:references>"));
        assert!(first.contains("<dct:modified>2026-04-08T22:05:57Z</dct:modified><dct:created>2025-01-02T03:04:05Z</dct:created><dct:abstract>Roads &amp; tracks</dct:abstract><dc:creator>지도 &amp; 자료과</dc:creator><dc:publisher>지도 &amp; 자료과</dc:publisher>"));
        assert!(first.contains("<ows:LowerCorner>44.4 -103.9</ows:LowerCorner>"));
        let last = ask(&format!(
            "{base}&resultType=results&maxRecords=2&startPosition=3"
        ))
        .unwrap();
        assert_eq!(ids(&last), ["kr:sido"]);
        assert!(last.contains("nextRecord=\"0\""));
        let titles = ask(&format!("{base}&resultType=results&ElementName=dc:title")).unwrap();
        assert!(titles.contains("<csw:Record><dc:title>Spearfish roads</dc:title></csw:Record>"));
        for (wrong, locator) in [
            ("typeNames=gmd:Other", "typeNames"),
            (
                "typeNames=csw:Record&outputSchema=urn:other",
                "outputSchema",
            ),
            (
                "typeNames=gmd:MD_Metadata&outputSchema=http://www.isotc211.org/2005/gmd&ElementName=dc:title",
                "ElementName",
            ),
            ("typeNames=csw:Record&maxRecords=-1", "maxRecords"),
            ("typeNames=csw:Record&SortBy=nothing:A", "SortBy"),
        ] {
            let error = ask(&format!(
                "service=CSW&version=2.0.2&request=GetRecords&{wrong}"
            ))
            .unwrap_err();
            assert_eq!(error.locator.as_deref(), Some(locator), "{wrong}");
        }
    }

    #[test]
    fn records_are_written_as_iso_metadata() {
        let base = "service=CSW&version=2.0.2&outputSchema=http://www.isotc211.org/2005/gmd";
        let xml = ask(&format!("{base}&request=GetRecords&typeNames=gmd:MD_Metadata&resultType=results&constraintLanguage=CQL_TEXT&constraint=apiso:AnyText LIKE '%25road%25' AND BBOX(apiso:BoundingBox,-104,44,-103,45)")).unwrap();
        assert!(
            xml.contains("numberOfRecordsMatched=\"1\"")
                && xml.contains("recordSchema=\"http://www.isotc211.org/2005/gmd\""),
            "{xml}"
        );
        for part in [
            "<gmd:fileIdentifier><gco:CharacterString>sf:roads</gco:CharacterString>",
            "<gmd:abstract><gco:CharacterString>Roads &amp; tracks</gco:CharacterString>",
            "<gmd:keyword><gco:CharacterString>features</gco:CharacterString>",
            "<gmd:contact><gmd:CI_ResponsibleParty><gmd:individualName><gco:CharacterString>Map Operator</gco:CharacterString></gmd:individualName><gmd:organisationName><gco:CharacterString>지도 &amp; 자료과</gco:CharacterString></gmd:organisationName><gmd:contactInfo>",
            "<gmd:dateStamp><gco:DateTime>2026-04-08T22:05:57Z</gco:DateTime></gmd:dateStamp>",
            "<gco:DateTime>2025-01-02T03:04:05Z</gco:DateTime></gmd:date><gmd:dateType><gmd:CI_DateTypeCode codeList=\"http://www.isotc211.org/2005/resources/codeList.xml#CI_DateTypeCode\" codeListValue=\"creation\">creation</gmd:CI_DateTypeCode>",
            "codeListValue=\"revision\">revision</gmd:CI_DateTypeCode></gmd:dateType></gmd:CI_Date></gmd:date></gmd:CI_Citation>",
            "<gmd:code><gco:CharacterString>26713</gco:CharacterString></gmd:code><gmd:codeSpace><gco:CharacterString>EPSG</gco:CharacterString></gmd:codeSpace>",
            "<gmd:westBoundLongitude><gco:Decimal>-103.9</gco:Decimal>",
            "<gmd:URL>http://h/wms?service=WMS&amp;request=GetCapabilities</gmd:URL></gmd:linkage><gmd:protocol><gco:CharacterString>OGC:WMS</gco:CharacterString></gmd:protocol><gmd:name><gco:CharacterString>sf:roads</gco:CharacterString>",
        ] {
            assert!(xml.contains(part), "{part}\n{xml}");
        }
        assert!(!xml.contains("<dc:title>"));
        let one = ask(&format!(
            "{base}&request=GetRecordById&id=kr:sido&ElementSetName=brief"
        ))
        .unwrap();
        assert_eq!(one.matches("<gmd:MD_Metadata ").count(), 1);
        assert!(
            one.contains("<gmd:abstract gco:nilReason=\"missing\"/>")
                && one.contains("<gmd:contact gco:nilReason=\"unknown\"/><gmd:dateStamp gco:nilReason=\"unknown\"/>")
                && one.contains("<gmd:date gco:nilReason=\"unknown\"/></gmd:CI_Citation>")
                && !one.contains("distributionInfo")
        );
        let described =
            ask("service=CSW&version=2.0.2&request=DescribeRecord&typeName=gmd:MD_Metadata")
                .unwrap();
        assert!(described.contains("iso/19139") && !described.contains("name=\"Record\""));
        let both = ask("service=CSW&version=2.0.2&request=DescribeRecord").unwrap();
        assert!(both.contains("iso/19139") && both.contains("<xs:element name=\"Record\""));
        let mut reader = quick_xml::Reader::from_str(&both);
        while !matches!(reader.read_event().unwrap(), quick_xml::events::Event::Eof) {}
        let other = "service=CSW&version=2.0.2&request=DescribeRecord&schemaLanguage=";
        assert!(ask(&format!("{other}http://www.w3.org/2001/XMLSchema")).is_ok());
        let refused = ask(&format!("{other}http://purl.oclc.org/dsdl/schematron")).unwrap_err();
        assert_eq!(refused.locator.as_deref(), Some("schemaLanguage"));
    }

    #[test]
    fn a_type_name_without_a_namespace_is_refused() {
        let describe = |namespace: &str, name: &str| {
            posted(&format!(
                r#"<csw:DescribeRecord {namespace} xmlns:csw="http://www.opengis.net/cat/csw/2.0.2" service="CSW" version="2.0.2"><csw:TypeName>{name}</csw:TypeName></csw:DescribeRecord>"#
            ))
        };
        let default = r#"xmlns="http://www.opengis.net/cat/csw/2.0.2""#;
        assert!(describe("", "csw:Record").is_ok());
        assert!(describe(default, "Record").is_ok());
        let refused = describe("", "Record").unwrap_err();
        assert_eq!(refused.locator.as_deref(), Some("typeName"));
    }

    #[test]
    fn answers_the_parts_the_catalogue_standard_requires() {
        let capabilities = |query: &str| {
            let request =
                parse_kvp(format!("service=CSW&request=GetCapabilities{query}").as_bytes());
            respond(&request.unwrap(), &[], None, "http://h/csw").unwrap()
        };
        assert!(capabilities("").contains("<ows:ProviderName>TASTEGEO</ows:ProviderName>"));
        let none = capabilities("&sections=");
        assert!(none.contains("Filter_Capabilities") && !none.contains("<ows:Service"));
        // The element is written by the name it was asked for.
        let base = "service=CSW&version=2.0.2&request=GetRecords&typeNames=csw:Record";
        let dated = ask(&format!("{base}&resultType=results&ElementName=dc:date")).unwrap();
        assert!(dated.contains("<dc:date>2026-04-08</dc:date>"));
        assert!(!dated.contains("dct:modified>"));
        // Brief and summary are views of a record, not types to query.
        let view = ask(&base.replace("csw:Record", "csw:SummaryRecord")).unwrap_err();
        assert_eq!(view.locator.as_deref(), Some("typeNames"));
        let checked = ask(&format!("{base}&resultType=validate")).unwrap();
        assert!(checked.contains("<csw:EchoedRequest><csw:GetRecords "));
        let posted = posted(
            r#"<?xml version="1.0"?><GetRecords xmlns="http://www.opengis.net/cat/csw/2.0.2" service="CSW" version="2.0.2" resultType="validate"><Query typeNames="Record"/></GetRecords>"#,
        )
        .unwrap();
        assert!(posted.contains("<csw:EchoedRequest><GetRecords xmlns="));
        assert!(posted.ends_with("</GetRecords></csw:EchoedRequest></csw:Acknowledgement>"));
    }

    #[test]
    fn records_are_read_by_identifier() {
        let xml = ask(
            "service=CSW&version=2.0.2&request=GetRecordById&id=kr:sido,none,sf:roads&ElementSetName=brief",
        )
        .unwrap();
        assert_eq!(ids(&xml), ["sf:roads", "kr:sido"]);
        assert!(xml.contains("<csw:BriefRecord>") && !xml.contains("dc:subject"));
        let filter = form_urlencoded::byte_serialize(b"<ogc:Filter xmlns:ogc=\"http://www.opengis.net/ogc\"><ogc:PropertyIsEqualTo><ogc:PropertyName>dc:identifier</ogc:PropertyName><ogc:Literal>kr:sido</ogc:Literal></ogc:PropertyIsEqualTo></ogc:Filter>").collect::<String>();
        let one = ask(&format!("service=CSW&version=2.0.2&request=GetRecords&typeNames=csw:Record&resultType=results&constraintLanguage=FILTER&constraint={filter}")).unwrap();
        assert_eq!(ids(&one), ["kr:sido"]);
        let missing = ask("service=CSW&version=2.0.2&request=GetRecordById").unwrap_err();
        assert_eq!(
            (missing.code, missing.locator.as_deref()),
            ("MissingParameterValue", Some("id"))
        );
    }

    #[test]
    fn xml_requests_carry_filters_with_outer_prefixes_and_cql() {
        // As QGIS MetaSearch (OWSLib) sends it, with prefixes declared on the root only.
        let filter = r#"<?xml version="1.0"?><csw:GetRecords xmlns:csw="http://www.opengis.net/cat/csw/2.0.2" xmlns:ogc="http://www.opengis.net/ogc" xmlns:gml="http://www.opengis.net/gml" xmlns:dc="http://purl.org/dc/elements/1.1/" outputSchema="http://www.opengis.net/cat/csw/2.0.2" outputFormat="application/xml" version="2.0.2" resultType="results" service="CSW" startPosition="0" maxRecords="10"><csw:Query typeNames="csw:Record"><csw:ElementSetName>full</csw:ElementSetName><csw:Constraint version="1.1.0"><ogc:Filter><ogc:And><ogc:PropertyIsLike wildCard="%" singleChar="_" escapeChar="\"><ogc:PropertyName>csw:AnyText</ogc:PropertyName><ogc:Literal>%road%</ogc:Literal></ogc:PropertyIsLike><ogc:BBOX><ogc:PropertyName>ows:BoundingBox</ogc:PropertyName><gml:Envelope srsName="urn:ogc:def:crs:OGC:1.3:CRS84"><gml:lowerCorner>-104 44</gml:lowerCorner><gml:upperCorner>-103 45</gml:upperCorner></gml:Envelope></ogc:BBOX></ogc:And></ogc:Filter></csw:Constraint><ogc:SortBy><ogc:SortProperty><ogc:PropertyName>dc:title</ogc:PropertyName><ogc:SortOrder>DESC</ogc:SortOrder></ogc:SortProperty></ogc:SortBy></csw:Query></csw:GetRecords>"#;
        assert_eq!(ids(&posted(filter).unwrap()), ["sf:roads"]);
        // Latitude first in the URN form.
        let north_east = filter
            .replace(
                "urn:ogc:def:crs:OGC:1.3:CRS84",
                "urn:x-ogc:def:crs:EPSG:6.11:4326",
            )
            .replace("-104 44", "44 -104")
            .replace("-103 45", "45 -103");
        assert_eq!(ids(&posted(&north_east).unwrap()), ["sf:roads"]);
        let cql = r#"<csw:GetRecords xmlns:csw="http://www.opengis.net/cat/csw/2.0.2" service="CSW" version="2.0.2" resultType="results"><csw:Query typeNames="csw:Record"><csw:Constraint version="1.1.0"><csw:CqlText>dc:title &lt;&gt; 'a' AND dc:subject = 'census'</csw:CqlText></csw:Constraint></csw:Query></csw:GetRecords>"#;
        assert_eq!(ids(&posted(cql).unwrap()), ["topp:states"]);
        let by_id = r#"<GetRecordById xmlns="http://www.opengis.net/cat/csw/2.0.2" service="CSW" version="2.0.2"><Id>kr:sido</Id></GetRecordById>"#;
        assert_eq!(ids(&posted(by_id).unwrap()), ["kr:sido"]);
        assert!(
            posted(
                r#"<!DOCTYPE a [<!ENTITY x "y">]><GetCapabilities xmlns="http://www.opengis.net/cat/csw/2.0.2" service="CSW"/>"#
            )
            .is_err()
        );
        assert!(
            posted(r#"<Harvest xmlns="http://www.opengis.net/cat/csw/2.0.2" service="CSW"/>"#)
                .is_err()
        );
    }
}
