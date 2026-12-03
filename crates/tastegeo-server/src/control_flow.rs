//! Request flow control: concurrency queues and rate limits for the map services.
//!
//! The rules live in `controlflow.properties` in the data directory, in the format of the
//! `GeoServer` control-flow extension, so a migrated data directory keeps its limits:
//!
//! ```text
//! timeout=10                        seconds a request may wait for its turn, then 503
//! ows.global=100                    concurrent requests over all services
//! ows.wms.getmap.image/png=8        ows.<service>[.<request>[.<format>]]
//! ows.gwc=32                        cached tiles
//! user=6                            concurrent requests of each user (address when anonymous)
//! ip=6                              concurrent requests of each address; ip.10.0.0.1=2 for one
//! user.ows.wms.getmap=30/s;3s       rate per user: s, m, h or d; `;3s` delays instead of 429
//! ip.ows.wfs=1000/d                 rate per address
//! ip.blacklist=10.0.0.0/8,10.1.1.1  ip.whitelist=… refuses every other address
//! role.contractor=4                 TASTEGEO extension: concurrent requests of all users of a role
//! ```
//!
//! Only the map services are controlled: health checks, REST and administration always pass, so a
//! bad rule can be corrected. A permit is held until the response body has been sent.
use super::{
    Action, AppState, Deserialize, HeaderMap, IntoResponse, Response, State, StatusCode,
    atomic_state_replace, authorize_rest_collection, bounded_json, emit_rest_success, rest_denial,
    xml_dispatch,
};
use axum::body::{Body, Bytes, HttpBody};
use std::collections::{BTreeMap, HashMap};
use std::net::IpAddr;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

pub(super) const COLLECTION: &str = "controlflow";
const FILE: &str = "controlflow.properties";
const MAX_TEXT_BYTES: usize = 64 * 1024;
const MAX_RULES: usize = 500;
/// Other servers on a shared data directory, and edits by hand, are noticed within this time.
const RECHECK: Duration = Duration::from_secs(5);
/// Requests waiting over all rules; beyond it a request is refused at once.
const MAX_WAITING: usize = 2000;
const MAX_CALLERS: usize = 100_000;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Target {
    service: Option<String>,
    request: Option<String>,
    format: Option<String>,
}

impl Target {
    /// `""` or `global` is every service; otherwise `<service>[.<request>[.<format>]]`.
    fn parse(value: &str) -> Option<Self> {
        let mut parts = value.splitn(3, '.').map(str::to_ascii_lowercase);
        let service = parts.next().filter(|one| !one.is_empty());
        let target = Self {
            service: service.filter(|one| one != "global"),
            request: parts.next(),
            format: parts.next(),
        };
        let filled = |part: &Option<String>| part.as_ref().is_none_or(|one| !one.is_empty());
        (filled(&target.request)
            && filled(&target.format)
            && (target.service.is_some() || target.request.is_none()))
        .then_some(target)
    }

    fn matches(&self, operation: &Operation) -> bool {
        self.service
            .as_ref()
            .is_none_or(|one| operation.services.contains(one))
            && self
                .request
                .as_ref()
                .is_none_or(|one| operation.request.as_ref() == Some(one))
            && self
                .format
                .as_ref()
                .is_none_or(|one| operation.format.as_ref() == Some(one))
    }
}

#[derive(Debug)]
enum Scope {
    Target(Target),
    User,
    Role(String),
    Ip,
    Address(IpAddr),
}

impl Scope {
    /// Every request takes its permits in this order (callers first, the widest last), so two
    /// requests can never wait for each other.
    fn rank(&self) -> u8 {
        match self {
            Self::User => 0,
            Self::Role(_) => 1,
            Self::Ip => 2,
            Self::Address(_) => 3,
            Self::Target(target) => {
                7 - u8::from(target.service.is_some())
                    - u8::from(target.request.is_some())
                    - u8::from(target.format.is_some())
            }
        }
    }
}

#[derive(Debug)]
struct Limit {
    key: String,
    scope: Scope,
    count: usize,
    /// One queue per caller; rules on services, roles and one address use the empty caller.
    pools: Mutex<HashMap<String, Arc<Semaphore>>>,
    waiting: AtomicUsize,
    refused: AtomicU64,
}

impl Limit {
    fn pool(&self, caller: &str) -> Arc<Semaphore> {
        let mut pools = self.pools.lock().unwrap_or_else(PoisonError::into_inner);
        if pools.len() >= 1024 && !pools.contains_key(caller) {
            pools.retain(|_, pool| Arc::strong_count(pool) > 1);
        }
        Arc::clone(
            pools
                .entry(caller.to_owned())
                .or_insert_with(|| Arc::new(Semaphore::new(self.count))),
        )
    }

    fn active(&self) -> usize {
        let pools = self.pools.lock().unwrap_or_else(PoisonError::into_inner);
        pools
            .values()
            .map(|pool| self.count.saturating_sub(pool.available_permits()))
            .sum()
    }
}

#[derive(Debug)]
struct Rate {
    key: String,
    per_user: bool,
    target: Target,
    limit: u32,
    window_seconds: u64,
    delay: Option<Duration>,
    /// Caller → (window number, requests in it).
    counts: Mutex<HashMap<String, (u64, u32)>>,
    refused: AtomicU64,
}

