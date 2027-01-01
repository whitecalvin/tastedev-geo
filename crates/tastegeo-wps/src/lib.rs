#![doc = "A `GeoServer`-compatible WPS 1.0.0 with the `JTS:` geometry processes."]
#![forbid(unsafe_code)]

//! `GetCapabilities`, `DescribeProcess` and `Execute` over KVP and XML. Geometry inputs are WKT,
//! `GeoJSON` or GML given inline. Feature inputs (`vec:` processes) name a layer of this server the
//! way `GeoServer` does, by a `wps:Reference` to its internal WFS (`http://geoserver/wfs`); the
//! caller reads those features ([`layer_references`]) with its own permissions and hands them to
//! [`handle_with_features`]. References to any other address are refused, so a request cannot make
//! this server fetch anything. Results come back raw (`RawDataOutput`) or in an `ExecuteResponse`.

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

mod features;

pub use features::Layer;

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
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><ows:ExceptionReport xmlns:ows=\"{OWS_NS}\" version=\"1.1.0\" xml:lang=\"en-US\"><ows:Exception exceptionCode=\"{}\"",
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
    /// `GeoServer`'s `GetExecutionStatus` for a stored execution (its `statusLocation`).
    GetExecutionStatus(String),
    /// `GeoServer`'s `Dismiss`: stops a stored execution and forgets it.
    Dismiss(String),
    /// `GeoServer`'s `GetExecutionResult`: the file a stored execution produced (`gs:Download`).
    GetExecutionResult(String),
}

/// `GeoServer`'s `gs:Download`: a layer's features cut by a filter and a region, reprojected and
/// written in a download format. The server runs it, since it reads the layer as the caller.
pub const DOWNLOAD_PROCESS: &str = "gs:Download";

/// Download formats `gs:Download` writes: (`outputFormat` names, WFS `outputFormat`, extension).
pub const DOWNLOAD_FORMATS: &[(&[&str], &str, &str)] = &[
    (&["application/zip", "shape-zip"], "SHAPE-ZIP", "zip"),
    (
        &["application/json", "json", "geojson"],
        "application/json",
        "json",
    ),
    (
        &["application/geopackage+sqlite3", "geopackage", "gpkg"],
        "geopackage",
        "gpkg",
    ),
    (
        &[
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            "excel2007",
            "xlsx",
        ],
        "excel2007",
        "xlsx",
    ),
    (&["application/dxf", "dxf"], "dxf", "dxf"),
    (
        &["application/flatgeobuf", "flatgeobuf", "fgb"],
        "application/flatgeobuf",
        "fgb",
    ),
    (
        &["application/vnd.apache.parquet", "geoparquet", "parquet"],
        "geoparquet",
        "parquet",
    ),
    (
        &["application/vnd.google-earth.kml+xml", "kml"],
        "application/vnd.google-earth.kml+xml",
        "kml",
    ),
    (&["text/csv", "csv"], "csv", "csv"),
];

/// The WFS `outputFormat` and file extension of a `gs:Download` `outputFormat`.
#[must_use]
pub fn download_format(requested: &str) -> Option<(&'static str, &'static str)> {
    let requested = requested.trim().to_ascii_lowercase();
    DOWNLOAD_FORMATS
        .iter()
        .find(|(names, _, _)| names.contains(&requested.as_str()))
        .map(|(_, wfs, extension)| (*wfs, *extension))
}

/// An `Execute` request: the process, its inputs and how the result is returned.
#[derive(Clone, Debug, PartialEq)]
pub struct Execute {
    pub identifier: String,
    pub inputs: Vec<(String, InputValue)>,
    pub output: OutputForm,
    /// `storeExecuteResponse="true"`: run in the background and answer with a `statusLocation`.
    pub store: bool,
    /// `status="true"`: report progress at the `statusLocation` while it runs.
    pub status: bool,
}

/// Where a stored execution stands, for its status document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecutionPhase {
    Accepted,
    Started { percent: u8 },
}

#[derive(Clone, Debug, PartialEq)]
pub enum InputValue {
    Literal(String),
    Complex {
        mime_type: Option<String>,
        text: String,
    },
    /// A `wps:Reference`: its address and the type names its request body asks for.
    Reference {
        href: String,
        type_names: Vec<String>,
    },
}

/// A layer a `vec:` process reads: the input it fills, the type name and an optional CQL filter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayerReference {
    pub input: String,
    pub type_name: String,
    pub cql_filter: Option<String>,
}

impl LayerReference {
    fn key(&self) -> String {
        format!(
            "{}|{}",
            self.type_name,
            self.cql_filter.as_deref().unwrap_or_default()
        )
    }
}

/// Features of the referenced layers, by [`LayerReference`] (see [`handle_with_features`]).
#[derive(Clone, Debug, Default)]
pub struct FeatureInputs(std::collections::BTreeMap<String, Layer>);

impl FeatureInputs {
    /// Records bare geometries read for `reference`.
    pub fn insert(&mut self, reference: &LayerReference, geometries: Vec<Geometry>) {
        self.0
            .insert(reference.key(), Layer::of_geometries(geometries));
    }

