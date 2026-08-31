# ADR 0520: WFS 2.0 CITE attempt 14

## Status

Accepted as a failed, preserved observation. It is not release evidence.

## Context

Attempt 13 never reached authenticated preflight because its clean PostGIS volume initializer
requested the unavailable `template_postgis` template. The verified bootstrap contract instead
creates the CITE database first, reconnects to it, and only then installs the PostGIS extension.
The next official execution had to be a new zero-state attempt and could run only after fixture
readiness and authenticated forwarding, lock migration, history and PostGIS binding checks passed.

## Decision

- Keep the initializer as a tracked template under `tools/wfs20-cite-isolated` and materialize its
  generated credential only inside the ignored attempt-local fixture.
- Enforce the database-create-before-extension order, reject `template_postgis`, UTF-8 BOM and CRLF,
  and test compatibility with the authenticated preflight parser before Compose is invoked.
- Bind the optimized candidate, Cargo lock, runner source manifest and patched ETS dependency by
  digest. Use atomic markers to enforce one candidate build, one fixture start, one authenticated
  preflight and one official suite execution.
- Preserve all attempt resources on either fixture or official-suite failure. Never convert an
  unexpected failure or skip into applicability policy.

## Result

The initializer static contract passed. A fresh `tastegeo-wfs20-attempt14` PostGIS container and
volume reached readiness, and authenticated forwarding plus lock/history/PostGIS preflight passed.
The official WFS 2.0 suite ran exactly once against the same optimized candidate.

The result was 183 total, 141 passed, 17 failed, 0 inherited failures and 25 skipped. Direct failed
assertions are grouped as spatial filter 8, transactional WFS 4, locking WFS 3 and feature versions
2. Observed symptoms include default/non-specific BBOX handling, replace/delete persistence, lock
request validation and exception semantics, and missing predecessor/successor version content.

## Consequences

Attempt 14 is `release_eligible=false`. Its container, volume, fixture, sanitized log, EARL report,
summary and structured observation remain preserved for diagnosis. No retry, applicability/component
evidence update, GitHub workflow, signing or revision 4 execution was performed. A future official
attempt requires source remediation and a new explicit exactly-once approval.
