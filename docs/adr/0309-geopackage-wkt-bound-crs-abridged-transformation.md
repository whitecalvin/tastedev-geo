# ADR 0309: GeoPackage WKT bound CRS and abridged transformation productions

## Status

Accepted for GeoPackage CRS definition activation.

## Context

Unlike every named CRS root, `BOUNDCRS` begins with `SOURCECRS`. Its source, target and associated
abridged transformation were not previously validated as one ordered production.

## Decision

- Treat `BOUNDCRS` as the sole non-name-first accepted CRS root. Require exactly ordered
  `SOURCECRS`, `TARGETCRS`, `ABRIDGEDTRANSFORMATION`, then the shared bounded metadata tail.
- Require each source/target wrapper to contain exactly one complete WKT2 single or compound CRS;
  nested bound CRS is rejected.
- Require the abridged transformation to contain a quoted name, optional quoted version, one
  `METHOD`, at most 256 parameters or parameter files, and the shared metadata tail.
- Abridged numeric parameters require a finite value and up to 16 strict identifiers, and reject
  every explicit unit as required by OGC 18-010r7 clause 20. Parameter files retain two quoted
  values and strict identifiers.
- Restrict source, target and abridged transformation placement to a direct bound CRS, and permit
  parameter files directly under either a deriving conversion or abridged transformation.
- Bound both bound CRS and abridged-transformation element counts to 256 per document.

## Verification

Positive tests cover direct and compound source CRSs, operation version, method identifiers,
unitless signed/scale parameters, parameter files and both transformation/root metadata tails.
Negative tests cover a spurious bound name, reordered or multi-valued wrappers, missing
transformation, legacy projection, late version, explicit parameter unit, wrong placement and the
257-root ceiling. The GeoPackage suite passes 98 tests with one external fixture ignored.

## Consequences

All CRS roots accepted by the GeoPackage WKT2 allowlist now have bounded complete structural
productions. Standalone coordinate-operation WKT is intentionally not accepted as a GeoPackage CRS
definition; broader operation parsing and method-specific equivalence remain separate work.
