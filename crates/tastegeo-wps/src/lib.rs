#![doc = "A `GeoServer`-compatible WPS 1.0.0 with the `JTS:` geometry processes."]
#![forbid(unsafe_code)]

//! `GetCapabilities`, `DescribeProcess` and `Execute` over KVP and XML. Geometry inputs are WKT or
//! `GeoJSON` given inline; references to other servers (`wps:Reference`) are refused, so a request
//! cannot make this server fetch anything. Results come back raw (`RawDataOutput`) or in an
//! `ExecuteResponse` document.

use std::fmt::Write as _;

use geo::algorithm::buffer::{BufferStyle, LineCap, LineJoin};
use geo::{
    Area, BooleanOps, Buffer, Centroid, ConvexHull, Distance, Euclidean, Relate, Simplify,
    Validation,
};
use quick_xml::Reader;
use quick_xml::events::Event;
use tastegeo_geometry::{
    Coordinate, Geometry, GeometryLimits, WktOptions, from_geo, from_geojson_structure,
    from_wkt_structure, to_geo, to_geojson, to_wkt,
};
use thiserror::Error;

const WPS_NS: &str = "http://www.opengis.net/wps/1.0.0";
const OWS_NS: &str = "http://www.opengis.net/ows/1.1";
const WKT: &str = "application/wkt";
const GEOJSON: &str = "application/json";

/// Bounds on one WPS request.
#[derive(Clone, Copy, Debug)]
pub struct WpsLimits {
    pub max_request_bytes: usize,
    pub geometry: GeometryLimits,
    pub max_output_bytes: usize,
}

impl Default for WpsLimits {
    fn default() -> Self {
        Self {
            max_request_bytes: 8 * 1024 * 1024,
            geometry: GeometryLimits {
                max_input_bytes: 8 * 1024 * 1024,
                max_coordinates: 200_000,
                max_collection_depth: 8,
            },
            max_output_bytes: 16 * 1024 * 1024,
        }
    }
}

/// A WPS response: HTTP status, content type and body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WpsResponse {
    pub status: u16,
    pub content_type: String,
    pub body: Vec<u8>,
}

/// An OWS exception (`ows:ExceptionReport`).
#[derive(Clone, Debug, Error, PartialEq, Eq)]
#[error("{code}: {message}")]
pub struct WpsException {
    pub code: &'static str,
    pub locator: Option<String>,
    pub message: String,
}

impl WpsException {
    fn invalid(locator: &str, message: impl Into<String>) -> Self {
        Self {
            code: "InvalidParameterValue",
            locator: Some(locator.to_owned()),
            message: message.into(),
        }
    }

    fn missing(locator: &str) -> Self {
        Self {
            code: "MissingParameterValue",
            locator: Some(locator.to_owned()),
            message: format!("{locator} is required"),
        }
    }

    /// The exception as an `ows:ExceptionReport` response.
    #[must_use]
    pub fn response(&self) -> WpsResponse {
        let mut body = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><ows:ExceptionReport xmlns:ows=\"{OWS_NS}\" version=\"1.1.0\" xml:lang=\"en\"><ows:Exception exceptionCode=\"{}\"",
            self.code
        );
        if let Some(locator) = &self.locator {
            let _ = write!(body, " locator=\"{}\"", escape(locator));
        }
        let _ = write!(
            body,
            "><ows:ExceptionText>{}</ows:ExceptionText></ows:Exception></ows:ExceptionReport>",
            escape(&self.message)
        );
        WpsResponse {
            status: if self.code == "NoApplicableCode" {
                500
            } else {
                400
            },
            content_type: "application/xml".into(),
            body: body.into_bytes(),
        }
    }
}

/// A parsed WPS request.
#[derive(Clone, Debug, PartialEq)]
pub enum WpsRequest {
    GetCapabilities,
    DescribeProcess(Vec<String>),
    Execute(Execute),
}

/// An `Execute` request: the process, its inputs and how the result is returned.
#[derive(Clone, Debug, PartialEq)]
pub struct Execute {
    pub identifier: String,
    pub inputs: Vec<(String, InputValue)>,
    pub output: OutputForm,
}

