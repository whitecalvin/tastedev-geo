//! Real loopback HTTP faults are reachable only through cfg(test) entry points.
use super::*;
use std::fmt::Write as _;
use std::{
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::Instant,
};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Fault {
    None,
    Full,
    Redirect,
    ShortRange,
    WrongStart,
    EndOutside,
    WrongLength,
    ShortBody,
    Encoded,
    DuplicateTag,
    MissingTag,
    WeakTag,
    StallHeaders,
    StallBody,
    Close,
}
#[derive(Clone)]
pub(crate) struct Plan {
    pub authorization: Option<String>,
    pub data: Vec<u8>,
    pub etag: String,
    pub modified: Option<String>,
    pub fault: Fault,
    pub honor_match: bool,
}
pub(crate) struct Server {
    pub url: String,
    pub plan: Arc<Mutex<Plan>>,
    pub requests: Arc<Mutex<Vec<String>>>,
    pub disconnected: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Server {
    pub fn new(data: Vec<u8>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("http://{}/source.tif", listener.local_addr().unwrap());
        let plan = Arc::new(Mutex::new(Plan {
            authorization: None,
            data,
            etag: "\"v1\"".into(),
            modified: Some("Wed, 21 Oct 2015 07:28:00 GMT".into()),
            fault: Fault::None,
            honor_match: true,
        }));
        let requests = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let disconnected = Arc::new(AtomicBool::new(false));
        let (p, r, s, d) = (
            plan.clone(),
            requests.clone(),
            stop.clone(),
            disconnected.clone(),
        );
        let worker = thread::spawn(move || {
            while !s.load(Ordering::Relaxed) {
                let Ok((mut stream, _)) = listener.accept() else {
                    thread::sleep(Duration::from_millis(2));
                    continue;
                };
                stream.set_nonblocking(false).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut request = String::new();
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).is_err() || line.is_empty() || line == "\r\n" {
                        break;
                    }
                    request.push_str(&line);
                }
                let lower = request.to_ascii_lowercase();
                // Cancellation may close a connection before a complete HTTP request.
                // Such TCP connections are not range requests and must not panic the fixture.
                let Some(range) = lower.lines().find_map(|l| l.strip_prefix("range: bytes="))
                else {
                    continue;
                };
                r.lock().unwrap().push(lower.clone());
                let p = p.lock().unwrap().clone();
                let authorization = request.lines().find_map(|line| {
                    line.split_once(':')
                        .filter(|(name, _)| name.eq_ignore_ascii_case("authorization"))
                        .map(|(_, value)| value.trim())
                });
                if p.authorization
                    .as_deref()
                    .is_some_and(|expected| authorization != Some(expected))
                {
                    let _=stream.write_all(b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                    continue;
                }

                if matches!(p.fault, Fault::Close) {
                    continue;
                }
                if matches!(p.fault, Fault::StallHeaders) {
                    wait_disconnect(&mut stream, &s, &d);
                    continue;
                }
                let (start, end) = range.trim().split_once('-').unwrap();
                let start = start.parse::<usize>().unwrap();
                let end = end.parse::<usize>().unwrap().min(p.data.len() - 1);
                if p.honor_match
                    && lower
                        .lines()
                        .find_map(|l| l.strip_prefix("if-match: "))
                        .is_some_and(|t| t.trim() != p.etag)
                {
                    let _=stream.write_all(b"HTTP/1.1 412 Precondition Failed\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                    continue;
                }
                respond(stream, p, start, end, &s, &d);
            }
        });
        Self {
            url,
            plan,
            requests,
            stop,
            disconnected,
            worker: Some(worker),
        }
    }
    pub fn hosts() -> BTreeSet<String> {
        BTreeSet::from(["127.0.0.1".into()])
    }
    pub fn policy() -> CogHttpPolicy {
        CogHttpPolicy {
            authorization: None,
            max_file_bytes: 65536,
            range_bytes: 4,
            max_requests: 128,
            max_cached_ranges: 2,
            timeout: Duration::from_secs(5),
        }
    }
    fn reader(
        &self,
        binding: IdentityBinding,
        context: Option<QueryContext>,
    ) -> io::Result<HttpRangeReader> {
        HttpRangeReader::open_bound_for_test(
            &self.url,
            &Self::hosts(),
            Self::policy(),
            binding,
            context,
        )
    }
}
fn respond(
    mut stream: TcpStream,
    p: Plan,
    start: usize,
    end: usize,
    stop: &AtomicBool,
    closed: &AtomicBool,
) {
    let status = match p.fault {
        Fault::Full => "200 OK",
        Fault::Redirect => "302 Found",
        _ => "206 Partial Content",
    };
    let first = if matches!(p.fault, Fault::WrongStart) {
        start + 1
    } else {
        start
    };
    let last = match p.fault {
        Fault::ShortRange => start,
        Fault::EndOutside => p.data.len(),
        _ => end,
    };
    let count = end - start + 1;
    let length = if matches!(p.fault, Fault::WrongLength) {
        count + 1
    } else {
        count
    };
    let mut headers = format!(
        "HTTP/1.1 {status}\r\nContent-Range: bytes {first}-{last}/{}\r\nContent-Length: {length}\r\nConnection: close\r\nLocation: /redirect-must-not-be-followed\r\n",
        p.data.len()
    );
    match p.fault {
        Fault::MissingTag => {}
        Fault::WeakTag => headers.push_str("ETag: W/\"v1\"\r\n"),
        Fault::DuplicateTag => headers.push_str("ETag: \"v1\"\r\nETag: \"v2\"\r\n"),
        _ => write!(headers, "ETag: {}\r\n", p.etag).unwrap(),
    }
    if let Some(date) = p.modified {
        write!(headers, "Last-Modified: {date}\r\n").unwrap();
    }
    if matches!(p.fault, Fault::Encoded) {
        headers.push_str("Content-Encoding: gzip\r\n");
    }
    headers.push_str("\r\n");
    let _ = stream.write_all(headers.as_bytes());
    let _ = stream.flush();
    if matches!(p.fault, Fault::StallBody) {
        wait_disconnect(&mut stream, stop, closed);
        return;
    }
    let body = &p.data[start..=end];
    let body = if matches!(p.fault, Fault::ShortBody) {
        &body[..body.len() - 1]
    } else {
        body
    };
    let _ = stream.write_all(body);
}
fn wait_disconnect(stream: &mut TcpStream, stop: &AtomicBool, closed: &AtomicBool) {
    stream
        .set_read_timeout(Some(Duration::from_millis(25)))
        .unwrap();
    let mut byte = [0];
    while !stop.load(Ordering::Relaxed) {
        match stream.read(&mut byte) {
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) => {}
            Ok(0) | Err(_) => {
                closed.store(true, Ordering::Relaxed);
                break;
            }
            Ok(_) => {}
        }
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let result = self.worker.take().unwrap().join();
        if !thread::panicking() {
            assert!(result.is_ok(), "HTTP fixture worker failed");
        }
    }
}

