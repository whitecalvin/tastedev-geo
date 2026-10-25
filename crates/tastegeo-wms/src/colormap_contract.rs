use super::*;
use tastegeo_datastore_api::{RasterBand, RasterChunk, RasterDataType, ResamplingMethod};

fn fixtures() -> serde_json::Value {
    serde_json::from_str(include_str!(
        "../../../resources/guides/raster-colormap-20261024/fixtures/contract.json"
    ))
    .unwrap()
}

#[test]
fn colormap_boundary_samples_match_frozen_geoserver_rgba() {
    let f = fixtures();
    let schema = CoverageSchema {
        name: "fixture".into(),
        crs: CrsId::Epsg(4326),
        envelope: Envelope::new(0.0, 0.0, 16.0, 4.0),
        width: 16,
        height: 4,
        bands: vec![RasterBand {
            name: "GRAY_INDEX".into(),
            data_type: RasterDataType::Float32,
            no_data: Some(-9999.0),
        }],
    };
    let query = RasterQuery {
        coverage_name: schema.name.clone(),
        envelope: schema.envelope,
        crs: schema.crs,
        width: 16,
        height: 4,
        bands: vec![0],
        resampling: ResamplingMethod::Nearest,
    };
    #[allow(clippy::cast_possible_truncation)]
    let row: Vec<u8> = f["values"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|v| (v.as_f64().unwrap() as f32).to_le_bytes())
        .collect();
    let chunks = [RasterChunk {
        x: 0,
        y: 0,
        width: 16,
        height: 4,
        band: 0,
        data_type: RasterDataType::Float32,
        data: row.repeat(4),
    }];
    for entry in f["styles"].as_array().unwrap() {
        let style = tastegeo_style::parse_sld(
            entry["sld"].as_str().unwrap().as_bytes(),
            tastegeo_style::ParseLimits::default(),
        )
        .unwrap();
        let (model, opacity, contrast) =
            raster_symbolizer_model(&style.rules[0].symbolizers[0], &schema, &query).unwrap();
        let image = tastegeo_render::render_raster_chunks_with_contrast(
            &schema, &query, &chunks, &model, opacity, contrast, 1000,
        )
        .unwrap();
        let expected: Vec<u8> = serde_json::from_value(entry["rgba"].clone()).unwrap();
        assert_eq!(image.rgba, expected, "{}", entry["name"]);
        if entry["name"].as_str().unwrap().ends_with("mixed") {
            let sparse = RasterChunk {
                x: 1,
                y: 0,
                width: 1,
                height: 1,
                band: 0,
                data_type: RasterDataType::Float32,
                data: (-9999_f32).to_le_bytes().to_vec(),
            };
            let clipped = tastegeo_render::render_raster_chunks_with_contrast(
                &schema,
                &query,
                &[sparse],
                &model,
                opacity,
                contrast,
                1000,
            )
            .unwrap();
            assert_eq!(&clipped.rgba[..4], &[0, 0, 255, 0], "outside palette color");
            let nodata = if entry["name"] == "cm_values_mixed" {
                [0, 0, 255, 0]
            } else {
                [0; 4]
            };
            assert_eq!(
                &clipped.rgba[4..8],
                &nodata,
                "numeric NoData remains distinct"
            );
        }
    }
}

#[test]
fn colormap_legends_match_frozen_geoserver_pixels() {
    let f = fixtures();
    for case in f["legends"].as_array().unwrap() {
        let query = &case["query"];
        let entry = f["styles"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["name"] == query["STYLE"])
            .unwrap();
        let style = tastegeo_style::parse_sld(
            entry["sld"].as_str().unwrap().as_bytes(),
            tastegeo_style::ParseLimits::default(),
        )
        .unwrap();
        let plan = LegendPlan {
            layer: "sf:fixture".into(),
            style: entry["name"].as_str().unwrap().into(),
            source_styles: vec![],
            format: MapFormat::Png,
            width: query["WIDTH"].as_str().unwrap().parse().unwrap(),
            height: query["HEIGHT"].as_str().unwrap().parse().unwrap(),
            scale: -1.0,
            transparent: query["TRANSPARENT"] == "true",
            rule: None,
        };
        let actual = execute_legend(&plan, &style, super::tests::legend_limits()).unwrap();
        let expected = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../resources/guides/raster-colormap-20261024/fixtures")
                .join(case["file"].as_str().unwrap()),
        )
        .unwrap();
        assert_eq!(decode(&actual.body), decode(&expected), "{}", case["id"]);
    }
}

fn decode(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    let mut decoder = png::Decoder::new(bytes);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut pixels).unwrap();
    pixels.truncate(info.buffer_size());
    // Opaque reference legends can use RGB while Native writes RGBA.
    if info.color_type == png::ColorType::Rgb {
        pixels = pixels
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|c| [c[0], c[1], c[2], 255])
            .collect();
    }
    (info.width, info.height, pixels)
}

#[test]
fn palette_flatten_uses_reference_float_truncation() {
    let mut image = tastegeo_render::RasterImage {
        width: 3,
        height: 1,
        rgba: vec![0, 255, 0, 128, 0, 0, 255, 0, 255, 255, 255, 191],
    };
    flatten_palette(&mut image, [255; 3]);
    assert_eq!(
        image.rgba,
        [126, 255, 126, 255, 255, 255, 255, 255, 255, 255, 255, 255]
    );
}
