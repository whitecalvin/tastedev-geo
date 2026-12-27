use super::{Coordinate, Geometry, GeometryError, GeometryLimits, LineString, Polygon};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WkbByteOrder {
    BigEndian,
    LittleEndian,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputDimension {
    Two,
    Three,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WkbOptions {
    pub byte_order: WkbByteOrder,
    pub dimension: OutputDimension,
    pub ewkb: bool,
    pub srid: Option<u32>,
}

impl Default for WkbOptions {
    fn default() -> Self {
        Self {
            byte_order: WkbByteOrder::LittleEndian,
            dimension: OutputDimension::Two,
            ewkb: false,
            srid: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DecodedWkb {
    pub geometry: Geometry,
    pub srid: Option<u32>,
    pub dimension: OutputDimension,
    pub ewkb: bool,
}

/// Encodes validated geometry as standard `WKB` or PostGIS-compatible `EWKB`.
///
/// # Errors
///
/// Returns an error for invalid geometry, mixed/requested dimension mismatches, excessive output,
/// or an SRID requested without `EWKB`.
pub fn to_wkb(
    geometry: &Geometry,
    options: WkbOptions,
    limits: GeometryLimits,
) -> Result<Vec<u8>, GeometryError> {
    geometry.validate(limits)?;
    encode_wkb(geometry, options, limits)
}

/// Encodes a structurally valid geometry without requiring valid OGC topology.
///
/// This boundary is intended for backends that immediately repair a legacy filter literal before
/// evaluating it. Persistent data and ordinary response serialization must use [`to_wkb`].
///
/// # Errors
///
/// Returns an error for malformed structure, mixed/requested dimension mismatches, excessive
/// output, or an SRID requested without `EWKB`.
pub fn to_wkb_structural(
    geometry: &Geometry,
    options: WkbOptions,
    limits: GeometryLimits,
) -> Result<Vec<u8>, GeometryError> {
    geometry.validate_structure(limits)?;
    encode_wkb(geometry, options, limits)
}

fn encode_wkb(
    geometry: &Geometry,
    options: WkbOptions,
    limits: GeometryLimits,
) -> Result<Vec<u8>, GeometryError> {
    if options.srid.is_some() && !options.ewkb {
        return Err(GeometryError::UnsupportedWkb);
    }
    verify_dimension(geometry, options.dimension)?;
    let mut writer = Writer {
        bytes: Vec::new(),
        order: options.byte_order,
        dimension: options.dimension,
        ewkb: options.ewkb,
        max_bytes: limits.max_input_bytes,
    };
    writer.geometry(geometry, options.srid)?;
    Ok(writer.bytes)
}

/// Decodes standard `WKB`, ISO Z `WKB`, or `PostGIS` `EWKB` with bounded input and nesting.
///
/// # Errors
///
/// Returns an error for malformed, unsupported, invalid, or resource-limit-exceeding input.
pub fn from_wkb(input: &[u8], limits: GeometryLimits) -> Result<DecodedWkb, GeometryError> {
    let decoded = from_wkb_structural(input, limits)?;
    decoded.geometry.validate(limits)?;
    Ok(decoded)
}

/// Decodes `WKB` read back from a data store without requiring valid OGC topology: real layers hold
/// self-touching polygons, and one of them must not fail (or slow down) every request.
///
/// # Errors
///
/// Returns an error for malformed, unsupported, or resource-limit-exceeding input.
pub fn from_wkb_structural(
    input: &[u8],
    limits: GeometryLimits,
) -> Result<DecodedWkb, GeometryError> {
    if input.len() > limits.max_input_bytes {
        return Err(GeometryError::InputLimitExceeded);
    }
    let mut reader = Reader {
        input,
        offset: 0,
        limits,
        coordinates: 0,
        saw_ewkb: false,
        root_dimension: None,
        mixed_dimensions: false,
        measured: false,
    };
    let (geometry, srid, dimension) = reader.geometry(0)?;
    if reader.mixed_dimensions {
        return Err(GeometryError::DimensionMismatch);
    }
    if reader.offset != input.len() {
        return Err(GeometryError::MalformedWkb);
    }
    verify_dimension(&geometry, dimension)?;
    geometry.validate_structure(limits)?;
    Ok(DecodedWkb {
        geometry,
        srid,
        dimension,
        ewkb: reader.saw_ewkb,
    })
}

fn verify_dimension(geometry: &Geometry, dimension: OutputDimension) -> Result<(), GeometryError> {
    let coordinate_ok = |coordinate: Coordinate| match dimension {
        OutputDimension::Two => coordinate.z.is_none(),
        OutputDimension::Three => coordinate.z.is_some(),
    };
    let mut valid = true;
    visit(geometry, &mut |coordinate| {
        valid &= coordinate_ok(coordinate);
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
        Geometry::Polygon(rings) | Geometry::MultiLineString(rings) => {
            rings.iter().flatten().copied().for_each(visitor);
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

struct Writer {
    bytes: Vec<u8>,
    order: WkbByteOrder,
    dimension: OutputDimension,
    ewkb: bool,
    max_bytes: usize,
}

impl Writer {
    fn geometry(&mut self, geometry: &Geometry, srid: Option<u32>) -> Result<(), GeometryError> {
        self.byte(match self.order {
            WkbByteOrder::BigEndian => 0,
            WkbByteOrder::LittleEndian => 1,
        })?;
        let base = geometry_type(geometry);
        let mut kind = if self.ewkb {
            base | match self.dimension {
                OutputDimension::Two => 0,
                OutputDimension::Three => 0x8000_0000,
            }
        } else {
            base + match self.dimension {
                OutputDimension::Two => 0,
                OutputDimension::Three => 1000,
            }
        };
        if srid.is_some() {
            kind |= 0x2000_0000;
        }
        self.u32(kind)?;
        if let Some(srid) = srid {
            self.u32(srid)?;
        }
        match geometry {
            Geometry::Point(point) => self.point(*point),
            Geometry::LineString(line) => self.line(line),
            Geometry::Polygon(polygon) => self.polygon(polygon),
            Geometry::MultiPoint(points) => {
                self.length(points.len())?;
                for point in points {
                    self.geometry(&Geometry::Point(*point), None)?;
                }
                Ok(())
            }
            Geometry::MultiLineString(lines) => {
                self.length(lines.len())?;
                for line in lines {
                    self.geometry(&Geometry::LineString(line.clone()), None)?;
                }
                Ok(())
            }
            Geometry::MultiPolygon(polygons) => {
                self.length(polygons.len())?;
                for polygon in polygons {
                    self.geometry(&Geometry::Polygon(polygon.clone()), None)?;
                }
                Ok(())
            }
            Geometry::GeometryCollection(geometries) => {
                self.length(geometries.len())?;
                for geometry in geometries {
                    self.geometry(geometry, None)?;
                }
                Ok(())
            }
        }
    }

    fn point(&mut self, point: Option<Coordinate>) -> Result<(), GeometryError> {
        let coordinate = point.unwrap_or(Coordinate {
            x: f64::NAN,
            y: f64::NAN,
            z: self
                .dimension
                .eq(&OutputDimension::Three)
                .then_some(f64::NAN),
        });
        self.coordinate(coordinate)
    }

    fn line(&mut self, line: &[Coordinate]) -> Result<(), GeometryError> {
        self.length(line.len())?;
        for coordinate in line {
            self.coordinate(*coordinate)?;
        }
        Ok(())
    }

    fn polygon(&mut self, polygon: &[LineString]) -> Result<(), GeometryError> {
        self.length(polygon.len())?;
        for ring in polygon {
            self.line(ring)?;
        }
        Ok(())
    }

    fn coordinate(&mut self, coordinate: Coordinate) -> Result<(), GeometryError> {
        self.f64(coordinate.x)?;
        self.f64(coordinate.y)?;
        if self.dimension == OutputDimension::Three {
            self.f64(coordinate.z.ok_or(GeometryError::DimensionMismatch)?)?;
        }
        Ok(())
    }

    fn length(&mut self, length: usize) -> Result<(), GeometryError> {
        self.u32(u32::try_from(length).map_err(|_| GeometryError::CoordinateLimitExceeded)?)
    }

    fn byte(&mut self, value: u8) -> Result<(), GeometryError> {
        self.extend(&[value])
    }

    fn u32(&mut self, value: u32) -> Result<(), GeometryError> {
        let bytes = match self.order {
            WkbByteOrder::BigEndian => value.to_be_bytes(),
            WkbByteOrder::LittleEndian => value.to_le_bytes(),
        };
        self.extend(&bytes)
    }

    fn f64(&mut self, value: f64) -> Result<(), GeometryError> {
        let bytes = match self.order {
            WkbByteOrder::BigEndian => value.to_be_bytes(),
            WkbByteOrder::LittleEndian => value.to_le_bytes(),
        };
        self.extend(&bytes)
    }

    fn extend(&mut self, bytes: &[u8]) -> Result<(), GeometryError> {
        if self.bytes.len().saturating_add(bytes.len()) > self.max_bytes {
            return Err(GeometryError::InputLimitExceeded);
        }
        self.bytes.extend_from_slice(bytes);
        Ok(())
    }
}

const fn geometry_type(geometry: &Geometry) -> u32 {
    match geometry {
        Geometry::Point(_) => 1,
        Geometry::LineString(_) => 2,
        Geometry::Polygon(_) => 3,
        Geometry::MultiPoint(_) => 4,
        Geometry::MultiLineString(_) => 5,
        Geometry::MultiPolygon(_) => 6,
        Geometry::GeometryCollection(_) => 7,
    }
}

struct Reader<'a> {
    input: &'a [u8],
    offset: usize,
    limits: GeometryLimits,
    coordinates: usize,
    saw_ewkb: bool,
    root_dimension: Option<OutputDimension>,
    mixed_dimensions: bool,
    measured: bool,
}

impl Reader<'_> {
    fn geometry(
        &mut self,
        depth: usize,
    ) -> Result<(Geometry, Option<u32>, OutputDimension), GeometryError> {
        if depth > self.limits.max_collection_depth {
            return Err(GeometryError::CollectionDepthExceeded);
        }
        let order = match self.byte()? {
            0 => WkbByteOrder::BigEndian,
            1 => WkbByteOrder::LittleEndian,
            _ => return Err(GeometryError::MalformedWkb),
        };
        let raw = self.u32(order)?;
        let ewkb = raw & 0xE000_0000 != 0;
        self.saw_ewkb |= ewkb;
        let iso = if ewkb { 0 } else { raw / 1000 };
        // Measures are read over: a map and the services show X, Y and Z only.
        self.measured = raw & 0x4000_0000 != 0 || matches!(iso, 2 | 3);
        let dimension = if raw & 0x8000_0000 != 0 || matches!(iso, 1 | 3) {
            OutputDimension::Three
        } else {
            OutputDimension::Two
        };
        if let Some(root_dimension) = self.root_dimension {
            self.mixed_dimensions |= root_dimension != dimension;
        } else {
            self.root_dimension = Some(dimension);
        }
        let kind = if ewkb { raw & 0x0000_FFFF } else { raw % 1000 };
        let srid = if raw & 0x2000_0000 != 0 {
            Some(self.u32(order)?)
        } else {
            None
        };
        let geometry = match kind {
            1 => Geometry::Point(self.point(order, dimension)?),
            2 => Geometry::LineString(self.line(order, dimension)?),
            3 => Geometry::Polygon(self.polygon(order, dimension)?),
            4 => {
                let length = self.count(order)?;
                let mut points = Vec::with_capacity(length);
                for _ in 0..length {
                    let (geometry, _, _) = self.geometry(depth + 1)?;
                    let Geometry::Point(point) = geometry else {
                        return Err(GeometryError::MalformedWkb);
                    };
                    points.push(point);
                }
                Geometry::MultiPoint(points)
            }
            5 => {
                let length = self.count(order)?;
                let mut lines = Vec::with_capacity(length);
                for _ in 0..length {
                    let (geometry, _, _) = self.geometry(depth + 1)?;
                    let Geometry::LineString(line) = geometry else {
                        return Err(GeometryError::MalformedWkb);
                    };
                    lines.push(line);
                }
                Geometry::MultiLineString(lines)
            }
            6 => {
                let length = self.count(order)?;
                let mut polygons = Vec::with_capacity(length);
                for _ in 0..length {
                    let (geometry, _, _) = self.geometry(depth + 1)?;
                    let Geometry::Polygon(polygon) = geometry else {
                        return Err(GeometryError::MalformedWkb);
                    };
                    polygons.push(polygon);
                }
                Geometry::MultiPolygon(polygons)
            }
            7 => {
                let length = self.count(order)?;
                let mut geometries = Vec::with_capacity(length);
                for _ in 0..length {
                    geometries.push(self.geometry(depth + 1)?.0);
                }
                Geometry::GeometryCollection(geometries)
            }
            _ => return Err(GeometryError::UnsupportedWkb),
        };
        Ok((geometry, srid, dimension))
    }

    fn coordinate(
        &mut self,
        order: WkbByteOrder,
        dimension: OutputDimension,
    ) -> Result<Coordinate, GeometryError> {
        let x = self.f64(order)?;
        let y = self.f64(order)?;
        let z = if dimension == OutputDimension::Three {
            Some(self.f64(order)?)
        } else {
            None
        };
        if self.measured {
            self.f64(order)?;
        }
        Ok(Coordinate { x, y, z })
    }

    fn point(
        &mut self,
        order: WkbByteOrder,
        dimension: OutputDimension,
    ) -> Result<Option<Coordinate>, GeometryError> {
        let coordinate = self.coordinate(order, dimension)?;
        if coordinate.x.is_nan() && coordinate.y.is_nan() && coordinate.z.is_none_or(f64::is_nan) {
            return Ok(None);
        }
        self.add_coordinate()?;
        Ok(Some(coordinate))
    }

    fn line(
        &mut self,
        order: WkbByteOrder,
        dimension: OutputDimension,
    ) -> Result<LineString, GeometryError> {
        let length = self.count(order)?;
        let mut line = Vec::with_capacity(length);
        for _ in 0..length {
            let coordinate = self.coordinate(order, dimension)?;
            self.add_coordinate()?;
            line.push(coordinate);
        }
        Ok(line)
    }

    fn polygon(
        &mut self,
        order: WkbByteOrder,
        dimension: OutputDimension,
    ) -> Result<Polygon, GeometryError> {
        let length = self.count(order)?;
        let mut polygon = Vec::with_capacity(length);
        for _ in 0..length {
            polygon.push(self.line(order, dimension)?);
        }
        Ok(polygon)
    }

    fn add_coordinate(&mut self) -> Result<(), GeometryError> {
        self.coordinates = self
            .coordinates
            .checked_add(1)
            .ok_or(GeometryError::CoordinateLimitExceeded)?;
        if self.coordinates > self.limits.max_coordinates {
            return Err(GeometryError::CoordinateLimitExceeded);
        }
        Ok(())
    }

    fn count(&mut self, order: WkbByteOrder) -> Result<usize, GeometryError> {
        let length = usize::try_from(self.u32(order)?).map_err(|_| GeometryError::MalformedWkb)?;
        if length > self.limits.max_coordinates {
            return Err(GeometryError::CoordinateLimitExceeded);
        }
        // The smallest item, an empty ring, takes four bytes: a false count must not reserve memory.
        if length > self.input.len().saturating_sub(self.offset) / 4 {
            return Err(GeometryError::MalformedWkb);
        }
        Ok(length)
    }

    fn byte(&mut self) -> Result<u8, GeometryError> {
        let value = *self
            .input
            .get(self.offset)
            .ok_or(GeometryError::MalformedWkb)?;
        self.offset += 1;
        Ok(value)
    }

    fn u32(&mut self, order: WkbByteOrder) -> Result<u32, GeometryError> {
        let bytes: [u8; 4] = self
            .take(4)?
            .try_into()
            .map_err(|_| GeometryError::MalformedWkb)?;
        Ok(match order {
            WkbByteOrder::BigEndian => u32::from_be_bytes(bytes),
            WkbByteOrder::LittleEndian => u32::from_le_bytes(bytes),
        })
    }

    fn f64(&mut self, order: WkbByteOrder) -> Result<f64, GeometryError> {
        let bytes: [u8; 8] = self
            .take(8)?
            .try_into()
            .map_err(|_| GeometryError::MalformedWkb)?;
        Ok(match order {
            WkbByteOrder::BigEndian => f64::from_be_bytes(bytes),
            WkbByteOrder::LittleEndian => f64::from_le_bytes(bytes),
        })
    }

    fn take(&mut self, length: usize) -> Result<&[u8], GeometryError> {
        let end = self
            .offset
            .checked_add(length)
            .ok_or(GeometryError::MalformedWkb)?;
        let bytes = self
            .input
            .get(self.offset..end)
            .ok_or(GeometryError::MalformedWkb)?;
        self.offset = end;
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collection() -> Geometry {
        Geometry::GeometryCollection(vec![
            Geometry::Point(Some(Coordinate::xy(1.0, 2.0))),
            Geometry::LineString(vec![Coordinate::xy(0.0, 0.0), Coordinate::xy(2.0, 3.0)]),
            Geometry::Point(None),
        ])
    }

    #[test]
    fn measures_are_read_over() {
        let wkb = |kind: u32, count: Option<u32>, values: &[f64]| {
            let mut bytes = vec![1];
            bytes.extend(kind.to_le_bytes());
            bytes.extend(count.iter().flat_map(|count| count.to_le_bytes()));
            bytes.extend(values.iter().flat_map(|value| value.to_le_bytes()));
            bytes
        };
        let read = |bytes: &[u8]| from_wkb(bytes, GeometryLimits::default());
        let raised = Coordinate {
            z: Some(5.0),
            ..Coordinate::xy(127.0, 37.0)
        };
        for (kind, values, expected) in [
            (0xC000_0001, &[127.0, 37.0, 5.0, 9.0][..], raised),
            (3001, &[127.0, 37.0, 5.0, 9.0], raised),
            (
                0x4000_0001,
                &[127.0, 37.0, 9.0],
                Coordinate::xy(127.0, 37.0),
            ),
            (2001, &[127.0, 37.0, 9.0], Coordinate::xy(127.0, 37.0)),
        ] {
            assert_eq!(
                read(&wkb(kind, None, values)).unwrap().geometry,
                Geometry::Point(Some(expected))
            );
        }
        assert_eq!(
            read(&wkb(2002, Some(2), &[0.0, 1.0, 9.0, 2.0, 3.0, 9.0]))
                .unwrap()
                .geometry,
            Geometry::LineString(vec![Coordinate::xy(0.0, 1.0), Coordinate::xy(2.0, 3.0)])
        );
        // A count the input cannot hold is refused before memory is reserved for it.
        assert_eq!(
            read(&wkb(2, Some(4_000_000), &[0.0])),
            Err(GeometryError::MalformedWkb)
        );
    }

    #[test]
    fn a_national_map_polygon_fits_the_limits() {
        let side = 2_000_000_u32;
        let mut ring = (0..side)
            .map(|x| Coordinate::xy(f64::from(x), 0.0))
            .collect::<Vec<_>>();
        ring.extend((0..side).rev().map(|x| Coordinate::xy(f64::from(x), 1.0)));
        ring.push(ring[0]);
        let geometry = Geometry::MultiPolygon(vec![vec![ring]]);
        let limits = GeometryLimits::default();
        let bytes = encode_wkb(&geometry, WkbOptions::default(), limits).unwrap();
        assert!(bytes.len() > 64_000_000);
        assert_eq!(
            from_wkb_structural(&bytes, limits).unwrap().geometry,
            geometry
        );
    }

    #[test]
    fn round_trips_both_byte_orders_and_empty_point() {
        for order in [WkbByteOrder::LittleEndian, WkbByteOrder::BigEndian] {
            let options = WkbOptions {
                byte_order: order,
                ..WkbOptions::default()
            };
            let bytes = to_wkb(&collection(), options, GeometryLimits::default()).unwrap();
            assert_eq!(
                from_wkb(&bytes, GeometryLimits::default())
                    .unwrap()
                    .geometry,
                collection()
            );
            assert_eq!(
                from_wkb(&bytes, GeometryLimits::default())
                    .unwrap()
                    .dimension,
                OutputDimension::Two
            );
        }
    }

    #[test]
    fn round_trips_three_dimensional_ewkb_with_srid() {
        let geometry = Geometry::Point(Some(Coordinate {
            x: 1.0,
            y: 2.0,
            z: Some(3.0),
        }));
        let options = WkbOptions {
            dimension: OutputDimension::Three,
            ewkb: true,
            srid: Some(4326),
            ..WkbOptions::default()
        };
        let decoded = from_wkb(
            &to_wkb(&geometry, options, GeometryLimits::default()).unwrap(),
            GeometryLimits::default(),
        )
        .unwrap();
        assert_eq!(decoded.geometry, geometry);
        assert_eq!(decoded.srid, Some(4326));
        assert_eq!(decoded.dimension, OutputDimension::Three);
        assert!(decoded.ewkb);
    }

    #[test]
    fn structural_encoder_is_explicitly_limited_to_backend_repair_boundaries() {
        let bow_tie = Geometry::Polygon(vec![vec![
            Coordinate::xy(0.0, 0.0),
            Coordinate::xy(1.0, 1.0),
            Coordinate::xy(0.0, 1.0),
            Coordinate::xy(1.0, 0.0),
            Coordinate::xy(0.0, 0.0),
        ]]);
        assert_eq!(
            to_wkb(&bow_tie, WkbOptions::default(), GeometryLimits::default()),
            Err(GeometryError::InvalidTopology)
        );
        let bytes =
            to_wkb_structural(&bow_tie, WkbOptions::default(), GeometryLimits::default()).unwrap();
        assert_eq!(
            from_wkb_structural(&bytes, GeometryLimits::default())
                .unwrap()
                .geometry,
            bow_tie
        );
        assert_eq!(
            from_wkb(&bytes, GeometryLimits::default()),
            Err(GeometryError::InvalidTopology)
        );
    }

    #[test]
    fn preserves_declared_dimension_for_empty_point() {
        let geometry = Geometry::Point(None);
        let bytes = to_wkb(
            &geometry,
            WkbOptions {
                dimension: OutputDimension::Three,
                ..WkbOptions::default()
            },
            GeometryLimits::default(),
        )
        .unwrap();
        let decoded = from_wkb(&bytes, GeometryLimits::default()).unwrap();
        assert_eq!(decoded.geometry, geometry);
        assert_eq!(decoded.dimension, OutputDimension::Three);
    }

    #[test]
    fn rejects_dimension_mismatch_truncation_and_trailing_bytes() {
        let geometry = Geometry::Point(Some(Coordinate {
            x: 1.0,
            y: 2.0,
            z: Some(3.0),
        }));
        assert_eq!(
            to_wkb(&geometry, WkbOptions::default(), GeometryLimits::default()),
            Err(GeometryError::DimensionMismatch)
        );
        assert_eq!(
            from_wkb(&[1, 1], GeometryLimits::default()),
            Err(GeometryError::MalformedWkb)
        );
        let mut bytes = to_wkb(
            &collection(),
            WkbOptions::default(),
            GeometryLimits::default(),
        )
        .unwrap();
        bytes.push(0);
        assert_eq!(
            from_wkb(&bytes, GeometryLimits::default()),
            Err(GeometryError::MalformedWkb)
        );
    }

    #[test]
    fn rejects_mixed_root_and_nested_declared_dimensions() {
        let three_dimensional =
            Geometry::GeometryCollection(vec![Geometry::Point(Some(Coordinate {
                x: 1.0,
                y: 2.0,
                z: Some(3.0),
            }))]);
        let mut two_dimensional_root = to_wkb(
            &three_dimensional,
            WkbOptions {
                dimension: OutputDimension::Three,
                ..WkbOptions::default()
            },
            GeometryLimits::default(),
        )
        .unwrap();
        two_dimensional_root[1..5].copy_from_slice(&7_u32.to_le_bytes());
        assert_eq!(
            from_wkb(&two_dimensional_root, GeometryLimits::default()),
            Err(GeometryError::DimensionMismatch)
        );

        let two_dimensional = Geometry::GeometryCollection(vec![Geometry::Point(None)]);
        let mut three_dimensional_root = to_wkb(
            &two_dimensional,
            WkbOptions::default(),
            GeometryLimits::default(),
        )
        .unwrap();
        three_dimensional_root[1..5].copy_from_slice(&1007_u32.to_le_bytes());
        assert_eq!(
            from_wkb(&three_dimensional_root, GeometryLimits::default()),
            Err(GeometryError::DimensionMismatch)
        );
    }
}
