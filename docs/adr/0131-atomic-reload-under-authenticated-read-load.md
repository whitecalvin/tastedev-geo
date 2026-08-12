# ADR 0131: Reload-under-load rehearsal keeps credentials in process memory

## Context

Sequential reload timing proved generation and pre/post continuity but did not prove that publication
overlaps active reads. Passing bearer values on a sampler command line or storing them in evidence
would violate the credential boundary.

## Decision

Start one owned candidate with random reader and administrator bearer credentials held only in the
parent process and child environment. Launch a bounded set of in-process thread jobs that repeatedly
issue authenticated WMS GetMap reads, then perform authenticated administrative reloads while those
jobs run. Require every reload interval to intersect the aggregate observed read interval, every
generation to increase exactly once, zero read errors, exact request cardinality, and a successful
reader probe after the load.

Worker results contain only counts and monotonic timestamps. Serialize only counts, reload duration
percentiles, final generation, overlap and continuity booleans, and `release_evidence: false`. Clear
credential references, remove jobs, and stop the owned candidate.

## Consequences

Atomic catalog publication remains available during a short authenticated raster-read load. This
does not prove production catalog size, mixed service/write traffic, watcher reload, reference
behavior, sustained load, distributed replicas, connection draining, approved reload latency, or
release endurance.
