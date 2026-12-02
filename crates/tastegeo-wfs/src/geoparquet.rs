//! `GeoParquet` 1.1: the `GetFeature` download, and reading an uploaded file into a `GeoPackage`.
//!
//! Geometries are WKB with X, Y order whatever the CRS, and the CRS is written as PROJJSON for the
//! systems the built-in transform engine knows. Like `FlatGeobuf` the download takes the whole
//! bounded feature list `GetFeature` already collected.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use bytes::Bytes;
use chrono::{DateTime, NaiveDate, NaiveDateTime, SecondsFormat};
use parquet::basic::{
    Compression, ConvertedType, LogicalType, Repetition, TimeUnit, Type as Physical,
};
use parquet::column::reader::{ColumnReader, ColumnReaderImpl};
use parquet::data_type::{
    BoolType, ByteArray, ByteArrayType, DataType as ParquetType, DoubleType, FixedLenByteArray,
    FixedLenByteArrayType, Int32Type, Int64Type,
};
use parquet::errors::ParquetError;
use parquet::file::metadata::KeyValue;
use parquet::file::properties::WriterProperties;
use parquet::file::reader::{FileReader as _, SerializedFileReader};
use parquet::file::writer::{SerializedFileWriter, SerializedRowGroupWriter};
use parquet::schema::types::{ColumnDescriptor, Type as SchemaType};
use serde_json::{Value as Json, json};
use tastegeo_crs::CrsId;
use tastegeo_datastore_api::{AttributeDescriptor, DataType, Feature, FeatureType, Value};
use tastegeo_geometry::{Geometry, GeometryLimits, OutputDimension, WkbOptions};

use crate::WfsError;
use crate::export::{feature_geometry, geopackage, plain_attributes};

pub(crate) const GEOPARQUET_CONTENT_TYPE: &str = "application/vnd.apache.parquet";
const ROW_GROUP: usize = 65_536;
/// Digits a Parquet decimal of 16 bytes holds.
const MAX_DIGITS: usize = 38;

// ── Coordinate reference systems ─────────────────────────────────────────────────────────────

fn epsg(code: u32) -> Json {
    json!({ "authority": "EPSG", "code": code })
}

fn geographic(code: u32) -> Json {
    let (name, datum, ellipsoid, flattening) = if code == 4326 {
        (
            "WGS 84",
            "World Geodetic System 1984",
            "WGS 84",
            298.257_223_563,
        )
    } else {
        (
            "Korea 2000",
            "Geocentric datum of Korea",
            "GRS 1980",
            298.257_222_101,
        )
    };
    json!({
        "type": "GeographicCRS",
        "name": name,
        "datum": {
            "type": "GeodeticReferenceFrame",
            "name": datum,
            "ellipsoid": { "name": ellipsoid, "semi_major_axis": 6_378_137, "inverse_flattening": flattening }
        },
        "coordinate_system": { "subtype": "ellipsoidal", "axis": [
            { "name": "Geodetic latitude", "abbreviation": "Lat", "direction": "north", "unit": "degree" },
            { "name": "Geodetic longitude", "abbreviation": "Lon", "direction": "east", "unit": "degree" }
        ] },
        "id": epsg(code)
    })
}

fn projected(name: &str, code: u32, base: u32, method: (&str, u32), values: [f64; 5]) -> Json {
    let parameter = |name: &str, code: u32, value: f64, unit: &str| json!({ "name": name, "value": value, "unit": unit, "id": epsg(code) });
    let [latitude, longitude, scale, east, north] = values;
    let mut parameters = vec![
        parameter("Latitude of natural origin", 8801, latitude, "degree"),
        parameter("Longitude of natural origin", 8802, longitude, "degree"),
    ];
    if method.1 == 9807 {
        parameters.push(parameter(
            "Scale factor at natural origin",
            8805,
            scale,
            "unity",
        ));
    }
    parameters.push(parameter("False easting", 8806, east, "metre"));
    parameters.push(parameter("False northing", 8807, north, "metre"));
    let mut axes = vec![
        json!({ "name": "Easting", "abbreviation": if code == 3857 { "X" } else { "Y" }, "direction": "east", "unit": "metre" }),
        json!({ "name": "Northing", "abbreviation": if code == 3857 { "Y" } else { "X" }, "direction": "north", "unit": "metre" }),
    ];
    if code != 3857 {
        axes.reverse();
    }
    json!({
        "type": "ProjectedCRS",
        "name": name,
        "base_crs": geographic(base),
        "conversion": {
            "name": name,
            "method": { "name": method.0, "id": epsg(method.1) },
            "parameters": parameters
        },
        "coordinate_system": { "subtype": "Cartesian", "axis": axes },
        "id": epsg(code)
    })
}

/// The PROJJSON of a CRS; `null` (unknown) for a code the transform engine has no definition of.
fn projjson(crs: CrsId) -> Json {
    const MERCATOR: (&str, u32) = ("Popular Visualisation Pseudo Mercator", 1024);
    const TRANSVERSE: (&str, u32) = ("Transverse Mercator", 9807);
    let mut definition = match crs {
        CrsId::Epsg(code @ (4326 | 4737)) => geographic(code),
        CrsId::Epsg(code @ 3857) => {
            let values = [0.0, 0.0, 1.0, 0.0, 0.0];
            projected("WGS 84 / Pseudo-Mercator", code, 4326, MERCATOR, values)
        }
        CrsId::Epsg(code @ 5179) => {
            let values = [38.0, 127.5, 0.9996, 1_000_000.0, 2_000_000.0];
            projected("Korea 2000 / Unified CS", code, 4737, TRANSVERSE, values)
        }
        CrsId::Epsg(code @ 5186) => {
            let values = [38.0, 127.0, 1.0, 200_000.0, 600_000.0];
            let name = "Korea 2000 / Central Belt 2010";
            projected(name, code, 4737, TRANSVERSE, values)
        }
        CrsId::Crs84 | CrsId::Epsg(_) | CrsId::UserDefinedTm(_) => return Json::Null,
    };
    definition["$schema"] = "https://proj.org/schemas/v0.7/projjson.schema.json".into();
    definition
}

