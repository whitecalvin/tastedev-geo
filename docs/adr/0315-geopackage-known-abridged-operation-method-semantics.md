# ADR 0315: GeoPackage known abridged operation method semantics

## Status

Accepted for identified GeoPackage WKT2 bound CRS activation.

## Context

An abridged transformation previously validated method, parameter and parameter-file productions
independently. Even when a method carried an EPSG identifier, an incomplete or unrelated parameter
set could therefore pass structural validation. OGC 18-010r7 Annex F defines the parameter codes used
by commonly encountered transformation methods, while Clause 20 requires abridged values to omit
units and gives scale differences as ratios to unity.

## Decision

- When a method has exactly one EPSG identifier, recognize Annex F methods 1031, 1032, 1033, 1034,
  9615, 9613, 1075, 9616 and 9601.
- Require the complete method-specific set of parameter or parameter-file kinds and normalized names;
  order remains insignificant. Reject missing, extra, duplicate or wrong-kind arguments.
- If a recognized argument carries an EPSG identifier, require the Annex F parameter code. Reject
  multiple EPSG method identifiers rather than selecting one.
- Require the abridged scale-difference ratio to be finite and positive.
- Leave methods without EPSG identity and unknown authority methods structurally validated but
  unclassified. Do not infer formula equivalence from a human-readable name.

## Verification

Focused tests cover three-translation, seven-parameter and NADCON file profiles, arbitrary unowned
methods, missing and unrelated arguments, mismatched parameter identifiers and non-positive scale.
The complete BOUNDCRS fixture uses all three EPSG 1031 translations. Early compile and container
fixture failures during refactoring are excluded; after extracting static profiles, both focused
tests pass, the GeoPackage suite passes 104 tests with one deployment fixture ignored, related
Clippy passes with warnings denied, cross-store and server paths pass, and the configured deployment
GeoPackage activates without changing its source digest.

## Consequences

Identified common abridged transformations can no longer claim an EPSG method while supplying an
unrelated argument set. Full formula equivalence, registry versioning, interpolation-CRS semantics,
unknown/custom methods and standalone coordinate-operation WKT remain partial.
