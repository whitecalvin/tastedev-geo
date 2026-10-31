#![doc = "Authentication, default-deny authorization, secret handling, and audit decisions."]
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use argon2::{
    Algorithm, Argon2, Params, Version,
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString, rand_core::OsRng},
};
use serde::{Deserialize, Serialize};
use tastegeo_config::SecretReference;
use thiserror::Error;
use zeroize::Zeroize;

pub mod jwt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Principal {
    pub subject: String,
    pub roles: BTreeSet<String>,
}

impl Principal {
    #[must_use]
    pub fn authenticated(subject: impl Into<String>, roles: BTreeSet<String>) -> Self {
        Self {
            subject: subject.into(),
            roles,
        }
    }
}

const MAX_LOCAL_USERS: usize = 10_000;
const MAX_SUBJECT_BYTES: usize = 256;
const MAX_PASSWORD_BYTES: usize = 4096;
const MAX_ROLES_PER_USER: usize = 64;
const MAX_ROLE_BYTES: usize = 128;

pub struct LocalUserStore {
    users: BTreeMap<String, LocalUser>,
    dummy_password_hash: String,
}

#[derive(Debug)]
struct LocalUser {
    password_hash: String,
    roles: BTreeSet<String>,
}

impl LocalUserStore {
    /// Creates an empty store with a randomly salted Argon2id timing equalizer.
    ///
    /// # Panics
    /// Panics only if the compile-time Argon2 parameters reject the fixed valid dummy input.
    #[must_use]
    pub fn new() -> Self {
        let salt = SaltString::generate(&mut OsRng);
        let dummy_password_hash = local_argon2()
            .hash_password(b"non-credential timing equalizer", &salt)
            .expect("static dummy password is valid")
            .to_string();
        Self {
            users: BTreeMap::new(),
            dummy_password_hash,
        }
    }

    /// Hashes and inserts a bounded local credential using Argon2id.
    ///
    /// The plaintext password is held only by [`SecretValue`] and is never stored or formatted.
    ///
    /// # Errors
    /// Returns a non-secret validation, capacity, duplicate-user, or hashing error.
    pub fn insert(
        &mut self,
        subject: impl Into<String>,
        password: &SecretValue,
        roles: BTreeSet<String>,
    ) -> Result<(), LocalUserError> {
        let subject = subject.into();
        validate_local_identity(&subject, password.expose(), &roles)?;
        if self.users.len() >= MAX_LOCAL_USERS {
            return Err(LocalUserError::CapacityExceeded);
        }
        if self.users.contains_key(&subject) {
            return Err(LocalUserError::DuplicateUser);
        }
        let salt = SaltString::generate(&mut OsRng);
        let password_hash = local_argon2()
            .hash_password(password.expose().as_bytes(), &salt)
            .map_err(|_| LocalUserError::HashingFailed)?
            .to_string();
        self.users.insert(
            subject,
            LocalUser {
                password_hash,
                roles,
            },
        );
        Ok(())
    }

    /// Inserts an existing bounded Argon2id PHC hash without accepting plaintext storage.
    ///
    /// # Errors
    /// Returns an error for weak/malformed hashes or invalid, duplicate, or excessive identities.
    pub fn insert_password_hash(
        &mut self,
        subject: impl Into<String>,
        password_hash: &SecretValue,
        roles: BTreeSet<String>,
    ) -> Result<(), LocalUserError> {
        let subject = subject.into();
        if !valid_local_subject_and_roles(&subject, &roles) {
            return Err(LocalUserError::InvalidCredential);
        }
        validate_argon2id_hash(password_hash.expose())?;
        if self.users.len() >= MAX_LOCAL_USERS {
            return Err(LocalUserError::CapacityExceeded);
        }
        if self.users.contains_key(&subject) {
            return Err(LocalUserError::DuplicateUser);
        }
        self.users.insert(
            subject,
            LocalUser {
                password_hash: password_hash.expose().to_owned(),
                roles,
            },
        );
        Ok(())
    }

    /// Verifies one local password and returns its current roles.
    ///
    /// Missing users, malformed stored hashes, and wrong passwords share one non-disclosing error.
    ///
    /// # Errors
    /// Returns [`LocalUserError::AuthenticationFailed`] for every authentication failure.
    pub fn authenticate(
        &self,
        subject: &str,
        password: &SecretValue,
    ) -> Result<Principal, LocalUserError> {
        if subject.is_empty()
            || subject.len() > MAX_SUBJECT_BYTES
            || password.expose().is_empty()
            || password.expose().len() > MAX_PASSWORD_BYTES
        {
            return Err(LocalUserError::AuthenticationFailed);
        }
        let user = self.users.get(subject);
        let password_hash = user.map_or(self.dummy_password_hash.as_str(), |user| {
            user.password_hash.as_str()
        });
        let hash =
            PasswordHash::new(password_hash).map_err(|_| LocalUserError::AuthenticationFailed)?;
        local_argon2()
            .verify_password(password.expose().as_bytes(), &hash)
            .map_err(|_| LocalUserError::AuthenticationFailed)?;
        let user = user.ok_or(LocalUserError::AuthenticationFailed)?;
        Ok(Principal::authenticated(subject, user.roles.clone()))
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.users.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.users.is_empty()
    }

    /// Returns the sorted union of configured role names without credential material.
    #[must_use]
    pub fn role_names(&self) -> BTreeSet<String> {
        self.users
            .values()
            .flat_map(|user| user.roles.iter().cloned())
            .collect()
    }

    /// Returns one configured user's current roles without exposing its password hash.
    #[must_use]
    pub fn roles_for_user(&self, subject: &str) -> Option<BTreeSet<String>> {
        self.users.get(subject).map(|user| user.roles.clone())
    }

    /// Returns configured subject names without credential material.
    #[must_use]
    pub fn user_names(&self) -> BTreeSet<String> {
        self.users.keys().cloned().collect()
    }
}

impl Default for LocalUserStore {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for LocalUserStore {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LocalUserStore")
            .field("user_count", &self.users.len())
            .finish_non_exhaustive()
    }
}

fn local_argon2() -> Argon2<'static> {
    let parameters = Params::new(19_456, 2, 1, Some(32)).expect("static Argon2 parameters");
    Argon2::new(Algorithm::Argon2id, Version::V0x13, parameters)
}

fn validate_local_identity(
    subject: &str,
    password: &str,
    roles: &BTreeSet<String>,
) -> Result<(), LocalUserError> {
    if !valid_local_subject_and_roles(subject, roles)
        || password.is_empty()
        || password.len() > MAX_PASSWORD_BYTES
    {
        return Err(LocalUserError::InvalidCredential);
    }
    Ok(())
}

fn valid_local_subject_and_roles(subject: &str, roles: &BTreeSet<String>) -> bool {
    let valid_text = |value: &str, maximum: usize| {
        !value.is_empty()
            && value.len() <= maximum
            && value
                .chars()
                .all(|character| !character.is_control() && !character.is_whitespace())
    };
    valid_text(subject, MAX_SUBJECT_BYTES)
        && !roles.is_empty()
        && roles.len() <= MAX_ROLES_PER_USER
        && roles.iter().all(|role| valid_text(role, MAX_ROLE_BYTES))
}

fn validate_argon2id_hash(value: &str) -> Result<(), LocalUserError> {
    let hash = PasswordHash::new(value).map_err(|_| LocalUserError::InvalidCredential)?;
    let strong = hash.algorithm.as_str() == "argon2id"
        && hash.version == Some(19)
        && hash
            .params
            .get_decimal("m")
            .is_some_and(|value| value >= 19_456)
        && hash.params.get_decimal("t").is_some_and(|value| value >= 2)
        && hash.params.get_decimal("p").is_some_and(|value| value >= 1)
        && hash.hash.is_some_and(|output| output.len() >= 32);
    if strong {
        Ok(())
    } else {
        Err(LocalUserError::InvalidCredential)
    }
}

