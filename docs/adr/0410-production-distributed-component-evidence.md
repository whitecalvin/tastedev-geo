# ADR 0410: Production distributed component assembly

- Status: accepted
- Date: 2026-08-22

## Context

The production distributed gate already distinguishes regression, missing observation, and PASS,
but no clean-source producer mapped its PASS report to the fixed five-check `distributed-runtime`
component policy.

## Decision

Add a PASS-only producer that reruns the schema-2 gate from the original bounded input, requires the
exact source and candidate image, validates deployment, identity, edge, previous-image and positive
cardinality bindings, and rechecks input/report/source stability. It emits exactly
`node-independence`, `identity-edge`, `shared-state`, `failure-partition`, and
`automatic-rollback`, with distinct evidence bytes and create-new output semantics.

## Consequences

Synthetic self-tests prove fixed-policy and independent-verifier input compatibility,
missing-check rejection, and overwrite rejection. They do not satisfy `DIST-001`. Actual production
observations, signing, and independent verification remain mandatory.
