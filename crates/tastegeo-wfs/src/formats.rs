//! More download formats for WFS `GetFeature`: Excel workbooks (`excel2007`), DXF drawings and
//! `FlatGeobuf`. Like shapefiles and `GeoPackage` they take the whole bounded feature list
//! `GetFeature` already collected.
//!
//! - Excel: one sheet, a header row of attribute names, then one row per feature — the feature
//!   identifier, the attributes (numbers and booleans as such) and the geometry as WKT.
//! - DXF: an R12 ASCII drawing with one layer named after the type; points as `POINT`, lines and
//!   polygon rings as `POLYLINE` (rings closed). DXF carries no attributes.
//! - `FlatGeobuf`: the header with the attribute columns and CRS, then each feature (no spatial
//!   index), so the file streams in readers.

use std::fmt::Write as _;

use flatbuffers::{FlatBufferBuilder, WIPOffset};
use tastegeo_crs::CrsId;
use tastegeo_datastore_api::{DataType, Feature, FeatureType, Value};
use tastegeo_geometry::{Coordinate, Geometry, GeometryLimits, WktOptions};

use crate::WfsError;
use crate::export::{ZipWriter, crs_wkt, feature_geometry, file_base, plain_attributes};

// ── Excel ────────────────────────────────────────────────────────────────────────────────────

pub(crate) const XLSX_CONTENT_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
/// Rows a sheet holds (one is the header).
const XLSX_MAX_ROWS: usize = 1_048_575;
/// Characters a cell holds.
const XLSX_MAX_CELL: usize = 32_767;

/// XML text with the characters XML 1.0 forbids dropped and the rest escaped.
fn xml_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' | '\n' | '\r' => out.push(character),
            character if (character as u32) < 0x20 => {}
            character => out.push(character),
        }
    }
    out
}

/// `A`, `B`, … `Z`, `AA`, … for a zero-based column.
fn column_name(mut index: usize) -> String {
    let mut name = Vec::new();
    loop {
        #[allow(clippy::cast_possible_truncation, reason = "index % 26 is below 26")]
        name.push(b'A' + (index % 26) as u8);
        if index < 26 {
            break;
        }
        index = index / 26 - 1;
    }
    name.reverse();
    String::from_utf8(name).unwrap_or_default()
}

fn text_cell(row: &mut String, reference: &str, text: &str, style: u8) {
    let text = text.chars().take(XLSX_MAX_CELL).collect::<String>();
    let _ = write!(
        row,
        "<c r=\"{reference}\" t=\"inlineStr\"{}><is><t xml:space=\"preserve\">{}</t></is></c>",
        if style == 0 {
            String::new()
        } else {
            format!(" s=\"{style}\"")
        },
        xml_text(&text)
    );
}

fn wkt(geometry: &Geometry) -> Result<String, WfsError> {
    tastegeo_geometry::to_wkt(geometry, WktOptions::default(), GeometryLimits::default())
        .map_err(|_| WfsError::InvalidQuery)
}

