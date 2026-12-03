//! When the definition of a layer or layer group last changed, as UTC RFC 3339 text to the second.

use std::collections::BTreeMap;

use chrono::{DateTime, NaiveDateTime, SecondsFormat, Utc};

use crate::{Catalog, CatalogError};

fn text(time: DateTime<Utc>) -> String {
    time.to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// The change time `GeoServer` keeps in its files: `2022-09-27 23:39:44.130 UTC`.
fn imported(values: &BTreeMap<String, String>) -> Option<String> {
    let value = values
        .get("dateModified")
        .or_else(|| values.get("dateCreated"))?;
    NaiveDateTime::parse_from_str(value, "%Y-%m-%d %H:%M:%S%.f UTC")
        .ok()
        .map(|time| text(time.and_utc()))
}

pub(crate) fn import(catalog: &mut Catalog, name: &str, values: &BTreeMap<String, String>) {
    if let Some(time) = imported(values) {
        catalog.modified.insert(name.to_owned(), time);
    }
}

pub(crate) fn validate(catalog: &Catalog) -> Result<(), CatalogError> {
    if catalog
        .modified
        .values()
        .any(|value| value.len() > 40 || DateTime::parse_from_rfc3339(value).is_err())
    {
        return Err(CatalogError::InvalidName("change time"));
    }
    Ok(())
}

impl Catalog {
    /// Sets the change time of every layer and layer group that differs from `before`, and drops
    /// those of layers that are gone.
    pub fn note_changes(&mut self, before: &Self, now: std::time::SystemTime) {
        let definition = |catalog: &Self, name: &str| {
            let layer = catalog.layers.get(name).cloned();
            let resource = layer.as_ref().map(|layer| layer.resource.as_str());
            (
                resource.and_then(|name| catalog.resources.get(name).cloned()),
                resource.and_then(|name| catalog.resource_metadata.get(name).cloned()),
                catalog.layer_styles.get(name).cloned(),
                catalog.layer_groups.get(name).cloned(),
                layer,
            )
        };
        let now = text(now.into());
        let mut modified = std::mem::take(&mut self.modified);
        modified.retain(|name, _| {
            self.layers.contains_key(name) || self.layer_groups.contains_key(name)
        });
        for name in self.layers.keys().chain(self.layer_groups.keys()) {
            if definition(self, name) != definition(before, name) {
                modified.insert(name.clone(), now.clone());
            }
        }
        self.modified = modified;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Layer, LayerGroup, LayerGroupMode, ResourceMetadata};

    #[test]
    fn only_changed_layers_and_groups_get_a_new_time() {
        let mut before = Catalog::default();
        for name in ["a:one", "a:two", "a:gone"] {
            before.layers.insert(
                name.to_owned(),
                Layer {
                    name: name.to_owned(),
                    resource: name.to_owned(),
                    default_style: None,
                    queryable: true,
                },
            );
            before
                .modified
                .insert(name.to_owned(), "2020-01-01T00:00:00Z".to_owned());
        }
        let mut after = before.clone();
        after.layers.remove("a:gone");
        after
            .resource_metadata
            .insert("a:two".to_owned(), ResourceMetadata::default());
        after.layer_groups.insert(
            "a:group".to_owned(),
            LayerGroup {
                name: "a:group".to_owned(),
                title: None,
                abstract_text: None,
                mode: LayerGroupMode::Named,
                layers: vec!["a:one".to_owned()],
                styles: Vec::new(),
            },
        );
        after.note_changes(&before, std::time::UNIX_EPOCH);
        let times = after
            .modified
            .iter()
            .map(|(name, time)| (name.as_str(), time.as_str()))
            .collect::<Vec<_>>();
        assert_eq!(
            times,
            [
                ("a:group", "1970-01-01T00:00:00Z"),
                ("a:one", "2020-01-01T00:00:00Z"),
                ("a:two", "1970-01-01T00:00:00Z"),
            ]
        );
        validate(&after).unwrap();
        after.modified.insert("a:one".to_owned(), "soon".to_owned());
        validate(&after).unwrap_err();
    }

    #[test]
    fn times_of_geoserver_files_are_read() {
        let read = |name: &str, value: &str| {
            imported(&BTreeMap::from([(name.to_owned(), value.to_owned())]))
        };
        assert_eq!(
            read("dateModified", "2022-09-27 23:39:44.130 UTC").as_deref(),
            Some("2022-09-27T23:39:44Z")
        );
        assert_eq!(
            read("dateCreated", "2022-09-27 23:39:44.1 UTC").as_deref(),
            Some("2022-09-27T23:39:44Z")
        );
        assert_eq!(read("dateModified", "yesterday"), None);
    }
}