// ── Writing ──────────────────────────────────────────────────────────────────────────────────

/// How an attribute is stored; dates and decimals fall back to text when a value does not fit.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Column {
    Boolean,
    Int32,
    Int64,
    Double,
    Date,
    Timestamp { utc: bool },
    Decimal { scale: usize },
    Text,
}

/// Days since 1970-01-01.
fn days(value: &str) -> Option<i32> {
    let date = NaiveDate::parse_from_str(value.trim_end_matches('Z'), "%Y-%m-%d").ok()?;
    i32::try_from((date - NaiveDate::default()).num_days()).ok()
}

/// Microseconds since 1970 and whether the value has a time zone.
fn microseconds(value: &str) -> Option<(i64, bool)> {
    if let Ok(at) = DateTime::parse_from_rfc3339(value) {
        return Some((at.timestamp_micros(), true));
    }
    NaiveDateTime::parse_from_str(&value.replace(' ', "T"), "%Y-%m-%dT%H:%M:%S%.f")
        .ok()
        .map(|at| (at.and_utc().timestamp_micros(), false))
}

/// The digits before and after the point of a plain decimal.
fn digits(value: &str) -> (usize, usize) {
    let value = value.trim_start_matches(['-', '+']);
    let (whole, fraction) = value.split_once('.').unwrap_or((value, ""));
    (whole.trim_start_matches('0').len(), fraction.len())
}

/// The unscaled number of a plain decimal with `scale` digits after the point.
fn unscaled(value: &str, scale: usize) -> Option<i128> {
    let (whole, fraction) = value.split_once('.').unwrap_or((value, ""));
    format!("{whole}{fraction:0<scale$}").parse().ok()
}

fn column(attribute: &AttributeDescriptor, features: &[Feature]) -> Column {
    let values = || {
        features
            .iter()
            .filter_map(|feature| feature.values.get(&attribute.name))
            .filter(|value| !matches!(value, Value::Null))
    };
    match attribute.data_type {
        DataType::Boolean => Column::Boolean,
        DataType::Int32 => Column::Int32,
        DataType::Int64 => Column::Int64,
        DataType::Float64 => Column::Double,
        DataType::Date
            if values().all(|value| matches!(value, Value::Date(text) if days(text).is_some())) =>
        {
            Column::Date
        }
        DataType::DateTime => {
            let mut zones = BTreeSet::new();
            let readable = values().all(|value| {
                matches!(value, Value::DateTime(text) if microseconds(text).is_some_and(|(_, utc)| { zones.insert(utc); true }))
            });
            match (readable, zones.len()) {
                (true, 0 | 1) => Column::Timestamp {
                    utc: zones.contains(&true) || zones.is_empty(),
                },
                _ => Column::Text,
            }
        }
        DataType::Decimal => {
            let (mut whole, mut scale) = (1, 0);
            for value in values() {
                let Value::Decimal(value) = value else {
                    return Column::Text;
                };
                let found = digits(&value.to_string());
                whole = whole.max(found.0);
                scale = scale.max(found.1);
            }
            if whole + scale <= MAX_DIGITS {
                Column::Decimal { scale }
            } else {
                Column::Text
            }
        }
        _ => Column::Text,
    }
}

fn field(name: &str, column: Column) -> Result<Arc<SchemaType>, ParquetError> {
    let (physical, logical) = match column {
        Column::Boolean => (Physical::BOOLEAN, None),
        Column::Int32 => (Physical::INT32, None),
        Column::Int64 => (Physical::INT64, None),
        Column::Double => (Physical::DOUBLE, None),
        Column::Date => (Physical::INT32, Some(LogicalType::Date)),
        Column::Timestamp { utc } => (
            Physical::INT64,
            Some(LogicalType::timestamp(utc, TimeUnit::MICROS)),
        ),
        Column::Decimal { .. } => (Physical::FIXED_LEN_BYTE_ARRAY, None),
        Column::Text => (Physical::BYTE_ARRAY, Some(LogicalType::String)),
    };
    let mut builder = SchemaType::primitive_type_builder(name, physical)
        .with_repetition(Repetition::OPTIONAL)
        .with_logical_type(logical);
    if let Column::Decimal { scale } = column {
        let (scale, precision) = (
            i32::try_from(scale).unwrap_or_default(),
            i32::try_from(MAX_DIGITS).unwrap_or_default(),
        );
        builder = builder
            .with_length(16)
            .with_precision(precision)
            .with_scale(scale)
            .with_logical_type(Some(LogicalType::decimal(scale, precision)));
    }
    builder.build().map(Arc::new)
}

/// One column of a row group; `None` is written as null.
fn write<T: ParquetType>(
    group: &mut SerializedRowGroupWriter<'_, Vec<u8>>,
    values: impl Iterator<Item = Option<T::T>>,
) -> Result<(), ParquetError> {
    let mut present = Vec::new();
    let mut levels = Vec::new();
    for value in values {
        levels.push(i16::from(value.is_some()));
        present.extend(value);
    }
    let mut column = group
        .next_column()?
        .ok_or_else(|| ParquetError::General("no column left".to_owned()))?;
    column
        .typed::<T>()
        .write_batch(&present, Some(&levels), None)?;
    column.close()
}

