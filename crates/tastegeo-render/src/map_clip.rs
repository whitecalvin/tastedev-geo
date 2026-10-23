//! Visualization-only clipping to the reference Mercator validity band.
use super::{Coordinate, Geometry};

const SOUTH: f64 = -85.0;
const NORTH: f64 = 85.0;

fn interpolate(a: Coordinate, b: Coordinate, t: f64, latitude: f64) -> Coordinate {
    Coordinate {
        x: a.x + (b.x - a.x) * t,
        y: latitude,
        z: a.z.zip(b.z).map(|(a, b)| a + (b - a) * t),
    }
}

fn segment(a: Coordinate, b: Coordinate) -> Option<(Coordinate, Coordinate)> {
    let dy = b.y - a.y;
    if dy == 0.0 {
        return (SOUTH..=NORTH).contains(&a.y).then_some((a, b));
    }
    let south = (SOUTH - a.y) / dy;
    let north = (NORTH - a.y) / dy;
    let first = south.min(north).max(0.0);
    let last = south.max(north).min(1.0);
    if first > last {
        return None;
    }
    Some((
        if first == 0.0 {
            a
        } else {
            interpolate(a, b, first, if dy > 0.0 { SOUTH } else { NORTH })
        },
        if last >= 1.0 {
            b
        } else {
            interpolate(a, b, last, if dy > 0.0 { NORTH } else { SOUTH })
        },
    ))
}

fn lines(points: &[Coordinate]) -> Vec<Vec<Coordinate>> {
    let mut output = Vec::new();
    let mut current = Vec::new();
    for pair in points.windows(2) {
        if let Some((a, b)) = segment(pair[0], pair[1]) {
            if current.last() != Some(&a) {
                if current.len() > 1 {
                    output.push(std::mem::take(&mut current));
                }
                current.push(a);
            }
            current.push(b);
        } else if current.len() > 1 {
            output.push(std::mem::take(&mut current));
        }
    }
    if current.len() > 1 {
        output.push(current);
    }
    output
}

fn ring(points: &[Coordinate]) -> Vec<Coordinate> {
    let mut result = points.to_vec();
    for (latitude, north) in [(SOUTH, false), (NORTH, true)] {
        let inside = |p: Coordinate| {
            if north {
                p.y <= latitude
            } else {
                p.y >= latitude
            }
        };
        if result.iter().copied().all(inside) {
            continue;
        }
        // Preserve the original first vertex when it survives clipping. Reader
        // generalization starts there, so rotating an unchanged ring alters it.
        let mut output = result
            .first()
            .copied()
            .filter(|p| inside(*p))
            .into_iter()
            .collect::<Vec<_>>();
        for pair in result.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if inside(a) != inside(b) {
                output.push(interpolate(a, b, (latitude - a.y) / (b.y - a.y), latitude));
            }
            if inside(b) {
                output.push(b);
            }
        }
        if output.first() != output.last()
            && let Some(&first) = output.first()
        {
            output.push(first);
        }
        result = output;
    }
    if result.len() < 4 {
        result.clear();
    }
    result
}

fn polygon(rings: &[Vec<Coordinate>]) -> Vec<Vec<Coordinate>> {
    let Some(exterior) = rings.first() else {
        return Vec::new();
    };
    let exterior = ring(exterior);
    if exterior.is_empty() {
        return Vec::new();
    }
    let mut output = vec![exterior];
    output.extend(
        rings[1..]
            .iter()
            .map(|points| ring(points))
            .filter(|ring| !ring.is_empty()),
    );
    output
}

fn polygon_parts(rings: &[Vec<Coordinate>]) -> Vec<Vec<Vec<Coordinate>>> {
    // A latitude cut can separate an exterior into disconnected components.
    // Keep those components separate before span generalization and painting.
    // Holes and opposite-winding cut chains retain the general ring clip path.
    let fallback = || {
        let clipped = polygon(rings);
        if clipped.is_empty() {
            Vec::new()
        } else {
            vec![clipped]
        }
    };
    let [exterior] = rings else {
        return fallback();
    };
    let mut parts = lines(exterior);
    if parts.len() > 1
        && parts.first().and_then(|part| part.first()) == exterior.first()
        && parts.last().and_then(|part| part.last()) == exterior.first()
    {
        let last = parts.pop().unwrap_or_default();
        parts[0].extend(last);
    }
    let area = |points: &[Coordinate]| {
        points
            .windows(2)
            .map(|pair| pair[0].x * pair[1].y - pair[0].y * pair[1].x)
            .sum::<f64>()
    };
    let direction = area(exterior).total_cmp(&0.0);
    for part in &mut parts {
        if part.first() != part.last()
            && let Some(&first) = part.first()
        {
            part.push(first);
        }
        if part.len() < 4 || area(part).total_cmp(&0.0) != direction {
            return fallback();
        }
    }
    parts
        .into_iter()
        .filter(|part| part.len() >= 4)
        .map(|part| vec![part])
        .collect()
}

