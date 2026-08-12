#![forbid(unsafe_code)]

use std::io::Read as _;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use clap::Parser;
use reqwest::Url;
use reqwest::blocking::Client;
use serde::Serialize;

const MAX_REQUESTS: usize = 1_000_000;
const MAX_RESPONSE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_TIMEOUT_MILLISECONDS: u64 = 300_000;
const MAX_CONCURRENCY: usize = 256;

#[derive(Clone, Debug, Parser)]
struct Arguments {
    #[arg(long, hide = true)]
    endpoint: String,
    #[arg(long)]
    requests: usize,
    #[arg(long, default_value_t = 30_000)]
    timeout_milliseconds: u64,
    #[arg(long, default_value_t = 8_388_608)]
    maximum_response_bytes: u64,
    #[arg(long, default_value_t = 1)]
    concurrency: usize,
}

#[derive(Debug, Serialize)]
struct LoadSampleReport {
    schema_version: u8,
    duration_seconds: u64,
    duration_microseconds: u64,
    latency_microseconds: Vec<u64>,
    time_to_first_byte_microseconds: Vec<u64>,
    response_bytes: Vec<u64>,
    error_count: usize,
    concurrency: usize,
}

#[derive(Debug)]
struct SampleBatch {
    latency_microseconds: Vec<u64>,
    time_to_first_byte_microseconds: Vec<u64>,
    response_bytes: Vec<u64>,
    error_count: usize,
}

#[derive(Debug)]
struct SampleOutcome {
    succeeded: bool,
    time_to_first_byte_microseconds: u64,
    response_bytes: u64,
}

fn main() -> Result<()> {
    let arguments = Arguments::parse();
    validate_arguments(&arguments)?;
    let endpoint = validate_endpoint(&arguments.endpoint)?;
    let client = Client::builder()
        .timeout(Duration::from_millis(arguments.timeout_milliseconds))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .context("failed to construct HTTP sampler")?;
    let run_started = Instant::now();
    let samples = run_samples(
        &client,
        &endpoint,
        arguments.requests,
        arguments.concurrency,
        arguments.maximum_response_bytes,
    )?;
    let elapsed = run_started.elapsed();
    let report = LoadSampleReport {
        schema_version: 1,
        duration_seconds: elapsed.as_secs(),
        duration_microseconds: u64::try_from(elapsed.as_micros()).unwrap_or(u64::MAX),
        latency_microseconds: samples.latency_microseconds,
        time_to_first_byte_microseconds: samples.time_to_first_byte_microseconds,
        response_bytes: samples.response_bytes,
        error_count: samples.error_count,
        concurrency: arguments.concurrency,
    };
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

fn validate_arguments(arguments: &Arguments) -> Result<()> {
    if arguments.requests == 0 || arguments.requests > MAX_REQUESTS {
        bail!("request count is outside the bounded range");
    }
    if arguments.timeout_milliseconds == 0
        || arguments.timeout_milliseconds > MAX_TIMEOUT_MILLISECONDS
    {
        bail!("timeout is outside the bounded range");
    }
    if arguments.maximum_response_bytes == 0
        || arguments.maximum_response_bytes > MAX_RESPONSE_BYTES
    {
        bail!("response limit is outside the bounded range");
    }
    if arguments.concurrency == 0
        || arguments.concurrency > MAX_CONCURRENCY
        || arguments.concurrency > arguments.requests
    {
        bail!("concurrency is outside the bounded range");
    }
    Ok(())
}

fn run_samples(
    client: &Client,
    endpoint: &Url,
    requests: usize,
    concurrency: usize,
    maximum_response_bytes: u64,
) -> Result<SampleBatch> {
    let next = Arc::new(AtomicUsize::new(0));
    let results = Arc::new(Mutex::new(Vec::with_capacity(requests)));
    std::thread::scope(|scope| {
        for _ in 0..concurrency {
            let next = Arc::clone(&next);
            let results = Arc::clone(&results);
            let client = client.clone();
            let endpoint = endpoint.clone();
            scope.spawn(move || {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    if index >= requests {
                        break;
                    }
                    let request_started = Instant::now();
                    let outcome = sample_once(
                        &client,
                        endpoint.clone(),
                        maximum_response_bytes,
                        request_started,
                    );
                    let latency =
                        u64::try_from(request_started.elapsed().as_micros()).unwrap_or(u64::MAX);
                    results
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .push((latency, outcome));
                }
            });
        }
    });
    let results = Arc::try_unwrap(results)
        .map_err(|_| anyhow::anyhow!("sampler workers did not terminate"))?
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if results.len() != requests {
        bail!("sampler result count is inconsistent");
    }
    let error_count = results
        .iter()
        .filter(|(_, outcome)| !outcome.succeeded)
        .count();
    Ok(SampleBatch {
        latency_microseconds: results.iter().map(|(latency, _)| *latency).collect(),
        time_to_first_byte_microseconds: results
            .iter()
            .map(|(_, outcome)| outcome.time_to_first_byte_microseconds)
            .collect(),
        response_bytes: results
            .into_iter()
            .map(|(_, outcome)| outcome.response_bytes)
            .collect(),
        error_count,
    })
}

