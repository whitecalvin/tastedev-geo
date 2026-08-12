# ADR 0116: Resource boundary compatibility is evidence-scoped

## Context

Live replay exposed service-specific behavior that generic numeric validation did not preserve.
GeoServer treats negative WFS paging values as absent, uses WMS-specific size and memory exception
codes, and returns WCS 2.0 axis and scale errors with HTTP 404. WMTS matrix level validation also
depends on layer-specific tile bounds that are not represented by the candidate's global matrix
model.

## Decision

Preserve the observed WMS, WFS, and WCS semantics with typed regression tests. Maintain a live
seven-request corpus covering zero and excessive WMS dimensions, negative WFS count/start index,
WMTS row range, WCS zero scale, and duplicate subset axes. Require exact status, base media type,
and OGC exception or XML semantic parity before this corpus passes.

Keep WMTS layer matrix upper-bound behavior in a separate pending manifest. Do not weaken the
exception comparator or synthesize a layer-specific range without a catalog model and reference
contract. Cancellation, disconnect, concurrency, and slow-client behavior also remain a distinct
pending gate.

## Consequences

The seven-request resource-boundary runner is reproducible release-readiness evidence, but it does
not complete the overall resource or differential gate. A later change must model per-layer WMTS
matrix bounds and add transport-level cancellation evidence without altering these passing fixtures.