#[test]
fn changed_etag_or_date_or_length_poison_reader_and_reopen() {
    for change in 0..4 {
        let server = Server::new(b"abcdefghij".to_vec());
        let binding = IdentityBinding::default();
        let mut reader = server.reader(binding.clone(), None).unwrap();
        {
            let mut p = server.plan.lock().unwrap();
            p.honor_match = change == 0;
            match change {
                0 | 1 => {
                    p.etag = "\"v2\"".into();
                    p.data = b"0123456789".to_vec();
                }
                2 => p.modified = Some("Wed, 21 Oct 2015 07:29:00 GMT".into()),
                _ => p.data.push(b'k'),
            }
        }
        reader.seek(SeekFrom::Start(4)).unwrap();
        assert!(reader.read_exact(&mut [0; 4]).is_err(), "change {change}");
        assert!(reader.cache.is_empty());
        assert!(reader.seek(SeekFrom::Start(0)).is_err());
        assert_eq!(reader.requests, 2);
        assert!(server.reader(binding, None).is_err());
        assert!(server.requests.lock().unwrap()[1].contains("if-match: \"v1\""));
    }
}
#[test]
fn stable_identity_cached_ranges_and_conditional_reopen_work() {
    let server = Server::new(b"abcdefghij".to_vec());
    let binding = IdentityBinding::default();
    let mut reader = server.reader(binding.clone(), None).unwrap();
    let mut bytes = [0; 10];
    reader.read_exact(&mut bytes).unwrap();
    assert_eq!(&bytes, b"abcdefghij");
    let count = reader.requests;
    reader.seek(SeekFrom::Start(8)).unwrap();
    reader.read_exact(&mut [0; 2]).unwrap();
    assert_eq!(reader.requests, count);
    server.reader(binding, None).unwrap();
    let requests = server.requests.lock().unwrap();
    assert!(
        requests
            .iter()
            .skip(1)
            .all(|r| r.contains("if-match: \"v1\""))
    );
    assert!(
        requests
            .iter()
            .all(|r| r.contains("accept-encoding: identity"))
    );
}
#[test]
fn malformed_ranges_encoding_validators_and_redirect_are_rejected() {
    for fault in [
        Fault::Full,
        Fault::Redirect,
        Fault::ShortRange,
        Fault::WrongStart,
        Fault::EndOutside,
        Fault::WrongLength,
        Fault::ShortBody,
        Fault::Encoded,
        Fault::DuplicateTag,
        Fault::MissingTag,
        Fault::WeakTag,
    ] {
        let server = Server::new(b"abcdefghij".to_vec());
        server.plan.lock().unwrap().fault = fault;
        assert!(
            server.reader(IdentityBinding::default(), None).is_err(),
            "{fault:?}"
        );
        assert_eq!(
            server.requests.lock().unwrap().len(),
            1,
            "no redirect/retry for {fault:?}"
        );
    }
}
#[test]
fn failed_transport_consumes_attempt_and_cannot_retry_cached_data() {
    let server = Server::new(b"abcdefghij".to_vec());
    let mut reader = server.reader(IdentityBinding::default(), None).unwrap();
    server.plan.lock().unwrap().fault = Fault::Close;
    reader.seek(SeekFrom::Start(4)).unwrap();
    assert!(reader.read(&mut [0]).is_err());
    assert_eq!(reader.requests, 2);
    assert!(reader.read(&mut [0]).is_err());
    assert_eq!(server.requests.lock().unwrap().len(), 2);
    let server = Server::new(b"abcdefghij".to_vec());
    let mut policy = Server::policy();
    policy.max_requests = 1;
    let mut reader = HttpRangeReader::open_for_test(&server.url, &Server::hosts(), policy).unwrap();
    reader.seek(SeekFrom::Start(4)).unwrap();
    assert!(reader.read(&mut [0]).is_err());
    assert_eq!(reader.requests, 1);
    assert_eq!(server.requests.lock().unwrap().len(), 1);
}
#[test]
fn cancellation_aborts_headers_and_body_and_does_not_bind_identity() {
    for fault in [Fault::StallHeaders, Fault::StallBody] {
        let server = Server::new(b"abcdefghij".to_vec());
        server.plan.lock().unwrap().fault = fault;
        let context = QueryContext::new("cancel", 0);
        let signal = context.cancellation.clone();
        let requests = server.requests.clone();
        let canceller = thread::spawn(move || {
            let limit = Instant::now() + Duration::from_secs(5);
            while requests.lock().unwrap().is_empty() {
                assert!(Instant::now() < limit);
                thread::sleep(Duration::from_millis(2));
            }
            signal.cancel();
        });
        let binding = IdentityBinding::default();
        let start = Instant::now();
        let result = server.reader(binding.clone(), Some(context));
        canceller.join().unwrap();
        assert!(result.is_err());
        assert!(start.elapsed() < Duration::from_secs(2));
        assert!(binding.lock().unwrap().is_none());
        let limit = Instant::now() + Duration::from_secs(1);
        while !server.disconnected.load(Ordering::Relaxed) {
            assert!(Instant::now() < limit, "request socket not aborted");
            thread::sleep(Duration::from_millis(2));
        }
        server.plan.lock().unwrap().fault = Fault::None;
        server.reader(binding, None).unwrap();
    }
}
#[test]
fn silent_body_and_resolver_future_have_finite_deadlines() {
    let server = Server::new(b"abcdefghij".to_vec());
    server.plan.lock().unwrap().fault = Fault::StallBody;
    let mut policy = Server::policy();
    policy.timeout = Duration::from_millis(500);
    let start = Instant::now();
    assert!(HttpRangeReader::open_for_test(&server.url, &Server::hosts(), policy).is_err());
    assert!(start.elapsed() < Duration::from_secs(2));
    assert_eq!(server.requests.lock().unwrap().len(), 1);
    let start = Instant::now();
    assert!(
        network(
            Duration::from_millis(100),
            None,
            std::future::pending::<io::Result<()>>()
        )
        .is_err()
    );
    assert!(start.elapsed() < Duration::from_secs(1));
}
#[test]
fn production_policy_still_rejects_private_https_before_http() {
    let server = Server::new(b"abcdefghij".to_vec());
    assert!(
        HttpRangeReader::open(
            &server.url.replace("http:", "https:"),
            &Server::hosts(),
            Server::policy(),
            IdentityBinding::default(),
            None
        )
        .is_err()
    );
    assert!(server.requests.lock().unwrap().is_empty());
}

