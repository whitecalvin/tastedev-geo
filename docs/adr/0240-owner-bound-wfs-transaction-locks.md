# ADR 0240: WFS transactions authorize owner-bound feature locks

## Context

The WFS 2.0 Transaction parser and LockFeature service previously operated independently. A client
could obtain a feature lease, but Transaction did not consume `lockId` and an update without a token
could ignore an active application lease. Accepting the parameter without checking its authenticated
owner and every affected feature would make the locking contract misleading.

## Decision

The bounded Transaction XML profile accepts an optional safe `lockId` of at most 512 characters and
continues to accept only `releaseAction=ALL`. When locking is enabled, the HTTP handler requires an
authenticated principal and passes that subject to the transaction executor.

Before the first mutation, Update and Delete targets are resolved through the already-open datastore
transaction. The result is bounded by the request feature limit, de-duplicated as `(type, feature-id)`
keys, and checked by the configured lock backend. With `lockId`, the exact token must belong to the
authenticated owner and cover every resolved key. Without `lockId`, none of those keys may have an
active lease. Failure explicitly rolls the datastore transaction back before any mutation. Insert
does not require a lease on a non-existing feature, but a supplied token must still belong to the
authenticated owner.

The process-local manager and the PostGIS backend implement the same authorization contract. The
PostGIS implementation serializes authorization with lease operations, removes expired leases, and
checks token, owner, and feature key together. After a successful datastore commit,
`releaseAction=ALL` releases the supplied token.

The backend contract also distinguishes a missing/non-owned token from an operational release
failure. Transaction and cleanup paths retry only operational failures, at most three immediate
attempts. PostGIS preserves database execution failures through this checked interface instead of
collapsing them into `false`.

## Consequences

WFS updates and deletes can no longer bypass active Rust-managed leases, and a token cannot be used
by another authenticated subject or for an uncovered feature. The target lookup and mutations share
one datastore transaction, so authorization is based on the same database snapshot used by writes.

The datastore transaction and lock backend are not one distributed atomic resource. Bounded retries
reduce transient release failures. ADR 0242 ensures that retry exhaustion after commit is reported
as a successful mutation with an internal deferred-release signal; the durable bounded lease remains
fail-closed until expiry instead of inviting a duplicate client retry. Immediate reconciliation is
still an operational evidence gap and must not be reported as distributed atomic completion. Writers
outside this application can also ignore these leases.
Multi-process live PostGIS evidence, release-failure recovery, and reference differential remain
pending. ADR 0241 adds the bounded GetFeatureWithLock profile without changing these cross-resource
limits. Secrets, connection strings, and backend diagnostics are never included in public errors or
evidence.

ADR 0244 extends the post-commit contract with `releaseAction=SOME`: only the transaction's resolved
mutation keys are removed, while unused leases remain under the same owner-bound token.
