# ADR 0193: OWS feature scan budget

## Status

Accepted as partial core-profile compatibility.

## Context

ADR 0192 introduced a shared predicate scan ceiling for file stores, but HTTP service
handlers relied only on the default derived from `max_features`. Deployments could not
set an independent bootstrap ceiling, and `ScanLimitExceeded` was flattened into a
generic invalid-query or invalid-layer error.

## Decision

- Add `max_scan_features` to `OwsBootstrapLimits`, with a default of one million, and
  pass it to every WFS and vector WMS `QueryContext`.
- The server executable accepts `GEOSERVER_RS_MAX_SCAN_FEATURES` as an optional strict
  decimal from the output ceiling through 100 million. Invalid or non-Unicode values
  abort startup without being reflected.
- Preserve existing handler constructors and their derived default. Provide an explicit
  builder so embedders can set a stricter scan ceiling without changing output limits.
- Map feature, scan, and raster store ceilings to `WfsError::ResourceLimit` or
  `WmsError::ResourceLimit`. WFS emits `OperationProcessingFailed`; WMS emits
  `MaxMemoryExceeded`. Neither response contains backend details.
- Keep WFS streaming count preflight. A file-store scan ceiling reached during that
  pass is returned before response headers are committed; later stream failures remain
  fail-closed.
- HTTP regressions inject `ScanLimitExceeded` at the store boundary. WFS returns a
  bounded `400 application/xml` `OperationProcessingFailed` before any feature frame;
  WMS preserves its protocol-specific HTTP 200 exception semantics and returns bounded
  `text/xml` `MaxMemoryExceeded`. Neither body exposes the internal variant, store
  wording, feature identifiers, or attributes.

## Consequences

The catalog bootstrap, WFS reads and mutations, WFS locks, WMS maps, and WMS feature
information now share an explicit deployment ceiling for feature scanning. Tests prove
the configured value reaches HTTP WFS/WMS store queries and that limit errors retain a
bounded public OGC classification before feature output. Live reference differential, workload-specific
approved values, and distributed admission control remain pending.
