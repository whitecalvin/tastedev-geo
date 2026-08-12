# ADR 0143: Release evidence pairs tile-cache behavior

## Context

Candidate-only cache counters do not establish GeoServer parity, and aggregate HTTP latency hides
hit, miss, error, eviction, and occupancy regressions. Evidence must not expose cache identifiers or
payloads.

## Decision

Require equal lookup counts. For each side, require hit plus miss plus error to equal lookups and
positive raw hit/miss duration vectors to match their outcome counts. Require positive writes,
evictions no greater than writes, and positive peak occupancy. Enforce absolute candidate and paired
relative hit/miss p95/p99 limits, cache error rate, candidate hit-ratio floor and reference loss,
eviction/write ratio and increase, and candidate absolute/relative peak occupancy. Serialize only
counts, microseconds, bytes, and integer basis points.

## Consequences

Collectors must use identical warm-up, lookup manifest, quota, eviction policy, storage class, and
cache lifecycle. Root paths, keys, layer names, entry digests, and payloads are prohibited. Existing
candidate-only smoke remains non-release evidence; controlled paired measurements and approved SLOs
are still required.
