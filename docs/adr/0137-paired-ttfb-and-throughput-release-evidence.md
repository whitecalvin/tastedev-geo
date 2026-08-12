# ADR 0137: Release evidence pairs TTFB and throughput

## Context

Paired total latency alone can miss regressions in response startup and sustained transfer. A
candidate could satisfy the existing latency ceiling while delivering the first byte later or
serving fewer requests or bytes per unit time than the reference.

## Decision

Require reference and candidate TTFB vectors with exact latency-vector cardinality and reject any
sample whose TTFB exceeds total latency. Apply policy-controlled absolute candidate and paired
reference-relative p95/p99 TTFB limits.

Require non-zero sample duration and aggregate response bytes for each side. Compute request rate in
requests-per-second milli-units, byte rate in bytes per second, and candidate/reference ratios in
integer basis points with `u128` intermediates. Fail if either candidate ratio is below its policy
floor. Report aggregate values only; do not serialize endpoints, headers, bodies, credentials, or
connection details.

## Consequences

Incomplete or inconsistent timing evidence is invalid rather than silently defaulted. The metrics
make release policy enforceable but do not establish host isolation, equivalent CPU/RSS limits,
warm-up, ordering, concurrency, workload representativeness, or an approved SLO. Those remain
mandatory external evidence, so current local smoke results remain non-release evidence.
