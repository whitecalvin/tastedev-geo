//! HTTP KVP `GetCapabilities` negotiation for the stock `GeoServer` 3.x profile.
//! Data requests and XML readers retain their existing protocol-specific parsing.
use tastegeo_ogc_common::{
    KvpParameters, OgcException, RequestContext, RequestEncoding, Service, Version,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Envelope {
    Ows10,
    Ows11,
    Wfs10,
    Wfs20,
    Wms11,
    Wms13,
    Wcs20,
    Wmts11,
}

impl Envelope {
    pub(super) fn response(
        self,
        exception: &OgcException,
        limit: usize,
    ) -> axum::response::Response {
        let xml = match self {
            Self::Ows10 => exception.to_xml(),
            Self::Ows11 | Self::Wmts11 => exception.to_ows_11_xml("1.1.0"),
            Self::Wfs10 => exception.to_wfs_100_xml(),
            Self::Wfs20 => exception.to_ows_11_xml("2.0.0"),
            Self::Wms13 => exception.to_wms_xml("1.3.0"),
            Self::Wms11 => exception.to_wms_xml("1.1.1"),
            Self::Wcs20 => exception.to_ows_20_xml(),
        };
        let status = if self == Self::Wcs20 && exception.code == "NoApplicableCode" {
            http::StatusCode::INTERNAL_SERVER_ERROR
        } else if matches!(self, Self::Wfs20 | Self::Wcs20 | Self::Wmts11) {
            http::StatusCode::BAD_REQUEST
        } else {
            http::StatusCode::OK
        };
        let content_type = match self {
            Self::Wfs10 | Self::Wms13 => "text/xml;charset=UTF-8",
            Self::Wms11 => "application/vnd.ogc.se_xml;charset=UTF-8",
            Self::Wmts11 => "text/xml",
            _ => "application/xml",
        };
        crate::bounded_xml(status, xml, limit, content_type)
    }
}

#[derive(Debug)]
pub(super) struct Failure {
    pub exception: OgcException,
    pub envelope: Option<Envelope>,
}

impl From<OgcException> for Failure {
    fn from(exception: OgcException) -> Self {
        Self {
            exception,
            envelope: None,
        }
    }
}

fn trim(value: &str) -> &str {
    value.trim_matches(|c| c <= '\u{20}')
}

fn failure(
    envelope: Envelope,
    code: &'static str,
    locator: Option<&str>,
    message: String,
) -> Failure {
    Failure {
        exception: OgcException {
            code,
            locator: locator.map(str::to_owned),
            message,
        },
        envelope: Some(envelope),
    }
}

fn pre_ows(value: &str, supported: &[Version]) -> Result<Version, Failure> {
    let value = trim(value);
    let pieces = value.split('.').collect::<Vec<_>>();
    if pieces.len() != 3
        || pieces
            .iter()
            .any(|p| p.is_empty() || p.len() > 3 || !p.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(failure(
            Envelope::Ows10,
            "VersionNegotiationFailed",
            None,
            format!("{value} is an invalid version number"),
        ));
    }
    let version: Version = value.parse().expect("three bounded decimal components");
    Ok(supported
        .iter()
        .rev()
        .find(|v| **v <= version)
        .copied()
        .unwrap_or(supported[0]))
}

fn versions(service: Service, wfs_202: bool) -> Vec<Version> {
    let text: &[&str] = match service {
        Service::Wms => &["1.1.1", "1.3.0"],
        Service::Wfs if wfs_202 => &["1.0.0", "1.1.0", "2.0.0", "2.0.2"],
        Service::Wfs => &["1.0.0", "1.1.0", "2.0.0"],
        Service::Wcs => &["1.0.0", "2.0.1"],
        Service::Wmts => &["1.0.0"],
    };
    text.iter()
        .map(|v| v.parse().expect("constant protocol version"))
        .collect()
}

fn negotiate(
    service: Service,
    parameters: &KvpParameters,
    supported: &[Version],
    accepted: &[&str],
    enabled: &[Version],
    disabled: &mut bool,
) -> Result<Version, Failure> {
    let requested = parameters.first("VERSION").or_else(|| {
        (service == Service::Wms)
            .then(|| parameters.first("WMTVER"))
            .flatten()
    });
    let mut selected = if service == Service::Wmts {
        // GeoWebCache owns this gateway; VERSION/ACCEPTVERSIONS do not negotiate its capabilities.
        supported[0]
    } else if let Some(value) = requested {
        pre_ows(value, supported)?
    } else if accepted.is_empty() {
        *enabled
            .last()
            .unwrap_or_else(|| supported.last().expect("nonempty versions"))
    } else {
        accepted
            .iter()
            .filter_map(|v| v.parse::<Version>().ok())
            .find(|v| enabled.contains(v))
            .ok_or_else(|| {
                failure(
                    Envelope::Ows11,
                    "VersionNegotiationFailed",
                    Some("acceptVersions"),
                    "Could not determine version".to_owned(),
                )
            })?
    };
    *disabled = !enabled.contains(&selected);
    if *disabled {
        return Ok(selected);
    }
    if service == Service::Wms
        && parameters.first("VERSION").is_some()
        && let Some(wmtver) = parameters.first("WMTVER")
    {
        let wmtver = trim(wmtver).parse::<Version>().ok();
        let version = parameters
            .first("VERSION")
            .and_then(|v| trim(v).parse::<Version>().ok());
        // WMS KVP bean binding supplies WMTVER after VERSION. Its reader then
        // prefers the recognized VERSION only when WMTVER is not recognized.
        if !version.is_some_and(|v| supported.contains(&v))
            || wmtver.is_some_and(|v| supported.contains(&v))
        {
            selected = wmtver.map_or(*supported.last().unwrap(), |v| {
                supported
                    .iter()
                    .rev()
                    .find(|p| **p <= v)
                    .copied()
                    .unwrap_or(supported[0])
            });
        }
    }
    Ok(selected)
}

fn wfs_service_version(
    selected: Version,
    supported: &[Version],
    accepted: &[&str],
) -> Result<Version, Failure> {
    // The selected dispatcher bean bounds the WFS service's second negotiation.
    let provided = supported
        .iter()
        .copied()
        .filter(|v| selected.major >= 2 || v.major < 2)
        .collect::<Vec<_>>();
    let requested = accepted
        .iter()
        .map(|value| pre_ows(value, &provided).map(|_| value.parse::<Version>()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|mut e| {
            if selected.major >= 2 {
                e.envelope = Some(Envelope::Wfs20);
            }
            e
        })?;
    let requested = requested
        .into_iter()
        .collect::<Result<Vec<_>, _>>()
        .expect("validated versions");
    let selected = requested
        .iter()
        .filter(|v| provided.contains(v))
        .max()
        .copied()
        .unwrap_or_else(|| {
            let highest = requested.iter().max().expect("nonempty accept list");
            provided
                .iter()
                .rev()
                .find(|v| *v <= highest)
                .copied()
                .unwrap_or(provided[0])
        });
    Ok(selected)
}

#[cfg(test)]
pub(super) fn parse(
    id: String,
    raw: &[u8],
    hint: Option<Service>,
    wfs_202: bool,
) -> Result<RequestContext, Failure> {
    parse_configured(id, raw, hint, wfs_202, |_| Vec::new(), &mut false)
}

pub(super) fn parse_configured(
    id: String,
    raw: &[u8],
    hint: Option<Service>,
    wfs_202: bool,
    disabled_for: impl FnOnce(Service) -> Vec<String>,
    disabled: &mut bool,
) -> Result<RequestContext, Failure> {
    let parameters =
        KvpParameters::parse(raw).map_err(|e| crate::dispatch_exceptions::kvp(&e, raw, hint))?;
    let service = parameters
        .first("SERVICE")
        .map(trim)
        .filter(|v| !v.is_empty())
        .and_then(|v| v.parse().ok())
        .or(hint);
    let Some(service) = service else {
        return original(id, raw, hint);
    };
    // An explicit unsupported SERVICE must never be replaced by the path hint.
    if parameters
        .first("SERVICE")
        .is_some_and(|v| !trim(v).is_empty() && trim(v).parse::<Service>().is_err())
    {
        return original(id, raw, hint);
    }
    let operation = parameters.first("REQUEST").unwrap_or_default();
    let operation = if service == Service::Wmts {
        operation
    } else {
        trim(operation)
    };
    let disabled_versions = disabled_for(service)
        .iter()
        .filter_map(|v| v.parse::<Version>().ok())
        .collect::<Vec<_>>();
    if service == Service::Wmts
        && !operation.is_empty()
        && !["GetCapabilities", "GetTile", "GetFeatureInfo"]
            .iter()
            .any(|v| operation.eq_ignore_ascii_case(v))
    {
        *disabled = disabled_versions.contains(&"1.0.0".parse().unwrap());
        let operation = operation.to_owned();
        return Ok(unknown_gateway_operation(id, parameters, &operation));
    }
    if !operation.eq_ignore_ascii_case("GetCapabilities") {
        let context = original(id, raw, hint)?;
        *disabled = context
            .version
            .is_some_and(|v| disabled_versions.contains(&v));
        return Ok(context);
    }
    let supported = versions(service, wfs_202);
    let accepted = parameters
        .first("ACCEPTVERSIONS")
        .map(|v| {
            v.split(',')
                .map(trim)
                .filter(|v| !v.is_empty())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let enabled = supported
        .iter()
        .copied()
        .filter(|v| !disabled_versions.contains(v))
        .collect::<Vec<_>>();
    let mut selected = negotiate(
        service,
        &parameters,
        &supported,
        &accepted,
        &enabled,
        disabled,
    )?;
    if !*disabled
        && service == Service::Wfs
        && selected == "1.0.0".parse().unwrap()
        && !accepted.is_empty()
    {
        return Err(failure(
            Envelope::Wfs10,
            "InvalidParameterValue",
            Some("ACCEPTVERSIONS"),
            "Failed to bind ACCEPTVERSIONS in the WFS 1.0 GetCapabilities request".to_owned(),
        ));
    }
    if !*disabled && service == Service::Wfs && !accepted.is_empty() {
        selected = wfs_service_version(selected, &supported, &accepted)?;
    }
    let text = selected.to_string();
    validate_reader_bindings(service, &text, &parameters)?;
    let mut parameters = parameters.with_value("VERSION", &text);
    if matches!(service, Service::Wfs | Service::Wmts)
        && !parameters.values("ACCEPTVERSIONS").is_empty()
    {
        parameters = parameters.with_value("ACCEPTVERSIONS", &text);
    }
    Ok(RequestContext {
        workspace: None,
        request_id: id,
        service,
        operation: operation.to_owned(),
        version: Some(selected),
        parameters,
        encoding: RequestEncoding::Kvp,
    })
}

fn unknown_gateway_operation(
    id: String,
    parameters: KvpParameters,
    operation: &str,
) -> RequestContext {
    RequestContext {
        workspace: None,
        request_id: id,
        service: Service::Wmts,
        operation: operation.to_owned(),
        version: Some("1.0.0".parse().unwrap()),
        parameters,
        encoding: RequestEncoding::Kvp,
    }
}

fn validate_reader_bindings(
    service: Service,
    text: &str,
    parameters: &KvpParameters,
) -> Result<(), Failure> {
    if service == Service::Wfs && text == "1.0.0" && parameters.first("ACCEPTFORMATS").is_some() {
        return Err(failure(
            Envelope::Wfs10,
            "InvalidParameterValue",
            Some("ACCEPTFORMATS"),
            "Unable to bind ACCEPTFORMATS for WFS 1.0".into(),
        ));
    }
    if service == Service::Wfs
        && text == "1.1.0"
        && parameters
            .first("UPDATESEQUENCE")
            .is_some_and(|v| v.parse::<i64>().is_err())
    {
        return Err(failure(
            Envelope::Ows10,
            "NoApplicableCode",
            None,
            "Unable to bind update sequence".into(),
        ));
    }
    if service == Service::Wcs
        && parameters.first("ACCEPTFORMATS").is_some_and(|v| {
            !v.split(',')
                .any(|f| matches!(trim(f), "application/xml" | "text/xml"))
        })
    {
        return Err(failure(
            Envelope::Wcs20,
            "InvalidParameterValue",
            Some("ACCEPTFORMATS"),
            "Unsupported capabilities format".into(),
        ));
    }
    Ok(())
}

fn original(id: String, raw: &[u8], hint: Option<Service>) -> Result<RequestContext, Failure> {
    RequestContext::from_query_with_service_hint(id, raw, hint)
        .map(|mut context| {
            if context
                .parameters
                .first("SERVICE")
                .is_none_or(|v| trim(v).is_empty())
            {
                context.parameters = context
                    .parameters
                    .with_value("SERVICE", &context.service.to_string());
            }
            if context.service == Service::Wfs && context.version.is_none() {
                context.version = Some("2.0.0".parse().expect("constant version"));
                context.parameters = context.parameters.with_value("VERSION", "2.0.0");
            }
            context
        })
        .map_err(|e| crate::dispatch_exceptions::kvp(&e, raw, hint))
}

pub(super) fn xml_negotiation_failure(
    context: &RequestContext,
    disabled: &[String],
    wfs_202: bool,
) -> Option<Failure> {
    if context.encoding != RequestEncoding::Xml
        || context.service != Service::Wfs
        || !context.operation.eq_ignore_ascii_case("GetCapabilities")
        || context.version.is_some()
    {
        return None;
    }
    let accepted = context.parameters.first("ACCEPTVERSIONS")?;
    let disabled = disabled
        .iter()
        .filter_map(|v| v.parse::<Version>().ok())
        .collect::<Vec<_>>();
    let enabled = versions(Service::Wfs, wfs_202)
        .into_iter()
        .filter(|v| !disabled.contains(v))
        .collect::<Vec<_>>();
    let selected = accepted
        .split(',')
        .filter_map(|v| v.trim().parse::<Version>().ok())
        .find(|v| enabled.contains(v));
    match selected {
        None => Some(failure(
            Envelope::Ows11,
            "VersionNegotiationFailed",
            Some("acceptVersions"),
            "Could not determine version".to_owned(),
        )),
        Some(v)
            if v.major < 2
                && crate::xml_dispatch::root_namespace_is(
                    context,
                    "http://www.opengis.net/wfs/2.0",
                ) =>
        {
            Some(failure(
                Envelope::Ows10,
                "NoApplicableCode",
                None,
                "XML request binding does not match the selected service version".to_owned(),
            ))
        }
        Some(v)
            if v.major >= 2
                && crate::xml_dispatch::root_namespace_is(
                    context,
                    "http://www.opengis.net/wfs",
                ) =>
        {
            Some(failure(
                Envelope::Wfs20,
                "NoApplicableCode",
                None,
                "XML request binding does not match the selected service version".to_owned(),
            ))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse_query(query: &str) -> Result<RequestContext, Failure> {
        parse("id".into(), query.as_bytes(), None, false)
    }

    #[test]
    fn configured_dispatch_versions_preserve_reader_stage_negotiation() {
        for (service, query, list, version, denied) in [
            (
                Service::Wms,
                "REQUEST=GetCapabilities",
                "1.3.0",
                "1.1.1",
                false,
            ),
            (
                Service::Wms,
                "REQUEST=GetCapabilities&VERSION=1.3.0&WMTVER=1.1.1",
                "1.3.0",
                "1.3.0",
                true,
            ),
            (
                Service::Wms,
                "REQUEST=GetCapabilities&VERSION=1.3.0&WMTVER=1.1.1",
                "1.1.1",
                "1.1.1",
                false,
            ),
            (
                Service::Wfs,
                "REQUEST=GetCapabilities",
                "2.0.0",
                "1.1.0",
                false,
            ),
            (
                Service::Wfs,
                "REQUEST=GetCapabilities&VERSION=2.0.0&ACCEPTVERSIONS=1.1.0",
                "2.0.0",
                "2.0.0",
                true,
            ),
            (
                Service::Wfs,
                "REQUEST=GetCapabilities&VERSION=2.0.0&ACCEPTVERSIONS=1.1.0",
                "1.1.0",
                "1.1.0",
                false,
            ),
            (
                Service::Wcs,
                "REQUEST=GetCapabilities",
                "2.0.1",
                "1.0.0",
                false,
            ),
            (
                Service::Wms,
                "REQUEST=GetMap&VERSION=1.3.0&LAYERS=private",
                "1.3.0",
                "1.3.0",
                true,
            ),
        ] {
            let mut blocked = false;
            let c = parse_configured(
                "id".into(),
                query.as_bytes(),
                Some(service),
                false,
                |_| vec![list.to_owned()],
                &mut blocked,
            )
            .unwrap();
            assert_eq!(c.version, Some(version.parse().unwrap()));
            assert_eq!(blocked, denied);
        }
        let mut blocked = false;
        let e = parse_configured(
            "id".into(),
            b"SERVICE=WMS&REQUEST=GetCapabilities&ACCEPTVERSIONS=1.3.0",
            None,
            false,
            |_| vec!["1.3.0".into()],
            &mut blocked,
        )
        .unwrap_err();
        assert_eq!(e.envelope, Some(Envelope::Ows11));
        assert!(!blocked);
    }

    #[test]
    fn xml_capabilities_negotiate_only_when_versions_are_supplied() {
        let parse =
            |body: &[u8]| tastegeo_wfs::request_context_from_xml("id".into(), body, 4096).unwrap();
        let no_version = parse(
            br#"<wfs:GetCapabilities xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS"/>"#,
        );
        assert!(xml_negotiation_failure(&no_version, &["2.0.0".into()], false).is_none());
        let accepted=parse(br#"<wfs:GetCapabilities xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:ows="http://www.opengis.net/ows/1.1" service="WFS"><ows:AcceptVersions><ows:Version>1.1.0</ows:Version></ows:AcceptVersions></wfs:GetCapabilities>"#);
        assert_eq!(
            xml_negotiation_failure(&accepted, &[], false)
                .unwrap()
                .exception
                .code,
            "NoApplicableCode"
        );
        let failure = xml_negotiation_failure(&accepted, &["1.1.0".into()], false).unwrap();
        assert_eq!(failure.exception.code, "VersionNegotiationFailed");
        assert_eq!(failure.envelope, Some(Envelope::Ows11));
    }
    #[test]
    fn rejects_bad_pre_ows_versions_with_the_dispatch_envelope() {
        for service in ["WMS", "WFS", "WCS"] {
            for version in ["", "1.3", "bad", "1000.0.0", "%2B1.0.0"] {
                let e = parse_query(&format!(
                    "SERVICE={service}&REQUEST=GetCapabilities&VERSION={version}"
                ))
                .unwrap_err();
                assert_eq!(e.envelope, Some(Envelope::Ows10));
                assert_eq!(e.exception.code, "VersionNegotiationFailed");
                assert!(e.exception.locator.is_none());
            }
        }
    }
    #[test]
    fn selects_supported_predecessor_and_accept_preference() {
        for (query, version) in [
            ("SERVICE=WFS&REQUEST=GetCapabilities&VERSION=1.2.0", "1.1.0"),
            ("SERVICE=WCS&REQUEST=GetCapabilities&VERSION=0.1.0", "1.0.0"),
            ("SERVICE=WCS&REQUEST=GetCapabilities&VERSION=1.0.0", "1.0.0"),
            ("SERVICE=WCS&REQUEST=GetCapabilities", "2.0.1"),
            (
                "SERVICE=WMS&REQUEST=GetCapabilities&VERSION=100.0.0",
                "1.3.0",
            ),
            (
                "SERVICE=WMS&REQUEST=GetCapabilities&ACCEPTVERSIONS=1.1.1,1.3.0",
                "1.1.1",
            ),
            (
                "SERVICE=WFS&REQUEST=GetCapabilities&ACCEPTVERSIONS=%20",
                "2.0.0",
            ),
            (
                "SERVICE=WFS&REQUEST=GetCapabilities&VERSION=2.0.0&ACCEPTVERSIONS=9.9.9",
                "2.0.0",
            ),
        ] {
            assert_eq!(
                parse_query(query).unwrap().version,
                Some(version.parse().unwrap())
            );
        }
        let e =
            parse_query("SERVICE=WCS&REQUEST=GetCapabilities&ACCEPTVERSIONS=9.9.9").unwrap_err();
        assert_eq!(e.envelope, Some(Envelope::Ows11));
        assert_eq!(e.exception.locator.as_deref(), Some("acceptVersions"));
    }
    #[test]
    fn preserves_gateway_alias_and_legacy_reader_boundaries() {
        assert_eq!(
            parse_query("SERVICE=WMTS&REQUEST=GetCapabilities&VERSION=bad&ACCEPTVERSIONS=9.9.9")
                .unwrap()
                .version,
            Some("1.0.0".parse().unwrap())
        );
        assert_eq!(
            parse_query("SERVICE=WMS&REQUEST=GetCapabilities&VERSION=1.3.0&WMTVER=1.1.1")
                .unwrap()
                .version,
            Some("1.1.1".parse().unwrap())
        );
        let e =
            parse_query("SERVICE=WFS&REQUEST=GetCapabilities&VERSION=1.0.0&ACCEPTVERSIONS=2.0.0")
                .unwrap_err();
        assert_eq!(e.envelope, Some(Envelope::Wfs10));
        assert!(
            parse_query("SERVICE=WMTS&REQUEST=GetTile&VERSION=bad")
                .unwrap_err()
                .envelope
                .is_none()
        );
        assert_eq!(
            parse_query("SERVICE=WFS&REQUEST=GetCapabilities&VERSION=2.0.0&VERSION=1.0.0")
                .unwrap_err()
                .envelope,
            Some(Envelope::Ows10)
        );
    }
    #[test]
    fn preserves_resource_text_and_explicit_native_202_extension() {
        let c =
            parse_query("SERVICE=WMS&REQUEST=GetCapabilities&LAYERS=%20private%20&VERSION=1.3.0")
                .unwrap();
        assert_eq!(c.parameters.first("LAYERS"), Some(" private "));
        let c = parse(
            "id".into(),
            b"SERVICE=WFS&REQUEST=GetCapabilities&VERSION=9.9.9",
            None,
            true,
        )
        .unwrap();
        assert_eq!(c.version, Some("2.0.2".parse().unwrap()));
        let c = parse_query("SERVICE=WFS&REQUEST=Transaction&VERSION=2.0.0&ACCEPTVERSIONS=9.9.9")
            .unwrap();
        assert_eq!(c.parameters.first("ACCEPTVERSIONS"), Some("9.9.9"));
    }

    #[test]
    fn bounds_second_wfs_negotiation_by_the_selected_dispatcher_bean() {
        for (version, accepted, result) in [
            ("2.0.0", "1.1.0", "1.1.0"),
            ("1.1.0", "2.0.0", "1.1.0"),
            ("1.1.0", "0.1.0", "1.0.0"),
            ("2.0.0", "1.1.0,2.0.0", "2.0.0"),
        ] {
            assert_eq!(parse_query(&format!("SERVICE=WFS&REQUEST=GetCapabilities&VERSION={version}&ACCEPTVERSIONS={accepted}")).unwrap().version, Some(result.parse().unwrap()));
        }
        for (version, envelope) in [("2.0.0", Envelope::Wfs20), ("1.1.0", Envelope::Ows10)] {
            let e = parse_query(&format!(
                "SERVICE=WFS&REQUEST=GetCapabilities&VERSION={version}&ACCEPTVERSIONS=bad"
            ))
            .unwrap_err();
            assert_eq!(e.envelope, Some(envelope));
            assert_eq!(e.exception.code, "VersionNegotiationFailed");
        }
    }
}
