# ADR 0212: WKB nested dimension integrity

## Status

Accepted as partial core-profile compatibility.

## Context

The shared WKB reader preserved only the root output dimension. Nested members of a
multi-geometry or geometry collection were decoded using their own type word, but a
different nested declaration was not reported. A GeoPackage row could therefore
declare a two-dimensional root and carry a three-dimensional nested member while the
adapter validated only the root against `gpkg_geometry_columns.z`. Empty nested
geometries made coordinate-only validation insufficient.

## Decision

- Record the first geometry type word's declared output dimension as the root
  dimension and compare every nested type word against it.
- Reject any root/nested declaration mismatch with the stable
  `DimensionMismatch` geometry error, including empty nested members.
- After decoding, verify that all materialized coordinates match the preserved root
  dimension before topology validation and publication.
- Apply the rule in the shared standard WKB/ISO Z WKB/EWKB decoder so PostGIS and
  file-store callers receive the same deterministic geometry model boundary.

## Consequences

Mixed dimension declarations can no longer bypass GeoPackage Z metadata by hiding a
different dimension in a nested member. Unit tests cover both 2D-root/3D-child and
3D-root/empty-2D-child declarations, and an actual generic GeoPackage geometry row
proves fail-closed behavior before publication. M-bearing WKB, extension geometry
types, and deployment-owned payload compatibility remain partial.