impl Rate {
    /// Counts one request and returns what is left in the window, or `None` over the limit.
    fn take(&self, caller: &str, now_seconds: u64) -> Option<u32> {
        let window = now_seconds / self.window_seconds;
        let mut counts = self.counts.lock().unwrap_or_else(PoisonError::into_inner);
        if counts.len() >= MAX_CALLERS && !counts.contains_key(caller) {
            counts.retain(|_, (counted, _)| *counted == window);
            if counts.len() >= MAX_CALLERS {
                // shortcut: past 100,000 callers in one window new callers are not counted; the
                // per-address limit of the server still holds. Count in shared storage if needed.
                return Some(0);
            }
        }
        let entry = counts.entry(caller.to_owned()).or_insert((window, 0));
        if entry.0 != window {
            *entry = (window, 0);
        }
        if entry.1 >= self.limit {
            return None;
        }
        entry.1 += 1;
        Some(self.limit - entry.1)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
struct Problem {
    line: usize,
    text: String,
    code: &'static str,
}

#[derive(Debug, Default)]
struct Rules {
    timeout: Option<Duration>,
    limits: Vec<Limit>,
    rates: Vec<Rate>,
    blacklist: Vec<ipnet::IpNet>,
    whitelist: Vec<ipnet::IpNet>,
    problems: Vec<Problem>,
}

impl Rules {
    fn parse(text: &str) -> Self {
        let mut rules = Self::default();
        let mut seen = std::collections::BTreeSet::new();
        for (index, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with(['#', '!']) {
                continue;
            }
            let result = line
                .split_once('=')
                .ok_or("syntax")
                .and_then(|(key, value)| {
                    let key = key.trim();
                    if !seen.insert(key.to_ascii_lowercase()) {
                        return Err("duplicate");
                    }
                    if seen.len() > MAX_RULES {
                        return Err("too-many");
                    }
                    rules.add(key, value.trim())
                });
            if let Err(code) = result {
                rules.problems.push(Problem {
                    line: index + 1,
                    text: line.chars().take(200).collect(),
                    code,
                });
            }
        }
        rules.limits.sort_by(|left, right| {
            (left.scope.rank(), &left.key).cmp(&(right.scope.rank(), &right.key))
        });
        rules
    }

    fn add(&mut self, key: &str, value: &str) -> Result<(), &'static str> {
        // Keys become metric labels and response headers.
        let plain = |byte: u8| byte.is_ascii_graphic() && !matches!(byte, b'"' | b'\\');
        if key.len() > 200 || !key.bytes().all(plain) {
            return Err("unknown");
        }
        let lower = key.to_ascii_lowercase();
        match lower.as_str() {
            "timeout" => {
                let seconds = value.parse::<u64>().map_err(|_| "number")?;
                self.timeout = Some(Duration::from_secs(seconds));
                return Ok(());
            }
            "ip.blacklist" | "ip.whitelist" => {
                let networks = value
                    .split(',')
                    .map(str::trim)
                    .filter(|one| !one.is_empty())
                    .map(|one| {
                        one.parse::<ipnet::IpNet>()
                            .or_else(|_| one.parse::<IpAddr>().map(Into::into))
                            .map_err(|_| "address")
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                if lower == "ip.blacklist" {
                    self.blacklist = networks;
                } else {
                    self.whitelist = networks;
                }
                return Ok(());
            }
            _ => {}
        }
        for (prefix, per_user) in [("user.ows", true), ("ip.ows", false)] {
            if let Some(rest) = lower.strip_prefix(prefix)
                && (rest.is_empty() || rest.starts_with('.'))
            {
                let target = Target::parse(rest.trim_start_matches('.')).ok_or("unknown")?;
                let (limit, window_seconds, delay) = parse_rate(value)?;
                self.rates.push(Rate {
                    key: key.to_owned(),
                    per_user,
                    target,
                    limit,
                    window_seconds,
                    delay,
                    counts: Mutex::default(),
                    refused: AtomicU64::new(0),
                });
                return Ok(());
            }
        }
        let scope = if lower == "user" {
            Scope::User
        } else if lower == "ip" {
            Scope::Ip
        } else if let Some(address) = lower.strip_prefix("ip.") {
            Scope::Address(address.parse().map_err(|_| "address")?)
        } else if lower.starts_with("role.") && key.len() > 5 {
            Scope::Role(key[5..].to_owned())
        } else if let Some(target) = lower.strip_prefix("ows.").filter(|one| !one.is_empty()) {
            if target.starts_with("priority.") {
                return Err("unsupported");
            }
            Scope::Target(Target::parse(target).ok_or("unknown")?)
        } else {
            return Err("unknown");
        };
        let count = value
            .parse::<usize>()
            .ok()
            .filter(|count| (1..=100_000).contains(count))
            .ok_or("number")?;
        self.limits.push(Limit {
            key: key.to_owned(),
            scope,
            count,
            pools: Mutex::default(),
            waiting: AtomicUsize::new(0),
            refused: AtomicU64::new(0),
        });
        Ok(())
    }

    fn is_empty(&self) -> bool {
        self.limits.is_empty()
            && self.rates.is_empty()
            && self.blacklist.is_empty()
            && self.whitelist.is_empty()
    }

    /// Whether deciding needs the body of a POST request.
    fn needs_body(&self) -> bool {
        let named = |target: &Target| target.service.is_some();
        self.rates.iter().any(|rate| named(&rate.target))
            || self
                .limits
                .iter()
                .any(|limit| matches!(&limit.scope, Scope::Target(target) if named(target)))
    }

    fn needs_user(&self) -> bool {
        self.rates.iter().any(|rate| rate.per_user)
            || self
                .limits
                .iter()
                .any(|limit| matches!(limit.scope, Scope::User | Scope::Role(_)))
    }
}

/// `<count>/<s|m|h|d>[;<seconds>s]`
fn parse_rate(value: &str) -> Result<(u32, u64, Option<Duration>), &'static str> {
    let (rate, delay) = value
        .split_once(';')
        .map_or((value, None), |(rate, delay)| (rate, Some(delay)));
    let (count, unit) = rate.split_once('/').ok_or("rate")?;
    let count = count
        .trim()
        .parse::<u32>()
        .ok()
        .filter(|count| *count > 0)
        .ok_or("rate")?;
    let window = match unit.trim().to_ascii_lowercase().as_str() {
        "s" => 1,
        "m" => 60,
        "h" => 3600,
        "d" => 86_400,
        _ => return Err("rate"),
    };
    let delay = delay
        .map(|delay| {
            delay
                .trim()
                .trim_end_matches(['s', 'S'])
                .parse::<u64>()
                .map(Duration::from_secs)
                .map_err(|_| "rate")
        })
        .transpose()?;
    Ok((count, window, delay))
}

#[derive(Debug, Default)]
struct Loaded {
    checked: Option<Instant>,
    stamp: Option<(SystemTime, u64)>,
    text: String,
    rules: Arc<Rules>,
}

#[derive(Debug, Default)]
pub(super) struct ControlFlow {
    path: Option<PathBuf>,
    loaded: Mutex<Loaded>,
    waiting: AtomicUsize,
}

impl ControlFlow {
    pub(super) fn in_data_dir(root: &std::path::Path) -> Self {
        Self {
            path: Some(root.join(FILE)),
            ..Self::default()
        }
    }

    /// The current rules; reads the file again when it changed. A file that cannot be read keeps
    /// the last rules, a removed file removes them.
    fn current(&self, now: bool) -> (String, Arc<Rules>) {
        let mut loaded = self.loaded.lock().unwrap_or_else(PoisonError::into_inner);
        let due = now || loaded.checked.is_none_or(|at| at.elapsed() >= RECHECK);
        if let Some(path) = self.path.as_ref().filter(|_| due) {
            loaded.checked = Some(Instant::now());
            match std::fs::metadata(path) {
                Ok(file) => {
                    let stamp = file.modified().ok().map(|at| (at, file.len()));
                    if (stamp.is_none() || stamp != loaded.stamp)
                        && file.len() <= MAX_TEXT_BYTES as u64
                        && let Ok(text) = std::fs::read_to_string(path)
                    {
                        loaded.stamp = stamp;
                        // Same text, new time stamp: keep the queues and counters.
                        if loaded.text != text {
                            loaded.rules = Arc::new(Rules::parse(&text));
                            loaded.text = text;
                        }
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    if loaded.stamp.is_some() {
                        *loaded = Loaded {
                            checked: loaded.checked,
                            ..Loaded::default()
                        };
                    }
                }
                Err(_) => {}
            }
        }
        (loaded.text.clone(), Arc::clone(&loaded.rules))
    }

    pub(super) fn append_metrics(&self, output: &mut String) {
        use std::fmt::Write as _;
        let (_, rules) = self.current(false);
        if rules.limits.is_empty() && rules.rates.is_empty() {
            return;
        }
        for (name, kind) in [
            ("active", "gauge"),
            ("waiting", "gauge"),
            ("refused_total", "counter"),
        ] {
            let _ = writeln!(output, "# TYPE geoserver_control_flow_{name} {kind}");
            for limit in &rules.limits {
                let value = match name {
                    "active" => limit.active() as u64,
                    "waiting" => limit.waiting.load(Ordering::Relaxed) as u64,
                    _ => limit.refused.load(Ordering::Relaxed),
                };
                let _ = writeln!(
                    output,
                    "geoserver_control_flow_{name}{{rule=\"{}\"}} {value}",
                    limit.key
                );
            }
            if name == "refused_total" {
                for rate in &rules.rates {
                    let _ = writeln!(
                        output,
                        "geoserver_control_flow_{name}{{rule=\"{}\"}} {}",
                        rate.key,
                        rate.refused.load(Ordering::Relaxed)
                    );
                }
            }
        }
    }
}

#[derive(Debug, Default)]
struct Operation {
    services: Vec<String>,
    request: Option<String>,
    format: Option<String>,
}

impl Operation {
    /// The map service of a path, or `None` for everything that is never controlled.
    fn of_path(path: &str) -> Option<Self> {
        let parts = path
            .trim_matches('/')
            .split('/')
            .map(str::to_ascii_lowercase)
            .collect::<Vec<_>>();
        let parts = parts.iter().map(String::as_str).collect::<Vec<_>>();
        let services = match parts.as_slice() {
            ["gwc", "service", service, ..] => vec!["gwc".to_owned(), (*service).to_owned()],
            ["ogc", service, _, ..] => vec![(*service).to_owned()],
            ["ows"] | [_, "ows"] => Vec::new(),
            [service @ ("wms" | "wfs" | "wcs" | "wps" | "csw")]
            | [_, service @ ("wms" | "wfs" | "wcs" | "csw")]
                if !matches!(parts[0], "rest" | "admin" | "health") =>
            {
                vec![(*service).to_owned()]
            }
            _ => return None,
        };
        let request = matches!(parts.as_slice(), ["gwc", "service", "wmts", "rest", ..])
            .then(|| "gettile".to_owned());
        Some(Self {
            services,
            request,
            format: None,
        })
    }

    fn read_parameters(&mut self, encoded: &[u8]) {
        for (name, value) in form_urlencoded::parse(encoded) {
            let value = value.trim().to_ascii_lowercase();
            if value.is_empty() {
                continue;
            }
            match name.to_ascii_lowercase().as_str() {
                "service" if self.services.is_empty() => self.services.push(value),
                "request" => self.request = Some(value),
                "format" | "outputformat" => self.format = Some(value),
                _ => {}
            }
        }
    }
}

/// Requests that keep the processor busy for long and must not hold up the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Work {
    /// Draws maps or tiles.
    Maps,
    /// Reads and writes features, coverages and records.
    Data,
}

impl Work {
    pub(super) fn of(uri: &http::Uri) -> Option<Self> {
        if uri.path() == "/rest/print" {
            return Some(Self::Maps);
        }
        let mut operation = Operation::of_path(uri.path())?;
        if operation.services.is_empty() {
            operation.read_parameters(uri.query().unwrap_or_default().as_bytes());
        }
        let maps = operation
            .services
            .iter()
            .any(|one| matches!(one.as_str(), "wms" | "gwc" | "wmts" | "tiles"));
        Some(if maps { Self::Maps } else { Self::Data })
    }
}

/// What an admitted request holds until its response has been sent.
pub(super) struct Admission {
    permits: Vec<OwnedSemaphorePermit>,
    headers: HeaderMap,
}

impl Admission {
    pub(super) fn attach(self, response: Response) -> Response {
        let (mut parts, body) = response.into_parts();
        parts.headers.extend(self.headers);
        if self.permits.is_empty() {
            return Response::from_parts(parts, body);
        }
        Response::from_parts(
            parts,
            Body::new(HeldBody {
                body,
                _permits: self.permits,
            }),
        )
    }
}

struct HeldBody {
    body: Body,
    _permits: Vec<OwnedSemaphorePermit>,
}

impl HttpBody for HeldBody {
    type Data = Bytes;
    type Error = axum::Error;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<Option<Result<hyper::body::Frame<Bytes>, axum::Error>>> {
        Pin::new(&mut self.body).poll_frame(context)
    }

    fn is_end_stream(&self) -> bool {
        self.body.is_end_stream()
    }

    fn size_hint(&self) -> hyper::body::SizeHint {
        self.body.size_hint()
    }
}

/// Counts a waiting request; a client that gives up stops counting.
struct Waiting<'a>(&'a AtomicUsize, &'a AtomicUsize);

impl<'a> Waiting<'a> {
    fn new(all: &'a AtomicUsize, rule: &'a AtomicUsize) -> Self {
        all.fetch_add(1, Ordering::Relaxed);
        rule.fetch_add(1, Ordering::Relaxed);
        Self(all, rule)
    }
}

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
        self.1.fetch_sub(1, Ordering::Relaxed);
    }
}

