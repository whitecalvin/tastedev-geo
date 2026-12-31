#![doc = "Bounded WMTS 1.0 protocol models and capabilities serialization."]
#![forbid(unsafe_code)]
pub mod mvt;

use std::collections::BTreeSet;
use std::fmt::Write as _;

use tastegeo_ogc_common::{RequestContext, Service, ServiceProvider, Version};

/// Stable internal identifier used by workspace wiring.
pub const COMPONENT: &str = "wmts";

const MAX_TEXT_BYTES: usize = 4096;
const MAX_LAYERS: usize = 10_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceMetadata {
    pub title: String,
    pub abstract_text: String,
    pub keywords: Vec<String>,
    pub online_resource: String,
    pub provider: Option<ServiceProvider>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayerSummary {
    pub identifier: String,
    pub title: String,
    pub abstract_text: Option<String>,
    pub default_style: String,
    pub styles: Vec<String>,
    pub queryable: bool,
    pub geographic_bounds: Option<TileBounds>,
    pub web_mercator_bounds: Option<TileBounds>,
    pub dimensions: Vec<SampleDimension>,
    /// A published vector layer, also served as Mapbox vector tiles ([`mvt::MVT_FORMAT`]).
    pub vector: bool,
    /// Width and height of the WMS legend of each of `styles`; 20 by 20 where there is none.
    pub legend_sizes: Vec<(u32, u32)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SampleDimension {
    pub identifier: String,
    pub values: Vec<String>,
    pub default: Option<String>,
    pub current: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TileBounds {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

/// A tile matrix set of the WMTS profile. The built-in sets follow the `GeoWebCache` default
/// gridsets (`EPSG:900913`, `EPSG:4326`) plus TASTEGEO's Korean sets (`EPSG:5179`, `EPSG:5186`);
/// operators may add their own ([`MatrixSet::custom`]). Clients read every layout from the
/// capabilities document. Cloning is cheap (the definition is shared).
#[derive(Debug, Clone, PartialEq)]
pub struct MatrixSet(std::sync::Arc<GridDefinition>);

const WEB_MERCATOR_WORLD: f64 = 20_037_508.342_789_244;
/// Metres per degree on the WGS84 sphere `GeoWebCache` uses for geographic scale denominators.
const METERS_PER_DEGREE: f64 = 111_319.490_793_273_58;
/// OGC standardized rendering pixel size in metres.
const PIXEL_SIZE: f64 = 0.000_28;
/// Tile edge in pixels for every matrix set.
const TILE_PIXELS: f64 = 256.0;
/// Deepest level any matrix set may have.
pub const MAX_MATRIX_LEVEL: u8 = 30;

/// The layout of one matrix set.
#[derive(Debug, Clone, PartialEq)]
struct GridDefinition {
    identifier: String,
    epsg: u32,
    /// Lower left corner of the extent in east, north order.
    origin: (f64, f64),
    /// Matrix width and height at level 0.
    tiles: (u32, u32),
    /// Edge of a level 0 tile in CRS units.
    span: f64,
    max_level: u8,
    meters_per_unit: f64,
    /// True when the EPSG axis order is north first (WMS 1.3 BBOX and `TopLeftCorner`).
    north_first: bool,
    well_known: &'static str,
    /// Operator-defined (its layout may change under the same identifier).
    custom: bool,
}

const KOREA_SPAN: f64 = 2048.0 * TILE_PIXELS;
const WEB_MERCATOR_ID: &str = "EPSG:900913";

/// What an operator gives for a custom matrix set.
#[derive(Debug, Clone, PartialEq)]
pub struct MatrixSetSpec {
    pub identifier: String,
    /// The EPSG code of the CRS; it must be one the built-in transforms support.
    pub epsg: u32,
    /// Lower left corner of the level 0 matrix (east, north) in CRS units.
    pub origin_x: f64,
    pub origin_y: f64,
    /// Matrix width and height at level 0.
    pub tiles_wide: u32,
    pub tiles_high: u32,
    /// Size of one pixel at level 0 in CRS units; each level halves it.
    pub resolution: f64,
    /// Deepest level (0 to [`MAX_MATRIX_LEVEL`]).
    pub max_level: u8,
}

/// Why a custom matrix set is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatrixSetError {
    Identifier,
    Crs,
    Origin,
    Tiles,
    Resolution,
    Levels,
}

impl MatrixSet {
    fn builtin(definition: GridDefinition) -> Self {
        Self(std::sync::Arc::new(definition))
    }

    /// `EPSG:900913`: Google Maps compatible web mercator, one tile at level 0, levels 0 to 30.
    #[must_use]
    pub fn web_mercator() -> Self {
        Self::builtin(GridDefinition {
            identifier: WEB_MERCATOR_ID.to_owned(),
            epsg: 3857,
            origin: (-WEB_MERCATOR_WORLD, -WEB_MERCATOR_WORLD),
            tiles: (1, 1),
            span: WEB_MERCATOR_WORLD * 2.0,
            max_level: 30,
            meters_per_unit: 1.0,
            north_first: false,
            well_known: "urn:ogc:def:wkss:OGC:1.0:GoogleMapsCompatible",
            custom: false,
        })
    }

    /// `EPSG:4326`: geographic degrees, two tiles side by side at level 0 (0.703125 degrees per
    /// pixel), levels 0 to 21.
    #[must_use]
    pub fn wgs84() -> Self {
        Self::builtin(GridDefinition {
            identifier: "EPSG:4326".to_owned(),
            epsg: 4326,
            origin: (-180.0, -90.0),
            tiles: (2, 1),
            span: 180.0,
            max_level: 21,
            meters_per_unit: METERS_PER_DEGREE,
            north_first: true,
            well_known: "",
            custom: false,
        })
    }

    /// `EPSG:5179`: Korea 2000 unified (UTM-K), 4 × 3 tiles of 2048 m pixels at level 0, levels 0 to 14.
    #[must_use]
    pub fn korea_unified() -> Self {
        Self::builtin(GridDefinition {
            identifier: "EPSG:5179".to_owned(),
            epsg: 5179,
            origin: (90_112.0, 1_192_896.0),
            tiles: (4, 3),
            span: KOREA_SPAN,
            max_level: 14,
            meters_per_unit: 1.0,
            north_first: true,
            well_known: "",
            custom: false,
        })
    }

    /// `EPSG:5186`: Korea 2000 central belt, 2 × 3 tiles of 2048 m pixels at level 0, levels 0 to 14.
    #[must_use]
    pub fn korea_central() -> Self {
        Self::builtin(GridDefinition {
            identifier: "EPSG:5186".to_owned(),
            epsg: 5186,
            origin: (-30_000.0, -60_000.0),
            tiles: (2, 3),
            span: KOREA_SPAN,
            max_level: 14,
            meters_per_unit: 1.0,
            north_first: true,
            well_known: "",
            custom: false,
        })
    }

    /// The built-in matrix sets, in advertising order.
    #[must_use]
    pub fn builtins() -> Vec<Self> {
        vec![
            Self::web_mercator(),
            Self::wgs84(),
            Self::korea_unified(),
            Self::korea_central(),
        ]
    }

    /// Builds an operator-defined matrix set.
    ///
    /// # Errors
    /// Refuses identifiers that are empty, too long, contain characters outside
    /// `A-Z a-z 0-9 _ . : -` or name a built-in set; CRSs the built-in transforms cannot reach
    /// from WGS 84; non-finite origins; zero or oversized matrices; non-positive resolutions; and
    /// levels beyond [`MAX_MATRIX_LEVEL`] or whose matrices would overflow.
    pub fn custom(spec: &MatrixSetSpec) -> Result<Self, MatrixSetError> {
        let identifier = spec.identifier.trim();
        if identifier.is_empty()
            || identifier.len() > 64
            || !identifier
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || "_.:-".contains(character))
            || Self::builtins()
                .iter()
                .any(|builtin| builtin.identifier().eq_ignore_ascii_case(identifier))
        {
            return Err(MatrixSetError::Identifier);
        }
        let crs = tastegeo_crs::CrsId::Epsg(spec.epsg);
        let meters_per_unit = match crs.coordinate_unit() {
            Some(tastegeo_crs::CoordinateUnit::Degree) => METERS_PER_DEGREE,
            Some(tastegeo_crs::CoordinateUnit::Metre) => 1.0,
            None => return Err(MatrixSetError::Crs),
        };
        if !tastegeo_crs::supports_transform(tastegeo_crs::CrsId::Epsg(4326), crs) {
            return Err(MatrixSetError::Crs);
        }
        if !spec.origin_x.is_finite() || !spec.origin_y.is_finite() {
            return Err(MatrixSetError::Origin);
        }
        if spec.tiles_wide == 0
            || spec.tiles_high == 0
            || spec.tiles_wide > 1024
            || spec.tiles_high > 1024
        {
            return Err(MatrixSetError::Tiles);
        }
        if !(spec.resolution.is_finite() && spec.resolution > 0.0) {
            return Err(MatrixSetError::Resolution);
        }
        let scale = 1_u32
            .checked_shl(u32::from(spec.max_level))
            .filter(|_| spec.max_level <= MAX_MATRIX_LEVEL)
            .ok_or(MatrixSetError::Levels)?;
        if spec.tiles_wide.checked_mul(scale).is_none()
            || spec.tiles_high.checked_mul(scale).is_none()
        {
            return Err(MatrixSetError::Levels);
        }
        Ok(Self(std::sync::Arc::new(GridDefinition {
            identifier: identifier.to_owned(),
            epsg: spec.epsg,
            origin: (spec.origin_x, spec.origin_y),
            tiles: (spec.tiles_wide, spec.tiles_high),
            span: spec.resolution * TILE_PIXELS,
            max_level: spec.max_level,
            meters_per_unit,
            north_first: crs.authority_axis_order() == tastegeo_crs::AxisOrder::NorthEast,
            well_known: "",
            custom: true,
        })))
    }

    /// The identifier used in `TILEMATRIXSET` and as the `TILEMATRIX` prefix.
    #[must_use]
    pub fn identifier(&self) -> &str {
        &self.0.identifier
    }

    /// Finds a matrix set by identifier among `sets`, ignoring ASCII case.
    #[must_use]
    pub fn find(sets: &[Self], identifier: &str) -> Option<Self> {
        sets.iter()
            .find(|set| set.identifier().eq_ignore_ascii_case(identifier))
            .cloned()
    }

    /// Finds a built-in matrix set by identifier, ignoring ASCII case.
    #[must_use]
    pub fn parse(identifier: &str) -> Option<Self> {
        Self::find(&Self::builtins(), identifier)
    }

    /// The layout as an operator would give it (also for the built-ins).
    #[must_use]
    pub fn layout(&self) -> MatrixSetSpec {
        MatrixSetSpec {
            identifier: self.0.identifier.clone(),
            epsg: self.0.epsg,
            origin_x: self.0.origin.0,
            origin_y: self.0.origin.1,
            tiles_wide: self.0.tiles.0,
            tiles_high: self.0.tiles.1,
            resolution: self.0.span / TILE_PIXELS,
            max_level: self.0.max_level,
        }
    }

    /// True for an operator-defined set.
    #[must_use]
    pub fn is_custom(&self) -> bool {
        self.0.custom
    }

    /// The matrix set part of a tile cache key: the identifier, plus a fingerprint of the layout
    /// for operator-defined sets, so tiles cached under an older layout are never served.
    #[must_use]
    pub fn cache_key(&self) -> String {
        if !self.0.custom {
            return self.0.identifier.clone();
        }
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        let layout = format!(
            "{}|{}|{}|{}|{}|{}|{}",
            self.0.epsg,
            self.0.origin.0.to_bits(),
            self.0.origin.1.to_bits(),
            self.0.tiles.0,
            self.0.tiles.1,
            self.0.span.to_bits(),
            self.0.max_level
        );
        for byte in layout.bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        format!("{}#{hash:016x}", self.0.identifier)
    }

    /// True for the built-in Google Maps compatible set.
    #[must_use]
    pub fn is_web_mercator(&self) -> bool {
        self.identifier() == WEB_MERCATOR_ID
    }

    /// The deepest level of the set.
    #[must_use]
    pub fn max_level(&self) -> u8 {
        self.0.max_level
    }

    /// The EPSG code tiles are rendered in through WMS 1.3.
    #[must_use]
    pub fn epsg(&self) -> u32 {
        self.0.epsg
    }

    /// The CRS tiles are rendered in through WMS 1.3.
    #[must_use]
    pub fn render_crs(&self) -> String {
        format!("EPSG:{}", self.epsg())
    }

    /// Matrix width and height (columns, rows) at `level`; `None` above the deepest level.
    #[must_use]
    pub fn matrix_size(&self, level: u8) -> Option<(u32, u32)> {
        if level > self.0.max_level {
            return None;
        }
        let scale = 1_u32.checked_shl(u32::from(level))?;
        Some((
            self.0.tiles.0.checked_mul(scale)?,
            self.0.tiles.1.checked_mul(scale)?,
        ))
    }

    /// The full extent of the set in its CRS units (`x` = easting or longitude).
    #[must_use]
    pub fn extent(&self) -> TileBounds {
        let definition = &self.0;
        TileBounds {
            min_x: definition.origin.0,
            min_y: definition.origin.1,
            max_x: definition.origin.0 + definition.span * f64::from(definition.tiles.0),
            max_y: definition.origin.1 + definition.span * f64::from(definition.tiles.1),
        }
    }

    /// Edge length of one tile at `level` in CRS units.
    fn span(&self, level: u8) -> Option<f64> {
        (level <= self.0.max_level).then(|| self.0.span / f64::from(1_u32 << level))
    }

    /// Bounds of one tile in CRS units; rows count down from the top edge.
    #[must_use]
    pub fn tile_bounds(&self, level: u8, row: u32, column: u32) -> Option<TileBounds> {
        let span = self.span(level)?;
        let extent = self.extent();
        let min_x = extent.min_x + f64::from(column) * span;
        let max_y = extent.max_y - f64::from(row) * span;
        Some(TileBounds {
            min_x,
            min_y: max_y - span,
            max_x: min_x + span,
            max_y,
        })
    }

    /// The layer bounds in this set's CRS.
    #[must_use]
    pub fn layer_bounds(&self, layer: &LayerSummary) -> Option<TileBounds> {
        self.bounds_for(layer.web_mercator_bounds, layer.geographic_bounds)
    }

    /// Picks or derives bounds in this set's CRS from web mercator and geographic layer bounds.
    /// Other CRSs transform the geographic bounds; `None` when they are unknown or cannot be
    /// transformed (the whole matrix is then allowed).
    #[must_use]
    pub fn bounds_for(
        &self,
        web_mercator: Option<TileBounds>,
        geographic: Option<TileBounds>,
    ) -> Option<TileBounds> {
        match self.epsg() {
            3857 => web_mercator,
            4326 => geographic,
            epsg => project_bounds(geographic?, tastegeo_crs::CrsId::Epsg(epsg)),
        }
    }

    /// True when WMS 1.3 and the CRS URN list the northing first.
    fn north_first(&self) -> bool {
        self.0.north_first
    }

    fn scale_denominator(&self, level: u8) -> Option<f64> {
        let span = self.span(level)?;
        Some(span / TILE_PIXELS * self.0.meters_per_unit / PIXEL_SIZE)
    }

    fn well_known(&self) -> &'static str {
        self.0.well_known
    }
}

/// Projects geographic bounds by sampling their edges, so curved projected edges stay inside.
fn project_bounds(bounds: TileBounds, target: tastegeo_crs::CrsId) -> Option<TileBounds> {
    const STEPS: u32 = 8;
    if !valid_bounds(bounds) {
        return None;
    }
    let mut points = Vec::new();
    for step in 0..=STEPS {
        let fraction = f64::from(step) / f64::from(STEPS);
        let x = bounds.min_x + (bounds.max_x - bounds.min_x) * fraction;
        let y = bounds.min_y + (bounds.max_y - bounds.min_y) * fraction;
        for (x, y) in [
            (x, bounds.min_y),
            (x, bounds.max_y),
            (bounds.min_x, y),
            (bounds.max_x, y),
        ] {
            points.push(tastegeo_geometry::Coordinate {
                x,
                y: y.clamp(-89.9, 89.9),
                z: None,
            });
        }
    }
    let projected = tastegeo_crs::transform_coordinates(
        &points,
        tastegeo_crs::CrsId::Epsg(4326),
        target,
        tastegeo_crs::TransformLimits::default(),
    )
    .ok()?;
    let mut result = TileBounds {
        min_x: f64::INFINITY,
        min_y: f64::INFINITY,
        max_x: f64::NEG_INFINITY,
        max_y: f64::NEG_INFINITY,
    };
    for point in projected {
        result.min_x = result.min_x.min(point.x);
        result.min_y = result.min_y.min(point.y);
        result.max_x = result.max_x.max(point.x);
        result.max_y = result.max_y.max(point.y);
    }
    valid_bounds(result).then_some(result)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Capabilities {
    pub service: ServiceMetadata,
    pub layers: Vec<LayerSummary>,
    pub get_tile: bool,
    pub get_feature_info: bool,
    /// Matrix sets advertised and accepted: the built-ins plus operator-defined ones.
    pub matrix_sets: Vec<MatrixSet>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapabilitiesError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CapabilitiesSection {
    ServiceIdentification,
    ServiceProvider,
    OperationsMetadata,
    Contents,
    Themes,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetCapabilitiesPlan {
    pub sections: Option<BTreeSet<CapabilitiesSection>>,
    pub response_format: &'static str,
    pub update_sequence: UpdateSequenceDisposition,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateSequenceDisposition {
    Full,
    Current,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GetCapabilitiesError {
    InvalidRequest,
    VersionNegotiationFailed,
    MissingParameter(&'static str),
    InvalidParameter(&'static str),
    InvalidUpdateSequence,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GetTilePlan {
    pub layer: String,
    pub style: String,
    /// Canonical matrix set identifier (`EPSG:900913` or `EPSG:4326`).
    pub matrix_set: String,
    pub matrix: String,
    pub grid: MatrixSet,
    pub level: u8,
    pub row: u32,
    pub column: u32,
    pub format: String,
    pub bbox: (f64, f64, f64, f64),
    pub dimensions: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GetTileError {
    InvalidRequest,
    MissingParameter(&'static str),
    InvalidParameter(&'static str),
    MissingDimension(String),
    InvalidDimension(String),
    LayerNotDefined,
    TileOutOfRange(&'static str),
}

/// Plans the optional OWS Common parameters of a WMTS 1.0 `GetCapabilities` request.
///
/// A current update sequence produces an empty capabilities element, while an older
/// sequence produces the current document and a newer sequence is rejected.
///
/// # Errors
/// Returns a stable protocol error for unsupported versions, formats, sections, or
/// update-sequence values.
pub fn plan_get_capabilities(
    context: &RequestContext,
    current_update_sequence: u64,
) -> Result<GetCapabilitiesPlan, GetCapabilitiesError> {
    const WMTS_100: Version = Version {
        major: 1,
        minor: 0,
        patch: 0,
    };
    if context.service != Service::Wmts
        || !context.operation.eq_ignore_ascii_case("GetCapabilities")
        || context.version.is_some_and(|version| version != WMTS_100)
    {
        return Err(GetCapabilitiesError::InvalidRequest);
    }

    if let Some(accepted) = context.parameters.first("ACCEPTVERSIONS")
        && !accepted
            .split(',')
            .map(str::trim)
            .any(|version| version == "1.0.0")
    {
        return Err(GetCapabilitiesError::VersionNegotiationFailed);
    }

    let response_format = match context.parameters.first("ACCEPTFORMATS") {
        None => "text/xml; charset=utf-8",
        Some(formats)
            if formats
                .split(',')
                .map(str::trim)
                .any(|format| format.eq_ignore_ascii_case("application/xml")) =>
        {
            "application/xml"
        }
        Some(formats)
            if formats
                .split(',')
                .map(str::trim)
                .any(|format| format.eq_ignore_ascii_case("text/xml")) =>
        {
            "text/xml; charset=utf-8"
        }
        Some(_) => return Err(GetCapabilitiesError::InvalidParameter("ACCEPTFORMATS")),
    };

    let sections = context
        .parameters
        .first("SECTIONS")
        .map(parse_capabilities_sections)
        .transpose()?;

    let update_sequence = match context.parameters.first("UPDATESEQUENCE") {
        None => UpdateSequenceDisposition::Full,
        Some(value) => {
            let current = current_update_sequence.to_string();
            if value == current {
                UpdateSequenceDisposition::Current
            } else if update_sequence_is_older(value, &current) {
                UpdateSequenceDisposition::Full
            } else {
                return Err(GetCapabilitiesError::InvalidUpdateSequence);
            }
        }
    };
    Ok(GetCapabilitiesPlan {
        sections,
        response_format,
        update_sequence,
    })
}

fn update_sequence_is_older(requested: &str, current: &str) -> bool {
    match (requested.parse::<u64>(), current.parse::<u64>()) {
        (Ok(requested), Ok(current)) => requested < current,
        _ => requested < current,
    }
}

fn parse_capabilities_sections(
    value: &str,
) -> Result<BTreeSet<CapabilitiesSection>, GetCapabilitiesError> {
    let mut sections = BTreeSet::new();
    let values = value.split(',').map(str::trim).collect::<Vec<_>>();
    if value.is_empty() {
        return Err(GetCapabilitiesError::MissingParameter("SECTIONS"));
    }
    if values.is_empty() || values.iter().any(|value| value.is_empty()) {
        return Err(GetCapabilitiesError::InvalidParameter("SECTIONS"));
    }
    if values.iter().any(|value| value.eq_ignore_ascii_case("All")) {
        if values.len() != 1 {
            return Err(GetCapabilitiesError::InvalidParameter("SECTIONS"));
        }
        return Ok(BTreeSet::from([
            CapabilitiesSection::ServiceIdentification,
            CapabilitiesSection::ServiceProvider,
            CapabilitiesSection::OperationsMetadata,
            CapabilitiesSection::Contents,
            CapabilitiesSection::Themes,
        ]));
    }
    for value in values {
        let section = match value {
            "ServiceIdentification" => CapabilitiesSection::ServiceIdentification,
            "ServiceProvider" => CapabilitiesSection::ServiceProvider,
            "OperationsMetadata" => CapabilitiesSection::OperationsMetadata,
            "Contents" => CapabilitiesSection::Contents,
            "Themes" => CapabilitiesSection::Themes,
            _ => return Err(GetCapabilitiesError::InvalidParameter("SECTIONS")),
        };
        sections.insert(section);
    }
    Ok(sections)
}

#[derive(Debug, Clone, PartialEq)]
pub struct GetFeatureInfoPlan {
    pub tile: GetTilePlan,
    pub pixel_x: u32,
    pub pixel_y: u32,
    pub info_format: String,
    pub feature_count: Option<u32>,
    pub buffer: Option<u32>,
}

/// Plans the bounded GeoServer/GWC KVP tile profile.
///
/// Accepted matrices use `EPSG:900913:<level>` (levels 0 through 30) or `EPSG:4326:<level>`
/// (levels 0 through 21), 256-pixel PNG or JPEG tiles, and the layer styles. The resulting BBOX is suitable
/// for the shared WMS 1.3 rendering pipeline.
///
/// # Errors
/// Returns a stable error for unsupported versions, duplicate/missing parameters,
/// unknown layers, formats/styles, or out-of-range matrix coordinates.
pub fn plan_get_tile(
    context: &RequestContext,
    layers: &[LayerSummary],
) -> Result<GetTilePlan, GetTileError> {
    plan_tile(context, layers, &MatrixSet::builtins(), "GetTile")
}

/// Plans a `GetTile` against the given matrix sets (built-ins plus operator-defined ones).
///
/// # Errors
/// Same as [`plan_get_tile`].
pub fn plan_get_tile_with(
    context: &RequestContext,
    layers: &[LayerSummary],
    matrix_sets: &[MatrixSet],
) -> Result<GetTilePlan, GetTileError> {
    plan_tile(context, layers, matrix_sets, "GetTile")
}

fn plan_tile(
    context: &RequestContext,
    layers: &[LayerSummary],
    matrix_sets: &[MatrixSet],
    operation: &str,
) -> Result<GetTilePlan, GetTileError> {
    const WMTS_100: Version = Version {
        major: 1,
        minor: 0,
        patch: 0,
    };
    if context.service != Service::Wmts
        || !context.operation.eq_ignore_ascii_case(operation)
        || context.version != Some(WMTS_100)
    {
        return Err(GetTileError::InvalidRequest);
    }
    let layer = one(context, "LAYER")?;
    let selected_layer = layers
        .iter()
        .find(|candidate| candidate.identifier == layer)
        .ok_or(GetTileError::LayerNotDefined)?;
    let dimensions = plan_dimensions(context, &selected_layer.dimensions)?;
    let requested_style = one(context, "STYLE")?;
    let style = if requested_style.is_empty()
        || style_matches(requested_style, &selected_layer.default_style)
    {
        selected_layer.default_style.as_str()
    } else {
        selected_layer
            .styles
            .iter()
            .find(|style| style_matches(requested_style, style))
            .map(String::as_str)
            .ok_or(GetTileError::InvalidParameter("STYLE"))?
    };
    let format = one(context, "FORMAT")?;
    let format = if format.eq_ignore_ascii_case("image/png") {
        "image/png"
    } else if format.eq_ignore_ascii_case("image/jpeg") {
        "image/jpeg"
    } else if selected_layer.vector && format.eq_ignore_ascii_case(mvt::MVT_FORMAT) {
        mvt::MVT_FORMAT
    } else {
        return Err(GetTileError::InvalidParameter("FORMAT"));
    };
    let grid = MatrixSet::find(matrix_sets, one(context, "TILEMATRIXSET")?)
        .ok_or(GetTileError::InvalidParameter("TILEMATRIXSET"))?;
    let matrix = one(context, "TILEMATRIX")?;
    let Some(level) = matrix
        .strip_prefix(grid.identifier())
        .and_then(|rest| rest.strip_prefix(':'))
    else {
        return Err(GetTileError::InvalidParameter("TILEMATRIX"));
    };
    let level = level
        .parse::<u8>()
        .ok()
        .filter(|level| *level <= grid.max_level())
        .ok_or(GetTileError::InvalidParameter("TILEMATRIX"))?;
    let row = parse_u32(one(context, "TILEROW")?, "TILEROW")?;
    let column = parse_u32(one(context, "TILECOL")?, "TILECOL")?;
    let (matrix_width, matrix_height) = grid
        .matrix_size(level)
        .ok_or(GetTileError::TileOutOfRange("TILEMATRIX"))?;
    if row >= matrix_height {
        return Err(GetTileError::TileOutOfRange("TILEROW"));
    }
    if column >= matrix_width {
        return Err(GetTileError::TileOutOfRange("TILECOL"));
    }
    if let Some(bounds) = grid.layer_bounds(selected_layer) {
        let limits =
            tile_limits(&grid, bounds, level).ok_or(GetTileError::TileOutOfRange("TILECOL"))?;
        if column < limits.min_column || column > limits.max_column {
            return Err(GetTileError::TileOutOfRange("TILECOL"));
        }
        if row < limits.min_row || row > limits.max_row {
            return Err(GetTileError::TileOutOfRange("TILEROW"));
        }
    }
    let tile = grid
        .tile_bounds(level, row, column)
        .ok_or(GetTileError::TileOutOfRange("TILEMATRIX"))?;
    Ok(GetTilePlan {
        layer: layer.to_owned(),
        style: style.to_owned(),
        matrix_set: grid.identifier().to_owned(),
        matrix: matrix.to_owned(),
        grid,
        level,
        row,
        column,
        format: format.to_owned(),
        bbox: (tile.min_x, tile.min_y, tile.max_x, tile.max_y),
        dimensions,
    })
}

fn plan_dimensions(
    context: &RequestContext,
    dimensions: &[SampleDimension],
) -> Result<std::collections::BTreeMap<String, String>, GetTileError> {
    let mut selected = std::collections::BTreeMap::new();
    for dimension in dimensions {
        let values = context.parameters.values(&dimension.identifier);
        let value = match values {
            [value] if value.eq_ignore_ascii_case("default") => dimension
                .default
                .as_deref()
                .ok_or_else(|| GetTileError::InvalidDimension(dimension.identifier.clone()))?,
            [value] if value.eq_ignore_ascii_case("current") => dimension
                .current
                .then(|| dimension.values.last())
                .flatten()
                .map(String::as_str)
                .ok_or_else(|| GetTileError::InvalidDimension(dimension.identifier.clone()))?,
            [value] => value.as_str(),
            [] => dimension
                .default
                .as_deref()
                .or_else(|| {
                    dimension
                        .current
                        .then(|| dimension.values.last())
                        .flatten()
                        .map(String::as_str)
                })
                .ok_or_else(|| GetTileError::MissingDimension(dimension.identifier.clone()))?,
            _ => return Err(GetTileError::InvalidDimension(dimension.identifier.clone())),
        };
        if !dimension.values.iter().any(|candidate| candidate == value) {
            return Err(GetTileError::InvalidDimension(dimension.identifier.clone()));
        }
        selected.insert(dimension.identifier.clone(), value.to_owned());
    }
    Ok(selected)
}

fn style_matches(requested: &str, canonical: &str) -> bool {
    requested.eq_ignore_ascii_case(canonical)
        || canonical
            .rsplit_once(':')
            .is_some_and(|(_, local)| requested.eq_ignore_ascii_case(local))
}

/// Rows and columns of one matrix level, clipped to layer bounds. Tile seeding walks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileRange {
    pub level: u8,
    pub min_row: u32,
    pub max_row: u32,
    pub min_column: u32,
    pub max_column: u32,
}

impl TileRange {
    #[must_use]
    pub fn count(&self) -> u64 {
        u64::from(self.max_row - self.min_row + 1)
            * u64::from(self.max_column - self.min_column + 1)
    }
}

/// The tiles of `level` of `grid` inside `bounds` (in the grid CRS: web mercator metres or
/// degrees); the whole matrix when `bounds` is `None`. `None` when the level is above the
/// deepest level of the grid or the bounds miss the matrix.
#[must_use]
pub fn tile_range(grid: &MatrixSet, bounds: Option<TileBounds>, level: u8) -> Option<TileRange> {
    let (width, height) = grid.matrix_size(level)?;
    let limits = if let Some(bounds) = bounds {
        tile_limits(grid, bounds, level)?
    } else {
        TileLimits {
            min_row: 0,
            max_row: height - 1,
            min_column: 0,
            max_column: width - 1,
        }
    };
    Some(TileRange {
        level,
        min_row: limits.min_row,
        max_row: limits.max_row,
        min_column: limits.min_column,
        max_column: limits.max_column,
    })
}

/// The tiles of every level of `grid` that show `geographic` bounds, and the tiles next to them,
/// which symbols and labels may reach. `None` when the bounds have no place in the grid's CRS.
#[must_use]
pub fn tiles_showing(grid: &MatrixSet, geographic: TileBounds) -> Option<Vec<TileRange>> {
    // A point has no extent of its own.
    const PAD_DEGREES: f64 = 1e-7;
    let padded = TileBounds {
        min_x: geographic.min_x - PAD_DEGREES,
        min_y: geographic.min_y - PAD_DEGREES,
        max_x: geographic.max_x + PAD_DEGREES,
        max_y: geographic.max_y + PAD_DEGREES,
    };
    let bounds = if grid.epsg() == 4326 {
        padded
    } else {
        project_bounds(padded, tastegeo_crs::CrsId::Epsg(grid.epsg()))?
    };
    Some(
        (0..=grid.max_level())
            .filter_map(|level| {
                let (width, height) = grid.matrix_size(level)?;
                let tiles = tile_range(grid, Some(bounds), level)?;
                Some(TileRange {
                    level,
                    min_row: tiles.min_row.saturating_sub(1),
                    max_row: (tiles.max_row + 1).min(height - 1),
                    min_column: tiles.min_column.saturating_sub(1),
                    max_column: (tiles.max_column + 1).min(width - 1),
                })
            })
            .collect(),
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TileLimits {
    min_row: u32,
    max_row: u32,
    min_column: u32,
    max_column: u32,
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "values are finite integer-valued coordinates clamped to 0..=2^31-1 before conversion"
)]
fn tile_limits(grid: &MatrixSet, bounds: TileBounds, level: u8) -> Option<TileLimits> {
    let extent = grid.extent();
    let (width, height) = grid.matrix_size(level)?;
    let span = grid.span(level)?;
    if ![bounds.min_x, bounds.min_y, bounds.max_x, bounds.max_y]
        .into_iter()
        .all(f64::is_finite)
        || bounds.min_x >= bounds.max_x
        || bounds.min_y >= bounds.max_y
        || bounds.max_x < extent.min_x
        || bounds.min_x > extent.max_x
        || bounds.max_y < extent.min_y
        || bounds.min_y > extent.max_y
    {
        return None;
    }
    let last_column = f64::from(width - 1);
    let last_row = f64::from(height - 1);
    let min_column = ((bounds.min_x.max(extent.min_x) - extent.min_x) / span)
        .floor()
        .clamp(0.0, last_column) as u32;
    let max_column = (((bounds.max_x.min(extent.max_x) - extent.min_x) / span).ceil() - 1.0)
        .clamp(0.0, last_column) as u32;
    let min_row = ((extent.max_y - bounds.max_y.min(extent.max_y)) / span)
        .floor()
        .clamp(0.0, last_row) as u32;
    let max_row = (((extent.max_y - bounds.min_y.max(extent.min_y)) / span).ceil() - 1.0)
        .clamp(0.0, last_row) as u32;
    Some(TileLimits {
        min_row,
        max_row,
        min_column,
        max_column,
    })
}

/// Plans a WMTS feature-info request over the bounded Web Mercator tile profile.
///
/// # Errors
/// Returns a stable error for non-queryable layers, invalid pixels/formats/counts, or tile errors.
pub fn plan_get_feature_info(
    context: &RequestContext,
    layers: &[LayerSummary],
) -> Result<GetFeatureInfoPlan, GetTileError> {
    plan_get_feature_info_with(context, layers, &MatrixSet::builtins())
}

/// Plans a `GetFeatureInfo` against the given matrix sets.
///
/// # Errors
/// Same as [`plan_get_feature_info`].
pub fn plan_get_feature_info_with(
    context: &RequestContext,
    layers: &[LayerSummary],
    matrix_sets: &[MatrixSet],
) -> Result<GetFeatureInfoPlan, GetTileError> {
    let tile = plan_tile(context, layers, matrix_sets, "GetFeatureInfo")?;
    if tile.format == mvt::MVT_FORMAT {
        return Err(GetTileError::InvalidParameter("FORMAT"));
    }
    if !layers
        .iter()
        .any(|layer| layer.identifier == tile.layer && layer.queryable)
    {
        return Err(GetTileError::LayerNotDefined);
    }
    let pixel_x = parse_u32(one(context, "I")?, "I")?;
    let pixel_y = parse_u32(one(context, "J")?, "J")?;
    if pixel_x >= 256 || pixel_y >= 256 {
        return Err(GetTileError::InvalidParameter("I/J"));
    }
    let info_format = one(context, "INFOFORMAT")?.to_ascii_lowercase();
    if !matches!(
        info_format.as_str(),
        "text/plain"
            | "text/html"
            | "application/json"
            | "application/geo+json"
            | "application/vnd.ogc.gml"
            | "application/gml+xml"
            | "application/vnd.ogc.gml/3.1.1"
            | "text/xml"
    ) {
        return Err(GetTileError::InvalidParameter("INFOFORMAT"));
    }
    let feature_count = match context.parameters.values("FEATURE_COUNT") {
        [] => None,
        [value] => {
            let count = parse_u32(value, "FEATURE_COUNT")?;
            if count == 0 {
                return Err(GetTileError::InvalidParameter("FEATURE_COUNT"));
            }
            Some(count)
        }
        _ => return Err(GetTileError::InvalidParameter("FEATURE_COUNT")),
    };
    let buffer = match context.parameters.values("BUFFER") {
        [] => None,
        [value] => {
            let buffer = parse_u32(value, "BUFFER")?;
            if buffer > 16 {
                return Err(GetTileError::InvalidParameter("BUFFER"));
            }
            Some(buffer)
        }
        _ => return Err(GetTileError::InvalidParameter("BUFFER")),
    };
    Ok(GetFeatureInfoPlan {
        tile,
        pixel_x,
        pixel_y,
        info_format,
        feature_count,
        buffer,
    })
}

/// A block of up to `factor` × `factor` neighbouring tiles rendered as one image and cut into
/// tiles, like `GeoWebCache` metatiles. Rendering a block at once is faster than tile by tile and
/// keeps labels and symbols whole across the inner tile edges.
#[derive(Debug, Clone, PartialEq)]
pub struct MetaTilePlan {
    pub min_row: u32,
    pub min_column: u32,
    pub rows: u32,
    pub columns: u32,
    /// Bounds of the whole block in the matrix set CRS (`min_x`, `min_y`, `max_x`, `max_y`).
    pub bbox: (f64, f64, f64, f64),
}

impl MetaTilePlan {
    /// Number of tiles in the block.
    #[must_use]
    pub fn count(&self) -> u32 {
        self.rows * self.columns
    }
}

impl GetTilePlan {
    /// The WMS 1.3 `BBOX` value of the tile in the EPSG axis order of the matrix set CRS.
    fn wms_bbox(&self) -> String {
        bbox_text(&self.grid, self.bbox)
    }

    /// Builds the internal WMS `GetMap` query without concatenating untrusted values.
    #[must_use]
    pub fn wms_query(&self) -> String {
        self.map_query(&self.wms_bbox(), 256, 256, &self.format)
    }

    /// The metatile around this tile: the `factor`-aligned block of the matrix, clipped to the
    /// matrix and to the layer limits (so no tile outside the layer is rendered).
    #[must_use]
    pub fn metatile(&self, layers: &[LayerSummary], factor: u32) -> MetaTilePlan {
        let factor = factor.max(1);
        let (width, height) = self.grid.matrix_size(self.level).unwrap_or((1, 1));
        let limits = layers
            .iter()
            .find(|layer| layer.identifier == self.layer)
            .and_then(|layer| self.grid.layer_bounds(layer))
            .and_then(|bounds| tile_range(&self.grid, Some(bounds), self.level));
        let (low_row, high_row, low_column, high_column) =
            limits.map_or((0, height - 1, 0, width - 1), |range| {
                (
                    range.min_row,
                    range.max_row,
                    range.min_column,
                    range.max_column,
                )
            });
        let block = |index: u32, low: u32, high: u32| {
            let start = index / factor * factor;
            let first = start.max(low).min(index);
            let last = start.saturating_add(factor - 1).min(high).max(index);
            (first, last)
        };
        let (min_row, max_row) = block(self.row, low_row, high_row);
        let (min_column, max_column) = block(self.column, low_column, high_column);
        let corner = |row, column| {
            self.grid
                .tile_bounds(self.level, row, column)
                .unwrap_or(TileBounds {
                    min_x: self.bbox.0,
                    min_y: self.bbox.1,
                    max_x: self.bbox.2,
                    max_y: self.bbox.3,
                })
        };
        let top_left = corner(min_row, min_column);
        let bottom_right = corner(max_row, max_column);
        MetaTilePlan {
            min_row,
            min_column,
            rows: max_row - min_row + 1,
            columns: max_column - min_column + 1,
            bbox: (
                top_left.min_x,
                bottom_right.min_y,
                bottom_right.max_x,
                top_left.max_y,
            ),
        }
    }

    /// The internal WMS `GetMap` query of a metatile. It always asks for PNG (lossless, so the
    /// block can be cut and each tile encoded in the requested format); JPEG tiles get an opaque
    /// background.
    #[must_use]
    pub fn metatile_query(&self, meta: &MetaTilePlan) -> String {
        let mut query = self.map_query(
            &bbox_text(&self.grid, meta.bbox),
            meta.columns * 256,
            meta.rows * 256,
            "image/png",
        );
        if self.format != "image/png" {
            query = query.replace("TRANSPARENT=true", "TRANSPARENT=false");
        }
        query
    }

    fn map_query(&self, bbox: &str, width: u32, height: u32, format: &str) -> String {
        let mut serializer = form_urlencoded::Serializer::new(String::new());
        serializer
            .append_pair("SERVICE", "WMS")
            .append_pair("REQUEST", "GetMap")
            .append_pair("VERSION", "1.3.0")
            .append_pair("LAYERS", &self.layer)
            .append_pair("STYLES", wms_style_identifier(&self.style))
            .append_pair("CRS", &self.grid.render_crs())
            .append_pair("BBOX", bbox)
            .append_pair("WIDTH", &width.to_string())
            .append_pair("HEIGHT", &height.to_string())
            .append_pair("FORMAT", format)
            .append_pair(
                "TRANSPARENT",
                if self.format == "image/png" {
                    "true"
                } else {
                    "false"
                },
            );
        // The chosen TIME, ELEVATION and other dimensions draw the matching granules of the source.
        for (name, value) in &self.dimensions {
            serializer.append_pair(name, value);
        }
        serializer.finish()
    }
}

/// A WMS 1.3 `BBOX` value in the EPSG axis order of the matrix set CRS.
fn bbox_text(grid: &MatrixSet, (min_x, min_y, max_x, max_y): (f64, f64, f64, f64)) -> String {
    if grid.north_first() {
        format!("{min_y},{min_x},{max_y},{max_x}")
    } else {
        format!("{min_x},{min_y},{max_x},{max_y}")
    }
}

impl GetFeatureInfoPlan {
    /// Builds the internal WMS 1.3 `GetFeatureInfo` query using encoded parameters.
    #[must_use]
    pub fn wms_query(&self) -> String {
        let mut serializer = form_urlencoded::Serializer::new(String::new());
        serializer
            .append_pair("SERVICE", "WMS")
            .append_pair("REQUEST", "GetFeatureInfo")
            .append_pair("VERSION", "1.3.0")
            .append_pair("LAYERS", &self.tile.layer)
            .append_pair("STYLES", wms_style_identifier(&self.tile.style))
            .append_pair("QUERY_LAYERS", &self.tile.layer)
            .append_pair("CRS", &self.tile.grid.render_crs())
            .append_pair("BBOX", &self.tile.wms_bbox())
            .append_pair("WIDTH", "256")
            .append_pair("HEIGHT", "256")
            .append_pair("FORMAT", &self.tile.format)
            .append_pair("INFO_FORMAT", &self.info_format)
            .append_pair("I", &self.pixel_x.to_string())
            .append_pair("J", &self.pixel_y.to_string());
        if let Some(count) = self.feature_count {
            serializer.append_pair("FEATURE_COUNT", &count.to_string());
        }
        if let Some(buffer) = self.buffer {
            serializer.append_pair("BUFFER", &buffer.to_string());
        }
        serializer.finish()
    }
}

/// The name the WMS knows a style of a tiled layer by: none for `default`.
#[must_use]
pub fn wms_style_identifier(style: &str) -> &str {
    if style.eq_ignore_ascii_case("default") {
        ""
    } else {
        style
    }
}

fn one<'a>(context: &'a RequestContext, name: &'static str) -> Result<&'a str, GetTileError> {
    match context.parameters.values(name) {
        [value] => Ok(value),
        [] => Err(GetTileError::MissingParameter(name)),
        _ => Err(GetTileError::InvalidParameter(name)),
    }
}

fn parse_u32(value: &str, locator: &'static str) -> Result<u32, GetTileError> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(GetTileError::InvalidParameter(locator));
    }
    value
        .parse()
        .map_err(|_| GetTileError::InvalidParameter(locator))
}

impl Capabilities {
    #[must_use]
    pub fn empty_xml(update_sequence: u64) -> String {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Capabilities xmlns=\"http://www.opengis.net/wmts/1.0\" xmlns:ows=\"http://www.opengis.net/ows/1.1\" version=\"1.0.0\" updateSequence=\"{update_sequence}\"/>"
        )
    }

    /// Serializes the implemented WMTS 1.0 capabilities profile.
    ///
    /// # Errors
    /// Returns an error for empty, oversized, duplicate, or XML-invalid catalog text.
    pub fn to_xml(&self) -> Result<String, CapabilitiesError> {
        self.to_xml_with_sections(0, None)
    }

    /// Serializes a current WMTS capabilities document with optional top-level sections.
    ///
    /// # Errors
    /// Returns an error when catalog content is invalid or a requested section cannot be
    /// constructed from the validated document.
    pub fn to_xml_with_sections(
        &self,
        update_sequence: u64,
        sections: Option<&BTreeSet<CapabilitiesSection>>,
    ) -> Result<String, CapabilitiesError> {
        validate_capabilities(self)?;
        let endpoint = xml(&kvp_endpoint(&self.service.online_resource));
        let rest_endpoint = rest_endpoint(&self.service.online_resource);
        let legend_endpoint = wms_endpoint(&self.service.online_resource);
        let mut output = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Capabilities xmlns=\"http://www.opengis.net/wmts/1.0\" xmlns:ows=\"http://www.opengis.net/ows/1.1\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xmlns:gml=\"http://www.opengis.net/gml\" xsi:schemaLocation=\"http://www.opengis.net/wmts/1.0 http://schemas.opengis.net/wmts/1.0/wmtsGetCapabilities_response.xsd\" version=\"1.0.0\" updateSequence=\"{update_sequence}\"><ows:ServiceIdentification><ows:Title>{}</ows:Title><ows:Abstract>{}</ows:Abstract><ows:ServiceType>OGC WMTS</ows:ServiceType><ows:ServiceTypeVersion>1.0.0</ows:ServiceTypeVersion><ows:Fees>NONE</ows:Fees><ows:AccessConstraints>NONE</ows:AccessConstraints></ows:ServiceIdentification><ows:OperationsMetadata><ows:Operation name=\"GetCapabilities\"><ows:DCP><ows:HTTP><ows:Get xlink:href=\"{endpoint}\"><ows:Constraint name=\"GetEncoding\"><ows:AllowedValues><ows:Value>KVP</ows:Value></ows:AllowedValues></ows:Constraint></ows:Get></ows:HTTP></ows:DCP><ows:Parameter name=\"AcceptVersions\"><ows:AllowedValues><ows:Value>1.0.0</ows:Value></ows:AllowedValues></ows:Parameter><ows:Parameter name=\"AcceptFormats\"><ows:AllowedValues><ows:Value>application/xml</ows:Value><ows:Value>text/xml</ows:Value></ows:AllowedValues></ows:Parameter><ows:Parameter name=\"Sections\"><ows:AllowedValues><ows:Value>ServiceIdentification</ows:Value><ows:Value>ServiceProvider</ows:Value><ows:Value>OperationsMetadata</ows:Value><ows:Value>Contents</ows:Value><ows:Value>Themes</ows:Value><ows:Value>All</ows:Value></ows:AllowedValues></ows:Parameter></ows:Operation></ows:OperationsMetadata><Contents>",
            xml(&self.service.title),
            xml(&self.service.abstract_text),
        );
        write_service_provider(&mut output, self.service.provider.as_ref(), &endpoint);
        write_service_keywords(&mut output, &self.service.keywords)?;
        if self.get_tile {
            let operation = format!(
                "<ows:Operation name=\"GetTile\"><ows:DCP><ows:HTTP><ows:Get xlink:href=\"{endpoint}\"><ows:Constraint name=\"GetEncoding\"><ows:AllowedValues><ows:Value>KVP</ows:Value></ows:AllowedValues></ows:Constraint></ows:Get></ows:HTTP></ows:DCP></ows:Operation>"
            );
            output = output.replacen(
                "</ows:OperationsMetadata>",
                &format!("{operation}</ows:OperationsMetadata>"),
                1,
            );
        }
        if self.get_feature_info {
            let operation = format!(
                "<ows:Operation name=\"GetFeatureInfo\"><ows:DCP><ows:HTTP><ows:Get xlink:href=\"{endpoint}\"><ows:Constraint name=\"GetEncoding\"><ows:AllowedValues><ows:Value>KVP</ows:Value></ows:AllowedValues></ows:Constraint></ows:Get></ows:HTTP></ows:DCP></ows:Operation>"
            );
            output = output.replacen(
                "</ows:OperationsMetadata>",
                &format!("{operation}</ows:OperationsMetadata>"),
                1,
            );
        }
        let tile_profile = self.get_tile || self.get_feature_info;
        write_layers(
            &mut output,
            &self.layers,
            &self.matrix_sets,
            tile_profile,
            self.get_feature_info,
            &rest_endpoint,
            &legend_endpoint,
        )?;
        if tile_profile {
            for grid in &self.matrix_sets {
                write_matrix_set(&mut output, grid);
            }
        }
        output.push_str("</Contents>");
        if !self.layers.is_empty() {
            output.push_str("<Themes><Theme><ows:Title>TasteGeo layers</ows:Title><ows:Identifier>tastegeo</ows:Identifier>");
            for layer in &self.layers {
                write!(output, "<LayerRef>{}</LayerRef>", xml(&layer.identifier))
                    .expect("writing to a String cannot fail");
            }
            output.push_str("</Theme></Themes>");
        }
        output.push_str("</Capabilities>");
        select_capabilities_sections(output, sections)
    }
}

fn select_capabilities_sections(
    document: String,
    sections: Option<&BTreeSet<CapabilitiesSection>>,
) -> Result<String, CapabilitiesError> {
    let Some(sections) = sections else {
        return Ok(document);
    };
    let root_start = document.find("<Capabilities ").ok_or(CapabilitiesError)?;
    let root_open_end = document[root_start..]
        .find('>')
        .map(|offset| root_start + offset + 1)
        .ok_or(CapabilitiesError)?;
    let mut selected = document[..root_open_end].to_owned();
    for (section, tag) in [
        (
            CapabilitiesSection::ServiceIdentification,
            "ows:ServiceIdentification",
        ),
        (CapabilitiesSection::ServiceProvider, "ows:ServiceProvider"),
        (
            CapabilitiesSection::OperationsMetadata,
            "ows:OperationsMetadata",
        ),
        (CapabilitiesSection::Contents, "Contents"),
        (CapabilitiesSection::Themes, "Themes"),
    ] {
        if sections.contains(&section)
            && let Some(fragment) = top_level_element(&document, tag)
        {
            selected.push_str(fragment);
        }
    }
    selected.push_str("</Capabilities>");
    Ok(selected)
}

fn top_level_element<'a>(document: &'a str, tag: &str) -> Option<&'a str> {
    let opening = format!("<{tag}");
    let closing = format!("</{tag}>");
    let start = document.find(&opening)?;
    let end = document[start..].find(&closing)? + start + closing.len();
    Some(&document[start..end])
}

fn validate_capabilities(capabilities: &Capabilities) -> Result<(), CapabilitiesError> {
    validate_text(&capabilities.service.title)?;
    validate_text(&capabilities.service.abstract_text)?;
    if capabilities.service.keywords.len() > 64 {
        return Err(CapabilitiesError);
    }
    for keyword in &capabilities.service.keywords {
        validate_text(keyword)?;
    }
    validate_text(&capabilities.service.online_resource)?;
    if let Some(provider) = &capabilities.service.provider {
        validate_provider(provider)?;
    }
    if capabilities.layers.len() > MAX_LAYERS {
        return Err(CapabilitiesError);
    }
    let mut identifiers = std::collections::BTreeSet::new();
    for layer in &capabilities.layers {
        validate_text(&layer.identifier)?;
        validate_text(&layer.title)?;
        validate_text(&layer.default_style)?;
        if layer.styles.is_empty() || layer.styles.len() > 64 {
            return Err(CapabilitiesError);
        }
        let mut style_identifiers = std::collections::BTreeSet::new();
        for style in &layer.styles {
            validate_text(style)?;
            if !style_identifiers.insert(style.as_str()) {
                return Err(CapabilitiesError);
            }
        }
        if !style_identifiers.contains(layer.default_style.as_str()) {
            return Err(CapabilitiesError);
        }
        if let Some(abstract_text) = &layer.abstract_text {
            validate_text(abstract_text)?;
        }
        if !identifiers.insert(layer.identifier.as_str())
            || layer
                .web_mercator_bounds
                .is_some_and(|bounds| tile_limits(&MatrixSet::web_mercator(), bounds, 0).is_none())
            || layer
                .geographic_bounds
                .is_some_and(|bounds| !valid_bounds(bounds))
        {
            return Err(CapabilitiesError);
        }
        validate_dimensions(&layer.dimensions)?;
    }
    Ok(())
}

fn validate_dimensions(dimensions: &[SampleDimension]) -> Result<(), CapabilitiesError> {
    let mut identifiers = BTreeSet::new();
    for dimension in dimensions {
        validate_text(&dimension.identifier)?;
        if !identifiers.insert(dimension.identifier.as_str())
            || dimension.values.is_empty()
            || dimension.values.len() > 10_000
        {
            return Err(CapabilitiesError);
        }
        for value in &dimension.values {
            validate_text(value)?;
        }
        if dimension
            .default
            .as_ref()
            .is_some_and(|default| !dimension.values.iter().any(|value| value == default))
        {
            return Err(CapabilitiesError);
        }
    }
    Ok(())
}

fn write_service_keywords(
    output: &mut String,
    keywords: &[String],
) -> Result<(), CapabilitiesError> {
    if keywords.is_empty() {
        return Ok(());
    }
    let mut fragment = String::from("<ows:Keywords>");
    for keyword in keywords {
        write!(fragment, "<ows:Keyword>{}</ows:Keyword>", xml(keyword))
            .expect("writing to a String cannot fail");
    }
    fragment.push_str("</ows:Keywords>");
    let service_type = output.find("<ows:ServiceType>").ok_or(CapabilitiesError)?;
    output.insert_str(service_type, &fragment);
    Ok(())
}

fn write_layers(
    output: &mut String,
    layers: &[LayerSummary],
    matrix_sets: &[MatrixSet],
    tile_profile: bool,
    get_feature_info: bool,
    rest_endpoint: &str,
    legend_endpoint: &str,
) -> Result<(), CapabilitiesError> {
    for layer in layers {
        let matrix_link = matrix_set_links(layer, matrix_sets, tile_profile)?;
        write!(
            output,
            "<Layer><ows:Title>{}</ows:Title>",
            xml(&layer.title)
        )
        .expect("writing to a String cannot fail");
        if let Some(abstract_text) = &layer.abstract_text {
            write!(
                output,
                "<ows:Abstract>{}</ows:Abstract>",
                xml(abstract_text)
            )
            .expect("writing to a String cannot fail");
        }
        if let Some(bounds) = layer.geographic_bounds {
            write!(output, "<ows:WGS84BoundingBox><ows:LowerCorner>{} {}</ows:LowerCorner><ows:UpperCorner>{} {}</ows:UpperCorner></ows:WGS84BoundingBox>", bounds.min_x, bounds.min_y, bounds.max_x, bounds.max_y)
                .expect("writing to a String cannot fail");
        }
        let info_formats = if layer.queryable && get_feature_info {
            "<InfoFormat>application/json</InfoFormat><InfoFormat>application/vnd.ogc.gml</InfoFormat><InfoFormat>application/vnd.ogc.gml/3.1.1</InfoFormat><InfoFormat>text/html</InfoFormat><InfoFormat>text/plain</InfoFormat><InfoFormat>text/xml</InfoFormat>"
        } else {
            ""
        };
        let mut dimensions = String::new();
        for dimension in &layer.dimensions {
            dimensions.push_str("<Dimension><ows:Identifier>");
            dimensions.push_str(&xml(&dimension.identifier));
            dimensions.push_str("</ows:Identifier>");
            if let Some(default) = &dimension.default {
                write!(dimensions, "<Default>{}</Default>", xml(default))
                    .expect("writing to a String cannot fail");
            }
            if dimension.current {
                dimensions.push_str("<Current>true</Current>");
            }
            for value in &dimension.values {
                write!(dimensions, "<Value>{}</Value>", xml(value))
                    .expect("writing to a String cannot fail");
            }
            dimensions.push_str("</Dimension>");
        }
        write!(
            output,
            "<ows:Identifier>{}</ows:Identifier>",
            xml(&layer.identifier)
        )
        .expect("writing to a String cannot fail");
        for style in geoserver_style_order(layer) {
            write_style(
                output,
                &layer.identifier,
                style,
                style == layer.default_style.as_str(),
                legend_endpoint,
                layer
                    .styles
                    .iter()
                    .position(|known| known == style)
                    .and_then(|index| layer.legend_sizes.get(index).copied())
                    .unwrap_or((20, 20)),
            );
        }
        let resource_urls = resource_urls(layer, tile_profile, get_feature_info, rest_endpoint);
        let vector_format = if layer.vector {
            "<Format>application/vnd.mapbox-vector-tile</Format>"
        } else {
            ""
        };
        write!(output, "<Format>image/png</Format><Format>image/jpeg</Format>{vector_format}{info_formats}{dimensions}{matrix_link}{resource_urls}</Layer>")
            .expect("writing to a String cannot fail");
    }
    Ok(())
}

fn resource_urls(
    layer: &LayerSummary,
    tile_profile: bool,
    get_feature_info: bool,
    rest_endpoint: &str,
) -> String {
    if !tile_profile {
        return String::new();
    }
    let layer_segment =
        form_urlencoded::byte_serialize(layer.identifier.as_bytes()).collect::<String>();
    let tile_template = format!(
        "{}/{layer_segment}/{{style}}/{{TileMatrixSet}}/{{TileMatrix}}/{{TileRow}}/{{TileCol}}",
        rest_endpoint.trim_end_matches('/')
    );
    let mut output = String::new();
    let formats: &[&str] = if layer.vector {
        &["image/png", "image/jpeg", mvt::MVT_FORMAT]
    } else {
        &["image/png", "image/jpeg"]
    };
    for format in formats {
        write!(
            output,
            "<ResourceURL format=\"{format}\" resourceType=\"tile\" template=\"{}?format={format}\"/>",
            xml(&tile_template)
        )
        .expect("writing to a String cannot fail");
    }
    if layer.queryable && get_feature_info {
        let feature_template = format!("{tile_template}/{{J}}/{{I}}");
        for format in [
            "text/plain",
            "text/html",
            "application/json",
            "application/vnd.ogc.gml",
            "text/xml",
            "application/vnd.ogc.gml/3.1.1",
        ] {
            write!(output, "<ResourceURL format=\"{format}\" resourceType=\"FeatureInfo\" template=\"{}?format={format}\"/>", xml(&feature_template))
                .expect("writing to a String cannot fail");
        }
    }
    output
}

fn geoserver_style_order(layer: &LayerSummary) -> Vec<&str> {
    let mut styles = layer
        .styles
        .iter()
        .filter(|style| *style != &layer.default_style)
        .map(String::as_str)
        .collect::<Vec<_>>();
    // GeoWebCache's automatic STYLES filter stores the layer's alternate styles in a
    // Java TreeSet<String>, whose ordering is lexicographic over UTF-16 code units.
    styles.sort_by(|left, right| left.encode_utf16().cmp(right.encode_utf16()));
    styles.push(&layer.default_style);
    styles
}

fn write_style(
    output: &mut String,
    layer: &str,
    style: &str,
    is_default: bool,
    legend_endpoint: &str,
    (width, height): (u32, u32),
) {
    let mut query = form_urlencoded::Serializer::new(String::new());
    query
        .append_pair("service", "WMS")
        .append_pair("request", "GetLegendGraphic")
        .append_pair("version", "1.1.1")
        .append_pair("format", "image/png")
        .append_pair("width", "20")
        .append_pair("height", "20")
        .append_pair("layer", layer);
    query.append_pair("style", wms_style_identifier(style));
    let href = format!(
        "{}?{}",
        legend_endpoint.trim_end_matches('?'),
        query.finish()
    );
    if is_default {
        output.push_str("<Style isDefault=\"true\">");
    } else {
        output.push_str("<Style>");
    }
    write!(output, "<ows:Identifier>{}</ows:Identifier><LegendURL format=\"image/png\" xlink:href=\"{}\" width=\"{width}\" height=\"{height}\"/></Style>", xml(style), xml(&href))
        .expect("writing to a String cannot fail");
}

fn write_matrix_set(output: &mut String, grid: &MatrixSet) {
    let id = grid.identifier();
    let crs = if grid.is_web_mercator() {
        "urn:ogc:def:crs:EPSG:6.18:3:3857".to_owned()
    } else {
        format!("urn:ogc:def:crs:EPSG::{}", grid.epsg())
    };
    let extent = grid.extent();
    // The corner follows the axis order of the CRS URN (latitude or northing first where EPSG says so).
    let top_left = if grid.north_first() {
        format!("{} {}", extent.max_y, extent.min_x)
    } else {
        format!("{} {}", extent.min_x, extent.max_y)
    };
    write!(output, "<TileMatrixSet><ows:Identifier>{id}</ows:Identifier><ows:SupportedCRS>{crs}</ows:SupportedCRS>")
        .expect("writing to a String cannot fail");
    let well_known = grid.well_known();
    if !well_known.is_empty() {
        write!(
            output,
            "<WellKnownScaleSet>{well_known}</WellKnownScaleSet>"
        )
        .expect("writing to a String cannot fail");
    }
    for level in 0..=grid.max_level() {
        let (Some((width, height)), Some(scale)) =
            (grid.matrix_size(level), grid.scale_denominator(level))
        else {
            continue;
        };
        write!(output, "<TileMatrix><ows:Identifier>{id}:{level}</ows:Identifier><ScaleDenominator>{scale}</ScaleDenominator><TopLeftCorner>{top_left}</TopLeftCorner><TileWidth>256</TileWidth><TileHeight>256</TileHeight><MatrixWidth>{width}</MatrixWidth><MatrixHeight>{height}</MatrixHeight></TileMatrix>").expect("writing to a String cannot fail");
    }
    output.push_str("</TileMatrixSet>");
}

fn matrix_set_links(
    layer: &LayerSummary,
    matrix_sets: &[MatrixSet],
    tile_profile: bool,
) -> Result<String, CapabilitiesError> {
    if !tile_profile {
        return Ok(String::new());
    }
    let mut links = String::new();
    for grid in matrix_sets {
        let id = grid.identifier();
        // Geographic bounds outside the world extent only drop the limits; web mercator ones are validated.
        let bounds = grid
            .layer_bounds(layer)
            .filter(|bounds| grid.is_web_mercator() || tile_limits(grid, *bounds, 0).is_some());
        let Some(bounds) = bounds else {
            write!(
                links,
                "<TileMatrixSetLink><TileMatrixSet>{id}</TileMatrixSet></TileMatrixSetLink>"
            )
            .expect("writing to a String cannot fail");
            continue;
        };
        let mut limits_xml = String::new();
        for level in 0..=grid.max_level() {
            let limits = tile_limits(grid, bounds, level).ok_or(CapabilitiesError)?;
            write!(limits_xml, "<TileMatrixLimits><TileMatrix>{id}:{level}</TileMatrix><MinTileRow>{}</MinTileRow><MaxTileRow>{}</MaxTileRow><MinTileCol>{}</MinTileCol><MaxTileCol>{}</MaxTileCol></TileMatrixLimits>", limits.min_row, limits.max_row, limits.min_column, limits.max_column)
                .expect("writing to a String cannot fail");
        }
        write!(links, "<TileMatrixSetLink><TileMatrixSet>{id}</TileMatrixSet><TileMatrixSetLimits>{limits_xml}</TileMatrixSetLimits></TileMatrixSetLink>")
            .expect("writing to a String cannot fail");
    }
    Ok(links)
}

fn valid_bounds(bounds: TileBounds) -> bool {
    bounds.min_x.is_finite()
        && bounds.min_y.is_finite()
        && bounds.max_x.is_finite()
        && bounds.max_y.is_finite()
        && bounds.min_x <= bounds.max_x
        && bounds.min_y <= bounds.max_y
}

fn validate_provider(provider: &ServiceProvider) -> Result<(), CapabilitiesError> {
    for value in [
        &provider.name,
        &provider.individual_name,
        &provider.position_name,
        &provider.city,
        &provider.country,
        &provider.email,
    ] {
        validate_text(value)?;
    }
    Ok(())
}

fn write_service_provider(output: &mut String, provider: Option<&ServiceProvider>, endpoint: &str) {
    let provider_xml = if let Some(provider) = provider {
        format!(
            "<ows:ServiceProvider><ows:ProviderName>{}</ows:ProviderName><ows:ProviderSite xlink:href=\"{}\"/><ows:ServiceContact><ows:IndividualName>{}</ows:IndividualName><ows:PositionName>{}</ows:PositionName><ows:ContactInfo><ows:Address><ows:City>{}</ows:City><ows:Country>{}</ows:Country><ows:ElectronicMailAddress>{}</ows:ElectronicMailAddress></ows:Address></ows:ContactInfo></ows:ServiceContact></ows:ServiceProvider>",
            xml(&provider.name),
            endpoint,
            xml(&provider.individual_name),
            xml(&provider.position_name),
            xml(&provider.city),
            xml(&provider.country),
            xml(&provider.email),
        )
    } else {
        "<ows:ServiceProvider><ows:ProviderName>TasteGeo</ows:ProviderName><ows:ServiceContact/></ows:ServiceProvider>".to_owned()
    };
    output.insert_str(
        output
            .find("<ows:OperationsMetadata>")
            .expect("capabilities template contains operations metadata"),
        &provider_xml,
    );
}

fn kvp_endpoint(base: &str) -> String {
    if base.contains('?') {
        if base.ends_with(['?', '&']) {
            base.to_owned()
        } else {
            format!("{base}&")
        }
    } else {
        format!("{base}?")
    }
}

fn rest_endpoint(base: &str) -> String {
    let base = base.split_once('?').map_or(base, |(path, _)| path);
    if let Some(root) = base.strip_suffix("/ows") {
        return format!("{root}/gwc/service/wmts/rest");
    }
    if let Some(root) = base.strip_suffix("/gwc/service/wmts") {
        return format!("{root}/gwc/service/wmts/rest");
    }
    format!("{}/rest", base.trim_end_matches('/'))
}

fn wms_endpoint(base: &str) -> String {
    let base = base.split_once('?').map_or(base, |(path, _)| path);
    if let Some(root) = base.strip_suffix("/ows") {
        return format!("{root}/wms");
    }
    if let Some(root) = base.strip_suffix("/gwc/service/wmts") {
        return format!("{root}/wms");
    }
    format!("{}/wms", base.trim_end_matches('/'))
}

fn validate_text(value: &str) -> Result<(), CapabilitiesError> {
    if value.is_empty()
        || value.len() > MAX_TEXT_BYTES
        || value
            .chars()
            .any(|character| character < '\u{20}' && !matches!(character, '\t' | '\n' | '\r'))
    {
        Err(CapabilitiesError)
    } else {
        Ok(())
    }
}

fn xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tile_context(query: &str) -> RequestContext {
        RequestContext::from_query_with_service_hint(
            "tile-1".to_owned(),
            query.as_bytes(),
            Some(Service::Wmts),
        )
        .unwrap()
    }

    #[test]
    fn capabilities_request_negotiates_sections_formats_and_update_sequence() {
        let context = tile_context(
            "SERVICE=WMTS&REQUEST=GetCapabilities&ACCEPTVERSIONS=9.9.9,1.0.0&ACCEPTFORMATS=application/xml&SECTIONS=ServiceIdentification,Contents&UPDATESEQUENCE=6",
        );
        let plan = plan_get_capabilities(&context, 7).unwrap();
        assert_eq!(plan.response_format, "application/xml");
        assert_eq!(plan.update_sequence, UpdateSequenceDisposition::Full);
        assert_eq!(
            plan.sections,
            Some(BTreeSet::from([
                CapabilitiesSection::ServiceIdentification,
                CapabilitiesSection::Contents,
            ]))
        );

        let current =
            tile_context("SERVICE=WMTS&REQUEST=GetCapabilities&VERSION=1.0.0&UPDATESEQUENCE=7");
        assert_eq!(
            plan_get_capabilities(&current, 7).unwrap().update_sequence,
            UpdateSequenceDisposition::Current
        );
        let newer =
            tile_context("SERVICE=WMTS&REQUEST=GetCapabilities&VERSION=1.0.0&UPDATESEQUENCE=8");
        assert_eq!(
            plan_get_capabilities(&newer, 7),
            Err(GetCapabilitiesError::InvalidUpdateSequence)
        );
        let opaque_older =
            tile_context("SERVICE=WMTS&REQUEST=GetCapabilities&VERSION=1.0.0&UPDATESEQUENCE=%2F");
        assert_eq!(
            plan_get_capabilities(&opaque_older, 7)
                .unwrap()
                .update_sequence,
            UpdateSequenceDisposition::Full
        );
        let zero =
            tile_context("SERVICE=WMTS&REQUEST=GetCapabilities&VERSION=1.0.0&UPDATESEQUENCE=0");
        assert_eq!(
            plan_get_capabilities(&zero, 1).unwrap().update_sequence,
            UpdateSequenceDisposition::Full
        );
    }

    #[test]
    fn capabilities_request_rejects_unknown_versions_formats_and_sections() {
        for (query, expected) in [
            (
                "SERVICE=WMTS&REQUEST=GetCapabilities&ACCEPTVERSIONS=9.9.9",
                GetCapabilitiesError::VersionNegotiationFailed,
            ),
            (
                "SERVICE=WMTS&REQUEST=GetCapabilities&ACCEPTFORMATS=image/png",
                GetCapabilitiesError::InvalidParameter("ACCEPTFORMATS"),
            ),
            (
                "SERVICE=WMTS&REQUEST=GetCapabilities&SECTIONS=Unknown",
                GetCapabilitiesError::InvalidParameter("SECTIONS"),
            ),
            (
                "SERVICE=WMTS&REQUEST=GetCapabilities&SECTIONS=All,Contents",
                GetCapabilitiesError::InvalidParameter("SECTIONS"),
            ),
            (
                "SERVICE=WMTS&REQUEST=GetCapabilities&SECTIONS=",
                GetCapabilitiesError::MissingParameter("SECTIONS"),
            ),
        ] {
            assert_eq!(
                plan_get_capabilities(&tile_context(query), 0),
                Err(expected)
            );
        }
    }

    #[test]
    fn capabilities_sections_preserve_schema_order_and_advertise_optional_contracts() {
        let capabilities = Capabilities {
            service: ServiceMetadata {
                title: "Tiles".to_owned(),
                abstract_text: "WMTS".to_owned(),
                keywords: Vec::new(),
                online_resource: "https://example.invalid/wmts".to_owned(),
                provider: None,
            },
            layers: vec![layer()],
            get_tile: true,
            get_feature_info: false,
            matrix_sets: MatrixSet::builtins(),
        };
        let sections = BTreeSet::from([
            CapabilitiesSection::ServiceIdentification,
            CapabilitiesSection::Contents,
            CapabilitiesSection::Themes,
        ]);
        let document = capabilities
            .to_xml_with_sections(42, Some(&sections))
            .unwrap();
        assert!(document.contains("updateSequence=\"42\""));
        assert!(document.contains("<ows:ServiceIdentification>"));
        assert!(!document.contains("<ows:ServiceProvider>"));
        assert!(!document.contains("<ows:OperationsMetadata>"));
        assert!(document.contains("<Contents>"));
        assert!(document.contains("<Themes>"));
        assert!(document.contains("<LayerRef>demo:roads</LayerRef>"));
        assert!(document.contains("GoogleMapsCompatible"));
        let matrix_set = document.split_once("<TileMatrixSet>").unwrap().1;
        assert!(
            matrix_set.find("<WellKnownScaleSet>").unwrap()
                < matrix_set.find("<TileMatrix>").unwrap()
        );
        assert!(document.contains("urn:ogc:def:crs:EPSG:6.18:3:3857"));

        let complete = capabilities.to_xml().unwrap();
        assert!(complete.contains("name=\"AcceptVersions\""));
        assert!(complete.contains("name=\"AcceptFormats\""));
        assert!(complete.contains("name=\"Sections\""));
        assert!(Capabilities::empty_xml(42).ends_with("updateSequence=\"42\"/>"));
    }

    #[test]
    fn sample_dimensions_are_advertised_validated_and_passed_to_wms_rendering() {
        let mut dimensioned = layer();
        dimensioned.dimensions = vec![
            SampleDimension {
                identifier: "TIME".to_owned(),
                values: vec!["2026-01-01".to_owned(), "2026-01-02".to_owned()],
                default: Some("2026-01-01".to_owned()),
                current: true,
            },
            SampleDimension {
                identifier: "ELEVATION".to_owned(),
                values: vec!["0".to_owned(), "100".to_owned()],
                default: Some("0".to_owned()),
                current: false,
            },
        ];
        let capabilities = Capabilities {
            service: ServiceMetadata {
                title: "Tiles".to_owned(),
                abstract_text: "WMTS".to_owned(),
                keywords: Vec::new(),
                online_resource: "https://example.invalid/wmts".to_owned(),
                provider: None,
            },
            layers: vec![dimensioned.clone()],
            get_tile: true,
            get_feature_info: true,
            matrix_sets: MatrixSet::builtins(),
        };
        let document = capabilities.to_xml().unwrap();
        assert!(document.contains("<ows:Identifier>TIME</ows:Identifier>"));
        assert!(document.contains("<Default>2026-01-01</Default>"));
        assert!(document.contains("<Current>true</Current>"));

        let defaulted = plan_get_tile(
            &tile_context("SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=default&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A0&TILEROW=0&TILECOL=0"),
            std::slice::from_ref(&dimensioned),
        )
        .unwrap();
        assert_eq!(defaulted.dimensions["TIME"], "2026-01-01");
        assert_eq!(defaulted.dimensions["ELEVATION"], "0");
        // The chosen values reach the WMS rendering, so time-indexed sources draw that time.
        assert!(defaulted.wms_query().contains("TIME=2026-01-01"));
        assert!(defaulted.wms_query().contains("ELEVATION=0"));
        assert!(defaulted.wms_query().contains("STYLES="));
        assert!(!defaulted.wms_query().contains("STYLES=default"));

        let selected = plan_get_tile(
            &tile_context("SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=default&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A0&TILEROW=0&TILECOL=0&TIME=2026-01-02&ELEVATION=100"),
            std::slice::from_ref(&dimensioned),
        )
        .unwrap();
        assert_eq!(selected.dimensions["TIME"], "2026-01-02");
        let aliases = plan_get_tile(
            &tile_context("SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=default&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A0&TILEROW=0&TILECOL=0&TIME=current&ELEVATION=default"),
            std::slice::from_ref(&dimensioned),
        )
        .unwrap();
        assert_eq!(aliases.dimensions["TIME"], "2026-01-02");
        assert_eq!(aliases.dimensions["ELEVATION"], "0");
        let invalid = tile_context(
            "SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=default&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A0&TILEROW=0&TILECOL=0&TIME=invalid&ELEVATION=0",
        );
        assert_eq!(
            plan_get_tile(&invalid, &[dimensioned]),
            Err(GetTileError::InvalidDimension("TIME".to_owned()))
        );
    }

    fn layer() -> LayerSummary {
        LayerSummary {
            identifier: "demo:roads".to_owned(),
            title: "Roads".to_owned(),
            abstract_text: None,
            default_style: "default".to_owned(),
            styles: vec!["default".to_owned()],
            queryable: true,
            geographic_bounds: None,
            web_mercator_bounds: None,
            dimensions: Vec::new(),
            vector: false,
            legend_sizes: Vec::new(),
        }
    }

    fn provider() -> ServiceProvider {
        ServiceProvider {
            name: "OSGeo & Friends".to_owned(),
            individual_name: "Map <Operator>".to_owned(),
            position_name: "Geographer".to_owned(),
            voice: String::new(),
            facsimile: String::new(),
            delivery_point: String::new(),
            city: "Alexandria".to_owned(),
            administrative_area: String::new(),
            postal_code: String::new(),
            country: "Egypt".to_owned(),
            email: "operator@example.invalid".to_owned(),
        }
    }

    #[test]
    fn capabilities_advertise_only_implemented_operation_and_escape_catalog_text() {
        let document = Capabilities {
            service: ServiceMetadata {
                title: "Tiles & maps".to_owned(),
                abstract_text: "Bounded <tiles>".to_owned(),
                keywords: vec!["tiles & maps".to_owned()],
                online_resource: "https://example.invalid/wmts".to_owned(),
                provider: Some(provider()),
            },
            layers: vec![LayerSummary {
                identifier: "demo:roads".to_owned(),
                title: "Roads & paths".to_owned(),
                abstract_text: Some("Public <roads>".to_owned()),
                default_style: "default".to_owned(),
                styles: vec!["alternate".to_owned(), "default".to_owned()],
                queryable: true,
                geographic_bounds: Some(TileBounds {
                    min_x: -1.0,
                    min_y: -2.0,
                    max_x: 3.0,
                    max_y: 4.0,
                }),
                web_mercator_bounds: None,
                dimensions: Vec::new(),
                vector: false,
                legend_sizes: Vec::new(),
            }],
            get_tile: false,
            get_feature_info: false,
            matrix_sets: MatrixSet::builtins(),
        }
        .to_xml()
        .unwrap();
        assert!(document.contains("version=\"1.0.0\""));
        assert!(document.contains("xmlns:gml=\"http://www.opengis.net/gml\""));
        assert!(document.contains("xlink:href=\"https://example.invalid/wmts?\""));
        assert_eq!(
            kvp_endpoint("https://example.invalid/wmts?a=1"),
            "https://example.invalid/wmts?a=1&"
        );
        assert_eq!(
            wms_endpoint("https://example.invalid/geoserver/ows?"),
            "https://example.invalid/geoserver/wms"
        );
        assert!(document.contains("Tiles &amp; maps"));
        assert!(document.contains("Roads &amp; paths"));
        assert!(document.contains("<ows:Keyword>tiles &amp; maps</ows:Keyword>"));
        assert!(document.contains("<ows:Abstract>Public &lt;roads&gt;</ows:Abstract>"));
        assert!(document.contains("<ows:WGS84BoundingBox>"));
        assert_eq!(document.matches("<Style").count(), 2);
        assert_eq!(
            document.matches("<LegendURL format=\"image/png\"").count(),
            2
        );
        assert!(document.contains("<Style><ows:Identifier>alternate</ows:Identifier>"));
        assert!(document.contains("&amp;style=alternate"));
        assert!(document.contains("&amp;style="));
        assert!(document.contains("<ows:ProviderName>OSGeo &amp; Friends</ows:ProviderName>"));
        assert!(document.contains("<ows:IndividualName>Map &lt;Operator&gt;</ows:IndividualName>"));
        assert!(
            document.contains("<ows:ProviderSite xlink:href=\"https://example.invalid/wmts?\"/>")
        );
        assert!(document.contains("name=\"GetCapabilities\""));
        assert!(!document.contains("name=\"GetTile\""));
    }

    #[test]
    fn capabilities_match_geowebcache_tree_set_style_order_with_default_last() {
        let mut styled = layer();
        styled.default_style = "demo:default".to_owned();
        styled.styles = vec![
            "demo:zulu".to_owned(),
            "demo:default".to_owned(),
            "demo:alpha".to_owned(),
            "demo:beta".to_owned(),
        ];
        let document = Capabilities {
            service: ServiceMetadata {
                title: "Tiles".to_owned(),
                abstract_text: "WMTS".to_owned(),
                keywords: Vec::new(),
                online_resource: "https://example.invalid/wmts".to_owned(),
                provider: None,
            },
            layers: vec![styled],
            get_tile: false,
            get_feature_info: false,
            matrix_sets: MatrixSet::builtins(),
        }
        .to_xml()
        .unwrap();
        let alpha = document.find("demo:alpha</ows:Identifier>").unwrap();
        let beta = document.find("demo:beta</ows:Identifier>").unwrap();
        let zulu = document.find("demo:zulu</ows:Identifier>").unwrap();
        let default = document.find("demo:default</ows:Identifier>").unwrap();
        assert!(alpha < beta && beta < zulu && zulu < default);
        assert!(
            document.contains(
                "<Style isDefault=\"true\"><ows:Identifier>demo:default</ows:Identifier>"
            )
        );
        assert!(document.contains(
            "<ows:ServiceProvider><ows:ProviderName>TasteGeo</ows:ProviderName><ows:ServiceContact/></ows:ServiceProvider>"
        ));
    }

    #[test]
    fn geoserver_style_order_uses_java_utf16_lexicographic_semantics() {
        let layer = LayerSummary {
            identifier: "roads".to_owned(),
            title: "Roads".to_owned(),
            abstract_text: None,
            default_style: "default".to_owned(),
            styles: vec![
                "\u{e000}".to_owned(),
                "\u{1f600}".to_owned(),
                "default".to_owned(),
            ],
            queryable: false,
            geographic_bounds: None,
            web_mercator_bounds: None,
            dimensions: Vec::new(),
            vector: false,
            legend_sizes: Vec::new(),
        };
        assert_eq!(
            geoserver_style_order(&layer),
            vec!["\u{1f600}", "\u{e000}", "default"]
        );
    }

    #[test]
    fn capabilities_reject_duplicates_invalid_xml_and_unbounded_text() {
        let service = ServiceMetadata {
            title: "Tiles".to_owned(),
            abstract_text: "WMTS".to_owned(),
            keywords: Vec::new(),
            online_resource: "https://example.invalid/wmts".to_owned(),
            provider: None,
        };
        let layer = LayerSummary {
            identifier: "roads".to_owned(),
            title: "Roads".to_owned(),
            abstract_text: None,
            default_style: "default".to_owned(),
            styles: vec!["default".to_owned()],
            queryable: true,
            geographic_bounds: None,
            web_mercator_bounds: None,
            dimensions: Vec::new(),
            vector: false,
            legend_sizes: Vec::new(),
        };
        assert!(
            Capabilities {
                service: service.clone(),
                layers: vec![layer.clone(), layer],
                get_tile: false,
                get_feature_info: false,
                matrix_sets: MatrixSet::builtins(),
            }
            .to_xml()
            .is_err()
        );
        assert!(
            Capabilities {
                service: ServiceMetadata {
                    title: "bad\u{1}".to_owned(),
                    ..service
                },
                layers: Vec::new(),
                get_tile: false,
                get_feature_info: false,
                matrix_sets: MatrixSet::builtins(),
            }
            .to_xml()
            .is_err()
        );
    }

    #[test]
    fn capabilities_advertise_get_tile_with_complete_matrix_set_only_when_enabled() {
        let mut styled = layer();
        styled.default_style = "raster".to_owned();
        styled.styles = vec!["raster".to_owned()];
        let document = Capabilities {
            service: ServiceMetadata {
                title: "Tiles".to_owned(),
                abstract_text: "WMTS".to_owned(),
                keywords: Vec::new(),
                online_resource: "https://example.invalid/wmts".to_owned(),
                provider: None,
            },
            layers: vec![styled],
            get_tile: true,
            get_feature_info: false,
            matrix_sets: MatrixSet::builtins(),
        }
        .to_xml()
        .unwrap();
        assert!(document.contains("name=\"GetTile\""));
        assert!(document.contains("<ows:Identifier>raster</ows:Identifier>"));
        assert!(document.contains("<TileMatrixSet>EPSG:900913</TileMatrixSet>"));
        assert!(document.contains("EPSG:900913:24"));
        assert!(document.contains("<TileMatrixSet>EPSG:4326</TileMatrixSet>"));
        assert!(document.contains("<ows:Identifier>EPSG:4326:21</ows:Identifier>"));
        assert!(!document.contains("EPSG:4326:22"));
        assert!(document.contains("<MatrixWidth>2</MatrixWidth><MatrixHeight>1</MatrixHeight>"));
        assert!(document.contains("<TileMatrixSet>EPSG:5186</TileMatrixSet>"));
        assert!(
            document.contains("<ows:SupportedCRS>urn:ogc:def:crs:EPSG::5179</ows:SupportedCRS>")
        );
        assert!(document.contains("<ows:Identifier>EPSG:5186:14</ows:Identifier>"));
        assert!(document.contains("<TopLeftCorner>1512864 -30000</TopLeftCorner>"));
        assert!(document.contains("<TopLeftCorner>90 -180</TopLeftCorner>"));
        assert!(document.contains("<MatrixWidth>16777216</MatrixWidth>"));
        assert_eq!(document.matches("<Format>image/png</Format>").count(), 1);
        assert_eq!(document.matches("<Format>image/jpeg</Format>").count(), 1);
        assert_eq!(document.matches("resourceType=\"tile\"").count(), 2);
        assert!(document.contains(
            "/rest/demo%3Aroads/{style}/{TileMatrixSet}/{TileMatrix}/{TileRow}/{TileCol}?format=image/png"
        ));
        assert!(!document.contains("resourceType=\"FeatureInfo\""));
    }

    #[test]
    fn capabilities_advertise_feature_info_only_for_queryable_layers() {
        let mut raster = layer();
        raster.identifier = "demo:raster".to_owned();
        raster.queryable = false;
        let document = Capabilities {
            service: ServiceMetadata {
                title: "Tiles".to_owned(),
                abstract_text: "WMTS".to_owned(),
                keywords: Vec::new(),
                online_resource: "https://example.invalid/wmts".to_owned(),
                provider: None,
            },
            layers: vec![layer(), raster],
            get_tile: false,
            get_feature_info: true,
            matrix_sets: MatrixSet::builtins(),
        }
        .to_xml()
        .unwrap();
        assert!(document.contains("name=\"GetFeatureInfo\""));
        assert_eq!(
            document
                .matches("<InfoFormat>application/json</InfoFormat>")
                .count(),
            1
        );
        assert!(document.contains("EPSG:900913:24"));
        assert_eq!(document.matches("resourceType=\"tile\"").count(), 4);
        assert_eq!(document.matches("resourceType=\"FeatureInfo\"").count(), 6);
        assert!(document.contains("demo%3Aroads/{style}/{TileMatrixSet}/{TileMatrix}/{TileRow}/{TileCol}/{J}/{I}?format=application/json"));
    }

    #[test]
    fn plans_web_mercator_tile_and_parameterized_wms_render_query() {
        let context = tile_context(
            "SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=default&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A1&TILEROW=0&TILECOL=1",
        );
        let plan = plan_get_tile(&context, &[layer()]).unwrap();
        assert_eq!(plan.level, 1);
        assert_eq!(plan.row, 0);
        assert_eq!(plan.column, 1);
        assert!((plan.bbox.0 - 0.0).abs() < 1.0e-8);
        assert!((plan.bbox.1 - 0.0).abs() < 1.0e-8);
        assert!((plan.bbox.2 - 20_037_508.342_789_244).abs() < 1.0e-8);
        assert!((plan.bbox.3 - 20_037_508.342_789_244).abs() < 1.0e-8);
        let mut alternate = layer();
        alternate.styles.push("demo:night".to_owned());
        let alternate_context = tile_context(
            "SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=night&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A1&TILEROW=0&TILECOL=1",
        );
        assert_eq!(
            plan_get_tile(&alternate_context, &[alternate])
                .unwrap()
                .style,
            "demo:night"
        );
        let render = RequestContext::from_query_with_service_hint(
            "map-1".to_owned(),
            plan.wms_query().as_bytes(),
            Some(Service::Wms),
        )
        .unwrap();
        assert_eq!(render.parameters.first("LAYERS"), Some("demo:roads"));
        assert_eq!(render.parameters.first("STYLES"), Some(""));
        assert_eq!(render.parameters.first("WIDTH"), Some("256"));
        assert_eq!(render.parameters.first("CRS"), Some("EPSG:3857"));

        let jpeg_context = tile_context(
            "SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=default&FORMAT=IMAGE%2FJPEG&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A0&TILEROW=0&TILECOL=0",
        );
        let jpeg = plan_get_tile(&jpeg_context, &[layer()]).unwrap();
        assert_eq!(jpeg.format, "image/jpeg");
        let jpeg_render = RequestContext::from_query_with_service_hint(
            "map-jpeg".to_owned(),
            jpeg.wms_query().as_bytes(),
            Some(Service::Wms),
        )
        .unwrap();
        assert_eq!(jpeg_render.parameters.first("FORMAT"), Some("image/jpeg"));
        assert_eq!(jpeg_render.parameters.first("TRANSPARENT"), Some("false"));

        let mut styled = layer();
        styled.default_style = "raster".to_owned();
        let styled_context = tile_context(
            "SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=raster&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A0&TILEROW=0&TILECOL=0",
        );
        assert_eq!(
            plan_get_tile(&styled_context, &[styled]).unwrap().style,
            "raster"
        );
    }

    #[test]
    fn rejects_unknown_layer_duplicate_parameter_and_out_of_range_tile() {
        let unknown = tile_context(
            "SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=missing&STYLE=&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A0&TILEROW=0&TILECOL=0",
        );
        assert_eq!(
            plan_get_tile(&unknown, &[layer()]),
            Err(GetTileError::LayerNotDefined)
        );
        let duplicate = tile_context(
            "SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=demo%3Aroads&LAYER=demo%3Aroads&STYLE=&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A0&TILEROW=0&TILECOL=0",
        );
        assert_eq!(
            plan_get_tile(&duplicate, &[layer()]),
            Err(GetTileError::InvalidParameter("LAYER"))
        );
        let missing = tile_context("SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0");
        assert_eq!(
            plan_get_tile(&missing, &[layer()]),
            Err(GetTileError::MissingParameter("LAYER"))
        );
        let unsupported_format = tile_context(
            "SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=&FORMAT=image%2Fgif&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A0&TILEROW=0&TILECOL=0",
        );
        assert_eq!(
            plan_get_tile(&unsupported_format, &[layer()]),
            Err(GetTileError::InvalidParameter("FORMAT"))
        );
        let outside = tile_context(
            "SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A1&TILEROW=2&TILECOL=0",
        );
        assert_eq!(
            plan_get_tile(&outside, &[layer()]),
            Err(GetTileError::TileOutOfRange("TILEROW"))
        );
    }

    #[test]
    fn enforces_and_advertises_layer_specific_web_mercator_limits() {
        let world = 20_037_508.342_789_244_f64;
        let width = 1_u32 << 25;
        let span = (world * 2.0) / f64::from(width);
        let bounds = TileBounds {
            min_x: -world + (4_580_955.25 * span),
            max_x: -world + (10_997_893.75 * span),
            min_y: world - (14_803_922.75 * span),
            max_y: world - (10_755_594.25 * span),
        };
        assert_eq!(
            tile_limits(&MatrixSet::web_mercator(), bounds, 25),
            Some(TileLimits {
                min_row: 10_755_594,
                max_row: 14_803_922,
                min_column: 4_580_955,
                max_column: 10_997_893,
            })
        );
        let mut bounded_layer = layer();
        bounded_layer.web_mercator_bounds = Some(bounds);
        let outside = tile_context(
            "SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A25&TILEROW=0&TILECOL=0",
        );
        assert_eq!(
            plan_get_tile(&outside, std::slice::from_ref(&bounded_layer)),
            Err(GetTileError::TileOutOfRange("TILECOL"))
        );
        let document = Capabilities {
            service: ServiceMetadata {
                title: "Tiles".into(),
                abstract_text: "bounded".into(),
                keywords: Vec::new(),
                online_resource: "https://example.invalid/wmts".into(),
                provider: None,
            },
            layers: vec![bounded_layer],
            get_tile: true,
            get_feature_info: false,
            matrix_sets: MatrixSet::builtins(),
        }
        .to_xml()
        .unwrap();
        assert!(document.contains("EPSG:900913:30"));
        assert!(document.contains("<TileMatrixSetLimits>"));
        assert!(document.contains("<MinTileCol>4580955</MinTileCol>"));
    }

    #[test]
    fn plans_queryable_feature_info_and_lowers_to_wms_pixel_context() {
        let context = tile_context(
            "SERVICE=WMTS&REQUEST=GetFeatureInfo&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=default&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A1&TILEROW=0&TILECOL=1&I=17&J=23&INFOFORMAT=application%2Fjson&FEATURE_COUNT=3&BUFFER=2",
        );
        let plan = plan_get_feature_info(&context, &[layer()]).unwrap();
        assert_eq!((plan.pixel_x, plan.pixel_y), (17, 23));
        let query = plan.wms_query();
        let lowered = RequestContext::from_query_with_service_hint(
            "feature-info".to_owned(),
            query.as_bytes(),
            Some(Service::Wms),
        )
        .unwrap();
        assert_eq!(lowered.parameters.first("QUERY_LAYERS"), Some("demo:roads"));
        assert_eq!(lowered.parameters.first("STYLES"), Some(""));
        assert_eq!(
            lowered.parameters.first("INFO_FORMAT"),
            Some("application/json")
        );
        assert_eq!(lowered.parameters.first("FEATURE_COUNT"), Some("3"));
        assert_eq!(lowered.parameters.first("BUFFER"), Some("2"));
        assert_eq!(lowered.parameters.first("I"), Some("17"));

        let global = tile_context(
            "SERVICE=WMTS&REQUEST=GetFeatureInfo&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A0&TILEROW=0&TILECOL=0&I=128&J=128&INFOFORMAT=application%2Fjson",
        );
        let global = plan_get_feature_info(&global, &[layer()]).unwrap();
        let lowered = RequestContext::from_query_with_service_hint(
            "global-feature-info".to_owned(),
            global.wms_query().as_bytes(),
            Some(Service::Wms),
        )
        .unwrap();
        assert_eq!(
            lowered.parameters.first("BBOX"),
            Some("-20037508.342789244,-20037508.342789244,20037508.342789244,20037508.342789244")
        );

        let mut non_queryable = layer();
        non_queryable.queryable = false;
        assert_eq!(
            plan_get_feature_info(&context, &[non_queryable]),
            Err(GetTileError::LayerNotDefined)
        );
        let outside = tile_context(
            "SERVICE=WMTS&REQUEST=GetFeatureInfo&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A0&TILEROW=0&TILECOL=0&I=256&J=0&INFOFORMAT=text%2Fplain",
        );
        assert_eq!(
            plan_get_feature_info(&outside, &[layer()]),
            Err(GetTileError::InvalidParameter("I/J"))
        );
    }

    #[test]
    fn plans_geographic_tiles_with_latitude_first_wms_bbox() {
        let context = tile_context(
            "SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=default&FORMAT=image%2Fpng&TILEMATRIXSET=epsg%3A4326&TILEMATRIX=EPSG%3A4326%3A0&TILEROW=0&TILECOL=1",
        );
        let plan = plan_get_tile(&context, &[layer()]).unwrap();
        assert_eq!(plan.grid, MatrixSet::wgs84());
        assert_eq!(plan.matrix_set, "EPSG:4326");
        assert_eq!(plan.bbox, (0.0, -90.0, 180.0, 90.0));
        let render = RequestContext::from_query_with_service_hint(
            "map-4326".to_owned(),
            plan.wms_query().as_bytes(),
            Some(Service::Wms),
        )
        .unwrap();
        assert_eq!(render.parameters.first("CRS"), Some("EPSG:4326"));
        assert_eq!(render.parameters.first("BBOX"), Some("-90,0,90,180"));
        let outside = tile_context(
            "SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=default&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A4326&TILEMATRIX=EPSG%3A4326%3A0&TILEROW=1&TILECOL=0",
        );
        assert_eq!(
            plan_get_tile(&outside, &[layer()]),
            Err(GetTileError::TileOutOfRange("TILEROW"))
        );
        let too_deep = tile_context(
            "SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=default&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A4326&TILEMATRIX=EPSG%3A4326%3A22&TILEROW=0&TILECOL=0",
        );
        assert_eq!(
            plan_get_tile(&too_deep, &[layer()]),
            Err(GetTileError::InvalidParameter("TILEMATRIX"))
        );
        let mixed = tile_context(
            "SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=default&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A4326&TILEMATRIX=EPSG%3A900913%3A0&TILEROW=0&TILECOL=0",
        );
        assert_eq!(
            plan_get_tile(&mixed, &[layer()]),
            Err(GetTileError::InvalidParameter("TILEMATRIX"))
        );
        let mut bounded = layer();
        bounded.geographic_bounds = Some(TileBounds {
            min_x: 124.0,
            min_y: 33.0,
            max_x: 132.0,
            max_y: 39.0,
        });
        let west = tile_context(
            "SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=default&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A4326&TILEMATRIX=EPSG%3A4326%3A0&TILEROW=0&TILECOL=0",
        );
        assert_eq!(
            plan_get_tile(&west, std::slice::from_ref(&bounded)),
            Err(GetTileError::TileOutOfRange("TILECOL"))
        );
        let scale = MatrixSet::wgs84().scale_denominator(0).unwrap();
        assert!((scale - 279_541_132.014_358_9).abs() < 1.0e-3);
    }

    #[test]
    fn plans_korean_tiles_with_northing_first_bbox_and_projected_limits() {
        let mut korea = layer();
        korea.geographic_bounds = Some(TileBounds {
            min_x: 126.8,
            min_y: 37.4,
            max_x: 127.2,
            max_y: 37.7,
        });
        let central = MatrixSet::korea_central();
        assert_eq!(central.matrix_size(0), Some((2, 3)));
        assert_eq!(central.matrix_size(14), Some((2 << 14, 3 << 14)));
        assert_eq!(central.matrix_size(15), None);
        // Seoul lies near (200 km, 550 km) in EPSG:5186: level 0 column 0, row 1 (rows count from 1 512 864 m down).
        let projected = central.layer_bounds(&korea).unwrap();
        assert!(
            projected.min_x > 150_000.0 && projected.max_x < 230_000.0,
            "{projected:?}"
        );
        assert!(
            projected.min_y > 520_000.0 && projected.max_y < 570_000.0,
            "{projected:?}"
        );
        let context = tile_context(
            "SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=default&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A5186&TILEMATRIX=EPSG%3A5186%3A0&TILEROW=1&TILECOL=0",
        );
        let plan = plan_get_tile(&context, std::slice::from_ref(&korea)).unwrap();
        assert_eq!(plan.bbox, (-30_000.0, 464_288.0, 494_288.0, 988_576.0));
        let render = RequestContext::from_query_with_service_hint(
            "map-5186".to_owned(),
            plan.wms_query().as_bytes(),
            Some(Service::Wms),
        )
        .unwrap();
        assert_eq!(render.parameters.first("CRS"), Some("EPSG:5186"));
        assert_eq!(
            render.parameters.first("BBOX"),
            Some("464288,-30000,988576,494288")
        );
        let outside = tile_context(
            "SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=default&FORMAT=image%2Fpng&TILEMATRIXSET=EPSG%3A5186&TILEMATRIX=EPSG%3A5186%3A0&TILEROW=0&TILECOL=0",
        );
        assert_eq!(
            plan_get_tile(&outside, std::slice::from_ref(&korea)),
            Err(GetTileError::TileOutOfRange("TILEROW"))
        );
        let unified = tile_range(
            &MatrixSet::korea_unified(),
            MatrixSet::korea_unified().layer_bounds(&korea),
            0,
        )
        .unwrap();
        assert_eq!(unified.count(), 1);
    }

    #[test]
    fn operator_defined_matrix_sets_are_checked_planned_and_advertised() {
        let spec = MatrixSetSpec {
            identifier: "kakao-5181".into(),
            epsg: 5186,
            origin_x: -30_000.0,
            origin_y: -60_000.0,
            tiles_wide: 1,
            tiles_high: 1,
            resolution: 2048.0,
            max_level: 13,
        };
        let custom = MatrixSet::custom(&spec).unwrap();
        assert_eq!(custom.matrix_size(13), Some((8192, 8192)));
        assert_eq!(custom.matrix_size(14), None);
        assert_eq!(custom.render_crs(), "EPSG:5186");
        for (change, error) in [
            (
                MatrixSetSpec {
                    identifier: "EPSG:900913".into(),
                    ..spec.clone()
                },
                MatrixSetError::Identifier,
            ),
            (
                MatrixSetSpec {
                    identifier: "bad name".into(),
                    ..spec.clone()
                },
                MatrixSetError::Identifier,
            ),
            (
                MatrixSetSpec {
                    epsg: 2097,
                    ..spec.clone()
                },
                MatrixSetError::Crs,
            ),
            (
                MatrixSetSpec {
                    origin_x: f64::NAN,
                    ..spec.clone()
                },
                MatrixSetError::Origin,
            ),
            (
                MatrixSetSpec {
                    tiles_wide: 0,
                    ..spec.clone()
                },
                MatrixSetError::Tiles,
            ),
            (
                MatrixSetSpec {
                    resolution: 0.0,
                    ..spec.clone()
                },
                MatrixSetError::Resolution,
            ),
            (
                MatrixSetSpec {
                    max_level: 31,
                    ..spec.clone()
                },
                MatrixSetError::Levels,
            ),
        ] {
            assert_eq!(MatrixSet::custom(&change), Err(error));
        }
        let mut sets = MatrixSet::builtins();
        sets.push(custom.clone());
        let context = tile_context(
            "SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=default&FORMAT=image%2Fpng&TILEMATRIXSET=kakao-5181&TILEMATRIX=kakao-5181%3A0&TILEROW=0&TILECOL=0",
        );
        assert_eq!(
            plan_get_tile(&context, &[layer()]),
            Err(GetTileError::InvalidParameter("TILEMATRIXSET"))
        );
        let plan = plan_get_tile_with(&context, &[layer()], &sets).unwrap();
        assert_eq!(plan.grid, custom);
        assert_eq!(plan.bbox, (-30_000.0, -60_000.0, 494_288.0, 464_288.0));
        let document = Capabilities {
            service: ServiceMetadata {
                title: "Tiles".into(),
                abstract_text: "custom".into(),
                keywords: Vec::new(),
                online_resource: "https://example.invalid/wmts".into(),
                provider: None,
            },
            layers: vec![layer()],
            get_tile: true,
            get_feature_info: false,
            matrix_sets: sets,
        }
        .to_xml()
        .unwrap();
        assert!(document.contains("<TileMatrixSet>kakao-5181</TileMatrixSet>"));
        assert!(document.contains("<ows:Identifier>kakao-5181:13</ows:Identifier>"));
    }

    #[test]
    fn vector_layers_accept_and_advertise_mapbox_vector_tiles() {
        let query = "SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=&FORMAT=application%2Fvnd.mapbox-vector-tile&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A0&TILEROW=0&TILECOL=0";
        assert_eq!(
            plan_get_tile(&tile_context(query), &[layer()]),
            Err(GetTileError::InvalidParameter("FORMAT"))
        );
        let mut vector = layer();
        vector.vector = true;
        let plan = plan_get_tile(&tile_context(query), std::slice::from_ref(&vector)).unwrap();
        assert_eq!(plan.format, mvt::MVT_FORMAT);
        let info = tile_context(
            "SERVICE=WMTS&REQUEST=GetFeatureInfo&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=&FORMAT=application%2Fvnd.mapbox-vector-tile&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A0&TILEROW=0&TILECOL=0&I=1&J=1&INFOFORMAT=application%2Fjson",
        );
        assert_eq!(
            plan_get_feature_info(&info, std::slice::from_ref(&vector)),
            Err(GetTileError::InvalidParameter("FORMAT"))
        );
        let document = Capabilities {
            service: ServiceMetadata {
                title: "Tiles".into(),
                abstract_text: "vector".into(),
                keywords: Vec::new(),
                online_resource: "https://example.invalid/wmts".into(),
                provider: None,
            },
            layers: vec![vector],
            get_tile: true,
            get_feature_info: false,
            matrix_sets: MatrixSet::builtins(),
        }
        .to_xml()
        .unwrap();
        assert!(document.contains("<Format>application/vnd.mapbox-vector-tile</Format>"));
        assert!(document.contains("?format=application/vnd.mapbox-vector-tile"));
    }

    #[test]
    fn metatiles_align_to_the_factor_and_clip_to_matrix_and_layer() {
        let tile = |query: &str, layers: &[LayerSummary]| {
            plan_get_tile(
                &tile_context(&format!(
                    "SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=default&FORMAT=image%2Fpng&{query}"
                )),
                layers,
            )
            .unwrap()
        };
        let layers = [layer()];
        // Level 3 is 8 x 8: tile (5, 6) sits in the block rows 4-7, columns 4-7.
        let plan = tile(
            "TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A3&TILEROW=5&TILECOL=6",
            &layers,
        );
        let meta = plan.metatile(&layers, 4);
        assert_eq!(
            (meta.min_row, meta.min_column, meta.rows, meta.columns),
            (4, 4, 4, 4)
        );
        assert!((meta.bbox.0 - 0.0).abs() < 1.0e-6);
        assert!((meta.bbox.3 - 0.0).abs() < 1.0e-6);
        let query = plan.metatile_query(&meta);
        assert!(query.contains("WIDTH=1024&HEIGHT=1024"));
        assert!(query.contains("FORMAT=image%2Fpng"));
        // Level 0 has one tile; EPSG:4326 level 0 has two side by side.
        let single = tile(
            "TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A0&TILEROW=0&TILECOL=0",
            &layers,
        );
        assert_eq!(single.metatile(&layers, 4).count(), 1);
        let geographic = tile(
            "TILEMATRIXSET=EPSG%3A4326&TILEMATRIX=EPSG%3A4326%3A0&TILEROW=0&TILECOL=1",
            &layers,
        );
        let meta = geographic.metatile(&layers, 4);
        assert_eq!((meta.rows, meta.columns), (1, 2));
        assert_eq!(meta.bbox, (-180.0, -90.0, 180.0, 90.0));
        assert!(
            geographic
                .metatile_query(&meta)
                .contains("BBOX=-90%2C-180%2C90%2C180")
        );
        // Layer limits clip the block: only the tiles of the layer are rendered.
        let mut bounded = layer();
        bounded.geographic_bounds = Some(TileBounds {
            min_x: 124.0,
            min_y: 33.0,
            max_x: 132.0,
            max_y: 39.0,
        });
        let bounded = [bounded];
        let korea = tile(
            "TILEMATRIXSET=EPSG%3A4326&TILEMATRIX=EPSG%3A4326%3A3&TILEROW=2&TILECOL=13",
            &bounded,
        );
        assert_eq!(korea.metatile(&bounded, 4).count(), 1);
        // JPEG tiles ask for an opaque PNG block.
        let jpeg = plan_get_tile(
            &tile_context("SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=demo%3Aroads&STYLE=default&FORMAT=image%2Fjpeg&TILEMATRIXSET=EPSG%3A900913&TILEMATRIX=EPSG%3A900913%3A2&TILEROW=0&TILECOL=0"),
            &layers,
        )
        .unwrap();
        let query = jpeg.metatile_query(&jpeg.metatile(&layers, 4));
        assert!(query.contains("FORMAT=image%2Fpng") && query.contains("TRANSPARENT=false"));
    }

    #[test]
    fn tiles_showing_a_point_are_its_tile_and_the_neighbours() {
        let seoul = TileBounds {
            min_x: 126.978,
            min_y: 37.5665,
            max_x: 126.978,
            max_y: 37.5665,
        };
        for grid in MatrixSet::builtins() {
            let levels = tiles_showing(&grid, seoul).unwrap();
            assert_eq!(levels.len(), usize::from(grid.max_level()) + 1);
            let deepest = levels.last().unwrap();
            assert!((9..=16).contains(&deepest.count()), "{deepest:?}");
            let tile = grid
                .tile_bounds(deepest.level, deepest.min_row + 1, deepest.min_column + 1)
                .unwrap();
            if grid.epsg() == 4326 {
                assert!(tile.min_x <= seoul.min_x && seoul.min_x <= tile.max_x + 1e-6);
                assert!(tile.min_y <= seoul.min_y + 1e-6 && seoul.min_y <= tile.max_y);
            }
        }
    }

    #[test]
    fn tile_range_covers_the_matrix_or_the_layer_bounds() {
        let world = tile_range(&MatrixSet::web_mercator(), None, 2).unwrap();
        assert_eq!(
            (
                world.min_row,
                world.max_row,
                world.min_column,
                world.max_column
            ),
            (0, 3, 0, 3)
        );
        assert_eq!(world.count(), 16);
        let geographic = tile_range(&MatrixSet::wgs84(), None, 2).unwrap();
        assert_eq!((geographic.max_row, geographic.max_column), (3, 7));
        let korea = TileBounds {
            min_x: 124.0,
            min_y: 33.0,
            max_x: 132.0,
            max_y: 39.0,
        };
        let range = tile_range(&MatrixSet::wgs84(), Some(korea), 3).unwrap();
        // 22.5 degree tiles: longitude 124..132 is column 13, latitude 39..33 is row 2.
        assert_eq!(
            (
                range.min_row,
                range.max_row,
                range.min_column,
                range.max_column
            ),
            (2, 2, 13, 13)
        );
        assert!(tile_range(&MatrixSet::wgs84(), None, 22).is_none());
        let east = TileBounds {
            min_x: 1.0,
            min_y: 1.0,
            max_x: 20_000_000.0,
            max_y: 20_000_000.0,
        };
        let range = tile_range(&MatrixSet::web_mercator(), Some(east), 1).unwrap();
        assert_eq!(
            (
                range.min_row,
                range.max_row,
                range.min_column,
                range.max_column
            ),
            (0, 0, 1, 1)
        );
        assert_eq!(range.count(), 1);
        assert!(tile_range(&MatrixSet::web_mercator(), None, 31).is_none());
        assert!(
            tile_range(
                &MatrixSet::web_mercator(),
                Some(TileBounds {
                    min_x: 3.0e7,
                    min_y: 0.0,
                    max_x: 4.0e7,
                    max_y: 1.0
                }),
                3
            )
            .is_none()
        );
    }
}
