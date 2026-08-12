# ADR 0290: GeoPackage WKT method productions

## Status

Accepted for GeoPackage CRS definition activation.

## Context

Built-in projected CRS validation compared one selected conversion method with its EPSG profile, but
other `METHOD` and legacy `PROJECTION` elements retained only generic element syntax. Invalid names,
identifier kinds or unbounded method collections could therefore survive outside the selected path.

## Decision

- Scan `METHOD` and `PROJECTION` together and permit at most 256 elements per document.
- Require exactly one non-empty quoted method name before any identifier.
- Permit at most 16 strict WKT2 `ID` elements after `METHOD`.
- Permit at most one strict legacy `AUTHORITY` after `PROJECTION`; reject cross-version identifier
  kinds and every unrelated scalar or nested suffix.

## Verification

Focused cases accept modern methods with zero or multiple IDs and legacy projections with optional
authority. They reject unquoted or empty names, empty elements, wrong identifier kinds, duplicate
legacy authority, scalar and unknown suffixes, 17 identifiers and 257 methods. The GeoPackage suite
passes 74 tests with one external fixture ignored by the generic command, and both exact cross-store
and catalog-to-WFS vertical tests pass.

## Consequences

Every method production has bounded common syntax before built-in semantic method comparison. ADR
0299 additionally constrains its position in conversion containers. Remaining keyword productions
and external semantic evidence remain separate work.
