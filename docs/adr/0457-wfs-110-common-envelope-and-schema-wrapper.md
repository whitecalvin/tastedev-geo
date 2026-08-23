# ADR 0457: WFS 1.1 common envelope and schema wrapper

## Status

Accepted for the WFS core read profile.

## Context

The first preserved official WFS 1.1 CITE run passed 81 of 96 tests directly. It exposed three
independent protocol defects: a path-bound service hint synthesized mandatory KVP `SERVICE` and
`VERSION` values, a multi-namespace `DescribeFeatureType` wrapper imported its own target
namespace, and the WFS 1.1 GML response used the generic `text/xml` media type. A subsequent run
proved that XML requests instead require the defaults declared by the WFS 1.1 schema.

## Decision

- Require explicit KVP `SERVICE` and, except for `GetCapabilities`, KVP `VERSION` values.
- Apply the WFS 1.1 XML schema defaults (`WFS`, `1.1.0`) without relaxing the KVP boundary.
- Return `MissingParameterValue` with the exact missing parameter as locator.
- Emit namespace-import wrapper schemas without a target namespace, preventing illegal self-import.
- Use `text/xml; subtype=gml/3.1.1` for WFS 1.1 GML feature and hits responses while preserving the
  existing WFS 1.0 and 2.0 media types.
- Preserve legacy HTTP/1 client interoperability through title-case response field spelling while
  retaining case-insensitive protocol semantics.

## Verification

Focused unit and integration tests, warnings-as-errors, and a fresh official WFS 1.1 CITE run are
the regression boundary. Every failed official report remains immutable and is not reused.

## Consequences

Service-specific paths remain useful for routing but no longer relax mandatory WFS request
semantics. Generated multi-namespace application schemas are structurally valid wrapper schemas.
