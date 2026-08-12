# ADR 0213: GeoPackage core metadata object boundary

## Status

Accepted as partial core-profile compatibility.

## Context

Discovery queried the three required GeoPackage metadata names without first proving
that they were ordinary tables in the main database. A view or virtual/shadow object
with compatible projected columns could therefore stand in for a required core table
and activate a non-conforming catalog.

## Decision

- Resolve `gpkg_spatial_ref_sys`, `gpkg_contents`, and `gpkg_geometry_columns`
  through `pragma_table_list` in the main schema before discovery.
- Require every object to exist with SQLite object type `table`.
- Treat missing, view, virtual, shadow, or unreadable metadata objects as activation
  `InvalidSchema` rather than publishing a partial catalog.
- Keep column, key, uniqueness, foreign-reference, and feature-table validation as
  independent subsequent boundaries.

## Consequences

Required metadata cannot be synthesized through a view or extension-backed virtual
object. Tests replace each required table with an identically shaped view and prove
deterministic activation rejection. Exact core-table column, nullability, key,
unique, check, and foreign-key equivalence and deployment-owned containers remain
partial compatibility.
