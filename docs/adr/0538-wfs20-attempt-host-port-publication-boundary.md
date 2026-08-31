# ADR 0538: WFS 2.0 attempt host-port publication boundary

## Status

Accepted on 2026-08-30.

## Context

Attempt 22 proved that Docker Compose can return success and retain a requested port in container
`HostConfig` while Docker runtime exposes an empty `NetworkSettings.Ports` binding list. Internal
PostgreSQL readiness therefore did not prove that the native candidate could reach the
attempt-local database through the host endpoint.

The former attempt script selected OS-assigned ephemeral ports and accepted internal
`docker exec pg_isready` as its only database readiness signal. That boundary admitted an
unreachable fixture into authenticated preflight.

## Decision

- Publish GeoServer, TEAM Engine and PostGIS only on explicit `127.0.0.1` bindings.
- Reserve unique ports from `20000-39999`, outside the Windows default dynamic client-port range,
  while checking actual loopback bindability.
- Treat Compose exit success as necessary but insufficient.
- Require the exact PostGIS runtime binding in Docker inspection, a successful host TCP
  connection and internal PostgreSQL readiness before fixture admission.
- Keep the launcher fail-closed and reject any pre-existing attempt container or volume.
- Provide a mutation-free self-test that proves a missing runtime binding is rejected.

## Verification

- `tools/test-wfs20-cite-host-port-publication.ps1` passes and creates no attempt 23 state.
- Docker Compose accepts the explicit-loopback override.
- A non-attempt, volume-free PostGIS probe published an explicit loopback binding and accepted a
  host TCP connection; it was automatically removed after verification.
- Probe evidence is stored at `.runtime/wfs20-host-port-publication-probe.json`.

Attempt 23 candidate, fixture and official suite remain outside this change and require separate
authorization. GitHub workflows, signing and revision 4 were not executed.
