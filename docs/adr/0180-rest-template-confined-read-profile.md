# ADR 0180: confined global and workspace template read profile

## Status

Accepted for the core profile.

## Context

The pinned `TemplateController` lists, reads, writes, and deletes FreeMarker templates
at global, workspace, store, and resource scopes. Templates live in the data directory
and may contain executable server-side template expressions, so traversal and mutation
boundaries are security-sensitive.

The first GeoServer-RS release imports the source data directory read-only. Its REST
resource profile already provides canonical-root confinement and deadline-cancelled
bounded file streaming.

## Decision

- Implement authenticated list and direct GET for global and workspace `.ftl` templates.
- Global templates resolve below `workspaces/`; workspace templates resolve below the
  matching active catalog workspace. Workspace requests require workspace-scoped
  `REST/templates` read grants and catalog membership.
- Require a single bounded `.ftl` filename with no separator, drive marker, or control
  character. Canonicalized files must remain beneath the configured data-directory root.
- List only regular `.ftl` files, cap entries at 10,000, sort names, and provide bounded
  HTML/JSON/XML representations. Direct files use `text/ftl` and the common 64 KiB,
  capacity-two, deadline-cancelled stream with a configured total ceiling.
- Do not evaluate templates through REST and do not implement PUT/DELETE while the
  source data directory remains read-only. Store/resource scopes await complete catalog
  mapping and matching tests.

## Consequences

Global and workspace templates can be inspected without path escape or source mutation.
Store/feature-type/coverage scopes, writable runtime overlays, create/update/delete,
template evaluation compatibility, and authenticated live differential evidence remain
pending. `REST-DISC-025` and `REST-001` therefore stay partial.
