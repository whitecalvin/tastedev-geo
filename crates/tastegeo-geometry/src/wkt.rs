use std::fmt::Write;

use super::{
    Coordinate, Geometry, GeometryError, GeometryLimits, LineString, OutputDimension, Polygon,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WktOptions {
    pub dimension: OutputDimension,
    pub srid: Option<u32>,
}

impl Default for WktOptions {
    fn default() -> Self {
        Self {
            dimension: OutputDimension::Two,
            srid: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DecodedWkt {
    pub geometry: Geometry,
    pub srid: Option<u32>,
}

/// Decodes bounded `WKT` or `EWKT`, including empty and three-dimensional geometries.
///
/// # Errors
///
/// Returns an error for malformed text, unsupported dimensions/types, invalid geometry, or an
/// exceeded resource limit.
pub fn from_wkt(input: &str, limits: GeometryLimits) -> Result<DecodedWkt, GeometryError> {
    if input.len() > limits.max_input_bytes {
        return Err(GeometryError::InputLimitExceeded);
    }
    let tokens = tokenize(input)?;
    let mut parser = Parser {
        tokens: &tokens,
        position: 0,
        limits,
        coordinates: 0,
    };
    let srid = parser.srid()?;
    let geometry = parser.geometry(0)?;
    if parser.position != tokens.len() {
        return Err(GeometryError::MalformedWkt);
    }
    geometry.validate(limits)?;
    Ok(DecodedWkt { geometry, srid })
}

/// Decodes bounded `WKT` or `EWKT` checking only its structure, so topologically invalid
/// geometries are kept, as processes that test validity need.
///
/// # Errors
/// Returns an error for malformed text, unsupported dimensions or types, or an exceeded limit.
pub fn from_wkt_structure(
    input: &str,
    limits: GeometryLimits,
) -> Result<DecodedWkt, GeometryError> {
    if input.len() > limits.max_input_bytes {
        return Err(GeometryError::InputLimitExceeded);
    }
    let tokens = tokenize(input)?;
    let mut parser = Parser {
        tokens: &tokens,
        position: 0,
        limits,
        coordinates: 0,
    };
    let srid = parser.srid()?;
    let geometry = parser.geometry(0)?;
    if parser.position != tokens.len() {
        return Err(GeometryError::MalformedWkt);
    }
    geometry.validate_structure(limits)?;
    Ok(DecodedWkt { geometry, srid })
}

/// Encodes a validated geometry as `WKT` or SRID-prefixed `EWKT`.
///
/// # Errors
///
/// Returns an error for invalid geometry, dimension mismatch, or an exceeded output limit.
pub fn to_wkt(
    geometry: &Geometry,
    options: WktOptions,
    limits: GeometryLimits,
) -> Result<String, GeometryError> {
    geometry.validate(limits)?;
    verify_dimension(geometry, options.dimension)?;
    let mut output = String::new();
    if let Some(srid) = options.srid {
        write!(output, "SRID={srid};").map_err(|_| GeometryError::MalformedWkt)?;
    }
    encode_geometry(&mut output, geometry, options.dimension)
        .map_err(|_| GeometryError::MalformedWkt)?;
    if output.len() > limits.max_input_bytes {
        return Err(GeometryError::InputLimitExceeded);
    }
    Ok(output)
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Word(String),
    Number(String),
    Left,
    Right,
    Comma,
    Equals,
    Semicolon,
}

fn tokenize(input: &str) -> Result<Vec<Token>, GeometryError> {
    let bytes = input.as_bytes();
    let mut tokens = Vec::new();
    let mut position = 0;
    while position < bytes.len() {
        let byte = bytes[position];
        if byte.is_ascii_whitespace() {
            position += 1;
            continue;
        }
        let punctuation = match byte {
            b'(' => Some(Token::Left),
            b')' => Some(Token::Right),
            b',' => Some(Token::Comma),
            b'=' => Some(Token::Equals),
            b';' => Some(Token::Semicolon),
            _ => None,
        };
        if let Some(token) = punctuation {
            tokens.push(token);
            position += 1;
            continue;
        }
        if byte.is_ascii_alphabetic() {
            let start = position;
            position += 1;
            while position < bytes.len()
                && (bytes[position].is_ascii_alphanumeric() || bytes[position] == b'_')
            {
                position += 1;
            }
            let word = input
                .get(start..position)
                .ok_or(GeometryError::MalformedWkt)?;
            tokens.push(Token::Word(word.to_ascii_uppercase()));
            continue;
        }
        if byte.is_ascii_digit() || matches!(byte, b'+' | b'-' | b'.') {
            let start = position;
            position += 1;
            while position < bytes.len()
                && (bytes[position].is_ascii_digit()
                    || matches!(bytes[position], b'+' | b'-' | b'.' | b'e' | b'E'))
            {
                position += 1;
            }
            let number = input
                .get(start..position)
                .ok_or(GeometryError::MalformedWkt)?;
            number
                .parse::<f64>()
                .map_err(|_| GeometryError::MalformedWkt)?;
            tokens.push(Token::Number(number.to_owned()));
            continue;
        }
        return Err(GeometryError::MalformedWkt);
    }
    Ok(tokens)
}

struct Parser<'a> {
    tokens: &'a [Token],
    position: usize,
    limits: GeometryLimits,
    coordinates: usize,
}

impl Parser<'_> {
    fn srid(&mut self) -> Result<Option<u32>, GeometryError> {
        if !self.peek_word("SRID") {
            return Ok(None);
        }
        self.position += 1;
        self.expect(&Token::Equals)?;
        let Token::Number(value) = self.next().ok_or(GeometryError::MalformedWkt)? else {
            return Err(GeometryError::MalformedWkt);
        };
        let srid = value
            .parse::<u32>()
            .ok()
            .filter(|value| *value > 0)
            .ok_or(GeometryError::MalformedWkt)?;
        self.expect(&Token::Semicolon)?;
        Ok(Some(srid))
    }

    fn geometry(&mut self, depth: usize) -> Result<Geometry, GeometryError> {
        if depth > self.limits.max_collection_depth {
            return Err(GeometryError::CollectionDepthExceeded);
        }
        let Token::Word(kind) = self.next().ok_or(GeometryError::MalformedWkt)? else {
            return Err(GeometryError::MalformedWkt);
        };
        let kind = kind.clone();
        if self.peek_word("M") || self.peek_word("ZM") {
            return Err(GeometryError::UnsupportedWkt);
        }
        let dimension = if self.peek_word("Z") {
            self.position += 1;
            OutputDimension::Three
        } else {
            OutputDimension::Two
        };
        if self.peek_word("EMPTY") {
            self.position += 1;
            return empty_geometry(&kind);
        }
        match kind.as_str() {
            "POINT" => {
                self.expect(&Token::Left)?;
                let coordinate = self.coordinate(dimension)?;
                self.expect(&Token::Right)?;
                Ok(Geometry::Point(Some(coordinate)))
            }
            "LINESTRING" => Ok(Geometry::LineString(self.coordinate_list(dimension)?)),
            "POLYGON" => Ok(Geometry::Polygon(self.polygon(dimension)?)),
            "MULTIPOINT" => Ok(Geometry::MultiPoint(self.multi_point(dimension)?)),
            "MULTILINESTRING" => {
                self.expect(&Token::Left)?;
                let lines = self.separated(|parser| {
                    if parser.peek_word("EMPTY") {
                        parser.position += 1;
                        Ok(Vec::new())
                    } else {
                        parser.coordinate_list(dimension)
                    }
                })?;
                self.expect(&Token::Right)?;
                Ok(Geometry::MultiLineString(lines))
            }
            "MULTIPOLYGON" => {
                self.expect(&Token::Left)?;
                let polygons = self.separated(|parser| {
                    if parser.peek_word("EMPTY") {
                        parser.position += 1;
                        Ok(Vec::new())
                    } else {
                        parser.polygon(dimension)
                    }
                })?;
                self.expect(&Token::Right)?;
                Ok(Geometry::MultiPolygon(polygons))
            }
            "GEOMETRYCOLLECTION" => {
                self.expect(&Token::Left)?;
                let geometries = self.separated(|parser| parser.geometry(depth + 1))?;
                self.expect(&Token::Right)?;
                Ok(Geometry::GeometryCollection(geometries))
            }
            _ => Err(GeometryError::UnsupportedWkt),
        }
    }

    fn multi_point(
        &mut self,
        dimension: OutputDimension,
    ) -> Result<Vec<Option<Coordinate>>, GeometryError> {
        self.expect(&Token::Left)?;
        let points = self.separated(|parser| {
            if parser.peek_word("EMPTY") {
                parser.position += 1;
                return Ok(None);
            }
            let wrapped = parser.peek() == Some(&Token::Left);
            if wrapped {
                parser.position += 1;
            }
            let coordinate = parser.coordinate(dimension)?;
            if wrapped {
                parser.expect(&Token::Right)?;
            }
            Ok(Some(coordinate))
        })?;
        self.expect(&Token::Right)?;
        Ok(points)
    }

    fn polygon(&mut self, dimension: OutputDimension) -> Result<Polygon, GeometryError> {
        self.expect(&Token::Left)?;
        let rings = self.separated(|parser| parser.coordinate_list(dimension))?;
        self.expect(&Token::Right)?;
        Ok(rings)
    }

    fn coordinate_list(&mut self, dimension: OutputDimension) -> Result<LineString, GeometryError> {
        self.expect(&Token::Left)?;
        let coordinates = self.separated(|parser| parser.coordinate(dimension))?;
        self.expect(&Token::Right)?;
        Ok(coordinates)
    }

    fn coordinate(&mut self, dimension: OutputDimension) -> Result<Coordinate, GeometryError> {
        let x = self.number()?;
        let y = self.number()?;
        let z = if dimension == OutputDimension::Three {
            Some(self.number()?)
        } else {
            None
        };
        self.coordinates = self
            .coordinates
            .checked_add(1)
            .ok_or(GeometryError::CoordinateLimitExceeded)?;
        if self.coordinates > self.limits.max_coordinates {
            return Err(GeometryError::CoordinateLimitExceeded);
        }
        Ok(Coordinate { x, y, z })
    }

    fn number(&mut self) -> Result<f64, GeometryError> {
        let Token::Number(value) = self.next().ok_or(GeometryError::MalformedWkt)? else {
            return Err(GeometryError::MalformedWkt);
        };
        value
            .parse::<f64>()
            .map_err(|_| GeometryError::MalformedWkt)
    }

    fn separated<T>(
        &mut self,
        mut parse: impl FnMut(&mut Self) -> Result<T, GeometryError>,
    ) -> Result<Vec<T>, GeometryError> {
        let mut values = vec![parse(self)?];
        while self.peek() == Some(&Token::Comma) {
            self.position += 1;
            values.push(parse(self)?);
        }
        Ok(values)
    }

    fn peek_word(&self, expected: &str) -> bool {
        matches!(self.peek(), Some(Token::Word(value)) if value == expected)
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.position)
    }

    fn next(&mut self) -> Option<&Token> {
        let token = self.tokens.get(self.position);
        self.position += usize::from(token.is_some());
        token
    }

    fn expect(&mut self, expected: &Token) -> Result<(), GeometryError> {
        if self.next() == Some(expected) {
            Ok(())
        } else {
            Err(GeometryError::MalformedWkt)
        }
    }
}

fn empty_geometry(kind: &str) -> Result<Geometry, GeometryError> {
    match kind {
        "POINT" => Ok(Geometry::Point(None)),
        "LINESTRING" => Ok(Geometry::LineString(Vec::new())),
        "POLYGON" => Ok(Geometry::Polygon(Vec::new())),
        "MULTIPOINT" => Ok(Geometry::MultiPoint(Vec::new())),
        "MULTILINESTRING" => Ok(Geometry::MultiLineString(Vec::new())),
        "MULTIPOLYGON" => Ok(Geometry::MultiPolygon(Vec::new())),
        "GEOMETRYCOLLECTION" => Ok(Geometry::GeometryCollection(Vec::new())),
        _ => Err(GeometryError::UnsupportedWkt),
    }
}

fn verify_dimension(geometry: &Geometry, dimension: OutputDimension) -> Result<(), GeometryError> {
    let mut valid = true;
    visit(geometry, &mut |coordinate| {
        valid &= match dimension {
            OutputDimension::Two => coordinate.z.is_none(),
            OutputDimension::Three => coordinate.z.is_some(),
        };
    });
    if valid {
        Ok(())
    } else {
        Err(GeometryError::DimensionMismatch)
    }
}

fn visit(geometry: &Geometry, visitor: &mut impl FnMut(Coordinate)) {
    match geometry {
        Geometry::Point(point) => point.iter().copied().for_each(visitor),
        Geometry::LineString(line) => line.iter().copied().for_each(visitor),
        Geometry::Polygon(lines) | Geometry::MultiLineString(lines) => {
            lines.iter().flatten().copied().for_each(visitor);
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
                visit(geometry, visitor);
            }
        }
    }
}