/// An Excel workbook (Office Open XML) of the features.
pub(crate) fn xlsx(
    type_name: &str,
    schema: &FeatureType,
    features: &[Feature],
    limit: usize,
) -> Result<Vec<u8>, WfsError> {
    if features.len() > XLSX_MAX_ROWS {
        return Err(WfsError::OutputLimit);
    }
    let attributes = plain_attributes(schema).collect::<Vec<_>>();
    let mut sheet = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetViews><sheetView workbookViewId=\"0\"><pane ySplit=\"1\" topLeftCell=\"A2\" activePane=\"bottomLeft\" state=\"frozen\"/></sheetView></sheetViews><sheetData><row r=\"1\">",
    );
    let header = std::iter::once("id")
        .chain(attributes.iter().map(|attribute| attribute.name.as_str()))
        .chain(std::iter::once("geometry"));
    for (column, name) in header.enumerate() {
        text_cell(&mut sheet, &format!("{}1", column_name(column)), name, 1);
    }
    sheet.push_str("</row>");
    for (index, feature) in features.iter().enumerate() {
        let row_number = index + 2;
        let _ = write!(sheet, "<row r=\"{row_number}\">");
        let reference = |column: usize| format!("{}{row_number}", column_name(column));
        text_cell(&mut sheet, &reference(0), &feature.id, 0);
        for (offset, attribute) in attributes.iter().enumerate() {
            let at = reference(offset + 1);
            match feature.values.get(&attribute.name) {
                None | Some(Value::Null) => {}
                Some(Value::Boolean(flag)) => {
                    let _ = write!(
                        sheet,
                        "<c r=\"{at}\" t=\"b\"><v>{}</v></c>",
                        u8::from(*flag)
                    );
                }
                Some(Value::Int32(number)) => {
                    let _ = write!(sheet, "<c r=\"{at}\"><v>{number}</v></c>");
                }
                Some(Value::Int64(number)) => {
                    let _ = write!(sheet, "<c r=\"{at}\"><v>{number}</v></c>");
                }
                Some(Value::Float64(number)) if number.is_finite() => {
                    let _ = write!(sheet, "<c r=\"{at}\"><v>{number}</v></c>");
                }
                Some(value) => text_cell(&mut sheet, &at, &crate::csv_value(value)?, 0),
            }
        }
        if let Some(geometry) = feature_geometry(schema, feature) {
            text_cell(
                &mut sheet,
                &reference(attributes.len() + 1),
                &wkt(geometry)?,
                0,
            );
        }
        sheet.push_str("</row>");
        // Text compresses well; keep the uncompressed sheet within eight times the limit.
        if sheet.len() > limit.saturating_mul(8) {
            return Err(WfsError::OutputLimit);
        }
    }
    sheet.push_str("</sheetData></worksheet>");
    // Sheet names: at most 31 characters, none of `[]:*?/\`.
    let sheet_name = xml_text(
        &file_base(type_name)
            .chars()
            .filter(|character| !"[]:*?/\\".contains(*character))
            .take(31)
            .collect::<String>(),
    );
    let mut zip = ZipWriter::new();
    zip.add(
        "[Content_Types].xml",
        b"<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/><Override PartName=\"/xl/worksheets/sheet1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/><Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/></Types>",
    )?;
    zip.add(
        "_rels/.rels",
        b"<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>",
    )?;
    zip.add(
        "xl/workbook.xml",
        format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets><sheet name=\"{}\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>", if sheet_name.is_empty() { "features".to_owned() } else { sheet_name }).as_bytes(),
    )?;
    zip.add(
        "xl/_rels/workbook.xml.rels",
        b"<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet1.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/></Relationships>",
    )?;
    zip.add(
        "xl/styles.xml",
        b"<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><fonts count=\"2\"><font><sz val=\"11\"/><name val=\"Calibri\"/></font><font><b/><sz val=\"11\"/><name val=\"Calibri\"/></font></fonts><fills count=\"2\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill></fills><borders count=\"1\"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs><cellXfs count=\"2\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/><xf numFmtId=\"0\" fontId=\"1\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyFont=\"1\"/></cellXfs><cellStyles count=\"1\"><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/></cellStyles></styleSheet>",
    )?;
    zip.add("xl/worksheets/sheet1.xml", sheet.as_bytes())?;
    let bytes = zip.finish()?;
    (bytes.len() <= limit)
        .then_some(bytes)
        .ok_or(WfsError::OutputLimit)
}

// ── DXF ──────────────────────────────────────────────────────────────────────────────────────

pub(crate) const DXF_CONTENT_TYPE: &str = "application/dxf";

fn dxf_vertex(out: &mut String, kind: &str, layer: &str, coordinate: &Coordinate) {
    let _ = write!(
        out,
        "0\n{kind}\n8\n{layer}\n10\n{}\n20\n{}\n30\n{}\n",
        coordinate.x,
        coordinate.y,
        coordinate.z.unwrap_or(0.0)
    );
}

fn dxf_polyline(out: &mut String, layer: &str, points: &[Coordinate], closed: bool) {
    if points.len() < 2 {
        return;
    }
    // A closed ring repeats its first point; DXF closes it with the flag instead.
    let points = if closed && points.len() > 2 && points.first() == points.last() {
        &points[..points.len() - 1]
    } else {
        points
    };
    let _ = write!(
        out,
        "0\nPOLYLINE\n8\n{layer}\n66\n1\n70\n{}\n10\n0\n20\n0\n30\n0\n",
        u8::from(closed)
    );
    for point in points {
        dxf_vertex(out, "VERTEX", layer, point);
    }
    let _ = write!(out, "0\nSEQEND\n8\n{layer}\n");
}

