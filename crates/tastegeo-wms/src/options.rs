//! `GeoServer`'s extra map parameters: turning, clipping, sorting and picking features.

use super::{
    CrsId, Envelope, Expression, FilterLimits, GetMapPlan, MapFilter, RequestContext, WmsError,
    optional_parameter, parse_cql,
};
use tastegeo_datastore_api::{SortBy, SortDirection};
use tastegeo_geometry::{Coordinate, Geometry, GeometryLimits};

/// What a map request asks for beyond the WMS standard, for all of its layers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MapOptions {
    /// Degrees the map is turned clockwise around its centre.
    pub angle: f64,
    /// Polygons, in the CRS of the map, outside of which nothing is drawn.
    pub clip: Option<Geometry>,
    /// Features each layer leaves out at its start, and draws at most.
    pub start_index: u64,
    pub max_features: Option<u64>,
    /// How many times larger than usual the symbols are (`FORMAT_OPTIONS=dpi:`).
    pub symbol_scale: Option<f64>,
}

pub(super) fn parse(context: &RequestContext, crs: CrsId) -> Result<MapOptions, WmsError> {
    let count = |name: &'static str| {
        let text = optional_parameter(context, name, "")?.trim();
        (!text.is_empty())
            .then(|| {
                text.parse::<u64>()
                    .map_err(|_| WmsError::InvalidParameter(name))
            })
            .transpose()
    };
    let angle = match optional_parameter(context, "ANGLE", "")?.trim() {
        "" => 0.0,
        text => text
            .parse::<f64>()
            .ok()
            .filter(|angle| angle.is_finite())
            .ok_or(WmsError::InvalidParameter("ANGLE"))?
            .rem_euclid(360.0),
    };
    Ok(MapOptions {
        angle,
        clip: clip(optional_parameter(context, "CLIP", "")?, crs)?,
        start_index: count("STARTINDEX")?.unwrap_or(0),
        max_features: count("MAXFEATURES")?.filter(|count| *count > 0),
        symbol_scale: None,
    })
}

/// `[SRID=code;]` and a (multi)polygon as WKT; without the code it is in the CRS of the map.
fn clip(text: &str, crs: CrsId) -> Result<Option<Geometry>, WmsError> {
    let invalid = || WmsError::InvalidParameter("CLIP");
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let (source, wkt) = match text.split_once(';') {
        Some((srid, wkt)) => {
            let code = srid
                .split_once('=')
                .filter(|(name, _)| name.trim().eq_ignore_ascii_case("SRID"))
                .ok_or_else(invalid)?
                .1;
            let crs = format!("EPSG:{}", code.trim());
            (crs.parse().map_err(|_| invalid())?, wkt)
        }
        None => (crs, text),
    };
    let limits = GeometryLimits::default();
    let geometry = tastegeo_geometry::from_wkt(wkt.trim(), limits)
        .map_err(|_| invalid())?
        .geometry;
    if !matches!(geometry, Geometry::Polygon(_) | Geometry::MultiPolygon(_)) {
        return Err(invalid());
    }
    tastegeo_render::reproject_geometry(&geometry, source, crs, limits.max_coordinates)
        .map(Some)
        .map_err(|_| invalid())
}

/// The clip polygons in the CRS of a layer.
pub(super) fn clip_area(
    plan: &GetMapPlan,
    target: CrsId,
) -> Result<Option<geo::MultiPolygon<f64>>, WmsError> {
    plan.options
        .clip
        .as_ref()
        .map(|clip| {
            let limit = GeometryLimits::default().max_coordinates;
            let clip = tastegeo_render::reproject_geometry(clip, plan.crs, target, limit)
                .map_err(|_| WmsError::InvalidParameter("CLIP"))?;
            match tastegeo_geometry::to_geo(&clip) {
                geo::Geometry::Polygon(polygon) => Ok(geo::MultiPolygon(vec![polygon])),
                geo::Geometry::MultiPolygon(polygons) => Ok(polygons),
                _ => Err(WmsError::InvalidParameter("CLIP")),
            }
        })
        .transpose()
}

