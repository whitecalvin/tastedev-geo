# ADR 0396: Match the reference GetFeatureWithLock stored-query boundary

## Status

Accepted

## Context

The WFS implementation accepted the fixed WFS 2.0 `GetFeatureById` stored query
inside `GetFeatureWithLock` and returned a lock-bearing feature collection. Source
inspection had left uncertainty about whether the reference instead returned a bare
feature, which could not transport a recoverable lock identifier.

A live bounded probe used one existing feature identity without changing the
reference catalog. Both KVP and XML POST requests returned HTTP 400 with
`InvalidParameterValue` located at `STOREDQUERY_ID`, and neither request created a
lock. Ordinary `GetFeature` with the same fixed stored query remains supported.

## Decision

`GetFeatureWithLock` rejects every stored-query form before datastore access or
lease acquisition. KVP and XML use the same stable OGC error meaning as the live
reference. Query and ResourceId forms retain the existing bounded lock workflow.

The standalone environment security profiles explicitly grant WFS write access to
the administrator role so the supported transaction and lock operations are
reachable. Reader identities remain denied.

## Consequences

DIFF-009 is an automated two-case live differential instead of an approval-pending
known difference. No compatibility waiver is required and failed stored-query
requests cannot leave an unknown lease. Custom stored queries and active resolve
remain outside the implemented profile.
