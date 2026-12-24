#![doc = "Bounded SSRF-safe outbound HTTP transport for external geospatial services."]
#![forbid(unsafe_code)]

use std::net::{IpAddr, SocketAddr};
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;
use std::time::Instant;

use async_trait::async_trait;
use futures_util::{Stream, StreamExt, stream};
use reqwest::header::{
    ACCEPT_ENCODING, AUTHORIZATION, CONTENT_LENGTH, CONTENT_TYPE, HeaderValue, LOCATION,
};
use reqwest::redirect::Policy as RedirectPolicy;
use tastegeo_security::{
    OutboundEndpointError, OutboundEndpointPolicy, SecretValue, ValidatedOutboundEndpoint,
};
use thiserror::Error;
use url::Url;

const MAX_CONTENT_TYPE_BYTES: usize = 256;
const MAX_LOCATION_BYTES: usize = 8_192;
const MAX_AUTHORIZATION_BYTES: usize = 4_096;

#[derive(Clone, Copy)]
pub struct OutboundHttpLimits {
    pub timeout: Duration,
    pub connect_timeout: Duration,
    /// Longest wait for a streamed response to begin.
    pub response_timeout: Duration,
    pub max_response_bytes: usize,
    pub max_attempts: u8,
    pub retry_backoff: Duration,
    pub circuit_failure_threshold: u8,
    pub circuit_cooldown: Duration,
}

impl Default for OutboundHttpLimits {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(30),
            connect_timeout: Duration::from_secs(5),
            // Below the 30 seconds a caller's own request may take: a caller that gives up first
            // drops the attempt, and the circuit would never learn that the service hangs.
            response_timeout: Duration::from_secs(20),
            max_response_bytes: 16 * 1024 * 1024,
            max_attempts: 2,
            retry_backoff: Duration::from_millis(100),
            circuit_failure_threshold: 5,
            circuit_cooldown: Duration::from_secs(10),
        }
    }
}

impl OutboundHttpLimits {
    fn validate(self) -> Result<Self, OutboundHttpError> {
        if self.timeout.is_zero()
            || self.connect_timeout.is_zero()
            || self.connect_timeout > self.timeout
            || self.response_timeout.is_zero()
            || self.max_response_bytes == 0
            || self.max_response_bytes > 512 * 1024 * 1024
            || self.max_attempts == 0
            || self.max_attempts > 4
            || self.retry_backoff > Duration::from_secs(5)
            || self.circuit_failure_threshold == 0
            || self.circuit_failure_threshold > 32
            || self.circuit_cooldown.is_zero()
            || self.circuit_cooldown > Duration::from_secs(300)
        {
            return Err(OutboundHttpError::InvalidLimits);
        }
        Ok(self)
    }
}

/// A bounded response that deliberately omits `Debug` to avoid accidental body disclosure.
pub struct OutboundHttpResponse {
    pub status: u16,
    pub content_type: Option<String>,
    pub body: Vec<u8>,
}

pub struct TransportResponse {
    pub status: u16,
    pub content_type: Option<String>,
    pub location: Option<String>,
    pub body: Vec<u8>,
}

pub type OutboundBodyStream =
    Pin<Box<dyn Stream<Item = Result<Vec<u8>, OutboundHttpError>> + Send + 'static>>;

pub struct TransportStreamResponse {
    pub status: u16,
    pub content_type: Option<String>,
    pub location: Option<String>,
    pub body: OutboundBodyStream,
}

pub struct OutboundHttpStreamResponse {
    pub status: u16,
    pub content_type: Option<String>,
    pub body: OutboundBodyStream,
}

/// Bounded-cardinality cumulative counters for one outbound runtime client.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OutboundHttpMetricsSnapshot {
    pub logical_requests: u64,
    pub attempts: u64,
    pub accepted_responses: u64,
    pub transient_failures: u64,
    pub circuit_rejections: u64,
    pub streamed_bytes: u64,
    pub stream_completions: u64,
    pub stream_failures: u64,
    pub stream_abandonments: u64,
}

#[derive(Default)]
struct OutboundHttpMetrics {
    logical_requests: AtomicU64,
    attempts: AtomicU64,
    accepted_responses: AtomicU64,
    transient_failures: AtomicU64,
    circuit_rejections: AtomicU64,
    streamed_bytes: AtomicU64,
    stream_completions: AtomicU64,
    stream_failures: AtomicU64,
    stream_abandonments: AtomicU64,
}

/// Cloneable read-only handle used by a runtime snapshot to aggregate client counters.
#[derive(Clone)]
pub struct OutboundHttpMetricsHandle {
    metrics: Arc<OutboundHttpMetrics>,
}

impl OutboundHttpMetricsHandle {
    #[must_use]
    pub fn snapshot(&self) -> OutboundHttpMetricsSnapshot {
        self.metrics.snapshot()
    }
}

impl OutboundHttpMetrics {
    fn snapshot(&self) -> OutboundHttpMetricsSnapshot {
        OutboundHttpMetricsSnapshot {
            logical_requests: self.logical_requests.load(Ordering::Relaxed),
            attempts: self.attempts.load(Ordering::Relaxed),
            accepted_responses: self.accepted_responses.load(Ordering::Relaxed),
            transient_failures: self.transient_failures.load(Ordering::Relaxed),
            circuit_rejections: self.circuit_rejections.load(Ordering::Relaxed),
            streamed_bytes: self.streamed_bytes.load(Ordering::Relaxed),
            stream_completions: self.stream_completions.load(Ordering::Relaxed),
            stream_failures: self.stream_failures.load(Ordering::Relaxed),
            stream_abandonments: self.stream_abandonments.load(Ordering::Relaxed),
        }
    }
}

