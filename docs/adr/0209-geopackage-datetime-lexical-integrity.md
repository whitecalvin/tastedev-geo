# ADR 0209: GeoPackage DATETIME lexical integrity

## Status

Accepted as partial core-profile compatibility.

## Context

The shared datastore temporal parser intentionally accepts RFC 3339 offsets and
timezone-free local values for CQL/FES interoperability. GeoPackage core DATETIME
storage is narrower: `YYYY-MM-DDTHH:MM:SS.SSSZ`. Reusing the shared acceptance policy
allowed offset, local, and variable-fraction source values to be published as valid
GeoPackage rows.

## Decision

- Keep the shared protocol literal parser unchanged.
- For decoded GeoPackage DATETIME attributes, require exactly 24 ASCII bytes with
  uppercase `T` and `Z`, exactly three fractional-second digits, and fixed separators.
- After the lexical shape check, reuse the shared calendar/time parser to reject
  impossible dates and times.
- Apply the check before predicate evaluation or feature publication and retain the
  stable non-disclosing backend error.

## Consequences

GeoPackage storage integrity no longer widens because of protocol input compatibility.
Tests cover valid UTC millisecond values, leap day, missing/short/long fractions,
offset/local/lowercase forms, an actual formerly accepted offset row, cross-store
semantics, and catalog-to-WFS. Leap-second profiles, extension temporal types, and
deployment-owned compatibility remain partial.
