# ADR 0132: Endurance checkpoints preserve evidence without hiding process restarts

## Context

The release profile requires at least 24 hours of mixed-service endurance evidence. A long run needs
atomic progress checkpoints, bounded samples, and safe interruption behavior, but resumed segments
must not be misrepresented as one uninterrupted candidate process.

## Decision

Cycle deterministic WMS GetMap, WFS GetFeature, WMTS GetTile, and WCS GetCoverage safe reads against
the reference and an owned candidate under the same pacing. Record raw per-request latency, counts,
errors, bounded response-byte totals, candidate RSS, readiness, elapsed duration, and a fixed
workload revision. Never serialize endpoints, queries, headers, bodies, credentials, configured
paths, or connection data.

Persist each bounded workload ID with its pair count and independent reference/candidate error
counts. Require resume to contain exactly the configured workload IDs. This distribution can be
mapped to the release gate's workload manifest without trusting a self-reported aggregate count.

Atomically replace a schema-versioned checkpoint at a bounded interval. A graceful pause writes an
incomplete checkpoint and cleans up the candidate and isolated cache. Resume only when duration,
pacing, schema, and workload revision match; preserve previous samples while incrementing
`candidate_process_starts`. A fresh run removes stale checkpoint/summary files. Cap each server at
ten million raw samples and mark every result `release_evidence: false` until an approved release
evidence assembly evaluates the complete run and other required faults/SLOs.

## Consequences

Short wiring and pause/resume tests are reproducible, and a 24-hour command can retain progress
without leaking sensitive request configuration. A resumed run proves aggregate observation time,
not uninterrupted-process endurance. The local sequential profile also does not prove production
concurrency, host isolation, reference process RSS/CPU, database metrics, approved SLOs, or required
fault coverage.

The first long run accumulated one reference WMS error after 8,162 seconds and its zero-state retry
observed the same single-workload error in the first minute. Both checkpoints and logs were retained
as failed evidence and their owned runner/candidate processes were stopped. A standalone identical
WMS probe then passed 100/100, and a four-workload 600-second qualification passed 1,180 request
pairs with zero errors. The current final run started from zero after that qualification; its first
atomic checkpoint records 60 seconds, 117 pairs, one candidate process start, preserved readiness,
and zero errors on both sides. No other reference-live runner may overlap this observation. This is
execution-in-progress evidence only; the ADR remains incomplete until the uninterrupted final
summary and separate approved release-policy assembly pass.
