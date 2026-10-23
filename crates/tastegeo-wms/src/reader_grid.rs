//! Separate on-disk decimation coordinates from the rescaled coverage grid.
use super::{CoverageSchema, RasterQuery, ResamplingMethod, WmsError, world_image};

pub(super) fn overview_schema(
    output: &RasterQuery,
    schema: &CoverageSchema,
    overviews: &[[u32; 2]],
) -> Result<CoverageSchema, WmsError> {
    if overviews.len() > 63
        || overviews
            .iter()
            .any(|s| s[0] == 0 || s[1] == 0 || s[0] > schema.width || s[1] > schema.height)
    {
        return Err(WmsError::InvalidLayerInput);
    }
    let factors = world_image::read_factors(output, schema);
    let target = [
        (schema.width / factors[0]).max(1),
        (schema.height / factors[1]).max(1),
    ];
    let mut result = schema.clone();
    if let Some(size) = overviews
        .iter()
        .filter(|s| s[0] >= target[0] && s[1] >= target[1])
        .min_by_key(|s| u64::from(s[0]) * u64::from(s[1]))
    {
        result.width = size[0];
        result.height = size[1];
    }
    Ok(result)
}

/// Exact reprojection into the decoded grid, with JAI's final float coordinates.
#[allow(clippy::cast_possible_truncation)]
#[cfg(test)]
pub(super) fn coordinates(
    output: &RasterQuery,
    schema: &CoverageSchema,
) -> Result<Vec<super::Coordinate>, WmsError> {
    exact_coordinates(output, schema)
}

pub(super) fn window_coordinates(
    output: &RasterQuery,
    schema: &CoverageSchema,
    window: &RasterQuery,
    tile: Option<u32>,
) -> Result<Vec<super::Coordinate>, WmsError> {
    world_image::logical_coordinates_for_window_with_tile(output, schema, window, tile)
}

#[cfg(test)]
#[allow(clippy::cast_possible_truncation)]
fn exact_coordinates(
    output: &RasterQuery,
    schema: &CoverageSchema,
) -> Result<Vec<super::Coordinate>, WmsError> {
    let factors = world_image::read_factors(output, schema);
    let size = [
        schema.width.div_ceil(factors[0]),
        schema.height.div_ceil(factors[1]),
    ];
    let bounds = output.envelope;
    let positions: Vec<_> = (0..output.height)
        .flat_map(|y| {
            (0..output.width).map(move |x| {
                super::Coordinate::xy(
                    bounds.min_x
                        + (f64::from(x) + 0.5) / f64::from(output.width)
                            * (bounds.max_x - bounds.min_x),
                    bounds.max_y
                        - (f64::from(y) + 0.5) / f64::from(output.height)
                            * (bounds.max_y - bounds.min_y),
                )
            })
        })
        .collect();
    let mut points = tastegeo_crs::transform_coordinates_for_raster_sampling(
        &positions,
        output.crs,
        schema.crs,
        tastegeo_crs::TransformLimits {
            max_coordinates: positions.len(),
        },
    )
    .map_err(|_| WmsError::InvalidLayerInput)?;
    let bounds = schema.envelope;
    for point in &mut points {
        let x =
            ((point.x - bounds.min_x) / (bounds.max_x - bounds.min_x) * f64::from(size[0])) as f32;
        let y =
            ((bounds.max_y - point.y) / (bounds.max_y - bounds.min_y) * f64::from(size[1])) as f32;
        // WarpAdapter exposes float grid coordinates shifted by half a pixel.
        // Round in that grid before sampling, not in projected world units.
        let x = ((x - 0.5) + 0.5).floor();
        let y = ((y - 0.5) + 0.5).floor();
        point.x = bounds.min_x
            + (f64::from(x) + 0.5) / f64::from(size[0]) * (bounds.max_x - bounds.min_x);
        point.y = bounds.max_y
            - (f64::from(y) + 0.5) / f64::from(size[1]) * (bounds.max_y - bounds.min_y);
    }
    Ok(points)
}

