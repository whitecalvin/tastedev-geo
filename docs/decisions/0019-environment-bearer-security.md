# ADR 0019: Environment-backed bearer security adapter

## Status

Accepted as the initial production authentication adapter.

## Decision

- The server may resolve one static bearer credential through a validated environment secret reference. The value is owned by `SecretValue`, has a redacted debug representation, and is zeroized on drop.
- Authorization headers must be unique, valid UTF-8, and use the Bearer scheme with exactly one non-empty credential. Missing credentials remain anonymous; malformed, duplicated or mismatched credentials return the same non-disclosing authentication failure.
- Comparison examines the maximum input length and incorporates the length difference rather than returning at the first mismatched byte.
- The initial environment bearer principal receives only the `reader` role. Its generated policy grants read access to WMS and WFS and does not grant write or administrative actions.
- `GEOSERVER_RS_BEARER_TOKEN` is optional at process bootstrap. When absent, the existing default-deny anonymous configuration remains active; the server never enables anonymous OGC access as a fallback.
- The adapter assumes transport protection is provided by the deployment boundary. The executable binds loopback by default; public deployments must terminate authenticated TLS before forwarding requests.

## Consequences

The production binary has a usable, secret-safe authentication path without embedding credentials in configuration or logs. Rotation currently requires handler/process configuration reload. OIDC, mTLS, multiple principals, token hashing and external secret-provider rotation remain Phase 6 gaps.
