# ADR 0297: GeoPackage WKT temporal-unit productions

## Status

Accepted for GeoPackage CRS definition activation.

## Context

WKT2:2019 permits both `TIMEUNIT` and `TEMPORALQUANTITY`. A temporal axis may name a calendar
quantity whose conversion to an SI second is not a constant scale, so the conversion factor is
conditional. The common unit validator recognized only `TIMEUNIT` and always required a factor.

## Decision

- Recognize `TEMPORALQUANTITY` everywhere a typed time unit is permitted, including axis and
  parameter suffixes.
- Require both temporal-unit aliases to have a non-empty quoted name, an optional unsigned finite
  positive conversion factor and at most 16 strict IDs.
- Preserve the mandatory conversion factor for spatial, scale and parametric units and preserve the
  legacy `UNIT` authority compatibility rule.

## Verification

Focused unit, axis and parameter tests cover both temporal aliases with and without a conversion
factor and reject zero, negative, malformed, bare-name and legacy-authority forms. Formatting and
warnings-denied Clippy pass.

## Consequences

Calendar quantities such as month can be represented without inventing an incorrect constant
seconds conversion. Complete axis/CRS unit compatibility and remaining WKT production placement
remain separate work.
