# ADR 0465: Isolated WFS 1.0 live readiness binding

## Status

Accepted for post-start qualification admission.

## Context

An isolated project may be healthy while a test process still uses the normal project environment,
the shared reference endpoint, conflated identities, or a stale service. A bare 10-type Capabilities
result does not prove that the response came from the newly started isolated fixture.

## Decision

- Live readiness requires an explicit bounded task-local environment file that is not the normal
  project `.env` file. Its values are never emitted or persisted into evidence.
- Reader and administrator authorization identities must both exist and be distinct.
- The exact `Anonymous` reader sentinel omits the Authorization header. The administrator resource
  must deny anonymous access with 401/403 and accept the task administrator with 2xx through bounded
  headers-only, no-redirect and no-proxy requests.
- The running Compose service set must be exactly `postgres` and `geoserver`. TEAM Engine remains
  stopped until admission passes.
- The task-local reference must use a loopback host, the exact published GeoServer port discovered
  from the isolated project, the `/geoserver` context, and a different endpoint from the normal
  configured reference.
- The wrapper temporarily sets only the three reference variables in its process before invoking the
  existing DTD-disabled bounded live fixture validator, then restores the previous process values.
- PASS requires ten present, zero missing, and an exact live fixture PASS marker. Only fixed
  cardinalities and verdicts are emitted.
- `SUPPLY-052` parses the gate AST and allows only Compose `ps` and `port` inspection.

## Verification

The failure-first policy rejected the absent gate. Self-tests accept a distinct task environment,
loopback endpoint/port binding, distinct identities and a denied-anonymous/accepted-admin boundary;
they reject the normal environment, a shared or mismatched endpoint, conflated identities and an
anonymously accessible administrator resource. Static policy confirms exactly two read-only Docker
commands and no mutation command. Actual attempt 3 passes exact service two, fixture present ten,
missing zero and the administrator boundary.

## Consequences

Post-start qualification can no longer claim readiness from the wrong GeoServer or authentication
context. Attempt 3 now provides actual isolated fixture readiness, but this is not an official CITE
zero-error report, immutable candidate binding or signed aggregate evidence.
