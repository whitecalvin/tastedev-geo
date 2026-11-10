use std::{
    collections::{BTreeMap, BTreeSet},
    future::Future,
    io::{self, Read, Seek, SeekFrom},
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::Duration,
};

use reqwest::{
    Client, Url,
    header::{
        ACCEPT_ENCODING, CONTENT_ENCODING, CONTENT_LENGTH, CONTENT_RANGE, ETAG, IF_MATCH,
        LAST_MODIFIED, RANGE,
    },
    redirect::Policy,
};
use tastegeo_datastore_api::QueryContext;

#[derive(Clone, Debug)]
pub struct CogHttpPolicy {
    pub authorization: Option<CogAuthorization>,
    pub max_file_bytes: u64,
    pub range_bytes: usize,
    pub max_requests: usize,
    pub max_cached_ranges: usize,
    pub timeout: Duration,
}
impl Default for CogHttpPolicy {
    fn default() -> Self {
        Self {
            authorization: None,
            max_file_bytes: 512 * 1024 * 1024,
            range_bytes: 256 * 1024,
            max_requests: 1024,
            max_cached_ranges: 16,
            timeout: Duration::from_secs(15),
        }
    }
}

/// Credentials are supplied by the caller's secret resolver, never persisted URLs.
#[derive(Clone)]
pub enum CogAuthorization {
    Basic {
        origin: String,
        username: String,
        password: String,
    },
    Bearer {
        origin: String,
        token: String,
    },
    SignedUrl(String),
}
impl std::fmt::Debug for CogAuthorization {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CogAuthorization([redacted])")
    }
}

fn authorize(
    mut request: reqwest::RequestBuilder,
    authorization: Option<CogAuthorization>,
) -> io::Result<reqwest::RequestBuilder> {
    match authorization {
        Some(CogAuthorization::Basic {
            username, password, ..
        }) => {
            if username.contains(['\r', '\n', ':'])
                || password.contains(['\r', '\n'])
                || username.len() + password.len() > 8192
            {
                return Err(invalid("invalid COG credentials"));
            }
            request = request.basic_auth(username, Some(password));
        }
        Some(CogAuthorization::Bearer { token, .. }) => {
            if token.is_empty()
                || token.len() > 8192
                || !token.bytes().all(|b| b.is_ascii_graphic())
            {
                return Err(invalid("invalid COG credentials"));
            }
            request = request.bearer_auth(token);
        }
        Some(CogAuthorization::SignedUrl(_)) | None => {}
    }
    Ok(request)
}

fn pinned_client(host: &str, pinned: SocketAddr, timeout: Duration) -> io::Result<Client> {
    Client::builder()
        .timeout(timeout)
        .connect_timeout(timeout)
        .redirect(Policy::none())
        .no_proxy()
        .retry(reqwest::retry::never())
        .pool_max_idle_per_host(0)
        .resolve(host, pinned)
        .build()
        .map_err(|_| invalid("COG HTTP client initialization failed"))
}

/// A store's metadata and every later reopen share one immutable remote revision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ObjectIdentity {
    etag: String,
    last_modified: Option<String>,
    length: u64,
}
pub(crate) type IdentityBinding = Arc<Mutex<Option<ObjectIdentity>>>;

pub struct HttpRangeReader {
    pinned: SocketAddr,
    url: Url,
    policy: CogHttpPolicy,
    position: u64,
    length: Option<u64>,
    requests: usize,
    cache: BTreeMap<u64, Vec<u8>>,
    identity: IdentityBinding,
    context: Option<QueryContext>,
    poisoned: bool,
}

