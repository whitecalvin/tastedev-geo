# ADR 0291: GeoPackage WKT parameter productions

## Status

Accepted for GeoPackage CRS definition activation.

## Context

Built-in projected CRS validation checks the selected conversion's complete parameter profile, but
`PARAMETER` elements elsewhere in a WKT document retained only generic element syntax. Malformed
names or values, wrong unit kinds, reordered suffixes and unbounded collections could survive when
they were not part of that selected built-in conversion.

## Decision

- Scan and validate at most 256 `PARAMETER` elements across the complete document.
- Require a non-empty quoted name followed by one finite signed numeric value.
- Permit one optional typed angle, length, scale, time or parametric unit, followed by at most 16
  strict WKT2 `ID` elements.
- Reject legacy generic `UNIT`, `AUTHORITY`, reordered units and every unrelated suffix.

## Verification

Focused cases accept signed values, all supported typed-unit positioning, multiple IDs and legacy
two-argument parameters. They reject malformed names and arity, quoted or non-finite values, generic
or reordered units, legacy authority, unknown suffixes, 17 IDs and 257 parameters. The GeoPackage
suite passes 75 tests with one external fixture ignored by the generic command, while exact
cross-store and catalog-to-WFS vertical tests pass.

## Consequences

Every parameter production now has bounded common syntax before built-in parameter-profile semantic
comparison. ADR 0299 additionally constrains its position in conversion containers and defines the
file-parameter sibling. Remaining keyword productions and external semantic evidence remain
separate work.
