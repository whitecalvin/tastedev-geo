#![doc = "Bounded WCS 2.0 protocol models and capabilities serialization."]
#![forbid(unsafe_code)]

use std::fmt::Write as _;

use quick_xml::{
    NsReader,
    events::Event,
    name::{QName, ResolveResult},
};
use tastegeo_ogc_common::{RequestContext, RequestEncoding, Service, ServiceProvider};

/// Stable internal identifier used by workspace wiring.
pub const COMPONENT: &str = "wcs";

const MAX_TEXT_BYTES: usize = 4096;
const MAX_COVERAGES: usize = 10_000;

#[derive(Debug, Clone, PartialEq)]
pub struct CoverageSummary {
    pub identifier: String,
    pub title: String,
    pub abstract_text: Option<String>,
    pub keywords: Vec<String>,
    pub crs_uri: String,
    pub lower: (f64, f64),
    pub upper: (f64, f64),
    pub wgs84_lower: Option<(f64, f64)>,
    pub wgs84_upper: Option<(f64, f64)>,
    pub width: u32,
    pub height: u32,
    pub bands: Vec<RangeField>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeDataType {
    UInt8,
    UInt16,
    Int16,
    UInt32,
    Int32,
    Float32,
    Float64,
}

impl RangeDataType {
    fn interval(self) -> (&'static str, &'static str) {
        match self {
            Self::UInt8 => ("0", "255"),
            Self::UInt16 => ("0", "65535"),
            Self::Int16 => ("-32768", "32767"),
            Self::UInt32 => ("0", "4294967295"),
            Self::Int32 => ("-2147483648", "2147483647"),
            Self::Float32 => ("-3.4028235E38", "3.4028235E38"),
            Self::Float64 => ("-1.7976931348623157E308", "1.7976931348623157E308"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RangeField {
    pub name: String,
    pub data_type: RangeDataType,
    pub no_data: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceMetadata {
    pub title: String,
    pub abstract_text: String,
    pub keywords: Vec<String>,
    pub online_resource: String,
    pub update_sequence: u64,
    pub provider: Option<ServiceProvider>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Capabilities {
    pub service: ServiceMetadata,
    pub coverages: Vec<CoverageSummary>,
    pub get_coverage: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapabilitiesError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DescribeCoverageError {
    InvalidIdentifier,
    InvalidMetadata,
    NotDefined,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XmlRequestError {
    InvalidOperation,
    InvalidQuery,
    InvalidParameter(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum XmlSubsetKind {
    Trim,
    Slice,
}

#[derive(Debug, Default)]
struct XmlSubset {
    kind: Option<XmlSubsetKind>,
    dimension: Option<String>,
    low: Option<String>,
    high: Option<String>,
    point: Option<String>,
}

#[derive(Debug, Default)]
struct XmlRangeItem {
    component: Option<String>,
    start: Option<String>,
    end: Option<String>,
}

#[derive(Debug, Default)]
struct XmlAxisSize {
    axis: Option<String>,
    size: Option<String>,
}

#[derive(Debug, Default)]
struct XmlAxisExtent {
    axis: Option<String>,
    low: Option<String>,
    high: Option<String>,
}

/// Parses the bounded WCS 2.0 XML POST core profile into the shared request context.
///
/// # Errors
/// Returns a stable error for unsafe XML, unsupported elements, invalid cardinality, or malformed
/// parameters.
#[allow(clippy::too_many_lines)]
pub fn request_context_from_xml(
    request_id: String,
    input: &[u8],
    max_input_bytes: usize,
) -> Result<RequestContext, XmlRequestError> {
    if input.is_empty() || input.len() > max_input_bytes || contains_xml_hazard(input) {
        return Err(XmlRequestError::InvalidQuery);
    }
    let mut reader = NsReader::from_reader(input);
    reader.config_mut().trim_text(true);
    let mut depth = 0_usize;
    let mut elements = 0_usize;
    let mut operation: Option<String> = None;
    let mut version: Option<String> = None;
    let mut coverage_ids: Vec<String> = Vec::new();
    let mut format: Option<String> = None;
    let mut accept_versions = Vec::<String>::new();
    let mut subsets = Vec::<String>::new();
    let mut subset: Option<XmlSubset> = None;
    let mut path = Vec::<String>::new();
    let mut extension_seen = false;
    let mut scaling_seen = false;
    let mut scale_by_factor_seen = false;
    let mut scale_to_size_seen = false;
    let mut scale_axes_seen = false;
    let mut scale_extent_seen = false;
    let mut scale_factor: Option<String> = None;
    let mut scale_sizes = Vec::<String>::new();
    let mut axis_size: Option<XmlAxisSize> = None;
    let mut scale_axes = Vec::<String>::new();
    let mut axis_factor: Option<XmlAxisSize> = None;
    let mut scale_extents = Vec::<String>::new();
    let mut axis_extent: Option<XmlAxisExtent> = None;
    let mut range_subset_seen = false;
    let mut range_items = Vec::<String>::new();
    let mut range_item: Option<XmlRangeItem> = None;
    let mut subsetting_crs: Option<String> = None;
    let mut output_crs: Option<String> = None;
    let mut interpolation_seen = false;
    let mut interpolation_axes_seen = false;
    let mut interpolation_axes = Vec::<(String, String)>::new();
    let mut interpolation: Option<String> = None;
    let mut text_target: Option<String> = None;
    let mut text_value = String::new();
    loop {
        match reader
            .read_event()
            .map_err(|_| XmlRequestError::InvalidQuery)?
        {
            Event::Start(element) => {
                depth = depth.checked_add(1).ok_or(XmlRequestError::InvalidQuery)?;
                elements = elements
                    .checked_add(1)
                    .ok_or(XmlRequestError::InvalidQuery)?;
                if depth > 8 || elements > 1024 {
                    return Err(XmlRequestError::InvalidQuery);
                }
                let name = local_xml_name(element.name().as_ref())?;
                validate_xml_element_namespace(&reader, element.name(), &name)?;
                let parent = path.last().map(String::as_str);
                let grandparent = path.iter().rev().nth(1).map(String::as_str);
                if depth == 1 {
                    if !matches!(
                        name.as_str(),
                        "GetCapabilities" | "DescribeCoverage" | "GetCoverage"
                    ) {
                        return Err(XmlRequestError::InvalidOperation);
                    }
                    if operation.replace(name.clone()).is_some() {
                        return Err(XmlRequestError::InvalidQuery);
                    }
                    for attribute in element.attributes() {
                        let attribute = attribute.map_err(|_| XmlRequestError::InvalidQuery)?;
                        let raw_key = raw_xml_name(attribute.key.as_ref())?;
                        if raw_key == "xmlns" || raw_key.starts_with("xmlns:") {
                            continue;
                        }
                        let key = local_xml_name(attribute.key.as_ref())?;
                        if key == "schemaLocation" {
                            validate_xml_schema_location_namespace(&reader, attribute.key)?;
                            continue;
                        }
                        let value = attribute
                            .decoded_and_normalized_value(
                                quick_xml::XmlVersion::Implicit1_0,
                                reader.decoder(),
                            )
                            .map_err(|_| XmlRequestError::InvalidQuery)?
                            .into_owned();
                        match key.as_str() {
                            "service" if value.eq_ignore_ascii_case("WCS") => {}
                            "version" if version.replace(value).is_none() => {}
                            _ => return Err(XmlRequestError::InvalidQuery),
                        }
                    }
                } else {
                    for attribute in element.attributes() {
                        let attribute = attribute.map_err(|_| XmlRequestError::InvalidQuery)?;
                        let raw_key = raw_xml_name(attribute.key.as_ref())?;
                        if raw_key != "xmlns" && !raw_key.starts_with("xmlns:") {
                            return Err(XmlRequestError::InvalidQuery);
                        }
                    }
                    let root = operation.as_deref().ok_or(XmlRequestError::InvalidQuery)?;
                    match (root, depth, name.as_str()) {
                        ("GetCapabilities", 2, "AcceptVersions")
                            if parent == Some("GetCapabilities") => {}
                        ("GetCapabilities", 3, "Version") if parent == Some("AcceptVersions") => {
                            begin_xml_text(&mut text_target, &mut text_value, &name)?;
                        }
                        ("DescribeCoverage" | "GetCoverage", 2, "CoverageId")
                            if parent == Some(root) =>
                        {
                            begin_xml_text(&mut text_target, &mut text_value, &name)?;
                        }
                        ("GetCoverage", 2, "format") if parent == Some("GetCoverage") => {
                            begin_xml_text(&mut text_target, &mut text_value, &name)?;
                        }
                        ("GetCoverage", 2, "DimensionTrim" | "DimensionSlice") => {
                            if subset.is_some() {
                                return Err(XmlRequestError::InvalidParameter("SUBSET"));
                            }
                            subset = Some(XmlSubset {
                                kind: Some(if name == "DimensionTrim" {
                                    XmlSubsetKind::Trim
                                } else {
                                    XmlSubsetKind::Slice
                                }),
                                ..XmlSubset::default()
                            });
                        }
                        ("GetCoverage", 3, "Dimension" | "TrimLow" | "TrimHigh" | "SlicePoint")
                            if subset.is_some()
                                && matches!(parent, Some("DimensionTrim" | "DimensionSlice")) =>
                        {
                            begin_xml_text(&mut text_target, &mut text_value, &name)?;
                        }
                        ("GetCoverage", 2, "Extension") if parent == Some("GetCoverage") => {
                            if std::mem::replace(&mut extension_seen, true) {
                                return Err(XmlRequestError::InvalidQuery);
                            }
                        }
                        ("GetCoverage", 3, "Scaling") if parent == Some("Extension") => {
                            if std::mem::replace(&mut scaling_seen, true) {
                                return Err(XmlRequestError::InvalidParameter("SCALING"));
                            }
                        }
                        ("GetCoverage", 4, "ScaleByFactor") if parent == Some("Scaling") => {
                            if std::mem::replace(&mut scale_by_factor_seen, true) {
                                return Err(XmlRequestError::InvalidParameter("SCALEFACTOR"));
                            }
                        }
                        ("GetCoverage", 5, "scaleFactor") if parent == Some("ScaleByFactor") => {
                            begin_xml_text(&mut text_target, &mut text_value, &name)?;
                        }
                        ("GetCoverage", 4, "ScaleToSize") if parent == Some("Scaling") => {
                            if std::mem::replace(&mut scale_to_size_seen, true) {
                                return Err(XmlRequestError::InvalidParameter("SCALESIZE"));
                            }
                        }
                        ("GetCoverage", 5, "TargetAxisSize") if parent == Some("ScaleToSize") => {
                            if axis_size.replace(XmlAxisSize::default()).is_some() {
                                return Err(XmlRequestError::InvalidParameter("SCALESIZE"));
                            }
                        }
                        ("GetCoverage", 6, "axis" | "targetSize")
                            if parent == Some("TargetAxisSize") && axis_size.is_some() =>
                        {
                            begin_xml_text(&mut text_target, &mut text_value, &name)?;
                        }
                        ("GetCoverage", 4, "ScaleAxesByFactor") if parent == Some("Scaling") => {
                            if std::mem::replace(&mut scale_axes_seen, true) {
                                return Err(XmlRequestError::InvalidParameter("SCALEAXES"));
                            }
                        }
                        ("GetCoverage", 5, "ScaleAxis") if parent == Some("ScaleAxesByFactor") => {
                            if axis_factor.replace(XmlAxisSize::default()).is_some() {
                                return Err(XmlRequestError::InvalidParameter("SCALEAXES"));
                            }
                        }
                        ("GetCoverage", 6, "axis" | "scaleFactor")
                            if parent == Some("ScaleAxis") && axis_factor.is_some() =>
                        {
                            begin_xml_text(&mut text_target, &mut text_value, &name)?;
                        }
                        ("GetCoverage", 4, "ScaleToExtent") if parent == Some("Scaling") => {
                            if std::mem::replace(&mut scale_extent_seen, true) {
                                return Err(XmlRequestError::InvalidParameter("SCALEEXTENT"));
                            }
                        }
                        ("GetCoverage", 5, "TargetAxisExtent")
                            if parent == Some("ScaleToExtent") =>
                        {
                            if axis_extent.replace(XmlAxisExtent::default()).is_some() {
                                return Err(XmlRequestError::InvalidParameter("SCALEEXTENT"));
                            }
                        }
                        ("GetCoverage", 6, "axis" | "low" | "high")
                            if parent == Some("TargetAxisExtent") && axis_extent.is_some() =>
                        {
                            begin_xml_text(&mut text_target, &mut text_value, &name)?;
                        }
                        ("GetCoverage", 3, "RangeSubset") if parent == Some("Extension") => {
                            if std::mem::replace(&mut range_subset_seen, true) {
                                return Err(XmlRequestError::InvalidParameter("RANGESUBSET"));
                            }
                        }
                        ("GetCoverage", 4, "RangeItem") if parent == Some("RangeSubset") => {
                            if range_item.replace(XmlRangeItem::default()).is_some() {
                                return Err(XmlRequestError::InvalidParameter("RANGESUBSET"));
                            }
                        }
                        ("GetCoverage", 5, "rangeComponent")
                            if parent == Some("RangeItem") && range_item.is_some() =>
                        {
                            begin_xml_text(&mut text_target, &mut text_value, &name)?;
                        }
                        ("GetCoverage", 5, "RangeInterval")
                            if parent == Some("RangeItem") && range_item.is_some() => {}
                        ("GetCoverage", 6, "startComponent" | "endComponent")
                            if parent == Some("RangeInterval")
                                && grandparent == Some("RangeItem")
                                && range_item.is_some() =>
                        {
                            begin_xml_text(&mut text_target, &mut text_value, &name)?;
                        }
                        ("GetCoverage", 3, "subsettingCrs" | "outputCrs")
                            if parent == Some("Extension") =>
                        {
                            begin_xml_text(&mut text_target, &mut text_value, &name)?;
                        }
                        ("GetCoverage", 3, "Interpolation") if parent == Some("Extension") => {
                            if std::mem::replace(&mut interpolation_seen, true) {
                                return Err(XmlRequestError::InvalidParameter("INTERPOLATION"));
                            }
                        }
                        ("GetCoverage", 4, "InterpolationAxes")
                            if parent == Some("Interpolation") =>
                        {
                            if std::mem::replace(&mut interpolation_axes_seen, true) {
                                return Err(XmlRequestError::InvalidParameter("INTERPOLATION"));
                            }
                        }
                        _ => return Err(XmlRequestError::InvalidQuery),
                    }
                }
                path.push(name);
            }
            Event::Text(text) => {
                if text_target.is_some() {
                    let value = text.decode().map_err(|_| XmlRequestError::InvalidQuery)?;
                    if text_value.len().saturating_add(value.len()) > 4096 {
                        return Err(XmlRequestError::InvalidQuery);
                    }
                    text_value.push_str(&value);
                } else if !text
                    .decode()
                    .map_err(|_| XmlRequestError::InvalidQuery)?
                    .trim()
                    .is_empty()
                {
                    return Err(XmlRequestError::InvalidQuery);
                }
            }
            Event::End(element) => {
                let name = local_xml_name(element.name().as_ref())?;
                validate_xml_element_namespace(&reader, element.name(), &name)?;
                if text_target.as_deref() == Some(name.as_str()) {
                    let value = text_value.trim();
                    if value.is_empty() {
                        return Err(XmlRequestError::InvalidQuery);
                    }
                    match name.as_str() {
                        "Version" => accept_versions.push(value.to_owned()),
                        // Only DescribeCoverage takes a list.
                        "CoverageId"
                            if coverage_ids.is_empty()
                                || (operation.as_deref() == Some("DescribeCoverage")
                                    && coverage_ids.len() < MAX_COVERAGES
                                    && !value.contains(',')) =>
                        {
                            coverage_ids.push(value.to_owned());
                        }
                        "format" if format.replace(value.to_owned()).is_none() => {}
                        "Dimension" => {
                            let current = subset.as_mut().ok_or(XmlRequestError::InvalidQuery)?;
                            if current.dimension.replace(value.to_owned()).is_some() {
                                return Err(XmlRequestError::InvalidParameter("SUBSET"));
                            }
                        }
                        "TrimLow" => {
                            let current = subset.as_mut().ok_or(XmlRequestError::InvalidQuery)?;
                            if current.low.replace(value.to_owned()).is_some() {
                                return Err(XmlRequestError::InvalidParameter("SUBSET"));
                            }
                        }
                        "TrimHigh" => {
                            let current = subset.as_mut().ok_or(XmlRequestError::InvalidQuery)?;
                            if current.high.replace(value.to_owned()).is_some() {
                                return Err(XmlRequestError::InvalidParameter("SUBSET"));
                            }
                        }
                        "SlicePoint" => {
                            let current = subset.as_mut().ok_or(XmlRequestError::InvalidQuery)?;
                            if current.point.replace(value.to_owned()).is_some() {
                                return Err(XmlRequestError::InvalidParameter("SUBSET"));
                            }
                        }
                        "scaleFactor" => {
                            if path.iter().rev().nth(1).map(String::as_str) == Some("ScaleAxis") {
                                let current =
                                    axis_factor.as_mut().ok_or(XmlRequestError::InvalidQuery)?;
                                if current.size.replace(value.to_owned()).is_some() {
                                    return Err(XmlRequestError::InvalidParameter("SCALEAXES"));
                                }
                            } else if scale_factor.replace(value.to_owned()).is_some() {
                                return Err(XmlRequestError::InvalidParameter("SCALEFACTOR"));
                            }
                        }
                        "axis" => {
                            if path.iter().rev().nth(1).map(String::as_str)
                                == Some("TargetAxisExtent")
                            {
                                let current =
                                    axis_extent.as_mut().ok_or(XmlRequestError::InvalidQuery)?;
                                if current.axis.replace(value.to_owned()).is_some() {
                                    return Err(XmlRequestError::InvalidParameter("SCALEEXTENT"));
                                }
                            } else {
                                let current = match path.iter().rev().nth(1).map(String::as_str) {
                                    Some("TargetAxisSize") => axis_size.as_mut(),
                                    Some("ScaleAxis") => axis_factor.as_mut(),
                                    _ => None,
                                }
                                .ok_or(XmlRequestError::InvalidQuery)?;
                                if current.axis.replace(value.to_owned()).is_some() {
                                    return Err(XmlRequestError::InvalidParameter("SCALING"));
                                }
                            }
                        }
                        "targetSize" => {
                            let current =
                                axis_size.as_mut().ok_or(XmlRequestError::InvalidQuery)?;
                            if current.size.replace(value.to_owned()).is_some() {
                                return Err(XmlRequestError::InvalidParameter("SCALESIZE"));
                            }
                        }
                        "low" => {
                            let current =
                                axis_extent.as_mut().ok_or(XmlRequestError::InvalidQuery)?;
                            if current.low.replace(value.to_owned()).is_some() {
                                return Err(XmlRequestError::InvalidParameter("SCALEEXTENT"));
                            }
                        }
                        "high" => {
                            let current =
                                axis_extent.as_mut().ok_or(XmlRequestError::InvalidQuery)?;
                            if current.high.replace(value.to_owned()).is_some() {
                                return Err(XmlRequestError::InvalidParameter("SCALEEXTENT"));
                            }
                        }
                        "rangeComponent" => {
                            let current =
                                range_item.as_mut().ok_or(XmlRequestError::InvalidQuery)?;
                            if current.component.replace(value.to_owned()).is_some() {
                                return Err(XmlRequestError::InvalidParameter("RANGESUBSET"));
                            }
                        }
                        "startComponent" => {
                            let current =
                                range_item.as_mut().ok_or(XmlRequestError::InvalidQuery)?;
                            if current.start.replace(value.to_owned()).is_some() {
                                return Err(XmlRequestError::InvalidParameter("RANGESUBSET"));
                            }
                        }
                        "endComponent" => {
                            let current =
                                range_item.as_mut().ok_or(XmlRequestError::InvalidQuery)?;
                            if current.end.replace(value.to_owned()).is_some() {
                                return Err(XmlRequestError::InvalidParameter("RANGESUBSET"));
                            }
                        }
                        "subsettingCrs" => {
                            if subsetting_crs.replace(value.to_owned()).is_some() {
                                return Err(XmlRequestError::InvalidParameter("SUBSETTINGCRS"));
                            }
                        }
                        "outputCrs" => {
                            if output_crs.replace(value.to_owned()).is_some() {
                                return Err(XmlRequestError::InvalidParameter("OUTPUTCRS"));
                            }
                        }
                        _ => return Err(XmlRequestError::InvalidQuery),
                    }
                    text_target = None;
                    text_value.clear();
                }
                if depth == 2 && matches!(name.as_str(), "DimensionTrim" | "DimensionSlice") {
                    subsets.push(finish_xml_subset(
                        subset.take().ok_or(XmlRequestError::InvalidQuery)?,
                    )?);
                }
                if depth == 5 && name == "TargetAxisSize" {
                    scale_sizes.push(finish_xml_axis_size(
                        axis_size.take().ok_or(XmlRequestError::InvalidQuery)?,
                    )?);
                }
                if depth == 5 && name == "ScaleAxis" {
                    scale_axes.push(finish_xml_axis_value(
                        axis_factor.take().ok_or(XmlRequestError::InvalidQuery)?,
                        "SCALEAXES",
                    )?);
                }
                if depth == 5 && name == "TargetAxisExtent" {
                    scale_extents.push(finish_xml_axis_extent(
                        &axis_extent.take().ok_or(XmlRequestError::InvalidQuery)?,
                    )?);
                }
                if depth == 4 && name == "RangeItem" {
                    range_items.push(finish_xml_range_item(
                        range_item.take().ok_or(XmlRequestError::InvalidQuery)?,
                    )?);
                }
                if path.pop().as_deref() != Some(name.as_str()) {
                    return Err(XmlRequestError::InvalidQuery);
                }
                depth = depth.checked_sub(1).ok_or(XmlRequestError::InvalidQuery)?;
            }
            Event::Empty(element) => {
                elements = elements
                    .checked_add(1)
                    .ok_or(XmlRequestError::InvalidQuery)?;
                if elements > 1024 {
                    return Err(XmlRequestError::InvalidQuery);
                }
                let name = local_xml_name(element.name().as_ref())?;
                validate_xml_element_namespace(&reader, element.name(), &name)?;
                if depth > 0 {
                    if operation.as_deref() != Some("GetCoverage") {
                        return Err(XmlRequestError::InvalidQuery);
                    }
                    let uniform = depth == 3
                        && path.last().map(String::as_str) == Some("Interpolation")
                        && name == "InterpolationMethod"
                        && interpolation.is_none()
                        && !interpolation_axes_seen;
                    let per_axis = depth == 4
                        && path.last().map(String::as_str) == Some("InterpolationAxes")
                        && name == "InterpolationAxis"
                        && interpolation_axes_seen
                        && interpolation.is_none();
                    if !uniform && !per_axis {
                        return Err(XmlRequestError::InvalidQuery);
                    }
                    let mut axis: Option<String> = None;
                    let mut method: Option<String> = None;
                    for attribute in element.attributes() {
                        let attribute = attribute.map_err(|_| XmlRequestError::InvalidQuery)?;
                        let raw_key = raw_xml_name(attribute.key.as_ref())?;
                        if raw_key == "xmlns" || raw_key.starts_with("xmlns:") {
                            continue;
                        }
                        if !matches!(raw_key, "axis" | "interpolationMethod") {
                            return Err(XmlRequestError::InvalidQuery);
                        }
                        let value = attribute
                            .decoded_and_normalized_value(
                                quick_xml::XmlVersion::Implicit1_0,
                                reader.decoder(),
                            )
                            .map_err(|_| XmlRequestError::InvalidQuery)?
                            .into_owned();
                        match raw_key {
                            "axis" => {
                                if axis.replace(value).is_some() {
                                    return Err(XmlRequestError::InvalidParameter("INTERPOLATION"));
                                }
                            }
                            "interpolationMethod" => {
                                if method.replace(value).is_some() {
                                    return Err(XmlRequestError::InvalidParameter("INTERPOLATION"));
                                }
                            }
                            _ => unreachable!("interpolation attributes are allowlisted above"),
                        }
                    }
                    let method = method
                        .filter(|value| valid_xml_interpolation_method(value))
                        .ok_or(XmlRequestError::InvalidParameter("INTERPOLATION"))?;
                    if uniform {
                        if axis.is_some() || interpolation.replace(method).is_some() {
                            return Err(XmlRequestError::InvalidParameter("INTERPOLATION"));
                        }
                    } else {
                        let axis = axis
                            .filter(|value| valid_xml_interpolation_axis(value))
                            .ok_or(XmlRequestError::InvalidParameter("INTERPOLATION"))?;
                        interpolation_axes.push((axis, method));
                    }
                    if uniform && interpolation.is_none() {
                        return Err(XmlRequestError::InvalidParameter("INTERPOLATION"));
                    }
                    continue;
                }
                if name != "GetCapabilities" {
                    return Err(XmlRequestError::InvalidOperation);
                }
                if operation.replace(name).is_some() {
                    return Err(XmlRequestError::InvalidQuery);
                }
                for attribute in element.attributes() {
                    let attribute = attribute.map_err(|_| XmlRequestError::InvalidQuery)?;
                    let raw_key = raw_xml_name(attribute.key.as_ref())?;
                    if raw_key == "xmlns" || raw_key.starts_with("xmlns:") {
                        continue;
                    }
                    let key = local_xml_name(attribute.key.as_ref())?;
                    if key == "schemaLocation" {
                        validate_xml_schema_location_namespace(&reader, attribute.key)?;
                        continue;
                    }
                    let value = attribute
                        .decoded_and_normalized_value(
                            quick_xml::XmlVersion::Implicit1_0,
                            reader.decoder(),
                        )
                        .map_err(|_| XmlRequestError::InvalidQuery)?
                        .into_owned();
                    match key.as_str() {
                        "service" if value.eq_ignore_ascii_case("WCS") => {}
                        "version" if version.replace(value).is_none() => {}
                        _ => return Err(XmlRequestError::InvalidQuery),
                    }
                }
            }
            Event::Decl(_) | Event::Comment(_) => {}
            Event::Eof => break,
            Event::CData(_) | Event::PI(_) | Event::DocType(_) | Event::GeneralRef(_) => {
                return Err(XmlRequestError::InvalidQuery);
            }
        }
    }
    if depth != 0
        || !path.is_empty()
        || text_target.is_some()
        || subset.is_some()
        || axis_size.is_some()
        || axis_factor.is_some()
        || axis_extent.is_some()
        || range_item.is_some()
    {
        return Err(XmlRequestError::InvalidQuery);
    }
    let operation = operation.ok_or(XmlRequestError::InvalidQuery)?;
    if matches!(operation.as_str(), "DescribeCoverage" | "GetCoverage") && coverage_ids.is_empty() {
        return Err(XmlRequestError::InvalidParameter("COVERAGEID"));
    }
    if extension_seen
        && !scaling_seen
        && !range_subset_seen
        && subsetting_crs.is_none()
        && output_crs.is_none()
        && !interpolation_seen
    {
        return Err(XmlRequestError::InvalidQuery);
    }
    let scaling_modes = usize::from(scale_by_factor_seen)
        + usize::from(scale_to_size_seen)
        + usize::from(scale_axes_seen)
        + usize::from(scale_extent_seen);
    if scaling_seen && scaling_modes != 1 {
        return Err(XmlRequestError::InvalidParameter("SCALING"));
    }
    if scale_by_factor_seen != scale_factor.is_some() {
        return Err(XmlRequestError::InvalidParameter("SCALEFACTOR"));
    }
    if scale_to_size_seen {
        validate_xml_scaling_axes(&scale_sizes, "SCALESIZE")?;
    }
    if scale_axes_seen {
        validate_xml_scaling_axes(&scale_axes, "SCALEAXES")?;
    }
    if scale_extent_seen {
        validate_xml_scaling_axes(&scale_extents, "SCALEEXTENT")?;
    }
    if interpolation_axes_seen {
        if interpolation.is_some() || interpolation_axes.len() != 2 {
            return Err(XmlRequestError::InvalidParameter("INTERPOLATION"));
        }
        interpolation_axes.sort_unstable_by(|left, right| left.0.cmp(&right.0));
        let labels = interpolation_axes
            .iter()
            .map(|(axis, _)| axis.rsplit('/').next().unwrap_or(axis))
            .collect::<Vec<_>>();
        if !matches!(labels.as_slice(), ["E", "N"] | ["Lat", "Long"])
            || interpolation_axes[0].1 != interpolation_axes[1].1
        {
            return Err(XmlRequestError::InvalidParameter("INTERPOLATION"));
        }
        interpolation = Some(
            interpolation_axes
                .iter()
                .map(|(axis, method)| format!("{axis}:{method}"))
                .collect::<Vec<_>>()
                .join(","),
        );
    }
    if interpolation_seen != interpolation.is_some() {
        return Err(XmlRequestError::InvalidParameter("INTERPOLATION"));
    }
    let mut serializer = form_urlencoded::Serializer::new(String::new());
    serializer.append_pair("SERVICE", "WCS");
    serializer.append_pair("REQUEST", &operation);
    if let Some(version) = version {
        serializer.append_pair("VERSION", &version);
    }
    if !accept_versions.is_empty() {
        serializer.append_pair("ACCEPTVERSIONS", &accept_versions.join(","));
    }
    if !coverage_ids.is_empty() {
        serializer.append_pair("COVERAGEID", &coverage_ids.join(","));
    }
    if let Some(format) = format {
        serializer.append_pair("FORMAT", &format);
    }
    for subset in subsets {
        serializer.append_pair("SUBSET", &subset);
    }
    if let Some(value) = subsetting_crs {
        serializer.append_pair("SUBSETTINGCRS", &value);
    }
    if let Some(value) = output_crs {
        serializer.append_pair("OUTPUTCRS", &value);
    }
    if let Some(value) = scale_factor {
        if !scale_sizes.is_empty() {
            return Err(XmlRequestError::InvalidParameter("SCALING"));
        }
        serializer.append_pair("SCALEFACTOR", &value);
    }
    for value in scale_sizes {
        serializer.append_pair("SCALESIZE", &value);
    }
    for value in scale_axes {
        serializer.append_pair("SCALEAXES", &value);
    }
    for value in scale_extents {
        serializer.append_pair("SCALESIZE", &value);
    }
    if let Some(value) = interpolation {
        serializer.append_pair("INTERPOLATION", &value);
    }
    if range_subset_seen {
        if range_items.is_empty() {
            return Err(XmlRequestError::InvalidParameter("RANGESUBSET"));
        }
        serializer.append_pair("RANGESUBSET", &range_items.join(","));
    }
    let mut context = RequestContext::from_query_with_service_hint(
        request_id,
        serializer.finish().as_bytes(),
        Some(Service::Wcs),
    )
    .map_err(|_| XmlRequestError::InvalidQuery)?;
    context.encoding = RequestEncoding::Xml;
    Ok(context)
}

fn finish_xml_axis_size(axis_size: XmlAxisSize) -> Result<String, XmlRequestError> {
    finish_xml_axis_value(axis_size, "SCALESIZE")
}

fn finish_xml_axis_value(
    axis_value: XmlAxisSize,
    locator: &'static str,
) -> Result<String, XmlRequestError> {
    let axis = normalize_xml_grid_axis(axis_value.axis.as_deref(), locator)?;
    let size = axis_value
        .size
        .filter(|value| !value.contains(['(', ')', ',']) && !value.trim().is_empty())
        .ok_or(XmlRequestError::InvalidParameter(locator))?;
    Ok(format!("{axis}({size})"))
}

fn finish_xml_axis_extent(extent: &XmlAxisExtent) -> Result<String, XmlRequestError> {
    let axis = normalize_xml_grid_axis(extent.axis.as_deref(), "SCALEEXTENT")?;
    let low = extent
        .low
        .as_deref()
        .and_then(|value| value.parse::<i64>().ok())
        .ok_or(XmlRequestError::InvalidParameter("SCALEEXTENT"))?;
    let high = extent
        .high
        .as_deref()
        .and_then(|value| value.parse::<i64>().ok())
        .ok_or(XmlRequestError::InvalidParameter("SCALEEXTENT"))?;
    let size = high
        .checked_sub(low)
        .and_then(|value| value.checked_add(1))
        .and_then(|value| u32::try_from(value).ok())
        .filter(|_| low < high)
        .ok_or(XmlRequestError::InvalidParameter("SCALEEXTENT"))?;
    Ok(format!("{axis}({size})"))
}

fn normalize_xml_grid_axis(
    axis: Option<&str>,
    locator: &'static str,
) -> Result<&'static str, XmlRequestError> {
    match axis.map(str::trim) {
        Some("i" | "http://www.opengis.net/def/axis/OGC/1/i") => Ok("x"),
        Some("j" | "http://www.opengis.net/def/axis/OGC/1/j") => Ok("y"),
        _ => Err(XmlRequestError::InvalidParameter(locator)),
    }
}

fn validate_xml_scaling_axes(
    values: &[String],
    locator: &'static str,
) -> Result<(), XmlRequestError> {
    let mut axes = values
        .iter()
        .filter_map(|value| value.split_once('(').map(|(axis, _)| axis))
        .collect::<Vec<_>>();
    axes.sort_unstable();
    if axes == ["x", "y"] {
        Ok(())
    } else {
        Err(XmlRequestError::InvalidParameter(locator))
    }
}

fn valid_xml_interpolation_method(value: &str) -> bool {
    matches!(
        value,
        "http://www.opengis.net/def/interpolation/OGC/1/nearest-neighbor"
            | "http://www.opengis.net/def/interpolation/OGC/1/linear"
            | "http://www.opengis.net/def/interpolation/OGC/1/cubic"
    )
}

fn valid_xml_interpolation_axis(value: &str) -> bool {
    matches!(
        value,
        "http://www.opengis.net/def/axis/OGC/1/Lat"
            | "http://www.opengis.net/def/axis/OGC/1/Long"
            | "http://www.opengis.net/def/axis/OGC/1/E"
            | "http://www.opengis.net/def/axis/OGC/1/N"
    )
}

fn finish_xml_range_item(item: XmlRangeItem) -> Result<String, XmlRequestError> {
    fn safe(value: String) -> Option<String> {
        (!value.contains([',', ':']) && !value.trim().is_empty()).then_some(value)
    }
    match (item.component, item.start, item.end) {
        (Some(component), None, None) => {
            safe(component).ok_or(XmlRequestError::InvalidParameter("RANGESUBSET"))
        }
        (None, Some(start), Some(end)) => {
            let start = safe(start).ok_or(XmlRequestError::InvalidParameter("RANGESUBSET"))?;
            let end = safe(end).ok_or(XmlRequestError::InvalidParameter("RANGESUBSET"))?;
            Ok(format!("{start}:{end}"))
        }
        _ => Err(XmlRequestError::InvalidParameter("RANGESUBSET")),
    }
}

fn begin_xml_text(
    target: &mut Option<String>,
    value: &mut String,
    name: &str,
) -> Result<(), XmlRequestError> {
    if target.replace(name.to_owned()).is_some() {
        return Err(XmlRequestError::InvalidQuery);
    }
    value.clear();
    Ok(())
}

fn finish_xml_subset(subset: XmlSubset) -> Result<String, XmlRequestError> {
    let dimension = subset
        .dimension
        .filter(|value| !value.contains(['(', ')', ',']))
        .ok_or(XmlRequestError::InvalidParameter("SUBSET"))?;
    match subset.kind {
        Some(XmlSubsetKind::Trim) if subset.point.is_none() => Ok(format!(
            "{dimension}({},{})",
            subset.low.as_deref().unwrap_or("*"),
            subset.high.as_deref().unwrap_or("*")
        )),
        Some(XmlSubsetKind::Slice)
            if subset.low.is_none() && subset.high.is_none() && subset.point.is_some() =>
        {
            Ok(format!(
                "{dimension}({})",
                subset.point.ok_or(XmlRequestError::InvalidQuery)?
            ))
        }
        _ => Err(XmlRequestError::InvalidParameter("SUBSET")),
    }
}

fn local_xml_name(name: &[u8]) -> Result<String, XmlRequestError> {
    let name = raw_xml_name(name)?;
    Ok(name.rsplit(':').next().unwrap_or(name).to_owned())
}

fn raw_xml_name(name: &[u8]) -> Result<&str, XmlRequestError> {
    std::str::from_utf8(name).map_err(|_| XmlRequestError::InvalidQuery)
}

fn validate_xml_element_namespace<R>(
    reader: &NsReader<R>,
    qualified_name: QName<'_>,
    local_name: &str,
) -> Result<(), XmlRequestError> {
    const WCS: &[u8] = b"http://www.opengis.net/wcs/2.0";
    const OWS: &[u8] = b"http://www.opengis.net/ows/2.0";
    const SCALING: &[u8] = b"http://www.opengis.net/WCS_service-extension_scaling/1.0";
    const RANGE: &[u8] = b"http://www.opengis.net/wcs/range-subsetting/1.0";
    const CRS: &[u8] = b"http://www.opengis.net/wcs/crs/1.0";
    const INTERPOLATION: &[u8] = b"http://www.opengis.net/WCS_service-extension_interpolation/1.0";
    let expected = match local_name {
        "AcceptVersions" | "Version" => OWS,
        "Scaling" | "ScaleByFactor" | "scaleFactor" | "ScaleToSize" | "TargetAxisSize"
        | "ScaleAxesByFactor" | "ScaleAxis" | "ScaleToExtent" | "TargetAxisExtent" | "axis"
        | "targetSize" | "low" | "high" => SCALING,
        "RangeSubset" | "RangeItem" | "rangeComponent" | "RangeInterval" | "startComponent"
        | "endComponent" => RANGE,
        "subsettingCrs" | "outputCrs" => CRS,
        "Interpolation" | "InterpolationMethod" | "InterpolationAxes" | "InterpolationAxis" => {
            INTERPOLATION
        }
        _ => WCS,
    };
    match reader.resolver().resolve_element(qualified_name).0 {
        ResolveResult::Bound(namespace) if namespace.as_ref() == expected => Ok(()),
        _ => Err(XmlRequestError::InvalidQuery),
    }
}

fn validate_xml_schema_location_namespace<R>(
    reader: &NsReader<R>,
    qualified_name: QName<'_>,
) -> Result<(), XmlRequestError> {
    match reader.resolver().resolve_attribute(qualified_name).0 {
        ResolveResult::Bound(namespace)
            if namespace.as_ref() == b"http://www.w3.org/2001/XMLSchema-instance" =>
        {
            Ok(())
        }
        _ => Err(XmlRequestError::InvalidQuery),
    }
}

fn contains_xml_hazard(input: &[u8]) -> bool {
    let lowercase = input.iter().map(u8::to_ascii_lowercase).collect::<Vec<_>>();
    lowercase.windows(9).any(|window| window == b"<!doctype")
        || lowercase.windows(8).any(|window| window == b"<!entity")
}

impl Capabilities {
    /// Serializes the implemented WCS 1.0.0 capabilities profile.
    ///
    /// # Errors
    /// Returns an error for invalid bounds, duplicate identifiers, or unsafe catalog text.
    pub fn to_xml_100(&self) -> Result<String, CapabilitiesError> {
        self.validate()?;
        let endpoint = xml(&kvp_endpoint(&self.service.online_resource));
        let mut output = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><wcs:WCS_Capabilities xmlns:wcs=\"http://www.opengis.net/wcs\" xmlns:gml=\"http://www.opengis.net/gml\" xmlns:ogc=\"http://www.opengis.net/ogc\" xmlns:ows=\"http://www.opengis.net/ows/1.1\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:schemaLocation=\"http://www.opengis.net/wcs http://schemas.opengis.net/wcs/1.0.0/wcsCapabilities.xsd\" version=\"1.0.0\" updateSequence=\"{}\"><wcs:Service><wcs:description>{}</wcs:description><wcs:name>WCS</wcs:name><wcs:label>{}</wcs:label>",
            self.service.update_sequence,
            xml(&self.service.abstract_text),
            xml(&self.service.title),
        );
        if !self.service.keywords.is_empty() {
            output.push_str("<wcs:keywords>");
            for keyword in &self.service.keywords {
                write!(output, "<wcs:keyword>{}</wcs:keyword>", xml(keyword))
                    .expect("writing to a String cannot fail");
            }
            output.push_str("</wcs:keywords>");
        }
        write_wcs_100_contact(&mut output, self.service.provider.as_ref(), &endpoint);
        output.push_str(
            "<wcs:fees>NONE</wcs:fees><wcs:accessConstraints>NONE</wcs:accessConstraints></wcs:Service><wcs:Capability><wcs:Request>",
        );
        write_wcs_100_operation(&mut output, "GetCapabilities", &endpoint);
        if !self.coverages.is_empty() {
            write_wcs_100_operation(&mut output, "DescribeCoverage", &endpoint);
        }
        if self.get_coverage {
            write_wcs_100_operation(&mut output, "GetCoverage", &endpoint);
        }
        output.push_str(
            "</wcs:Request><wcs:Exception><wcs:Format>application/vnd.ogc.se_xml</wcs:Format></wcs:Exception></wcs:Capability><wcs:ContentMetadata>",
        );
        for coverage in &self.coverages {
            write_wcs_100_coverage_summary(&mut output, coverage);
        }
        output.push_str("</wcs:ContentMetadata></wcs:WCS_Capabilities>");
        Ok(output)
    }

    /// Serializes the implemented WCS 2.0.1 capabilities profile.
    ///
    /// # Errors
    /// Returns an error for invalid bounds, duplicate identifiers, or unsafe catalog text.
    pub fn to_xml(&self) -> Result<String, CapabilitiesError> {
        self.validate()?;
        let endpoint = xml(&kvp_endpoint(&self.service.online_resource));
        let mut output = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><wcs:Capabilities xmlns:wcs=\"http://www.opengis.net/wcs/2.0\" xmlns:ows=\"http://www.opengis.net/ows/2.0\" xmlns:gml=\"http://www.opengis.net/gml/3.2\" xmlns:gmlcov=\"http://www.opengis.net/gmlcov/1.0\" xmlns:int=\"https://www.opengis.net/wcs/interpolation/1.0\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:schemaLocation=\"http://www.opengis.net/wcs/2.0 http://schemas.opengis.net/wcs/2.0/wcsGetCapabilities.xsd\" version=\"2.0.1\" updateSequence=\"{}\"><ows:ServiceIdentification><ows:Title>{}</ows:Title><ows:Abstract>{}</ows:Abstract><ows:ServiceType>urn:ogc:service:wcs</ows:ServiceType><ows:ServiceTypeVersion>2.0.1</ows:ServiceTypeVersion><ows:Profile>http://www.opengis.net/spec/WCS/2.0/conf/core</ows:Profile><ows:Profile>http://www.opengis.net/spec/WCS_protocol-binding_get-kvp/1.0.1</ows:Profile><ows:Profile>http://www.opengis.net/spec/WCS_protocol-binding_post-xml/1.0</ows:Profile><ows:Profile>http://www.opengis.net/spec/WCS_service-extension_scaling/1.0/conf/scaling</ows:Profile><ows:Profile>http://www.opengis.net/spec/WCS_service-extension_crs/1.0/conf/crs</ows:Profile><ows:Profile>http://www.opengis.net/spec/WCS_service-extension_range-subsetting/1.0/conf/record-subsetting</ows:Profile><ows:Profile>http://www.opengis.net/spec/WCS_service-extension_interpolation/1.0/conf/interpolation</ows:Profile><ows:Profile>http://www.opengis.net/spec/WCS_service-extension_interpolation/1.0/conf/nearest-neighbor</ows:Profile><ows:Profile>http://www.opengis.net/spec/WCS_service-extension_interpolation/1.0/conf/linear</ows:Profile><ows:Profile>http://www.opengis.net/spec/WCS_service-extension_interpolation/1.0/conf/cubic</ows:Profile><ows:Profile>http://www.opengis.net/spec/WCS_geotiff-coverages/1.0/conf/geotiff-coverage</ows:Profile><ows:Fees>NONE</ows:Fees><ows:AccessConstraints>NONE</ows:AccessConstraints></ows:ServiceIdentification><ows:OperationsMetadata><ows:Operation name=\"GetCapabilities\">{}</ows:Operation></ows:OperationsMetadata><wcs:ServiceMetadata><wcs:formatSupported>application/gml+xml</wcs:formatSupported><wcs:formatSupported>image/tiff</wcs:formatSupported><wcs:formatSupported>image/tiff;application=geotiff</wcs:formatSupported><wcs:formatSupported>text/plain</wcs:formatSupported><wcs:Extension><int:InterpolationMetadata><int:InterpolationSupported>http://www.opengis.net/def/interpolation/OGC/1/nearest-neighbor</int:InterpolationSupported><int:InterpolationSupported>http://www.opengis.net/def/interpolation/OGC/1/linear</int:InterpolationSupported><int:InterpolationSupported>http://www.opengis.net/def/interpolation/OGC/1/cubic</int:InterpolationSupported></int:InterpolationMetadata></wcs:Extension></wcs:ServiceMetadata><wcs:Contents>",
            self.service.update_sequence,
            xml(&self.service.title),
            xml(&self.service.abstract_text),
            operation_bindings(&endpoint),
        );
        output = output.replacen(
            " xmlns:int=",
            " xmlns:crs=\"http://www.opengis.net/wcs/crs/1.0\" xmlns:int=",
            1,
        );
        output = output.replacen(
            "<wcs:Extension><int:InterpolationMetadata>",
            "<wcs:Extension><crs:CrsMetadata crs=\"http://www.opengis.net/wcs/crs/1.0\"><crs:crsSupported>http://www.opengis.net/def/crs/EPSG/0/4326</crs:crsSupported><crs:crsSupported>http://www.opengis.net/def/crs/EPSG/0/3857</crs:crsSupported><crs:crsSupported>http://www.opengis.net/def/crs/EPSG/0/5179</crs:crsSupported><crs:crsSupported>http://www.opengis.net/def/crs/EPSG/0/5186</crs:crsSupported></crs:CrsMetadata><int:InterpolationMetadata>",
            1,
        );
        write_service_provider(&mut output, self.service.provider.as_ref(), &endpoint);
        if !self.service.keywords.is_empty() {
            let mut keywords = String::from("<ows:Keywords>");
            for keyword in &self.service.keywords {
                write!(keywords, "<ows:Keyword>{}</ows:Keyword>", xml(keyword))
                    .expect("writing to a String cannot fail");
            }
            keywords.push_str("</ows:Keywords>");
            let service_type = output.find("<ows:ServiceType>").ok_or(CapabilitiesError)?;
            output.insert_str(service_type, &keywords);
        }
        if !self.coverages.is_empty() {
            let operation = format!(
                "<ows:Operation name=\"DescribeCoverage\">{}</ows:Operation>",
                operation_bindings(&endpoint)
            );
            output = output.replacen(
                "</ows:OperationsMetadata>",
                &format!("{operation}</ows:OperationsMetadata>"),
                1,
            );
        }
        if self.get_coverage {
            let operation = format!(
                "<ows:Operation name=\"GetCoverage\">{}</ows:Operation>",
                operation_bindings(&endpoint)
            );
            output = output.replacen(
                "</ows:OperationsMetadata>",
                &format!("{operation}</ows:OperationsMetadata>"),
                1,
            );
        }
        output = output.replacen(
            "</ows:OperationsMetadata>",
            "<ows:Constraint name=\"PostEncoding\"><ows:AllowedValues><ows:Value>XML</ows:Value></ows:AllowedValues></ows:Constraint></ows:OperationsMetadata>",
            1,
        );
        for coverage in &self.coverages {
            write_coverage_summary(&mut output, coverage);
        }
        output.push_str("</wcs:Contents></wcs:Capabilities>");
        Ok(output)
    }

    fn validate(&self) -> Result<(), CapabilitiesError> {
        validate_text(&self.service.title)?;
        if !self.service.abstract_text.is_empty() {
            validate_text(&self.service.abstract_text)?;
        }
        if self.service.keywords.len() > 64 {
            return Err(CapabilitiesError);
        }
        for keyword in &self.service.keywords {
            validate_text(keyword)?;
        }
        validate_text(&self.service.online_resource)?;
        if let Some(provider) = &self.service.provider {
            validate_provider(provider)?;
        }
        if self.coverages.len() > MAX_COVERAGES {
            return Err(CapabilitiesError);
        }
        let mut identifiers = std::collections::BTreeSet::new();
        for coverage in &self.coverages {
            validate_coverage(coverage)?;
            if !identifiers.insert(coverage.identifier.as_str()) {
                return Err(CapabilitiesError);
            }
        }
        Ok(())
    }

    /// Serializes one bounded WCS 2.0 coverage description from published metadata.
    ///
    /// # Errors
    /// Returns a stable error for invalid or unknown identifiers.
    pub fn describe_coverage<T: AsRef<str>>(
        &self,
        identifiers: &[T],
    ) -> Result<String, DescribeCoverageError> {
        if identifiers.is_empty() || identifiers.len() > MAX_COVERAGES {
            return Err(DescribeCoverageError::InvalidIdentifier);
        }
        let mut output = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><wcs:CoverageDescriptions xmlns:wcs=\"http://www.opengis.net/wcs/2.0\" xmlns:gml=\"http://www.opengis.net/gml/3.2\" xmlns:gmlcov=\"http://www.opengis.net/gmlcov/1.0\" xmlns:swe=\"http://www.opengis.net/swe/2.0\">",
        );
        for identifier in identifiers {
            output.push_str(&self.coverage_description(identifier.as_ref())?);
        }
        output.push_str("</wcs:CoverageDescriptions>");
        Ok(output)
    }

    fn coverage_description(&self, identifier: &str) -> Result<String, DescribeCoverageError> {
        validate_text(identifier).map_err(|_| DescribeCoverageError::InvalidIdentifier)?;
        let coverage = self
            .coverages
            .iter()
            .find(|coverage| coverage.identifier == identifier)
            .ok_or(DescribeCoverageError::NotDefined)?;
        validate_coverage(coverage).map_err(|_| DescribeCoverageError::InvalidMetadata)?;
        let offset_x = (coverage.upper.0 - coverage.lower.0) / f64::from(coverage.width);
        let offset_y = (coverage.upper.1 - coverage.lower.1) / f64::from(coverage.height);
        let origin_x = coverage.lower.0 + offset_x / 2.0;
        let origin_y = coverage.upper.1 - offset_y / 2.0;
        let axis_swap = coverage.crs_uri.ends_with("/4326");
        let geographic = axis_swap || coverage.crs_uri.ends_with("/CRS84");
        let axis_labels = if axis_swap {
            "Lat Long"
        } else if coverage.crs_uri.ends_with("/3857") {
            "E N"
        } else if coverage.crs_uri.ends_with("/CRS84") {
            "Long Lat"
        } else {
            "x y"
        };
        let unit = if geographic { "Deg" } else { "m" };
        let (lower_first, lower_second, upper_first, upper_second) = if axis_swap {
            (
                coverage.lower.1,
                coverage.lower.0,
                coverage.upper.1,
                coverage.upper.0,
            )
        } else {
            (
                coverage.lower.0,
                coverage.lower.1,
                coverage.upper.0,
                coverage.upper.1,
            )
        };
        let (origin_first, origin_second) = if axis_swap {
            (origin_y, origin_x)
        } else {
            (origin_x, origin_y)
        };
        let (first_offset_first, first_offset_second, second_offset_first, second_offset_second) =
            if axis_swap {
                (0.0, offset_x, -offset_y, 0.0)
            } else {
                (offset_x, 0.0, 0.0, -offset_y)
            };
        let mut range_type = String::from("<gmlcov:rangeType><swe:DataRecord>");
        for band in &coverage.bands {
            let name = xml(&band.name);
            let (minimum, maximum) = band.data_type.interval();
            write!(
                range_type,
                "<swe:field name=\"{name}\"><swe:Quantity><swe:description>{name}</swe:description>"
            )
            .expect("writing to a String cannot fail");
            if let Some(no_data) = band.no_data {
                write!(
                    range_type,
                    "<swe:nilValues><swe:NilValues><swe:nilValue reason=\"http://www.opengis.net/def/nil/OGC/0/unknown\">{}</swe:nilValue></swe:NilValues></swe:nilValues>",
                    wcs_number(no_data)
                )
                .expect("writing to a String cannot fail");
            }
            write!(
                range_type,
                "<swe:uom code=\"W.m-2.Sr-1\"/><swe:constraint><swe:AllowedValues><swe:interval>{minimum} {maximum}</swe:interval></swe:AllowedValues></swe:constraint></swe:Quantity></swe:field>"
            )
            .expect("writing to a String cannot fail");
        }
        range_type.push_str("</swe:DataRecord></gmlcov:rangeType>");
        Ok(format!(
            "<wcs:CoverageDescription gml:id=\"{}\"><gml:boundedBy><gml:Envelope srsName=\"{}\" axisLabels=\"{}\" uomLabels=\"{} {}\" srsDimension=\"2\"><gml:lowerCorner>{} {}</gml:lowerCorner><gml:upperCorner>{} {}</gml:upperCorner></gml:Envelope></gml:boundedBy><wcs:CoverageId>{}</wcs:CoverageId><gml:domainSet><gml:RectifiedGrid gml:id=\"grid00__{}\" dimension=\"2\"><gml:limits><gml:GridEnvelope><gml:low>0 0</gml:low><gml:high>{} {}</gml:high></gml:GridEnvelope></gml:limits><gml:axisLabels>i j</gml:axisLabels><gml:origin><gml:Point gml:id=\"p00_{}\" srsName=\"{}\"><gml:pos>{} {}</gml:pos></gml:Point></gml:origin><gml:offsetVector srsName=\"{}\">{} {}</gml:offsetVector><gml:offsetVector srsName=\"{}\">{} {}</gml:offsetVector></gml:RectifiedGrid></gml:domainSet>{}<wcs:ServiceParameters><wcs:CoverageSubtype>RectifiedGridCoverage</wcs:CoverageSubtype><wcs:nativeFormat>image/tiff</wcs:nativeFormat></wcs:ServiceParameters></wcs:CoverageDescription>",
            xml(&coverage.identifier),
            xml(&coverage.crs_uri),
            axis_labels,
            unit,
            unit,
            lower_first,
            lower_second,
            upper_first,
            upper_second,
            xml(&coverage.identifier),
            xml(&coverage.identifier),
            coverage.width - 1,
            coverage.height - 1,
            xml(&coverage.identifier),
            xml(&coverage.crs_uri),
            origin_first,
            origin_second,
            xml(&coverage.crs_uri),
            first_offset_first,
            first_offset_second,
            xml(&coverage.crs_uri),
            second_offset_first,
            second_offset_second,
            range_type,
        ))
    }

    /// Serializes a bounded WCS 1.0.0 coverage description for the requested coverages.
    ///
    /// # Errors
    /// Returns a stable error for an empty, duplicate, invalid, unknown, or oversized identifier
    /// list, or for invalid published metadata.
    pub fn describe_coverage_100(
        &self,
        identifiers: &[String],
    ) -> Result<String, DescribeCoverageError> {
        if identifiers.is_empty() || identifiers.len() > MAX_COVERAGES {
            return Err(DescribeCoverageError::InvalidIdentifier);
        }
        let mut requested = std::collections::BTreeSet::new();
        let mut coverages = Vec::with_capacity(identifiers.len());
        for identifier in identifiers {
            validate_text(identifier).map_err(|_| DescribeCoverageError::InvalidIdentifier)?;
            if identifier.is_empty() || !requested.insert(identifier.as_str()) {
                return Err(DescribeCoverageError::InvalidIdentifier);
            }
            let coverage = self
                .coverages
                .iter()
                .find(|coverage| coverage.identifier == *identifier)
                .ok_or(DescribeCoverageError::NotDefined)?;
            validate_coverage(coverage).map_err(|_| DescribeCoverageError::InvalidMetadata)?;
            coverages.push(coverage);
        }
        let mut output = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><wcs:CoverageDescription xmlns:wcs=\"http://www.opengis.net/wcs\" xmlns:gml=\"http://www.opengis.net/gml\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:schemaLocation=\"http://www.opengis.net/wcs http://schemas.opengis.net/wcs/1.0.0/describeCoverage.xsd\" version=\"1.0.0\">",
        );
        for coverage in coverages {
            write_wcs_100_coverage_description(&mut output, coverage);
        }
        output.push_str("</wcs:CoverageDescription>");
        Ok(output)
    }
}

fn write_wcs_100_coverage_description(output: &mut String, coverage: &CoverageSummary) {
    let crs = xml(&legacy_crs_name(&coverage.crs_uri));
    let offset_x = (coverage.upper.0 - coverage.lower.0) / f64::from(coverage.width);
    let offset_y = (coverage.upper.1 - coverage.lower.1) / f64::from(coverage.height);
    let origin_x = coverage.lower.0 + offset_x / 2.0;
    let origin_y = coverage.upper.1 - offset_y / 2.0;
    let wgs84_lower = coverage.wgs84_lower.unwrap_or(coverage.lower);
    let wgs84_upper = coverage.wgs84_upper.unwrap_or(coverage.upper);
    write!(
        output,
        "<wcs:CoverageOffering><wcs:description>{}</wcs:description><wcs:name>{}</wcs:name><wcs:label>{}</wcs:label><wcs:lonLatEnvelope srsName=\"urn:ogc:def:crs:OGC:1.3:CRS84\"><gml:pos>{} {}</gml:pos><gml:pos>{} {}</gml:pos></wcs:lonLatEnvelope>",
        xml(coverage.abstract_text.as_deref().unwrap_or(&coverage.title)),
        xml(&coverage.identifier),
        xml(&coverage.title),
        wcs_number(wgs84_lower.0),
        wcs_number(wgs84_lower.1),
        wcs_number(wgs84_upper.0),
        wcs_number(wgs84_upper.1),
    )
    .expect("writing to a String cannot fail");
    if !coverage.keywords.is_empty() {
        output.push_str("<wcs:keywords>");
        for keyword in &coverage.keywords {
            write!(output, "<wcs:keyword>{}</wcs:keyword>", xml(keyword))
                .expect("writing to a String cannot fail");
        }
        output.push_str("</wcs:keywords>");
    }
    write!(
        output,
        "<wcs:domainSet><wcs:spatialDomain><gml:Envelope srsName=\"{crs}\"><gml:pos>{} {}</gml:pos><gml:pos>{} {}</gml:pos></gml:Envelope><gml:RectifiedGrid dimension=\"2\" srsName=\"{crs}\"><gml:limits><gml:GridEnvelope><gml:low>0 0</gml:low><gml:high>{} {}</gml:high></gml:GridEnvelope></gml:limits><gml:axisName>x</gml:axisName><gml:axisName>y</gml:axisName><gml:origin><gml:pos>{} {}</gml:pos></gml:origin><gml:offsetVector>{} 0</gml:offsetVector><gml:offsetVector>0 {}</gml:offsetVector></gml:RectifiedGrid></wcs:spatialDomain></wcs:domainSet><wcs:rangeSet><wcs:RangeSet><wcs:name>{}</wcs:name><wcs:label>{}</wcs:label><wcs:axisDescription><wcs:AxisDescription><wcs:name>Band</wcs:name><wcs:label>Band</wcs:label><wcs:values>",
        wcs_number(coverage.lower.0),
        wcs_number(coverage.lower.1),
        wcs_number(coverage.upper.0),
        wcs_number(coverage.upper.1),
        coverage.width - 1,
        coverage.height - 1,
        wcs_number(origin_x),
        wcs_number(origin_y),
        wcs_number(offset_x),
        wcs_number(-offset_y),
        xml(&coverage.identifier),
        xml(&coverage.title),
    )
    .expect("writing to a String cannot fail");
    if coverage.bands.len() > 1 {
        write!(
            output,
            "<wcs:interval><wcs:min>1</wcs:min><wcs:max>{}</wcs:max></wcs:interval>",
            coverage.bands.len()
        )
        .expect("writing to a String cannot fail");
    } else {
        output.push_str("<wcs:singleValue>1</wcs:singleValue>");
    }
    write!(
        output,
        "</wcs:values></wcs:AxisDescription></wcs:axisDescription></wcs:RangeSet></wcs:rangeSet><wcs:supportedCRSs><wcs:requestResponseCRSs>{crs}</wcs:requestResponseCRSs></wcs:supportedCRSs><wcs:supportedFormats nativeFormat=\"GeoTIFF\"><wcs:formats>GeoTIFF</wcs:formats></wcs:supportedFormats><wcs:supportedInterpolations default=\"nearest neighbor\"><wcs:interpolationMethod>nearest neighbor</wcs:interpolationMethod></wcs:supportedInterpolations></wcs:CoverageOffering>"
    )
    .expect("writing to a String cannot fail");
}

fn legacy_crs_name(crs_uri: &str) -> String {
    crs_uri
        .strip_prefix("http://www.opengis.net/def/crs/EPSG/0/")
        .map_or_else(|| crs_uri.to_owned(), |code| format!("EPSG:{code}"))
}

fn write_wcs_100_operation(output: &mut String, operation: &str, endpoint: &str) {
    write!(
        output,
        "<wcs:{operation}><wcs:DCPType><wcs:HTTP><wcs:Get><wcs:OnlineResource xlink:href=\"{endpoint}\"/></wcs:Get></wcs:HTTP></wcs:DCPType><wcs:DCPType><wcs:HTTP><wcs:Post><wcs:OnlineResource xlink:href=\"{endpoint}\"/></wcs:Post></wcs:HTTP></wcs:DCPType></wcs:{operation}>"
    )
    .expect("writing to a String cannot fail");
}

fn write_wcs_100_contact(output: &mut String, provider: Option<&ServiceProvider>, endpoint: &str) {
    let Some(provider) = provider else {
        return;
    };
    write!(
        output,
        "<wcs:responsibleParty><wcs:individualName>{}</wcs:individualName><wcs:organisationName>{}</wcs:organisationName><wcs:positionName>{}</wcs:positionName><wcs:contactInfo><wcs:phone>",
        xml(&provider.individual_name),
        xml(&provider.name),
        xml(&provider.position_name),
    )
    .expect("writing to a String cannot fail");
    if !provider.voice.is_empty() {
        write!(output, "<wcs:voice>{}</wcs:voice>", xml(&provider.voice))
            .expect("writing to a String cannot fail");
    }
    if !provider.facsimile.is_empty() {
        write!(
            output,
            "<wcs:facsimile>{}</wcs:facsimile>",
            xml(&provider.facsimile)
        )
        .expect("writing to a String cannot fail");
    }
    output.push_str("</wcs:phone><wcs:address>");
    for (element, value) in [
        ("deliveryPoint", provider.delivery_point.as_str()),
        ("city", provider.city.as_str()),
        ("administrativeArea", provider.administrative_area.as_str()),
        ("postalCode", provider.postal_code.as_str()),
        ("country", provider.country.as_str()),
        ("electronicMailAddress", provider.email.as_str()),
    ] {
        if !value.is_empty() {
            write!(output, "<wcs:{element}>{}</wcs:{element}>", xml(value))
                .expect("writing to a String cannot fail");
        }
    }
    write!(
        output,
        "</wcs:address><wcs:onlineResource xlink:href=\"{endpoint}\"/></wcs:contactInfo></wcs:responsibleParty>"
    )
    .expect("writing to a String cannot fail");
}

fn write_wcs_100_coverage_summary(output: &mut String, coverage: &CoverageSummary) {
    output.push_str("<wcs:CoverageOfferingBrief>");
    if let Some(abstract_text) = &coverage.abstract_text {
        write!(
            output,
            "<wcs:description>{}</wcs:description>",
            xml(abstract_text)
        )
        .expect("writing to a String cannot fail");
    }
    write!(
        output,
        "<wcs:name>{}</wcs:name><wcs:label>{}</wcs:label>",
        xml(&coverage.identifier),
        xml(&coverage.title),
    )
    .expect("writing to a String cannot fail");
    if let (Some(lower), Some(upper)) = (coverage.wgs84_lower, coverage.wgs84_upper) {
        write!(
            output,
            "<wcs:lonLatEnvelope srsName=\"urn:ogc:def:crs:OGC:1.3:CRS84\"><gml:pos>{} {}</gml:pos><gml:pos>{} {}</gml:pos></wcs:lonLatEnvelope>",
            lower.0, lower.1, upper.0, upper.1,
        )
        .expect("writing to a String cannot fail");
    }
    if !coverage.keywords.is_empty() {
        output.push_str("<wcs:keywords>");
        for keyword in &coverage.keywords {
            write!(output, "<wcs:keyword>{}</wcs:keyword>", xml(keyword))
                .expect("writing to a String cannot fail");
        }
        output.push_str("</wcs:keywords>");
    }
    output.push_str("</wcs:CoverageOfferingBrief>");
}

fn write_coverage_summary(output: &mut String, coverage: &CoverageSummary) {
    write!(
        output,
        "<wcs:CoverageSummary><ows:Title>{}</ows:Title>",
        xml(&coverage.title),
    )
    .expect("writing to a String cannot fail");
    if let Some(abstract_text) = &coverage.abstract_text {
        write!(
            output,
            "<ows:Abstract>{}</ows:Abstract>",
            xml(abstract_text)
        )
        .expect("writing to a String cannot fail");
    }
    if !coverage.keywords.is_empty() {
        output.push_str("<ows:Keywords>");
        for keyword in &coverage.keywords {
            write!(output, "<ows:Keyword>{}</ows:Keyword>", xml(keyword))
                .expect("writing to a String cannot fail");
        }
        output.push_str("</ows:Keywords>");
    }
    write!(
        output,
        "<wcs:CoverageId>{}</wcs:CoverageId><wcs:CoverageSubtype>RectifiedGridCoverage</wcs:CoverageSubtype><ows:BoundingBox crs=\"{}\"><ows:LowerCorner>{} {}</ows:LowerCorner><ows:UpperCorner>{} {}</ows:UpperCorner></ows:BoundingBox>",
        xml(&coverage.identifier),
        xml(&coverage.crs_uri),
        coverage.lower.0,
        coverage.lower.1,
        coverage.upper.0,
        coverage.upper.1,
    )
    .expect("writing to a String cannot fail");
    if let (Some(lower), Some(upper)) = (coverage.wgs84_lower, coverage.wgs84_upper) {
        write!(
            output,
            "<ows:WGS84BoundingBox><ows:LowerCorner>{} {}</ows:LowerCorner><ows:UpperCorner>{} {}</ows:UpperCorner></ows:WGS84BoundingBox>",
            lower.0, lower.1, upper.0, upper.1
        )
        .expect("writing to a String cannot fail");
    }
    output.push_str("</wcs:CoverageSummary>");
}

fn operation_bindings(endpoint: &str) -> String {
    format!(
        "<ows:DCP><ows:HTTP><ows:Get xlink:href=\"{endpoint}\"/></ows:HTTP></ows:DCP><ows:DCP><ows:HTTP><ows:Post xlink:href=\"{endpoint}\"/></ows:HTTP></ows:DCP>"
    )
}

fn validate_provider(provider: &ServiceProvider) -> Result<(), CapabilitiesError> {
    for value in [
        &provider.name,
        &provider.individual_name,
        &provider.position_name,
        &provider.city,
        &provider.administrative_area,
        &provider.country,
        &provider.email,
    ] {
        validate_text(value)?;
    }
    Ok(())
}

fn write_service_provider(output: &mut String, provider: Option<&ServiceProvider>, endpoint: &str) {
    let Some(provider) = provider else {
        return;
    };
    let provider_xml = format!(
        "<ows:ServiceProvider><ows:ProviderName>{}</ows:ProviderName><ows:ProviderSite xlink:href=\"{}\"/><ows:ServiceContact><ows:IndividualName>{}</ows:IndividualName><ows:PositionName>{}</ows:PositionName><ows:ContactInfo><ows:Phone/><ows:Address><ows:City>{}</ows:City><ows:AdministrativeArea>{}</ows:AdministrativeArea><ows:Country>{}</ows:Country><ows:ElectronicMailAddress>{}</ows:ElectronicMailAddress></ows:Address><ows:OnlineResource xlink:href=\"{}\"/></ows:ContactInfo></ows:ServiceContact></ows:ServiceProvider>",
        xml(&provider.name),
        endpoint,
        xml(&provider.individual_name),
        xml(&provider.position_name),
        xml(&provider.city),
        xml(&provider.administrative_area),
        xml(&provider.country),
        xml(&provider.email),
        endpoint,
    );
    output.insert_str(
        output
            .find("<ows:OperationsMetadata>")
            .expect("capabilities template contains operations metadata"),
        &provider_xml,
    );
}

fn kvp_endpoint(base: &str) -> String {
    if base.contains('?') {
        if base.ends_with(['?', '&']) {
            base.to_owned()
        } else {
            format!("{base}&")
        }
    } else {
        format!("{base}?")
    }
}

fn validate_text(value: &str) -> Result<(), CapabilitiesError> {
    if value.is_empty()
        || value.len() > MAX_TEXT_BYTES
        || value
            .chars()
            .any(|character| character < '\u{20}' && !matches!(character, '\t' | '\n' | '\r'))
    {
        Err(CapabilitiesError)
    } else {
        Ok(())
    }
}

fn validate_coverage(coverage: &CoverageSummary) -> Result<(), CapabilitiesError> {
    validate_text(&coverage.identifier)?;
    validate_text(&coverage.title)?;
    validate_text(&coverage.crs_uri)?;
    if let Some(abstract_text) = &coverage.abstract_text {
        validate_text(abstract_text)?;
    }
    if coverage.keywords.len() > 64 {
        return Err(CapabilitiesError);
    }
    for keyword in &coverage.keywords {
        validate_text(keyword)?;
    }
    if !coverage.lower.0.is_finite()
        || !coverage.lower.1.is_finite()
        || !coverage.upper.0.is_finite()
        || !coverage.upper.1.is_finite()
        || coverage.lower.0 > coverage.upper.0
        || coverage.lower.1 > coverage.upper.1
        || coverage.wgs84_lower.is_some() != coverage.wgs84_upper.is_some()
        || coverage
            .wgs84_lower
            .zip(coverage.wgs84_upper)
            .is_some_and(|(lower, upper)| {
                !lower.0.is_finite()
                    || !lower.1.is_finite()
                    || !upper.0.is_finite()
                    || !upper.1.is_finite()
                    || lower.0 > upper.0
                    || lower.1 > upper.1
            })
        || coverage.width == 0
        || coverage.height == 0
        || coverage.bands.is_empty()
        || coverage.bands.len() > 256
    {
        return Err(CapabilitiesError);
    }
    let mut band_names = std::collections::BTreeSet::new();
    for band in &coverage.bands {
        validate_text(&band.name)?;
        if !band_names.insert(band.name.as_str()) {
            return Err(CapabilitiesError);
        }
    }
    Ok(())
}

fn xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn wcs_number(value: f64) -> String {
    if value.is_nan() {
        "NaN".to_owned()
    } else if value == f64::INFINITY {
        "Infinity".to_owned()
    } else if value == f64::NEG_INFINITY {
        "-Infinity".to_owned()
    } else {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn range_field(name: &str) -> RangeField {
        RangeField {
            name: name.to_owned(),
            data_type: RangeDataType::UInt8,
            no_data: None,
        }
    }

    fn provider() -> ServiceProvider {
        ServiceProvider {
            name: "OSGeo & Friends".to_owned(),
            individual_name: "Raster <Operator>".to_owned(),
            position_name: "Geographer".to_owned(),
            voice: String::new(),
            facsimile: String::new(),
            delivery_point: String::new(),
            city: "Alexandria".to_owned(),
            administrative_area: "Coast".to_owned(),
            postal_code: String::new(),
            country: "Egypt".to_owned(),
            email: "operator@example.invalid".to_owned(),
        }
    }

    #[test]
    fn capabilities_emit_bounded_coverage_summaries_and_escape_text() {
        let document = Capabilities {
            service: ServiceMetadata {
                title: "Raster & imagery".to_owned(),
                abstract_text: "Coverage <service>".to_owned(),
                keywords: vec!["coverage & raster".to_owned()],
                online_resource: "https://example.invalid/wcs".to_owned(),
                update_sequence: 7,
                provider: Some(provider()),
            },
            coverages: vec![CoverageSummary {
                identifier: "demo__elevation".to_owned(),
                title: "Elevation & terrain".to_owned(),
                abstract_text: Some("A <bounded> coverage".to_owned()),
                keywords: vec!["terrain & height".to_owned()],
                crs_uri: "http://www.opengis.net/def/crs/EPSG/0/4326".to_owned(),
                lower: (0.0, 1.0),
                upper: (2.0, 3.0),
                wgs84_lower: Some((0.0, 1.0)),
                wgs84_upper: Some((2.0, 3.0)),
                width: 2,
                height: 1,
                bands: vec![range_field("value")],
            }],
            get_coverage: false,
        }
        .to_xml()
        .unwrap();
        assert!(document.contains("version=\"2.0.1\""));
        assert!(document.contains("xmlns:gml=\"http://www.opengis.net/gml/3.2\""));
        assert!(document.contains("xmlns:gmlcov=\"http://www.opengis.net/gmlcov/1.0\""));
        assert!(document.contains("xmlns:int=\"https://www.opengis.net/wcs/interpolation/1.0\""));
        assert!(document.contains("WCS_protocol-binding_get-kvp/1.0.1"));
        assert!(document.contains("WCS_protocol-binding_post-xml/1.0"));
        assert!(document.contains("conf/nearest-neighbor"));
        assert!(document.contains("conf/linear"));
        assert!(document.contains("conf/cubic"));
        assert!(document.contains("<int:InterpolationMetadata>"));
        assert!(document.contains("<crs:CrsMetadata crs=\"http://www.opengis.net/wcs/crs/1.0\">"));
        assert_eq!(document.matches("<crs:crsSupported>").count(), 4);
        assert!(document.contains("/interpolation/OGC/1/linear"));
        assert!(document.contains("/interpolation/OGC/1/cubic"));
        assert!(document.contains("WCS_geotiff-coverages/1.0/conf/geotiff-coverage"));
        assert_eq!(document.matches("<wcs:formatSupported>").count(), 4);
        assert!(
            document.contains("<wcs:formatSupported>application/gml+xml</wcs:formatSupported>")
        );
        assert!(document.contains("<wcs:formatSupported>text/plain</wcs:formatSupported>"));
        assert!(document.contains("xlink:href=\"https://example.invalid/wcs?\""));
        assert_eq!(
            kvp_endpoint("https://example.invalid/wcs?a=1"),
            "https://example.invalid/wcs?a=1&"
        );
        assert!(document.contains("Raster &amp; imagery"));
        assert!(document.contains(
            "<ows:Keywords><ows:Keyword>coverage &amp; raster</ows:Keyword></ows:Keywords>"
        ));
        assert!(document.contains(
            "<ows:Keywords><ows:Keyword>terrain &amp; height</ows:Keyword></ows:Keywords><wcs:CoverageId>demo__elevation</wcs:CoverageId>"
        ));
        assert!(document.contains("<ows:Abstract>A &lt;bounded&gt; coverage</ows:Abstract>"));
        assert!(document.contains(
            "<ows:WGS84BoundingBox><ows:LowerCorner>0 1</ows:LowerCorner><ows:UpperCorner>2 3</ows:UpperCorner></ows:WGS84BoundingBox>"
        ));
        assert!(document.contains("<ows:ProviderName>OSGeo &amp; Friends</ows:ProviderName>"));
        assert!(
            document.contains("<ows:IndividualName>Raster &lt;Operator&gt;</ows:IndividualName>")
        );
        assert!(
            document.contains("<ows:OnlineResource xlink:href=\"https://example.invalid/wcs?\"/>")
        );
        assert!(document.contains("demo__elevation"));
        assert!(document.contains(
            "<ows:Constraint name=\"PostEncoding\"><ows:AllowedValues><ows:Value>XML</ows:Value></ows:AllowedValues></ows:Constraint>"
        ));
        assert!(document.contains("name=\"DescribeCoverage\""));
        assert!(!document.contains("name=\"GetCoverage\""));
        let get_capabilities = document
            .split_once("<ows:Operation name=\"GetCapabilities\">")
            .unwrap()
            .1
            .split_once("</ows:Operation>")
            .unwrap()
            .0;
        assert_eq!(get_capabilities.matches("<ows:DCP>").count(), 2);
        assert_eq!(get_capabilities.matches("<ows:Get ").count(), 1);
        assert_eq!(get_capabilities.matches("<ows:Post ").count(), 1);
        let describe = document
            .split_once("<ows:Operation name=\"DescribeCoverage\">")
            .unwrap()
            .1
            .split_once("</ows:Operation>")
            .unwrap()
            .0;
        assert_eq!(describe.matches("<ows:DCP>").count(), 2);
        assert_eq!(describe.matches("<ows:Post ").count(), 1);
    }

    #[test]
    fn wcs_100_capabilities_use_legacy_root_bindings_and_coverage_inventory() {
        let coverage = |identifier: &str| CoverageSummary {
            identifier: identifier.to_owned(),
            title: format!("{identifier} title"),
            abstract_text: Some(format!("{identifier} abstract")),
            keywords: vec!["raster".to_owned()],
            crs_uri: "http://www.opengis.net/def/crs/EPSG/0/4326".to_owned(),
            lower: (0.0, 1.0),
            upper: (2.0, 3.0),
            wgs84_lower: Some((0.0, 1.0)),
            wgs84_upper: Some((2.0, 3.0)),
            width: 2,
            height: 1,
            bands: vec![range_field("value")],
        };
        let document = Capabilities {
            service: ServiceMetadata {
                title: "Legacy raster service".to_owned(),
                abstract_text: "Legacy coverage access".to_owned(),
                keywords: vec!["WCS".to_owned()],
                online_resource: "https://example.invalid/wcs".to_owned(),
                update_sequence: 9,
                provider: Some(provider()),
            },
            coverages: vec![coverage("demo__one"), coverage("demo__two")],
            get_coverage: true,
        }
        .to_xml_100()
        .unwrap();

        assert!(
            document.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?><wcs:WCS_Capabilities")
        );
        assert!(document.contains("xmlns:wcs=\"http://www.opengis.net/wcs\""));
        assert!(document.contains("version=\"1.0.0\" updateSequence=\"9\""));
        assert!(document.contains("<wcs:Service><wcs:description>Legacy coverage access</wcs:description><wcs:name>WCS</wcs:name>"));
        assert_eq!(document.matches("<wcs:CoverageOfferingBrief>").count(), 2);
        assert!(document.contains("<wcs:name>demo__one</wcs:name>"));
        assert!(document.contains("<wcs:name>demo__two</wcs:name>"));
        assert_eq!(document.matches("<wcs:GetCapabilities>").count(), 1);
        assert_eq!(document.matches("<wcs:DescribeCoverage>").count(), 1);
        assert_eq!(document.matches("<wcs:GetCoverage>").count(), 1);
        assert_eq!(document.matches("<wcs:DCPType>").count(), 6);
        assert_eq!(document.matches("<wcs:OnlineResource ").count(), 6);
        assert!(
            document.contains("<wcs:Exception><wcs:Format>application/vnd.ogc.se_xml</wcs:Format>")
        );
        assert!(
            document.contains("<wcs:lonLatEnvelope srsName=\"urn:ogc:def:crs:OGC:1.3:CRS84\">")
        );
        let mut reader = quick_xml::Reader::from_str(&document);
        reader.config_mut().check_end_names = true;
        loop {
            if matches!(reader.read_event().unwrap(), quick_xml::events::Event::Eof) {
                break;
            }
        }
    }

    #[test]
    fn parses_bounded_wcs_xml_post_core_profile() {
        let context = request_context_from_xml(
            "xml-wcs".to_owned(),
            br#"<wcs:GetCoverage xmlns:wcs="http://www.opengis.net/wcs/2.0" service="WCS" version="2.0.1"><wcs:CoverageId>demo__elevation</wcs:CoverageId><wcs:DimensionTrim><wcs:Dimension>x</wcs:Dimension><wcs:TrimHigh>50</wcs:TrimHigh></wcs:DimensionTrim><wcs:DimensionSlice><wcs:Dimension>y</wcs:Dimension><wcs:SlicePoint>25</wcs:SlicePoint></wcs:DimensionSlice><wcs:format>image/tiff; application=geotiff</wcs:format></wcs:GetCoverage>"#,
            16 * 1024,
        )
        .unwrap();
        assert_eq!(context.service, Service::Wcs);
        assert_eq!(context.operation, "GetCoverage");
        assert_eq!(context.version.unwrap().to_string(), "2.0.1");
        assert_eq!(
            context.parameters.values("COVERAGEID"),
            &["demo__elevation".to_owned()]
        );
        assert_eq!(
            context.parameters.values("SUBSET"),
            &["x(*,50)".to_owned(), "y(25)".to_owned()]
        );
        assert_eq!(
            context.parameters.values("FORMAT"),
            &["image/tiff; application=geotiff".to_owned()]
        );

        let capabilities = request_context_from_xml(
            "xml-capabilities".to_owned(),
            br#"<wcs:GetCapabilities xmlns:wcs="http://www.opengis.net/wcs/2.0" service="WCS"><ows:AcceptVersions xmlns:ows="http://www.opengis.net/ows/2.0"><ows:Version>2.0.1</ows:Version></ows:AcceptVersions></wcs:GetCapabilities>"#,
            4096,
        )
        .unwrap();
        assert_eq!(capabilities.operation, "GetCapabilities");
        assert_eq!(
            capabilities.parameters.values("ACCEPTVERSIONS"),
            &["2.0.1".to_owned()]
        );
    }

    #[test]
    fn normalizes_wcs_xml_scaling_range_and_crs_extensions() {
        let context = request_context_from_xml(
            "xml-extensions".to_owned(),
            br#"<wcs:GetCoverage xmlns:wcs="http://www.opengis.net/wcs/2.0" xmlns:scal="http://www.opengis.net/WCS_service-extension_scaling/1.0" xmlns:rsub="http://www.opengis.net/wcs/range-subsetting/1.0" xmlns:crs="http://www.opengis.net/wcs/crs/1.0" service="WCS" version="2.0.1"><wcs:CoverageId>demo__rgb</wcs:CoverageId><wcs:Extension><scal:Scaling><scal:ScaleToSize><scal:TargetAxisSize><scal:axis>http://www.opengis.net/def/axis/OGC/1/i</scal:axis><scal:targetSize>20</scal:targetSize></scal:TargetAxisSize><scal:TargetAxisSize><scal:axis>j</scal:axis><scal:targetSize>10</scal:targetSize></scal:TargetAxisSize></scal:ScaleToSize></scal:Scaling><rsub:RangeSubset><rsub:RangeItem><rsub:rangeComponent>red</rsub:rangeComponent></rsub:RangeItem><rsub:RangeItem><rsub:RangeInterval><rsub:startComponent>green</rsub:startComponent><rsub:endComponent>blue</rsub:endComponent></rsub:RangeInterval></rsub:RangeItem></rsub:RangeSubset><crs:subsettingCrs>http://www.opengis.net/def/crs/EPSG/0/3857</crs:subsettingCrs><crs:outputCrs>http://www.opengis.net/def/crs/EPSG/0/4326</crs:outputCrs></wcs:Extension></wcs:GetCoverage>"#,
            16 * 1024,
        )
        .unwrap();
        assert_eq!(
            context.parameters.values("SCALESIZE"),
            &["x(20)".to_owned(), "y(10)".to_owned()]
        );
        assert_eq!(
            context.parameters.values("RANGESUBSET"),
            &["red,green:blue".to_owned()]
        );
        assert_eq!(
            context.parameters.values("SUBSETTINGCRS"),
            &["http://www.opengis.net/def/crs/EPSG/0/3857".to_owned()]
        );
        assert_eq!(
            context.parameters.values("OUTPUTCRS"),
            &["http://www.opengis.net/def/crs/EPSG/0/4326".to_owned()]
        );

        let factor = request_context_from_xml(
            "xml-factor".to_owned(),
            br#"<wcs:GetCoverage xmlns:wcs="http://www.opengis.net/wcs/2.0" xmlns:scal="http://www.opengis.net/WCS_service-extension_scaling/1.0" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:schemaLocation="http://www.opengis.net/wcs/2.0 http://schemas.opengis.net/wcs/2.0/wcsAll.xsd" service="WCS" version="2.0.1"><wcs:Extension><scal:Scaling><scal:ScaleByFactor><scal:scaleFactor>2.5</scal:scaleFactor></scal:ScaleByFactor></scal:Scaling></wcs:Extension><wcs:CoverageId>demo__rgb</wcs:CoverageId></wcs:GetCoverage>"#,
            4096,
        )
        .unwrap();
        assert_eq!(factor.parameters.values("SCALEFACTOR"), &["2.5".to_owned()]);

        let axes = request_context_from_xml(
            "xml-axes-factor".to_owned(),
            br#"<wcs:GetCoverage xmlns:wcs="http://www.opengis.net/wcs/2.0" xmlns:scal="http://www.opengis.net/WCS_service-extension_scaling/1.0" service="WCS" version="2.0.1"><wcs:Extension><scal:Scaling><scal:ScaleAxesByFactor><scal:ScaleAxis><scal:axis>http://www.opengis.net/def/axis/OGC/1/i</scal:axis><scal:scaleFactor>3.5</scal:scaleFactor></scal:ScaleAxis><scal:ScaleAxis><scal:axis>j</scal:axis><scal:scaleFactor>2</scal:scaleFactor></scal:ScaleAxis></scal:ScaleAxesByFactor></scal:Scaling></wcs:Extension><wcs:CoverageId>demo</wcs:CoverageId></wcs:GetCoverage>"#,
            4096,
        )
        .unwrap();
        assert_eq!(
            axes.parameters.values("SCALEAXES"),
            &["x(3.5)".to_owned(), "y(2)".to_owned()]
        );

        let extent = request_context_from_xml(
            "xml-extent".to_owned(),
            br#"<wcs:GetCoverage xmlns:wcs="http://www.opengis.net/wcs/2.0" xmlns:scal="http://www.opengis.net/WCS_service-extension_scaling/1.0" service="WCS" version="2.0.1"><wcs:Extension><scal:Scaling><scal:ScaleToExtent><scal:TargetAxisExtent><scal:axis>i</scal:axis><scal:low>10</scal:low><scal:high>209</scal:high></scal:TargetAxisExtent><scal:TargetAxisExtent><scal:axis>j</scal:axis><scal:low>20</scal:low><scal:high>319</scal:high></scal:TargetAxisExtent></scal:ScaleToExtent></scal:Scaling></wcs:Extension><wcs:CoverageId>demo</wcs:CoverageId></wcs:GetCoverage>"#,
            4096,
        )
        .unwrap();
        assert_eq!(
            extent.parameters.values("SCALESIZE"),
            &["x(200)".to_owned(), "y(300)".to_owned()]
        );

        let nearest = request_context_from_xml(
            "xml-nearest".to_owned(),
            br#"<wcs:GetCoverage xmlns:wcs="http://www.opengis.net/wcs/2.0" xmlns:int="http://www.opengis.net/WCS_service-extension_interpolation/1.0" service="WCS" version="2.0.1"><wcs:Extension><int:Interpolation><int:InterpolationMethod interpolationMethod="http://www.opengis.net/def/interpolation/OGC/1/nearest-neighbor"/></int:Interpolation></wcs:Extension><wcs:CoverageId>demo</wcs:CoverageId></wcs:GetCoverage>"#,
            4096,
        )
        .unwrap();
        assert_eq!(
            nearest.parameters.values("INTERPOLATION"),
            &["http://www.opengis.net/def/interpolation/OGC/1/nearest-neighbor".to_owned()]
        );
        let linear = request_context_from_xml(
            "xml-linear".to_owned(),
            br#"<wcs:GetCoverage xmlns:wcs="http://www.opengis.net/wcs/2.0" xmlns:int="http://www.opengis.net/WCS_service-extension_interpolation/1.0" service="WCS" version="2.0.1"><wcs:Extension><int:Interpolation><int:InterpolationMethod interpolationMethod="http://www.opengis.net/def/interpolation/OGC/1/linear"/></int:Interpolation></wcs:Extension><wcs:CoverageId>demo</wcs:CoverageId></wcs:GetCoverage>"#,
            4096,
        )
        .unwrap();
        assert_eq!(
            linear.parameters.values("INTERPOLATION"),
            &["http://www.opengis.net/def/interpolation/OGC/1/linear".to_owned()]
        );
        let cubic = request_context_from_xml(
            "xml-cubic".to_owned(),
            br#"<wcs:GetCoverage xmlns:wcs="http://www.opengis.net/wcs/2.0" xmlns:int="http://www.opengis.net/WCS_service-extension_interpolation/1.0" service="WCS" version="2.0.1"><wcs:Extension><int:Interpolation><int:InterpolationMethod interpolationMethod="http://www.opengis.net/def/interpolation/OGC/1/cubic"/></int:Interpolation></wcs:Extension><wcs:CoverageId>demo</wcs:CoverageId></wcs:GetCoverage>"#,
            4096,
        )
        .unwrap();
        assert_eq!(
            cubic.parameters.values("INTERPOLATION"),
            &["http://www.opengis.net/def/interpolation/OGC/1/cubic".to_owned()]
        );
        let axes = request_context_from_xml(
            "xml-interpolation-axes".to_owned(),
            br#"<wcs:GetCoverage xmlns:wcs="http://www.opengis.net/wcs/2.0" xmlns:int="http://www.opengis.net/WCS_service-extension_interpolation/1.0" service="WCS" version="2.0.1"><wcs:Extension><int:Interpolation><int:InterpolationAxes><int:InterpolationAxis interpolationMethod="http://www.opengis.net/def/interpolation/OGC/1/linear" axis="http://www.opengis.net/def/axis/OGC/1/Long"/><int:InterpolationAxis interpolationMethod="http://www.opengis.net/def/interpolation/OGC/1/linear" axis="http://www.opengis.net/def/axis/OGC/1/Lat"/></int:InterpolationAxes></int:Interpolation></wcs:Extension><wcs:CoverageId>demo</wcs:CoverageId></wcs:GetCoverage>"#,
            4096,
        )
        .unwrap();
        assert_eq!(
            axes.parameters.values("INTERPOLATION"),
            &["http://www.opengis.net/def/axis/OGC/1/Lat:http://www.opengis.net/def/interpolation/OGC/1/linear,http://www.opengis.net/def/axis/OGC/1/Long:http://www.opengis.net/def/interpolation/OGC/1/linear".to_owned()]
        );
        let projected_axes = request_context_from_xml(
            "xml-projected-interpolation-axes".to_owned(),
            br#"<wcs:GetCoverage xmlns:wcs="http://www.opengis.net/wcs/2.0" xmlns:int="http://www.opengis.net/WCS_service-extension_interpolation/1.0" service="WCS" version="2.0.1"><wcs:Extension><int:Interpolation><int:InterpolationAxes><int:InterpolationAxis interpolationMethod="http://www.opengis.net/def/interpolation/OGC/1/cubic" axis="http://www.opengis.net/def/axis/OGC/1/N"/><int:InterpolationAxis interpolationMethod="http://www.opengis.net/def/interpolation/OGC/1/cubic" axis="http://www.opengis.net/def/axis/OGC/1/E"/></int:InterpolationAxes></int:Interpolation></wcs:Extension><wcs:CoverageId>demo</wcs:CoverageId></wcs:GetCoverage>"#,
            4096,
        )
        .unwrap();
        assert_eq!(
            projected_axes.parameters.values("INTERPOLATION"),
            &["http://www.opengis.net/def/axis/OGC/1/E:http://www.opengis.net/def/interpolation/OGC/1/cubic,http://www.opengis.net/def/axis/OGC/1/N:http://www.opengis.net/def/interpolation/OGC/1/cubic".to_owned()]
        );
    }

    #[test]
    fn rejects_unsafe_or_unsupported_wcs_xml_post() {
        for input in [
            br#"<!DOCTYPE x [<!ENTITY e SYSTEM "file:///etc/passwd">]><wcs:GetCapabilities xmlns:wcs="http://www.opengis.net/wcs/2.0"/>"#.as_slice(),
            br#"<wcs:GetCoverage xmlns:wcs="http://www.opengis.net/wcs/2.0" service="WCS" version="2.0.1"><wcs:CoverageId>demo</wcs:CoverageId><wcs:Extension/></wcs:GetCoverage>"#.as_slice(),
            br#"<wcs:DescribeCoverage xmlns:wcs="http://www.opengis.net/wcs/2.0" service="WCS" version="2.0.1"/>"#.as_slice(),
            br#"<wcs:GetCoverage xmlns:wcs="http://www.opengis.net/wcs/2.0" service="WCS" version="2.0.1"><wcs:CoverageId>demo</wcs:CoverageId><wcs:DimensionSlice><wcs:Dimension>x</wcs:Dimension><wcs:TrimLow>1</wcs:TrimLow></wcs:DimensionSlice></wcs:GetCoverage>"#.as_slice(),
            br#"<wcs:GetCoverage xmlns:wcs="http://www.opengis.net/wcs/2.0" xmlns:scal="urn:scal" service="WCS" version="2.0.1"><wcs:CoverageId>demo</wcs:CoverageId><wcs:Extension><scal:Scaling><scal:ScaleToSize><scal:TargetAxisSize><scal:axis>i</scal:axis><scal:targetSize>1</scal:targetSize></scal:TargetAxisSize></scal:ScaleToSize></scal:Scaling></wcs:Extension></wcs:GetCoverage>"#.as_slice(),
            br#"<wcs:GetCoverage xmlns:wcs="http://www.opengis.net/wcs/2.0" xmlns:rsub="urn:rsub" service="WCS" version="2.0.1"><wcs:CoverageId>demo</wcs:CoverageId><wcs:Extension><rsub:RangeSubset><rsub:RangeItem><rsub:rangeComponent>a</rsub:rangeComponent><rsub:RangeInterval><rsub:startComponent>a</rsub:startComponent><rsub:endComponent>b</rsub:endComponent></rsub:RangeInterval></rsub:RangeItem></rsub:RangeSubset></wcs:Extension></wcs:GetCoverage>"#.as_slice(),
            br#"<wcs:GetCoverage xmlns:wcs="http://www.opengis.net/wcs/2.0" xmlns:crs="urn:crs" service="WCS" version="2.0.1"><wcs:CoverageId>demo</wcs:CoverageId><wcs:Extension><wcs:Extension><crs:outputCrs>EPSG:4326</crs:outputCrs></wcs:Extension></wcs:Extension></wcs:GetCoverage>"#.as_slice(),
            br#"<evil:GetCapabilities xmlns:evil="urn:not-wcs" service="WCS"/>"#.as_slice(),
            br#"<wcs:GetCoverage xmlns:wcs="http://www.opengis.net/wcs/2.0" xmlns:scal="urn:not-scaling" service="WCS" version="2.0.1"><wcs:CoverageId>demo</wcs:CoverageId><wcs:Extension><scal:Scaling><scal:ScaleByFactor><scal:scaleFactor>2</scal:scaleFactor></scal:ScaleByFactor></scal:Scaling></wcs:Extension></wcs:GetCoverage>"#.as_slice(),
            br#"<wcs:GetCoverage xmlns:wcs="http://www.opengis.net/wcs/2.0" xmlns:scal="http://www.opengis.net/WCS_service-extension_scaling/1.0" service="WCS" version="2.0.1"><wcs:CoverageId>demo</wcs:CoverageId><wcs:Extension><scal:Scaling><scal:ScaleAxesByFactor><scal:ScaleAxis><scal:axis>i</scal:axis><scal:scaleFactor>2</scal:scaleFactor></scal:ScaleAxis></scal:ScaleAxesByFactor></scal:Scaling></wcs:Extension></wcs:GetCoverage>"#.as_slice(),
            br#"<wcs:GetCoverage xmlns:wcs="http://www.opengis.net/wcs/2.0" xmlns:scal="http://www.opengis.net/WCS_service-extension_scaling/1.0" service="WCS" version="2.0.1"><wcs:CoverageId>demo</wcs:CoverageId><wcs:Extension><scal:Scaling><scal:ScaleToExtent><scal:TargetAxisExtent><scal:axis>i</scal:axis><scal:low>10</scal:low><scal:high>9</scal:high></scal:TargetAxisExtent><scal:TargetAxisExtent><scal:axis>j</scal:axis><scal:low>0</scal:low><scal:high>1</scal:high></scal:TargetAxisExtent></scal:ScaleToExtent></scal:Scaling></wcs:Extension></wcs:GetCoverage>"#.as_slice(),
            br#"<wcs:GetCoverage xmlns:wcs="http://www.opengis.net/wcs/2.0" xmlns:int="http://www.opengis.net/WCS_service-extension_interpolation/1.0" service="WCS" version="2.0.1"><wcs:CoverageId>demo</wcs:CoverageId><wcs:Extension><int:Interpolation><int:InterpolationAxes><int:InterpolationAxis interpolationMethod="http://www.opengis.net/def/interpolation/OGC/1/nearest-neighbor" axis="http://www.opengis.net/def/axis/OGC/1/Lat"/><int:InterpolationAxis interpolationMethod="http://www.opengis.net/def/interpolation/OGC/1/nearest-neighbor" axis="http://www.opengis.net/def/axis/OGC/1/Lat"/></int:InterpolationAxes></int:Interpolation></wcs:Extension></wcs:GetCoverage>"#.as_slice(),
            br#"<wcs:GetCoverage xmlns:wcs="http://www.opengis.net/wcs/2.0" xmlns:int="http://www.opengis.net/WCS_service-extension_interpolation/1.0" service="WCS" version="2.0.1"><wcs:CoverageId>demo</wcs:CoverageId><wcs:Extension><int:Interpolation><int:InterpolationAxes><int:InterpolationAxis interpolationMethod="http://www.opengis.net/def/interpolation/OGC/1/nearest-neighbor" axis="http://www.opengis.net/def/axis/OGC/1/Lat"/><int:InterpolationAxis interpolationMethod="http://www.opengis.net/def/interpolation/OGC/1/linear" axis="http://www.opengis.net/def/axis/OGC/1/Long"/></int:InterpolationAxes></int:Interpolation></wcs:Extension></wcs:GetCoverage>"#.as_slice(),
            br#"<wcs:GetCoverage xmlns:wcs="http://www.opengis.net/wcs/2.0" xmlns:int="http://www.opengis.net/WCS_service-extension_interpolation/1.0" service="WCS" version="2.0.1"><wcs:CoverageId>demo</wcs:CoverageId><wcs:Extension><int:Interpolation><int:InterpolationAxes><int:InterpolationAxis interpolationMethod="http://www.opengis.net/def/interpolation/OGC/1/nearest-neighbor" axis="http://www.opengis.net/def/axis/OGC/1/Lat"/><int:InterpolationAxis interpolationMethod="http://www.opengis.net/def/interpolation/OGC/1/nearest-neighbor" axis="http://www.opengis.net/def/axis/OGC/1/time"/></int:InterpolationAxes></int:Interpolation></wcs:Extension></wcs:GetCoverage>"#.as_slice(),
        ] {
            assert!(request_context_from_xml("invalid".to_owned(), input, 4096).is_err());
        }
        assert_eq!(
            request_context_from_xml(
                "oversized".to_owned(),
                br#"<wcs:GetCapabilities xmlns:wcs="http://www.opengis.net/wcs/2.0"/>"#,
                8,
            ),
            Err(XmlRequestError::InvalidQuery)
        );
    }

    #[test]
    fn describes_only_a_published_coverage_with_escaped_metadata() {
        let capabilities = Capabilities {
            service: ServiceMetadata {
                title: "WCS".to_owned(),
                abstract_text: "Coverage service".to_owned(),
                keywords: Vec::new(),
                online_resource: "https://example.invalid/wcs".to_owned(),
                update_sequence: 1,
                provider: None,
            },
            coverages: vec![CoverageSummary {
                identifier: "demo__elevation".to_owned(),
                title: "Elevation".to_owned(),
                abstract_text: None,
                keywords: Vec::new(),
                crs_uri: "http://www.opengis.net/def/crs/EPSG/0/3857".to_owned(),
                lower: (-1.0, -2.0),
                upper: (3.0, 4.0),
                wgs84_lower: None,
                wgs84_upper: None,
                width: 2,
                height: 3,
                bands: vec![RangeField {
                    name: "value & quality".to_owned(),
                    data_type: RangeDataType::UInt16,
                    no_data: Some(65_535.0),
                }],
            }],
            get_coverage: false,
        };
        let both = capabilities
            .describe_coverage(&["demo__elevation", "demo__elevation"])
            .unwrap();
        assert_eq!(both.matches("<wcs:CoverageDescription ").count(), 2);
        assert_eq!(both.matches("<wcs:CoverageDescriptions ").count(), 1);
        // GML 3.2 requires an id on every geometry.
        assert!(both.contains("<gml:RectifiedGrid gml:id=\"grid00__demo__elevation\""));
        assert!(both.contains("<gml:Point gml:id=\"p00_demo__elevation\""));
        let document = capabilities
            .describe_coverage(&["demo__elevation"])
            .unwrap();
        assert!(document.contains("<wcs:CoverageId>demo__elevation</wcs:CoverageId>"));
        assert!(document.contains("<gml:lowerCorner>-1 -2</gml:lowerCorner>"));
        assert!(document.contains("<gml:high>1 2</gml:high>"));
        assert!(document.contains("axisLabels=\"E N\""));
        assert!(document.contains("<gml:axisLabels>i j</gml:axisLabels>"));
        assert!(document.contains("uomLabels=\"m m\""));
        assert!(document.contains("<gml:pos>0 3</gml:pos>"));
        assert!(document.contains(">2 0</gml:offsetVector>"));
        assert!(document.contains(">0 -2</gml:offsetVector>"));
        assert!(document.contains("<swe:field name=\"value &amp; quality\">"));
        assert!(document.contains("<swe:interval>0 65535</swe:interval>"));
        assert!(document.contains(">65535</swe:nilValue>"));
        assert!(document.contains("<wcs:nativeFormat>image/tiff</wcs:nativeFormat>"));
        let legacy = capabilities
            .describe_coverage_100(&["demo__elevation".to_owned()])
            .unwrap();
        assert!(legacy.contains("<wcs:CoverageDescription"));
        assert!(legacy.contains("version=\"1.0.0\""));
        assert!(legacy.contains("<wcs:CoverageOffering>"));
        assert!(legacy.contains("<wcs:name>demo__elevation</wcs:name>"));
        assert!(legacy.contains("<gml:Envelope srsName=\"EPSG:3857\">"));
        assert!(legacy.contains("<gml:high>1 2</gml:high>"));
        assert!(legacy.contains("<wcs:requestResponseCRSs>EPSG:3857"));
        assert!(legacy.contains("<wcs:formats>GeoTIFF</wcs:formats>"));
        assert!(legacy.contains("<wcs:interpolationMethod>nearest neighbor"));
        quick_xml::Reader::from_str(&legacy)
            .read_event()
            .expect("legacy description must parse");
        assert_eq!(
            capabilities.describe_coverage(&["missing"]),
            Err(DescribeCoverageError::NotDefined)
        );
        assert_eq!(
            capabilities.describe_coverage(&["bad\u{1}"]),
            Err(DescribeCoverageError::InvalidIdentifier)
        );
        assert_eq!(
            capabilities.describe_coverage_100(&[
                "demo__elevation".to_owned(),
                "demo__elevation".to_owned(),
            ]),
            Err(DescribeCoverageError::InvalidIdentifier)
        );
    }

    #[test]
    fn describe_coverage_uses_geoserver_geographic_axis_order() {
        let service = ServiceMetadata {
            title: "WCS".to_owned(),
            abstract_text: "Coverage service".to_owned(),
            keywords: Vec::new(),
            online_resource: "https://example.invalid/wcs".to_owned(),
            update_sequence: 1,
            provider: None,
        };
        let coverage = |crs_uri: &str| CoverageSummary {
            identifier: "geographic".to_owned(),
            title: "Geographic".to_owned(),
            abstract_text: None,
            keywords: Vec::new(),
            crs_uri: crs_uri.to_owned(),
            lower: (-10.0, -20.0),
            upper: (30.0, 40.0),
            wgs84_lower: None,
            wgs84_upper: None,
            width: 4,
            height: 3,
            bands: vec![range_field("value")],
        };
        let epsg = Capabilities {
            service: service.clone(),
            coverages: vec![coverage("http://www.opengis.net/def/crs/EPSG/0/4326")],
            get_coverage: true,
        }
        .describe_coverage(&["geographic"])
        .unwrap();
        assert!(epsg.contains("axisLabels=\"Lat Long\""));
        assert!(epsg.contains("uomLabels=\"Deg Deg\""));
        assert!(epsg.contains("<gml:lowerCorner>-20 -10</gml:lowerCorner>"));
        assert!(epsg.contains("<gml:upperCorner>40 30</gml:upperCorner>"));
        assert!(epsg.contains("<gml:axisLabels>i j</gml:axisLabels>"));
        assert!(epsg.contains("<gml:pos>30 -5</gml:pos>"));
        assert!(epsg.contains(">0 10</gml:offsetVector>"));
        assert!(epsg.contains(">-20 0</gml:offsetVector>"));

        let crs84 = Capabilities {
            service,
            coverages: vec![coverage("http://www.opengis.net/def/crs/OGC/1.3/CRS84")],
            get_coverage: true,
        }
        .describe_coverage(&["geographic"])
        .unwrap();
        assert!(crs84.contains("axisLabels=\"Long Lat\""));
        assert!(crs84.contains("<gml:lowerCorner>-10 -20</gml:lowerCorner>"));
        assert!(crs84.contains("<gml:pos>-5 30</gml:pos>"));
    }

    #[test]
    fn get_coverage_is_advertised_only_when_runtime_execution_is_enabled() {
        let mut capabilities = Capabilities {
            service: ServiceMetadata {
                title: "WCS".to_owned(),
                abstract_text: "Coverage service".to_owned(),
                keywords: Vec::new(),
                online_resource: "https://example.invalid/wcs".to_owned(),
                update_sequence: 1,
                provider: None,
            },
            coverages: Vec::new(),
            get_coverage: false,
        };
        assert!(
            !capabilities
                .to_xml()
                .unwrap()
                .contains("name=\"GetCoverage\"")
        );
        capabilities.get_coverage = true;
        assert!(
            capabilities
                .to_xml()
                .unwrap()
                .contains("name=\"GetCoverage\"")
        );
    }

    #[test]
    fn capabilities_allow_an_omitted_service_abstract_without_relaxing_title() {
        let mut capabilities = Capabilities {
            service: ServiceMetadata {
                title: "Local WCS".to_owned(),
                abstract_text: String::new(),
                keywords: Vec::new(),
                online_resource: "https://example.invalid/wcs".to_owned(),
                update_sequence: 1,
                provider: None,
            },
            coverages: Vec::new(),
            get_coverage: false,
        };
        assert!(capabilities.to_xml().is_ok());
        assert!(capabilities.to_xml_100().is_ok());
        capabilities.service.title.clear();
        assert!(capabilities.to_xml().is_err());
        assert!(capabilities.to_xml_100().is_err());
    }

    #[test]
    fn capabilities_reject_invalid_bounds_and_duplicates() {
        let service = ServiceMetadata {
            title: "WCS".to_owned(),
            abstract_text: "Coverage service".to_owned(),
            keywords: Vec::new(),
            online_resource: "https://example.invalid/wcs".to_owned(),
            update_sequence: 1,
            provider: None,
        };
        let coverage = CoverageSummary {
            identifier: "elevation".to_owned(),
            title: "Elevation".to_owned(),
            abstract_text: None,
            keywords: Vec::new(),
            crs_uri: "http://www.opengis.net/def/crs/EPSG/0/4326".to_owned(),
            lower: (2.0, 0.0),
            upper: (1.0, 1.0),
            wgs84_lower: None,
            wgs84_upper: None,
            width: 1,
            height: 1,
            bands: vec![range_field("value")],
        };
        assert!(
            Capabilities {
                service: service.clone(),
                coverages: vec![coverage],
                get_coverage: false,
            }
            .to_xml()
            .is_err()
        );
        let valid = CoverageSummary {
            identifier: "elevation".to_owned(),
            title: "Elevation".to_owned(),
            abstract_text: None,
            keywords: Vec::new(),
            crs_uri: "http://www.opengis.net/def/crs/EPSG/0/4326".to_owned(),
            lower: (0.0, 0.0),
            upper: (1.0, 1.0),
            wgs84_lower: None,
            wgs84_upper: None,
            width: 1,
            height: 1,
            bands: vec![range_field("value")],
        };
        let invalid_metadata = Capabilities {
            service: service.clone(),
            coverages: vec![CoverageSummary {
                bands: Vec::new(),
                ..valid.clone()
            }],
            get_coverage: false,
        };
        assert_eq!(
            invalid_metadata.describe_coverage(&["elevation"]),
            Err(DescribeCoverageError::InvalidMetadata)
        );
        assert!(
            Capabilities {
                service: service.clone(),
                coverages: vec![CoverageSummary {
                    wgs84_lower: Some((0.0, 0.0)),
                    ..valid.clone()
                }],
                get_coverage: false,
            }
            .to_xml()
            .is_err()
        );
        assert!(
            Capabilities {
                service: service.clone(),
                coverages: vec![CoverageSummary {
                    keywords: vec!["keyword".to_owned(); 65],
                    ..valid.clone()
                }],
                get_coverage: false,
            }
            .to_xml()
            .is_err()
        );
        assert!(
            Capabilities {
                service,
                coverages: vec![valid.clone(), valid],
                get_coverage: false,
            }
            .to_xml()
            .is_err()
        );
    }
}