#[derive(Clone, Debug, PartialEq)]
pub enum InputValue {
    Literal(String),
    Complex {
        mime_type: Option<String>,
        text: String,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum OutputForm {
    /// The result alone, in `mime_type` (WKT by default for geometries).
    Raw { mime_type: Option<String> },
    /// An `ExecuteResponse` document holding the result.
    Document { mime_type: Option<String> },
}

// ── Processes ──────────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Geometry,
    Double,
    Integer,
    Text,
    Boolean,
}

struct InputDef {
    id: &'static str,
    title: &'static str,
    kind: Kind,
    min: u8,
    /// `None` is unbounded.
    max: Option<u8>,
}

struct ProcessDef {
    id: &'static str,
    title: &'static str,
    abstract_text: &'static str,
    inputs: &'static [InputDef],
    output: Kind,
}

const GEOM: InputDef = InputDef {
    id: "geom",
    title: "Input geometry",
    kind: Kind::Geometry,
    min: 1,
    max: Some(1),
};
const A: InputDef = InputDef {
    id: "a",
    title: "First input geometry",
    kind: Kind::Geometry,
    min: 1,
    max: Some(1),
};
const B: InputDef = InputDef {
    id: "b",
    title: "Second input geometry",
    kind: Kind::Geometry,
    min: 1,
    max: Some(1),
};
const PAIR: &[InputDef] = &[A, B];

const PROCESSES: &[ProcessDef] = &[
    ProcessDef {
        id: "JTS:area",
        title: "Area",
        abstract_text: "Returns the area of a geometry, in the units of the geometry. Lines and points have no area.",
        inputs: &[GEOM],
        output: Kind::Double,
    },
    ProcessDef {
        id: "JTS:length",
        title: "Length",
        abstract_text: "Returns the total length of all line segments in a geometry (polygon perimeters included).",
        inputs: &[GEOM],
        output: Kind::Double,
    },
    ProcessDef {
        id: "JTS:centroid",
        title: "Centroid",
        abstract_text: "Returns the geometric centroid of a geometry.",
        inputs: &[GEOM],
        output: Kind::Geometry,
    },
    ProcessDef {
        id: "JTS:envelope",
        title: "Envelope",
        abstract_text: "Returns the smallest bounding box polygon that contains a geometry.",
        inputs: &[GEOM],
        output: Kind::Geometry,
    },
    ProcessDef {
        id: "JTS:convexHull",
        title: "Convex Hull",
        abstract_text: "Returns the smallest convex polygon that contains a geometry.",
        inputs: &[GEOM],
        output: Kind::Geometry,
    },
    ProcessDef {
        id: "JTS:buffer",
        title: "Buffer",
        abstract_text: "Returns a polygonal geometry representing the input geometry enlarged by a given distance.",
        inputs: &[
            GEOM,
            InputDef {
                id: "distance",
                title: "Distance to buffer the input geometry, in the units of the geometry",
                kind: Kind::Double,
                min: 1,
                max: Some(1),
            },
            InputDef {
                id: "quadrantSegments",
                title: "Number determining the style and smoothness of buffer corners",
                kind: Kind::Integer,
                min: 0,
                max: Some(1),
            },
            InputDef {
                id: "capStyle",
                title: "Style for the buffer end caps: Round, Flat or Square",
                kind: Kind::Text,
                min: 0,
                max: Some(1),
            },
        ],
        output: Kind::Geometry,
    },
    ProcessDef {
        id: "JTS:simplify",
        title: "Simplify",
        abstract_text: "Returns a geometry simplified (reduced in vertices) by the Douglas-Peucker algorithm.",
        inputs: &[
            GEOM,
            InputDef {
                id: "distance",
                title: "Simplification distance tolerance, in the units of the geometry",
                kind: Kind::Double,
                min: 1,
                max: Some(1),
            },
        ],
        output: Kind::Geometry,
    },
    ProcessDef {
        id: "JTS:intersection",
        title: "Intersection",
        abstract_text: "Returns the area common to two polygonal geometries.",
        inputs: PAIR,
        output: Kind::Geometry,
    },
    ProcessDef {
        id: "JTS:union",
        title: "Union",
        abstract_text: "Returns the union of any number of polygonal geometries.",
        inputs: &[InputDef {
            id: "geom",
            title: "Input geometries (minimum 2)",
            kind: Kind::Geometry,
            min: 2,
            max: None,
        }],
        output: Kind::Geometry,
    },
    ProcessDef {
        id: "JTS:difference",
        title: "Difference",
        abstract_text: "Returns the part of the first polygonal geometry outside the second.",
        inputs: PAIR,
        output: Kind::Geometry,
    },
    ProcessDef {
        id: "JTS:symDifference",
        title: "Symmetric Difference",
        abstract_text: "Returns the parts of two polygonal geometries that do not overlap.",
        inputs: PAIR,
        output: Kind::Geometry,
    },
    ProcessDef {
        id: "JTS:intersects",
        title: "Intersects",
        abstract_text: "Tests if two geometries have at least one point in common.",
        inputs: PAIR,
        output: Kind::Boolean,
    },
    ProcessDef {
        id: "JTS:contains",
        title: "Contains",
        abstract_text: "Tests if no points of the second geometry lie outside the first and at least one interior point does not.",
        inputs: PAIR,
        output: Kind::Boolean,
    },
    ProcessDef {
        id: "JTS:within",
        title: "Within",
        abstract_text: "Tests if the first geometry lies inside the second.",
        inputs: PAIR,
        output: Kind::Boolean,
    },
    ProcessDef {
        id: "JTS:distance",
        title: "Distance",
        abstract_text: "Returns the minimum distance between two geometries, in the units of the geometries.",
        inputs: PAIR,
        output: Kind::Double,
    },
    ProcessDef {
        id: "JTS:isValid",
        title: "Is Valid",
        abstract_text: "Tests if a geometry is topologically valid.",
        inputs: &[GEOM],
        output: Kind::Boolean,
    },
];

fn process(identifier: &str) -> Result<&'static ProcessDef, WpsException> {
    PROCESSES
        .iter()
        .find(|process| process.id == identifier)
        .ok_or_else(|| {
            WpsException::invalid("Identifier", format!("no process named {identifier}"))
        })
}

