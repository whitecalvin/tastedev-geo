//! Mapbox Vector Tile 2.1 encoding.
//!
//! The protobuf schema of a vector tile has a handful of fields, so it is written by hand instead
//! of pulling a protobuf code generator into the workspace. Geometries arrive in the matrix set CRS,
//! are scaled into tile space (`EXTENT` units, y down), clipped to the tile plus `BUFFER`, and
//! encoded with the command/zigzag scheme of the specification.

use std::collections::HashMap;

use tastegeo_geometry::{Coordinate, Geometry, LineString, Polygon};

/// Media type of a vector tile.
pub const MVT_FORMAT: &str = "application/vnd.mapbox-vector-tile";
/// Tile coordinate units per tile edge.
pub const EXTENT: u32 = 4096;
/// Units drawn beyond each tile edge, so lines and polygons join without seams.
pub const BUFFER: f64 = 64.0;

/// One attribute value of a vector tile feature.
#[derive(Debug, Clone, PartialEq)]
pub enum MvtValue {
    String(String),
    Double(f64),
    Int(i64),
    Bool(bool),
}

/// A geometry in tile space, already clipped and rounded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TileGeometry {
    Points(Vec<(i32, i32)>),
    Lines(Vec<Vec<(i32, i32)>>),
    /// Polygons, each an exterior ring followed by its holes (rings are not closed).
    Polygons(Vec<Vec<Vec<(i32, i32)>>>),
}

/// One feature of a vector tile layer.
#[derive(Debug, Clone, PartialEq)]
pub struct MvtFeature {
    pub id: Option<u64>,
    pub geometry: TileGeometry,
    pub properties: Vec<(String, MvtValue)>,
}

/// Scales a geometry in the matrix set CRS into tile space for the tile `bbox`
/// (`min_x`, `min_y`, `max_x`, `max_y`) and clips it to the tile plus [`BUFFER`].
/// `None` when nothing of it is left.
#[must_use]
pub fn to_tile_space(geometry: &Geometry, bbox: (f64, f64, f64, f64)) -> Option<TileGeometry> {
    let (min_x, min_y, max_x, max_y) = bbox;
    if !(max_x > min_x && max_y > min_y) {
        return None;
    }
    let scale_x = f64::from(EXTENT) / (max_x - min_x);
    let scale_y = f64::from(EXTENT) / (max_y - min_y);
    let project = |coordinate: &Coordinate| {
        (
            (coordinate.x - min_x) * scale_x,
            (max_y - coordinate.y) * scale_y,
        )
    };
    let mut points = Vec::new();
    let mut lines = Vec::new();
    let mut polygons = Vec::new();
    collect(geometry, &project, &mut points, &mut lines, &mut polygons);
    if !polygons.is_empty() {
        Some(TileGeometry::Polygons(polygons))
    } else if !lines.is_empty() {
        Some(TileGeometry::Lines(lines))
    } else if !points.is_empty() {
        Some(TileGeometry::Points(points))
    } else {
        None
    }
}

type Point = (f64, f64);
const LOW: f64 = -BUFFER;
const HIGH: f64 = EXTENT as f64 + BUFFER;

fn collect(
    geometry: &Geometry,
    project: &dyn Fn(&Coordinate) -> Point,
    points: &mut Vec<(i32, i32)>,
    lines: &mut Vec<Vec<(i32, i32)>>,
    polygons: &mut Vec<Vec<Vec<(i32, i32)>>>,
) {
    match geometry {
        Geometry::Point(Some(coordinate)) => push_point(project(coordinate), points),
        Geometry::MultiPoint(coordinates) => {
            for coordinate in coordinates.iter().flatten() {
                push_point(project(coordinate), points);
            }
        }
        Geometry::Point(None) => {}
        Geometry::LineString(line) => push_line(line, project, lines),
        Geometry::MultiLineString(parts) => {
            for line in parts {
                push_line(line, project, lines);
            }
        }
        Geometry::Polygon(polygon) => push_polygon(polygon, project, polygons),
        Geometry::MultiPolygon(parts) => {
            for polygon in parts {
                push_polygon(polygon, project, polygons);
            }
        }
        Geometry::GeometryCollection(members) => {
            for member in members {
                collect(member, project, points, lines, polygons);
            }
        }
    }
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "values are clipped to the buffered tile before rounding"
)]
fn round(point: Point) -> (i32, i32) {
    (point.0.round() as i32, point.1.round() as i32)
}