fn saturating_increment(counter: &AtomicU64) {
    saturating_add(counter, 1);
}

fn saturating_add(counter: &AtomicU64, increment: u64) {
    let _ = counter.try_update(Ordering::Relaxed, Ordering::Relaxed, |value| {
        Some(value.saturating_add(increment))
    });
}

struct TrackedBodyStream {
    body: OutboundBodyStream,
    metrics: Arc<OutboundHttpMetrics>,
    terminal: bool,
}

impl Stream for TrackedBodyStream {
    type Item = Result<Vec<u8>, OutboundHttpError>;

    fn poll_next(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = self.get_mut();
        match this.body.as_mut().poll_next(context) {
            Poll::Ready(Some(Ok(chunk))) => {
                saturating_add(
                    &this.metrics.streamed_bytes,
                    u64::try_from(chunk.len()).unwrap_or(u64::MAX),
                );
                Poll::Ready(Some(Ok(chunk)))
            }
            Poll::Ready(Some(Err(error))) => {
                if !this.terminal {
                    this.terminal = true;
                    saturating_increment(&this.metrics.stream_failures);
                }
                Poll::Ready(Some(Err(error)))
            }
            Poll::Ready(None) => {
                if !this.terminal {
                    this.terminal = true;
                    saturating_increment(&this.metrics.stream_completions);
                }
                Poll::Ready(None)
            }
            Poll::Pending => Poll::Pending,
        }
    }
}

impl Drop for TrackedBodyStream {
    fn drop(&mut self) {
        if !self.terminal {
            saturating_increment(&self.metrics.stream_abandonments);
        }
    }
}

#[derive(Debug, Clone, Copy, Error, PartialEq, Eq)]
pub enum OutboundHttpError {
    #[error("outbound HTTP limits are invalid")]
    InvalidLimits,
    #[error("outbound endpoint was denied")]
    EndpointDenied,
    #[error("outbound DNS resolution failed")]
    ResolutionFailed,
    #[error("outbound HTTP client initialization failed")]
    ClientInitialization,
    #[error("outbound HTTP request failed")]
    RequestFailed,
    #[error("outbound HTTP request timed out")]
    TimedOut,
    #[error("outbound HTTP response metadata is invalid")]
    InvalidResponse,
    #[error("outbound HTTP response exceeded its limit")]
    ResponseLimit,
    #[error("outbound HTTP circuit is open")]
    CircuitOpen,
}

impl OutboundHttpError {
    /// Whether the service did not answer, unlike a request that was refused or an answer that
    /// cannot be used.
    #[must_use]
    pub const fn is_outage(self) -> bool {
        matches!(
            self,
            Self::ResolutionFailed | Self::RequestFailed | Self::TimedOut | Self::CircuitOpen
        )
    }
}

impl From<OutboundEndpointError> for OutboundHttpError {
    fn from(_: OutboundEndpointError) -> Self {
        Self::EndpointDenied
    }
}

#[async_trait]
#[expect(
    clippy::double_must_use,
    reason = "async-trait generates must_use on boxed Future methods"
)]
pub trait OutboundTransport: Send + Sync {
    async fn resolve(&self, host: &str, port: u16) -> Result<Vec<IpAddr>, OutboundHttpError>;

    async fn get(
        &self,
        url: &Url,
        hostname: &str,
        pinned: SocketAddr,
        limits: OutboundHttpLimits,
        authorization: Option<&str>,
    ) -> Result<TransportResponse, OutboundHttpError>;

    async fn get_stream(
        &self,
        url: &Url,
        hostname: &str,
        pinned: SocketAddr,
        limits: OutboundHttpLimits,
        authorization: Option<&str>,
    ) -> Result<TransportStreamResponse, OutboundHttpError> {
        let response = self
            .get(url, hostname, pinned, limits, authorization)
            .await?;
        Ok(TransportStreamResponse {
            status: response.status,
            content_type: response.content_type,
            location: response.location,
            body: stream::once(async move { Ok(response.body) }).boxed(),
        })
    }
}

#[derive(Default)]
pub struct ReqwestOutboundTransport;

#[async_trait]
impl OutboundTransport for ReqwestOutboundTransport {
    async fn resolve(&self, host: &str, port: u16) -> Result<Vec<IpAddr>, OutboundHttpError> {
        tokio::net::lookup_host((host, port))
            .await
            .map_err(|_| OutboundHttpError::ResolutionFailed)
            .map(|answers| answers.map(|answer| answer.ip()).collect())
    }

