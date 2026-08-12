# ADR 0316: GeoPackage WKT1 axis-direction semantics

## Status

Accepted for GeoPackage legacy CRS definition activation.

## Context

The legacy CRS root validator checked AXIS cardinality but reused the WKT2 axis production. This
rejected the OGC 01-009 `other` direction while accepting later directions and suffixes that do not
belong to WKT1. It also allowed two latitude-like or two longitude-like axes in geographic and
projected roots.

## Decision

- Parse every AXIS below a WKT1 root as exactly a quoted non-empty name and one of the seven OGC
  01-009 directions: north, east, south, west, up, down or other.
- If GEOGCS or PROJCS declares axes, require exactly one north-or-south and one east-or-west axis in
  either order. Omitted axes retain the legacy implied east/north compatibility behavior.
- If GEOCCS declares axes, require other for X, east-or-west for Y and north-or-south for Z, in that
  sequence, matching the legacy geocentric model.
- Retain the VERT_CS up/down constraint and allow LOCAL_CS any one legacy direction.
- Keep WKT1 and WKT2 parsing context separate so `other` does not become a valid WKT2 direction and
  WKT2-only directions, meridians, order, units or identifiers do not enter legacy AXIS values.

## Verification

Focused tests accept geographic/projected opposite orientations and both handed geocentric variants,
and reject duplicate direction families, vertical projected axes, wrong geocentric sequence,
WKT2-only geocentric tokens, suffixes and local forward. Existing legacy root and vertical/local
focused regressions pass. The complete GeoPackage suite passes 105 tests with one deployment fixture
ignored, and package Clippy passes with warnings denied.

## Consequences

Legacy CRS activation now rejects direction combinations that cannot represent the declared WKT1
CRS family. Axis-name semantics, authority-registry equivalence and derived/engineering handedness
remain separate work.
