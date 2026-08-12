# ADR 0311: GeoPackage WKT1 geodetic, projected and compound CRS roots

## Status

Accepted for GeoPackage legacy CRS definition activation.

## Context

The remaining WKT1 `GEOGCS`, `GEOCCS`, `PROJCS` and `COMPD_CS` roots were allowlisted while their
children were validated independently. An incomplete root could therefore omit required coordinate
reference system structure even though every child that happened to be present was well formed.

## Decision

- Bound each of the four legacy root families to 256 occurrences per document.
- Require `GEOGCS` and `GEOCCS` to contain a quoted name, geodetic datum, prime meridian and legacy
  unit in order. Axis declarations are absent or complete groups of two and three respectively,
  followed by at most one authority.
- Require `PROJCS` to contain one complete `GEOGCS`, one projection, at most 256 ordered parameters,
  a legacy unit, absent or exactly two axes, and at most one final authority.
- Require `COMPD_CS` to contain exactly two complete non-compound WKT1 CRS components and at most one
  final authority. Recursive or extra components fail closed.
- Keep child-production tests independent of complete-root validation. Legacy fixtures used by
  activation and built-in EPSG semantic tests now contain the required prime meridian and root
  structure instead of weakening the grammar.

## Verification

Positive tests cover geographic, geocentric, projected and projected-plus-vertical compound roots.
Negative tests cover missing or reordered required children, partial axis groups, missing projected
base, one/three/nested compound components and the 257-root ceiling. The GeoPackage suite passes 102
tests with one external deployment fixture ignored.

## Consequences

Every accepted WKT1 and WKT2 CRS root now has a complete bounded structural production. WKT2
compound-component combinations are subsequently constrained by ADR 0313. Deeper axis-direction
combinations, registry-backed independence and method-specific operation equivalence remain
separately classified compatibility work.
