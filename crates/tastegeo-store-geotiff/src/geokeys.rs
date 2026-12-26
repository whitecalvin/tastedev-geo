//! Bounded inline `GeoKey` values; no citation-string guessing or external CRS fetch.
use super::{Decoder, Read, Seek, StoreError, Tag, geotiff_crs};
use tastegeo_crs::{CoordinateUnit, CrsId};

/// The CRS the keys name or spell out, else the coverage's `declared` one when it is of the same
/// kind (degrees for a geographic model, metres for a projected one).
pub(super) fn crs<R: Read + Seek>(
    decoder: &mut Decoder<R>,
    keys: &[u16],
    declared: Option<CrsId>,
) -> Result<CrsId, StoreError> {
    let named = geotiff_crs(keys)?;
    if named != CrsId::Epsg(32767) {
        return Ok(named);
    }
    user_defined(decoder, keys).or_else(|error| {
        let unit = match keys[4..]
            .as_chunks::<4>()
            .0
            .iter()
            .find(|key| key[0] == 1024)
        {
            Some([_, 0, 1, 1]) => CoordinateUnit::Metre,
            Some([_, 0, 1, 2]) => CoordinateUnit::Degree,
            _ => return Err(error),
        };
        declared
            .filter(|crs| crs.coordinate_unit() == Some(unit))
            .ok_or(error)
    })
}

#[allow(
    clippy::float_cmp,
    reason = "GeoKey enumeration codes and exact declared unit factors, not approximate coordinates"
)]
fn user_defined<R: Read + Seek>(
    decoder: &mut Decoder<R>,
    keys: &[u16],
) -> Result<CrsId, StoreError> {
    let doubles = decoder
        .get_tag_f64_vec(Tag::GeoDoubleParamsTag)
        .unwrap_or_default();
    let mut values = std::collections::BTreeMap::new();
    for entry in keys[4..]
        .as_chunks::<4>()
        .0
        .iter()
        .take(usize::from(keys[3]))
    {
        let value = match (entry[1], entry[2]) {
            (0, 1) => f64::from(entry[3]),
            (34736, 1) => *doubles
                .get(usize::from(entry[3]))
                .ok_or(StoreError::InvalidSchema)?,
            _ => continue,
        };
        if !value.is_finite() || values.insert(entry[0], value).is_some() {
            return Err(StoreError::InvalidSchema);
        }
    }
    let get = |key, default| values.get(&key).copied().unwrap_or(default);
    // A missing datum is not permission to invent WGS84. GeoTools requires a
    // predefined geographic CRS or geodetic datum for these inline parameters.
    let geographic = get(2048, 0.0);
    let datum = get(2050, 0.0);
    if !matches!(geographic, 4326.0 | 4737.0) && !matches!(datum, 6326.0 | 6737.0) {
        return Err(StoreError::InvalidSchema);
    }
    if get(2054, 9102.0) != 9102.0 || get(2061, 0.0) != 0.0 {
        return Err(StoreError::InvalidSchema);
    }
    if get(1024, 1.0) == 2.0 {
        // Parameter-complete WGS84 geographic GeoKeys are the same degree CRS.
        if get(2050, 6326.0) == 6326.0 && get(2056, 7030.0) == 7030.0 {
            return Ok(CrsId::Epsg(4326));
        }
        return Err(StoreError::InvalidSchema);
    }
    if get(3075, 0.0) != 1.0 {
        return Err(StoreError::InvalidSchema);
    }
    let units: f64 = match get(3076, 9001.0) {
        9001.0 => 1.0,
        32767.0 if get(3077, f64::NAN) == 1.0 => 1.0,
        _ => return Err(StoreError::InvalidSchema),
    };
    if !units.is_finite() || units <= 0.0 {
        return Err(StoreError::InvalidSchema);
    }
    let inv_f = if let Some(v) = values.get(&2059) {
        *v
    } else if let Some(b) = values.get(&2058) {
        let a = get(2057, 6_378_137.0);
        a / (a - b)
    } else if get(2056, 7030.0) == 7019.0 {
        298.257_222_101
    } else {
        298.257_223_563
    };
    CrsId::user_defined_tm([
        get(2057, 6_378_137.0),
        inv_f,
        get(3081, 0.0),
        get(3080, f64::NAN),
        get(3092, 1.0),
        get(3082, 0.0) * units,
        get(3083, 0.0) * units,
    ])
    .map_err(|_| StoreError::InvalidSchema)
}
