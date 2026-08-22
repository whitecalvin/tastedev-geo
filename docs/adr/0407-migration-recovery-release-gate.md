# ADR 0407: Migration, backup, restore, and rollback release gate

- Status: accepted
- Date: 2026-08-22

## Context

The fixed release-component policy requires five migration/recovery checks, but local rehearsal
scripts deliberately mark their output as release-ineligible and no typed production intake existed.

## Decision

Introduce a deny-unknown-fields schema bound to the exact source, image, source data-dir inventory,
migration plan, backup policy, and recovery environment. Migration, backup, restore, and rollback
must share a positive item cardinality, preserve integrity, and have zero errors. Migration uses an
isolated target and read-only source. Restore and rollback meet RTO; data loss meets RPO. Regression
is FAIL, missing observation is HOLD, and only PASS is durably persisted without overwrite.

## Consequences

Local rehearsals remain preflight and cannot become production evidence. The HOLD-safe template
must be replaced by retained production measurements, then mapped into the fixed five-check signed
component before final acceptance.

The component producer re-evaluates the original typed input instead of trusting a detached report,
requires an exact clean source, snapshots and rechecks the input and generated PASS report, and maps
them to `data-dir-migration`, `backup`, `restore`, `rollback`, and `rto-rpo`. Its synthetic self-test
proves generic-policy and independent-verifier compatibility, missing-check rejection, and
create-new output behavior; it does not create production evidence or a signature.
