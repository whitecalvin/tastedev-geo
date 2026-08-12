# ADR 0289: GeoPackage WKT prime-meridian productions

## Status

Accepted for GeoPackage CRS definition activation.

## Context

The built-in EPSG profile compared its selected prime meridian with Greenwich semantics, but other
`PRIMEM` elements in the document were constrained only by the generic element parser. They could
therefore retain an empty or unquoted name, malformed longitude, wrong unit, reordered suffix or an
unbounded identifier list when they were not selected by the built-in semantic path.

## Decision

- Scan and validate at most 256 `PRIMEM` elements across the complete parsed WKT document.
- Require a non-empty quoted name and one finite signed longitude.
- Permit one optional `ANGLEUNIT`, followed by at most 16 strict WKT2 `ID` elements.
- Alternatively permit exactly one trailing legacy `AUTHORITY`, without mixing or reordering the
  two identifier forms.

## Verification

Focused cases accept Greenwich, signed non-Greenwich longitude, explicit angle units, multiple IDs
and legacy authority. They reject malformed names and arity, quoted or non-finite longitude, wrong or
reordered units, mixed or repeated authority, unknown suffixes, 17 identifiers and 257 meridians.
The GeoPackage suite passes 73 tests with one external fixture ignored by the generic command; the
correctly named GeoPackage/Shapefile semantic and server catalog-to-WFS vertical tests each pass.

## Consequences

The WKT2:2019 `PRIMEMERIDIAN` alias is connected to the same production and built-in semantic path
by ADR 0298.

Every prime-meridian production has a bounded common grammar before optional built-in EPSG semantic
comparison. Remaining non-axis/non-ellipsoid/non-prime-meridian keyword productions,
identifier-free external semantics and custom or undefined transformations remain separate work.
