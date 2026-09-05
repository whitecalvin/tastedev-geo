# ADR 0011: Temporal and spatial filter semantics

- Status: Accepted
- Scope: core filter profile for `P2-06`

## Decision

Date literals use the ISO `YYYY-MM-DD` calendar form. Date-time literals accept RFC 3339 values
with an offset and ISO local date-times. Offset-bearing values compare on the UTC timeline; local
values use UTC as the deterministic fallback timezone. Invalid calendar and clock values are
rejected before datastore execution.

The core non-BBOX spatial profile contains `Intersects`, `Disjoint`, `Within`, and `Contains`.
In-memory evaluation uses two-dimensional DE-9IM topology, not envelope overlap. Empty geometries
are disjoint from non-empty geometries and do not satisfy the other relations. Both operands must
have the feature type CRS; implicit reprojection is rejected.

PostGIS lowers temporal values to typed `date`/`timestamptz` comparisons and binds WKB geometry and
SRID separately. GeoPackage uses `date`/`julianday` for temporal pushdown and bounded common
evaluator fallback for topology. Shapefile uses the same bounded evaluator fallback.

## Security and limits

- Runtime values are never interpolated into SQL.
- WKT/GML geometry parsing uses byte, coordinate, and nesting limits.
- CRS mismatch and malformed geometry are stable invalid-query errors.
- Unsupported spatial operations such as distance predicates remain explicit unsupported errors.

## Known limits

GML parsing in this profile covers two-dimensional Point, LineString, and Polygon with `pos` or
`posList`. Curves, surfaces, distance predicates, reprojection during filtering, and advanced FES
functions remain outside this completed slice.
