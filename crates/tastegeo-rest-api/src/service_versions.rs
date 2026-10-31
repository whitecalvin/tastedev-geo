use super::{
    BoundedXmlNode, ContractError, optional_child, required_leaf, validate_root_children,
    xml_escape,
};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt::Write as _;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VersionValue {
    pub version: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VersionList {
    #[serde(
        rename = "org.geotools.util.Version",
        default,
        deserialize_with = "entries",
        serialize_with = "serialize_entries"
    )]
    pub items: Vec<VersionValue>,
}

fn entries<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<VersionValue>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Input {
        One(VersionValue),
        Many(Vec<VersionValue>),
    }
    Ok(match Input::deserialize(d)? {
        Input::One(v) => vec![v],
        Input::Many(v) => v,
    })
}
fn serialize_entries<S: Serializer>(items: &[VersionValue], s: S) -> Result<S::Ok, S::Error> {
    if let [one] = items {
        one.serialize(s)
    } else {
        items.serialize(s)
    }
}
impl From<Vec<String>> for VersionList {
    fn from(items: Vec<String>) -> Self {
        Self {
            items: items
                .into_iter()
                .map(|version| VersionValue { version })
                .collect(),
        }
    }
}
impl VersionList {
    #[must_use]
    pub fn into_strings(self) -> Vec<String> {
        self.items.into_iter().map(|v| v.version).collect()
    }
    pub(super) fn xml(&self) -> String {
        let mut body = String::from("<disabledVersions>");
        for v in &self.items {
            let _ = write!(
                body,
                "<org.geotools.util.Version><version>{}</version></org.geotools.util.Version>",
                xml_escape(&v.version)
            );
        }
        body.push_str("</disabledVersions>");
        body
    }
}
pub(super) fn parse(root: &BoundedXmlNode) -> Result<Option<VersionList>, ContractError> {
    let Some(node) = optional_child(root, "disabledVersions")? else {
        return Ok(None);
    };
    validate_root_children(node, &["org.geotools.util.Version"])?;
    if node.children.len() > 16 {
        return Err(ContractError::InvalidDocument);
    }
    let items = node
        .children
        .iter()
        .map(|v| {
            validate_root_children(v, &["version"])?;
            Ok(VersionValue {
                version: required_leaf(v, "version")?,
            })
        })
        .collect::<Result<Vec<_>, ContractError>>()?;
    Ok(Some(VersionList { items }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn json_single_many_and_xml_lists_round_trip() {
        for items in [vec![], vec!["1.3.0"], vec!["1.1.1", "1.3.0"]] {
            let list = VersionList::from(items.iter().map(|v| (*v).to_owned()).collect::<Vec<_>>());
            let json = serde_json::to_vec(&list).unwrap();
            assert_eq!(serde_json::from_slice::<VersionList>(&json).unwrap(), list);
            let xml = format!("<wms>{}</wms>", list.xml());
            assert_eq!(
                crate::parse_wms_settings_xml(xml.as_bytes(), 4096)
                    .unwrap()
                    .disabled_versions,
                Some(list)
            );
        }
    }
    #[test]
    fn unsafe_ambiguous_and_invalid_version_xml_is_rejected() {
        for xml in [
            "<wms><disabledVersions/><disabledVersions/></wms>",
            "<wms><disabledVersions><org.geotools.util.Version>1.3.0</org.geotools.util.Version></disabledVersions></wms>",
            "<!DOCTYPE wms [<!ENTITY x SYSTEM 'file:///forbidden'>]><wms><disabledVersions>&x;</disabledVersions></wms>",
        ] {
            assert!(crate::parse_wms_settings_xml(xml.as_bytes(), 4096).is_err());
        }
        let xml = format!(
            "<wms><disabledVersions>{}</disabledVersions></wms>",
            "<org.geotools.util.Version><version>1.3.0</version></org.geotools.util.Version>"
                .repeat(17)
        );
        assert!(crate::parse_wms_settings_xml(xml.as_bytes(), 4096).is_err());
        assert!(
            crate::parse_wms_settings_json(
                br#"{"wms":{"disabledVersions":{"unknown":["1.3.0"]}}}"#,
                4096
            )
            .is_err()
        );
    }
}