fn encode_geometry(
    output: &mut String,
    geometry: &Geometry,
    dimension: OutputDimension,
) -> Result<(), std::fmt::Error> {
    let z = if dimension == OutputDimension::Three {
        " Z"
    } else {
        ""
    };
    match geometry {
        Geometry::Point(None) => write!(output, "POINT{z} EMPTY"),
        Geometry::Point(Some(point)) => {
            write!(output, "POINT{z} (")?;
            encode_coordinate(output, *point, dimension)?;
            output.push(')');
            Ok(())
        }
        Geometry::LineString(line) => {
            if line.is_empty() {
                return write!(output, "LINESTRING{z} EMPTY");
            }
            write!(output, "LINESTRING{z} ")?;
            encode_line(output, line, dimension)
        }
        Geometry::Polygon(polygon) => {
            if polygon.is_empty() {
                return write!(output, "POLYGON{z} EMPTY");
            }
            write!(output, "POLYGON{z} ")?;
            encode_polygon(output, polygon, dimension)
        }
        Geometry::MultiPoint(points) => {
            if points.is_empty() {
                return write!(output, "MULTIPOINT{z} EMPTY");
            }
            write!(output, "MULTIPOINT{z} (")?;
            for (index, point) in points.iter().enumerate() {
                separator(output, index);
                match point {
                    Some(point) => {
                        output.push('(');
                        encode_coordinate(output, *point, dimension)?;
                        output.push(')');
                    }
                    None => output.push_str("EMPTY"),
                }
            }
            output.push(')');
            Ok(())
        }
        Geometry::MultiLineString(lines) => {
            if lines.is_empty() {
                return write!(output, "MULTILINESTRING{z} EMPTY");
            }
            write!(output, "MULTILINESTRING{z} (")?;
            for (index, line) in lines.iter().enumerate() {
                separator(output, index);
                if line.is_empty() {
                    output.push_str("EMPTY");
                } else {
                    encode_line(output, line, dimension)?;
                }
            }
            output.push(')');
            Ok(())
        }
        Geometry::MultiPolygon(polygons) => {
            if polygons.is_empty() {
                return write!(output, "MULTIPOLYGON{z} EMPTY");
            }
            write!(output, "MULTIPOLYGON{z} (")?;
            for (index, polygon) in polygons.iter().enumerate() {
                separator(output, index);
                if polygon.is_empty() {
                    output.push_str("EMPTY");
                } else {
                    encode_polygon(output, polygon, dimension)?;
                }
            }
            output.push(')');
            Ok(())
        }
        Geometry::GeometryCollection(geometries) => {
            if geometries.is_empty() {
                return write!(output, "GEOMETRYCOLLECTION{z} EMPTY");
            }
            write!(output, "GEOMETRYCOLLECTION{z} (")?;
            for (index, geometry) in geometries.iter().enumerate() {
                separator(output, index);
                encode_geometry(output, geometry, dimension)?;
            }
            output.push(')');
            Ok(())
        }
    }
}

