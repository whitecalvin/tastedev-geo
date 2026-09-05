# ADR 0034: Explicit anonymous read and WMS exception status

## Status

Accepted and live-differential verified for the captured WMS/WFS status profile.

## Decision

- `AppState` remains default-deny. Public WMS/WFS reads are enabled only when `GEOSERVER_RS_ALLOW_ANONYMOUS_READ=true`; absence and `false` deny, while any other value fails startup.
- The anonymous profile creates a bounded principal with only an `anonymous-reader` role and grants only WMS/WFS `Read`. It rejects any Authorization header rather than silently discarding credentials and contains no write or administration grant.
- Anonymous mode and bearer-token modes are mutually exclusive until a separately tested composite authentication policy exists. Conflicting configuration fails startup without exposing values.
- WMS service exceptions use HTTP 200 with an XML exception body, matching the captured reference behavior. WFS parse and service exceptions retain HTTP 400. Unknown-service common parse errors also retain HTTP 400.

## Consequences

Operators can reproduce the reference server's public OGC read profile without weakening the default configuration. A live run against the configured data directory improved captured request status parity from 7/14 to 11/14: all WMS and WFS baseline statuses now match. Body-level semantic comparison remains separate evidence, and the remaining status mismatches are the unimplemented WMTS, WCS, and REST routes. Composite public-read plus authenticated administration is also not implemented and must not be inferred from this profile.
