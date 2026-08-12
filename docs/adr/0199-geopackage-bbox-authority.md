# ADR 0199: GeoPackage BBOX authority

## Status

Accepted as partial core-profile compatibility.

## Context

GeoPackage BBOX queries previously treated the optional RTree table as authoritative
pruning data. A missing index disabled BBOX entirely, while stale or corrupt bounds
could silently omit matching features and return an apparently successful incomplete
response. Row-level geometry validation cannot detect a row that the index never
selects.

## Decision

- Advertise BBOX for validated GeoPackage feature tables independently of optional
  RTree presence.
- Evaluate top-level and predicate BBOX operations against each decoded geometry using
  the common typed predicate evaluator.
- Combine a top-level BBOX with any existing predicate using logical AND before local
  evaluation, preserving public query semantics.
- Do not use RTree results as an authoritative exclusion mechanism in the verified
  correctness profile. Fetch candidates in deterministic identifier order through the
  existing bounded fallback path.
- Apply `QueryContext.max_scan_features` independently of the requested output limit;
  return `ScanLimitExceeded` when the complete result cannot be established inside the
  budget.

## Consequences

Missing or stale RTree data can no longer cause a successful false-negative BBOX
response. Tests prove identical decoded-geometry results with stale and absent indexes
and a terminal scan-limit error when the matching row is beyond the budget. This
correctness-first path may scan more rows; a future optimization may use a validated
index as a hint only after it can prove completeness and bound verification cost.
