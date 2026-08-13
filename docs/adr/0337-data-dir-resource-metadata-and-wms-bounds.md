# ADR 0337: data_dir resource metadata and WMS bounds

## Status

Accepted

## Context

The active catalog previously retained resource identity and declared CRS but discarded bounded GeoServer feature-type and coverage metadata. Live WMS 1.3 comparison therefore matched the layer hierarchy while omitting titles, abstracts, keywords, geographic extents, native extents, and the `CRS:84` bounding-box profile.

## Decision

- Import title, optional abstract, at most 64 keywords, native bounds, and geographic bounds from each supported resource document.
- Reject DTDs, entity declarations, unknown general references, partial bounds, non-finite or unordered coordinates, excessive nesting, and oversized fields before snapshot publication.
- Keep metadata in a resource-keyed catalog map and prune it with inactive resources.
- Publish metadata in WMS layer schema order with XML escaping.
- For WMS 1.3, publish both `EX_GeographicBoundingBox` and its `CRS:84` `BoundingBox`; retain `LatLonBoundingBox` for WMS 1.1.1.
- Publish native bounding boxes using the catalog-declared CRS when available and aggregate a named group's native bounds only when every member has the same CRS and complete native bounds.

## Consequences

The configured data_dir imports metadata for all 22 active resources. Live reference/candidate WMS 1.3 counts now match for 29 geographic extents and 57 `BoundingBox` elements, including 29 `CRS:84` entries. Exact body parity remains on hold because two reference coverage layers and three layer groups are outside the active core catalog, the complete CRS registry and style metadata are not yet represented, and seven baseline bodies still differ.

