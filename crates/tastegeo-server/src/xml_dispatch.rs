//! Bounded XML transport metadata precedes protocol reader binding.
//! Metadata never authorizes execution: failed readers retain an error for dispatch
//! after the ordinary authentication and authorization boundary.
use crate::capabilities_negotiation::{Envelope, Failure};
use tastegeo_ogc_common::{KvpParameters, OgcException, RequestContext, RequestEncoding, Service};

pub(super) struct Prepared {
    pub context: RequestContext,
    pub error: Option<OgcException>,
}

#[derive(Default)]
struct Metadata {
    operation: String,
    namespace: String,
    service: Option<String>,
    version: Option<String>,
}

fn invalid() -> Failure {
    Failure {
        exception: OgcException {
            code: "NoApplicableCode",
            locator: None,
            message: "Unable to read XML request".into(),
        },
        envelope: Some(Envelope::Ows10),
    }
}

fn invalid_after_root(m: Option<&Metadata>) -> Failure {
    let Some(m) = m.filter(|m| m.operation != "GetCapabilities") else {
        return invalid();
    };
    let service = if m.namespace == "http://www.opengis.net/wcs/2.0" {
        Some(Service::Wcs)
    } else {
        m.service
            .as_deref()
            .and_then(|s| s.parse().ok())
            .or_else(|| namespace_service(&m.namespace))
    };
    let envelope = match service {
        Some(Service::Wfs) if m.version.as_deref() == Some("1.0.0") => Envelope::Wfs10,
        Some(Service::Wfs)
            if m.namespace == "http://www.opengis.net/wfs/2.0"
                || m.version.as_deref() == Some("2.0.0") =>
        {
            return Failure {
                exception: OgcException {
                    code: "OperationParsingFailed",
                    locator: None,
                    message: "Unable to parse XML request".into(),
                },
                envelope: Some(Envelope::Wfs20),
            };
        }
        Some(Service::Wcs) => Envelope::Wcs20,
        Some(Service::Wms)
            if m.version
                .as_deref()
                .is_some_and(|s| matches!(s, "1.0.0" | "1.1.0" | "1.1.1")) =>
        {
            Envelope::Wms11
        }
        Some(Service::Wms) => Envelope::Wms13,
        _ => Envelope::Ows10,
    };
    Failure {
        exception: OgcException {
            code: "NoApplicableCode",
            locator: None,
            message: "Unable to parse XML request".into(),
        },
        envelope: Some(envelope),
    }
}

fn metadata(body: &[u8], max: usize) -> Result<Metadata, Failure> {
    use quick_xml::{events::Event, name::ResolveResult, reader::NsReader};
    if body.is_empty() || body.len() > max {
        return Err(invalid());
    }
    let mut reader = NsReader::from_reader(body);
    let mut result = None;
    let mut depth = 0usize;
    let mut elements = 0usize;
    loop {
        let event = reader
            .read_event()
            .map_err(|_| invalid_after_root(result.as_ref()))?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                elements += 1;
                if elements > 4096 || depth > 32 {
                    return Err(invalid());
                }
                if result.is_none() {
                    let (ns, local) = reader.resolver().resolve_element(element.name());
                    let namespace = match ns {
                        ResolveResult::Bound(ns) => {
                            String::from_utf8(ns.as_ref().to_vec()).map_err(|_| invalid())?
                        }
                        ResolveResult::Unbound => String::new(),
                        ResolveResult::Unknown(_) => return Err(invalid()),
                    };
                    let mut m = Metadata {
                        operation: String::from_utf8(local.as_ref().to_vec())
                            .map_err(|_| invalid())?,
                        namespace,
                        ..Metadata::default()
                    };
                    for a in element.attributes() {
                        let a = a.map_err(|_| invalid())?;
                        let value = a
                            .decoded_and_normalized_value(
                                quick_xml::XmlVersion::Implicit1_0,
                                reader.decoder(),
                            )
                            .map_err(|_| invalid())?
                            .into_owned();
                        match a.key.as_ref() {
                            b"service" => m.service = Some(value),
                            b"version" => m.version = Some(value),
                            _ => {}
                        }
                    }
                    result = Some(m);
                } else if depth == 0 {
                    return Err(invalid());
                }
                if !empty {
                    depth += 1;
                }
            }
            Event::End(_) => depth = depth.checked_sub(1).ok_or_else(invalid)?,
            Event::DocType(_) | Event::GeneralRef(_) | Event::PI(_) => return Err(invalid()),
            Event::Eof => break,
            Event::Text(t)
                if depth == 0 && !t.decode().map_err(|_| invalid())?.trim().is_empty() =>
            {
                return Err(invalid());
            }
            Event::CData(_) if depth == 0 => return Err(invalid()),
            _ => {}
        }
    }
    if depth != 0 {
        return Err(invalid_after_root(result.as_ref()));
    }
    result.ok_or_else(invalid)
}