/// `SORTBY`: one list of `property [A|ASC|D|DESC]` for each layer, in parentheses when there
/// are several layers.
pub(super) fn sort(context: &RequestContext, layers: usize) -> Result<Vec<Vec<SortBy>>, WmsError> {
    let invalid = || WmsError::InvalidParameter("SORTBY");
    let text = optional_parameter(context, "SORTBY", "")?.trim();
    if text.is_empty() {
        return Ok(vec![Vec::new(); layers]);
    }
    let lists = match text
        .strip_prefix('(')
        .and_then(|text| text.strip_suffix(')'))
    {
        Some(inner) => inner.split(")(").collect(),
        None => vec![text],
    };
    if lists.len() != layers {
        return Err(invalid());
    }
    lists
        .into_iter()
        .map(|list| {
            list.split(',')
                .map(str::trim)
                .filter(|one| !one.is_empty())
                .map(|one| {
                    let (property, direction) = one.split_once(' ').unwrap_or((one, ""));
                    let direction = match direction.trim().to_ascii_uppercase().as_str() {
                        "" | "A" | "ASC" => SortDirection::Ascending,
                        "D" | "DESC" => SortDirection::Descending,
                        _ => return Err(invalid()),
                    };
                    Ok(SortBy {
                        property: property.to_owned(),
                        direction,
                    })
                })
                .collect()
        })
        .collect()
}

/// `FEATUREID`: the features to draw, in whichever layer they are.
pub(super) fn feature_ids(context: &RequestContext) -> Result<Option<MapFilter>, WmsError> {
    let text = optional_parameter(context, "FEATUREID", "")?;
    let ids = text
        .split(',')
        .map(|id| format!("'{}'", id.trim().replace('\'', "''")))
        .collect::<Vec<_>>()
        .join(",");
    if text.trim().is_empty() {
        return Ok(None);
    }
    let expression: Expression = parse_cql(&format!("IN ({ids})"), FilterLimits::default())
        .map_err(|_| WmsError::InvalidParameter("FEATUREID"))?;
    Ok(Some(MapFilter {
        expression,
        parameter: "FEATUREID",
    }))
}

impl GetMapPlan {
    fn turn(&self) -> (f64, f64) {
        self.options.angle.to_radians().sin_cos()
    }

    /// The straight map that holds everything a turned one shows, at the same scale.
    pub(super) fn straight(&self) -> Self {
        if self.options.angle == 0.0 {
            return self.clone();
        }
        let (sin, cos) = self.turn();
        let (width, height) = (f64::from(self.width), f64::from(self.height));
        let side = |length: f64| {
            // An even number of pixels more keeps the centre where it was.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let pixels = length.abs().ceil() as u32 + 2;
            pixels
        };
        let wide = side((width * cos).abs() + (height * sin).abs());
        let high = side((width * sin).abs() + (height * cos).abs());
        let mut plan = self.clone();
        plan.options.angle = 0.0;
        plan.bbox = scaled(self.bbox, f64::from(wide) / width, f64::from(high) / height);
        (plan.width, plan.height) = (wide, high);
        plan
    }

    /// Turns a geometry that is in the CRS of the map around the centre of the map.
    pub(super) fn turn_geometry(&self, geometry: Geometry) -> Geometry {
        use geo::MapCoords as _;
        if self.options.angle == 0.0 {
            return geometry;
        }
        let (sin, cos) = self.turn();
        let bbox = self.bbox;
        let (x, y) = centre(bbox);
        let unit_x = (bbox.max_x - bbox.min_x) / f64::from(self.width);
        let unit_y = (bbox.max_y - bbox.min_y) / f64::from(self.height);
        let turned = tastegeo_geometry::to_geo(&geometry).map_coords(|point| {
            let (right, up) = ((point.x - x) / unit_x, (point.y - y) / unit_y);
            geo::Coord {
                x: x + (right * cos + up * sin) * unit_x,
                y: y + (up * cos - right * sin) * unit_y,
            }
        });
        tastegeo_geometry::from_geo(&turned)
    }