    async fn get(
        &self,
        url: &Url,
        hostname: &str,
        pinned: SocketAddr,
        limits: OutboundHttpLimits,
        authorization: Option<&str>,
    ) -> Result<TransportResponse, OutboundHttpError> {
        let client = reqwest::Client::builder()
            .timeout(limits.timeout)
            .connect_timeout(limits.connect_timeout)
            .redirect(RedirectPolicy::none())
            .no_proxy()
            .resolve(hostname, pinned)
            .build()
            .map_err(|_| OutboundHttpError::ClientInitialization)?;
        let mut request = client.get(url.clone()).header(ACCEPT_ENCODING, "identity");
        if let Some(authorization) = authorization {
            let mut value = HeaderValue::from_str(authorization)
                .map_err(|_| OutboundHttpError::InvalidLimits)?;
            value.set_sensitive(true);
            request = request.header(AUTHORIZATION, value);
        }
        let mut response = request
            .send()
            .await
            .map_err(|error| request_error(&error))?;
        if let Some(content_length) = bounded_header(response.headers(), CONTENT_LENGTH, 20)? {
            let content_length = content_length
                .parse::<u64>()
                .map_err(|_| OutboundHttpError::InvalidResponse)?;
            if content_length > limits.max_response_bytes as u64 {
                return Err(OutboundHttpError::ResponseLimit);
            }
        }
        let content_type =
            bounded_header(response.headers(), CONTENT_TYPE, MAX_CONTENT_TYPE_BYTES)?;
        let location = bounded_header(response.headers(), LOCATION, MAX_LOCATION_BYTES)?;
        let status = response.status().as_u16();
        let mut body = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|error| request_error(&error))?
        {
            if body.len().saturating_add(chunk.len()) > limits.max_response_bytes {
                return Err(OutboundHttpError::ResponseLimit);
            }
            body.extend_from_slice(&chunk);
        }
        Ok(TransportResponse {
            status,
            content_type,
            location,
            body,
        })
    }

    async fn get_stream(
        &self,
        url: &Url,
        hostname: &str,
        pinned: SocketAddr,
        limits: OutboundHttpLimits,
        authorization: Option<&str>,
    ) -> Result<TransportStreamResponse, OutboundHttpError> {
        let client = reqwest::Client::builder()
            .timeout(limits.timeout)
            .connect_timeout(limits.connect_timeout)
            .redirect(RedirectPolicy::none())
            .no_proxy()
            .resolve(hostname, pinned)
            .build()
            .map_err(|_| OutboundHttpError::ClientInitialization)?;
        let mut request = client.get(url.clone()).header(ACCEPT_ENCODING, "identity");
        if let Some(authorization) = authorization {
            let mut value = HeaderValue::from_str(authorization)
                .map_err(|_| OutboundHttpError::InvalidLimits)?;
            value.set_sensitive(true);
            request = request.header(AUTHORIZATION, value);
        }
        let response = request
            .send()
            .await
            .map_err(|error| request_error(&error))?;
        if let Some(content_length) = bounded_header(response.headers(), CONTENT_LENGTH, 20)? {
            let content_length = content_length
                .parse::<u64>()
                .map_err(|_| OutboundHttpError::InvalidResponse)?;
            if content_length > limits.max_response_bytes as u64 {
                return Err(OutboundHttpError::ResponseLimit);
            }
        }
        let content_type =
            bounded_header(response.headers(), CONTENT_TYPE, MAX_CONTENT_TYPE_BYTES)?;
        let location = bounded_header(response.headers(), LOCATION, MAX_LOCATION_BYTES)?;
        let status = response.status().as_u16();
        let body = response
            .bytes_stream()
            .map(|chunk| {
                chunk
                    .map(|bytes| bytes.to_vec())
                    .map_err(|error| request_error(&error))
            })
            .boxed();
        Ok(TransportStreamResponse {
            status,
            content_type,
            location,
            body,
        })
    }
}

fn request_error(error: &reqwest::Error) -> OutboundHttpError {
    if error.is_timeout() {
        OutboundHttpError::TimedOut
    } else {
        OutboundHttpError::RequestFailed
    }
}

fn bounded_header(
    headers: &reqwest::header::HeaderMap,
    name: reqwest::header::HeaderName,
    maximum: usize,
) -> Result<Option<String>, OutboundHttpError> {
    let mut values = headers.get_all(name).iter();
    let Some(value) = values.next() else {
        return Ok(None);
    };
    if values.next().is_some() {
        return Err(OutboundHttpError::InvalidResponse);
    }
    let value = value
        .to_str()
        .map_err(|_| OutboundHttpError::InvalidResponse)?;
    if value.is_empty() || value.len() > maximum || value.chars().any(char::is_control) {
        return Err(OutboundHttpError::InvalidResponse);
    }
    Ok(Some(value.to_owned()))
}

pub struct OutboundHttpClient<T> {
    endpoint_policy: OutboundEndpointPolicy,
    transport: T,
    limits: OutboundHttpLimits,
    authorization: Option<SecretValue>,
    circuit: Mutex<CircuitState>,
    metrics: Arc<OutboundHttpMetrics>,
}

#[derive(Default)]
struct CircuitState {
    consecutive_failures: u8,
    open_until: Option<Instant>,
}

impl<T: OutboundTransport> OutboundHttpClient<T> {
    /// Creates a client with validated resource limits.
    ///
    /// # Errors
    /// Returns [`OutboundHttpError::InvalidLimits`] when a duration or response ceiling is unsafe.
    pub fn new(
        endpoint_policy: OutboundEndpointPolicy,
        transport: T,
        limits: OutboundHttpLimits,
    ) -> Result<Self, OutboundHttpError> {
        Ok(Self {
            endpoint_policy,
            transport,
            limits: limits.validate()?,
            authorization: None,
            circuit: Mutex::new(CircuitState::default()),
            metrics: Arc::new(OutboundHttpMetrics::default()),
        })
    }

