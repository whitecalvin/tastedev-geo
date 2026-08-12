# ADR 0124: Performance smoke spans all core read-service execution paths

## Context

The precision-enhanced sampler was exercised only with WMS GetCapabilities. That proved load-tool
wiring but did not execute raster rendering, datastore-backed feature serialization, tile handling,
or coverage encoding. These paths already have live differential fixtures accepted by both servers.

## Decision

Use four credential-free safe GET workloads derived from those verified fixtures: WMS raster
GetMap, WFS GeoJSON GetFeature, WMTS raster GetTile, and scaled WCS GeoTIFF GetCoverage. Apply the
same request count, concurrency, response bound, and sampler to reference and candidate. Require
zero errors and exact latency, TTFB, and response-byte cardinality for every workload.

Store only stable workload labels and non-secret summaries. Do not store endpoint or query fields in
the aggregate schema. Keep raw sampler reports in the local evidence directory because they also
contain no URL, header, body, credential, or connection value.

Measure candidate process start through successful readiness, plus idle, end, growth, and operating
system peak working set. Require positive observations and a peak no smaller than idle or end. These
are candidate diagnostics only because the already-running reference process is not controlled by
this runner.

Measure candidate process CPU time across the workload window and normalize it by the sum of the
candidate sampler durations and the reported logical processor count. Require a positive sampling
duration, a positive processor count, and a finite non-negative result. The process may remain idle
while reference samples execute, so the value is diagnostic rather than a controlled utilization
comparison.

## Consequences

The smoke test now detects wiring and resource regressions across all four core read services. It
still runs sequential short samples without host isolation, warmup randomization, reference CPU/RSS,
cache hit/miss, database pool metrics, long duration, or an approved regression policy. Therefore
it remains explicitly non-release evidence.
