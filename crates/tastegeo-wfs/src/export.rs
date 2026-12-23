//! Download formats for WFS `GetFeature` that `GeoServer` offers beside GML, `GeoJSON` and CSV:
//! zipped shapefiles (`SHAPE-ZIP`), KML and `GeoPackage`.
//!
//! KML is written one placemark at a time so it streams like `GeoJSON`. Shapefiles and
//! `GeoPackage` need the whole result, so they take the bounded feature list `GetFeature` already
//! collected (`COUNT` / `maxFeatures` and the output byte limit still apply).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::Write as _;

use tastegeo_crs::CrsId;
use tastegeo_datastore_api::{DataType, Feature, FeatureType, Value};
use tastegeo_geometry::{Coordinate, Geometry};

use crate::{WfsError, csv_value, escape_xml};

// ── Coordinate reference systems ─────────────────────────────────────────────────────────────

macro_rules! wgs84 {
    () => {
        r#"GEOGCS["WGS 84",DATUM["WGS_1984",SPHEROID["WGS 84",6378137,298.257223563,AUTHORITY["EPSG","7030"]],AUTHORITY["EPSG","6326"]],PRIMEM["Greenwich",0,AUTHORITY["EPSG","8901"]],UNIT["degree",0.0174532925199433,AUTHORITY["EPSG","9122"]],AUTHORITY["EPSG","4326"]]"#
    };
}
macro_rules! korea2000 {
    () => {
        r#"GEOGCS["Korea 2000",DATUM["Geocentric_datum_of_Korea",SPHEROID["GRS 1980",6378137,298.257222101,AUTHORITY["EPSG","7019"]],TOWGS84[0,0,0,0,0,0,0],AUTHORITY["EPSG","6737"]],PRIMEM["Greenwich",0,AUTHORITY["EPSG","8901"]],UNIT["degree",0.0174532925199433,AUTHORITY["EPSG","9122"]],AUTHORITY["EPSG","4737"]]"#
    };
}

/// WKT 1 of the CRSs the built-in transform engine knows, for `.prj` files and `GeoPackage`.
pub(crate) fn crs_wkt(crs: CrsId) -> Option<&'static str> {
    Some(match crs {
        CrsId::Crs84 | CrsId::Epsg(4326) => wgs84!(),
        CrsId::Epsg(3857) => concat!(
            r#"PROJCS["WGS 84 / Pseudo-Mercator","#,
            wgs84!(),
            r#",PROJECTION["Mercator_1SP"],PARAMETER["central_meridian",0],PARAMETER["scale_factor",1],PARAMETER["false_easting",0],PARAMETER["false_northing",0],UNIT["metre",1,AUTHORITY["EPSG","9001"]],AXIS["Easting",EAST],AXIS["Northing",NORTH],AUTHORITY["EPSG","3857"]]"#
        ),
        CrsId::Epsg(4737) => korea2000!(),
        CrsId::Epsg(5179) => concat!(
            r#"PROJCS["Korea 2000 / Unified CS","#,
            korea2000!(),
            r#",PROJECTION["Transverse_Mercator"],PARAMETER["latitude_of_origin",38],PARAMETER["central_meridian",127.5],PARAMETER["scale_factor",0.9996],PARAMETER["false_easting",1000000],PARAMETER["false_northing",2000000],UNIT["metre",1,AUTHORITY["EPSG","9001"]],AUTHORITY["EPSG","5179"]]"#
        ),
        CrsId::Epsg(5186) => concat!(
            r#"PROJCS["Korea 2000 / Central Belt 2010","#,
            korea2000!(),
            r#",PROJECTION["Transverse_Mercator"],PARAMETER["latitude_of_origin",38],PARAMETER["central_meridian",127],PARAMETER["scale_factor",1],PARAMETER["false_easting",200000],PARAMETER["false_northing",600000],UNIT["metre",1,AUTHORITY["EPSG","9001"]],AUTHORITY["EPSG","5186"]]"#
        ),
        CrsId::Epsg(_) | CrsId::UserDefinedTm(_) => return None,
    })
}

/// A file or table name from a type name: the local part, with path and control characters
/// replaced so the name is safe inside an archive and as a quoted SQL identifier.
pub(crate) fn file_base(type_name: &str) -> String {
    let local = type_name.rsplit(':').next().unwrap_or(type_name);
    let name = local
        .chars()
        .map(|character| {
            if character.is_alphanumeric() || matches!(character, '_' | '-') {
                character
            } else {
                '_'
            }
        })
        .take(64)
        .collect::<String>();
    if name.is_empty() {
        "features".to_owned()
    } else {
        name
    }
}

/// The geometry a feature is drawn with: the schema's geometry attribute, else its first geometry.
pub(crate) fn feature_geometry<'a>(
    schema: &FeatureType,
    feature: &'a Feature,
) -> Option<&'a Geometry> {
    let named = schema
        .geometry_attribute
        .as_ref()
        .and_then(|name| feature.values.get(name));
    match named {
        Some(Value::Geometry(geometry)) => Some(geometry),
        Some(_) => None,
        None => feature.values.values().find_map(|value| match value {
            Value::Geometry(geometry) => Some(geometry),
            _ => None,
        }),
    }
}

