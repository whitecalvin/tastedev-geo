//! Reads KVP and XML requests into the same parameters, then checks them once.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use tastegeo_filter::{Expression, FilterLimits, parse_cql, parse_filter_xml};

use crate::{
    CswException, CswRequest, ElementSet, GetRecords, NAMESPACE, OutputSchema, VERSION, iso,
};

/// Records in one answer unless the request says otherwise.
const DEFAULT_MAX: usize = 10;
const MAX_DEPTH: usize = 64;

/// Request parameters by lower-case name.
#[derive(Default)]
struct Parameters {
    single: BTreeMap<String, String>,
    elements: Vec<String>,
    ids: Vec<String>,
    /// Property and whether it is descending.
    sort: Vec<(String, bool)>,
}

impl Parameters {
    fn get(&self, name: &str) -> Option<&str> {
        self.single
            .get(name)
            .map(|value| value.trim())
            .filter(|value| !value.is_empty())
    }

    fn count(&self, name: &'static str, missing: usize) -> Result<usize, CswException> {
        self.get(&name.to_ascii_lowercase())
            .map_or(Ok(missing), |value| {
                value.parse().map_err(|_| {
                    CswException::invalid(name, format!("{name} is a whole number from 0"))
                })
            })
    }
}

fn list(value: &str) -> impl Iterator<Item = String> + '_ {
    value
        .split(',')
        .map(str::trim)
        .filter(|one| !one.is_empty())
        .map(ToOwned::to_owned)
}

/// Reads a query string (or a form body).
///
/// # Errors
/// Returns the exception to answer with.
pub fn parse_kvp(query: &[u8]) -> Result<CswRequest, CswException> {
    let mut parameters = Parameters::default();
    for (name, value) in form_urlencoded::parse(query) {
        parameters
            .single
            .entry(name.to_ascii_lowercase())
            .or_insert_with(|| value.into_owned());
    }
    if let Some(value) = parameters.get("elementname").map(ToOwned::to_owned) {
        parameters.elements = list(&value).collect();
    }
    if let Some(value) = parameters.get("id").map(ToOwned::to_owned) {
        parameters.ids = list(&value).collect();
    }
    if let Some(value) = parameters.get("sortby").map(ToOwned::to_owned) {
        // `dc:title:A` ascending, `dc:title:D` descending.
        parameters.sort = list(&value)
            .map(|one| match one.rsplit_once(':') {
                Some((name, "D" | "d")) => (name.to_owned(), true),
                Some((name, "A" | "a")) => (name.to_owned(), false),
                _ => (one, false),
            })
            .collect();
    }
    let constraint = parameters
        .get("constraint")
        .map(|text| match parameters.get("constraintlanguage") {
            Some(language) if language.eq_ignore_ascii_case("FILTER") => filter_parameter(text),
            Some(language) if language.eq_ignore_ascii_case("CQL_TEXT") => cql(text),
            Some(_) => Err(CswException::invalid(
                "constraintLanguage",
                "constraintLanguage is FILTER or CQL_TEXT",
            )),
            None => Err(CswException::new(
                "MissingParameterValue",
                "constraintLanguage",
                "a constraint needs constraintLanguage",
            )),
        })
        .transpose()?;
    build(&parameters, constraint)
}

fn cql(text: &str) -> Result<Expression, CswException> {
    parse_cql(text, FilterLimits::default())
        .map_err(|error| CswException::invalid("constraint", error.to_string()))
}

/// Prefixes clients write in property names without declaring them.
fn usual_prefixes() -> Vec<(String, String)> {
    [
        ("xmlns:apiso", "http://www.opengis.net/cat/csw/apiso/1.0"),
        ("xmlns:csw", NAMESPACE),
        ("xmlns:dc", "http://purl.org/dc/elements/1.1/"),
        ("xmlns:dct", "http://purl.org/dc/terms/"),
        ("xmlns:gmd", iso::NAMESPACE),
        ("xmlns:gml", "http://www.opengis.net/gml"),
        ("xmlns:ogc", "http://www.opengis.net/ogc"),
        ("xmlns:ows", "http://www.opengis.net/ows"),
    ]
    .map(|(name, value)| (name.to_owned(), value.to_owned()))
    .to_vec()
}

/// A filter document given as a parameter.
fn filter_parameter(text: &str) -> Result<Expression, CswException> {
    let mut reader = Reader::from_str(text);
    loop {
        let before = usize::try_from(reader.buffer_position()).map_err(|_| unreadable())?;
        match reader.read_event().map_err(|_| unreadable())? {
            Event::Start(element) | Event::Empty(element) => {
                let scope = [usual_prefixes(), declarations(&element)?];
                let xml = standalone(&text[before..], &scope).ok_or_else(unreadable)?;
                return filter(&xml);
            }
            Event::Decl(_) | Event::Comment(_) | Event::Text(_) => {}
            _ => return Err(unreadable()),
        }
    }
}