#[derive(Debug, Clone, Copy, Error, PartialEq, Eq)]
pub enum LocalUserError {
    #[error("local credential is invalid")]
    InvalidCredential,
    #[error("local user already exists")]
    DuplicateUser,
    #[error("local user capacity is exceeded")]
    CapacityExceeded,
    #[error("local password hashing failed")]
    HashingFailed,
    #[error("local authentication failed")]
    AuthenticationFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Action {
    Read,
    Write,
    Administer,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Resource {
    pub service: String,
    pub workspace: Option<String>,
    pub layer: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grant {
    pub role: String,
    pub action: Action,
    pub resource: Resource,
}

#[derive(Debug, Clone, Default)]
pub struct Policy {
    grants: Vec<Grant>,
}

impl Policy {
    #[must_use]
    pub fn new(grants: Vec<Grant>) -> Self {
        Self { grants }
    }

    /// Whether a grant for `service` is limited to a workspace or layer, so a capabilities
    /// document may list layers some callers cannot use.
    #[must_use]
    pub fn has_scoped_grants(&self, service: &str) -> bool {
        self.grants.iter().any(|grant| {
            grant.resource.service.eq_ignore_ascii_case(service)
                && (grant
                    .resource
                    .workspace
                    .as_deref()
                    .is_some_and(|value| value != "*")
                    || grant
                        .resource
                        .layer
                        .as_deref()
                        .is_some_and(|value| value != "*"))
        })
    }

    /// Evaluates a request with default-deny semantics.
    #[must_use]
    pub fn authorize(
        &self,
        principal: Option<&Principal>,
        action: Action,
        resource: &Resource,
    ) -> Decision {
        let Some(principal) = principal else {
            return Decision::Deny(DenyReason::Unauthenticated);
        };
        if self.grants.iter().any(|grant| {
            principal.roles.contains(&grant.role)
                && grant.action == action
                && scope_matches(&grant.resource, resource)
        }) {
            Decision::Allow
        } else {
            Decision::Deny(DenyReason::NoMatchingGrant)
        }
    }
}

fn scope_matches(grant: &Resource, requested: &Resource) -> bool {
    grant.service.eq_ignore_ascii_case(&requested.service)
        && optional_scope_matches(grant.workspace.as_deref(), requested.workspace.as_deref())
        && optional_scope_matches(grant.layer.as_deref(), requested.layer.as_deref())
}

fn optional_scope_matches(grant: Option<&str>, requested: Option<&str>) -> bool {
    match grant {
        None | Some("*") => true,
        Some(expected) => requested.is_some_and(|actual| expected == actual),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Deny(DenyReason),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DenyReason {
    Unauthenticated,
    NoMatchingGrant,
}

pub trait Environment: Send + Sync {
    fn read(&self, name: &str) -> Option<String>;
}

#[derive(Debug, Default)]
pub struct ProcessEnvironment;

impl Environment for ProcessEnvironment {
    fn read(&self, name: &str) -> Option<String> {
        std::env::var(name).ok()
    }
}

pub struct SecretResolver<E> {
    environment: E,
}

impl<E: Environment> SecretResolver<E> {
    #[must_use]
    pub fn new(environment: E) -> Self {
        Self { environment }
    }

    /// Resolves an already validated environment reference without including its value in errors.
    ///
    /// # Errors
    ///
    /// Returns `Unavailable` when the referenced variable is absent or empty.
    pub fn resolve(&self, reference: &SecretReference) -> Result<SecretValue, SecretError> {
        let value = self
            .environment
            .read(
                reference
                    .variable_name()
                    .ok_or(SecretError::InvalidReference)?,
            )
            .filter(|value| !value.is_empty())
            .ok_or(SecretError::Unavailable)?;
        SecretValue::from_owned(value)
    }
}

pub struct SecretValue(String);

impl SecretValue {
    /// Wraps an owned non-empty secret and zeroizes it on drop.
    ///
    /// # Errors
    ///
    /// Returns `Unavailable` for an empty value without exposing it.
    pub fn from_owned(value: String) -> Result<Self, SecretError> {
        if value.is_empty() {
            Err(SecretError::Unavailable)
        } else {
            Ok(Self(value))
        }
    }

    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SecretValue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SecretValue([REDACTED])")
    }
}

impl Drop for SecretValue {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

#[derive(Debug, Clone, Copy, Error, PartialEq, Eq)]
pub enum SecretError {
    #[error("secret reference is invalid")]
    InvalidReference,
    #[error("referenced secret is unavailable")]
    Unavailable,
}

const MAX_OUTBOUND_HOSTS: usize = 256;
const MAX_OUTBOUND_PORTS: usize = 64;
const MAX_RESOLVED_ADDRESSES: usize = 16;
const MAX_OUTBOUND_URL_BYTES: usize = 8_192;
const MAX_OUTBOUND_REDIRECTS: u8 = 5;

/// Closed outbound HTTP target policy used before DNS resolution and every redirect.
pub struct OutboundEndpointPolicy {
    allowed_hosts: BTreeSet<String>,
    allowed_ports: BTreeSet<u16>,
    allow_http: bool,
    max_url_bytes: usize,
    max_redirects: u8,
}

/// A syntactically validated target. Deliberately omits `Debug` to avoid accidental URL logging.
#[derive(Clone)]
pub struct ValidatedOutboundEndpoint {
    url: url::Url,
    redirect_depth: u8,
}

impl ValidatedOutboundEndpoint {
    #[must_use]
    pub fn as_url(&self) -> &url::Url {
        &self.url
    }

    #[must_use]
    pub const fn redirect_depth(&self) -> u8 {
        self.redirect_depth
    }
}

impl OutboundEndpointPolicy {
    /// Constructs a closed host/port policy.
    ///
    /// # Errors
    /// Returns a stable error for empty, excessive, non-canonical, or unsafe configuration.
    pub fn new(
        allowed_hosts: BTreeSet<String>,
        allowed_ports: BTreeSet<u16>,
        allow_http: bool,
    ) -> Result<Self, OutboundEndpointError> {
        if allowed_hosts.is_empty()
            || allowed_hosts.len() > MAX_OUTBOUND_HOSTS
            || allowed_ports.is_empty()
            || allowed_ports.len() > MAX_OUTBOUND_PORTS
            || allowed_ports.contains(&0)
        {
            return Err(OutboundEndpointError::InvalidPolicy);
        }
        let mut normalized_hosts = BTreeSet::new();
        for host in allowed_hosts {
            if host.is_empty()
                || host.len() > 253
                || host.ends_with('.')
                || host.chars().any(char::is_control)
            {
                return Err(OutboundEndpointError::InvalidPolicy);
            }
            let parsed =
                url::Host::parse(&host).map_err(|_| OutboundEndpointError::InvalidPolicy)?;
            let normalized = parsed.to_string().to_ascii_lowercase();
            if normalized != host.to_ascii_lowercase() || !normalized_hosts.insert(normalized) {
                return Err(OutboundEndpointError::InvalidPolicy);
            }
        }
        Ok(Self {
            allowed_hosts: normalized_hosts,
            allowed_ports,
            allow_http,
            max_url_bytes: MAX_OUTBOUND_URL_BYTES,
            max_redirects: MAX_OUTBOUND_REDIRECTS,
        })
    }

    /// Validates an initial URL against syntax, canonical allowlist, and URL-check policy.
    ///
    /// The callback is applied to both the supplied and canonical URL forms. This prevents a
    /// percent-encoding or normalization change from widening a regex allowlist.
    ///
    /// # Errors
    /// Returns a stable non-disclosing classification for every rejected target.
    pub fn validate<F>(
        &self,
        location: &str,
        mut url_check: F,
    ) -> Result<ValidatedOutboundEndpoint, OutboundEndpointError>
    where
        F: FnMut(&str) -> bool,
    {
        let endpoint = self.parse(location, 0)?;
        if !url_check(location) || !url_check(endpoint.url.as_str()) {
            return Err(OutboundEndpointError::UrlCheckDenied);
        }
        Ok(endpoint)
    }

    /// Resolves and validates one redirect relative to the current canonical URL.
    ///
    /// # Errors
    /// Rejects excessive redirects, HTTPS downgrade, disallowed targets, and URL-check mismatch.
    pub fn redirect<F>(
        &self,
        current: &ValidatedOutboundEndpoint,
        location: &str,
        mut url_check: F,
    ) -> Result<ValidatedOutboundEndpoint, OutboundEndpointError>
    where
        F: FnMut(&str) -> bool,
    {
        let depth = current
            .redirect_depth
            .checked_add(1)
            .filter(|depth| *depth <= self.max_redirects)
            .ok_or(OutboundEndpointError::RedirectLimit)?;
        if location.is_empty() || location.len() > self.max_url_bytes {
            return Err(OutboundEndpointError::InvalidUrl);
        }
        let joined = current
            .url
            .join(location)
            .map_err(|_| OutboundEndpointError::InvalidUrl)?;
        if current.url.scheme() == "https" && joined.scheme() != "https" {
            return Err(OutboundEndpointError::Downgrade);
        }
        let endpoint = self.parse(joined.as_str(), depth)?;
        if !url_check(endpoint.url.as_str()) {
            return Err(OutboundEndpointError::UrlCheckDenied);
        }
        Ok(endpoint)
    }

    /// Validates all DNS answers and returns bounded socket addresses for client pinning.
    ///
    /// # Errors
    /// Empty, excessive, duplicate, or non-public answer sets fail closed. Re-run this validation
    /// after every redirect and pin the HTTP client to one of the returned addresses.
    pub fn validate_resolved(
        &self,
        endpoint: &ValidatedOutboundEndpoint,
        addresses: impl IntoIterator<Item = IpAddr>,
    ) -> Result<Vec<SocketAddr>, OutboundEndpointError> {
        let port = endpoint
            .url
            .port_or_known_default()
            .ok_or(OutboundEndpointError::InvalidUrl)?;
        let mut unique = BTreeSet::new();
        for address in addresses {
            if unique.len() >= MAX_RESOLVED_ADDRESSES
                || !is_public_outbound_ip(address)
                || !unique.insert(address)
            {
                return Err(OutboundEndpointError::ForbiddenAddress);
            }
        }
        if unique.is_empty() {
            return Err(OutboundEndpointError::ForbiddenAddress);
        }
        Ok(unique
            .into_iter()
            .map(|address| SocketAddr::new(address, port))
            .collect())
    }

    fn parse(
        &self,
        location: &str,
        redirect_depth: u8,
    ) -> Result<ValidatedOutboundEndpoint, OutboundEndpointError> {
        if location.is_empty() || location.len() > self.max_url_bytes {
            return Err(OutboundEndpointError::InvalidUrl);
        }
        let url = url::Url::parse(location).map_err(|_| OutboundEndpointError::InvalidUrl)?;
        if !matches!(url.scheme(), "http" | "https")
            || (!self.allow_http && url.scheme() != "https")
            || !url.username().is_empty()
            || url.password().is_some()
            || url.fragment().is_some()
        {
            return Err(OutboundEndpointError::InvalidUrl);
        }
        let host = url
            .host_str()
            .ok_or(OutboundEndpointError::InvalidUrl)?
            .to_ascii_lowercase();
        if host.ends_with('.') || !self.allowed_hosts.contains(&host) {
            return Err(OutboundEndpointError::HostDenied);
        }
        let port = url
            .port_or_known_default()
            .ok_or(OutboundEndpointError::InvalidUrl)?;
        if !self.allowed_ports.contains(&port) {
            return Err(OutboundEndpointError::PortDenied);
        }
        Ok(ValidatedOutboundEndpoint {
            url,
            redirect_depth,
        })
    }
}

/// Conservative globally routable IP classification for SSRF boundaries.
#[must_use]
pub fn is_public_outbound_ip(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => public_ipv4(address),
        IpAddr::V6(address) => public_ipv6(address),
    }
}

fn public_ipv4(address: Ipv4Addr) -> bool {
    let value = u32::from(address);
    let in_prefix = |base: [u8; 4], bits: u32| {
        let mask = u32::MAX.checked_shl(32 - bits).unwrap_or(0);
        value & mask == u32::from(Ipv4Addr::from(base)) & mask
    };
    !(in_prefix([0, 0, 0, 0], 8)
        || in_prefix([10, 0, 0, 0], 8)
        || in_prefix([100, 64, 0, 0], 10)
        || in_prefix([127, 0, 0, 0], 8)
        || in_prefix([169, 254, 0, 0], 16)
        || in_prefix([172, 16, 0, 0], 12)
        || in_prefix([192, 0, 0, 0], 24)
        || in_prefix([192, 0, 2, 0], 24)
        || in_prefix([192, 88, 99, 0], 24)
        || in_prefix([192, 168, 0, 0], 16)
        || in_prefix([198, 18, 0, 0], 15)
        || in_prefix([198, 51, 100, 0], 24)
        || in_prefix([203, 0, 113, 0], 24)
        || in_prefix([224, 0, 0, 0], 4))
}

fn public_ipv6(address: Ipv6Addr) -> bool {
    let value = u128::from(address);
    let in_prefix = |base: [u16; 8], bits: u32| {
        let mask = u128::MAX.checked_shl(128 - bits).unwrap_or(0);
        value & mask == u128::from(Ipv6Addr::from(base)) & mask
    };
    in_prefix([0x2000, 0, 0, 0, 0, 0, 0, 0], 3)
        && !in_prefix([0x2001, 0, 0, 0, 0, 0, 0, 0], 23)
        && !in_prefix([0x2001, 0x0db8, 0, 0, 0, 0, 0, 0], 32)
        && !in_prefix([0x2002, 0, 0, 0, 0, 0, 0, 0], 16)
}

#[derive(Debug, Clone, Copy, Error, PartialEq, Eq)]
pub enum OutboundEndpointError {
    #[error("outbound endpoint policy is invalid")]
    InvalidPolicy,
    #[error("outbound URL is invalid")]
    InvalidUrl,
    #[error("outbound URL check denied the target")]
    UrlCheckDenied,
    #[error("outbound host is denied")]
    HostDenied,
    #[error("outbound port is denied")]
    PortDenied,
    #[error("outbound address is forbidden")]
    ForbiddenAddress,
    #[error("outbound redirect limit exceeded")]
    RedirectLimit,
    #[error("outbound redirect protocol downgrade is denied")]
    Downgrade,
}

/// Roles every server knows; a security directory may assign them but never removes them.
pub const BUILTIN_ROLES: [&str; 3] = ["administrator", "reader", "anonymous-reader"];
const MAX_DIRECTORY_GROUPS: usize = 1_000;
const MAX_DIRECTORY_ROLES: usize = 1_000;

/// One user managed at runtime (`/rest/security/usergroup`). Only an Argon2id hash is kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DirectoryUser {
    pub password_hash: String,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub roles: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub groups: BTreeSet<String>,
    /// SHA-256 (hex) of the user's authentication key (`?authkey=` / `X-Auth-Key`), if issued.
    /// The key itself is shown once when issued and never kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auth_key_hash: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DirectoryGroup {
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub roles: BTreeSet<String>,
}

#[derive(Debug, Clone, Copy, Error, PartialEq, Eq)]
pub enum DirectoryError {
    #[error("name is invalid")]
    InvalidName,
    #[error("password is invalid")]
    InvalidPassword,
    #[error("already exists")]
    Conflict,
    #[error("not found")]
    NotFound,
    #[error("built-in role cannot be removed")]
    BuiltinRole,
    #[error("directory is full")]
    TooMany,
    #[error("password hashing failed")]
    HashingFailed,
}

/// Users, groups and roles managed over REST and kept in the server's durable state, the
/// `GeoServer` catalog metadata visibility. Data rights are never widened by this setting.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum CatalogMode {
    #[default]
    Hide,
    Challenge,
    Mixed,
}

impl CatalogMode {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Hide => "HIDE",
            Self::Challenge => "CHALLENGE",
            Self::Mixed => "MIXED",
        }
    }

    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "HIDE" => Some(Self::Hide),
            "CHALLENGE" => Some(Self::Challenge),
            "MIXED" => Some(Self::Mixed),
            _ => None,
        }
    }

    /// State files created before catalog modes supported CHALLENGE only.
    #[must_use]
    pub const fn legacy() -> Self {
        Self::Challenge
    }
}

