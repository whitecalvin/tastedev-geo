# ADR 0125: Tile cache outcomes use process-local bounded counters

## Context

The tile cache verified checksums, removed corrupt entries, prevented duplicate rendering with
single-flight coordination, and supported invalidation, but operators could not observe hit, miss,
write, or error outcomes. Performance evidence therefore could not distinguish rendered tiles from
cache reuse.

## Decision

Record saturating atomic counters for public cache lookups, successful new writes, and lookup errors.
A missing or corrupt entry is a miss; a verified payload is a hit. Internal existence checks during
`put` use an uncounted lookup so request outcome counters are not inflated. Export four unlabeled
Prometheus counters through `/metrics` only when a cache is configured.

The performance smoke creates a validated absolute temporary cache outside the source data directory,
requires at least one miss and hit, exactly one write for the repeated WMTS key, and zero errors, then
removes only that validated temporary directory. The aggregate evidence stores counter values but no
cache path, layer, style, endpoint, or query.

## Consequences

Operators and performance tests can distinguish cache population and reuse without unbounded label
cardinality. Counters reset on process restart and do not provide per-layer attribution, cache byte
occupancy, eviction duration, or distributed cache statistics; those remain separate operational
requirements.
