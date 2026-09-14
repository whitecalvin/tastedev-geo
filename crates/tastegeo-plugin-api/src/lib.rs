#![doc = "Versioned extension capabilities, lifecycle, and failure-isolation contracts."]
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const COMPONENT: &str = "plugin_api";
pub const HOST_API_VERSION: ApiVersion = ApiVersion { major: 1, minor: 0 };

const MAX_PLUGIN_ID_BYTES: usize = 128;
const MAX_CAPABILITIES: usize = 64;
const MAX_CAPABILITY_BYTES: usize = 96;
const MAX_OPERATION_BYTES: usize = 96;
const MAX_REQUEST_BYTES: usize = 16 * 1024 * 1024;
const MAX_RESPONSE_BYTES: usize = 64 * 1024 * 1024;
const MAX_CONCURRENCY: usize = 1024;
const MAX_CALL_DURATION: Duration = Duration::from_secs(300);
const MAX_REGISTERED_PLUGINS: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ApiVersion {
    pub major: u16,
    pub minor: u16,
}

impl ApiVersion {
    #[must_use]
    pub const fn is_compatible_with(self, host: Self) -> bool {
        self.major != 0 && self.major == host.major && self.minor <= host.minor
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Capability(String);

impl Capability {
    /// Creates a bounded, lowercase capability identifier such as `datastore.read`.
    ///
    /// # Errors
    /// Returns [`PluginError::InvalidDescriptor`] for an invalid identifier.
    pub fn parse(value: impl Into<String>) -> Result<Self, PluginError> {
        let value = value.into();
        if !valid_identifier(&value, MAX_CAPABILITY_BYTES, true) {
            return Err(PluginError::InvalidDescriptor);
        }
        Ok(Self(value))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourceLimits {
    pub max_request_bytes: usize,
    pub max_response_bytes: usize,
    pub max_concurrency: usize,
    pub max_call_duration: Duration,
}

impl ResourceLimits {
    pub const CORE_DEFAULT: Self = Self {
        max_request_bytes: 1024 * 1024,
        max_response_bytes: 4 * 1024 * 1024,
        max_concurrency: 8,
        max_call_duration: Duration::from_secs(30),
    };

    fn validate(self) -> Result<(), PluginError> {
        if self.max_request_bytes == 0
            || self.max_request_bytes > MAX_REQUEST_BYTES
            || self.max_response_bytes == 0
            || self.max_response_bytes > MAX_RESPONSE_BYTES
            || self.max_concurrency == 0
            || self.max_concurrency > MAX_CONCURRENCY
            || self.max_call_duration.is_zero()
            || self.max_call_duration > MAX_CALL_DURATION
        {
            return Err(PluginError::InvalidDescriptor);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginDescriptor {
    pub id: String,
    pub api_version: ApiVersion,
    pub capabilities: BTreeSet<Capability>,
    pub limits: ResourceLimits,
}

impl PluginDescriptor {
    /// Validates descriptor identity, version compatibility, capabilities, and resource ceilings.
    ///
    /// # Errors
    /// Returns a stable descriptor or compatibility error.
    pub fn validate(&self) -> Result<(), PluginError> {
        if !valid_identifier(&self.id, MAX_PLUGIN_ID_BYTES, false)
            || self.capabilities.is_empty()
            || self.capabilities.len() > MAX_CAPABILITIES
        {
            return Err(PluginError::InvalidDescriptor);
        }
        if !self.api_version.is_compatible_with(HOST_API_VERSION) {
            return Err(PluginError::IncompatibleVersion);
        }
        self.limits.validate()
    }
}

fn valid_identifier(value: &str, limit: usize, allow_dot: bool) -> bool {
    !value.is_empty()
        && value.len() <= limit
        && value.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && value.bytes().all(|byte| {
            byte.is_ascii_lowercase()
                || byte.is_ascii_digit()
                || byte == b'-'
                || byte == b'_'
                || (allow_dot && byte == b'.')
        })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum LifecycleState {
    Registered = 0,
    Starting = 1,
    Running = 2,
    Stopping = 3,
    Stopped = 4,
    Failed = 5,
}

impl LifecycleState {
    fn from_raw(raw: u8) -> Self {
        match raw {
            0 => Self::Registered,
            1 => Self::Starting,
            2 => Self::Running,
            3 => Self::Stopping,
            4 => Self::Stopped,
            _ => Self::Failed,
        }
    }
}

#[derive(Clone, Debug)]
pub struct CancellationToken {
    cancelled: Arc<AtomicBool>,
    deadline: Instant,
}

impl CancellationToken {
    fn new(deadline: Instant) -> Self {
        Self {
            cancelled: Arc::new(AtomicBool::new(false)),
            deadline,
        }
    }

    /// Creates a caller-controlled cancellation token with a bounded deadline.
    ///
    /// # Errors
    /// Rejects zero, excessive, or overflowing timeouts.
    pub fn with_timeout(timeout: Duration) -> Result<Self, PluginError> {
        if timeout.is_zero() || timeout > MAX_CALL_DURATION {
            return Err(PluginError::InvalidRequest);
        }
        let deadline = Instant::now()
            .checked_add(timeout)
            .ok_or(PluginError::InvalidRequest)?;
        Ok(Self::new(deadline))
    }

    fn bounded_by(&self, deadline: Instant) -> Self {
        Self {
            cancelled: self.cancelled.clone(),
            deadline: self.deadline.min(deadline),
        }
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }

    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire) || Instant::now() >= self.deadline
    }

    #[must_use]
    pub fn remaining(&self) -> Duration {
        self.deadline.saturating_duration_since(Instant::now())
    }
}

#[derive(Clone, Debug)]
pub struct PluginContext {
    pub host_api_version: ApiVersion,
}

#[derive(Clone, Debug)]
pub struct PluginRequest {
    capability: Capability,
    operation: String,
    payload: Vec<u8>,
    deadline: Instant,
}

impl PluginRequest {
    /// Constructs a bounded request with a relative deadline.
    ///
    /// # Errors
    /// Rejects invalid operation names, empty payloads, oversized inputs, and invalid deadlines.
    pub fn new(
        capability: Capability,
        operation: impl Into<String>,
        payload: Vec<u8>,
        timeout: Duration,
    ) -> Result<Self, PluginError> {
        let operation = operation.into();
        if !valid_identifier(&operation, MAX_OPERATION_BYTES, true)
            || payload.is_empty()
            || payload.len() > MAX_REQUEST_BYTES
            || timeout.is_zero()
            || timeout > MAX_CALL_DURATION
        {
            return Err(PluginError::InvalidRequest);
        }
        let deadline = Instant::now()
            .checked_add(timeout)
            .ok_or(PluginError::InvalidRequest)?;
        Ok(Self {
            capability,
            operation,
            payload,
            deadline,
        })
    }

    #[must_use]
    pub fn capability(&self) -> &Capability {
        &self.capability
    }

    #[must_use]
    pub fn operation(&self) -> &str {
        &self.operation
    }

    #[must_use]
    pub fn payload(&self) -> &[u8] {
        &self.payload
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginResponse(Vec<u8>);

impl PluginResponse {
    /// Creates a non-empty globally bounded response.
    ///
    /// # Errors
    /// Rejects empty or globally oversized payloads.
    pub fn new(payload: Vec<u8>) -> Result<Self, PluginError> {
        if payload.is_empty() || payload.len() > MAX_RESPONSE_BYTES {
            return Err(PluginError::LimitExceeded);
        }
        Ok(Self(payload))
    }

    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluginError {
    InvalidDescriptor,
    IncompatibleVersion,
    InvalidRequest,
    UnsupportedCapability,
    InvalidLifecycle,
    LimitExceeded,
    Cancelled,
    Failed,
    NotFound,
    AlreadyRegistered,
    RegistryFull,
}

impl fmt::Display for PluginError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidDescriptor => "invalid plugin descriptor",
            Self::IncompatibleVersion => "incompatible plugin API version",
            Self::InvalidRequest => "invalid plugin request",
            Self::UnsupportedCapability => "unsupported plugin capability",
            Self::InvalidLifecycle => "invalid plugin lifecycle transition",
            Self::LimitExceeded => "plugin resource limit exceeded",
            Self::Cancelled => "plugin request cancelled",
            Self::Failed => "plugin operation failed",
            Self::NotFound => "plugin is not registered",
            Self::AlreadyRegistered => "plugin is already registered",
            Self::RegistryFull => "plugin registry limit exceeded",
        })
    }
}

impl Error for PluginError {}

pub trait Plugin: Send + Sync + 'static {
    fn descriptor(&self) -> PluginDescriptor;

    /// Initializes plugin resources for the compatible host context.
    ///
    /// # Errors
    /// Returns a stable plugin error without exposing internal configuration.
    fn start(&self, context: &PluginContext) -> Result<(), PluginError>;

    /// Executes one capability request while cooperatively observing cancellation.
    ///
    /// # Errors
    /// Returns a stable operation, resource, or cancellation error.
    fn call(
        &self,
        request: &PluginRequest,
        cancellation: &CancellationToken,
    ) -> Result<PluginResponse, PluginError>;

    /// Releases plugin resources after all calls have drained.
    ///
    /// # Errors
    /// Returns a stable plugin error when shutdown cannot complete safely.
    fn stop(&self) -> Result<(), PluginError>;
}

pub struct PluginHost<P: Plugin> {
    plugin: P,
    descriptor: PluginDescriptor,
    lifecycle: AtomicU8,
    lifecycle_guard: Mutex<()>,
    active_calls: AtomicUsize,
}

impl<P: Plugin> PluginHost<P> {
    /// Registers a plugin after validating its immutable descriptor.
    ///
    /// # Errors
    /// Returns a descriptor or API compatibility error before lifecycle callbacks can run.
    pub fn register(plugin: P) -> Result<Self, PluginError> {
        let descriptor = plugin.descriptor();
        descriptor.validate()?;
        Ok(Self {
            plugin,
            descriptor,
            lifecycle: AtomicU8::new(LifecycleState::Registered as u8),
            lifecycle_guard: Mutex::new(()),
            active_calls: AtomicUsize::new(0),
        })
    }

    #[must_use]
    pub fn descriptor(&self) -> &PluginDescriptor {
        &self.descriptor
    }

    #[must_use]
    pub fn state(&self) -> LifecycleState {
        LifecycleState::from_raw(self.lifecycle.load(Ordering::Acquire))
    }

    /// Starts a registered or previously stopped plugin exactly once per transition.
    ///
    /// # Errors
    /// Rejects invalid transitions and isolates callback errors or panics as failed state.
    pub fn start(&self) -> Result<(), PluginError> {
        let _guard = self
            .lifecycle_guard
            .lock()
            .map_err(|_| PluginError::Failed)?;
        if !matches!(
            self.state(),
            LifecycleState::Registered | LifecycleState::Stopped
        ) {
            return Err(PluginError::InvalidLifecycle);
        }
        self.lifecycle
            .store(LifecycleState::Starting as u8, Ordering::Release);
        let context = PluginContext {
            host_api_version: HOST_API_VERSION,
        };
        match catch_unwind(AssertUnwindSafe(|| self.plugin.start(&context))) {
            Ok(Ok(())) => {
                self.lifecycle
                    .store(LifecycleState::Running as u8, Ordering::Release);
                Ok(())
            }
            Ok(Err(error)) => {
                self.lifecycle
                    .store(LifecycleState::Failed as u8, Ordering::Release);
                Err(error)
            }
            Err(_) => {
                self.lifecycle
                    .store(LifecycleState::Failed as u8, Ordering::Release);
                Err(PluginError::Failed)
            }
        }
    }

    /// Stops a running plugin only after all calls have drained.
    ///
    /// # Errors
    /// Rejects invalid transitions, active calls, and callback failure or panic.
    pub fn stop(&self) -> Result<(), PluginError> {
        let _guard = self
            .lifecycle_guard
            .lock()
            .map_err(|_| PluginError::Failed)?;
        if self.state() != LifecycleState::Running {
            return Err(PluginError::InvalidLifecycle);
        }
        if self.active_calls.load(Ordering::Acquire) != 0 {
            return Err(PluginError::InvalidLifecycle);
        }
        self.lifecycle
            .store(LifecycleState::Stopping as u8, Ordering::Release);
        match catch_unwind(AssertUnwindSafe(|| self.plugin.stop())) {
            Ok(Ok(())) => {
                self.lifecycle
                    .store(LifecycleState::Stopped as u8, Ordering::Release);
                Ok(())
            }
            Ok(Err(error)) => {
                self.lifecycle
                    .store(LifecycleState::Failed as u8, Ordering::Release);
                Err(error)
            }
            Err(_) => {
                self.lifecycle
                    .store(LifecycleState::Failed as u8, Ordering::Release);
                Err(PluginError::Failed)
            }
        }
    }

    /// Invokes one supported capability under input, output, deadline, concurrency, and panic
    /// isolation boundaries.
    ///
    /// # Errors
    /// Returns a stable lifecycle, capability, resource, cancellation, or plugin error.
    pub fn call(&self, request: &PluginRequest) -> Result<PluginResponse, PluginError> {
        let cancellation = CancellationToken::new(request.deadline);
        self.call_with_cancellation(request, &cancellation)
    }

    /// Invokes one request using a caller-owned token that may be cancelled from another thread.
    /// The caller deadline, request deadline, and descriptor ceiling are combined by choosing the
    /// earliest instant.
    ///
    /// # Errors
    /// Returns a stable lifecycle, capability, resource, cancellation, or plugin error.
    pub fn call_with_cancellation(
        &self,
        request: &PluginRequest,
        caller_cancellation: &CancellationToken,
    ) -> Result<PluginResponse, PluginError> {
        if !self.descriptor.capabilities.contains(request.capability()) {
            return Err(PluginError::UnsupportedCapability);
        }
        if request.payload.len() > self.descriptor.limits.max_request_bytes {
            return Err(PluginError::LimitExceeded);
        }
        let effective_deadline = request.deadline.min(
            Instant::now()
                .checked_add(self.descriptor.limits.max_call_duration)
                .ok_or(PluginError::LimitExceeded)?,
        );
        let cancellation = caller_cancellation.bounded_by(effective_deadline);
        if cancellation.is_cancelled() {
            return Err(PluginError::Cancelled);
        }
        let lifecycle = self
            .lifecycle_guard
            .lock()
            .map_err(|_| PluginError::Failed)?;
        if self.state() != LifecycleState::Running {
            return Err(PluginError::InvalidLifecycle);
        }
        let _permit =
            ActiveCall::acquire(&self.active_calls, self.descriptor.limits.max_concurrency)?;
        drop(lifecycle);
        let result = catch_unwind(AssertUnwindSafe(|| {
            self.plugin.call(request, &cancellation)
        }));
        if cancellation.is_cancelled() {
            cancellation.cancel();
            return Err(PluginError::Cancelled);
        }
        let response = if let Ok(result) = result {
            result?
        } else {
            self.lifecycle
                .store(LifecycleState::Failed as u8, Ordering::Release);
            return Err(PluginError::Failed);
        };
        if response.0.len() > self.descriptor.limits.max_response_bytes {
            return Err(PluginError::LimitExceeded);
        }
        Ok(response)
    }
}

struct ActiveCall<'a>(&'a AtomicUsize);

impl<'a> ActiveCall<'a> {
    fn acquire(counter: &'a AtomicUsize, limit: usize) -> Result<Self, PluginError> {
        counter
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |current| {
                (current < limit).then_some(current + 1)
            })
            .map_err(|_| PluginError::LimitExceeded)?;
        Ok(Self(counter))
    }
}

impl Drop for ActiveCall<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

trait ErasedPluginHost: Send + Sync {
    fn descriptor(&self) -> PluginDescriptor;
    fn start(&self) -> Result<(), PluginError>;
    fn stop(&self) -> Result<(), PluginError>;
    fn call(
        &self,
        request: &PluginRequest,
        cancellation: &CancellationToken,
    ) -> Result<PluginResponse, PluginError>;
    fn can_unregister(&self) -> bool;
}

impl<P: Plugin> ErasedPluginHost for PluginHost<P> {
    fn descriptor(&self) -> PluginDescriptor {
        self.descriptor.clone()
    }

    fn start(&self) -> Result<(), PluginError> {
        self.start()
    }

    fn stop(&self) -> Result<(), PluginError> {
        self.stop()
    }

    fn call(
        &self,
        request: &PluginRequest,
        cancellation: &CancellationToken,
    ) -> Result<PluginResponse, PluginError> {
        self.call_with_cancellation(request, cancellation)
    }

    fn can_unregister(&self) -> bool {
        matches!(
            self.state(),
            LifecycleState::Registered | LifecycleState::Stopped | LifecycleState::Failed
        ) && self.active_calls.load(Ordering::Acquire) == 0
    }
}

struct RegistryEntry {
    host: Arc<dyn ErasedPluginHost>,
    registered: AtomicBool,
    active_operations: AtomicUsize,
    registration_gate: Mutex<()>,
}

impl RegistryEntry {
    fn begin_operation(&self) -> Result<RegistryOperation<'_>, PluginError> {
        let _gate = self
            .registration_gate
            .lock()
            .map_err(|_| PluginError::Failed)?;
        if !self.registered.load(Ordering::Acquire) {
            return Err(PluginError::NotFound);
        }
        self.active_operations.fetch_add(1, Ordering::AcqRel);
        Ok(RegistryOperation(self))
    }
}

struct RegistryOperation<'a>(&'a RegistryEntry);