/// Attributes written as plain columns (no geometry or binary).
pub(crate) fn plain_attributes(
    schema: &FeatureType,
) -> impl Iterator<Item = &tastegeo_datastore_api::AttributeDescriptor> {
    schema.attributes.iter().filter(|attribute| {
        !matches!(
            attribute.data_type,
            DataType::Geometry | DataType::Geography | DataType::Binary
        ) && schema.geometry_attribute.as_deref() != Some(attribute.name.as_str())
    })
}

// ── KML ──────────────────────────────────────────────────────────────────────────────────────

pub(crate) const KML_CONTENT_TYPE: &str = "application/vnd.google-earth.kml+xml";
pub(crate) const KML_SUFFIX: &str = "</Document></kml>";

pub(crate) fn kml_prefix(type_name: &str) -> String {
    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?><kml xmlns="http://www.opengis.net/kml/2.2"><Document><name>"#,
    );
    escape_xml(&mut xml, type_name);
    xml.push_str("</name>");
    xml
}

/// One `Placemark`: the feature id as its name, attributes as `ExtendedData`, coordinates in
/// longitude, latitude order (the caller reprojects to CRS:84).
pub(crate) fn kml_placemark(schema: &FeatureType, feature: &Feature) -> Result<String, WfsError> {
    let mut xml = String::from("<Placemark id=\"");
    escape_xml(&mut xml, &feature.id);
    xml.push_str("\"><name>");
    escape_xml(&mut xml, &feature.id);
    xml.push_str("</name><ExtendedData>");
    for attribute in plain_attributes(schema) {
        let value = feature.values.get(&attribute.name).unwrap_or(&Value::Null);
        xml.push_str("<Data name=\"");
        escape_xml(&mut xml, &attribute.name);
        xml.push_str("\"><value>");
        escape_xml(&mut xml, &csv_value(value)?);
        xml.push_str("</value></Data>");
    }
    xml.push_str("</ExtendedData>");
    if let Some(geometry) = feature_geometry(schema, feature) {
        kml_geometry(&mut xml, geometry);
    }
    xml.push_str("</Placemark>");
    Ok(xml)
}

fn kml_coordinates(xml: &mut String, coordinates: &[Coordinate]) {
    xml.push_str("<coordinates>");
    for (index, coordinate) in coordinates.iter().enumerate() {
        if index > 0 {
            xml.push(' ');
        }
        let _ = write!(xml, "{},{}", coordinate.x, coordinate.y);
        if let Some(z) = coordinate.z {
            let _ = write!(xml, ",{z}");
        }
    }
    xml.push_str("</coordinates>");
}

fn kml_polygon(xml: &mut String, rings: &[Vec<Coordinate>]) {
    xml.push_str("<Polygon>");
    for (index, ring) in rings.iter().enumerate() {
        let side = if index == 0 {
            "outerBoundaryIs"
        } else {
            "innerBoundaryIs"
        };
        let _ = write!(xml, "<{side}><LinearRing>");
        kml_coordinates(xml, ring);
        let _ = write!(xml, "</LinearRing></{side}>");
    }
    xml.push_str("</Polygon>");
}

fn kml_geometry(xml: &mut String, geometry: &Geometry) {
    match geometry {
        Geometry::Point(None) => {}
        Geometry::Point(Some(coordinate)) => {
            xml.push_str("<Point>");
            kml_coordinates(xml, std::slice::from_ref(coordinate));
            xml.push_str("</Point>");
        }
        Geometry::LineString(line) => {
            xml.push_str("<LineString>");
            kml_coordinates(xml, line);
            xml.push_str("</LineString>");
        }
        Geometry::Polygon(rings) => kml_polygon(xml, rings),
        Geometry::MultiPoint(points) => {
            xml.push_str("<MultiGeometry>");
            for point in points {
                kml_geometry(xml, &Geometry::Point(*point));
            }
            xml.push_str("</MultiGeometry>");
        }
        Geometry::MultiLineString(lines) => {
            xml.push_str("<MultiGeometry>");
            for line in lines {
                xml.push_str("<LineString>");
                kml_coordinates(xml, line);
                xml.push_str("</LineString>");
            }
            xml.push_str("</MultiGeometry>");
        }
        Geometry::MultiPolygon(polygons) => {
            xml.push_str("<MultiGeometry>");
            for polygon in polygons {
                kml_polygon(xml, polygon);
            }
            xml.push_str("</MultiGeometry>");
        }
        Geometry::GeometryCollection(members) => {
            xml.push_str("<MultiGeometry>");
            for member in members {
                kml_geometry(xml, member);
            }
            xml.push_str("</MultiGeometry>");
        }
    }
}

// ── Zip ──────────────────────────────────────────────────────────────────────────────────────

/// A zip archive of the named files.
///
/// # Errors
///
/// Returns an output-limit error when the archive needs more than plain zip can hold.
pub fn zip_files(files: &[(&str, &[u8])]) -> Result<Vec<u8>, WfsError> {
    let mut zip = ZipWriter::new();
    for (name, data) in files {
        zip.add(name, data)?;
    }
    zip.finish()
}

