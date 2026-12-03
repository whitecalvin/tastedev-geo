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
}