fn busy() -> Response {
    (
        StatusCode::SERVICE_UNAVAILABLE,
        [(http::header::RETRY_AFTER, "1")],
        "the server is busy; the request waited too long for its turn",
    )
        .into_response()
}

fn header(headers: &mut HeaderMap, name: &'static str, value: &str) {
    if let Ok(value) = value.parse() {
        headers.insert(name, value);
    }
}

/// Waits for the request's turn, or answers for it: 403 for a refused address, 429 over a rate and
/// 503 when the queue is too long.
pub(super) async fn admit(
    state: &AppState,
    request: axum::extract::Request,
    address: Option<IpAddr>,
) -> Result<(axum::extract::Request, Admission), Box<Response>> {
    let (_, rules) = state.control_flow.current(false);
    let mut admission = Admission {
        permits: Vec::new(),
        headers: HeaderMap::new(),
    };
    if rules.is_empty() {
        return Ok((request, admission));
    }
    let Some(mut operation) = Operation::of_path(request.uri().path()) else {
        return Ok((request, admission));
    };
    if let Some(address) = address {
        let listed = |networks: &[ipnet::IpNet]| networks.iter().any(|one| one.contains(&address));
        if listed(&rules.blacklist) || (!rules.whitelist.is_empty() && !listed(&rules.whitelist)) {
            return Err(Box::new(
                (StatusCode::FORBIDDEN, "address refused").into_response(),
            ));
        }
    }
    operation.read_parameters(request.uri().query().unwrap_or_default().as_bytes());
    let request = if request.method() == http::Method::POST && rules.needs_body() {
        read_body(request, state.limits.max_body_bytes, &mut operation).await?
    } else {
        request
    };

    let address_name = address.map_or_else(|| "unknown".to_owned(), |one| one.to_string());
    let mut user = address_name.clone();
    let mut member_of = std::collections::BTreeSet::new();
    if rules.needs_user() {
        // A failed sign-in is answered here: letting it pass would count it twice for the lockout.
        match state.authenticator.authenticate(request.headers()) {
            Ok(Some(principal)) => {
                if !principal.roles.contains("anonymous-reader") {
                    // "user:" keeps a user named like an address apart from that address.
                    user = format!("user:{}", principal.subject);
                }
                member_of = principal.roles;
            }
            Ok(None) => {}
            Err(_) => {
                return Err(Box::new(
                    (StatusCode::UNAUTHORIZED, "authentication failed").into_response(),
                ));
            }
        }
    }

    let started = tokio::time::Instant::now();
    // The request still has to run inside the server's own time limit.
    let longest = state.limits.timeout * 9 / 10;
    let deadline = started
        + rules
            .timeout
            .map_or(longest, |timeout| timeout.min(longest));
    take_rates(
        &rules,
        &operation,
        (&user, &address_name),
        &mut admission.headers,
    )
    .await?;
    for limit in &rules.limits {
        let caller = match &limit.scope {
            Scope::Target(target) if target.matches(&operation) => "",
            Scope::User => user.as_str(),
            Scope::Role(role) if member_of.contains(role) => "",
            Scope::Ip => address_name.as_str(),
            Scope::Address(one) if address == Some(*one) => "",
            _ => continue,
        };
        let pool = limit.pool(caller);
        let permit = if let Ok(permit) = Arc::clone(&pool).try_acquire_owned() {
            permit
        } else {
            let waited = if state.control_flow.waiting.load(Ordering::Relaxed) < MAX_WAITING {
                let _waiting = Waiting::new(&state.control_flow.waiting, &limit.waiting);
                tokio::time::timeout_at(deadline, pool.acquire_owned())
                    .await
                    .ok()
                    .and_then(Result::ok)
            } else {
                None
            };
            let Some(permit) = waited else {
                limit.refused.fetch_add(1, Ordering::Relaxed);
                return Err(Box::new(busy()));
            };
            permit
        };
        admission.permits.push(permit);
    }
    Ok((request, admission))
}

