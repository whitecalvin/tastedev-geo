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

The first long run accumulated one reference WMS error after 8,162 seconds and two later zero-state
attempts each observed one reference WMS error, including the third at 1,440 seconds and 2,636
pairs. All checkpoints and logs were retained as failed evidence and only their owned
runner/candidate processes were stopped. A standalone identical WMS probe passed 100/100, and a
four-workload 600-second qualification passed 1,180 request pairs with zero errors.

ADR 0371 advances workload instrumentation to revision 3 with fixed status/media/transport error
classes and exact category-to-error invariants. Its local zero-error and forced-outage rehearsals
passed. A new 86,400-second zero-state run uses revision 3; its early checkpoint records 360 seconds,
678 pairs, one candidate process start, preserved readiness, and zero errors on both sides. No other
reference-live runner may overlap this observation. This is execution-in-progress evidence only;
the ADR remains incomplete until the uninterrupted final summary and separate approved schema 3
release-policy assembly pass.
