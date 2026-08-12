# ADR 0128: Cache corruption recovery is rehearsed only in an isolated temporary root

## Context

Checksum and truncation handling had unit coverage, but the fault gate also needs evidence that the
live WMTS path detects a damaged entry, regenerates it, and continues serving an identical tile.
Injecting corruption into an operator cache or the configured data directory is unsafe.

## Decision

Start an isolated candidate with a newly generated cache directory under the operating-system
temporary root, explicitly prove that this root is outside the configured data directory, and issue
one WMTS request to create exactly one entry. Resolve that entry beneath the validated temporary
root and replace it with a short invalid payload. Require the next request to regenerate a
byte-identical tile and the following request to hit the repopulated cache.

Use the unlabeled operational counters to require at least one hit, at least two misses, exactly two
writes, and zero cache errors. Record only recovery duration and outcome booleans, set
`release_evidence: false`, stop the owned child, and remove the validated temporary root.

## Consequences

The live single-process WMTS path recovers from one corrupt entry without changing the response.
This does not prove directory-wide corruption, metadata or permission faults, quota exhaustion,
concurrent readers during corruption, eviction, distributed cache coordination, durable storage,
container restart, reference parity, or an approved recovery SLO.
