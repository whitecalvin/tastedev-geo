# ADR 0225: GeoPackage tile metadata contract

## Status

Accepted.

## Context

The adapter validated generic `tiles` contents rows but did not connect them to the core tile
matrix metadata. A malformed or incomplete tile pyramid could therefore coexist with a published
feature schema. GeoPackage 1.4 Requirements 38–53, 144, and 147 define the matrix-set and
per-zoom metadata contracts.

## Decision

- Require `gpkg_tile_matrix_set` and `gpkg_tile_matrix` together whenever either object exists,
  and require both whenever a lowercase `tiles` contents row exists.
- Require both objects to be ordinary main-schema tables with exactly the standard columns,
  declared types, nullability, composite keys, and foreign keys.
- Require exactly one finite, ordered matrix-set bounding box for every tiles contents row, with
  matching non-null SRS metadata and no orphan matrix set.
- Read matrix rows in deterministic table/zoom order and fail closed above 10,000 rows. Require
  non-negative zoom, positive 32-bit dimensions and finite positive pixel sizes.
- Require each matrix width and height to reproduce the exact matrix-set extent within the shared
  floating representation tolerance, and require pixel sizes not to increase as zoom increases.
- Require each tile table/view to expose exactly an INTEGER key followed by the standard
  zoom/column/row INTEGER and tile-data BLOB columns. Tables require a rowid-alias key and non-null
  data columns; views require key-like declared metadata.
- Validate at most 100,000 tile rows per pyramid without copying payloads. Require a unique matrix
  coordinate, an existing zoom, in-range non-negative column/row, SQLite BLOB storage, and a
  non-empty payload no larger than 16 MiB.
- Decode PNG and JPEG frames under a 64 MiB allocation/output ceiling and require decoded width
  and height to equal the tile-matrix dimensions. PNG validation includes chunk CRC/deflate work;
  JPEG validation uses the existing locked `zune-jpeg` decoder and rejects trailing data.
- Require every `gpkg_webp` declaration to target an exact tiles table `tile_data` column with
  `read-write` scope. Accept WebP only for such a table and validate bounded RIFF length, chunk
  framing, one image bitstream, matching VP8/VP8L/VP8X dimensions, and a full codec decode under
  the same 64 MiB output ceiling.
- For every pyramid containing tile rows, require both pixel sizes to decrease by exactly a factor
  of two between adjacent metadata zoom levels by default. Permit other intervals only when an
  exact table-level `gpkg_zoom_other`/`tile_data`/`read-write` declaration exists.

## Verification

- A standards-shaped empty tile pyramid with two valid zoom metadata rows is accepted alongside
  the vector fixture.
- Partial objects, definition/type/nullability/foreign-key drift, extra columns, missing/orphan
  references, SRS mismatch, invalid bounds, negative zoom, zero dimensions, non-positive pixel
  sizes, extent mismatch, and increasing resolution are rejected.
- Tile schema drift, missing zoom, out-of-range coordinates, duplicate positions, non-BLOB/empty
  payloads, and a 16 MiB-plus-one payload are rejected before feature publication.
- Generated 256x256 PNG and JPEG payloads and a registered fully decoded WebP payload are accepted;
  truncated PNG, dimension-drift JPEG/WebP, unregistered WebP, and malformed WebP targets/scopes
  are rejected.
- A default factor-two pyramid and a registered factor-four pyramid are accepted; the same
  irregular interval without registration and malformed zoom-other targets/scopes are rejected.
- A real five-column tile view with a unique INTEGER key-like first column and valid PNG row is
  accepted; duplicate, TEXT, and NULL view keys are rejected using valid payloads and coordinates.
- A real 10,001-row matrix metadata set is rejected at the deterministic ceiling.
- GeoPackage tests pass 50 cases with one deployment fixture ignored; Shapefile semantics and the
  catalog-to-WFS GeoPackage vertical remain green; related Clippy runs pass with warnings denied.

## Consequences

Core tile metadata and coordinate corruption now prevents feature publication without modifying
the source. PNG, JPEG, and registered WebP frames use bounded full decoding. Deployment-owned
fixtures and live reference differentials remain separate work.
