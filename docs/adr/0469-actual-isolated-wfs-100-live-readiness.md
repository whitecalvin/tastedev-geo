# ADR 0469: Actual isolated WFS 1.0 fixture live readiness

## Status

Accepted as fixture readiness; official CITE remains pending.

## Context

Attempt 2 failed because Docker Desktop restarted during startup and retained two isolated volumes.
After explicit approval, indexed cleanup removed exactly those two unused volumes once. Zero-state
preflight then passed and launcher-owned attempt 3 Apply ran exactly once.

## Decision

- Accept attempt 3 as the isolated fixture instance because its project-bound launcher result is exit
  zero with no cleanup and exactly PostgreSQL plus GeoServer are running.
- Bind the task-local endpoint to the actual isolated loopback published port and keep it distinct from
  the normal reference environment.
- Use an anonymous reader without an Authorization header for the public standard fixture.
- Require the administrator resource to deny anonymous access with 401/403 and accept the isolated
  administrator with 2xx through bounded headers-only, no-redirect and no-proxy requests.
- Require all exact `cdf`/`cgf` feature types to be present ten of ten with zero missing.
- Preserve credential-free create-new runtime evidence; never place authorization values in evidence,
  logs, documentation or fixtures.

## Verification

The indexed cleanup and zero-state preflight passed. Launcher attempt 3 started two approved services
and wrote exit-zero evidence. The initial live gate passed ten-present/zero-missing. Failure-first
policy then added the administrator boundary, and the strengthened actual gate again passed service
two, fixture ten of ten and administrator separation. The source fixture independently validates 102
files, ten public types and fourteen destructive SQL table identities.

## Consequences

The isolated deployment is ready for the official WFS 1.0 suite and should remain frozen. This ADR is
not a zero-error TEAM Engine report, immutable seven-suite candidate binding, runner signature or
signed aggregate component; CITE-002 and overall release readiness remain HOLD.