    /// Returns secret-free process-local counters without endpoint labels.
    #[must_use]
    pub fn metrics_snapshot(&self) -> OutboundHttpMetricsSnapshot {
        self.metrics.snapshot()
    }

    /// Returns a read-only handle whose lifetime can follow the active runtime snapshot.
    #[must_use]
    pub fn metrics_handle(&self) -> OutboundHttpMetricsHandle {
        OutboundHttpMetricsHandle {
            metrics: Arc::clone(&self.metrics),
        }
    }

    /// Applies a bounded Basic or Bearer authorization value to every validated hop.
    ///
    /// # Errors
    /// Rejects oversized, malformed, control-bearing, or unsupported authorization schemes.
    pub fn with_authorization(
        mut self,
        authorization: SecretValue,
    ) -> Result<Self, OutboundHttpError> {
        let value = authorization.expose();
        let valid_scheme = ["Basic ", "Bearer "].into_iter().any(|prefix| {
            value
                .strip_prefix(prefix)
                .is_some_and(|token| !token.is_empty())
        });
        if value.len() > MAX_AUTHORIZATION_BYTES
            || !value.is_ascii()
            || value.chars().any(char::is_control)
            || !valid_scheme
            || HeaderValue::from_str(value).is_err()
        {
            return Err(OutboundHttpError::InvalidLimits);
        }
        self.authorization = Some(authorization);
        Ok(self)
    }

    /// Executes a bounded GET and explicitly follows only policy-approved redirects.
    ///
    /// # Errors
    /// Fails closed on URL policy, DNS, connection, metadata, redirect, or body-limit failure.
    pub async fn get<F>(
        &self,
        location: &str,
        mut url_check: F,
    ) -> Result<OutboundHttpResponse, OutboundHttpError>
    where
        F: FnMut(&str) -> bool + Send,
    {
        saturating_increment(&self.metrics.logical_requests);
        self.ensure_circuit_closed()?;
        for attempt in 0..self.limits.max_attempts {
            let result = self.get_attempt(location, &mut url_check).await;
            match result {
                Ok(response) if is_outage_status(response.status) => {
                    self.record_transient_failure();
                    if attempt + 1 == self.limits.max_attempts {
                        return Ok(response);
                    }
                }
                Ok(response) => {
                    self.record_success();
                    saturating_increment(&self.metrics.accepted_responses);
                    return Ok(response);
                }
                Err(error) if retryable_error(error) => {
                    self.record_transient_failure();
                    // Whoever waited for the whole limit does not wait for it again.
                    if attempt + 1 == self.limits.max_attempts
                        || error == OutboundHttpError::TimedOut
                    {
                        return Err(error);
                    }
                }
                Err(error) => {
                    if matches!(
                        error,
                        OutboundHttpError::InvalidResponse | OutboundHttpError::ResponseLimit
                    ) {
                        self.record_success();
                    }
                    return Err(error);
                }
            }
            let multiplier = u32::from(attempt) + 1;
            tokio::time::sleep(self.limits.retry_backoff.saturating_mul(multiplier)).await;
            self.ensure_circuit_closed()?;
        }
        Err(OutboundHttpError::RequestFailed)
    }

    /// Executes a policy-checked GET and yields body chunks under one aggregate byte ceiling.
    ///
    /// Redirects and transient pre-body failures use the same retry and circuit policy as
    /// [`Self::get`]. Once a successful response body starts, it is never replayed.
    ///
    /// # Errors
    /// Fails closed on URL policy, DNS, connection, metadata, redirect, circuit, or body limits.
    pub async fn get_stream<F>(
        &self,
        location: &str,
        mut url_check: F,
    ) -> Result<OutboundHttpStreamResponse, OutboundHttpError>
    where
        F: FnMut(&str) -> bool + Send,
    {
        saturating_increment(&self.metrics.logical_requests);
        self.ensure_circuit_closed()?;
        for attempt in 0..self.limits.max_attempts {
            let result = self.get_stream_attempt(location, &mut url_check).await;
            match result {
                Ok(response) if is_outage_status(response.status) => {
                    self.record_transient_failure();
                    if attempt + 1 == self.limits.max_attempts {
                        return Ok(response);
                    }
                }
                Ok(response) => {
                    self.record_success();
                    saturating_increment(&self.metrics.accepted_responses);
                    return Ok(OutboundHttpStreamResponse {
                        status: response.status,
                        content_type: response.content_type,
                        body: Box::pin(TrackedBodyStream {
                            body: response.body,
                            metrics: Arc::clone(&self.metrics),
                            terminal: false,
                        }),
                    });
                }
                Err(error) if retryable_error(error) => {
                    self.record_transient_failure();
                    // Whoever waited for the whole limit does not wait for it again.
                    if attempt + 1 == self.limits.max_attempts
                        || error == OutboundHttpError::TimedOut
                    {
                        return Err(error);
                    }
                }
                Err(error) => {
                    if matches!(
                        error,
                        OutboundHttpError::InvalidResponse | OutboundHttpError::ResponseLimit
                    ) {
                        self.record_success();
                    }
                    return Err(error);
                }
            }
            let multiplier = u32::from(attempt) + 1;
            tokio::time::sleep(self.limits.retry_backoff.saturating_mul(multiplier)).await;
            self.ensure_circuit_closed()?;
        }
        Err(OutboundHttpError::RequestFailed)
    }