/// The service, when the document names one, and the operation of an XML request.
pub(super) fn operation(body: &[u8], max: usize) -> Option<(Option<String>, String)> {
    let found = metadata(body, max).ok()?;
    let service = found
        .service
        .or_else(|| namespace_service(&found.namespace).map(|one| one.to_string()));
    Some((service, found.operation))
}

fn namespace_service(namespace: &str) -> Option<Service> {
    match namespace {
        "http://www.opengis.net/wfs" | "http://www.opengis.net/wfs/2.0" => Some(Service::Wfs),
        "http://www.opengis.net/wcs"
        | "http://www.opengis.net/wcs/1.1"
        | "http://www.opengis.net/wcs/1.1.1"
        | "http://www.opengis.net/wcs/2.0" => Some(Service::Wcs),
        "http://www.opengis.net/wms" => Some(Service::Wms),
        _ => None,
    }
}

fn select_service(
    m: &Metadata,
    query: &KvpParameters,
    hint: Option<Service>,
) -> Result<Service, Failure> {
    let explicit = m.service.as_deref().or_else(|| query.first("SERVICE"));
    let service = explicit
        .and_then(|s| s.trim_matches(|c| c <= '\u{20}').parse().ok())
        .or_else(|| {
            if explicit.is_none() {
                hint.or_else(|| namespace_service(&m.namespace))
            } else {
                None
            }
        });
    let Some(service) = service else {
        return Err(Failure {
            exception: OgcException {
                code: "InvalidParameterValue",
                locator: Some("service".into()),
                message: "Could not determine service".into(),
            },
            envelope: Some(if m.namespace == "http://www.opengis.net/wcs/2.0" {
                Envelope::Wcs20
            } else {
                Envelope::Ows11
            }),
        });
    };
    Ok(service)
}

fn selected_version(
    m: &Metadata,
    query: &KvpParameters,
    service: Service,
) -> Result<tastegeo_ogc_common::Version, Failure> {
    let supplied = m.version.as_deref().or_else(|| query.first("VERSION"));
    let default = match service {
        Service::Wfs if m.namespace == "http://www.opengis.net/wfs" => "1.1.0",
        Service::Wfs => "2.0.0",
        Service::Wcs => "2.0.1",
        Service::Wms => "1.3.0",
        Service::Wmts => "1.0.0",
    };
    let mut version: tastegeo_ogc_common::Version =
        supplied.unwrap_or(default).parse().map_err(|_| Failure {
            exception: OgcException {
                code: "NoApplicableCode",
                locator: None,
                message: "Unable to bind version".into(),
            },
            envelope: Some(
                if service == Service::Wcs || m.namespace == "http://www.opengis.net/wcs/2.0" {
                    Envelope::Wcs20
                } else {
                    Envelope::Ows11
                },
            ),
        })?;
    if service == Service::Wfs
        && !matches!(
            version.to_string().as_str(),
            "1.0.0" | "1.1.0" | "2.0.0" | "2.0.2"
        )
    {
        version = default.parse().unwrap();
    }
    if service == Service::Wms {
        version = if version < "1.3.0".parse().unwrap() {
            "1.1.1"
        } else {
            "1.3.0"
        }
        .parse()
        .unwrap();
    }
    if service == Service::Wcs
        && m.namespace == "http://www.opengis.net/wcs/2.0"
        && m.operation == "GetCapabilities"
    {
        version = "2.0.1".parse().unwrap();
    }
    Ok(version)
}

