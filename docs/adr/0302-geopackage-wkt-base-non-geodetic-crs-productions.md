# ADR 0302: GeoPackage WKT base non-geodetic CRS productions

## Status

Accepted for GeoPackage CRS definition activation.

## Context

Derived vertical, engineering, parametric and temporal CRSs embed shortened base CRS containers.
Those containers had only generic element syntax, and the direct-placement rule for
`DERIVINGCONVERSION` recognized derived projected CRS alone, rejecting the other standard derived
CRS forms.

## Decision

- Validate `BASEVERTCRS`, `BASEENGCRS`, `BASEPARAMCRS` and `BASETIMECRS` independently with a
  256-element ceiling per family, a non-empty quoted name and at most 16 trailing strict IDs.
- Require a vertical reference frame/datum or static vertical ensemble in `BASEVERTCRS`; only the
  vertical family may start with `DYNAMIC`, and a dynamic vertical base cannot use an ensemble.
- Require the matching engineering, parametric or temporal datum family in each other base.
- Restrict each base to its corresponding derived root keyword family, and permit
  `DERIVINGCONVERSION` under every WKT2 derived geodetic, geographic, projected, vertical,
  engineering, parametric and temporal root keyword.

## Verification

Focused cases cover every family and root alias, dynamic/static vertical bases, vertical ensembles,
derived conversions, wrong parent/datum families, missing/reordered children, legacy authority, 17
IDs and 257 same-family containers. The GeoPackage suite passes 83 tests with one explicitly
external fixture ignored by the generic command.

## Consequences

All WKT2 base CRS families represented by the accepted root allowlist now have bounded container
productions. ADR 0303 completes derived projected root child order/cardinality; the other derived
roots and parent-specific semantic constraints remain separate work.
