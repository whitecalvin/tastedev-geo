//! Tiles that a WFS edit or a truncate request made stale.
//!
//! An edit clears the tiles that show its geometries before and after, of the layer and of the
//! layer groups with it. Servers of a cluster each keep their own tiles, so what one of them clears
//! is written to `<state file>.tiles` and repeated by the others when they check the shared state.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError};

use tastegeo_crs::CrsId;
use tastegeo_geometry::Envelope;
use tastegeo_tile_cache::{CacheError, ClearedLayer, FileTileCache, LayerPolicy, TileArea};
use tastegeo_wmts::{MatrixSet, TileBounds};

use super::{AppState, DurableRestStateError, DurableRestStateStore, StateLock};

/// Areas kept per layer. A server that missed more of them clears the whole layer.
const KEPT_AREAS: usize = 64;

/// Clears the tiles of `layer` that show `areas` (west, south, east, north in degrees).
fn clear_areas(
    cache: &FileTileCache,
    grids: &[MatrixSet],
    layer: &str,
    areas: &[[f64; 4]],
) -> Result<(), CacheError> {
    let mut tiles = Vec::new();
    for [min_x, min_y, max_x, max_y] in areas.iter().copied() {
        let bounds = TileBounds {
            min_x,
            min_y,
            max_x,
            max_y,
        };
        for grid in grids {
            // Outside the CRS of the grid there is nothing to compare with.
            let Some(levels) = tastegeo_wmts::tiles_showing(grid, bounds) else {
                return cache.invalidate_layer(layer);
            };
            tiles.extend(levels.iter().map(|range| TileArea {
                matrix_set: grid.cache_key(),
                level: range.level,
                rows: (range.min_row, range.max_row),
                columns: (range.min_column, range.max_column),
            }));
        }
    }
    cache.invalidate_areas(layer, &tiles)
}

/// What the WFS clears after a transaction.
pub(super) struct TileEdits {
    cache: Arc<FileTileCache>,
    grids: Vec<MatrixSet>,
    /// Feature type → the layers and layer groups that show it.
    shown_by: BTreeMap<String, BTreeSet<String>>,
}

impl TileEdits {
    pub(super) fn new(catalog: &tastegeo_catalog::Catalog, cache: Arc<FileTileCache>) -> Self {
        let mut shown_by = BTreeMap::<String, BTreeSet<String>>::new();
        for (name, layer) in &catalog.layers {
            let names = shown_by.entry(layer.resource.clone()).or_default();
            names.insert(name.clone());
            names.extend(
                catalog
                    .layer_groups
                    .iter()
                    .filter(|(_, group)| group.layers.contains(name))
                    .map(|(group, _)| group.clone()),
            );
        }
        Self {
            cache,
            grids: super::catalog_matrix_sets(catalog),
            shown_by,
        }
    }

    /// Clears after an edit of `types`, each with the extent it changed and its CRS, or all tiles
    /// of the type when the extent is not known. The edit is committed, so a failure is only told.
    pub(super) async fn clear(
        self: &Arc<Self>,
        types: Vec<(String, Option<(Envelope, CrsId)>)>,
    ) -> Result<(), CacheError> {
        let edits = self.clone();
        tokio::task::spawn_blocking(move || {
            let mut result = Ok(());
            for (type_name, extent) in types {
                let area = extent.and_then(|(extent, crs)| {
                    let area =
                        tastegeo_wms::transform_query_envelope(extent, crs, CrsId::Epsg(4326))
                            .ok()?;
                    Some([area.min_x, area.min_y, area.max_x, area.max_y])
                        .filter(|area| area.iter().all(|value| value.is_finite()))
                });
                for layer in edits.shown_by.get(&type_name).into_iter().flatten() {
                    let cleared = match area {
                        Some(area) => clear_areas(&edits.cache, &edits.grids, layer, &[area]),
                        None => edits.cache.invalidate_layer(layer),
                    };
                    edits.cache.note_cleared(layer, area);
                    result = result.and(cleared);
                }
            }
            result
        })
        .await
        .unwrap_or(Err(CacheError::Unavailable))
    }
}

#[derive(Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct SharedTiles {
    layers: BTreeMap<String, SharedLayer>,
    /// Expiry seconds and quota bytes set on any server.
    policies: BTreeMap<String, (u64, u64)>,
}

#[derive(Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
struct SharedLayer {
    /// Number of the last clearing.
    last: u64,
    /// The last clearings; without an area the whole layer was cleared.
    areas: Vec<(u64, Option<[f64; 4]>)>,
}

impl SharedLayer {
    fn push(&mut self, area: Option<[f64; 4]>) {
        self.last += 1;
        if area.is_none() {
            self.areas.clear();
        }
        self.areas.push((self.last, area));
        if self.areas.len() > KEPT_AREAS {
            self.areas.remove(0);
        }
    }

    /// The areas cleared after `seen`; `None` for the whole layer.
    fn since(&self, seen: u64) -> Option<Vec<[f64; 4]>> {
        // Numbers of an earlier file say nothing about this one.
        let missed = self.last.checked_sub(seen)?;
        let areas = self
            .areas
            .iter()
            .filter(|(number, _)| *number > seen)
            .map(|(_, area)| *area)
            .collect::<Option<Vec<_>>>()?;
        (u64::try_from(areas.len()).ok() == Some(missed)).then_some(areas)
    }
}

/// What this server has applied of the shared file, kept beside its tiles across restarts.
#[derive(Debug, Default)]
pub(super) struct SeenTiles {
    loaded: bool,
    /// First line of the shared file: changes with every write.
    stamp: String,
    layers: BTreeMap<String, u64>,
}

const SEEN_FILE: &str = "cluster-tiles.json";

