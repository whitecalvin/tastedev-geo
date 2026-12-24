#![doc = "OWS request parsing, version negotiation, and protocol-neutral exception models."]
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt::{Display, Formatter};
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Stable internal identifier used by workspace wiring.
pub const COMPONENT: &str = "ogc_common";

/// Protocol-neutral OWS provider/contact metadata imported from the catalog.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceProvider {
    pub name: String,
    pub individual_name: String,
    pub position_name: String,
    pub voice: String,
    pub facsimile: String,
    pub delivery_point: String,
    pub city: String,
    pub administrative_area: String,
    pub postal_code: String,
    pub country: String,
    pub email: String,
}

/// OGC services in the first compatibility profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Service {
    Wms,
    Wfs,
    Wmts,
    Wcs,
}

impl FromStr for Service {
    type Err = ParseError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.to_ascii_uppercase().as_str() {
            "WMS" => Ok(Self::Wms),
            "WFS" => Ok(Self::Wfs),
            "WMTS" => Ok(Self::Wmts),
            "WCS" => Ok(Self::Wcs),
            _ => Err(ParseError::UnsupportedService),
        }
    }
}

impl Display for Service {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Wms => "WMS",
            Self::Wfs => "WFS",
            Self::Wmts => "WMTS",
            Self::Wcs => "WCS",
        })
    }
}

/// Three-component OGC protocol version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Version {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}

impl FromStr for Version {
    type Err = ParseError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let parts = value.split('.').collect::<Vec<_>>();
        if parts.len() != 3 || parts.iter().any(|part| part.is_empty()) {
            return Err(ParseError::InvalidVersion);
        }
        Ok(Self {
            major: parts[0].parse().map_err(|_| ParseError::InvalidVersion)?,
            minor: parts[1].parse().map_err(|_| ParseError::InvalidVersion)?,
            patch: parts[2].parse().map_err(|_| ParseError::InvalidVersion)?,
        })
    }
}

impl Display for Version {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// Case-insensitive KVP collection retaining values for non-common parameters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KvpParameters(BTreeMap<String, Vec<String>>);

impl KvpParameters {
    /// Parses percent-encoded query parameters without treating `+` or `%xx` manually.
    ///
    /// # Errors
    ///
    /// Returns an error if a common single-valued parameter is repeated with
    /// conflicting values. Equivalent repeats are collapsed for compatibility
    /// with operation URLs that already bind a common parameter.
    pub fn parse(query: &[u8]) -> Result<Self, ParseError> {
        let mut values = BTreeMap::<String, Vec<String>>::new();
        for (key, value) in form_urlencoded::parse(query) {
            values
                .entry(key.to_ascii_uppercase())
                .or_default()
                .push(value.into_owned());
        }
        for parameter in [
            "SERVICE",
            "REQUEST",
            "VERSION",
            "WMTVER",
            "ACCEPTVERSIONS",
            "UPDATESEQUENCE",
        ] {
            if let Some(entries) = values.get_mut(parameter)
                && entries.len() > 1
            {
                let first = &entries[0];
                let equivalent = entries.iter().skip(1).all(|value| {
                    if matches!(parameter, "SERVICE" | "REQUEST") {
                        value.eq_ignore_ascii_case(first)
                    } else {
                        value == first
                    }
                });
                if !equivalent {
                    return Err(ParseError::DuplicateParameter {
                        name: parameter.to_owned(),
                        values: entries.clone(),
                    });
                }
                entries.truncate(1);
            }
        }
        Ok(Self(values))
    }

    #[must_use]
    pub fn first(&self, name: &str) -> Option<&str> {
        self.0
            .get(&name.to_ascii_uppercase())
            .and_then(|values| values.first())
            .map(String::as_str)
    }

    #[must_use]
    pub fn values(&self, name: &str) -> &[String] {
        self.0
            .get(&name.to_ascii_uppercase())
            .map_or(&[], Vec::as_slice)
    }

    /// A copy with `name` set to the single `value` (what was there is replaced).
    #[must_use]
    pub fn with_value(&self, name: &str, value: &str) -> Self {
        let mut values = self.0.clone();
        values.insert(name.to_ascii_uppercase(), vec![value.to_owned()]);
        Self(values)
    }