fn clip_parts(geometry: &Geometry) -> Geometry {
    let inside = |point: &Coordinate| (SOUTH..=NORTH).contains(&point.y);
    match geometry {
        Geometry::Point(point) => Geometry::Point(point.filter(inside)),
        Geometry::MultiPoint(points) => Geometry::MultiPoint(
            points
                .iter()
                .filter_map(|p| p.filter(inside).map(Some))
                .collect(),
        ),
        Geometry::LineString(points) => {
            let mut parts = lines(points);
            if parts.len() <= 1 {
                Geometry::LineString(parts.pop().unwrap_or_default())
            } else {
                Geometry::MultiLineString(parts)
            }
        }
        Geometry::MultiLineString(parts) => {
            Geometry::MultiLineString(parts.iter().flat_map(|part| lines(part)).collect())
        }
        Geometry::Polygon(rings) => {
            let mut parts = polygon_parts(rings);
            if parts.len() <= 1 {
                Geometry::Polygon(parts.pop().unwrap_or_default())
            } else {
                Geometry::MultiPolygon(parts)
            }
        }
        Geometry::MultiPolygon(parts) => Geometry::MultiPolygon(
            parts
                .iter()
                .flat_map(|part| polygon_parts(part))
                .filter(|part| !part.is_empty())
                .collect(),
        ),
        Geometry::GeometryCollection(parts) => {
            Geometry::GeometryCollection(parts.iter().map(clip).collect())
        }
    }
}

/// A polygon overlay traces each resulting ring from the destination of its
/// first boundary edge. This also applies to untouched components of a
/// multipolygon when another component crosses the validity boundary. Keep
/// that origin before span generalization, which depends on the first vertex.
pub(super) fn clip(geometry: &Geometry) -> Geometry {
    let needs_overlay = geometry
        .envelope()
        .is_some_and(|bounds| bounds.min_y < SOUTH || bounds.max_y > NORTH);
    if !needs_overlay && matches!(geometry, Geometry::Polygon(_) | Geometry::MultiPolygon(_)) {
        return geometry.clone();
    }
    let mut clipped = clip_parts(geometry);
    if needs_overlay {
        let rotate = |ring: &mut Vec<Coordinate>| {
            if ring.len() > 3 && ring.first() == ring.last() {
                ring.remove(0);
                ring.push(ring[0]);
            }
        };
        match &mut clipped {
            Geometry::Polygon(rings) => rings.iter_mut().for_each(rotate),
            Geometry::MultiPolygon(parts) => parts.iter_mut().flatten().for_each(rotate),
            _ => {}
        }
    }
    clipped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latitude_cut_keeps_the_visible_interior_of_a_world_rectangle() {
        let original = Geometry::Polygon(vec![vec![
            Coordinate::xy(-180.0, -90.0),
            Coordinate::xy(-180.0, 90.0),
            Coordinate::xy(180.0, 90.0),
            Coordinate::xy(180.0, -90.0),
            Coordinate::xy(-180.0, -90.0),
        ]]);
        let clipped = clip(&original);
        assert_eq!(
            clipped.envelope(),
            Some(super::super::Envelope::new(-180.0, SOUTH, 180.0, NORTH))
        );
        assert!(clipped.coordinate_count() >= 4);
    }

    #[test]
    fn latitude_cut_matches_overlay_boundary_origins_for_all_polar_components() {
        let decode = |bytes: &[u8]| {
            tastegeo_geometry::from_wkb(bytes, super::super::GeometryLimits::default())
                .unwrap()
                .geometry
        };
        let original = decode(include_bytes!(
            "../../../resources/guides/render-parity-20261023/fixtures/antarctica-original.wkb"
        ));
        let expected = decode(include_bytes!(
            "../../../resources/guides/render-parity-20261023/fixtures/antarctica-preprocessed-ng.wkb"
        ));
        let actual = clip(&original);
        assert!(
            actual == expected,
            "polar component clipping must match reference topology and vertex order"
        );
    }

    #[test]
    fn polar_polygon_clipping_keeps_surviving_ring_origins() {
        let island = vec![
            Coordinate::xy(0.0, -70.0),
            Coordinate::xy(2.0, -70.0),
            Coordinate::xy(2.0, -71.0),
            Coordinate::xy(0.0, -70.0),
        ];
        assert_eq!(ring(&island), island);
        let crossing = vec![
            Coordinate::xy(0.0, -70.0),
            Coordinate::xy(2.0, -70.0),
            Coordinate::xy(2.0, -90.0),
            Coordinate::xy(0.0, -90.0),
            Coordinate::xy(0.0, -70.0),
        ];
        let clipped = ring(&crossing);
        assert_eq!(clipped.first(), crossing.first());
        assert_eq!(clipped.last(), crossing.first());
        assert!(clipped.iter().all(|point| point.y >= SOUTH));
    }

    #[test]
    fn polar_clipping_interpolates_crossings_and_separates_outside_excursions() {
        let input = Geometry::LineString(vec![
            Coordinate::xy(-10.0, -90.0),
            Coordinate::xy(10.0, -80.0),
            Coordinate::xy(20.0, -90.0),
            Coordinate::xy(30.0, -80.0),
        ]);
        assert_eq!(
            clip(&input),
            Geometry::MultiLineString(vec![
                vec![
                    Coordinate::xy(0.0, -85.0),
                    Coordinate::xy(10.0, -80.0),
                    Coordinate::xy(15.0, -85.0)
                ],
                vec![Coordinate::xy(25.0, -85.0), Coordinate::xy(30.0, -80.0)],
            ])
        );
        let input = Geometry::Polygon(vec![vec![
            Coordinate::xy(-10.0, 80.0),
            Coordinate::xy(10.0, 80.0),
            Coordinate::xy(10.0, 90.0),
            Coordinate::xy(-10.0, 90.0),
            Coordinate::xy(-10.0, 80.0),
        ]]);
        assert_eq!(
            clip(&input).envelope().unwrap(),
            super::super::Envelope::new(-10.0, 80.0, 10.0, 85.0)
        );
        assert_eq!(
            clip(&Geometry::Point(Some(Coordinate::xy(0.0, 90.0)))),
            Geometry::Point(None)
        );
    }
}
