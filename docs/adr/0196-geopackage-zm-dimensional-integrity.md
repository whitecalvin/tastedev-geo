# ADR 0196: GeoPackage Z/M dimensional integrity

## Status

Accepted as partial core-profile compatibility.

## Context

GeoPackage geometry metadata declares whether Z and M ordinates are prohibited,
mandatory, or optional. The store previously ignored both declarations, so rows whose
WKB dimension contradicted the table contract could cross the public feature boundary.
The core geometry model preserves Z but has no M ordinate representation.

## Decision

- Read `z` and `m` from `gpkg_geometry_columns` during store activation.
- Accept only the standard Z values 0 (prohibited), 1 (mandatory), and 2 (optional).
  Reject any other value as `InvalidSchema`.
- Reject nonzero M metadata during activation. Silently dropping or reinterpreting an
  ordinate that the core model cannot represent is not allowed.
- Preserve the root WKB `OutputDimension` in `DecodedWkb`, independently of whether the
  geometry contains coordinates.
- Before predicate evaluation or publication, require 2D WKB for Z=0, 3D WKB for Z=1,
  and either dimension for Z=2. A mismatch terminates the stream with the stable,
  non-disclosing backend error.

## Consequences

Dimension checks now cover ordinary and empty geometries; a 3D empty point cannot be
mistaken for 2D merely because it has no coordinate. Unit and store tests cover all
valid and invalid Z metadata values, unsupported M metadata, 2D/3D row mismatch,
optional Z, and mandatory/prohibited 3D empty points. M-bearing data, extension
geometries, and deployment-owned fixtures remain outside the current verified profile.
