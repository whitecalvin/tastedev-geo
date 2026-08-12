# ADR 0292: GeoPackage WKT datum and ensemble productions

## Status

Accepted for GeoPackage CRS definition activation.

## Context

The built-in EPSG profile followed one selected datum or ensemble to its ellipsoid, but common WKT
validation did not enforce the complete production of every geodetic datum and datum ensemble.
Malformed anchors, legacy transformations, members, accuracy or suffix ordering could therefore
survive outside the selected semantic path. Existing ensemble test text also omitted the members and
accuracy required by WKT2:2019.

## Decision

- Scan and validate at most 256 of each datum-related production: `DATUM`/`GEODETICDATUM`/`TRF`,
  `ENSEMBLE`, `MEMBER`, `ENSEMBLEACCURACY`, `ANCHOR` and legacy `TOWGS84`.
- Require a geodetic datum name followed by one ellipsoid, optional anchor and at most 16 strict
  identifiers. Permit bounded legacy `TOWGS84` only for `DATUM`, with exactly three or seven finite
  values, and permit one alternative trailing legacy authority without mixing identifier forms.
- Require an ensemble name and 2–256 members. Each member has a non-empty name and at most 16 IDs.
  Permit one ellipsoid for a geodetic ensemble, require one non-negative finite ensemble accuracy,
  then permit at most 16 ensemble IDs. Vertical ensembles omit the ellipsoid.
- Accept nested element keywords with the same ASCII initial-letter/underscore and subsequent
  alphanumeric/underscore rule as the complete element parser, so standard `TOWGS84` and legacy
  underscore keywords are parsed consistently.

## Verification

Focused cases cover modern datum aliases, anchors, legacy three/seven-parameter transformations,
geodetic and vertical ensembles, identifier ordering, malformed names and values, missing or
reordered children, member/identifier ceilings and 257-element limits. Standards-shaped ensemble
fixtures replace the prior incomplete examples. The GeoPackage suite passes 76 tests with the
external fixture ignored by the generic command; exact cross-store and catalog-to-WFS verticals,
warnings-denied Clippy and formatting pass. The configured deployment GeoPackage also passes all
activation stages and retains its original SHA-256.

## Consequences

Datum and ensemble structure can no longer be inferred from an ellipsoid nested anywhere in a
generic element. Built-in EPSG semantic comparison remains stricter than the common grammar.
Non-geodetic datum families are handled by ADR 0293. Dynamic frames, remaining keyword productions
and external semantic verification remain separate work.
