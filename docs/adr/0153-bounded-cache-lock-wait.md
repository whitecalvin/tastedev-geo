# ADR 0153: Cache mutation lock waits are bounded

## Context

A live but stalled process could retain the shared-root advisory lock indefinitely. Blocking lock
acquisition would then pin cache open or a request-side blocking worker without a cache-specific
terminal result.

## Decision

Use non-blocking exclusive lock attempts with the platform-specific contention error defined by
the lock library, a fixed 10 ms retry interval, and an explicit non-zero timeout capped at 60
seconds. The production constructor uses five seconds; a separate constructor accepts a bounded
timeout for controlled environments and tests. Time arithmetic is checked and all timeout or lock
errors map to the stable non-disclosing cache-unavailable error.

The subprocess rehearsal holds the real OS lock, requires a 50 ms configured open to fail within a
bounded window, terminates the owned child, and then requires the normal constructor to open the
same root successfully. The existing crash test still proves a waiter succeeds when the holder
terminates before the default deadline.

## Consequences

Lock contention cannot block cache mutation forever. A timed-out WMTS publication remains a
fail-closed cache write failure and is observable through the existing counter. The fixed polling
interval has no jitter, and the timeout is process configuration rather than a distributed lease;
network filesystem and cross-host behavior remain unsupported evidence.