/// `GeoServer` user/group and role services in one place.
///
/// A directory user's effective roles are its own roles, its groups' roles, and `reader` plus
/// `anonymous-reader`, so a signed-in user can read what anonymous or token readers may, and
/// layer data-access rules narrow it by role.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SecurityDirectory {
    #[serde(default = "CatalogMode::legacy")]
    pub catalog_mode: CatalogMode,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub users: BTreeMap<String, DirectoryUser>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub groups: BTreeMap<String, DirectoryGroup>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub roles: BTreeSet<String>,
    /// Bearer JWTs from an `OpenID Connect` provider (single sign-on).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jwt: Option<jwt::JwtSettings>,
}

fn valid_directory_name(value: &str, maximum: usize) -> bool {
    !value.is_empty()
        && value.len() <= maximum
        && !value.chars().any(|character| {
            character.is_control()
                || character.is_whitespace()
                || matches!(character, '/' | '\\' | ':' | ',')
        })
}

impl SecurityDirectory {
    /// Preserves the behavior of persisted pre-mode state, without changing new-server defaults.
    #[must_use]
    pub fn legacy() -> Self {
        Self {
            catalog_mode: CatalogMode::Challenge,
            ..Self::default()
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.catalog_mode == CatalogMode::Challenge
            && self.users.is_empty()
            && self.groups.is_empty()
            && self.roles.is_empty()
            && self.jwt.is_none()
    }

    fn knows_role(&self, role: &str) -> bool {
        BUILTIN_ROLES.contains(&role) || self.roles.contains(role)
    }

    /// Checks names, references and stored hashes.
    ///
    /// # Errors
    /// Returns the first invalid name, dangling reference or weak hash.
    pub fn validate(&self) -> Result<(), DirectoryError> {
        if self.users.len() > MAX_LOCAL_USERS
            || self.groups.len() > MAX_DIRECTORY_GROUPS
            || self.roles.len() > MAX_DIRECTORY_ROLES
        {
            return Err(DirectoryError::TooMany);
        }
        for role in &self.roles {
            if !valid_directory_name(role, MAX_ROLE_BYTES) || BUILTIN_ROLES.contains(&role.as_str())
            {
                return Err(DirectoryError::InvalidName);
            }
        }
        for (name, group) in &self.groups {
            if !valid_directory_name(name, MAX_SUBJECT_BYTES)
                || group.roles.len() > MAX_ROLES_PER_USER
                || group.roles.iter().any(|role| !self.knows_role(role))
            {
                return Err(DirectoryError::InvalidName);
            }
        }
        for (name, user) in &self.users {
            if !valid_directory_name(name, MAX_SUBJECT_BYTES)
                || user.roles.len() > MAX_ROLES_PER_USER
                || user.roles.iter().any(|role| !self.knows_role(role))
                || user
                    .groups
                    .iter()
                    .any(|group| !self.groups.contains_key(group))
            {
                return Err(DirectoryError::InvalidName);
            }
            validate_argon2id_hash(&user.password_hash)
                .map_err(|_| DirectoryError::InvalidPassword)?;
        }
        if self
            .jwt
            .as_ref()
            .is_some_and(|settings| settings.validate().is_err())
        {
            return Err(DirectoryError::InvalidName);
        }
        for user in self.users.values() {
            if user.auth_key_hash.as_deref().is_some_and(|hash| {
                hash.len() != 64
                    || !hash
                        .bytes()
                        .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
            }) {
                return Err(DirectoryError::InvalidPassword);
            }
        }
        Ok(())
    }

    /// Roles a user acts with (own, groups', `reader` and `anonymous-reader`); `None` for an
    /// unknown or disabled user.
    #[must_use]
    pub fn effective_roles(&self, user: &str) -> Option<BTreeSet<String>> {
        let entry = self.users.get(user).filter(|entry| entry.enabled)?;
        let mut roles = entry.roles.clone();
        for group in &entry.groups {
            if let Some(group) = self.groups.get(group) {
                roles.extend(group.roles.iter().cloned());
            }
        }
        roles.insert("reader".to_owned());
        roles.insert("anonymous-reader".to_owned());
        Some(roles)
    }

    /// Verifies a directory user's password. `None` when the user is not in the directory, so
    /// the caller can try other authenticators; disabled users and wrong passwords fail.
    #[must_use]
    pub fn verify(
        &self,
        user: &str,
        password: &SecretValue,
    ) -> Option<Result<Principal, DirectoryError>> {
        let entry = self.users.get(user)?;
        let checked = (|| {
            let hash = PasswordHash::new(&entry.password_hash)
                .map_err(|_| DirectoryError::InvalidPassword)?;
            local_argon2()
                .verify_password(password.expose().as_bytes(), &hash)
                .map_err(|_| DirectoryError::InvalidPassword)?;
            let roles = self
                .effective_roles(user)
                .ok_or(DirectoryError::InvalidPassword)?;
            Ok(Principal::authenticated(user, roles))
        })();
        Some(checked)
    }

    /// Adds a user with an Argon2id hash of `password`.
    ///
    /// # Errors
    /// Returns a name, password, conflict, capacity or hashing error.
    pub fn add_user(
        &mut self,
        name: &str,
        password: &SecretValue,
        enabled: bool,
    ) -> Result<(), DirectoryError> {
        if !valid_directory_name(name, MAX_SUBJECT_BYTES) {
            return Err(DirectoryError::InvalidName);
        }
        if self.users.contains_key(name) {
            return Err(DirectoryError::Conflict);
        }
        if self.users.len() >= MAX_LOCAL_USERS {
            return Err(DirectoryError::TooMany);
        }
        let password_hash = hash_directory_password(password)?;
        self.users.insert(
            name.to_owned(),
            DirectoryUser {
                password_hash,
                enabled,
                roles: BTreeSet::new(),
                groups: BTreeSet::new(),
                auth_key_hash: None,
            },
        );
        Ok(())
    }

    /// Changes a user's password and/or enabled flag.
    ///
    /// # Errors
    /// Returns a not-found, password or hashing error.
    pub fn update_user(
        &mut self,
        name: &str,
        password: Option<&SecretValue>,
        enabled: Option<bool>,
    ) -> Result<(), DirectoryError> {
        let password_hash = password.map(hash_directory_password).transpose()?;
        let user = self.users.get_mut(name).ok_or(DirectoryError::NotFound)?;
        if let Some(password_hash) = password_hash {
            user.password_hash = password_hash;
        }
        if let Some(enabled) = enabled {
            user.enabled = enabled;
        }
        Ok(())
    }

    /// Issues a new authentication key for a user (replacing any earlier one) and returns it; only
    /// its hash is kept.
    ///
    /// # Errors
    /// Returns [`DirectoryError::NotFound`] for an unknown user.
    pub fn issue_auth_key(&mut self, name: &str) -> Result<SecretValue, DirectoryError> {
        use argon2::password_hash::rand_core::RngCore as _;
        let user = self.users.get_mut(name).ok_or(DirectoryError::NotFound)?;
        let mut bytes = [0_u8; 24];
        OsRng.fill_bytes(&mut bytes);
        let key = hex(&bytes);
        bytes.zeroize();
        user.auth_key_hash = Some(auth_key_hash(&key));
        SecretValue::from_owned(key).map_err(|_| DirectoryError::HashingFailed)
    }

    /// Revokes a user's authentication key; `false` when it had none.
    ///
    /// # Errors
    /// Returns [`DirectoryError::NotFound`] for an unknown user.
    pub fn revoke_auth_key(&mut self, name: &str) -> Result<bool, DirectoryError> {
        let user = self.users.get_mut(name).ok_or(DirectoryError::NotFound)?;
        Ok(user.auth_key_hash.take().is_some())
    }

    /// The user an authentication key belongs to. Unknown keys and disabled users fail.
    ///
    /// # Errors
    /// Returns [`DirectoryError::InvalidPassword`] for a key that signs nobody in.
    pub fn verify_auth_key(&self, key: &str) -> Result<Principal, DirectoryError> {
        let wanted = auth_key_hash(key.trim());
        // Every stored hash is compared in full, so the time does not tell which one is close.
        let mut found = None;
        for (name, user) in &self.users {
            if let Some(hash) = &user.auth_key_hash {
                let difference = hash
                    .bytes()
                    .zip(wanted.bytes())
                    .fold(hash.len() ^ wanted.len(), |acc, (left, right)| {
                        acc | usize::from(left ^ right)
                    });
                if difference == 0 {
                    found = Some(name);
                }
            }
        }
        let name = found.ok_or(DirectoryError::InvalidPassword)?;
        let roles = self
            .effective_roles(name)
            .ok_or(DirectoryError::InvalidPassword)?;
        Ok(Principal::authenticated(name, roles))
    }

    /// Removes a user.
    ///
    /// # Errors
    /// Returns [`DirectoryError::NotFound`] for an unknown user.
    pub fn remove_user(&mut self, name: &str) -> Result<(), DirectoryError> {
        self.users
            .remove(name)
            .map(|_| ())
            .ok_or(DirectoryError::NotFound)
    }

    /// Adds an empty group.
    ///
    /// # Errors
    /// Returns a name, conflict or capacity error.
    pub fn add_group(&mut self, name: &str) -> Result<(), DirectoryError> {
        if !valid_directory_name(name, MAX_SUBJECT_BYTES) {
            return Err(DirectoryError::InvalidName);
        }
        if self.groups.contains_key(name) {
            return Err(DirectoryError::Conflict);
        }
        if self.groups.len() >= MAX_DIRECTORY_GROUPS {
            return Err(DirectoryError::TooMany);
        }
        self.groups
            .insert(name.to_owned(), DirectoryGroup::default());
        Ok(())
    }

    /// Removes a group and its memberships.
    ///
    /// # Errors
    /// Returns [`DirectoryError::NotFound`] for an unknown group.
    pub fn remove_group(&mut self, name: &str) -> Result<(), DirectoryError> {
        self.groups.remove(name).ok_or(DirectoryError::NotFound)?;
        for user in self.users.values_mut() {
            user.groups.remove(name);
        }
        Ok(())
    }

    /// Adds a role name.
    ///
    /// # Errors
    /// Returns a name, conflict (also for built-in roles) or capacity error.
    pub fn add_role(&mut self, name: &str) -> Result<(), DirectoryError> {
        if !valid_directory_name(name, MAX_ROLE_BYTES) {
            return Err(DirectoryError::InvalidName);
        }
        if self.knows_role(name) {
            return Err(DirectoryError::Conflict);
        }
        if self.roles.len() >= MAX_DIRECTORY_ROLES {
            return Err(DirectoryError::TooMany);
        }
        self.roles.insert(name.to_owned());
        Ok(())
    }

    /// Removes a role and every assignment of it.
    ///
    /// # Errors
    /// Returns a built-in or not-found error.
    pub fn remove_role(&mut self, name: &str) -> Result<(), DirectoryError> {
        if BUILTIN_ROLES.contains(&name) {
            return Err(DirectoryError::BuiltinRole);
        }
        if !self.roles.remove(name) {
            return Err(DirectoryError::NotFound);
        }
        for user in self.users.values_mut() {
            user.roles.remove(name);
        }
        for group in self.groups.values_mut() {
            group.roles.remove(name);
        }
        Ok(())
    }

    /// Gives a user (`group == false`) or a group a role, or takes it away (`assign == false`).
    ///
    /// # Errors
    /// Returns a not-found error for an unknown role, user or group, or too many roles.
    pub fn set_role(
        &mut self,
        role: &str,
        member: &str,
        group: bool,
        assign: bool,
    ) -> Result<(), DirectoryError> {
        if !self.knows_role(role) {
            return Err(DirectoryError::NotFound);
        }
        let roles = if group {
            &mut self
                .groups
                .get_mut(member)
                .ok_or(DirectoryError::NotFound)?
                .roles
        } else {
            &mut self
                .users
                .get_mut(member)
                .ok_or(DirectoryError::NotFound)?
                .roles
        };
        if assign {
            if !roles.contains(role) && roles.len() >= MAX_ROLES_PER_USER {
                return Err(DirectoryError::TooMany);
            }
            roles.insert(role.to_owned());
        } else {
            roles.remove(role);
        }
        Ok(())
    }

    /// Adds a user to a group or removes it.
    ///
    /// # Errors
    /// Returns a not-found error for an unknown user or group.
    pub fn set_membership(
        &mut self,
        user: &str,
        group: &str,
        member: bool,
    ) -> Result<(), DirectoryError> {
        if !self.groups.contains_key(group) {
            return Err(DirectoryError::NotFound);
        }
        let entry = self.users.get_mut(user).ok_or(DirectoryError::NotFound)?;
        if member {
            entry.groups.insert(group.to_owned());
        } else {
            entry.groups.remove(group);
        }
        Ok(())
    }
}

fn hash_directory_password(password: &SecretValue) -> Result<String, DirectoryError> {
    let value = password.expose();
    if value.len() < 8 || value.len() > MAX_PASSWORD_BYTES {
        return Err(DirectoryError::InvalidPassword);
    }
    let salt = SaltString::generate(&mut OsRng);
    local_argon2()
        .hash_password(value.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|_| DirectoryError::HashingFailed)
}

/// Maximum number of layer data-access rules kept by one server.
pub const MAX_LAYER_RULES: usize = 10_000;
/// Role that layer rules never restrict.
pub const LAYER_RULE_ADMIN_ROLE: &str = "administrator";

/// Access mode of a `GeoServer`-style layer data-access rule (`ws.layer.r`, `.w` or `.a`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LayerRuleMode {
    Read,
    Write,
    Admin,
}