/// A small deflating zip writer (no zip64: every entry and the archive stay under 4 GiB).
pub(crate) struct ZipWriter {
    out: Vec<u8>,
    central: Vec<u8>,
    entries: u16,
    stamp: (u16, u16),
}

impl ZipWriter {
    pub(crate) fn new() -> Self {
        use chrono::{Datelike as _, Timelike as _};
        let now = chrono::Utc::now();
        let year = u16::try_from(now.year().clamp(1980, 2107) - 1980).unwrap_or(0);
        let date = (year << 9)
            | (u16::try_from(now.month()).unwrap_or(1) << 5)
            | u16::try_from(now.day()).unwrap_or(1);
        let time = (u16::try_from(now.hour()).unwrap_or(0) << 11)
            | (u16::try_from(now.minute()).unwrap_or(0) << 5)
            | u16::try_from(now.second() / 2).unwrap_or(0);
        Self {
            out: Vec::new(),
            central: Vec::new(),
            entries: 0,
            stamp: (time, date),
        }
    }

    pub(crate) fn add(&mut self, name: &str, data: &[u8]) -> Result<(), WfsError> {
        let mut encoder =
            flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(data).map_err(|_| WfsError::OutputLimit)?;
        let compressed = encoder.finish().map_err(|_| WfsError::OutputLimit)?;
        let size = |value: usize| u32::try_from(value).map_err(|_| WfsError::OutputLimit);
        let (crc, packed, plain) = (
            crc32fast::hash(data),
            size(compressed.len())?,
            size(data.len())?,
        );
        let offset = size(self.out.len())?;
        let name_length = u16::try_from(name.len()).map_err(|_| WfsError::OutputLimit)?;
        let (dos_time, dos_date) = self.stamp;
        // Flag 0x0800: the name is UTF-8. Method 8: deflate.
        let common = |out: &mut Vec<u8>| {
            out.extend_from_slice(&20_u16.to_le_bytes());
            out.extend_from_slice(&0x0800_u16.to_le_bytes());
            out.extend_from_slice(&8_u16.to_le_bytes());
            out.extend_from_slice(&dos_time.to_le_bytes());
            out.extend_from_slice(&dos_date.to_le_bytes());
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&packed.to_le_bytes());
            out.extend_from_slice(&plain.to_le_bytes());
            out.extend_from_slice(&name_length.to_le_bytes());
            out.extend_from_slice(&0_u16.to_le_bytes());
        };
        self.out.extend_from_slice(&0x0403_4b50_u32.to_le_bytes());
        common(&mut self.out);
        self.out.extend_from_slice(name.as_bytes());
        self.out.extend_from_slice(&compressed);

        self.central
            .extend_from_slice(&0x0201_4b50_u32.to_le_bytes());
        self.central.extend_from_slice(&20_u16.to_le_bytes());
        common(&mut self.central);
        // Comment length, disk, internal and external attributes, then the local header offset.
        self.central.extend_from_slice(&[0; 10]);
        self.central.extend_from_slice(&offset.to_le_bytes());
        self.central.extend_from_slice(name.as_bytes());
        self.entries = self.entries.checked_add(1).ok_or(WfsError::OutputLimit)?;
        Ok(())
    }

    pub(crate) fn finish(mut self) -> Result<Vec<u8>, WfsError> {
        let size = |value: usize| u32::try_from(value).map_err(|_| WfsError::OutputLimit);
        let (offset, length) = (size(self.out.len())?, size(self.central.len())?);
        self.out.append(&mut self.central);
        self.out.extend_from_slice(&0x0605_4b50_u32.to_le_bytes());
        self.out.extend_from_slice(&[0; 4]);
        self.out.extend_from_slice(&self.entries.to_le_bytes());
        self.out.extend_from_slice(&self.entries.to_le_bytes());
        self.out.extend_from_slice(&length.to_le_bytes());
        self.out.extend_from_slice(&offset.to_le_bytes());
        self.out.extend_from_slice(&0_u16.to_le_bytes());
        Ok(self.out)
    }
}

// ── Shapefile ────────────────────────────────────────────────────────────────────────────────

pub(crate) const SHAPE_ZIP_CONTENT_TYPE: &str = "application/zip";

/// Shapefile geometry families; a shapefile holds one, so mixed layers become one file per family.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Family {
    Point,
    MultiPoint,
    Line,
    Polygon,
}

impl Family {
    fn of(geometry: &Geometry) -> Option<Self> {
        match geometry {
            Geometry::Point(_) => Some(Self::Point),
            Geometry::MultiPoint(_) => Some(Self::MultiPoint),
            Geometry::LineString(_) | Geometry::MultiLineString(_) => Some(Self::Line),
            Geometry::Polygon(_) | Geometry::MultiPolygon(_) => Some(Self::Polygon),
            Geometry::GeometryCollection(_) => None,
        }
    }

    const fn shape_type(self) -> i32 {
        match self {
            Self::Point => 1,
            Self::Line => 3,
            Self::Polygon => 5,
            Self::MultiPoint => 8,
        }
    }

    const fn suffix(self) -> &'static str {
        match self {
            Self::Point => "Point",
            Self::MultiPoint => "MultiPoint",
            Self::Line => "Line",
            Self::Polygon => "Polygon",
        }
    }
}

