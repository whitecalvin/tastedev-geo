//! Apply reader-side map hints to owned render inputs, never feature-info data.
use super::{Catalog, GetMapPlan, LayerRenderInput, Value, WmsError};
use tastegeo_geometry::{Coordinate, Geometry, GeometryLimits};

/// Feature-info deliberately disables screen occupancy suppression. Shapefile
/// readers still replace sub-pixel geometries by their envelope representation.
pub(super) fn feature_info(
    inputs: &mut [LayerRenderInput],
    plan: &GetMapPlan,
    catalog: &Catalog,
    maximum: usize,
) -> Result<(), WmsError> {
    for input in inputs {
        let Some(layer) = catalog.layers.get(&input.layer_name) else {
            continue;
        };
        let Some(resource) = catalog.resources.get(&layer.resource) else {
            continue;
        };
        let Some(store) = catalog.stores.get(&resource.store) else {
            continue;
        };
        let tastegeo_catalog::StoreEndpoint::File { root } = &store.endpoint else {
            continue;
        };
        let path = std::path::Path::new(root);
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("shp"))
            && !resource
                .native_name
                .as_ref()
                .is_some_and(|name| path.join(name).with_extension("shp").is_file())
        {
            continue;
        }
        let spans = super::map_generalization_spans(plan, input.source_crs);
        let distance = spans[0].min(spans[1]);
        if distance <= 0.0 {
            continue;
        }
        let Some(attribute) = &input.schema.geometry_attribute else {
            continue;
        };
        for feature in &mut input.features {
            if let Some(Value::Geometry(geometry)) = feature.values.get_mut(attribute)
                && let Some(replacement) = small_envelope(geometry, distance, maximum)?
            {
                *geometry = replacement;
            }
        }
    }
    Ok(())
}

pub(super) fn apply(
    inputs: &mut [LayerRenderInput],
    plan: &GetMapPlan,
    catalog: &Catalog,
    limits: tastegeo_render::SimplifyLimits,
) -> Result<(), WmsError> {
    for input in inputs {
        Screen::default().apply(input, plan, catalog, limits)?;
    }
    Ok(())
}

/// The screen cells small features of one layer have taken, kept between its batches.
#[derive(Default)]
pub(super) struct Screen {
    occupied: std::collections::BTreeSet<(i32, i32)>,
}

impl Screen {
    pub(super) fn apply(
        &mut self,
        input: &mut LayerRenderInput,
        plan: &GetMapPlan,
        catalog: &Catalog,
        limits: tastegeo_render::SimplifyLimits,
    ) -> Result<(), WmsError> {
        // Heat maps and stacked points count every feature, however small.
        if input.transformation().is_some() {
            return Ok(());
        }
        let Some(layer) = catalog.layers.get(&input.layer_name) else {
            return Ok(());
        };
        let Some(resource) = catalog.resources.get(&layer.resource) else {
            return Ok(());
        };
        let Some(store) = catalog.stores.get(&resource.store) else {
            return Ok(());
        };
        let tastegeo_catalog::StoreEndpoint::File { root } = &store.endpoint else {
            return Ok(());
        };
        let path = std::path::Path::new(root);
        let geopackage = path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("gpkg"));
        let shapefile = path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("shp"))
            || resource
                .native_name
                .as_ref()
                .is_some_and(|name| path.join(name).with_extension("shp").is_file());
        if !geopackage && !shapefile {
            return Ok(());
        }
        prepare(input, plan, limits, shapefile, &mut self.occupied)
    }
}

fn visible_for_style(
    style: &tastegeo_style::Style,
    schema: &tastegeo_datastore_api::FeatureType,
    feature: &tastegeo_datastore_api::Feature,
    scale: f64,
) -> Result<bool, WmsError> {
    style
        .rules
        .iter()
        .filter(|rule| {
            rule.min_scale.is_none_or(|min| scale >= min)
                && rule.max_scale.is_none_or(|max| scale < max)
                && rule.symbolizers.iter().any(|s| {
                    !s.parameters
                        .contains(&tastegeo_style::StyleParameter::LegendOnly)
                })
        })
        .try_fold(false, |matched, rule| {
            if matched {
                return Ok(true);
            }
            rule.filter.as_ref().map_or(Ok(true), |expression| {
                tastegeo_filter::evaluate(expression, feature, schema)
                    .map_err(|_| WmsError::InvalidFeatureData)
            })
        })
}

