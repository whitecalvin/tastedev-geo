# ADR 0271: GetFeatureWithLock fixed stored query

## Status

Accepted for the WFS 2.0 standard `GetFeatureById` stored query only.

## Decision

`GetFeatureWithLock` KVP accepts the current and deprecated identifiers of the fixed
`GetFeatureById` query with exactly one bounded, qualified `ID`. It reuses the GetFeature parser to
lower that identifier to a normalized `ResourceId`, then runs the existing atomic lease,
revalidation, and GML-token response path.

Before authorization, a type-less stored-query or `RESOURCEID` request resolves its identifier to
the canonical published catalog type. This prevents a request without `TYPENAMES` from bypassing a
layer-specific write grant.

Arbitrary/custom stored queries, repeated IDs, competing selection forms, and non-GML output remain
rejected. The same fixed query is supported by the bounded XML profile under ADR 0272.

## Consequences

- Planner tests prove canonical type binding and exact ResourceId lowering.
- Authenticated HTTP evidence proves only the selected feature is returned and leased under one
  owner-bound token, followed by explicit cleanup.
- Mutable/custom query lifecycle and live reference differential remain pending.