#[derive(Clone, Copy)]
struct Bounds {
    min_x: f64,
    min_y: f64,
    max_x: f64,
    max_y: f64,
}

impl Bounds {
    fn of<'a>(points: impl IntoIterator<Item = &'a Coordinate>) -> Option<Self> {
        points.into_iter().fold(None, |bounds, point| {
            Some(bounds.map_or(
                Self {
                    min_x: point.x,
                    min_y: point.y,
                    max_x: point.x,
                    max_y: point.y,
                },
                |bounds: Self| Self {
                    min_x: bounds.min_x.min(point.x),
                    min_y: bounds.min_y.min(point.y),
                    max_x: bounds.max_x.max(point.x),
                    max_y: bounds.max_y.max(point.y),
                },
            ))
        })
    }

    fn union(self, other: Self) -> Self {
        Self {
            min_x: self.min_x.min(other.min_x),
            min_y: self.min_y.min(other.min_y),
            max_x: self.max_x.max(other.max_x),
            max_y: self.max_y.max(other.max_y),
        }
    }

    fn write(self, out: &mut Vec<u8>) {
        for value in [self.min_x, self.min_y, self.max_x, self.max_y] {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
}

/// Twice the signed area of a ring; positive when counter-clockwise.
fn ring_area(ring: &[Coordinate]) -> f64 {
    ring.windows(2)
        .map(|pair| pair[0].x * pair[1].y - pair[1].x * pair[0].y)
        .sum()
}

/// One shape record's content, and its bounds. A geometry of another family is a null shape.
fn shape_content(
    geometry: Option<&Geometry>,
    family: Option<Family>,
) -> Result<(Vec<u8>, Option<Bounds>), WfsError> {
    let count = |value: usize| i32::try_from(value).map_err(|_| WfsError::OutputLimit);
    let null = || (0_i32.to_le_bytes().to_vec(), None);
    let Some((geometry, family)) = geometry
        .zip(family)
        .filter(|(geometry, family)| Family::of(geometry) == Some(*family))
    else {
        return Ok(null());
    };
    let mut out = family.shape_type().to_le_bytes().to_vec();
    let parts: Vec<Vec<Coordinate>> = match geometry {
        Geometry::Point(None) | Geometry::GeometryCollection(_) => return Ok(null()),
        Geometry::Point(Some(point)) => {
            out.extend_from_slice(&point.x.to_le_bytes());
            out.extend_from_slice(&point.y.to_le_bytes());
            return Ok((out, Bounds::of([point])));
        }
        Geometry::MultiPoint(points) => {
            let points = points.iter().flatten().copied().collect::<Vec<_>>();
            let Some(bounds) = Bounds::of(&points) else {
                return Ok(null());
            };
            bounds.write(&mut out);
            out.extend_from_slice(&count(points.len())?.to_le_bytes());
            for point in &points {
                out.extend_from_slice(&point.x.to_le_bytes());
                out.extend_from_slice(&point.y.to_le_bytes());
            }
            return Ok((out, Some(bounds)));
        }
        Geometry::LineString(line) => vec![line.clone()],
        Geometry::MultiLineString(lines) => lines.clone(),
        // Outer rings clockwise, holes counter-clockwise, as the shapefile specification asks.
        Geometry::Polygon(rings) => oriented(std::slice::from_ref(rings)),
        Geometry::MultiPolygon(polygons) => oriented(polygons),
    };
    let parts = parts
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>();
    let Some(bounds) = Bounds::of(parts.iter().flatten()) else {
        return Ok(null());
    };
    bounds.write(&mut out);
    out.extend_from_slice(&count(parts.len())?.to_le_bytes());
    out.extend_from_slice(&count(parts.iter().map(Vec::len).sum())?.to_le_bytes());
    let mut start = 0;
    for part in &parts {
        out.extend_from_slice(&count(start)?.to_le_bytes());
        start += part.len();
    }
    for point in parts.iter().flatten() {
        out.extend_from_slice(&point.x.to_le_bytes());
        out.extend_from_slice(&point.y.to_le_bytes());
    }
    Ok((out, Some(bounds)))
}

fn oriented(polygons: &[Vec<Vec<Coordinate>>]) -> Vec<Vec<Coordinate>> {
    polygons
        .iter()
        .flat_map(|rings| {
            rings.iter().enumerate().map(|(index, ring)| {
                let clockwise = ring_area(ring) < 0.0;
                let mut ring = ring.clone();
                if clockwise != (index == 0) {
                    ring.reverse();
                }
                ring
            })
        })
        .collect()
}

/// A dBASE III column: its name (≤ 10 bytes), type and width.
struct DbfField<'a> {
    attribute: &'a str,
    name: Vec<u8>,
    kind: u8,
    length: u8,
    decimals: u8,
}

