# ADR 0006: Geometry codecs and explicit CRS axis policy

- Status: accepted
- Date: 2026-08-07

## Context

Geometry input is untrusted and may be deeply nested, truncated, non-finite, or crafted to allocate excessive memory. OGC protocol versions also expose different coordinate orders for the same EPSG identifier, most visibly EPSG:4326.

## Decision

- The internal coordinate representation is always X/east-longitude, Y/north-latitude with optional Z. Protocol axis order is applied only at parse and serialization boundaries.
- Geometry covers point, line string, polygon, all corresponding multi-geometries, geometry collections, and empty forms. Polygon rings must contain at least four positions and be closed.
- Every codec shares byte, coordinate-count, and collection-depth limits. Non-finite coordinates, invalid dimensions, short lines, open rings, truncated binary input, and trailing binary data are rejected.
- GeoJSON, WKT/EWKT, standard WKB, ISO Z WKB, and PostGIS EWKB are supported. M and ZM dimensions are rejected explicitly until the internal ordinate model supports them.
- WMS before 1.3 and WFS 1.0 use legacy XY order. WMS 1.3+ and WFS 1.1+ use authority order. EPSG:4326 authority order is north/east; CRS:84 remains east/north.
- CRS aliases normalize EPSG short names, OGC EPSG URNs, OGC definition URLs, and CRS:84. The initial built-in transform profile supports bounded EPSG:4326/CRS:84 to and from EPSG:3857 while preserving Z.

## Consequences

- Axis swaps cannot leak into storage or geometry algorithms because they occur at protocol boundaries.
- Codecs reject mixed 2D/3D output rather than silently dropping or synthesizing ordinates.
- The complete EPSG registry, grid transformations, M ordinates, curves, surfaces, and vertical/compound CRS remain explicit follow-up capabilities.

## Verification

- `cargo clippy -p tastegeo-geometry -p tastegeo-crs --all-targets --all-features -- -D warnings`
- `cargo test -p tastegeo-geometry -p tastegeo-crs`

Tests cover structural invariants, resource limits, empty geometry, all collection families, GeoJSON, both WKB byte orders, ISO/EWKB Z and SRID, WKT/EWKT, axis policy, identifier aliases, transform domain errors, and 4326/3857 round trips.