impl LayerRuleMode {
    const fn suffix(self) -> char {
        match self {
            Self::Read => 'r',
            Self::Write => 'w',
            Self::Admin => 'a',
        }
    }
}

#[derive(Debug, Clone, Copy, Error, PartialEq, Eq)]
pub enum LayerRuleError {
    #[error("layer rule must look like workspace.layer.r|w|a")]
    InvalidRule,
    #[error("layer rule needs at least one valid role")]
    InvalidRoles,
    #[error("too many layer rules")]
    TooMany,
}

/// `GeoServer`-compatible layer data-access rules (`/rest/security/acl/layers`).
///
/// Rules only narrow what the service policy already allows: the most specific rule for the
/// requested workspace, layer and mode (`ws.layer`, then `ws.*`, then `*.*`) decides, a layer
/// without any matching rule stays as the policy says, `*` admits every role and the
/// administrator role always passes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LayerRules {
    rules: BTreeMap<String, BTreeSet<String>>,
}

fn valid_rule_name_part(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 256
        && !value.chars().any(|character| {
            character.is_control()
                || character.is_whitespace()
                || matches!(character, '.' | ',' | '=')
        })
}

/// Splits and checks a rule key. `*.layer` is refused, as in `GeoServer`.
fn parse_rule_key(rule: &str) -> Result<(), LayerRuleError> {
    let mut parts = rule.split('.');
    let (Some(workspace), Some(layer), Some(mode), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(LayerRuleError::InvalidRule);
    };
    if !valid_rule_name_part(workspace)
        || !valid_rule_name_part(layer)
        || !matches!(mode, "r" | "w" | "a")
        || (workspace == "*" && layer != "*")
    {
        return Err(LayerRuleError::InvalidRule);
    }
    Ok(())
}

