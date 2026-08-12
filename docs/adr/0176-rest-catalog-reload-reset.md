# ADR 0176: authenticated REST reload and reset lifecycle boundaries

## Status

Accepted for the core profile.

## Context

The pinned `CatalogReloadController` accepts `POST` and `PUT` on `/rest/reload`
and `/rest/reset`, returning an empty successful response. GeoServer reload first
resets resource and CRS caches and then reloads configuration; reset only discards
those runtime caches.

GeoServer-RS already has a serialized, validate-before-publish data-directory reload
trigger. Failed rebuilds preserve the active immutable catalog/handler snapshot. The
current core CRS registry and catalogs are immutable snapshots, while datastore
resources are opened within bounded requests; there is no separate mutable Java-style
resource pool to dispose.

## Decision

- Add both `POST` and `PUT` aliases with distinct default-deny `REST/reload` and
  `REST/reset` write grants.
- `/rest/reload` invokes exactly one configured atomic reload trigger. Missing triggers
  return 503 and failed reloads return a non-disclosing 500; neither path reports
  environment values or filesystem details.
- Successful reload returns 200 with an empty body, matching the controller contract.
- `/rest/reset` does not reload configuration. In the current stateless core runtime it
  is an explicit successful no-op after authorization and audit. Future cache-bearing
  backends must attach bounded reset hooks before claiming their caches are covered.
- Shared request-size, timeout, concurrency, browser cross-origin write rejection, and
  audit controls apply to both endpoints.

## Consequences

Reload now exposes the already verified atomic publication path through the compatible
REST location, and reset cannot accidentally turn into a configuration reload. Dynamic
plugin lifecycle callbacks, future backend cache reset hooks, and authenticated live
differential evidence remain pending, so `REST-DISC-031` and `REST-001` stay partial.