impl Drop for RegistryOperation<'_> {
    fn drop(&mut self) {
        self.0.active_operations.fetch_sub(1, Ordering::AcqRel);
    }
}

/// Bounded process-local registry for heterogeneous source-API plugins.
pub struct PluginRegistry {
    max_plugins: usize,
    entries: Mutex<BTreeMap<String, Arc<RegistryEntry>>>,
}

impl PluginRegistry {
    /// Creates a registry with an explicit bounded plugin count.
    ///
    /// # Errors
    /// Rejects zero or globally excessive capacity.
    pub fn new(max_plugins: usize) -> Result<Self, PluginError> {
        if max_plugins == 0 || max_plugins > MAX_REGISTERED_PLUGINS {
            return Err(PluginError::LimitExceeded);
        }
        Ok(Self {
            max_plugins,
            entries: Mutex::new(BTreeMap::new()),
        })
    }

    /// Validates and registers one plugin without starting it.
    ///
    /// # Errors
    /// Rejects invalid plugins, duplicate identifiers, poisoned state, or capacity exhaustion.
    pub fn register<P: Plugin>(&self, plugin: P) -> Result<(), PluginError> {
        let host = Arc::new(PluginHost::register(plugin)?);
        let id = host.descriptor.id.clone();
        let mut entries = self.entries.lock().map_err(|_| PluginError::Failed)?;
        if entries.contains_key(&id) {
            return Err(PluginError::AlreadyRegistered);
        }
        if entries.len() >= self.max_plugins {
            return Err(PluginError::RegistryFull);
        }
        entries.insert(
            id,
            Arc::new(RegistryEntry {
                host,
                registered: AtomicBool::new(true),
                active_operations: AtomicUsize::new(0),
                registration_gate: Mutex::new(()),
            }),
        );
        Ok(())
    }

