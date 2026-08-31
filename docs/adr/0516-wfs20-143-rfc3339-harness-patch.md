# ADR 0516: WFS 2.0 ETS 1.43 RFC3339 `Z` harness patch is digest-bound

## Status

Accepted for the isolated attempt-12 qualification harness. Attempt 12 is not authorized or
executed by this decision.

## Context

Four attempt-11 period assertions fail inside ETS before an HTTP request is sent. Released WFS 2.0
ETS 1.43 converts a Java instant to an RFC3339 string and reparses it with
`yyyy-MM-dd'T'HH:mm:ss.SSSXX`. `Instant.toString()` legitimately omits the fractional field when it
is zero, so a whole-second `Z` value is rejected even though its instant is unambiguous.

The original ETS input is fixed to revision
`843c9f358d32cd5ef92c0dd5bbb6ff6c08f6092a`, Git tree
`d91e4d58c3ae92407eb09e00bc275446ba51c513`, archive SHA-256
`a39cd854c084981eedc9938b8fbe9a03c246a0d5d86c460e6e05dcb6ecea51bd` and canonical tracked-source
SHA-256 `2ab71aac7c967823f1fe1fc3534edeffef4d023515bcddb0349022e68d1d9741`.

## Decision

Apply only `tools/ogc-cite-patches/wfs20-1.43/timeutils-rfc3339-z.patch`, SHA-256
`9d84fc822f79aabccf84d4983364edcf563da0bef0648fac6fb8117cc9220e5f`. The allowlist contains only
`TimeUtils.java` and `VerifyTimeUtils.java`. Both add/subtract-one-day paths replace the
fractional-second-mandatory formatter with `ISO_OFFSET_DATE_TIME`; no instant, timezone or day
arithmetic changes.

Four direct regressions cover add and subtract with both whole-second and fractional-second `Z`
values. The policy-bound build ran all ten `VerifyTimeUtils` tests with zero failures, errors or
skips. The patched tracked-source digest is
`176005a8be70e875da3724738e9bcec21d566b18a20eaafd90859ddd74785cae`.

The resulting `ets-wfs20-1.43-aio.jar` is 47,894,294 bytes with SHA-256
`050e0df7577be2029e3ec8c2172431a7cfd990178bd8ebb983d62e26a5b82b63`. The machine-readable manifest,
original archive, exact patch and artifact are retained under
`.runtime/ogc-cite-harness-patches/wfs20-1.43-rfc3339-v1`.

## Consequences

This proves only the bounded harness correction and artifact binding. It does not convert any CITE
assertion to PASS, does not change applicability policy and is not release-eligible evidence.
Attempt 12 requires a separate exactly-once approval and a fresh zero-state fixture. GitHub
workflows, signing and revision 4 remain outside this decision.
