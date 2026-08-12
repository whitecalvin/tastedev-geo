# ADR 0320: Filter XML local-attribute collisions

## Status

Accepted as a parser security invariant.

## Context

The shared Filter XML tree intentionally stores attribute local names so protocol code can handle
standard prefixed and unprefixed spellings uniformly. Before this change, two attributes from
different namespaces with the same local name overwrote each other in the map. A request such as a
legacy `FeatureId` containing both `fid` and `x:fid` therefore had an order-dependent meaning.

## Decision

- Reject an XML element as syntax-invalid when insertion of a normalized attribute local name finds
  an existing entry.
- Apply the invariant while constructing the bounded tree, before identity, comparison, distance,
  CRS, geometry, or temporal semantics are evaluated.
- Keep exact wire spelling validation at the operator layer; this invariant only prevents ambiguous
  normalized representations and does not claim full namespace/version validation.

## Verification

The filter regression supplies `fid` and a foreign `x:fid` on one FeatureId and verifies rejection,
while the complete 20-test parser/evaluator suite remains green. An authenticated WFS 1.1 HTTP GET
regression verifies that the ambiguous filter returns a bounded client error before separately
proving that the valid single-attribute identity selects the expected row. Related all-target and
all-feature Clippy checks pass with warnings denied.

## Consequences

No downstream filter operation can observe an attribute chosen by namespace declaration or source
order after local-name normalization. Full FES/OGC/GML namespace and version enforcement remains a
separate compatibility task.