/// The identifiers of the offered processes.
#[must_use]
pub fn process_identifiers() -> Vec<&'static str> {
    PROCESSES.iter().map(|process| process.id).collect()
}

// ── Parsing ────────────────────────────────────────────────────────────────────────────────────

/// `name=value@attribute=value;...` of a KVP `DataInputs` (already URL-decoded once).
fn data_inputs(text: &str) -> Result<Vec<(String, InputValue)>, WpsException> {
    let mut inputs = Vec::new();
    for item in text.split(';').filter(|item| !item.trim().is_empty()) {
        let mut parts = item.split('@');
        let first = parts.next().unwrap_or_default();
        let (name, value) = first.split_once('=').ok_or_else(|| {
            WpsException::invalid(
                "DataInputs",
                format!("expected name=value, found {first:?}"),
            )
        })?;
        let mut mime_type = None;
        for attribute in parts {
            if let Some((key, value)) = attribute.split_once('=')
                && (key.eq_ignore_ascii_case("mimeType") || key.eq_ignore_ascii_case("format"))
            {
                mime_type = Some(value.to_owned());
            }
            if attribute.to_ascii_lowercase().starts_with("href=")
                || attribute.to_ascii_lowercase().starts_with("xlink:href=")
            {
                return Err(WpsException::invalid(
                    "DataInputs",
                    "references to other servers are not accepted",
                ));
            }
        }
        let name = name.trim().to_owned();
        inputs.push((
            name,
            match mime_type {
                Some(mime_type) => InputValue::Complex {
                    mime_type: Some(mime_type),
                    text: value.to_owned(),
                },
                None => InputValue::Literal(value.to_owned()),
            },
        ));
    }
    Ok(inputs)
}

/// `result@mimeType=application/json` of a KVP `RawDataOutput` or `ResponseDocument`.
fn output_mime(text: &str) -> Option<String> {
    text.split('@').skip(1).find_map(|attribute| {
        attribute
            .split_once('=')
            .filter(|(key, _)| key.eq_ignore_ascii_case("mimeType"))
            .map(|(_, value)| value.to_owned())
    })
}

/// Reads a KVP (`GET` query or form) request.
///
/// # Errors
/// Returns an OWS exception for a missing or unknown request or malformed inputs.
pub fn parse_kvp(query: &[u8]) -> Result<WpsRequest, WpsException> {
    let pairs = form_urlencoded::parse(query)
        .map(|(key, value)| (key.to_ascii_lowercase(), value.into_owned()))
        .collect::<Vec<_>>();
    let get = |key: &str| {
        pairs
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
    };
    let request = get("request").ok_or_else(|| WpsException::missing("request"))?;
    if let Some(version) = get("version")
        && version != "1.0.0"
    {
        return Err(WpsException::invalid(
            "version",
            "only WPS 1.0.0 is offered",
        ));
    }
    match request.to_ascii_lowercase().as_str() {
        "getcapabilities" => Ok(WpsRequest::GetCapabilities),
        "describeprocess" => {
            let identifier =
                get("identifier").ok_or_else(|| WpsException::missing("identifier"))?;
            Ok(WpsRequest::DescribeProcess(
                identifier
                    .split(',')
                    .map(|value| value.trim().to_owned())
                    .collect(),
            ))
        }
        "execute" => {
            let identifier =
                get("identifier").ok_or_else(|| WpsException::missing("identifier"))?;
            let inputs = get("datainputs")
                .map(data_inputs)
                .transpose()?
                .unwrap_or_default();
            let output = match (get("rawdataoutput"), get("responsedocument")) {
                (Some(raw), _) => OutputForm::Raw {
                    mime_type: output_mime(raw),
                },
                (None, Some(document)) => OutputForm::Document {
                    mime_type: output_mime(document),
                },
                (None, None) => OutputForm::Document { mime_type: None },
            };
            Ok(WpsRequest::Execute(Execute {
                identifier: identifier.to_owned(),
                inputs,
                output,
            }))
        }
        _ => Err(WpsException {
            code: "OperationNotSupported",
            locator: Some("request".into()),
            message: format!("{request} is not a WPS operation"),
        }),
    }
}

fn local(name: &[u8]) -> String {
    let name = String::from_utf8_lossy(name);
    name.rsplit(':').next().unwrap_or(&name).to_owned()
}

