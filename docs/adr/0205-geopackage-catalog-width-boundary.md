# ADR 0205: GeoPackage catalog width boundary

## Status

Accepted as partial core-profile compatibility.

## Context

Attribute and identifier lengths were bounded, but discovery still iterated every
feature metadata row in a container. An attacker-controlled catalog could therefore
grow schema maps and perform one table introspection per row without a container-wide
limit.

## Decision

- Support at most 256 GeoPackage feature types in one core-profile container.
- Lazily inspect no more than 257 joined feature metadata rows and reject the 257th
  before reading or publishing its table schema.
- Keep duplicate table metadata, identifier length, per-table attribute count, SRS,
  primary-key, geometry-type, and dimension validation as independent fail-closed
  activation gates.

## Consequences

Catalog activation now has a fixed upper bound on feature schema count and table
introspection work. A generated 257-table container proves deterministic activation
rejection, while the existing standards-shaped catalog-to-WFS vertical remains green.
Deployment-owned container compatibility and approval of the fixed core-profile count
remain release evidence.