    /// Returns a descriptor snapshot for a registered plugin.
    ///
    /// # Errors
    /// Returns a stable not-found or registry failure.
    pub fn descriptor(&self, id: &str) -> Result<PluginDescriptor, PluginError> {
        let entry = self.entry(id)?;
        let _operation = entry.begin_operation()?;
        Ok(entry.host.descriptor())
    }

    /// Starts one registered plugin.
    ///
    /// # Errors
    /// Returns a registry, lifecycle, or isolated plugin error.
    pub fn start(&self, id: &str) -> Result<(), PluginError> {
        let entry = self.entry(id)?;
        let _operation = entry.begin_operation()?;
        entry.host.start()
    }

    /// Stops one running plugin after its calls have drained.
    ///
    /// # Errors
    /// Returns a registry, lifecycle, or isolated plugin error.
    pub fn stop(&self, id: &str) -> Result<(), PluginError> {
        let entry = self.entry(id)?;
        let _operation = entry.begin_operation()?;
        entry.host.stop()
    }

    /// Dispatches to one registered plugin using a caller-owned cancellation token.
    ///
    /// # Errors
    /// Returns a registry, lifecycle, capability, resource, cancellation, or plugin error.
    pub fn call(
        &self,
        id: &str,
        request: &PluginRequest,
        cancellation: &CancellationToken,
    ) -> Result<PluginResponse, PluginError> {
        let entry = self.entry(id)?;
        let _operation = entry.begin_operation()?;
        entry.host.call(request, cancellation)
    }