fn attribute(element: &quick_xml::events::BytesStart<'_>, wanted: &str) -> Option<String> {
    element.attributes().flatten().find_map(|attribute| {
        (local(attribute.key.as_ref()) == wanted)
            .then(|| String::from_utf8_lossy(attribute.value.as_ref()).into_owned())
    })
}

/// Reads an XML (`POST`) request: `wps:Execute`, `wps:GetCapabilities` or `wps:DescribeProcess`.
///
/// # Errors
/// Returns an OWS exception for malformed or oversized XML, references or embedded GML.
#[allow(clippy::too_many_lines)]
pub fn parse_xml(body: &[u8], limits: &WpsLimits) -> Result<WpsRequest, WpsException> {
    if body.len() > limits.max_request_bytes {
        return Err(WpsException::invalid("request", "the request is too large"));
    }
    let lowercase = body.iter().map(u8::to_ascii_lowercase).collect::<Vec<_>>();
    if lowercase.windows(9).any(|window| window == b"<!doctype")
        || lowercase.windows(8).any(|window| window == b"<!entity")
    {
        return Err(WpsException::invalid(
            "request",
            "document type declarations are not accepted",
        ));
    }
    let malformed = |_| WpsException::invalid("request", "the request is not well-formed XML");
    let mut reader = Reader::from_reader(body);
    reader.config_mut().trim_text(false);
    let mut stack = Vec::<String>::new();
    let mut root = None::<String>;
    let mut identifier = None::<String>;
    let mut identifiers = Vec::new();
    let mut inputs = Vec::new();
    let mut current_input = None::<String>;
    let mut complex_mime = None::<String>;
    let mut text = String::new();
    let mut output = OutputForm::Document { mime_type: None };
    loop {
        match reader.read_event().map_err(malformed)? {
            Event::Start(element) => {
                let name = local(element.name().as_ref());
                if stack.len() >= 32 {
                    return Err(WpsException::invalid(
                        "request",
                        "the request is nested too deeply",
                    ));
                }
                if root.is_none() {
                    root = Some(name.clone());
                }
                if stack.iter().any(|parent| parent == "ComplexData") {
                    return Err(WpsException::invalid(
                        "DataInputs",
                        "embedded XML (GML) inputs are not supported; send WKT or GeoJSON",
                    ));
                }
                match name.as_str() {
                    "Reference" => {
                        return Err(WpsException::invalid(
                            "DataInputs",
                            "references to other servers are not accepted",
                        ));
                    }
                    "ComplexData" => complex_mime = attribute(&element, "mimeType"),
                    "RawDataOutput" => {
                        output = OutputForm::Raw {
                            mime_type: attribute(&element, "mimeType"),
                        };
                    }
                    "Output"
                        if stack
                            .last()
                            .is_some_and(|parent| parent == "ResponseDocument") =>
                    {
                        output = OutputForm::Document {
                            mime_type: attribute(&element, "mimeType"),
                        };
                    }
                    "Input" => current_input = None,
                    _ => {}
                }
                text.clear();
                stack.push(name);
            }
            Event::Empty(element) => {
                let name = local(element.name().as_ref());
                if root.is_none() {
                    root = Some(name.clone());
                }
                match name.as_str() {
                    "Reference" => {
                        return Err(WpsException::invalid(
                            "DataInputs",
                            "references to other servers are not accepted",
                        ));
                    }
                    "RawDataOutput" => {
                        output = OutputForm::Raw {
                            mime_type: attribute(&element, "mimeType"),
                        };
                    }
                    _ => {}
                }
            }
            Event::Text(value) => {
                text.push_str(
                    &value
                        .decode()
                        .map_err(|_| WpsException::invalid("request", "bad text"))?,
                );
                let _ = &value;
            }
            Event::CData(value) => text.push_str(&String::from_utf8_lossy(value.as_ref())),
            Event::GeneralRef(reference) => {
                let name = String::from_utf8_lossy(reference.as_ref()).into_owned();
                text.push_str(match name.as_str() {
                    "lt" => "<",
                    "gt" => ">",
                    "amp" => "&",
                    "quot" => "\"",
                    "apos" => "'",
                    _ => return Err(WpsException::invalid("request", "unknown entity")),
                });
            }
            Event::End(_) => {
                let name = stack.pop().unwrap_or_default();
                let parent = stack.last().map(String::as_str);
                match (name.as_str(), parent) {
                    ("Identifier", Some("Execute" | "DescribeProcess")) => {
                        identifier = Some(text.trim().to_owned());
                        identifiers.push(text.trim().to_owned());
                    }
                    ("Identifier", Some("Input")) => current_input = Some(text.trim().to_owned()),
                    ("LiteralData", Some("Data")) => {
                        let name = current_input
                            .clone()
                            .ok_or_else(|| WpsException::missing("Input/Identifier"))?;
                        inputs.push((name, InputValue::Literal(text.trim().to_owned())));
                    }
                    ("ComplexData", Some("Data")) => {
                        let name = current_input
                            .clone()
                            .ok_or_else(|| WpsException::missing("Input/Identifier"))?;
                        inputs.push((
                            name,
                            InputValue::Complex {
                                mime_type: complex_mime.take(),
                                text: text.trim().to_owned(),
                            },
                        ));
                    }
                    _ => {}
                }
                text.clear();
            }
            Event::Eof => break,
            _ => {}
        }
    }
    match root.as_deref() {
        Some("GetCapabilities") => Ok(WpsRequest::GetCapabilities),
        Some("DescribeProcess") => Ok(WpsRequest::DescribeProcess(identifiers)),
        Some("Execute") => Ok(WpsRequest::Execute(Execute {
            identifier: identifier.ok_or_else(|| WpsException::missing("Identifier"))?,
            inputs,
            output,
        })),
        _ => Err(WpsException::invalid("request", "not a WPS request")),
    }
}

