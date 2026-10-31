//! Service selection errors precede service readers; execution errors retain authorization.
use crate::capabilities_negotiation::{Envelope, Failure};
use tastegeo_ogc_common::{KvpParameters, OgcException, ParseError, Service};

pub(super) fn kvp(error: &ParseError, raw: &[u8], hint: Option<Service>) -> Failure {
    let mut exception = OgcException::from_parse_error(error);
    if let ParseError::DuplicateParameter { name, .. } = error
        && matches!(name.as_str(), "SERVICE" | "REQUEST" | "VERSION" | "WMTVER")
    {
        exception.locator = Some(name.to_ascii_lowercase());
        return Failure {
            exception,
            envelope: Some(Envelope::Ows10),
        };
    }
    if let ParseError::DuplicateParameter { name, .. } = error
        && matches!(name.as_str(), "ACCEPTVERSIONS" | "UPDATESEQUENCE")
    {
        let pairs = form_urlencoded::parse(raw).collect::<Vec<_>>();
        let scalar = |key: &str| {
            pairs
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(key))
                .map(|(_, v)| v.as_ref())
        };
        let service = scalar("SERVICE")
            .and_then(|v| v.parse::<Service>().ok())
            .or(hint);
        if service == Some(Service::Wfs) && matches!(scalar("VERSION"), Some("2.0.0" | "2.0.2")) {
            exception.locator = Some(name.clone());
            return Failure {
                exception,
                envelope: Some(Envelope::Wfs20),
            };
        }
    }
    if !matches!(error, ParseError::MissingParameter("REQUEST")) {
        return exception.into();
    }
    let Ok(parameters) = KvpParameters::parse(raw) else {
        return exception.into();
    };
    let service = parameters
        .first("SERVICE")
        .and_then(|s| s.trim().parse().ok())
        .or(hint);
    let version = parameters.first("VERSION").map(str::trim);
    let envelope = match (service, version) {
        (Some(Service::Wms), Some("1.3.0")) => Some(Envelope::Wms13),
        (Some(Service::Wfs), Some("2.0.0" | "2.0.2")) => Some(Envelope::Wfs20),
        (Some(Service::Wcs), Some("2.0.1")) => Some(Envelope::Wcs20),
        (Some(Service::Wmts), _) => Some(Envelope::Wmts11),
        _ => None,
    };
    if envelope.is_some() {
        exception.locator = Some("request".to_owned());
    }
    Failure {
        exception,
        envelope,
    }
}

#[cfg(test)]
mod tests {
    use axum::{
        body::{Body, to_bytes},
        http::{Request, StatusCode},
    };
    use tower::ServiceExt;

    #[tokio::test]
    async fn dispatcher_exception_contracts_hold_for_get_and_form_post() {
        for (path, query, status, mime, namespace, version, locator) in [
            (
                "wms",
                "SERVICE=WMS&VERSION=1.3.0",
                200,
                "text/xml;charset=UTF-8",
                "http://www.opengis.net/ogc",
                "1.3.0",
                "request",
            ),
            (
                "wfs",
                "SERVICE=WFS&VERSION=2.0.0",
                400,
                "application/xml",
                "http://www.opengis.net/ows/1.1",
                "2.0.0",
                "request",
            ),
            (
                "wcs",
                "SERVICE=WCS&VERSION=2.0.1",
                400,
                "application/xml",
                "http://www.opengis.net/ows/2.0",
                "2.0.0",
                "request",
            ),
            (
                "gwc/service/wmts",
                "SERVICE=WMTS&VERSION=1.0.0",
                400,
                "text/xml",
                "http://www.opengis.net/ows/1.1",
                "1.1.0",
                "request",
            ),
            (
                "wfs",
                "SERVICE=WFS&SERVICE=WCS&REQUEST=GetCapabilities&VERSION=2.0.0",
                200,
                "application/xml",
                "http://www.opengis.net/ows",
                "1.0.0",
                "service",
            ),
            (
                "wfs",
                "SERVICE=WFS&REQUEST=GetCapabilities&REQUEST=GetFeature&VERSION=2.0.0",
                200,
                "application/xml",
                "http://www.opengis.net/ows",
                "1.0.0",
                "request",
            ),
        ] {
            for form in [false, true] {
                let request = if form {
                    Request::post(format!("/{path}"))
                        .header("content-type", "application/x-www-form-urlencoded")
                        .body(Body::from(query))
                        .unwrap()
                } else {
                    Request::get(format!("/{path}?{query}"))
                        .body(Body::empty())
                        .unwrap()
                };
                let response = crate::router(crate::AppState::new(crate::RequestLimits::default()))
                    .oneshot(request)
                    .await
                    .unwrap();
                assert_eq!(response.status(), StatusCode::from_u16(status).unwrap());
                assert_eq!(response.headers()["content-type"], mime);
                let body = to_bytes(response.into_body(), 4096).await.unwrap();
                let xml = std::str::from_utf8(&body).unwrap();
                assert!(xml.contains(namespace));
                assert!(xml.contains(&format!("version=\"{version}\"")));
                assert!(xml.contains(&format!("locator=\"{locator}\"")));
            }
        }
    }

    #[test]
    fn legacy_and_reader_errors_keep_their_existing_paths() {
        for raw in [
            b"SERVICE=WCS&VERSION=1.0.0".as_slice(),
            b"SERVICE=WFS&VERSION=1.1.0",
        ] {
            let failure =
                crate::capabilities_negotiation::parse("id".into(), raw, None, false).unwrap_err();
            assert!(failure.envelope.is_none());
        }
        for name in ["ACCEPTVERSIONS", "UPDATESEQUENCE"] {
            let raw =
                format!("SERVICE=WFS&REQUEST=GetCapabilities&VERSION=2.0.0&{name}=1&{name}=2");
            let failure =
                crate::capabilities_negotiation::parse("id".into(), raw.as_bytes(), None, false)
                    .unwrap_err();
            assert_eq!(
                failure.envelope,
                Some(crate::capabilities_negotiation::Envelope::Wfs20)
            );
            assert_eq!(failure.exception.locator.as_deref(), Some(name));
        }
    }
}