fn filter(text: &str) -> Result<Expression, CswException> {
    parse_filter_xml(text.as_bytes(), FilterLimits::default())
        .map_err(|error| CswException::invalid("constraint", error.to_string()))
}

#[allow(clippy::too_many_lines)]
fn build(
    parameters: &Parameters,
    constraint: Option<Expression>,
) -> Result<CswRequest, CswException> {
    if parameters
        .get("service")
        .is_some_and(|service| !service.eq_ignore_ascii_case("CSW"))
    {
        return Err(CswException::invalid("service", "service is CSW"));
    }
    let Some(request) = parameters.get("request") else {
        return Err(CswException::new(
            "MissingParameterValue",
            "request",
            "request is missing",
        ));
    };
    if request.eq_ignore_ascii_case("GetCapabilities") {
        if let Some(accepted) = parameters.get("acceptversions")
            && !list(accepted).any(|one| one == VERSION)
        {
            return Err(CswException::new(
                "VersionNegotiationFailed",
                "acceptVersions",
                format!("this catalogue offers version {VERSION}"),
            ));
        }
        return Ok(CswRequest::GetCapabilities(
            parameters
                .single
                .get("sections")
                // An empty list asks for no section, unlike none at all.
                .map(|sections| match list(sections).collect::<Vec<_>>() {
                    none if none.is_empty() => vec![String::new()],
                    some => some,
                })
                .unwrap_or_default(),
        ));
    }
    if parameters
        .get("version")
        .is_some_and(|version| version != VERSION)
    {
        return Err(CswException::invalid(
            "version",
            format!("version is {VERSION}"),
        ));
    }
    let schema = match parameters.get("outputschema") {
        None | Some(NAMESPACE | "csw:Record") => OutputSchema::DublinCore,
        Some(iso::NAMESPACE | "gmd:MD_Metadata") => OutputSchema::Iso,
        Some(_) => {
            return Err(CswException::invalid(
                "outputSchema",
                format!("outputSchema is {NAMESPACE} or {}", iso::NAMESPACE),
            ));
        }
    };
    if parameters
        .get("outputformat")
        .is_some_and(|format| !matches!(format, "application/xml" | "text/xml"))
    {
        return Err(CswException::invalid(
            "outputFormat",
            "outputFormat is application/xml",
        ));
    }
    let element_set = parameters
        .get("elementsetname")
        .map_or(Ok(ElementSet::default()), ElementSet::parse)?;
    match request.to_ascii_lowercase().as_str() {
        "describerecord" => {
            if parameters.get("schemalanguage").is_some_and(|language| {
                !matches!(
                    language,
                    "http://www.w3.org/XML/Schema"
                        | "http://www.w3.org/2001/XMLSchema"
                        | "XMLSCHEMA"
                )
            }) {
                return Err(CswException::invalid(
                    "schemaLanguage",
                    "schemaLanguage is http://www.w3.org/XML/Schema",
                ));
            }
            let types = parameters.get("typename");
            check_types("typeName", types)?;
            let asked = |name: &str| types.is_none_or(|types| types.contains(name));
            Ok(CswRequest::DescribeRecord {
                record: asked("Record"),
                metadata: asked("MD_Metadata"),
            })
        }
        "getrecordbyid" if parameters.ids.is_empty() => Err(CswException::new(
            "MissingParameterValue",
            "id",
            "id is missing",
        )),
        "getrecordbyid" => Ok(CswRequest::GetRecordById {
            ids: parameters.ids.clone(),
            element_set,
            schema,
        }),
        "getrecords" => records_request(parameters, element_set, schema, constraint),
        _ => Err(CswException::new(
            "OperationNotSupported",
            request,
            "this catalogue answers GetCapabilities, DescribeRecord, GetRecords and GetRecordById",
        )),
    }
}

