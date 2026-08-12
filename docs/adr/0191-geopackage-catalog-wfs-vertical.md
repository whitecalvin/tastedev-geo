# ADR 0191: GeoPackage catalog-to-WFS vertical evidence

## Status

Accepted as partial core-profile compatibility.

## Context

The GeoPackage adapter had unit coverage for schema discovery, parameterized filters,
RTree BBOX, projection, paging, streaming, cancellation, and geometry decoding. It
did not prove that a file-backed catalog store survives active-catalog pruning and
reaches the public WFS HTTP path with protocol axis-order handling.

## Decision

- Build an isolated standards-shaped GeoPackage containing spatial reference,
  contents, geometry-column, feature, and RTree metadata.
- Route the container through `assemble_vector_stores`, active catalog validation,
  the combined routed store, WFS schema publication, HTTP dispatch, and bounded
  GeoJSON serialization.
- Preserve an allowlisted `.gpkg` or `.shp` file URL as the exact canonical catalog
  source instead of collapsing it to its parent directory. Directory endpoints remain
  supported for legacy states, while an exact source cannot be confused by sibling
  containers.
- Verify a WFS 2.0 request combining EPSG:4326 authority-order BBOX, parameterized CQL
  comparison, descending sort, and count limiting.
- Validate every streamed GeoPackage binary header: magic, version, reserved/extended
  flags, endian-specific SRS ID, envelope indicator, and body bounds. The header SRS
  must equal `gpkg_geometry_columns.srs_id`; standard empty geometries are accepted
  only without an envelope and still require a decodable empty WKB body.
- Place an invalid sibling `.gpkg` beside the selected source, compare exact selected
  attributes and coordinates, and verify the selected file's length and modification
  time are unchanged with no WAL or shared-memory sidecar.
- Keep the source container isolated and generated during the test; do not commit
  binary fixtures or depend on deployment paths.

## Consequences

GeoPackage now has reproducible catalog-to-public-WFS execution evidence in addition
to adapter unit tests, and a row cannot silently override its declared CRS through its
binary header. Deployment-owned GeoPackage compatibility, broader geometry types and
metadata, live reference differential, and write transactions remain pending, so
`STORE-002` and `WFS-003` remain partial.