fn validate_endpoint(value: &str) -> Result<Url> {
    let endpoint = Url::parse(value).context("invalid sampler endpoint")?;
    if !matches!(endpoint.scheme(), "http" | "https")
        || endpoint.host_str().is_none()
        || !endpoint.username().is_empty()
        || endpoint.password().is_some()
        || endpoint.fragment().is_some()
    {
        bail!("sampler endpoint violates the safe GET profile");
    }
    Ok(endpoint)
}

fn sample_once(
    client: &Client,
    endpoint: Url,
    maximum_response_bytes: u64,
    request_started: Instant,
) -> SampleOutcome {
    let Ok(response) = client.get(endpoint).send() else {
        return SampleOutcome {
            succeeded: false,
            time_to_first_byte_microseconds: u64::try_from(request_started.elapsed().as_micros())
                .unwrap_or(u64::MAX),
            response_bytes: 0,
        };
    };
    let time_to_first_byte_microseconds =
        u64::try_from(request_started.elapsed().as_micros()).unwrap_or(u64::MAX);
    let status_ok = response.status().is_success();
    let mut bounded = response.take(maximum_response_bytes.saturating_add(1));
    let mut sink = std::io::sink();
    let copied = std::io::copy(&mut bounded, &mut sink);
    let read_ok = copied.is_ok();
    let response_bytes = copied.unwrap_or(0);
    SampleOutcome {
        succeeded: status_ok && read_ok && response_bytes <= maximum_response_bytes,
        time_to_first_byte_microseconds,
        response_bytes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn endpoint_rejects_credentials_fragments_and_non_http_schemes() {
        assert!(validate_endpoint("https://example.invalid/ows?SERVICE=WMS").is_ok());
        for invalid in [
            "file:///tmp/data",
            "https://user:password@example.invalid/ows",
            "https://example.invalid/ows#fragment",
        ] {
            assert!(validate_endpoint(invalid).is_err());
        }
    }

    #[test]
    fn arguments_enforce_request_timeout_and_response_bounds() {
        let valid = Arguments {
            endpoint: "https://example.invalid/ows".to_owned(),
            requests: 1,
            timeout_milliseconds: 1,
            maximum_response_bytes: 1,
            concurrency: 1,
        };
        assert!(validate_arguments(&valid).is_ok());
        assert!(
            validate_arguments(&Arguments {
                requests: 0,
                ..valid.clone()
            })
            .is_err()
        );
        assert!(
            validate_arguments(&Arguments {
                concurrency: 2,
                ..valid
            })
            .is_err()
        );
    }

    #[test]
    fn concurrent_sampler_collects_exactly_the_requested_results() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            for _ in 0..20 {
                let (mut connection, _) = listener.accept().unwrap();
                let mut request = [0_u8; 1024];
                let _ = connection.read(&mut request).unwrap();
                connection
                    .write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok",
                    )
                    .unwrap();
            }
        });
        let client = Client::builder().build().unwrap();
        let endpoint = Url::parse(&format!("http://{address}/health/ready")).unwrap();
        let samples = run_samples(&client, &endpoint, 20, 4, 1024).unwrap();
        server.join().unwrap();
        assert_eq!(samples.latency_microseconds.len(), 20);
        assert_eq!(samples.time_to_first_byte_microseconds.len(), 20);
        assert_eq!(samples.response_bytes, vec![2; 20]);
        assert_eq!(samples.error_count, 0);
        assert!(
            samples
                .latency_microseconds
                .iter()
                .zip(samples.time_to_first_byte_microseconds.iter())
                .all(|(latency, first_byte)| latency >= first_byte)
        );
    }

    #[test]
    fn sampler_records_bounded_bytes_and_fails_oversized_responses() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut connection, _) = listener.accept().unwrap();
            let mut request = [0_u8; 1024];
            let _ = connection.read(&mut request).unwrap();
            connection
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\ndata")
                .unwrap();
        });
        let client = Client::builder().build().unwrap();
        let endpoint = Url::parse(&format!("http://{address}/large")).unwrap();
        let samples = run_samples(&client, &endpoint, 1, 1, 2).unwrap();
        server.join().unwrap();
        assert_eq!(samples.error_count, 1);
        assert_eq!(samples.response_bytes, vec![3]);
    }
}
