# ADR 0416: Materialize OGC conformance case details

- Status: accepted
- Date: 2026-08-22

## Context

The initial OGC component artifacts retained internal case identifiers and selected external report
hash, size, suite, and runner values. They did not retain each internal case's service, version,
operation, runner, crate, and test contract or each external manifest report's complete service,
version, path, and suite record. Independent inspection therefore depended on detached matrix and
manifest files.

## Decision

Materialize the complete checked-in matrix record for every mapped internal case and the complete
accepted manifest record for every mapped external CITE case in the five service artifacts. Preserve
the matrix schema, profile, release-evidence marker, matrix digest, and manifest digest. Before
publication, compare every nested record exactly to the immutable matrix and manifest snapshots that
passed the combined conformance gate.

## Consequences

The signed component commits to the actual internal contracts and external report identities rather
than only identifiers and aggregate digests. Synthetic omission and exact-binding tests do not
replace actual WMS, WFS, WMTS, and WCS CITE reports or cryptographic signature verification.
