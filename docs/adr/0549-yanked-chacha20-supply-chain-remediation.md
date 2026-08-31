# ADR 0549: yanked ChaCha20 supply-chain remediation

## Status

Accepted on 2026-08-31.

## Context

The local functional/security audit passed the feature inventory and all ten automated OGC cases,
then failed at security case `SUPPLY-001`. `cargo deny check` identified one denied yanked package:
`chacha20` 0.10.1. The dependency was transitive through `rand`, `postgres-protocol` and
`tokio-postgres`, so it affected the PostGIS transport and locking dependency closure even though
no direct workspace manifest selected it.

## Decision

- Keep the existing dependency graph and update only the locked `chacha20` patch release from
  0.10.1 to the compatible, non-yanked 0.10.2 release.
- Do not weaken the `deny.toml` policy or add an advisory/yanked exception.
- Treat `cargo deny check` as the test-first reproduction and require the complete security matrix
  plus all Rust verification gates after the lock-file update.

## Verification

- `cargo deny check` reports advisories, bans, licenses and sources as acceptable.
- The security attack matrix passes all 91 automated cases. `FUZZ-002`, `DIST-001` and `FFI-001`
  remain explicitly pending external/hosted observations and are not product-test failures.
- `cargo fmt --all --check`, all-target/all-feature workspace Clippy with warnings denied, workspace
  all-feature tests, documentation tests and `git diff --check` pass.

This change does not execute a GitHub workflow, signing, deployment or revision 4.