#[test]
fn cancelled_cached_read_exact_is_not_retried_as_an_interrupt() {
    let server = Server::new(b"abcdefghij".to_vec());
    let context = QueryContext::new("cancel-cache", 0);
    let signal = context.cancellation.clone();
    let mut reader = server
        .reader(IdentityBinding::default(), Some(context))
        .unwrap();
    signal.cancel();
    let (send, receive) = std::sync::mpsc::channel();
    let worker = thread::spawn(move || {
        send.send(reader.read_exact(&mut [0; 1]).is_err()).unwrap();
    });
    assert!(receive.recv_timeout(Duration::from_secs(1)).unwrap());
    worker.join().unwrap();
    assert_eq!(server.requests.lock().unwrap().len(), 1);
}

#[test]
fn authenticated_ranges_require_real_credentials_and_keep_debug_output_redacted() {
    let server = Server::new(b"abcdefgh".to_vec());
    for (authorization, expected) in [
        (
            CogAuthorization::Basic {
                origin: reqwest::Url::parse(&server.url)
                    .unwrap()
                    .origin()
                    .ascii_serialization(),
                username: "user".into(),
                password: "pass".into(),
            },
            "Basic dXNlcjpwYXNz",
        ),
        (
            CogAuthorization::Bearer {
                origin: reqwest::Url::parse(&server.url)
                    .unwrap()
                    .origin()
                    .ascii_serialization(),
                token: "fixture-token".into(),
            },
            "Bearer fixture-token",
        ),
    ] {
        server.plan.lock().unwrap().authorization = Some(expected.into());
        assert!(
            HttpRangeReader::open_for_test(&server.url, &Server::hosts(), Server::policy())
                .is_err()
        );
        let mut settings = Server::policy();
        settings.authorization = Some(authorization);
        let mut reader =
            HttpRangeReader::open_for_test(&server.url, &Server::hosts(), settings.clone())
                .unwrap();
        let mut value = [0; 8];
        reader.read_exact(&mut value).unwrap();
        assert_eq!(&value, b"abcdefgh");
        let debug = format!("{settings:?}");
        assert!(!debug.contains("fixture-token") && !debug.contains("dXNlcjpwYXNz"));
        assert!(debug.contains("[redacted]"));
    }
}

