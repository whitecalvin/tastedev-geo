# ADR 0247: GetFeatureWithLock applies bounded query shaping before leasing

## Context

The first `GetFeatureWithLock` profile accepted a filter but rejected paging, projection, and sort
semantics already supported by the common vector-store contract. Clients therefore could not lock
the exact deterministic page they intended to consume.

## Decision

The authorized WFS 2.0 XML POST parser accepts bounded root `count` and `startIndex`, query-level
`PropertyName` or `ValueReference` projection, and one bounded `SortBy` containing unique schema
properties with A/ASC or D/DESC order. `count` is clamped to the configured feature ceiling;
zero, malformed, duplicate, unknown, or over-structured values fail closed. The pre-authorization
envelope recognizes only the two new root names and still leaves all query semantics uninterpreted
until write authorization succeeds.

The same shaped datastore query runs before and after lease acquisition. Projection produces a
projected validation schema, so neither validation nor GML serialization reintroduces omitted
attributes. The response prefix is computed from the already paged result rather than subtracting
`startIndex` a second time. Thus the returned `lockId`, `numberReturned`, features, and properties
all describe exactly the revalidated page whose raw IDs were leased.

## Consequences

Parser tests cover clamping, paging, projection, sort, and invalid shapes. Unit and authenticated
HTTP tests prove that an ordered second feature is the only returned and leased ID and that omitted
properties do not reappear. Capabilities truthfully publishes `count` and `startIndex` support.

ADR 0248 extends the shaped page to bounded multi-query aggregation. The profile remains GML 3.2
XML POST. Joins, stored queries, resolve semantics, KVP, alternative output formats,
non-cooperating writers, insert phantoms, and
live reference/PostGIS evidence remain pending.
