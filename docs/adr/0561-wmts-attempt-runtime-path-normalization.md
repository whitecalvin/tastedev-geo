# ADR 0561: Normalize WMTS attempt and runtime paths before authenticated preflight

## Status

Accepted locally on 2026-09-01. Official WMTS cardinality remains HOLD.

## Context

Attempt 37 built one source-bound optimized candidate and started one zero-state fixture, but its
authenticated preflight was called with the attempt directory rather than the nested
`official-wfs20` runtime directory. The preflight rejected the input before candidate startup.
The official TEAM Engine suite was not invoked, and the attempt was preserved without retry.

Both paths identify the same attempt-local runtime, but accepting arbitrary parent traversal would
weaken confinement and make incomplete layouts ambiguous.

## Decision

- Resolve either a complete direct runtime layout or a prepared attempt root containing exactly one
  complete `official-wfs20` runtime.
- Require `data_dir`, `cache`, `history/feature-history.json`, and `state` before returning a
  normalized runtime.
- Reject incomplete, linked, and ambiguous layouts fail-closed.
- Keep official suite execution behind a new zero-state, exactly-once approval. Attempt 37 is never
  reused.

## Verification

- Attempt-root and direct-runtime normalization regression: PASS.
- Incomplete and ambiguous runtime rejection regression: PASS.
- Preserved Attempt 37 path normalization, read-only: PASS.
- Preflight diagnostic redaction and create-new regressions: PASS.
- WMTS runner archive policy and image/matrix/REST self-tests: PASS.
- Server WMTS tests: 7 passed, 0 failed, 1 environment-dependent test ignored.

The latest completed official result remains 62 total / 58 pass / 0 fail / 4 applicability skip.
No applicability policy or release evidence is changed before a new official zero-skip result.
