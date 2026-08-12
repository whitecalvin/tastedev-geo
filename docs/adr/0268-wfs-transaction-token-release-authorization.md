# ADR 0268: Transaction lock-token release authorization scope

## Status

Accepted for the bounded WFS 2.0 transaction profile; live distributed evidence remains on hold.

## Decision

The bounded mutation envelope preserves `lockId` and `releaseAction` as internal request metadata
alongside canonical transaction type identities. It still does not parse property values, geometry,
or filters before authorization.

Any transaction carrying a lock token performs the ADR 0267 owner-bound, non-refreshing token lookup
before semantic parsing. Every transaction operation type must be present among the token's published
catalog layers. For `releaseAction=SOME`, authorization covers the mutation layers because only the
successfully mutated feature leases are released. For omitted or explicit `releaseAction=ALL`, the
authorization resource set is the union of mutation layers and every layer held by the token because
commit releases the entire token.

The union is deduplicated and subject to the common 256-resource fail-closed ceiling. Invalid or
repeated release actions, foreign tokens, unknown token types, and operation/token layer mismatches
fail before value, filter, datastore, or lease mutation.

## Consequences

- A policy change cannot let a roads-only grant release a lakes lease through a multi-layer token.
- `SOME` does not require grants for unaffected token layers and retains their leases.
- Owner validation now occurs before transaction semantic processing as well as at datastore commit.
- Unit authorization evidence proves `ALL` expands to roads+lakes and is denied by a roads-only
  policy, while `SOME` remains roads-only and allowed.
- Live multi-relation PostGIS and cross-process policy-reload evidence remain pending.
