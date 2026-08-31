# ADR 0562: Materialize the two-dimension WMTS CITE fixture from the validated example

## Status

Accepted locally on 2026-09-01. Official WMTS cardinality remains HOLD.

## Context

Attempt 38 proved that the Attempt 37 runtime-path defect was resolved, then stopped during
candidate readiness. The copied `tastegeo-wmts-dimensions.json` did not match the catalog fixture
contract: it omitted `schema_version` and nested dimensions under an unsupported object. The
catalog importer therefore failed closed with the stable `OWS bootstrap failed` boundary. The
official TEAM Engine suite was never invoked.

## Decision

- Materialize the attempt-local fixture only from the repository's validated two-dimension example.
- Bind the example to the published `sf:PrimitiveGeoFeature` layer without changing dimension
  meaning.
- Require schema version 1, exactly TIME and ELEVATION, at least two values per dimension, and a
  non-empty default before replacing the attempt-local file.
- Restrict application to a prepared attempt under `.runtime`; reject linked and invalid targets.
- Record a create-new invocation marker and SHA-256 manifest before candidate admission.
- Never reuse Attempt 38. A subsequent official run requires a new zero-state attempt and separate
  exactly-once approval.

## Verification

The materializer self-test and PowerShell parser pass. Attempt 38 remains preserved with one build,
one fixture start, one failed authenticated preflight, and zero official suite invocations. Secret
pattern inspection reports zero hits.
