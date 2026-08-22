# ADR 0440: Authenticated request-detail evidence binding

## Status

Accepted.

## Context

The differential component's `same-identity` check previously contained source, image,
environment, fixture, runner, binary, matrix, and known-difference digests, but it did not
materialize the DIFF-015 identity/request contract or its observed execution case. The generic
`core-services` check retained only the complete matrix and per-case request counts. A valid
aggregate count could therefore be inspected without seeing which authenticated service/version
requests and structural decisions the same-identity claim covered.

## Decision

DIFF-015 carries a bounded machine-readable contract containing:

- the ordered reader and administrator identities;
- five ordered request profiles spanning WMS, WFS, WMTS, WCS, and REST;
- each service, operation, version, and structural-comparison flag; and
- aggregate request and structural-decision cardinalities.

The live runner validates its request manifest against that exact matrix contract before making a
network request and exposes a no-network `ValidateOnly` gate. The aggregate matrix validator invokes
that gate during validation.

The `same-identity` component artifact materializes the complete DIFF-015 contract, its exact
execution-case record, structural-decision count, and matrix execution digest. The component writer
reconstructs identity, service-set, uniqueness, request-count, structural-count, and execution-count
invariants before creating its output directory. Its self-test mutates the structural cardinality
and requires fail-closed rejection without an artifact.

## Consequences

A signed same-identity PASS can be independently inspected and cannot be reduced to an unqualified
aggregate count. The prior six-request live evidence and current local self-tests still do not form
release evidence. The expanded ten-request live run, component signature, and independent
verification remain required on one clean immutable source.
