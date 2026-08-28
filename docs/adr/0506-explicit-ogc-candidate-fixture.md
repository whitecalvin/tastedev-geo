# ADR 0506: Select the isolated OGC fixture explicitly

## Status

Accepted.

## Context

The ordered CITE profile has fixed applicability cardinality for one preserved combined vector and
raster fixture. Reusing a shared GeoServer data directory after another workspace was added caused
WMS 1.1 to execute and pass 128 tests instead of the contracted 88. The runner correctly failed the
cardinality gate, but its environment-file-only interface made the isolated fixture awkward to
select without copying secret-bearing settings.

## Decision

Add `-CandidateDataDirectory` to the candidate-set and console runners. It accepts only an absolute,
existing, non-link directory and applies only to the owned candidate process. Reference and PostGIS
settings continue to come from the unchanged private environment file. The path and its contents are
not written into execution evidence.

## Consequences

Failed runs against a changed shared catalog remain preserved and cannot be spliced. The fixed suite
totals are not relaxed. A new exact-source run must name the preserved isolated fixture explicitly.
