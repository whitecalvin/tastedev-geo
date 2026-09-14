# ADR 0547: WFS 2.0.2 retired fixture reuse lifecycle

## Status

Accepted for local implementation and regression verification. Official Attempt 28 has not been
created or executed.

## Context

Attempt 27 completed with 183 tests, 180 passes, 3 failures and no skips. The three failures were
not independent protocol defects. The official ETS cleanup path restores deleted fixtures by
placing features of several published types in one `wfs:Insert`. The transaction parser required
every child in an Insert element to share one type, rejected the cleanup request, and left
`PrimitiveGeoFeature.f015` and `AggregateGeoFeature.f005` retired. Later Delete, Replace and
stored-query Lock tests then observed the missing live fixtures.

## Decision

- A bounded `wfs:Insert` may contain multiple published feature types. The parser canonicalizes
  each type, groups features by canonical type while preserving first-encounter order, and submits
  all groups as operations in the same datastore transaction.
- Expanded groups count toward the transaction operation limit. A mixed-type Insert cannot bypass
  request bounds.
- Insert version results are bound to the exact canonical type and IDs returned for that group;
  IDs from one type are never projected into another type's version result.
- Replace may reactivate a retired root only when the request identifies exactly one explicit
  `ResourceId` and durable history proves that its latest state is Retired. The replacement and
  version transition occur in the same transaction and retain predecessor linkage.
- Lock and stored-query evaluation continue to use the live datastore. Retired history is not
  exposed as a lockable feature. The ETS cleanup Insert must first restore the live fixture.
- Ambiguous filters, absent durable history and unexpected mutation cardinality fail closed.

## Verification

- A test-first mixed-type Insert regression reproduced the original `InvalidQuery` result before
  the parser correction and passes afterward.
- Parser regressions cover mixed feature grouping and the expanded operation bound.
- Version-result regression uses the same physical ID in two feature types and proves that exactly
  one correctly typed result is emitted for each group.
- The HTTP lifecycle regression performs Delete, retired-root Replace, Delete, cleanup Insert and
  stored-query Lock, and verifies the expected mutation cardinalities, predecessor linkage and
  restored lock result.
- `cargo test -p tastegeo-wfs --all-features` passes 105 tests.
- Workspace formatting, all-target/all-feature Clippy with warnings denied, workspace all-feature
  tests and documentation tests pass.

Attempt 27 resources and evidence remain preserved. Attempt 28 candidate, fixture and official
suite were not created, built or executed. GitHub workflows, signing and revision 4 were not
executed.
