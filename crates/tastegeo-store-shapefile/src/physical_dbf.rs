//! Read deletion flags by physical record number. The dbase iterator skips deleted
//! records, so pairing its next result with a sought shape can associate different rows.
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufReader, Cursor, Read, Seek, SeekFrom};
use std::path::Path;

use tastegeo_datastore_api::{StoreError, Value};

struct ScalarField {
    character: bool,
    datetime: bool,
    name: String,
    offset: usize,
    width: usize,
}

fn scalar_fields(
    header: &[u8],
    record_bytes: u64,
    encoding: super::ShapefileEncoding,
) -> Result<Vec<ScalarField>, StoreError> {
    let descriptors = header
        .get(32..header.len().saturating_sub(1))
        .ok_or(StoreError::InvalidSchema)?;
    if descriptors.len() % 32 != 0 {
        return Err(StoreError::InvalidSchema);
    }
    let mut offset = 1_usize;
    let mut fields = Vec::new();
    for descriptor in descriptors.as_chunks::<32>().0 {
        let width = usize::from(descriptor[16]);
        if width == 0 || offset + width > usize::try_from(record_bytes).unwrap_or(0) {
            return Err(StoreError::InvalidSchema);
        }
        if (descriptor[11] == b'N' && descriptor[17] == 0) || matches!(descriptor[11], b'C' | b'T')
        {
            let end = descriptor[..11].iter().position(|b| *b == 0).unwrap_or(11);
            let name = super::dbf_descriptor_name(&descriptor[..end], encoding)?;
            fields.push(ScalarField {
                character: descriptor[11] == b'C',
                datetime: descriptor[11] == b'T',
                name,
                offset,
                width,
            });
        }
        offset += width;
    }
    Ok(fields)
}

pub(super) struct PhysicalDbf {
    reader: BufReader<File>,
    header_bytes: u64,
    record_bytes: u64,
    records: u64,
    header: Vec<u8>,
    empty_attributes: bool,
    scalar_fields: Vec<ScalarField>,
}

impl PhysicalDbf {
    pub(super) fn header(&self) -> &[u8] {
        &self.header
    }
    pub(super) fn raw_record(&mut self, index: u64) -> Result<Vec<u8>, StoreError> {
        if index >= self.records {
            return Err(StoreError::InvalidQuery);
        }
        if self.empty_attributes {
            return Ok(vec![b' ']);
        }
        let offset = self
            .header_bytes
            .checked_add(
                index
                    .checked_mul(self.record_bytes)
                    .ok_or(StoreError::Backend)?,
            )
            .ok_or(StoreError::Backend)?;
        self.reader
            .seek(SeekFrom::Start(offset))
            .map_err(|_| StoreError::Backend)?;
        let mut bytes =
            vec![0; usize::try_from(self.record_bytes).map_err(|_| StoreError::Backend)?];
        self.reader
            .read_exact(&mut bytes)
            .map_err(|_| StoreError::Backend)?;
        Ok(bytes)
    }
    pub(super) fn open(
        path: &Path,
        shape_count: usize,
        encoding: super::ShapefileEncoding,
    ) -> Result<Self, StoreError> {
        let file = File::open(super::sidecar(path, "dbf")?).map_err(|_| StoreError::Backend)?;
        let length = file.metadata().map_err(|_| StoreError::Backend)?.len();
        let mut reader = BufReader::new(file);
        let mut header = [0_u8; 32];
        reader
            .read_exact(&mut header)
            .map_err(|_| StoreError::InvalidSchema)?;
        let records = u64::from(u32::from_le_bytes(
            header[4..8]
                .try_into()
                .map_err(|_| StoreError::InvalidSchema)?,
        ));
        let header_bytes = u64::from(u16::from_le_bytes([header[8], header[9]]));
        let record_bytes = u64::from(u16::from_le_bytes([header[10], header[11]]));
        // GeoServer's geometry-only samples use a fieldless, empty DBF beside
        // populated shapes. There is no attribute row or deletion flag to pair.
        // Do not generalize this exception to a table with fields or row data.
        let empty_attributes = records == 0
            && header_bytes == 33
            && record_bytes == 1
            && (length == 33 || length == 34);
        let end = records
            .checked_mul(record_bytes)
            .and_then(|bytes| header_bytes.checked_add(bytes));
        if header_bytes < 33
            || record_bytes == 0
            || (!empty_attributes
                && records != u64::try_from(shape_count).map_err(|_| StoreError::InvalidSchema)?)
            || end.is_none_or(|end| end > length)
        {
            return Err(StoreError::InvalidSchema);
        }
        reader.rewind().map_err(|_| StoreError::Backend)?;
        let mut full_header =
            vec![0; usize::try_from(header_bytes).map_err(|_| StoreError::InvalidSchema)?];
        reader
            .read_exact(&mut full_header)
            .map_err(|_| StoreError::InvalidSchema)?;
        if empty_attributes {
            if full_header[32] != 0x0d {
                return Err(StoreError::InvalidSchema);
            }
            if length == 34 {
                let mut eof = [0_u8; 1];
                reader
                    .read_exact(&mut eof)
                    .map_err(|_| StoreError::InvalidSchema)?;
                if eof[0] != 0x1a {
                    return Err(StoreError::InvalidSchema);
                }
            }
        }
        let scalar_fields = scalar_fields(&full_header, record_bytes, encoding)?;
        Ok(Self {
            reader,
            header_bytes,
            record_bytes,
            records: if empty_attributes {
                u64::try_from(shape_count).map_err(|_| StoreError::InvalidSchema)?
            } else {
                records
            },
            header: full_header,
            empty_attributes,
            scalar_fields,
        })
    }

