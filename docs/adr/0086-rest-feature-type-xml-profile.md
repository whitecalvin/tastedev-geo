# ADR 0086: REST feature-type XML profile

## Status

Accepted for core feature-type list/get/create/update/delete. Backend schema
discovery and detailed feature-type metadata remain partial.

## Context

The JSON feature-type path atomically publishes a resource and layer, validates
store, namespace, and CRS identity, and protects referenced resources from
non-recursive deletion. XML automation must preserve those catalog invariants.

## Decision

- `.xml` collection and item paths share authorization, validation, catalog
  publication, generation headers, reference checks, and recursive deletion with
  JSON. XML writes require `application/xml` or `text/xml`.
- The bounded parser accepts only `name`, optional `nativeName`, optional `srs`,
  optional `store`, and optional `namespace`. References may be scalar text or a
  single `name` leaf.
- Attributes, unknown or duplicate fields, mixed content, processing
  instructions, DTDs, non-predefined entities, excessive depth, nodes, or bytes
  fail before mutation.
- List and detail XML escape catalog values and enforce the configured response
  byte limit.

## Consequences

Core feature-type automation can mix JSON and XML without bypassing identity or
CRS checks. Attribute schema discovery, native bounds and projection policy,
metadata, HTML, persistence restart evidence, and authenticated reference
differential remain pending, so REST-001 remains partial.
