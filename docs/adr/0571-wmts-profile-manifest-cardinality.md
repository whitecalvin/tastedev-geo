# ADR 0571: WMTS profile manifest cardinality

## Status

Accepted locally after exact-v0.1.3 OGC Attempt 40 stopped during data preparation.

## Context

The zero-state initializer first copied 227 bounded files from the preserved combined OGC data tree.
The WMTS dimension materializer then correctly added `tastegeo-wmts-dimensions.json`, producing 228
files and two dimension definitions. The initializer nevertheless required the resulting tree to
retain the source file count and rejected the expected profile-owned manifest.

No PostGIS container or volume existed, authenticated preflight did not start and no official suite
was invoked. Attempt 40 and its logs are immutable failed evidence and must not be resumed.

## Decision

- A WMTS-profile data tree must contain exactly one more file than its pristine source.
- The sole added file must be `tastegeo-wmts-dimensions.json`.
- Excluding that manifest, the destination file count and aggregate digest must remain byte-identical
  to the pristine copy result.
- Preserve Attempt 40 and require a new separately authorized zero-state Attempt 41.
- Do not weaken any official suite cardinality or applicability expectation.

## Evidence

- `docs/evidence/exact-v0.1.3-ogc-attempt40-failure.json`
- `tools/test-exact-v013-ogc-attempt40-failure.ps1`
- `tools/test-wfs20-cite-data-dir-initializer.ps1`