fn dxf_geometry(out: &mut String, layer: &str, geometry: &Geometry) {
    match geometry {
        Geometry::Point(Some(point)) => dxf_vertex(out, "POINT", layer, point),
        Geometry::Point(None) => {}
        Geometry::MultiPoint(points) => {
            for point in points.iter().flatten() {
                dxf_vertex(out, "POINT", layer, point);
            }
        }
        Geometry::LineString(line) => dxf_polyline(out, layer, line, false),
        Geometry::MultiLineString(lines) => {
            for line in lines {
                dxf_polyline(out, layer, line, false);
            }
        }
        Geometry::Polygon(rings) => {
            for ring in rings {
                dxf_polyline(out, layer, ring, true);
            }
        }
        Geometry::MultiPolygon(polygons) => {
            for ring in polygons.iter().flatten() {
                dxf_polyline(out, layer, ring, true);
            }
        }
        Geometry::GeometryCollection(members) => {
            for member in members {
                dxf_geometry(out, layer, member);
            }
        }
    }
}

/// An R12 ASCII DXF drawing of the features' geometries.
pub(crate) fn dxf(
    type_name: &str,
    schema: &FeatureType,
    features: &[Feature],
    limit: usize,
) -> Result<Vec<u8>, WfsError> {
    let layer = file_base(type_name).to_uppercase();
    let mut out = format!(
        "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1009\n0\nENDSEC\n0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n70\n1\n0\nLAYER\n2\n{layer}\n70\n0\n62\n7\n6\nCONTINUOUS\n0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n"
    );
    for feature in features {
        if let Some(geometry) = feature_geometry(schema, feature) {
            dxf_geometry(&mut out, &layer, geometry);
        }
        if out.len() > limit {
            return Err(WfsError::OutputLimit);
        }
    }
    out.push_str("0\nENDSEC\n0\nEOF\n");
    (out.len() <= limit)
        .then(|| out.into_bytes())
        .ok_or(WfsError::OutputLimit)
}

// ── FlatGeobuf ───────────────────────────────────────────────────────────────────────────────

pub(crate) const FLATGEOBUF_CONTENT_TYPE: &str = "application/flatgeobuf";
const FLATGEOBUF_MAGIC: [u8; 8] = [0x66, 0x67, 0x62, 0x03, 0x66, 0x67, 0x62, 0x00];

/// A table field's vtable slot (`4 + 2 * field id`).
const fn slot(field: u16) -> u16 {
    4 + 2 * field
}

