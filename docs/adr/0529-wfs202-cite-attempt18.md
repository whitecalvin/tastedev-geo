# ADR 0529: WFS 2.0.2 CITE attempt 18 failure preservation

## Status

Attempt 18 executed exactly once and failed. It was not retried.

## Observation

The source-bound optimized candidate was built once, the zero-state fixture was started once, and
authenticated WFS 2.0.2 readiness plus lock/history/PostGIS preflight passed. The official ETS 1.43
suite then ran once using the digest-bound v3 artifact and returned 183 total, 164 passed, 18 failed
and one skipped assertion.

Source snapshot, Cargo.lock, binary and injected harness bytes remained unchanged. The fixture,
PostGIS container and volume, official reports and sanitized logs are preserved.

## Diagnosis

The official log repeatedly reports application feature fragments containing `xsi:nil="true"`
without a feature-local `xmlns:xsi` declaration. The collection root has the declaration, but ETS
extracts and later serializes individual application features; the inherited declaration is then
lost. Parsing those detached fixtures fails before or during dependent stored-query, nil-filter,
join and mutation operations. The observed group failures are simple 2, basic 4, spatial join 1,
transactional 8, locking 1 and feature versions 2.

The remaining skip is independent: the runner still materialized the official input URL with
`VERSION=2.0.0` from the fixed suite policy. Consequently ETS set its internal version to 2.0.0 and
skipped `LockFeatureTests#lockFeatureWithLockIdAndQuery`, even though the isolated candidate itself
passed WFS 2.0.2 readiness and the v3 class was injected.

## Consequences

No applicability or component evidence is promoted. A future attempt requires both feature-local
XSI namespace serialization and runner input-version binding to 2.0.2, complete Rust/static
verification, a new source-bound candidate, and separate exactly-once approval. Attempt 18 must
remain preserved and must never be reused.
