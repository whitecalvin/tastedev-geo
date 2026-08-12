# ADR 0296: GeoPackage WKT usage and extent productions

## Status

Accepted for GeoPackage CRS definition activation.

## Context

WKT2:2019 groups scope and one or more ordered extent elements in `USAGE`. The generic parser did
not verify geographic ranges, vertical ordering, temporal type/order, or the required scope/extent
pairing. WKT2:2015-style direct scope and extent elements also needed their own bounded production.

## Decision

- Bound `USAGE`, `SCOPE`, `AREA`, `BBOX`, `VERTICALEXTENT`, `TIMEEXTENT` and `REMARK` separately to
  256 elements per document.
- Require `USAGE` to contain one quoted scope and one to four distinct extents in the standard
  area, bounding-box, vertical, temporal order.
- Require a four-number finite bounding box, latitude within ±90 degrees, longitude within ±180
  degrees and strictly increasing latitude. Longitude may wrap across the antimeridian.
- Require finite ordered vertical bounds and at most one valid `LENGTHUNIT`.
- Require temporal endpoints to be either two non-empty quoted descriptions or two validated
  year-month, date or date-time values. Numeric temporal endpoints are compared on a normalized
  timeline and the start must precede the end.
- Require scope, area and remark bodies to contain exactly one non-empty quoted value.

## Verification

Focused cases cover WKT2:2019 usage combinations, WKT2:2015-style direct elements, antimeridian
bounding boxes, implicit/explicit vertical units, partial dates, dates, offset date-times, quoted
geologic periods, Unicode remarks, malformed order/arity/ranges/types and 257-element ceilings.
The full GeoPackage suite passes 79 tests with one configured deployment test excluded from the
generic command. Exact cross-store and catalog-to-WFS tests, warnings-denied Clippy, formatting and
configured deployment activation with unchanged SHA-256 pass.

## Consequences

Usage metadata can no longer carry structurally valid but semantically invalid extents into catalog
publication. Root-level placement/cardinality across complete CRS families, other WKT productions,
custom transformations and live reference comparison remain separate work.
