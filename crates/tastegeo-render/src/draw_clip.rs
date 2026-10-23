//! Bounded rectangular clipping before style painting and dash generation.
use super::{Coordinate, Envelope, Geometry};

fn code(p: Coordinate, bounds: Envelope) -> u8 {
    u8::from(p.x < bounds.min_x)
        | (u8::from(p.x > bounds.max_x) << 1)
        | (u8::from(p.y < bounds.min_y) << 2)
        | (u8::from(p.y > bounds.max_y) << 3)
}

fn segment(
    mut start: Coordinate,
    mut end: Coordinate,
    bounds: Envelope,
) -> Option<(Coordinate, Coordinate)> {
    // Cohen-Sutherland needs at most two cuts at each endpoint of start segment.
    for _ in 0..8 {
        let (first, last) = (code(start, bounds), code(end, bounds));
        if first | last == 0 {
            return Some((start, end));
        }
        if first & last != 0 {
            return None;
        }
        let outside = if first != 0 { first } else { last };
        let (fraction, x, y) = if outside & 8 != 0 {
            let fraction = (bounds.max_y - start.y) / (end.y - start.y);
            (
                fraction,
                start.x + (end.x - start.x) * fraction,
                bounds.max_y,
            )
        } else if outside & 4 != 0 {
            let fraction = (bounds.min_y - start.y) / (end.y - start.y);
            (
                fraction,
                start.x + (end.x - start.x) * fraction,
                bounds.min_y,
            )
        } else {
            let x = if outside & 2 != 0 {
                bounds.max_x
            } else {
                bounds.min_x
            };
            let fraction = (x - start.x) / (end.x - start.x);
            (fraction, x, start.y + (end.y - start.y) * fraction)
        };
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        let intersection = Coordinate {
            x,
            y,
            z: start
                .z
                .zip(end.z)
                .map(|(start, end)| start + (end - start) * fraction),
        };
        if first != 0 {
            start = intersection;
        } else {
            end = intersection;
        }
    }
    None
}

fn line(points: &[Coordinate], bounds: Envelope) -> Geometry {
    let mut parts = Vec::new();
    let mut current = Vec::new();
    for pair in points.windows(2) {
        if let Some((a, b)) = segment(pair[0], pair[1], bounds) {
            if current.last() != Some(&a) {
                if current.len() > 1 {
                    parts.push(Geometry::LineString(std::mem::take(&mut current)));
                }
                current.push(a);
            }
            current.push(b);
        } else if current.len() > 1 {
            parts.push(Geometry::LineString(std::mem::take(&mut current)));
        }
    }
    if current.len() > 1 {
        parts.push(Geometry::LineString(current));
    }
    // A clipped cyclic line can have its final and initial fragments meet at
    // the original start vertex. Keep that vertex inside one path, rather
    // than introducing two caps (and a dash restart) there.
    if points.len() > 2 && points.first() == points.last() && parts.len() > 1 {
        let Geometry::LineString(first) = &parts[0] else {
            unreachable!()
        };
        let Geometry::LineString(last) = parts.last().unwrap() else {
            unreachable!()
        };
        if last.last() == first.first() {
            let Geometry::LineString(first) = parts.remove(0) else {
                unreachable!()
            };
            let Geometry::LineString(mut last) = parts.pop().unwrap() else {
                unreachable!()
            };
            last.extend(first.into_iter().skip(1));
            parts.insert(0, Geometry::LineString(last));
        }
    }
    assemble(parts)
}

