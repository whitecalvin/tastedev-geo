# ADR 0142: Tile cache eviction is bounded and deterministic

## Context

The file cache enforced its aggregate quota by rejecting new tiles. It had no eviction policy,
allowed concurrent publishers to race the quota scan, and exposed neither occupancy nor eviction
metrics. Recursive accounting also followed filesystem symlinks.

## Decision

Serialize all cache publications and invalidations with a process-local mutation lock. Before an
atomic publication, scan only confined regular files, reject symlinks, and evict `.tile` entries in
oldest-modification-time order with canonical path as a deterministic tie-breaker until the new
entry fits. Sync each affected directory and keep saturating eviction and occupancy counters.
Corrupt-entry removal and layer invalidation update occupancy. Refuse to open an existing cache that
already exceeds its configured quota.

Expose label-free Prometheus eviction counter and occupancy gauge alongside hit, miss, error, and
write counters. Never expose cache roots, tile keys, layer names, payloads, or entry digests.

## Consequences

Concurrent publishers in one process cannot exceed the configured byte quota and new tiles can
replace older entries instead of failing solely because the cache is full. The policy is
oldest-published, not access-recency LRU, because reads intentionally do not mutate file metadata.
Multi-process quota coordination, distributed eviction, metatiling, and backend data-change
notifications remain outside this implementation and keep CACHE-001 partially compatible.
