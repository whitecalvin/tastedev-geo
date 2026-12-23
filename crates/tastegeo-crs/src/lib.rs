#![doc = "CRS identifiers, axis-order policies, coordinate domains, and transformations."]
#![forbid(unsafe_code)]

use std::f64::consts::PI;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use tastegeo_geometry::{Coordinate, Geometry};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CrsId {
    Epsg(u32),
    Crs84,
    /// Complete inline Transverse Mercator parameters, retained without a global registry.
    UserDefinedTm([u64; 7]),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CoordinateUnit {
    Degree,
    Metre,
}

impl CrsId {
    #[must_use]
    pub fn canonical(self) -> String {
        match self {
            Self::Epsg(code) => format!("EPSG:{code}"),
            Self::Crs84 => "CRS:84".to_owned(),
            Self::UserDefinedTm(values) => format!(
                "CUSTOM:TM:{}",
                values.map(|v| format!("{v:016x}")).join(":")
            ),
        }
    }

    #[must_use]
    pub const fn authority_axis_order(self) -> AxisOrder {
        match self {
            Self::Epsg(4326 | 5179 | 5186) => AxisOrder::NorthEast,
            Self::Epsg(_) | Self::Crs84 | Self::UserDefinedTm(_) => AxisOrder::EastNorth,
        }
    }

    #[must_use]
    pub const fn coordinate_unit(self) -> Option<CoordinateUnit> {
        match self {
            Self::Epsg(4326) | Self::Crs84 => Some(CoordinateUnit::Degree),
            Self::Epsg(3857 | 5179 | 5186 | 26713 | 32615 | 32633) | Self::UserDefinedTm(_) => {
                Some(CoordinateUnit::Metre)
            }
            Self::Epsg(_) => None,
        }
    }

    /// Constructs a parameter-complete user CRS: a, inverse flattening, latitude/
    /// longitude origin (degrees), scale, false easting/northing (metres).
    /// # Errors
    /// Rejects nonfinite or noninvertible projection parameters.
    pub fn user_defined_tm(values: [f64; 7]) -> Result<Self, CrsError> {
        if values.iter().any(|v| !v.is_finite())
            || values[0] <= 0.0
            || values[1] <= 1.0
            || values[2].abs() >= 90.0
            || values[3].abs() > 180.0
            || values[4] <= 0.0
        {
            return Err(CrsError::InvalidIdentifier);
        }
        // Use a real authority identifier when every defining parameter matches.
        for code in [5179, 5186, 32615, 32633] {
            let p = projection(Self::Epsg(code))?;
            let known = [
                p.semi_major,
                1.0 / p.flattening,
                p.latitude_origin,
                p.longitude_origin,
                p.scale,
                p.false_easting,
                p.false_northing,
            ];
            if values
                .iter()
                .zip(known)
                .all(|(a, b)| (a - b).abs() <= 1.0e-11 * b.abs().max(1.0))
            {
                return Ok(Self::Epsg(code));
            }
        }
        Ok(Self::UserDefinedTm(values.map(f64::to_bits)))
    }
}

impl FromStr for CrsId {
    type Err = CrsError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let input = input.trim();
        if let Some(parameters) = input.strip_prefix("CUSTOM:TM:") {
            if parameters.len() != 118 || parameters.split(':').any(|s| s.len() != 16) {
                return Err(CrsError::InvalidIdentifier);
            }
            let values = parameters
                .split(':')
                .map(|s| {
                    u64::from_str_radix(s, 16)
                        .map(f64::from_bits)
                        .map_err(|_| CrsError::InvalidIdentifier)
                })
                .collect::<Result<Vec<_>, _>>()?;
            return Self::user_defined_tm(
                values.try_into().map_err(|_| CrsError::InvalidIdentifier)?,
            );
        }
        if input.eq_ignore_ascii_case("CRS:84")
            || input.eq_ignore_ascii_case("urn:ogc:def:crs:OGC:1.3:CRS84")
            || input.eq_ignore_ascii_case("urn:x-ogc:def:crs:OGC:1.3:CRS84")
            || input.eq_ignore_ascii_case("http://www.opengis.net/def/crs/OGC/1.3/CRS84")
            || input.eq_ignore_ascii_case("http://www.opengis.net/gml/srs/ogc.xml#84")
        {
            return Ok(Self::Crs84);
        }
        if let Some(code) = strip_ascii_prefix(input, "EPSG:") {
            return parse_epsg(code);
        }
        if let Some(code) = strip_ascii_prefix(input, "urn:ogc:def:crs:EPSG:")
            .or_else(|| strip_ascii_prefix(input, "urn:x-ogc:def:crs:EPSG:"))
        {
            // `::4326`, or with the version of the EPSG database: `:6.11:4326`.
            return match code.split_once(':') {
                Some((version, code))
                    if version
                        .chars()
                        .all(|one| one.is_ascii_digit() || one == '.') =>
                {
                    parse_epsg(code)
                }
                Some(_) => Err(CrsError::InvalidIdentifier),
                None => parse_epsg(code),
            };
        }
        if let Some(code) = strip_ascii_prefix(input, "http://www.opengis.net/def/crs/EPSG/0/") {
            return parse_epsg(code);
        }
        if let Some(code) = strip_ascii_prefix(input, "http://www.opengis.net/gml/srs/epsg.xml#") {
            return parse_epsg(code);
        }
        Err(CrsError::InvalidIdentifier)
    }
}

/// Decodes an explicit OGC query CRS identifier and its wire coordinate order.
/// Short EPSG names and CRS84 force XY; authority URNs and EPSG URLs retain the
/// authority order. This does not fetch or resolve the identifier as a URL.
///
/// # Errors
/// Returns an invalid-identifier error for unsupported authority syntax.
pub fn parse_ogc_crs(input: &str) -> Result<(CrsId, AxisOrder), CrsError> {
    let crs = input.parse::<CrsId>()?;
    let short = strip_ascii_prefix(input.trim(), "EPSG:").is_some();
    let order = if short || crs == CrsId::Crs84 {
        AxisOrder::EastNorth
    } else {
        crs.authority_axis_order()
    };
    Ok((crs, order))
}

