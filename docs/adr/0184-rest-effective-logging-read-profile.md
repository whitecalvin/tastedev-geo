# ADR 0184: effective logging read profile

## Status

Accepted as partial core-profile compatibility.

## Context

The pinned `LoggingController` exposes `level` and `stdOutLogging` through
JSON/XML/HTML GET and mutates them through JSON/XML PUT. The current GeoServer-RS
binary does not install a runtime logger, a stdout subscriber, or a mutable logging
profile. Reflecting the `RUST_LOG` environment value would both misrepresent runtime
behavior and risk disclosing deployment configuration.

## Decision

- Add authenticated GET aliases at `/rest/logging` for JSON, XML, and HTML.
- Report the effective fixed state as `OFF_LOGGING.xml` and
  `stdOutLogging=false`.
- Omit location and every host, environment, path, and backend value.
- Use a distinct default-deny `REST/logging` read grant, bounded response helpers,
  and collection-accurate audit events.
- Do not expose PUT until a logger can be validated, applied atomically, persisted,
  and rolled back without falsely claiming a changed runtime state.

## Consequences

Administrators can inspect the actual non-logging core state in the reference
controller's response shapes. Runtime profile installation, stdout activation, PUT
persistence, and authenticated reference differential evidence remain pending, so
`REST-DISC-034` and aggregate REST compatibility remain partial.

