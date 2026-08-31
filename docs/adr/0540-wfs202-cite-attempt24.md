# ADR 0540: WFS 2.0.2 CITE attempt 24

## Status

Accepted on 2026-08-31.

## Context

Attempt 24 was the first fresh attempt after aligning the official runner with fixture runtime
metadata schema version 2. It reused the digest-bound ETS 1.43 v3 artifact and required every
Docker publication, PostgreSQL and authenticated candidate admission gate to pass before one
official execution.

All admission gates passed. The official suite executed exactly once and reported 183 total, 181
passed, 2 failed and 0 skipped. EARL independently records the same cardinality.

The two failures both returned HTTP 400 `OperationProcessingFailed`:

- `GetFeatureWithLockTests#lockSomeFeatures`, using a `ResourceId` query for
  `AggregateGeoFeature.f010`.
- `SpatialJoinTests#joinWithIntersects`, using two instances of `PrimitiveGeoFeature` and
  `surfaceProperty`/`curveProperty` value references.

## Decision

- Preserve attempt 24 as an official failed observation and do not retry it.
- Do not relax applicability or acceptance policy: both tests executed and are required.
- Treat the remaining work as two native WFS request-processing defects, not fixture admission,
  Docker publication, authentication, temporal-filter or harness failures.
- Require focused request/SQL/lock diagnostics and local regressions before authorizing a later
  zero-state official attempt.

## Evidence

- `.runtime/wfs20-cite-attempt-24/candidate/evidence/official-attempt24-observation.json`
- `.runtime/ogc-cite-observation-wfs20-a24-r1/execution-manifest.json`
- `.runtime/ogc-cite-observation-wfs20-a24-r1/earl-results.rdf`
- `.runtime/ogc-cite-observation-wfs20-a24-r1/ctl-summary.xml`
- `.runtime/ogc-cite-observation-wfs20-a24-r1/runner.log.sanitized.txt`

Source, Cargo.lock, binary, execution tools and harness bindings passed. The candidate, fixture,
container, volume and logs remain preserved. No GitHub workflow, signing action or revision 4 test
was executed.