/// Decodes a GML literal CRS into internal XY, including `GeoServer`'s legacy EPSG URL.
/// Unlike an output SRSNAME or KVP BBOX, that historical URL uses XY in a GML literal.
///
/// # Errors
/// Returns an invalid-identifier error for unsupported authority syntax.
pub fn parse_gml_crs(input: &str) -> Result<(CrsId, AxisOrder), CrsError> {
    let (crs, order) = parse_ogc_crs(input)?;
    let order =
        if strip_ascii_prefix(input.trim(), "http://www.opengis.net/gml/srs/epsg.xml#").is_some() {
            AxisOrder::EastNorth
        } else {
            order
        };
    Ok((crs, order))
}

fn strip_ascii_prefix<'a>(value: &'a str, prefix: &str) -> Option<&'a str> {
    value
        .get(..prefix.len())
        .filter(|candidate| candidate.eq_ignore_ascii_case(prefix))
        .and_then(|_| value.get(prefix.len()..))
}

fn parse_epsg(code: &str) -> Result<CrsId, CrsError> {
    let code = code
        .parse::<u32>()
        .ok()
        .filter(|code| *code > 0)
        .ok_or(CrsError::InvalidIdentifier)?;
    // The code web maps used before Web Mercator had an official one.
    Ok(CrsId::Epsg(if code == 900_913 { 3857 } else { code }))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxisOrder {
    EastNorth,
    NorthEast,
}

impl AxisOrder {
    #[must_use]
    pub const fn decode(self, first: f64, second: f64) -> Coordinate {
        match self {
            Self::EastNorth => Coordinate::xy(first, second),
            Self::NorthEast => Coordinate::xy(second, first),
        }
    }

    #[must_use]
    pub const fn encode(self, coordinate: Coordinate) -> (f64, f64) {
        match self {
            Self::EastNorth => (coordinate.x, coordinate.y),
            Self::NorthEast => (coordinate.y, coordinate.x),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OgcProtocol {
    Wms,
    Wfs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ProtocolVersion(pub u16, pub u16, pub u16);

/// Selects the externally visible coordinate order for an OGC protocol version.
#[must_use]
pub const fn axis_order(protocol: OgcProtocol, version: ProtocolVersion, crs: CrsId) -> AxisOrder {
    let authority_order = match protocol {
        OgcProtocol::Wms => version.0 > 1 || (version.0 == 1 && version.1 >= 3),
        OgcProtocol::Wfs => version.0 > 1 || (version.0 == 1 && version.1 >= 1),
    };
    if authority_order {
        crs.authority_axis_order()
    } else {
        AxisOrder::EastNorth
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransformLimits {
    pub max_coordinates: usize,
}

impl Default for TransformLimits {
    fn default() -> Self {
        Self {
            max_coordinates: 1_000_000,
        }
    }
}

/// Transforms coordinates between the built-in WGS 84, Web Mercator, Korean KGD2002,
/// and core CITE UTM profiles.
///
/// Z ordinates are preserved and are not transformed.
///
/// # Errors
///
/// Returns an error for unsupported CRS pairs, invalid coordinate domains, non-finite input, or
/// exceeded limits.
pub fn transform_coordinates(
    coordinates: &[Coordinate],
    source: CrsId,
    target: CrsId,
    limits: TransformLimits,
) -> Result<Vec<Coordinate>, CrsError> {
    if coordinates.len() > limits.max_coordinates {
        return Err(CrsError::CoordinateLimitExceeded);
    }
    coordinates
        .iter()
        .copied()
        .map(|coordinate| transform_coordinate(coordinate, source, target))
        .collect()
}

/// Reference-compatible inverse coordinates for discrete raster cell selection.
/// The generic transform retains its forward-consistent inverse for editing;
/// raster readers use the authority operation's unrefined 2-D datum inverse.
/// A millimetre correction can otherwise select a different nearest cell.
///
/// # Errors
/// Uses the same domain, finite-coordinate, CRS and work-limit checks as
/// [`transform_coordinates`].
pub fn transform_coordinates_for_raster_sampling(
    coordinates: &[Coordinate],
    source: CrsId,
    target: CrsId,
    limits: TransformLimits,
) -> Result<Vec<Coordinate>, CrsError> {
    if target != CrsId::Epsg(26713) || source == target {
        return transform_coordinates(coordinates, source, target, limits);
    }
    let geographic = transform_coordinates(coordinates, source, CrsId::Epsg(4326), limits)?;
    let projection = projection(target)?;
    geographic
        .into_iter()
        .map(|point| transverse_mercator_forward(nad27_wgs84_raw(point, true), projection))
        .collect()
}

/// Returns whether the built-in transform engine supports a CRS pair.
#[must_use]
pub fn supports_transform(source: CrsId, target: CrsId) -> bool {
    source == target
        || matches!(
            (source, target),
            (CrsId::Crs84, CrsId::Epsg(4326))
                | (CrsId::Epsg(4326), CrsId::Crs84)
                | (
                    CrsId::Epsg(4326 | 3857 | 5179 | 5186 | 26713 | 32615 | 32633) | CrsId::Crs84,
                    CrsId::Epsg(3857 | 5179 | 5186 | 26713 | 32615 | 32633)
                )
                | (
                    CrsId::Epsg(3857 | 5179 | 5186 | 26713 | 32615 | 32633),
                    CrsId::Epsg(4326) | CrsId::Crs84
                )
        )
}

/// Transforms every coordinate of a geometry without flattening its structure.
///
/// # Errors
///
/// Returns an error for unsupported pairs, invalid coordinate domains, non-finite coordinates, or
/// a geometry exceeding the coordinate limit.
pub fn transform_geometry(
    geometry: &Geometry,
    source: CrsId,
    target: CrsId,
    limits: TransformLimits,
) -> Result<Geometry, CrsError> {
    fn coordinate(value: Coordinate, source: CrsId, target: CrsId) -> Result<Coordinate, CrsError> {
        transform_coordinate(value, source, target)
    }
    fn line(
        values: &[Coordinate],
        source: CrsId,
        target: CrsId,
    ) -> Result<Vec<Coordinate>, CrsError> {
        values
            .iter()
            .copied()
            .map(|value| coordinate(value, source, target))
            .collect()
    }
    if geometry.coordinate_count() > limits.max_coordinates {
        return Err(CrsError::CoordinateLimitExceeded);
    }
    match geometry {
        Geometry::Point(value) => Ok(Geometry::Point(
            value
                .map(|value| coordinate(value, source, target))
                .transpose()?,
        )),
        Geometry::LineString(values) => Ok(Geometry::LineString(line(values, source, target)?)),
        Geometry::Polygon(values) => Ok(Geometry::Polygon(
            values
                .iter()
                .map(|values| line(values, source, target))
                .collect::<Result<_, _>>()?,
        )),
        Geometry::MultiPoint(values) => Ok(Geometry::MultiPoint(
            values
                .iter()
                .map(|value| {
                    value
                        .map(|value| coordinate(value, source, target))
                        .transpose()
                })
                .collect::<Result<_, _>>()?,
        )),
        Geometry::MultiLineString(values) => Ok(Geometry::MultiLineString(
            values
                .iter()
                .map(|values| line(values, source, target))
                .collect::<Result<_, _>>()?,
        )),
        Geometry::MultiPolygon(values) => Ok(Geometry::MultiPolygon(
            values
                .iter()
                .map(|polygon| {
                    polygon
                        .iter()
                        .map(|values| line(values, source, target))
                        .collect::<Result<_, _>>()
                })
                .collect::<Result<_, _>>()?,
        )),
        Geometry::GeometryCollection(values) => Ok(Geometry::GeometryCollection(
            values
                .iter()
                .map(|value| transform_geometry(value, source, target, limits))
                .collect::<Result<_, _>>()?,
        )),
    }
}

fn transform_coordinate(
    coordinate: Coordinate,
    source: CrsId,
    target: CrsId,
) -> Result<Coordinate, CrsError> {
    if !coordinate.x.is_finite()
        || !coordinate.y.is_finite()
        || coordinate.z.is_some_and(|value| !value.is_finite())
    {
        return Err(CrsError::NonFiniteCoordinate);
    }
    if source == target
        || matches!(
            (source, target),
            (CrsId::Crs84, CrsId::Epsg(4326)) | (CrsId::Epsg(4326), CrsId::Crs84)
        )
    {
        return Ok(coordinate);
    }
    if let CrsId::UserDefinedTm(_) = source {
        return transform_coordinate(
            transverse_mercator_inverse(coordinate, projection(source)?)?,
            CrsId::Epsg(4326),
            target,
        );
    }
    if let CrsId::UserDefinedTm(_) = target {
        return transverse_mercator_forward(
            transform_coordinate(coordinate, source, CrsId::Epsg(4326))?,
            projection(target)?,
        );
    }
    if source == CrsId::Epsg(26713) {
        let geographic = transverse_mercator_inverse(coordinate, projection(source)?)?;
        return transform_coordinate(nad27_wgs84(geographic, false), CrsId::Epsg(4326), target);
    }
    if target == CrsId::Epsg(26713) {
        let geographic = transform_coordinate(coordinate, source, CrsId::Epsg(4326))?;
        return transverse_mercator_forward(nad27_wgs84(geographic, true), projection(target)?);
    }
    match (source, target) {
        (CrsId::Epsg(4326) | CrsId::Crs84, CrsId::Epsg(3857)) => {
            if !(-180.0..=180.0).contains(&coordinate.x)
                || !(-85.051_128_779_806_6..=85.051_128_779_806_6).contains(&coordinate.y)
            {
                return Err(CrsError::CoordinateOutsideDomain);
            }
            let x = coordinate.x.to_radians() * 6_378_137.0;
            let y = ((PI / 4.0) + coordinate.y.to_radians() / 2.0).tan().ln() * 6_378_137.0;
            Ok(Coordinate {
                x,
                y,
                z: coordinate.z,
            })
        }
        (CrsId::Epsg(3857), CrsId::Epsg(4326) | CrsId::Crs84) => {
            const LIMIT: f64 = 20_037_508.342_789_244;
            if !(-LIMIT..=LIMIT).contains(&coordinate.x)
                || !(-LIMIT..=LIMIT).contains(&coordinate.y)
            {
                return Err(CrsError::CoordinateOutsideDomain);
            }
            let longitude = (coordinate.x / 6_378_137.0).to_degrees();
            let latitude =
                (2.0 * (coordinate.y / 6_378_137.0).exp().atan() - PI / 2.0).to_degrees();
            Ok(Coordinate {
                x: longitude,
                y: latitude,
                z: coordinate.z,
            })
        }
        (CrsId::Epsg(4326) | CrsId::Crs84, CrsId::Epsg(5179 | 5186 | 26713 | 32615 | 32633)) => {
            transverse_mercator_forward(coordinate, projection(target)?)
        }
        (CrsId::Epsg(5179 | 5186 | 26713 | 32615 | 32633), CrsId::Epsg(4326) | CrsId::Crs84) => {
            transverse_mercator_inverse(coordinate, projection(source)?)
        }
        (
            CrsId::Epsg(5179 | 5186 | 26713 | 32615 | 32633),
            CrsId::Epsg(5179 | 5186 | 26713 | 32615 | 32633),
        ) => {
            let geographic = transverse_mercator_inverse(coordinate, projection(source)?)?;
            transverse_mercator_forward(geographic, projection(target)?)
        }
        (CrsId::Epsg(3857), CrsId::Epsg(5179 | 5186 | 26713 | 32615 | 32633)) => {
            let geographic = transform_coordinate(coordinate, source, CrsId::Epsg(4326))?;
            transverse_mercator_forward(geographic, projection(target)?)
        }
        (CrsId::Epsg(5179 | 5186 | 26713 | 32615 | 32633), CrsId::Epsg(3857)) => {
            let geographic = transverse_mercator_inverse(coordinate, projection(source)?)?;
            transform_coordinate(geographic, CrsId::Epsg(4326), target)
        }
        _ => Err(CrsError::UnsupportedTransform),
    }
}

#[derive(Debug, Clone, Copy)]
struct TransverseMercator {
    semi_major: f64,
    flattening: f64,
    latitude_origin: f64,
    longitude_origin: f64,
    scale: f64,
    false_easting: f64,
    false_northing: f64,
}

fn projection(crs: CrsId) -> Result<TransverseMercator, CrsError> {
    match crs {
        CrsId::UserDefinedTm(bits) => {
            let values = bits.map(f64::from_bits);
            CrsId::user_defined_tm(values)?;
            Ok(TransverseMercator {
                semi_major: values[0],
                flattening: 1.0 / values[1],
                latitude_origin: values[2],
                longitude_origin: values[3],
                scale: values[4],
                false_easting: values[5],
                false_northing: values[6],
            })
        }
        CrsId::Epsg(5179) => Ok(TransverseMercator {
            semi_major: GRS80_A,
            flattening: GRS80_F,
            latitude_origin: 38.0,
            longitude_origin: 127.5,
            scale: 0.9996,
            false_easting: 1_000_000.0,
            false_northing: 2_000_000.0,
        }),
        CrsId::Epsg(5186) => Ok(TransverseMercator {
            semi_major: GRS80_A,
            flattening: GRS80_F,
            latitude_origin: 38.0,
            longitude_origin: 127.0,
            scale: 1.0,
            false_easting: 200_000.0,
            false_northing: 600_000.0,
        }),
        CrsId::Epsg(26713) => Ok(TransverseMercator {
            semi_major: 6_378_206.4,
            flattening: 1.0 / 294.978_698_213_898_2,
            latitude_origin: 0.0,
            longitude_origin: -105.0,
            scale: 0.9996,
            false_easting: 500_000.0,
            false_northing: 0.0,
        }),
        CrsId::Epsg(32615 | 32633) => Ok(TransverseMercator {
            semi_major: GRS80_A,
            flattening: 1.0 / 298.257_223_563,
            latitude_origin: 0.0,
            longitude_origin: if crs == CrsId::Epsg(32615) {
                -93.0
            } else {
                15.0
            },
            scale: 0.9996,
            false_easting: 500_000.0,
            false_northing: 0.0,
        }),
        _ => Err(CrsError::UnsupportedTransform),
    }
}

#[cfg(test)]
mod user_defined_tests {
    use super::*;
    #[test]
    fn explicit_parameters_round_trip_without_registry_or_authority_guessing() {
        let crs = CrsId::user_defined_tm([
            6_378_137.0,
            298.257_223_563,
            0.0,
            16.0,
            0.9996,
            400_000.0,
            100.0,
        ])
        .unwrap();
        assert!(matches!(crs, CrsId::UserDefinedTm(_)));
        assert_eq!(crs.canonical().parse::<CrsId>().unwrap(), crs);
        let point = Coordinate::xy(16.2, 40.1);
        let xy = transform_coordinate(point, CrsId::Epsg(4326), crs).unwrap();
        let restored = transform_coordinate(xy, crs, CrsId::Epsg(4326)).unwrap();
        assert!((point.x - restored.x).abs() < 1.0e-8);
        assert!((point.y - restored.y).abs() < 1.0e-8);
        assert!(CrsId::user_defined_tm([f64::NAN; 7]).is_err());
        assert!("CUSTOM:TM:0:0:0:0:0:0:0".parse::<CrsId>().is_err());
    }
}

const GRS80_A: f64 = 6_378_137.0;
const GRS80_F: f64 = 1.0 / 298.257_222_101;

// GeoTools 33.1's EPSG authority operation for NAD27 -> WGS84, coordinate-frame
// convention. Keep the 2-D operation independent of preserved Z ordinates.
fn nad27_wgs84(coordinate: Coordinate, inverse: bool) -> Coordinate {
    let mut result = nad27_wgs84_raw(coordinate, inverse);
    if inverse {
        // Keep the existing forward-consistent edit/reprojection round trip.
        for _ in 0..2 {
            let forward = nad27_wgs84_raw(result, false);
            result.x += coordinate.x - forward.x;
            result.y += coordinate.y - forward.y;
        }
    }
    result
}

fn nad27_wgs84_raw(coordinate: Coordinate, inverse: bool) -> Coordinate {
    let clarke = (6_378_206.4, 1.0 / 294.978_698_213_898_2);
    let wgs = (GRS80_A, 1.0 / 298.257_223_563);
    let (source, target) = if inverse {
        (wgs, clarke)
    } else {
        (clarke, wgs)
    };
    let (longitude, latitude) = (coordinate.x.to_radians(), coordinate.y.to_radians());
    let eccentricity = source.1 * (2.0 - source.1);
    let radius = source.0 / (1.0 - eccentricity * latitude.sin().powi(2)).sqrt();
    let (mut x, mut y, mut z) = (
        radius * latitude.cos() * longitude.cos(),
        radius * latitude.cos() * longitude.sin(),
        radius * (1.0 - eccentricity) * latitude.sin(),
    );
    let (rx, ry, rz) = (
        (-0.526_f64 / 3600.0).to_radians(),
        (-0.498_f64 / 3600.0).to_radians(),
        (0.501_f64 / 3600.0).to_radians(),
    );
    let scale = 1.0 + 0.685e-6;
    if inverse {
        x = (x - 2.478) / scale;
        y = (y - 149.752) / scale;
        z = (z - 197.726) / scale;
        let dot = rx * x + ry * y + rz * z;
        let denominator = 1.0 + rx * rx + ry * ry + rz * rz;
        (x, y, z) = (
            (x - rz * y + ry * z + rx * dot) / denominator,
            (y + rz * x - rx * z + ry * dot) / denominator,
            (z - ry * x + rx * y + rz * dot) / denominator,
        );
    } else {
        (x, y, z) = (
            2.478 + scale * (x + rz * y - ry * z),
            149.752 + scale * (y - rz * x + rx * z),
            197.726 + scale * (z + ry * x - rx * y),
        );
    }
    let eccentricity = target.1 * (2.0 - target.1);
    let horizontal = x.hypot(y);
    // Toms (1996) / Bowring estimate used by GeoTools 33.1. Keeping the same
    // geocentric inverse matters for concatenated projected-coordinate results.
    let auxiliary = (z * 1.0026).atan2(horizontal);
    let semi_minor = target.0 * (1.0 - target.1);
    let vertical = z + semi_minor * eccentricity / (1.0 - eccentricity) * auxiliary.sin().powi(3);
    let radial = horizontal - target.0 * eccentricity * auxiliary.cos().powi(3);
    let latitude = vertical.atan2(radial);
    Coordinate {
        x: y.atan2(x).to_degrees(),
        y: latitude.to_degrees(),
        z: coordinate.z,
    }
}

fn transverse_mercator_forward(
    coordinate: Coordinate,
    projection: TransverseMercator,
) -> Result<Coordinate, CrsError> {
    if !(-180.0..=180.0).contains(&coordinate.x) || !(-90.0..=90.0).contains(&coordinate.y) {
        return Err(CrsError::CoordinateOutsideDomain);
    }
    let eccentricity_squared = projection.flattening * (2.0 - projection.flattening);
    let second_eccentricity_squared = eccentricity_squared / (1.0 - eccentricity_squared);
    let latitude = coordinate.y.to_radians();
    let longitude_delta = (coordinate.x - projection.longitude_origin).to_radians();
    let sine = latitude.sin();
    let cosine = latitude.cos();
    let tangent = latitude.tan();
    let radius = projection.semi_major / (1.0 - eccentricity_squared * sine * sine).sqrt();
    let tangent_squared = tangent * tangent;
    let curvature = second_eccentricity_squared * cosine * cosine;
    let series_term = longitude_delta * cosine;
    let meridian = meridian_arc(latitude, eccentricity_squared, projection.semi_major);
    let origin = meridian_arc(
        projection.latitude_origin.to_radians(),
        eccentricity_squared,
        projection.semi_major,
    );
    let easting = projection.false_easting
        + projection.scale
            * radius
            * (series_term
                + (1.0 - tangent_squared + curvature) * series_term.powi(3) / 6.0
                + (5.0 - 18.0 * tangent_squared
                    + tangent_squared * tangent_squared
                    + 72.0 * curvature
                    - 58.0 * second_eccentricity_squared)
                    * series_term.powi(5)
                    / 120.0);
    let northing = projection.false_northing
        + projection.scale
            * (meridian - origin
                + radius
                    * tangent
                    * (series_term * series_term / 2.0
                        + (5.0 - tangent_squared + 9.0 * curvature + 4.0 * curvature * curvature)
                            * series_term.powi(4)
                            / 24.0
                        + (61.0 - 58.0 * tangent_squared
                            + tangent_squared * tangent_squared
                            + 600.0 * curvature
                            - 330.0 * second_eccentricity_squared)
                            * series_term.powi(6)
                            / 720.0));
    if easting.is_finite() && northing.is_finite() {
        Ok(Coordinate {
            x: easting,
            y: northing,
            z: coordinate.z,
        })
    } else {
        Err(CrsError::CoordinateOutsideDomain)
    }
}

fn transverse_mercator_inverse(
    coordinate: Coordinate,
    projection: TransverseMercator,
) -> Result<Coordinate, CrsError> {
    let eccentricity_squared = projection.flattening * (2.0 - projection.flattening);
    let second_eccentricity_squared = eccentricity_squared / (1.0 - eccentricity_squared);
    let origin = meridian_arc(
        projection.latitude_origin.to_radians(),
        eccentricity_squared,
        projection.semi_major,
    );
    let meridian = origin + (coordinate.y - projection.false_northing) / projection.scale;
    let e1 =
        (1.0 - (1.0 - eccentricity_squared).sqrt()) / (1.0 + (1.0 - eccentricity_squared).sqrt());
    let mu = meridian
        / (projection.semi_major
            * (1.0
                - eccentricity_squared / 4.0
                - 3.0 * eccentricity_squared.powi(2) / 64.0
                - 5.0 * eccentricity_squared.powi(3) / 256.0));
    let mut footpoint = mu
        + (3.0 * e1 / 2.0 - 27.0 * e1.powi(3) / 32.0) * (2.0 * mu).sin()
        + (21.0 * e1.powi(2) / 16.0 - 55.0 * e1.powi(4) / 32.0) * (4.0 * mu).sin()
        + 151.0 * e1.powi(3) / 96.0 * (6.0 * mu).sin()
        + 1097.0 * e1.powi(4) / 512.0 * (8.0 * mu).sin();
    // Refine the series seed against the meridian integral. The e^6-only
    // seed otherwise leaves a systematic sub-millimetre northing error.
    for _ in 0..2 {
        let radius = projection.semi_major * (1.0 - eccentricity_squared)
            / (1.0 - eccentricity_squared * footpoint.sin().powi(2)).powf(1.5);
        footpoint -= (meridian_arc(footpoint, eccentricity_squared, projection.semi_major)
            - meridian)
            / radius;
    }
    let sine = footpoint.sin();
    let cosine = footpoint.cos();
    let tangent = footpoint.tan();
    let c1 = second_eccentricity_squared * cosine * cosine;
    let t1 = tangent * tangent;
    let n1 = projection.semi_major / (1.0 - eccentricity_squared * sine * sine).sqrt();
    let r1 = projection.semi_major * (1.0 - eccentricity_squared)
        / (1.0 - eccentricity_squared * sine * sine).powf(1.5);
    let d = (coordinate.x - projection.false_easting) / (n1 * projection.scale);
    let latitude = footpoint
        - (n1 * tangent / r1)
            * (d * d / 2.0
                - (5.0 + 3.0 * t1 + 10.0 * c1 - 4.0 * c1 * c1 - 9.0 * second_eccentricity_squared)
                    * d.powi(4)
                    / 24.0
                + (61.0 + 90.0 * t1 + 298.0 * c1 + 45.0 * t1 * t1
                    - 252.0 * second_eccentricity_squared
                    - 3.0 * c1 * c1)
                    * d.powi(6)
                    / 720.0);
    let longitude = projection.longitude_origin.to_radians()
        + (d - (1.0 + 2.0 * t1 + c1) * d.powi(3) / 6.0
            + (5.0 - 2.0 * c1 + 28.0 * t1 - 3.0 * c1 * c1
                + 8.0 * second_eccentricity_squared
                + 24.0 * t1 * t1)
                * d.powi(5)
                / 120.0)
            / cosine;
    let result = Coordinate {
        x: longitude.to_degrees(),
        y: latitude.to_degrees(),
        z: coordinate.z,
    };
    if result.x.is_finite()
        && result.y.is_finite()
        && (-180.0..=180.0).contains(&result.x)
        && (-90.0..=90.0).contains(&result.y)
    {
        Ok(result)
    } else {
        Err(CrsError::CoordinateOutsideDomain)
    }
}

fn meridian_arc(latitude: f64, e: f64, semi_major: f64) -> f64 {
    // Fourier expansion of a(1-e) integral (1-e sin^2(phi))^(-3/2) dphi,
    // through e^6 (eccentricity^12), derived from the binomial series.
    let a0 = 1.0
        - e * (1.0 / 4.0
            + e * (3.0 / 64.0
                + e * (5.0 / 256.0
                    + e * (175.0 / 16_384.0 + e * (441.0 / 65_536.0 + e * 4851.0 / 1_048_576.0)))));
    let a2 = -e
        * (3.0 / 8.0
            + e * (3.0 / 32.0
                + e * (45.0 / 1024.0
                    + e * (105.0 / 4096.0 + e * (2205.0 / 131_072.0 + e * 6237.0 / 524_288.0)))));
    let a4 = e.powi(2)
        * (15.0 / 256.0
            + e * (45.0 / 1024.0
                + e * (525.0 / 16_384.0 + e * (1575.0 / 65_536.0 + e * 155_925.0 / 8_388_608.0))));
    let a6 = -e.powi(3)
        * (35.0 / 3072.0
            + e * (175.0 / 12_288.0 + e * (3675.0 / 262_144.0 + e * 13_475.0 / 1_048_576.0)));
    let a8 =
        e.powi(4) * (315.0 / 131_072.0 + e * (2205.0 / 524_288.0 + e * 43_659.0 / 8_388_608.0));
    let a10 = -e.powi(5) * (693.0 / 1_310_720.0 + e * 6237.0 / 5_242_880.0);
    let a12 = e.powi(6) * 1001.0 / 8_388_608.0;
    semi_major
        * (a0 * latitude
            + a2 * (2.0 * latitude).sin()
            + a4 * (4.0 * latitude).sin()
            + a6 * (6.0 * latitude).sin()
            + a8 * (8.0 * latitude).sin()
            + a10 * (10.0 * latitude).sin()
            + a12 * (12.0 * latitude).sin())
}

#[derive(Debug, Clone, Copy, Error, PartialEq, Eq)]
pub enum CrsError {
    #[error("CRS identifier is invalid or unsupported")]
    InvalidIdentifier,
    #[error("CRS transform pair is unsupported")]
    UnsupportedTransform,
    #[error("coordinate is outside the CRS transform domain")]
    CoordinateOutsideDomain,
    #[error("coordinate is not finite")]
    NonFiniteCoordinate,
    #[error("coordinate count exceeds the configured transform limit")]
    CoordinateLimitExceeded,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sf_sample_projected_vertices_match_reference_below_ten_micrometres() {
        for (input, expected) in [
            (
                (591_502.95, 4_925_258.5),
                (-11_560_514.946_982_15, 5_539_516.791_084_69),
            ),
            (
                (590_662.07, 4_925_787.39),
                (-11_561_681.399_097_23, 5_540_276.056_314_91),
            ),
            (
                (589_489.75, 4_924_121.76),
                (-11_563_354.219_204_5, 5_537_959.979_160_72),
            ),
            (
                (591_732.227_973_44, 4_920_183.458_326_11),
                (-11_560_294.142_128_29, 5_532_388.394_709_66),
            ),
            (
                (592_705.944_961_5, 4_921_320.699_353_21),
                (-11_558_909.904_841_92, 5_533_964.913_441_95),
            ),
        ] {
            let actual = transform_coordinates(
                &[Coordinate::xy(input.0, input.1)],
                CrsId::Epsg(26713),
                CrsId::Epsg(3857),
                TransformLimits::default(),
            )
            .unwrap()[0];
            assert!(
                (actual.x - expected.0).abs() < 0.00001 && (actual.y - expected.1).abs() < 0.00001,
                "{input:?}: {actual:?} vs {expected:?}"
            );
        }
    }

    #[test]
    fn normalizes_supported_identifier_forms() {
        for identifier in [
            "EPSG:4326",
            "urn:ogc:def:crs:EPSG::4326",
            "http://www.opengis.net/def/crs/EPSG/0/4326",
        ] {
            assert_eq!(identifier.parse(), Ok(CrsId::Epsg(4326)));
        }
        assert_eq!("CRS:84".parse(), Ok(CrsId::Crs84));
        assert_eq!("EPSG:0".parse::<CrsId>(), Err(CrsError::InvalidIdentifier));
    }

    #[test]
    fn exposes_units_for_every_core_profile() {
        assert_eq!(
            CrsId::Epsg(4326).coordinate_unit(),
            Some(CoordinateUnit::Degree)
        );
        assert_eq!(CrsId::Crs84.coordinate_unit(), Some(CoordinateUnit::Degree));
        for code in [3857, 5179, 5186, 26713, 32615, 32633] {
            assert_eq!(
                CrsId::Epsg(code).coordinate_unit(),
                Some(CoordinateUnit::Metre)
            );
        }
        assert_eq!(CrsId::Epsg(999_999).coordinate_unit(), None);
    }

    #[test]
    fn applies_protocol_version_axis_order_without_changing_crs84() {
        assert_eq!(
            axis_order(
                OgcProtocol::Wms,
                ProtocolVersion(1, 1, 1),
                CrsId::Epsg(4326)
            ),
            AxisOrder::EastNorth
        );
        assert_eq!(
            axis_order(
                OgcProtocol::Wms,
                ProtocolVersion(1, 3, 0),
                CrsId::Epsg(4326)
            ),
            AxisOrder::NorthEast
        );
        assert_eq!(
            axis_order(OgcProtocol::Wfs, ProtocolVersion(2, 0, 0), CrsId::Crs84),
            AxisOrder::EastNorth
        );
        assert_eq!(
            AxisOrder::NorthEast.decode(37.0, 127.0),
            Coordinate::xy(127.0, 37.0)
        );
    }

    #[test]
    fn web_mercator_round_trip_stays_within_tolerance_and_preserves_z() {
        let original = Coordinate {
            x: 127.0,
            y: 37.0,
            z: Some(12.0),
        };
        let projected = transform_coordinates(
            &[original],
            CrsId::Epsg(4326),
            CrsId::Epsg(3857),
            TransformLimits::default(),
        )
        .unwrap();
        let restored = transform_coordinates(
            &projected,
            CrsId::Epsg(3857),
            CrsId::Epsg(4326),
            TransformLimits::default(),
        )
        .unwrap()[0];
        assert!((restored.x - original.x).abs() < 1.0e-9);
        assert!((restored.y - original.y).abs() < 1.0e-9);
        assert_eq!(restored.z, original.z);
    }

    #[test]
    fn web_mercator_and_transverse_mercator_transform_through_geographic_space() {
        let geographic = Coordinate::xy(-105.0, 40.0);
        let web_mercator = transform_coordinates(
            &[geographic],
            CrsId::Epsg(4326),
            CrsId::Epsg(3857),
            TransformLimits::default(),
        )
        .unwrap()[0];
        let transverse = transform_coordinates(
            &[web_mercator],
            CrsId::Epsg(3857),
            CrsId::Epsg(26713),
            TransformLimits::default(),
        )
        .unwrap()[0];
        let restored = transform_coordinates(
            &[transverse],
            CrsId::Epsg(26713),
            CrsId::Epsg(3857),
            TransformLimits::default(),
        )
        .unwrap()[0];

        assert!((restored.x - web_mercator.x).abs() < 1.0e-4);
        assert!((restored.y - web_mercator.y).abs() < 1.0e-4);
        assert!(supports_transform(CrsId::Epsg(3857), CrsId::Epsg(26713)));
        assert!(supports_transform(CrsId::Epsg(26713), CrsId::Epsg(3857)));
    }

    #[test]
    fn korean_epsg_profiles_match_origins_axes_and_round_trip() {
        let fixtures = [
            (5179, 127.5, 38.0, 1_000_000.0, 2_000_000.0),
            (5186, 127.0, 38.0, 200_000.0, 600_000.0),
        ];
        for (code, longitude, latitude, easting, northing) in fixtures {
            let projected = transform_coordinates(
                &[Coordinate {
                    x: longitude,
                    y: latitude,
                    z: Some(7.0),
                }],
                CrsId::Epsg(4326),
                CrsId::Epsg(code),
                TransformLimits::default(),
            )
            .unwrap()[0];
            assert!((projected.x - easting).abs() < 1.0e-6);
            assert!((projected.y - northing).abs() < 1.0e-6);
            assert_eq!(projected.z, Some(7.0));
            assert_eq!(
                CrsId::Epsg(code).authority_axis_order(),
                AxisOrder::NorthEast
            );

            let original = Coordinate::xy(126.978, 37.5665);
            let projected = transform_coordinates(
                &[original],
                CrsId::Epsg(4326),
                CrsId::Epsg(code),
                TransformLimits::default(),
            )
            .unwrap();
            let restored = transform_coordinates(
                &projected,
                CrsId::Epsg(code),
                CrsId::Epsg(4326),
                TransformLimits::default(),
            )
            .unwrap()[0];
            assert!((restored.x - original.x).abs() < 1.0e-8);
            assert!((restored.y - original.y).abs() < 1.0e-8);
        }

        let source = Coordinate::xy(126.978, 37.5665);
        let unified = transform_coordinates(
            &[source],
            CrsId::Epsg(4326),
            CrsId::Epsg(5179),
            TransformLimits::default(),
        )
        .unwrap();
        let central = transform_coordinates(
            &unified,
            CrsId::Epsg(5179),
            CrsId::Epsg(5186),
            TransformLimits::default(),
        )
        .unwrap();
        let restored = transform_coordinates(
            &central,
            CrsId::Epsg(5186),
            CrsId::Epsg(4326),
            TransformLimits::default(),
        )
        .unwrap()[0];
        assert!((restored.x - source.x).abs() < 1.0e-8);
        assert!((restored.y - source.y).abs() < 1.0e-8);
    }

    #[test]
    fn cite_utm_profiles_match_origins_and_round_trip() {
        for (code, longitude) in [(26713, -105.0), (32615, -93.0), (32633, 15.0)] {
            let projected = transverse_mercator_forward(
                Coordinate::xy(longitude, 0.0),
                projection(CrsId::Epsg(code)).unwrap(),
            )
            .unwrap();
            assert!((projected.x - 500_000.0).abs() < 1.0e-6);
            assert!(projected.y.abs() < 1.0e-6);

            let original = Coordinate::xy(longitude + 0.25, 40.0);
            let projected = transform_coordinates(
                &[original],
                CrsId::Epsg(4326),
                CrsId::Epsg(code),
                TransformLimits::default(),
            )
            .unwrap();
            let restored = transform_coordinates(
                &projected,
                CrsId::Epsg(code),
                CrsId::Epsg(4326),
                TransformLimits::default(),
            )
            .unwrap()[0];
            assert!((restored.x - original.x).abs() < 1.0e-8);
            assert!((restored.y - original.y).abs() < 1.0e-8);
        }
    }

    #[test]
    fn nad27_utm_uses_clarke1866_like_geoserver_sample() {
        let point = transform_coordinates(
            &[Coordinate::xy(593_493.0, 4_914_730.0)],
            CrsId::Epsg(26713),
            CrsId::Epsg(4326),
            TransformLimits { max_coordinates: 1 },
        )
        .unwrap()[0];
        assert!(
            (point.x - -103.826_753_061_113_37).abs() < 1.0e-9,
            "{point:?}"
        );
        assert!(
            (point.y - 44.381_713_138_224_83).abs() < 1.0e-9,
            "{point:?}"
        );
        let projected = transform_coordinates(
            &[point],
            CrsId::Epsg(4326),
            CrsId::Epsg(3857),
            TransformLimits::default(),
        )
        .unwrap()[0];
        assert!(
            (projected.y - 5_524_704.448_543_961).abs() < 0.001,
            "{projected:?}"
        );
    }

    #[test]
    fn raster_cell_sampling_matches_authority_inverse_and_preserves_edit_transform() {
        let mut point = Coordinate::xy(
            -11_562_876.515_046_77 + 34.5 / 320.0 * 26_903.652_701_586_485,
            5_543_397.104_921_527 - 51.5 / 240.0 * 20_487.754_427_726_38,
        );
        point.z = Some(25.0);
        let source = CrsId::Epsg(3857);
        let target = CrsId::Epsg(26713);
        let limits = TransformLimits { max_coordinates: 1 };
        let actual =
            transform_coordinates_for_raster_sampling(&[point], source, target, limits).unwrap()[0];
        assert!(
            (actual.x - 591_893.203_334_191_9).abs() < 0.001,
            "{actual:?}"
        );
        assert!(
            (actual.y - 4_924_896.533_515_225).abs() < 0.001,
            "{actual:?}"
        );
        assert_eq!(actual.z, Some(25.0));
        let editing = transform_coordinates(&[point], source, target, limits).unwrap()[0];
        let restored = transform_coordinates(&[editing], target, source, limits).unwrap()[0];
        assert!(
            (restored.x - point.x).abs() < 0.0001,
            "{restored:?} vs {point:?}"
        );
        assert!(
            (restored.y - point.y).abs() < 0.0001,
            "{restored:?} vs {point:?}"
        );
        assert_eq!(editing.z, point.z);
        assert!(
            transform_coordinates_for_raster_sampling(
                &[point],
                source,
                target,
                TransformLimits { max_coordinates: 0 }
            )
            .is_err()
        );
        assert!(
            transform_coordinates_for_raster_sampling(
                &[Coordinate::xy(f64::NAN, 0.0)],
                source,
                target,
                limits
            )
            .is_err()
        );
    }

    #[test]
    fn rejects_domain_non_finite_unsupported_and_limit_errors() {
        let transform = |coordinate, source, target| {
            transform_coordinates(&[coordinate], source, target, TransformLimits::default())
        };
        assert_eq!(
            transform(
                Coordinate::xy(181.0, 0.0),
                CrsId::Epsg(4326),
                CrsId::Epsg(3857)
            ),
            Err(CrsError::CoordinateOutsideDomain)
        );
        assert_eq!(
            transform(
                Coordinate::xy(f64::NAN, 0.0),
                CrsId::Epsg(4326),
                CrsId::Epsg(3857)
            ),
            Err(CrsError::NonFiniteCoordinate)
        );
        assert_eq!(
            transform(
                Coordinate::xy(0.0, 0.0),
                CrsId::Epsg(32652),
                CrsId::Epsg(3857)
            ),
            Err(CrsError::UnsupportedTransform)
        );
        assert_eq!(
            transform_coordinates(
                &[Coordinate::xy(0.0, 0.0)],
                CrsId::Epsg(4326),
                CrsId::Epsg(3857),
                TransformLimits { max_coordinates: 0 }
            ),
            Err(CrsError::CoordinateLimitExceeded)
        );
    }

    #[test]
    fn transforms_nested_geometry_without_changing_structure() {
        let geometry = Geometry::GeometryCollection(vec![
            Geometry::Point(Some(Coordinate::xy(127.0, 37.0))),
            Geometry::MultiLineString(vec![vec![
                Coordinate::xy(127.0, 37.0),
                Coordinate::xy(128.0, 38.0),
            ]]),
        ]);
        let transformed = transform_geometry(
            &geometry,
            CrsId::Epsg(4326),
            CrsId::Epsg(3857),
            TransformLimits::default(),
        )
        .unwrap();
        assert_eq!(transformed.coordinate_count(), 3);
        assert!(matches!(
            transformed,
            Geometry::GeometryCollection(ref values)
                if matches!(values.as_slice(), [Geometry::Point(Some(_)), Geometry::MultiLineString(_)])
        ));
        assert!(supports_transform(CrsId::Epsg(4326), CrsId::Epsg(3857)));
        assert!(!supports_transform(CrsId::Epsg(32652), CrsId::Epsg(3857)));
        assert_eq!(
            transform_geometry(
                &geometry,
                CrsId::Epsg(4326),
                CrsId::Epsg(3857),
                TransformLimits { max_coordinates: 2 },
            ),
            Err(CrsError::CoordinateLimitExceeded)
        );
    }
}

#[cfg(test)]
mod gml_axis_tests {
    use super::*;

    #[test]
    fn gml_axis_identifiers_keep_short_xy_and_authority_order_distinct() {
        for name in [
            "urn:ogc:def:crs:EPSG::4326",
            "urn:ogc:def:crs:EPSG:6.11:4326",
            "urn:x-ogc:def:crs:EPSG:4326",
            "urn:x-ogc:def:crs:EPSG:6.11:4326",
            "http://www.opengis.net/def/crs/EPSG/0/4326",
        ] {
            assert_eq!(
                parse_gml_crs(name),
                Ok((CrsId::Epsg(4326), AxisOrder::NorthEast))
            );
        }
        for name in ["EPSG:4326", " epsg:4326 "] {
            assert_eq!(
                parse_gml_crs(name),
                Ok((CrsId::Epsg(4326), AxisOrder::EastNorth))
            );
        }
        for name in [
            "CRS:84",
            "urn:ogc:def:crs:OGC:1.3:CRS84",
            "urn:x-ogc:def:crs:OGC:1.3:CRS84",
            "http://www.opengis.net/def/crs/OGC/1.3/CRS84",
            "http://www.opengis.net/gml/srs/ogc.xml#84",
        ] {
            assert_eq!(
                parse_gml_crs(name),
                Ok((CrsId::Crs84, AxisOrder::EastNorth))
            );
        }
        let legacy = "http://www.opengis.net/gml/srs/epsg.xml#4326";
        assert_eq!(
            parse_ogc_crs(legacy),
            Ok((CrsId::Epsg(4326), AxisOrder::NorthEast))
        );
        assert_eq!(
            parse_gml_crs(legacy),
            Ok((CrsId::Epsg(4326), AxisOrder::EastNorth))
        );
        assert_eq!(
            parse_gml_crs("urn:ogc:def:crs:EPSG::3857"),
            Ok((CrsId::Epsg(3857), AxisOrder::EastNorth))
        );
        for name in [
            "urn:x-ogc:def:crs:EPSG:0",
            "urn:ogc:def:crs:EPSG:x:4326",
            "urn:x-ogc:def:crs:EPSG:4326/evil",
            "https://example.invalid/4326",
        ] {
            assert!(parse_gml_crs(name).is_err());
        }
    }
}
