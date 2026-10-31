use super::*;

#[test]
fn imports_disabled_versions_only_from_the_global_control_path() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("wms.xml");
    std::fs::write(&path,"<wms><versions><org.geotools.util.Version><version>9.9.9</version></org.geotools.util.Version></versions><disabledVersions><org.geotools.util.Version><version>1.3.0</version></org.geotools.util.Version></disabledVersions></wms>").unwrap();
    assert_eq!(
        import_service_disabled_versions(&path, 4096).unwrap(),
        vec!["1.3.0"]
    );
}

#[test]
fn malformed_disabled_controls_cannot_silently_enable_versions() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("wms.xml");
    for content in [
        "<org.geotools.util.Version>1.3.0</org.geotools.util.Version>",
        "<![CDATA[1.3.0]]>",
        "<unknown/>",
        "<org.geotools.util.Version/>",
    ] {
        std::fs::write(
            &path,
            format!("<wms><disabledVersions>{content}</disabledVersions></wms>"),
        )
        .unwrap();
        assert!(import_service_disabled_versions(&path, 4096).is_err());
    }
}