impl HttpRangeReader {
    pub fn open(
        url: &str,
        hosts: &BTreeSet<String>,
        policy: CogHttpPolicy,
        identity: IdentityBinding,
        context: Option<QueryContext>,
    ) -> io::Result<Self> {
        Self::open_internal(url, hosts, policy, identity, context, false)
    }
    #[cfg(test)]
    pub fn open_for_test(
        url: &str,
        hosts: &BTreeSet<String>,
        policy: CogHttpPolicy,
    ) -> io::Result<Self> {
        Self::open_internal(url, hosts, policy, IdentityBinding::default(), None, true)
    }
    #[cfg(test)]
    pub fn open_bound_for_test(
        url: &str,
        hosts: &BTreeSet<String>,
        policy: CogHttpPolicy,
        identity: IdentityBinding,
        context: Option<QueryContext>,
    ) -> io::Result<Self> {
        Self::open_internal(url, hosts, policy, identity, context, true)
    }
    fn open_internal(
        url: &str,
        hosts: &BTreeSet<String>,
        policy: CogHttpPolicy,
        identity: IdentityBinding,
        context: Option<QueryContext>,
        test_only: bool,
    ) -> io::Result<Self> {
        if policy.range_bytes == 0
            || policy.max_requests == 0
            || policy.max_cached_ranges == 0
            || policy.max_file_bytes == 0
            || policy.timeout.is_zero()
        {
            return Err(invalid("invalid COG HTTP limits"));
        }
        let base = Url::parse(url).map_err(|_| invalid("invalid COG URL"))?;
        if base.query().is_some()
            || !base.username().is_empty()
            || base.password().is_some()
            || base.fragment().is_some()
        {
            return Err(invalid(
                "COG URL queries require a signed-URL secret reference",
            ));
        }
        if let Some(
            CogAuthorization::Basic { origin, .. } | CogAuthorization::Bearer { origin, .. },
        ) = &policy.authorization
        {
            let origin =
                Url::parse(origin).map_err(|_| invalid("invalid COG credential origin"))?;
            if origin.origin() != base.origin()
                || origin.path() != "/"
                || origin.query().is_some()
                || origin.fragment().is_some()
                || !origin.username().is_empty()
                || origin.password().is_some()
            {
                return Err(invalid("COG credential origin mismatch"));
            }
        }
        let url = if let Some(CogAuthorization::SignedUrl(signed)) = &policy.authorization {
            if signed.len() > 16384 {
                return Err(invalid("invalid COG signed URL"));
            }
            let signed = Url::parse(signed).map_err(|_| invalid("invalid COG signed URL"))?;
            if signed.origin() != base.origin()
                || signed.path() != base.path()
                || signed.query().is_none()
            {
                return Err(invalid("COG signed URL target mismatch"));
            }
            signed
        } else {
            base
        };
        if (!test_only && url.scheme() != "https")
            || (test_only && !matches!(url.scheme(), "http" | "https"))
            || !url.username().is_empty()
            || url.password().is_some()
            || url.fragment().is_some()
        {
            return Err(invalid("unsafe COG URL"));
        }
        let host = url
            .host_str()
            .ok_or_else(|| invalid("COG URL host is missing"))?
            .to_ascii_lowercase();
        if !hosts.contains(&host) {
            return Err(invalid("COG host is not allowlisted"));
        }
        let port = url
            .port_or_known_default()
            .ok_or_else(|| invalid("COG URL port is missing"))?;
        let timeout = policy.timeout;
        let pinned = network(timeout, context.clone(), async move {
            let addresses = tokio::net::lookup_host((host.as_str(), port))
                .await
                .map_err(|_| invalid("COG host cannot be resolved"))?
                .collect::<Vec<SocketAddr>>();
            if addresses.is_empty()
                || (!test_only
                    && addresses
                        .iter()
                        .any(|a| !tastegeo_security::is_public_outbound_ip(a.ip())))
            {
                return Err(invalid("COG host resolved to a forbidden address"));
            }
            Ok(addresses[0])
        })?;
        let mut reader = Self {
            pinned,
            url,
            policy,
            position: 0,
            length: None,
            requests: 0,
            cache: BTreeMap::new(),
            identity,
            context,
            poisoned: false,
        };
        reader.load_range(0)?;
        Ok(reader)
    }
    fn check_live(&self) -> io::Result<()> {
        if self.poisoned {
            return Err(invalid("COG reader is invalidated"));
        }
        if self
            .context
            .as_ref()
            .is_some_and(|c| c.cancellation.is_cancelled())
        {
            return Err(io::Error::other("COG read cancelled"));
        }
        Ok(())
    }
    fn load_range(&mut self, start: u64) -> io::Result<()> {
        let result = self.fetch_range(start);
        if result.is_err() {
            self.poisoned = true;
            self.cache.clear();
        }
        result
    }
    fn fetch_range(&mut self, start: u64) -> io::Result<()> {
        self.check_live()?;
        let aligned = start / self.policy.range_bytes as u64 * self.policy.range_bytes as u64;
        if self.cache.contains_key(&aligned) {
            return Ok(());
        }
        if self.requests >= self.policy.max_requests {
            return Err(invalid("COG range request limit exceeded"));
        }
        // Attempts, including transport/body failures, consume the limit before any I/O.
        self.requests += 1;
        let end = aligned
            .saturating_add(self.policy.range_bytes as u64)
            .saturating_sub(1)
            .min(
                self.length
                    .unwrap_or(self.policy.max_file_bytes)
                    .saturating_sub(1),
            );
        let pinned = self.pinned;
        let host = self
            .url
            .host_str()
            .ok_or_else(|| invalid("COG host is missing"))?
            .to_owned();
        let url = self.url.clone();
        let expected = self
            .identity
            .lock()
            .map_err(|_| invalid("COG identity is unavailable"))?
            .clone();
        let max_file_bytes = self.policy.max_file_bytes;
        let timeout = self.policy.timeout;
        let authorization = self.policy.authorization.clone();
        let (identity, bytes) = network(self.policy.timeout, self.context.clone(), async move {
            // A client and its connector must not outlive their worker runtime.
            // DNS was already checked and pinned; no new resolver/proxy/redirect is used.
            let client = pinned_client(&host, pinned, timeout)?;
            let mut request = client
                .get(url)
                .header(RANGE, format!("bytes={aligned}-{end}"))
                .header(ACCEPT_ENCODING, "identity");
            request = authorize(request, authorization)?;
            if let Some(identity) = &expected {
                request = request.header(IF_MATCH, &identity.etag);
            }
            let mut response = request
                .send()
                .await
                .map_err(|_| invalid("COG range request failed"))?;
            if response.status().as_u16() != 206 {
                return Err(invalid("COG server did not honor conditional byte range"));
            }
            let (identity, count) = validate_headers(
                response.headers(),
                aligned,
                end,
                max_file_bytes,
                expected.as_ref(),
            )?;
            let mut bytes = Vec::with_capacity(count);
            while let Some(chunk) = response
                .chunk()
                .await
                .map_err(|_| invalid("COG range body failed"))?
            {
                if chunk.len() > count.saturating_sub(bytes.len()) {
                    return Err(invalid("COG range body length is inconsistent"));
                }
                bytes.extend_from_slice(&chunk);
            }
            if bytes.len() != count {
                return Err(invalid("COG range body length is inconsistent"));
            }
            Ok((identity, bytes))
        })?;
        self.check_live()?;
        let mut binding = self
            .identity
            .lock()
            .map_err(|_| invalid("COG identity is unavailable"))?;
        if binding.as_ref().is_some_and(|known| known != &identity) {
            return Err(invalid("COG source identity changed"));
        }
        if binding.is_none() {
            *binding = Some(identity.clone());
        }
        drop(binding);
        self.length = Some(identity.length);
        if self.cache.len() >= self.policy.max_cached_ranges
            && let Some(first) = self.cache.keys().next().copied()
        {
            self.cache.remove(&first);
        }
        self.cache.insert(aligned, bytes);
        Ok(())
    }
}

