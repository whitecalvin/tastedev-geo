# ADR 0519: WFS 2.0 CITE attempt 13 stops at fixture admission

## Status

Accepted as preserved failed-attempt evidence. The official WFS 2.0 suite was not started.

## Context

Attempt 13 was separately approved for one optimized native candidate build followed by one fresh
zero-state WFS 2.0 execution, but only if fixture preflight passed. Admission first confirmed that
the attempt root, official output, Compose project, container and volume were absent. Docker was
available and the source snapshot retained the bounded 187-file contract.

The optimized candidate build ran exactly once with `--release --locked --offline`. Its source,
dependency lock and binary identities were recorded and remained unchanged. A fresh Compose
project and PostGIS volume were then requested exactly once.

The new PostGIS container exited during its first initialization. The attempt-local initializer
tried to create the CITE database from `template_postgis`, but that template does not exist at that
point in a clean `postgis/postgis:15-3.5-alpine` volume. The verified prior fixture contract instead
creates the database normally, then connects to it as the bootstrap administrator to create the
PostGIS extension and grant the CITE role access.

## Decision

- Preserve the failed attempt 13 root, candidate, container, volume and logs.
- Do not modify or restart the container and do not reuse the non-zero volume.
- Do not invoke authenticated preflight or TEAM Engine after fixture readiness fails.
- Record the failure using only a sanitized cause classification and source/binary identities.
- Require a new separately approved attempt for another fixture and official suite execution. Its
  initializer must use the verified database-then-extension sequence and must pass zero-state
  admission before Compose starts.

## Consequences

Attempt 13 has cardinality one for candidate build and fixture Compose startup, and cardinality zero
for preflight and official suite execution. It provides no new WFS conformance result, so attempt 12
remains the latest official observation at 136 pass, 22 fail and 25 skip. Applicability/component
evidence, GitHub workflows, signing and revision 4 remain unchanged.

