mod fixed_stored_query_contract {
    use super::*;

    fn fixed(id: &str) -> RequestContext {
        let query = format!(
            "SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&STOREDQUERY_ID={GET_FEATURE_BY_ID_DEPRECATED}&ID={id}"
        );
        context(query.as_bytes())
    }

    #[test]
    fn fixed_query_missing_types_and_opaque_ids_have_a_request_scoped_error() {
        let mut published = catalog();
        let mut dotted = published.feature_types[0].clone();
        dotted.name = "demo:fid.parts".into();
        dotted.schema.name = "fid.parts".into();
        published.feature_types.push(dotted);
        for id in ["missing.1", "fid.parts.1"] {
            let request = fixed(id);
            let mut plan = plan_get_feature(&request, 10).unwrap();
            assert_eq!(
                bind_get_feature_namespace_with_context(&mut plan, &published, &request),
                Err(WfsError::StoredQueryFeatureNotFound)
            );
            assert_eq!(
                bind_get_feature_namespace(&mut plan, &published),
                Err(WfsError::StoredQueryFeatureNotFound)
            );
        }
        assert_eq!(
            plan_get_feature(&fixed("opaque-unknown"), 10),
            Err(WfsError::StoredQueryFeatureNotFound)
        );
    }

    #[test]
    fn fixed_query_does_not_hide_ambiguous_or_malformed_namespace_errors() {
        let mut published = catalog();
        let mut duplicate = published.feature_types[0].clone();
        duplicate.name = "water:roads".into();
        duplicate.namespace_uri = "urn:water".into();
        published.feature_types.push(duplicate);
        let request = fixed("roads.1");
        let mut plan = plan_get_feature(&request, 10).unwrap();
        assert_eq!(
            bind_get_feature_namespace_with_context(&mut plan, &published, &request),
            Err(WfsError::InvalidParameter("TYPENAMES"))
        );
        let request = context(b"SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&STOREDQUERY_ID=urn:ogc:def:query:OGC-WFS::GetFeatureById&ID=demo:roads.1&NAMESPACES=invalid-binding");
        let mut plan = plan_get_feature(&request, 10).unwrap();
        assert_eq!(
            bind_get_feature_namespace_with_context(&mut plan, &catalog(), &request),
            Err(WfsError::InvalidParameter("TYPENAMES"))
        );
    }

    #[test]
    fn known_fixed_query_retains_format_specific_empty_results() {
        let request = fixed("demo:roads.999");
        let mut plan = plan_get_feature(&request, 10).unwrap();
        bind_get_feature_namespace_with_context(&mut plan, &catalog(), &request).unwrap();
        assert_eq!(
            validate_get_feature_by_id_result(&plan, 0),
            Err(WfsError::FeatureNotFound)
        );
        plan.output_format = FeatureOutputFormat::GeoJson;
        assert_eq!(validate_get_feature_by_id_result(&plan, 0), Ok(()));
        let request = context(b"SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES=missing");
        let mut plan = plan_get_feature(&request, 10).unwrap();
        assert_eq!(
            bind_get_feature_namespace_with_context(&mut plan, &catalog(), &request),
            Err(WfsError::InvalidParameter("TYPENAMES"))
        );
    }

    #[test]
    fn fixed_query_namespace_hints_do_not_redirect_literal_id_prefixes() {
        let mut published = catalog();
        published.feature_types[0].namespace_uri = "urn:demo".into();
        for xml in [false, true] {
            for (prefix, namespace, found) in [
                ("demo", "urn:wrong", true),
                ("alternate", "urn:demo", false),
            ] {
                let request = if xml {
                    let body = format!(
                        "<wfs:GetFeature xmlns:wfs=\"http://www.opengis.net/wfs/2.0\" xmlns:{prefix}=\"{namespace}\" service=\"WFS\" version=\"2.0.0\"><wfs:StoredQuery id=\"{GET_FEATURE_BY_ID_DEPRECATED}\"><wfs:Parameter name=\"id\">{prefix}:roads.1</wfs:Parameter></wfs:StoredQuery></wfs:GetFeature>"
                    );
                    request_context_from_xml("fixed-id".into(), body.as_bytes(), 4096).unwrap()
                } else {
                    let query = format!(
                        "SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&STOREDQUERY_ID={GET_FEATURE_BY_ID_DEPRECATED}&ID={prefix}:roads.1&NAMESPACES=xmlns({prefix},{namespace})"
                    );
                    context(query.as_bytes())
                };
                let mut plan = plan_get_feature(&request, 10).unwrap();
                let result =
                    bind_get_feature_namespace_with_context(&mut plan, &published, &request);
                if found {
                    result.unwrap();
                    assert_eq!(plan.type_name, "demo:roads");
                    assert_eq!(plan.feature_namespace_uri.as_deref(), Some("urn:demo"));
                    assert_eq!(
                        normalize_resource_ids(plan.filter.as_ref().unwrap(), &plan.type_name),
                        Expression::Exclude
                    );
                } else {
                    assert_eq!(result, Err(WfsError::StoredQueryFeatureNotFound));
                }
            }
        }
    }

    #[test]
    fn resource_id_matching_uses_the_emitted_prefix_without_rewriting_key_text() {
        assert_eq!(
            normalize_resource_ids(&Expression::ResourceId("roads.a:b.7".into()), "demo:roads"),
            Expression::ResourceId("a:b.7".into())
        );
        assert_eq!(
            normalize_resource_ids(
                &Expression::ResourceId("demo:roads.a:b.7".into()),
                "demo:roads"
            ),
            Expression::Exclude
        );
        assert_eq!(
            normalize_resource_ids(
                &Expression::ResourceId("fid.parts.a:b.7".into()),
                "demo:fid.parts"
            ),
            Expression::ResourceId("a:b.7".into())
        );
        let local_stored = parse_lock_feature_xml(
            br#"<LockFeature version="2.0.0"><StoredQuery id="urn:ogc:def:query:OGC-WFS::GetFeatureById"><Parameter name="id">roads.2</Parameter></StoredQuery></LockFeature>"#,
            &catalog(),
            TransactionXmlLimits::default(),
        )
        .unwrap();
        assert_eq!(
            local_stored.queries[0].predicate,
            Some(tastegeo_datastore_api::Predicate::ResourceId("2".into()))
        );
    }
}
