# ADR 0284: GeoPackage WKT unit productions

## Status

Accepted for GeoPackage CRS definition activation.

## Context

OGC 12-063r5 defines angle, length, scale, parametric and time units as a quoted name, unsigned
conversion factor and zero or more identifiers. The generic element parser did not prevent quoted,
zero, negative or malformed conversion factors or unrelated suffix elements.

## Decision

- Scan at most 256 `UNIT`, `ANGLEUNIT`, `LENGTHUNIT`, `SCALEUNIT`, `PARAMETRICUNIT` and `TIMEUNIT`
  elements in the complete parsed document.
- Require a non-empty quoted name and an unsigned, finite, strictly positive conversion factor.
- Bound each unit to at most 16 identifier suffixes and validate every suffix through ADR 0283.
- Typed WKT2 units accept only `ID`; backward-compatible `UNIT` additionally accepts legacy
  `AUTHORITY`.
- Reject missing, extra scalar, unrelated, malformed, negative, zero, signed or quoted factors and
  over-limit identifier lists before CRS publication.

## Verification

Focused tests cover all five typed unit families, numeric exponent factors, modern ID and legacy
AUTHORITY. They reject bare names, quoted/zero/negative/signed factors, unrelated suffixes, typed-unit
AUTHORITY and seventeen identifiers. The GeoPackage suite passes 69 tests with one deployment
fixture ignored; cross-store and server bootstrap fixtures plus related warnings-denied Clippy and
formatting pass.

## Consequences

WKT2:2019 temporal-unit aliases and conditional conversion factors are refined by ADR 0297.

Unit elements now have a complete bounded common production independently of built-in CRS semantic
checks. Coordinate-system and order productions are handled by ADR 0285. Other keyword-specific
productions and ordering, custom or undefined transformations, deployment fixtures and live
reference differential remain HOLD work.