    /// A copy without the parameter `name`.
    #[must_use]
    pub fn without(&self, name: &str) -> Self {
        let mut values = self.0.clone();
        values.remove(&name.to_ascii_uppercase());
        Self(values)
    }

    /// The parameters by upper-case name, in name order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &[String])> {
        self.0
            .iter()
            .map(|(name, values)| (name.as_str(), values.as_slice()))
    }
}

/// Trusted transport shape assigned by the protocol adapter rather than request parameters.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RequestEncoding {
    #[default]
    Kvp,
    Xml,
}

/// Protocol-neutral request information passed from HTTP to service handlers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestContext {
    /// Trusted virtual service path scope, never assigned from a client query.
    pub workspace: Option<String>,
    pub request_id: String,
    pub service: Service,
    pub operation: String,
    pub version: Option<Version>,
    pub parameters: KvpParameters,
    pub encoding: RequestEncoding,
}

impl RequestContext {
    /// Builds a context from an HTTP query after validating required common fields.
    ///
    /// # Errors
    ///
    /// Returns a parse error for missing, empty, duplicate, or invalid common parameters.
    pub fn from_query(request_id: String, query: &[u8]) -> Result<Self, ParseError> {
        Self::from_query_with_service_hint(request_id, query, None)
    }

    /// Builds a context while allowing a path-bound endpoint to supply its service.
    ///
    /// `GeoServer` accepts an empty `SERVICE` value on service-specific paths such
    /// as `/wms`; generic dispatch remains strict when no hint is supplied.
    ///
    /// # Errors
    ///
    /// Returns a parse error for missing service without a hint or other invalid common parameters.
    pub fn from_query_with_service_hint(
        request_id: String,
        query: &[u8],
        service_hint: Option<Service>,
    ) -> Result<Self, ParseError> {
        let parameters = KvpParameters::parse(query)?;
        let service = match parameters
            .first("SERVICE")
            .map(dispatcher_trim)
            .filter(|value| !value.is_empty())
        {
            Some(value) => value.parse()?,
            None => service_hint.ok_or(ParseError::MissingParameter("SERVICE"))?,
        };
        let operation = required(&parameters, "REQUEST")?;
        // GeoWebCache's WMTS gateway keeps operation whitespace significant,
        // unlike GeoServer Dispatcher. Preserve that measured path contract.
        let operation = if service == Service::Wmts {
            operation
        } else {
            dispatcher_trim(operation)
        };
        if operation.is_empty() {
            return Err(ParseError::MissingParameter("REQUEST"));
        }
        let version = parameters
            .first("VERSION")
            .or_else(|| parameters.first("WMTVER"))
            .map(dispatcher_trim)
            .filter(|value| !value.is_empty())
            .map(str::parse)
            .transpose()?;
        Ok(Self {
            workspace: None,
            request_id,
            service,
            operation: operation.to_owned(),
            version,
            parameters,
            encoding: RequestEncoding::Kvp,
        })
    }
}

// Java String.trim(), not Unicode whitespace: NBSP and other resource text must
// not acquire a different interpretation across authentication and dispatch.
fn dispatcher_trim(value: &str) -> &str {
    value.trim_matches(|character| character <= '\u{20}')
}

fn required<'a>(parameters: &'a KvpParameters, name: &'static str) -> Result<&'a str, ParseError> {
    parameters
        .first(name)
        .filter(|value| !value.is_empty())
        .ok_or(ParseError::MissingParameter(name))
}

#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum ParseError {
    #[error("required parameter is missing: {0}")]
    MissingParameter(&'static str),
    #[error("single-valued parameter is repeated: {name}")]
    DuplicateParameter { name: String, values: Vec<String> },
    #[error("service is unsupported")]
    UnsupportedService,
    #[error("version is invalid")]
    InvalidVersion,
}

/// The exception code of a request whose data store is away for now; answered with HTTP 503.
pub const STORE_UNAVAILABLE: &str = "ServiceUnavailable";

