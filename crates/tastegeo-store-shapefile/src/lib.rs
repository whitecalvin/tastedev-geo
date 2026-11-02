#![doc = "Read-only `Shapefile` vector data-store adapter with constrained file access."]
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BinaryHeap};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use rstar::{AABB, RTree, RTreeObject};
use shapefile::dbase::{FieldType, FieldValue};
use shapefile::{PolygonRing, Shape, ShapeType};
use tastegeo_datastore_api::local_source::LocalSourceSnapshot;
use tastegeo_datastore_api::{
    AttributeDescriptor, Capabilities, Capability, DataType, Feature, FeatureStream, FeatureType,
    Predicate, Query, QueryContext, SchemaTypeHint, SchemaTypeHints, StoreError, Transaction,
    TransactionMode, Value, VectorStore, evaluate_predicate,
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
            Self::Windows1252 => encoding_rs::WINDOWS_1252,
            Self::EucKr => encoding_rs::EUC_KR,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ShapefileStore {
    path: PathBuf,
    source: LocalSourceSnapshot,
    schema: FeatureType,
    encoding: ShapefileEncoding,
    schema_type_hints: SchemaTypeHints,
    spatial_index: Arc<RTree<SpatialIndexEntry>>,
}

impl ShapefileStore {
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
        build_spatial_index(&path).map_err(|error| match error {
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
        let source = pin_shapefile(&path)?;
        let path = source.reader_path(&path)?;
        let dbf = sidecar(&path, "dbf")?;
        let prj = sidecar(&path, "prj")?;
        sidecar(&path, "shx")?;
        let encoding = cpg_encoding(&path)?.unwrap_or(fallback_encoding);
        let schema_type_hints = read_schema_type_hints(&path, &dbf)?;
        let dbase = encoded_dbase_reader(&dbf, encoding)?;
        let mut attributes = dbase
            .fields()
            .iter()
            .map(|field| {
                portable_name(field.name())?;
                let data_type =
                    if schema_type_hints.get(field.name()) == Some(&SchemaTypeHint::Integer64) {
                        DataType::Int64
                    } else {
                        field_type(field.field_type())
                    };
                Ok(AttributeDescriptor {
                    name: field.name().to_owned(),
                    data_type,
                    nullable: true,
                    write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
                })
            })
            .collect::<Result<Vec<_>, StoreError>>()?;
        attributes.push(AttributeDescriptor {
            name: GEOMETRY_COLUMN.to_owned(),
            data_type: DataType::Geometry,
            nullable: true,
            write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
        });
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
        let spatial_index = Arc::new(build_spatial_index(&path)?);
        Ok(Self {
            path,
            source,
            schema,
            encoding,
            schema_type_hints,
            spatial_index,
        })
    }
}

fn pin_shapefile(path: &Path) -> Result<LocalSourceSnapshot, StoreError> {
    // Preserve small metadata limits before copying any potentially hostile sidecar.
    cpg_encoding(path)?;
    let prj = sidecar(path, "prj")?;
    if prj.metadata().map_err(|_| StoreError::Backend)?.len() > 64 * 1024 {
        return Err(StoreError::InvalidSchema);
    }
    LocalSourceSnapshot::capture(
        &[
            path.to_owned(),
            path.with_extension("dbf"),
            path.with_extension("shx"),
            path.with_extension("prj"),
        ],
        &[path.with_extension("cpg")],
    )
}

fn read_schema_type_hints(path: &Path, dbf: &Path) -> Result<SchemaTypeHints, StoreError> {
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
        let name =
            std::str::from_utf8(&descriptor[..end]).map_err(|_| StoreError::InvalidSchema)?;
        portable_name(name)?;
        hints.insert(name.to_owned(), SchemaTypeHint::Integer64);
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

fn build_spatial_index(path: &Path) -> Result<RTree<SpatialIndexEntry>, StoreError> {
    let mut reader = shapefile::ShapeReader::from_path(path).map_err(|_| StoreError::Backend)?;
    let mut entries = Vec::new();
    for (index, shape) in reader.iter_shapes().enumerate() {
        if entries.len() >= MAX_INDEX_ENTRIES {
            return Err(StoreError::InvalidSchema);
        }
        if let Some(entry) = spatial_index_entry(
            &shape.map_err(|_| StoreError::Backend)?,
            u64::try_from(index).map_err(|_| StoreError::Backend)?,
        )? {
            entries.push(entry);
        }
    }
    Ok(RTree::bulk_load(entries))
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

fn cpg_encoding(path: &Path) -> Result<Option<ShapefileEncoding>, StoreError> {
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
    let label = std::fs::read_to_string(candidate).map_err(|_| StoreError::InvalidSchema)?;
    let normalized = label
        .trim()
        .to_ascii_uppercase()
        .replace(['-', '_', ' '], "");
    match normalized.as_str() {
        "UTF8" | "65001" => Ok(Some(ShapefileEncoding::Utf8)),
        "WINDOWS1252" | "CP1252" | "1252" => Ok(Some(ShapefileEncoding::Windows1252)),
        "EUCKR" | "CP949" | "WINDOWS949" | "949" => Ok(Some(ShapefileEncoding::EucKr)),
        _ => Err(StoreError::InvalidSchema),
    }
}

fn encoded_dbase_reader(
    path: &Path,
    encoding: ShapefileEncoding,
) -> Result<shapefile::dbase::Reader<BufReader<File>>, StoreError> {
    let source = BufReader::new(File::open(path).map_err(|_| StoreError::Backend)?);
    shapefile::dbase::Reader::new_with_encoding(
        source,
        shapefile::dbase::encoding::EncodingRs::from(encoding.encoding()),
    )
    .map_err(|_| StoreError::Backend)
}

fn encoded_reader(
    path: &Path,
    encoding: ShapefileEncoding,
) -> Result<shapefile::Reader<BufReader<File>, BufReader<File>>, StoreError> {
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
    fn capabilities(&self) -> Capabilities {
        Capabilities::new([
            Capability::SchemaDiscovery,
            Capability::Projection,
            Capability::Filter,
            Capability::Bbox,
            Capability::Paging,
            Capability::Streaming,
            Capability::Cancellation,
        ])
    }

    async fn feature_types(&self, context: &QueryContext) -> Result<Vec<FeatureType>, StoreError> {
        cancelled(context)?;
        self.source.verify_async(&context.cancellation).await?;
        Ok(vec![self.schema.clone()])
    }

    async fn schema(
        &self,
        context: &QueryContext,
        type_name: &str,
    ) -> Result<FeatureType, StoreError> {
        cancelled(context)?;
        self.source.verify_async(&context.cancellation).await?;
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
        if query.type_name != self.schema.name {
            return Err(StoreError::TypeNotFound);
        }
        query.validate(&self.schema)?;
        if !query.sort.is_empty() {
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
        let pruning_envelope = query
            .bbox
            .map(|value| value.0)
            .or_else(|| query.predicate.as_ref().and_then(predicate_envelope));
        let candidates = if let Some(resource_ids) = query
            .predicate
            .as_ref()
            .and_then(resource_id_record_candidates)
        {
            Some(resource_ids)
        } else if let Some(envelope) = pruning_envelope {
            let query = AABB::from_corners(
                [envelope.min_x, envelope.min_y],
                [envelope.max_x, envelope.max_y],
            );
            Some(bounded_sorted_candidates(
                self.spatial_index
                    .locate_in_envelope_intersecting(&query)
                    .map(|entry| entry.record),
                context.max_scan_features,
                &context.cancellation,
            )?)
        } else {
            None
        };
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
        let encoding = self.encoding;
        let max_scan_features = context.max_scan_features;
        let cancellation = context.cancellation.clone();
        let (sender, receiver) = tokio::sync::mpsc::channel(8);
        let source = self.source.clone();
        tokio::task::spawn_blocking(move || {
            let result = stream_file(
                &path,
                &projected,
                offset,
                limit,
                requested_limit.is_none(),
                predicate.as_ref(),
                &schema,
                encoding,
                candidates.as_deref(),
                max_scan_features,
                &cancellation,
                &sender,
                &source,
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

fn resource_id_record_candidates(predicate: &Predicate) -> Option<Vec<u64>> {
    match predicate {
        Predicate::Exclude => Some(Vec::new()),
        Predicate::ResourceId(resource_id) => Some(
            resource_id
                .parse::<u64>()
                .ok()
                .and_then(|value| value.checked_sub(1))
                .into_iter()
                .collect(),
        ),
        Predicate::Or(children)
            if !children.is_empty()
                && children
                    .iter()
                    .all(|child| matches!(child, Predicate::ResourceId(_))) =>
        {
            let mut records = children
                .iter()
                .filter_map(|child| match child {
                    Predicate::ResourceId(resource_id) => resource_id
                        .parse::<u64>()
                        .ok()
                        .and_then(|value| value.checked_sub(1)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            records.sort_unstable();
            records.dedup();
            Some(records)
        }
        _ => None,
    }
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
        Predicate::Spatial { geometry, .. } => geometry.envelope(),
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
        | Predicate::Distance { .. }
        | Predicate::Not(_)
        | Predicate::Compare { .. }
        | Predicate::ArithmeticCompare { .. }
        | Predicate::FunctionCompare { .. }
        | Predicate::Between { .. }
        | Predicate::Like { .. }
        | Predicate::IsNull { .. }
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
    encoding: ShapefileEncoding,
    candidates: Option<&[u64]>,
    max_scan_features: u64,
    cancellation: &tokio_util::sync::CancellationToken,
    sender: &tokio::sync::mpsc::Sender<Result<Feature, StoreError>>,
    source: &LocalSourceSnapshot,
) -> Result<(), StoreError> {
    source.verify_fast(cancellation)?;
    let geometry_only = schema
        .attributes
        .iter()
        .all(|descriptor| descriptor.name == GEOMETRY_COLUMN);
    let mut shape_reader = geometry_only
        .then(|| shapefile::ShapeReader::from_path(path).map_err(|_| StoreError::Backend))
        .transpose()?;
    let mut reader = (!geometry_only)
        .then(|| encoded_reader(path, encoding))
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
    let count = u64::try_from(count).map_err(|_| StoreError::Backend)?;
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
        if !enforce_feature_limit && emitted == limit {
            break;
        }
        if scanned >= max_scan_features {
            return Err(StoreError::ScanLimitExceeded);
        }
        let index = usize::try_from(index).map_err(|_| StoreError::Backend)?;
        let (shape, record) = if let Some(reader) = &mut shape_reader {
            reader.seek(index).map_err(|_| StoreError::Backend)?;
            (
                reader
                    .iter_shapes()
                    .next()
                    .ok_or(StoreError::Backend)?
                    .map_err(|_| StoreError::Backend)?,
                None,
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
            } else {
                field_value(
                    record
                        .as_ref()
                        .and_then(|record| record.get(&descriptor.name))
                        .ok_or(StoreError::Backend)?,
                    descriptor.data_type,
                )?
            };
            all_values.insert(descriptor.name.clone(), value);
        }
        let complete = Feature {
            id: (index + 1).to_string(),
            values: all_values,
        };
        if let Some(predicate) = predicate
            && !evaluate_predicate(predicate, &complete, schema)?
        {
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
    source.verify_fast(cancellation)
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

fn field_value(value: &FieldValue, data_type: DataType) -> Result<Value, StoreError> {
    let value = match value {
        FieldValue::Character(value) => Value::String(value.clone().unwrap_or_default()),
        FieldValue::Numeric(value) if data_type == DataType::Int64 => value.map_or_else(
            || Ok(Value::Null),
            |value| exact_dbf_int64(value).map(Value::Int64),
        )?,
        FieldValue::Numeric(value) => value.map_or(Value::Null, Value::Float64),
        FieldValue::Logical(value) => value.map_or(Value::Null, Value::Boolean),
        FieldValue::Date(value) => value
            .as_ref()
            .map_or(Value::Null, |value| Value::Date(value.to_string())),
        FieldValue::Float(value) => {
            value.map_or(Value::Null, |value| Value::Float64(f64::from(value)))
        }
        FieldValue::Integer(value) => Value::Int32(*value),
        FieldValue::Currency(value) | FieldValue::Double(value) => Value::Float64(*value),
        FieldValue::DateTime(value) => Value::DateTime(format!("{value:?}")),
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
        assert_eq!(schema.attributes[0].data_type, DataType::Int64);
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
        connection.execute_batch("CREATE TABLE gpkg_spatial_ref_sys (srs_name TEXT NOT NULL, srs_id INTEGER PRIMARY KEY, organization TEXT NOT NULL, organization_coordsys_id INTEGER NOT NULL, definition TEXT NOT NULL, description TEXT); CREATE TABLE gpkg_contents (table_name TEXT NOT NULL PRIMARY KEY, data_type TEXT NOT NULL, identifier TEXT UNIQUE, description TEXT DEFAULT '', last_change DATETIME NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')), min_x DOUBLE, min_y DOUBLE, max_x DOUBLE, max_y DOUBLE, srs_id INTEGER, FOREIGN KEY (srs_id) REFERENCES gpkg_spatial_ref_sys(srs_id)); CREATE TABLE gpkg_geometry_columns (table_name TEXT NOT NULL, column_name TEXT NOT NULL, geometry_type_name TEXT NOT NULL, srs_id INTEGER NOT NULL, z TINYINT NOT NULL, m TINYINT NOT NULL, PRIMARY KEY (table_name, column_name), UNIQUE (table_name), FOREIGN KEY (table_name) REFERENCES gpkg_contents(table_name), FOREIGN KEY (srs_id) REFERENCES gpkg_spatial_ref_sys(srs_id)); CREATE TABLE roads (fid INTEGER PRIMARY KEY, lanes REAL, the_geom POINT); INSERT INTO gpkg_spatial_ref_sys VALUES ('Undefined Cartesian', -1, 'NONE', -1, 'undefined', NULL), ('Undefined Geographic', 0, 'NONE', 0, 'undefined', NULL), ('WGS 84', 4326, 'EPSG', 4326, 'GEOGCS[\"WGS 84\",DATUM[\"WGS_1984\",SPHEROID[\"WGS 84\",6378137,298.257223563]],PRIMEM[\"Greenwich\",0],UNIT[\"degree\",0.0174532925199433]]', NULL); INSERT INTO gpkg_contents (table_name, data_type, srs_id) VALUES ('roads', 'features', 4326); INSERT INTO gpkg_geometry_columns (table_name, column_name, geometry_type_name, srs_id, z, m) VALUES ('roads', 'the_geom', 'POINT', 4326, 0, 0);").unwrap();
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