fn dbf_text(value: &Value, kind: u8, decimals: u8) -> Result<String, WfsError> {
    Ok(match (value, kind) {
        (Value::Null, _) => String::new(),
        (Value::Boolean(value), _) => if *value { "T" } else { "F" }.to_owned(),
        (Value::Float64(value), b'N') => {
            let fixed = format!("{value:.decimals$}", decimals = usize::from(decimals));
            if fixed.len() <= 33 {
                fixed
            } else {
                format!("{value:e}")
            }
        }
        (Value::Date(value) | Value::DateTime(value), b'D') => {
            value.chars().filter(char::is_ascii_digit).take(8).collect()
        }
        (value, _) => csv_value(value)?,
    })
}

/// The text cut to `limit` bytes on a character boundary.
fn cut(text: &str, limit: usize) -> &str {
    let mut end = text.len().min(limit);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

fn dbf_fields<'a>(
    schema: &'a FeatureType,
    features: &[&Feature],
) -> Result<Vec<DbfField<'a>>, WfsError> {
    let mut taken = BTreeSet::new();
    let mut fields = Vec::new();
    for attribute in plain_attributes(schema) {
        let (kind, length, decimals) = match attribute.data_type {
            DataType::Boolean => (b'L', 1, 0),
            DataType::Int32 => (b'N', 11, 0),
            DataType::Int64 => (b'N', 20, 0),
            DataType::Float64 => (b'N', 33, 15),
            DataType::Date => (b'D', 8, 0),
            _ => {
                let widest = features
                    .iter()
                    .map(|feature| {
                        feature
                            .values
                            .get(&attribute.name)
                            .map_or(Ok(0), |value| csv_value(value).map(|text| text.len()))
                    })
                    .try_fold(1, |widest, length| length.map(|length| widest.max(length)))?;
                (b'C', u8::try_from(widest.min(254)).unwrap_or(254), 0)
            }
        };
        // Names are cut to ten bytes; a clash keeps the first and numbers the rest.
        let mut name = cut(&attribute.name, 10).to_owned();
        let mut number = 1;
        while !taken.insert(name.clone()) {
            let suffix = number.to_string();
            name = format!("{}{suffix}", cut(&attribute.name, 10 - suffix.len()));
            number += 1;
        }
        fields.push(DbfField {
            attribute: &attribute.name,
            name: name.into_bytes(),
            kind,
            length,
            decimals,
        });
    }
    Ok(fields)
}

fn dbf(schema: &FeatureType, features: &[&Feature]) -> Result<Vec<u8>, WfsError> {
    use chrono::Datelike as _;
    let fields = dbf_fields(schema, features)?;
    let header_length =
        u16::try_from(32 + 32 * fields.len() + 1).map_err(|_| WfsError::OutputLimit)?;
    let record_length = u16::try_from(
        1 + fields
            .iter()
            .map(|field| usize::from(field.length))
            .sum::<usize>(),
    )
    .map_err(|_| WfsError::OutputLimit)?;
    let records = u32::try_from(features.len()).map_err(|_| WfsError::OutputLimit)?;
    let today = chrono::Utc::now();
    let mut out = vec![
        0x03,
        u8::try_from(today.year() - 1900).unwrap_or(0),
        u8::try_from(today.month()).unwrap_or(1),
        u8::try_from(today.day()).unwrap_or(1),
    ];
    out.extend_from_slice(&records.to_le_bytes());
    out.extend_from_slice(&header_length.to_le_bytes());
    out.extend_from_slice(&record_length.to_le_bytes());
    out.extend_from_slice(&[0; 20]);
    for field in &fields {
        let mut name = field.name.clone();
        name.resize(11, 0);
        out.extend_from_slice(&name);
        out.push(field.kind);
        out.extend_from_slice(&[0; 4]);
        out.push(field.length);
        out.push(field.decimals);
        out.extend_from_slice(&[0; 14]);
    }
    out.push(0x0d);
    for feature in features {
        out.push(b' ');
        for field in &fields {
            let value = feature.values.get(field.attribute).unwrap_or(&Value::Null);
            let text = dbf_text(value, field.kind, field.decimals)?;
            let width = usize::from(field.length);
            let text = cut(&text, width);
            // Numbers are right-aligned, everything else left-aligned, both padded with spaces.
            if field.kind == b'N' {
                out.resize(out.len() + width - text.len(), b' ');
                out.extend_from_slice(text.as_bytes());
            } else {
                out.extend_from_slice(text.as_bytes());
                out.resize(out.len() + width - text.len(), b' ');
            }
        }
    }
    out.push(0x1a);
    Ok(out)
}

fn shp_header(shape_type: i32, length_words: i32, bounds: Option<Bounds>) -> Vec<u8> {
    let mut out = Vec::with_capacity(100);
    out.extend_from_slice(&9994_i32.to_be_bytes());
    out.extend_from_slice(&[0; 20]);
    out.extend_from_slice(&length_words.to_be_bytes());
    out.extend_from_slice(&1000_i32.to_le_bytes());
    out.extend_from_slice(&shape_type.to_le_bytes());
    bounds
        .unwrap_or(Bounds {
            min_x: 0.0,
            min_y: 0.0,
            max_x: 0.0,
            max_y: 0.0,
        })
        .write(&mut out);
    out.extend_from_slice(&[0; 32]);
    out
}

