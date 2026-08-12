# ADR 0243: Reserve WFS mutation targets across datastore commit

## Context

Transaction target IDs were resolved inside the datastore transaction and checked against active
feature leases before mutation. The check returned a boolean and released the lock backend's
synchronization boundary immediately. A concurrent `LockFeature` could therefore acquire one of
those targets after authorization but before the datastore commit, making the new lease appear to
protect a feature while an already-authorized writer was still changing it.

## Decision

`FeatureLockBackend::begin_mutation` atomically authorizes and reserves every resolved Update/Delete
target. The opaque permit remains live through all datastore mutations and commit or rollback, and
`end_mutation` releases it afterward. Lock acquisition and another mutation permit both fail closed
when any target is reserved. Insert-only transactions issue an empty permit because no pre-existing
feature ID can be reserved.

The process-local backend stores per-feature reservations under the same mutex as leases. The
PostGIS backend adds an operator-created mutation-reservation table and creates, checks, and removes
rows inside the existing advisory-serialized lock-operation boundary. Reservations expire after a
bounded 60 seconds, twice the HTTP request timeout, so cancellation, process loss, or cleanup failure
cannot strand a feature indefinitely.

Permit cleanup retries only operational errors at most three times on commit, rollback, and failed
commit paths. If datastore commit succeeds but all cleanup attempts fail, the server keeps the
successful standard WFS response and increments
`geoserver_wfs_deferred_mutation_permit_releases_total`; returning an error would invite a duplicate
mutation retry. The reservation remains fail-closed until expiry. Public responses and metrics never
include permit IDs, owners, feature IDs, connection data, or backend diagnostics.

## Consequences

Cooperating Rust writers can no longer race a new feature lease between authorization and commit,
including across instances using the same durable PostGIS reservation tables. The schema migration
now requires the mutation table and its expiry and permit indexes before backend activation.

This does not make the datastore transaction and lock database one distributed transaction.
Non-cooperating external writers can still bypass the lease backend, and `GetFeatureWithLock` still
has a separate query-to-lease resource boundary. Live shared-table multi-process, restart, cleanup
failure, reference differential, and external-writer evidence remain required before WFS locking is
complete.
