# ADR 0267: Owner-bound lock token resource authorization

## Status

Accepted for process-local and PostGIS lock backends; live shared-table evidence remains on hold.

## Decision

OWS protocol-specific resource resolution is asynchronous and runs after authentication but before
policy evaluation. It receives the authenticated principal so opaque lock tokens can be resolved
without exposing another owner's leases.

`FeatureLockBackend` provides a bounded, non-refreshing `token_feature_keys` lookup. The process-local
implementation purges expired state and returns only leases owned by the supplied subject. The
PostGIS implementation performs the same owner-bound lookup under the existing serialized lock-table
transaction and enforces the configured feature ceiling. Missing, expired, foreign, empty, unsafe,
or backend-failed tokens all fail closed without distinguishing their cause publicly.

For token-only `LockFeature` refresh and `ReleaseLock`, the WFS handler maps every returned type to an
exact published catalog identity, deduplicates it under the common 256-resource ceiling, and requires
the authenticated principal's write grant for every layer before refresh or release execution. The
XML mutation envelope carries only the bounded root `lockId`; it does not inspect filters or values.

## Consequences

- A layer-specific grant can refresh or release its own token without requiring a service-wide grant.
- A foreign token cannot be used as a resource oracle and returns the same bounded `LOCKID` failure.
- Multi-layer tokens are authorized conjunctively and cannot be truncated at the resource ceiling.
- Custom lock backends that do not implement owner-bound token lookup fail closed for token-only
  authorization.
- Authenticated HTTP evidence covers acquire, refresh, release, post-release absence, and foreign
  owner rejection. PostGIS temporary-table coverage includes owner-bound key lookup when available.
