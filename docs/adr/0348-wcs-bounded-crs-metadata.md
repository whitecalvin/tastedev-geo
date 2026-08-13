# ADR 0348: Bounded WCS CRS metadata

## Status

Accepted.

## Context

The reference publishes a large external CRS registry in its WCS service extension. The built-in Rust transform engine deliberately supports a much smaller verified set. Advertising the reference registry would make unsupported output and subsetting CRS requests appear valid.

## Decision

- Publish one CRS extension metadata container before interpolation metadata.
- Advertise only EPSG:4326, EPSG:3857, EPSG:5179, and EPSG:5186, whose transformations and domains are implemented and tested.
- Continue accepting CRS84 as a protocol alias where implemented, but do not add it to the configured-reference CRS inventory because it is absent there.
- Do not copy external registry entries or infer support from syntactically parseable EPSG identifiers.

## Evidence

- WCS 8 tests and document tests pass; formatting and all-target/all-feature Clippy with warnings denied pass.
- A fresh candidate capture has one CRS metadata container, all four advertised identifiers are members of the reference inventory, and the service-extension direct-child structure is exact.

## Consequences

Capabilities now truthfully advertises the bounded transform engine rather than a synthetic full registry. CRS entry cardinality intentionally remains lower than GeoServer and whole-document parity remains HOLD.
