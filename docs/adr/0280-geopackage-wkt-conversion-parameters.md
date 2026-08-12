# ADR 0280: GeoPackage WKT conversion parameters

## Status

Accepted for the read-only built-in projected CRS profile.

## Context

A correct projection method with missing, duplicated or altered parameters still describes a
different coordinate operation. Built-in publication therefore needs a complete bounded parameter
profile rather than relying on method or CRS identifiers.

## Decision

- Inspect only direct parameters: modern `CONVERSION` children or legacy root `PROJCS` children,
  with an eight-element scan ceiling.
- EPSG:3857 modern method 1024 requires latitude/longitude of natural origin 0 and false
  easting/northing 0. Its accepted legacy `Mercator_1SP` representation requires central meridian 0,
  scale factor 1 and false easting/northing 0.
- EPSG:5179 requires latitude 38, longitude 127.5, scale 0.9996, false easting 1000000 and false
  northing 2000000. EPSG:5186 requires latitude 38, longitude 127, scale 1, false easting 200000 and
  false northing 600000.
- Require the exact parameter set once each. Optional identifiers must match EPSG 8801, 8802, 8805,
  8806 or 8807 as appropriate. Values must be finite and match within the shared 1e-12 tolerance.
- Modern explicit units must be degree `ANGLEUNIT`, unity `SCALEUNIT` or metre `LENGTHUNIT` for the
  corresponding parameter. Omission is accepted; legacy nested units are rejected.

## Verification

Focused cases cover modern 3857 with typed units and IDs, Korean 5179 values, and missing, wrong,
conflicting-ID, wrong-unit, duplicate and non-finite parameters. The GeoPackage suite passes 67 tests
with one deployment fixture ignored. Clippy initially rejected a 126-line validator; the static EPSG
profile was extracted instead of suppressing the lint, after which warnings-denied Clippy and the
focused regression pass.

## Consequences

The built-in projected WKT profile now validates its complete supported coordinate operation.
Common `PARAMETER` production syntax is handled by ADR 0291. Other keyword-specific WKT productions,
identifier-free external semantic verification, custom or undefined transformations, deployment
fixtures and live reference differential remain HOLD work.
Common element and argument syntax is handled by ADR 0281.
