# ADR 0185: service-settings GET negotiation

## Status

Accepted as partial core-profile compatibility.

## Context

The pinned generic `ServiceSettingsController` maps GET to extensionless global and
workspace service settings and produces JSON, XML, or HTML. WMS, WFS, WMTS, and WCS
inherit that mapping while defining their own PUT mappings. GeoServer-RS already had
global JSON/XML GET and atomic PUT handlers, but its extensionless routes were PUT-only
and its read handlers ignored `Accept`.

## Decision

- Route extensionless global WMS, WFS, WMTS, and WCS settings to both GET and PUT.
- For GET, explicit `.json` and `.xml` extensions take precedence; otherwise negotiate
  JSON, XML, or HTML from `Accept`, with HTML as the reference-compatible default.
- Render HTML from the same immutable runtime settings snapshot and escape every text
  field. Preserve the existing response ceiling, authorization collection, audit, and
  atomic update behavior.
- Keep write representation selection based on the request path and `Content-Type`;
  read negotiation must not weaken strict PUT media validation.

## Consequences

The four global service settings controllers now expose the inherited reference GET
route and all three response families without changing mutation semantics. Workspace
service settings create/delete/inheritance, complete service-specific fields,
persistence, and authenticated reference differential evidence remain pending, so the
controller and aggregate REST rows stay partial.

