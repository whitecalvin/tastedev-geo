fn legacy_composite_catalog(local: &str) -> WfsCatalog {
    let mut value = catalog();
    let published = &mut value.feature_types[0];
    published.name = format!("demo:{local}");
    published.namespace_uri = "urn:demo".into();
    published.wgs84_bounds = None;
    published.identifier_attributes = vec!["순번".into(), "구역".into()];
    published.schema = FeatureType {
        name: local.into(),
        attributes: vec![
            AttributeDescriptor {
                name: "순번".into(),
                data_type: DataType::Int64,
                nullable: false,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            },
            AttributeDescriptor {
                name: "구역".into(),
                data_type: DataType::String,
                nullable: false,
                write_mode: tastegeo_datastore_api::AttributeWriteMode::Required,
            },
        ],
        geometry_attribute: None,
        crs: None,
    };
    published.schema_type_hints.clear();
    value
}

fn legacy_insert_xml(version: &str, local: &str, attributes: &str) -> String {
    let namespace = if version == "2.0.0" {
        "http://www.opengis.net/wfs/2.0"
    } else {
        "http://www.opengis.net/wfs"
    };
    format!(
        "<wfs:Transaction xmlns:wfs=\"{namespace}\" xmlns:demo=\"urn:demo\" xmlns:gml=\"http://www.opengis.net/gml\" xmlns:other=\"urn:other\" service=\"WFS\" version=\"{version}\"><wfs:Insert idgen=\"UseExisting\"><demo:{local} {attributes}/></wfs:Insert></wfs:Transaction>"
    )
}

#[test]
fn unqualified_legacy_fid_and_gml_id_preserve_the_versioned_insert_policy() {
    let catalog = legacy_composite_catalog("roads");
    for (version, attribute, identity, id) in [
        ("1.0.0", "fid", InsertIdentity::GenerateNew, "roads.7.서울"),
        ("1.1.0", "fid", InsertIdentity::UseExisting, "7.서울"),
        ("1.1.0", "gml:id", InsertIdentity::UseExisting, "7.서울"),
    ] {
        let xml = legacy_insert_xml(version, "roads", &format!("{attribute}=\"roads.7.서울\""));
        let plan = parse_transaction_xml(xml.as_bytes(), &catalog, TransactionXmlLimits::default())
            .unwrap();
        let TransactionOperation::Insert {
            identity: actual,
            features,
            ..
        } = &plan.operations[0]
        else {
            panic!("insert expected");
        };
        assert_eq!(*actual, identity);
        assert_eq!(features[0].id, id);
        assert!(features[0].values.is_empty());
    }
}

#[test]
fn legacy_fid_never_overrides_another_identity_or_an_attribute_namespace() {
    let catalog = legacy_composite_catalog("roads");
    for attributes in [
        "fid=\"roads.7.서울\" gml:id=\"roads.8.부산\"",
        "fid=\"roads.7.서울\" id=\"roads.7.서울\"",
        "other:fid=\"roads.7.서울\"",
        "fid=\"\"",
    ] {
        let xml = legacy_insert_xml("1.1.0", "roads", attributes);
        assert!(
            parse_transaction_xml(xml.as_bytes(), &catalog, TransactionXmlLimits::default())
                .is_err()
        );
    }
    let xml = legacy_insert_xml("2.0.0", "roads", "fid=\"roads.7.서울\"");
    assert!(
        parse_transaction_xml(xml.as_bytes(), &catalog, TransactionXmlLimits::default()).is_err()
    );
}

#[test]
fn provided_identity_matches_the_whole_dotted_type_prefix_and_keeps_bare_components() {
    let catalog = legacy_composite_catalog("roads.parts");
    for attribute in ["fid", "gml:id"] {
        let xml = legacy_insert_xml(
            "1.1.0",
            "roads.parts",
            &format!("{attribute}=\"roads.parts.7.서울\""),
        );
        let plan = parse_transaction_xml(xml.as_bytes(), &catalog, TransactionXmlLimits::default())
            .unwrap();
        let TransactionOperation::Insert { features, .. } = &plan.operations[0] else {
            panic!("insert expected");
        };
        assert_eq!(features[0].id, "7.서울");
    }
    for id in ["other.7.서울", "demo:roads.parts.7.서울"] {
        let xml = legacy_insert_xml("1.1.0", "roads.parts", &format!("fid=\"{id}\""));
        assert!(
            parse_transaction_xml(xml.as_bytes(), &catalog, TransactionXmlLimits::default())
                .is_err()
        );
    }
    let bare = legacy_insert_xml("1.1.0", "roads", "fid=\"roads.7\"");
    let plan = parse_transaction_xml(
        bare.as_bytes(),
        &legacy_composite_catalog("roads"),
        TransactionXmlLimits::default(),
    )
    .unwrap();
    let TransactionOperation::Insert { features, .. } = &plan.operations[0] else {
        panic!("insert expected");
    };
    assert_eq!(features[0].id, "roads.7");
}
