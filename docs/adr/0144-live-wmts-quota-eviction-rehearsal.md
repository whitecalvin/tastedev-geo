# ADR 0144: Rehearse quota eviction through live WMTS

## Context

Unit tests prove file-cache eviction but not the public WMTS render, single-flight, atomic publish,
metric, and integrity path. Hard-coded coordinates or assumed tile sizes would make a live rehearsal
fixture-specific and brittle.

## Decision

Use an owned isolated probe process to discover two valid distinct coordinates from bounded WMTS
capabilities and measure response/entry sizes only in memory. Stop it, start a clean owned process
with a quota that admits either entry but not both, and request A, B, B, A. Require byte equality with
the probe, exactly one retained entry, three writes, two evictions, one hit, six misses, zero errors,
and positive occupancy within quota. Six misses are expected because each of the three HTTP misses
performs a second lookup after acquiring the single-flight lock.

Store only non-secret aggregate outcomes with `release_evidence: false`. Never serialize request
URIs, cache paths, keys, tile sizes, entry digests, payloads, credentials, or connection data. Remove
both temporary roots and stop both owned processes even on failure.

## Consequences

The full candidate WMTS eviction path is locally reproducible without modifying the source data
directory. This remains a short, single-process, candidate-only rehearsal; it does not prove paired
GeoServer performance, multi-process/distributed eviction, storage exhaustion, or an approved SLO.