/// Parses `ROLE_A, ROLE_B` (or `*`) into a non-empty set of role names.
///
/// # Errors
/// Returns [`LayerRuleError::InvalidRoles`] for an empty list or an invalid role name.
pub fn parse_layer_rule_roles(value: &str) -> Result<BTreeSet<String>, LayerRuleError> {
    let roles = value
        .split(',')
        .map(str::trim)
        .filter(|role| !role.is_empty())
        .map(|role| {
            (role.len() <= 128
                && role.chars().all(|character| {
                    character.is_ascii_alphanumeric() || matches!(character, '_' | '-' | '.' | '*')
                }))
            .then(|| role.to_owned())
            .ok_or(LayerRuleError::InvalidRoles)
        })
        .collect::<Result<BTreeSet<_>, _>>()?;
    if roles.is_empty() {
        return Err(LayerRuleError::InvalidRoles);
    }
    Ok(roles)
}

impl LayerRules {
    /// Builds rules from a `GeoServer` `{"ws.layer.r": "ROLE_A,ROLE_B"}` map.
    ///
    /// # Errors
    /// Returns a rule, role or size error for the first invalid entry.
    pub fn from_map(map: &BTreeMap<String, String>) -> Result<Self, LayerRuleError> {
        if map.len() > MAX_LAYER_RULES {
            return Err(LayerRuleError::TooMany);
        }
        let mut rules = BTreeMap::new();
        for (rule, roles) in map {
            parse_rule_key(rule)?;
            rules.insert(rule.clone(), parse_layer_rule_roles(roles)?);
        }
        Ok(Self { rules })
    }

