#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;
use tastegeo_server::{
    CatalogCounts, DurableRestStateStore, OwsBootstrapLimits, bootstrap_ows_from_data_dir,
};

#[derive(Serialize)]
struct DiagnosticReport {
    schema_version: u8,
    source: CatalogCounts,
    active: CatalogCounts,
    source_store_kinds: BTreeMap<&'static str, usize>,
    active_store_kinds: BTreeMap<&'static str, usize>,
    source_resource_metadata: usize,
    active_resource_metadata: usize,
    source_layer_style_sets: usize,
    active_layer_style_sets: usize,
    source_alternate_style_references: usize,
    active_alternate_style_references: usize,
    catalog_issue_codes: BTreeMap<String, usize>,
    store_issue_codes: BTreeMap<&'static str, usize>,
    store_issue_kind_codes: BTreeMap<String, usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    durable: Option<DurableDiagnostic>,
}

#[derive(Serialize)]
struct DurableDiagnostic {
    present: bool,
    used_backup: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    catalog: Option<CatalogCounts>,
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let root = std::env::var_os("GEOSERVER_DATA_DIR")
        .ok_or_else(|| std::io::Error::other("GEOSERVER_DATA_DIR is required"))?;
    let imported = tastegeo_catalog::import_geoserver_data_dir(Path::new(&root), 8 * 1024 * 1024)
        .map_err(|error| {
        std::io::Error::other(format!("catalog diagnostics failed: {error}"))
    })?;
    let bootstrap = bootstrap_ows_from_data_dir(
        Path::new(&root),
        "http://127.0.0.1/ows".to_owned(),
        8 * 1024 * 1024,
        OwsBootstrapLimits::default(),
    )
    .await
    .map_err(|error| std::io::Error::other(format!("catalog diagnostics failed: {error}")))?;
    let mut catalog_issue_codes = BTreeMap::new();
    for issue in bootstrap.catalog_issues {
        *catalog_issue_codes.entry(issue.code).or_insert(0) += 1;
    }
    let mut store_issue_codes = BTreeMap::new();
    let mut store_issue_kind_codes = BTreeMap::new();
    for issue in &bootstrap.store_issues {
        *store_issue_codes.entry(issue.code).or_insert(0) += 1;
        let kind = imported
            .catalog
            .stores
            .get(&issue.store)
            .map_or("unknown", |store| store_kind(store.kind));
        *store_issue_kind_codes
            .entry(format!("{kind}:{}", issue.code))
            .or_insert(0) += 1;
    }
    let report = DiagnosticReport {
        schema_version: 1,
        source: bootstrap.source_counts,
        active: bootstrap.active_counts,
        source_store_kinds: store_kind_counts(&imported.catalog),
        active_store_kinds: store_kind_counts(&bootstrap.catalog),
        source_resource_metadata: imported.catalog.resource_metadata.len(),
        active_resource_metadata: bootstrap.catalog.resource_metadata.len(),
        source_layer_style_sets: imported.catalog.layer_styles.len(),
        active_layer_style_sets: bootstrap.catalog.layer_styles.len(),
        source_alternate_style_references: alternate_style_references(&imported.catalog),
        active_alternate_style_references: alternate_style_references(&bootstrap.catalog),
        catalog_issue_codes,
        store_issue_codes,
        store_issue_kind_codes,
        durable: durable_diagnostic(Path::new(&root))?,
    };
    let body = serde_json::to_string(&report)
        .map_err(|_| std::io::Error::other("diagnostic serialization failed"))?;
    println!("{body}");
    Ok(())
}

fn alternate_style_references(catalog: &tastegeo_catalog::Catalog) -> usize {
    catalog.layer_styles.values().map(Vec::len).sum()
}

fn store_kind(kind: tastegeo_catalog::StoreKind) -> &'static str {
    match kind {
        tastegeo_catalog::StoreKind::Vector => "vector",
        tastegeo_catalog::StoreKind::Raster => "raster",
    }
}

