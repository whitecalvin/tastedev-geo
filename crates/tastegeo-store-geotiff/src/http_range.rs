use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Read, Seek, SeekFrom},
    net::{SocketAddr, ToSocketAddrs},
    time::Duration,
};

use reqwest::{
    Url,
    blocking::Client,
    header::{ACCEPT_ENCODING, CONTENT_LENGTH, CONTENT_RANGE, RANGE},
    redirect::Policy,
};

#[derive(Clone, Debug)]
pub struct CogHttpPolicy {
    pub max_file_bytes: u64,
    pub range_bytes: usize,
    pub max_requests: usize,
    pub max_cached_ranges: usize,
    pub timeout: Duration,
}

impl Default for CogHttpPolicy {
    fn default() -> Self {
        Self {
            max_file_bytes: 512 * 1024 * 1024,
            range_bytes: 256 * 1024,
            max_requests: 1024,
            max_cached_ranges: 16,
            timeout: Duration::from_secs(15),
        }
    }
}

pub struct HttpRangeReader {
    client: Option<Client>,
    url: Url,
    policy: CogHttpPolicy,
    position: u64,
    length: Option<u64>,
    requests: usize,
    cache: BTreeMap<u64, Vec<u8>>,
}

impl HttpRangeReader {
    pub fn open(
        url: &str,
        allowed_hosts: &BTreeSet<String>,
        policy: CogHttpPolicy,
    ) -> io::Result<Self> {
        Self::open_internal(url, allowed_hosts, policy, false)
    }

    #[cfg(test)]
    pub fn open_for_test(
        url: &str,
        allowed_hosts: &BTreeSet<String>,
        policy: CogHttpPolicy,
    ) -> io::Result<Self> {
        Self::open_internal(url, allowed_hosts, policy, true)
    }

    fn open_internal(
        url: &str,
        allowed_hosts: &BTreeSet<String>,
        policy: CogHttpPolicy,
        allow_test_http_and_private: bool,
    ) -> io::Result<Self> {
        if policy.range_bytes == 0
            || policy.max_requests == 0
            || policy.max_cached_ranges == 0
            || policy.max_file_bytes == 0
        {
            return Err(invalid("invalid COG HTTP limits"));
        }
        let url = Url::parse(url).map_err(|_| invalid("invalid COG URL"))?;
        if (!allow_test_http_and_private && url.scheme() != "https")
            || (allow_test_http_and_private && !matches!(url.scheme(), "http" | "https"))
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
        {
            return Err(invalid("unsafe COG URL"));
        }
        let host = url
            .host_str()
            .ok_or_else(|| invalid("COG URL host is missing"))?
            .to_ascii_lowercase();
        if !allowed_hosts.contains(&host) {
            return Err(invalid("COG host is not allowlisted"));
        }
        let port = url
            .port_or_known_default()
            .ok_or_else(|| invalid("COG URL port is missing"))?;
        let addresses = (host.as_str(), port)
            .to_socket_addrs()
            .map_err(|_| invalid("COG host cannot be resolved"))?
            .collect::<Vec<_>>();
        if addresses.is_empty()
            || (!allow_test_http_and_private
                && addresses
                    .iter()
                    .any(|address| !tastegeo_security::is_public_outbound_ip(address.ip())))
        {
            return Err(invalid("COG host resolved to a forbidden address"));
        }
        let pinned: SocketAddr = addresses[0];
        let timeout = policy.timeout;
        let client = std::thread::spawn(move || {
            Client::builder()
                .timeout(timeout)
                .redirect(Policy::none())
                .no_proxy()
                .resolve(&host, pinned)
                .build()
                .map_err(|_| invalid("COG HTTP client initialization failed"))
        })
        .join()
        .map_err(|_| invalid("COG HTTP client worker failed"))??;
        let mut reader = Self {
            client: Some(client),
            url,
            policy,
            position: 0,
            length: None,
            requests: 0,
            cache: BTreeMap::new(),
        };
        reader.load_range(0)?;
        Ok(reader)
    }

