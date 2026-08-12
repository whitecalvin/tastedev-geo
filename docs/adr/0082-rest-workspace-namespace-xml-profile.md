# ADR 0082: REST workspace and namespace XML profile

## Status

Accepted for workspace and namespace list/get/create/update/delete. Other REST
resources and HTML remain partial.

## Context

The core REST catalog profile supported JSON only, while GeoServer exposes the
same workspace and namespace resources with `.xml` representations. Reference
source tests define the mutation envelopes as `workspace/name` and
`namespace/prefix,uri` and expose scalar workspace and namespace collection
members.

## Decision

- `.json` and `.xml` paths select their representation explicitly.
- XML writes require `application/xml` or `text/xml`; mismatched media types
  return 415 before parsing.
- A bounded streaming parser accepts only the exact root and allowlisted leaf
  fields. Duplicate, unknown, nested, attributed, empty, or oversized documents,
  processing instructions, DTDs, and non-predefined entities fail closed.
- XML output escapes all text and applies the configured response byte limit.
- XML and JSON mutations use the same authorization, validated catalog snapshot,
  durable publication gate, status codes, and generation headers.

## Consequences

Existing GeoServer automation using workspace or namespace XML can use the core
CRUD paths. Workspace detail currently omits GeoServer's linked store collections,
and authenticated live-reference differential is unavailable in the current
environment, so REST-001 remains partial.

