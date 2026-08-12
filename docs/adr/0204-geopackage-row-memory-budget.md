# ADR 0204: GeoPackage row memory budget

## Status

Accepted as partial core-profile compatibility.

## Context

The per-scalar byte ceiling did not bound the sum of several valid scalars in one
feature. Schema discovery also collected every SQLite column before validating the
result, so a very wide table could create unbounded descriptor and per-row structural
work even when every individual value was small.

## Decision

- Read at most 1,025 column metadata records and reject a feature table with more than
  1,024 attributes before schema publication.
- Limit owned source data for one decoded feature to 12 MiB, including the public
  identifier, selected attribute names, and raw SQLite scalar payloads.
- Account the raw value length before converting TEXT, BLOB, or geometry bytes into an
  owned Rust value; use checked arithmetic and a stable non-disclosing backend error.
- Retain the independent 8 MiB scalar ceiling, geometry limits, predicate scan budget,
  output limit, cancellation, and bounded response channel.

## Consequences

No supported GeoPackage row can aggregate individually valid values into an unbounded
allocation, and schema width bounds the remaining per-attribute overhead. Tests cover
activation rejection at 1,025 attributes and a row whose two sub-ceiling values exceed
the aggregate budget, plus the catalog-to-WFS and cross-store regressions. Production
workload approval of the fixed core-profile ceilings and broader response memory
accounting remain release evidence, not completed compatibility.
