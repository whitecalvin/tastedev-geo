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
    if matches!(error, ParseError::InvalidVersion) {
        if hint == Some(Service::Wmts)
            || form_urlencoded::parse(raw)
                .any(|(k, v)| k.eq_ignore_ascii_case("SERVICE") && v.eq_ignore_ascii_case("WMTS"))
        {
            return exception.into();
        }
        exception.code = "NoApplicableCode";
        exception.locator = None;
        return Failure {
            exception,
            envelope: Some(Envelope::Ows10),
        };
    }
    if matches!(error, ParseError::MissingParameter("SERVICE")) && hint.is_none() {
        exception.code = "InvalidParameterValue";
        exception.locator = Some("service".to_owned());
        return Failure {
            exception,
            envelope: Some(Envelope::Ows10),
        };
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
        (Some(Service::Wms), Some("1.1.1")) => Some(Envelope::Wms11),
        (Some(Service::Wms), _) => Some(Envelope::Wms13),
        (Some(Service::Wfs), Some("1.0.0")) => Some(Envelope::Wfs10),
        (Some(Service::Wfs), Some("1.1.0")) => Some(Envelope::Ows10),
        (Some(Service::Wfs), _) => Some(Envelope::Wfs20),
        // The caller writes the exception of WCS 1.0.0.
        (Some(Service::Wcs), Some("1.0.0")) => None,
        (Some(Service::Wcs), Some("2.0.1")) => Some(Envelope::Wcs20),
        (Some(Service::Wmts), _) => Some(Envelope::Wmts11),
        _ => Some(Envelope::Ows10),
    };
    if envelope.is_some() {
        exception.locator = Some("request".to_owned());
    }
    Failure {
        exception,
        envelope,
    }
}

pub(super) fn execution<'a>(
    context: &tastegeo_ogc_common::RequestContext,
    exception: &'a OgcException,
) -> std::borrow::Cow<'a, OgcException> {
    if context.service == Service::Wms
        && exception.code == "LayerNotDefined"
        && exception.locator.as_deref() == Some("LAYERS")
    {
        let mut adjusted = exception.clone();
        adjusted.locator = Some("layers".into());
        if context.workspace.is_some() {
            adjusted.message = "Requested WMS layer is missing".into();
        }
        return std::borrow::Cow::Owned(adjusted);
    }
    if context.service == Service::Wfs
        && context.operation.eq_ignore_ascii_case("GetFeature")
        && exception.code == "InvalidParameterValue"
        && exception.locator.as_deref() == Some("TYPENAMES")
    {
        let mut adjusted = exception.clone();
        adjusted.locator = Some("typeName".into());
        return std::borrow::Cow::Owned(adjusted);
    }
    std::borrow::Cow::Borrowed(exception)
}

pub(super) fn wcs_default_data(context: &tastegeo_ogc_common::RequestContext) -> Option<Failure> {
    if context.service != Service::Wcs
        || context.encoding != tastegeo_ogc_common::RequestEncoding::Kvp
        || context.version.is_some()
        || context.parameters.first("COVERAGE").is_some()
        || !["DescribeCoverage", "GetCoverage"]
            .iter()
            .any(|v| context.operation.eq_ignore_ascii_case(v))
    {
        return None;
    }
    Some(Failure {
        exception: OgcException {
            code: "MissingParameterValue",
            locator: Some("version".into()),
            message: "Required parameter version missing".into(),
        },
        envelope: Some(if context.parameters.first("COVERAGEID").is_some() {
            Envelope::Wcs20
        } else {
            Envelope::Ows10
        }),
    })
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
    fn virtual_map_errors_do_not_expose_group_member_names() {
        let mut context = tastegeo_ogc_common::RequestContext::from_query(
            "id".into(),
            b"SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS=ne:group",
        )
        .unwrap();
        context.workspace = Some("ne".into());
        let error =
            tastegeo_wms::WmsError::LayerNotDefined("private:member".into()).to_ogc_exception();
        let normalized = super::execution(&context, &error);
        assert_eq!(normalized.locator.as_deref(), Some("layers"));
        assert!(!normalized.message.contains("private"));
        assert_eq!(normalized.message, "Requested WMS layer is missing");
    }

    #[test]
    fn wmts_gateway_capabilities_ignore_unsupported_negotiation_fields_only() {
        let context=tastegeo_ogc_common::RequestContext::from_query("id".into(),b"SERVICE=WMTS&REQUEST=GetCapabilities&VERSION=1.0.0&ACCEPTFORMATS=invalid&UPDATESEQUENCE=bad&SECTIONS=Contents").unwrap();
        let normalized = crate::wmts_capabilities_context(&context);
        let empty: &[String] = &[];
        assert_eq!(normalized.parameters.values("ACCEPTFORMATS"), empty);
        assert_eq!(normalized.parameters.first("SECTIONS"), Some("Contents"));
        let plan = tastegeo_wmts::plan_get_capabilities(&normalized, 0).unwrap();
        assert_eq!(
            plan.update_sequence,
            tastegeo_wmts::UpdateSequenceDisposition::Full
        );
    }

    #[test]
    fn legacy_dispatch_errors_use_the_measured_ows_10_profile() {
        for (raw, envelope) in [
            // WCS 1.0.0 has its own exception report, which the caller writes.
            (b"SERVICE=WCS&VERSION=1.0.0".as_slice(), None),
            (
                b"SERVICE=WFS&VERSION=1.1.0",
                Some(crate::capabilities_negotiation::Envelope::Ows10),
            ),
        ] {
            let failure =
                crate::capabilities_negotiation::parse("id".into(), raw, None, false).unwrap_err();
            assert_eq!(failure.envelope, envelope);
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
