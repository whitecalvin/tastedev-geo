# ADR 0221: GeoPackage CRS WKT extension contract

## Status

Accepted.

## Context

The read-only adapter validated the common `gpkg_extensions` mechanism but did not bind the
registered `gpkg_crs_wkt` declaration to its additional spatial-reference column or validate the
stored modern definitions. A container could therefore advertise the extension with a missing or
drifted column, or publish feature schemas backed by malformed CRS text. GeoPackage 1.4
Requirements 115–117 and 145 define the declaration, column, and special-row behavior.

## Decision

- Treat the extension as optional. The `definition_12_063` column and exactly one
  `gpkg_crs_wkt` declaration must appear together.
- Require the declaration to target `gpkg_spatial_ref_sys.definition_12_063` with exact
  `read-write` scope and require a non-null `TEXT` column. Accept either no default, as in the
  current base table definition, or the historical exact `'undefined'` default for compatible
  existing containers.
- Read spatial-reference rows in deterministic order and fail closed above 10,000 rows.
- Require the modern definition of the undefined Cartesian and geographic SRS rows (`-1` and `0`)
  to be exactly `undefined`. For other rows, prefer a non-undefined modern definition; when it is
  undefined, require a usable legacy definition.
- Bound each WKT value to 64 KiB and nesting to 64 levels. Validate a recognized WKT1/WKT2 CRS
  root, a quoted root name, balanced homogeneous brackets, quoted-text escaping, controls,
  semicolons, and trailing payload before catalog publication.
- This parser establishes a bounded structural interchange boundary. It does not claim semantic
  CRS equivalence, authority resolution, transformation correctness, or support for arbitrary
  custom and undefined SRS behavior.

## Verification

- Real in-memory GeoPackage metadata accepts a correctly declared modern definition and the
  legacy fallback rule.
- Missing, duplicate, or wrongly targeted declarations; type, nullability, and default drift;
  malformed WKT; invalid undefined rows; and 10,001-or-more spatial-reference rows are rejected.
- Parser regressions reject mixed or excessive nesting, control text, unbalanced syntax, invalid
  root/name, semicolon payload, and trailing data while accepting representative WKT1 and WKT2.
- GeoPackage tests pass 36 cases with one deployment fixture ignored; Shapefile semantics and the
  catalog-to-WFS GeoPackage vertical remain green; related Clippy runs pass with warnings denied.

## Consequences

Declared CRS WKT metadata is now checked before feature publication without writing the source
container. Deployment-owned fixtures, full WKT semantic equivalence, custom/undefined SRS
transformation, and live reference differentials remain release-gate work.
