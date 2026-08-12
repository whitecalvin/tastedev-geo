# ADR 0300: GeoPackage WKT base geodetic CRS productions

## Status

Accepted for GeoPackage CRS definition activation.

## Context

Projected and derived CRS definitions embed a shortened base geodetic or geographic CRS. The common
WKT parser validated its nested datum, dynamic-frame, prime-meridian, unit and identifier elements
individually, but did not validate their container order or static/dynamic alternatives. An invalid
base could therefore omit its datum, use an ensemble with `DYNAMIC`, or reorder units and IDs.

## Decision

- Validate `BASEGEOGCRS`, `BASEGEODCRS` and the existing compatibility alias
  `BASEGEODETICCRS` as one bounded production family with at most 256 elements per document.
- Require a non-empty quoted name, optional `DYNAMIC`, then exactly one geodetic datum/reference
  frame or static datum ensemble. A dynamic base cannot use an ensemble.
- Permit one prime meridian only after a geodetic datum, then one optional `ANGLEUNIT`, followed by
  at most 16 strict `ID` elements.
- Reuse the keyword-specific validators for every child and reject legacy authority, missing,
  duplicate, reordered or unrelated children.

## Verification

Focused cases cover static, dynamic, ensemble, short/long compatibility aliases, prime-meridian and
unit ordering, static/dynamic exclusivity, identifier limits and the 256-element document ceiling.
The GeoPackage suite passes 81 tests with one explicitly external fixture ignored by the generic
command.

## Consequences

Base geodetic/geographic CRS containers no longer rely on independent child validation alone.
Parent-specific optional-unit rules and complete projected/derived root child order remain separate
work. ADR 0301 composes this production into the base projected CRS family; other base CRS families
remain separate work.
