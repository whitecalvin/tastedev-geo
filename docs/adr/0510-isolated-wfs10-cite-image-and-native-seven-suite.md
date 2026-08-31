# ADR 0510: Isolated WFS 1.0 CITE image and native seven-suite qualification

## Status

Accepted locally on 2026-08-28. This result is not release-eligible external OGC evidence.

## Context

The upstream WFS 1.0 CITE Compose definition extracts a GeoServer ZIP, but its current Tomcat base
does not contain `unzip`. Building that definition failed before an image was created. The shared
GeoServer source and shared service state were outside the approved mutation scope. In addition,
the shared reader and administrator credentials do not authenticate against the isolated fixture,
whose initial security store contains only its fixture administrator.

## Decision

- Keep the upstream GeoServer tree read-only and place the replacement Dockerfile and the
  Dockerfile-only Compose override under `tools/wfs10-cite-isolated`.
- Install `curl` and `unzip` in the isolated image, preserve the upstream WFS 1.0 fixture context,
  and continue to run Tomcat as the unprivileged user.
- Validate the isolated definition before building. The override may replace only the Dockerfile;
  it may not replace the image, build context, ports or volumes.
- Materialize an attempt-local environment with a randomly generated reader created only in the
  isolated container. Keep both authorization values out of output and preserve anonymous versus
  administrator REST separation.
- Run the seven-suite candidate-set contract from the detached clean `d2e352c103ef` source and bind
  every suite to the same packaged native executable digest. Use the isolated PostGIS endpoint and
  an isolated data-directory copy, never the shared PostGIS or shared data directory.

## Evidence

- Attempt 5 launcher result: exit 0, failure class `NONE`, two approved running services.
- Actual WFS 1.0 readiness: 10 present, 0 missing, administrator boundary PASS.
- Fixed suite cardinalities:
  - WMS 1.1.1: 88 total, 88 passed, 0 skipped.
  - WMS 1.3.0: 222 total, 222 passed, 0 skipped.
  - WFS 1.0.0: 290 total, 290 passed, 0 skipped.
  - WFS 1.1.0: 99 total, 99 passed, 0 skipped.
  - WFS 2.0.0: 812 total, 290 passed, 522 contract-defined skips.
  - WMTS 1.0.0: 62 total, 45 passed, 17 contract-defined skips.
  - WCS 1.0.0: 80 total, 80 passed, 0 skipped.
- Candidate-set manifest: seven of seven suites complete, fixed-cardinality gate PASS, and the
  candidate executable digest still matches the pre-run snapshot.

## Consequences

The local native candidate now has reproducible seven-suite fixed-cardinality evidence without
mutating shared GeoServer, PostGIS or data-directory state. The isolated services and runtime
evidence remain available for inspection. This does not replace official hosted OGC execution,
independent signing, production gates or revision 4 endurance qualification.
