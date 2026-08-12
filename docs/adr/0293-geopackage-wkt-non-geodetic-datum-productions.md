# ADR 0293: GeoPackage WKT non-geodetic datum productions

## Status

Accepted for GeoPackage CRS definition activation.

## Context

ADR 0292 closed geodetic datum and ensemble structure, but vertical, engineering, parametric and
temporal reference frames still passed through only the generic bounded element parser. That left
their names, optional children, identifier ordering and temporal-origin lexical domain unchecked.

## Decision

- Bound vertical `VDATUM`/`VRF`/`VERTICALDATUM`, engineering `EDATUM`/`ENGINEERINGDATUM`,
  parametric `PDATUM`/`PARAMETRICDATUM`, and temporal `TDATUM`/`TIMEDATUM` productions to 256 of
  each family per document.
- Require a non-empty quoted name. The first three families may then contain one quoted `ANCHOR`
  followed by at most 16 strict IDs.
- A temporal datum may contain one quoted `CALENDAR`, then one `TIMEORIGIN`, then at most 16 strict
  IDs. An origin is one non-empty quoted value or one validated ISO date/date-time literal.
- Extend the generic terminal parser only for validated date/date-time lexical forms; keyword
  validators remain responsible for deciding where those forms are legal.

## Verification

Focused cases cover all aliases, anchored and minimal forms, date, date-time and quoted origins,
ordering, arity, malformed dates, cross-version authority, 17 identifiers, and 257-production
ceilings. The full GeoPackage suite passes 77 tests with the configured deployment fixture excluded
from the generic command; formatting and warnings-denied Clippy pass.

## Consequences

Non-geodetic datum structure is fail-closed before catalog publication. Dynamic frame epochs are
handled by ADR 0295. Remaining keyword productions, custom CRS transformations and external semantic
comparison remain separate work.