/// A `GeoTIFF` read selects every nth original cell, while its returned coverage
/// retains the original envelope, including odd image dimensions. Crop in that
/// logical grid, then reproject exactly; approximating the coordinate transform
/// before selecting cells changes the nearest-neighbour result.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(super) fn decimated_window(
    window: &RasterQuery,
    output: &RasterQuery,
    schema: &CoverageSchema,
) -> Result<(RasterQuery, RasterQuery), WmsError> {
    let factors = world_image::read_factors(output, schema);
    let size = [
        schema.width.div_ceil(factors[0]),
        schema.height.div_ceil(factors[1]),
    ];
    let bounds = schema.envelope;
    let span = [bounds.max_x - bounds.min_x, bounds.max_y - bounds.min_y];
    let first = [
        cell_boundary((window.envelope.min_x - bounds.min_x) / span[0] * f64::from(size[0]))
            .floor()
            .max(0.0) as u32,
        cell_boundary((bounds.max_y - window.envelope.max_y) / span[1] * f64::from(size[1]))
            .floor()
            .max(0.0) as u32,
    ];
    let last = [
        cell_boundary((window.envelope.max_x - bounds.min_x) / span[0] * f64::from(size[0]))
            .ceil()
            .min(f64::from(size[0])) as u32,
        cell_boundary((bounds.max_y - window.envelope.min_y) / span[1] * f64::from(size[1]))
            .ceil()
            .min(f64::from(size[1])) as u32,
    ];
    let width = last[0]
        .checked_sub(first[0])
        .filter(|size| *size > 0)
        .ok_or(WmsError::InvalidLayerInput)?;
    let height = last[1]
        .checked_sub(first[1])
        .filter(|size| *size > 0)
        .ok_or(WmsError::InvalidLayerInput)?;
    let envelope = |cell: [f64; 2]| {
        super::Envelope::new(
            bounds.min_x + f64::from(first[0]) * cell[0],
            bounds.max_y - f64::from(last[1]) * cell[1],
            bounds.min_x + f64::from(last[0]) * cell[0],
            bounds.max_y - f64::from(first[1]) * cell[1],
        )
    };
    let logical_cell = [span[0] / f64::from(size[0]), span[1] / f64::from(size[1])];
    let disk_cell = [
        span[0] / f64::from(schema.width) * f64::from(factors[0]),
        span[1] / f64::from(schema.height) * f64::from(factors[1]),
    ];
    let read = RasterQuery {
        envelope: envelope(disk_cell),
        width,
        height,
        resampling: ResamplingMethod::NearestGrid,
        ..window.clone()
    };
    let sampled = RasterQuery {
        envelope: envelope(logical_cell),
        width,
        height,
        resampling: ResamplingMethod::Nearest,
        ..window.clone()
    };
    Ok((read, sampled))
}

