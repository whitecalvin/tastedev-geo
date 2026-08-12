# ADR 0084: REST coverage-store XML profile

## Status

Accepted for core GeoTIFF coverage-store list/get/create/update/delete. Other
raster store types and the broader REST coverage vocabulary remain partial.

## Context

The core raster REST path already confined GeoTIFF sources to the configured
data directory and redacted source paths in JSON. XML automation needs the same
boundary and atomic mutation semantics without widening accepted source types.

## Decision

- `.xml` collection and item paths share authorization and catalog publication
  with JSON. XML writes require `application/xml` or `text/xml`.
- A bounded XML parser accepts only `name`, optional `workspace`, optional
  `type`, and optional `url`; unsafe XML structure fails before mutation.
- Create still requires `GeoTIFF`, a canonical data-directory-confined URL, and
  successful bounded GeoTIFF opening. Update applies the same checks when its
  URL changes.
- Detail XML always emits `[redacted]` instead of the source URL and applies the
  configured response limit.

## Consequences

Core GeoTIFF coverage stores can be managed through JSON or XML without exposing
filesystem locations. Remote COG, mosaic and image stores, upload/configure,
HTML, durable restart evidence, and authenticated reference differential remain
pending, so REST-001 remains partial.