    /// Removes an inactive registered, stopped, or failed plugin.
    ///
    /// # Errors
    /// Rejects missing plugins and any lifecycle or registry operation still in flight.
    pub fn unregister(&self, id: &str) -> Result<(), PluginError> {
        let mut entries = self.entries.lock().map_err(|_| PluginError::Failed)?;
        let entry = entries.get(id).cloned().ok_or(PluginError::NotFound)?;
        let _gate = entry
            .registration_gate
            .lock()
            .map_err(|_| PluginError::Failed)?;
        if entry.active_operations.load(Ordering::Acquire) != 0 || !entry.host.can_unregister() {
            return Err(PluginError::InvalidLifecycle);
        }
        entry.registered.store(false, Ordering::Release);
        entries.remove(id);
        Ok(())
    }

    /// Returns the registered plugin count without masking poisoned state.
    ///
    /// # Errors
    /// Returns a stable registry failure if the registry lock is poisoned.
    pub fn len(&self) -> Result<usize, PluginError> {
        self.entries
            .lock()
            .map(|entries| entries.len())
            .map_err(|_| PluginError::Failed)
    }

    /// Reports whether the registry is empty without masking poisoned state.
    ///
    /// # Errors
    /// Returns a stable registry failure if the registry lock is poisoned.
    pub fn is_empty(&self) -> Result<bool, PluginError> {
        self.len().map(|length| length == 0)
    }

