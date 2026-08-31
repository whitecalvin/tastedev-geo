# ADR 0534: Redacted authenticated-preflight process diagnostics

## Status

Implemented and locally verified. Attempt 21 has not been created, built or executed.

## Context

Attempt 20 proved that the candidate could exit before readiness, but the authenticated preflight
discarded the asynchronously captured child stdout and stderr during its failure cleanup. The
preserved evidence therefore established the admission failure without retaining enough diagnostic
detail to identify the startup error. Persisting raw process output is not acceptable because a
startup error may include a database URI, generated bearer token or authorization header.

## Decision

- The candidate process is terminated and awaited before its stdout and stderr tasks are collected.
- Diagnostics are written as three create-new files in the attempt-local runtime log directory:
  redacted stdout, redacted stderr and an exit metadata document.
- Metadata distinguishes `preflight-complete` from `preflight-failed`, records the observed exit code,
  byte counts and SHA-256 digests, and contains no environment values.
- Exact in-memory secrets are removed before persistence. URI userinfo, Authorization, Bearer and
  password-shaped fallback patterns are also redacted. Persistence fails closed if an exact supplied
  secret remains.
- Candidate output is collected before the process object is disposed. Existing diagnostic files
  cannot be overwritten.

## Verification and execution boundary

PowerShell parsing passes for the diagnostic helper, its regression test, authenticated preflight
and official WFS runner. Local regressions cover failure and success metadata, exact-secret and
credential-pattern redaction, create-new overwrite rejection and integration ordering. The WFS 2.0.2
absolute-path runner self-test and `git diff --check` pass.

These tests do not start a candidate, fixture or official suite. Attempt 20 remains preserved and is
not retried. A new source-bound candidate, zero-state fixture and official WFS suite require a
separately approved exactly-once attempt 21. GitHub workflows, signing and revision 4 remain outside
this decision.
