# ADR 0135: Release policy names every required fault scenario

## Context

A numeric minimum fault count could be satisfied with arbitrary or duplicated scenarios and did not
prove coverage of the project's required process, backend, network, cache, and durable-state failure
classes.

## Decision

Replace `minimum_fault_scenarios` with `required_fault_scenarios` in release evidence schema 2.
Every policy and evidence fault ID is unique, one to 64 characters, and restricted to ASCII
alphanumeric, dot, underscore, and hyphen. Evidence contains at most 1,000 fault rows. Invalid or
duplicate policy/evidence IDs are rejected.

Evaluate recovery/readiness/integrity/time regressions before completeness. When every observed fault
is healthy but any policy ID is absent, return HOLD with `required-fault-scenarios-not-observed`.
Only an observed superset of the explicit policy set can pass.

## Consequences

Repeated cache tests cannot substitute for an untested database or network interruption. The final
approved policy must explicitly list every required release scenario. Local smoke summaries remain
non-release evidence and cannot be promoted merely by assigning IDs; provenance, isolation, load,
and scenario-specific acceptance remain external assembly requirements.
