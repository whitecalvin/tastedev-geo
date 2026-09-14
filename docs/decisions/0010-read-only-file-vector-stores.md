# ADR 0010: Read-only GeoPackage and Shapefile vector stores

- Status: accepted
- Date: 2026-08-07

## Context

The core profile needs portable file-backed vector sources without allowing request-controlled path traversal, unbounded decoding, silent capability degradation, or writes to existing GeoServer data.

## Decision

- GeoPackage files are canonical regular `.gpkg` files opened with SQLite read-only flags. The standard `GPKG` application identifier is mandatory.
- GeoPackage feature schemas come from `gpkg_contents`, `gpkg_geometry_columns`, and table metadata. Geometry blobs are stripped of their bounded GeoPackage header and decoded by the shared WKB codec.
- GeoPackage projection, typed predicates, sorting, paging, and optional RTree BBOX operations use validated quoted identifiers and SQLite bind parameters. BBOX capability is advertised only when every exposed feature table has its standard RTree table.
- Shapefiles are opened only beneath an explicitly configured canonical root. `.dbf` and `.prj` sidecars must resolve as regular files in the same directory.
- The initial Shapefile profile maps DBF types and 2D point, multipoint, polyline, and polygon records. Unsupported M/Z/multipatch records return an explicit error.
- Both adapters are read-only and deliver features through a capacity-eight channel from blocking file decoders. Cancellation, receiver closure, paging, and feature-limit termination bound work and memory.
- Backend errors disclose neither paths nor file contents.

## Consequences

- Existing files are never modified, and traversal outside the configured root is rejected before decoding.
- GeoPackage pushdown is broader than Shapefile capability; callers must negotiate per adapter.
- Full PRJ/WKT CRS coverage, Shapefile M/Z/multipatch, and write transactions remain compatibility gaps.

## Verification

- `cargo clippy -p tastegeo-store-geopackage -p tastegeo-store-shapefile --all-targets --all-features -- -D warnings`
- `cargo test -p tastegeo-store-geopackage -p tastegeo-store-shapefile`
- Existing GeoPackage integration with its path supplied only through the test process and never printed
- Existing GeoServer `states` Shapefile fixture read without modification
- Workspace format, clippy, test, and Phase 0 regression gates