/// Safe, service-neutral representation of an OGC exception.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OgcException {
    pub code: &'static str,
    pub locator: Option<String>,
    pub message: String,
}

impl OgcException {
    #[must_use]
    pub fn from_parse_error(error: &ParseError) -> Self {
        match error {
            ParseError::MissingParameter(name) => Self {
                code: "MissingParameterValue",
                locator: Some((*name).to_owned()),
                message: error.to_string(),
            },
            ParseError::DuplicateParameter { name, values } => Self {
                code: "InvalidParameterValue",
                locator: Some(name.to_ascii_lowercase()),
                message: format!(
                    "Single value expected for request parameter {} but instead found: [{}]",
                    name.to_ascii_lowercase(),
                    values.join(", ")
                ),
            },
            ParseError::UnsupportedService => Self {
                code: "InvalidParameterValue",
                locator: Some("SERVICE".to_owned()),
                message: error.to_string(),
            },
            ParseError::InvalidVersion => Self {
                code: "InvalidParameterValue",
                locator: Some("VERSION".to_owned()),
                message: error.to_string(),
            },
        }
    }

    #[must_use]
    pub fn to_xml(&self) -> String {
        let locator = self.locator.as_ref().map_or_else(String::new, |value| {
            format!(" locator=\"{}\"", escape_xml(value))
        });
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><ows:ExceptionReport xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:ows=\"http://www.opengis.net/ows\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" version=\"1.0.0\" xsi:schemaLocation=\"http://www.opengis.net/ows http://schemas.opengis.net/ows/1.0.0/owsExceptionReport.xsd\"><ows:Exception exceptionCode=\"{}\"{}><ows:ExceptionText>{}</ows:ExceptionText></ows:Exception></ows:ExceptionReport>",
            escape_xml(self.code),
            locator,
            escape_xml(&self.message)
        )
    }

    /// Serializes an OWS 1.1 exception report with the service protocol version.
    #[must_use]
    pub fn to_ows_11_xml(&self, version: &str) -> String {
        let locator = self.locator.as_ref().map_or_else(String::new, |value| {
            format!(" locator=\"{}\"", escape_xml(value))
        });
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><ows:ExceptionReport xmlns:ows=\"http://www.opengis.net/ows/1.1\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" version=\"{}\" xsi:schemaLocation=\"http://www.opengis.net/ows/1.1 http://schemas.opengis.net/ows/1.1.0/owsExceptionReport.xsd\"><ows:Exception exceptionCode=\"{}\"{}><ows:ExceptionText>{}</ows:ExceptionText></ows:Exception></ows:ExceptionReport>",
            escape_xml(version),
            escape_xml(self.code),
            locator,
            escape_xml(&self.message)
        )
    }

    /// Serializes the OWS 2.0 envelope used by WCS 2 service validation.
    #[must_use]
    pub fn to_ows_20_xml(&self) -> String {
        let locator = self.locator.as_ref().map_or_else(String::new, |value| {
            format!(" locator=\"{}\"", escape_xml(value))
        });
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><ows:ExceptionReport xmlns:ows=\"http://www.opengis.net/ows/2.0\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" version=\"2.0.0\" xsi:schemaLocation=\"http://www.opengis.net/ows/2.0 http://schemas.opengis.net/ows/2.0/owsExceptionReport.xsd\"><ows:Exception exceptionCode=\"{}\"{}><ows:ExceptionText>{}</ows:ExceptionText></ows:Exception></ows:ExceptionReport>",
            escape_xml(self.code),
            locator,
            escape_xml(&self.message)
        )
    }

    /// Serializes the WMS-specific service exception envelope used by WMS 1.x.
    #[must_use]
    pub fn to_wms_xml(&self, version: &str) -> String {
        let code = if self.code == "NoApplicableCode" {
            String::new()
        } else {
            format!(" code=\"{}\"", escape_xml(self.code))
        };
        let locator = self.locator.as_ref().map_or_else(String::new, |value| {
            format!(" locator=\"{}\"", escape_xml(value))
        });
        if version == "1.1.1" {
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?><!DOCTYPE ServiceExceptionReport SYSTEM \"http://schemas.opengis.net/wms/1.1.1/exception_1_1_1.dtd\"><ServiceExceptionReport version=\"1.1.1\"><ServiceException{}{}>{}</ServiceException></ServiceExceptionReport>",
                code,
                locator,
                escape_xml(&self.message)
            )
        } else {
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?><ServiceExceptionReport xmlns=\"http://www.opengis.net/ogc\" version=\"{}\"><ServiceException{}{}>{}</ServiceException></ServiceExceptionReport>",
                escape_xml(version),
                code,
                locator,
                escape_xml(&self.message)
            )
        }
    }

    /// Serializes the legacy OGC service-exception envelope required by WFS 1.0.
    #[must_use]
    pub fn to_wfs_100_xml(&self) -> String {
        let code = if self.code == "NoApplicableCode" {
            String::new()
        } else {
            format!(" code=\"{}\"", escape_xml(self.code))
        };
        let locator = self.locator.as_ref().map_or_else(String::new, |value| {
            format!(" locator=\"{}\"", escape_xml(value))
        });
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><ogc:ServiceExceptionReport xmlns:ogc=\"http://www.opengis.net/ogc\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" version=\"1.2.0\" xsi:schemaLocation=\"http://www.opengis.net/ogc http://schemas.opengis.net/wfs/1.0.0/OGC-exception.xsd\"><ogc:ServiceException{}{}>{}</ogc:ServiceException></ogc:ServiceExceptionReport>",
            code,
            locator,
            escape_xml(&self.message)
        )
    }

    /// Serializes the unqualified legacy service-exception envelope used by WCS 1.0.
    #[must_use]
    pub fn to_wcs_100_xml(&self) -> String {
        let locator = self.locator.as_ref().map_or_else(String::new, |value| {
            format!(" locator=\"{}\"", escape_xml(value))
        });
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><ServiceExceptionReport version=\"1.2.0\"><ServiceException code=\"{}\"{}>{}</ServiceException></ServiceExceptionReport>",
            escape_xml(self.code),
            locator,
            escape_xml(&self.message)
        )
    }
}

