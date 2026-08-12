# ADR 0179: effective inherited workspace settings read profile

## Status

Accepted for the core profile.

## Context

The pinned `LocalSettingsController` provides workspace settings GET and full CRUD.
When no local settings object exists GeoServer returns a default non-verbose settings
object. GeoServer-RS currently has no workspace settings override snapshot; all
workspaces inherit the effective global UTF-8 and non-verbose error behavior.

## Decision

- Add authenticated JSON, XML, and HTML GET aliases below
  `/rest/workspaces/{workspace}/settings`.
- Require a workspace-scoped default-deny `REST/settings` read grant and verify the
  workspace exists in the active immutable catalog snapshot.
- Return workspace identity plus only the effective inherited UTF-8, `verbose=false`,
  and `verboseExceptions=false` values.
- Omit decimal, proxy/online resource, contact, and other values not enforced by the
  current runtime. Unknown workspaces return 404 without reflecting path data.
- Do not expose POST, PUT, or DELETE until workspace overrides have bounded parsing,
  atomic durable publication, complete execution integration, and rollback evidence.

## Consequences

The read path matches current effective behavior without inventing a local override.
Workspace settings CRUD, inheritance/override transitions, contact and formatting
integration, and authenticated live differential evidence remain pending, so
`REST-DISC-033` and `REST-001` stay partial.
