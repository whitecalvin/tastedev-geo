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

/// Distinct layers kept in per-layer statistics; later names are counted under [`OTHER_LAYERS`].
pub const MAX_LAYER_STATS: usize = 500;
/// The bucket for layers beyond [`MAX_LAYER_STATS`].
pub const OTHER_LAYERS: &str = "(other)";
/// Layer names taken from one request.
const MAX_LAYERS_PER_REQUEST: usize = 16;
/// Slowest requests kept, among those of the last [`SLOW_WINDOW_MS`].
pub const SLOW_REQUESTS: usize = 20;
const SLOW_WINDOW_MS: u64 = 60 * 60 * 1000;

/// Requests that named one layer since the server started.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayerStats {
    pub requests: u64,
    pub client_errors: u64,
    pub server_errors: u64,
    pub duration_micros: u64,
    pub max_micros: u64,
}

/// One finished OWS request as kept in the slow request list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestSample {
    /// Milliseconds since the Unix epoch when the request finished.
    pub at_ms: u64,
    pub request_id: String,
    pub service: String,
    pub operation: String,
    pub layers: Vec<String>,
    pub status: u16,
    pub micros: u64,
}

#[derive(Debug, Default)]
pub struct Metrics {
    total: AtomicU64,
    by_label: Mutex<BTreeMap<(ServiceLabel, OutcomeLabel), u64>>,
    /// Per service: completed requests and their summed duration in microseconds.
    durations: Mutex<BTreeMap<ServiceLabel, (u64, u64)>>,
    layers: Mutex<BTreeMap<String, LayerStats>>,
    slow: Mutex<Vec<RequestSample>>,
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

    /// Records one finished request with how long it took (count, outcome and duration).
    pub fn observe(&self, service: ServiceLabel, outcome: OutcomeLabel, elapsed: Duration) {
        self.record(service, outcome);
        let micros = u64::try_from(elapsed.as_micros()).unwrap_or(u64::MAX);
        let mut durations = self
            .durations
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let entry = durations.entry(service).or_default();
        entry.0 = entry.0.saturating_add(1);
        entry.1 = entry.1.saturating_add(micros);
    }

    /// Adds a finished request to the statistics of the layers it named and to the slow list.
    /// A client error only counts for layers already known, so mistyped names do not pile up.
    pub fn observe_layers(&self, sample: &RequestSample, outcome: OutcomeLabel) {
        if !sample.layers.is_empty() {
            let mut layers = self
                .layers
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let mut seen = Vec::new();
            for name in sample.layers.iter().take(MAX_LAYERS_PER_REQUEST) {
                if seen.contains(&name) {
                    continue;
                }
                seen.push(name);
                let key = if layers.contains_key(name) {
                    name.as_str()
                } else if outcome == OutcomeLabel::ClientError {
                    continue;
                } else if layers.len() < MAX_LAYER_STATS {
                    layers.insert(name.clone(), LayerStats::default());
                    name.as_str()
                } else {
                    OTHER_LAYERS
                };
                let entry = layers.entry(key.to_owned()).or_default();
                entry.requests = entry.requests.saturating_add(1);
                match outcome {
                    OutcomeLabel::Success => {}
                    OutcomeLabel::ClientError => {
                        entry.client_errors = entry.client_errors.saturating_add(1);
                    }
                    OutcomeLabel::ServerError => {
                        entry.server_errors = entry.server_errors.saturating_add(1);
                    }
                }
                entry.duration_micros = entry.duration_micros.saturating_add(sample.micros);
                entry.max_micros = entry.max_micros.max(sample.micros);
            }
        }
        let mut slow = self
            .slow
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let oldest = sample.at_ms.saturating_sub(SLOW_WINDOW_MS);
        slow.retain(|kept| kept.at_ms >= oldest);
        if slow.len() < SLOW_REQUESTS || slow.last().is_some_and(|last| sample.micros > last.micros)
        {
            let at = slow.partition_point(|kept| kept.micros >= sample.micros);
            slow.insert(at, sample.clone());
            slow.truncate(SLOW_REQUESTS);
        }
    }