fn write_attribute(
    group: &mut SerializedRowGroupWriter<'_, Vec<u8>>,
    features: &[Feature],
    name: &str,
    column: Column,
) -> Result<(), ParquetError> {
    let values = features.iter().map(|feature| feature.values.get(name));
    match column {
        Column::Boolean => write::<BoolType>(
            group,
            values.map(|value| match value {
                Some(Value::Boolean(value)) => Some(*value),
                _ => None,
            }),
        ),
        Column::Int32 => write::<Int32Type>(
            group,
            values.map(|value| match value {
                Some(Value::Int32(value)) => Some(*value),
                _ => None,
            }),
        ),
        Column::Int64 => write::<Int64Type>(
            group,
            values.map(|value| match value {
                Some(Value::Int32(value)) => Some(i64::from(*value)),
                Some(Value::Int64(value)) => Some(*value),
                _ => None,
            }),
        ),
        Column::Double => write::<DoubleType>(
            group,
            values.map(|value| match value {
                Some(Value::Int32(value)) => Some(f64::from(*value)),
                Some(Value::Float64(value)) => Some(*value),
                _ => None,
            }),
        ),
        Column::Date => write::<Int32Type>(
            group,
            values.map(|value| match value {
                Some(Value::Date(value)) => days(value),
                _ => None,
            }),
        ),
        Column::Timestamp { .. } => write::<Int64Type>(
            group,
            values.map(|value| match value {
                Some(Value::DateTime(value)) => microseconds(value).map(|(at, _)| at),
                _ => None,
            }),
        ),
        Column::Decimal { scale } => write::<FixedLenByteArrayType>(
            group,
            values.map(|value| match value {
                Some(Value::Decimal(value)) => unscaled(&value.to_string(), scale)
                    .map(|value| FixedLenByteArray::from(value.to_be_bytes().to_vec())),
                _ => None,
            }),
        ),
        Column::Text => write::<ByteArrayType>(
            group,
            values.map(|value| {
                Some(match value? {
                    Value::Null | Value::Geometry(_) | Value::Binary(_) => return None,
                    Value::String(value) | Value::Date(value) | Value::DateTime(value) => {
                        ByteArray::from(value.as_str())
                    }
                    Value::Boolean(value) => ByteArray::from(value.to_string().into_bytes()),
                    Value::Int32(value) => ByteArray::from(value.to_string().into_bytes()),
                    Value::Int64(value) => ByteArray::from(value.to_string().into_bytes()),
                    Value::Float64(value) => ByteArray::from(value.to_string().into_bytes()),
                    Value::Decimal(value) => ByteArray::from(value.to_string().into_bytes()),
                })
            }),
        ),
    }
}

/// WKB in two dimensions, or in three when the coordinates have Z.
pub(crate) fn wkb(geometry: &Geometry) -> Result<(Vec<u8>, bool), WfsError> {
    let encode = |dimension| {
        let options = WkbOptions {
            dimension,
            ..WkbOptions::default()
        };
        tastegeo_geometry::to_wkb_structural(geometry, options, GeometryLimits::default())
    };
    if let Ok(bytes) = encode(OutputDimension::Two) {
        return Ok((bytes, false));
    }
    encode(OutputDimension::Three)
        .map(|bytes| (bytes, true))
        .map_err(|_| WfsError::InvalidQuery)
}

fn type_name(geometry: &Geometry, three: bool) -> String {
    let name = match geometry {
        Geometry::Point(_) => "Point",
        Geometry::LineString(_) => "LineString",
        Geometry::Polygon(_) => "Polygon",
        Geometry::MultiPoint(_) => "MultiPoint",
        Geometry::MultiLineString(_) => "MultiLineString",
        Geometry::MultiPolygon(_) => "MultiPolygon",
        Geometry::GeometryCollection(_) => "GeometryCollection",
    };
    format!("{name}{}", if three { " Z" } else { "" })
}