fn prepare(
    input: &mut LayerRenderInput,
    plan: &GetMapPlan,
    limits: tastegeo_render::SimplifyLimits,
    shapefile: bool,
    occupied: &mut std::collections::BTreeSet<(i32, i32)>,
) -> Result<(), WmsError> {
    let scale = super::scale_denominator(plan)?;
    let padding = rendering_buffer(&input.style, scale);
    let spans = super::map_spans_with_padding(plan, input.source_crs, padding);
    let distance = spans[0].min(spans[1]);
    if distance <= 0.0 {
        return Ok(());
    }
    let Some(attribute) = input.schema.geometry_attribute.as_ref() else {
        return Ok(());
    };
    let screen_enabled = opaque_style(&input.style, scale);
    let mut result = Ok(());
    input.features.retain_mut(|feature| {
        // Apply the reader's active style filter before claiming screen cells.
        match visible_for_style(&input.style, &input.schema, feature, scale) {
            Ok(false) => return false,
            Err(error) => {
                result = Err(error);
                return false;
            }
            Ok(true) => {}
        }
        let Some(Value::Geometry(geometry)) = feature.values.get_mut(attribute) else {
            return true;
        };
        let reader_replaced = match small_envelope(geometry, distance, limits.max_coordinates) {
            Ok(Some(replacement)) => {
                *geometry = replacement;
                true
            }
            Ok(None) => false,
            Err(error) => {
                result = Err(error);
                return true;
            }
        };
        if !screen_enabled {
            return true;
        }
        let Some(bounds) = geometry.envelope() else {
            return true;
        };
        if bounds.max_x - bounds.min_x >= spans[0] || bounds.max_y - bounds.min_y >= spans[1] {
            return true;
        }
        let center = Coordinate::xy(
            f64::midpoint(bounds.min_x, bounds.max_x),
            f64::midpoint(bounds.min_y, bounds.max_y),
        );
        // Shapefile readers occupy the screen cell for every small feature,
        // but expand its geometry only below the scalar reader threshold.
        // The two axis spans can differ; screen occupancy alone is not a
        // request to replace an otherwise intact line or polygon.
        if shapefile && !reader_replaced {
            if let Some(pixel) = screen_pixel(center, input.source_crs, plan, padding) {
                occupied.insert(pixel);
            }
            return true;
        }
        let expanded = tastegeo_geometry::Envelope::new(
            center.x - spans[0] / 2.0,
            center.y - spans[1] / 2.0,
            center.x + spans[0] / 2.0,
            center.y + spans[1] / 2.0,
        );
        let Some(mut replacement) = envelope_geometry(geometry, expanded) else {
            return true;
        };
        if matches!(
            input.source_crs,
            tastegeo_crs::CrsId::Epsg(4326) | tastegeo_crs::CrsId::Crs84
        ) && let Some(bounds) = replacement.envelope()
            && (bounds.min_x < -180.0 || bounds.max_x > 180.0)
        {
            let Some(wrapped) = split_dateline_hint(&replacement, plan.crs) else {
                return true;
            };
            replacement = wrapped;
        }
        if replacement.coordinate_count() > limits.max_coordinates {
            return true;
        }
        if let Some(pixel) = screen_pixel(center, input.source_crs, plan, padding)
            && !occupied.insert(pixel)
        {
            return false;
        }
        *geometry = replacement;
        true
    });
    result?;
    Ok(())
}

