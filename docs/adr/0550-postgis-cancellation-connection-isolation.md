# ADR 0550: PostGIS cancellation connection isolation

## Status

Accepted on 2026-08-31.

## Context

The preserved Attempt 27 PostGIS integration fixture exposed an intermittent recovery failure. A
feature stream returned `Cancelled`, an immediate equality query could succeed, and a following
bbox query could then fail with the stable `Backend` error. The generated bbox SQL succeeded when
executed independently, excluding query planning and spatial predicate semantics.

`tokio-postgres` documents `CancelRequest` as inherently racy: PostgreSQL identifies the backend,
not an individual query. Sending cancellation to a shared backend after one query has completed can
therefore affect the next query. Returning the cancellation error before consuming `RowStream` to
termination made that race wider, but draining alone could not make later reuse of the same backend
safe.

## Decision

- Ordinary `PostgisStore` and `PostgisCatalogStore` reads and joins use a dedicated, policy-bound
  database connection per request. Schema discovery remains on the long-lived metadata connection.
- The selected TLS/explicit-cleartext policy must match the immutable connection profile, and the
  statement timeout is applied to every dedicated read connection.
- After cancellation or feature-limit enforcement, feature and join streams wait for the cancel
  operation and drain the `RowStream` to terminal state before returning the stable error.
- A stream dropped before completion transfers cancellation and draining to a bounded background
  task. It cannot expose its disposable backend to a later request.
- Query cancellation while `query_raw` is still being established also waits for the pending query
  result and drains any returned stream.
- Transaction-scoped reads continue to use their transaction backend. PostgreSQL cancellation may
  abort that transaction; callers must roll it back rather than reuse it as a healthy transaction.

## Verification

- The existing read-only integration regression now performs four cancel-and-recover cycles and
  requires the connection to remain responsive before equality, bbox and spatial queries.
- All six `store-postgis` live integration tests pass against the preserved Attempt 27 fixture.
- The `lock-postgis` expiry/refresh/release integration test passes.
- Server integration tests for named-relation assembly, WFS GetFeatureWithLock and spatial
  self-join pass against the same isolated fixture.
- `cargo fmt --all --check`, workspace all-target/all-feature Clippy with warnings denied,
  workspace all-feature tests, documentation tests and `git diff --check` pass.
- The feature inventory gate passes 17 groups and 28 crates, all ten automated OGC cases pass, and
  all 91 automated security cases pass. The remaining OGC/external security HOLD rows are release
  evidence and not local product failures.
- WFS 2.0 data-dir import passes against the preserved Attempt 27 fixture. The broader composite
  bootstrap test correctly requires the ordinary authoritative GeoServer data directory and passes
  against that configured read-only fixture; its first run against the WFS-only fixture was an
  incompatible-fixture diagnostic, not a product failure.

No CITE attempt, GitHub workflow, signing, deployment or revision 4 run is authorized by this ADR.
