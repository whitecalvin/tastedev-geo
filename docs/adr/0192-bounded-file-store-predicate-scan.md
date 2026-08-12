# ADR 0192: bounded file-store predicate scan

## Status

Accepted as partial core-profile compatibility.

## Context

GeoPackage spatial and distance predicates that SQLite cannot push down are evaluated
against decoded features. The previous SQL plan fetched only the requested output
count plus offset, so early non-matches could hide valid later matches and return an
incorrect successful response. Shapefile fallback evaluated correctly but could build
and scan an unbounded list of record indexes.

## Decision

- Add `max_scan_features` to the shared `QueryContext`, independently from the output
  feature limit. Its default is 100 times the output bound, capped at one million but
  never lower than `max_features`; callers can set a stricter explicit value.
- Add a distinct `ScanLimitExceeded` store error. A store must fail closed when it
  cannot establish the requested result within the scan budget.
- For GeoPackage fallback, remove the request-count SQL pre-limit and fetch at most
  `max_scan_features + 1`. Stop successfully as soon as an explicit output count is
  satisfied; the extra row proves an exhausted scan budget when more evaluation is
  required.
- For Shapefile, iterate the record range directly instead of materializing every
  index, stop after an explicit result count, and enforce the same scan budget during
  predicate evaluation.
- For an RTree-pruned Shapefile query, retain only the smallest
  `max_scan_features + 1` record indexes in a bounded max-heap. This preserves file
  order and one-record over-budget detection without materializing every match.
- Preserve cancellation checks and bounded output channels in both stores.

## Consequences

File-store fallback no longer reports incomplete success merely because matching
features occur after early non-matches, and both unindexed scans and spatial candidate
storage have explicit common resource ceilings. RTree traversal time remains bounded
by request cancellation rather than candidate count, and deployment-specific scan
tuning remains pending; `STORE-002` remains partial.
