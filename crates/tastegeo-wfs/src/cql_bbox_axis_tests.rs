use super::*;

#[test]
fn cql_bbox_uses_declared_crs_axis_once_independently_of_output_srs() {
    for version in ["1.0.0", "1.1.0", "2.0.0"] {
        for output in [None, Some("EPSG:4326"), Some("urn:ogc:def:crs:EPSG::4326")] {
            let mut parameters = form_urlencoded::Serializer::new(String::new());
            parameters
                .append_pair("SERVICE", "WFS")
                .append_pair("REQUEST", "GetFeature")
                .append_pair("VERSION", version)
                .append_pair("TYPENAME", "demo:roads")
                .append_pair("CQL_FILTER", "BBOX(geom,20,2,21,3) AND name = 'Main'");
            if let Some(output) = output {
                parameters.append_pair("SRSNAME", output);
            }
            let request = context(parameters.finish().as_bytes());
            let mut catalog = catalog();
            catalog.feature_types[0].schema.crs = Some(tastegeo_crs::CrsId::Epsg(4326));
            let mut plan = plan_get_feature(&request, 20).unwrap();
            bind_get_feature_namespace_with_context(&mut plan, &catalog, &request).unwrap();
            let expected = if version == "1.0.0" {
                Envelope::new(20.0, 2.0, 21.0, 3.0)
            } else {
                Envelope::new(2.0, 20.0, 3.0, 21.0)
            };
            let Expression::And(children) = plan.filter.as_ref().unwrap() else {
                panic!("AND expected")
            };
            assert!(
                matches!(&children[0], Expression::Bbox { envelope, crs: Some(tastegeo_crs::CrsId::Epsg(4326)), .. } if *envelope == expected)
            );
            let once = plan.filter.clone();
            bind_get_feature_namespace_with_context(&mut plan, &catalog, &request).unwrap();
            assert_eq!(plan.filter, once);
        }
    }
}

#[test]
fn explicit_cql_crs_is_normalized_by_its_own_syntax_not_wfs_version() {
    for version in ["1.0.0", "1.1.0", "2.0.0"] {
        for filter in [
            "BBOX(geom,2,20,3,21,'EPSG:4326')",
            "BBOX(geom,20,2,21,3,'urn:ogc:def:crs:EPSG::4326')",
            "BBOX(geom,2,20,3,21,'CRS:84')",
        ] {
            let mut parameters = form_urlencoded::Serializer::new(String::new());
            parameters
                .append_pair("SERVICE", "WFS")
                .append_pair("REQUEST", "GetFeature")
                .append_pair("VERSION", version)
                .append_pair("TYPENAME", "demo:roads")
                .append_pair("CQL_FILTER", filter);
            let request = context(parameters.finish().as_bytes());
            let mut catalog = catalog();
            catalog.feature_types[0].schema.crs = Some(tastegeo_crs::CrsId::Epsg(4326));
            let mut plan = plan_get_feature(&request, 20).unwrap();
            bind_get_feature_namespace_with_context(&mut plan, &catalog, &request).unwrap();
            assert!(
                matches!(plan.filter, Some(Expression::Bbox { envelope, crs: Some(tastegeo_crs::CrsId::Epsg(4326)), .. }) if envelope == Envelope::new(2.0,20.0,3.0,21.0))
            );
        }
    }
}