    async fn get_attempt<F>(
        &self,
        location: &str,
        url_check: &mut F,
    ) -> Result<OutboundHttpResponse, OutboundHttpError>
    where
        F: FnMut(&str) -> bool + Send,
    {
        let mut endpoint = self
            .endpoint_policy
            .validate(location, &mut *url_check)
            .map_err(OutboundHttpError::from)?;
        loop {
            let response = self.get_once(&endpoint).await?;
            if is_redirect(response.status) {
                let location = response
                    .location
                    .ok_or(OutboundHttpError::InvalidResponse)?;
                endpoint = self
                    .endpoint_policy
                    .redirect(&endpoint, &location, &mut *url_check)
                    .map_err(OutboundHttpError::from)?;
                continue;
            }
            if response.location.is_some() || response.body.len() > self.limits.max_response_bytes {
                return Err(OutboundHttpError::InvalidResponse);
            }
            return Ok(OutboundHttpResponse {
                status: response.status,
                content_type: response.content_type,
                body: response.body,
            });
        }
    }

    async fn get_stream_attempt<F>(
        &self,
        location: &str,
        url_check: &mut F,
    ) -> Result<OutboundHttpStreamResponse, OutboundHttpError>
    where
        F: FnMut(&str) -> bool + Send,
    {
        let mut endpoint = self
            .endpoint_policy
            .validate(location, &mut *url_check)
            .map_err(OutboundHttpError::from)?;
        loop {
            let response = self.get_stream_once(&endpoint).await?;
            if is_redirect(response.status) {
                let location = response
                    .location
                    .ok_or(OutboundHttpError::InvalidResponse)?;
                endpoint = self
                    .endpoint_policy
                    .redirect(&endpoint, &location, &mut *url_check)
                    .map_err(OutboundHttpError::from)?;
                continue;
            }
            if response.location.is_some() {
                return Err(OutboundHttpError::InvalidResponse);
            }
            return Ok(OutboundHttpStreamResponse {
                status: response.status,
                content_type: response.content_type,
                body: response.body,
            });
        }
    }

    fn ensure_circuit_closed(&self) -> Result<(), OutboundHttpError> {
        let mut circuit = self
            .circuit
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if circuit
            .open_until
            .is_some_and(|deadline| deadline > Instant::now())
        {
            saturating_increment(&self.metrics.circuit_rejections);
            return Err(OutboundHttpError::CircuitOpen);
        }
        if circuit.open_until.is_some() {
            // This request finds out whether the service is back; the others do not wait for it.
            circuit.open_until = Some(Instant::now() + self.limits.circuit_cooldown);
        }
        Ok(())
    }

    fn record_transient_failure(&self) {
        saturating_increment(&self.metrics.transient_failures);
        let mut circuit = self
            .circuit
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        circuit.consecutive_failures = circuit.consecutive_failures.saturating_add(1);
        if circuit.consecutive_failures >= self.limits.circuit_failure_threshold {
            circuit.open_until = Some(Instant::now() + self.limits.circuit_cooldown);
        }
    }

    fn record_success(&self) {
        let mut circuit = self
            .circuit
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        circuit.consecutive_failures = 0;
        circuit.open_until = None;
    }

    async fn get_once(
        &self,
        endpoint: &ValidatedOutboundEndpoint,
    ) -> Result<TransportResponse, OutboundHttpError> {
        saturating_increment(&self.metrics.attempts);
        let url = endpoint.as_url();
        let hostname = url.host_str().ok_or(OutboundHttpError::EndpointDenied)?;
        let port = url
            .port_or_known_default()
            .ok_or(OutboundHttpError::EndpointDenied)?;
        let answers = tokio::time::timeout(
            self.limits.connect_timeout,
            self.transport.resolve(hostname, port),
        )
        .await
        .map_err(|_| OutboundHttpError::ResolutionFailed)??;
        let pinned = self
            .endpoint_policy
            .validate_resolved(endpoint, answers)
            .map_err(OutboundHttpError::from)?
            .into_iter()
            .next()
            .ok_or(OutboundHttpError::ResolutionFailed)?;
        let response = self
            .transport
            .get(
                url,
                hostname,
                pinned,
                self.limits,
                self.authorization.as_ref().map(SecretValue::expose),
            )
            .await?;
        if response.body.len() > self.limits.max_response_bytes
            || response
                .content_type
                .as_ref()
                .is_some_and(|value| value.is_empty() || value.len() > MAX_CONTENT_TYPE_BYTES)
            || response
                .location
                .as_ref()
                .is_some_and(|value| value.is_empty() || value.len() > MAX_LOCATION_BYTES)
        {
            return Err(OutboundHttpError::ResponseLimit);
        }
        Ok(response)
    }