    fn entry(&self, id: &str) -> Result<Arc<RegistryEntry>, PluginError> {
        if !valid_identifier(id, MAX_PLUGIN_ID_BYTES, false) {
            return Err(PluginError::NotFound);
        }
        self.entries
            .lock()
            .map_err(|_| PluginError::Failed)?
            .get(id)
            .cloned()
            .ok_or(PluginError::NotFound)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Barrier;

    struct EchoPlugin {
        descriptor: PluginDescriptor,
        panic_on_call: bool,
    }

    impl EchoPlugin {
        fn new(limits: ResourceLimits) -> Self {
            Self {
                descriptor: PluginDescriptor {
                    id: "echo-plugin".to_owned(),
                    api_version: HOST_API_VERSION,
                    capabilities: BTreeSet::from([Capability::parse("datastore.read").unwrap()]),
                    limits,
                },
                panic_on_call: false,
            }
        }
    }

    impl Plugin for EchoPlugin {
        fn descriptor(&self) -> PluginDescriptor {
            self.descriptor.clone()
        }

        fn start(&self, context: &PluginContext) -> Result<(), PluginError> {
            assert_eq!(context.host_api_version, HOST_API_VERSION);
            Ok(())
        }

        fn call(
            &self,
            request: &PluginRequest,
            cancellation: &CancellationToken,
        ) -> Result<PluginResponse, PluginError> {
            assert!(!self.panic_on_call, "isolated plugin panic");
            if cancellation.is_cancelled() {
                return Err(PluginError::Cancelled);
            }
            PluginResponse::new(request.payload().to_vec())
        }

        fn stop(&self) -> Result<(), PluginError> {
            Ok(())
        }
    }

    fn request(payload: &[u8]) -> PluginRequest {
        PluginRequest::new(
            Capability::parse("datastore.read").unwrap(),
            "query",
            payload.to_vec(),
            Duration::from_secs(1),
        )
        .unwrap()
    }

    #[test]
    fn validates_version_identifiers_capabilities_and_limits() {
        assert!(ApiVersion { major: 1, minor: 0 }.is_compatible_with(HOST_API_VERSION));
        assert!(!ApiVersion { major: 2, minor: 0 }.is_compatible_with(HOST_API_VERSION));
        assert_eq!(
            Capability::parse("Bad Capability"),
            Err(PluginError::InvalidDescriptor)
        );
        let mut plugin = EchoPlugin::new(ResourceLimits::CORE_DEFAULT);
        plugin.descriptor.api_version = ApiVersion { major: 2, minor: 0 };
        assert!(matches!(
            PluginHost::register(plugin),
            Err(PluginError::IncompatibleVersion)
        ));
        let invalid = ResourceLimits {
            max_concurrency: 0,
            ..ResourceLimits::CORE_DEFAULT
        };
        assert!(matches!(
            PluginHost::register(EchoPlugin::new(invalid)),
            Err(PluginError::InvalidDescriptor)
        ));
    }

    #[test]
    fn lifecycle_and_capability_negotiation_are_fail_closed() {
        let host = PluginHost::register(EchoPlugin::new(ResourceLimits::CORE_DEFAULT)).unwrap();
        assert_eq!(
            host.call(&request(b"before")),
            Err(PluginError::InvalidLifecycle)
        );
        host.start().unwrap();
        assert_eq!(host.state(), LifecycleState::Running);
        let unsupported = PluginRequest::new(
            Capability::parse("style.render").unwrap(),
            "render",
            b"x".to_vec(),
            Duration::from_secs(1),
        )
        .unwrap();
        assert_eq!(
            host.call(&unsupported),
            Err(PluginError::UnsupportedCapability)
        );
        assert_eq!(host.call(&request(b"echo")).unwrap().as_bytes(), b"echo");
        host.stop().unwrap();
        assert_eq!(host.state(), LifecycleState::Stopped);
        assert_eq!(
            host.call(&request(b"after")),
            Err(PluginError::InvalidLifecycle)
        );
    }

    #[test]
    fn request_response_deadline_and_panic_boundaries_are_stable() {
        let limits = ResourceLimits {
            max_request_bytes: 2,
            max_response_bytes: 2,
            ..ResourceLimits::CORE_DEFAULT
        };
        let host = PluginHost::register(EchoPlugin::new(limits)).unwrap();
        host.start().unwrap();
        assert_eq!(
            host.call(&request(b"large")),
            Err(PluginError::LimitExceeded)
        );

        let mut panicking = EchoPlugin::new(ResourceLimits::CORE_DEFAULT);
        panicking.panic_on_call = true;
        let panicking = PluginHost::register(panicking).unwrap();
        panicking.start().unwrap();
        assert_eq!(panicking.call(&request(b"x")), Err(PluginError::Failed));
        assert_eq!(panicking.state(), LifecycleState::Failed);
        assert_eq!(
            panicking.call(&request(b"x")),
            Err(PluginError::InvalidLifecycle)
        );

        let expired = PluginRequest {
            deadline: Instant::now(),
            ..request(b"x")
        };
        assert_eq!(host.call(&expired), Err(PluginError::Cancelled));
    }

    struct BlockingPlugin {
        descriptor: PluginDescriptor,
        entered: Arc<Barrier>,
        release: Arc<Barrier>,
    }

    impl Plugin for BlockingPlugin {
        fn descriptor(&self) -> PluginDescriptor {
            self.descriptor.clone()
        }

        fn start(&self, _: &PluginContext) -> Result<(), PluginError> {
            Ok(())
        }

        fn call(
            &self,
            _: &PluginRequest,
            _: &CancellationToken,
        ) -> Result<PluginResponse, PluginError> {
            self.entered.wait();
            self.release.wait();
            PluginResponse::new(b"x".to_vec())
        }

        fn stop(&self) -> Result<(), PluginError> {
            Ok(())
        }
    }

    #[test]
    fn concurrency_limit_and_active_stop_are_fail_closed() {
        let entered = Arc::new(Barrier::new(2));
        let release = Arc::new(Barrier::new(2));
        let plugin = BlockingPlugin {
            descriptor: PluginDescriptor {
                id: "blocking-plugin".to_owned(),
                api_version: HOST_API_VERSION,
                capabilities: BTreeSet::from([Capability::parse("datastore.read").unwrap()]),
                limits: ResourceLimits {
                    max_concurrency: 1,
                    ..ResourceLimits::CORE_DEFAULT
                },
            },
            entered: entered.clone(),
            release: release.clone(),
        };
        let host = Arc::new(PluginHost::register(plugin).unwrap());
        host.start().unwrap();
        let worker_host = host.clone();
        let worker = std::thread::spawn(move || worker_host.call(&request(b"x")));
        entered.wait();
        assert_eq!(host.call(&request(b"y")), Err(PluginError::LimitExceeded));
        assert_eq!(host.stop(), Err(PluginError::InvalidLifecycle));
        release.wait();
        assert_eq!(worker.join().unwrap().unwrap().as_bytes(), b"x");
        host.stop().unwrap();
    }

    struct CancellablePlugin {
        descriptor: PluginDescriptor,
        entered: Arc<Barrier>,
    }

    impl Plugin for CancellablePlugin {
        fn descriptor(&self) -> PluginDescriptor {
            self.descriptor.clone()
        }

        fn start(&self, _: &PluginContext) -> Result<(), PluginError> {
            Ok(())
        }

        fn call(
            &self,
            _: &PluginRequest,
            cancellation: &CancellationToken,
        ) -> Result<PluginResponse, PluginError> {
            self.entered.wait();
            while !cancellation.is_cancelled() {
                std::thread::yield_now();
            }
            Err(PluginError::Cancelled)
        }

        fn stop(&self) -> Result<(), PluginError> {
            Ok(())
        }
    }

    #[test]
    fn caller_cancellation_reaches_an_active_plugin_call() {
        let entered = Arc::new(Barrier::new(2));
        let plugin = CancellablePlugin {
            descriptor: PluginDescriptor {
                id: "cancellable-plugin".to_owned(),
                api_version: HOST_API_VERSION,
                capabilities: BTreeSet::from([Capability::parse("datastore.read").unwrap()]),
                limits: ResourceLimits::CORE_DEFAULT,
            },
            entered: entered.clone(),
        };
        let host = Arc::new(PluginHost::register(plugin).unwrap());
        host.start().unwrap();
        let cancellation = CancellationToken::with_timeout(Duration::from_secs(1)).unwrap();
        let worker_token = cancellation.clone();
        let worker_host = host.clone();
        let worker = std::thread::spawn(move || {
            worker_host.call_with_cancellation(&request(b"x"), &worker_token)
        });
        entered.wait();
        cancellation.cancel();
        assert_eq!(worker.join().unwrap(), Err(PluginError::Cancelled));
        host.stop().unwrap();
    }

    #[test]
    fn bounded_registry_rejects_duplicates_and_dispatches_lifecycle() {
        let registry = PluginRegistry::new(1).unwrap();
        registry
            .register(EchoPlugin::new(ResourceLimits::CORE_DEFAULT))
            .unwrap();
        assert_eq!(registry.len().unwrap(), 1);
        assert_eq!(
            registry.register(EchoPlugin::new(ResourceLimits::CORE_DEFAULT)),
            Err(PluginError::AlreadyRegistered)
        );
        let mut second = EchoPlugin::new(ResourceLimits::CORE_DEFAULT);
        second.descriptor.id = "second-plugin".to_owned();
        assert_eq!(registry.register(second), Err(PluginError::RegistryFull));
        assert_eq!(
            registry.descriptor("echo-plugin").unwrap().id,
            "echo-plugin"
        );
        registry.start("echo-plugin").unwrap();
        let cancellation = CancellationToken::with_timeout(Duration::from_secs(1)).unwrap();
        assert_eq!(
            registry
                .call("echo-plugin", &request(b"registry"), &cancellation)
                .unwrap()
                .as_bytes(),
            b"registry"
        );
        assert_eq!(
            registry.unregister("echo-plugin"),
            Err(PluginError::InvalidLifecycle)
        );
        registry.stop("echo-plugin").unwrap();
        registry.unregister("echo-plugin").unwrap();
        assert!(registry.is_empty().unwrap());
        assert_eq!(
            registry.descriptor("echo-plugin"),
            Err(PluginError::NotFound)
        );
    }

    #[test]
    fn registry_cannot_remove_an_active_dispatch() {
        let entered = Arc::new(Barrier::new(2));
        let release = Arc::new(Barrier::new(2));
        let plugin = BlockingPlugin {
            descriptor: PluginDescriptor {
                id: "blocking-plugin".to_owned(),
                api_version: HOST_API_VERSION,
                capabilities: BTreeSet::from([Capability::parse("datastore.read").unwrap()]),
                limits: ResourceLimits::CORE_DEFAULT,
            },
            entered: entered.clone(),
            release: release.clone(),
        };
        let registry = Arc::new(PluginRegistry::new(2).unwrap());
        registry.register(plugin).unwrap();
        registry.start("blocking-plugin").unwrap();
        let worker_registry = registry.clone();
        let worker = std::thread::spawn(move || {
            let cancellation = CancellationToken::with_timeout(Duration::from_secs(1)).unwrap();
            worker_registry.call("blocking-plugin", &request(b"x"), &cancellation)
        });
        entered.wait();
        assert_eq!(
            registry.unregister("blocking-plugin"),
            Err(PluginError::InvalidLifecycle)
        );
        release.wait();
        assert_eq!(worker.join().unwrap().unwrap().as_bytes(), b"x");
        registry.stop("blocking-plugin").unwrap();
        registry.unregister("blocking-plugin").unwrap();
    }
}
