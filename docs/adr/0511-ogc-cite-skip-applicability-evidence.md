# ADR 0511: OGC CITE skip applicability evidence

## Status

Accepted on 2026-08-28 for the active `native-windows-v1` profile.

## Context

The seven-suite aggregate passed with zero direct, inherited, not-tested, warning or
best-practice failures. WFS 2.0 reported 522 skipped assertions and WMTS 1.0 reported 17. The
fixed totals prevented silent cardinality drift, but a total alone did not prove why assertions
were skipped or whether a newly skipped required group had been substituted for an approved
conditional profile.

## Decision

- Keep official CITE skip values as skip; never relabel them as pass or remove them from totals.
- Bind the WFS 2.0 group accounting and WMTS skipped-test categories to a versioned applicability
  policy for `native-windows-v1`.
- Generate a separate evidence document only when the candidate-set manifest, native binary
  digest, suite totals, WFS group sequence and WMTS prerequisite-skip categories all reconcile.
- Fail closed when any applicable group loses a pass, any skip moves to a different group, or an
  unrecognized skip appears.
- Keep the applicability document `release_eligible=false` until it is incorporated into the
  independently signed external OGC component.

## Current disposition

- WFS 2.0 applicable coverage includes preconditions, application schemas, Simple WFS, the
  qualified Basic WFS subset and response paging. Deferred optional profiles include temporal and
  spatial filters, spatial joins, transactional/locking WFS, stored-query management and feature
  versioning. Basic WFS also contains 163 suite-controlled conditional branches.
- WMTS 1.0 has thirteen conditional GetCapabilities options and four sample-dimension GetTile
  branches outside the active profile.

## Consequences

The local gate now distinguishes an approved optional-profile skip from an unexplained regression.
Achieving literal zero skip is a separate product-profile expansion: it requires implementing and
advertising every conditional WFS and WMTS profile, rebuilding the candidate, changing the policy
through failure-first tests and rerunning all seven official suites. No acceptance threshold was
weakened by this decision.