/// A `GeoParquet` file of the features (a plain Parquet file without a geometry attribute).
pub(crate) fn geoparquet(
    schema: &FeatureType,
    features: &[Feature],
    crs: Option<CrsId>,
    limit: usize,
) -> Result<Vec<u8>, WfsError> {
    if matches!(crs, Some(CrsId::UserDefinedTm(_))) {
        return Err(WfsError::InvalidParameter("SRSNAME"));
    }
    let failed = |_: ParquetError| WfsError::InvalidQuery;
    let columns = plain_attributes(schema)
        .map(|attribute| (attribute.name.as_str(), column(attribute, features)))
        .collect::<Vec<_>>();
    let geometry = schema.geometry_attribute.as_deref();
    let mut fields = columns
        .iter()
        .map(|(name, column)| field(name, *column))
        .collect::<Result<Vec<_>, _>>()
        .map_err(failed)?;
    if let Some(name) = geometry {
        fields.push(Arc::new(
            SchemaType::primitive_type_builder(name, Physical::BYTE_ARRAY)
                .with_repetition(Repetition::OPTIONAL)
                .build()
                .map_err(failed)?,
        ));
    }
    let root = SchemaType::group_type_builder("schema")
        .with_fields(fields)
        .build()
        .map_err(failed)?;
    let properties = WriterProperties::builder()
        .set_compression(Compression::ZSTD(parquet::basic::ZstdLevel::default()))
        .set_created_by("TASTEGEO".to_owned())
        .build();
    let mut writer = SerializedFileWriter::new(Vec::new(), Arc::new(root), Arc::new(properties))
        .map_err(failed)?;
    let mut types = BTreeSet::new();
    let mut bounds: Option<tastegeo_geometry::Envelope> = None;
    let mut three = false;
    for rows in features.chunks(ROW_GROUP) {
        let mut group = writer.next_row_group().map_err(failed)?;
        for (name, column) in &columns {
            write_attribute(&mut group, rows, name, *column).map_err(failed)?;
        }
        if geometry.is_some() {
            let mut shapes = Vec::with_capacity(rows.len());
            for feature in rows {
                shapes.push(match feature_geometry(schema, feature) {
                    Some(geometry) => {
                        let (bytes, z) = wkb(geometry)?;
                        three |= z;
                        types.insert(type_name(geometry, z));
                        if let Some(envelope) = geometry.envelope() {
                            bounds = Some(bounds.map_or(envelope, |bounds| {
                                bounds
                                    .expand(envelope.min_x, envelope.min_y)
                                    .expand(envelope.max_x, envelope.max_y)
                            }));
                        }
                        Some(ByteArray::from(bytes))
                    }
                    None => None,
                });
            }
            write::<ByteArrayType>(&mut group, shapes.into_iter()).map_err(failed)?;
        }
        group.close().map_err(failed)?;
        if writer.bytes_written() > limit {
            return Err(WfsError::OutputLimit);
        }
    }
    if let Some(name) = geometry {
        let mut column = json!({ "encoding": "WKB", "geometry_types": types });
        // Without a "crs" the coordinates are OGC:CRS84; null says that the CRS is not known.
        if crs != Some(CrsId::Crs84) {
            column["crs"] = crs.map_or(Json::Null, projjson);
        }
        // A box of three-dimensional geometries would need their heights.
        if let Some(bounds) = bounds.filter(|_| !three) {
            column["bbox"] = json!([bounds.min_x, bounds.min_y, bounds.max_x, bounds.max_y]);
        }
        let metadata = json!({
            "version": "1.1.0",
            "primary_column": name,
            "columns": BTreeMap::from([(name, column)]),
        });
        writer
            .append_key_value_metadata(KeyValue::new("geo".to_owned(), Some(metadata.to_string())));
    }
    let bytes = writer.into_inner().map_err(failed)?;
    (bytes.len() <= limit)
        .then_some(bytes)
        .ok_or(WfsError::OutputLimit)
}

// ── Reading ──────────────────────────────────────────────────────────────────────────────────

/// The EPSG code of a PROJJSON definition; WGS 84 longitude/latitude when there is none.
fn source_crs(column: &Json) -> Result<Option<CrsId>, String> {
    let Some(definition) = column.get("crs") else {
        return Ok(Some(CrsId::Epsg(4326)));
    };
    if definition.is_null() {
        return Ok(None);
    }
    let id = &definition["id"];
    let code = match &id["code"] {
        Json::String(code) => code.clone(),
        code => code.to_string(),
    };
    match (id["authority"].as_str(), code.parse()) {
        (Some("EPSG"), Ok(code)) => Ok(Some(CrsId::Epsg(code))),
        (Some("OGC"), _) if code == "CRS84" => Ok(Some(CrsId::Epsg(4326))),
        _ => Err("the CRS of the GeoParquet file has no EPSG code".to_owned()),
    }
}

fn date_time(seconds: i64, nanoseconds: i64) -> Value {
    DateTime::from_timestamp(
        seconds.saturating_add(nanoseconds.div_euclid(1_000_000_000)),
        u32::try_from(nanoseconds.rem_euclid(1_000_000_000)).unwrap_or_default(),
    )
    .map_or(Value::Null, |at| {
        // GeoPackage keeps date-times in UTC with milliseconds.
        Value::DateTime(at.to_rfc3339_opts(SecondsFormat::Millis, true))
    })
}