async fn take_rates(
    rules: &Rules,
    operation: &Operation,
    (user, address): (&str, &str),
    headers: &mut HeaderMap,
) -> Result<(), Box<Response>> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    let mut delay = Duration::ZERO;
    for rate in &rules.rates {
        if !rate.target.matches(operation) {
            continue;
        }
        let left = rate.take(if rate.per_user { user } else { address }, now);
        let reset = (now / rate.window_seconds + 1) * rate.window_seconds;
        let action = match (left, rate.delay) {
            (Some(_), _) => None,
            (None, Some(_)) => Some("Delay excess requests"),
            (None, None) => Some("Reject excess requests"),
        };
        header(headers, "x-rate-limit-context", &rate.key);
        header(headers, "x-rate-limit-limit", &rate.limit.to_string());
        header(
            headers,
            "x-rate-limit-remaining",
            &left.unwrap_or(0).to_string(),
        );
        header(headers, "x-rate-limit-reset", &reset.to_string());
        if let Some(action) = action {
            header(headers, "x-rate-limit-action", action);
            rate.refused.fetch_add(1, Ordering::Relaxed);
        }
        if left.is_none() {
            let Some(wait) = rate.delay else {
                let mut response =
                    (StatusCode::TOO_MANY_REQUESTS, "request rate exceeded").into_response();
                header(
                    headers,
                    "retry-after",
                    &reset.saturating_sub(now).max(1).to_string(),
                );
                response.headers_mut().extend(std::mem::take(headers));
                return Err(Box::new(response));
            };
            delay = delay.max(wait);
        }
    }
    if !delay.is_zero() {
        tokio::time::sleep(delay).await;
    }
    Ok(())
}

