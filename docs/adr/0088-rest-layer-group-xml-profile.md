# ADR 0088: REST layer-group XML profile

## Status

Accepted for workspace layer-group list/get/create/update/delete. Nested/global
groups and the broader layer-group metadata vocabulary remain partial.

## Context

Layer groups require ordered publishable and style lists with matching
cardinality. The JSON path validates every layer and style reference, publishes
atomically, and protects group identity. XML must preserve order, represent a
member's default style as an empty style element, and retain those invariants.

## Decision

- `.xml` collection and item paths share authorization, reference validation,
  catalog publication, generation, identity protection, and deletion with JSON.
- The bounded parser accepts `name`, optional `workspace`, required
  `publishables/published`, and optional `styles/style`. References may be scalar
  or a single `name` leaf; an empty `style` represents the member default.
- Safe self-closing elements are represented as empty bounded nodes and remain
  subject to attribute, depth, node, and byte limits. Empty required values are
  still rejected by their typed contracts.
- Unknown or duplicate singleton fields, mixed content, processing instructions,
  DTDs, and non-predefined entities fail before mutation. XML output preserves
  member/style order, escapes values, and enforces the response limit.

## Consequences

Core layer-group automation can mix JSON and XML without weakening graph
integrity. Nested/global groups, mode, root layer, bounds, metadata, HTML,
persistence restart evidence, and authenticated reference differential remain
pending, so REST-001 remains partial.