/// `FlatGeobuf`'s `GeometryType`.
fn geometry_type(geometry: &Geometry) -> u8 {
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

/// `FlatGeobuf`'s `ColumnType` of an attribute.
fn column_type(data_type: DataType) -> u8 {
    match data_type {
        DataType::Boolean => 2,
        DataType::Int32 => 5,
        DataType::Int64 => 7,
        DataType::Float64 => 10,
        DataType::Date | DataType::DateTime => 13,
        _ => 11,
    }
}

/// Coordinates and ring or line ends (counted in points) of a simple geometry.
fn flat_coordinates(rings: &[&[Coordinate]], xy: &mut Vec<f64>, ends: &mut Vec<u32>) {
    let mut count = 0_u32;
    for ring in rings {
        for point in *ring {
            xy.push(point.x);
            xy.push(point.y);
        }
        count = count.saturating_add(u32::try_from(ring.len()).unwrap_or(u32::MAX));
        ends.push(count);
    }
}

fn fgb_geometry(
    builder: &mut FlatBufferBuilder<'_>,
    geometry: &Geometry,
) -> WIPOffset<flatbuffers::TableFinishedWIPOffset> {
    let mut xy = Vec::new();
    let mut ends = Vec::new();
    let mut parts = Vec::new();
    match geometry {
        Geometry::Point(point) => {
            if let Some(point) = point {
                xy.extend([point.x, point.y]);
            }
        }
        Geometry::MultiPoint(points) => {
            for point in points.iter().flatten() {
                xy.extend([point.x, point.y]);
            }
        }
        Geometry::LineString(line) => flat_coordinates(&[line], &mut xy, &mut ends),
        Geometry::MultiLineString(lines) => {
            let lines = lines.iter().map(Vec::as_slice).collect::<Vec<_>>();
            flat_coordinates(&lines, &mut xy, &mut ends);
        }
        Geometry::Polygon(rings) => {
            let rings = rings.iter().map(Vec::as_slice).collect::<Vec<_>>();
            flat_coordinates(&rings, &mut xy, &mut ends);
        }
        Geometry::MultiPolygon(polygons) => {
            for polygon in polygons {
                parts.push(fgb_geometry(builder, &Geometry::Polygon(polygon.clone())));
            }
        }
        Geometry::GeometryCollection(members) => {
            for member in members {
                parts.push(fgb_geometry(builder, member));
            }
        }
    }
    // Ends only when a geometry has more than one ring or line.
    let ends = (ends.len() > 1).then(|| builder.create_vector(&ends));
    let xy = (!xy.is_empty()).then(|| builder.create_vector(&xy));
    let parts = (!parts.is_empty()).then(|| builder.create_vector(&parts));
    let table = builder.start_table();
    if let Some(ends) = ends {
        builder.push_slot_always(slot(0), ends);
    }
    if let Some(xy) = xy {
        builder.push_slot_always(slot(1), xy);
    }
    if let Some(parts) = parts {
        builder.push_slot_always(slot(7), parts);
    }
    builder.push_slot::<u8>(slot(6), geometry_type(geometry), 0);
    builder.end_table(table)
}

fn fgb_property(out: &mut Vec<u8>, column: u16, value: &Value) {
    let text = |out: &mut Vec<u8>, text: &str| {
        out.extend_from_slice(&column.to_le_bytes());
        out.extend_from_slice(&u32::try_from(text.len()).unwrap_or(u32::MAX).to_le_bytes());
        out.extend_from_slice(text.as_bytes());
    };
    match value {
        Value::Null | Value::Geometry(_) | Value::Binary(_) => {}
        Value::Boolean(flag) => {
            out.extend_from_slice(&column.to_le_bytes());
            out.push(u8::from(*flag));
        }
        Value::Int32(number) => {
            out.extend_from_slice(&column.to_le_bytes());
            out.extend_from_slice(&number.to_le_bytes());
        }
        Value::Int64(number) => {
            out.extend_from_slice(&column.to_le_bytes());
            out.extend_from_slice(&number.to_le_bytes());
        }
        Value::Float64(number) => {
            out.extend_from_slice(&column.to_le_bytes());
            out.extend_from_slice(&number.to_le_bytes());
        }
        Value::String(value) | Value::Date(value) | Value::DateTime(value) => text(out, value),
        Value::Decimal(value) => text(out, &value.to_string()),
    }
}

/// A `FlatGeobuf` file of the features (no spatial index).
#[allow(
    clippy::too_many_lines,
    reason = "the header and the features are written in one place"
)]
pub(crate) fn flatgeobuf(
    type_name: &str,
    schema: &FeatureType,
    features: &[Feature],
    crs: Option<CrsId>,
    limit: usize,
) -> Result<Vec<u8>, WfsError> {
    let attributes = plain_attributes(schema).collect::<Vec<_>>();
    if attributes.len() > usize::from(u16::MAX) {
        return Err(WfsError::OutputLimit);
    }
    let geometries = features
        .iter()
        .map(|feature| feature_geometry(schema, feature))
        .collect::<Vec<_>>();
    // One geometry type for the file when every feature has the same, else unknown (0).
    let mut kinds = geometries
        .iter()
        .flatten()
        .map(|geometry| geometry_type(geometry));
    let first = kinds.next().unwrap_or(0);
    let file_type = if kinds.all(|kind| kind == first) {
        first
    } else {
        0
    };
    let mut envelope = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for geometry in geometries.iter().flatten() {
        extend_envelope(&mut envelope, geometry);
    }

    let mut out = FLATGEOBUF_MAGIC.to_vec();
    let mut builder = FlatBufferBuilder::with_capacity(1024);
    let name = builder.create_string(&file_base(type_name));
    if matches!(crs, Some(CrsId::UserDefinedTm(_))) {
        return Err(WfsError::InvalidParameter("SRSNAME"));
    }
    let columns = attributes
        .iter()
        .map(|attribute| {
            let column_name = builder.create_string(&attribute.name);
            let table = builder.start_table();
            builder.push_slot_always(slot(0), column_name);
            builder.push_slot::<u8>(slot(1), column_type(attribute.data_type), 0);
            builder.push_slot::<bool>(slot(7), attribute.nullable, true);
            builder.end_table(table)
        })
        .collect::<Vec<_>>();
    let columns = builder.create_vector(&columns);
    let crs_table = crs.map(|crs| {
        let wkt = crs_wkt(crs).map(|wkt| builder.create_string(wkt));
        let organization = builder.create_string("EPSG");
        let code = match crs {
            CrsId::Crs84 => 4326,
            CrsId::UserDefinedTm(_) => 0,
            CrsId::Epsg(code) => i32::try_from(code).unwrap_or(0),
        };
        let table = builder.start_table();
        builder.push_slot_always(slot(0), organization);
        builder.push_slot::<i32>(slot(1), code, 0);
        if let Some(wkt) = wkt {
            builder.push_slot_always(slot(4), wkt);
        }
        builder.end_table(table)
    });
    let envelope = envelope[0]
        .is_finite()
        .then(|| builder.create_vector(&envelope));
    let header = builder.start_table();
    builder.push_slot_always(slot(0), name);
    if let Some(envelope) = envelope {
        builder.push_slot_always(slot(1), envelope);
    }
    builder.push_slot::<u8>(slot(2), file_type, 0);
    builder.push_slot_always(slot(7), columns);
    builder.push_slot::<u64>(
        slot(8),
        u64::try_from(features.len()).unwrap_or(u64::MAX),
        0,
    );
    // 0: no spatial index.
    builder.push_slot_always::<u16>(slot(9), 0);
    if let Some(crs_table) = crs_table {
        builder.push_slot_always(slot(10), crs_table);
    }
    let header = builder.end_table(header);
    builder.finish_size_prefixed(header, None);
    out.extend_from_slice(builder.finished_data());

    for (feature, geometry) in features.iter().zip(&geometries) {
        let mut properties = Vec::new();
        for (index, attribute) in attributes.iter().enumerate() {
            if let Some(value) = feature.values.get(&attribute.name) {
                fgb_property(
                    &mut properties,
                    u16::try_from(index).map_err(|_| WfsError::OutputLimit)?,
                    value,
                );
            }
        }
        let mut builder = FlatBufferBuilder::with_capacity(256);
        let geometry = geometry.map(|geometry| fgb_geometry(&mut builder, geometry));
        let properties = (!properties.is_empty()).then(|| builder.create_vector(&properties));
        let table = builder.start_table();
        if let Some(geometry) = geometry {
            builder.push_slot_always(slot(0), geometry);
        }
        if let Some(properties) = properties {
            builder.push_slot_always(slot(1), properties);
        }
        let table = builder.end_table(table);
        builder.finish_size_prefixed(table, None);
        out.extend_from_slice(builder.finished_data());
        if out.len() > limit {
            return Err(WfsError::OutputLimit);
        }
    }
    Ok(out)
}

