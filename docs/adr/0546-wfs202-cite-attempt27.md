# ADR 0546: WFS 2.0.2 CITE attempt 27

## Status

Accepted on 2026-08-31.

## Context

Attempt 27 was authorized as one optimized candidate build, one zero-state fixture start and one
official WFS 2.0 execution. It followed the retired-feature explicit-update remediation in ADR
0545.

The attempt began without an Attempt 27 directory, process, container or volume. A bounded 187-file
source snapshot was fixed, the pristine GeoServer WFS 2.0 data directory was copied with canonical
tree verification, full-applicability metadata was applied, and the already-built digest-bound ETS
1.43 v3 artifact was injected. The locked offline optimized build executed exactly once and did not
change its source snapshot.

One fresh PostGIS fixture passed Docker runtime binding, host TCP and database readiness. One
authenticated preflight passed WFS 2.0.2 readiness, lock migration and durable
lock/history/PostGIS binding.

The official suite executed exactly once and reported 183 total, 180 passed, 3 failed and 0
skipped. The execution manifest, EARL and CTL summary agree.

## Decision

- Preserve Attempt 27 as a failed official observation and do not retry it automatically.
- Keep all 183 tests applicable and retain the zero-failure/zero-skip acceptance policy.
- Treat the three failures as one remaining cross-operation retired-feature lifecycle class:
  - `VersioningTests#deletedFeatureIsRetired`: deleting `PrimitiveGeoFeature.f015` reported
    `totalDeleted=0` after its root identity was already retired.
  - `VersioningTests#replacementVersionHasNoSuccessor`: replacing that retired root identity
    returned HTTP 400.
  - `LockFeatureTests#lockFeatureAndAttemptDelete`: a stored-query lock for
    `AggregateGeoFeature.f005` returned no locked identity after its durable chain ended Retired.
- Diagnose and close fixture reuse across Delete, Replace and stored-query Lock without weakening
  immutable version identifiers or exposing historical records as ordinary live reads.
- Require a new explicit exactly-once authorization before any fresh official attempt.

## Evidence

- `.runtime/wfs20-cite-attempt-27/candidate/evidence/official-attempt27-observation.json`
- `.runtime/wfs20-cite-attempt-27/candidate/evidence/source-binary-binding.json`
- `.runtime/ogc-cite-observation-wfs20-a27-r1/execution-manifest.json`
- `.runtime/ogc-cite-observation-wfs20-a27-r1/earl-results.rdf`
- `.runtime/ogc-cite-observation-wfs20-a27-r1/ctl-summary.xml`
- `.runtime/ogc-cite-observation-wfs20-a27-r1/runner.log.sanitized.txt`

Source, binary and harness bindings pass after execution. Candidate build, fixture start,
authenticated preflight and official suite invocation counts are each exactly 1. The Attempt 27
directory, container, volume, fixture and sanitized logs remain preserved. GitHub workflows,
signing and revision 4 were not executed.
