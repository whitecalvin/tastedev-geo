# ADR 0541: WFS 2.0.2 attempt 24 HTTP 400 remediation

## Status

Accepted locally; Attempt 25 has not been authorized or executed.

## Context

Attempt 24 completed with 183 total / 181 pass / 2 fail / 0 skip. The two failures were
`GetFeatureWithLockTests#lockSomeFeatures` and `SpatialJoinTests#joinWithIntersects`, both reported
as HTTP 400 `OperationProcessingFailed` responses.

Read-only inspection of the preserved fixture showed that the ETS sampler's
`AggregateGeoFeature.f010` identity had been retired by an earlier versioning transition and was
no longer present in the current PostGIS relation. A bounded `GetFeatureWithLock` selection with
no current matches was incorrectly treated as an invalid query. The official test requires a
successful lock response for its first query before it can exercise `lockAction=SOME` over the
larger sampled set.

The spatial self-join was rejected before streaming because join preflight required the raw
datastore schema to be byte-for-byte equal to the public declared schema. Catalog bootstrap
intentionally projects declared attribute order and nullability while retaining the same native
names, data types, CRS and geometry identity, so exact equality rejected a valid public contract.

## Decision

- A bounded `GetFeatureWithLock` query with zero current matches returns an empty WFS 2.0 feature
  collection with an owner-bound, expiring and releasable lock token. Both the in-memory and
  PostGIS lock backends persist this zero-feature token; unsafe owner, duration and capacity
  checks remain unchanged.
- Join preflight compares the security-relevant public schema contract: canonical type identity,
  CRS, geometry attribute, and the presence and data type of every published attribute. Native
  extra attributes and declared nullability projection do not invalidate the join. Query
  validation still runs against the live datastore schemas and tuple output still validates
  against the public schemas.
- The exact official `PrimitiveGeoFeature` self-join request is retained as an isolated PostGIS
  integration regression. The empty lock response and PostGIS zero-feature token lifecycle are
  covered independently.

## Verification

- Focused empty `GetFeatureWithLock` and schema compatibility tests pass.
- The PostGIS lock backend temporary-table integration test passes, including zero-feature token
  creation and release.
- The exact Attempt 24 spatial self-join request succeeds against the preserved attempt-local
  PostGIS fixture without changing shared services.
- `cargo fmt --all --check`, workspace/all-target/all-feature Clippy with warnings denied, and
  workspace all-feature tests including doc tests pass.
- The WFS 2.0.2 execution-profile check and Attempt 25 official-launcher mutation-free self-test
  pass; the self-test reports that no runner was executed.

## Consequences

The two known HTTP 400 causes are closed by local regression evidence, but official zero-error
status is not inferred. A new source-bound optimized candidate, zero-state fixture and exactly one
official WFS 2.0 execution require separate Attempt 25 approval. Attempt 24 evidence and resources
remain preserved.
