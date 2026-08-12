#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;
use server::{
    CatalogCounts, DurableRestStateStore, OwsBootstrapLimits, bootstrap_ows_from_data_dir,
};

#[derive(Serialize)]
struct DiagnosticReport {
    schema_version: u8,
    source: CatalogCounts,
    active: CatalogCounts,
    catalog_issue_codes: BTreeMap<String, usize>,
    store_issue_codes: BTreeMap<&'static str, usize>,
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
    let bootstrap = bootstrap_ows_from_data_dir(
        Path::new(&root),
        "http://127.0.0.1/ows".to_owned(),
        8 * 1024 * 1024,
        OwsBootstrapLimits::default(),
    )
    .await
    .map_err(|_| std::io::Error::other("catalog diagnostics failed"))?;
    let mut catalog_issue_codes = BTreeMap::new();
    for issue in bootstrap.catalog_issues {
        *catalog_issue_codes.entry(issue.code).or_insert(0) += 1;
    }
    let mut store_issue_codes = BTreeMap::new();
    for issue in bootstrap.store_issues {
        *store_issue_codes.entry(issue.code).or_insert(0) += 1;
    }
    let report = DiagnosticReport {
        schema_version: 1,
        source: bootstrap.source_counts,
        active: bootstrap.active_counts,
        catalog_issue_codes,
        store_issue_codes,
        durable: durable_diagnostic(Path::new(&root))?,
    };
    let body = serde_json::to_string(&report)
        .map_err(|_| std::io::Error::other("diagnostic serialization failed"))?;
    println!("{body}");
    Ok(())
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
    use super::durable_diagnostic_at;

    #[test]
    fn durable_diagnostics_report_only_presence_backup_and_counts() {
        let data_dir = tempfile::tempdir().unwrap();
        let state_dir = tempfile::tempdir().unwrap();
        let path = state_dir.path().join("runtime.json");
        let store =
            server::DurableRestStateStore::new(path.clone(), data_dir.path(), 1024 * 1024).unwrap();
        let first = server::DurableRestState::new(catalog::Catalog::default());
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
            catalog::Workspace {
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
}