fn store_kind_counts(catalog: &tastegeo_catalog::Catalog) -> BTreeMap<&'static str, usize> {
    let mut counts = BTreeMap::new();
    for store in catalog.stores.values() {
        *counts.entry(store_kind(store.kind)).or_insert(0) += 1;
    }
    counts
}

fn durable_diagnostic(data_dir: &Path) -> std::io::Result<Option<DurableDiagnostic>> {
    durable_diagnostic_at(
        data_dir,
        std::env::var_os("GEOSERVER_RS_STATE_PATH").map(Into::into),
    )
}

fn durable_diagnostic_at(
    data_dir: &Path,
    path: Option<std::path::PathBuf>,
) -> std::io::Result<Option<DurableDiagnostic>> {
    let Some(path) = path else {
        return Ok(None);
    };
    let recovery = DurableRestStateStore::new(path, data_dir, 16 * 1024 * 1024)
        .and_then(|store| store.load_recovering())
        .map_err(|_| std::io::Error::other("durable state diagnostics failed"))?;
    Ok(Some(DurableDiagnostic {
        present: recovery.state.is_some(),
        used_backup: recovery.used_backup,
        catalog: recovery
            .state
            .as_ref()
            .map(|state| CatalogCounts::from_catalog(&state.catalog)),
    }))
}

#[cfg(test)]
mod tests {
    use super::{durable_diagnostic_at, store_kind_counts};

    #[test]
    fn durable_diagnostics_report_only_presence_backup_and_counts() {
        let data_dir = tempfile::tempdir().unwrap();
        let state_dir = tempfile::tempdir().unwrap();
        let path = state_dir.path().join("runtime.json");
        let store =
            tastegeo_server::DurableRestStateStore::new(path.clone(), data_dir.path(), 1024 * 1024)
                .unwrap();
        let first = tastegeo_server::DurableRestState::new(tastegeo_catalog::Catalog::default());
        store.save(&first).unwrap();
        let report = durable_diagnostic_at(data_dir.path(), Some(path.clone()))
            .unwrap()
            .unwrap();
        assert!(report.present);
        assert!(!report.used_backup);
        assert_eq!(report.catalog.unwrap().workspaces, 0);

        let mut second = first;
        second.catalog.workspaces.insert(
            "demo".to_owned(),
            tastegeo_catalog::Workspace {
                name: "demo".to_owned(),
            },
        );
        store.save(&second).unwrap();
        std::fs::write(&path, b"{").unwrap();
        let report = durable_diagnostic_at(data_dir.path(), Some(path))
            .unwrap()
            .unwrap();
        assert!(report.present);
        assert!(report.used_backup);
        assert_eq!(report.catalog.unwrap().workspaces, 0);
    }

    #[test]
    fn store_kind_diagnostics_expose_only_aggregate_counts() {
        let mut catalog = tastegeo_catalog::Catalog::default();
        catalog.stores.insert(
            "demo:vector".to_owned(),
            tastegeo_catalog::Store {
                name: "demo:vector".to_owned(),
                workspace: "demo".to_owned(),
                endpoint: tastegeo_catalog::StoreEndpoint::File {
                    root: "opaque".to_owned(),
                },
                kind: tastegeo_catalog::StoreKind::Vector,
                native_schema: None,
                expose_primary_keys: None,
            },
        );
        catalog.stores.insert(
            "demo:raster".to_owned(),
            tastegeo_catalog::Store {
                name: "demo:raster".to_owned(),
                workspace: "demo".to_owned(),
                endpoint: tastegeo_catalog::StoreEndpoint::File {
                    root: "opaque".to_owned(),
                },
                kind: tastegeo_catalog::StoreKind::Raster,
                native_schema: None,
                expose_primary_keys: None,
            },
        );
        let counts = store_kind_counts(&catalog);
        assert_eq!(counts.get("vector"), Some(&1));
        assert_eq!(counts.get("raster"), Some(&1));
    }
}
