# ADR 0301: GeoPackage WKT base projected CRS productions

## Status

Accepted for GeoPackage CRS definition activation.

## Context

A derived projected CRS embeds `BASEPROJCRS`, which in turn contains a shortened base geodetic or
geographic CRS and its map conversion. The existing conversion placement rule allowed map
conversions only under projected CRS roots, incorrectly rejecting this standards-defined parent,
and no container validator enforced the `BASEPROJCRS` child sequence.

## Decision

- Permit `CONVERSION` as a direct child of `BASEPROJCRS` as well as `PROJCRS` and
  `PROJECTEDCRS`.
- Permit `BASEPROJCRS` only as a direct child of `DERIVEDPROJCRS`.
- Require a non-empty quoted base name, exactly one validated base geodetic/geographic CRS, exactly
  one validated `CONVERSION`, and at most 16 trailing strict `ID` elements.
- Bound `BASEPROJCRS` to 256 elements per document and reject deriving conversions, coordinate
  systems, legacy authority, missing, duplicate, reordered and unrelated children.

## Verification

Focused cases cover valid base projected definitions, multiple IDs, both parent-placement errors,
missing and reordered children, wrong conversion kind, unrelated suffixes, 17 IDs and 257
containers. The GeoPackage suite passes 82 tests with one explicitly external fixture ignored by
the generic command.

## Consequences

Derived projected WKT can now contain its standards-shaped base conversion while malformed base
projected containers fail before publication. ADR 0302 completes the remaining base family
containers, and ADR 0303 completes the bounded `DERIVEDPROJCRS` root order.