// Split the synthetic two-point line in the map's projection. Source-space
// latitude interpolation would bend its straight Mercator stroke at the seam.
fn split_dateline_hint(geometry: &Geometry, target: tastegeo_crs::CrsId) -> Option<Geometry> {
    let line = match geometry {
        Geometry::LineString(line) => line,
        Geometry::MultiLineString(lines) if lines.len() == 1 => &lines[0],
        _ => return None,
    };
    let [a, b] = line.as_slice() else {
        return None;
    };
    if b.x - a.x >= 360.0 {
        return None;
    }
    let (seam, offset) = if a.x < -180.0 {
        (-180.0, 360.0)
    } else {
        (180.0, -360.0)
    };
    let fraction = (seam - a.x) / (b.x - a.x);
    let latitude = if target == tastegeo_crs::CrsId::Epsg(3857) {
        let project = |latitude: f64| {
            (std::f64::consts::FRAC_PI_4 + latitude.to_radians() / 2.0)
                .tan()
                .ln()
        };
        let y = project(a.y) + (project(b.y) - project(a.y)) * fraction;
        (2.0 * y.exp().atan() - std::f64::consts::FRAC_PI_2).to_degrees()
    } else {
        a.y + (b.y - a.y) * fraction
    };
    let crossing = Coordinate::xy(seam, latitude);
    let mirrored = Coordinate::xy(-seam, latitude);
    let shifted = |point: Coordinate| Coordinate {
        x: point.x + offset,
        ..point
    };
    Some(Geometry::MultiLineString(if a.x < -180.0 {
        vec![vec![shifted(*a), mirrored], vec![crossing, *b]]
    } else {
        vec![vec![*a, crossing], vec![mirrored, shifted(*b)]]
    }))
}

/// Query/reader hints include half the largest symbol extent and an AA pixel.
/// In-memory vertex generalization continues to use the original viewport.
pub(super) fn rendering_buffer(style: &tastegeo_style::Style, scale: f64) -> f64 {
    (symbol_extent(style, scale) / 2.0 + 1.0).round()
}

pub(super) fn feature_info_radius(style: &tastegeo_style::Style, scale: f64) -> f64 {
    (symbol_extent(style, scale) / 2.0).floor().max(3.0)
}

fn symbol_extent(style: &tastegeo_style::Style, scale: f64) -> f64 {
    use tastegeo_style::{StyleParameter as P, SymbolizerKind as K};
    let mut extent = 0.0_f64;
    for symbolizer in style
        .rules
        .iter()
        .filter(|rule| {
            rule.min_scale.is_none_or(|min| scale >= min)
                && rule.max_scale.is_none_or(|max| scale < max)
        })
        .flat_map(|rule| &rule.symbolizers)
    {
        let mut width: Option<f64> = None;
        let mut size: Option<f64> = None;
        let (mut anchor_x, mut anchor_y) = (0.5_f64, 0.5_f64);
        let (mut dx, mut dy) = (0.0_f64, 0.0_f64);
        let mut stroke = symbolizer.kind == K::Line;
        for parameter in &symbolizer.parameters {
            match parameter {
                P::StrokeWidth(value) => {
                    width = Some(value.ceil());
                    stroke = true;
                }
                P::StrokeColor(_) => stroke = true,
                P::Size(value) => size = Some(value.ceil()),
                P::TextAnchorX(value) => anchor_x = *value,
                P::TextAnchorY(value) => anchor_y = *value,
                P::TextDisplacementX(value) => dx = value.ceil(),
                P::TextDisplacementY(value) => dy = value.ceil(),
                _ => {}
            }
        }
        let width = if stroke { width.unwrap_or(1.0) } else { 0.0 };
        let symbol = match symbolizer.kind {
            K::Point => size.unwrap_or(6.0) + width,
            K::Text => {
                let size = size.unwrap_or(10.0);
                size + (anchor_x - 0.5)
                    .abs()
                    .max((anchor_y - 0.5).abs())
                    .mul_add(size, 0.0)
                    .ceil()
                    + dx.max(dy).max(0.0)
            }
            K::Line | K::Polygon => width,
            K::Raster => 0.0,
        };
        extent = extent.max(symbol);
    }
    extent
}

fn opaque_style(style: &tastegeo_style::Style, scale: f64) -> bool {
    use tastegeo_style::{StyleParameter, SymbolizerKind};
    style
        .rules
        .iter()
        .filter(|rule| {
            rule.min_scale.is_none_or(|min| scale >= min)
                && rule.max_scale.is_none_or(|max| scale < max)
        })
        .flat_map(|rule| &rule.symbolizers)
        .filter(|symbolizer| {
            matches!(
                symbolizer.kind,
                SymbolizerKind::Point | SymbolizerKind::Line | SymbolizerKind::Polygon
            )
        })
        .all(|symbolizer| {
            symbolizer.parameters.iter().all(|parameter| {
                !matches!(parameter,
          StyleParameter::FillOpacity(value) | StyleParameter::StrokeOpacity(value)
          | StyleParameter::SymbolOpacity(value) if *value < 1.0)
            })
        })
}

