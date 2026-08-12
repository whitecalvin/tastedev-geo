# ADR 0220: GeoPackage extension mechanism contract

## Status

Accepted.

## Context

The read-only adapter ignored `gpkg_extensions`. A malformed extension table, dangling table or
column reference, invalid reserved name, or reader-affecting scope could therefore coexist with a
published feature schema. GeoPackage 1.4 Requirements 58–64 define this table and its common row
contract independently of each registered extension's payload rules.

## Decision

- Continue to accept a core GeoPackage with no `gpkg_extensions` object.
- If the object exists, require an ordinary main-schema table with the five standard columns and
  `(table_name, column_name, extension_name)` UNIQUE definition.
- Detect duplicate logical keys explicitly because SQLite UNIQUE permits duplicate rows containing
  NULL key components.
- Read at most 1,024 rows in deterministic order. Require a table when a column is present, resolve
  table/view and column names case-insensitively as directed by the standard, and reject dangling
  references.
- Validate the case-sensitive `<author>_<extension_name>` ASCII grammar. For the reserved `gpkg`
  author, accept the GeoPackage 1.4 registered names, the OGC related-tables name, and exactly the
  seven registered uppercase `gpkg_geom_<gname>` values; reject unknown reserved names.
- Require a bounded, control-free URI or Annex/Extension-Title document reference and exact
  lowercase `read-write` or `write-only` scope.
- Treat an unimplemented `read-write` extension as reader-affecting. Fail activation when it is
  package-wide or targets a core metadata object or a table/column published through
  `gpkg_contents`. A `write-only` declaration can be ignored by this read-only adapter, and an
  unimplemented extension on an application object that is never read or published remains
  isolated.
- Never infer a custom attribute type from SQLite affinity. Even with a syntactically valid
  extension row, a non-core declared type requires an explicitly implemented reader codec and is
  rejected until that codec exists.
- This mechanism validation does not claim that an extension-specific table, trigger, encoding, or
  semantic contract is implemented.

## Verification

- A custom `read-write` extension on an isolated application table and a custom `write-only`
  extension on a published geometry column are accepted without changing read semantics.
- Package-wide and published table/column custom `read-write` declarations are rejected, as are
  both `read-write` and mislabeled `write-only` registrations for a custom declared attribute type
  that has no implemented codec.
- Real malformed containers reject column-without-table, missing table/column, invalid custom and
  reserved names, lowercase or unknown uppercase geometry template, empty/plain/control-bearing definition, invalid
  scope, and duplicate NULL logical keys.
- Direct definition tests reject a view, wrong type, nullable required column, and missing UNIQUE.
- Direct resource tests reject 1,025 rows and a 4,097-byte definition.
- GeoPackage tests pass 34 cases with one deployment fixture ignored; Shapefile semantics and the
  catalog-to-WFS GeoPackage vertical remain green; related Clippy runs pass with warnings denied.

## Consequences

Common extension declarations and reader compatibility are now fail-closed before feature
publication. Extension-specific
requirements for RTree triggers, schemas, metadata, CRS WKT, tiles, coverages, related tables, and
non-linear geometry remain separately unsupported or partially supported. A future supported
GeoPackage/OGC extension requires an explicit reserved-name registry update and compatibility test.
