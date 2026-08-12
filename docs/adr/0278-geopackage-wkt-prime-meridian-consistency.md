# ADR 0278: GeoPackage WKT prime-meridian consistency

## Status

Accepted for the read-only built-in CRS profile.

## Context

EPSG:4326, 3857, 5179 and 5186 use the Greenwich prime meridian (EPSG:8901) at longitude zero. A
structurally valid WKT can otherwise advertise one of those CRS identifiers while explicitly naming
another prime meridian, which would change longitude semantics.

Modern WKT may omit the Greenwich prime meridian when it is implied. Legacy and modern definitions
may also state it explicitly, so the reader must validate a declaration without requiring optional
syntax or trusting component names.

## Decision

- Follow the same direct geographic root or projected base-geographic path as the datum validation.
  A nested conversion or unrelated component is never treated as the geodetic prime meridian.
- Permit an omitted direct `PRIMEM` for compatibility with valid modern definitions.
- If present, require exactly one direct `PRIMEM`, a non-empty name and finite longitude zero under
  the shared 1e-12 relative numeric tolerance.
- If the component has identifiers, require matching EPSG:8901 and reject conflicting or
  non-EPSG-only identifiers. Identifier-free components remain valid.
- Permit an omitted angular unit. A modern explicit unit must be `ANGLEUNIT` degree with factor
  pi/180; legacy `PRIMEM` does not accept a nested unit.

## Verification

Focused tests accept omitted and explicit modern Greenwich declarations, a projected
base-geographic declaration and legacy WKT1. They reject nonzero and non-finite longitude,
conflicting or non-EPSG-only identifiers, wrong explicit angular units and duplicate direct
components. The full GeoPackage suite passes 65 tests with the deployment-owned fixture explicitly
ignored; all-target/all-feature Clippy passes with warnings denied and formatting is clean.

## Consequences

Built-in CRS publication no longer accepts an explicitly conflicting prime meridian. Projected
conversion parameter equivalence, full WKT grammar, custom or undefined transformations, deployment
fixtures and live reference differential remain HOLD work. Common `PRIMEM` production syntax is
handled by ADR 0289, and conversion method identity by ADR 0279.