/// Finds the service and operation of a POST request and gives the request back unchanged.
async fn read_body(
    request: axum::extract::Request,
    max_bytes: usize,
    operation: &mut Operation,
) -> Result<axum::extract::Request, Box<Response>> {
    let (parts, body) = request.into_parts();
    let bytes = axum::body::to_bytes(body, max_bytes).await.map_err(|_| {
        Box::new((StatusCode::PAYLOAD_TOO_LARGE, "length limit exceeded").into_response())
    })?;
    let form = parts
        .headers
        .get(http::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("application/x-www-form-urlencoded"));
    if form {
        operation.read_parameters(&bytes);
    } else if let Some((service, request)) = xml_dispatch::operation(&bytes, max_bytes) {
        if operation.services.is_empty()
            && let Some(service) = service
        {
            operation.services.push(service.to_ascii_lowercase());
        }
        operation.request = Some(request.to_ascii_lowercase());
    }
    Ok(axum::extract::Request::from_parts(parts, Body::from(bytes)))
}

// ── Administration (/admin/control-flow) ──────────────────────────────────────────────────

fn document(state: &AppState, text: &str, rules: &Rules) -> Response {
    let limits = rules.limits.iter().map(|limit| {
        serde_json::json!({
            "key": limit.key, "kind": "concurrency", "limit": limit.count,
            "active": limit.active(),
            "waiting": limit.waiting.load(Ordering::Relaxed),
            "refused": limit.refused.load(Ordering::Relaxed),
        })
    });
    let rates = rules.rates.iter().map(|rate| {
        serde_json::json!({
            "key": rate.key, "kind": "rate", "limit": rate.limit,
            "windowSeconds": rate.window_seconds,
            "delaySeconds": rate.delay.map(|delay| delay.as_secs()),
            "refused": rate.refused.load(Ordering::Relaxed),
        })
    });
    bounded_json(
        &serde_json::json!({
            "configurable": state.control_flow.path.is_some(),
            "file": FILE,
            "text": text,
            "timeoutSeconds": rules.timeout.map(|timeout| timeout.as_secs()),
            "requestTimeoutSeconds": state.limits.timeout.as_secs(),
            "rules": limits.chain(rates).collect::<Vec<_>>(),
            "problems": rules.problems,
        }),
        1024 * 1024,
    )
}

