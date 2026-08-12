# ADR 0195: GeoPackage geometry type integrity

## Status

Accepted as partial core-profile compatibility.

## Context

GeoPackage discovery previously read the geometry column and SRS but ignored
`gpkg_geometry_columns.geometry_type_name`. A row whose WKB kind contradicted the
declared table geometry type could therefore be streamed as apparently valid data.

## Decision

- Discover and validate the eight GeoPackage base geometry type names: `GEOMETRY`,
  `POINT`, `LINESTRING`, `POLYGON`, `MULTIPOINT`, `MULTILINESTRING`, `MULTIPOLYGON`,
  and `GEOMETRYCOLLECTION`, case-insensitively.
- Reject unsupported extension geometry names during store activation with
  `InvalidSchema`; do not silently reinterpret them as generic geometry.
- Carry the declared type into the blocking row stream and validate every decoded WKB
  geometry before predicate evaluation or feature publication.
- A generic `GEOMETRY` declaration accepts every supported base geometry kind. A
  specific declaration accepts only its exact kind, including empty instances of that
  kind. Mismatch terminates the stream with the stable non-disclosing backend error.
- Keep the existing GeoPackage header version, flags, SRS, envelope, and bounded WKB
  checks unchanged.

## Consequences

Catalog activation rejects unsupported declared types, and corrupt mixed-kind rows can
no longer cross the datastore/WFS boundary. Tests cover all base names, unsupported
metadata, POINT-versus-POLYGON mismatch, generic GEOMETRY acceptance, and the existing
catalog-to-WFS read-only vertical. Z metadata enforcement and fail-closed M metadata
handling are specified separately in ADR 0196; extension geometries, M-bearing data,
and deployment-owned fixtures remain pending.