// ── Execution ──────────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Geometry(Geometry),
    Double(f64),
    Boolean(bool),
}

fn decode_geometry(
    name: &str,
    value: &InputValue,
    limits: &WpsLimits,
) -> Result<Geometry, WpsException> {
    let (mime_type, text) = match value {
        InputValue::Literal(text) => (None, text.as_str()),
        InputValue::Complex { mime_type, text } => (mime_type.as_deref(), text.as_str()),
    };
    let base = mime_type.map(|mime| {
        mime.split(';')
            .next()
            .unwrap_or(mime)
            .trim()
            .to_ascii_lowercase()
    });
    let geojson = match base.as_deref() {
        Some("application/json" | "application/geo+json" | "json") => true,
        Some("application/wkt" | "text/plain" | "text/wkt") => false,
        Some(other) => {
            return Err(WpsException::invalid(
                name,
                format!(
                    "{other} geometries are not supported; send application/wkt or application/json"
                ),
            ));
        }
        None => text.trim_start().starts_with('{'),
    };
    let geometry = if geojson {
        from_geojson_structure(text.as_bytes(), limits.geometry)
    } else {
        from_wkt_structure(text, limits.geometry).map(|decoded| decoded.geometry)
    };
    geometry.map_err(|error| WpsException::invalid(name, format!("not a valid geometry: {error}")))
}

fn number(name: &str, value: &InputValue) -> Result<f64, WpsException> {
    let InputValue::Literal(text) = value else {
        return Err(WpsException::invalid(name, "a number is expected"));
    };
    text.trim()
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite() && value.abs() <= 1e12)
        .ok_or_else(|| WpsException::invalid(name, format!("{text:?} is not a number")))
}

fn polygons(name: &str, geometry: &Geometry) -> Result<geo::MultiPolygon<f64>, WpsException> {
    match to_geo(geometry) {
        geo::Geometry::Polygon(polygon) => Ok(geo::MultiPolygon::new(vec![polygon])),
        geo::Geometry::MultiPolygon(polygons) => Ok(polygons),
        _ => Err(WpsException::invalid(
            name,
            "this process takes polygon or multipolygon geometries",
        )),
    }
}

fn segments_length(geometry: &Geometry) -> f64 {
    fn line(points: &[Coordinate]) -> f64 {
        points
            .windows(2)
            .map(|pair| (pair[1].x - pair[0].x).hypot(pair[1].y - pair[0].y))
            .sum()
    }
    match geometry {
        Geometry::Point(_) | Geometry::MultiPoint(_) => 0.0,
        Geometry::LineString(points) => line(points),
        Geometry::Polygon(rings) => rings.iter().map(|ring| line(ring)).sum(),
        Geometry::MultiLineString(lines) => lines.iter().map(|points| line(points)).sum(),
        Geometry::MultiPolygon(polygons) => polygons.iter().flatten().map(|ring| line(ring)).sum(),
        Geometry::GeometryCollection(items) => items.iter().map(segments_length).sum(),
    }
}

fn multipolygon(value: geo::MultiPolygon<f64>) -> Geometry {
    from_geo(&geo::Geometry::MultiPolygon(value))
}