// Source windows are already aligned to integer cell edges. Reversing their
// world-coordinate affine transform can put an edge a few ULPs below/above
// that integer; flooring/ceiling it again must not enlarge the crop by a cell.
fn cell_boundary(value: f64) -> f64 {
    let integer = value.round();
    if (value - integer).abs() <= value.abs().max(1.0) * f64::EPSILON * 32.0 {
        integer
    } else {
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tastegeo_crs::CrsId;
    use tastegeo_geometry::Envelope;

    #[test]
    fn cropped_dem_uses_the_reference_bounded_affine_cells() {
        let schema = CoverageSchema {
            name: "dem".into(),
            crs: CrsId::Epsg(26713),
            envelope: Envelope::new(589_980.0, 4_913_700.0, 609_000.0, 4_928_010.0),
            width: 634,
            height: 477,
            bands: vec![tastegeo_datastore_api::RasterBand {
                name: "gray".into(),
                data_type: tastegeo_datastore_api::RasterDataType::UInt8,
                no_data: None,
            }],
        };
        let output = RasterQuery {
            coverage_name: "dem".into(),
            crs: CrsId::Epsg(3857),
            envelope: Envelope::new(
                -11_556_150.601_871_373,
                5_528_031.289_100_731,
                -11_542_698.775_520_58,
                5_538_275.166_314_595,
            ),
            width: 320,
            height: 240,
            bands: vec![0],
            resampling: ResamplingMethod::Nearest,
        };
        let window = RasterQuery {
            envelope: Envelope::new(594_030.0, 4_916_490.0, 605_010.0, 4_925_190.0),
            crs: schema.crs,
            width: 366,
            height: 290,
            ..output.clone()
        };
        let points = window_coordinates(&output, &schema, &window, None).unwrap();
        for (x, y, column, row) in [
            (0, 0, 155, 120),
            (319, 0, 474, 115),
            (0, 239, 159, 362),
            (319, 239, 478, 357),
            (160, 120, 317, 239),
        ] {
            let p = points[y * 320 + x];
            assert!(
                ((p.x - 589_980.0) / 30.0 - (f64::from(column) + 0.5)).abs() < 1e-7,
                "{x},{y}: {p:?}"
            );
            assert!(
                ((4_928_010.0 - p.y) / 30.0 - (f64::from(row) + 0.5)).abs() < 1e-7,
                "{x},{y}: {p:?}"
            );
        }
    }

    #[test]
    fn projected_nearest_cells_match_geotools_warp_adapter_float_coordinates() {
        let schema = CoverageSchema {
            name: "dem".into(),
            crs: CrsId::Epsg(26713),
            envelope: Envelope::new(589_980.0, 4_913_700.0, 609_000.0, 4_928_010.0),
            width: 634,
            height: 477,
            bands: Vec::new(),
        };
        let output = RasterQuery {
            coverage_name: "dem".into(),
            crs: CrsId::Epsg(3857),
            envelope: Envelope::new(
                -11_562_876.515_046_77,
                5_522_909.350_493_8,
                -11_535_972.862_345_183,
                5_543_397.104_921_527,
            ),
            width: 320,
            height: 240,
            bands: Vec::new(),
            resampling: ResamplingMethod::Nearest,
        };
        let points = coordinates(&output, &schema).unwrap();
        for (x, y, column, row) in [
            (34, 51, 62, 102),
            (103, 51, 200, 100),
            (246, 65, 488, 124),
            (165, 174, 328, 348),
        ] {
            let point = points[y * 320 + x];
            let column_center = (point.x - schema.envelope.min_x)
                / (schema.envelope.max_x - schema.envelope.min_x)
                * 317.0;
            let row_center = (schema.envelope.max_y - point.y)
                / (schema.envelope.max_y - schema.envelope.min_y)
                * 239.0;
            assert!((column_center - (f64::from(column) / 2.0 + 0.5)).abs() < 1e-8);
            assert!(
                (row_center - (f64::from(row) / 2.0 + 0.5)).abs() < 1e-8,
                "{x},{y}: actual={row_center}, expected={row}"
            );
        }
    }

    #[test]
    fn projected_image_reads_use_exact_two_dimensional_mapping() {
        let schema = CoverageSchema {
            name: "projected-image".into(),
            crs: CrsId::Epsg(32633),
            envelope: Envelope::new(
                347_649.930_868_591_07,
                5_176_214.082_539_256,
                370_725.976_428_591,
                5_196_961.352_859_256,
            ),
            width: 545,
            height: 490,
            bands: Vec::new(),
        };
        let output = RasterQuery {
            coverage_name: schema.name.clone(),
            crs: CrsId::Epsg(3857),
            envelope: Envelope::new(
                1_447_091.800_891_687_4,
                5_896_832.786_388_45,
                1_481_460.111_823_500_8,
                5_927_982.145_926_879,
            ),
            width: 320,
            height: 240,
            bands: Vec::new(),
            resampling: ResamplingMethod::Nearest,
        };
        assert_eq!(world_image::read_factors(&output, &schema), [2, 2]);
        let points = coordinates(&output, &schema).unwrap();
        for (x, y, column, row) in [
            (30, 15, 52, 20),
            (90, 60, 154, 116),
            (160, 120, 272, 246),
            (240, 185, 408, 384),
            (300, 225, 512, 470),
        ] {
            let point = points[y * 320 + x];
            let col = (point.x - schema.envelope.min_x)
                / (schema.envelope.max_x - schema.envelope.min_x)
                * 273.0;
            let row_center = (schema.envelope.max_y - point.y)
                / (schema.envelope.max_y - schema.envelope.min_y)
                * 245.0;
            assert!((col - (f64::from(column) / 2.0 + 0.5)).abs() < 1e-8);
            assert!((row_center - (f64::from(row) / 2.0 + 0.5)).abs() < 1e-8);
        }
    }

    #[test]
    fn odd_dimensions_keep_disk_stride_and_rescale_the_logical_envelope() {
        let schema = CoverageSchema {
            name: "odd".into(),
            crs: CrsId::Epsg(4326),
            envelope: Envelope::new(0.0, 0.0, 10.0, 6.0),
            width: 5,
            height: 3,
            bands: Vec::new(),
        };
        let output = RasterQuery {
            coverage_name: "odd".into(),
            crs: schema.crs,
            envelope: schema.envelope,
            width: 3,
            height: 2,
            bands: Vec::new(),
            resampling: ResamplingMethod::Nearest,
        };
        let window = RasterQuery {
            width: 5,
            height: 3,
            ..output.clone()
        };
        let (read, sampled) = decimated_window(&window, &output, &schema).unwrap();
        assert_eq!((read.width, read.height), (3, 2));
        assert_eq!(read.envelope, Envelope::new(0.0, -2.0, 12.0, 6.0));
        assert_eq!(sampled.envelope, schema.envelope);
        let cropped = RasterQuery {
            envelope: Envelope::new(4.0, 0.0, 8.0, 4.0),
            width: 2,
            height: 2,
            ..window
        };
        let (read, sampled) = decimated_window(&cropped, &output, &schema).unwrap();
        assert!(read.width <= 3 && read.height <= 2);
        assert!(sampled.envelope.min_x <= cropped.envelope.min_x);
        assert!(sampled.envelope.max_x >= cropped.envelope.max_x);
    }
}