/// `.shp` and `.shx` for one family's features.
fn shp(
    schema: &FeatureType,
    features: &[&Feature],
    family: Option<Family>,
) -> Result<(Vec<u8>, Vec<u8>), WfsError> {
    let words = |bytes: usize| i32::try_from(bytes / 2).map_err(|_| WfsError::OutputLimit);
    let mut records = Vec::new();
    let mut index = Vec::new();
    let mut bounds: Option<Bounds> = None;
    for (number, feature) in features.iter().enumerate() {
        let (content, shape_bounds) = shape_content(feature_geometry(schema, feature), family)?;
        if let Some(shape_bounds) = shape_bounds {
            bounds = Some(bounds.map_or(shape_bounds, |bounds| bounds.union(shape_bounds)));
        }
        index.extend_from_slice(&words(100 + records.len())?.to_be_bytes());
        index.extend_from_slice(&words(content.len())?.to_be_bytes());
        records.extend_from_slice(
            &i32::try_from(number + 1)
                .map_err(|_| WfsError::OutputLimit)?
                .to_be_bytes(),
        );
        records.extend_from_slice(&words(content.len())?.to_be_bytes());
        records.extend_from_slice(&content);
    }
    let shape_type = family.map_or(0, Family::shape_type);
    let mut shp = shp_header(shape_type, words(100 + records.len())?, bounds);
    shp.append(&mut records);
    let mut shx = shp_header(shape_type, words(100 + index.len())?, bounds);
    shx.append(&mut index);
    Ok((shp, shx))
}

/// `SHAPE-ZIP`: a zip of `.shp` / `.shx` / `.dbf` / `.prj` / `.cpg` per geometry family (one set
/// named after the layer, or `<layer>_Point`, `<layer>_Line` … when the layer mixes families).
pub(crate) fn shape_zip(
    type_name: &str,
    schema: &FeatureType,
    features: &[Feature],
    crs: Option<CrsId>,
    limit: usize,
) -> Result<Vec<u8>, WfsError> {
    let mut groups: BTreeMap<Option<Family>, Vec<&Feature>> = BTreeMap::new();
    let mut unplaced = Vec::new();
    for feature in features {
        match feature_geometry(schema, feature).and_then(Family::of) {
            Some(family) => groups.entry(Some(family)).or_default().push(feature),
            None => unplaced.push(feature),
        }
    }
    // Features without a drawable geometry go with the first family as null shapes.
    if let Some((_, first)) = groups.iter_mut().next() {
        first.extend(unplaced);
    } else {
        groups.insert(None, unplaced);
    }
    let base = file_base(type_name);
    let several = groups.len() > 1;
    let mut zip = ZipWriter::new();
    let mut written = 0_usize;
    for (family, members) in &groups {
        let name = match family {
            Some(family) if several => format!("{base}_{}", family.suffix()),
            _ => base.clone(),
        };
        let (shp, shx) = shp(schema, members, *family)?;
        let dbf = dbf(schema, members)?;
        // The archive is bounded by the output limit; its uncompressed parts by eight times that.
        written = written.saturating_add(shp.len() + shx.len() + dbf.len());
        if written > limit.saturating_mul(8) {
            return Err(WfsError::OutputLimit);
        }
        zip.add(&format!("{name}.shp"), &shp)?;
        zip.add(&format!("{name}.shx"), &shx)?;
        zip.add(&format!("{name}.dbf"), &dbf)?;
        if let Some(wkt) = crs.and_then(crs_wkt) {
            zip.add(&format!("{name}.prj"), wkt.as_bytes())?;
        }
        zip.add(&format!("{name}.cpg"), b"UTF-8")?;
    }
    let bytes = zip.finish()?;
    (bytes.len() <= limit)
        .then_some(bytes)
        .ok_or(WfsError::OutputLimit)
}

// ── GeoPackage ───────────────────────────────────────────────────────────────────────────────

pub(crate) const GEOPACKAGE_CONTENT_TYPE: &str = "application/geopackage+sqlite3";

fn quote(identifier: &str) -> String {
    format!("\"{}\"", identifier.replace('"', "\"\""))
}