fn validate_headers(
    headers: &reqwest::header::HeaderMap,
    aligned: u64,
    end: u64,
    max_file_bytes: u64,
    expected: Option<&ObjectIdentity>,
) -> io::Result<(ObjectIdentity, usize)> {
    let field = |name| -> io::Result<Option<String>> {
        let mut values = headers.get_all(name).iter();
        let value = values
            .next()
            .map(|v| {
                v.to_str()
                    .map(str::to_owned)
                    .map_err(|_| invalid("invalid COG response header"))
            })
            .transpose()?;
        if values.next().is_some() {
            return Err(invalid("duplicate COG response header"));
        }
        Ok(value)
    };
    if field(CONTENT_ENCODING)?.is_some_and(|s| !s.eq_ignore_ascii_case("identity")) {
        return Err(invalid("encoded COG byte range is forbidden"));
    }
    let range = field(CONTENT_RANGE)?.ok_or_else(|| invalid("COG Content-Range is missing"))?;
    let (first, last, total) = parse_content_range(&range)?;
    if first != aligned
        || total == 0
        || total > max_file_bytes
        || first >= total
        || last != end.min(total - 1)
        || last < first
    {
        return Err(invalid("COG Content-Range is inconsistent"));
    }
    let count = usize::try_from(last - first + 1).map_err(|_| invalid("COG range is too large"))?;
    if field(CONTENT_LENGTH)?.and_then(|s| s.parse::<usize>().ok()) != Some(count) {
        return Err(invalid("COG Content-Length is inconsistent"));
    }
    let etag = field(ETAG)?.ok_or_else(|| invalid("COG requires a strong ETag"))?;
    if etag.len() < 2
        || !etag.starts_with('"')
        || !etag.ends_with('"')
        || etag[1..etag.len() - 1]
            .bytes()
            .any(|b| b == b'"' || b < 0x21 || b == 0x7f)
    {
        return Err(invalid("COG requires a strong ETag"));
    }
    let last_modified = field(LAST_MODIFIED)?;
    if last_modified
        .as_ref()
        .is_some_and(|s| chrono::DateTime::parse_from_rfc2822(s).is_err())
    {
        return Err(invalid("invalid COG Last-Modified"));
    }
    let identity = ObjectIdentity {
        etag,
        last_modified,
        length: total,
    };
    if expected.is_some_and(|known| known != &identity) {
        return Err(invalid("COG source identity changed"));
    }
    Ok((identity, count))
}

