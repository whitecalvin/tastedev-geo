# ADR 0140: Release evidence pairs startup and reload duration

## Context

Candidate-only startup and reload smoke cannot demonstrate parity with GeoServer. A single reload
summary also hides tail regressions and unequal observation counts.

## Decision

Require positive paired process-start-to-readiness durations and enforce an absolute candidate
startup ceiling plus a reference-relative regression ceiling. Require equal, non-empty, bounded
reference and candidate reload-duration vectors with no zero samples. Compute nearest-rank p95/p99
and enforce candidate absolute and paired relative regression ceilings using overflow-safe integer
arithmetic. Emit aggregate durations and regression values only.

## Consequences

Collectors must control both process lifecycles and use equivalent immutable state, catalog size,
readiness semantics, cold/warm policy, generation-publication boundary, and concurrent load. Current
candidate-only smoke cannot be promoted or copied into reference fields. The release gate remains
HOLD until authorized paired runs and approved startup/reload SLOs exist.