pub(super) fn prepare(
    id: String,
    body: &[u8],
    query: &str,
    hint: Option<Service>,
    max: usize,
) -> Result<Prepared, Failure> {
    let m = metadata(body, max)?;
    let query = KvpParameters::parse(query.as_bytes())
        .map_err(|e| crate::dispatch_exceptions::kvp(&e, query.as_bytes(), hint))?;
    let service = select_service(&m, &query, hint)?;
    let version = selected_version(&m, &query, service)?;
    let operation = if known_operation(service, &m.operation) {
        m.operation.as_str()
    } else {
        query.first("REQUEST").unwrap_or(&m.operation)
    };
    let parameters = KvpParameters::parse(b"")
        .expect("empty parameters")
        .with_value("SERVICE", &service.to_string())
        .with_value("REQUEST", operation)
        .with_value("VERSION", &version.to_string())
        .with_value("XMLNS", &format!("_transport={}", m.namespace))
        .with_value("XML_ROOT_NAMESPACE", &m.namespace);
    let fallback = RequestContext {
        workspace: None,
        request_id: id.clone(),
        service,
        operation: operation.to_owned(),
        version: Some(version),
        parameters,
        encoding: RequestEncoding::Xml,
    };
    if let Some(prepared) = reader_override(&m, &query, &fallback) {
        return Ok(prepared);
    }
    let parsed = match service {
        Service::Wfs => tastegeo_wfs::request_context_from_xml(id, body, max)
            .map_err(|e| crate::wfs_exception(&e)),
        Service::Wcs => {
            tastegeo_wcs::request_context_from_xml(id, body, max).map_err(crate::wcs_xml_exception)
        }
        _ => Err(OgcException {
            code: "NoApplicableCode",
            locator: None,
            message: "Unable to bind XML request".into(),
        }),
    };
    if !known_operation(service, &m.operation) {
        return Ok(Prepared {
            context: fallback,
            error: Some(OgcException {
                code: "OperationNotSupported",
                locator: Some(m.operation.clone()),
                message: format!("No such operation: {}", m.operation),
            }),
        });
    }
    match parsed {
        Ok(mut context) if context.service == service => {
            context.parameters = context
                .parameters
                .with_value("XML_ROOT_NAMESPACE", &m.namespace);
            apply_reader_version(&m, &query, &mut context, version);
            Ok(Prepared {
                context,
                error: None,
            })
        }
        Err(error)
            if service == Service::Wfs
                && (error.code == "OperationParsingFailed"
                    || error.code == "InvalidParameterValue") =>
        {
            Ok(Prepared {
                context: fallback,
                error: Some(error),
            })
        }
        _ => Ok(Prepared {
            context: fallback,
            error: Some(binding_error(&m, service, version, m.version.as_deref())),
        }),
    }
}

pub(super) fn root_namespace_is(context: &RequestContext, namespace: &str) -> bool {
    match context.parameters.first("XML_ROOT_NAMESPACE") {
        Some(root) => root == namespace,
        // Protocol reader contexts constructed directly by internal callers predate
        // transport metadata. Dispatch always supplies the actual resolved root.
        None => context.parameters.values("XMLNS").iter().any(|value| {
            value
                .rsplit_once('=')
                .is_some_and(|(_, uri)| uri == namespace)
        }),
    }
}