/// A dedicated runtime keeps synchronous TIFF decoding usable inside Tokio, while select
/// aborts the actual send/body future and drops its socket on cancellation or a deadline.
fn network<T: Send + 'static>(
    timeout: Duration,
    context: Option<QueryContext>,
    job: impl Future<Output = io::Result<T>> + Send + 'static,
) -> io::Result<T> {
    if context
        .as_ref()
        .is_some_and(|c| c.cancellation.is_cancelled())
    {
        return Err(io::Error::other("COG read cancelled"));
    }
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|_| invalid("COG worker initialization failed"))?;
        let result = runtime.block_on(async {
            let cancelled = async move { if let Some(context) = context { context.cancellation.cancelled().await; } else { std::future::pending::<()>().await; } };
            tokio::select! {
                biased;
                () = cancelled => Err(io::Error::other("COG read cancelled")),
                result = tokio::time::timeout(timeout, job) => result.map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "COG network deadline exceeded"))?,
            }
        });
        // OS DNS lookup itself is not cancellable; never wait for its blocking resolver
        // after the caller deadline. The cancelled future cannot initiate an HTTP request.
        runtime.shutdown_background();
        result
    }).join().map_err(|_| invalid("COG network worker failed"))?
}

impl Read for HttpRangeReader {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        self.check_live()?;
        let length = self
            .length
            .ok_or_else(|| invalid("COG length is unknown"))?;
        if output.is_empty() || self.position >= length {
            return Ok(0);
        }
        let mut written = 0;
        while written < output.len() && self.position < length {
            self.load_range(self.position)?;
            let aligned =
                self.position / self.policy.range_bytes as u64 * self.policy.range_bytes as u64;
            let range = self
                .cache
                .get(&aligned)
                .ok_or_else(|| invalid("COG range cache failed"))?;
            let offset = usize::try_from(self.position - aligned)
                .map_err(|_| invalid("COG seek offset is invalid"))?;
            let available = (range.len() - offset).min(output.len() - written);
            output[written..written + available]
                .copy_from_slice(&range[offset..offset + available]);
            written += available;
            self.position +=
                u64::try_from(available).map_err(|_| invalid("COG read offset overflow"))?;
        }
        Ok(written)
    }
}
impl Seek for HttpRangeReader {
    fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
        self.check_live()?;
        let length = self
            .length
            .ok_or_else(|| invalid("COG length is unknown"))?;
        let target = match position {
            SeekFrom::Start(v) => i128::from(v),
            SeekFrom::Current(v) => i128::from(self.position) + i128::from(v),
            SeekFrom::End(v) => i128::from(length) + i128::from(v),
        };
        if target < 0 || target > i128::from(length) {
            return Err(invalid("COG seek is outside the object"));
        }
        self.position = u64::try_from(target).map_err(|_| invalid("COG seek overflow"))?;
        Ok(self.position)
    }
}
fn parse_content_range(value: &str) -> io::Result<(u64, u64, u64)> {
    let value = value
        .strip_prefix("bytes ")
        .ok_or_else(|| invalid("invalid COG Content-Range"))?;
    let (range, total) = value
        .split_once('/')
        .ok_or_else(|| invalid("invalid COG Content-Range"))?;
    let (start, end) = range
        .split_once('-')
        .ok_or_else(|| invalid("invalid COG Content-Range"))?;
    Ok((
        start
            .parse()
            .map_err(|_| invalid("invalid COG range start"))?,
        end.parse().map_err(|_| invalid("invalid COG range end"))?,
        total
            .parse()
            .map_err(|_| invalid("invalid COG object length"))?,
    ))
}
fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

