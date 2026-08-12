# ADR 0090: REST service settings XML profile

## Status

Accepted for the global WMS, WFS, WMTS, and WCS core settings profile. Workspace
settings, extended metadata, HTML, and authenticated reference differential remain
partial.

## Context

The live service settings lifecycle already provided default-deny JSON reads and
atomic updates. GeoServer administration clients also use explicit XML resource
paths, so the same validated mutation boundary needs a bounded XML contract without
changing the legacy extensionless JSON update path.

## Decision

- `/rest/services/{wms,wfs,wmts,wcs}/settings.xml` supports GET and PUT, while
  `.json` supports GET and PUT and the extensionless PUT remains JSON compatible.
- The common XML profile accepts only `id`, `enabled`, `name`, `title`, and
  `abstract`. WFS additionally accepts `serviceLevel` and `maxFeatures`.
- XML parsing uses the shared bounded tree parser and rejects attributes, unknown or
  duplicate elements, DTD/entity/processing-instruction input, invalid booleans,
  excessive depth/nodes, and oversized bodies. Output is escaped and byte-capped.
- Explicit representation paths require the matching request media type. Existing
  service identity, service-level and limit validation runs before durable commit
  and complete-snapshot publication, preserving the previous state on failure.
- Both representations use the same default-deny REST authorization and update the
  live capabilities/runtime settings only after validation succeeds.

## Consequences

Core global service settings can round-trip as bounded JSON or XML without splitting
authorization or atomicity semantics. Workspace-scoped settings, detailed service
metadata, HTML, persistence/restart evidence, and authenticated reference-server
differential remain pending, so REST-001 remains partial.
