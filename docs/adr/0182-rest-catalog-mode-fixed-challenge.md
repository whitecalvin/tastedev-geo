# ADR 0182: fixed CHALLENGE catalog mode

## Status

Accepted for the core profile.

## Context

GeoServer catalog modes are `HIDE`, `CHALLENGE`, and `MIXED`. The pinned
`CatalogModeController` lets administrators read and mutate that mode. GeoServer-RS
currently authorizes service/operation resources before dispatch, exposes catalog and
capabilities metadata when their collection request is authorized, and challenges or
forbids direct data access without a matching grant. It does not yet perform per-layer
capabilities filtering.

That behavior is `CHALLENGE`; claiming `HIDE` or `MIXED` would be false until catalog
listing paths apply principal-specific filtering.

## Decision

- Add administrator-only JSON/XML GET aliases at `/rest/security/acl/catalog`.
- Return the exact map/XML value `CHALLENGE` and require the distinct
  `REST/catalog-mode` `Administer` action, not an ordinary REST read grant.
- Add that action only to the production administrator bootstrap and keep read/write
  actions denied for the resource.
- Accept idempotent JSON/XML PUT of `CHALLENGE` through bounded strict parsers. Reject
  DTD/entity, attributes, nesting, duplicates and unknown fields with 400; reject valid
  but unenforced `HIDE`, `MIXED`, or unknown modes with 422. The operation uses the same
  `Administer` action and does not mutate state.

## Consequences

The management response now describes actual authorization behavior and cannot be
changed into an unenforced mode. HIDE/MIXED activation, mode persistence, per-principal
capabilities filtering, and authenticated live differential evidence remain pending;
therefore `REST-DISC-040` and `REST-001` stay partial.