fn apply_reader_version(
    m: &Metadata,
    query: &KvpParameters,
    context: &mut RequestContext,
    version: tastegeo_ogc_common::Version,
) {
    if m.operation == "GetCapabilities" && m.version.is_none() && query.first("VERSION").is_none() {
        // The 1.x reader supplies 1.1.0 when neither VERSION nor AcceptVersions
        // is supplied. This is not an explicit disabled-version request.
        if context.service == Service::Wfs
            && m.namespace == "http://www.opengis.net/wfs"
            && context.parameters.first("ACCEPTVERSIONS").is_none()
        {
            context.version = Some("1.1.0".parse().unwrap());
        }
        return;
    }
    context.version = Some(version);
    context.parameters = context
        .parameters
        .with_value("VERSION", &version.to_string());
}

fn deferred(context: &RequestContext, code: &'static str, locator: Option<String>) -> Prepared {
    Prepared {
        context: context.clone(),
        error: Some(OgcException {
            code,
            locator,
            message: "Unable to bind XML request".into(),
        }),
    }
}

fn version_override(m: &Metadata, context: &RequestContext) -> Option<Prepared> {
    if context.service == Service::Wfs {
        if m.namespace == "http://www.opengis.net/wfs/2.0"
            && context.version.is_some_and(|v| v.major < 2)
        {
            return Some(deferred(context, "NoApplicableCode", None));
        }
        if m.operation != "GetCapabilities"
            && m.version
                .as_deref()
                .is_some_and(|s| !matches!(s, "1.0.0" | "1.1.0" | "2.0.0" | "2.0.2"))
        {
            return Some(deferred(
                context,
                "OperationProcessingFailed",
                Some(m.operation.clone()),
            ));
        }
    }
    if context.service == Service::Wcs
        && m.namespace == "http://www.opengis.net/wcs/2.0"
        && m.operation != "GetCapabilities"
        && m.version.as_deref().is_some_and(|s| s != "2.0.1")
    {
        return Some(deferred(context, "NoApplicableCode", None));
    }
    None
}

fn reader_override(
    m: &Metadata,
    query: &KvpParameters,
    context: &RequestContext,
) -> Option<Prepared> {
    let service = context.service;
    if context.operation != m.operation {
        return Some(
            if service == Service::Wfs && known_operation(service, &context.operation) {
                deferred(context, "MissingParameterValue", None)
            } else {
                deferred(
                    context,
                    "OperationNotSupported",
                    Some(context.operation.clone()),
                )
            },
        );
    }
    if let Some(prepared) = version_override(m, context) {
        return Some(prepared);
    }
    if service == Service::Wfs && m.operation == "GetCapabilities" && m.version.is_none() {
        let native = if m.namespace == "http://www.opengis.net/wfs" {
            "1.1.0"
        } else {
            "2.0.0"
        };
        if query.first("VERSION").is_some_and(|v| v != native) {
            return Some(deferred(context, "NoApplicableCode", None));
        }
    }
    if service == Service::Wcs
        && m.namespace != "http://www.opengis.net/wcs/2.0"
        && let Some(value) = query.first("SERVICE").filter(|v| *v != "WCS")
    {
        return Some(deferred(
            context,
            "InvalidParameterValue",
            Some(value.to_owned()),
        ));
    }
    if service == Service::Wcs && m.namespace == "http://www.opengis.net/wcs/2.0" {
        if m.operation == "GetCapabilities" && m.service.as_deref().is_some_and(|s| s != "WCS") {
            return Some(deferred(context, "NoApplicableCode", None));
        }
        if matches!(m.operation.as_str(), "DescribeCoverage" | "GetCoverage") {
            if m.version.is_none() {
                return Some(deferred(
                    context,
                    "MissingParameterValue",
                    Some("version".into()),
                ));
            }
            if let Some(value) = m.service.as_deref().filter(|v| *v != "WCS") {
                return Some(deferred(
                    context,
                    "InvalidParameterValue",
                    Some(value.to_owned()),
                ));
            }
        }
    }
    if service == Service::Wms && query.iter().any(|(k, _)| k != "SERVICE") {
        if m.operation == "GetCapabilities" && m.namespace == "http://www.opengis.net/wms" {
            let mut c = context.clone();
            c.parameters = query
                .with_value("SERVICE", "WMS")
                .with_value("REQUEST", "GetCapabilities");
            let requested = query
                .first("VERSION")
                .and_then(|v| v.parse::<tastegeo_ogc_common::Version>().ok());
            let version = if requested.is_some_and(|v| v < "1.3.0".parse().unwrap()) {
                "1.1.1"
            } else {
                "1.3.0"
            };
            c.version = Some(version.parse().unwrap());
            c.parameters = c.parameters.with_value("VERSION", version);
            return Some(Prepared {
                context: c,
                error: None,
            });
        }
        if m.operation == "GetMap"
            && ["LAYERS", "BBOX", "WIDTH", "HEIGHT", "FORMAT"]
                .iter()
                .any(|k| query.first(k).is_none())
        {
            return Some(deferred(context, "MissingOrInvalidParameter", None));
        }
    }
    None
}

