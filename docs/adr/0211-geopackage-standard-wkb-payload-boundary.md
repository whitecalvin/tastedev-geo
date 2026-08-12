# ADR 0211: GeoPackage standard WKB payload boundary

## Status

Accepted as partial core-profile compatibility.

## Context

The shared geometry decoder intentionally accepts standard WKB, ISO Z WKB, and
PostGIS EWKB. GeoPackage requirement 19 places a standard WKB geometry after its own
binary header. The adapter ignored the decoder's embedded SRID, so EWKB could be
accepted when its duplicated SRID matched the GeoPackage header; nested EWKB use was
not observable in the decoded result.

## Decision

- Add an `ewkb` provenance flag to `DecodedWkb` that is set when any root or nested
  geometry type word uses EWKB flags.
- Preserve EWKB decoding for PostGIS and other callers.
- Reject a GeoPackage row if decoded payload provenance is EWKB or contains an embedded
  SRID, independently of header SRS equality.
- Continue accepting standard two-dimensional WKB and ISO Z WKB subject to existing
  geometry metadata and dimension checks.

## Consequences

GeoPackage cannot smuggle a second CRS or PostGIS-specific type encoding behind a
valid header. Geometry EWKB round-trip, matching-SRID malicious GeoPackage row,
standard fixtures, cross-store behavior, and catalog-to-WFS are covered. M-bearing
standard WKB, extension geometry types, and deployment-owned payload compatibility
remain partial.