    /// Per-layer statistics, by layer name.
    #[must_use]
    pub fn layer_stats(&self) -> BTreeMap<String, LayerStats> {
        self.layers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// The slowest requests of the last hour, slowest first.
    #[must_use]
    pub fn slow_requests(&self) -> Vec<RequestSample> {
        self.slow
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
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
        drop(labels);
        let durations = self
            .durations
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !durations.is_empty() {
            use std::fmt::Write;
            output.push_str("# TYPE geoserver_request_duration_seconds summary\n");
            for (service, (count, micros)) in durations.iter() {
                #[allow(clippy::cast_precision_loss)]
                let seconds = *micros as f64 / 1_000_000.0;
                let _ = writeln!(
                    output,
                    "geoserver_request_duration_seconds_sum{{service=\"{}\"}} {seconds:.6}",
                    service.as_str()
                );
                let _ = writeln!(
                    output,
                    "geoserver_request_duration_seconds_count{{service=\"{}\"}} {count}",
                    service.as_str()
                );
            }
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

/// Severity of one recent log line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Info,
    Warn,
    Error,
}

/// One line the server keeps in memory for the admin console log viewer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogEntry {
    /// Increases by one per line, so a viewer can ask only for lines after the last one it saw.
    pub seq: u64,
    /// Unix time in milliseconds.
    pub time_ms: u64,
    pub level: LogLevel,
    /// `request`, `audit` or `server`.
    pub kind: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
}

/// What a viewer asked for: lines after `after`, at or above `min_level`, containing `text`.
#[derive(Debug, Clone, Default)]
pub struct LogQuery {
    pub after: Option<u64>,
    pub min_level: Option<LogLevel>,
    pub text: Option<String>,
    pub limit: usize,
}

/// The answer to a [`LogQuery`]: matching lines oldest first, and the last sequence number the
/// buffer has handed out, which the next query passes back as `after`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogPage {
    pub entries: Vec<LogEntry>,
    pub last_seq: u64,
    pub capacity: usize,
    /// True when lines after `after` were already pushed out of the buffer.
    pub truncated: bool,
}

/// Keeps the most recent server log lines in a bounded ring and doubles as the event sink.
///
/// Requests and audit decisions arrive through [`EventSink`]; lifecycle lines through
/// [`RingLog::server`]. Warnings and errors are also written to standard error as JSON lines so
/// the service manager journal keeps them across restarts.
#[derive(Debug)]
pub struct RingLog {
    capacity: usize,
    echo: bool,
    inner: Mutex<RingState>,
}

#[derive(Debug, Default)]
struct RingState {
    next_seq: u64,
    lines: std::collections::VecDeque<LogEntry>,
}

impl RingLog {
    pub const MAX_MESSAGE_CHARS: usize = 2_000;

    #[must_use]
    pub fn new(capacity: usize, echo: bool) -> Self {
        Self {
            capacity: capacity.max(1),
            echo,
            inner: Mutex::new(RingState::default()),
        }
    }

    #[must_use]
    pub const fn capacity(&self) -> usize {
        self.capacity
    }

    /// Records a lifecycle line such as start-up or shutdown.
    pub fn server(&self, level: LogLevel, message: impl Into<String>) {
        self.push(level, "server", message.into(), None);
    }

    fn push(&self, level: LogLevel, kind: &str, message: String, request_id: Option<String>) {
        let message = if message.chars().count() > Self::MAX_MESSAGE_CHARS {
            let mut cut = message
                .chars()
                .take(Self::MAX_MESSAGE_CHARS)
                .collect::<String>();
            cut.push('…');
            cut
        } else {
            message
        };
        let time_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| {
                u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
            });
        let mut state = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.next_seq += 1;
        let entry = LogEntry {
            seq: state.next_seq,
            time_ms,
            level,
            kind: kind.to_owned(),
            message,
            request_id,
        };
        if self.echo
            && level >= LogLevel::Warn
            && let Ok(line) = serde_json::to_string(&entry)
        {
            eprintln!("{line}");
        }
        if state.lines.len() == self.capacity {
            state.lines.pop_front();
        }
        state.lines.push_back(entry);
    }