#[allow(clippy::too_many_lines)]
fn run(process: &ProcessDef, execute: &Execute, limits: &WpsLimits) -> Result<Value, WpsException> {
    for (name, _) in &execute.inputs {
        if !process.inputs.iter().any(|input| input.id == name) {
            return Err(WpsException::invalid(
                name,
                format!("{} has no input {name}", process.id),
            ));
        }
    }
    for input in process.inputs {
        let count = execute
            .inputs
            .iter()
            .filter(|(name, _)| name == input.id)
            .count();
        if count < usize::from(input.min) {
            return Err(WpsException::missing(input.id));
        }
        if input.max.is_some_and(|max| count > usize::from(max)) || count > 64 {
            return Err(WpsException::invalid(input.id, "too many values"));
        }
    }
    let value = |name: &str| {
        execute
            .inputs
            .iter()
            .find(|(input, _)| input == name)
            .map(|(_, value)| value)
    };
    let geometry = |name: &str| -> Result<Geometry, WpsException> {
        decode_geometry(
            name,
            value(name).ok_or_else(|| WpsException::missing(name))?,
            limits,
        )
    };
    let pair =
        || -> Result<(Geometry, Geometry), WpsException> { Ok((geometry("a")?, geometry("b")?)) };
    Ok(match process.id {
        "JTS:area" => Value::Double(to_geo(&geometry("geom")?).unsigned_area()),
        "JTS:length" => Value::Double(segments_length(&geometry("geom")?)),
        "JTS:centroid" => {
            let point = to_geo(&geometry("geom")?).centroid().ok_or_else(|| {
                WpsException::invalid("geom", "an empty geometry has no centroid")
            })?;
            Value::Geometry(Geometry::Point(Some(Coordinate::xy(point.x(), point.y()))))
        }
        "JTS:envelope" => {
            let envelope = geometry("geom")?.envelope().ok_or_else(|| {
                WpsException::invalid("geom", "an empty geometry has no envelope")
            })?;
            Value::Geometry(Geometry::Polygon(vec![vec![
                Coordinate::xy(envelope.min_x, envelope.min_y),
                Coordinate::xy(envelope.max_x, envelope.min_y),
                Coordinate::xy(envelope.max_x, envelope.max_y),
                Coordinate::xy(envelope.min_x, envelope.max_y),
                Coordinate::xy(envelope.min_x, envelope.min_y),
            ]]))
        }
        "JTS:convexHull" => Value::Geometry(from_geo(&geo::Geometry::Polygon(
            to_geo(&geometry("geom")?).convex_hull(),
        ))),
        "JTS:buffer" => {
            let distance = number(
                "distance",
                value("distance").ok_or_else(|| WpsException::missing("distance"))?,
            )?;
            let segments = value("quadrantSegments")
                .map(|value| number("quadrantSegments", value))
                .transpose()?
                .unwrap_or(8.0);
            if !(1.0..=64.0).contains(&segments) || segments.fract() != 0.0 {
                return Err(WpsException::invalid(
                    "quadrantSegments",
                    "quadrantSegments must be a whole number from 1 to 64",
                ));
            }
            let angle = std::f64::consts::FRAC_PI_2 / segments;
            let cap = match value("capStyle") {
                None => LineCap::Round(angle),
                Some(InputValue::Literal(text) | InputValue::Complex { text, .. }) => {
                    match text.trim().to_ascii_lowercase().as_str() {
                        "round" => LineCap::Round(angle),
                        "flat" | "butt" => LineCap::Butt,
                        "square" => LineCap::Square,
                        _ => {
                            return Err(WpsException::invalid(
                                "capStyle",
                                "capStyle must be Round, Flat or Square",
                            ));
                        }
                    }
                }
            };
            let style = BufferStyle::new(distance)
                .line_cap(cap)
                .line_join(LineJoin::Round(angle));
            Value::Geometry(multipolygon(
                to_geo(&geometry("geom")?).buffer_with_style(style),
            ))
        }
        "JTS:simplify" => {
            let tolerance = number(
                "distance",
                value("distance").ok_or_else(|| WpsException::missing("distance"))?,
            )?;
            let simplified = match to_geo(&geometry("geom")?) {
                geo::Geometry::LineString(line) => {
                    geo::Geometry::LineString(line.simplify(tolerance))
                }
                geo::Geometry::MultiLineString(lines) => {
                    geo::Geometry::MultiLineString(lines.simplify(tolerance))
                }
                geo::Geometry::Polygon(polygon) => {
                    geo::Geometry::Polygon(polygon.simplify(tolerance))
                }
                geo::Geometry::MultiPolygon(polygons) => {
                    geo::Geometry::MultiPolygon(polygons.simplify(tolerance))
                }
                other => other,
            };
            Value::Geometry(from_geo(&simplified))
        }
        "JTS:intersection" | "JTS:difference" | "JTS:symDifference" => {
            let (first, second) = pair()?;
            let (first, second) = (polygons("a", &first)?, polygons("b", &second)?);
            Value::Geometry(multipolygon(match process.id {
                "JTS:intersection" => first.intersection(&second),
                "JTS:difference" => first.difference(&second),
                _ => first.xor(&second),
            }))
        }
        "JTS:union" => {
            let mut union = geo::MultiPolygon::new(Vec::new());
            for (name, input) in execute.inputs.iter().filter(|(name, _)| name == "geom") {
                union = union.union(&polygons(name, &decode_geometry(name, input, limits)?)?);
            }
            Value::Geometry(multipolygon(union))
        }
        "JTS:intersects" | "JTS:contains" | "JTS:within" => {
            let (first, second) = pair()?;
            let matrix = to_geo(&first).relate(&to_geo(&second));
            Value::Boolean(match process.id {
                "JTS:intersects" => matrix.is_intersects(),
                "JTS:contains" => matrix.is_contains(),
                _ => matrix.is_within(),
            })
        }
        "JTS:distance" => {
            let (first, second) = pair()?;
            Value::Double(Euclidean.distance(&to_geo(&first), &to_geo(&second)))
        }
        "JTS:isValid" => Value::Boolean(to_geo(&geometry("geom")?).is_valid()),
        other => {
            return Err(WpsException {
                code: "NoApplicableCode",
                locator: None,
                message: format!("{other} is not implemented"),
            });
        }
    })
}

