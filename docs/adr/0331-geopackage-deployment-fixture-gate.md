# ADR 0331: GeoPackage deployment fixture gate

## Status

Accepted with a reproducible local deployment fixture.

## Context

The complete GeoPackage suite kept one integration case ignored because it required an existing
container. The checked-out GeoServer release data already contains a real deployment GeoPackage,
but no gate selected it, identified it, or ran the ignored read-only contract.

## Decision

- Resolve an explicit `GEOPACKAGE_FIXTURE` first, then a release-data fixture below the configured
  GeoServer source, then the equivalent repository-owned source location.
- Never print the selected path. Emit only a SHA-256 content identity and fixed gate result.
- Run the exact ignored integration case with Cargo output captured so environment-derived paths do
  not enter logs.
- Require read-only container/header/integrity, core table, required SRS, contents, extension,
  attributes, tiles, CRS WKT, RTree, schema, metadata, feature-reference, schema-discovery, and
  bounded feature-stream validation.
- Include the fixture gate in Phase 0 even when external environment probes are skipped. Missing or
  invalid fixture evidence fails closed.

## Verification

The GeoServer release-data container passes the exact ignored integration case: one passed, zero
failed. The standalone gate records the digest identity without disclosing its path. The complete
Phase 0 gate remains the regression boundary.

## Consequences

The local GeoPackage deployment-fixture HOLD is resolved with reproducible content-addressed
evidence. It does not establish arbitrary customer-container compatibility, live GeoServer
differential parity, external PostGIS availability, or hosted/container execution evidence.
