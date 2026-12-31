//! Maps that left features of a layer out, for the server log and the layer statistics. Also
//! counts maps drawn into cached tiles, whose requests answer like any other.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use tastegeo_observability::{LogLevel, RingLog};

/// A layer is logged again after this long, with the maps since.
const LOG_INTERVAL: Duration = Duration::from_mins(10);

#[derive(Default)]
struct Count {
    maps: u64,
    logged: u64,
    logged_at: Option<Instant>,
}

pub(super) static MAPS: IncompleteMaps = IncompleteMaps(Mutex::new(BTreeMap::new()));

pub(super) struct IncompleteMaps(Mutex<BTreeMap<String, Count>>);

impl IncompleteMaps {
    pub(super) fn record(&self, layers: Vec<String>) {
        if layers.is_empty() {
            return;
        }
        let mut maps = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        for layer in layers {
            maps.entry(layer).or_default().maps += 1;
        }
    }

    /// Maps with features left out since the server started, by layer.
    pub(super) fn counts(&self) -> BTreeMap<String, u64> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .map(|(layer, count)| (layer.clone(), count.maps))
            .collect()
    }

    pub(super) fn log_new(&self, log: &RingLog) {
        let mut maps = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        for (layer, count) in &mut *maps {
            if count.maps == count.logged
                || count
                    .logged_at
                    .is_some_and(|at| at.elapsed() < LOG_INTERVAL)
            {
                continue;
            }
            log.server(
                LogLevel::Warn,
                format!(
                    "{} map(s) of {layer} left features out (too many for one map); \
                 show the layer at larger scales only or simplify its data",
                    count.maps - count.logged
                ),
            );
            count.logged = count.maps;
            count.logged_at = Some(Instant::now());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logs_a_layer_once_per_interval() {
        let log = RingLog::new(10, false);
        let maps = IncompleteMaps(Mutex::default());
        maps.record(vec!["incomplete:a".to_owned()]);
        maps.record(vec!["incomplete:a".to_owned()]);
        maps.log_new(&log);
        maps.record(vec!["incomplete:a".to_owned()]);
        maps.log_new(&log);
        assert_eq!(maps.counts()["incomplete:a"], 3);
        let page = log.query(&tastegeo_observability::LogQuery {
            limit: 10,
            text: Some("incomplete:a".to_owned()),
            ..tastegeo_observability::LogQuery::default()
        });
        assert_eq!(page.entries.len(), 1);
        assert!(page.entries[0].message.starts_with("2 map(s) of"));
    }

    /// A layer drawn three features at a time looks like one drawn at once; a reader that gives
    /// up part way still leaves a map and names the layer.
    #[tokio::test]
    async fn draws_large_layers_in_batches() {
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packaging/sample-data");
        let imported = tastegeo_catalog::import_geoserver_data_dir(&root, 1024 * 1024).unwrap();
        let assembly = crate::assemble_vector_stores(&imported.catalog)
            .await
            .unwrap();
        let catalog = crate::active_catalog(&imported.catalog, &assembly).unwrap();
        let limits = crate::OwsBootstrapLimits::default();
        for (layers, bbox) in [
            ("topp:states", "-130,24,-66,50"),
            (
                "tiger:tiger_roads,tiger:poly_landmarks,tiger:poi",
                "-74.03,40.68,-73.9,40.89",
            ),
            ("ne:countries,topp:states", "-180,-90,180,90"),
        ] {
            let query = format!(
                "SERVICE=WMS&REQUEST=GetMap&VERSION=1.1.1&LAYERS={layers}&STYLES=&SRS=EPSG:4326&BBOX={bbox}&WIDTH=300&HEIGHT=200&FORMAT=image/png"
            );
            let request =
                tastegeo_ogc_common::RequestContext::from_query("batches".into(), query.as_bytes())
                    .unwrap();
            let plan = tastegeo_wms::plan_get_map(&request, &catalog, limits.map).unwrap();
            let draw = async |batch: usize, readable: u64| {
                tastegeo_wms::execute_get_map_from_store_registries(
                    &plan,
                    &catalog,
                    &assembly.vector_stores,
                    &assembly.raster_stores,
                    &tastegeo_datastore_api::QueryContext::new("batches", readable),
                    tastegeo_wms::MapExecutionLimits {
                        max_features_per_layer: batch,
                        ..limits.map_execution
                    },
                )
                .await
                .unwrap()
            };
            let (whole, left_out) = draw(100_000, 100_000).await;
            assert_eq!(left_out, Vec::<String>::new());
            let (batched, left_out) = draw(3, 100_000).await;
            assert_eq!(left_out, Vec::<String>::new());
            assert_eq!(batched.body, whole.body, "{layers}");
            let (partial, left_out) = draw(3, 4).await;
            assert_ne!(partial.body, whole.body);
            assert!(!left_out.is_empty(), "{layers}");
        }
    }

    /// Heat maps and stacked points count every feature, however few are read at a time, and the
    /// file readers' hints for small features leave them alone.
    #[tokio::test]
    async fn gathers_transformed_layers_in_batches() {
        const HEAT: &str = r##"<StyledLayerDescriptor xmlns:ogc="http://www.opengis.net/ogc"><NamedLayer><UserStyle><FeatureTypeStyle>
<Transformation><ogc:Function name="vec:Heatmap"><ogc:Function name="parameter"><ogc:Literal>data</ogc:Literal></ogc:Function></ogc:Function></Transformation>
<Rule><RasterSymbolizer><ColorMap type="ramp"><ColorMapEntry color="#FFFFFF" quantity="0" opacity="0"/><ColorMapEntry color="#FF0000" quantity="1" opacity="1"/></ColorMap></RasterSymbolizer></Rule>
</FeatureTypeStyle></UserStyle></NamedLayer></StyledLayerDescriptor>"##;
        const STACK: &str = r#"<StyledLayerDescriptor xmlns:ogc="http://www.opengis.net/ogc"><NamedLayer><UserStyle><FeatureTypeStyle>
<Transformation><ogc:Function name="vec:PointStacker"><ogc:Function name="parameter"><ogc:Literal>data</ogc:Literal></ogc:Function><ogc:Function name="parameter"><ogc:Literal>cellSize</ogc:Literal><ogc:Literal>1000</ogc:Literal></ogc:Function></ogc:Function></Transformation>
<Rule><ogc:Filter><ogc:PropertyIsGreaterThan><ogc:PropertyName>count</ogc:PropertyName><ogc:Literal>1</ogc:Literal></ogc:PropertyIsGreaterThan></ogc:Filter><PointSymbolizer><Graphic><Mark><WellKnownName>square</WellKnownName><Fill><CssParameter name="fill">#FF0000</CssParameter></Fill></Mark><Size>40</Size></Graphic></PointSymbolizer></Rule>
</FeatureTypeStyle></UserStyle></NamedLayer></StyledLayerDescriptor>"#;
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packaging/sample-data");
        let imported = tastegeo_catalog::import_geoserver_data_dir(&root, 1024 * 1024).unwrap();
        let assembly = crate::assemble_vector_stores(&imported.catalog)
            .await
            .unwrap();
        let limits = crate::OwsBootstrapLimits::default();
        let map = "SERVICE=WMS&VERSION=1.1.1&LAYERS=sf:bugsites&STYLES=&SRS=EPSG:26713&BBOX=585000,4910000,615000,4930000&WIDTH=60&HEIGHT=40&FORMAT=image/png";
        for (name, sld) in [("heat", HEAT), ("stack", STACK)] {
            let mut catalog = crate::active_catalog(&imported.catalog, &assembly).unwrap();
            let style = catalog.layers["sf:bugsites"].default_style.clone().unwrap();
            sld.clone_into(&mut catalog.styles.get_mut(&style).unwrap().source);
            let request = |query: String| {
                tastegeo_ogc_common::RequestContext::from_query("gather".into(), query.as_bytes())
                    .unwrap()
            };
            let plan = tastegeo_wms::plan_get_map(
                &request(format!("{map}&REQUEST=GetMap")),
                &catalog,
                limits.map,
            )
            .unwrap();
            let draw = async |batch: usize, readable: u64| {
                tastegeo_wms::execute_get_map_from_store_registries(
                    &plan,
                    &catalog,
                    &assembly.vector_stores,
                    &assembly.raster_stores,
                    &tastegeo_datastore_api::QueryContext::new("gather", readable),
                    tastegeo_wms::MapExecutionLimits {
                        max_features_per_layer: batch,
                        ..limits.map_execution
                    },
                )
                .await
                .unwrap()
            };
            let (whole, left_out) = draw(100_000, 100_000).await;
            assert_eq!(left_out, Vec::<String>::new());
            let mut png = png::Decoder::new(std::io::Cursor::new(&whole.body))
                .read_info()
                .unwrap();
            let mut pixels = vec![0; png.output_buffer_size()];
            png.next_frame(&mut pixels).unwrap();
            assert!(
                pixels.iter().any(|byte| *byte != pixels[0]),
                "{name}: a blank map"
            );
            let (batched, left_out) = draw(3, 100_000).await;
            assert_eq!(left_out, Vec::<String>::new(), "{name}");
            assert_eq!(batched.body, whole.body, "{name}");
            let (_, left_out) = draw(3, 4).await;
            assert_eq!(left_out, ["sf:bugsites"], "{name}");

            let info = tastegeo_wms::plan_feature_info(
                &request(format!("{map}&REQUEST=GetFeatureInfo&QUERY_LAYERS=sf:bugsites&INFO_FORMAT=application/json&X=20&Y=20&BUFFER=30")),
                &catalog,
                limits.feature_info,
            )
            .unwrap();
            let response = tastegeo_wms::execute_feature_info_from_stores(
                &info,
                &catalog,
                &assembly.vector_stores,
                &tastegeo_datastore_api::QueryContext::new("gather", 100_000),
                tastegeo_wms::FeatureInfoLimits {
                    max_features_per_layer: 3,
                    ..limits.feature_info
                },
            )
            .await
            .unwrap();
            if name == "stack" {
                let info: serde_json::Value = serde_json::from_slice(&response.body).unwrap();
                assert_eq!(info["features"][0]["properties"]["count"], 90, "{info}");
            }
        }
    }

    /// A vector tile holds every feature in it, whatever `max_features` answers other requests;
    /// a reader that gives up part way still leaves a tile and names the layer.
    #[tokio::test]
    async fn fills_vector_tiles_in_batches() {
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packaging/sample-data");
        let imported = tastegeo_catalog::import_geoserver_data_dir(&root, 1024 * 1024).unwrap();
        let assembly = crate::assemble_vector_stores(&imported.catalog)
            .await
            .unwrap();
        let limits = crate::OwsBootstrapLimits::default();
        let layer = "sf:bugsites";
        let summary = tastegeo_wmts::LayerSummary {
            identifier: layer.into(),
            title: layer.into(),
            abstract_text: None,
            default_style: String::new(),
            styles: vec![String::new()],
            queryable: false,
            geographic_bounds: None,
            web_mercator_bounds: None,
            dimensions: Vec::new(),
            vector: true,
            legend_sizes: Vec::new(),
        };
        let request = tastegeo_ogc_common::RequestContext::from_query_with_service_hint(
            "mvt".into(),
            b"SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=sf:bugsites&STYLE=&FORMAT=application%2Fvnd.mapbox-vector-tile&TILEMATRIXSET=EPSG%3A4326&TILEMATRIX=EPSG%3A4326%3A0&TILEROW=0&TILECOL=0",
            Some(tastegeo_ogc_common::Service::Wmts),
        )
        .unwrap();
        let plan = tastegeo_wmts::plan_get_tile(&request, &[summary]).unwrap();
        let draw = async |batch: usize, scan: u64| {
            crate::WmsOwsHandler::new(
                crate::active_catalog(&imported.catalog, &assembly).unwrap(),
                tastegeo_wms::ServiceMetadata {
                    title: String::new(),
                    abstract_text: String::new(),
                    keywords: Vec::new(),
                    contact: None,
                    online_resource: "https://example.invalid/wms".into(),
                    update_sequence: 1,
                },
                None,
                limits.map,
                tastegeo_wms::MapExecutionLimits {
                    max_features_per_layer: batch,
                    ..limits.map_execution
                },
                limits.feature_info,
                limits.legend,
                10,
                limits.max_output_bytes,
            )
            .with_vector_stores(assembly.vector_stores.clone())
            .with_max_scan_features(scan)
            .vector_tile(&plan, "mvt")
            .await
            .unwrap()
        };
        // Every feature has a different `cat`; the tag of a feature is field 2 of the layer.
        let whole = draw(100_000, 100_000).await;
        assert_eq!(draw(7, 100_000).await, whole);
        let features = whole
            .windows(2)
            .filter(|window| window == &[0x18, 0x01])
            .count();
        assert!(features >= 90, "{features} point features");
    }
}