    /// Records the `GeoJSON` `FeatureCollection` the WFS returned for `reference`.
    ///
    /// # Errors
    /// Returns an OWS exception when the document is not a readable feature collection.
    pub fn insert_geojson(
        &mut self,
        reference: &LayerReference,
        body: &[u8],
        limits: GeometryLimits,
    ) -> Result<(), WpsException> {
        let layer = features::from_geojson(body, limits).map_err(|message| WpsException {
            code: "NoApplicableCode",
            locator: Some(reference.input.clone()),
            message: format!("{}: {message}", reference.type_name),
        })?;
        self.0.insert(reference.key(), layer);
        Ok(())
    }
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
    /// Features of a layer of this server (`wps:Reference` to `http://geoserver/wfs`).
    Features,
    Double,
    Integer,
    Text,
    Boolean,
    /// A file in one of [`DOWNLOAD_FORMATS`] (`gs:Download`).
    File,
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
const FEATURES: InputDef = InputDef {
    id: "features",
    title: "Input feature collection (a layer of this server)",
    kind: Kind::Features,
    min: 1,
    max: Some(1),
};

const ATTRIBUTE: InputDef = InputDef {
    id: "attribute",
    title: "Attribute to keep (repeat for several; all when none)",
    kind: Kind::Text,
    min: 0,
    max: None,
};
const FILTER: InputDef = InputDef {
    id: "filter",
    title: "CQL filter the features must pass",
    kind: Kind::Text,
    min: 0,
    max: Some(1),
};
const CLIP: InputDef = InputDef {
    id: "clip",
    title: "Polygon to clip to",
    kind: Kind::Geometry,
    min: 1,
    max: Some(1),
};
const DISTANCE: InputDef = InputDef {
    id: "distance",
    title: "Buffer distance, in the units of the features",
    kind: Kind::Double,
    min: 1,
    max: Some(1),
};
const DISTANCE_ATTRIBUTE: InputDef = InputDef {
    id: "attributeName",
    title: "Attribute holding each feature's own distance",
    kind: Kind::Text,
    min: 0,
    max: Some(1),
};

const fn text(id: &'static str, title: &'static str, min: u8) -> InputDef {
    InputDef {
        id,
        title,
        kind: Kind::Text,
        min,
        max: Some(1),
    }
}

const PROCESSES: &[ProcessDef] = &[
    ProcessDef {
        id: DOWNLOAD_PROCESS,
        title: "Download",
        abstract_text: "Downloads the features of a layer of this server, filtered by CQL and by a region of interest, optionally reprojected, as a shapefile zip, GeoJSON, GeoPackage, Excel, DXF, FlatGeobuf, GeoParquet, KML or CSV file.",
        inputs: &[
            text("layerName", "Layer to download (workspace:name)", 1),
            FILTER,
            text(
                "outputFormat",
                "Format of the file (for example application/zip, application/geopackage+sqlite3, excel2007)",
                1,
            ),
            text(
                "targetCRS",
                "Coordinate system of the file (for example EPSG:4326); the layer's when missing",
                0,
            ),
            InputDef {
                id: "ROI",
                title: "Region of interest: only features intersecting it",
                kind: Kind::Geometry,
                min: 0,
                max: Some(1),
            },
            text(
                "roiCRS",
                "Coordinate system of the region of interest (EPSG:4326 when missing)",
                0,
            ),
        ],
        output: Kind::File,
    },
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
        id: "vec:Count",
        title: "Count Features",
        abstract_text: "Computes the number of features in a feature collection.",
        inputs: &[FEATURES],
        output: Kind::Integer,
    },
    ProcessDef {
        id: "vec:Bounds",
        title: "Bounds",
        abstract_text: "Computes the bounding box of the input features, as a polygon.",
        inputs: &[FEATURES],
        output: Kind::Geometry,
    },
    ProcessDef {
        id: "vec:CollectGeometries",
        title: "Collect Geometries",
        abstract_text: "Collects the default geometries of the input features into one geometry collection.",
        inputs: &[FEATURES],
        output: Kind::Geometry,
    },
    ProcessDef {
        id: "vec:Query",
        title: "Query",
        abstract_text: "Keeps the features that pass a CQL filter, with only the attributes asked for.",
        inputs: &[FEATURES, ATTRIBUTE, FILTER],
        output: Kind::Features,
    },
    ProcessDef {
        id: "vec:Clip",
        title: "Clip",
        abstract_text: "Clips the features to a polygon; features outside it are dropped.",
        inputs: &[FEATURES, CLIP],
        output: Kind::Features,
    },
    ProcessDef {
        id: "vec:BufferFeatureCollection",
        title: "Buffer Features",
        abstract_text: "Buffers every feature by a distance, or by the value of an attribute.",
        inputs: &[FEATURES, DISTANCE, DISTANCE_ATTRIBUTE],
        output: Kind::Features,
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
        let mut href = None;
        for attribute in parts {
            if let Some((key, value)) = attribute.split_once('=') {
                if key.eq_ignore_ascii_case("mimeType") || key.eq_ignore_ascii_case("format") {
                    mime_type = Some(value.to_owned());
                }
                if key.eq_ignore_ascii_case("href") || key.eq_ignore_ascii_case("xlink:href") {
                    href = Some(value.to_owned());
                }
            }
        }
        let name = name.trim().to_owned();
        inputs.push((
            name,
            match (href, mime_type) {
                (Some(href), _) => InputValue::Reference {
                    href,
                    type_names: Vec::new(),
                },
                (None, Some(mime_type)) => InputValue::Complex {
                    mime_type: Some(mime_type),
                    text: value.to_owned(),
                },
                (None, None) => InputValue::Literal(value.to_owned()),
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
        "getcapabilities" => {
            negotiate_version(
                get("acceptversions")
                    .into_iter()
                    .flat_map(|list| list.split(',')),
            )?;
            Ok(WpsRequest::GetCapabilities)
        }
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
        "getexecutionstatus" | "dismiss" | "getexecutionresult" => {
            let id = get("executionid").ok_or_else(|| WpsException::missing("executionId"))?;
            if id.is_empty()
                || id.len() > 64
                || !id
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || character == '-')
            {
                return Err(WpsException::invalid(
                    "executionId",
                    "not an execution identifier",
                ));
            }
            Ok(match request.to_ascii_lowercase().as_str() {
                "dismiss" => WpsRequest::Dismiss(id.to_owned()),
                "getexecutionresult" => WpsRequest::GetExecutionResult(id.to_owned()),
                _ => WpsRequest::GetExecutionStatus(id.to_owned()),
            })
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
            let flag = |key: &str| get(key).is_some_and(|value| value.eq_ignore_ascii_case("true"));
            Ok(WpsRequest::Execute(Execute {
                identifier: identifier.to_owned(),
                inputs,
                output,
                store: flag("storeexecuteresponse"),
                status: flag("status"),
            }))
        }
        _ => Err(WpsException {
            code: "OperationNotSupported",
            locator: Some("request".into()),
            message: format!("{request} is not a WPS operation"),
        }),
    }
}

/// Refuses a `GetCapabilities` whose `AcceptVersions` leave 1.0.0 out. No version accepts any.
fn negotiate_version<'a>(accepted: impl Iterator<Item = &'a str>) -> Result<(), WpsException> {
    let mut accepted = accepted
        .map(str::trim)
        .filter(|one| !one.is_empty())
        .peekable();
    if accepted.peek().is_some() && !accepted.any(|one| one == "1.0.0") {
        return Err(WpsException {
            code: "VersionNegotiationFailed",
            locator: Some("AcceptVersions".into()),
            message: "only WPS 1.0.0 is offered".into(),
        });
    }
    Ok(())
}

fn local(name: &[u8]) -> String {
    let name = String::from_utf8_lossy(name);
    name.rsplit(':').next().unwrap_or(&name).to_owned()
}

fn attribute(element: &quick_xml::events::BytesStart<'_>, wanted: &str) -> Option<String> {
    element.attributes().flatten().find_map(|attribute| {
        (local(attribute.key.as_ref()) == wanted).then(|| {
            let raw = String::from_utf8_lossy(attribute.value.as_ref());
            quick_xml::escape::unescape(&raw)
                .map_or_else(|_| raw.to_string(), std::borrow::Cow::into_owned)
        })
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
    let mut versions = Vec::new();
    let mut inputs = Vec::new();
    let mut current_input = None::<String>;
    let mut complex_mime = None::<String>;
    // Where the content of the open ComplexData starts, to keep embedded XML (GML) as written.
    let mut complex_start = None::<usize>;
    let mut reference = None::<(String, Vec<String>)>;
    let mut text = String::new();
    let mut output = OutputForm::Document { mime_type: None };
    let mut store = false;
    let mut status = false;
    let flag = |element: &quick_xml::events::BytesStart<'_>, name: &str| {
        attribute(element, name).is_some_and(|value| value.eq_ignore_ascii_case("true"))
    };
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
                // Inside a reference body (a WFS GetFeature), note the type names it asks for.
                if let Some((_, names)) = reference.as_mut() {
                    for key in ["typeName", "typeNames"] {
                        if let Some(value) = attribute(&element, key) {
                            names.extend(value.split(',').map(|name| name.trim().to_owned()));
                        }
                    }
                }
                let in_complex = stack.iter().any(|parent| parent == "ComplexData");
                match name.as_str() {
                    _ if in_complex => {}
                    "Reference" => {
                        reference =
                            Some((attribute(&element, "href").unwrap_or_default(), Vec::new()));
                    }
                    "ComplexData" => {
                        complex_mime = attribute(&element, "mimeType");
                        complex_start = usize::try_from(reader.buffer_position()).ok();
                    }
                    "RawDataOutput" => {
                        output = OutputForm::Raw {
                            mime_type: attribute(&element, "mimeType"),
                        };
                    }
                    "ResponseDocument" => {
                        store = flag(&element, "storeExecuteResponse");
                        status = flag(&element, "status");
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
                if let Some((_, names)) = reference.as_mut() {
                    for key in ["typeName", "typeNames"] {
                        if let Some(value) = attribute(&element, key) {
                            names.extend(value.split(',').map(|name| name.trim().to_owned()));
                        }
                    }
                }
                match name.as_str() {
                    "Reference" => {
                        let name = current_input
                            .clone()
                            .ok_or_else(|| WpsException::missing("Input/Identifier"))?;
                        inputs.push((
                            name,
                            InputValue::Reference {
                                href: attribute(&element, "href").unwrap_or_default(),
                                type_names: Vec::new(),
                            },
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
            Event::End(end) => {
                let name = stack.pop().unwrap_or_default();
                let parent = stack.last().map(String::as_str);
                if name == "Reference"
                    && let Some((href, type_names)) = reference.take()
                {
                    let input = current_input
                        .clone()
                        .ok_or_else(|| WpsException::missing("Input/Identifier"))?;
                    inputs.push((input, InputValue::Reference { href, type_names }));
                }
                // Embedded XML (GML) is kept as written, between the ComplexData tags.
                if name == "ComplexData"
                    && let Some(start) = complex_start.take()
                {
                    let close = end.name().as_ref().len() + 3;
                    let stop = usize::try_from(reader.buffer_position())
                        .unwrap_or(0)
                        .saturating_sub(close);
                    if let Some(raw) = body.get(start..stop)
                        && raw.contains(&b'<')
                        && !String::from_utf8_lossy(raw)
                            .trim_start()
                            .starts_with("<![CDATA[")
                    {
                        text = String::from_utf8_lossy(raw).into_owned();
                    }
                }
                match (name.as_str(), parent) {
                    ("Identifier", Some("Execute" | "DescribeProcess")) => {
                        identifier = Some(text.trim().to_owned());
                        identifiers.push(text.trim().to_owned());
                    }
                    ("Version", Some("AcceptVersions")) => versions.push(text.trim().to_owned()),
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
        Some("GetCapabilities") => {
            negotiate_version(versions.iter().map(String::as_str))?;
            Ok(WpsRequest::GetCapabilities)
        }
        Some("DescribeProcess") => Ok(WpsRequest::DescribeProcess(identifiers)),
        Some("Execute") => Ok(WpsRequest::Execute(Execute {
            identifier: identifier.ok_or_else(|| WpsException::missing("Identifier"))?,
            inputs,
            output,
            store,
            status,
        })),
        _ => Err(WpsException::invalid("request", "not a WPS request")),
    }
}

// ── Layer references ───────────────────────────────────────────────────────────────────────────

/// `GeoServer`'s address for its own WFS inside a WPS request — the only reference accepted.
const INTERNAL_WFS: &str = "http://geoserver/wfs";

/// The layer and filter a `wps:Reference` input names; anything but the internal WFS is refused.
fn layer_reference(input: &str, value: &InputValue) -> Result<LayerReference, WpsException> {
    let InputValue::Reference { href, type_names } = value else {
        return Err(WpsException::invalid(
            input,
            "a feature collection is given by a reference to a layer (http://geoserver/wfs)",
        ));
    };
    let lower = href.trim().to_ascii_lowercase();
    let internal = lower == INTERNAL_WFS
        || lower.starts_with(&format!("{INTERNAL_WFS}?"))
        || lower.starts_with(&format!("{INTERNAL_WFS}/"));
    if !internal {
        return Err(WpsException::invalid(
            input,
            "references to other servers are not accepted",
        ));
    }
    let query = href.split_once('?').map_or("", |(_, query)| query);
    let pairs = form_urlencoded::parse(query.as_bytes())
        .map(|(key, value)| (key.to_ascii_lowercase(), value.into_owned()))
        .collect::<Vec<_>>();
    let get = |key: &str| {
        pairs
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.clone())
    };
    let mut names = type_names.clone();
    if let Some(value) = get("typenames").or_else(|| get("typename")) {
        names.extend(value.split(',').map(|name| name.trim().to_owned()));
    }
    names.retain(|name| !name.is_empty());
    names.dedup();
    let [type_name] = names.as_slice() else {
        return Err(WpsException::invalid(
            input,
            "the reference names exactly one layer (typeName)",
        ));
    };
    if type_name.len() > 256
        || type_name
            .chars()
            .any(|character| character.is_control() || matches!(character, '&' | '?' | '#'))
    {
        return Err(WpsException::invalid(input, "invalid layer name"));
    }
    Ok(LayerReference {
        input: input.to_owned(),
        type_name: type_name.clone(),
        cql_filter: get("cql_filter").filter(|filter| !filter.trim().is_empty()),
    })
}

/// The layers an `Execute` request reads, for the caller to fetch with its own permissions.
///
/// # Errors
/// Returns an OWS exception for a reference to another server or one naming no single layer.
pub fn layer_references(request: &WpsRequest) -> Result<Vec<LayerReference>, WpsException> {
    let WpsRequest::Execute(execute) = request else {
        return Ok(Vec::new());
    };
    execute
        .inputs
        .iter()
        .filter(|(_, value)| matches!(value, InputValue::Reference { .. }))
        .map(|(name, value)| layer_reference(name, value))
        .collect()
}

// ── Execution ──────────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Geometry(Geometry),
    Features(Layer),
    Double(f64),
    Integer(u64),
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
        InputValue::Reference { .. } => {
            // A reference to another server is refused as such first.
            layer_reference(name, value)?;
            return Err(WpsException::invalid(
                name,
                "a geometry is given inline (WKT, GeoJSON or GML), not by reference",
            ));
        }
    };
    let gml = mime_type.is_some_and(|mime| {
        let mime = mime.to_ascii_lowercase();
        mime.contains("gml") || mime.starts_with("text/xml") || mime.starts_with("application/xml")
    }) || (mime_type.is_none() && text.trim_start().starts_with('<'));
    if gml {
        let limits = tastegeo_filter::FilterLimits {
            max_input_bytes: limits.geometry.max_input_bytes,
            ..tastegeo_filter::FilterLimits::default()
        };
        return tastegeo_filter::parse_gml_geometry(text.trim().as_bytes(), limits)
            .map(|(geometry, _)| geometry)
            .map_err(|error| {
                WpsException::invalid(name, format!("not a valid GML geometry: {error}"))
            });
    }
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
                    "{other} geometries are not supported; send application/wkt, application/json or GML"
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
    let (InputValue::Literal(text) | InputValue::Complex { text, .. }) = value else {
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

/// `vec:Query`: the features passing `filter` (CQL), with only `attributes` (all when empty).
fn query_layer(
    source: &Layer,
    attributes: &[String],
    filter: Option<&str>,
) -> Result<Layer, WpsException> {
    for name in attributes {
        if !source.schema.attributes.iter().any(|one| one.name == *name) {
            return Err(WpsException::invalid(
                "attribute",
                format!("the features have no attribute {name}"),
            ));
        }
    }
    let expression = filter
        .filter(|text| !text.is_empty())
        .map(|text| {
            tastegeo_filter::parse_cql(text, tastegeo_filter::FilterLimits::default())
                .map_err(|error| WpsException::invalid("filter", error.to_string()))
        })
        .transpose()?;
    let mut layer = source.clone();
    if let Some(expression) = &expression {
        let mut kept = Vec::with_capacity(layer.features.len());
        for feature in layer.features {
            if tastegeo_filter::evaluate(expression, &feature, &source.schema)
                .map_err(|error| WpsException::invalid("filter", error.to_string()))?
            {
                kept.push(feature);
            }
        }
        layer.features = kept;
    }
    if !attributes.is_empty() {
        let keep =
            |name: &str| name == features::GEOMETRY || attributes.iter().any(|one| one == name);
        layer
            .schema
            .attributes
            .retain(|attribute| keep(&attribute.name));
        for feature in &mut layer.features {
            feature.values.retain(|name, _| keep(name));
        }
    }
    Ok(layer)
}

/// The layer with every geometry replaced; features whose geometry maps to `None` are dropped.
fn map_geometries(
    source: &Layer,
    mut map: impl FnMut(&Geometry) -> Result<Option<Geometry>, WpsException>,
) -> Result<Layer, WpsException> {
    let mut layer = source.clone();
    let mut kept = Vec::with_capacity(layer.features.len());
    for mut feature in layer.features {
        let Some(tastegeo_datastore_api::Value::Geometry(geometry)) =
            feature.values.get(features::GEOMETRY)
        else {
            continue;
        };
        if let Some(mapped) = map(geometry)? {
            feature.values.insert(
                features::GEOMETRY.to_owned(),
                tastegeo_datastore_api::Value::Geometry(mapped),
            );
            kept.push(feature);
        }
    }
    layer.features = kept;
    Ok(layer)
}

/// The part of `geometry` inside `clip`, or `None` when nothing is left.
fn clip_geometry(geometry: &Geometry, clip: &geo::MultiPolygon<f64>) -> Option<Geometry> {
    use geo::Contains as _;
    let clipped = match to_geo(geometry) {
        geo::Geometry::Polygon(polygon) => {
            geo::Geometry::MultiPolygon(geo::MultiPolygon::new(vec![polygon]).intersection(clip))
        }
        geo::Geometry::MultiPolygon(polygons) => {
            geo::Geometry::MultiPolygon(polygons.intersection(clip))
        }
        geo::Geometry::LineString(line) => {
            geo::Geometry::MultiLineString(clip.clip(&geo::MultiLineString::new(vec![line]), false))
        }
        geo::Geometry::MultiLineString(lines) => {
            geo::Geometry::MultiLineString(clip.clip(&lines, false))
        }
        geo::Geometry::Point(point) => {
            if clip.contains(&point) {
                geo::Geometry::Point(point)
            } else {
                return None;
            }
        }
        geo::Geometry::MultiPoint(points) => geo::Geometry::MultiPoint(geo::MultiPoint::new(
            points
                .0
                .into_iter()
                .filter(|point| clip.contains(point))
                .collect(),
        )),
        _ => return None,
    };
    let empty = match &clipped {
        geo::Geometry::MultiPolygon(value) => value.0.is_empty(),
        geo::Geometry::MultiLineString(value) => value.0.is_empty(),
        geo::Geometry::MultiPoint(value) => value.0.is_empty(),
        _ => false,
    };
    (!empty).then(|| from_geo(&clipped))
}

/// Checks that an `Execute` names a known process and gives each input as often as allowed.
///
/// # Errors
/// Returns an OWS exception for an unknown process or input, or a missing or repeated one.
pub fn check_inputs(execute: &Execute) -> Result<(), WpsException> {
    check_process_inputs(process(&execute.identifier)?, execute)
}

fn check_process_inputs(process: &ProcessDef, execute: &Execute) -> Result<(), WpsException> {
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
    Ok(())
}

#[allow(clippy::too_many_lines)]
fn run(
    process: &ProcessDef,
    execute: &Execute,
    limits: &WpsLimits,
    features: &FeatureInputs,
) -> Result<Value, WpsException> {
    check_process_inputs(process, execute)?;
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
    let layer = |name: &str| -> Result<&Layer, WpsException> {
        let value = value(name).ok_or_else(|| WpsException::missing(name))?;
        let reference = layer_reference(name, value)?;
        features
            .0
            .get(&reference.key())
            .ok_or_else(|| WpsException {
                code: "NoApplicableCode",
                locator: Some(name.to_owned()),
                message: format!("the features of {} were not read", reference.type_name),
            })
    };
    Ok(match process.id {
        DOWNLOAD_PROCESS => {
            return Err(WpsException {
                code: "OperationNotSupported",
                locator: Some("Identifier".into()),
                message: "gs:Download runs on the server".into(),
            });
        }
        "vec:Count" => {
            Value::Integer(u64::try_from(layer("features")?.features.len()).unwrap_or(u64::MAX))
        }
        "vec:Query" => {
            let texts = |name: &str| {
                execute
                    .inputs
                    .iter()
                    .filter(move |(input, _)| input == name)
                    .map(|(_, value)| match value {
                        InputValue::Literal(text) | InputValue::Complex { text, .. } => {
                            Ok(text.trim().to_owned())
                        }
                        InputValue::Reference { .. } => {
                            Err(WpsException::invalid(name, "a literal value is expected"))
                        }
                    })
                    .collect::<Result<Vec<_>, _>>()
            };
            Value::Features(query_layer(
                layer("features")?,
                &texts("attribute")?,
                texts("filter")?.first().map(String::as_str),
            )?)
        }
        "vec:Clip" => {
            let clip = polygons("clip", &geometry("clip")?)?;
            Value::Features(map_geometries(layer("features")?, |geometry| {
                Ok(clip_geometry(geometry, &clip))
            })?)
        }
        "vec:BufferFeatureCollection" => {
            let distance = number(
                "distance",
                value("distance").ok_or_else(|| WpsException::missing("distance"))?,
            )?;
            let attribute = match value("attributeName") {
                Some(InputValue::Literal(text) | InputValue::Complex { text, .. })
                    if !text.trim().is_empty() =>
                {
                    Some(text.trim().to_owned())
                }
                _ => None,
            };
            let source = layer("features")?;
            if let Some(name) = &attribute
                && !source.schema.attributes.iter().any(|one| one.name == *name)
            {
                return Err(WpsException::invalid(
                    "attributeName",
                    format!("the features have no attribute {name}"),
                ));
            }
            let mut buffered = source.clone();
            for feature in &mut buffered.features {
                let own = attribute
                    .as_ref()
                    .and_then(|name| match feature.values.get(name) {
                        Some(tastegeo_datastore_api::Value::Int32(value)) => {
                            Some(f64::from(*value))
                        }
                        #[allow(clippy::cast_precision_loss, reason = "distances")]
                        Some(tastegeo_datastore_api::Value::Int64(value)) => Some(*value as f64),
                        Some(tastegeo_datastore_api::Value::Float64(value)) => Some(*value),
                        _ => None,
                    });
                let width = own.unwrap_or(distance);
                if let Some(tastegeo_datastore_api::Value::Geometry(geometry)) =
                    feature.values.get_mut(features::GEOMETRY)
                {
                    let style = BufferStyle::new(width);
                    *geometry = multipolygon(to_geo(geometry).buffer_with_style(style));
                }
            }
            Value::Features(buffered)
        }
        "vec:Bounds" => {
            let envelope = layer("features")?
                .geometries()
                .filter_map(Geometry::envelope)
                .reduce(|left, right| {
                    left.expand(right.min_x, right.min_y)
                        .expand(right.max_x, right.max_y)
                })
                .ok_or_else(|| {
                    WpsException::invalid("features", "the features have no geometry")
                })?;
            let corner = |x: f64, y: f64| Coordinate { x, y, z: None };
            Value::Geometry(Geometry::Polygon(vec![vec![
                corner(envelope.min_x, envelope.min_y),
                corner(envelope.max_x, envelope.min_y),
                corner(envelope.max_x, envelope.max_y),
                corner(envelope.min_x, envelope.max_y),
                corner(envelope.min_x, envelope.min_y),
            ]]))
        }
        "vec:CollectGeometries" => Value::Geometry(Geometry::GeometryCollection(
            layer("features")?.geometries().cloned().collect(),
        )),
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
                Some(InputValue::Reference { .. }) => {
                    return Err(WpsException::invalid(
                        "capStyle",
                        "capStyle is a literal value",
                    ));
                }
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
    handle_with_features(request, online_resource, limits, &FeatureInputs::default())
}

/// [`handle`] with the geometries of the layers the request references ([`layer_references`]).
#[must_use]
pub fn handle_with_features(
    request: &WpsRequest,
    online_resource: &str,
    limits: &WpsLimits,
    features: &FeatureInputs,
) -> WpsResponse {
    let result = match request {
        WpsRequest::GetCapabilities => Ok(xml(capabilities(online_resource))),
        WpsRequest::DescribeProcess(identifiers) => describe(identifiers).map(xml),
        WpsRequest::Execute(execute) => {
            execute_response(execute, online_resource, limits, features)
        }
        // Stored executions live in the server that runs them.
        WpsRequest::GetExecutionStatus(_)
        | WpsRequest::Dismiss(_)
        | WpsRequest::GetExecutionResult(_) => Err(WpsException {
            code: "OperationNotSupported",
            locator: Some("request".into()),
            message: "this service keeps no stored executions".into(),
        }),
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
    features: &FeatureInputs,
) -> Result<WpsResponse, WpsException> {
    let process = process(&execute.identifier)?;
    let value = run(process, execute, limits, features)?;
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
        Value::Features(layer) => {
            if let Some(mime) = requested
                && !mime.to_ascii_lowercase().contains("json")
            {
                return Err(WpsException::invalid(
                    "mimeType",
                    format!("feature collections are given as {GEOJSON}, not {mime}"),
                ));
            }
            let text =
                features::to_geojson(layer, limits.geometry).map_err(|message| WpsException {
                    code: "NoApplicableCode",
                    locator: None,
                    message,
                })?;
            (GEOJSON, text)
        }
        Value::Double(number) => ("text/plain", number.to_string()),
        Value::Integer(number) => ("text/plain", number.to_string()),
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
        Value::Geometry(_) | Value::Features(_) => format!(
            "<wps:ComplexData mimeType=\"{mime_type}\">{}</wps:ComplexData>",
            escape(&text)
        ),
        Value::Double(_) => {
            format!("<wps:LiteralData dataType=\"xs:double\">{text}</wps:LiteralData>")
        }
        Value::Integer(_) => {
            format!("<wps:LiteralData dataType=\"xs:int\">{text}</wps:LiteralData>")
        }
        Value::Boolean(_) => {
            format!("<wps:LiteralData dataType=\"xs:boolean\">{text}</wps:LiteralData>")
        }
    };
    Ok(xml(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><wps:ExecuteResponse xmlns:wps=\"{WPS_NS}\" xmlns:ows=\"{OWS_NS}\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" service=\"WPS\" version=\"1.0.0\" xml:lang=\"en-US\" serviceInstance=\"{}\"><wps:Process wps:processVersion=\"1.0.0\"><ows:Identifier>{}</ows:Identifier><ows:Title>{}</ows:Title></wps:Process><wps:Status creationTime=\"{}\"><wps:ProcessSucceeded>Process succeeded.</wps:ProcessSucceeded></wps:Status><wps:ProcessOutputs><wps:Output><ows:Identifier>result</ows:Identifier><ows:Title>result</ows:Title><wps:Data>{data}</wps:Data></wps:Output></wps:ProcessOutputs></wps:ExecuteResponse>",
        escape(&format!(
            "{online_resource}?service=WPS&request=GetCapabilities"
        )),
        process.id,
        escape(process.title),
        chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now())
            .format("%Y-%m-%dT%H:%M:%S%.3fZ"),
    )))
}

/// The status document of a stored execution that has not finished: `ProcessAccepted` or
/// `ProcessStarted` with its `percentCompleted`, and the `statusLocation` to ask again.
#[must_use]
pub fn execution_status(
    identifier: &str,
    online_resource: &str,
    status_location: &str,
    phase: ExecutionPhase,
) -> WpsResponse {
    let status = match phase {
        ExecutionPhase::Accepted => {
            "<wps:ProcessAccepted>Process accepted.</wps:ProcessAccepted>".to_owned()
        }
        ExecutionPhase::Started { percent } => format!(
            "<wps:ProcessStarted percentCompleted=\"{}\">Process started.</wps:ProcessStarted>",
            percent.min(99)
        ),
    };
    xml(status_document(
        identifier,
        online_resource,
        status_location,
        &status,
    ))
}

/// The status document of a stored execution that failed: `ProcessFailed` with the exception.
#[must_use]
pub fn execution_failed(
    identifier: &str,
    online_resource: &str,
    status_location: &str,
    exception: &WpsException,
) -> WpsResponse {
    let report = String::from_utf8_lossy(&exception.response().body).into_owned();
    let report = report
        .strip_prefix("<?xml version=\"1.0\" encoding=\"UTF-8\"?>")
        .unwrap_or(&report)
        .to_owned();
    xml(status_document(
        identifier,
        online_resource,
        status_location,
        &format!("<wps:ProcessFailed>{report}</wps:ProcessFailed>"),
    ))
}

/// The `ExecuteResponse` of a finished `gs:Download`: the file inline (base64) or, for a stored
/// execution, a reference to fetch it (`GetExecutionResult`).
#[must_use]
pub fn download_document(
    online_resource: &str,
    file: DownloadFile<'_>,
    status_location: Option<&str>,
) -> WpsResponse {
    use base64::Engine as _;
    let data = match file {
        DownloadFile::Inline { mime_type, bytes } => format!(
            "<wps:Data><wps:ComplexData mimeType=\"{}\" encoding=\"base64\">{}</wps:ComplexData></wps:Data>",
            escape(mime_type),
            base64::engine::general_purpose::STANDARD.encode(bytes)
        ),
        DownloadFile::Reference { mime_type, href } => format!(
            "<wps:Reference href=\"{}\" mimeType=\"{}\"/>",
            escape(href),
            escape(mime_type)
        ),
    };
    xml(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><wps:ExecuteResponse xmlns:wps=\"{WPS_NS}\" xmlns:ows=\"{OWS_NS}\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" service=\"WPS\" version=\"1.0.0\" xml:lang=\"en-US\" serviceInstance=\"{}\"{}><wps:Process wps:processVersion=\"1.0.0\"><ows:Identifier>{DOWNLOAD_PROCESS}</ows:Identifier><ows:Title>Download</ows:Title></wps:Process><wps:Status creationTime=\"{}\"><wps:ProcessSucceeded>Process succeeded.</wps:ProcessSucceeded></wps:Status><wps:ProcessOutputs><wps:Output><ows:Identifier>result</ows:Identifier><ows:Title>result</ows:Title>{data}</wps:Output></wps:ProcessOutputs></wps:ExecuteResponse>",
        escape(&format!(
            "{online_resource}?service=WPS&request=GetCapabilities"
        )),
        status_location.map_or_else(String::new, |location| format!(
            " statusLocation=\"{}\"",
            escape(location)
        )),
        chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now())
            .format("%Y-%m-%dT%H:%M:%S%.3fZ"),
    ))
}

/// The file of a `gs:Download` result in its `ExecuteResponse`.
#[derive(Clone, Copy, Debug)]
pub enum DownloadFile<'a> {
    Inline { mime_type: &'a str, bytes: &'a [u8] },
    Reference { mime_type: &'a str, href: &'a str },
}

/// A finished `ExecuteResponse` document with the `statusLocation` it is kept at.
#[must_use]
pub fn with_status_location(document: &[u8], status_location: &str) -> Vec<u8> {
    let text = String::from_utf8_lossy(document);
    text.replacen(
        "<wps:ExecuteResponse ",
        &format!(
            "<wps:ExecuteResponse statusLocation=\"{}\" ",
            escape(status_location)
        ),
        1,
    )
    .into_bytes()
}

/// The error of a stored execution: when it names no process this service offers, or asks for
/// the raw result (which a status document cannot hold).
///
/// # Errors
/// Returns the OWS exception to answer instead of storing the execution.
pub fn check_stored(execute: &Execute) -> Result<(), WpsException> {
    process(&execute.identifier)?;
    if matches!(execute.output, OutputForm::Raw { .. }) {
        return Err(WpsException::invalid(
            "storeExecuteResponse",
            "a stored execution answers with a ResponseDocument, not RawDataOutput",
        ));
    }
    Ok(())
}

fn status_document(
    identifier: &str,
    online_resource: &str,
    status_location: &str,
    status: &str,
) -> String {
    let title = process(identifier).map_or(identifier, |process| process.title);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><wps:ExecuteResponse xmlns:wps=\"{WPS_NS}\" xmlns:ows=\"{OWS_NS}\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" service=\"WPS\" version=\"1.0.0\" xml:lang=\"en-US\" serviceInstance=\"{}\" statusLocation=\"{}\"><wps:Process wps:processVersion=\"1.0.0\"><ows:Identifier>{}</ows:Identifier><ows:Title>{}</ows:Title></wps:Process><wps:Status creationTime=\"{}\">{status}</wps:Status></wps:ExecuteResponse>",
        escape(&format!(
            "{online_resource}?service=WPS&request=GetCapabilities"
        )),
        escape(status_location),
        escape(identifier),
        escape(title),
        chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now())
            .format("%Y-%m-%dT%H:%M:%S%.3fZ"),
    )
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
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><wps:Capabilities xmlns:wps=\"{WPS_NS}\" xmlns:ows=\"{OWS_NS}\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" service=\"WPS\" version=\"1.0.0\" xml:lang=\"en-US\"><ows:ServiceIdentification><ows:Title>TASTEGEO Web Processing Service</ows:Title><ows:Abstract>Geometry processes compatible with GeoServer's JTS processes.</ows:Abstract><ows:ServiceType>WPS</ows:ServiceType><ows:ServiceTypeVersion>1.0.0</ows:ServiceTypeVersion></ows:ServiceIdentification><ows:OperationsMetadata>"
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
        Kind::Text | Kind::Geometry | Kind::Features | Kind::File => ("xs:string", "String"),
    }
}

const GEOMETRY_FORMATS: &str = "<Default><Format><MimeType>application/wkt</MimeType></Format></Default><Supported><Format><MimeType>application/wkt</MimeType></Format><Format><MimeType>application/json</MimeType></Format></Supported>";

const FEATURE_FORMATS: &str = "<Default><Format><MimeType>text/xml; subtype=wfs-collection/1.0</MimeType></Format></Default><Supported><Format><MimeType>text/xml; subtype=wfs-collection/1.0</MimeType></Format><Format><MimeType>application/json</MimeType></Format></Supported>";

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
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><wps:ProcessDescriptions xmlns:wps=\"{WPS_NS}\" xmlns:ows=\"{OWS_NS}\" service=\"WPS\" version=\"1.0.0\" xml:lang=\"en-US\">"
    );
    for process in wanted {
        let _ = write!(
            out,
            "<ProcessDescription wps:processVersion=\"1.0.0\" statusSupported=\"true\" storeSupported=\"true\"><ows:Identifier>{}</ows:Identifier><ows:Title>{}</ows:Title><ows:Abstract>{}</ows:Abstract><DataInputs>",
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
            if input.kind == Kind::Features {
                let _ = write!(out, "<ComplexData>{FEATURE_FORMATS}</ComplexData>");
            } else if input.kind == Kind::Geometry {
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
        if process.output == Kind::File {
            out.push_str("<ComplexOutput><Default><Format><MimeType>application/zip</MimeType></Format></Default><Supported>");
            for (names, _, _) in DOWNLOAD_FORMATS {
                let _ = write!(
                    out,
                    "<Format><MimeType>{}</MimeType></Format>",
                    escape(names[0])
                );
            }
            out.push_str("</Supported></ComplexOutput>");
        } else if process.output == Kind::Features {
            let _ = write!(
                out,
                "<ComplexOutput><Default><Format><MimeType>{GEOJSON}</MimeType></Format></Default><Supported><Format><MimeType>{GEOJSON}</MimeType></Format></Supported></ComplexOutput>"
            );
        } else if process.output == Kind::Geometry {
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
