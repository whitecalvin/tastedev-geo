# ADR 0206: GeoPackage feature-table storage contract

## Status

Accepted as partial core-profile compatibility.

## Context

OGC GeoPackage requirements 29 through 31 require an INTEGER primary key that is a
SQLite rowid alias, exactly one geometry column, and a declared geometry SQL type equal
to the corresponding uppercase `geometry_type_name`. Discovery previously accepted an
INTEGER primary key backed by a separate index, a `WITHOUT ROWID` table, lowercase
metadata, or an unrelated declared geometry type. Such a schema could activate and fail
later during identifier or geometry streaming.

## Decision

- Require a main-schema SQLite table with rowid storage, not a view or `WITHOUT ROWID`
  table.
- Reject a primary-key backing index; together with the single exact INTEGER primary
  key check, this proves the supported key is the rowid alias rather than the historical
  `INTEGER PRIMARY KEY DESC` exception.
- Require the geometry metadata type to be uppercase and the feature-table geometry
  column's trimmed declared SQL type to match it exactly.
- Keep base geometry kind, SRS, Z/M, binary header, envelope, and row-value checks as
  independent activation or streaming boundaries.

## Consequences

Malformed identifier storage and geometry declarations fail before schema publication.
Synthetic fixtures now declare `POINT` instead of the non-conforming `BLOB`; tests cover
BLOB/type mismatch, lowercase metadata, descending indexed primary keys, `WITHOUT
ROWID`, generic `GEOMETRY`, concrete `POINT`, cross-store semantics, and catalog-to-WFS.
Feature views, extension geometry types, broader core-table DDL constraints, and
deployment-owned container compatibility remain outside the verified core profile.