fn small_envelope(
    geometry: &Geometry,
    distance: f64,
    maximum: usize,
) -> Result<Option<Geometry>, WmsError> {
    geometry
        .validate_structure(GeometryLimits {
            max_coordinates: maximum,
            ..GeometryLimits::default()
        })
        .map_err(|_| WmsError::InvalidFeatureData)?;
    let Some(bounds) = geometry.envelope() else {
        return Ok(None);
    };
    if bounds.max_x - bounds.min_x >= distance || bounds.max_y - bounds.min_y >= distance {
        return Ok(None);
    }
    Ok(envelope_geometry(geometry, bounds))
}

#[allow(clippy::cast_possible_truncation)]
fn screen_pixel(
    center: Coordinate,
    source: tastegeo_crs::CrsId,
    plan: &GetMapPlan,
    padding: f64,
) -> Option<(i32, i32)> {
    let coordinates = tastegeo_crs::transform_coordinates(
        &[center],
        source,
        plan.crs,
        tastegeo_crs::TransformLimits { max_coordinates: 1 },
    )
    .ok()?;
    let point = coordinates.first()?;
    let x = ((point.x - plan.bbox.min_x) / (plan.bbox.max_x - plan.bbox.min_x)
        * f64::from(plan.width))
    .trunc();
    let y = ((plan.bbox.max_y - point.y) / (plan.bbox.max_y - plan.bbox.min_y)
        * f64::from(plan.height))
    .trunc();
    (x >= -padding
        && y >= -padding
        && x < f64::from(plan.width) + padding
        && y < f64::from(plan.height) + padding)
        .then_some((x as i32, y as i32))
}

fn envelope_geometry(geometry: &Geometry, bounds: tastegeo_geometry::Envelope) -> Option<Geometry> {
    let line = vec![
        Coordinate::xy(bounds.min_x, bounds.min_y),
        Coordinate::xy(bounds.max_x, bounds.max_y),
    ];
    let ring = vec![
        Coordinate::xy(bounds.min_x, bounds.min_y),
        Coordinate::xy(bounds.min_x, bounds.max_y),
        Coordinate::xy(bounds.max_x, bounds.max_y),
        Coordinate::xy(bounds.max_x, bounds.min_y),
        Coordinate::xy(bounds.min_x, bounds.min_y),
    ];
    match geometry {
        Geometry::LineString(_) => Some(Geometry::LineString(line)),
        Geometry::MultiLineString(_) => Some(Geometry::MultiLineString(vec![line])),
        Geometry::Polygon(_) => Some(Geometry::Polygon(vec![ring])),
        Geometry::MultiPolygon(_) => Some(Geometry::MultiPolygon(vec![vec![ring]])),
        Geometry::MultiPoint(_) => Some(Geometry::MultiPoint(vec![Some(Coordinate::xy(
            f64::midpoint(bounds.min_x, bounds.max_x),
            f64::midpoint(bounds.min_y, bounds.max_y),
        ))])),
        Geometry::Point(_) => Some(Geometry::Point(Some(Coordinate::xy(
            f64::midpoint(bounds.min_x, bounds.max_x),
            f64::midpoint(bounds.min_y, bounds.max_y),
        )))),
        Geometry::GeometryCollection(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn small_reader_envelopes_preserve_type_and_original_validation_limits() {
        let line = Geometry::MultiLineString(vec![vec![
            Coordinate::xy(0.0, 0.0),
            Coordinate::xy(0.1, 0.1),
            Coordinate::xy(0.2, 0.05),
        ]]);
        assert_eq!(
            small_envelope(&line, 0.3, 10).unwrap(),
            Some(Geometry::MultiLineString(vec![vec![
                Coordinate::xy(0.0, 0.0),
                Coordinate::xy(0.2, 0.1)
            ]]))
        );
        assert!(small_envelope(&line, 0.2, 10).unwrap().is_none());
        assert!(small_envelope(&line, 0.3, 2).is_err());
        let invalid = Geometry::LineString(vec![
            Coordinate::xy(f64::NAN, 0.0),
            Coordinate::xy(0.0, 0.0),
        ]);
        assert!(small_envelope(&invalid, 0.3, 10).is_err());
    }
}
