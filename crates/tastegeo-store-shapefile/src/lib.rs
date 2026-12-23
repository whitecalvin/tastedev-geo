#![doc = "Read-only `Shapefile` vector data-store adapter with constrained file access."]
#![forbid(unsafe_code)]

mod dbf_source;
mod editing;
mod fid_index;
pub use editing::EditableShapefileStore;
mod physical_dbf;
mod sorting;
mod temporal;
mod timezone_legacy;
mod timezone_offsets;
mod timezone_rules;

#[cfg(test)]
mod fid_index_tests;
#[cfg(test)]
mod large_tests;
#[cfg(test)]
mod sorting_tests;
#[cfg(test)]
mod temporal_tests;
#[cfg(test)]
mod typed_tests;

use std::collections::{BTreeMap, BinaryHeap};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use async_trait::async_trait;
use rstar::{AABB, RTree, RTreeObject};
use shapefile::dbase::{FieldType, FieldValue};
use shapefile::{PolygonRing, Shape, ShapeType};
use tastegeo_datastore_api::local_source::{LocalSourceFingerprint, LocalSourceSnapshot};
use tastegeo_datastore_api::{
    AttributeDescriptor, Capabilities, Capability, DataType, Feature, FeatureStream, FeatureType,
    Predicate, Query, QueryContext, SchemaTypeHint, SchemaTypeHints, SortBy, StoreError,
    Transaction, TransactionMode, Value, VectorStore, evaluate_predicate,
};
use tastegeo_geometry::{Coordinate, Geometry, GeometryLimits};
use tokio_stream::wrappers::ReceiverStream;

pub const COMPONENT: &str = "store_shapefile";
const GEOMETRY_COLUMN: &str = "the_geom";
const MAX_CPG_BYTES: u64 = 64;
const MAX_INDEX_ENTRIES: usize = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq)]
struct SpatialIndexEntry {
    envelope: AABB<[f64; 2]>,
    record: u64,
}

impl RTreeObject for SpatialIndexEntry {
    type Envelope = AABB<[f64; 2]>;

