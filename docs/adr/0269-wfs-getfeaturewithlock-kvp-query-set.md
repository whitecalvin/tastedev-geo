# ADR 0269: GetFeatureWithLock KVP query-set alignment

## Status

Accepted for bounded one-type WFS 2.0 KVP query groups; live reference evidence remains on hold.

## Decision

`GetFeatureWithLock` KVP reuses the source-derived `GetFeature` query-set alignment contract:
`TYPENAMES=(a)(b)` or bounded repeated internal values create 1..32 ordered one-type queries. A
single query-level property/filter/sort/SRS value is replicated, parenthesized values align by
position, missing trailing values remain absent, and excess values fail closed. Multi-type groups
remain joins and are rejected.

The planner changes only the trusted operation identity to reuse common selection planning, then
binds every resulting type through the `GetFeatureWithLock` catalog and authorization context. Root
`STARTINDEX` and `COUNT` remain one global page across query-order results. Every planned query has
local paging cleared before the existing multi-query snapshot, atomic ALL/SOME acquisition, and
post-acquisition revalidation executor runs.

Output remains GML 3.2 with one root lock identifier. Passive `resolve=none` and the fixed
`GetFeatureById` stored query are accepted. Custom stored queries, joins, active resolve,
`resultType=hits`, and non-GML lock-token encodings remain rejected.

## Consequences

- KVP and XML multi-query lock requests share paging, duplicate-key, aggregate scan, acquisition,
  revalidation, and serialization invariants.
- Canonical authorization expands all bounded group types before handler or lease work.
- Unit evidence covers two catalog types with aligned projection/sort and global paging.
- Authenticated HTTP evidence covers two filtered groups, two returned features, one token, owner
  authorization for both keys, and explicit token cleanup.
- Live GeoServer differential and cross-type routed PostGIS evidence remain pending.
