# ADR 0338: WMS layer-group and ImageMosaic compatibility

## Status

Accepted, superseding the SINGLE-mode publication assumption in ADR 0335.

## Context

The configured reference capture proves that NAMED groups hide their members at the root and publish them as nested layers, while SINGLE groups are flat named requestable layers. GeoServer also advertises one synthetic `default-style-{group}` style per group. Two configured GeoTIFF resources and one ImageMosaic resource were absent from the earlier active Rust catalog because `file:data/...` was normalized before testing the literal data subdirectory and ImageMosaic was unsupported.

## Decision

- Resolve the literal confined `file:` path before the legacy stripped-data fallback.
- Import GeoTIFF and ImageMosaic coverage stores only when canonical sources remain below the read-only data directory.
- Represent ImageMosaic by its confined tile directory and open at most 256 sorted non-symlink TIFF tiles.
- Require every tile to share CRS, band schema and pixel resolution; aggregate its envelope and route intersecting window queries with checked output chunk offsets.
- Hash bounded sorted tile names and contents for cache revision calculation.
- Publish NAMED members only below their group, publish SINGLE as a flat group layer, expose one synthetic default group style, and accept that style in bounded map expansion.

## Evidence

- Catalog, GeoTIFF and WMS focused suites pass; the mosaic regression composes two adjacent tiles and verifies chunk offsets.
- Related all-target/all-feature Clippy with warnings denied passes.
- Configured data-dir diagnostics activate 10/10 stores, 24/24 resources and layers, 4/4 groups, including 5/5 raster stores, with no store assembly issue.
- The candidate and captured reference WMS 1.3 documents have identical cardinalities for Layer 29, Style 50, Name 79, Title 80, geographic bounds 29 and BoundingBox 57.

## Remaining limits

Heterogeneous/recursive mosaics, optimized overlap policy, live image differentials and broader inherited CRS/metadata body parity remain partial. The configured reference endpoint and PostGIS relation were unreachable at the final recheck, so external gates remain HOLD.