fn time(value: i64, per_second: i64) -> Value {
    let (seconds, rest) = (value / per_second, value % per_second);
    let micros = rest * (1_000_000 / per_second.min(1_000_000)) / (per_second / 1_000_000).max(1);
    Value::String(format!(
        "{:02}:{:02}:{:02}.{micros:06}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    ))
}

/// A decimal as a number when a double holds it exactly enough, else as text.
fn decimal(value: i128, descriptor: &ColumnDescriptor) -> Value {
    let scale = usize::try_from(descriptor.type_scale()).unwrap_or_default();
    let digits = format!("{:0>width$}", value.unsigned_abs(), width = scale + 1);
    let (whole, fraction) = digits.split_at(digits.len() - scale);
    let sign = if value < 0 { "-" } else { "" };
    let text = if fraction.is_empty() {
        format!("{sign}{whole}")
    } else {
        format!("{sign}{whole}.{fraction}")
    };
    if descriptor.type_precision() <= 15 {
        text.parse().map_or(Value::Null, Value::Float64)
    } else {
        Value::String(text)
    }
}

fn big_endian(bytes: &[u8]) -> Option<i128> {
    if bytes.is_empty() || bytes.len() > 16 {
        return None;
    }
    let fill = if bytes[0] & 0x80 == 0 { 0 } else { 0xff };
    let mut out = [fill; 16];
    out[16 - bytes.len()..].copy_from_slice(bytes);
    Some(i128::from_be_bytes(out))
}

/// What the values of a column mean, from its logical or (older writers) converted type.
enum Meaning {
    Plain,
    Unsigned,
    Decimal,
    Date,
    Time(i64),
    /// Ticks per second.
    Timestamp(i64),
    Text,
    Uuid,
    HalfFloat,
}

fn meaning(descriptor: &ColumnDescriptor) -> Meaning {
    let ticks = |unit: &TimeUnit| match unit {
        TimeUnit::MILLIS => 1_000,
        TimeUnit::MICROS => 1_000_000,
        TimeUnit::NANOS => 1_000_000_000,
    };
    match descriptor.logical_type_ref() {
        Some(LogicalType::String | LogicalType::Enum | LogicalType::Json) => return Meaning::Text,
        Some(LogicalType::Decimal(_)) => return Meaning::Decimal,
        Some(LogicalType::Date) => return Meaning::Date,
        Some(LogicalType::Time(time)) => return Meaning::Time(ticks(&time.unit)),
        Some(LogicalType::Timestamp(time)) => return Meaning::Timestamp(ticks(&time.unit)),
        Some(LogicalType::Integer(integer)) if !integer.is_signed => return Meaning::Unsigned,
        Some(LogicalType::Uuid) => return Meaning::Uuid,
        Some(LogicalType::Float16) => return Meaning::HalfFloat,
        _ => {}
    }
    match descriptor.converted_type() {
        ConvertedType::UTF8 | ConvertedType::ENUM | ConvertedType::JSON => Meaning::Text,
        ConvertedType::DECIMAL => Meaning::Decimal,
        ConvertedType::DATE => Meaning::Date,
        ConvertedType::TIME_MILLIS => Meaning::Time(1_000),
        ConvertedType::TIME_MICROS => Meaning::Time(1_000_000),
        ConvertedType::TIMESTAMP_MILLIS => Meaning::Timestamp(1_000),
        ConvertedType::TIMESTAMP_MICROS => Meaning::Timestamp(1_000_000),
        ConvertedType::UINT_8
        | ConvertedType::UINT_16
        | ConvertedType::UINT_32
        | ConvertedType::UINT_64 => Meaning::Unsigned,
        _ => Meaning::Plain,
    }
}

/// The attribute type of a column, or `None` for one that is left out (raw bytes).
fn attribute_type(descriptor: &ColumnDescriptor, meaning: &Meaning) -> Option<DataType> {
    Some(match (descriptor.physical_type(), meaning) {
        (_, Meaning::Decimal) if descriptor.type_precision() <= 15 => DataType::Float64,
        (_, Meaning::Decimal | Meaning::Time(_) | Meaning::Text | Meaning::Uuid) => {
            DataType::String
        }
        (_, Meaning::Date) => DataType::Date,
        (Physical::INT96, _) | (_, Meaning::Timestamp(_)) => DataType::DateTime,
        (Physical::BOOLEAN, _) => DataType::Boolean,
        (Physical::INT32, Meaning::Unsigned) | (Physical::INT64, _) => DataType::Int64,
        (Physical::INT32, _) => DataType::Int32,
        (Physical::FLOAT | Physical::DOUBLE, _) | (_, Meaning::HalfFloat) => DataType::Float64,
        (Physical::BYTE_ARRAY | Physical::FIXED_LEN_BYTE_ARRAY, _) => return None,
    })
}

/// Every value of a column of a row group, in row order.
fn read<T: ParquetType>(
    mut reader: ColumnReaderImpl<T>,
    descriptor: &ColumnDescriptor,
    rows: usize,
    convert: impl Fn(T::T) -> Result<Value, String>,
) -> Result<Vec<Value>, String> {
    let mut out = Vec::with_capacity(rows.min(ROW_GROUP));
    while out.len() < rows {
        let mut values = Vec::new();
        let mut levels = Vec::new();
        let (records, _, _) = reader
            .read_records(
                (rows - out.len()).min(ROW_GROUP),
                Some(&mut levels),
                None,
                &mut values,
            )
            .map_err(|error| format!("the GeoParquet file could not be read: {error}"))?;
        if records == 0 {
            return Err("the GeoParquet file ends early".to_owned());
        }
        if descriptor.max_def_level() == 0 {
            for value in values {
                out.push(convert(value)?);
            }
            continue;
        }
        let mut values = values.into_iter();
        for level in levels {
            out.push(if level == descriptor.max_def_level() {
                convert(values.next().ok_or("the GeoParquet file is damaged")?)?
            } else {
                Value::Null
            });
        }
    }
    Ok(out)
}

fn read_column(
    reader: ColumnReader,
    descriptor: &ColumnDescriptor,
    rows: usize,
) -> Result<Vec<Value>, String> {
    let meaning = meaning(descriptor);
    let bytes = |value: &[u8]| -> Result<Value, String> {
        Ok(match meaning {
            Meaning::Decimal => {
                big_endian(value).map_or(Value::Null, |value| decimal(value, descriptor))
            }
            Meaning::HalfFloat => value.try_into().map_or(Value::Null, |pair| {
                Value::Float64(half::f16::from_le_bytes(pair).to_f64())
            }),
            Meaning::Uuid => {
                let Ok(value) = <[u8; 16]>::try_from(value) else {
                    return Ok(Value::Null);
                };
                let hex = format!("{:032x}", u128::from_be_bytes(value));
                Value::String(format!(
                    "{}-{}-{}-{}-{}",
                    &hex[..8],
                    &hex[8..12],
                    &hex[12..16],
                    &hex[16..20],
                    &hex[20..]
                ))
            }
            Meaning::Text => Value::String(
                std::str::from_utf8(value)
                    .map_err(|_| "a text of the GeoParquet file is not UTF-8")?
                    .to_owned(),
            ),
            _ => Value::Binary(value.to_vec()),
        })
    };
    let integer = |value: i64| match meaning {
        Meaning::Decimal => decimal(i128::from(value), descriptor),
        Meaning::Time(ticks) => time(value, ticks),
        Meaning::Timestamp(ticks) => date_time(
            value.div_euclid(ticks),
            value.rem_euclid(ticks) * (1_000_000_000 / ticks),
        ),
        Meaning::Date => NaiveDate::default()
            .checked_add_signed(chrono::TimeDelta::days(value))
            .map_or(Value::Null, |date| {
                Value::Date(date.format("%Y-%m-%d").to_string())
            }),
        _ => Value::Int64(value),
    };
    match reader {
        ColumnReader::BoolColumnReader(reader) => {
            read(reader, descriptor, rows, |value| Ok(Value::Boolean(value)))
        }
        ColumnReader::Int32ColumnReader(reader) => read(reader, descriptor, rows, |value| {
            Ok(match meaning {
                Meaning::Plain => Value::Int32(value),
                Meaning::Unsigned => Value::Int64(i64::from(value.cast_unsigned())),
                _ => integer(i64::from(value)),
            })
        }),
        ColumnReader::Int64ColumnReader(reader) => read(reader, descriptor, rows, |value| {
            if value < 0 && matches!(meaning, Meaning::Unsigned) {
                return Err("an unsigned number of the GeoParquet file is too large".to_owned());
            }
            Ok(integer(value))
        }),
        ColumnReader::Int96ColumnReader(reader) => read(reader, descriptor, rows, |value| {
            let millis = value.to_millis();
            Ok(date_time(
                millis.div_euclid(1000),
                millis.rem_euclid(1000) * 1_000_000,
            ))
        }),
        ColumnReader::FloatColumnReader(reader) => read(reader, descriptor, rows, |value| {
            Ok(Value::Float64(f64::from(value)))
        }),
        ColumnReader::DoubleColumnReader(reader) => {
            read(reader, descriptor, rows, |value| Ok(Value::Float64(value)))
        }
        ColumnReader::ByteArrayColumnReader(reader) => {
            read(reader, descriptor, rows, |value| bytes(value.data()))
        }
        ColumnReader::FixedLenByteArrayColumnReader(reader) => {
            read(reader, descriptor, rows, |value| bytes(value.data()))
        }
    }
}

/// The rows of a file; `chosen` are the indexes of its attribute columns with their names.
fn read_features(
    reader: &SerializedFileReader<Bytes>,
    primary: &str,
    geometry_index: usize,
    chosen: &[(usize, String)],
) -> Result<Vec<Feature>, String> {
    let damaged = |error: ParquetError| format!("the GeoParquet file could not be read: {error}");
    let metadata = reader.metadata();
    let descriptor = metadata.file_metadata().schema_descr_ptr();
    let mut features = Vec::<Feature>::new();
    for at in 0..metadata.num_row_groups() {
        let group = reader.get_row_group(at).map_err(damaged)?;
        let rows = usize::try_from(group.metadata().num_rows())
            .map_err(|_| "the GeoParquet file is damaged")?;
        let start = features.len();
        let shapes = read_column(
            group.get_column_reader(geometry_index).map_err(damaged)?,
            &descriptor.column(geometry_index),
            rows,
        )?;
        for shape in shapes {
            let row = features.len() + 1;
            let geometry = match shape {
                Value::Binary(bytes) => Value::Geometry(
                    tastegeo_geometry::from_wkb(&bytes, GeometryLimits::default())
                        .map_err(|_| format!("the geometry of row {row} is not valid"))?
                        .geometry,
                ),
                _ => Value::Null,
            };
            features.push(Feature {
                id: row.to_string(),
                values: BTreeMap::from([(primary.to_owned(), geometry)]),
            });
        }
        for (index, name) in chosen {
            let values = read_column(
                group.get_column_reader(*index).map_err(damaged)?,
                &descriptor.column(*index),
                rows,
            )?;
            for (feature, value) in features[start..].iter_mut().zip(values) {
                feature.values.insert(name.clone(), value);
            }
        }
    }
    Ok(features)
}

/// Reads a `GeoParquet` file and writes it as a `GeoPackage` with one table, so it can be served
/// and edited as any other `GeoPackage`. Nested columns and raw bytes are left out, and a column
/// named `fid` is kept as `source_fid`.
///
/// shortcut: the whole file is read into memory (up to `limit` bytes uncompressed) and the table
/// has no spatial index, read row group by row group when larger files are needed.
///
/// # Errors
///
/// Returns a message for the caller when the file is not `GeoParquet` with WKB geometries, is too
/// large, or holds values a `GeoPackage` cannot keep.
pub fn geoparquet_to_geopackage(file: Bytes, table: &str, limit: usize) -> Result<Vec<u8>, String> {
    let damaged = |error: ParquetError| format!("the GeoParquet file could not be read: {error}");
    let reader = SerializedFileReader::new(file).map_err(damaged)?;
    let metadata = reader.metadata();
    let size = metadata.row_groups().iter().fold(0_i64, |sum, group| {
        sum.saturating_add(group.total_byte_size())
    });
    if usize::try_from(size).map_or(true, |size| size > limit) {
        return Err("the GeoParquet file is larger than this server accepts".to_owned());
    }
    let geo = metadata
        .file_metadata()
        .key_value_metadata()
        .and_then(|entries| entries.iter().find(|entry| entry.key == "geo"))
        .and_then(|entry| serde_json::from_str::<Json>(entry.value.as_deref()?).ok())
        .ok_or("the file has no GeoParquet metadata")?;
    let primary = geo["primary_column"]
        .as_str()
        .ok_or("the file has no GeoParquet metadata")?;
    let column = &geo["columns"][primary];
    if !column["encoding"]
        .as_str()
        .is_some_and(|encoding| encoding.eq_ignore_ascii_case("WKB"))
    {
        return Err("only GeoParquet files with WKB geometries are read".to_owned());
    }
    let crs = source_crs(column)?;

    let descriptor = metadata.file_metadata().schema_descr_ptr();
    let mut attributes = Vec::new();
    // The column of the file and the attribute it becomes.
    let mut chosen = Vec::new();
    let mut geometry_index = None;
    for (index, column) in descriptor.columns().iter().enumerate() {
        let name = column.name();
        if column.path().parts().len() != 1 || column.max_rep_level() != 0 {
            continue;
        }
        if name == primary {
            geometry_index = Some(index);
            continue;
        }
        let Some(data_type) = attribute_type(column, &meaning(column)) else {
            continue;
        };
        let name = if name.eq_ignore_ascii_case("fid") {
            "source_fid".to_owned()
        } else {
            name.to_owned()
        };
        chosen.push((index, name.clone()));
        attributes.push(AttributeDescriptor {
            name,
            data_type,
            nullable: true,
            write_mode: tastegeo_datastore_api::AttributeWriteMode::default(),
        });
    }
    let geometry_index = geometry_index.ok_or("the geometry column of the file is missing")?;
    attributes.push(AttributeDescriptor {
        name: primary.to_owned(),
        data_type: DataType::Geometry,
        nullable: true,
        write_mode: tastegeo_datastore_api::AttributeWriteMode::default(),
    });

    let features = read_features(&reader, primary, geometry_index, &chosen)?;
    let schema = FeatureType {
        name: table.to_owned(),
        attributes,
        geometry_attribute: Some(primary.to_owned()),
        crs,
    };
    geopackage(table, &schema, &features, crs, limit).map_err(|error| match error {
        WfsError::OutputLimit => {
            "the GeoParquet file is larger than this server accepts".to_owned()
        }
        _ => "the GeoParquet file could not be written as a GeoPackage".to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tastegeo_geometry::Coordinate;

    fn attribute(name: &str, data_type: DataType) -> AttributeDescriptor {
        AttributeDescriptor {
            name: name.to_owned(),
            data_type,
            nullable: true,
            write_mode: tastegeo_datastore_api::AttributeWriteMode::default(),
        }
    }

    fn schema() -> FeatureType {
        FeatureType {
            name: "demo:roads".to_owned(),
            attributes: vec![
                attribute("이름", DataType::String),
                attribute("fid", DataType::Int64),
                attribute("lanes", DataType::Int32),
                attribute("open", DataType::Boolean),
                attribute("length", DataType::Float64),
                attribute("cost", DataType::Decimal),
                attribute("built", DataType::Date),
                attribute("seen", DataType::DateTime),
                attribute("geom", DataType::Geometry),
            ],
            geometry_attribute: Some("geom".to_owned()),
            crs: Some(CrsId::Epsg(5186)),
        }
    }

    fn features(z: Option<f64>) -> Vec<Feature> {
        let point = |x, y| Coordinate { x, y, z };
        vec![
            Feature {
                id: "roads.1".to_owned(),
                values: BTreeMap::from([
                    ("이름".to_owned(), Value::String("세종대로".to_owned())),
                    ("fid".to_owned(), Value::Int64(70)),
                    ("lanes".to_owned(), Value::Int32(-6)),
                    ("open".to_owned(), Value::Boolean(true)),
                    ("length".to_owned(), Value::Float64(1.5)),
                    ("cost".to_owned(), Value::Decimal("-12.50".parse().unwrap())),
                    ("built".to_owned(), Value::Date("1968-03-04".to_owned())),
                    (
                        "seen".to_owned(),
                        Value::DateTime("2026-08-29T10:02:03.5+09:00".to_owned()),
                    ),
                    (
                        "geom".to_owned(),
                        Value::Geometry(Geometry::LineString(vec![
                            point(200_000.0, 500_000.0),
                            point(200_100.0, 500_300.0),
                        ])),
                    ),
                ]),
            },
            Feature {
                id: "roads.2".to_owned(),
                values: BTreeMap::from([("cost".to_owned(), Value::Decimal("3".parse().unwrap()))]),
            },
        ]
    }

    fn rows(package: &[u8], query: &str) -> Vec<String> {
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), package).unwrap();
        let connection = rusqlite::Connection::open(file.path()).unwrap();
        let mut statement = connection.prepare(query).unwrap();
        let count = statement.column_count();
        statement
            .query_map([], |row| {
                Ok((0..count)
                    .map(|index| format!("{:?}", row.get_ref(index).unwrap()))
                    .collect::<Vec<_>>()
                    .join("|"))
            })
            .unwrap()
            .map(Result::unwrap)
            .collect()
    }

    #[test]
    fn writes_geoparquet_and_reads_it_back_as_a_geopackage() {
        let bytes = geoparquet(&schema(), &features(None), schema().crs, 1 << 20).unwrap();
        assert_eq!(&bytes[..4], b"PAR1");
        let reader = SerializedFileReader::new(Bytes::from(bytes.clone())).unwrap();
        let metadata = reader.metadata().file_metadata().clone();
        assert_eq!(metadata.num_rows(), 2);
        let geo = metadata
            .key_value_metadata()
            .unwrap()
            .iter()
            .find(|one| one.key == "geo")
            .unwrap();
        let geo: Json = serde_json::from_str(geo.value.as_deref().unwrap()).unwrap();
        assert_eq!(geo["version"], "1.1.0");
        let column = &geo["columns"]["geom"];
        assert_eq!(column["geometry_types"], json!(["LineString"]));
        assert_eq!(
            column["bbox"],
            json!([200_000.0, 500_000.0, 200_100.0, 500_300.0])
        );
        assert_eq!(column["crs"]["id"]["code"], 5186);
        assert_eq!(
            column["crs"]["coordinate_system"]["axis"][0]["direction"],
            "north"
        );

        let package = geoparquet_to_geopackage(Bytes::from(bytes), "roads", 1 << 20).unwrap();
        assert_eq!(
            rows(
                &package,
                "SELECT 이름, source_fid, lanes, open, length, cost, built, seen, length(geom) FROM roads WHERE fid = 1"
            ),
            [format!(
                "Text({:?})|Integer(70)|Integer(-6)|Integer(1)|Real(1.5)|Text({:?})|Text({:?})|Text({:?})|Integer(81)",
                "세종대로".as_bytes(),
                b"-12.50",
                b"1968-03-04",
                b"2026-08-29T01:02:03.500Z"
            )]
        );
        assert_eq!(
            rows(&package, "SELECT 이름, geom, cost FROM roads WHERE fid = 2"),
            [format!("Null|Null|Text({:?})", b"3.00")]
        );
        assert_eq!(
            rows(&package, "SELECT srs_id, z FROM gpkg_geometry_columns"),
            ["Integer(5186)|Integer(0)"]
        );
    }

    #[test]
    fn keeps_heights_and_names_the_dimension() {
        let bytes = geoparquet(&schema(), &features(Some(7.0)), None, 1 << 20).unwrap();
        let reader = SerializedFileReader::new(Bytes::from(bytes.clone())).unwrap();
        let geo = reader
            .metadata()
            .file_metadata()
            .key_value_metadata()
            .unwrap()[0]
            .value
            .clone()
            .unwrap();
        let geo: Json = serde_json::from_str(&geo).unwrap();
        assert_eq!(
            geo["columns"]["geom"]["geometry_types"],
            json!(["LineString Z"])
        );
        assert_eq!(geo["columns"]["geom"]["crs"], Json::Null);
        assert!(geo["columns"]["geom"].get("bbox").is_none());
        let package = geoparquet_to_geopackage(Bytes::from(bytes), "roads", 1 << 20).unwrap();
        assert_eq!(
            rows(
                &package,
                "SELECT z, length(geom) FROM gpkg_geometry_columns, roads WHERE fid = 1"
            ),
            ["Integer(2)|Integer(97)"]
        );
    }

    #[test]
    fn explains_files_it_cannot_read() {
        let read = |bytes: Vec<u8>, limit| {
            geoparquet_to_geopackage(Bytes::from(bytes), "roads", limit).unwrap_err()
        };
        assert!(read(b"not parquet".to_vec(), 1 << 20).contains("could not be read"));
        let mut plain = schema();
        plain.geometry_attribute = None;
        plain.attributes.pop();
        let bytes = geoparquet(&plain, &features(None), None, 1 << 20).unwrap();
        assert!(read(bytes, 1 << 20).contains("no GeoParquet metadata"));
        let bytes = geoparquet(&schema(), &features(None), None, 1 << 20).unwrap();
        assert!(read(bytes, 16).contains("larger than this server accepts"));
        assert_eq!(
            geoparquet(&schema(), &features(None), None, 16),
            Err(WfsError::OutputLimit)
        );
        assert!(
            source_crs(&json!({ "crs": { "name": "local" } })).is_err(),
            "a CRS without a code would be published as another one"
        );
        assert_eq!(source_crs(&json!({})), Ok(Some(CrsId::Epsg(4326))));
    }

    #[test]
    fn values_that_do_not_fit_stay_text() {
        let one = |data_type, values: &[Value]| {
            let features = values
                .iter()
                .map(|value| Feature {
                    id: "1".to_owned(),
                    values: BTreeMap::from([("a".to_owned(), value.clone())]),
                })
                .collect::<Vec<_>>();
            column(&attribute("a", data_type), &features)
        };
        let number = |text: &str| Value::Decimal(text.parse().unwrap());
        let moment = |text: &str| Value::DateTime(text.to_owned());
        assert_eq!(
            one(DataType::Decimal, &[number("1.25"), number("1000")]),
            Column::Decimal { scale: 2 }
        );
        assert_eq!(
            one(DataType::Decimal, &[number(&"9".repeat(39))]),
            Column::Text
        );
        assert_eq!(
            one(DataType::DateTime, &[moment("2026-01-02T03:04:05")]),
            Column::Timestamp { utc: false }
        );
        assert_eq!(
            one(
                DataType::DateTime,
                &[
                    moment("2026-01-02T03:04:05"),
                    moment("2026-01-02T03:04:05Z")
                ]
            ),
            Column::Text
        );
        assert_eq!(
            one(DataType::Date, &[Value::Date("infinity".to_owned())]),
            Column::Text
        );
        assert_eq!(unscaled("-0.5", 2), Some(-50));
    }
}