fn inside(point: Point) -> bool {
    (LOW..=HIGH).contains(&point.0) && (LOW..=HIGH).contains(&point.1)
}

fn push_point(point: Point, points: &mut Vec<(i32, i32)>) {
    if point.0.is_finite() && point.1.is_finite() && inside(point) {
        points.push(round(point));
    }
}

fn dedup(points: impl IntoIterator<Item = (i32, i32)>) -> Vec<(i32, i32)> {
    let mut out: Vec<(i32, i32)> = Vec::new();
    for point in points {
        if out.last() != Some(&point) {
            out.push(point);
        }
    }
    out
}

fn push_line(
    line: &LineString,
    project: &dyn Fn(&Coordinate) -> Point,
    lines: &mut Vec<Vec<(i32, i32)>>,
) {
    let projected = line.iter().map(project).collect::<Vec<_>>();
    let mut current: Vec<Point> = Vec::new();
    let mut flush = |current: &mut Vec<Point>| {
        let part = dedup(current.drain(..).map(round));
        if part.len() >= 2 {
            lines.push(part);
        }
    };
    for pair in projected.windows(2) {
        match clip_segment(pair[0], pair[1]) {
            Some((start, end)) => {
                if current.last().is_none_or(|last| *last != start) {
                    flush(&mut current);
                    current.push(start);
                }
                current.push(end);
            }
            None => flush(&mut current),
        }
    }
    flush(&mut current);
}

/// Liang–Barsky clipping of one segment to the buffered tile.
fn clip_segment(start: Point, end: Point) -> Option<(Point, Point)> {
    if ![start.0, start.1, end.0, end.1]
        .iter()
        .all(|value| value.is_finite())
    {
        return None;
    }
    let (dx, dy) = (end.0 - start.0, end.1 - start.1);
    let mut low = 0.0_f64;
    let mut high = 1.0_f64;
    for (p, q) in [
        (-dx, start.0 - LOW),
        (dx, HIGH - start.0),
        (-dy, start.1 - LOW),
        (dy, HIGH - start.1),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                low = low.max(t);
            } else {
                high = high.min(t);
            }
        }
    }
    (low <= high).then_some({
        (
            (start.0 + low * dx, start.1 + low * dy),
            (start.0 + high * dx, start.1 + high * dy),
        )
    })
}

fn push_polygon(
    polygon: &Polygon,
    project: &dyn Fn(&Coordinate) -> Point,
    polygons: &mut Vec<Vec<Vec<(i32, i32)>>>,
) {
    let mut rings = Vec::new();
    for (index, ring) in polygon.iter().enumerate() {
        let projected = ring.iter().map(project).collect::<Vec<_>>();
        if projected
            .iter()
            .any(|point| !point.0.is_finite() || !point.1.is_finite())
        {
            continue;
        }
        let clipped = clip_ring(&projected);
        let mut ring = dedup(clipped.into_iter().map(round));
        if ring.len() > 1 && ring.first() == ring.last() {
            ring.pop();
        }
        let area = signed_area(&ring);
        if ring.len() < 3 || area == 0 {
            if index == 0 {
                return;
            }
            continue;
        }
        // Exterior rings have a positive area in tile space (clockwise with y down), holes negative.
        if (index == 0) != (area > 0) {
            ring.reverse();
        }
        rings.push(ring);
    }
    if !rings.is_empty() {
        polygons.push(rings);
    }
}

/// One clipping edge: which points it keeps and where a segment crosses it.
type ClipEdge = (fn(Point) -> bool, fn(Point, Point) -> Point);

/// Sutherland–Hodgman clipping of a ring to the buffered tile.
fn clip_ring(ring: &[Point]) -> Vec<Point> {
    let mut output = ring.to_vec();
    if output.len() > 1 && output.first() == output.last() {
        output.pop();
    }
    let edges: [ClipEdge; 4] = [
        (|p| p.0 >= LOW, |a, b| at_x(a, b, LOW)),
        (|p| p.0 <= HIGH, |a, b| at_x(a, b, HIGH)),
        (|p| p.1 >= LOW, |a, b| at_y(a, b, LOW)),
        (|p| p.1 <= HIGH, |a, b| at_y(a, b, HIGH)),
    ];
    for (keep, cross) in edges {
        let input = std::mem::take(&mut output);
        let Some(&last) = input.last() else {
            return output;
        };
        let mut previous = last;
        for point in input {
            match (keep(point), keep(previous)) {
                (true, true) => output.push(point),
                (true, false) => {
                    output.push(cross(previous, point));
                    output.push(point);
                }
                (false, true) => output.push(cross(previous, point)),
                (false, false) => {}
            }
            previous = point;
        }
    }
    output
}

