# ADR 0303: GeoPackage WKT derived projected CRS root production

## Status

Accepted for GeoPackage CRS definition activation.

## Context

`DERIVEDPROJCRS` combines a shortened projected base, a deriving conversion and a complete
coordinate system. Validating those nested elements independently did not enforce their root order,
axis cardinality, coordinate-system dimensionality, unit placement or root metadata tail.

## Decision

- Bound `DERIVEDPROJCRS` to 256 occurrences per document and require a non-empty quoted name,
  exactly one validated `BASEPROJCRS`, exactly one validated `DERIVINGCONVERSION`, then one
  coordinate-system group in that order.
- Accept only the WKT2:2019 derived-projected coordinate-system combinations: affine or Cartesian
  dimension 2/3, cylindrical dimension 3, ordinal dimension 1/2/3, polar dimension 2, or spherical
  dimension 3.
- Require exactly as many direct `AXIS` children as the declared dimension. `ORDER` is either
  omitted everywhere or present on every axis as the complete sequence 1 through the dimension.
- Forbid units for ordinal coordinate systems. For spatial systems, require either one unit on
  every axis or one common coordinate-system unit, never a mixture.
- Accept zero or more WKT2:2019 `USAGE` elements, or the WKT2:2015 direct
  `SCOPE`/`AREA`/`BBOX`/`VERTICALEXTENT`/`TIMEEXTENT` tail in standard order, followed by at most
  16 strict `ID` elements and at most one final `REMARK`.

## Verification

Positive cases cover every permitted coordinate-system family and dimension, common and per-axis
units, complete orders, repeated usage and the legacy direct metadata tail. Negative cases cover
missing or reordered base/conversion children, invalid type/dimension/axis combinations, partial
or reversed orders, invalid unit placement, tail mixing/reordering, duplicate remarks, 17 IDs and
257 roots. The GeoPackage suite passes 85 tests with one explicitly external fixture ignored by the
generic command.

## Consequences

Derived projected roots now have a complete bounded structural production before publication.
Detailed direction/type-specific unit compatibility, operation semantics and the remaining derived
CRS root families remain separate work.
