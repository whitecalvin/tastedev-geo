# ADR 0214: GeoPackage core metadata definition contract

## Status

Accepted as partial core-profile compatibility.

## Context

The adapter proved that required metadata names were ordinary main-schema tables but
did not verify their definitions. Synthetic fixtures also used abbreviated tables
that omitted normative columns, defaults, unique keys, and foreign keys. A malformed
container could therefore reach feature discovery when it happened to expose the few
columns used by the query.

GeoPackage 1.4 Annex C defines the base SQL for `gpkg_spatial_ref_sys`,
`gpkg_contents`, and `gpkg_geometry_columns`. Its abstract tests compare required
column names, types, nullability, defaults, primary, unique, and foreign keys while
allowing different column order, additional extension columns, and unrelated check
constraints.

## Decision

- Validate all required base columns through bounded `PRAGMA table_info`, including
  declared type, explicit nullability, primary-key position, and the normative
  `description` and `last_change` defaults.
- Compare SQL defaults without changing quoted literal case; normalize only
  insignificant outside-literal whitespace and SQL function-name case.
- Require the `gpkg_contents.identifier` and
  `gpkg_geometry_columns.table_name` unique keys.
- Require the normative contents-to-SRS and geometry-to-contents/SRS foreign keys
  with default `NO ACTION`/`NONE` behavior.
- Require the GeoPackage core SRS records `-1`, `0`, and `4326`, including the
  prescribed NONE/undefined and EPSG authority semantics.
- Permit additional columns so declared extensions such as CRS WKT can be evaluated
  independently; cap core metadata introspection at 64 columns per table.
- Replace every local GeoPackage fixture used by the adapter, cross-store semantics,
  and catalog-to-WFS vertical with the normative base definitions and required SRS
  records.

## Consequences

An abbreviated or constraint-free table can no longer impersonate GeoPackage core
metadata. Regression cases cover missing/wrong columns, nullability, primary and
unique keys, both defaults, all foreign-key paths, quoted default case, and missing
or corrupted required SRS records. Extension declaration validation, all non-feature
contents data rules, CRS definition syntax, and deployment-owned container evidence
remain partial.

Normative source: <https://www.geopackage.org/spec140/#gpkg_sql92_table_definitions>
