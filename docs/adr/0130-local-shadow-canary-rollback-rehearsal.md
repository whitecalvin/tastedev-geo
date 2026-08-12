# ADR 0130: Rollout rehearsal switches only a process-local route

## Context

The rollout evaluator was fail-closed and unit tested, but no live rehearsal connected safe reads,
stage advancement, a candidate failure, a rollback decision, and post-rollback verification.
Changing an operator load balancer or deployment is outside an unapproved local test boundary.

## Decision

Start two owned candidates as the stable and canary targets with the same immutable binary,
read-only source data, and common public online-resource metadata. At shadow and canary stages,
issue only WMS, WFS, WMTS, and WCS capabilities GET requests, compare status, base media type, and
body bytes, and require `rollout-gate` to advance with zero allowed mismatch or candidate errors.

Stop the owned canary to inject a candidate fault, submit the observed error to the same gate, and
require its rollback exit and reason. Apply that decision only to a process-local active-target
variable, selecting the still-ready stable process, then repeat all safe reads and require exact
integrity. Evidence contains only categorical observations, reports, counts, and booleans; it omits
URLs, headers, bodies, credentials, and connection data and sets `release_evidence: false`.

## Consequences

The decision-to-action wiring and post-rollback safe-read verification are executable locally. This
does not prove comparison against the Java reference, real traffic mirroring, identity propagation,
hold duration, workspace routing, load-balancer or orchestrator mutation, immutable image digest and
state pairing, multi-instance drain, production monitoring, or automatic rollback under real load.
