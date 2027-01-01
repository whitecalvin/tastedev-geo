use super::{
    Catalog, CatalogError, CatalogImportError, bounded_service_text, import_service_abstract,
    import_service_disabled_versions, require, xml_leaf_values,
};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServiceSettings {
    #[serde(default)]
    pub disabled_versions: Vec<String>,
    pub enabled: bool,
    pub title: String,
    pub abstract_text: String,
    pub service_level: Option<String>,
    pub max_features: Option<u64>,
    /// WFS only: every feature carries its own bounds (`GeoServer`'s `featureBounding`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub feature_bounding: bool,
}

pub(super) fn validate(catalog: &Catalog) -> Result<(), CatalogError> {
    for (workspace, services) in &catalog.workspace_services {
        require(&catalog.workspaces, workspace, "service workspace")?;
        for (name, s) in services {
            let text = |s: &str, max| {
                !s.trim().is_empty() && s.len() <= max && !s.chars().any(char::is_control)
            };
            if !matches!(name.as_str(), "WMS" | "WFS" | "WCS")
                || !text(&s.title, 1024)
                || (!s.abstract_text.is_empty() && !text(&s.abstract_text, 16 * 1024))
                || s.disabled_versions.len() > 16
                || s.disabled_versions.iter().any(|v| !text(v, 64))
                || (name == "WFS"
                    && (s.max_features.is_some_and(|v| v > 2_147_483_647)
                        || s.service_level
                            .as_deref()
                            .is_some_and(|v| !matches!(v, "BASIC" | "TRANSACTIONAL" | "COMPLETE"))))
                || (name != "WFS"
                    && (s.max_features.is_some()
                        || s.service_level.is_some()
                        || s.feature_bounding))
            {
                return Err(CatalogError::EmptyValue("workspace service settings"));
            }
        }
    }
    Ok(())
}

pub(super) fn import(
    root: &Path,
    analysis: &tastegeo_config::DataDirAnalysis,
    max: usize,
    catalog: &mut Catalog,
) -> Result<(), CatalogImportError> {
    for entry in &analysis.entries {
        let segments = entry.relative_path.split('/').collect::<Vec<_>>();
        let ["workspaces", workspace, file] = segments.as_slice() else {
            continue;
        };
        let name = match *file {
            "wms.xml" => "WMS",
            "wfs.xml" => "WFS",
            "wcs.xml" => "WCS",
            _ => continue,
        };
        if !catalog.workspaces.contains_key(*workspace) {
            return Err(CatalogImportError::MalformedXml);
        }
        let path = root.join(&entry.relative_path);
        let values = xml_leaf_values(&path, max)?;
        let enabled = match values.get("enabled").map(String::as_str) {
            Some("true") => true,
            None | Some("false") => false,
            _ => return Err(CatalogImportError::MalformedXml),
        };
        let settings = ServiceSettings {
            enabled,
            disabled_versions: import_service_disabled_versions(&path, max)?,
            title: bounded_service_text(values.get("title"), 1024)
                .unwrap_or_else(|| name.to_owned()),
            abstract_text: import_service_abstract(&values)?,
            service_level: if name == "WFS" {
                values.get("serviceLevel").cloned()
            } else {
                None
            },
            max_features: if name == "WFS" {
                Some(
                    values
                        .get("maxFeatures")
                        .map(|v| v.parse())
                        .transpose()
                        .map_err(|_| CatalogImportError::MalformedXml)?
                        .unwrap_or(0),
                )
            } else {
                None
            },
            feature_bounding: name == "WFS"
                && values.get("featureBounding").map(String::as_str) == Some("true"),
        };
        catalog
            .workspace_services
            .entry((*workspace).to_owned())
            .or_default()
            .insert(name.to_owned(), settings);
    }
    validate(catalog).map_err(|_| CatalogImportError::MalformedXml)
}

#[cfg(test)]
mod tests {
    use super::Catalog;
    use crate::import_geoserver_data_dir;
    use std::collections::BTreeMap;

    #[test]
    fn imports_complete_workspace_policy_and_rejects_malformed_control() {
        let root = tempfile::tempdir().unwrap();
        let workspace = root.path().join("workspaces/sf");
        std::fs::create_dir_all(&workspace).unwrap();
        std::fs::write(
            workspace.join("workspace.xml"),
            "<workspace><id>sf-id</id><name>sf</name></workspace>",
        )
        .unwrap();
        std::fs::write(
            workspace.join("namespace.xml"),
            "<namespace><prefix>sf</prefix><uri>urn:sf</uri></namespace>",
        )
        .unwrap();
        let file = workspace.join("wfs.xml");
        std::fs::write(&file, "<wfs><enabled>false</enabled><title>Local</title><serviceLevel>COMPLETE</serviceLevel><maxFeatures>5</maxFeatures><disabledVersions><org.geotools.util.Version><version>2.0.0</version></org.geotools.util.Version></disabledVersions></wfs>").unwrap();
        let imported = import_geoserver_data_dir(root.path(), 4096).unwrap();
        let settings = &imported.catalog.workspace_services["sf"]["WFS"];
        assert!(!settings.enabled);
        assert_eq!(settings.service_level.as_deref(), Some("COMPLETE"));
        assert_eq!(settings.max_features, Some(5));
        assert_eq!(settings.disabled_versions, ["2.0.0"]);
        std::fs::write(
            &file,
            "<wfs><disabledVersions><unexpected/></disabledVersions></wfs>",
        )
        .unwrap();
        assert!(import_geoserver_data_dir(root.path(), 4096).is_err());
    }

    #[test]
    fn legacy_catalog_has_no_overrides_and_restored_orphans_are_rejected() {
        let mut catalog = Catalog::default();
        let json = serde_json::to_string(&catalog).unwrap();
        assert!(!json.contains("workspace_services"));
        let restored: Catalog = serde_json::from_str(&json).unwrap();
        assert!(restored.workspace_services.is_empty());
        catalog
            .workspace_services
            .insert("missing".into(), BTreeMap::new());
        assert!(catalog.validate().is_err());
    }
    #[test]
    fn imports_global_wfs_level_without_a_title_and_rejects_invalid_policy() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("wfs.xml");
        for level in ["BASIC", "TRANSACTIONAL", "COMPLETE"] {
            std::fs::write(
                &file,
                format!("<wfs><enabled>true</enabled><serviceLevel>{level}</serviceLevel></wfs>"),
            )
            .unwrap();
            let imported = import_geoserver_data_dir(root.path(), 4096).unwrap();
            assert_eq!(
                imported.service_metadata["WFS"].service_level.as_deref(),
                Some(level)
            );
        }
        std::fs::write(&file, "<wfs><serviceLevel>INVALID</serviceLevel></wfs>").unwrap();
        assert!(import_geoserver_data_dir(root.path(), 4096).is_err());
    }
}
