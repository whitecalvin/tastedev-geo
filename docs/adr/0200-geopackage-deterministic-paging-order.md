# ADR 0200: GeoPackage deterministic paging order

## Status

Accepted as partial core-profile compatibility.

## Context

GeoPackage queries without an explicit sort emitted no SQL `ORDER BY`, and explicitly
sorted queries had no stable tie-breaker. Paging and bounded fallback scans could
therefore change order with SQLite query plans, indexes, or equal sort values.

## Decision

- Order queries without a client sort by the validated feature identifier ascending.
- Append that identifier ascending as the final tie-breaker for an explicit sort unless
  the client already sorts by the identifier.
- Quote the discovered identifier and keep all limit/offset values parameterized.
- Apply the same ordering to ordinary, decoded-geometry fallback, and BBOX scans.

## Consequences

Repeated paging and scan-budget decisions have a stable container-defined order.
Tests cover generated ResourceId SQL, no-sort ordering, and equal client-sort values
whose second page is resolved by feature ID. Live reference ordering differences and
deployment-owned query-plan performance remain subject to differential validation.
