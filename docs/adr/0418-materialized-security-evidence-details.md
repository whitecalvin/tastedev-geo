# ADR 0418: Materialize security evidence details

- Status: accepted
- Date: 2026-08-22

## Context

The initial security component retained automated case identifiers, aggregate fuzz tree digests, and
digests of the production distributed and independent native/FFI reports. It did not retain the 52
attack-matrix case contracts, the bounded fuzz file inventories, or the external report records that
resolved DIST-001 and FFI-001. Independent inspection therefore depended on detached inputs.

## Decision

Materialize the complete sorted attack matrix and supply-chain case subset, both hosted fuzz file
inventories with portable relative paths, sizes, and digests, and the complete already strict-validated
distributed and native/FFI PASS reports in their fixed artifacts. Before publication, compare every
nested projection exactly to the immutable matrix, directory snapshots, and report snapshots accepted
by the release matrix.

## Consequences

The signed security component commits to individual attack contracts and external evidence content,
not merely case IDs and dangling digests. Raw runner output, endpoint values, credentials, and tokens
remain excluded. Synthetic tests do not replace real hosted fuzz, production distributed observation,
independent native/FFI audit, signing, or independent verification.
