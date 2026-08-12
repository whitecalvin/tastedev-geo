# ADR 0151: Shared-root mutations use an OS advisory lock

## Context

The process-local mutex could not serialize quota scans, eviction, revision activation, manifest
replacement, corruption removal, or invalidation across two server processes sharing one cache
root. A stale process could also publish an old revision after another process advanced the
manifest.

## Decision

Create a fixed empty mutation-lock file in the cache root, reject linked, non-regular, or non-empty
lock objects, and hold a cross-platform exclusive advisory lock for every filesystem mutation and
for the initial manifest/occupancy scan. Always acquire the process mutex before the OS lock.
Exclude the lock file from tile quota occupancy.

While holding the OS lock, publication reloads the checksum-verified manifest and requires both
its process-active revision and the on-disk revision to match. A stale publication is a successful
no-op. Activation performs compare-and-swap conflict checks: if another handle advanced the
manifest to a third state, a stale handle cannot overwrite it, but it may join the already active
on-disk revision.

## Consequences

Independent handles on one filesystem serialize aggregate quota enforcement and revision state.
Advisory locks are released by the OS when a process exits, avoiding persistent owner tokens. All
cooperating writers must use this implementation; hostile or legacy writers can still bypass an
advisory lock. The current automated test uses independent file descriptions in one test process;
an actual subprocess crash/recovery rehearsal, network filesystems, cross-host consensus, and a
distributed cache generation lease remain pending release evidence.
