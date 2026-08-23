# ADR 0472: WFS 1.0 official CITE zero-error checkpoint

## Status

Accepted as a local current-source conformance checkpoint. Aggregate signed release evidence remains
pending.

## Context

The frozen isolated WFS 1.0 fixture was live-ready with all ten authoritative `cdf` and `cgf` feature
types. Earlier release candidates exposed schema-order, GML2 filter, projected-distance, invalid
legacy polygon and exception-transport differences. Every failed run was preserved under a unique
candidate identity rather than resumed or overwritten.

## Decision

- Preserve declared application-schema property order in WFS 1.0 GML instances and schemas.
- Accept bounded GML2 spatial and distance literals, including the legacy `#metre` unit in
  EPSG:32615.
- Permit structurally valid legacy filter geometry at the request boundary while retaining full
  topology validation for persistent data and ordinary serialization. PostGIS repairs only the
  bound filter literal before evaluating spatial predicates.
- Reject unsupported WFS 1.0 GetFeature output formats and serialize the resulting legacy
  `ServiceExceptionReport` with the WFS 1.0 HTTP-success transport contract. Newer WFS versions keep
  their existing error transport.

## Verification

Formatting, workspace all-target/all-feature Clippy with warnings denied, workspace tests and doc
tests pass. The exact isolated catalog/PostGIS integration passes both Contains and Disjoint against
the official self-intersecting legacy polygon. The release-profile candidate built from source
revision `8dfd00b` passes the pinned official `ets-wfs10` suite: 290 total, 290 passed, zero direct
failures and zero inherited failures.

## Consequences

The WFS 1.0 service checkpoint is no longer an implementation blocker. It is still local unsigned
evidence and does not by itself satisfy immutable seven-suite candidate binding, verified runner
signature, signed component assembly, production runtime gates or the final acceptance report.
