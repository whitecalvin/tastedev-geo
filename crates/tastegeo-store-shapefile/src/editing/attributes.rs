//! Field-local edits preserve raw bytes of every attribute that was not changed.
use super::super::{ShapefileEncoding, Value};
use chrono::{DateTime, Datelike, NaiveDate, NaiveDateTime};
use tastegeo_datastore_api::StoreError;

#[derive(Clone)]
pub(super) struct Field {
    pub name: String,
    pub kind: u8,
    pub offset: usize,
    pub width: usize,
    pub precision: usize,
}
pub(super) fn fields(header: &[u8], encoding: ShapefileEncoding) -> Result<Vec<Field>, StoreError> {
    let mut result = Vec::new();
    let mut offset = 1;
    let (descriptors, remainder) = header
        .get(32..header.len().saturating_sub(1))
        .ok_or(StoreError::InvalidSchema)?
        .as_chunks::<32>();
    if !remainder.is_empty() {
        return Err(StoreError::InvalidSchema);
    }
    for item in descriptors {
        let end = item[..11].iter().position(|b| *b == 0).unwrap_or(11);
        let name = super::super::dbf_descriptor_name(&item[..end], encoding)?;
        let width = usize::from(item[16]);
        if width == 0 {
            return Err(StoreError::InvalidSchema);
        }
        result.push(Field {
            name,
            kind: item[11],
            offset,
            width,
            precision: usize::from(item[17]),
        });
        offset += width;
    }
    Ok(result)
}
fn invalid<T>(_: T) -> StoreError {
    StoreError::InvalidFeature
}
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "round-trip comparison rejects lossy conversions"
)]
fn exact_float(v: i64) -> Result<f64, StoreError> {
    let f = v as f64;
    if f as i128 != i128::from(v) {
        return Err(StoreError::InvalidFeature);
    }
    Ok(f)
}
pub(super) fn encode(
    field: &Field,
    value: &Value,
    encoding: ShapefileEncoding,
    timezone: Option<super::super::temporal::DbfTimezone>,
) -> Result<Vec<u8>, StoreError> {
    if matches!(value, Value::Null) {
        return match field.kind {
            b'C' | b'N' | b'F' | b'D' => Ok(vec![b' '; field.width]),
            b'L' => Ok(vec![b'?'; field.width]),
            _ => Err(StoreError::InvalidFeature),
        };
    }
    let mut bytes = match (field.kind, value) {
        (b'C', Value::String(s)) => {
            if encoding == ShapefileEncoding::Iso8859_1 {
                s.chars()
                    .map(|c| u8::try_from(u32::from(c)).map_err(invalid))
                    .collect::<Result<Vec<_>, _>>()?
            } else {
                let (bytes, _, errors) = encoding.encoding().encode(s);
                if errors {
                    return Err(StoreError::InvalidFeature);
                }
                bytes.into_owned()
            }
        }
        (b'N' | b'F', Value::Int64(v)) => {
            if field.precision == 0 {
                v.to_string().into_bytes()
            } else {
                format!("{v}.{}", "0".repeat(field.precision)).into_bytes()
            }
        }
        (b'N' | b'F', Value::Int32(v)) => {
            if field.precision == 0 {
                v.to_string().into_bytes()
            } else {
                format!("{v}.{}", "0".repeat(field.precision)).into_bytes()
            }
        }
        (b'N' | b'F', Value::Float64(v)) if v.is_finite() => {
            format!("{v:.precision$}", precision = field.precision).into_bytes()
        }
        (b'L', Value::Boolean(v)) => vec![if *v { b'T' } else { b'F' }],
        (b'I', Value::Int32(v)) => v.to_le_bytes().to_vec(),
        (b'I', Value::Int64(v)) => i32::try_from(*v).map_err(invalid)?.to_le_bytes().to_vec(),
        (b'B' | b'O', Value::Float64(v)) if v.is_finite() => v.to_le_bytes().to_vec(),
        (b'B' | b'O', Value::Int32(v)) => f64::from(*v).to_le_bytes().to_vec(),
        (b'B' | b'O', Value::Int64(v)) => exact_float(*v)?.to_le_bytes().to_vec(),
        (b'D', Value::Date(s)) => {
            let date = NaiveDate::parse_from_str(
                s.get(..10).ok_or(StoreError::InvalidFeature)?,
                "%Y-%m-%d",
            )
            .map_err(invalid)?;
            if !(0..=9999).contains(&date.year()) {
                return Err(StoreError::InvalidFeature);
            }
            format!("{:04}{:02}{:02}", date.year(), date.month(), date.day()).into_bytes()
        }
        (b'D', Value::DateTime(s)) => {
            let date = timezone.ok_or(StoreError::InvalidFeature)?.write_date(s)?;
            format!("{:04}{:02}{:02}", date.year(), date.month(), date.day()).into_bytes()
        }
        (b'T' | b'@', Value::DateTime(s)) => {
            let value = DateTime::parse_from_rfc3339(s)
                .map(|v| v.timestamp_millis())
                .or_else(|_| {
                    NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S%.f")
                        .map(|v| v.and_utc().timestamp_millis())
                })
                .map_err(invalid)?;
            let day = u32::try_from(value.div_euclid(86_400_000) + 2_440_588).map_err(invalid)?;
            let millis = u32::try_from(value.rem_euclid(86_400_000)).map_err(invalid)?;
            [day.to_le_bytes(), millis.to_le_bytes()].concat()
        }
        (b'Y', Value::Int32(v)) => i64::from(*v)
            .checked_mul(10_000)
            .ok_or(StoreError::InvalidFeature)?
            .to_le_bytes()
            .to_vec(),
        (b'Y', Value::Int64(v)) => v
            .checked_mul(10_000)
            .ok_or(StoreError::InvalidFeature)?
            .to_le_bytes()
            .to_vec(),
        (b'Y', Value::Float64(v)) => currency(*v)?.to_le_bytes().to_vec(),
        _ => return Err(StoreError::InvalidFeature),
    };
    if bytes.len() > field.width {
        return Err(StoreError::InvalidFeature);
    }
    if matches!(field.kind, b'N' | b'F') {
        let mut padded = vec![b' '; field.width - bytes.len()];
        padded.extend(bytes);
        bytes = padded;
    } else if field.kind == b'C' {
        bytes.resize(field.width, b' ');
    } else if bytes.len() != field.width {
        return Err(StoreError::InvalidFeature);
    }
    Ok(bytes)
}
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "checked integer bounds and exact currency read-back guard"
)]
#[expect(
    clippy::float_cmp,
    reason = "currency writes require exact read-back, never approximate acceptance"
)]
fn currency(value: f64) -> Result<i64, StoreError> {
    let scaled = (value * 10_000.0).round();
    if !scaled.is_finite() || scaled < i64::MIN as f64 || scaled >= -(i64::MIN as f64) {
        return Err(StoreError::InvalidFeature);
    }
    let result = scaled as i64;
    if result as f64 / 10_000.0 != value {
        return Err(StoreError::InvalidFeature);
    }
    Ok(result)
}
