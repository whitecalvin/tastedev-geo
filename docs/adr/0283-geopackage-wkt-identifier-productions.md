# ADR 0283: GeoPackage WKT identifier productions

## Status

Accepted for GeoPackage CRS definition activation.

## Context

The OGC 12-063r5 identifier production permits WKT2 `ID` authority and code followed, in order, by
an optional scalar version, optional `CITATION` and optional `URI`. The deprecated WKT1 `AUTHORITY`
production is narrower and requires exactly two quoted text arguments. Earlier semantic extraction
read only the first two comma-separated values and could ignore malformed or reordered suffixes.

## Decision

- Scan the complete parsed WKT outside quoted strings for at most 256 `ID` or `AUTHORITY` elements.
- Require WKT1 `AUTHORITY` to contain exactly two non-empty quoted arguments.
- Require WKT2 `ID` authority to be non-empty quoted text and code to be a finite number or non-empty
  quoted text.
- Permit an optional finite-number or quoted version, then optional one-quoted-argument `CITATION`,
  then optional one-quoted-argument `URI`, in that order. Reject unknown, duplicated, reordered,
  empty or over-arity suffixes.
- Reuse the same strict production before semantic EPSG comparison at root and component scope.

## Verification

Focused tests accept numeric and quoted codes, numeric and quoted versions, omitted citation and a
terminal URI. They reject unquoted authority, bare identifier codes, WKT1 extra arguments, invented
version elements, reordered citation/URI, wrong nested arity and empty authority. The first full
suite exposed a legacy success fixture with an unquoted numeric WKT1 authority code; the fixture was
corrected rather than weakening validation. The final GeoPackage suite passes 68 tests with one
deployment fixture ignored, and related Clippy/formatting pass with warnings denied.

## Consequences

Identifier suffixes can no longer hide malformed or conflicting syntax after the semantic code.
Unit productions are handled by ADR 0284. Other keyword-specific productions and ordering, custom
or undefined transformations, deployment fixtures and live reference differential remain HOLD work.