fn extend_envelope(envelope: &mut [f64; 4], geometry: &Geometry) {
    let mut add = |point: &Coordinate| {
        envelope[0] = envelope[0].min(point.x);
        envelope[1] = envelope[1].min(point.y);
        envelope[2] = envelope[2].max(point.x);
        envelope[3] = envelope[3].max(point.y);
    };
    match geometry {
        Geometry::Point(point) => point.iter().for_each(&mut add),
        Geometry::MultiPoint(points) => points.iter().flatten().for_each(&mut add),
        Geometry::LineString(line) => line.iter().for_each(&mut add),
        Geometry::MultiLineString(lines) | Geometry::Polygon(lines) => {
            lines.iter().flatten().for_each(&mut add);
        }
        Geometry::MultiPolygon(polygons) => polygons.iter().flatten().flatten().for_each(&mut add),
        Geometry::GeometryCollection(members) => {
            for member in members {
                extend_envelope(envelope, member);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use tastegeo_datastore_api::AttributeDescriptor;

    use super::*;

    fn schema() -> FeatureType {
        let attribute = |name: &str, data_type| AttributeDescriptor {
            name: name.into(),
            data_type,
            nullable: true,
            write_mode: tastegeo_datastore_api::AttributeWriteMode::default(),
        };
        FeatureType {
            name: "roads".into(),
            attributes: vec![
                attribute("name", DataType::String),
                attribute("lanes", DataType::Int32),
                attribute("toll", DataType::Boolean),
                attribute("geom", DataType::Geometry),
            ],
            geometry_attribute: Some("geom".into()),
            crs: Some(CrsId::Epsg(4326)),
        }
    }

    fn point(x: f64, y: f64) -> Coordinate {
        Coordinate { x, y, z: None }
    }

    fn features() -> Vec<Feature> {
        vec![
            Feature {
                id: "roads.1".into(),
                values: BTreeMap::from([
                    ("name".into(), Value::String("강변 <A&B>".into())),
                    ("lanes".into(), Value::Int32(4)),
                    ("toll".into(), Value::Boolean(false)),
                    (
                        "geom".into(),
                        Value::Geometry(Geometry::LineString(vec![
                            point(0.0, 0.0),
                            point(1.0, 2.0),
                        ])),
                    ),
                ]),
            },
            Feature {
                id: "roads.2".into(),
                values: BTreeMap::from([
                    ("lanes".into(), Value::Int32(6)),
                    (
                        "geom".into(),
                        Value::Geometry(Geometry::Polygon(vec![vec![
                            point(0.0, 0.0),
                            point(2.0, 0.0),
                            point(2.0, 2.0),
                            point(0.0, 0.0),
                        ]])),
                    ),
                ]),
            },
        ]
    }

    /// The files written to `TASTEGEO_FORMATS_DIR`, for checks with other readers.
    fn keep(name: &str, bytes: &[u8]) {
        if let Ok(directory) = std::env::var("TASTEGEO_FORMATS_DIR") {
            std::fs::write(std::path::Path::new(&directory).join(name), bytes).unwrap();
        }
    }

    #[test]
    fn writes_an_excel_workbook() {
        let bytes = xlsx("demo:roads", &schema(), &features(), 1 << 20).unwrap();
        keep("roads.xlsx", &bytes);
        assert!(bytes.starts_with(b"PK\x03\x04"));
        assert_eq!(column_name(0), "A");
        assert_eq!(column_name(25), "Z");
        assert_eq!(column_name(26), "AA");
        assert_eq!(column_name(702), "AAA");
        assert_eq!(xml_text("a\u{1}<b>"), "a&lt;b&gt;");
    }

    #[test]
    fn writes_a_dxf_drawing() {
        let text =
            String::from_utf8(dxf("demo:roads", &schema(), &features(), 1 << 20).unwrap()).unwrap();
        keep("roads.dxf", text.as_bytes());
        assert!(text.starts_with("0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1009\n"));
        assert!(text.ends_with("0\nENDSEC\n0\nEOF\n"));
        assert_eq!(text.matches("0\nPOLYLINE\n").count(), 2);
        // The ring's repeated last point is left out; the closed flag closes it.
        assert_eq!(text.matches("0\nVERTEX\n").count(), 2 + 3);
        assert!(text.contains("0\nPOLYLINE\n8\nROADS\n66\n1\n70\n1\n"));
    }

    /// A minimal `FlatBuffers` reader for the tests: tables, fields, strings and vectors.
    struct Buffer<'a>(&'a [u8]);

    impl Buffer<'_> {
        fn u32_at(&self, at: usize) -> usize {
            u32::from_le_bytes(self.0[at..at + 4].try_into().unwrap()) as usize
        }

        fn root(&self) -> usize {
            self.u32_at(0)
        }

        /// The position of a table field, if present.
        fn field(&self, table: usize, field: u16) -> Option<usize> {
            let offset = i32::from_le_bytes(self.0[table..table + 4].try_into().unwrap());
            let vtable =
                usize::try_from(i64::try_from(table).unwrap() - i64::from(offset)).unwrap();
            let size = u16::from_le_bytes(self.0[vtable..vtable + 2].try_into().unwrap());
            let at = usize::from(slot(field));
            if at + 2 > usize::from(size) {
                return None;
            }
            let relative =
                u16::from_le_bytes(self.0[vtable + at..vtable + at + 2].try_into().unwrap());
            (relative != 0).then(|| table + usize::from(relative))
        }

        fn indirect(&self, at: usize) -> usize {
            at + self.u32_at(at)
        }

        fn bytes(&self, at: usize) -> &[u8] {
            let start = self.indirect(at);
            let length = self.u32_at(start);
            &self.0[start + 4..start + 4 + length]
        }

        fn table_vector(&self, at: usize) -> Vec<usize> {
            let start = self.indirect(at);
            (0..self.u32_at(start))
                .map(|index| self.indirect(start + 4 + 4 * index))
                .collect()
        }
    }

    #[test]
    fn writes_flatgeobuf_header_and_features() {
        let bytes = flatgeobuf(
            "demo:roads",
            &schema(),
            &features(),
            Some(CrsId::Epsg(4326)),
            1 << 20,
        )
        .unwrap();
        keep("roads.fgb", &bytes);
        assert_eq!(&bytes[..8], &FLATGEOBUF_MAGIC);
        let header_size = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
        let header = Buffer(&bytes[12..12 + header_size]);
        let table = header.root();
        assert_eq!(header.bytes(header.field(table, 0).unwrap()), b"roads");
        assert_eq!(
            header.field(table, 2),
            None,
            "mixed types: unknown (the default)"
        );
        let count = header.field(table, 8).unwrap();
        assert_eq!(
            u64::from_le_bytes(header.0[count..count + 8].try_into().unwrap()),
            2
        );
        let index = header.field(table, 9).unwrap();
        assert_eq!(&header.0[index..index + 2], &[0, 0]);
        let columns = header.table_vector(header.field(table, 7).unwrap());
        assert_eq!(columns.len(), 3);
        assert_eq!(header.bytes(header.field(columns[1], 0).unwrap()), b"lanes");
        assert_eq!(header.0[header.field(columns[1], 1).unwrap()], 5);
        let crs = header.indirect(header.field(table, 10).unwrap());
        let code = header.field(crs, 1).unwrap();
        assert_eq!(
            i32::from_le_bytes(header.0[code..code + 4].try_into().unwrap()),
            4326
        );

        // The first feature: a line of two points with three properties.
        let at = 12 + header_size;
        let feature_size = u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        let feature = Buffer(&bytes[at + 4..at + 4 + feature_size]);
        let table = feature.root();
        let geometry = feature.indirect(feature.field(table, 0).unwrap());
        let xy = feature.bytes(feature.field(geometry, 1).unwrap());
        let start = feature.indirect(feature.field(geometry, 1).unwrap());
        assert_eq!(feature.u32_at(start), 4);
        let values = (0..4)
            .map(|index| {
                f64::from_le_bytes(
                    feature.0[start + 4 + 8 * index..start + 12 + 8 * index]
                        .try_into()
                        .unwrap(),
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(values, [0.0, 0.0, 1.0, 2.0]);
        assert_eq!(xy.len(), 4, "the length counts doubles");
        assert_eq!(feature.0[feature.field(geometry, 6).unwrap()], 2);
        let properties = feature.bytes(feature.field(table, 1).unwrap());
        // name (column 0, string), lanes (1, int), toll (2, bool).
        assert_eq!(&properties[..2], &0_u16.to_le_bytes());
        let length = u32::from_le_bytes(properties[2..6].try_into().unwrap()) as usize;
        assert_eq!(
            std::str::from_utf8(&properties[6..6 + length]).unwrap(),
            "강변 <A&B>"
        );
        assert_eq!(&properties[6 + length..6 + length + 6], &[1, 0, 4, 0, 0, 0]);
        assert_eq!(&properties[6 + length + 6..], &[2, 0, 0]);
    }
}
