# ADR 0522: WFS 2.0 CITE attempt 15

## Status

Accepted as a failed, preserved diagnostic observation. It is not release evidence.

## Context

Attempt 14 ended with 17 failures. ADR 0521 records source-level remediation for multi-geometry
BBOX handling, WFS-T intrinsic GML properties, lock-token exception semantics and live/history
lookup separation. A new explicit approval authorized exactly one optimized candidate build, one
zero-state fixture and one official WFS 2.0 execution. Failure required preservation without retry.

## Decision and execution

- Confirm absence of the attempt-15 root, official output, Compose container and volume before any
  mutation. Snapshot 187 native source files and bind the source tree, Cargo lock and optimized
  binary by SHA-256.
- Build the optimized candidate exactly once using the locked offline dependency graph.
- Create a fresh `tastegeo-wfs20-attempt15` PostGIS volume, 64-file data-directory copy, empty
  durable history and independent cache, state, log and result roots.
- Require fixture readiness, authenticated forwarding, zero-state lock migration and
  lock/history/PostGIS binding before invoking the digest-bound ETS 1.43 suite exactly once.
- Preserve all resources and evidence on failure. Do not retry or relax applicability.

## Result

Preflight passed. The official suite completed 183 assertions with 144 pass, 14 fail, zero
inherited failure and 25 skip. The failed groups are spatial filter 8, transactional WFS 2,
locking WFS 2 and feature versions 2. Relative to attempt 14, three failures closed: two
transactional assertions and one locking assertion.

The remaining observations are:

- default/non-specific BBOX returns empty collections for secondary geometry extents;
- Replace returns the application identifier rather than the supplied `gml:identifier`;
- GetFeatureWithLock ALL and ResourceId-shaped requests return HTTP 400
  `OperationProcessingFailed`;
- predecessor/successor boundary cases still reach the ETS without a result node and produce its
  null-child failure.

Source and binary digests remained unchanged after execution. Sanitized evidence contains no
configured secret-value occurrence.

## Consequences

Attempt 15 is `release_eligible=false`. Its candidate, container, volume, fixture, logs, EARL
report, summary and structured observation remain preserved. No automatic rerun,
applicability/component evidence update, GitHub workflow, signing or revision 4 execution was
performed. Any next official execution requires remediation and a new explicit exactly-once
approval.
