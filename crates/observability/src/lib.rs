#![doc = "Structured logging, metrics, tracing, health, readiness, and audit events."]
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestEvent {
    pub request_id: String,
    pub service: String,
    pub operation: String,
    pub status: u16,
    pub elapsed_micros: u64,
    pub client_ip: Option<String>,
}

impl RequestEvent {
    #[must_use]
    pub fn new(
        request_id: impl Into<String>,
        service: impl Into<String>,
        operation: impl Into<String>,
        status: u16,
        elapsed: Duration,
        client_ip: Option<String>,
    ) -> Self {
        Self {
            request_id: request_id.into(),
            service: service.into(),
            operation: operation.into(),
            status,
            elapsed_micros: u64::try_from(elapsed.as_micros()).unwrap_or(u64::MAX),
            client_ip,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AuditOutcome {
    Allowed,
    Denied,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditEvent {
    pub request_id: String,
    pub subject: Option<String>,
    pub action: String,
    pub resource: String,
    pub outcome: AuditOutcome,
    pub reason: String,
}

impl AuditEvent {
    #[must_use]
    pub fn anonymous_denial(
        request_id: impl Into<String>,
        action: impl Into<String>,
        resource: impl Into<String>,
    ) -> Self {
        Self {
            request_id: request_id.into(),
            subject: None,
            action: action.into(),
            resource: resource.into(),
            outcome: AuditOutcome::Denied,
            reason: "unauthenticated".to_owned(),
        }
    }
}

pub trait EventSink: Send + Sync {
    fn request(&self, event: &RequestEvent);
    fn audit(&self, event: &AuditEvent);
}

#[derive(Debug, Default)]
pub struct NullEventSink;

impl EventSink for NullEventSink {
    fn request(&self, _event: &RequestEvent) {}

    fn audit(&self, _event: &AuditEvent) {}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ServiceLabel {
    Wms,
    Wfs,
    Wmts,
    Wcs,
    Rest,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OutcomeLabel {
    Success,
    ClientError,
    ServerError,
}

#[derive(Debug, Default)]
pub struct Metrics {
    total: AtomicU64,
    by_label: Mutex<BTreeMap<(ServiceLabel, OutcomeLabel), u64>>,
}

impl Metrics {
    pub fn record(&self, service: ServiceLabel, outcome: OutcomeLabel) {
        self.total.fetch_add(1, Ordering::Relaxed);
        let mut labels = self
            .by_label
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *labels.entry((service, outcome)).or_default() += 1;
    }

    #[must_use]
    pub fn total(&self) -> u64 {
        self.total.load(Ordering::Relaxed)
    }

    #[must_use]
    pub fn count(&self, service: ServiceLabel, outcome: OutcomeLabel) -> u64 {
        self.by_label
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&(service, outcome))
            .copied()
            .unwrap_or_default()
    }

    #[must_use]
    pub fn prometheus(&self) -> String {
        let labels = self
            .by_label
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut output = format!(
            "# TYPE geoserver_requests_total counter\ngeoserver_requests_total {}\n",
            self.total()
        );
        for ((service, outcome), count) in labels.iter() {
            use std::fmt::Write;
            let _ = writeln!(
                output,
                "geoserver_requests_by_result_total{{service=\"{}\",outcome=\"{}\"}} {count}",
                service.as_str(),
                outcome.as_str()
            );
        }
        output
    }
}

impl ServiceLabel {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Wms => "wms",
            Self::Wfs => "wfs",
            Self::Wmts => "wmts",
            Self::Wcs => "wcs",
            Self::Rest => "rest",
            Self::Unknown => "unknown",
        }
    }
}

impl OutcomeLabel {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::ClientError => "client_error",
            Self::ServerError => "server_error",
        }
    }
}

/// Serializes the fixed event schema; request bodies, query strings, headers, and secret values
/// cannot be attached to this type.
///
/// # Errors
///
/// Returns a JSON serialization error if the serializer fails.
pub fn request_json(event: &RequestEvent) -> Result<String, serde_json::Error> {
    serde_json::to_string(event)
}

/// Serializes the fixed audit schema without credentials or request payloads.
///
/// # Errors
///
/// Returns a JSON serialization error if the serializer fails.
pub fn audit_json(event: &AuditEvent) -> Result<String, serde_json::Error> {
    serde_json::to_string(event)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_event_has_fixed_non_secret_schema() {
        let event = RequestEvent::new(
            "request-1",
            "WMS",
            "GetMap",
            200,
            Duration::from_micros(42),
            Some("192.0.2.10".to_owned()),
        );
        let value: serde_json::Value =
            serde_json::from_str(&request_json(&event).unwrap()).unwrap();
        let object = value.as_object().unwrap();
        assert_eq!(object.len(), 6);
        for forbidden in [
            "authorization",
            "cookie",
            "password",
            "query",
            "body",
            "connection_string",
        ] {
            assert!(!object.contains_key(forbidden));
        }
    }

    #[test]
    fn audit_denial_uses_stable_non_disclosing_reason() {
        let event = AuditEvent::anonymous_denial("request-1", "read", "WMS/public/roads");
        let json = audit_json(&event).unwrap();
        assert!(json.contains("unauthenticated"));
        assert!(!json.contains("password"));
        assert_eq!(event.outcome, AuditOutcome::Denied);
    }

    #[test]
    fn metric_labels_have_bounded_cardinality() {
        let metrics = Metrics::default();
        metrics.record(ServiceLabel::Wms, OutcomeLabel::Success);
        metrics.record(ServiceLabel::Wms, OutcomeLabel::Success);
        metrics.record(ServiceLabel::Wfs, OutcomeLabel::ClientError);
        assert_eq!(metrics.total(), 3);
        assert_eq!(metrics.count(ServiceLabel::Wms, OutcomeLabel::Success), 2);
        assert_eq!(
            metrics.count(ServiceLabel::Wfs, OutcomeLabel::ClientError),
            1
        );
    }

    #[test]
    fn elapsed_duration_saturates_without_panicking() {
        let event = RequestEvent::new("request-1", "WMS", "GetMap", 200, Duration::MAX, None);
        assert_eq!(event.elapsed_micros, u64::MAX);
    }

    #[test]
    fn prometheus_output_uses_only_enumerated_labels() {
        let metrics = Metrics::default();
        metrics.record(ServiceLabel::Wms, OutcomeLabel::Success);
        let output = metrics.prometheus();
        assert!(output.contains("service=\"wms\",outcome=\"success\""));
        assert!(!output.contains("request_id"));
    }
}
