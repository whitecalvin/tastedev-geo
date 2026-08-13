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
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
    /// Returns an error if a common single-valued parameter is repeated.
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
            "ACCEPTVERSIONS",
            "UPDATESEQUENCE",
        ] {
            if let Some(entries) = values.get(parameter)
                && entries.len() > 1
            {
                return Err(ParseError::DuplicateParameter {
                    name: parameter.to_owned(),
                    values: entries.clone(),
                });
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
            .filter(|value| !value.is_empty())
        {
            Some(value) => value.parse()?,
            None => service_hint.ok_or(ParseError::MissingParameter("SERVICE"))?,
        };
        let operation = required(&parameters, "REQUEST")?.to_owned();
        let version = parameters
            .first("VERSION")
            .filter(|value| !value.is_empty())
            .map(str::parse)
            .transpose()?;
        Ok(Self {
            request_id,
            service,
            operation,
            version,
            parameters,
            encoding: RequestEncoding::Kvp,
        })
    }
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

    /// Serializes the WMS-specific service exception envelope used by WMS 1.x.
    #[must_use]
    pub fn to_wms_xml(&self, version: &str) -> String {
        let locator = self.locator.as_ref().map_or_else(String::new, |value| {
            format!(" locator=\"{}\"", escape_xml(value))
        });
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><ServiceExceptionReport xmlns=\"http://www.opengis.net/ogc\" version=\"{}\"><ServiceException code=\"{}\"{}>{}</ServiceException></ServiceExceptionReport>",
            escape_xml(version),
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
    }
}