fn at_x(a: Point, b: Point, x: f64) -> Point {
    let t = (x - a.0) / (b.0 - a.0);
    (x, a.1 + t * (b.1 - a.1))
}

fn at_y(a: Point, b: Point, y: f64) -> Point {
    let t = (y - a.1) / (b.1 - a.1);
    (a.0 + t * (b.0 - a.0), y)
}

/// Twice the signed area (surveyor's formula) in tile space.
fn signed_area(ring: &[(i32, i32)]) -> i64 {
    let mut sum = 0_i64;
    for (index, &(x, y)) in ring.iter().enumerate() {
        let (next_x, next_y) = ring[(index + 1) % ring.len()];
        sum += i64::from(x) * i64::from(next_y) - i64::from(next_x) * i64::from(y);
    }
    sum
}

// ── protobuf writing ───────────────────────────────────────────────────────

fn varint(buffer: &mut Vec<u8>, mut value: u64) {
    while value >= 0x80 {
        buffer.push(u8::try_from(value & 0x7f).unwrap_or(0) | 0x80);
        value >>= 7;
    }
    buffer.push(u8::try_from(value).unwrap_or(0));
}

fn key(buffer: &mut Vec<u8>, field: u32, wire: u32) {
    varint(buffer, u64::from((field << 3) | wire));
}

fn bytes_field(buffer: &mut Vec<u8>, field: u32, bytes: &[u8]) {
    key(buffer, field, 2);
    varint(buffer, bytes.len() as u64);
    buffer.extend_from_slice(bytes);
}

fn packed(buffer: &mut Vec<u8>, field: u32, values: &[u32]) {
    let mut inner = Vec::with_capacity(values.len() * 2);
    for value in values {
        varint(&mut inner, u64::from(*value));
    }
    bytes_field(buffer, field, &inner);
}

#[allow(
    clippy::cast_sign_loss,
    reason = "zigzag encoding maps signed values onto unsigned ones"
)]
const fn zigzag(value: i32) -> u32 {
    ((value << 1) ^ (value >> 31)) as u32
}

const fn command(id: u32, count: u32) -> u32 {
    (id & 0x7) | (count << 3)
}

/// The geometry command stream of a tile geometry and its MVT geometry type.
fn geometry_commands(geometry: &TileGeometry) -> (u32, Vec<u32>) {
    let mut out = Vec::new();
    let mut cursor = (0_i32, 0_i32);
    let mut step = |out: &mut Vec<u32>, point: (i32, i32)| {
        out.push(zigzag(point.0 - cursor.0));
        out.push(zigzag(point.1 - cursor.1));
        cursor = point;
    };
    let count = |length: usize| u32::try_from(length).unwrap_or(u32::MAX >> 3);
    match geometry {
        TileGeometry::Points(points) => {
            out.push(command(1, count(points.len())));
            for point in points {
                step(&mut out, *point);
            }
            (1, out)
        }
        TileGeometry::Lines(lines) => {
            for line in lines {
                out.push(command(1, 1));
                step(&mut out, line[0]);
                out.push(command(2, count(line.len() - 1)));
                for point in &line[1..] {
                    step(&mut out, *point);
                }
            }
            (2, out)
        }
        TileGeometry::Polygons(polygons) => {
            for ring in polygons.iter().flatten() {
                out.push(command(1, 1));
                step(&mut out, ring[0]);
                out.push(command(2, count(ring.len() - 1)));
                for point in &ring[1..] {
                    step(&mut out, *point);
                }
                out.push(command(7, 1));
            }
            (3, out)
        }
    }
}

/// Encodes one vector tile with a single layer. An empty layer still yields a valid tile.
#[must_use]
pub fn encode_tile(layer_name: &str, features: &[MvtFeature]) -> Vec<u8> {
    let mut tile = TileWriter::new(layer_name);
    for feature in features {
        tile.add(feature);
    }
    tile.finish()
}

/// A vector tile of one layer that grows feature by feature, keeping only their encoded form.
pub struct TileWriter {
    layer: Vec<u8>,
    keys: HashMap<String, u32>,
    /// Encoded values, so doubles are told apart by their bits.
    values: HashMap<Vec<u8>, u32>,
    value_bytes: usize,
}

