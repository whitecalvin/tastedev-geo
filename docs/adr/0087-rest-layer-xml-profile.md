# ADR 0087: REST layer XML profile

## Status

Accepted for workspace layer list/get/update/delete. Alternate styles and the
broader layer metadata vocabulary remain partial.

## Context

Layers are published by feature-type or coverage creation rather than a direct
layer create endpoint. The JSON layer path updates default style and queryability
while enforcing immutable identity, style existence, and recursive resource
deletion. XML must preserve these invariants.

## Decision

- `.xml` list, item, update, and delete paths share authorization, validation,
  catalog publication, generation headers, and recursive deletion with JSON.
- The bounded update parser accepts only optional `name`, `defaultStyle`, and
  `queryable`; style may be scalar text or a single `name` leaf, and queryability
  accepts only exact `true` or `false`.
- Resource is output-only and cannot be reassigned through XML. Attributes,
  unknown or duplicate fields, mixed content, processing instructions, DTDs,
  non-predefined entities, excessive depth, nodes, or bytes fail before mutation.
- List and detail XML escape catalog values and enforce the response byte limit.

## Consequences

Core layer automation can use XML without bypassing style or resource identity
checks. Alternate styles, advertised/enabled/opaque flags, metadata, HTML,
persistence restart evidence, and authenticated reference differential remain
pending, so REST-001 remains partial.
