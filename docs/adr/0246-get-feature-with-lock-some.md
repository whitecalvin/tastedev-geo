# ADR 0246: GetFeatureWithLock supports a revalidated SOME subset

## Context

The WFS 2.0 locking profile already implemented `lockAction=ALL`, while `LockFeature` supported
both ALL and SOME. Rejecting SOME from `GetFeatureWithLock` left a visible compatibility gap and
forced a client to fail whenever any feature in a bounded query was already leased.

## Decision

The bounded XML POST parser accepts only `lockAction=ALL|SOME` and stores the action in the
execution plan. Capabilities advertises exactly those two values. After the initial query, the
backend acquisition result must be a duplicate-free, disjoint, complete partition of the candidate
keys. At least one key must be locked; an empty or malformed acquisition is cleaned up and rejected.

ALL still requires an empty not-locked subset. SOME reruns the same bounded query after acquisition,
requires every acquired key to remain in the current result, and serializes only current features
whose keys are held by the returned token. Conflicted and newly appearing keys are not returned.
If an acquired key disappears, revalidation or serialization fails, the whole new token is released
through the existing bounded cleanup path.

## Consequences

An authenticated client can obtain and consume a useful lease-protected subset without receiving an
unlocked feature in the GML response. Unit and HTTP tests hold one key under another owner and prove
that only the available key is returned while both owners retain their respective leases.

ADR 0247 adds bounded paging, projection, and sort to both action modes. The operation remains
single-query, GML 3.2 XML POST only. Joins, KVP, non-GML token encoding, non-cooperating writers,
insert phantoms, and live reference/PostGIS
differential evidence remain outside this increment.
