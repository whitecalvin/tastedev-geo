# ADR 0085: REST coverage XML profile

## Status

Accepted for core coverage list/get/create/update/delete. Detailed coverage
metadata and non-GeoTIFF resource profiles remain partial.

## Context

Coverage-store XML support still left its child coverage resources JSON-only.
The existing JSON path publishes a coverage and its layer atomically, validates
the declared CRS, and requires recursive deletion while the layer references the
resource. XML must preserve those invariants and the default-deny REST boundary.

## Decision

- `.xml` collection and item paths share authorization, CRS validation, catalog
  mutation, generation headers, reference checks, and recursive deletion with
  JSON. XML writes require `application/xml` or `text/xml`.
- The bounded parser accepts only `name`, optional `nativeName`, optional `srs`,
  and optional `store`; `store` may be scalar text or a single `name` leaf.
- Attributes, unknown or duplicate fields, mixed content, processing
  instructions, DTDs, non-predefined entities, excessive depth, nodes, or bytes
  fail before mutation.
- List and detail XML escape catalog values and enforce the configured response
  byte limit. The detail profile exposes only fields backed by the core catalog.

## Consequences

Core coverage automation can mix JSON and XML without bypassing catalog or CRS
invariants. Native bounds, grid geometry, dimensions, interpolation metadata,
projection policy, HTML, persistence restart evidence, and authenticated
reference differential remain pending, so REST-001 remains partial.