    /// The rules as a `GeoServer` map (roles joined with commas, sorted).
    #[must_use]
    pub fn to_map(&self) -> BTreeMap<String, String> {
        self.rules
            .iter()
            .map(|(rule, roles)| {
                (
                    rule.clone(),
                    roles.iter().cloned().collect::<Vec<_>>().join(","),
                )
            })
            .collect()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    #[must_use]
    pub fn contains(&self, rule: &str) -> bool {
        self.rules.contains_key(rule)
    }

    /// Adds or replaces one rule.
    ///
    /// # Errors
    /// Returns a rule, role or size error and leaves the rules unchanged.
    pub fn set(&mut self, rule: &str, roles: &str) -> Result<(), LayerRuleError> {
        parse_rule_key(rule)?;
        let roles = parse_layer_rule_roles(roles)?;
        if !self.rules.contains_key(rule) && self.rules.len() >= MAX_LAYER_RULES {
            return Err(LayerRuleError::TooMany);
        }
        self.rules.insert(rule.to_owned(), roles);
        Ok(())
    }

    /// Removes one rule; `false` when it did not exist.
    pub fn remove(&mut self, rule: &str) -> bool {
        self.rules.remove(rule).is_some()
    }

    /// Whether `roles` may use `layer` (in `workspace`, or a global name when `workspace` is
    /// `None`) in `mode`.
    #[must_use]
    pub fn permits(
        &self,
        roles: &BTreeSet<String>,
        workspace: Option<&str>,
        layer: &str,
        mode: LayerRuleMode,
    ) -> bool {
        if self.rules.is_empty() || roles.contains(LAYER_RULE_ADMIN_ROLE) {
            return true;
        }
        let suffix = mode.suffix();
        let candidates = workspace
            .map(|workspace| {
                [
                    format!("{workspace}.{layer}.{suffix}"),
                    format!("{workspace}.*.{suffix}"),
                ]
            })
            .into_iter()
            .flatten()
            .chain(std::iter::once(format!("*.*.{suffix}")));
        for key in candidates {
            if let Some(allowed) = self.rules.get(&key) {
                return allowed.contains("*") || allowed.iter().any(|role| roles.contains(role));
            }
        }
        true
    }
}

/// SHA-256 of an authentication key, as lowercase hex.
fn auth_key_hash(key: &str) -> String {
    use sha2::Digest as _;
    hex(&sha2::Sha256::digest(key.as_bytes()))
}

/// Lowercase hex of `bytes`.
fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        })
}