fn records_request(
    parameters: &Parameters,
    element_set: ElementSet,
    schema: OutputSchema,
    constraint: Option<Expression>,
) -> Result<CswRequest, CswException> {
    let types = parameters.get("typenames").ok_or_else(|| {
        CswException::new("MissingParameterValue", "typeNames", "typeNames is missing")
    })?;
    check_types("typeNames", Some(types))?;
    if types.split([',', ' ']).any(|name| {
        matches!(
            name.rsplit(':').next(),
            Some("BriefRecord" | "SummaryRecord")
        )
    }) {
        return Err(CswException::invalid(
            "typeNames",
            "brief and summary records are views; query csw:Record with ElementSetName",
        ));
    }
    let mut query = GetRecords {
        results: match parameters.get("resulttype") {
            None | Some("hits" | "validate") => false,
            Some("results") => true,
            Some(_) => {
                return Err(CswException::invalid(
                    "resultType",
                    "resultType is hits, results or validate",
                ));
            }
        },
        // Some clients count from 0.
        start: parameters.count("startPosition", 1)?.max(1),
        max: parameters.count("maxRecords", DEFAULT_MAX)?,
        element_set,
        schema,
        constraint,
        echo: (parameters.get("resulttype") == Some("validate")).then(|| {
            format!(
                "<csw:GetRecords xmlns:csw=\"{NAMESPACE}\" xmlns:gmd=\"{}\" service=\"CSW\" version=\"{VERSION}\" resultType=\"validate\"><csw:Query typeNames=\"{}\"/></csw:GetRecords>",
                iso::NAMESPACE,
                crate::escape(&types.replace(',', " ")),
            )
        }),
        ..GetRecords::default()
    };
    if schema == OutputSchema::Iso && !parameters.elements.is_empty() {
        return Err(CswException::invalid(
            "ElementName",
            "single elements are for csw:Record; ask for an element set",
        ));
    }
    for name in &parameters.elements {
        query.add_element(name)?;
    }
    for (name, descending) in &parameters.sort {
        query.add_sort(name, *descending)?;
    }
    Ok(CswRequest::GetRecords(Box::new(query)))
}

fn check_types(locator: &'static str, names: Option<&str>) -> Result<(), CswException> {
    let known = |name: &str| {
        matches!(
            name.rsplit(':').next(),
            Some("Record" | "BriefRecord" | "SummaryRecord" | "MD_Metadata")
        )
    };
    if names.is_some_and(|names| {
        names
            .split([',', ' '])
            .any(|name| !name.is_empty() && !known(name))
    }) {
        return Err(CswException::invalid(
            locator,
            "this catalogue holds csw:Record and gmd:MD_Metadata",
        ));
    }
    Ok(())
}

fn unreadable() -> CswException {
    CswException {
        code: "NoApplicableCode",
        locator: None,
        message: "the XML request could not be read".to_owned(),
    }
}

/// The namespace declarations of an element: attribute name and its value as written.
fn declarations(element: &BytesStart<'_>) -> Result<Vec<(String, String)>, CswException> {
    let mut found = Vec::new();
    for attribute in element.attributes() {
        let attribute = attribute.map_err(|_| unreadable())?;
        let name = String::from_utf8_lossy(attribute.key.as_ref()).into_owned();
        if name == "xmlns" || name.starts_with("xmlns:") {
            found.push((name, String::from_utf8_lossy(&attribute.value).into_owned()));
        }
    }
    Ok(found)
}

/// A filter element cut out of a document, with the prefixes declared around it.
fn standalone(text: &str, scope: &[Vec<(String, String)>]) -> Option<String> {
    let name_end = text.find(|character: char| {
        character.is_ascii_whitespace() || matches!(character, '>' | '/')
    })?;
    let (own, outer) = scope.split_last()?;
    // The innermost declaration of a prefix wins.
    let inherited = outer
        .iter()
        .flatten()
        .filter(|(name, _)| !own.iter().any(|(one, _)| one == name))
        .map(|(name, value)| (name, value))
        .collect::<BTreeMap<_, _>>();
    let mut xml = text[..name_end].to_owned();
    for (name, value) in inherited {
        let _ = write!(xml, " {name}=\"{}\"", value.replace('"', "&quot;"));
    }
    xml.push_str(&text[name_end..]);
    Some(xml)
}

/// What the text of an element (by the names of its parent and itself) sets.
fn set_text(parameters: &mut Parameters, parent: &str, name: &str, text: String) {
    match (parent, name) {
        (_, "ElementName") => parameters.elements.push(text),
        (_, "Id") => parameters.ids.push(text),
        ("SortProperty", "PropertyName") => parameters.sort.push((text, false)),
        ("SortProperty", "SortOrder") => {
            if let Some(last) = parameters.sort.last_mut() {
                last.1 = text.eq_ignore_ascii_case("DESC");
            }
        }
        (_, "ElementSetName" | "TypeName" | "CqlText") => {
            parameters.single.insert(name.to_ascii_lowercase(), text);
        }
        ("AcceptVersions", "Version") | ("Sections", "Section") => {
            let list = parameters
                .single
                .entry(parent.to_ascii_lowercase())
                .or_default();
            list.push(',');
            list.push_str(&text);
        }
        _ => {}
    }
}