/// Runs one WPS request and writes its response; `online_resource` is this service's URL.
#[must_use]
pub fn handle(request: &WpsRequest, online_resource: &str, limits: &WpsLimits) -> WpsResponse {
    let result = match request {
        WpsRequest::GetCapabilities => Ok(xml(capabilities(online_resource))),
        WpsRequest::DescribeProcess(identifiers) => describe(identifiers).map(xml),
        WpsRequest::Execute(execute) => execute_response(execute, online_resource, limits),
    };
    result.unwrap_or_else(|exception| exception.response())
}

fn xml(body: String) -> WpsResponse {
    WpsResponse {
        status: 200,
        content_type: "application/xml".into(),
        body: body.into_bytes(),
    }
}

fn execute_response(
    execute: &Execute,
    online_resource: &str,
    limits: &WpsLimits,
) -> Result<WpsResponse, WpsException> {
    let process = process(&execute.identifier)?;
    let value = run(process, execute, limits)?;
    let requested = match &execute.output {
        OutputForm::Raw { mime_type } | OutputForm::Document { mime_type } => mime_type.as_deref(),
    };
    let (mime_type, text) = match &value {
        Value::Geometry(geometry) => {
            let geojson = requested.is_some_and(|mime| {
                let mime = mime.to_ascii_lowercase();
                mime.contains("json")
            });
            if let Some(mime) = requested
                && !geojson
                && !mime.eq_ignore_ascii_case(WKT)
                && !mime.eq_ignore_ascii_case("text/plain")
            {
                return Err(WpsException::invalid(
                    "mimeType",
                    format!("results are given as {WKT} or {GEOJSON}, not {mime}"),
                ));
            }
            let text = if geojson {
                to_geojson(geometry, limits.geometry)
                    .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
            } else {
                to_wkt(geometry, WktOptions::default(), limits.geometry)
            }
            .map_err(|error| WpsException {
                code: "NoApplicableCode",
                locator: None,
                message: format!("the result could not be encoded: {error}"),
            })?;
            (if geojson { GEOJSON } else { WKT }, text)
        }
        Value::Double(number) => ("text/plain", number.to_string()),
        Value::Boolean(flag) => ("text/plain", flag.to_string()),
    };
    if text.len() > limits.max_output_bytes {
        return Err(WpsException {
            code: "NoApplicableCode",
            locator: None,
            message: "the result is larger than this server returns".into(),
        });
    }
    if matches!(execute.output, OutputForm::Raw { .. }) {
        return Ok(WpsResponse {
            status: 200,
            content_type: mime_type.into(),
            body: text.into_bytes(),
        });
    }
    let data = match &value {
        Value::Geometry(_) => format!(
            "<wps:ComplexData mimeType=\"{mime_type}\">{}</wps:ComplexData>",
            escape(&text)
        ),
        Value::Double(_) => {
            format!("<wps:LiteralData dataType=\"xs:double\">{text}</wps:LiteralData>")
        }
        Value::Boolean(_) => {
            format!("<wps:LiteralData dataType=\"xs:boolean\">{text}</wps:LiteralData>")
        }
    };
    Ok(xml(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><wps:ExecuteResponse xmlns:wps=\"{WPS_NS}\" xmlns:ows=\"{OWS_NS}\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" service=\"WPS\" version=\"1.0.0\" xml:lang=\"en\" serviceInstance=\"{}\"><wps:Process wps:processVersion=\"1.0.0\"><ows:Identifier>{}</ows:Identifier><ows:Title>{}</ows:Title></wps:Process><wps:Status creationTime=\"{}\"><wps:ProcessSucceeded>Process succeeded.</wps:ProcessSucceeded></wps:Status><wps:ProcessOutputs><wps:Output><ows:Identifier>result</ows:Identifier><ows:Title>result</ows:Title><wps:Data>{data}</wps:Data></wps:Output></wps:ProcessOutputs></wps:ExecuteResponse>",
        escape(&format!(
            "{online_resource}?service=WPS&request=GetCapabilities"
        )),
        process.id,
        escape(process.title),
        chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now())
            .format("%Y-%m-%dT%H:%M:%S%.3fZ"),
    )))
}