impl TileWriter {
    #[must_use]
    pub fn new(layer_name: &str) -> Self {
        let mut layer = Vec::new();
        varint_field(&mut layer, 15, 2);
        bytes_field(&mut layer, 1, layer_name.as_bytes());
        Self {
            layer,
            keys: HashMap::new(),
            values: HashMap::new(),
            value_bytes: 0,
        }
    }

    /// About how many bytes the finished tile takes.
    #[must_use]
    pub fn size(&self) -> usize {
        self.layer.len() + self.value_bytes
    }

    pub fn add(&mut self, feature: &MvtFeature) {
        let mut tags = Vec::with_capacity(feature.properties.len() * 2);
        for (name, value) in &feature.properties {
            let next = u32::try_from(self.keys.len()).unwrap_or(u32::MAX);
            let name_index = match self.keys.get(name) {
                Some(known) => *known,
                None => *self.keys.entry(name.clone()).or_insert(next),
            };
            let next = u32::try_from(self.values.len()).unwrap_or(u32::MAX);
            let encoded = encode_value(value);
            let length = encoded.len();
            let value = *self.values.entry(encoded).or_insert(next);
            if value == next {
                self.value_bytes += length + 2;
            }
            tags.extend([name_index, value]);
        }
        let (kind, commands) = geometry_commands(&feature.geometry);
        let mut encoded = Vec::new();
        if let Some(id) = feature.id {
            key(&mut encoded, 1, 0);
            varint(&mut encoded, id);
        }
        if !tags.is_empty() {
            packed(&mut encoded, 2, &tags);
        }
        varint_field(&mut encoded, 3, u64::from(kind));
        packed(&mut encoded, 4, &commands);
        bytes_field(&mut self.layer, 2, &encoded);
    }

    #[must_use]
    pub fn finish(mut self) -> Vec<u8> {
        let mut keys = self.keys.into_iter().collect::<Vec<_>>();
        keys.sort_unstable_by_key(|(_, index)| *index);
        for (name, _) in keys {
            bytes_field(&mut self.layer, 3, name.as_bytes());
        }
        let mut values = self.values.into_iter().collect::<Vec<_>>();
        values.sort_unstable_by_key(|(_, index)| *index);
        for (value, _) in values {
            bytes_field(&mut self.layer, 4, &value);
        }
        varint_field(&mut self.layer, 5, u64::from(EXTENT));
        let mut tile = Vec::with_capacity(self.layer.len() + 8);
        bytes_field(&mut tile, 3, &self.layer);
        tile
    }
}

fn encode_value(value: &MvtValue) -> Vec<u8> {
    let mut encoded = Vec::new();
    match value {
        MvtValue::String(text) => bytes_field(&mut encoded, 1, text.as_bytes()),
        MvtValue::Double(number) => {
            key(&mut encoded, 3, 1);
            encoded.extend_from_slice(&number.to_le_bytes());
        }
        MvtValue::Int(number) => {
            #[allow(
                clippy::cast_sign_loss,
                reason = "zigzag encoding of a signed 64-bit value"
            )]
            let zig = ((number << 1) ^ (number >> 63)) as u64;
            varint_field(&mut encoded, 6, zig);
        }
        MvtValue::Bool(flag) => varint_field(&mut encoded, 7, u64::from(*flag)),
    }
    encoded
}

fn varint_field(buffer: &mut Vec<u8>, field: u32, value: u64) {
    key(buffer, field, 0);
    varint(buffer, value);
}