fn encode_polygon(
    output: &mut String,
    polygon: &[LineString],
    dimension: OutputDimension,
) -> Result<(), std::fmt::Error> {
    output.push('(');
    for (index, ring) in polygon.iter().enumerate() {
        separator(output, index);
        encode_line(output, ring, dimension)?;
    }
    output.push(')');
    Ok(())
}

fn encode_line(
    output: &mut String,
    line: &[Coordinate],
    dimension: OutputDimension,
) -> Result<(), std::fmt::Error> {
    output.push('(');
    for (index, coordinate) in line.iter().enumerate() {
        separator(output, index);
        encode_coordinate(output, *coordinate, dimension)?;
    }
    output.push(')');
    Ok(())
}

fn encode_coordinate(
    output: &mut String,
    coordinate: Coordinate,
    dimension: OutputDimension,
) -> Result<(), std::fmt::Error> {
    write!(output, "{} {}", coordinate.x, coordinate.y)?;
    if dimension == OutputDimension::Three {
        write!(output, " {}", coordinate.z.unwrap_or_default())?;
    }
    Ok(())
}

fn separator(output: &mut String, index: usize) {
    if index > 0 {
        output.push_str(", ");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> Polygon {
        vec![vec![
            Coordinate::xy(0.0, 0.0),
            Coordinate::xy(1.0, 0.0),
            Coordinate::xy(1.0, 1.0),
            Coordinate::xy(0.0, 0.0),
        ]]
    }

    #[test]
    fn parses_standard_multi_and_collection_forms() {
        let decoded = from_wkt(
            "GEOMETRYCOLLECTION (MULTIPOINT ((1 2), EMPTY), POLYGON ((0 0, 1 0, 1 1, 0 0)))",
            GeometryLimits::default(),
        )
        .unwrap();
        assert_eq!(
            decoded.geometry,
            Geometry::GeometryCollection(vec![
                Geometry::MultiPoint(vec![Some(Coordinate::xy(1.0, 2.0)), None]),
                Geometry::Polygon(square()),
            ])
        );
    }

    #[test]
    fn round_trips_three_dimensional_ewkt_and_empty_geometry() {
        let geometry = Geometry::GeometryCollection(vec![
            Geometry::Point(Some(Coordinate {
                x: 1.0,
                y: 2.0,
                z: Some(3.0),
            })),
            Geometry::Point(None),
        ]);
        let options = WktOptions {
            dimension: OutputDimension::Three,
            srid: Some(4326),
        };
        let encoded = to_wkt(&geometry, options, GeometryLimits::default()).unwrap();
        let decoded = from_wkt(&encoded, GeometryLimits::default()).unwrap();
        assert_eq!(decoded.geometry, geometry);
        assert_eq!(decoded.srid, Some(4326));
        assert_eq!(
            from_wkt("LINESTRING EMPTY", GeometryLimits::default())
                .unwrap()
                .geometry,
            Geometry::LineString(Vec::new())
        );
    }

    #[test]
    fn rejects_m_dimension_non_finite_open_ring_and_depth() {
        assert_eq!(
            from_wkt("POINT M (1 2 3)", GeometryLimits::default()),
            Err(GeometryError::UnsupportedWkt)
        );
        assert_eq!(
            from_wkt("POINT (NaN 2)", GeometryLimits::default()),
            Err(GeometryError::MalformedWkt)
        );
        assert_eq!(
            from_wkt("POLYGON ((0 0, 1 0, 1 1, 0 1))", GeometryLimits::default()),
            Err(GeometryError::RingNotClosed)
        );
        let limits = GeometryLimits {
            max_collection_depth: 0,
            ..GeometryLimits::default()
        };
        assert_eq!(
            from_wkt("GEOMETRYCOLLECTION (POINT (1 2))", limits),
            Err(GeometryError::CollectionDepthExceeded)
        );
    }

    #[test]
    fn enforces_dimension_and_byte_limits() {
        let geometry = Geometry::Point(Some(Coordinate {
            x: 1.0,
            y: 2.0,
            z: Some(3.0),
        }));
        assert_eq!(
            to_wkt(&geometry, WktOptions::default(), GeometryLimits::default()),
            Err(GeometryError::DimensionMismatch)
        );
        assert_eq!(
            from_wkt(
                "POINT (1 2)",
                GeometryLimits {
                    max_input_bytes: 4,
                    ..GeometryLimits::default()
                }
            ),
            Err(GeometryError::InputLimitExceeded)
        );
    }

    #[test]
    fn round_trips_empty_simple_and_multi_members() {
        for geometry in [
            Geometry::LineString(Vec::new()),
            Geometry::Polygon(Vec::new()),
            Geometry::MultiLineString(vec![Vec::new()]),
            Geometry::MultiPolygon(vec![Vec::new()]),
        ] {
            let encoded =
                to_wkt(&geometry, WktOptions::default(), GeometryLimits::default()).unwrap();
            assert_eq!(
                from_wkt(&encoded, GeometryLimits::default())
                    .unwrap()
                    .geometry,
                geometry
            );
        }
    }
}