/// `GET /admin/control-flow`: the rules, their lines that could not be used, and current queues.
pub(super) async fn show(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let _principal = rest_principal!(
        &state,
        &headers,
        Action::Read,
        authorize_rest_collection(&state, &headers, Action::Read, COLLECTION)
    );
    let (text, rules) = state.control_flow.current(true);
    document(&state, &text, &rules)
}

#[derive(Deserialize)]
pub(super) struct Update {
    text: String,
    /// The text this edit started from; another edit in between is not overwritten.
    previous: String,
}

/// `PUT /admin/control-flow`: checks every line, writes the file and applies it at once.
pub(super) async fn update(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::Json(update): axum::Json<Update>,
) -> Response {
    let principal = rest_principal!(
        &state,
        &headers,
        Action::Write,
        authorize_rest_collection(&state, &headers, Action::Write, COLLECTION)
    );
    let Some(path) = &state.control_flow.path else {
        return (StatusCode::SERVICE_UNAVAILABLE, "no data directory").into_response();
    };
    if update.text.len() > MAX_TEXT_BYTES {
        return (StatusCode::PAYLOAD_TOO_LARGE, "the rules are too long").into_response();
    }
    let mut problems = Rules::parse(&update.text).problems;
    if !problems.is_empty() {
        // The caller has the text; a short answer passes through the console unchanged.
        problems.truncate(50);
        for one in &mut problems {
            one.text.clear();
        }
        let mut response = bounded_json(&BTreeMap::from([("problems", problems)]), 256 * 1024);
        *response.status_mut() = StatusCode::UNPROCESSABLE_ENTITY;
        return response;
    }
    let _gate = state.catalog_mutation_gate.lock().await;
    if state.control_flow.current(true).0 != update.previous {
        return (StatusCode::CONFLICT, "the rules changed in the meantime").into_response();
    }
    if atomic_state_replace(path, update.text.as_bytes()).is_err() {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            "the rules could not be saved",
        )
            .into_response();
    }
    emit_rest_success(
        &state,
        &headers,
        &principal,
        Action::Write,
        "control-flow-update",
    );
    let (text, rules) = state.control_flow.current(true);
    document(&state, &text, &rules)
}

#[cfg(test)]
mod tests {
    use super::super::{RequestLimits, global_concurrency};
    use super::*;

    #[test]
    fn long_work_is_told_from_the_other_requests() {
        for (uri, expected) in [
            ("/wms?request=GetMap", Some(Work::Maps)),
            ("/demo/wms", Some(Work::Maps)),
            ("/ows?service=WMS&request=GetMap", Some(Work::Maps)),
            ("/ows?service=WFS", Some(Work::Data)),
            ("/ows", Some(Work::Data)),
            ("/gwc/service/wmts/rest/a/b/c/0/0/0", Some(Work::Maps)),
            (
                "/ogc/tiles/v1/collections/a/map/tiles/WebMercatorQuad/0/0/0",
                Some(Work::Maps),
            ),
            ("/ogc/features/v1", Some(Work::Data)),
            ("/rest/print", Some(Work::Maps)),
            ("/rest/layers.json", None),
            ("/wfs", Some(Work::Data)),
            ("/health/live", None),
        ] {
            assert_eq!(Work::of(&uri.parse().unwrap()), expected, "{uri}");
        }
    }

