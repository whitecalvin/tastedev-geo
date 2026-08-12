# ADR 0294: GeoPackage WKT2:2019 coordinate-system terminals

## Status

Accepted for GeoPackage CRS definition activation.

## Context

The coordinate-system and axis validators implemented the WKT2:2015 terminal sets. WKT2:2019 adds
four coordinate-system types and includes the missing intercardinal axis direction
`southSouthWest`.

## Decision

- Accept `ordinal`, `temporalDateTime`, `temporalCount` and `temporalMeasure` as bare `CS` types in
  addition to the ten existing types.
- Accept `southSouthWest` as the fortieth bounded bare `AXIS` direction.
- Preserve all existing dimension, identifier, ordering, supplement and resource ceilings.

## Verification

Focused coordinate-system and axis tests exercise every accepted terminal, and the full GeoPackage
suite passes 77 tests with one configured deployment test excluded from the generic command.
Formatting and warnings-denied Clippy pass.

## Consequences

Valid WKT2:2019 temporal and ordinal coordinate-system terminals no longer fail as unknown. This
does not imply complete temporal CRS or dynamic-frame semantic validation.