    fn envelope(&self) -> Self::Envelope {
        self.envelope
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapefileEncoding {
    Utf8,
    Windows1252,
    Iso8859_1,
    EucKr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapefileOpenStage {
    Path,
    Sidecar,
    Encoding,
    Dbase,
    Projection,
    ShapeReader,
    UnsupportedGeometry,
    InvalidGeometry,
    SpatialIndex,
}

impl ShapefileEncoding {
    const fn encoding(self) -> &'static encoding_rs::Encoding {
        match self {
            Self::Utf8 => encoding_rs::UTF_8,
            Self::Windows1252 | Self::Iso8859_1 => encoding_rs::WINDOWS_1252,
            Self::EucKr => encoding_rs::EUC_KR,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct DbfDecoding {
    encoding: ShapefileEncoding,
    timezone: Option<temporal::DbfTimezone>,
}

#[derive(Debug, Clone)]
pub struct ShapefileStore {
    path: PathBuf,
    source: LocalSourceSnapshot,
    schema: FeatureType,
    decoding: DbfDecoding,
    schema_type_hints: SchemaTypeHints,
    spatial_index: Option<Arc<RTree<SpatialIndexEntry>>>,
    bounds: tastegeo_geometry::Envelope,
    physical_records: u64,
    feature_ids: fid_index::FidIndex,
    control: editing::Guard,
}

impl ShapefileStore {
    fn record_candidates(
        &self,
        query: &Query,
        pruning: Option<tastegeo_geometry::Envelope>,
        context: &QueryContext,
    ) -> Result<Option<Vec<u64>>, StoreError> {
        if let Some(ids) = query
            .predicate
            .as_ref()
            .map(|p| resource_id_record_candidates(p, &self.feature_ids))
            .transpose()?
            .flatten()
        {
            return Ok(Some(ids));
        }
        if let (Some(envelope), Some(index)) = (pruning, &self.spatial_index) {
            let query = AABB::from_corners(
                [envelope.min_x, envelope.min_y],
                [envelope.max_x, envelope.max_y],
            );
            return bounded_sorted_candidates(
                index
                    .locate_in_envelope_intersecting(&query)
                    .map(|entry| entry.record),
                context.max_scan_features,
                &context.cancellation,
            )
            .map(Some);
        }
        Ok(None)
    }
    fn count_bbox_covers_source(
        &self,
        envelope: tastegeo_geometry::Envelope,
        crs: tastegeo_crs::CrsId,
    ) -> bool {
        self.schema.crs == Some(crs)
            && [
                self.bounds.min_x,
                self.bounds.min_y,
                self.bounds.max_x,
                self.bounds.max_y,
            ]
            .iter()
            .all(|value| value.is_finite())
            && envelope.min_x <= self.bounds.min_x
            && envelope.min_y <= self.bounds.min_y
            && envelope.max_x >= self.bounds.max_x
            && envelope.max_y >= self.bounds.max_y
    }

    fn count_predicate_covers_source(&self, predicate: &Predicate) -> bool {
        match predicate {
            Predicate::Include => true,
            Predicate::Bbox {
                property,
                envelope,
                crs,
            } if property == GEOMETRY_COLUMN => self.count_bbox_covers_source(*envelope, *crs),
            Predicate::And(children) => children
                .iter()
                .all(|child| self.count_predicate_covers_source(child)),
            _ => false,
        }
    }

    /// Opens a `.shp` and its mandatory `.dbf` only when both resolve beneath `root`.
    ///
    /// # Errors
    /// Returns a stable schema/backend error for traversal, missing sidecars, or malformed files.
    pub fn open_within(root: impl AsRef<Path>, path: impl AsRef<Path>) -> Result<Self, StoreError> {
        Self::open_within_with_encoding(root, path, ShapefileEncoding::Utf8)
    }

    /// Identifies the non-disclosing stage that prevents a read-only open.
    ///
    /// # Errors
    /// Returns a fixed stage without paths, names, source bytes, or backend error text.
    pub fn diagnose_open_within(
        root: impl AsRef<Path>,
        path: impl AsRef<Path>,
    ) -> Result<(), ShapefileOpenStage> {
        let root = root
            .as_ref()
            .canonicalize()
            .map_err(|_| ShapefileOpenStage::Path)?;
        let candidate = if path.as_ref().is_absolute() {
            path.as_ref().to_path_buf()
        } else {
            root.join(path)
        };
        let path = candidate
            .canonicalize()
            .map_err(|_| ShapefileOpenStage::Path)?;
        if !path.starts_with(&root) || !path.is_file() {
            return Err(ShapefileOpenStage::Path);
        }
        let dbf = sidecar(&path, "dbf").map_err(|_| ShapefileOpenStage::Sidecar)?;
        let prj = sidecar(&path, "prj").map_err(|_| ShapefileOpenStage::Sidecar)?;
        sidecar(&path, "shx").map_err(|_| ShapefileOpenStage::Sidecar)?;
        let encoding = cpg_encoding(&path)
            .map_err(|_| ShapefileOpenStage::Encoding)?
            .unwrap_or(ShapefileEncoding::Utf8);
        encoded_dbase_reader(&dbf, encoding).map_err(|_| ShapefileOpenStage::Dbase)?;
        let projection =
            std::fs::read_to_string(prj).map_err(|_| ShapefileOpenStage::Projection)?;
        parse_prj(&projection).map_err(|_| ShapefileOpenStage::Projection)?;
        encoded_reader(&path, encoding).map_err(|_| ShapefileOpenStage::ShapeReader)?;
        build_spatial_index(&path, encoding).map_err(|error| match error {
            StoreError::UnsupportedCapability(_) => ShapefileOpenStage::UnsupportedGeometry,
            StoreError::InvalidFeature => ShapefileOpenStage::InvalidGeometry,
            _ => ShapefileOpenStage::SpatialIndex,
        })?;
        Ok(())
    }

    /// Opens with an explicit fallback encoding. A same-directory `.cpg` sidecar, when present,
    /// takes precedence and must contain a supported bounded label.
    ///
    /// # Errors
    /// Returns a stable schema/backend error for unsafe sidecars, unsupported labels, or malformed
    /// encoded DBF content.
    pub fn open_within_with_encoding(
        root: impl AsRef<Path>,
        path: impl AsRef<Path>,
        fallback_encoding: ShapefileEncoding,
    ) -> Result<Self, StoreError> {
        Self::open_within_decoding(root, path, fallback_encoding, None, None)
    }

    /// Opens a GeoServer-compatible source: explicit charset wins over CPG;
    /// otherwise CPG is used, then what the text looks like, with ISO-8859-1 as the source default.
    ///
    /// # Errors
    /// Returns the same bounded path, sidecar, schema and backend errors as `open_within`.
    pub fn open_within_with_charset(
        root: impl AsRef<Path>,
        path: impl AsRef<Path>,
        charset: Option<ShapefileEncoding>,
    ) -> Result<Self, StoreError> {
        Self::open_within_with_options(root, path, charset, None)
    }

    /// Opens a source with explicit charset/timezone settings. System timezone is
    /// resolved once at open; every feature in the snapshot uses that same zone.
    ///
    /// # Errors
    /// Rejects unknown timezones, unsafe paths, source changes and malformed schemas.
    pub fn open_within_with_options(
        root: impl AsRef<Path>,
        path: impl AsRef<Path>,
        charset: Option<ShapefileEncoding>,
        timezone: Option<&str>,
    ) -> Result<Self, StoreError> {
        let timezone =
            timezone.map_or_else(temporal::DbfTimezone::system, temporal::DbfTimezone::parse)?;
        Self::open_within_decoding(
            root,
            path,
            ShapefileEncoding::Iso8859_1,
            charset,
            Some(timezone),
        )
    }

    /// Validates a timezone setting without opening source files.
    ///
    /// # Errors
    /// Returns `InvalidSchema` for unsupported or malformed timezone identifiers.
    pub fn validate_timezone(label: &str) -> Result<(), StoreError> {
        temporal::DbfTimezone::parse(label).map(|_| ())
    }

    fn open_within_decoding(
        root: impl AsRef<Path>,
        path: impl AsRef<Path>,
        fallback_encoding: ShapefileEncoding,
        explicit_encoding: Option<ShapefileEncoding>,
        date_timezone: Option<temporal::DbfTimezone>,
    ) -> Result<Self, StoreError> {
        let root = root
            .as_ref()
            .canonicalize()
            .map_err(|_| StoreError::InvalidSchema)?;
        let candidate = if path.as_ref().is_absolute() {
            path.as_ref().to_path_buf()
        } else {
            root.join(path)
        };
        let path = candidate
            .canonicalize()
            .map_err(|_| StoreError::InvalidSchema)?;
        if !path.starts_with(&root)
            || !path.is_file()
            || !path
                .extension()
                .is_some_and(|item| item.eq_ignore_ascii_case("shp"))
        {
            return Err(StoreError::InvalidSchema);
        }
        let control = editing::Guard::capture(&path)?;
        let source = pin_shapefile(&path, control.is_editable())?;
        let path = source.reader_path(&path)?;
        let dbf = sidecar(&path, "dbf")?;
        let prj = sidecar(&path, "prj")?;
        sidecar(&path, "shx")?;
        let encoding = match explicit_encoding {
            Some(encoding) => encoding,
            None => detected_encoding(&path, &dbf)?.unwrap_or(fallback_encoding),
        };
        let mut schema_type_hints = read_schema_type_hints(&path, &dbf, encoding)?;
        let dbase = encoded_dbase_reader(&dbf, encoding)?;
        let mut attributes = dbase
            .fields()
            .iter()
            .map(|field| {
                portable_name(field.name())?;
                let data_type = if date_timezone.is_some() && field.field_type() == FieldType::Date
                {
                    DataType::DateTime
                } else {
                    dbf_field_type(field, &schema_type_hints)
                };
                Ok(AttributeDescriptor {
                    name: field.name().to_owned(),
                    data_type,
                    nullable: true,
                    write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
                })
            })
            .collect::<Result<Vec<_>, StoreError>>()?;
        for descriptor in &attributes {
            if descriptor.data_type == DataType::Int32 {
                schema_type_hints.remove(&descriptor.name);
            }
        }
        attributes.insert(
            0,
            AttributeDescriptor {
                name: GEOMETRY_COLUMN.to_owned(),
                data_type: DataType::Geometry,
                nullable: true,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            },
        );
        let crs = parse_prj(&std::fs::read_to_string(prj).map_err(|_| StoreError::Backend)?)?;
        let name = path
            .file_stem()
            .and_then(|value| value.to_str())
            .ok_or(StoreError::InvalidSchema)?
            .to_owned();
        portable_name(&name)?;
        let schema = FeatureType {
            name,
            attributes,
            geometry_attribute: Some(GEOMETRY_COLUMN.to_owned()),
            crs: Some(crs),
        };
        schema.validate()?;
        encoded_reader(&path, encoding)?;
        let spatial_index = shared_spatial_index(&source, &path, encoding)?;
        let (bounds, physical_records) = physical_shape_metadata(&path)?;
        let feature_ids = fid_index::FidIndex::load(&path, physical_records)?;
        control.validate_bundle(&path, &tokio_util::sync::CancellationToken::new())?;
        Ok(Self {
            path,
            source,
            schema,
            decoding: DbfDecoding {
                encoding,
                timezone: date_timezone,
            },
            schema_type_hints,
            spatial_index,
            bounds,
            physical_records,
            feature_ids,
            control,
        })
    }
}

fn physical_shape_metadata(path: &Path) -> Result<(tastegeo_geometry::Envelope, u64), StoreError> {
    let header_reader = shapefile::ShapeReader::from_path(path).map_err(|_| StoreError::Backend)?;
    let header = header_reader.header().bbox;
    let physical_records = u64::try_from(
        header_reader
            .shape_count()
            .map_err(|_| StoreError::Backend)?,
    )
    .map_err(|_| StoreError::Backend)?;
    let bounds =
        tastegeo_geometry::Envelope::new(header.min.x, header.min.y, header.max.x, header.max.y);
    Ok((bounds, physical_records))
}

fn pin_shapefile(path: &Path, editable: bool) -> Result<LocalSourceSnapshot, StoreError> {
    // Preserve small metadata limits before copying any potentially hostile sidecar.
    cpg_path(path)?;
    fid_index::validate_size(path)?;
    let prj = sidecar(path, "prj")?;
    if prj.metadata().map_err(|_| StoreError::Backend)?.len() > 64 * 1024 {
        return Err(StoreError::InvalidSchema);
    }
    let required = [
        path.to_owned(),
        path.with_extension("dbf"),
        path.with_extension("shx"),
        path.with_extension("prj"),
    ];
    let optional = [path.with_extension("cpg"), path.with_extension("fix")];
    // An editable source is replaced while it is served, so its readers need a private copy.
    if editable {
        LocalSourceSnapshot::capture(&required, &optional)
    } else {
        LocalSourceSnapshot::for_reading(&required, &optional)
    }
}

fn read_schema_type_hints(
    path: &Path,
    dbf: &Path,
    encoding: ShapefileEncoding,
) -> Result<SchemaTypeHints, StoreError> {
    const DBF_FIXED_HEADER: usize = 32;
    const DBF_FIELD_DESCRIPTOR: usize = 32;
    const MAX_DBF_FIELDS: usize = 1024;
    let mut hints = SchemaTypeHints::new();
    let shape_reader = shapefile::ShapeReader::from_path(path).map_err(|_| StoreError::Backend)?;
    let geometry = match shape_reader.header().shape_type {
        ShapeType::Point | ShapeType::PointZ => Some(SchemaTypeHint::Point),
        ShapeType::Multipoint | ShapeType::MultipointZ => Some(SchemaTypeHint::MultiPoint),
        ShapeType::Polyline | ShapeType::PolylineZ => Some(SchemaTypeHint::MultiCurve),
        ShapeType::Polygon | ShapeType::PolygonZ => Some(SchemaTypeHint::MultiSurface),
        ShapeType::NullShape
        | ShapeType::PointM
        | ShapeType::MultipointM
        | ShapeType::PolylineM
        | ShapeType::PolygonM
        | ShapeType::Multipatch => None,
    };
    if let Some(geometry) = geometry {
        hints.insert(GEOMETRY_COLUMN.to_owned(), geometry);
    }

    let mut source = File::open(dbf).map_err(|_| StoreError::Backend)?;
    let mut fixed = [0_u8; DBF_FIXED_HEADER];
    source
        .read_exact(&mut fixed)
        .map_err(|_| StoreError::InvalidSchema)?;
    let header_bytes = usize::from(u16::from_le_bytes([fixed[8], fixed[9]]));
    let descriptor_bytes = header_bytes
        .checked_sub(DBF_FIXED_HEADER + 1)
        .filter(|bytes| bytes % DBF_FIELD_DESCRIPTOR == 0)
        .ok_or(StoreError::InvalidSchema)?;
    let fields = descriptor_bytes / DBF_FIELD_DESCRIPTOR;
    if fields > MAX_DBF_FIELDS {
        return Err(StoreError::InvalidSchema);
    }
    for _ in 0..fields {
        let mut descriptor = [0_u8; DBF_FIELD_DESCRIPTOR];
        source
            .read_exact(&mut descriptor)
            .map_err(|_| StoreError::InvalidSchema)?;
        if descriptor[11] != b'N' || descriptor[17] != 0 {
            continue;
        }
        let end = descriptor[..11]
            .iter()
            .position(|byte| *byte == 0)
            .unwrap_or(11);
        let name = dbf_descriptor_name(&descriptor[..end], encoding)?;
        hints.insert(name, SchemaTypeHint::Integer64);
    }
    let mut terminator = [0_u8; 1];
    source
        .read_exact(&mut terminator)
        .map_err(|_| StoreError::InvalidSchema)?;
    if terminator[0] != 0x0d {
        return Err(StoreError::InvalidSchema);
    }
    Ok(hints)
}

type SharedIndexes = Vec<(LocalSourceFingerprint, Weak<RTree<SpatialIndexEntry>>)>;

/// Every catalog change reopens every store: an unchanged file keeps the index the running store
/// already built instead of decoding every shape again.
fn shared_spatial_index(
    source: &LocalSourceSnapshot,
    path: &Path,
    encoding: ShapefileEncoding,
) -> Result<Option<Arc<RTree<SpatialIndexEntry>>>, StoreError> {
    static INDEXES: Mutex<SharedIndexes> = Mutex::new(Vec::new());
    let indexes = || INDEXES.lock().unwrap_or_else(PoisonError::into_inner);
    let fingerprint = source.fingerprint();
    let known = indexes()
        .iter()
        .find(|(key, _)| *key == fingerprint)
        .and_then(|(_, index)| index.upgrade());
    if known.is_some() {
        return Ok(known);
    }
    let index = build_spatial_index(path, encoding)?.map(Arc::new);
    let mut indexes = indexes();
    indexes.retain(|(_, index)| index.strong_count() > 0);
    if let Some(index) = &index {
        indexes.push((fingerprint, Arc::downgrade(index)));
    }
    Ok(index)
}

fn build_spatial_index(
    path: &Path,
    encoding: ShapefileEncoding,
) -> Result<Option<RTree<SpatialIndexEntry>>, StoreError> {
    let mut reader = shapefile::ShapeReader::from_path(path).map_err(|_| StoreError::Backend)?;
    if matches!(
        reader.header().shape_type,
        ShapeType::PointM
            | ShapeType::MultipointM
            | ShapeType::PolylineM
            | ShapeType::PolygonM
            | ShapeType::Multipatch
    ) {
        return Err(StoreError::UnsupportedCapability(Capability::Streaming));
    }
    let count = reader.shape_count().map_err(|_| StoreError::Backend)?;
    let mut physical = physical_dbf::PhysicalDbf::open(path, count, encoding)?;
    if count > MAX_INDEX_ENTRIES {
        // The ceiling bounds the optional in-memory accelerator, not the
        // validity of a larger immutable source. Reads retain their own bounds.
        return Ok(None);
    }
    let mut entries = Vec::new();
    for index in 0..count {
        // Validate every physical flag, including rows the indexed GeoServer
        // reader can return. Sequential queries still suppress deleted rows.
        physical.is_deleted(u64::try_from(index).map_err(|_| StoreError::Backend)?)?;
        reader.seek(index).map_err(|_| StoreError::Backend)?;
        let shape = reader.iter_shapes().next().ok_or(StoreError::Backend)?;
        if let Some(entry) = spatial_index_entry(
            &shape.map_err(|_| StoreError::Backend)?,
            u64::try_from(index).map_err(|_| StoreError::Backend)?,
        )? {
            entries.push(entry);
        }
    }
    Ok(Some(RTree::bulk_load(entries)))
}

// GeoServer falls back to its sequential reader when the index query covers
// the complete file bounds; preserve that path's deletion semantics.
fn indexed_physical_profile(
    envelope: Option<tastegeo_geometry::Envelope>,
    bounds: tastegeo_geometry::Envelope,
) -> bool {
    envelope.is_some_and(|envelope| {
        envelope.min_x > bounds.min_x
            || envelope.min_y > bounds.min_y
            || envelope.max_x < bounds.max_x
            || envelope.max_y < bounds.max_y
    })
}

fn spatial_index_entry(
    shape: &Shape,
    record: u64,
) -> Result<Option<SpatialIndexEntry>, StoreError> {
    match shape_value(shape)? {
        Value::Null => Ok(None),
        Value::Geometry(geometry) => Ok(geometry.envelope().map(|envelope| SpatialIndexEntry {
            envelope: AABB::from_corners(
                [envelope.min_x, envelope.min_y],
                [envelope.max_x, envelope.max_y],
            ),
            record,
        })),
        _ => Err(StoreError::Backend),
    }
}

fn cpg_path(path: &Path) -> Result<Option<PathBuf>, StoreError> {
    let candidate = path.with_extension("cpg");
    if !candidate.exists() {
        return Ok(None);
    }
    let candidate = candidate
        .canonicalize()
        .map_err(|_| StoreError::InvalidSchema)?;
    if !candidate.is_file() || candidate.parent() != path.parent() {
        return Err(StoreError::InvalidSchema);
    }
    if candidate
        .metadata()
        .map_err(|_| StoreError::InvalidSchema)?
        .len()
        > MAX_CPG_BYTES
    {
        return Err(StoreError::InvalidSchema);
    }
    Ok(Some(candidate))
}

fn cpg_encoding(path: &Path) -> Result<Option<ShapefileEncoding>, StoreError> {
    let Some(path) = cpg_path(path)? else {
        return Ok(None);
    };
    let label = std::fs::read_to_string(path).map_err(|_| StoreError::InvalidSchema)?;
    ShapefileEncoding::from_label(&label).map(Some)
}

impl ShapefileEncoding {
    /// Parses a supported bounded Java/CPG charset label.
    ///
    /// # Errors
    /// Rejects unknown or oversized labels without falling back to a different charset.
    pub fn from_label(label: &str) -> Result<Self, StoreError> {
        if u64::try_from(label.len()).unwrap_or(u64::MAX) > MAX_CPG_BYTES {
            return Err(StoreError::InvalidSchema);
        }
        let normalized = label
            .trim()
            .to_ascii_uppercase()
            .replace(['-', '_', ' '], "");
        match normalized.as_str() {
            "UTF8" | "65001" => Ok(Self::Utf8),
            "WINDOWS1252" | "CP1252" | "1252" => Ok(Self::Windows1252),
            "ISO88591" | "LATIN1" | "88591" => Ok(Self::Iso8859_1),
            "EUCKR" | "CP949" | "MS949" | "WINDOWS949" | "XWINDOWS949" | "949" => Ok(Self::EucKr),
            _ => Err(StoreError::InvalidSchema),
        }
    }
}

/// The `.cpg` label for the text of a `.dbf` without one, which would be read as ISO-8859-1.
/// shortcut: looks at the first MiB only, read it all when Korean text starts later in a file.
///
/// # Errors
/// Returns what prevents the file from being read.
pub fn guess_charset(dbf: &Path) -> std::io::Result<Option<&'static str>> {
    let mut head = Vec::new();
    File::open(dbf)?.take(1024 * 1024).read_to_end(&mut head)?;
    Ok(dbf_charset(&head))
}

/// UTF-8 or the CP949 most Korean data is in; nothing for other text.
fn dbf_charset(dbf: &[u8]) -> Option<&'static str> {
    let records = usize::from(u16::from_le_bytes([*dbf.get(8)?, *dbf.get(9)?]));
    let names = dbf
        .get(32..records)?
        .chunks(32)
        .filter_map(|field| field.get(..11));
    let text = [
        names.collect::<Vec<_>>().concat().as_slice(),
        dbf.get(records..)?,
    ]
    .concat();
    let (mut unicode, mut broken) = (0_usize, 0_usize);
    for character in String::from_utf8_lossy(&text).chars() {
        unicode += usize::from(!character.is_ascii() && character != char::REPLACEMENT_CHARACTER);
        broken += usize::from(character == char::REPLACEMENT_CHARACTER);
    }
    // Names and values may be cut inside a character, so a tenth may be broken.
    if unicode > 0 && broken * 9 <= unicode {
        return Some("UTF-8");
    }
    let (mut hangul, mut extended, mut other, mut at) = (0_usize, 0_usize, 0_usize, 0);
    while let Some(byte) = text.get(at) {
        // The KS X 1001 rows of Hangul syllables.
        if matches!(byte, 0xb0..=0xc8) && text.get(at + 1).is_some_and(|next| *next >= 0xa1) {
            hangul += 1;
            at += 1;
        // The syllables CP949 adds to them are rare, and Shift_JIS uses the same bytes.
        } else if matches!(byte, 0x81..=0xa0)
            && matches!(
                text.get(at + 1),
                Some(0x41..=0x5a | 0x61..=0x7a | 0x81..=0xfe)
            )
        {
            extended += 1;
            at += 1;
        } else if !byte.is_ascii() {
            other += 1;
        }
        at += 1;
    }
    (hangul > 0 && extended <= hangul && other * 9 <= hangul).then_some("CP949")
}

/// The encoding a `.cpg` names, else the one the text looks like.
fn detected_encoding(path: &Path, dbf: &Path) -> Result<Option<ShapefileEncoding>, StoreError> {
    if let Some(encoding) = cpg_encoding(path)? {
        return Ok(Some(encoding));
    }
    guess_charset(dbf)
        .map_err(|_| StoreError::Backend)?
        .map(ShapefileEncoding::from_label)
        .transpose()
}

fn encoded_dbase_reader(
    path: &Path,
    encoding: ShapefileEncoding,
) -> Result<shapefile::dbase::Reader<dbf_source::DbfSource<BufReader<File>>>, StoreError> {
    let source = BufReader::new(File::open(path).map_err(|_| StoreError::Backend)?);
    shapefile::dbase::Reader::new_with_encoding(
        dbf_source::DbfSource::new(source, encoding),
        shapefile::dbase::encoding::EncodingRs::from(encoding.encoding()),
    )
    .map_err(|_| StoreError::Backend)
}

fn encoded_reader(
    path: &Path,
    encoding: ShapefileEncoding,
) -> Result<shapefile::Reader<BufReader<File>, dbf_source::DbfSource<BufReader<File>>>, StoreError>
{
    let shape = shapefile::ShapeReader::from_path(path).map_err(|_| StoreError::Backend)?;
    let dbase = encoded_dbase_reader(&sidecar(path, "dbf")?, encoding)?;
    Ok(shapefile::Reader::new(shape, dbase))
}

fn sidecar(path: &Path, extension: &str) -> Result<PathBuf, StoreError> {
    let candidate = path.with_extension(extension);
    candidate
        .canonicalize()
        .ok()
        .filter(|value| value.is_file() && value.parent() == path.parent())
        .ok_or(StoreError::InvalidSchema)
}

fn dbf_descriptor_name(bytes: &[u8], encoding: ShapefileEncoding) -> Result<String, StoreError> {
    let name = encoding
        .encoding()
        .decode_without_bom_handling_and_without_replacement(bytes)
        .ok_or(StoreError::InvalidSchema)?;
    portable_name(&name)?;
    Ok(name.into_owned())
}

fn portable_name(value: &str) -> Result<(), StoreError> {
    if value.is_empty()
        || value.len() > 256
        || !value
            .chars()
            .all(|character| character.is_alphanumeric() || matches!(character, '_' | '-' | '.'))
    {
        Err(StoreError::InvalidSchema)
    } else {
        Ok(())
    }
}

fn parse_prj(value: &str) -> Result<tastegeo_crs::CrsId, StoreError> {
    let upper = value.to_ascii_uppercase();
    if upper.len() > 64 * 1024 {
        return Err(StoreError::InvalidSchema);
    }
    if let Some(authority) = upper.rfind("AUTHORITY[") {
        let suffix = &upper[authority..];
        if let Some(epsg) = suffix
            .split('"')
            .nth(3)
            .and_then(|text| text.parse::<u32>().ok())
        {
            return Ok(tastegeo_crs::CrsId::Epsg(epsg));
        }
    }
    if upper.contains("WGS_1984") || upper.contains("WGS 84") {
        Ok(tastegeo_crs::CrsId::Epsg(4326))
    } else if upper.contains("WEB_MERCATOR") || upper.contains("PSEUDO-MERCATOR") {
        Ok(tastegeo_crs::CrsId::Epsg(3857))
    } else {
        Err(StoreError::InvalidSchema)
    }
}

fn dbf_field_type(field: &shapefile::dbase::FieldInfo, hints: &SchemaTypeHints) -> DataType {
    match (hints.get(field.name()), field.length()) {
        (Some(SchemaTypeHint::Integer64), 0..=9) => DataType::Int32,
        (Some(SchemaTypeHint::Integer64), _) => DataType::Int64,
        _ => field_type(field.field_type()),
    }
}

fn field_type(value: FieldType) -> DataType {
    match value {
        FieldType::Character | FieldType::Memo => DataType::String,
        FieldType::Logical => DataType::Boolean,
        FieldType::Date => DataType::Date,
        FieldType::Integer => DataType::Int32,
        FieldType::Numeric | FieldType::Float | FieldType::Currency | FieldType::Double => {
            DataType::Float64
        }
        FieldType::DateTime => DataType::DateTime,
    }
}

#[async_trait]
impl VectorStore for ShapefileStore {
    /// The checked header bounds; a file without records has none.
    async fn native_extent(
        &self,
        context: &QueryContext,
        type_name: &str,
    ) -> Result<Option<tastegeo_geometry::Envelope>, StoreError> {
        cancelled(context)?;
        self.source.verify_async(&context.cancellation).await?;
        self.control.verify_async(&context.cancellation).await?;
        if type_name != self.schema.name {
            return Err(StoreError::TypeNotFound);
        }
        Ok((self.physical_records > 0).then_some(self.bounds))
    }

    async fn metadata_feature_count(
        &self,
        context: &QueryContext,
        query: Query,
    ) -> Result<Option<u64>, StoreError> {
        cancelled(context)?;
        self.source.verify_async(&context.cancellation).await?;
        self.control.verify_async(&context.cancellation).await?;
        if query.type_name != self.schema.name {
            return Err(StoreError::TypeNotFound);
        }
        query.validate(&self.schema)?;
        if query.bbox.is_some()
            || !query.sort.is_empty()
            || query
                .predicate
                .as_ref()
                .is_some_and(|p| !matches!(p, Predicate::Include))
        {
            return Ok(None);
        }
        // Checked SHX/DBF headers describe a physical total. No rows are read
        // or allocated here; emitted rows are still decoded and validated.
        Ok(Some(self.physical_records))
    }

    async fn reported_feature_count(
        &self,
        context: &QueryContext,
        query: Query,
    ) -> Result<Option<u64>, StoreError> {
        cancelled(context)?;
        self.source.verify_async(&context.cancellation).await?;
        self.control.verify_async(&context.cancellation).await?;
        if query.type_name != self.schema.name {
            return Err(StoreError::TypeNotFound);
        }
        query.validate(&self.schema)?;
        let has_spatial_filter = query.bbox.is_some()
            || query
                .predicate
                .as_ref()
                .is_some_and(|predicate| !matches!(predicate, Predicate::Include));
        if has_spatial_filter && !query.sort.is_empty() {
            return Ok(None);
        }
        if query
            .bbox
            .is_some_and(|(envelope, crs)| !self.count_bbox_covers_source(envelope, crs))
            || query
                .predicate
                .as_ref()
                .is_some_and(|predicate| !self.count_predicate_covers_source(predicate))
            || self.physical_records > context.max_features
            || self.physical_records > context.max_scan_features
        {
            return Ok(None);
        }
        Ok(Some(self.physical_records))
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities::new([
            Capability::SchemaDiscovery,
            Capability::Projection,
            Capability::Filter,
            Capability::Bbox,
            Capability::Paging,
            Capability::Sort,
            Capability::Streaming,
            Capability::Cancellation,
        ])
    }

    async fn feature_types(&self, context: &QueryContext) -> Result<Vec<FeatureType>, StoreError> {
        cancelled(context)?;
        self.source.verify_async(&context.cancellation).await?;
        self.control.verify_async(&context.cancellation).await?;
        Ok(vec![self.schema.clone()])
    }

    async fn schema(
        &self,
        context: &QueryContext,
        type_name: &str,
    ) -> Result<FeatureType, StoreError> {
        cancelled(context)?;
        self.source.verify_async(&context.cancellation).await?;
        self.control.verify_async(&context.cancellation).await?;
        if type_name == self.schema.name {
            Ok(self.schema.clone())
        } else {
            Err(StoreError::TypeNotFound)
        }
    }

    async fn schema_type_hints(
        &self,
        context: &QueryContext,
        type_name: &str,
    ) -> Result<SchemaTypeHints, StoreError> {
        cancelled(context)?;
        self.source.verify_async(&context.cancellation).await?;
        self.control.verify_async(&context.cancellation).await?;
        if type_name != self.schema.name {
            return Err(StoreError::TypeNotFound);
        }
        Ok(self.schema_type_hints.clone())
    }

    async fn query(
        &self,
        context: &QueryContext,
        query: Query,
    ) -> Result<FeatureStream, StoreError> {
        cancelled(context)?;
        self.source.verify_async(&context.cancellation).await?;
        self.control.verify_async(&context.cancellation).await?;
        if query.type_name != self.schema.name {
            return Err(StoreError::TypeNotFound);
        }
        query.validate(&self.schema)?;
        if query
            .sort
            .iter()
            .any(|field| field.property == GEOMETRY_COLUMN)
        {
            return Err(StoreError::UnsupportedCapability(Capability::Sort));
        }
        let projected = query.properties.clone().unwrap_or_else(|| {
            self.schema
                .attributes
                .iter()
                .map(|item| item.name.clone())
                .collect()
        });
        let requested_limit = query.limit;
        let limit = requested_limit
            .unwrap_or(context.max_features)
            .min(context.max_features);
        let path = self.path.clone();
        let offset = query.offset;
        let sort = query.sort.clone();
        let pruning_envelope = query
            .bbox
            .map(|value| value.0)
            .or_else(|| query.predicate.as_ref().and_then(predicate_envelope));
        let candidates = self.record_candidates(&query, pruning_envelope, context)?;
        let indexed_physical_rows =
            self.spatial_index.is_some() && indexed_physical_profile(pruning_envelope, self.bounds);
        let predicate = match (query.predicate, query.bbox) {
            (Some(predicate), Some((envelope, crs))) => Some(Predicate::And(vec![
                predicate,
                Predicate::Bbox {
                    property: GEOMETRY_COLUMN.to_owned(),
                    envelope,
                    crs,
                },
            ])),
            (Some(predicate), None) => Some(predicate),
            (None, Some((envelope, crs))) => Some(Predicate::Bbox {
                property: GEOMETRY_COLUMN.to_owned(),
                envelope,
                crs,
            }),
            (None, None) => None,
        };
        let schema = self.schema.clone();
        let decoding = self.decoding;
        let max_scan_features = context.max_scan_features;
        let cancellation = context.cancellation.clone();
        let (sender, receiver) = tokio::sync::mpsc::channel(8);
        let source = self.source.clone();
        let feature_ids = self.feature_ids.clone();
        let control = self.control.clone();
        tokio::task::spawn_blocking(move || {
            let result = stream_file(
                &path,
                &projected,
                offset,
                limit,
                requested_limit.is_none(),
                predicate.as_ref(),
                &schema,
                decoding,
                candidates.as_deref(),
                indexed_physical_rows,
                &sort,
                max_scan_features,
                &cancellation,
                &sender,
                &source,
                &feature_ids,
                &control,
            );
            if let Err(error) = result {
                let _ = sender.blocking_send(Err(error));
            }
        });
        Ok(Box::pin(ReceiverStream::new(receiver)))
    }

    async fn begin(
        &self,
        context: &QueryContext,
        _mode: TransactionMode,
    ) -> Result<Box<dyn Transaction>, StoreError> {
        cancelled(context)?;
        Err(StoreError::UnsupportedCapability(Capability::Transactions))
    }
}

fn resource_id_record_candidates(
    predicate: &Predicate,
    ids: &fid_index::FidIndex,
) -> Result<Option<Vec<u64>>, StoreError> {
    Ok(match predicate {
        Predicate::Exclude => Some(Vec::new()),
        Predicate::ResourceId(resource_id) => Some(ids.record(resource_id)?.into_iter().collect()),
        Predicate::Or(children)
            if !children.is_empty()
                && children
                    .iter()
                    .all(|child| matches!(child, Predicate::ResourceId(_))) =>
        {
            let mut records = Vec::new();
            for child in children {
                if let Predicate::ResourceId(resource_id) = child
                    && let Some(record) = ids.record(resource_id)?
                {
                    records.push(record);
                }
            }
            records.sort_unstable();
            records.dedup();
            Some(records)
        }
        _ => None,
    })
}

fn bounded_sorted_candidates(
    records: impl Iterator<Item = u64>,
    max_scan_features: u64,
    cancellation: &tokio_util::sync::CancellationToken,
) -> Result<Vec<u64>, StoreError> {
    let capacity = usize::try_from(max_scan_features.saturating_add(1))
        .unwrap_or(usize::MAX)
        .min(MAX_INDEX_ENTRIES);
    let mut smallest = BinaryHeap::with_capacity(capacity);
    for record in records {
        if cancellation.is_cancelled() {
            return Err(StoreError::Cancelled);
        }
        if smallest.len() < capacity {
            smallest.push(record);
        } else if smallest.peek().is_some_and(|largest| record < *largest) {
            smallest.pop();
            smallest.push(record);
        }
    }
    Ok(smallest.into_sorted_vec())
}

fn predicate_envelope(predicate: &Predicate) -> Option<tastegeo_geometry::Envelope> {
    match predicate {
        Predicate::Bbox { envelope, .. } => Some(*envelope),
        // What lies apart from a geometry lies anywhere.
        Predicate::Spatial {
            relation, geometry, ..
        } if *relation != tastegeo_datastore_api::SpatialRelation::Disjoint => geometry.envelope(),
        Predicate::And(children) => children.iter().find_map(predicate_envelope),
        Predicate::Or(children) => {
            let mut envelopes = children.iter().map(predicate_envelope);
            let first = envelopes.next()??;
            envelopes.try_fold(first, |current, envelope| {
                envelope.map(|envelope| {
                    tastegeo_geometry::Envelope::new(
                        current.min_x.min(envelope.min_x),
                        current.min_y.min(envelope.min_y),
                        current.max_x.max(envelope.max_x),
                        current.max_y.max(envelope.max_y),
                    )
                })
            })
        }
        Predicate::ResourceId(_)
        | Predicate::Spatial { .. }
        | Predicate::Distance { .. }
        | Predicate::Not(_)
        | Predicate::Compare { .. }
        | Predicate::ArithmeticCompare { .. }
        | Predicate::FunctionCompare { .. }
        | Predicate::Between { .. }
        | Predicate::Like { .. }
        | Predicate::IsNull { .. }
        | Predicate::Expression(_)
        | Predicate::Include
        | Predicate::Exclude => None,
    }
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn stream_file(
    path: &Path,
    projected: &[String],
    offset: u64,
    limit: u64,
    enforce_feature_limit: bool,
    predicate: Option<&Predicate>,
    schema: &FeatureType,
    decoding: DbfDecoding,
    candidates: Option<&[u64]>,
    indexed_physical_rows: bool,
    sort: &[SortBy],
    max_scan_features: u64,
    cancellation: &tokio_util::sync::CancellationToken,
    sender: &tokio::sync::mpsc::Sender<Result<Feature, StoreError>>,
    source: &LocalSourceSnapshot,
    feature_ids: &fid_index::FidIndex,
    control: &editing::Guard,
) -> Result<(), StoreError> {
    source.verify_fast(cancellation)?;
    control.verify(cancellation)?;
    if limit == 0 && !enforce_feature_limit {
        return Ok(());
    }
    let geometry_only = schema
        .attributes
        .iter()
        .all(|descriptor| descriptor.name == GEOMETRY_COLUMN);
    let mut shape_reader = (geometry_only || indexed_physical_rows)
        .then(|| shapefile::ShapeReader::from_path(path).map_err(|_| StoreError::Backend))
        .transpose()?;
    let mut reader = (!geometry_only && !indexed_physical_rows)
        .then(|| encoded_reader(path, decoding.encoding))
        .transpose()?;
    let mut matched = 0_u64;
    let mut emitted = 0_u64;
    let count = if let Some(reader) = &mut shape_reader {
        reader.shape_count().map_err(|_| StoreError::Backend)?
    } else {
        reader
            .as_mut()
            .ok_or(StoreError::Backend)?
            .shape_count()
            .map_err(|_| StoreError::Backend)?
    };
    let mut physical = physical_dbf::PhysicalDbf::open(path, count, decoding.encoding)?;
    let count = u64::try_from(count).map_err(|_| StoreError::Backend)?;
    let mut ordering = (!sort.is_empty()).then(|| sorting::SortRecords::new(offset, limit, count));
    let records: Box<dyn Iterator<Item = u64> + '_> = if let Some(values) = candidates {
        Box::new(values.iter().copied().filter(|record| *record < count))
    } else {
        Box::new(0..count)
    };
    let max_scan_features = usize::try_from(max_scan_features).unwrap_or(usize::MAX);
    for (scanned, index) in records.enumerate() {
        if sender.is_closed() {
            return Err(StoreError::Cancelled);
        }
        if cancellation.is_cancelled() {
            return Err(StoreError::Cancelled);
        }
        if ordering.is_none() && !enforce_feature_limit && emitted == limit {
            break;
        }
        if scanned >= max_scan_features {
            return Err(StoreError::ScanLimitExceeded);
        }
        if physical.is_deleted(index)? && !indexed_physical_rows {
            continue;
        }
        // Validate bounded physical scalar bytes before dbase decodes a T field.
        // Invalid milliseconds must not reach a decoder that assumes a valid clock.
        let integers = physical.read_scalar_values(index, decoding.encoding)?;
        let index = usize::try_from(index).map_err(|_| StoreError::Backend)?;
        let (shape, record) = if let Some(reader) = &mut shape_reader {
            reader.seek(index).map_err(|_| StoreError::Backend)?;
            (
                reader
                    .iter_shapes()
                    .next()
                    .ok_or(StoreError::Backend)?
                    .map_err(|_| StoreError::Backend)?,
                if geometry_only {
                    None
                } else {
                    Some(physical.read_physical_record(
                        u64::try_from(index).map_err(|_| StoreError::Backend)?,
                        decoding.encoding,
                    )?)
                },
            )
        } else {
            let reader = reader.as_mut().ok_or(StoreError::Backend)?;
            reader.seek(index).map_err(|_| StoreError::Backend)?;
            let (shape, record) = reader
                .iter_shapes_and_records()
                .next()
                .ok_or(StoreError::Backend)?
                .map_err(|_| StoreError::Backend)?;
            (shape, Some(record))
        };
        let mut all_values = BTreeMap::new();
        for descriptor in &schema.attributes {
            let value = if descriptor.name == GEOMETRY_COLUMN {
                shape_value(&shape)?
            } else if let Some(value) = integers.get(&descriptor.name) {
                value.clone()
            } else {
                field_value(
                    record
                        .as_ref()
                        .and_then(|record| record.get(&descriptor.name))
                        .ok_or(StoreError::Backend)?,
                    descriptor.data_type,
                    decoding.timezone,
                )?
            };
            all_values.insert(descriptor.name.clone(), value);
        }
        let complete = Feature {
            id: feature_ids.id(u64::try_from(index).map_err(|_| StoreError::Backend)?)?,
            values: all_values,
        };
        if let Some(predicate) = predicate
            && !evaluate_predicate(predicate, &complete, schema)?
        {
            continue;
        }
        if let Some(ordering) = &mut ordering {
            matched += 1;
            ordering.offer(
                u64::try_from(index).map_err(|_| StoreError::Backend)?,
                record.as_ref(),
                sort,
                &complete.values,
            )?;
            continue;
        }
        if matched < offset {
            matched += 1;
            continue;
        }
        if emitted == limit {
            if enforce_feature_limit {
                sender
                    .blocking_send(Err(StoreError::FeatureLimitExceeded))
                    .map_err(|_| StoreError::Cancelled)?;
            }
            break;
        }
        let values = projected
            .iter()
            .map(|name| {
                complete
                    .values
                    .get(name)
                    .cloned()
                    .map(|value| (name.clone(), value))
                    .ok_or(StoreError::Backend)
            })
            .collect::<Result<BTreeMap<_, _>, _>>()?;
        emitted += 1;
        matched += 1;
        if sender
            .blocking_send(Ok(Feature {
                id: complete.id,
                values,
            }))
            .is_err()
        {
            return Ok(());
        }
    }
    source.verify_fast(cancellation)?;
    control.verify(cancellation)?;
    if let Some(ordering) = ordering {
        if enforce_feature_limit && matched.saturating_sub(offset) > limit {
            return Err(StoreError::FeatureLimitExceeded);
        }
        let records = ordering.page(offset, cancellation)?;
        // Re-read only the selected records, in sorted order, using the same
        // source-identity fence. Projection must not discard sort keys early.
        return stream_file(
            path,
            projected,
            0,
            limit,
            false,
            None,
            schema,
            decoding,
            Some(&records),
            indexed_physical_rows,
            &[],
            u64::try_from(max_scan_features).unwrap_or(u64::MAX),
            cancellation,
            sender,
            source,
            feature_ids,
            control,
        );
    }
    Ok(())
}

fn shape_value(shape: &Shape) -> Result<Value, StoreError> {
    let geometry = match shape {
        Shape::NullShape => return Ok(Value::Null),
        Shape::Point(point) => Geometry::Point(Some(Coordinate::xy(point.x, point.y))),
        Shape::PointZ(point) => Geometry::Point(Some(z_coordinate(point)?)),
        Shape::Multipoint(points) => Geometry::MultiPoint(
            points
                .points()
                .iter()
                .map(|point| Some(Coordinate::xy(point.x, point.y)))
                .collect(),
        ),
        Shape::MultipointZ(points) => Geometry::MultiPoint(
            points
                .points()
                .iter()
                .map(|point| z_coordinate(point).map(Some))
                .collect::<Result<Vec<_>, _>>()?,
        ),
        Shape::Polyline(line) => {
            let parts = line
                .parts()
                .iter()
                .map(|part| {
                    part.iter()
                        .map(|point| Coordinate::xy(point.x, point.y))
                        .collect()
                })
                .collect::<Vec<_>>();
            // The Shapefile PolyLine record type is multipart even when one record happens to
            // contain one part. Preserve that declared type so every feature has the stable
            // GeoTools/GeoServer MultiLineString contract.
            Geometry::MultiLineString(parts)
        }
        Shape::PolylineZ(line) => Geometry::MultiLineString(
            line.parts()
                .iter()
                .map(|part| part.iter().map(z_coordinate).collect::<Result<Vec<_>, _>>())
                .collect::<Result<Vec<_>, _>>()?,
        ),
        Shape::Polygon(polygon) => polygon_geometry(polygon.rings())?,
        Shape::PolygonZ(polygon) => polygon_z_geometry(polygon.rings())?,
        Shape::PointM(_)
        | Shape::MultipointM(_)
        | Shape::PolylineM(_)
        | Shape::PolygonM(_)
        | Shape::Multipatch(_) => {
            return Err(StoreError::UnsupportedCapability(Capability::Streaming));
        }
    };
    geometry
        .validate_structure(GeometryLimits::default())
        .map_err(|_| StoreError::InvalidFeature)?;
    Ok(Value::Geometry(geometry))
}

fn z_coordinate(point: &shapefile::PointZ) -> Result<Coordinate, StoreError> {
    if point.m != shapefile::NO_DATA {
        return Err(StoreError::UnsupportedCapability(Capability::Streaming));
    }
    Ok(Coordinate {
        x: point.x,
        y: point.y,
        z: Some(point.z),
    })
}

fn polygon_geometry(rings: &[PolygonRing<shapefile::Point>]) -> Result<Geometry, StoreError> {
    polygon_geometry_with(rings, |point| Ok(Coordinate::xy(point.x, point.y)))
}

fn polygon_z_geometry(rings: &[PolygonRing<shapefile::PointZ>]) -> Result<Geometry, StoreError> {
    polygon_geometry_with(rings, z_coordinate)
}

fn polygon_geometry_with<T>(
    rings: &[PolygonRing<T>],
    coordinate: impl Fn(&T) -> Result<Coordinate, StoreError>,
) -> Result<Geometry, StoreError> {
    let mut polygons: Vec<Vec<Vec<Coordinate>>> = Vec::new();
    for ring in rings {
        let coordinates = ring
            .points()
            .iter()
            .map(&coordinate)
            .collect::<Result<Vec<_>, _>>()?;
        match ring {
            PolygonRing::Outer(_) => polygons.push(vec![coordinates]),
            PolygonRing::Inner(_) => polygons
                .last_mut()
                .ok_or(StoreError::InvalidFeature)?
                .push(coordinates),
        }
    }
    // Polygon records are likewise multipart by schema; do not narrow individual records to
    // Polygon based on their current ring count.
    Ok(Geometry::MultiPolygon(polygons))
}

fn field_value(
    value: &FieldValue,
    data_type: DataType,
    timezone: Option<temporal::DbfTimezone>,
) -> Result<Value, StoreError> {
    let value = match value {
        FieldValue::Character(value) => Value::String(
            value
                .as_deref()
                .unwrap_or_default()
                .trim_matches(|c: char| c <= '\u{20}')
                .to_owned(),
        ),
        FieldValue::Numeric(value) if data_type == DataType::Int64 => value.map_or_else(
            || Ok(Value::Null),
            |value| exact_dbf_int64(value).map(Value::Int64),
        )?,
        FieldValue::Numeric(value) => value.map_or(Value::Null, Value::Float64),
        FieldValue::Logical(value) => value.map_or(Value::Null, Value::Boolean),
        FieldValue::Date(Some(value)) => match timezone {
            Some(timezone) => Value::DateTime(timezone.date(value)?),
            None => Value::Date(format!(
                "{:04}-{:02}-{:02}",
                value.year(),
                value.month(),
                value.day()
            )),
        },
        FieldValue::Date(None) => Value::Null,
        FieldValue::Float(value) => {
            value.map_or(Value::Null, |value| Value::Float64(f64::from(value)))
        }
        FieldValue::Integer(value) => Value::Int32(*value),
        FieldValue::Currency(value) | FieldValue::Double(value) => Value::Float64(*value),
        FieldValue::DateTime(value) => Value::DateTime(
            chrono::DateTime::from_timestamp(value.to_unix_timestamp(), 0)
                .ok_or(StoreError::InvalidFeature)?
                .to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        ),
        FieldValue::Memo(value) => Value::String(value.clone()),
    };
    Ok(value)
}

fn exact_dbf_int64(value: f64) -> Result<i64, StoreError> {
    if !value.is_finite() || value.fract() != 0.0 {
        return Err(StoreError::InvalidFeature);
    }
    format!("{value:.0}")
        .parse::<i64>()
        .map_err(|_| StoreError::InvalidFeature)
}

fn cancelled(context: &QueryContext) -> Result<(), StoreError> {
    if context.cancellation.is_cancelled() {
        Err(StoreError::Cancelled)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine as _;
    use futures_util::TryStreamExt;
    use rusqlite::{Connection, params};
    use tastegeo_crs::CrsId;
    use tastegeo_datastore_api::{Arithmetic, Comparison, Literal, SpatialRelation};
    use tastegeo_store_geopackage::GeoPackageStore;
    use tastegeo_store_postgis::{Relation, plan_query};

    #[tokio::test]
    async fn changed_sidecar_requires_reopen_and_preserves_snapshot() {
        let (directory, path) = fixture();
        let store = ShapefileStore::open_within(directory.path(), &path).unwrap();
        let context = QueryContext::new("sidecar-generation", 10);
        let schema = store.schema(&context, "states").await.unwrap();
        let snapshot_bytes = std::fs::read(&store.path).unwrap();
        let prj = path.with_extension("prj");
        let mut bytes = std::fs::read(&prj).unwrap();
        bytes.push(b'\n');
        std::fs::write(&prj, bytes).unwrap();
        assert!(store.schema(&context, "states").await.is_err());
        assert!(store.feature_types(&context).await.is_err());
        assert!(store.schema_type_hints(&context, "states").await.is_err());
        assert_eq!(std::fs::read(&store.path).unwrap(), snapshot_bytes);
        let reopened = ShapefileStore::open_within(directory.path(), &path).unwrap();
        assert_eq!(reopened.schema(&context, "states").await.unwrap(), schema);
        context.cancellation.cancel();
        assert!(matches!(
            reopened.schema(&context, "states").await,
            Err(StoreError::Cancelled)
        ));
    }

    fn fixture() -> (tempfile::TempDir, PathBuf) {
        let directory = tempfile::tempdir().unwrap();
        for (extension, encoded) in [
            (
                "shp",
                include_str!("../../../tests/fixtures/shapefile/states.shp.b64"),
            ),
            (
                "shx",
                include_str!("../../../tests/fixtures/shapefile/states.shx.b64"),
            ),
            (
                "dbf",
                include_str!("../../../tests/fixtures/shapefile/states.dbf.b64"),
            ),
            (
                "prj",
                include_str!("../../../tests/fixtures/shapefile/states.prj.b64"),
            ),
        ] {
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(encoded.trim())
                .unwrap();
            std::fs::write(directory.path().join(format!("states.{extension}")), bytes).unwrap();
        }
        let path = directory.path().join("states.shp");
        (directory, path)
    }

    #[test]
    fn spatial_candidates_keep_only_smallest_budget_plus_one_and_cancel() {
        let cancellation = tokio_util::sync::CancellationToken::new();
        assert_eq!(
            bounded_sorted_candidates([9, 1, 7, 2, 3].into_iter(), 2, &cancellation).unwrap(),
            vec![1, 2, 3]
        );
        cancellation.cancel();
        assert_eq!(
            bounded_sorted_candidates([1].into_iter(), 2, &cancellation),
            Err(StoreError::Cancelled)
        );
    }

    #[test]
    fn null_shapes_are_valid_but_have_no_spatial_index_entry() {
        assert_eq!(spatial_index_entry(&Shape::NullShape, 7), Ok(None));
    }

    #[test]
    fn point_z_preserves_height_and_rejects_measure_values() {
        let geometry = shape_value(&Shape::PointZ(shapefile::PointZ::new(
            1.0,
            2.0,
            3.0,
            shapefile::NO_DATA,
        )))
        .unwrap();
        assert_eq!(
            geometry,
            Value::Geometry(Geometry::Point(Some(Coordinate {
                x: 1.0,
                y: 2.0,
                z: Some(3.0),
            })))
        );
        assert_eq!(
            shape_value(&Shape::PointZ(shapefile::PointZ::new(1.0, 2.0, 3.0, 4.0))),
            Err(StoreError::UnsupportedCapability(Capability::Streaming))
        );
    }

    #[tokio::test]
    async fn exposes_bounded_dbf_and_multipart_schema_hints() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("typed.shp");
        let table = shapefile::dbase::TableWriterBuilder::new().add_numeric_field(
            shapefile::dbase::FieldName::try_from("whole").unwrap(),
            12,
            0,
        );
        let mut writer = shapefile::Writer::from_path(&path, table).unwrap();
        let mut record = shapefile::dbase::Record::default();
        record.insert(
            "whole".to_owned(),
            shapefile::dbase::FieldValue::Numeric(Some(7.0)),
        );
        writer
            .write_shape_and_record(&shapefile::Point::new(1.0, 2.0), &record)
            .unwrap();
        drop(writer);
        let (_fixture_directory, fixture_path) = fixture();
        std::fs::copy(
            fixture_path.with_extension("prj"),
            path.with_extension("prj"),
        )
        .unwrap();
        let store = ShapefileStore::open_within(directory.path(), &path).unwrap();
        let context = QueryContext::new("schema-hints", 10);
        let hints = store.schema_type_hints(&context, "typed").await.unwrap();
        assert_eq!(hints.get(GEOMETRY_COLUMN), Some(&SchemaTypeHint::Point));
        assert_eq!(hints.get("whole"), Some(&SchemaTypeHint::Integer64));
        let schema = store.schema(&context, "typed").await.unwrap();
        assert_eq!(schema.attributes[0].name, GEOMETRY_COLUMN);
        assert_eq!(schema.attributes[1].name, "whole");
        assert_eq!(schema.attributes[1].data_type, DataType::Int64);
        let features = store
            .query(
                &context,
                Query {
                    type_name: "typed".to_owned(),
                    properties: Some(vec!["whole".to_owned()]),
                    predicate: Some(Predicate::Compare {
                        property: "whole".to_owned(),
                        operator: tastegeo_datastore_api::Comparison::Equal,
                        literal: Literal::Int64(7),
                    }),
                    bbox: None,
                    sort: Vec::new(),
                    offset: 0,
                    limit: Some(1),
                },
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert!(matches!(
            features[0].values.get("whole"),
            Some(Value::Int64(7))
        ));
    }

    #[tokio::test]
    async fn streams_geometry_only_shapes_without_requiring_dbf_records() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("geometry_only.shp");
        let mut writer =
            shapefile::Writer::from_path(&path, shapefile::dbase::TableWriterBuilder::new())
                .unwrap();
        writer
            .write_shape_and_record(
                &shapefile::Point::new(1.0, 2.0),
                &shapefile::dbase::Record::default(),
            )
            .unwrap();
        drop(writer);
        let (_fixture_directory, fixture_path) = fixture();
        std::fs::copy(
            fixture_path.with_extension("prj"),
            path.with_extension("prj"),
        )
        .unwrap();
        let store = ShapefileStore::open_within(directory.path(), &path).unwrap();
        let context = QueryContext::new("geometry-only", 10);
        let features = store
            .query(
                &context,
                Query {
                    type_name: "geometry_only".into(),
                    properties: None,
                    predicate: None,
                    bbox: Some((
                        tastegeo_geometry::Envelope::new(0.0, 0.0, 3.0, 3.0),
                        CrsId::Epsg(4326),
                    )),
                    sort: Vec::new(),
                    offset: 0,
                    limit: Some(10),
                },
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(features.len(), 1);
        assert!(matches!(
            features[0].values.get(GEOMETRY_COLUMN),
            Some(Value::Geometry(Geometry::Point(Some(_))))
        ));
    }

    fn common_query() -> Query {
        Query {
            type_name: "roads".to_owned(),
            properties: Some(vec!["lanes".to_owned()]),
            predicate: Some(Predicate::And(vec![
                Predicate::ArithmeticCompare {
                    property: "lanes".to_owned(),
                    arithmetic: Arithmetic::Add,
                    operand: Literal::Float64(1.0),
                    comparison: Comparison::GreaterOrEqual,
                    target: Literal::Float64(3.0),
                },
                Predicate::Spatial {
                    property: GEOMETRY_COLUMN.to_owned(),
                    relation: SpatialRelation::Intersects,
                    geometry: tastegeo_geometry::Geometry::Point(Some(
                        tastegeo_geometry::Coordinate::xy(1.0, 1.0),
                    )),
                    crs: CrsId::Epsg(4326),
                },
            ])),
            bbox: None,
            sort: vec![],
            offset: 0,
            limit: Some(10),
        }
    }

    #[tokio::test]
    async fn identical_query_has_same_geopackage_and_shapefile_meaning() {
        use std::convert::TryFrom;

        let directory = tempfile::tempdir().unwrap();
        let shape_path = directory.path().join("roads.shp");
        let table = shapefile::dbase::TableWriterBuilder::new()
            .add_double_field(shapefile::dbase::FieldName::try_from("lanes").unwrap());
        let mut writer = shapefile::Writer::from_path(&shape_path, table).unwrap();
        for (lanes, x, y) in [(1.0, 0.0, 0.0), (2.0, 1.0, 1.0), (3.0, 2.0, 2.0)] {
            let mut record = shapefile::dbase::Record::default();
            record.insert(
                "lanes".to_owned(),
                shapefile::dbase::FieldValue::Double(lanes),
            );
            writer
                .write_shape_and_record(&shapefile::Point::new(x, y), &record)
                .unwrap();
        }
        drop(writer);
        let (_fixture_directory, fixture_path) = fixture();
        std::fs::copy(
            fixture_path.with_extension("prj"),
            shape_path.with_extension("prj"),
        )
        .unwrap();

        let gpkg_path = directory.path().join("roads.gpkg");
        let connection = Connection::open(&gpkg_path).unwrap();
        connection
            .pragma_update(None, "application_id", 0x4750_4B47_u32)
            .unwrap();
        connection
            .pragma_update(None, "user_version", 10_400_u32)
            .unwrap();
        connection.execute_batch("CREATE TABLE gpkg_spatial_ref_sys (srs_name TEXT NOT NULL, srs_id INTEGER PRIMARY KEY, organization TEXT NOT NULL, organization_coordsys_id INTEGER NOT NULL, definition TEXT NOT NULL, description TEXT); CREATE TABLE gpkg_contents (table_name TEXT NOT NULL PRIMARY KEY, data_type TEXT NOT NULL, identifier TEXT UNIQUE, description TEXT DEFAULT '', last_change DATETIME NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')), min_x DOUBLE, min_y DOUBLE, max_x DOUBLE, max_y DOUBLE, srs_id INTEGER, FOREIGN KEY (srs_id) REFERENCES gpkg_spatial_ref_sys(srs_id)); CREATE TABLE gpkg_geometry_columns (table_name TEXT NOT NULL, column_name TEXT NOT NULL, geometry_type_name TEXT NOT NULL, srs_id INTEGER NOT NULL, z TINYINT NOT NULL, m TINYINT NOT NULL, PRIMARY KEY (table_name, column_name), UNIQUE (table_name), FOREIGN KEY (table_name) REFERENCES gpkg_contents(table_name), FOREIGN KEY (srs_id) REFERENCES gpkg_spatial_ref_sys(srs_id)); CREATE TABLE roads (fid INTEGER PRIMARY KEY, the_geom POINT, lanes REAL); INSERT INTO gpkg_spatial_ref_sys VALUES ('Undefined Cartesian', -1, 'NONE', -1, 'undefined', NULL), ('Undefined Geographic', 0, 'NONE', 0, 'undefined', NULL), ('WGS 84', 4326, 'EPSG', 4326, 'GEOGCS[\"WGS 84\",DATUM[\"WGS_1984\",SPHEROID[\"WGS 84\",6378137,298.257223563]],PRIMEM[\"Greenwich\",0],UNIT[\"degree\",0.0174532925199433]]', NULL); INSERT INTO gpkg_contents (table_name, data_type, srs_id) VALUES ('roads', 'features', 4326); INSERT INTO gpkg_geometry_columns (table_name, column_name, geometry_type_name, srs_id, z, m) VALUES ('roads', 'the_geom', 'POINT', 4326, 0, 0);").unwrap();
        for (lanes, x, y) in [(1.0_f64, 0.0, 0.0), (2.0, 1.0, 1.0), (3.0, 2.0, 2.0)] {
            let mut blob = b"GP\x00\x01\xE6\x10\x00\x00".to_vec();
            blob.extend(
                tastegeo_geometry::to_wkb(
                    &tastegeo_geometry::Geometry::Point(Some(tastegeo_geometry::Coordinate::xy(
                        x, y,
                    ))),
                    tastegeo_geometry::WkbOptions::default(),
                    GeometryLimits::default(),
                )
                .unwrap(),
            );
            connection
                .execute(
                    "INSERT INTO roads (lanes, the_geom) VALUES (?1, ?2)",
                    params![lanes, blob],
                )
                .unwrap();
        }
        drop(connection);

        let shape = ShapefileStore::open_within(directory.path(), &shape_path).unwrap();
        let package = GeoPackageStore::open(gpkg_path).unwrap();
        let context = QueryContext::new("cross-store", 10);
        let shape_schema = shape.schema(&context, "roads").await.unwrap();
        let mut package_schema = package.schema(&context, "roads").await.unwrap();
        package_schema
            .attributes
            .retain(|attribute| attribute.name != "fid");
        assert_eq!(shape_schema, package_schema);
        let postgres_plan = plan_query(
            &Relation::new("public", "roads", "lanes").unwrap(),
            &shape_schema,
            &common_query(),
        )
        .unwrap();
        assert_eq!(postgres_plan.parameter_count(), 5);
        let shape_values = shape
            .query(&context, common_query())
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        let package_values = package
            .query(&context, common_query())
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(shape_values.len(), 1);
        assert_eq!(shape_values[0].values, package_values[0].values);
    }

    #[test]
    fn guesses_the_text_of_a_dbf_without_a_cpg() {
        let dbf = |name: &[u8], value: &[u8]| {
            let mut out = vec![0; 64];
            out[8] = 65;
            out[32..32 + name.len()].copy_from_slice(name);
            [out.as_slice(), b"\r ", value].concat()
        };
        let korean = |text| encoding_rs::EUC_KR.encode(text).0.into_owned();
        let name = korean("명칭");
        assert_eq!(dbf_charset(&dbf(&name, b"a")), Some("CP949"));
        let value = korean("서울특별시 종로구");
        assert_eq!(dbf_charset(&dbf(b"NAME", &value)), Some("CP949"));
        let value = korean("똠방각하");
        assert_eq!(dbf_charset(&dbf(b"NAME", &value)), Some("CP949"));
        assert_eq!(dbf_charset(&dbf("명칭".as_bytes(), b"a")), Some("UTF-8"));
        // ASCII, Latin-1 and Shift_JIS stay as they are.
        for value in [
            &b"Seoul"[..],
            b"Z\xfcrich Gen\xe8ve",
            b"\x93\x8c\x8b\x9e\x82\xcc",
        ] {
            assert_eq!(dbf_charset(&dbf(b"NAME", value)), None);
        }
        assert_eq!(dbf_charset(b"short"), None);
    }

    #[tokio::test]
    async fn cpg_and_explicit_fallback_decode_without_lossy_replacement() {
        use std::convert::TryFrom;

        let directory = tempfile::tempdir().unwrap();
        let shape_path = directory.path().join("encoded.shp");
        let table = shapefile::dbase::TableWriterBuilder::with_encoding(
            shapefile::dbase::encoding::EncodingRs::from(encoding_rs::EUC_KR),
        )
        .add_character_field(shapefile::dbase::FieldName::try_from("name").unwrap(), 32);
        let mut writer = shapefile::Writer::from_path(&shape_path, table).unwrap();
        let mut record = shapefile::dbase::Record::default();
        record.insert(
            "name".to_owned(),
            shapefile::dbase::FieldValue::Character(Some("서울".to_owned())),
        );
        writer
            .write_shape_and_record(&shapefile::Point::new(1.0, 1.0), &record)
            .unwrap();
        drop(writer);
        let (_fixture_directory, fixture_path) = fixture();
        std::fs::copy(
            fixture_path.with_extension("prj"),
            shape_path.with_extension("prj"),
        )
        .unwrap();
        std::fs::write(shape_path.with_extension("cpg"), "CP949\n").unwrap();

        let store = ShapefileStore::open_within(directory.path(), &shape_path).unwrap();
        let values = store
            .query(
                &QueryContext::new("encoding", 2),
                Query {
                    type_name: "encoded".to_owned(),
                    properties: Some(vec!["name".to_owned()]),
                    predicate: None,
                    bbox: None,
                    sort: vec![],
                    offset: 0,
                    limit: Some(1),
                },
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(values[0].values["name"], Value::String("서울".to_owned()));

        std::fs::write(shape_path.with_extension("cpg"), "unsupported-encoding").unwrap();
        assert!(matches!(
            ShapefileStore::open_within(directory.path(), &shape_path),
            Err(StoreError::InvalidSchema)
        ));
        std::fs::remove_file(shape_path.with_extension("cpg")).unwrap();
        let explicit = ShapefileStore::open_within_with_encoding(
            directory.path(),
            &shape_path,
            ShapefileEncoding::EucKr,
        )
        .unwrap();
        let values = explicit
            .query(
                &QueryContext::new("encoding-explicit", 2),
                Query {
                    type_name: "encoded".to_owned(),
                    properties: Some(vec!["name".to_owned()]),
                    predicate: None,
                    bbox: None,
                    sort: vec![],
                    offset: 0,
                    limit: Some(1),
                },
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(values[0].values["name"], Value::String("서울".to_owned()));
    }

    #[tokio::test]
    async fn resource_id_uses_direct_record_candidates_without_scan_amplification() {
        let (_fixture_directory, fixture_path) = fixture();
        let path = fixture_path.canonicalize().unwrap();
        let store = ShapefileStore::open_within(path.parent().unwrap(), &path).unwrap();
        let type_name = store.schema.name.clone();
        let query = Query {
            type_name,
            properties: Some(vec![GEOMETRY_COLUMN.to_owned()]),
            predicate: Some(Predicate::ResourceId("2".to_owned())),
            bbox: None,
            sort: vec![],
            offset: 0,
            limit: Some(1),
        };
        let feature = store
            .query(
                &QueryContext::new("shape-scan", 1).with_max_scan_features(2),
                query.clone(),
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(feature.len(), 1);
        assert_eq!(feature[0].id, "2");

        let direct = store
            .query(
                &QueryContext::new("shape-scan-limit", 1).with_max_scan_features(1),
                query.clone(),
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(direct.len(), 1);
        assert_eq!(direct[0].id, "2");

        let mut unknown = query;
        unknown.predicate = Some(Predicate::ResourceId("opaque-unknown".to_owned()));
        let unknown = store
            .query(
                &QueryContext::new("shape-unknown-id", 1).with_max_scan_features(1),
                unknown,
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(unknown, [] as [tastegeo_datastore_api::Feature; 0]);
    }

    #[tokio::test]
    #[allow(clippy::too_many_lines)]
    async fn reads_real_geoserver_fixture_with_projection_and_paging() {
        let (_fixture_directory, fixture_path) = fixture();
        let path = fixture_path.canonicalize().unwrap();
        let root = path.parent().unwrap();
        let store = ShapefileStore::open_within(root, &path).unwrap();
        let context = QueryContext::new("shape", 2);
        let schema = store.feature_types(&context).await.unwrap().pop().unwrap();
        let property = schema
            .attributes
            .iter()
            .find(|item| item.name != GEOMETRY_COLUMN)
            .unwrap()
            .name
            .clone();
        let features = store
            .query(
                &context,
                Query {
                    type_name: schema.name.clone(),
                    properties: Some(vec![property.clone(), GEOMETRY_COLUMN.to_owned()]),
                    predicate: None,
                    bbox: None,
                    sort: vec![],
                    offset: 1,
                    limit: Some(1),
                },
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(features.len(), 1);
        assert!(matches!(
            features[0].values[GEOMETRY_COLUMN],
            Value::Geometry(_)
        ));

        let literal = match &features[0].values[&property] {
            Value::String(value) | Value::Date(value) | Value::DateTime(value) => {
                Literal::String(value.clone())
            }
            Value::Int32(value) => Literal::Int64(i64::from(*value)),
            Value::Int64(value) => Literal::Int64(*value),
            Value::Float64(value) => Literal::Float64(*value),
            Value::Boolean(value) => Literal::Boolean(*value),
            _ => panic!("fixture property must be comparable"),
        };
        let envelope = match &features[0].values[GEOMETRY_COLUMN] {
            Value::Geometry(geometry) => geometry.envelope().unwrap(),
            _ => unreachable!(),
        };
        let filtered = store
            .query(
                &QueryContext::new("shape-filter", 10),
                Query {
                    type_name: store.schema.name.clone(),
                    properties: Some(vec![property.clone(), GEOMETRY_COLUMN.to_owned()]),
                    predicate: Some(Predicate::Compare {
                        property: property.clone(),
                        operator: Comparison::Equal,
                        literal,
                    }),
                    bbox: Some((envelope, store.schema.crs.unwrap())),
                    sort: vec![],
                    offset: 0,
                    limit: Some(10),
                },
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_ne!(filtered, [] as [tastegeo_datastore_api::Feature; 0]);

        let geometry = match &features[0].values[GEOMETRY_COLUMN] {
            Value::Geometry(geometry) => geometry.clone(),
            _ => unreachable!(),
        };
        let spatial = store
            .query(
                &QueryContext::new("shape-spatial", 10),
                Query {
                    type_name: store.schema.name.clone(),
                    properties: Some(vec![property.clone()]),
                    predicate: Some(Predicate::Spatial {
                        property: GEOMETRY_COLUMN.to_owned(),
                        relation: SpatialRelation::Intersects,
                        geometry,
                        crs: store.schema.crs.unwrap(),
                    }),
                    bbox: None,
                    sort: vec![],
                    offset: 0,
                    limit: Some(10),
                },
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_ne!(spatial, [] as [tastegeo_datastore_api::Feature; 0]);
        assert!(!spatial[0].values.contains_key(GEOMETRY_COLUMN));

        let limited = QueryContext::new("shape-limit", 1);
        let error = store
            .query(
                &limited,
                Query {
                    type_name: store.schema.name.clone(),
                    properties: Some(vec![GEOMETRY_COLUMN.to_owned()]),
                    predicate: None,
                    bbox: None,
                    sort: vec![],
                    offset: 0,
                    limit: None,
                },
            )
            .await
            .unwrap()
            .try_collect::<Vec<_>>()
            .await;
        assert_eq!(error, Err(StoreError::FeatureLimitExceeded));

        let cancelled = QueryContext::new("shape-cancel", 10_000);
        let stream = store
            .query(
                &cancelled,
                Query {
                    type_name: store.schema.name.clone(),
                    properties: Some(vec![GEOMETRY_COLUMN.to_owned()]),
                    predicate: None,
                    bbox: None,
                    sort: vec![],
                    offset: 0,
                    limit: Some(10_000),
                },
            )
            .await
            .unwrap();
        cancelled.cancellation.cancel();
        assert_eq!(
            stream.try_collect::<Vec<_>>().await,
            Err(StoreError::Cancelled)
        );
    }

    #[test]
    fn rejects_path_escape_missing_sidecars_and_unknown_prj() {
        let (_fixture_directory, fixture_path) = fixture();
        let path = fixture_path.canonicalize().unwrap();
        let unrelated = tempfile::tempdir().unwrap();
        assert!(matches!(
            ShapefileStore::open_within(unrelated.path(), &path),
            Err(StoreError::InvalidSchema)
        ));
        assert_eq!(
            parse_prj("LOCAL_CS[\"unknown\"]"),
            Err(StoreError::InvalidSchema)
        );

        let broken = tempfile::tempdir().unwrap();
        for extension in ["shp", "shx", "dbf", "prj"] {
            std::fs::copy(
                path.with_extension(extension),
                broken.path().join(format!("broken.{extension}")),
            )
            .unwrap();
        }
        std::fs::write(broken.path().join("broken.shp"), b"truncated").unwrap();
        assert!(matches!(
            ShapefileStore::open_within(broken.path(), "broken.shp"),
            Err(StoreError::Backend)
        ));
    }
}
