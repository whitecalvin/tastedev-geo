# ADR 0029: LockFeature actions, refresh, and backend boundary

## Status

Accepted for protocol and process-local semantics. Durable production backend remains pending.

## Decision

- WFS 2.0 `lockAction=ALL` remains atomic: any conflict releases/no-ops the attempted acquisition and returns an error. `lockAction=SOME` acquires each currently available feature and returns every conflict in `FeaturesNotLocked` under the same bounded token.
- Empty `SOME` acquisitions still create an owner-bound, expiring token so the response and later release remain well-defined. Active token count is bounded independently from active feature count to prevent conflict-only token exhaustion.
- Lock tokens and feature leases share one mutex-protected state, expiry cleanup, owner identity, and duration. Refresh extends the token and all associated feature leases using the original duration; another owner, unknown token, expired token, or excessive duration is rejected without disclosure.
- WFS 2.0 renewal uses the GeoServer-observed `LockFeature lockId="..."` form with no query. The parser distinguishes acquisition from renewal, and the authenticated handler applies refresh only after the common write authorization boundary.
- The pre-authorization XML envelope accepts only bounded mutation-root metadata, including `lockAction` and an empty renewal element; it does not interpret filters, feature IDs, or token ownership.
- WFS execution depends on the asynchronous `FeatureLockBackend` trait. The server accepts an injected backend, while the default remains `FeatureLockManager`. Async acquire/refresh/release allow a future durable PostGIS implementation to perform database I/O without blocking executor threads.

## Consequences

The core process now matches reference `ALL`/`SOME`, locked/not-locked response, owner-bound refresh, and release behavior for a bounded multi-query/type profile. Every resolved `(type_name, feature_id)` key is submitted to one backend acquisition, so `ALL` remains atomic across queries and `SOME` reports the exact cross-type subset. Restart/reload loss and replica coordination are not solved by this ADR, so LockFeature and routed WFS-T remain unadvertised in the production profile until a durable backend passes multi-process expiry, takeover, rollback, and recovery tests.
