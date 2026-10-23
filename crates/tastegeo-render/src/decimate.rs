//! `GeoTools`' default span generalization, applied before reprojection.
use super::{Coordinate, Geometry, GeometryLimits, RenderError, SimplifyLimits};

/// Retains the first/last vertex and vertices outside either axis span.
/// Unlike Douglas-Peucker, this preserves turns whose component displacement
/// exceeds the rendering span even when their perpendicular distance is small.
///
/// # Errors
/// Rejects non-finite spans, unsafe structures, and excess coordinates/work.
pub fn generalize_geometry(
    geometry: &Geometry,
    spans: [f64; 2],
    limits: SimplifyLimits,
) -> Result<Geometry, RenderError> {
    if spans.iter().any(|span| !span.is_finite() || *span < 0.0)
        || geometry.coordinate_count() > limits.max_coordinates
        || u64::try_from(geometry.coordinate_count()).unwrap_or(u64::MAX) > limits.max_operations
    {
        return Err(RenderError::Simplification);
    }
    let structure = GeometryLimits {
        max_coordinates: limits.max_coordinates,
        ..GeometryLimits::default()
    };
    geometry
        .validate_structure(structure)
        .map_err(|_| RenderError::Simplification)?;
    let result = generalize(geometry, spans);
    if result.validate_structure(structure).is_ok() {
        Ok(result)
    } else {
        Ok(geometry.clone())
    }
}

fn line(points: &[Coordinate], spans: [f64; 2], ring: bool) -> Vec<Coordinate> {
    if points.len() < 3 || spans == [0.0, 0.0] {
        return points.to_vec();
    }
    let mut result = vec![points[0]];
    let mut last = points[0];
    for &point in &points[1..points.len() - 1] {
        if (point.x - last.x).abs() > spans[0] || (point.y - last.y).abs() > spans[1] {
            result.push(point);
            last = point;
        }
    }
    if ring {
        while result.len() < 3 && result.len() < points.len() - 1 {
            result.push(points[result.len()]);
        }
    }
    result.push(points[points.len() - 1]);
    result
}

fn generalize(geometry: &Geometry, spans: [f64; 2]) -> Geometry {
    let closed = |points: &[Coordinate]| {
        points.len() > 1
            && points
                .first()
                .zip(points.last())
                .is_some_and(|(a, b)| (a.x - b.x).abs() < 1e-9 && (a.y - b.y).abs() < 1e-9)
    };
    let polygon =
        |rings: &Vec<Vec<Coordinate>>| rings.iter().map(|ring| line(ring, spans, true)).collect();
    match geometry {
        Geometry::LineString(points) => Geometry::LineString(line(points, spans, closed(points))),
        Geometry::Polygon(rings) => Geometry::Polygon(polygon(rings)),
        Geometry::MultiLineString(lines) => Geometry::MultiLineString(
            lines
                .iter()
                .map(|points| line(points, spans, closed(points)))
                .collect(),
        ),
        Geometry::MultiPolygon(polygons) => {
            Geometry::MultiPolygon(polygons.iter().map(polygon).collect())
        }
        Geometry::GeometryCollection(items) => {
            Geometry::GeometryCollection(items.iter().map(|item| generalize(item, spans)).collect())
        }
        _ => geometry.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clipped_polar_rings_keep_reference_span_generalization() {
        let decode = |b: &[u8]| {
            tastegeo_geometry::from_wkb(b, GeometryLimits::default())
                .unwrap()
                .geometry
        };
        let source = decode(include_bytes!(
            "../../../resources/guides/render-parity-20261023/fixtures/antarctica-preprocessed-ng.wkb"
        ));
        let expected = decode(include_bytes!(
            "../../../resources/guides/render-parity-20261023/fixtures/antarctica-generalized-ng.wkb"
        ));
        let actual = generalize_geometry(
            &source,
            [0.9, 0.127_314_350_839_776_57],
            SimplifyLimits {
                max_coordinates: 100_000,
                max_operations: 1_000_000,
            },
        )
        .unwrap();
        let (Geometry::MultiPolygon(a), Geometry::MultiPolygon(b)) = (&actual, &expected) else {
            panic!("expected polygon collections");
        };
        let different: Vec<_> = a
            .iter()
            .zip(b)
            .enumerate()
            .filter(|(_, (x, y))| x != y)
            .map(|(i, (x, y))| {
                (
                    i,
                    x[0].len(),
                    y[0].len(),
                    x[0].iter()
                        .zip(&y[0])
                        .filter(|(p, q)| p != q)
                        .take(2)
                        .collect::<Vec<_>>(),
                )
            })
            .collect();
        assert!(
            actual == expected,
            "{} differing parts {:?}",
            different.len(),
            different.iter().take(5).collect::<Vec<_>>()
        );
    }

    #[test]
    fn spans_retain_turns_and_closed_ring_endpoints() {
        let points = [(0.0, 0.0), (0.4, 0.4), (0.9, 0.1), (1.2, 0.1), (1.9, 0.0)]
            .map(|(x, y)| Coordinate::xy(x, y));
        assert_eq!(
            line(&points, [0.8, 0.8], false),
            vec![points[0], points[2], points[4]]
        );
        let ring = [points[0], points[1], points[2], points[0]];
        assert_eq!(line(&ring, [10.0, 10.0], true), ring);
        let shape = Geometry::LineString(points.to_vec());
        let limits = SimplifyLimits {
            max_coordinates: 100,
            max_operations: 1000,
        };
        assert!(generalize_geometry(&shape, [f64::NAN, 0.0], limits).is_err());
        assert!(
            generalize_geometry(
                &shape,
                [1.0, 1.0],
                SimplifyLimits {
                    max_operations: 1,
                    ..limits
                }
            )
            .is_err()
        );
    }
}