// ── Documents ──────────────────────────────────────────────────────────────────────────────────

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn capabilities(online_resource: &str) -> String {
    let href = escape(online_resource);
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><wps:Capabilities xmlns:wps=\"{WPS_NS}\" xmlns:ows=\"{OWS_NS}\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" service=\"WPS\" version=\"1.0.0\" xml:lang=\"en\"><ows:ServiceIdentification><ows:Title>TASTEGEO Web Processing Service</ows:Title><ows:Abstract>Geometry processes compatible with GeoServer's JTS processes.</ows:Abstract><ows:ServiceType>WPS</ows:ServiceType><ows:ServiceTypeVersion>1.0.0</ows:ServiceTypeVersion></ows:ServiceIdentification><ows:OperationsMetadata>"
    );
    for operation in ["GetCapabilities", "DescribeProcess", "Execute"] {
        let _ = write!(
            out,
            "<ows:Operation name=\"{operation}\"><ows:DCP><ows:HTTP><ows:Get xlink:href=\"{href}?\"/><ows:Post xlink:href=\"{href}\"/></ows:HTTP></ows:DCP></ows:Operation>"
        );
    }
    out.push_str("</ows:OperationsMetadata><wps:ProcessOfferings>");
    for process in PROCESSES {
        let _ = write!(
            out,
            "<wps:Process wps:processVersion=\"1.0.0\"><ows:Identifier>{}</ows:Identifier><ows:Title>{}</ows:Title><ows:Abstract>{}</ows:Abstract></wps:Process>",
            process.id,
            escape(process.title),
            escape(process.abstract_text)
        );
    }
    out.push_str("</wps:ProcessOfferings><wps:Languages><wps:Default><ows:Language>en-US</ows:Language></wps:Default><wps:Supported><ows:Language>en-US</ows:Language></wps:Supported></wps:Languages></wps:Capabilities>");
    out
}

fn literal_type(kind: Kind) -> (&'static str, &'static str) {
    match kind {
        Kind::Double => ("xs:double", "Double"),
        Kind::Integer => ("xs:int", "Integer"),
        Kind::Boolean => ("xs:boolean", "Boolean"),
        Kind::Text | Kind::Geometry => ("xs:string", "String"),
    }
}

const GEOMETRY_FORMATS: &str = "<Default><Format><MimeType>application/wkt</MimeType></Format></Default><Supported><Format><MimeType>application/wkt</MimeType></Format><Format><MimeType>application/json</MimeType></Format></Supported>";

fn describe(identifiers: &[String]) -> Result<String, WpsException> {
    let wanted = if identifiers
        .iter()
        .any(|identifier| identifier.eq_ignore_ascii_case("all"))
    {
        PROCESSES.iter().collect::<Vec<_>>()
    } else {
        identifiers
            .iter()
            .map(|identifier| process(identifier))
            .collect::<Result<Vec<_>, _>>()?
    };
    if wanted.is_empty() {
        return Err(WpsException::missing("identifier"));
    }
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><wps:ProcessDescriptions xmlns:wps=\"{WPS_NS}\" xmlns:ows=\"{OWS_NS}\" service=\"WPS\" version=\"1.0.0\" xml:lang=\"en\">"
    );
    for process in wanted {
        let _ = write!(
            out,
            "<ProcessDescription wps:processVersion=\"1.0.0\" statusSupported=\"false\" storeSupported=\"false\"><ows:Identifier>{}</ows:Identifier><ows:Title>{}</ows:Title><ows:Abstract>{}</ows:Abstract><DataInputs>",
            process.id,
            escape(process.title),
            escape(process.abstract_text)
        );
        for input in process.inputs {
            let max = input
                .max
                .map_or_else(|| "unbounded".to_owned(), |max| max.to_string());
            let _ = write!(
                out,
                "<Input maxOccurs=\"{max}\" minOccurs=\"{}\"><ows:Identifier>{}</ows:Identifier><ows:Title>{}</ows:Title>",
                input.min,
                input.id,
                escape(input.title)
            );
            if input.kind == Kind::Geometry {
                let _ = write!(out, "<ComplexData>{GEOMETRY_FORMATS}</ComplexData>");
            } else {
                let (reference, name) = literal_type(input.kind);
                let _ = write!(
                    out,
                    "<LiteralData><ows:DataType ows:reference=\"{reference}\">{name}</ows:DataType><ows:AnyValue/></LiteralData>"
                );
            }
            out.push_str("</Input>");
        }
        out.push_str("</DataInputs><ProcessOutputs><Output><ows:Identifier>result</ows:Identifier><ows:Title>result</ows:Title>");
        if process.output == Kind::Geometry {
            let _ = write!(out, "<ComplexOutput>{GEOMETRY_FORMATS}</ComplexOutput>");
        } else {
            let (reference, name) = literal_type(process.output);
            let _ = write!(
                out,
                "<LiteralOutput><ows:DataType ows:reference=\"{reference}\">{name}</ows:DataType></LiteralOutput>"
            );
        }
        out.push_str("</Output></ProcessOutputs></ProcessDescription>");
    }
    out.push_str("</wps:ProcessDescriptions>");
    Ok(out)
}
