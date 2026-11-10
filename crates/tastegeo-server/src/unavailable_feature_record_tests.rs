use super::*;
use axum::body::to_bytes;

#[tokio::test]
async fn unavailable_feature_record_keeps_fixed_versioned_error_and_output_limit() {
    for (version, status, envelope, namespace) in [
        (
            "1.0.0",
            StatusCode::OK,
            "ServiceExceptionReport",
            "http://www.opengis.net/ogc",
        ),
        (
            "1.1.0",
            StatusCode::OK,
            "ExceptionReport",
            "http://www.opengis.net/ows",
        ),
        (
            "2.0.0",
            StatusCode::BAD_REQUEST,
            "ExceptionReport",
            "http://www.opengis.net/ows/1.1",
        ),
    ] {
        let raw = format!(
            "SERVICE=WFS&REQUEST=GetFeature&VERSION={version}&TYPENAME=demo:stable&FEATUREID=stable.7"
        );
        let context = RequestContext::from_query_with_service_hint(
            "unavailable-record".into(),
            raw.as_bytes(),
            Some(tastegeo_ogc_common::Service::Wfs),
        )
        .unwrap();
        let exception = wfs_exception(&tastegeo_wfs::WfsError::UnavailableFeatureRecord);
        let response = ows_exception_response(&context, &exception, 4096);
        assert_eq!(response.status(), status, "{version}");
        let xml = String::from_utf8(to_bytes(response.into_body(), 4096).await.unwrap().to_vec())
            .unwrap();
        assert!(
            xml.contains(envelope) && xml.contains(namespace),
            "{version}: {xml}"
        );
        assert!(xml.contains("java.io.IOException"));
        assert!(!xml.contains("locator="));
        if version == "1.0.0" {
            assert!(!xml.contains(" code="));
        } else {
            assert!(xml.contains("exceptionCode=\"NoApplicableCode\""));
        }
        assert_eq!(
            ows_exception_response(&context, &exception, 8).status(),
            StatusCode::PAYLOAD_TOO_LARGE
        );
    }
}