/// The numeric MVT id of a datastore feature id (`roads.12` → 12), when it ends in digits.
#[must_use]
pub fn feature_id(id: &str) -> Option<u64> {
    id.rsplit(['.', ':', '-', '_']).next()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn coordinate(x: f64, y: f64) -> Coordinate {
        Coordinate::xy(x, y)
    }

    #[test]
    fn geometry_commands_follow_the_specification_examples() {
        assert_eq!(
            geometry_commands(&TileGeometry::Points(vec![(25, 17)])),
            (1, vec![9, 50, 34])
        );
        assert_eq!(
            geometry_commands(&TileGeometry::Lines(vec![vec![(2, 2), (2, 10), (10, 10)]])),
            (2, vec![9, 4, 4, 18, 0, 16, 16, 0])
        );
        assert_eq!(
            geometry_commands(&TileGeometry::Polygons(vec![vec![vec![
                (3, 6),
                (8, 12),
                (20, 34)
            ]]])),
            (3, vec![9, 6, 12, 18, 10, 12, 24, 44, 15])
        );
    }

    #[test]
    fn tile_space_scales_flips_clips_and_orients() {
        let bbox = (0.0, 0.0, 1.0, 1.0);
        let point = Geometry::Point(Some(coordinate(0.25, 0.75)));
        assert_eq!(
            to_tile_space(&point, bbox),
            Some(TileGeometry::Points(vec![(1024, 1024)]))
        );
        assert_eq!(
            to_tile_space(&Geometry::Point(Some(coordinate(5.0, 5.0))), bbox),
            None
        );
        // A line leaving the tile is cut at the buffer edge.
        let line = Geometry::LineString(vec![coordinate(0.5, 0.5), coordinate(3.0, 0.5)]);
        assert_eq!(
            to_tile_space(&line, bbox),
            Some(TileGeometry::Lines(vec![vec![(2048, 2048), (4160, 2048)]]))
        );
        // A counter-clockwise (in map space) square becomes a clockwise exterior ring in tile space.
        let square = Geometry::Polygon(vec![vec![
            coordinate(0.0, 0.0),
            coordinate(1.0, 0.0),
            coordinate(1.0, 1.0),
            coordinate(0.0, 1.0),
            coordinate(0.0, 0.0),
        ]]);
        let Some(TileGeometry::Polygons(polygons)) = to_tile_space(&square, bbox) else {
            panic!("polygon")
        };
        assert_eq!(polygons.len(), 1);
        assert!(signed_area(&polygons[0][0]) > 0);
        // A polygon larger than the tile is clipped to the buffered tile.
        let huge = Geometry::Polygon(vec![vec![
            coordinate(-10.0, -10.0),
            coordinate(10.0, -10.0),
            coordinate(10.0, 10.0),
            coordinate(-10.0, 10.0),
            coordinate(-10.0, -10.0),
        ]]);
        let Some(TileGeometry::Polygons(polygons)) = to_tile_space(&huge, bbox) else {
            panic!("polygon")
        };
        let ring = &polygons[0][0];
        assert!(
            ring.iter()
                .all(|(x, y)| (-64..=4160).contains(x) && (-64..=4160).contains(y))
        );
        assert_eq!(signed_area(ring), 2 * 4224 * 4224);
    }

    #[test]
    fn tiles_carry_layer_features_keys_and_values() {
        let tile = encode_tile(
            "roads",
            &[MvtFeature {
                id: Some(7),
                geometry: TileGeometry::Points(vec![(25, 17)]),
                properties: vec![
                    ("name".into(), MvtValue::String("A".into())),
                    ("lanes".into(), MvtValue::Int(-2)),
                ],
            }],
        );
        // Tile.layers (field 3, length-delimited) holding version 2 and the name.
        assert_eq!(tile[0], 0x1a);
        assert_eq!(&tile[2..6], &[0x78, 0x02, 0x0a, 0x05]);
        assert_eq!(&tile[6..11], b"roads");
        let text = String::from_utf8_lossy(&tile);
        assert!(text.contains("name") && text.contains("lanes"));
        // -2 zigzags to 3 as sint64 (Value field 6).
        assert!(
            tile.windows(4)
                .any(|window| window == [0x22, 0x02, 0x30, 0x03])
        );
        assert_eq!(feature_id("roads.12"), Some(12));
        assert_eq!(feature_id("roads"), None);
        // An empty layer is still a tile.
        assert_ne!(encode_tile("empty", &[]), [] as [u8; 0]);
    }

    /// Values are looked up, not scanned, so a tile of many different ones is encoded in time.
    #[test]
    fn tiles_with_many_distinct_values_are_encoded_in_linear_time() {
        let mut tile = TileWriter::new("many");
        for index in 0..200_000_i32 {
            tile.add(&MvtFeature {
                id: None,
                geometry: TileGeometry::Points(vec![(index % 4096, index / 4096)]),
                properties: vec![("n".into(), MvtValue::Int(i64::from(index)))],
            });
        }
        assert_eq!((tile.keys.len(), tile.values.len()), (1, 200_000));
        let size = tile.size();
        let length = tile.finish().len();
        assert!(length.abs_diff(size) < 200_000, "{length} {size}");
    }
}
