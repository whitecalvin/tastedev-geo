# ADR 0535: WFS 2.0.2 CITE attempt 21 failure preservation

## Status

Attempt 21 executed exactly once and failed. It was not retried.

## Admission and execution

The attempt began with no attempt directory, official output, Compose container, volume or network.
The existing digest-bound ETS 1.43 v3 artifact was verified without rebuilding it. A 187-file native
source snapshot was fixed, the optimized candidate was built exactly once, and source/binary plus
execution-tool binding passed.

The fresh attempt-local PostGIS fixture was started exactly once. Authenticated forwarding, WFS
2.0.2 readiness, zero-state lock migration and lock/history/PostGIS binding passed. The new redacted
process diagnostic boundary recorded a successful preflight without exposing fixture credentials.
The v3 artifact was injected once and the official WFS 2.0 suite then ran exactly once.

## Result

The official result is 183 total, 172 passed, 11 failed and zero skipped. EARL independently records
the same cardinality. The 11 failures are ten temporal-filter assertions and one spatial-join
assertion; every failure received HTTP 400 where the ETS expected HTTP 200. Temporal failures comprise
two instances each of After instant, After instant with offset, After period, Before period and During
period. The remaining failure is `SpatialJoinTests#joinWithIntersects`.

Attempt 20's pre-readiness process exit did not recur. The attempt 19 temporal applicability skips
are now exercised rather than skipped, but they fail protocol execution and therefore cannot be
promoted. No tolerance or applicability rule was weakened.

## Binding and preservation

The source snapshot, Cargo.lock, optimized binary, execution tools, v3 artifact, patched dependency
archive, execution manifest, EARL report, CTL summary and sanitized runner log retain their recorded
digests. Structured evidence is stored at
`.runtime/wfs20-cite-attempt-21/candidate/evidence/official-attempt21-observation.json`.

The candidate, PostGIS container and volume, fixture, redacted diagnostics, official logs and output
are preserved. No automatic rerun, applicability/component promotion, GitHub workflow, signing or
revision 4 action occurred. A future official execution requires remediation of the temporal-filter
and spatial-join HTTP 400 paths and a new separately approved zero-state attempt.
