use super::*;
use axum::body::to_bytes;

#[tokio::test]
async fn selector_conflicts_keep_fixed_versioned_error_contract_and_output_limit() {
    for operation in ["GetFeature", "LockFeature", "GetFeatureWithLock"] {
        for (version, status, code, locator, envelope) in [
            (
                "1.0.0",
                StatusCode::OK,
                None,
                false,
                "ServiceExceptionReport",
            ),
            (
                "1.1.0",
                StatusCode::OK,
                Some("NoApplicableCode"),
                false,
                "ows:ExceptionReport",
            ),
            (
                "2.0.0",
                StatusCode::INTERNAL_SERVER_ERROR,
                Some("OperationProcessingFailed"),
                true,
                "ows:ExceptionReport",
            ),
        ] {
            let raw = format!(
                "SERVICE=WFS&REQUEST={operation}&VERSION={version}&FEATUREID=roads.1&BBOX=0,0,4,40,EPSG:4326"
            );
            let context = RequestContext::from_query_with_service_hint(
                "selector-conflict".into(),
                raw.as_bytes(),
                Some(tastegeo_ogc_common::Service::Wfs),
            )
            .unwrap();
            let error = tastegeo_wfs::validate_get_feature_filter(&context).unwrap_err();
            let exception = wfs_exception(&error);
            let response = ows_exception_response(&context, &exception, 4096);
            assert_eq!(response.status(), status, "{version}");
            let xml =
                String::from_utf8(to_bytes(response.into_body(), 4096).await.unwrap().to_vec())
                    .unwrap();
            assert!(xml.contains(envelope), "{version}: {xml}");
            assert!(xml.contains("featureId and bbox both specified but are mutually exclusive"));
            if let Some(code) = code {
                assert!(xml.contains(&format!("exceptionCode=\"{code}\"")));
            } else {
                assert!(!xml.contains(" code="));
            }
            let expected_locator = if operation == "LockFeature" {
                "LockFeature"
            } else {
                "GetFeature"
            };
            assert_eq!(
                xml.contains(&format!("locator=\"{expected_locator}\"")),
                locator
            );
            let bounded = ows_exception_response(&context, &exception, 8);
            assert_eq!(bounded.status(), StatusCode::PAYLOAD_TOO_LARGE);
        }
    }
}