    /// The pixels of a turned map, taken from the picture of its [`Self::straight`] map.
    pub(super) fn turn_image(
        &self,
        source: &tastegeo_render::RasterImage,
    ) -> tastegeo_render::RasterImage {
        let (sin, cos) = self.turn();
        let half = |length: u32| f64::from(length) / 2.0;
        let pixels = source.rgba.as_chunks::<4>().0;
        let mut rgba = Vec::with_capacity(self.width as usize * self.height as usize * 4);
        for row in 0..self.height {
            for column in 0..self.width {
                let right = f64::from(column) + 0.5 - half(self.width);
                let up = half(self.height) - f64::from(row) - 0.5;
                let x = right * cos - up * sin + half(source.width);
                let y = half(source.height) - (right * sin + up * cos);
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let inside = (x >= 0.0 && y >= 0.0)
                    .then_some((x as usize, y as usize))
                    .filter(|(x, y)| *x < source.width as usize && *y < source.height as usize);
                rgba.extend(inside.map_or([0; 4], |(x, y)| pixels[y * source.width as usize + x]));
            }
        }
        tastegeo_render::RasterImage {
            width: self.width,
            height: self.height,
            rgba,
        }
    }

    /// Makes what is outside the clip polygons transparent.
    pub(super) fn clip_image(
        &self,
        image: &mut tastegeo_render::RasterImage,
    ) -> Result<(), WmsError> {
        let Some(area) = clip_area(self, self.crs)? else {
            return Ok(());
        };
        let lines = area
            .iter()
            .flat_map(|polygon| std::iter::once(polygon.exterior()).chain(polygon.interiors()))
            .flat_map(geo::LineString::lines)
            .collect::<Vec<_>>();
        let unit_x = (self.bbox.max_x - self.bbox.min_x) / f64::from(self.width);
        let unit_y = (self.bbox.max_y - self.bbox.min_y) / f64::from(self.height);
        for (row, pixels) in image
            .rgba
            .chunks_exact_mut(self.width as usize * 4)
            .enumerate()
        {
            #[allow(clippy::cast_precision_loss)]
            let y = self.bbox.max_y - (row as f64 + 0.5) * unit_y;
            let mut crossings = lines
                .iter()
                .filter(|line| (line.start.y > y) != (line.end.y > y))
                .map(|line| {
                    line.start.x
                        + (y - line.start.y) / (line.end.y - line.start.y)
                            * (line.end.x - line.start.x)
                })
                .collect::<Vec<_>>();
            crossings.sort_unstable_by(f64::total_cmp);
            for (column, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                #[allow(clippy::cast_precision_loss)]
                let x = self.bbox.min_x + (column as f64 + 0.5) * unit_x;
                if crossings.partition_point(|crossing| *crossing <= x) % 2 == 0 {
                    *pixel = [0; 4];
                }
            }
        }
        Ok(())
    }
}

fn centre(bbox: Envelope) -> (f64, f64) {
    let centre = Coordinate::xy(
        f64::midpoint(bbox.min_x, bbox.max_x),
        f64::midpoint(bbox.min_y, bbox.max_y),
    );
    (centre.x, centre.y)
}

fn scaled(bbox: Envelope, wide: f64, high: f64) -> Envelope {
    let (x, y) = centre(bbox);
    let dx = (bbox.max_x - bbox.min_x) / 2.0 * wide;
    let dy = (bbox.max_y - bbox.min_y) / 2.0 * high;
    Envelope::new(x - dx, y - dy, x + dx, y + dy)
}
