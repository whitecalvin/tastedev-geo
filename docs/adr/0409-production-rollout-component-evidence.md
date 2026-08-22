# ADR 0409: Production rollout evidence and component assembly

- Status: accepted
- Date: 2026-08-22

## Context

The legacy rollout evaluator could describe local shadow and canary checks, but it did not bind the
observations to an exact source, candidate and previous image, deployment environment, traffic
policy, or preserved state. It also could persist HOLD and FAIL reports, so it was unsuitable as
release evidence.

## Decision

Add a strict three-state production rollout contract. It binds shadow, canary, and automatic
rollback observations to the exact source and image identities, opaque deployment and traffic-policy
digests, and identical pre/post-rollback state digests. Regression is FAIL, missing observation is
HOLD, and only a complete PASS may be persisted with create-new semantics.

The clean-source component producer reruns the typed gate, snapshots and rechecks the input and PASS
report, and emits exactly `shadow`, `canary`, `automatic-rollback`, and `state-integrity`. Its
self-test proves generic-policy compatibility, independent-verifier input compatibility,
missing-check rejection, and overwrite rejection.

## Consequences

The checked-in template and synthetic self-test are not production evidence. Actual controlled
traffic observations, an automatic immutable rollback to the previous image, preserved state, and
component signing plus independent verification remain required.
