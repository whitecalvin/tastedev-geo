# ADR 0219: GeoPackage all-contents row integrity

## Status

Accepted.

## Context

The adapter validated `last_change`, table existence, and SRS consistency only while discovering
feature rows. Malformed `tiles`, `attributes`, or implementer-defined `gpkg_contents` rows could
therefore coexist with published feature schemas. GeoPackage 1.4 Requirements 14–16 apply the
content-object, DATETIME, and SRS-reference rules to every contents row, not only features.

## Decision

- Before feature metadata discovery, read at most 1,024 `gpkg_contents` rows in deterministic table
  name order.
- Require every row to name an existing ordinary table or view in the main schema.
- Require every `last_change` value to use the existing strict UTC-millisecond GeoPackage DATETIME
  validator.
- If `srs_id` is non-null, require a matching `gpkg_spatial_ref_sys` row even when SQLite foreign-key
  enforcement was disabled while the file was produced.
- Require exact lowercase spelling for the three core content types `features`, `tiles`, and
  `attributes`.
- Bound table-name and data-type metadata to non-empty, control-free UTF-8 values of at most 256
  bytes. Continue to accept implementer-defined data types and views; their extension declaration is
  a separate compatibility boundary.

## Verification

- A standards-shaped feature container remains accepted when valid attributes-table and
  implementer-defined view contents are added.
- Separate real SQLite containers reject a missing content object, invalid non-feature timestamp,
  dangling non-feature SRS, mixed-case core type, and empty data type before feature publication.
- The exact 1,025-row overflow, 257-byte data type, and control-character data type are rejected.
- GeoPackage tests pass 32 cases with one deployment fixture ignored; Shapefile semantic tests pass
  seven cases; the catalog-to-WFS GeoPackage vertical passes.
- Related all-target/all-feature Clippy runs pass with warnings denied.

## Consequences

A malformed ignored content row now prevents activation of the entire container, preserving a
single fail-closed integrity boundary. Full `gpkg_extensions` definition/value validation, mapping
implementer-defined content types to declarations, tile/attributes serving, and deployment-owned
container evidence remain pending.
