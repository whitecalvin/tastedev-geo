//! Stream untouched physical records verbatim into a private replacement bundle.
use super::{attributes, geometry, ledger};
use crate::{GEOMETRY_COLUMN, ShapefileStore, Value};
use shapefile::ReadableShape;
use std::{
    collections::BTreeMap,
    fs::{File, OpenOptions},
    io::{Cursor, Read, Seek, SeekFrom, Write},
    path::Path,
};
use tastegeo_datastore_api::{Feature, StoreError, local_source::MAX_LOCAL_SOURCE_BYTES};
use tokio_util::sync::CancellationToken;
fn invalid<T>(_: T) -> StoreError {
    StoreError::InvalidFeature
}
fn backend<T>(_: T) -> StoreError {
    StoreError::Backend
}
fn create(path: &Path) -> Result<File, StoreError> {
    OpenOptions::new()
        .write(true)
        .read(true)
        .create_new(true)
        .open(path)
        .map_err(backend)
}
fn read<const N: usize>(file: &mut File) -> Result<[u8; N], StoreError> {
    let mut out = [0; N];
    file.read_exact(&mut out).map_err(backend)?;
    Ok(out)
}
struct Ids {
    input: Vec<i64>,
    position: usize,
    last: i64,
    output: Vec<i64>,
    removed: i32,
}
impl Ids {
    fn open(store: &ShapefileStore) -> Result<Self, StoreError> {
        let path = store.path.with_extension("fix");
        let mut input = Vec::new();
        let mut removed = 0;
        if path.try_exists().map_err(backend)? {
            let mut file = File::open(path).map_err(backend)?;
            let h = read::<13>(&mut file)?;
            let count = i64::from_be_bytes(h[1..9].try_into().map_err(backend)?);
            removed = i32::from_be_bytes(h[9..13].try_into().map_err(backend)?);
            // The source reader already validated order, positions, length and count.
            if !(0..=1_000_000).contains(&count) {
                return Err(StoreError::InvalidSchema);
            }
            for _ in 0..count {
                input.push(i64::from_be_bytes(
                    read::<12>(&mut file)?[..8].try_into().map_err(backend)?,
                ));
            }
        } else {
            for index in 1..=store.physical_records {
                input.push(i64::try_from(index).map_err(backend)?);
            }
        }
        Ok(Self {
            input,
            position: 0,
            last: 0,
            output: Vec::new(),
            removed,
        })
    }
    fn next(&mut self) -> Result<i64, StoreError> {
        self.last = if let Some(id) = self.input.get(self.position) {
            *id
        } else {
            self.last.checked_add(1).ok_or(StoreError::InvalidFeature)?
        };
        self.position += 1;
        Ok(self.last)
    }
    fn keep(&mut self, id: i64) -> Result<(), StoreError> {
        if self.output.len() >= 1_000_000 {
            return Err(StoreError::FeatureLimitExceeded);
        }
        self.output.push(id);
        Ok(())
    }
    fn remove(&mut self, id: i64) -> Result<(), StoreError> {
        if self.position < self.input.len() {
            self.removed = self
                .removed
                .checked_add(1)
                .ok_or(StoreError::InvalidFeature)?;
            Ok(())
        } else {
            self.keep(id)
        }
    }
    fn finish(mut self, path: &Path) -> Result<(), StoreError> {
        while self.position < self.input.len() {
            let id = self.next()?;
            self.keep(id)?;
        }
        let mut file = create(&path.with_extension("fix"))?;
        file.write_all(&[1]).map_err(backend)?;
        file.write_all(
            &i64::try_from(self.output.len())
                .map_err(backend)?
                .to_be_bytes(),
        )
        .map_err(backend)?;
        file.write_all(&self.removed.to_be_bytes())
            .map_err(backend)?;
        for (index, id) in self.output.iter().enumerate() {
            file.write_all(&id.to_be_bytes()).map_err(backend)?;
            file.write_all(&i32::try_from(index).map_err(backend)?.to_be_bytes())
                .map_err(backend)?;
        }
        file.sync_all().map_err(backend)
    }
}
struct Writer {
    shp: File,
    shx: File,
    dbf: File,
    header: [u8; 100],
    dbf_header: Vec<u8>,
    count: u32,
    words: i32,
    bounds: Option<[f64; 4]>,
    z: Option<[f64; 2]>,
}
impl Writer {
    fn open(source: &ShapefileStore, path: &Path, dbf_header: Vec<u8>) -> Result<Self, StoreError> {
        let header = read::<100>(&mut File::open(&source.path).map_err(backend)?)?;
        let mut shp = create(path)?;
        let mut shx = create(&path.with_extension("shx"))?;
        let mut dbf = create(&path.with_extension("dbf"))?;
        shp.write_all(&header).map_err(backend)?;
        shx.write_all(&header).map_err(backend)?;
        dbf.write_all(&dbf_header).map_err(backend)?;
        Ok(Self {
            shp,
            shx,
            dbf,
            header,
            dbf_header,
            count: 0,
            words: 50,
            bounds: None,
            z: None,
        })
    }
    fn row(
        &mut self,
        shape: &[u8],
        record: &[u8],
        token: &CancellationToken,
    ) -> Result<(), StoreError> {
        ledger::cancelled(token)?;
        if shape.len() < 4 || !shape.len().is_multiple_of(2) || shape.len() > 64 * 1024 * 1024 {
            return Err(StoreError::InvalidFeature);
        }
        let decoded = shapefile::Shape::read_from(
            &mut Cursor::new(shape),
            i32::try_from(shape.len()).map_err(invalid)?,
        )
        .map_err(invalid)?;
        if let Value::Geometry(g) = crate::shape_value(&decoded)? {
            if let Some(e) = g.envelope() {
                let b = [e.min_x, e.min_y, e.max_x, e.max_y];
                self.bounds = Some(self.bounds.map_or(b, |o| {
                    [
                        o[0].min(b[0]),
                        o[1].min(b[1]),
                        o[2].max(b[2]),
                        o[3].max(b[3]),
                    ]
                }));
            }
            z_bounds(&g, &mut self.z);
        }
        self.count = self
            .count
            .checked_add(1)
            .ok_or(StoreError::FeatureLimitExceeded)?;
        if self.count > 1_000_000 {
            return Err(StoreError::FeatureLimitExceeded);
        }
        let length = i32::try_from(shape.len() / 2).map_err(invalid)?;
        let next = self
            .words
            .checked_add(4)
            .and_then(|n| n.checked_add(length))
            .ok_or(StoreError::InvalidFeature)?;
        if u64::try_from(next).map_err(invalid)? * 2
            + u64::from(self.count) * u64::try_from(record.len()).map_err(invalid)?
            > MAX_LOCAL_SOURCE_BYTES
        {
            return Err(StoreError::InvalidFeature);
        }
        self.shx
            .write_all(&self.words.to_be_bytes())
            .map_err(backend)?;
        self.shx.write_all(&length.to_be_bytes()).map_err(backend)?;
        self.shp
            .write_all(&self.count.to_be_bytes())
            .map_err(backend)?;
        self.shp.write_all(&length.to_be_bytes()).map_err(backend)?;
        self.shp.write_all(shape).map_err(backend)?;
        self.dbf.write_all(record).map_err(backend)?;
        self.words = next;
        Ok(())
    }
    fn finish(mut self) -> Result<(), StoreError> {
        for (index, value) in self.bounds.unwrap_or([0.0; 4]).into_iter().enumerate() {
            self.header[36 + index * 8..44 + index * 8].copy_from_slice(&value.to_le_bytes());
        }
        for (index, value) in self.z.unwrap_or([0.0; 2]).into_iter().enumerate() {
            self.header[68 + index * 8..76 + index * 8].copy_from_slice(&value.to_le_bytes());
        }
        self.header[24..28].copy_from_slice(&self.words.to_be_bytes());
        self.shp.seek(SeekFrom::Start(0)).map_err(backend)?;
        self.shp.write_all(&self.header).map_err(backend)?;
        let index_words = 50_i32
            .checked_add(
                i32::try_from(self.count)
                    .map_err(invalid)?
                    .checked_mul(4)
                    .ok_or(StoreError::InvalidFeature)?,
            )
            .ok_or(StoreError::InvalidFeature)?;
        self.header[24..28].copy_from_slice(&index_words.to_be_bytes());
        self.shx.seek(SeekFrom::Start(0)).map_err(backend)?;
        self.shx.write_all(&self.header).map_err(backend)?;
        self.dbf.write_all(&[0x1a]).map_err(backend)?;
        self.dbf_header[4..8].copy_from_slice(&self.count.to_le_bytes());
        self.dbf.seek(SeekFrom::Start(0)).map_err(backend)?;
        self.dbf.write_all(&self.dbf_header).map_err(backend)?;
        for f in [self.shp, self.shx, self.dbf] {
            f.sync_all().map_err(backend)?;
        }
        Ok(())
    }
}
fn z_bounds(g: &crate::Geometry, out: &mut Option<[f64; 2]>) {
    let mut add = |p: &crate::Coordinate| {
        if let Some(z) = p.z {
            *out = Some(out.map_or([z, z], |o| [o[0].min(z), o[1].max(z)]));
        }
    };
    match g {
        crate::Geometry::Point(p) => {
            if let Some(p) = p {
                add(p);
            }
        }
        crate::Geometry::MultiPoint(v) => {
            for p in v.iter().flatten() {
                add(p);
            }
        }
        crate::Geometry::LineString(v) => {
            for p in v {
                add(p);
            }
        }
        crate::Geometry::Polygon(v) | crate::Geometry::MultiLineString(v) => {
            for p in v.iter().flatten() {
                add(p);
            }
        }
        crate::Geometry::MultiPolygon(v) => {
            for p in v.iter().flatten().flatten() {
                add(p);
            }
        }
        crate::Geometry::GeometryCollection(v) => {
            for g in v {
                z_bounds(g, out);
            }
        }
    }
}
fn patch(
    record: &mut [u8],
    fields: &[attributes::Field],
    values: &BTreeMap<String, Value>,
    source: &ShapefileStore,
) -> Result<(), StoreError> {
    let mut schema = source.schema.clone();
    for descriptor in &mut schema.attributes {
        descriptor.nullable = true;
    }
    Feature {
        id: "validation".into(),
        values: values.clone(),
    }
    .validate(&schema, crate::GeometryLimits::default())?;
    if values
        .keys()
        .any(|n| n != GEOMETRY_COLUMN && !fields.iter().any(|f| &f.name == n))
    {
        return Err(StoreError::InvalidFeature);
    }
    for field in fields {
        if let Some(value) = values.get(&field.name) {
            let encoded = attributes::encode(
                field,
                value,
                source.decoding.encoding,
                source.decoding.timezone,
            )?;
            record
                .get_mut(field.offset..field.offset + field.width)
                .ok_or(StoreError::InvalidSchema)?
                .copy_from_slice(&encoded);
        }
    }
    Ok(())
}
pub(super) fn rewrite(
    source: &ShapefileStore,
    path: &Path,
    changes: &BTreeMap<u64, Option<BTreeMap<String, Value>>>,
    inserts: &[Feature],
    token: &CancellationToken,
) -> Result<Vec<String>, StoreError> {
    ledger::cancelled(token)?;
    source.source.verify(token)?;
    source.control.verify(token)?;
    // Each public mutation is rewritten separately within its transaction snapshot.
    if !changes.is_empty() && !inserts.is_empty() {
        return Err(StoreError::InvalidQuery);
    }
    if changes.keys().any(|i| *i >= source.physical_records) {
        return Err(StoreError::InvalidQuery);
    }
    let mut input = File::open(&source.path).map_err(backend)?;
    let header = read::<100>(&mut input)?;
    let kind = i32::from_le_bytes(header[32..36].try_into().map_err(backend)?);
    if !matches!(kind, 1 | 3 | 5 | 8 | 11 | 13 | 15 | 18) {
        return Err(StoreError::InvalidSchema);
    }
    let mut dbf = crate::physical_dbf::PhysicalDbf::open(
        &source.path,
        usize::try_from(source.physical_records).map_err(backend)?,
        source.decoding.encoding,
    )?;
    let dbf_header = dbf.header().to_vec();
    let record_size = usize::from(u16::from_le_bytes([dbf_header[10], dbf_header[11]]));
    let fields = attributes::fields(&dbf_header, source.decoding.encoding)?;
    let mut writer = Writer::open(source, path, dbf_header)?;
    let mut ids = Ids::open(source)?;
    for index in 0..source.physical_records {
        ledger::cancelled(token)?;
        let row_header = read::<8>(&mut input)?;
        let words = i32::from_be_bytes(row_header[4..8].try_into().map_err(backend)?);
        if !(2..=32 * 1024 * 1024).contains(&words) {
            return Err(StoreError::InvalidSchema);
        }
        let mut shape = vec![0; usize::try_from(words).map_err(backend)? * 2];
        input.read_exact(&mut shape).map_err(backend)?;
        let id = ids.next()?;
        if matches!(changes.get(&index), Some(None)) {
            ids.remove(id)?;
            continue;
        }
        let mut record = dbf.raw_record(index)?;
        if let Some(Some(values)) = changes.get(&index) {
            patch(&mut record, &fields, values, source)?;
            if let Some(g) = values.get(GEOMETRY_COLUMN) {
                shape = geometry::bytes(g, kind)?;
            }
        }
        writer.row(&shape, &record, token)?;
        ids.keep(id)?;
    }
    let mut inserted = Vec::new();
    for feature in inserts {
        ledger::cancelled(token)?;
        let mut record = vec![b' '; record_size];
        let mut values = feature.values.clone();
        for f in &fields {
            values.entry(f.name.clone()).or_insert(Value::Null);
        }
        patch(&mut record, &fields, &values, source)?;
        let shape = geometry::bytes(values.get(GEOMETRY_COLUMN).unwrap_or(&Value::Null), kind)?;
        writer.row(&shape, &record, token)?;
        let id = ids.next()?;
        ids.keep(id)?;
        inserted.push(id.to_string());
    }
    writer.finish()?;
    ids.finish(path)?;
    for ext in ["prj", "cpg"] {
        let p = source.path.with_extension(ext);
        if p.try_exists().map_err(backend)? {
            let mut from = File::open(p).map_err(backend)?;
            let mut to = create(&path.with_extension(ext))?;
            let mut buffer = vec![0; 65_536];
            loop {
                ledger::cancelled(token)?;
                let n = from.read(&mut buffer).map_err(backend)?;
                if n == 0 {
                    break;
                }
                to.write_all(&buffer[..n]).map_err(backend)?;
            }
            to.sync_all().map_err(backend)?;
        }
    }
    ledger::manifest(path, token)?;
    source.source.verify(token)?;
    source.control.verify(token)?;
    Ok(inserted)
}