#[cfg(test)]
mod tests {
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
        thread,
    };

    use super::*;

    #[test]
    fn reads_strict_bounded_ranges_and_rejects_unsafe_urls() {
        let payload = b"0123456789".to_vec();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            for _ in 0..3 {
                let (mut stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut range = None;
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line == "\r\n" || line.is_empty() {
                        break;
                    }
                    if let Some(value) = line.to_ascii_lowercase().strip_prefix("range: bytes=") {
                        range = Some(value.trim().to_owned());
                    }
                }
                let (start, requested_end) = range
                    .unwrap()
                    .split_once('-')
                    .map(|(start, end)| {
                        (
                            start.parse::<usize>().unwrap(),
                            end.parse::<usize>().unwrap(),
                        )
                    })
                    .unwrap();
                let end = requested_end.min(payload.len() - 1);
                let body = &payload[start..=end];
                write!(
                    stream,
                    "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {start}-{end}/{}\r\nContent-Length: {}\r\nETag: \"sample-v1\"\r\nConnection: close\r\n\r\n",
                    payload.len(),
                    body.len()
                )
                .unwrap();
                stream.write_all(body).unwrap();
            }
        });
        let hosts = BTreeSet::from(["127.0.0.1".to_owned()]);
        let policy = CogHttpPolicy {
            authorization: None,
            max_file_bytes: 10,
            range_bytes: 4,
            max_requests: 3,
            max_cached_ranges: 2,
            timeout: Duration::from_secs(2),
        };
        let mut reader = HttpRangeReader::open_for_test(
            &format!("http://{address}/coverage.tif"),
            &hosts,
            policy.clone(),
        )
        .unwrap();
        reader.seek(SeekFrom::Start(6)).unwrap();
        let mut output = [0; 4];
        reader.read_exact(&mut output).unwrap();
        assert_eq!(&output, b"6789");
        server.join().unwrap();

        assert!(
            HttpRangeReader::open(
                "http://example.com/a.tif",
                &BTreeSet::from(["example.com".into()]),
                policy.clone(),
                IdentityBinding::default(),
                None,
            )
            .is_err()
        );
        assert!(
            HttpRangeReader::open_for_test(
                "http://user:secret@127.0.0.1/a.tif",
                &hosts,
                policy.clone()
            )
            .is_err()
        );
        assert!(
            HttpRangeReader::open_for_test("http://127.0.0.1/a.tif", &BTreeSet::new(), policy)
                .is_err()
        );
    }
}

#[cfg(test)]
#[path = "http_identity_tests.rs"]
pub(crate) mod identity_tests;
