# ADR 0583: Preserve WFS lock-expiry semantics during authorization

## Status

Accepted on 2026-09-20.

## Context

Attempt 52 reused Attempt 50's four immutable PASS suites and executed WFS 2.0 exactly once. The
official result was 183 total, 182 passed, one failed and zero skipped. The failing test refreshed a
syntactically valid lock token after its lease had ended and required HTTP 403. TasteGeo returned
HTTP 400 `InvalidParameterValue` because authorization resource discovery translated every lock
backend lookup failure into a malformed `LOCKID` error before the WFS executor could preserve the
expired-lock meaning.

## Decision

- Missing, repeated, empty or oversized `LOCKID` input remains `InvalidParameterValue` and HTTP 400.
- After a single bounded token passes syntax validation, a missing, expired, foreign, empty or
  unpublished owner-bound token is reported uniformly as `LockHasExpired` and HTTP 403.
- Authorization still fails closed and does not disclose whether the valid-shaped token was absent,
  expired, owned by another principal or referred to a no-longer-published feature type.
- The authorization resource ceiling remains an independent invalid-parameter guard.
- The official Attempt 52 result is immutable and is not reclassified. The correction requires a new
  source-bound candidate before any future official suffix confirmation.

## Consequences

Token-only `LockFeature` refresh now reaches the public WFS lock lifecycle contract without weakening
malformed-input validation or owner isolation. Debug and Release regressions cover both released and
foreign tokens. Attempt 52 is not resumed, WMTS and WCS remain unexecuted, and no retry is authorized
by this decision.
