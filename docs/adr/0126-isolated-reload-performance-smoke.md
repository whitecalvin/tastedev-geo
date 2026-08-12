# ADR 0126: Reload timing uses ephemeral child-process credentials

## Context

The performance profile requires configuration reload time, but the normal public smoke process uses
anonymous reads and cannot authorize the administrative reload endpoint. Persisting a test token in
the repository, command output, environment file, or evidence would violate the secret boundary.

## Decision

Run reload timing in a separate candidate process. Generate independent random reader and
administrator bearer credentials in memory, pass them only to the child environment, and clear the
parent references during cleanup. Do not print or serialize either value.

Perform a reader-authorized WMS capabilities request before the test, then three administrator reloads.
Measure each request from Stopwatch ticks in microseconds, require HTTP success, require generation to
increase exactly once per reload, and require a successful reader request after every publication.
Store raw durations, nearest-rank p50/p95/p99, final generation, and continuity only. Mark the result
as non-release evidence.

## Consequences

The configured data directory can be re-imported and atomically published repeatedly while reads
remain available, with reproducible local timing. This does not measure reference GeoServer reload,
large production catalogs, concurrent mutation/load, watcher debounce, durable-state recovery, or an
approved reload SLO.
