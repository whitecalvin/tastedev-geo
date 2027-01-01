use crate::{
    VersionList, WfsSettingsBody, WfsSettingsView, parse_wcs_settings_json, parse_wcs_settings_xml,
    parse_wfs_settings_json, parse_wfs_settings_xml, parse_wms_settings_json,
    parse_wms_settings_xml, parse_wmts_settings_json, parse_wmts_settings_xml, wfs_settings_xml,
};

#[test]
fn legacy_abstract_alias_is_portable_and_duplicate_aliases_are_rejected() {
    for service in ["wms", "wfs", "wcs", "wmts"] {
        let json = format!(r#"{{"{service}":{{"abstrct":"Local description"}}}}"#);
        let xml = format!("<{service}><abstrct>Local description</abstrct></{service}>");
        let (json, xml) = match service {
            "wms" => (
                parse_wms_settings_json(json.as_bytes(), 4096)
                    .unwrap()
                    .abstract_text,
                parse_wms_settings_xml(xml.as_bytes(), 4096)
                    .unwrap()
                    .abstract_text,
            ),
            "wfs" => (
                parse_wfs_settings_json(json.as_bytes(), 4096)
                    .unwrap()
                    .abstract_text,
                parse_wfs_settings_xml(xml.as_bytes(), 4096)
                    .unwrap()
                    .abstract_text,
            ),
            "wcs" => (
                parse_wcs_settings_json(json.as_bytes(), 4096)
                    .unwrap()
                    .abstract_text,
                parse_wcs_settings_xml(xml.as_bytes(), 4096)
                    .unwrap()
                    .abstract_text,
            ),
            _ => (
                parse_wmts_settings_json(json.as_bytes(), 4096)
                    .unwrap()
                    .abstract_text,
                parse_wmts_settings_xml(xml.as_bytes(), 4096)
                    .unwrap()
                    .abstract_text,
            ),
        };
        assert_eq!(json.as_deref(), Some("Local description"));
        assert_eq!(xml, json);
    }
    assert!(
        parse_wms_settings_json(br#"{"wms":{"abstract":"one","abstrct":"two"}}"#, 4096).is_err()
    );
    assert!(
        parse_wfs_settings_xml(
            b"<wfs><abstract>one</abstract><abstrct>two</abstrct></wfs>",
            4096
        )
        .is_err()
    );
}

#[test]
fn unconfigured_wfs_level_is_omitted_while_zero_limit_is_preserved() {
    let mut view = WfsSettingsView {
        disabled_versions: VersionList::default(),
        id: "wfs".into(),
        enabled: false,
        name: "WFS".into(),
        title: "Local".into(),
        abstract_text: String::new(),
        service_level: None,
        max_features: 0,
        feature_bounding: false,
    };
    let xml = String::from_utf8(wfs_settings_xml(&view, 4096).unwrap()).unwrap();
    assert!(!xml.contains("serviceLevel"));
    assert!(xml.contains("<maxFeatures>0</maxFeatures>"));
    let json = serde_json::to_value(WfsSettingsBody { wfs: view.clone() }).unwrap();
    assert_eq!(json["wfs"]["maxFeatures"], 0);
    assert!(json["wfs"].get("serviceLevel").is_none());
    view.service_level = Some("BASIC".into());
    assert!(
        String::from_utf8(wfs_settings_xml(&view, 4096).unwrap())
            .unwrap()
            .contains("<serviceLevel>BASIC</serviceLevel>")
    );
}
