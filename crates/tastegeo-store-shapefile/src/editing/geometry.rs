//! Encode typed geometry while leaving every untouched shape record byte-for-byte intact.
use super::super::{Coordinate, Geometry, GeometryLimits};
use std::io::Cursor;
use tastegeo_datastore_api::{StoreError, Value};
fn invalid<T>(_: T) -> StoreError {
    StoreError::InvalidFeature
}
// The enclosing geometry validation rejects non-finite input before conversion.
// GeoTools projects coordinates to the existing shape type: discard Z for XY,
// and use zero for absent Z in XYZ files. Measures remain explicitly unsupported.
fn xy(c: Coordinate) -> shapefile::Point {
    shapefile::Point::new(c.x, c.y)
}
fn xyz(c: Coordinate) -> shapefile::PointZ {
    shapefile::PointZ::new(c.x, c.y, c.z.unwrap_or(0.0), shapefile::NO_DATA)
}
fn lines(g: &Geometry) -> Result<Vec<Vec<Coordinate>>, StoreError> {
    match g {
        Geometry::LineString(v) => Ok(vec![v.clone()]),
        Geometry::MultiLineString(v) => Ok(v.clone()),
        _ => Err(StoreError::InvalidFeature),
    }
}
fn polygons(g: &Geometry) -> Result<Vec<Vec<Vec<Coordinate>>>, StoreError> {
    match g {
        Geometry::Polygon(v) => Ok(vec![v.clone()]),
        Geometry::MultiPolygon(v) => Ok(v.clone()),
        _ => Err(StoreError::InvalidFeature),
    }
}
fn encode<S: shapefile::record::EsriShape>(shape: &S) -> Result<Vec<u8>, StoreError> {
    let mut shp = Cursor::new(Vec::new());
    let mut shx = Cursor::new(Vec::new());
    {
        let mut writer = shapefile::ShapeWriter::with_shx(&mut shp, &mut shx);
        writer.write_shape(shape).map_err(invalid)?;
        writer.finalize().map_err(invalid)?;
    }
    shp.into_inner()
        .get(108..)
        .map(<[u8]>::to_vec)
        .ok_or(StoreError::InvalidFeature)
}
pub(super) fn bytes(value: &Value, kind: i32) -> Result<Vec<u8>, StoreError> {
    if matches!(value, Value::Null) {
        return Ok(0_i32.to_le_bytes().to_vec());
    }
    let Value::Geometry(g) = value else {
        return Err(StoreError::InvalidFeature);
    };
    g.validate(GeometryLimits::default()).map_err(invalid)?;
    if g.envelope().is_none() {
        return Ok(0_i32.to_le_bytes().to_vec());
    }
    match kind {
        1 => {
            if let Geometry::Point(Some(c)) = g {
                encode(&xy(*c))
            } else {
                Err(StoreError::InvalidFeature)
            }
        }
        11 => {
            if let Geometry::Point(Some(c)) = g {
                encode(&xyz(*c))
            } else {
                Err(StoreError::InvalidFeature)
            }
        }
        3 => {
            let parts = lines(g)?
                .into_iter()
                .map(|v| v.into_iter().map(xy).collect())
                .collect();
            encode(&shapefile::Polyline::with_parts(parts))
        }
        13 => {
            let parts = lines(g)?
                .into_iter()
                .map(|v| v.into_iter().map(xyz).collect())
                .collect();
            encode(&shapefile::PolylineZ::with_parts(parts))
        }
        5 => {
            let mut rings = Vec::new();
            for polygon in polygons(g)? {
                for (index, ring) in polygon.into_iter().enumerate() {
                    let points = ring.into_iter().map(xy).collect();
                    rings.push(if index == 0 {
                        shapefile::PolygonRing::Outer(points)
                    } else {
                        shapefile::PolygonRing::Inner(points)
                    });
                }
            }
            encode(&shapefile::Polygon::with_rings(rings))
        }
        15 => {
            let mut rings = Vec::new();
            for polygon in polygons(g)? {
                for (index, ring) in polygon.into_iter().enumerate() {
                    let points = ring.into_iter().map(xyz).collect();
                    rings.push(if index == 0 {
                        shapefile::PolygonRing::Outer(points)
                    } else {
                        shapefile::PolygonRing::Inner(points)
                    });
                }
            }
            encode(&shapefile::PolygonZ::with_rings(rings))
        }
        8 => {
            if let Geometry::MultiPoint(points) = g {
                encode(&shapefile::Multipoint::new(
                    points
                        .iter()
                        .map(|p| p.map(xy).ok_or(StoreError::InvalidFeature))
                        .collect::<Result<Vec<_>, _>>()?,
                ))
            } else {
                Err(StoreError::InvalidFeature)
            }
        }
        18 => {
            if let Geometry::MultiPoint(points) = g {
                encode(&shapefile::MultipointZ::new(
                    points
                        .iter()
                        .map(|p| p.map(xyz).ok_or(StoreError::InvalidFeature))
                        .collect::<Result<Vec<_>, _>>()?,
                ))
            } else {
                Err(StoreError::InvalidFeature)
            }
        }
        _ => Err(StoreError::InvalidFeature),
    }
}
