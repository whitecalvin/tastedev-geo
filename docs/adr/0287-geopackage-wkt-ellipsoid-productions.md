# ADR 0287: GeoPackage WKT ellipsoid productions

## Status

Accepted for GeoPackage CRS definition activation.

## Context

The built-in CRS profile already compared its selected datum and ellipsoid with known EPSG
semantics. That path did not validate every `ELLIPSOID` or legacy `SPHEROID` production elsewhere in
the selected WKT document. A malformed, reordered or unbounded production could therefore survive
the common grammar check when it was not the semantic profile's selected ellipsoid.

## Decision

- Scan and validate at most 256 `ELLIPSOID` and `SPHEROID` elements across the complete parsed WKT
  document.
- Require a non-empty quoted name, an unsigned finite positive semi-major axis and an unsigned
  finite non-negative inverse flattening. Zero inverse flattening is retained for a sphere.
- Permit one optional `LENGTHUNIT`, followed by at most 16 strict WKT2 `ID` elements.
- For legacy `SPHEROID`, alternatively permit exactly one trailing `AUTHORITY`; do not permit legacy
  authority and WKT2 identifiers to be mixed or reordered.

## Verification

Focused cases accept modern and legacy ellipsoids, spheres, an explicit length unit and identifier
suffixes. They reject empty names, bad arity, signed or non-finite values, a zero semi-major axis,
wrong unit keywords, reordered or mixed identifiers, unknown suffixes, 17 identifiers and 257
ellipsoid elements. The complete store suite, cross-store semantic fixture, server catalog bootstrap,
warnings-denied Clippy and formatting provide the surrounding regression gate.

## Consequences

Every ellipsoid production now has a bounded common contract before built-in semantic comparison.
Other non-axis keyword productions, identifier-free external semantic verification and custom or
undefined transformations remain separate work.