    async fn get_stream_once(
        &self,
        endpoint: &ValidatedOutboundEndpoint,
    ) -> Result<TransportStreamResponse, OutboundHttpError> {
        saturating_increment(&self.metrics.attempts);
        let url = endpoint.as_url();
        let hostname = url.host_str().ok_or(OutboundHttpError::EndpointDenied)?;
        let port = url
            .port_or_known_default()
            .ok_or(OutboundHttpError::EndpointDenied)?;
        let answers = tokio::time::timeout(
            self.limits.connect_timeout,
            self.transport.resolve(hostname, port),
        )
        .await
        .map_err(|_| OutboundHttpError::ResolutionFailed)??;
        let pinned = self
            .endpoint_policy
            .validate_resolved(endpoint, answers)
            .map_err(OutboundHttpError::from)?
            .into_iter()
            .next()
            .ok_or(OutboundHttpError::ResolutionFailed)?;
        let response = tokio::time::timeout(
            self.limits.response_timeout,
            self.transport.get_stream(
                url,
                hostname,
                pinned,
                self.limits,
                self.authorization.as_ref().map(SecretValue::expose),
            ),
        )
        .await
        .map_err(|_| OutboundHttpError::TimedOut)??;
        if response
            .content_type
            .as_ref()
            .is_some_and(|value| value.is_empty() || value.len() > MAX_CONTENT_TYPE_BYTES)
            || response
                .location
                .as_ref()
                .is_some_and(|value| value.is_empty() || value.len() > MAX_LOCATION_BYTES)
        {
            return Err(OutboundHttpError::ResponseLimit);
        }
        let maximum = self.limits.max_response_bytes;
        let body = response
            .body
            .scan((0_usize, false), move |state, item| {
                let output = if state.1 {
                    None
                } else {
                    match item {
                        Ok(chunk) if state.0.saturating_add(chunk.len()) <= maximum => {
                            state.0 += chunk.len();
                            Some(Ok(chunk))
                        }
                        Ok(_) => {
                            state.1 = true;
                            Some(Err(OutboundHttpError::ResponseLimit))
                        }
                        Err(error) => {
                            state.1 = true;
                            Some(Err(error))
                        }
                    }
                };
                futures_util::future::ready(output)
            })
            .boxed();
        Ok(TransportStreamResponse {
            status: response.status,
            content_type: response.content_type,
            location: response.location,
            body,
        })
    }
}

const fn is_redirect(status: u16) -> bool {
    matches!(status, 301 | 302 | 303 | 307 | 308)
}

/// Statuses of a service that is overloaded or away, as opposed to one that failed a request.
#[must_use]
pub const fn is_outage_status(status: u16) -> bool {
    matches!(status, 429 | 502 | 503 | 504)
}