    #[must_use]
    pub fn query(&self, query: &LogQuery) -> LogPage {
        let state = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let after = query.after.unwrap_or(0);
        let oldest = state
            .lines
            .front()
            .map_or(state.next_seq + 1, |line| line.seq);
        let needle = query
            .text
            .as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_lowercase);
        let limit = query.limit.clamp(1, self.capacity);
        let mut entries = state
            .lines
            .iter()
            .rev()
            .filter(|line| line.seq > after)
            .filter(|line| query.min_level.is_none_or(|level| line.level >= level))
            .filter(|line| {
                needle.as_deref().is_none_or(|needle| {
                    line.message.to_lowercase().contains(needle)
                        || line
                            .request_id
                            .as_deref()
                            .is_some_and(|id| id.contains(needle))
                })
            })
            .take(limit)
            .cloned()
            .collect::<Vec<_>>();
        entries.reverse();
        LogPage {
            entries,
            last_seq: state.next_seq,
            capacity: self.capacity,
            truncated: query.after.is_some() && after + 1 < oldest && after < state.next_seq,
        }
    }
}

impl EventSink for RingLog {
    fn request(&self, event: &RequestEvent) {
        let level = match event.status {
            500.. => LogLevel::Error,
            400..=499 => LogLevel::Warn,
            _ => LogLevel::Info,
        };
        #[allow(clippy::cast_precision_loss)]
        let elapsed_ms = event.elapsed_micros as f64 / 1000.0;
        let operation = if event.operation.is_empty() {
            "-"
        } else {
            event.operation.as_str()
        };
        let message = format!(
            "{} {} {} {elapsed_ms:.1}ms{}",
            event.service,
            operation,
            event.status,
            event
                .client_ip
                .as_deref()
                .map(|ip| format!(" {ip}"))
                .unwrap_or_default()
        );
        self.push(level, "request", message, Some(event.request_id.clone()));
    }

