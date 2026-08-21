# ADR 0397: WMTS RESTful resources advertise only executable bindings

## Context

The core profile requires both KVP and REST bindings. The candidate executed bounded KVP
`GetTile` and `GetFeatureInfo` requests but did not expose REST routes or `ResourceURL` templates.
Advertising the reference server's complete resource inventory would also be incorrect because
TileJSON and several reference-only layers and matrix sets are not implemented.

## Decision

- Derive the REST base from the configured WMTS online resource and publish two tile templates per
  active layer for the executable PNG and JPEG encoders.
- Publish the six implemented FeatureInfo formats only for layers whose catalog and runtime
  capabilities make FeatureInfo executable. Do not publish TileJSON.
- Route REST tile and feature-info paths through the existing WMTS KVP planners and shared OWS
  dispatcher. This preserves authentication, authorization, request limits, cache identity,
  cancellation, rendering, and exception behavior instead of creating a second execution path.
- Accept exactly one `format` query parameter and reject extra, duplicate, or unsupported query
  input through the bounded WMTS exception contract.
- Permit colon-bearing URI path segments in the capture harness while retaining its character
  allowlist and traversal rejection.

## Evidence

- WMTS unit tests verify template cardinality, escaping, queryable-only FeatureInfo publication,
  and the absence of unsupported resources.
- Server tests verify REST-to-KVP lowering and execute an advertised REST tile through the complete
  HTTP/render path.
- `tools/test-wmts-rest-images.ps1` captures two live reference-backed REST tiles and passes the
  existing image SSIM, mean-error, and changed-pixel policy (`DIFF-017`).
- Workspace formatting, all-target/all-feature Clippy with warnings denied, unit tests, and doc
  tests pass.

## Consequences

The implemented WMTS REST tile profile is now executable and reference-backed. REST FeatureInfo is
covered by planner, capability, authorization, and HTTP lowering tests; its live reference body
comparison remains separate because the currently deployed reference diagnostic extension
intercepts that request. Reference-only inactive layers, additional matrix sets, TileJSON,
metatiling, and whole-document Capabilities parity remain HOLD.
