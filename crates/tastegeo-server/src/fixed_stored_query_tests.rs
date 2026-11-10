mod fixed_stored_query_contract {
    use super::*;

    fn app(granted: bool) -> Router {
        let (_, catalog) = bounded_wfs_catalog();
        let grants = if granted {
            vec![tastegeo_security::Grant {
                role: "reader".into(),
                action: Action::Read,
                resource: SecuredResource {
                    service: "WFS".into(),
                    workspace: None,
                    layer: None,
                },
            }]
        } else {
            Vec::new()
        };
        router(
            AppState::new(RequestLimits::default())
                .with_security(Arc::new(TestAuthenticator), Arc::new(Policy::new(grants)))
                .with_ows_handler(Arc::new(WfsOwsHandler::new(
                    catalog,
                    "https://example.invalid/ows".into(),
                    None,
                    100,
                    64 * 1024,
                ))),
        )
    }

    #[tokio::test]
    async fn wfs_fixed_query_missing_target_errors_remain_after_authorization() {
        for granted in [false, true] {
            let app = app(granted);
            let mut requests = Vec::new();
            for id in ["missing.1", "fid.parts.1", "opaque-unknown"] {
                let path = format!(
                    "/wfs?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&STOREDQUERY_ID=urn:ogc:def:query:OGC-WFS::GetFeatureById&ID={id}"
                );
                requests.push(Request::get(path).body(Body::empty()).unwrap());
            }
            requests.push(
                Request::post("/ows")
                    .header("content-type", "application/xml")
                    .body(Body::from(r#"<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0"><wfs:StoredQuery id="urn:ogc:def:query:OGC-WFS::GetFeatureById"><wfs:Parameter name="id">missing.1</wfs:Parameter></wfs:StoredQuery></wfs:GetFeature>"#))
                    .unwrap(),
            );
            for request in requests {
                let response = app.clone().oneshot(request).await.unwrap();
                assert_eq!(
                    response.status(),
                    if granted {
                        StatusCode::NOT_FOUND
                    } else {
                        StatusCode::FORBIDDEN
                    }
                );
                let raw = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
                let body = String::from_utf8(raw.to_vec()).unwrap();
                if granted {
                    assert!(body.contains("exceptionCode=\"NotFound\""));
                    assert!(body.contains("locator=\"GetFeature\""));
                    assert!(body.contains("Could not find feature with specified id"));
                } else {
                    assert!(!body.contains("NotFound"));
                }
                assert!(!body.contains("<wfs:member>"));
                assert!(!body.contains("<gml:featureMember>"));
            }
        }
    }
}
