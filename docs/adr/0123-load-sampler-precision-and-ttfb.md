# ADR 0123: Load samples include precise duration, TTFB, and bounded response bytes

## Context

The HTTP sampler stored only whole elapsed seconds and total request latency. Short smoke runs could
therefore report zero duration, and the output could not calculate throughput or distinguish header
arrival from body transfer. The smoke runner also validated sample cardinality but did not reject a
non-zero request error count.

## Decision

Retain the existing total latency samples and add microsecond run duration, per-request time to first
response headers, and per-request bounded response byte counts. A response exceeding the configured
limit records at most limit-plus-one bytes and is an error. The smoke summary uses nearest-rank
p50/p95/p99 for latency and TTFB and reports request and byte throughput for reference and candidate.
Any error, zero duration, or array cardinality mismatch fails the smoke run.

The summary contains no endpoint, header, body, credential, or connection string. It remains marked
`release_evidence: false` because a short local smoke suite is not an isolated, long-duration SLO
run with an approved policy.

## Consequences

Performance wiring now yields meaningful, reproducible non-secret metrics even for sub-second runs
and cannot pass with hidden request failures. Final SLO, CPU/RSS peak, startup/reload, cache and DB
metrics, endurance, and fault evidence remain separate release requirements.