    fn load_range(&mut self, start: u64) -> io::Result<()> {
        let aligned = start / self.policy.range_bytes as u64 * self.policy.range_bytes as u64;
        if self.cache.contains_key(&aligned) {
            return Ok(());
        }
        if self.requests >= self.policy.max_requests {
            return Err(invalid("COG range request limit exceeded"));
        }
        let end = aligned
            .saturating_add(self.policy.range_bytes as u64)
            .saturating_sub(1)
            .min(
                self.length
                    .unwrap_or(self.policy.max_file_bytes)
                    .saturating_sub(1),
            );
        let client = self
            .client
            .as_ref()
            .ok_or_else(|| invalid("COG HTTP client is unavailable"))?
            .clone();
        let url = self.url.clone();
        let expected_limit =
            usize::try_from(end - aligned + 1).map_err(|_| invalid("COG range is too large"))?;
        let response = std::thread::spawn(move || {
            let response = client
                .get(url)
                .header(RANGE, format!("bytes={aligned}-{end}"))
                .header(ACCEPT_ENCODING, "identity")
                .send()
                .map_err(|_| invalid("COG range request failed"))?;
            let status = response.status().as_u16();
            let content_range = response
                .headers()
                .get(CONTENT_RANGE)
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned);
            let content_length = response
                .headers()
                .get(CONTENT_LENGTH)
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.parse::<usize>().ok());
            let mut bytes = Vec::with_capacity(expected_limit);
            response
                .take(
                    u64::try_from(expected_limit).map_err(|_| invalid("COG range is too large"))?
                        + 1,
                )
                .read_to_end(&mut bytes)?;
            Ok::<_, io::Error>((status, content_range, content_length, bytes))
        })
        .join()
        .map_err(|_| invalid("COG range worker failed"))??;
        self.requests += 1;
        if response.0 != 206 {
            return Err(invalid("COG server did not honor byte range"));
        }
        let content_range = response
            .1
            .as_deref()
            .ok_or_else(|| invalid("COG Content-Range is missing"))?;
        let (actual_start, actual_end, total) = parse_content_range(content_range)?;
        if actual_start != aligned
            || actual_end < actual_start
            || actual_end > end
            || total == 0
            || total > self.policy.max_file_bytes
            || self.length.is_some_and(|known| known != total)
        {
            return Err(invalid("COG Content-Range is inconsistent"));
        }
        self.length = Some(total);
        let expected = usize::try_from(actual_end - actual_start + 1)
            .map_err(|_| invalid("COG range is too large"))?;
        if response.2 != Some(expected) {
            return Err(invalid("COG Content-Length is inconsistent"));
        }
        let bytes = response.3;
        if bytes.len() != expected {
            return Err(invalid("COG range body length is inconsistent"));
        }
        if self.cache.len() >= self.policy.max_cached_ranges
            && let Some(first) = self.cache.keys().next().copied()
        {
            self.cache.remove(&first);
        }
        self.cache.insert(aligned, bytes);
        Ok(())
    }
}

impl Drop for HttpRangeReader {
    fn drop(&mut self) {
        let Some(client) = self.client.take() else {
            return;
        };
        // reqwest's blocking client owns an internal async runtime. Destroy it on a plain
        // worker thread so a synchronous RasterStore adapter remains safe inside Tokio tasks.
        let _ = std::thread::spawn(move || drop(client)).join();
    }
}

impl Read for HttpRangeReader {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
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
            if offset >= range.len() {
                return Err(invalid("COG server returned a short range"));
            }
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
        let length = self
            .length
            .ok_or_else(|| invalid("COG length is unknown"))?;
        let target = match position {
            SeekFrom::Start(value) => i128::from(value),
            SeekFrom::Current(value) => i128::from(self.position) + i128::from(value),
            SeekFrom::End(value) => i128::from(length) + i128::from(value),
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
                    "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {start}-{end}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    payload.len(),
                    body.len()
                )
                .unwrap();
                stream.write_all(body).unwrap();
            }
        });
        let hosts = BTreeSet::from(["127.0.0.1".to_owned()]);
        let policy = CogHttpPolicy {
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
                policy.clone()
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
