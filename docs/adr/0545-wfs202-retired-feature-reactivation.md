# ADR 0545: WFS 2.0.2 retired feature reactivation

## Status

Accepted on 2026-08-31.

## Context

Official Attempt 26 reported one failure in
`VersioningTests#updatedVersionHasSupersededPredecessor`. The update selected the mutable root
identity of a feature whose latest durable history record was `Retired`. The live datastore no
longer contained that feature, so the ordinary update affected zero rows. The transaction response
then exposed the stale version 1 result and could not provide the required `previousRid`.

## Decision

- An update may reactivate history only when its filter is one explicit root `ResourceId`, the live
  selection is empty, and the latest durable record for that same type and identity is `Retired`.
- Restore the retired snapshot into the current datastore inside the existing transaction, apply
  the requested values, and require exactly one inserted identity. Any mismatch fails closed and
  rolls back the transaction.
- Commit one version mutation that changes the retired predecessor to `Superseded` and appends a
  new `Valid` version. The appended result is version 2 (or the next bounded version), has an
  immutable revision identifier and sets `previousRid` to its predecessor.
- Do not reactivate wildcard, property, spatial or other multi-feature update selections. Ordinary
  live updates must affect exactly the number of features captured for versioning before history is
  changed.
- Persist the lifecycle transition through the existing atomic durable-history boundary so it
  survives process restart.

## Verification

- The HTTP regression deletes a feature and then updates its explicit root `ResourceId`; it asserts
  one updated feature, a version-2 identifier, `previousRid`, `LAST=Valid` and the changed property.
- The durable unit regression performs `Insert -> Delete -> explicit update`, reopens the history
  file, and asserts a two-record `Superseded -> Valid` chain with `previousRid` and the updated
  value.
- The focused server regression, all 103 WFS tests, formatting and diff checks pass.
- Workspace all-feature tests, documentation tests and warnings-denied Clippy had already passed
  for the same implementation before the final durability-only regression was added.

Attempt 27 candidate, fixture and official suite were not created, built or executed. Attempt 26
resources and evidence remain preserved. GitHub workflows, signing and revision 4 were not run.