#[cfg(test)]
mod tests {
    #[test]
    fn catalog_modes_preserve_legacy_state_and_validate_new_state() {
        assert_eq!(SecurityDirectory::default().catalog_mode, CatalogMode::Hide);
        let old: SecurityDirectory = serde_json::from_str("{}").unwrap();
        assert_eq!(old.catalog_mode, CatalogMode::Challenge);
        assert!(old.is_empty());
        for mode in [
            CatalogMode::Hide,
            CatalogMode::Challenge,
            CatalogMode::Mixed,
        ] {
            let directory = SecurityDirectory {
                catalog_mode: mode,
                ..SecurityDirectory::default()
            };
            let encoded = serde_json::to_vec(&directory).unwrap();
            assert_eq!(
                serde_json::from_slice::<SecurityDirectory>(&encoded)
                    .unwrap()
                    .catalog_mode,
                mode
            );
            assert_eq!(CatalogMode::parse(mode.as_str()), Some(mode));
        }
        assert!(serde_json::from_str::<SecurityDirectory>(r#"{"catalog_mode":"WRONG"}"#).is_err());
        assert!(CatalogMode::parse("hide").is_none());
    }

    #[test]
    fn auth_keys_sign_their_user_in_until_revoked() {
        let mut directory = super::SecurityDirectory::default();
        let password = super::SecretValue::from_owned("long-enough-password".into()).unwrap();
        directory.add_user("alice", &password, true).unwrap();
        let key = directory.issue_auth_key("alice").unwrap();
        assert_eq!(key.expose().len(), 48);
        let stored = directory.users["alice"].auth_key_hash.clone().unwrap();
        assert!(!stored.contains(key.expose()), "only the hash is kept");
        directory.validate().unwrap();
        let principal = directory.verify_auth_key(key.expose()).unwrap();
        assert_eq!(principal.subject, "alice");
        assert!(directory.verify_auth_key("wrong").is_err());
        // A new key replaces the old one; a disabled user cannot sign in with it.
        let second = directory.issue_auth_key("alice").unwrap();
        assert!(directory.verify_auth_key(key.expose()).is_err());
        directory.update_user("alice", None, Some(false)).unwrap();
        assert!(directory.verify_auth_key(second.expose()).is_err());
        directory.update_user("alice", None, Some(true)).unwrap();
        assert!(directory.revoke_auth_key("alice").unwrap());
        assert!(directory.verify_auth_key(second.expose()).is_err());
        assert!(!directory.revoke_auth_key("alice").unwrap());
        assert!(directory.issue_auth_key("nobody").is_err());
    }

    #[test]
    fn security_directory_manages_users_groups_roles_and_verifies() {
        let secret = |value: &str| SecretValue::from_owned(value.to_owned()).unwrap();
        let mut directory = SecurityDirectory::default();
        directory.add_role("ROLE_ANALYST").unwrap();
        assert_eq!(directory.add_role("reader"), Err(DirectoryError::Conflict));
        directory.add_group("analysts").unwrap();
        directory
            .set_role("ROLE_ANALYST", "analysts", true, true)
            .unwrap();
        directory
            .add_user("kim", &secret("long-password-1"), true)
            .unwrap();
        assert_eq!(
            directory.add_user("kim", &secret("long-password-1"), true),
            Err(DirectoryError::Conflict)
        );
        assert_eq!(
            directory.add_user("lee", &secret("short"), true),
            Err(DirectoryError::InvalidPassword)
        );
        assert_eq!(
            directory.add_user("bad name", &secret("long-password-1"), true),
            Err(DirectoryError::InvalidName)
        );
        directory.set_membership("kim", "analysts", true).unwrap();
        directory.validate().unwrap();

        let principal = directory
            .verify("kim", &secret("long-password-1"))
            .unwrap()
            .unwrap();
        assert_eq!(
            principal.roles,
            BTreeSet::from([
                "ROLE_ANALYST".to_owned(),
                "anonymous-reader".to_owned(),
                "reader".to_owned()
            ])
        );
        assert!(
            directory
                .verify("kim", &secret("wrong-password"))
                .unwrap()
                .is_err()
        );
        assert!(
            directory
                .verify("nobody", &secret("long-password-1"))
                .is_none(),
            "others fall through"
        );
        directory.update_user("kim", None, Some(false)).unwrap();
        assert!(
            directory
                .verify("kim", &secret("long-password-1"))
                .unwrap()
                .is_err(),
            "disabled"
        );
        assert_eq!(directory.effective_roles("kim"), None);

        assert_eq!(
            directory.remove_role("reader"),
            Err(DirectoryError::BuiltinRole)
        );
        directory.remove_role("ROLE_ANALYST").unwrap();
        assert!(directory.groups["analysts"].roles.is_empty());
        directory.remove_group("analysts").unwrap();
        assert!(directory.users["kim"].groups.is_empty());
        assert!(
            !directory.users["kim"]
                .password_hash
                .contains("long-password-1")
        );
        assert!(
            directory.users["kim"]
                .password_hash
                .starts_with("$argon2id$")
        );
        let mut broken = directory.clone();
        broken
            .users
            .get_mut("kim")
            .unwrap()
            .roles
            .insert("ROLE_MISSING".to_owned());
        assert_eq!(broken.validate(), Err(DirectoryError::InvalidName));
    }

    #[test]
    fn layer_rules_narrow_access_most_specific_first() {
        let map = BTreeMap::from([
            ("*.*.r".to_owned(), "*".to_owned()),
            ("topp.*.r".to_owned(), "reader, analyst".to_owned()),
            ("topp.states.r".to_owned(), "analyst".to_owned()),
            ("topp.states.w".to_owned(), "editor".to_owned()),
        ]);
        let rules = LayerRules::from_map(&map).unwrap();
        let reader = BTreeSet::from(["reader".to_owned()]);
        let analyst = BTreeSet::from(["analyst".to_owned()]);
        let admin = BTreeSet::from([LAYER_RULE_ADMIN_ROLE.to_owned()]);
        assert!(!rules.permits(&reader, Some("topp"), "states", LayerRuleMode::Read));
        assert!(rules.permits(&analyst, Some("topp"), "states", LayerRuleMode::Read));
        assert!(rules.permits(&reader, Some("topp"), "roads", LayerRuleMode::Read));
        assert!(
            rules.permits(&reader, Some("sf"), "roads", LayerRuleMode::Read),
            "*.*.r admits all"
        );
        assert!(rules.permits(&reader, None, "spearfish", LayerRuleMode::Read));
        assert!(!rules.permits(&analyst, Some("topp"), "states", LayerRuleMode::Write));
        assert!(
            rules.permits(&reader, Some("sf"), "roads", LayerRuleMode::Write),
            "no write rule: unchanged"
        );
        assert!(rules.permits(&admin, Some("topp"), "states", LayerRuleMode::Write));
        assert_eq!(rules.to_map()["topp.*.r"], "analyst,reader");
        assert!(LayerRules::default().permits(
            &reader,
            Some("topp"),
            "states",
            LayerRuleMode::Read
        ));
    }

    #[test]
    fn layer_rules_reject_malformed_entries() {
        for rule in [
            "topp.states",
            "topp.states.x",
            "*.states.r",
            "topp..r",
            "to pp.states.r",
            "a.b.c.r",
        ] {
            assert_eq!(
                LayerRules::from_map(&BTreeMap::from([(rule.to_owned(), "*".to_owned())])),
                Err(LayerRuleError::InvalidRule),
                "{rule}"
            );
        }
        for roles in ["", " , ", "ROLE A", "ROLE;B"] {
            assert_eq!(
                LayerRules::from_map(&BTreeMap::from([("topp.*.r".to_owned(), roles.to_owned())])),
                Err(LayerRuleError::InvalidRoles),
                "{roles:?}"
            );
        }
        let mut rules = LayerRules::default();
        rules.set("topp.*.r", "ROLE_A").unwrap();
        assert!(rules.contains("topp.*.r"));
        assert_eq!(rules.set("bad", "ROLE_A"), Err(LayerRuleError::InvalidRule));
        assert!(rules.remove("topp.*.r"));
        assert!(!rules.remove("topp.*.r"));
    }

    use std::collections::BTreeMap;

    use super::*;

    #[derive(Default)]
    struct TestEnvironment(BTreeMap<String, String>);

    impl Environment for TestEnvironment {
        fn read(&self, name: &str) -> Option<String> {
            self.0.get(name).cloned()
        }
    }

    fn resource(workspace: &str, layer: &str) -> Resource {
        Resource {
            service: "WMS".to_owned(),
            workspace: Some(workspace.to_owned()),
            layer: Some(layer.to_owned()),
        }
    }

    #[test]
    fn denies_anonymous_and_unmatched_requests() {
        let policy = Policy::default();
        let requested = resource("public", "roads");
        assert_eq!(
            policy.authorize(None, Action::Read, &requested),
            Decision::Deny(DenyReason::Unauthenticated)
        );
        let principal = Principal::authenticated("alice", BTreeSet::from(["reader".to_owned()]));
        assert_eq!(
            policy.authorize(Some(&principal), Action::Read, &requested),
            Decision::Deny(DenyReason::NoMatchingGrant)
        );
    }

    #[test]
    fn grant_is_limited_by_action_and_resource_scope() {
        let policy = Policy::new(vec![Grant {
            role: "reader".to_owned(),
            action: Action::Read,
            resource: resource("public", "roads"),
        }]);
        let principal = Principal::authenticated("alice", BTreeSet::from(["reader".to_owned()]));
        assert_eq!(
            policy.authorize(Some(&principal), Action::Read, &resource("public", "roads")),
            Decision::Allow
        );
        assert!(matches!(
            policy.authorize(
                Some(&principal),
                Action::Write,
                &resource("public", "roads")
            ),
            Decision::Deny(_)
        ));
        assert!(matches!(
            policy.authorize(
                Some(&principal),
                Action::Read,
                &resource("private", "roads")
            ),
            Decision::Deny(_)
        ));
    }

    #[test]
    fn wildcard_scope_does_not_cross_service_boundary() {
        let policy = Policy::new(vec![Grant {
            role: "reader".to_owned(),
            action: Action::Read,
            resource: Resource {
                service: "WMS".to_owned(),
                workspace: None,
                layer: Some("*".to_owned()),
            },
        }]);
        let principal = Principal::authenticated("alice", BTreeSet::from(["reader".to_owned()]));
        let mut requested = resource("any", "roads");
        assert_eq!(
            policy.authorize(Some(&principal), Action::Read, &requested),
            Decision::Allow
        );
        requested.service = "WFS".to_owned();
        assert!(matches!(
            policy.authorize(Some(&principal), Action::Read, &requested),
            Decision::Deny(_)
        ));
    }

    #[test]
    fn secret_debug_and_errors_never_disclose_values() {
        let reference = SecretReference::environment("DATABASE_PASSWORD").unwrap();
        let resolver = SecretResolver::new(TestEnvironment(BTreeMap::from([(
            "DATABASE_PASSWORD".to_owned(),
            "highly-sensitive".to_owned(),
        )])));
        let secret = resolver.resolve(&reference).unwrap();
        assert_eq!(secret.expose(), "highly-sensitive");
        assert_eq!(format!("{secret:?}"), "SecretValue([REDACTED])");

        let missing = SecretResolver::new(TestEnvironment::default());
        let error = missing.resolve(&reference).unwrap_err();
        assert_eq!(error.to_string(), "referenced secret is unavailable");
    }

    #[test]
    fn local_users_use_argon2id_and_return_current_roles() {
        let password = SecretValue::from_owned("correct horse battery staple".into()).unwrap();
        let mut store = LocalUserStore::new();
        store
            .insert(
                "alice",
                &password,
                BTreeSet::from(["reader".to_owned(), "editor".to_owned()]),
            )
            .unwrap();
        assert_eq!(store.len(), 1);
        let stored = store.users.get("alice").unwrap();
        assert!(stored.password_hash.starts_with("$argon2id$v=19$"));
        assert!(!stored.password_hash.contains(password.expose()));
        let debug = format!("{store:?}");
        assert!(debug.contains("user_count: 1"));
        assert!(!debug.contains("alice"));
        assert!(!debug.contains("argon2"));
        assert!(!debug.contains(password.expose()));
        let encoded = SecretValue::from_owned(stored.password_hash.clone()).unwrap();
        let principal = store.authenticate("alice", &password).unwrap();
        assert_eq!(principal.subject, "alice");
        assert_eq!(
            principal.roles,
            BTreeSet::from(["editor".into(), "reader".into()])
        );
        assert_eq!(
            store.role_names(),
            BTreeSet::from(["editor".into(), "reader".into()])
        );
        assert_eq!(store.roles_for_user("alice"), Some(principal.roles));
        assert_eq!(store.roles_for_user("missing"), None);
        assert_eq!(store.user_names(), BTreeSet::from(["alice".to_owned()]));
        let mut imported = LocalUserStore::new();
        imported
            .insert_password_hash("alice", &encoded, BTreeSet::from(["reader".into()]))
            .unwrap();
        assert_eq!(
            imported.authenticate("alice", &password).unwrap().subject,
            "alice"
        );
        let weak =
            SecretValue::from_owned(encoded.expose().replace("m=19456,t=2", "m=8,t=1")).unwrap();
        assert_eq!(
            LocalUserStore::new()
                .insert_password_hash("weak", &weak, BTreeSet::from(["reader".into()]))
                .unwrap_err(),
            LocalUserError::InvalidCredential
        );
    }

    #[test]
    fn local_authentication_is_non_disclosing_and_validates_identity() {
        let password = SecretValue::from_owned("valid-password".into()).unwrap();
        let wrong = SecretValue::from_owned("wrong-password".into()).unwrap();
        let mut store = LocalUserStore::new();
        store
            .insert("alice", &password, BTreeSet::from(["reader".into()]))
            .unwrap();
        assert_eq!(
            store.authenticate("alice", &wrong).unwrap_err(),
            LocalUserError::AuthenticationFailed
        );
        assert_eq!(
            store.authenticate("missing", &wrong).unwrap_err(),
            LocalUserError::AuthenticationFailed
        );
        assert_eq!(
            store
                .insert("alice", &password, BTreeSet::from(["reader".into()]))
                .unwrap_err(),
            LocalUserError::DuplicateUser
        );
        assert_eq!(
            store
                .insert("bad subject", &password, BTreeSet::from(["reader".into()]))
                .unwrap_err(),
            LocalUserError::InvalidCredential
        );
    }

    #[test]
    fn outbound_endpoint_policy_requires_canonical_allowlisted_https() {
        let policy = OutboundEndpointPolicy::new(
            BTreeSet::from(["example.com".to_owned()]),
            BTreeSet::from([443]),
            false,
        )
        .unwrap();
        let endpoint = policy
            .validate("https://example.com/wms?SERVICE=WMS", |value| {
                value.starts_with("https://example.com/")
            })
            .unwrap();
        assert_eq!(endpoint.as_url().host_str(), Some("example.com"));
        assert_eq!(endpoint.redirect_depth(), 0);

        for invalid in [
            "http://example.com/wms",
            "https://user@example.com/wms",
            "https://example.com/wms#fragment",
            "https://example.com:8443/wms",
            "https://other.example/wms",
            "file:///data/map.tif",
        ] {
            assert!(policy.validate(invalid, |_| true).is_err());
        }
        assert!(matches!(
            policy.validate("https://example.com/blocked", |_| false),
            Err(OutboundEndpointError::UrlCheckDenied)
        ));
        assert!(
            OutboundEndpointPolicy::new(
                BTreeSet::from(["example.com.".to_owned()]),
                BTreeSet::from([443]),
                false,
            )
            .is_err()
        );
    }

    #[test]
    fn outbound_resolution_denies_every_non_public_or_ambiguous_answer() {
        let policy = OutboundEndpointPolicy::new(
            BTreeSet::from(["example.com".to_owned()]),
            BTreeSet::from([443]),
            false,
        )
        .unwrap();
        let endpoint = policy
            .validate("https://example.com/wms", |_| true)
            .unwrap();
        let addresses = policy
            .validate_resolved(
                &endpoint,
                [
                    "1.1.1.1".parse().unwrap(),
                    "2606:4700:4700::1111".parse().unwrap(),
                ],
            )
            .unwrap();
        assert_eq!(addresses.len(), 2);
        assert!(addresses.iter().all(|address| address.port() == 443));

        for forbidden in [
            "0.0.0.0",
            "10.0.0.1",
            "100.64.0.1",
            "127.0.0.1",
            "169.254.169.254",
            "172.16.0.1",
            "192.0.2.1",
            "192.168.0.1",
            "198.18.0.1",
            "198.51.100.1",
            "203.0.113.1",
            "224.0.0.1",
            "::1",
            "fc00::1",
            "fe80::1",
            "ff02::1",
            "2001:db8::1",
            "2002:0a00:0001::1",
        ] {
            assert_eq!(
                policy.validate_resolved(&endpoint, [forbidden.parse().unwrap()]),
                Err(OutboundEndpointError::ForbiddenAddress)
            );
        }
        assert_eq!(
            policy.validate_resolved(&endpoint, std::iter::empty()),
            Err(OutboundEndpointError::ForbiddenAddress)
        );
        assert_eq!(
            policy.validate_resolved(
                &endpoint,
                ["1.1.1.1".parse().unwrap(), "1.1.1.1".parse().unwrap()]
            ),
            Err(OutboundEndpointError::ForbiddenAddress)
        );
    }

    #[test]
    fn outbound_redirects_reapply_policy_and_deny_downgrade() {
        let policy = OutboundEndpointPolicy::new(
            BTreeSet::from(["example.com".to_owned(), "cdn.example.com".to_owned()]),
            BTreeSet::from([80, 443]),
            true,
        )
        .unwrap();
        let initial = policy
            .validate("https://example.com/services/wms", |_| true)
            .unwrap();
        let relative = policy
            .redirect(&initial, "../capabilities", |_| true)
            .unwrap();
        assert_eq!(
            relative.as_url().as_str(),
            "https://example.com/capabilities"
        );
        let cross_host = policy
            .redirect(&relative, "https://cdn.example.com/wms", |value| {
                value.starts_with("https://cdn.example.com/")
            })
            .unwrap();
        assert_eq!(cross_host.redirect_depth(), 2);
        assert!(matches!(
            policy.redirect(&cross_host, "http://cdn.example.com/wms", |_| true),
            Err(OutboundEndpointError::Downgrade)
        ));
        assert!(matches!(
            policy.redirect(&cross_host, "https://other.example/wms", |_| true),
            Err(OutboundEndpointError::HostDenied)
        ));
        let mut current = cross_host;
        while current.redirect_depth() < MAX_OUTBOUND_REDIRECTS {
            current = policy.redirect(&current, "/wms", |_| true).unwrap();
        }
        assert!(matches!(
            policy.redirect(&current, "/wms", |_| true),
            Err(OutboundEndpointError::RedirectLimit)
        ));
    }
}