    fn audit(&self, event: &AuditEvent) {
        let level = match event.outcome {
            AuditOutcome::Allowed => LogLevel::Info,
            AuditOutcome::Denied => LogLevel::Warn,
            AuditOutcome::Failed => LogLevel::Error,
        };
        let outcome = match event.outcome {
            AuditOutcome::Allowed => "allowed",
            AuditOutcome::Denied => "denied",
            AuditOutcome::Failed => "failed",
        };
        let message = format!(
            "{outcome} {} {} by {} ({})",
            event.action,
            event.resource,
            event.subject.as_deref().unwrap_or("anonymous"),
            event.reason
        );
        self.push(level, "audit", message, Some(event.request_id.clone()));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn layer_statistics_and_slow_requests_stay_bounded() {
        use super::{Metrics, OTHER_LAYERS, OutcomeLabel, RequestSample, SLOW_REQUESTS};
        let metrics = Metrics::default();
        let sample = |layers: &[&str], micros: u64, at_ms: u64| RequestSample {
            at_ms,
            request_id: format!("r{micros}"),
            service: "WMS".into(),
            operation: "GetMap".into(),
            layers: layers.iter().map(|name| (*name).to_owned()).collect(),
            status: 200,
            micros,
        };
        metrics.observe_layers(
            &sample(&["topp:roads", "topp:roads", "topp:rivers"], 1_000, 1),
            OutcomeLabel::Success,
        );
        metrics.observe_layers(
            &sample(&["topp:roads"], 3_000, 2),
            OutcomeLabel::ServerError,
        );
        // A client error for an unknown name is not kept; for a known layer it counts.
        metrics.observe_layers(&sample(&["typo"], 10, 3), OutcomeLabel::ClientError);
        metrics.observe_layers(&sample(&["topp:rivers"], 10, 4), OutcomeLabel::ClientError);
        let stats = metrics.layer_stats();
        assert_eq!(stats.len(), 2);
        let roads = stats["topp:roads"];
        assert_eq!(
            (
                roads.requests,
                roads.server_errors,
                roads.duration_micros,
                roads.max_micros
            ),
            (2, 1, 4_000, 3_000)
        );
        assert_eq!(stats["topp:rivers"].client_errors, 1);
        for index in 0..super::MAX_LAYER_STATS {
            metrics.observe_layers(
                &sample(&[&format!("layer{index}")], 1, 5),
                OutcomeLabel::Success,
            );
        }
        assert_eq!(metrics.layer_stats().len(), super::MAX_LAYER_STATS + 1);
        assert!(metrics.layer_stats().contains_key(OTHER_LAYERS));
        // The slow list keeps the slowest of the last hour, slowest first.
        let slow = metrics.slow_requests();
        assert_eq!(slow.len(), SLOW_REQUESTS);
        assert_eq!(slow[0].micros, 3_000);
        let later = 2 * 60 * 60 * 1000;
        metrics.observe_layers(&sample(&[], 5, later), OutcomeLabel::Success);
        assert_eq!(metrics.slow_requests().len(), 1);
    }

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
    fn prometheus_output_sums_request_durations_per_service() {
        let metrics = Metrics::default();
        metrics.observe(
            ServiceLabel::Wms,
            OutcomeLabel::Success,
            Duration::from_millis(250),
        );
        metrics.observe(
            ServiceLabel::Wms,
            OutcomeLabel::ServerError,
            Duration::from_millis(750),
        );
        assert_eq!(metrics.total(), 2);
        let output = metrics.prometheus();
        assert!(
            output.contains("geoserver_request_duration_seconds_sum{service=\"wms\"} 1.000000")
        );
        assert!(output.contains("geoserver_request_duration_seconds_count{service=\"wms\"} 2"));
        assert!(!Metrics::default().prometheus().contains("duration"));
    }

    #[test]
    fn prometheus_output_uses_only_enumerated_labels() {
        let metrics = Metrics::default();
        metrics.record(ServiceLabel::Wms, OutcomeLabel::Success);
        let output = metrics.prometheus();
        assert!(output.contains("service=\"wms\",outcome=\"success\""));
        assert!(!output.contains("request_id"));
    }

    #[test]
    fn ring_log_keeps_recent_lines_and_filters_them() {
        let log = RingLog::new(3, false);
        log.server(LogLevel::Info, "started on 127.0.0.1:8080");
        log.request(&RequestEvent::new(
            "r-1",
            "WMS",
            "GetMap",
            200,
            Duration::from_millis(12),
            None,
        ));
        log.request(&RequestEvent::new(
            "r-2",
            "WFS",
            "GetFeature",
            404,
            Duration::from_millis(3),
            Some("10.0.0.9".to_owned()),
        ));
        log.audit(&AuditEvent::anonymous_denial(
            "r-3",
            "write",
            "REST/*/layers",
        ));

        let all = log.query(&LogQuery {
            limit: 100,
            ..LogQuery::default()
        });
        assert_eq!(all.last_seq, 4);
        assert_eq!(all.capacity, 3);
        assert_eq!(
            all.entries.iter().map(|line| line.seq).collect::<Vec<_>>(),
            [2, 3, 4]
        );
        assert_eq!(all.entries[0].message, "WMS GetMap 200 12.0ms");
        assert_eq!(all.entries[1].level, LogLevel::Warn);
        assert!(all.entries[1].message.ends_with(" 10.0.0.9"));
        assert_eq!(all.entries[2].kind, "audit");
        assert_eq!(
            all.entries[2].message,
            "denied write REST/*/layers by anonymous (unauthenticated)"
        );

        let warnings = log.query(&LogQuery {
            min_level: Some(LogLevel::Warn),
            limit: 100,
            ..LogQuery::default()
        });
        assert_eq!(warnings.entries.len(), 2);
        let found = log.query(&LogQuery {
            text: Some("getfeature".to_owned()),
            limit: 100,
            ..LogQuery::default()
        });
        assert_eq!(found.entries.len(), 1);
        let newest = log.query(&LogQuery {
            limit: 1,
            ..LogQuery::default()
        });
        assert_eq!(newest.entries[0].seq, 4);

        let follow = log.query(&LogQuery {
            after: Some(3),
            limit: 100,
            ..LogQuery::default()
        });
        assert_eq!(follow.entries.len(), 1);
        assert!(!follow.truncated);
        let missed = log.query(&LogQuery {
            after: Some(0),
            limit: 100,
            ..LogQuery::default()
        });
        assert!(missed.truncated);
        let caught_up = log.query(&LogQuery {
            after: Some(4),
            limit: 100,
            ..LogQuery::default()
        });
        assert!(caught_up.entries.is_empty() && !caught_up.truncated);
    }

    #[test]
    fn ring_log_cuts_long_messages() {
        let log = RingLog::new(2, false);
        log.server(LogLevel::Error, "x".repeat(RingLog::MAX_MESSAGE_CHARS + 50));
        let page = log.query(&LogQuery {
            limit: 10,
            ..LogQuery::default()
        });
        assert_eq!(
            page.entries[0].message.chars().count(),
            RingLog::MAX_MESSAGE_CHARS + 1
        );
    }
}
