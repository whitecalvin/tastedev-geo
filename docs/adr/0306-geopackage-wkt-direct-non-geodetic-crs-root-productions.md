# ADR 0306: GeoPackage WKT direct non-geodetic CRS root productions

## Status

Accepted for GeoPackage CRS definition activation.

## Context

The accepted WKT2 root allowlist included direct vertical, engineering, parametric and temporal
CRSs. Their child productions were validated independently, but an unmarked direct root could omit
its datum, coordinate system, axes or unit and still pass the document-wide validators.

## Decision

- Distinguish a direct root from its derived form by the absence of a direct family base CRS and
  `DERIVINGCONVERSION`, without scanning quoted text as structure.
- Bound each direct family to 256 roots and require a non-empty quoted name followed by the matching
  datum or reference frame. Vertical roots alone permit an ordered dynamic-frame prefix and an
  optional trailing geoid model.
- Reuse the complete family coordinate-system validators: vertical is one-dimensional up/down with
  one length unit; engineering uses its seven allowed CS profiles; parametric is one-dimensional
  with one parametric unit; temporal applies the date-time versus count/measure unit rule.
- Require the shared ordered usage/legacy-extent, identifier and final-remark tail. A dynamic
  ensemble remains invalid.
- Keep child-production tests independent of complete root tests by embedding modern child fixtures
  in the already bounded `BOUNDCRS` neutral container. Complete direct-root fixtures are tested
  separately, so root validation is never relaxed to preserve an incomplete test wrapper.

## Verification

Positive tests cover both vertical aliases, vertical dynamic/reference-frame/geoid metadata,
engineering Cartesian, parametric and all three temporal CS profiles. Negative tests cover missing
or reordered children, family mismatch, illegal dynamic use, invalid axis/unit combinations,
duplicate geoid models, incomplete roots and the 257-root ceiling. The GeoPackage suite passes 92
tests with one explicitly external fixture ignored by the generic command; the configured fixture
activation also passes without changing its SHA-256 digest.

## Consequences

Every accepted direct non-geodetic WKT2 root now has a bounded complete structural production. ADR
0307 completes direct geodetic, geographic and projected roots; compound/bound/operation roots and
detailed method/parameter equivalence remain separate work.
