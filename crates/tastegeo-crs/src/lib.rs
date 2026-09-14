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
        }
    }

    #[must_use]
    pub const fn authority_axis_order(self) -> AxisOrder {
        match self {
            Self::Epsg(4326 | 5179 | 5186) => AxisOrder::NorthEast,
            Self::Epsg(_) | Self::Crs84 => AxisOrder::EastNorth,
        }
    }

    #[must_use]
    pub const fn coordinate_unit(self) -> Option<CoordinateUnit> {
        match self {
            Self::Epsg(4326) | Self::Crs84 => Some(CoordinateUnit::Degree),
            Self::Epsg(3857 | 5179 | 5186 | 26713 | 32615 | 32633) => Some(CoordinateUnit::Metre),
            Self::Epsg(_) => None,
        }
    }
}

impl FromStr for CrsId {
    type Err = CrsError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let input = input.trim();
        if input.eq_ignore_ascii_case("CRS:84")
            || input.eq_ignore_ascii_case("urn:ogc:def:crs:OGC:1.3:CRS84")
        {
            return Ok(Self::Crs84);
        }
        if let Some(code) = strip_ascii_prefix(input, "EPSG:") {
            return parse_epsg(code);
        }
        if let Some(code) = strip_ascii_prefix(input, "urn:ogc:def:crs:EPSG::") {
            return parse_epsg(code);
        }
        if let Some(code) = strip_ascii_prefix(input, "http://www.opengis.net/def/crs/EPSG/0/") {
            return parse_epsg(code);
        }
        Err(CrsError::InvalidIdentifier)
    }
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
    Ok(CrsId::Epsg(code))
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
    latitude_origin: f64,
    longitude_origin: f64,
    scale: f64,
    false_easting: f64,
    false_northing: f64,
}

fn projection(crs: CrsId) -> Result<TransverseMercator, CrsError> {
    match crs {
        CrsId::Epsg(5179) => Ok(TransverseMercator {
            latitude_origin: 38.0,
            longitude_origin: 127.5,
            scale: 0.9996,
            false_easting: 1_000_000.0,
            false_northing: 2_000_000.0,
        }),
        CrsId::Epsg(5186) => Ok(TransverseMercator {
            latitude_origin: 38.0,
            longitude_origin: 127.0,
            scale: 1.0,
            false_easting: 200_000.0,
            false_northing: 600_000.0,
        }),
        CrsId::Epsg(26713) => Ok(TransverseMercator {
            latitude_origin: 0.0,
            longitude_origin: -105.0,
            scale: 0.9996,
            false_easting: 500_000.0,
            false_northing: 0.0,
        }),
        CrsId::Epsg(32615 | 32633) => Ok(TransverseMercator {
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

const GRS80_A: f64 = 6_378_137.0;
const GRS80_F: f64 = 1.0 / 298.257_222_101;

fn transverse_mercator_forward(
    coordinate: Coordinate,
    projection: TransverseMercator,
) -> Result<Coordinate, CrsError> {
    if !(-180.0..=180.0).contains(&coordinate.x) || !(-90.0..=90.0).contains(&coordinate.y) {
        return Err(CrsError::CoordinateOutsideDomain);
    }
    let eccentricity_squared = GRS80_F * (2.0 - GRS80_F);
    let second_eccentricity_squared = eccentricity_squared / (1.0 - eccentricity_squared);
    let latitude = coordinate.y.to_radians();
    let longitude_delta = (coordinate.x - projection.longitude_origin).to_radians();
    let sine = latitude.sin();
    let cosine = latitude.cos();
    let tangent = latitude.tan();
    let radius = GRS80_A / (1.0 - eccentricity_squared * sine * sine).sqrt();
    let tangent_squared = tangent * tangent;
    let curvature = second_eccentricity_squared * cosine * cosine;
    let series_term = longitude_delta * cosine;
    let meridian = meridian_arc(latitude, eccentricity_squared);
    let origin = meridian_arc(
        projection.latitude_origin.to_radians(),
        eccentricity_squared,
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
    let eccentricity_squared = GRS80_F * (2.0 - GRS80_F);
    let second_eccentricity_squared = eccentricity_squared / (1.0 - eccentricity_squared);
    let origin = meridian_arc(
        projection.latitude_origin.to_radians(),
        eccentricity_squared,
    );
    let meridian = origin + (coordinate.y - projection.false_northing) / projection.scale;
    let e1 =
        (1.0 - (1.0 - eccentricity_squared).sqrt()) / (1.0 + (1.0 - eccentricity_squared).sqrt());
    let mu = meridian
        / (GRS80_A
            * (1.0
                - eccentricity_squared / 4.0
                - 3.0 * eccentricity_squared.powi(2) / 64.0
                - 5.0 * eccentricity_squared.powi(3) / 256.0));
    let footpoint = mu
        + (3.0 * e1 / 2.0 - 27.0 * e1.powi(3) / 32.0) * (2.0 * mu).sin()
        + (21.0 * e1.powi(2) / 16.0 - 55.0 * e1.powi(4) / 32.0) * (4.0 * mu).sin()
        + 151.0 * e1.powi(3) / 96.0 * (6.0 * mu).sin()
        + 1097.0 * e1.powi(4) / 512.0 * (8.0 * mu).sin();
    let sine = footpoint.sin();
    let cosine = footpoint.cos();
    let tangent = footpoint.tan();
    let c1 = second_eccentricity_squared * cosine * cosine;
    let t1 = tangent * tangent;
    let n1 = GRS80_A / (1.0 - eccentricity_squared * sine * sine).sqrt();
    let r1 = GRS80_A * (1.0 - eccentricity_squared)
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

fn meridian_arc(latitude: f64, eccentricity_squared: f64) -> f64 {
    GRS80_A
        * ((1.0
            - eccentricity_squared / 4.0
            - 3.0 * eccentricity_squared.powi(2) / 64.0
            - 5.0 * eccentricity_squared.powi(3) / 256.0)
            * latitude
            - (3.0 * eccentricity_squared / 8.0
                + 3.0 * eccentricity_squared.powi(2) / 32.0
                + 45.0 * eccentricity_squared.powi(3) / 1024.0)
                * (2.0 * latitude).sin()
            + (15.0 * eccentricity_squared.powi(2) / 256.0
                + 45.0 * eccentricity_squared.powi(3) / 1024.0)
                * (4.0 * latitude).sin()
            - 35.0 * eccentricity_squared.powi(3) / 3072.0 * (6.0 * latitude).sin())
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
            let projected = transform_coordinates(
                &[Coordinate::xy(longitude, 0.0)],
                CrsId::Epsg(4326),
                CrsId::Epsg(code),
                TransformLimits::default(),
            )
            .unwrap()[0];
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
