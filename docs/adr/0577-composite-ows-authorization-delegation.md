# ADR 0577: Composite OWS authorization delegation

## Status

Accepted on 2026-09-20.

## Context

Attempt 47 reused the source-bound candidate from revision
`4817fc7c42eb9b9571cc5cfb392827d76a0c0b2d` without rebuilding it. Catalog admission, fixture
startup, database readiness and the combined WFS 1.0 inventory passed. The WFS 2.0 invalid-feature
authenticated preflight then returned `OperationNotSupported` instead of the transaction-specific
`InvalidValue` response, before any official suite was invoked.

The transaction resolver already mapped an unknown inserted feature type to `InvalidValue`, and a
direct `WfsOwsHandler` HTTP regression covered the exact stale-query XML POST. Production bootstrap,
however, exposes `CatalogOwsHandler`. That composite delegated `handle` but inherited the default
empty `authorization_resource_names` implementation. The production path therefore skipped WFS
transaction resource validation during authorization and reached the unavailable transaction
execution boundary.

## Decision

`CatalogOwsHandler` delegates authorization resource resolution to the child selected by the parsed
service, just as it delegates request execution. The WFS child remains the authority for QName,
stored-query and lock-token canonicalization and for transaction-specific exception mapping.

A regression boots the composite runtime, enables the WFS 2.0.2 profile and submits the exact
invalid insert body to a URL retaining `REQUEST=GetCapabilities`. It requires HTTP 400 with
`InvalidValue`. This distinguishes the production composite path from direct handler-only tests.

## Consequences

- Unknown transaction resources fail at the authorization boundary with the WFS transaction error
  contract.
- Future child-handler authorization rules cannot be silently bypassed by the composite runtime.
- The Rust source change invalidates the Attempt 47 binary. A new source-bound optimized candidate
  and a new zero-state attempt require separate exactly-once authorization.
- Attempt 47 remains preserved and must not be resumed or rerun.