fn shared_path(store: &DurableRestStateStore, suffix: &str) -> PathBuf {
    let mut path = store.path().as_os_str().to_os_string();
    path.push(suffix);
    path.into()
}

fn read_stamp(path: &Path) -> Option<String> {
    let mut stamp = String::new();
    BufReader::new(std::fs::File::open(path).ok()?)
        .read_line(&mut stamp)
        .ok()?;
    Some(stamp)
}

/// The stamp and document of the shared file. An unreadable file counts as empty: numbers then
/// start again, and every server clears the layers they name.
fn read_shared(path: &Path) -> (String, SharedTiles) {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let (stamp, document) = text.split_once('\n').unwrap_or_default();
    (
        format!("{stamp}\n"),
        serde_json::from_str(document).unwrap_or_default(),
    )
}

/// Shares what this server cleared and repeats what the others did. `policy` was just set here.
pub(super) fn exchange(
    state: &AppState,
    policy: Option<(&str, LayerPolicy)>,
) -> Result<(), DurableRestStateError> {
    let (Some(cluster), Some(cache), Some(store)) = (
        state.cluster.as_ref(),
        state.tile_cache_metrics.as_ref(),
        state
            .rest_catalog
            .as_ref()
            .and_then(|runtime| runtime.durable_store()),
    ) else {
        return Ok(());
    };
    let seen_path = state
        .seeds
        .journal
        .as_ref()
        .map(|journal| journal.with_file_name(SEEN_FILE));
    let mut seen = cluster.tiles.lock().unwrap_or_else(PoisonError::into_inner);
    if !seen.loaded {
        seen.layers = seen_path
            .as_ref()
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        seen.loaded = true;
    }
    let path = shared_path(store, ".tiles");
    let cleared = cache.take_cleared();
    if cleared.is_empty() && policy.is_none() {
        match read_stamp(&path) {
            None => return Ok(()),
            Some(stamp) if stamp == seen.stamp => return Ok(()),
            Some(_) => {}
        }
    }
    let keep = |cleared: Vec<ClearedLayer>| {
        for (layer, area) in cleared {
            cache.note_cleared(&layer, area);
        }
    };
    let writing = !cleared.is_empty() || policy.is_some();
    let lock = if writing {
        match StateLock::acquire(shared_path(store, ".tiles.lock")) {
            Ok(lock) => Some(lock),
            Err(error) => {
                keep(cleared);
                return Err(error);
            }
        }
    } else {
        None
    };
    let (mut stamp, mut shared) = read_shared(&path);
    let applied = apply(state, cache, &shared, &mut seen.layers);
    if writing && applied.is_ok() {
        for (layer, area) in &cleared {
            let entry = shared.layers.entry(layer.clone()).or_default();
            entry.push(*area);
            seen.layers.insert(layer.clone(), entry.last);
        }
        if let Some((layer, policy)) = policy {
            shared
                .policies
                .insert(layer.to_owned(), (policy.expire_seconds, policy.max_bytes));
        }
        stamp = format!("{}\n", uuid::Uuid::new_v4());
        let written = serde_json::to_string(&shared)
            .map_err(|_| DurableRestStateError::Serialization)
            .and_then(|document| {
                super::atomic_state_replace(&path, format!("{stamp}{document}").as_bytes())
            });
        if let Err(error) = written {
            keep(cleared);
            return Err(error);
        }
    } else if applied.is_err() {
        // Tried again at the next check.
        keep(cleared);
        return Err(DurableRestStateError::Io);
    }
    drop(lock);
    seen.stamp = stamp;
    if let Some(path) = seen_path {
        let bytes =
            serde_json::to_vec(&seen.layers).map_err(|_| DurableRestStateError::Serialization)?;
        super::atomic_state_replace(&path, &bytes)?;
    }
    Ok(())
}

fn apply(
    state: &AppState,
    cache: &FileTileCache,
    shared: &SharedTiles,
    seen: &mut BTreeMap<String, u64>,
) -> Result<(), CacheError> {
    let grids = super::gwc_matrix_sets(state);
    for (layer, entry) in &shared.layers {
        let done = seen.get(layer).copied().unwrap_or(0);
        if entry.last == done {
            continue;
        }
        match entry.since(done) {
            Some(areas) => clear_areas(cache, &grids, layer, &areas)?,
            None => cache.invalidate_layer(layer)?,
        }
        seen.insert(layer.clone(), entry.last);
    }
    seen.retain(|layer, _| shared.layers.contains_key(layer));
    for (layer, (expire_seconds, max_bytes)) in &shared.policies {
        let policy = LayerPolicy {
            expire_seconds: *expire_seconds,
            max_bytes: *max_bytes,
        };
        if cache.layer_policy(layer) != policy {
            cache.set_layer_policy(layer, policy)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_repeats_the_areas_it_missed_or_the_whole_layer() {
        let mut layer = SharedLayer::default();
        let area = [1.0, 2.0, 3.0, 4.0];
        layer.push(Some(area));
        layer.push(Some(area));
        assert_eq!(layer.since(0).unwrap().len(), 2);
        assert_eq!(layer.since(1).unwrap().len(), 1);
        assert_eq!(layer.since(2).unwrap().len(), 0);
        // The numbers started again in a new file.
        assert_eq!(layer.since(9), None);
        layer.push(None);
        assert_eq!(layer.since(1), None);
        layer.push(Some(area));
        assert_eq!(layer.since(3).unwrap().len(), 1);
        assert_eq!(layer.since(2), None);
        for _ in 0..KEPT_AREAS {
            layer.push(Some(area));
        }
        assert_eq!(layer.since(4).unwrap().len(), KEPT_AREAS);
        assert_eq!(layer.since(3), None);
    }
}