const fn retryable_error(error: OutboundHttpError) -> bool {
    matches!(
        error,
        OutboundHttpError::ResolutionFailed
            | OutboundHttpError::RequestFailed
            | OutboundHttpError::TimedOut
    )
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeSet, VecDeque};
    use std::sync::Mutex;

    use super::*;

    struct FakeTransport {
        answers: Vec<IpAddr>,
        responses: Mutex<VecDeque<TransportResponse>>,
        calls: Mutex<Vec<(String, SocketAddr, bool)>>,
    }

    #[async_trait]
    impl OutboundTransport for FakeTransport {
        async fn resolve(&self, _host: &str, _port: u16) -> Result<Vec<IpAddr>, OutboundHttpError> {
            Ok(self.answers.clone())
        }

        async fn get(
            &self,
            url: &Url,
            _hostname: &str,
            pinned: SocketAddr,
            _limits: OutboundHttpLimits,
            authorization: Option<&str>,
        ) -> Result<TransportResponse, OutboundHttpError> {
            self.calls.lock().unwrap().push((
                url.path().to_owned(),
                pinned,
                authorization.is_some(),
            ));
            self.responses
                .lock()
                .unwrap()
                .pop_front()
                .ok_or(OutboundHttpError::RequestFailed)
        }
    }

    fn client(responses: Vec<TransportResponse>) -> OutboundHttpClient<FakeTransport> {
        OutboundHttpClient::new(
            OutboundEndpointPolicy::new(
                BTreeSet::from(["maps.example.com".to_owned()]),
                BTreeSet::from([443]),
                false,
            )
            .unwrap(),
            FakeTransport {
                answers: vec!["8.8.8.8".parse().unwrap()],
                responses: Mutex::new(responses.into()),
                calls: Mutex::new(Vec::new()),
            },
            OutboundHttpLimits {
                max_response_bytes: 32,
                ..OutboundHttpLimits::default()
            },
        )
        .unwrap()
    }

    #[tokio::test]
    async fn revalidates_resolves_and_pins_every_redirect() {
        let client = client(vec![
            TransportResponse {
                status: 302,
                content_type: None,
                location: Some("/final".to_owned()),
                body: Vec::new(),
            },
            TransportResponse {
                status: 200,
                content_type: Some("application/xml".to_owned()),
                location: None,
                body: b"<Capabilities/>".to_vec(),
            },
        ]);
        let response = client
            .get("https://maps.example.com/start", |url| {
                url.starts_with("https://maps.example.com/")
            })
            .await
            .unwrap();
        assert_eq!(response.status, 200);
        assert_eq!(response.content_type.as_deref(), Some("application/xml"));
        let calls = client.transport.calls.lock().unwrap();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].0, "/start");
        assert_eq!(calls[1].0, "/final");
        assert_eq!(calls[0].1.ip(), "8.8.8.8".parse::<IpAddr>().unwrap());
        assert!(!calls[0].2);
    }

    #[tokio::test]
    async fn validates_and_applies_secret_authorization_to_every_hop() {
        for rejected in ["opaque", "Basic ", "Bearer ", "Bearer bad\nvalue"] {
            let result = client(Vec::new()).with_authorization(
                tastegeo_security::SecretValue::from_owned(rejected.to_owned()).unwrap(),
            );
            assert!(matches!(result, Err(OutboundHttpError::InvalidLimits)));
        }
        let client = client(vec![
            TransportResponse {
                status: 302,
                content_type: None,
                location: Some("/final".to_owned()),
                body: Vec::new(),
            },
            TransportResponse {
                status: 200,
                content_type: Some("application/xml".to_owned()),
                location: None,
                body: b"<Capabilities/>".to_vec(),
            },
        ])
        .with_authorization(
            tastegeo_security::SecretValue::from_owned("Bearer test-only-value".to_owned())
                .unwrap(),
        )
        .unwrap();
        client
            .get("https://maps.example.com/start", |_| true)
            .await
            .unwrap();
        let calls = client.transport.calls.lock().unwrap();
        assert_eq!(calls.len(), 2);
        assert!(calls.iter().all(|call| call.2));
    }

    #[tokio::test]
    async fn retries_only_transient_failures_and_opens_then_recovers_circuit() {
        let transient = client(vec![
            TransportResponse {
                status: 503,
                content_type: Some("text/plain".to_owned()),
                location: None,
                body: b"unavailable".to_vec(),
            },
            TransportResponse {
                status: 200,
                content_type: Some("application/xml".to_owned()),
                location: None,
                body: b"<Capabilities/>".to_vec(),
            },
        ]);
        assert_eq!(
            transient
                .get("https://maps.example.com/start", |_| true)
                .await
                .unwrap()
                .status,
            200
        );
        assert_eq!(transient.transport.calls.lock().unwrap().len(), 2);
        assert_eq!(
            transient.metrics_snapshot(),
            OutboundHttpMetricsSnapshot {
                logical_requests: 1,
                attempts: 2,
                accepted_responses: 1,
                transient_failures: 1,
                circuit_rejections: 0,
                ..OutboundHttpMetricsSnapshot::default()
            }
        );

        let client = OutboundHttpClient::new(
            OutboundEndpointPolicy::new(
                BTreeSet::from(["maps.example.com".to_owned()]),
                BTreeSet::from([443]),
                false,
            )
            .unwrap(),
            FakeTransport {
                answers: vec!["8.8.8.8".parse().unwrap()],
                responses: Mutex::new(VecDeque::new()),
                calls: Mutex::new(Vec::new()),
            },
            OutboundHttpLimits {
                max_attempts: 2,
                retry_backoff: Duration::ZERO,
                circuit_failure_threshold: 2,
                circuit_cooldown: Duration::from_millis(1),
                ..OutboundHttpLimits::default()
            },
        )
        .unwrap();
        let first = client.get("https://maps.example.com/start", |_| true).await;
        assert_eq!(first.err(), Some(OutboundHttpError::RequestFailed));
        let calls_after_failure = client.transport.calls.lock().unwrap().len();
        assert_eq!(calls_after_failure, 2);
        let open = client.get("https://maps.example.com/start", |_| true).await;
        assert_eq!(open.err(), Some(OutboundHttpError::CircuitOpen));
        assert_eq!(
            client.transport.calls.lock().unwrap().len(),
            calls_after_failure
        );

        client
            .transport
            .responses
            .lock()
            .unwrap()
            .push_back(TransportResponse {
                status: 200,
                content_type: Some("application/xml".to_owned()),
                location: None,
                body: b"<Capabilities/>".to_vec(),
            });
        tokio::time::sleep(Duration::from_millis(2)).await;
        let recovered = client
            .get("https://maps.example.com/start", |_| true)
            .await
            .unwrap();
        assert_eq!(recovered.status, 200);
        assert_eq!(
            client.metrics_snapshot(),
            OutboundHttpMetricsSnapshot {
                logical_requests: 3,
                attempts: 3,
                accepted_responses: 1,
                transient_failures: 2,
                circuit_rejections: 1,
                ..OutboundHttpMetricsSnapshot::default()
            }
        );
    }

    /// Accepts requests and never answers them.
    struct HangingTransport(AtomicU64);

    #[async_trait]
    impl OutboundTransport for HangingTransport {
        async fn resolve(&self, _: &str, _: u16) -> Result<Vec<IpAddr>, OutboundHttpError> {
            Ok(vec!["8.8.8.8".parse().unwrap()])
        }

        async fn get(
            &self,
            _: &Url,
            _: &str,
            _: SocketAddr,
            _: OutboundHttpLimits,
            _: Option<&str>,
        ) -> Result<TransportResponse, OutboundHttpError> {
            self.0.fetch_add(1, Ordering::Relaxed);
            std::future::pending().await
        }
    }

    #[tokio::test]
    async fn a_service_that_hangs_is_waited_for_once_then_tried_by_one_request_at_a_time() {
        let client = OutboundHttpClient::new(
            OutboundEndpointPolicy::new(
                BTreeSet::from(["maps.example.com".to_owned()]),
                BTreeSet::from([443]),
                false,
            )
            .unwrap(),
            HangingTransport(AtomicU64::new(0)),
            OutboundHttpLimits {
                response_timeout: Duration::from_millis(20),
                circuit_failure_threshold: 1,
                circuit_cooldown: Duration::from_millis(500),
                ..OutboundHttpLimits::default()
            },
        )
        .unwrap();
        let get = || async {
            client
                .get_stream("https://maps.example.com/start", |_| true)
                .await
                .err()
        };
        assert_eq!(get().await, Some(OutboundHttpError::TimedOut));
        assert_eq!(client.transport.0.load(Ordering::Relaxed), 1, "no retry");
        assert_eq!(get().await, Some(OutboundHttpError::CircuitOpen));
        tokio::time::sleep(Duration::from_millis(550)).await;
        let (first, second) = tokio::join!(get(), get());
        assert_eq!(first, Some(OutboundHttpError::TimedOut));
        assert_eq!(second, Some(OutboundHttpError::CircuitOpen));
        assert_eq!(client.transport.0.load(Ordering::Relaxed), 2);
    }

    #[tokio::test]
    async fn a_connection_without_an_answer_times_out_and_a_closed_port_fails() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let url = Url::parse(&format!("http://service.test:{}/", address.port())).unwrap();
        let limits = OutboundHttpLimits {
            timeout: Duration::from_millis(300),
            ..OutboundHttpLimits::default()
        };
        let get = || async {
            ReqwestOutboundTransport
                .get_stream(&url, "service.test", address, limits, None)
                .await
                .err()
        };
        // The system accepts the connection; nobody reads the request.
        assert_eq!(get().await, Some(OutboundHttpError::TimedOut));
        drop(listener);
        assert!(get().await.is_some_and(OutboundHttpError::is_outage));
    }

    #[tokio::test]
    async fn stream_revalidates_redirects_and_fails_at_aggregate_body_ceiling() {
        let client = client(vec![
            TransportResponse {
                status: 302,
                content_type: None,
                location: Some("/final".to_owned()),
                body: Vec::new(),
            },
            TransportResponse {
                status: 200,
                content_type: Some("application/octet-stream".to_owned()),
                location: None,
                body: vec![7; 33],
            },
        ]);
        let mut response = client
            .get_stream("https://maps.example.com/start", |_| true)
            .await
            .unwrap();
        assert_eq!(response.status, 200);
        assert_eq!(
            response.body.next().await.unwrap().err(),
            Some(OutboundHttpError::ResponseLimit)
        );
        assert!(response.body.next().await.is_none());
        assert_eq!(
            client.metrics_snapshot(),
            OutboundHttpMetricsSnapshot {
                logical_requests: 1,
                attempts: 2,
                accepted_responses: 1,
                stream_failures: 1,
                ..OutboundHttpMetricsSnapshot::default()
            }
        );
        let calls = client.transport.calls.lock().unwrap();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].0, "/start");
        assert_eq!(calls[1].0, "/final");
    }

    #[tokio::test]
    async fn tracks_stream_completion_and_abandonment_without_endpoint_dimensions() {
        let response = || TransportResponse {
            status: 200,
            content_type: Some("application/octet-stream".to_owned()),
            location: None,
            body: vec![1, 2, 3],
        };
        let client = client(vec![response(), response()]);
        let mut completed = client
            .get_stream("https://maps.example.com/start", |_| true)
            .await
            .unwrap();
        assert_eq!(completed.body.next().await.unwrap().unwrap(), vec![1, 2, 3]);
        assert!(completed.body.next().await.is_none());

        let abandoned = client
            .get_stream("https://maps.example.com/start", |_| true)
            .await
            .unwrap();
        drop(abandoned);
        assert_eq!(
            client.metrics_snapshot(),
            OutboundHttpMetricsSnapshot {
                logical_requests: 2,
                attempts: 2,
                accepted_responses: 2,
                streamed_bytes: 3,
                stream_completions: 1,
                stream_abandonments: 1,
                ..OutboundHttpMetricsSnapshot::default()
            }
        );
    }

    #[tokio::test]
    async fn rejects_policy_dns_redirect_and_response_limit_failures() {
        let denied = client(Vec::new())
            .get("https://maps.example.com/private", |_| false)
            .await;
        assert_eq!(denied.err(), Some(OutboundHttpError::EndpointDenied));

        let private = OutboundHttpClient::new(
            OutboundEndpointPolicy::new(
                BTreeSet::from(["maps.example.com".to_owned()]),
                BTreeSet::from([443]),
                false,
            )
            .unwrap(),
            FakeTransport {
                answers: vec!["127.0.0.1".parse().unwrap()],
                responses: Mutex::new(VecDeque::new()),
                calls: Mutex::new(Vec::new()),
            },
            OutboundHttpLimits::default(),
        )
        .unwrap()
        .get("https://maps.example.com/start", |_| true)
        .await;
        assert_eq!(private.err(), Some(OutboundHttpError::EndpointDenied));

        let cross_host = client(vec![TransportResponse {
            status: 302,
            content_type: None,
            location: Some("https://internal.example/final".to_owned()),
            body: Vec::new(),
        }])
        .get("https://maps.example.com/start", |_| true)
        .await;
        assert_eq!(cross_host.err(), Some(OutboundHttpError::EndpointDenied));

        let oversized = client(vec![TransportResponse {
            status: 200,
            content_type: None,
            location: None,
            body: vec![0; 33],
        }])
        .get("https://maps.example.com/start", |_| true)
        .await;
        assert_eq!(oversized.err(), Some(OutboundHttpError::ResponseLimit));
    }
}
