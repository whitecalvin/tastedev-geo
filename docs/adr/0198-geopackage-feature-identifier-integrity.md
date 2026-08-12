# ADR 0198: GeoPackage feature identifier integrity

## Status

Accepted as partial core-profile compatibility.

## Context

The adapter previously accepted feature tables without the required integer primary
key and used SQLite's implicit `rowid` for public feature IDs, ResourceId filtering,
and RTree joins. That made a SQLite implementation detail part of the public OGC
identity contract and allowed non-conforming tables to activate.

## Decision

- During schema discovery, require exactly one primary-key column whose declared type
  is `INTEGER`, as required by the core GeoPackage feature-table profile.
- Reject missing, non-integer, and composite primary keys with `InvalidSchema` before
  store activation.
- Preserve the discovered identifier column per feature type and use its quoted name
  for the selected public feature ID, ResourceId predicate, and RTree `id` join.
- Continue exposing the identifier column as a normal typed schema attribute; it is
  not silently hidden or synthesized.
- Keep every runtime ResourceId value parameterized and parsed as a bounded signed
  integer.

## Consequences

Public feature identity now derives from validated container metadata rather than an
implicit row identifier. Tests cover all rejected primary-key shapes, quoted SQL
planning, ordinary ID lookup, cross-store projected semantics, and the catalog-to-WFS
read-only vertical. Deployment-owned containers and broader GeoPackage extension
identifier rules remain outside the verified profile.