fn ring(points: &[Coordinate], bounds: Envelope) -> Vec<Coordinate> {
    let mut result = points.to_vec();
    for side in 0..4 {
        let axis = side / 2;
        let boundary = [bounds.min_x, bounds.max_x, bounds.min_y, bounds.max_y][side];
        let ordinate = |p: Coordinate| if axis == 0 { p.x } else { p.y };
        let inside = |p| {
            if side % 2 == 0 {
                ordinate(p) >= boundary
            } else {
                ordinate(p) <= boundary
            }
        };
        let mut output = Vec::new();
        for pair in result.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if inside(a) != inside(b) {
                let t = (boundary - ordinate(a)) / (ordinate(b) - ordinate(a));
                output.push(Coordinate {
                    x: if axis == 0 {
                        boundary
                    } else {
                        a.x + (b.x - a.x) * t
                    },
                    y: if axis == 1 {
                        boundary
                    } else {
                        a.y + (b.y - a.y) * t
                    },
                    z: a.z.zip(b.z).map(|(a, b)| a + (b - a) * t),
                });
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

fn assemble(mut parts: Vec<Geometry>) -> Geometry {
    parts.retain(|part| part.envelope().is_some());
    if parts.len() == 1 {
        return parts
            .pop()
            .unwrap_or(Geometry::GeometryCollection(Vec::new()));
    }
    if parts
        .iter()
        .all(|part| matches!(part, Geometry::Polygon(_)))
    {
        Geometry::MultiPolygon(
            parts
                .into_iter()
                .filter_map(|part| {
                    if let Geometry::Polygon(rings) = part {
                        Some(rings)
                    } else {
                        None
                    }
                })
                .collect(),
        )
    } else if parts
        .iter()
        .all(|part| matches!(part, Geometry::LineString(_)))
    {
        Geometry::MultiLineString(
            parts
                .into_iter()
                .filter_map(|part| {
                    if let Geometry::LineString(line) = part {
                        Some(line)
                    } else {
                        None
                    }
                })
                .collect(),
        )
    } else if parts.iter().all(|part| matches!(part, Geometry::Point(_))) {
        Geometry::MultiPoint(
            parts
                .into_iter()
                .filter_map(|part| {
                    if let Geometry::Point(point) = part {
                        Some(point)
                    } else {
                        None
                    }
                })
                .collect(),
        )
    } else {
        Geometry::GeometryCollection(parts)
    }
}

pub(super) fn clip(geometry: &Geometry, bounds: Envelope) -> Geometry {
    let Some(envelope) = geometry.envelope() else {
        return Geometry::GeometryCollection(Vec::new());
    };
    if envelope.min_x >= bounds.min_x
        && envelope.max_x <= bounds.max_x
        && envelope.min_y >= bounds.min_y
        && envelope.max_y <= bounds.max_y
    {
        return geometry.clone();
    }
    if envelope.max_x < bounds.min_x
        || envelope.min_x > bounds.max_x
        || envelope.max_y < bounds.min_y
        || envelope.min_y > bounds.max_y
    {
        return Geometry::GeometryCollection(Vec::new());
    }
    match geometry {
        Geometry::LineString(points) => line(points, bounds),
        Geometry::Polygon(rings) => {
            let Some(exterior) = rings.first() else {
                return Geometry::Polygon(Vec::new());
            };
            let exterior = ring(exterior, bounds);
            if exterior.is_empty() {
                return Geometry::Polygon(Vec::new());
            }
            let mut output = vec![exterior];
            output.extend(
                rings[1..]
                    .iter()
                    .map(|points| ring(points, bounds))
                    .filter(|ring| !ring.is_empty()),
            );
            Geometry::Polygon(output)
        }
        Geometry::MultiLineString(parts) => assemble(
            parts
                .iter()
                .map(|part| clip(&Geometry::LineString(part.clone()), bounds))
                .collect(),
        ),
        Geometry::MultiPolygon(parts) => assemble(
            parts
                .iter()
                .map(|part| clip(&Geometry::Polygon(part.clone()), bounds))
                .collect(),
        ),
        Geometry::MultiPoint(points) => assemble(
            points
                .iter()
                .map(|point| clip(&Geometry::Point(*point), bounds))
                .collect(),
        ),
        Geometry::GeometryCollection(parts) => {
            assemble(parts.iter().map(|part| clip(part, bounds)).collect())
        }
        Geometry::Point(_) => geometry.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clipped_cyclic_line_rejoins_at_original_start_without_new_caps() {
        let points = [
            (1., 1.),
            (3., 1.),
            (3., 3.),
            (-3., 3.),
            (-3., -3.),
            (1., -3.),
            (1., 1.),
        ]
        .map(|(x, y)| Coordinate::xy(x, y));
        let expected = Geometry::LineString(vec![
            Coordinate::xy(1., 0.),
            Coordinate::xy(1., 1.),
            Coordinate::xy(2., 1.),
        ]);
        assert_eq!(line(&points, Envelope::new(0., 0., 2., 2.)), expected);
        assert_eq!(
            line(&points, Envelope::new(-4., -4., 4., 4.)),
            Geometry::LineString(points.to_vec())
        );
    }
}
