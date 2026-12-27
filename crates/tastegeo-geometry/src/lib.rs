#![doc = "Geometry value types, envelopes, precision policies, and serialization boundaries."]
#![forbid(unsafe_code)]

use geo::Validation;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use thiserror::Error;

mod wkb;
pub use wkb::{
    DecodedWkb, OutputDimension, WkbByteOrder, WkbOptions, from_wkb, from_wkb_structural, to_wkb,
    to_wkb_structural,
};
mod wkt;
pub use wkt::{DecodedWkt, WktOptions, from_wkt, from_wkt_structure, to_wkt};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Coordinate {
    pub x: f64,
    pub y: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub z: Option<f64>,
}

impl Coordinate {
    #[must_use]
    pub const fn xy(x: f64, y: f64) -> Self {
        Self { x, y, z: None }
    }
}

pub type LineString = Vec<Coordinate>;
pub type Polygon = Vec<LineString>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Geometry {
    Point(Option<Coordinate>),
    LineString(LineString),
    Polygon(Polygon),
    MultiPoint(Vec<Option<Coordinate>>),
    MultiLineString(Vec<LineString>),
    MultiPolygon(Vec<Polygon>),
    GeometryCollection(Vec<Self>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GeometryLimits {
    pub max_input_bytes: usize,
    pub max_coordinates: usize,
    pub max_collection_depth: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PrecisionModel {
    Floating,
    Fixed { scale: f64 },
}

impl Default for GeometryLimits {
    fn default() -> Self {
        Self {
            // One stored multipolygon of a national map can hold 4 million vertices.
            max_input_bytes: 128 * 1024 * 1024,
            max_coordinates: 5_000_000,
            max_collection_depth: 32,
        }
    }
}

impl Geometry {
    /// Validates bounded finite coordinate structure without asserting OGC topology validity.
    ///
    /// # Errors
    ///
    /// Returns the first structural, dimension, depth, coordinate-count, or finite-value error.
    pub fn validate_structure(&self, limits: GeometryLimits) -> Result<(), GeometryError> {
        let mut count = 0;
        validate_geometry(self, limits, 0, &mut count)
    }

    /// Validates finite coordinates, structural invariants, depth, and coordinate count.
    ///
    /// # Errors
    ///
    /// Returns the first geometry validation error.
    pub fn validate(&self, limits: GeometryLimits) -> Result<(), GeometryError> {
        self.validate_structure(limits)?;
        if to_geo_geometry(self).is_valid() {
            Ok(())
        } else {
            Err(GeometryError::InvalidTopology)
        }
    }

    /// Computes the XY envelope, or `None` for an empty geometry.
    #[must_use]
    pub fn envelope(&self) -> Option<Envelope> {
        let mut envelope: Option<Envelope> = None;
        visit_coordinates(self, &mut |coordinate| {
            envelope = Some(match envelope {
                None => Envelope::new(coordinate.x, coordinate.y, coordinate.x, coordinate.y),
                Some(current) => current.expand(coordinate.x, coordinate.y),
            });
        });
        envelope
    }

    #[must_use]
    pub fn coordinate_count(&self) -> usize {
        let mut count = 0;
        visit_coordinates(self, &mut |_| count += 1);
        count
    }

    /// Returns a geometry normalized to the configured XY/Z precision grid.
    ///
    /// # Errors
    ///
    /// Returns an invalid-precision error for a non-positive/non-finite scale, or a structural
    /// geometry error if normalization invalidates the geometry.
    pub fn with_precision(
        &self,
        precision: PrecisionModel,
        limits: GeometryLimits,
    ) -> Result<Self, GeometryError> {
        let scale = match precision {
            PrecisionModel::Floating => return Ok(self.clone()),
            PrecisionModel::Fixed { scale } if scale.is_finite() && scale > 0.0 => scale,
            PrecisionModel::Fixed { .. } => return Err(GeometryError::InvalidPrecision),
        };
        let mut output = self.clone();
        visit_coordinates_mut(&mut output, &mut |coordinate| {
            coordinate.x = round_grid(coordinate.x, scale);
            coordinate.y = round_grid(coordinate.y, scale);
            coordinate.z = coordinate.z.map(|value| round_grid(value, scale));
        });
        output.validate(limits)?;
        Ok(output)
    }
}

fn round_grid(value: f64, scale: f64) -> f64 {
    let value = (value * scale).round() / scale;
    if value == 0.0 { 0.0 } else { value }
}

/// The geometry as a `geo` geometry, for the `geo` algorithms (WPS processes).
#[must_use]
pub fn to_geo(value: &Geometry) -> geo::Geometry<f64> {
    to_geo_geometry(value)
}

/// The part of `value` inside `area` (polygons), or `None` when nothing is left. The result is XY.
#[must_use]
pub fn clip(value: &Geometry, area: &geo::MultiPolygon<f64>) -> Option<Geometry> {
    fn cut(value: geo::Geometry<f64>, area: &geo::MultiPolygon<f64>) -> geo::Geometry<f64> {
        use geo::{BooleanOps, Intersects};
        match value {
            geo::Geometry::Point(point) => geo::MultiPoint::new(
                area.intersects(&point)
                    .then_some(point)
                    .into_iter()
                    .collect(),
            )
            .into(),
            geo::Geometry::MultiPoint(mut points) => {
                points.0.retain(|point| area.intersects(point));
                points.into()
            }
            geo::Geometry::LineString(line) => area
                .clip(&geo::MultiLineString::new(vec![line]), false)
                .into(),
            geo::Geometry::MultiLineString(lines) => area.clip(&lines, false).into(),
            geo::Geometry::Polygon(polygon) => area.intersection(&polygon).into(),
            geo::Geometry::MultiPolygon(polygons) => area.intersection(&polygons).into(),
            geo::Geometry::GeometryCollection(parts) => geo::Geometry::GeometryCollection(
                parts.into_iter().map(|part| cut(part, area)).collect(),
            ),
            other => other,
        }
    }
    let kept = from_geo(&cut(to_geo_geometry(value), area));
    kept.envelope()?;
    // A single part keeps its simple type: a point stays a point.
    Some(match (value, kept) {
        (Geometry::Point(_), Geometry::MultiPoint(points)) => {
            Geometry::Point(points.first().copied()?)
        }
        (Geometry::LineString(_), Geometry::MultiLineString(mut lines)) if lines.len() == 1 => {
            Geometry::LineString(lines.remove(0))
        }
        (Geometry::Polygon(_), Geometry::MultiPolygon(mut polygons)) if polygons.len() == 1 => {
            Geometry::Polygon(polygons.remove(0))
        }
        (_, kept) => kept,
    })
}

/// A `geo` geometry back as a TASTEGEO geometry (rectangles and triangles become polygons).
#[must_use]
pub fn from_geo(value: &geo::Geometry<f64>) -> Geometry {
    fn coords(line: &geo::LineString<f64>) -> LineString {
        line.0
            .iter()
            .map(|coord| Coordinate::xy(coord.x, coord.y))
            .collect()
    }
    fn polygon(value: &geo::Polygon<f64>) -> Polygon {
        if value.exterior().0.is_empty() {
            return Vec::new();
        }
        std::iter::once(coords(value.exterior()))
            .chain(value.interiors().iter().map(coords))
            .collect()
    }
    match value {
        geo::Geometry::Point(point) => Geometry::Point(Some(Coordinate::xy(point.x(), point.y()))),
        geo::Geometry::Line(line) => Geometry::LineString(vec![
            Coordinate::xy(line.start.x, line.start.y),
            Coordinate::xy(line.end.x, line.end.y),
        ]),
        geo::Geometry::LineString(line) => Geometry::LineString(coords(line)),
        geo::Geometry::Polygon(value) => Geometry::Polygon(polygon(value)),
        geo::Geometry::MultiPoint(points) => Geometry::MultiPoint(
            points
                .iter()
                .map(|point| Some(Coordinate::xy(point.x(), point.y())))
                .collect(),
        ),
        geo::Geometry::MultiLineString(lines) => {
            Geometry::MultiLineString(lines.iter().map(coords).collect())
        }
        geo::Geometry::MultiPolygon(polygons) => {
            Geometry::MultiPolygon(polygons.iter().map(polygon).collect())
        }
        geo::Geometry::GeometryCollection(items) => {
            Geometry::GeometryCollection(items.iter().map(from_geo).collect())
        }
        geo::Geometry::Rect(rect) => Geometry::Polygon(polygon(&rect.to_polygon())),
        geo::Geometry::Triangle(triangle) => Geometry::Polygon(polygon(&triangle.to_polygon())),
    }
}

fn to_geo_geometry(value: &Geometry) -> geo::Geometry<f64> {
    match value {
        Geometry::Point(Some(value)) => geo::Point::new(value.x, value.y).into(),
        Geometry::Point(None) => {
            geo::Geometry::GeometryCollection(geo::GeometryCollection::empty())
        }
        Geometry::LineString(value) => geo::LineString::new(to_geo_coords(value)).into(),
        Geometry::Polygon(value) => to_geo_polygon(value).into(),
        Geometry::MultiPoint(value) => geo::MultiPoint::new(
            value
                .iter()
                .flatten()
                .map(|value| geo::Point::new(value.x, value.y))
                .collect(),
        )
        .into(),
        Geometry::MultiLineString(value) => geo::MultiLineString::new(
            value
                .iter()
                .map(|line| geo::LineString::new(to_geo_coords(line)))
                .collect(),
        )
        .into(),
        Geometry::MultiPolygon(value) => {
            geo::MultiPolygon::new(value.iter().map(to_geo_polygon).collect()).into()
        }
        Geometry::GeometryCollection(value) => geo::Geometry::GeometryCollection(
            geo::GeometryCollection::new_from(value.iter().map(to_geo_geometry).collect()),
        ),
    }
}

fn to_geo_coords(value: &[Coordinate]) -> Vec<geo::Coord<f64>> {
    value
        .iter()
        .map(|value| geo::Coord {
            x: value.x,
            y: value.y,
        })
        .collect()
}

fn to_geo_polygon(value: &Polygon) -> geo::Polygon<f64> {
    let mut rings = value.iter();
    let exterior = rings.next().map_or_else(geo::LineString::empty, |ring| {
        geo::LineString::new(to_geo_coords(ring))
    });
    geo::Polygon::new(
        exterior,
        rings
            .map(|ring| geo::LineString::new(to_geo_coords(ring)))
            .collect(),
    )
}

fn validate_geometry(
    geometry: &Geometry,
    limits: GeometryLimits,
    depth: usize,
    count: &mut usize,
) -> Result<(), GeometryError> {
    if depth > limits.max_collection_depth {
        return Err(GeometryError::CollectionDepthExceeded);
    }
    match geometry {
        Geometry::Point(coordinate) => {
            validate_optional_coordinate(coordinate.as_ref(), limits, count)
        }
        Geometry::LineString(line) => validate_line(line, limits, count, false),
        Geometry::Polygon(polygon) => validate_polygon(polygon, limits, count),
        Geometry::MultiPoint(points) => {
            for point in points {
                validate_optional_coordinate(point.as_ref(), limits, count)?;
            }
            Ok(())
        }
        Geometry::MultiLineString(lines) => {
            for line in lines {
                validate_line(line, limits, count, false)?;
            }
            Ok(())
        }
        Geometry::MultiPolygon(polygons) => {
            for polygon in polygons {
                validate_polygon(polygon, limits, count)?;
            }
            Ok(())
        }
        Geometry::GeometryCollection(geometries) => {
            for geometry in geometries {
                validate_geometry(geometry, limits, depth + 1, count)?;
            }
            Ok(())
        }
    }
}

fn validate_optional_coordinate(
    coordinate: Option<&Coordinate>,
    limits: GeometryLimits,
    count: &mut usize,
) -> Result<(), GeometryError> {
    if let Some(coordinate) = coordinate {
        validate_coordinate(*coordinate, limits, count)?;
    }
    Ok(())
}

fn validate_coordinate(
    coordinate: Coordinate,
    limits: GeometryLimits,
    count: &mut usize,
) -> Result<(), GeometryError> {
    if !coordinate.x.is_finite()
        || !coordinate.y.is_finite()
        || coordinate.z.is_some_and(|value| !value.is_finite())
    {
        return Err(GeometryError::NonFiniteCoordinate);
    }
    *count = count
        .checked_add(1)
        .ok_or(GeometryError::CoordinateLimitExceeded)?;
    if *count > limits.max_coordinates {
        return Err(GeometryError::CoordinateLimitExceeded);
    }
    Ok(())
}

fn validate_line(
    line: &[Coordinate],
    limits: GeometryLimits,
    count: &mut usize,
    ring: bool,
) -> Result<(), GeometryError> {
    if !line.is_empty() && line.len() < 2 {
        return Err(GeometryError::LineTooShort);
    }
    if ring && (line.len() < 4 || line.first() != line.last()) {
        return Err(GeometryError::RingNotClosed);
    }
    for coordinate in line {
        validate_coordinate(*coordinate, limits, count)?;
    }
    Ok(())
}

fn validate_polygon(
    polygon: &[LineString],
    limits: GeometryLimits,
    count: &mut usize,
) -> Result<(), GeometryError> {
    for ring in polygon {
        validate_line(ring, limits, count, true)?;
    }
    Ok(())
}

fn visit_coordinates(geometry: &Geometry, visitor: &mut impl FnMut(Coordinate)) {
    match geometry {
        Geometry::Point(point) => point.iter().copied().for_each(visitor),
        Geometry::LineString(line) => line.iter().copied().for_each(visitor),
        Geometry::Polygon(polygon) | Geometry::MultiLineString(polygon) => {
            polygon.iter().flatten().copied().for_each(visitor);
        }
        Geometry::MultiPoint(points) => points.iter().flatten().copied().for_each(visitor),
        Geometry::MultiPolygon(polygons) => polygons
            .iter()
            .flatten()
            .flatten()
            .copied()
            .for_each(visitor),
        Geometry::GeometryCollection(geometries) => {
            for geometry in geometries {
                visit_coordinates(geometry, visitor);
            }
        }
    }
}

/// Exchanges the x and y of every coordinate.
pub fn swap_axes(geometry: &mut Geometry) {
    visit_coordinates_mut(geometry, &mut |point| {
        std::mem::swap(&mut point.x, &mut point.y);
    });
}

fn visit_coordinates_mut(geometry: &mut Geometry, visitor: &mut impl FnMut(&mut Coordinate)) {
    match geometry {
        Geometry::Point(point) => point.iter_mut().for_each(visitor),
        Geometry::LineString(line) => line.iter_mut().for_each(visitor),
        Geometry::Polygon(polygon) | Geometry::MultiLineString(polygon) => {
            polygon.iter_mut().flatten().for_each(visitor);
        }
        Geometry::MultiPoint(points) => points.iter_mut().flatten().for_each(visitor),
        Geometry::MultiPolygon(polygons) => {
            polygons.iter_mut().flatten().flatten().for_each(visitor);
        }
        Geometry::GeometryCollection(geometries) => {
            for geometry in geometries {
                visit_coordinates_mut(geometry, visitor);
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Envelope {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

impl Envelope {
    #[must_use]
    pub const fn new(min_x: f64, min_y: f64, max_x: f64, max_y: f64) -> Self {
        Self {
            min_x,
            min_y,
            max_x,
            max_y,
        }
    }

    #[must_use]
    pub fn expand(self, x: f64, y: f64) -> Self {
        Self {
            min_x: self.min_x.min(x),
            min_y: self.min_y.min(y),
            max_x: self.max_x.max(x),
            max_y: self.max_y.max(y),
        }
    }

    #[must_use]
    pub fn intersects(self, other: Self) -> bool {
        self.min_x <= other.max_x
            && self.max_x >= other.min_x
            && self.min_y <= other.max_y
            && self.max_y >= other.min_y
    }
}

/// Decodes a `GeoJSON` geometry with size and geometry-complexity limits.
///
/// # Errors
///
/// Returns an error for malformed JSON, unsupported types, invalid coordinates, or exceeded limits.
pub fn from_geojson(input: &[u8], limits: GeometryLimits) -> Result<Geometry, GeometryError> {
    if input.len() > limits.max_input_bytes {
        return Err(GeometryError::InputLimitExceeded);
    }
    let value: Value =
        serde_json::from_slice(input).map_err(|_| GeometryError::MalformedGeoJson)?;
    let geometry = decode_geojson(&value, 0, limits)?;
    geometry.validate(limits)?;
    Ok(geometry)
}

/// Decodes bounded `GeoJSON` checking only its structure, so topologically invalid geometries
/// (self-intersecting rings) are kept, as processes that test validity need.
///
/// # Errors
/// Returns an error for malformed or oversized input.
pub fn from_geojson_structure(
    input: &[u8],
    limits: GeometryLimits,
) -> Result<Geometry, GeometryError> {
    if input.len() > limits.max_input_bytes {
        return Err(GeometryError::InputLimitExceeded);
    }
    let value: Value =
        serde_json::from_slice(input).map_err(|_| GeometryError::MalformedGeoJson)?;
    let geometry = decode_geojson(&value, 0, limits)?;
    geometry.validate_structure(limits)?;
    Ok(geometry)
}

/// Encodes a validated geometry as a `GeoJSON` geometry object.
///
/// # Errors
///
/// Returns an error when the geometry is invalid or serialization fails.
pub fn to_geojson(geometry: &Geometry, limits: GeometryLimits) -> Result<Vec<u8>, GeometryError> {
    geometry.validate(limits)?;
    serde_json::to_vec(&encode_geojson(geometry)).map_err(|_| GeometryError::MalformedGeoJson)
}

fn decode_geojson(
    value: &Value,
    depth: usize,
    limits: GeometryLimits,
) -> Result<Geometry, GeometryError> {
    if depth > limits.max_collection_depth {
        return Err(GeometryError::CollectionDepthExceeded);
    }
    let object = value.as_object().ok_or(GeometryError::MalformedGeoJson)?;
    let geometry_type = object
        .get("type")
        .and_then(Value::as_str)
        .ok_or(GeometryError::MalformedGeoJson)?;
    match geometry_type {
        "Point" => Ok(Geometry::Point(decode_point(object.get("coordinates"))?)),
        "LineString" => Ok(Geometry::LineString(decode_line(
            object.get("coordinates"),
        )?)),
        "Polygon" => Ok(Geometry::Polygon(decode_polygon(
            object.get("coordinates"),
        )?)),
        "MultiPoint" => Ok(Geometry::MultiPoint(decode_points(
            object.get("coordinates"),
        )?)),
        "MultiLineString" => Ok(Geometry::MultiLineString(decode_lines(
            object.get("coordinates"),
        )?)),
        "MultiPolygon" => Ok(Geometry::MultiPolygon(decode_polygons(
            object.get("coordinates"),
        )?)),
        "GeometryCollection" => {
            let values = object
                .get("geometries")
                .and_then(Value::as_array)
                .ok_or(GeometryError::MalformedGeoJson)?;
            let geometries = values
                .iter()
                .map(|value| decode_geojson(value, depth + 1, limits))
                .collect::<Result<_, _>>()?;
            Ok(Geometry::GeometryCollection(geometries))
        }
        _ => Err(GeometryError::UnsupportedGeometryType),
    }
}

fn decode_point(value: Option<&Value>) -> Result<Option<Coordinate>, GeometryError> {
    let values = value
        .and_then(Value::as_array)
        .ok_or(GeometryError::MalformedGeoJson)?;
    if values.is_empty() {
        Ok(None)
    } else {
        decode_coordinate(values).map(Some)
    }
}

fn decode_coordinate(values: &[Value]) -> Result<Coordinate, GeometryError> {
    if !(2..=3).contains(&values.len()) {
        return Err(GeometryError::InvalidCoordinateDimension);
    }
    let number = |index: usize| {
        values[index]
            .as_f64()
            .ok_or(GeometryError::MalformedGeoJson)
    };
    Ok(Coordinate {
        x: number(0)?,
        y: number(1)?,
        z: if values.len() == 3 {
            Some(number(2)?)
        } else {
            None
        },
    })
}

fn decode_line(value: Option<&Value>) -> Result<LineString, GeometryError> {
    value
        .and_then(Value::as_array)
        .ok_or(GeometryError::MalformedGeoJson)?
        .iter()
        .map(|value| {
            value
                .as_array()
                .ok_or(GeometryError::MalformedGeoJson)
                .and_then(|values| decode_coordinate(values))
        })
        .collect()
}

fn decode_polygon(value: Option<&Value>) -> Result<Polygon, GeometryError> {
    value
        .and_then(Value::as_array)
        .ok_or(GeometryError::MalformedGeoJson)?
        .iter()
        .map(|value| decode_line(Some(value)))
        .collect()
}

fn decode_points(value: Option<&Value>) -> Result<Vec<Option<Coordinate>>, GeometryError> {
    value
        .and_then(Value::as_array)
        .ok_or(GeometryError::MalformedGeoJson)?
        .iter()
        .map(|value| decode_point(Some(value)))
        .collect()
}

fn decode_lines(value: Option<&Value>) -> Result<Vec<LineString>, GeometryError> {
    value
        .and_then(Value::as_array)
        .ok_or(GeometryError::MalformedGeoJson)?
        .iter()
        .map(|value| decode_line(Some(value)))
        .collect()
}

fn decode_polygons(value: Option<&Value>) -> Result<Vec<Polygon>, GeometryError> {
    value
        .and_then(Value::as_array)
        .ok_or(GeometryError::MalformedGeoJson)?
        .iter()
        .map(|value| decode_polygon(Some(value)))
        .collect()
}

fn encode_coordinate(coordinate: Coordinate) -> Value {
    match coordinate.z {
        Some(z) => json!([coordinate.x, coordinate.y, z]),
        None => json!([coordinate.x, coordinate.y]),
    }
}

fn encode_line(line: &[Coordinate]) -> Value {
    Value::Array(line.iter().copied().map(encode_coordinate).collect())
}

fn encode_polygon(polygon: &[LineString]) -> Value {
    Value::Array(polygon.iter().map(|line| encode_line(line)).collect())
}

fn encode_geojson(geometry: &Geometry) -> Value {
    match geometry {
        Geometry::Point(point) => json!({
            "type": "Point",
            "coordinates": point.map_or_else(|| Value::Array(Vec::new()), encode_coordinate)
        }),
        Geometry::LineString(line) => {
            json!({"type": "LineString", "coordinates": encode_line(line)})
        }
        Geometry::Polygon(polygon) => {
            json!({"type": "Polygon", "coordinates": encode_polygon(polygon)})
        }
        Geometry::MultiPoint(points) => json!({
            "type": "MultiPoint",
            "coordinates": points.iter().map(|point| point.map_or_else(|| Value::Array(Vec::new()), encode_coordinate)).collect::<Vec<_>>()
        }),
        Geometry::MultiLineString(lines) => json!({
            "type": "MultiLineString",
            "coordinates": lines.iter().map(|line| encode_line(line)).collect::<Vec<_>>()
        }),
        Geometry::MultiPolygon(polygons) => json!({
            "type": "MultiPolygon",
            "coordinates": polygons.iter().map(|polygon| encode_polygon(polygon)).collect::<Vec<_>>()
        }),
        Geometry::GeometryCollection(geometries) => json!({
            "type": "GeometryCollection",
            "geometries": geometries.iter().map(encode_geojson).collect::<Vec<_>>()
        }),
    }
}

#[derive(Debug, Clone, Copy, Error, PartialEq, Eq)]
pub enum GeometryError {
    #[error("geometry input exceeds the configured byte limit")]
    InputLimitExceeded,
    #[error("geometry coordinate count exceeds the configured limit")]
    CoordinateLimitExceeded,
    #[error("geometry collection depth exceeds the configured limit")]
    CollectionDepthExceeded,
    #[error("geometry contains a non-finite coordinate")]
    NonFiniteCoordinate,
    #[error("line string must be empty or contain at least two coordinates")]
    LineTooShort,
    #[error("polygon ring must be closed with at least four coordinates")]
    RingNotClosed,
    #[error("coordinate must contain two or three ordinates")]
    InvalidCoordinateDimension,
    #[error("GeoJSON geometry is malformed")]
    MalformedGeoJson,
    #[error("GeoJSON geometry type is unsupported")]
    UnsupportedGeometryType,
    #[error("geometry coordinate dimension does not match the requested codec dimension")]
    DimensionMismatch,
    #[error("WKB geometry is malformed or truncated")]
    MalformedWkb,
    #[error("WKB geometry type or dimension is unsupported")]
    UnsupportedWkb,
    #[error("WKT geometry is malformed")]
    MalformedWkt,
    #[error("WKT geometry type or dimension is unsupported")]
    UnsupportedWkt,
    #[error("precision scale must be finite and greater than zero")]
    InvalidPrecision,
    #[error("geometry violates OGC Simple Features topology validity")]
    InvalidTopology,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> Geometry {
        Geometry::Polygon(vec![vec![
            Coordinate::xy(0.0, 0.0),
            Coordinate::xy(2.0, 0.0),
            Coordinate::xy(2.0, 3.0),
            Coordinate::xy(0.0, 0.0),
        ]])
    }

    #[test]
    fn validates_polygon_and_computes_envelope() {
        let geometry = square();
        geometry.validate(GeometryLimits::default()).unwrap();
        assert_eq!(geometry.coordinate_count(), 4);
        assert_eq!(geometry.envelope(), Some(Envelope::new(0.0, 0.0, 2.0, 3.0)));
    }

    #[test]
    fn rejects_non_finite_short_and_open_geometry() {
        assert_eq!(
            Geometry::Point(Some(Coordinate::xy(f64::NAN, 0.0)))
                .validate(GeometryLimits::default()),
            Err(GeometryError::NonFiniteCoordinate)
        );
        assert_eq!(
            Geometry::LineString(vec![Coordinate::xy(0.0, 0.0)])
                .validate(GeometryLimits::default()),
            Err(GeometryError::LineTooShort)
        );
        assert_eq!(
            Geometry::Polygon(vec![vec![
                Coordinate::xy(0.0, 0.0),
                Coordinate::xy(1.0, 0.0),
                Coordinate::xy(1.0, 1.0),
                Coordinate::xy(0.0, 1.0),
            ]])
            .validate(GeometryLimits::default()),
            Err(GeometryError::RingNotClosed)
        );
    }

    #[test]
    fn fixed_precision_is_explicit_deterministic_and_preserves_closure() {
        let geometry = Geometry::Polygon(vec![vec![
            Coordinate::xy(-0.000_1, 0.000_1),
            Coordinate::xy(1.234_56, 0.0),
            Coordinate::xy(0.0, 1.234_56),
            Coordinate::xy(-0.000_1, 0.000_1),
        ]]);
        let normalized = geometry
            .with_precision(
                PrecisionModel::Fixed { scale: 1000.0 },
                GeometryLimits::default(),
            )
            .unwrap();
        let Geometry::Polygon(rings) = normalized else {
            unreachable!();
        };
        assert_eq!(rings[0][0], Coordinate::xy(0.0, 0.0));
        assert_eq!(rings[0][1], Coordinate::xy(1.235, 0.0));
        assert_eq!(rings[0].first(), rings[0].last());
        assert_eq!(
            geometry.with_precision(
                PrecisionModel::Fixed { scale: 0.0 },
                GeometryLimits::default()
            ),
            Err(GeometryError::InvalidPrecision)
        );
    }

    #[test]
    fn rejects_self_intersection_and_hole_outside_shell() {
        let bow_tie = Geometry::Polygon(vec![vec![
            Coordinate::xy(0.0, 0.0),
            Coordinate::xy(2.0, 2.0),
            Coordinate::xy(0.0, 2.0),
            Coordinate::xy(2.0, 0.0),
            Coordinate::xy(0.0, 0.0),
        ]]);
        assert_eq!(
            bow_tie.validate(GeometryLimits::default()),
            Err(GeometryError::InvalidTopology)
        );
        assert_eq!(
            bow_tie.validate_structure(GeometryLimits::default()),
            Ok(())
        );
        let outside_hole = Geometry::Polygon(vec![
            vec![
                Coordinate::xy(0.0, 0.0),
                Coordinate::xy(4.0, 0.0),
                Coordinate::xy(4.0, 4.0),
                Coordinate::xy(0.0, 4.0),
                Coordinate::xy(0.0, 0.0),
            ],
            vec![
                Coordinate::xy(5.0, 5.0),
                Coordinate::xy(6.0, 5.0),
                Coordinate::xy(6.0, 6.0),
                Coordinate::xy(5.0, 5.0),
            ],
        ]);
        assert_eq!(
            outside_hole.validate(GeometryLimits::default()),
            Err(GeometryError::InvalidTopology)
        );
    }

    #[test]
    fn enforces_coordinate_and_collection_depth_limits() {
        let limits = GeometryLimits {
            max_coordinates: 1,
            max_collection_depth: 1,
            ..GeometryLimits::default()
        };
        assert_eq!(
            Geometry::LineString(vec![Coordinate::xy(0.0, 0.0), Coordinate::xy(1.0, 1.0)])
                .validate(limits),
            Err(GeometryError::CoordinateLimitExceeded)
        );
        let nested = Geometry::GeometryCollection(vec![Geometry::GeometryCollection(vec![
            Geometry::GeometryCollection(Vec::new()),
        ])]);
        assert_eq!(
            nested.validate(limits),
            Err(GeometryError::CollectionDepthExceeded)
        );
    }

    #[test]
    fn geojson_round_trip_preserves_geometry_and_z() {
        let geometry = Geometry::GeometryCollection(vec![
            square(),
            Geometry::Point(Some(Coordinate {
                x: 1.0,
                y: 2.0,
                z: Some(3.0),
            })),
            Geometry::Point(None),
        ]);
        let encoded = to_geojson(&geometry, GeometryLimits::default()).unwrap();
        let decoded = from_geojson(&encoded, GeometryLimits::default()).unwrap();
        assert_eq!(decoded, geometry);
    }

    #[test]
    fn geojson_rejects_oversize_dimension_and_invalid_ring() {
        let limits = GeometryLimits {
            max_input_bytes: 4,
            ..GeometryLimits::default()
        };
        assert_eq!(
            from_geojson(br#"{"type":"Point","coordinates":[1,2]}"#, limits),
            Err(GeometryError::InputLimitExceeded)
        );
        assert_eq!(
            from_geojson(
                br#"{"type":"Point","coordinates":[1,2,3,4]}"#,
                GeometryLimits::default()
            ),
            Err(GeometryError::InvalidCoordinateDimension)
        );
        assert_eq!(
            from_geojson(
                br#"{"type":"Polygon","coordinates":[[[0,0],[1,0],[1,1],[0,1]]]}"#,
                GeometryLimits::default()
            ),
            Err(GeometryError::RingNotClosed)
        );
    }

    #[test]
    fn envelope_intersection_includes_touching_boundaries() {
        assert!(Envelope::new(0.0, 0.0, 1.0, 1.0).intersects(Envelope::new(1.0, 1.0, 2.0, 2.0)));
    }

    #[test]
    fn deterministic_geometry_parser_corpus_never_panics() {
        const CASES: u64 = 4096;
        let limits = GeometryLimits {
            max_input_bytes: 512,
            max_coordinates: 64,
            max_collection_depth: 8,
        };
        let alphabet =
            b"{}[](),.;= +-0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz\"";
        for case in 0..CASES {
            let length = usize::try_from(case % 512).unwrap();
            let mut state = case ^ 0x9E37_79B9_7F4A_7C15;
            let mut binary = Vec::with_capacity(length);
            let mut text = String::with_capacity(length);
            for _ in 0..length {
                state = state
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                binary.push(state.to_le_bytes()[4]);
                text.push(char::from(
                    alphabet[usize::from(state.to_le_bytes()[0]) % alphabet.len()],
                ));
            }
            assert!(
                std::panic::catch_unwind(|| wkt::from_wkt(&text, limits)).is_ok(),
                "WKT parser panicked for case {case}"
            );
            assert!(
                std::panic::catch_unwind(|| from_geojson(text.as_bytes(), limits)).is_ok(),
                "GeoJSON parser panicked for case {case}"
            );
            assert!(
                std::panic::catch_unwind(|| wkb::from_wkb(&binary, limits)).is_ok(),
                "WKB parser panicked for case {case}"
            );
        }
    }
}
