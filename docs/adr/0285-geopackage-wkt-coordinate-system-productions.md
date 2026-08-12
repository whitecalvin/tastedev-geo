# ADR 0285: GeoPackage WKT coordinate-system productions

## Status

Accepted for GeoPackage CRS definition activation.

## Context

OGC 12-063r5 defines `CS` as a coordinate-system type, dimension 1–3 and optional identifiers, and
`ORDER` as one unsigned positive integer. Built-in CRS checks validated only the root CS needed by
four EPSG profiles and did not protect other or nested definitions from quoted/unknown types,
fractional dimensions or malformed order elements.

## Decision

- Scan at most 256 `CS` and 256 `ORDER` elements across the complete parsed document.
- Require `CS` type to be a bare case-insensitive member of affine, Cartesian, cylindrical,
  ellipsoidal, linear, parametric, polar, spherical, temporal or vertical.
- Require dimension to be an unsigned integer 1, 2 or 3 and permit at most 16 strict WKT2 ID suffixes.
- Require `ORDER` to contain exactly one positive unsigned integer.
- Reject quoted or unknown types, signed/fractional/out-of-range dimensions, non-ID suffixes and
  zero, signed, fractional, quoted or over-arity order values before publication.

## Verification

Focused tests cover the original ten CS types, strict IDs, valid order, invalid type/dimension/order forms and
a 257-CS ceiling. The first focused run revealed that type content was normalized after generic
scalar decoding, allowing quoted `Cartesian`; validation was corrected to require a bare ASCII type
before comparison. The final GeoPackage suite passes 70 tests with one deployment fixture ignored;
cross-store/server fixtures, warnings-denied Clippy and formatting pass.

## Consequences

Every coordinate-system and order element now has a bounded common production. WKT2:2019 adds four
types through ADR 0294. Axis-specific production and direction domains are handled by ADR 0286. Other keyword productions, custom or
undefined transformations, deployment fixtures and live reference differential remain HOLD work.
