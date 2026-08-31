# ADR 0521: WFS 2.0 attempt 14 failure remediation

## Status

Implemented and locally verified. Official CITE confirmation remains pending attempt 15.

## Context

The preserved attempt-14 result contains 17 failures: spatial filter 8, transactional WFS 4,
locking WFS 3 and feature versions 2. The failed observation and its fixture remain immutable; a
new official run requires separate exactly-once approval.

## Decision

- Lower a BBOX without a `ValueReference` to an OR over every Geometry/Geography attribute. Permit
  BBOX, spatial and distance predicates on any declared spatial attribute rather than only the
  schema's preferred/default geometry.
- Preserve materialized `gml:description` and `gml:name` values in Insert/Replace parsing while
  continuing to ignore non-materialized GML metadata.
- Treat a mutation of an actively locked feature without `lockId` as
  `MissingParameterValue(LOCKID)` in both in-memory and PostGIS lock backends.
- Let durable history answer explicit `fes:ResourceId` filters, version navigation and immutable
  revision RID lookups. Keep the fixed `GetFeatureById` stored query on the live-feature path when
  it addresses a mutable root RID, so a deleted feature cannot be resurrected from retained
  history.
- Add focused regressions for multi-geometry non-specific BBOX, GML intrinsic replacement,
  immutable/root history classification and missing lock identifiers.

## Verification and consequence

Focused datastore, filter, WFS and server lifecycle tests pass. Full workspace formatting, Clippy,
all-feature tests and doc tests pass and are recorded in `IMPLEMENTATION_STATUS.md`. These
source-level results do
not replace an official CITE observation: attempt 14 remains failed and attempt 15 has not been
built, created or run. No applicability/component evidence, signing, GitHub workflow or revision 4
action is authorized by this decision.
