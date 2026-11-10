use super::*;

#[test]
fn rejects_every_selector_pair_before_type_resolution_in_fixed_key_order() {
    let selectors = [
        ("FEATUREID", "featureId", "roads.1"),
        ("RESOURCEID", "resourceId", "roads.1"),
        ("FILTER", "filter", "<Filter/>"),
        ("BBOX", "bbox", "0,0,4,40,EPSG:4326"),
        ("CQL_FILTER", "cql_filter", "INCLUDE"),
    ];
    for version in ["1.0.0", "1.1.0", "2.0.0"] {
        for (index, &(key, name, value)) in selectors.iter().enumerate() {
            for &(other_key, other_name, other_value) in &selectors[index + 1..] {
                // Reverse input order; request order cannot change which
                // conflict the fixed reader reports. No catalog is required.
                let mut query = form_urlencoded::Serializer::new(String::new());
                query.extend_pairs([
                    ("SERVICE", "WFS"),
                    ("REQUEST", "GetFeature"),
                    ("VERSION", version),
                    (other_key, other_value),
                    (key, value),
                ]);
                let context = RequestContext::from_query_with_service_hint(
                    "conflict".into(),
                    query.finish().as_bytes(),
                    Some(Service::Wfs),
                )
                .unwrap();
                assert_eq!(
                    validate_get_feature_filter(&context),
                    Err(WfsError::ConflictingSelectors {
                        first: name,
                        second: other_name,
                        operation: "GetFeature",
                    })
                );
            }
        }
    }
}

#[test]
fn one_compound_filter_keeps_spatial_and_attribute_conditions() {
    let context = RequestContext::from_query_with_service_hint(
        "compound".into(),
        b"SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=demo:roads&CQL_FILTER=BBOX(the_geom,0,0,4,40,%27EPSG:4326%27)%20AND%20name=%27Main%27",
        Some(Service::Wfs),
    ).unwrap();
    let plan = plan_get_feature(&context, 100).unwrap();
    assert!(matches!(plan.filter, Some(Expression::And(ref terms)) if terms.len() == 2));
    assert!(plan.bbox.is_none());
}
