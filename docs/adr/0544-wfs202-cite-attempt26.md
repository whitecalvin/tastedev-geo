# ADR 0544: WFS 2.0.2 CITE attempt 26

## Status

Accepted on 2026-08-31.

## Context

Attempt 26 was the first fresh attempt using the fail-closed pristine data-directory copy boundary
introduced after Attempt 25. The attempt began from no directory, process, container or volume.

The bounded 187-file source snapshot and digest-bound ETS 1.43 v3 artifact were fixed. One locked,
offline optimized candidate build succeeded. One fresh Docker fixture start passed runtime port
publication, host TCP and PostgreSQL readiness. One authenticated preflight passed anonymous
rejection, reader/admin forwarding, WFS 2.0.2 readiness, lock migration and durable
history/PostGIS binding.

The official WFS 2.0 suite then executed exactly once and reported 183 total, 182 passed, 1 failed
and 0 skipped.

## Decision

- Preserve Attempt 26 as a failed official observation and do not retry it automatically.
- Keep all 183 tests applicable; do not weaken the zero-failure/zero-skip acceptance policy.
- Classify the sole failure as a native feature-version lifecycle defect in
  `VersioningTests#updatedVersionHasSupersededPredecessor`.
- Require local diagnosis and regression closure before authorizing another fresh attempt.

The failed update targeted `PrimitiveGeoFeature.f003`. The response reported zero updated records
but exposed version 1 in `UpdateResults`. The durable history contained only a retired version 1
record, so no `previousRid` existed. The official assertion therefore failed.

## Evidence

- `.runtime/wfs20-cite-attempt-26/candidate/evidence/official-attempt26-observation.json`
- `.runtime/ogc-cite-observation-wfs20-a26-r1/execution-manifest.json`
- `.runtime/ogc-cite-observation-wfs20-a26-r1/earl-results.rdf`
- `.runtime/ogc-cite-observation-wfs20-a26-r1/ctl-summary.xml`
- `.runtime/ogc-cite-observation-wfs20-a26-r1/runner.log.sanitized.txt`

Source and binary remained unchanged after execution. Candidate build, fixture start, authenticated
preflight and official suite invocation counts are each exactly 1. The attempt directory, Docker
container, volume, fixture and logs remain preserved. GitHub workflows, signing and revision 4 were
not executed.