/// A `GeoPackageBinary` geometry: the `GP` header with the SRS id and an XY envelope, then WKB.
/// Says whether the coordinates have Z.
fn geopackage_geometry(geometry: &Geometry, srs_id: i32) -> Result<(Vec<u8>, bool), WfsError> {
    let (wkb, three) = crate::geoparquet::wkb(geometry)?;
    let envelope = geometry.envelope();
    // Flags: little-endian, envelope 1 (XY) — or no envelope and the empty bit for an empty one.
    let mut out = vec![
        b'G',
        b'P',
        0,
        if envelope.is_some() {
            0b0000_0011
        } else {
            0b0001_0001
        },
    ];
    out.extend_from_slice(&srs_id.to_le_bytes());
    if let Some(envelope) = envelope {
        for value in [
            envelope.min_x,
            envelope.max_x,
            envelope.min_y,
            envelope.max_y,
        ] {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
    out.extend_from_slice(&wkb);
    Ok((out, three))
}

fn geometry_type_name(features: &[Feature], schema: &FeatureType) -> &'static str {
    let mut names = features
        .iter()
        .filter_map(|feature| feature_geometry(schema, feature))
        .map(|geometry| match geometry {
            Geometry::Point(_) => "POINT",
            Geometry::LineString(_) => "LINESTRING",
            Geometry::Polygon(_) => "POLYGON",
            Geometry::MultiPoint(_) => "MULTIPOINT",
            Geometry::MultiLineString(_) => "MULTILINESTRING",
            Geometry::MultiPolygon(_) => "MULTIPOLYGON",
            Geometry::GeometryCollection(_) => "GEOMETRYCOLLECTION",
        });
    let first = names.next().unwrap_or("GEOMETRY");
    if names.all(|name| name == first) {
        first
    } else {
        "GEOMETRY"
    }
}

fn sql_value(value: &Value) -> Result<Option<rusqlite::types::Value>, WfsError> {
    use rusqlite::types::Value as Sql;
    Ok(Some(match value {
        Value::Null => Sql::Null,
        Value::Boolean(value) => Sql::Integer(i64::from(*value)),
        Value::Int32(value) => Sql::Integer(i64::from(*value)),
        Value::Int64(value) => Sql::Integer(*value),
        Value::Float64(value) => Sql::Real(*value),
        Value::Decimal(value) => Sql::Text(value.to_string()),
        // A GeoPackage writes instants with three digits of a second.
        Value::DateTime(value) => {
            Sql::Text(chrono::DateTime::parse_from_rfc3339(value).map_or_else(
                |_| value.clone(),
                |time| {
                    time.to_utc()
                        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
                },
            ))
        }
        Value::String(value) | Value::Date(value) => Sql::Text(value.clone()),
        Value::Binary(value) => Sql::Blob(value.clone()),
        Value::Geometry(_) => return Ok(None),
    }))
}

/// `GeoPackage` 1.3: one feature table (or attribute table without a geometry) with its contents,
/// geometry column and spatial reference rows. Written to a temporary file that is removed after.
#[allow(
    clippy::too_many_lines,
    reason = "one SQLite session writes the GeoPackage tables in their required order"
)]
pub(crate) fn geopackage(
    type_name: &str,
    schema: &FeatureType,
    features: &[Feature],
    crs: Option<CrsId>,
    limit: usize,
) -> Result<Vec<u8>, WfsError> {
    let failed = |_| WfsError::InvalidQuery;
    let file = tempfile::Builder::new()
        .prefix("tastegeo-wfs-")
        .suffix(".gpkg")
        .tempfile()
        .map_err(|_| WfsError::OutputLimit)?;
    let table = file_base(type_name);
    let srs_id = match crs {
        Some(CrsId::Crs84) => 4326,
        Some(CrsId::Epsg(code)) => i32::try_from(code).unwrap_or(-1),
        Some(CrsId::UserDefinedTm(_)) => return Err(WfsError::InvalidParameter("SRSNAME")),
        None => -1,
    };
    {
        let connection = rusqlite::Connection::open(file.path()).map_err(failed)?;
        connection
            .execute_batch(
                "PRAGMA application_id = 1196444487; PRAGMA user_version = 10301;
                 CREATE TABLE gpkg_spatial_ref_sys (srs_name TEXT NOT NULL, srs_id INTEGER NOT NULL PRIMARY KEY, organization TEXT NOT NULL, organization_coordsys_id INTEGER NOT NULL, definition TEXT NOT NULL, description TEXT);
                 CREATE TABLE gpkg_contents (table_name TEXT NOT NULL PRIMARY KEY, data_type TEXT NOT NULL, identifier TEXT UNIQUE, description TEXT DEFAULT '', last_change DATETIME NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')), min_x DOUBLE, min_y DOUBLE, max_x DOUBLE, max_y DOUBLE, srs_id INTEGER, CONSTRAINT fk_gc_r_srs_id FOREIGN KEY (srs_id) REFERENCES gpkg_spatial_ref_sys(srs_id));
                 CREATE TABLE gpkg_geometry_columns (table_name TEXT NOT NULL, column_name TEXT NOT NULL, geometry_type_name TEXT NOT NULL, srs_id INTEGER NOT NULL, z TINYINT NOT NULL, m TINYINT NOT NULL, CONSTRAINT pk_geom_cols PRIMARY KEY (table_name, column_name), CONSTRAINT uk_gc_table_name UNIQUE (table_name), CONSTRAINT fk_gc_tn FOREIGN KEY (table_name) REFERENCES gpkg_contents(table_name), CONSTRAINT fk_gc_srs FOREIGN KEY (srs_id) REFERENCES gpkg_spatial_ref_sys (srs_id));
                 INSERT INTO gpkg_spatial_ref_sys VALUES ('Undefined cartesian SRS', -1, 'NONE', -1, 'undefined', 'undefined cartesian coordinate reference system');
                 INSERT INTO gpkg_spatial_ref_sys VALUES ('Undefined geographic SRS', 0, 'NONE', 0, 'undefined', 'undefined geographic coordinate reference system');",
            )
            .map_err(failed)?;
        connection
            .execute(
                "INSERT INTO gpkg_spatial_ref_sys VALUES ('WGS 84 geodetic', 4326, 'EPSG', 4326, ?1, 'longitude/latitude coordinates in decimal degrees on the WGS 84 spheroid')",
                [wgs84!()],
            )
            .map_err(failed)?;
        if srs_id > 0 && srs_id != 4326 {
            let definition = crs.and_then(crs_wkt).unwrap_or("undefined");
            connection
                .execute(
                    "INSERT INTO gpkg_spatial_ref_sys VALUES (?1, ?2, 'EPSG', ?2, ?3, NULL)",
                    rusqlite::params![format!("EPSG:{srs_id}"), srs_id, definition],
                )
                .map_err(failed)?;
        }
        let geometry_column = schema
            .geometry_attribute
            .clone()
            .unwrap_or_else(|| "geom".to_owned());
        let attributes = plain_attributes(schema)
            .filter(|attribute| !attribute.name.eq_ignore_ascii_case("fid"))
            .collect::<Vec<_>>();
        let has_geometry = schema.geometry_attribute.is_some();
        let mut columns = vec!["fid INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL".to_owned()];
        if has_geometry {
            columns.push(format!(
                "{} {}",
                quote(&geometry_column),
                geometry_type_name(features, schema)
            ));
        }
        for attribute in &attributes {
            let kind = match attribute.data_type {
                DataType::Boolean => "BOOLEAN",
                DataType::Int32 => "MEDIUMINT",
                DataType::Int64 => "INTEGER",
                DataType::Float64 => "DOUBLE",
                DataType::Date => "DATE",
                DataType::DateTime => "DATETIME",
                _ => "TEXT",
            };
            columns.push(format!("{} {kind}", quote(&attribute.name)));
        }
        connection
            .execute_batch(&format!(
                "CREATE TABLE {} ({});",
                quote(&table),
                columns.join(", ")
            ))
            .map_err(failed)?;
        let mut bounds: Option<tastegeo_geometry::Envelope> = None;
        let mut heights = false;
        let transaction = connection.unchecked_transaction().map_err(failed)?;
        {
            let names = has_geometry
                .then(|| quote(&geometry_column))
                .into_iter()
                .chain(attributes.iter().map(|attribute| quote(&attribute.name)))
                .collect::<Vec<_>>();
            let marks = (1..=names.len())
                .map(|index| format!("?{index}"))
                .collect::<Vec<_>>();
            let mut insert = transaction
                .prepare(&format!(
                    "INSERT INTO {} ({}) VALUES ({})",
                    quote(&table),
                    names.join(", "),
                    marks.join(", ")
                ))
                .map_err(failed)?;
            let mut written = 0_usize;
            for feature in features {
                let mut row = Vec::with_capacity(names.len());
                if has_geometry {
                    row.push(match feature_geometry(schema, feature) {
                        Some(geometry) => {
                            if let Some(envelope) = geometry.envelope() {
                                bounds = Some(bounds.map_or(envelope, |bounds| {
                                    bounds
                                        .expand(envelope.min_x, envelope.min_y)
                                        .expand(envelope.max_x, envelope.max_y)
                                }));
                            }
                            let (blob, three) = geopackage_geometry(geometry, srs_id)?;
                            heights |= three;
                            written = written.saturating_add(blob.len());
                            rusqlite::types::Value::Blob(blob)
                        }
                        None => rusqlite::types::Value::Null,
                    });
                }
                for attribute in &attributes {
                    row.push(
                        sql_value(feature.values.get(&attribute.name).unwrap_or(&Value::Null))?
                            .unwrap_or(rusqlite::types::Value::Null),
                    );
                }
                if written > limit {
                    return Err(WfsError::OutputLimit);
                }
                insert
                    .execute(rusqlite::params_from_iter(row))
                    .map_err(failed)?;
            }
        }
        let (data_type, bounds) = if has_geometry {
            ("features", bounds)
        } else {
            ("attributes", None)
        };
        transaction
            .execute(
                "INSERT INTO gpkg_contents (table_name, data_type, identifier, description, min_x, min_y, max_x, max_y, srs_id) VALUES (?1, ?2, ?1, ?3, ?4, ?5, ?6, ?7, ?8)",
                rusqlite::params![
                    table,
                    data_type,
                    type_name,
                    bounds.map(|bounds| bounds.min_x),
                    bounds.map(|bounds| bounds.min_y),
                    bounds.map(|bounds| bounds.max_x),
                    bounds.map(|bounds| bounds.max_y),
                    has_geometry.then_some(srs_id),
                ],
            )
            .map_err(failed)?;
        if has_geometry {
            transaction
                .execute(
                    "INSERT INTO gpkg_geometry_columns VALUES (?1, ?2, ?3, ?4, ?5, 0)",
                    rusqlite::params![
                        table,
                        geometry_column,
                        geometry_type_name(features, schema),
                        srs_id,
                        // 2: Z is optional.
                        if heights { 2 } else { 0 }
                    ],
                )
                .map_err(failed)?;
        }
        transaction.commit().map_err(failed)?;
        connection.close().map_err(|_| WfsError::InvalidQuery)?;
    }
    let bytes = std::fs::read(file.path()).map_err(|_| WfsError::OutputLimit)?;
    (bytes.len() <= limit)
        .then_some(bytes)
        .ok_or(WfsError::OutputLimit)
}
