# ADR 0298: GeoPackage WKT prime-meridian alias

## Status

Accepted for GeoPackage CRS definition activation.

## Context

WKT2:2019 permits both `PRIMEM` and `PRIMEMERIDIAN`. The common production scanner and built-in
EPSG semantic path recognized only the shorter keyword, causing a standards-compliant alias either
to evade production validation or to be ignored as the selected prime meridian.

## Decision

- Treat `PRIMEMERIDIAN` as the exact production alias of `PRIMEM` under the shared 256-element,
  name, longitude, optional angular-unit and identifier constraints.
- Select both aliases in the direct geodetic/base-geographic built-in semantic path.
- Treat any same-alias or mixed-alias duplicate as an invalid ambiguous prime meridian.

## Verification

Focused production tests accept a valid alias, and built-in EPSG tests accept Greenwich through the
alias while rejecting mixed duplicates. Formatting and warnings-denied Clippy pass.

## Consequences

WKT2:2019 examples using the long keyword receive the same structural and semantic validation as
the backward-compatible short keyword. Remaining root placement and full CRS grammar remain
separate work.