/// The attributes of the request or its `Query`, by lower-case name.
fn set_attributes(
    parameters: &mut Parameters,
    element: &BytesStart<'_>,
) -> Result<(), CswException> {
    for attribute in element.attributes() {
        let attribute = attribute.map_err(|_| unreadable())?;
        let key = String::from_utf8_lossy(attribute.key.as_ref()).to_ascii_lowercase();
        let value = String::from_utf8_lossy(&attribute.value);
        let value = quick_xml::escape::unescape(&value).map_err(|_| unreadable())?;
        if key != "request" {
            parameters.single.insert(key, value.into_owned());
        }
    }
    Ok(())
}

/// Reads an XML request.
///
/// # Errors
/// Returns the exception to answer with; documents with a DTD are refused.
#[allow(clippy::too_many_lines)]
pub fn parse_xml(body: &[u8], max_bytes: usize) -> Result<CswRequest, CswException> {
    let document = std::str::from_utf8(body)
        .ok()
        .filter(|document| document.len() <= max_bytes)
        .ok_or_else(unreadable)?;
    let mut reader = Reader::from_str(document);
    let mut parameters = Parameters::default();
    // Names and texts of the open elements, and the prefixes each declares.
    let mut open = Vec::<(String, String)>::new();
    let mut scope = vec![usual_prefixes()];
    // Where the filter starts, and how deep it is.
    let mut filter_start = None;
    let mut constraint = None;
    let mut root = 0;
    loop {
        let before = usize::try_from(reader.buffer_position()).map_err(|_| unreadable())?;
        let event = reader.read_event().map_err(|_| unreadable())?;
        let mut closes = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                let second_root = open.is_empty() && parameters.get("request").is_some();
                if open.len() >= MAX_DEPTH || second_root {
                    return Err(unreadable());
                }
                let name = String::from_utf8_lossy(element.local_name().as_ref()).into_owned();
                if filter_start.is_none() {
                    if open.is_empty() {
                        root = before;
                        parameters.single.insert("request".to_owned(), name.clone());
                    }
                    if open.is_empty() || name == "Query" {
                        set_attributes(&mut parameters, &element)?;
                    }
                    if name == "Filter" {
                        filter_start = Some((before, open.len()));
                    }
                }
                scope.push(declarations(&element)?);
                open.push((name, String::new()));
            }
            Event::Text(text) => {
                let text = text.decode().map_err(|_| unreadable())?;
                match open.last_mut() {
                    Some((_, current)) => current.push_str(&text),
                    None if text.trim().trim_start_matches('\u{feff}').is_empty() => {}
                    None => return Err(unreadable()),
                }
            }
            Event::CData(text) => {
                let text = text.decode().map_err(|_| unreadable())?;
                open.last_mut().ok_or_else(unreadable)?.1.push_str(&text);
            }
            Event::GeneralRef(reference) => {
                let name = reference.decode().map_err(|_| unreadable())?;
                let text = format!("&{name};");
                let text = quick_xml::escape::unescape(&text).map_err(|_| unreadable())?;
                open.last_mut().ok_or_else(unreadable)?.1.push_str(&text);
            }
            Event::End(_) => closes = true,
            Event::DocType(_) | Event::PI(_) => return Err(unreadable()),
            Event::Eof => break,
            Event::Decl(_) | Event::Comment(_) => {}
        }
        if closes {
            let (name, text) = open.pop().ok_or_else(unreadable)?;
            match filter_start {
                Some((start, depth)) if depth == open.len() => {
                    let end =
                        usize::try_from(reader.buffer_position()).map_err(|_| unreadable())?;
                    let xml = document
                        .get(start..end)
                        .and_then(|text| standalone(text, &scope))
                        .ok_or_else(unreadable)?;
                    constraint = Some(filter(&xml)?);
                    filter_start = None;
                }
                Some(_) => {}
                None => {
                    let parent = open.last().map_or("", |(parent, _)| parent.as_str());
                    // The default namespace must be the catalogue's for a name without a prefix.
                    if name == "TypeName"
                        && !text.contains(':')
                        && !scope.iter().flatten().any(|(name, _)| name == "xmlns")
                    {
                        return Err(CswException::invalid(
                            "typeName",
                            "the namespace of the type name is not given",
                        ));
                    }
                    set_text(&mut parameters, parent, &name, text.trim().to_owned());
                }
            }
            scope.pop();
        }
    }
    if !open.is_empty() {
        return Err(unreadable());
    }
    if let Some(text) = parameters.get("cqltext") {
        constraint = Some(cql(text)?);
    }
    let mut request = build(&parameters, constraint)?;
    if let CswRequest::GetRecords(query) = &mut request
        && let Some(echo) = &mut query.echo
    {
        document[root..].trim_end().clone_into(echo);
    }
    Ok(request)
}
