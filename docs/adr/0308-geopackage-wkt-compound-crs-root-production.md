# ADR 0308: GeoPackage WKT compound CRS root production

## Status

Accepted for GeoPackage CRS definition activation.

## Context

`COMPOUNDCRS` was in the accepted WKT2 root allowlist but had no complete production validator.
This allowed an empty, single-component, nested-compound or incomplete component sequence to pass
the generic element parser.

## Decision

- Follow OGC 18-010r7 clause 15: require a non-empty quoted compound name, two or more complete
  single WKT2 CRSs, then the shared ordered scope/extent/identifier/remark tail.
- Reject compound and bound CRSs as direct components. Every accepted component is recursively
  validated by its complete direct or derived single-CRS production.
- Bound a compound to 16 components and a document to 256 compound elements. Reject exact repeated
  component definitions so a sequence cannot duplicate the same independent CRS object.
- Move child-production-only test fixtures from the formerly permissive `BOUNDCRS` wrapper to a
  legacy neutral container before making bound CRS strict.

## Verification

Tests cover two- and three-component spatial/spatio-temporal roots with metadata, and reject one
component, exact duplicates, incomplete children, metadata before a later component, nested
compound CRS, 17 components and 257 compound elements.

## Consequences

WKT2 compound definitions are structurally complete and bounded before GeoPackage publication.
The deeper ISO 19111 semantic compatibility of component axes remains a separate profile.
