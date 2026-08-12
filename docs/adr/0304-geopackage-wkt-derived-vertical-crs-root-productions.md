# ADR 0304: GeoPackage WKT derived vertical CRS root productions

## Status

Accepted for GeoPackage CRS definition activation.

## Context

`VERTCRS` and its `VERTICALCRS` alias can describe either a direct vertical CRS or a derived
vertical CRS. Existing validators checked nested base and conversion elements but did not require a
complete derived root, allowing incomplete base/conversion combinations to pass structural checks.

## Decision

- Treat a vertical root with a direct `BASEVERTCRS` or `DERIVINGCONVERSION` marker as derived and
  require the complete ordered production: quoted name, validated base vertical CRS, validated
  deriving conversion, `CS[vertical,1]`, one vertical axis, length unit, then the shared CRS tail.
- Accept only `up` or `down` axis direction and either absent `ORDER` or `ORDER[1]`.
- Require exactly one length-unit source: a `LENGTHUNIT` on the axis or a common `LENGTHUNIT`, never
  neither, both, or a different typed unit.
- Bound derived vertical roots to 256 per document while leaving non-derived vertical roots for
  their independent production validator.

## Verification

Positive cases cover both root aliases, up/down directions, common/per-axis units, order and root
metadata. Negative cases cover incomplete or reordered roots, invalid CS type/dimension/direction,
wrong order, missing/wrong/duplicate units and 257 roots. The GeoPackage suite passes 86 tests with
one explicitly external fixture ignored by the generic command.

## Consequences

Marked derived vertical roots can no longer bypass full root validation. ADR 0305 completes the
remaining derived root families. Direct CRS roots and detailed operation semantics remain separate
work.
