# ADR 0485: The core feature inventory owns every workspace crate and compatibility case

## Context

The repository had a machine-readable differential compatibility matrix but no separate canonical
feature inventory. Crate presence, an automated-live runner declaration, and completed release
evidence are different claims. Without an explicit mapping, a new crate or compatibility case could
exist outside status tracking, while a broad feature label could be mistaken for final verification.

## Decision

Add `docs/feature-inventory.json` for the `core-required` profile. Group the workspace into 17 stable
feature identifiers. Every Cargo workspace crate is owned by exactly one feature, and every current
differential compatibility case is referenced by at least one feature. Record source state and
release state separately. The initial source state is `present`, while every release state is `hold`
because the outstanding external gates prevent a stronger claim.

Add `tools/test-feature-inventory.ps1` to derive the crate set from `crates/*/Cargo.toml`, require
exact one-time ownership, validate stable identifiers and bounded states, and compare referenced
compatibility IDs with the complete matrix. Link the matrix back to the inventory and run the test in
the bounded pull-request fast job.

## Consequences

New crates and compatibility cases now fail the fast gate until deliberately classified. The
inventory is exhaustive for current source organization but does not prove runtime completeness,
GeoServer parity, OGC conformance, security, performance, endurance, or operational readiness.
Promoting any release state requires the same source-bound evidence demanded by
`RELEASE_READINESS.md`.