    pub(super) fn is_deleted(&mut self, index: u64) -> Result<bool, StoreError> {
        if index >= self.records {
            return Err(StoreError::InvalidSchema);
        }
        if self.empty_attributes {
            return Ok(false);
        }
        // The complete extent was checked when opened; no record can escape it.
        let position = self.header_bytes + index * self.record_bytes;
        let current = self
            .reader
            .stream_position()
            .map_err(|_| StoreError::Backend)?;
        if let Ok(delta) = i64::try_from(i128::from(position) - i128::from(current)) {
            self.reader
                .seek_relative(delta)
                .map_err(|_| StoreError::Backend)?;
        } else {
            self.reader
                .seek(SeekFrom::Start(position))
                .map_err(|_| StoreError::Backend)?;
        }
        let mut flag = [0_u8; 1];
        self.reader
            .read_exact(&mut flag)
            .map_err(|_| StoreError::InvalidSchema)?;
        match flag[0] {
            b' ' => Ok(false),
            b'*' => Ok(true),
            _ => Err(StoreError::InvalidSchema),
        }
    }

    /// Preserve exact integer text and Latin-1 characters before lossy decoding.
    /// At most one u16-sized row is read; the same physical index and flag apply.
    pub(super) fn read_scalar_values(
        &mut self,
        index: u64,
        encoding: super::ShapefileEncoding,
    ) -> Result<BTreeMap<String, Value>, StoreError> {
        if !self
            .scalar_fields
            .iter()
            .any(|field| !field.character || encoding == super::ShapefileEncoding::Iso8859_1)
        {
            return Ok(BTreeMap::new());
        }
        self.is_deleted(index)?;
        self.reader
            .seek(SeekFrom::Start(
                self.header_bytes + index * self.record_bytes,
            ))
            .map_err(|_| StoreError::Backend)?;
        let mut row =
            vec![0; usize::try_from(self.record_bytes).map_err(|_| StoreError::InvalidSchema)?];
        self.reader
            .read_exact(&mut row)
            .map_err(|_| StoreError::InvalidSchema)?;
        self.scalar_fields
            .iter()
            .filter(|field| !field.character || encoding == super::ShapefileEncoding::Iso8859_1)
            .map(|field| {
                let bytes = row
                    .get(field.offset..field.offset + field.width)
                    .ok_or(StoreError::InvalidSchema)?;
                if field.datetime {
                    return Ok((
                        field.name.clone(),
                        Value::DateTime(super::temporal::binary_datetime(bytes)?),
                    ));
                }
                if field.character {
                    // encoding_rs aliases ISO-8859-1 to Windows-1252. Preserve
                    // each Latin-1 code point, notably the C1 range, from this
                    // same bounded physical record instead of that alias.
                    let end = bytes
                        .iter()
                        .position(|byte| *byte == 0)
                        .unwrap_or(bytes.len());
                    let text: String = bytes[..end].iter().copied().map(char::from).collect();
                    return Ok((
                        field.name.clone(),
                        Value::String(text.trim_matches(|c: char| c <= '\u{20}').to_owned()),
                    ));
                }
                let text = std::str::from_utf8(bytes)
                    .map_err(|_| StoreError::InvalidFeature)?
                    .trim_matches(|c: char| c <= '\u{20}');
                let value = if text.is_empty() || bytes.first() == Some(&b'*') {
                    Value::Null
                } else {
                    let number = text
                        .parse::<i64>()
                        .map_err(|_| StoreError::InvalidFeature)?;
                    if field.width < 10 {
                        Value::Int32(i32::try_from(number).map_err(|_| StoreError::InvalidFeature)?)
                    } else {
                        Value::Int64(number)
                    }
                };
                Ok((field.name.clone(), value))
            })
            .collect()
    }

    /// Decode precisely one physical record, including a deleted one in the
    /// `GeoServer` spatial-index profile. Never let dbase skip to the next row.
    pub(super) fn read_physical_record(
        &mut self,
        index: u64,
        encoding: super::ShapefileEncoding,
    ) -> Result<shapefile::dbase::Record, StoreError> {
        self.is_deleted(index)?;
        let position = self.header_bytes + index * self.record_bytes;
        self.reader
            .seek(SeekFrom::Start(position))
            .map_err(|_| StoreError::Backend)?;
        // Both sizes are u16 on disk: at most 131070 bytes, independent of
        // feature count. Only this in-memory view changes the deletion flag.
        let mut single = self.header.clone();
        let start = single.len();
        single.resize(
            start + usize::try_from(self.record_bytes).map_err(|_| StoreError::InvalidSchema)?,
            0,
        );
        self.reader
            .read_exact(&mut single[start..])
            .map_err(|_| StoreError::InvalidSchema)?;
        single[4..8].copy_from_slice(&1_u32.to_le_bytes());
        single[start] = b' ';
        let mut decoder = shapefile::dbase::Reader::new_with_encoding(
            super::dbf_source::DbfSource::new(Cursor::new(single), encoding),
            shapefile::dbase::encoding::EncodingRs::from(encoding.encoding()),
        )
        .map_err(|_| StoreError::Backend)?;
        decoder
            .iter_records()
            .next()
            .ok_or(StoreError::Backend)?
            .map_err(|_| StoreError::Backend)
    }
}
