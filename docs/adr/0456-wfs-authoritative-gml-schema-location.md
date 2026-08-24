# ADR 0456: WFS authoritative GML schema locations

## Status

Accepted for the WFS 1.0, 1.1, and 2.0 schema profiles.

## Context

`DescribeFeatureType` emitted GML imports below the public service origin even though TasteGeo does
not expose a `/schemas/gml/...` resource tree. The official WFS 1.0 CITE GML schema validator
therefore rejected an otherwise well-formed application schema before evaluating any advertised
feature type. This failure is independent of the separate CITE `cdf`/`cgf` deployment fixture.

## Decision

- Emit the version-matched authoritative `schemas.opengis.net` GML schema location.
- Keep the application schema bounded and generated locally; only the standard GML import is an
  external standards identifier.
- Use the historical HTTP identifiers published by the OGC schemas because validator catalogs and
  legacy WFS tooling resolve those exact identifiers deterministically.
- Do not claim official WFS conformance until a fresh CITE run also has the required isolated
  `cdf`/`cgf` feature fixture and reports zero errors.

## Verification

Unit tests pin the exact GML 2.1.2 and 3.1.1 import identifiers. Workspace formatting, warnings,
tests, and a fresh official WFS 1.0 CITE execution remain the regression boundary.

## Consequences

Generated application schemas no longer reference an unimplemented local endpoint. Offline schema
validation requires the validator's standards catalog or a controlled network mirror, as is normal
for the authoritative OGC schema identifiers.
