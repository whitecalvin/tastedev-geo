# ADR 0217: Owned candidate environment isolation

## Status

Accepted.

## Context

PowerShell `ProcessStartInfo` inherits the caller's environment. The rehearsal tools removed only a
small set of authentication variables before starting an owned GeoServer-RS candidate. An inherited
`GEOSERVER_RS_*` cache, state, security, watcher, lock, plugin, or resource-limit setting could
therefore change a supposedly isolated run without appearing in its command line or evidence.

## Decision

- `tools/owned-candidate-environment.ps1` removes every inherited key whose name begins with
  `GEOSERVER_RS_`, using an ordinal case-insensitive comparison, from an owned candidate's
  `ProcessStartInfo`.
- Each runner performs this reset before assigning its explicit listener, online-resource,
  authentication, cache, state, watcher, or limit settings.
- The reset does not modify the parent process and does not remove operating-system variables,
  `GEOSERVER_DATA_DIR`, or `POSTGIS_URL`.
- All twelve scripts that directly start a candidate server must dot-source the helper and invoke it.
  `tools/test-env-import-policy.ps1` fixes this inventory and exercises the reset with uppercase and
  mixed-case probe keys while proving a non-candidate setting is preserved.

## Verification

- The environment policy gate reports four `.env` import policies and twelve owned-candidate reset
  policies as PASS without reading or printing actual values.
- All changed PowerShell files pass parser validation.
- Live isolated tile-cache eviction, authenticated durable-state recovery, and stable/canary rollback
  rehearsals pass after the reset. Together they cover anonymous, generated-credential, cache,
  durable-state, and two-process candidate configurations.
- Process restart, reload performance, reload-under-load, cache corruption recovery, and endurance
  instrumentation rehearsals pass after the reset. A fresh owned candidate capture produced and
  revalidated all 15 bounded fixtures, contained no protected environment value, and left no owned
  server process behind.
- The policy gate runs within the code-only Phase 0 gate.

## Consequences

Owned candidate runs no longer opt into caller-provided GeoServer-RS configuration implicitly.
Adding a new candidate setting is an explicit assignment in the owning runner. External reference
server configuration is not altered, and full OS-environment minimization remains outside this
decision.
