# ADR 0089: REST style metadata XML profile

## Status

Accepted for workspace style metadata list/get/delete alongside the existing raw
SLD create/update path. Metadata create/update and additional style formats
remain partial.

## Context

The implemented style lifecycle deliberately separates catalog metadata from the
raw style document: raw SLD is created and updated through validated XML content,
while JSON exposes metadata and controls reference-aware deletion. XML metadata
support must not confuse a metadata document with executable SLD content.

## Decision

- `.xml` list and item GET return bounded metadata containing `name`, `filename`,
  and workspace. `.xml` DELETE shares reference and recursive-clear semantics
  with `.json` DELETE.
- `.sld` remains the only item representation accepted for raw style updates,
  and collection POST continues to require an explicit name and a validated SLD
  media type. Metadata XML is never interpreted as SLD.
- Metadata output escapes catalog values and enforces the configured response
  byte limit. Existing SLD parser limits and DTD/entity rejection remain the
  executable-style security boundary.

## Consequences

Automation can retrieve and delete style metadata in JSON or XML while raw SLD
round-trips remain unambiguous. Metadata create/update, global and alternate
styles, SLD 1.1 negotiation, extension formats, HTML, persistence restart
evidence, and authenticated reference differential remain pending, so REST-001
remains partial.