fn escape_xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uncoded_service_errors_omit_the_optional_legacy_code_only() {
        let e = OgcException {
            code: "NoApplicableCode",
            locator: None,
            message: "safe <binding> error".into(),
        };
        for xml in [
            e.to_wms_xml("1.1.1"),
            e.to_wms_xml("1.3.0"),
            e.to_wfs_100_xml(),
        ] {
            assert!(!xml.contains(" code="));
            assert!(xml.contains("safe &lt;binding&gt; error"));
        }
        assert!(e.to_xml().contains("exceptionCode=\"NoApplicableCode\""));
    }

    #[test]
    fn parses_case_insensitive_common_parameters_and_percent_encoding() {
        let context = RequestContext::from_query(
            "id".to_owned(),
            b"service=wms&request=GetMap&version=1.3.0&layers=a%20b",
        )
        .unwrap();
        assert_eq!(context.service, Service::Wms);
        assert_eq!(context.parameters.first("LAYERS"), Some("a b"));
    }

    #[test]
    fn rejects_duplicate_common_parameter() {
        assert_eq!(
            KvpParameters::parse(b"SERVICE=WMS&SERVICE=WFS"),
            Err(ParseError::DuplicateParameter {
                name: "SERVICE".to_owned(),
                values: vec!["WMS".to_owned(), "WFS".to_owned()],
            })
        );
    }

    #[test]
    fn accepts_equivalent_duplicate_common_parameter() {
        let parameters = KvpParameters::parse(b"SERVICE=WMS&SeRvIcE=wms&REQUEST=GetMap").unwrap();
        assert_eq!(parameters.values("SERVICE"), &["WMS"]);
        assert_eq!(parameters.first("REQUEST"), Some("GetMap"));
    }

    #[test]
    fn duplicate_parameter_exception_matches_ows_reference_contract() {
        let error = KvpParameters::parse(b"SERVICE=WMS&SERVICE=WFS").unwrap_err();
        let exception = OgcException::from_parse_error(&error);
        assert_eq!(exception.locator.as_deref(), Some("service"));
        assert_eq!(
            exception.message,
            "Single value expected for request parameter service but instead found: [WMS, WFS]"
        );
        let xml = exception.to_xml();
        assert!(xml.contains("version=\"1.0.0\""));
        assert!(xml.contains("xsi:schemaLocation="));
    }

    #[test]
    fn exception_xml_escapes_untrusted_values() {
        let exception = OgcException {
            code: "InvalidParameterValue",
            locator: Some("<x>".to_owned()),
            message: "bad & <secret>".to_owned(),
        };
        let xml = exception.to_xml();
        assert!(xml.contains("&lt;x&gt;"));
        assert!(xml.contains("bad &amp; &lt;secret&gt;"));
        assert!(!xml.contains("<secret>"));
    }

    #[test]
    fn serializes_ows_11_exception_with_service_version() {
        let exception = OgcException {
            code: "InvalidParameterValue",
            locator: Some("TYPE_NAMES".to_owned()),
            message: "invalid feature type".to_owned(),
        };
        let xml = exception.to_ows_11_xml("2.0.0");
        assert!(xml.contains("xmlns:ows=\"http://www.opengis.net/ows/1.1\""));
        assert!(xml.contains("version=\"2.0.0\""));
        assert!(xml.contains("locator=\"TYPE_NAMES\""));
        assert!(xml.contains("ows/1.1.0/owsExceptionReport.xsd"));
    }

    #[test]
    fn ows_20_exception_preserves_empty_locator_and_escapes_fields() {
        let exception = OgcException {
            code: "InvalidParameterValue",
            locator: Some(String::new()),
            message: "expected <WCS> & service".to_owned(),
        };
        let xml = exception.to_ows_20_xml();
        assert!(xml.contains("xmlns:ows=\"http://www.opengis.net/ows/2.0\""));
        assert!(xml.contains("version=\"2.0.0\""));
        assert!(xml.contains("locator=\"\""));
        assert!(xml.contains("expected &lt;WCS&gt; &amp; service"));
        assert!(xml.contains("ows/2.0/owsExceptionReport.xsd"));
    }

    #[test]
    fn service_specific_endpoint_accepts_empty_service_value() {
        let context = RequestContext::from_query_with_service_hint(
            "id".to_owned(),
            b"SERVICE=&REQUEST=GetCapabilities",
            Some(Service::Wms),
        )
        .unwrap();
        assert_eq!(context.service, Service::Wms);
    }

    #[test]
    fn dispatcher_trims_common_fields_without_changing_resource_values() {
        for service in [Service::Wms, Service::Wfs, Service::Wcs] {
            let query = format!(
                "SERVICE=%20{service}%09&REQUEST=%20GetCapabilities%0D%0A&VERSION=%201.0.0%20&LAYERS=%20private%20"
            );
            let context = RequestContext::from_query_with_service_hint(
                "trim".to_owned(),
                query.as_bytes(),
                Some(service),
            )
            .unwrap();
            assert_eq!(context.service, service);
            assert_eq!(context.operation, "GetCapabilities");
            assert_eq!(context.version, Some("1.0.0".parse().unwrap()));
            assert_eq!(context.parameters.first("LAYERS"), Some(" private "));
        }
    }

    #[test]
    fn blank_service_uses_only_trusted_hint_and_blank_operation_is_missing() {
        let query = b"SERVICE=%20%09&REQUEST=GetCapabilities&VERSION=1.3.0";
        assert_eq!(
            RequestContext::from_query("id".to_owned(), query),
            Err(ParseError::MissingParameter("SERVICE"))
        );
        assert_eq!(
            RequestContext::from_query_with_service_hint(
                "id".to_owned(),
                query,
                Some(Service::Wms)
            )
            .unwrap()
            .service,
            Service::Wms
        );
        assert_eq!(
            RequestContext::from_query("id".to_owned(), b"SERVICE=WFS&REQUEST=%20%09"),
            Err(ParseError::MissingParameter("REQUEST"))
        );
    }

    #[test]
    fn normalization_preserves_duplicate_and_non_ascii_whitespace_rejection() {
        assert!(matches!(
            KvpParameters::parse(b"SERVICE=WMS&SERVICE=%20WMS%20"),
            Err(ParseError::DuplicateParameter { .. })
        ));
        assert_eq!(
            RequestContext::from_query(
                "id".to_owned(),
                b"SERVICE=%C2%A0WMS%C2%A0&REQUEST=GetCapabilities"
            ),
            Err(ParseError::UnsupportedService)
        );
        let wmts = RequestContext::from_query_with_service_hint(
            "id".to_owned(),
            b"SERVICE=%20WMTS%20&REQUEST=%20GetCapabilities%20&VERSION=%201.0.0%20",
            Some(Service::Wmts),
        )
        .unwrap();
        assert_eq!(wmts.operation, " GetCapabilities ");
        assert_eq!(wmts.version, Some("1.0.0".parse().unwrap()));
    }

    #[test]
    fn context_accepts_legacy_wmtver_but_version_takes_precedence() {
        let legacy = RequestContext::from_query_with_service_hint(
            "legacy".to_owned(),
            b"REQUEST=capabilities&WMTVER=1.1.1",
            Some(Service::Wms),
        )
        .unwrap();
        assert_eq!(legacy.operation, "capabilities");
        assert_eq!(legacy.version, Some("1.1.1".parse().unwrap()));

        let preferred = RequestContext::from_query_with_service_hint(
            "preferred".to_owned(),
            b"REQUEST=GetCapabilities&WMTVER=1.3.0&VERSION=1.1.1",
            Some(Service::Wms),
        )
        .unwrap();
        assert_eq!(preferred.version, Some("1.1.1".parse().unwrap()));
    }

    #[test]
    fn wms_exception_uses_direct_service_exception_text_and_escapes_fields() {
        let exception = OgcException {
            code: "Missing&Invalid",
            locator: Some("WIDTH<HEIGHT".to_owned()),
            message: "missing or invalid <size>".to_owned(),
        };
        let xml = exception.to_wms_xml("1.3.0");
        assert!(xml.contains("<ServiceExceptionReport"));
        assert!(xml.contains("code=\"Missing&amp;Invalid\""));
        assert!(xml.contains("locator=\"WIDTH&lt;HEIGHT\""));
        assert!(xml.contains(">missing or invalid &lt;size&gt;</ServiceException>"));

        let legacy = exception.to_wms_xml("1.1.1");
        assert!(legacy.contains("exception_1_1_1.dtd"));
        assert!(!legacy.contains("xmlns="));
    }

    #[test]
    fn wfs_100_exception_uses_legacy_ogc_envelope_and_escapes_fields() {
        let exception = OgcException {
            code: "Invalid&Parameter",
            locator: Some("OUTPUTFORMAT<bad>".to_owned()),
            message: "unsupported <format>".to_owned(),
        };
        let xml = exception.to_wfs_100_xml();
        assert!(xml.contains("<ogc:ServiceExceptionReport"));
        assert!(xml.contains("xmlns:ogc=\"http://www.opengis.net/ogc\""));
        assert!(xml.contains("version=\"1.2.0\""));
        assert!(xml.contains("code=\"Invalid&amp;Parameter\""));
        assert!(xml.contains("locator=\"OUTPUTFORMAT&lt;bad&gt;\""));
        assert!(xml.contains(">unsupported &lt;format&gt;</ogc:ServiceException>"));
    }

    #[test]
    fn wcs_100_exception_uses_unqualified_legacy_envelope_and_escapes_fields() {
        let exception = OgcException {
            code: "Invalid&Parameter",
            locator: Some("COVERAGE<bad>".to_owned()),
            message: "unsupported <coverage>".to_owned(),
        };
        let xml = exception.to_wcs_100_xml();
        assert!(xml.contains("<ServiceExceptionReport version=\"1.2.0\">"));
        assert!(!xml.contains("xmlns="));
        assert!(xml.contains("code=\"Invalid&amp;Parameter\""));
        assert!(xml.contains("locator=\"COVERAGE&lt;bad&gt;\""));
        assert!(xml.contains(">unsupported &lt;coverage&gt;</ServiceException>"));
    }
}
