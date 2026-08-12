# ADR 0175: bounded static REST index

## Status

Accepted for the core profile.

## Context

The pinned GeoServer `IndexController` serves HTML at `/rest`, `/rest.html`,
`/rest/index`, and `/rest/index.html`. It discovers registered literal GET mappings,
sorts and de-duplicates them, excludes templated mappings, and relies on the REST
security chain to reject anonymous requests.

Runtime reflection over the complete Axum router is neither required nor desirable:
it could accidentally disclose operational or future routes. The first release also
does not implement every GeoServer REST controller.

## Decision

- Serve the four compatible HTML aliases after an explicit default-deny `REST/index`
  read authorization check.
- Render a reviewed, sorted, unique compile-time list containing only literal GET
  routes in the implemented core REST profile.
- Never include templated catalog paths, operational health/metrics routes, write-only
  routes, host paths, environment data, or authentication details.
- Bound the response to 64 KiB and use constant HTML-safe route strings.
- Audit allowed and denied requests through the shared bounded REST audit path.

## Consequences

The index is deterministic and cannot expand because a dependency registers a route.
It is truthful for the reviewed core profile, but it is not yet dynamically equivalent
to every GeoServer extension route. Extension/plugin discovery and authenticated live
differential evidence remain pending, so `REST-DISC-001` and `REST-001` stay partial.
