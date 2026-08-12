# ADR 0149: Active cache revisions reject late stale publication

## Context

Revisioned keys prevent a new handler from reading an old tile, but deleting a layer directory
during reload was not sufficient reclamation. An old in-flight handler could finish rendering
after invalidation and publish its stale revision again, leaving unreachable entries until quota
eviction.

## Decision

The file cache maintains a process-local complete map of active layer revisions under the same
mutex that serializes publication, eviction, invalidation, and occupancy updates. Activating a new
complete map removes directories for revisions previously active in this process that changed or
were removed, rejects symlink or non-directory obstructions, syncs the cache root, and then swaps
the map.

Every publish checks the active revision while holding that mutex. A late inactive publisher is a
successful no-op: the already-rendered HTTP response remains available to its caller, but no stale
file is written and no write counter is incremented. Bootstrap activates the exact revision map
stored in the completed WMTS handler before that handler can be published.

## Consequences

If publication wins the mutex first, revision activation removes it; if activation wins first, the
old publication is suppressed. Thus no old in-process publisher can recreate a reclaimed revision.
The first activation after process start deliberately preserves persistent entries because the
process has no authoritative prior active map; matching keys remain reusable and unknown stale
entries are left to bounded quota eviction. Cross-process publishers and distributed caches still
require shared generation coordination.
