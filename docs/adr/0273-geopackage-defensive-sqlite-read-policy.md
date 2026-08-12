# ADR 0273: GeoPackage defensive SQLite read policy

## Status

Accepted for the read-only core profile.

## Context

The adapter opened GeoPackage files with the SQLite read-only flag, but left connection-level
schema trust and write policy at library defaults. A deployment-provided database is an untrusted
schema boundary even when the filesystem handle itself is read-only.

## Decision

- Keep the operating-system SQLite handle read-only and URI interpretation disabled.
- Immediately set `query_only=ON` so SQL writes remain prohibited at the connection policy layer.
- Set `trusted_schema=OFF` before inspecting user tables or views so schema objects cannot rely on
  application-defined unsafe functions or virtual-table behavior being trusted implicitly.
- Enable `foreign_keys=ON` for consistent connection semantics. Existing explicit metadata and
  reference validation remains authoritative and is not replaced by this setting.
- If any defensive PRAGMA cannot be applied, fail opening with the stable non-disclosing backend
  error instead of continuing with weaker policy.
- Before metadata discovery, run full SQLite `integrity_check(1)` and `foreign_key_check`. An
  integrity diagnostic other than exact `ok`, or any foreign-key violation, invalidates the
  container.
- Bound both checks with a connection progress handler invoked every 1,000 VM instructions. Abort
  after 50,000 callbacks (approximately 50 million instructions) or five seconds, whichever comes
  first, and remove the handler on every result path. An interrupted or failed check is a stable
  backend failure rather than an unverified successful activation.

## Verification

An actual standards-shaped fixture reports query-only enabled, trusted-schema disabled and foreign
keys enabled on the opened adapter connection; a CREATE TABLE attempt fails. The same fixture
passes both integrity checks, a zero-callback budget interrupts fail-closed, and an injected orphan
SRS reference is rejected. All 61 GeoPackage tests retain 60 passes with only the deployment-owned
fixture ignored, and all-target/all-feature Clippy passes with warnings denied.

## Consequences

Read-only operation now has file-handle, SQLite connection and bounded whole-file integrity
enforcement. Deployment approval of the fixed instruction/deadline ceiling, deployment-owned
fixture evidence and live reference comparison remain separate gates.
