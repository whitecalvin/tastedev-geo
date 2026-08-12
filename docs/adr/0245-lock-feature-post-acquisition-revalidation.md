# ADR 0245: LockFeature revalidates query IDs after acquisition

## Context

`LockFeature` queried each requested type and then acquired leases for the returned IDs. A
cooperating writer was prevented from overlapping acquisition by ADR 0243 mutation permits, but a
writer could complete between the candidate query and acquisition. A deleted or query-ineligible
feature could then appear as successfully locked even though the lease protected a stale key.

## Decision

All LockFeature queries use one shared bounded resolver that validates schema, query capabilities,
features, cross-query uniqueness, and the aggregate feature ceiling. After ALL or SOME acquisition,
the executor runs every query through the same resolver again. The complete candidate and verified
ID sets must match, independent of backend ordering.

Any changed ID set, revalidation error, cancellation, or resource-limit failure triggers bounded
whole-token cleanup and returns no partial LockFeatureResponse. This applies even to SOME: conflict
reporting is valid only for the same query result set used for acquisition. Existing serialization
failure behavior remains unchanged because no new state is created while serializing the response.

## Consequences

A cooperating writer that commits before acquisition can no longer leave a stale deleted or replaced
key in a successful LockFeature response. ALL and SOME mismatch tests prove cleanup by immediately
reacquiring the original key under another owner. The additional query is bounded but adds read load.

The datastore and lock backend remain separate resources. A non-cooperating external writer can
still change data after revalidation, and a later insert may create a query phantom outside the
locked ID set. Live multi-process PostGIS, reference differential, and external-writer evidence remain
required before WFS-004 is complete.
