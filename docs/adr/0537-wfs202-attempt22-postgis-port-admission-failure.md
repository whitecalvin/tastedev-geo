# ADR 0537: WFS 2.0.2 attempt 22 PostGIS port admission failure

## Status

Accepted on 2026-08-30.

## Context

Attempt 22 was authorized to build one source-bound optimized candidate, start one fresh
attempt-local fixture, and run the official WFS 2.0 suite once only after authenticated preflight
passed. The existing digest-bound ETS 1.43 v3 artifact had to be reused without rebuilding it.

The bounded 187-file source snapshot built successfully exactly once and remained unchanged after
the build. The fresh Compose project and PostGIS volume were created exactly once, and PostgreSQL
reported internal readiness. Authenticated preflight then started the candidate once. The candidate
exited before HTTP readiness with the redacted stable error `feature-lock backend bootstrap failed`.

Read-only Docker inspection established that the Compose-created container retained a requested
`5432/tcp` host binding in `HostConfig`, but its runtime `NetworkSettings.Ports` binding list was
empty. A loopback TCP probe to the reserved attempt-local port failed. The lock schema and required
tables existed inside the container, so the admission failure occurred at the host-to-container
PostGIS transport boundary rather than in the WFS temporal or spatial-join changes.

## Decision

- Treat attempt 22 as a failed authenticated-admission attempt, not as an official CITE result.
- Do not invoke the official suite because authenticated preflight did not pass.
- Preserve the candidate, source and binary binding, runner harness, Compose project, container,
  volume, data directory, zero-state history and redacted diagnostics.
- Do not restart or recreate the failed fixture and do not automatically retry the preflight.
- Require a new explicit attempt authorization after the Docker port-publication root cause is
  corrected and statically or independently verified.

## Evidence

- `.runtime/wfs20-cite-attempt-22/candidate/evidence/source-binary-binding.json`
- `.runtime/wfs20-cite-attempt-22/harness-injection-state.json`
- `.runtime/wfs20-cite-attempt-22/fixture/runtime-metadata.json`
- `.runtime/wfs20-cite-attempt-22/official-wfs20/logs/preflight-candidate-exit.json`
- `.runtime/wfs20-cite-attempt-22/official-wfs20/logs/preflight-candidate.stderr.log`
- `.runtime/wfs20-cite-attempt-22/candidate/evidence/official-attempt22-admission-failure.json`

No GitHub workflow, signing action or revision 4 endurance test was executed.
