# ADR 0531: WFS 2.0.2 CITE attempt 19 failure preservation

## Status

Attempt 19 executed exactly once and failed. It was not retried.

## Admission and execution

The attempt started from an absent attempt directory, Compose project, container, volume and
official-output directory. The digest-bound ETS 1.43 v3 artifact was verified without rebuilding
it. A 187-file native source snapshot was fixed, the optimized candidate was built exactly once,
and its source and binary binding passed.

The fresh attempt-local PostGIS fixture was started exactly once. Authenticated forwarding, WFS
2.0.2 readiness, zero-state lock migration and lock/history/PostGIS binding passed. The runner
manifest confirms that the official input used protocol version 2.0.2. The official WFS 2.0 suite
then ran exactly once.

## Result

The official result is 183 total, 149 passed, 24 failed and 10 skipped. EARL independently records
the same cardinality. The failure groups are query management 5, locking 5, basic filters 7,
versioning 1, basic requests 2, spatial join 1 and simple stored-query behavior 3. All ten skips
are temporal assertions for a date-valued fixture without timezone support in ETS.

The attempt 18 detached-feature XSI parsing failure did not recur. The remaining failures expose
separate WFS 2.0.2 version-sensitive exception, stored-query, locking, nil-filter, join and
versioning behavior.

## Binding and preservation

The source snapshot, Cargo.lock, optimized binary, execution tools, v3 artifact entry, patched
dependency archive, EARL report and CTL summary all retained their recorded digests. Structured
evidence is stored in
`.runtime/wfs20-cite-attempt-19/candidate/evidence/official-attempt19-observation.json`.

The PostGIS container and volume, attempt fixture, logs and official output are preserved. No
automatic rerun, applicability/component evidence promotion, GitHub workflow, signing or revision
4 action occurred. A future official execution requires root-cause remediation and a new,
separately approved zero-state attempt.