    #[tokio::test]
    async fn maps_leave_room_for_other_requests_and_health_never_waits() {
        let state = AppState::new(RequestLimits {
            max_concurrency: 2,
            ..RequestLimits::default()
        });
        let arrived = Arc::new(tokio::sync::Semaphore::new(0));
        let hold = || {
            let arrived = Arc::clone(&arrived);
            axum::routing::get(move || async move {
                arrived.add_permits(1);
                std::future::pending::<()>().await;
            })
        };
        let app = axum::Router::new()
            .route("/wms", hold())
            .route("/wfs", hold())
            .route("/health/live", axum::routing::get(|| async { "live" }))
            .with_state(state.clone())
            .layer(axum::middleware::from_fn_with_state(
                state,
                global_concurrency,
            ));
        let call = |uri: &'static str| {
            tower::ServiceExt::oneshot(
                app.clone(),
                http::Request::get(uri).body(Body::empty()).unwrap(),
            )
        };
        let waiting = ["/wms", "/wms", "/wms"].map(|uri| tokio::spawn(call(uri)));
        arrived.acquire().await.unwrap().forget();
        let other = tokio::spawn(call("/wfs"));
        let limit = Duration::from_secs(5);
        tokio::time::timeout(limit, arrived.acquire())
            .await
            .expect("the second place is kept for other requests")
            .unwrap()
            .forget();
        let health = tokio::time::timeout(limit, call("/health/live"))
            .await
            .expect("every place is taken, the health check still answers")
            .unwrap();
        assert_eq!(health.status(), StatusCode::OK);
        assert_eq!(arrived.available_permits(), 0, "one map at a time");
        // A client that leaves frees its place for the next map.
        waiting[0].abort();
        waiting[1].abort();
        tokio::time::timeout(limit, arrived.acquire())
            .await
            .expect("the last map gets its turn")
            .unwrap()
            .forget();
        waiting[2].abort();
        other.abort();
    }
    use axum::routing::{get, post};
    use tower::ServiceExt as _;

    fn app(text: &str, limits: RequestLimits) -> (tempfile::TempDir, AppState, axum::Router) {
        let directory = tempfile::tempdir().unwrap();
        std::fs::write(directory.path().join(FILE), text).unwrap();
        let state = AppState::new(limits)
            .with_data_dir_root(directory.path())
            .unwrap();
        let slow = || async {
            tokio::time::sleep(Duration::from_millis(150)).await;
            "done"
        };
        let app = axum::Router::new()
            .route("/wms", get(slow))
            .route("/wfs", post(|body: String| async move { body }))
            .route("/rest/about/version.json", get(|| async { "version" }))
            .layer(axum::middleware::from_fn_with_state(
                state.clone(),
                global_concurrency,
            ));
        (directory, state, app)
    }

    async fn send(app: &axum::Router, uri: &str, ip: &str) -> Response {
        let mut request = http::Request::get(uri).body(Body::empty()).unwrap();
        let peer = std::net::SocketAddr::new(ip.parse().unwrap(), 1);
        request
            .extensions_mut()
            .insert(axum::extract::ConnectInfo(peer));
        app.clone().oneshot(request).await.unwrap()
    }

    #[test]
    fn reads_the_geoserver_format_and_reports_what_it_cannot_use() {
        let rules = Rules::parse(
            "# comment\n\ntimeout=10\nows.global=100\nows.wms.getmap.image/png=8\nows.gwc=32\nuser=6\nip=5\nip.10.0.0.1=2\nuser.ows.wms.getmap=30/s;3s\nip.ows=1000/d\nip.blacklist=10.0.0.0/8, 192.168.1.1\nrole.Editor=4\n",
        );
        assert_eq!(rules.problems, []);
        assert_eq!(rules.timeout, Some(Duration::from_secs(10)));
        assert_eq!(
            rules
                .limits
                .iter()
                .map(|limit| limit.key.as_str())
                .collect::<Vec<_>>(),
            [
                "user",
                "role.Editor",
                "ip",
                "ip.10.0.0.1",
                "ows.wms.getmap.image/png",
                "ows.gwc",
                "ows.global"
            ]
        );
        assert_eq!(rules.rates[0].delay, Some(Duration::from_secs(3)));
        assert_eq!(rules.rates[1].window_seconds, 86_400);
        assert_eq!(rules.blacklist.len(), 2);

        let codes = Rules::parse(
            "ows.wms=0\nows.wms=3\nnope=1\njust text\nip.ows=5/week\nip.300.1.1.1=1\nows.priority.http=gold,1\nows..getmap=1\n",
        )
        .problems
        .iter()
        .map(|problem| (problem.line, problem.code))
        .collect::<Vec<_>>();
        assert_eq!(
            codes,
            [
                (1, "number"),
                (2, "duplicate"),
                (3, "unknown"),
                (4, "syntax"),
                (5, "rate"),
                (6, "address"),
                (7, "unsupported"),
                (8, "unknown")
            ]
        );
    }

    #[test]
    fn only_map_services_are_controlled() {
        for (path, services) in [
            ("/wms", Some(vec!["wms"])),
            ("/topp/wfs", Some(vec!["wfs"])),
            ("/ows", Some(vec![])),
            (
                "/gwc/service/wmts/rest/a/b/c/1/2/3",
                Some(vec!["gwc", "wmts"]),
            ),
            (
                "/ogc/features/v1/collections/a/items",
                Some(vec!["features"]),
            ),
            ("/rest/wms", None),
            ("/rest/services/wms/settings.json", None),
            ("/admin/control-flow", None),
            ("/health/ready", None),
            ("/gwc/rest/layers.json", None),
        ] {
            let found = Operation::of_path(path).map(|one| one.services);
            let expected =
                services.map(|all: Vec<&str>| all.into_iter().map(str::to_owned).collect());
            assert_eq!(found, expected, "{path}");
        }
        assert_eq!(
            Operation::of_path("/gwc/service/wmts/rest/a/b/c/1/2/3")
                .unwrap()
                .request
                .as_deref(),
            Some("gettile")
        );
    }

    #[tokio::test]
    async fn queues_until_the_turn_and_refuses_after_the_timeout() {
        let uri = "/wms?SERVICE=WMS&REQUEST=GetMap";
        let (_directory, _state, queued) = app("ows.wms.getmap=1\n", RequestLimits::default());
        let started = Instant::now();
        let run = |ip: &'static str| async {
            let response = send(&queued, uri, ip).await;
            assert_eq!(response.status(), StatusCode::OK);
            axum::body::to_bytes(response.into_body(), 1024)
                .await
                .unwrap();
        };
        tokio::join!(run("10.0.0.1"), run("10.0.0.2"));
        assert!(started.elapsed() >= Duration::from_millis(290));

        let (_directory, state, app) =
            app("timeout=0\nows.wms.getmap=1\n", RequestLimits::default());
        let held = send(&app, uri, "10.0.0.1").await;
        assert_eq!(held.status(), StatusCode::OK);
        // The body of the first response has not been sent yet.
        let refused = send(&app, uri, "10.0.0.2").await;
        assert_eq!(refused.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(refused.headers()["retry-after"], "1");
        // Another operation and administration are not affected.
        let other = send(&app, "/wms?REQUEST=GetCapabilities", "10.0.0.2").await;
        assert_eq!(other.status(), StatusCode::OK);
        let rest = send(&app, "/rest/about/version.json", "10.0.0.2").await;
        assert_eq!(rest.status(), StatusCode::OK);
        let mut metrics = String::new();
        state.control_flow.append_metrics(&mut metrics);
        assert!(metrics.contains("geoserver_control_flow_active{rule=\"ows.wms.getmap\"} 1"));
        assert!(
            metrics.contains("geoserver_control_flow_refused_total{rule=\"ows.wms.getmap\"} 1")
        );
        axum::body::to_bytes(held.into_body(), 1024).await.unwrap();
        assert_eq!(send(&app, uri, "10.0.0.2").await.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn limits_each_address_by_rate_and_refuses_listed_addresses() {
        let (_directory, _state, app) = app(
            "ip.ows.wms=2/d\nip.blacklist=10.9.0.0/16\n",
            RequestLimits::default(),
        );
        for left in ["1", "0"] {
            let response = send(&app, "/wms", "10.0.0.1").await;
            assert_eq!(response.status(), StatusCode::OK);
            assert_eq!(response.headers()["x-rate-limit-remaining"], left);
        }
        let refused = send(&app, "/wms", "10.0.0.1").await;
        assert_eq!(refused.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(refused.headers()["x-rate-limit-context"], "ip.ows.wms");
        assert!(refused.headers().contains_key("retry-after"));
        assert_eq!(send(&app, "/wms", "10.0.0.2").await.status(), 200);
        assert_eq!(send(&app, "/wms", "10.9.1.1").await.status(), 403);
    }

    #[tokio::test]
    async fn names_the_operation_of_xml_bodies_and_passes_them_on() {
        let (_directory, state, app) = app("ip.ows.wfs.getfeature=1/d\n", RequestLimits::default());
        let body = r#"<wfs:GetFeature xmlns:wfs="http://www.opengis.net/wfs/2.0" service="WFS" version="2.0.0"/>"#;
        let post = || http::Request::post("/wfs").body(Body::from(body)).unwrap();
        let first = app.clone().oneshot(post()).await.unwrap();
        assert_eq!(first.status(), StatusCode::OK);
        let echoed = axum::body::to_bytes(first.into_body(), 1024).await.unwrap();
        assert_eq!(echoed, body.as_bytes());
        let second = app.clone().oneshot(post()).await.unwrap();
        assert_eq!(second.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(
            state.control_flow.current(false).1.rates[0]
                .refused
                .load(Ordering::Relaxed),
            1
        );
    }

    #[test]
    fn follows_changes_of_the_file_and_keeps_queues_of_unchanged_rules() {
        let directory = tempfile::tempdir().unwrap();
        let flow = ControlFlow::in_data_dir(directory.path());
        assert!(flow.current(true).1.is_empty());
        let path = directory.path().join(FILE);
        std::fs::write(&path, "user=3\n").unwrap();
        let (_, first) = flow.current(true);
        assert_eq!(first.limits[0].count, 3);
        assert!(Arc::ptr_eq(&first, &flow.current(true).1));
        std::fs::write(&path, "user=12\n").unwrap();
        assert_eq!(flow.current(true).1.limits[0].count, 12);
        std::fs::remove_file(&path).unwrap();
        assert!(flow.current(true).1.is_empty());
    }
}