fn known_operation(service: Service, operation: &str) -> bool {
    match service {
        Service::Wfs => matches!(
            operation,
            "GetCapabilities"
                | "DescribeFeatureType"
                | "GetFeature"
                | "GetPropertyValue"
                | "Transaction"
                | "LockFeature"
                | "GetFeatureWithLock"
                | "CreateStoredQuery"
                | "DropStoredQuery"
                | "ListStoredQueries"
                | "DescribeStoredQueries"
        ),
        Service::Wcs => matches!(
            operation,
            "GetCapabilities" | "DescribeCoverage" | "GetCoverage"
        ),
        Service::Wms => matches!(
            operation,
            "GetCapabilities" | "GetMap" | "GetFeatureInfo" | "GetLegendGraphic" | "DescribeLayer"
        ),
        Service::Wmts => matches!(operation, "GetCapabilities" | "GetTile" | "GetFeatureInfo"),
    }
}

fn binding_error(
    m: &Metadata,
    service: Service,
    version: tastegeo_ogc_common::Version,
    supplied: Option<&str>,
) -> OgcException {
    let (code, locator) = match service {
        Service::Wfs if version.major >= 2 && m.operation == "GetFeature" => {
            ("OperationProcessingFailed", Some("GetFeature"))
        }
        Service::Wcs
            if m.namespace == "http://www.opengis.net/wcs/2.0"
                && supplied.is_none()
                && m.operation != "GetCapabilities" =>
        {
            ("MissingParameterValue", Some("version"))
        }
        Service::Wcs
            if m.namespace == "http://www.opengis.net/wcs/2.0"
                && m.operation == "DescribeCoverage" =>
        {
            ("emptyCoverageIdList", Some("coverageId"))
        }
        _ => ("NoApplicableCode", None),
    };
    OgcException {
        code,
        locator: locator.map(str::to_owned),
        message: "Unable to bind XML request".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsupported_xml_cannot_execute_a_query_fallback_transaction() {
        let body=br#"<wfs:Unknown xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0"/>"#;
        let p = prepare(
            "id".into(),
            body,
            "REQUEST=Transaction",
            Some(Service::Wfs),
            4096,
        )
        .unwrap();
        assert_eq!(p.context.operation, "Transaction");
        assert_eq!(p.error.unwrap().code, "MissingParameterValue");
        let body=br#"<wcs:DescribeCoverage xmlns:wcs="http://www.opengis.net/wcs/2.0" service="WMS" version="2.0.1"/>"#;
        let p = prepare("id".into(), body, "", Some(Service::Wcs), 4096).unwrap();
        assert_eq!(p.context.service, Service::Wms);
        assert_eq!(
            p.error.unwrap().locator.as_deref(),
            Some("DescribeCoverage")
        );
    }

    #[test]
    fn version_profiles_and_wcs_query_binding_remain_separate() {
        let bad=br#"<wfs:GetCapabilities xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="bad"/>"#;
        let Err(error) = prepare("id".into(), bad, "", Some(Service::Wfs), 4096) else {
            panic!("invalid version accepted")
        };
        assert_eq!(error.envelope, Some(Envelope::Ows11));
        let future=br#"<wfs:GetCapabilities xmlns:wfs="http://www.opengis.net/wfs" service="WFS" version="9.9.9"/>"#;
        let p = prepare("id".into(), future, "", Some(Service::Wfs), 4096).unwrap();
        assert_eq!(p.context.version.unwrap().to_string(), "1.1.0");
        assert!(p.error.is_none());
        let old = br#"<wcs:GetCapabilities xmlns:wcs="http://www.opengis.net/wcs" service="WCS"/>"#;
        let p = prepare(
            "id".into(),
            old,
            "SERVICE=WFS&REQUEST=GetFeature&VERSION=1.0.0",
            Some(Service::Wcs),
            4096,
        )
        .unwrap();
        assert_eq!(p.error.unwrap().locator.as_deref(), Some("WFS"));
        let v2 =
            br#"<wcs:GetCapabilities xmlns:wcs="http://www.opengis.net/wcs/2.0" service="WCS"/>"#;
        let p = prepare(
            "id".into(),
            v2,
            "SERVICE=WFS&REQUEST=GetFeature&VERSION=1.0.0",
            Some(Service::Wcs),
            4096,
        )
        .unwrap();
        assert_eq!(p.context.version.unwrap().to_string(), "2.0.1");
        assert!(p.error.is_none());
    }

    #[test]
    fn unspecified_capability_version_keeps_reader_negotiation() {
        for (namespace, service) in [
            ("http://www.opengis.net/wfs", Service::Wfs),
            ("http://www.opengis.net/wfs/2.0", Service::Wfs),
            ("http://www.opengis.net/wcs/2.0", Service::Wcs),
        ] {
            let body =
                format!("<s:GetCapabilities xmlns:s=\"{namespace}\" service=\"{service}\"/>");
            let prepared = prepare("id".into(), body.as_bytes(), "", Some(service), 4096).unwrap();
            assert!(prepared.error.is_none());
            assert_eq!(
                prepared.context.version.map(|v| v.to_string()),
                (namespace == "http://www.opengis.net/wfs").then(|| "1.1.0".to_owned())
            );
            assert!(prepared.context.parameters.first("VERSION").is_none());
            assert!(root_namespace_is(&prepared.context, namespace));
        }
    }

    #[test]
    fn malformed_or_unsafe_transport_never_produces_an_executable_context() {
        for body in [
            "<broken",
            "<a/><b/>",
            "<a><b></a>",
            "<!DOCTYPE a [<!ENTITY e SYSTEM 'file:///not-read'>]><a>&e;</a>",
            "<a service='WFS' service='WMS'/>",
            "<a xmlns:wfs='urn:wrong'><wfs:GetFeature/></a>",
        ] {
            let result = prepare("id".into(), body.as_bytes(), "", None, 4096);
            assert!(result.is_err(), "{body}");
        }
        assert!(prepare("id".into(), b"<GetFeature/>", "", Some(Service::Wfs), 4).is_err());
    }

    #[test]
    fn body_metadata_overrides_query_and_failed_reader_remains_deferred() {
        let body=br#"<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0"/>"#;
        let p = prepare(
            "id".into(),
            body,
            "SERVICE=WMS&VERSION=1.1.1",
            Some(Service::Wms),
            4096,
        )
        .unwrap();
        assert_eq!(p.context.service, Service::Wfs);
        assert_eq!(p.context.version.unwrap().to_string(), "2.0.0");
        assert_eq!(p.error.unwrap().locator.as_deref(), Some("GetFeature"));
        let body = br#"<wfs:DefinitelyUnknown xmlns:wfs="http://www.opengis.net/wfs"/>"#;
        let p = prepare("id".into(), body, "", Some(Service::Wfs), 4096).unwrap();
        assert_eq!(p.context.version.unwrap().to_string(), "1.1.0");
        assert_eq!(p.error.unwrap().code, "OperationNotSupported");
    }
}
