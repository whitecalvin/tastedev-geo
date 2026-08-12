# ADR 0312: Owned reference source recovery boundary

## Status

Accepted as reproducible diagnostic evidence; not accepted as complete release evidence.

## Context

The configured GeoServer reference endpoint became unreachable while the pinned source tree remained
available. A source-compatible reference is needed to keep public contract checks moving, but the
original source and configured data directory must not be mutated and missing authenticated identity
or backend infrastructure must not be invented.

## Decision

- Copy the pinned GeoServer source and data directory into an isolated, owned runtime area.
- Read the current official GeoTools platform BOM and apply only its two renamed ImageN artifact IDs
  to the isolated build overlay. Keep the original GeoServer Git tree clean.
- Build the web application with the verified Maven distribution and run it only on owned loopback
  ports. Store no environment URL, credential, connection string, response payload or digest in
  release evidence.
- Treat readiness, catalog loading and anonymous safe-read comparisons as diagnostic reference
  evidence. Do not substitute this process for the configured external endpoint, authenticated
  identity parity, permanent PostGIS, hosted execution or long-duration evidence.
- Preserve fail-closed behavior when a differential workload is hidden by the reference security
  policy. Do not relax the policy or manufacture credentials to make the runner pass.

## Verification

The 42-module web application reactor produced a WAR after the isolated ImageN-name overlay and
minimal build-data provisioning. An isolated copy of the configured data directory loaded five
workspaces, ten stores and twenty-four resources/layers. Loopback WMS/WFS readiness passed, all owned
listeners were stopped afterward, and the original source Git tree remained clean.

Fifteen fresh redacted core captures matched status and base media type; six matched semantic bodies.
Eleven automated differential runners covering 53 requests passed. The slow-client runner remained
on hold because anonymous reference capabilities expose no feature types under the current security
policy.

## Consequences

Reference build reproducibility is restored without modifying source data. Complete release
acceptance still requires a reachable configured reference with an approved shared identity and
observable backend cancellation/timeout behavior.
