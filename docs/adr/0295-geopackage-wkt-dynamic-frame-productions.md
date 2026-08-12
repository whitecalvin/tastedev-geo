# ADR 0295: GeoPackage WKT dynamic-frame productions

## Status

Accepted for GeoPackage CRS definition activation.

## Context

WKT2:2019 marks a geodetic, geographic or vertical CRS as dynamic with a mandatory frame reference
epoch and an optional deformation model. Vertical CRS definitions may independently identify one
geoid model. The generic parser bounded these elements but did not validate their production.

## Decision

- Bound `DYNAMIC`, `FRAMEEPOCH`, `MODEL`/`VELOCITYGRID` and `GEOIDMODEL` productions separately to
  256 per document.
- Require `DYNAMIC` to contain exactly one `FRAMEEPOCH` followed by at most one deformation model.
- Require a frame epoch to use the unsigned integer with optional period/fraction lexical form; do
  not accept signs, exponent notation, quoting or multiple periods.
- Require a deformation model to have a non-empty quoted name and at most 16 strict IDs. Require a
  geoid model to have a non-empty quoted name and at most one strict ID.

## Verification

Focused cases cover integer, fractional and trailing-period epochs, both deformation-model aliases,
vertical geoid models, malformed order/arity/names/epochs, identifier ceilings and 257 dynamic
elements. The full GeoPackage suite passes 78 tests with one configured deployment test excluded
from the generic command. Exact cross-store and catalog-to-WFS tests, warnings-denied Clippy,
formatting and the configured deployment GeoPackage activation with unchanged SHA-256 pass.

## Consequences

Dynamic-frame terminals no longer pass solely because they form a generic nested element. Complete
root-level dynamic/static CRS composition, coordinate metadata epochs, remaining WKT productions,
custom transformations and live reference comparison remain separate work.