#[test]
fn signed_url_is_origin_and_path_bound_and_never_follows_redirects() {
    let server = Server::new(b"abcdefgh".to_vec());
    let mut settings = Server::policy();
    settings.authorization = Some(CogAuthorization::SignedUrl(format!(
        "{}?signature=fixture-signature",
        server.url
    )));
    let mut reader =
        HttpRangeReader::open_for_test(&server.url, &Server::hosts(), settings.clone()).unwrap();
    let mut bytes = [0; 8];
    reader.read_exact(&mut bytes).unwrap();
    assert_eq!(&bytes, b"abcdefgh");
    assert!(
        server
            .requests
            .lock()
            .unwrap()
            .iter()
            .any(|r| r.contains("?signature=fixture-signature"))
    );
    assert!(!format!("{settings:?}").contains("fixture-signature"));
    assert!(
        HttpRangeReader::open_for_test(
            &format!("{}?signature=not-a-reference", server.url),
            &Server::hosts(),
            settings.clone()
        )
        .is_err()
    );
    settings.authorization = Some(CogAuthorization::SignedUrl(
        "https://other.example/source.tif?signature=fixture".into(),
    ));
    assert!(HttpRangeReader::open_for_test(&server.url, &Server::hosts(), settings).is_err());
    let before = server.requests.lock().unwrap().len();
    let mut wrong = Server::policy();
    wrong.authorization = Some(CogAuthorization::Bearer {
        origin: "https://other.example".into(),
        token: "fixture-token".into(),
    });
    assert!(HttpRangeReader::open_for_test(&server.url, &Server::hosts(), wrong).is_err());
    assert_eq!(server.requests.lock().unwrap().len(), before);
    server.plan.lock().unwrap().fault = Fault::Redirect;
    let mut settings = Server::policy();
    settings.authorization = Some(CogAuthorization::Bearer {
        origin: reqwest::Url::parse(&server.url)
            .unwrap()
            .origin()
            .ascii_serialization(),
        token: "fixture-token".into(),
    });
    assert!(HttpRangeReader::open_for_test(&server.url, &Server::hosts(), settings).is_err());
}
