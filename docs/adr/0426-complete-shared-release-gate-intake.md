# ADR 0426: Complete shared release gate intake

- Status: accepted
- Date: 2026-08-22

## Context

The aggregate release-evidence, acceptance-binding, and local rollout gates already rejected an
initially empty, oversized, or non-regular input. Their duplicated readers still called unbounded
`read_to_end` after the initial metadata check, so a concurrently growing file could force memory
use beyond the declared 128 MiB or 1 MiB ceiling before the final length mismatch was rejected.

## Decision

Retain each gate's existing wrapper, size ceiling, tests, persistence behavior, and exit codes, but
delegate its input read to the shared bounded evidence reader from ADR 0425. Add a source-wiring
regression that requires exactly one shared-reader call in each of the three production paths and
forbids their former direct `read_to_end`. Register this contract as `SUPPLY-023`.

## Consequences

All eight typed, aggregate, acceptance, and local-rollout evidence CLIs now share the ceiling-plus-
one read limit and final handle/path checks. Existing focused tests continue to validate each CLI's
schema and output semantics. This code-only boundary does not create external measurements,
signatures, a workflow run, or revision 4 endurance evidence.
