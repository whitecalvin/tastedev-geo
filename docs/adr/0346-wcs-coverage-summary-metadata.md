# ADR 0346: Bounded WCS coverage summary metadata

## Status

Accepted.

## Context

The WCS 2.0 coverage inventory already came from active raster schemas, but its summaries used only runtime schema names and native bounds. The read-only catalog import already retained each resource title, optional abstract, repeated keywords, and geographic bounds. The configured reference publishes those fields in each coverage summary.

## Decision

- Add optional abstract, bounded keywords, and an optional complete WGS84 bounding-box pair to `CoverageSummary`.
- Populate them only from validated catalog resource metadata; retain schema-name and empty-metadata fallbacks.
- Parse all four geographic coordinates atomically so partial or malformed metadata cannot produce a half-present box.
- Escape all text and reject unsafe text, more than 64 keywords, non-finite or inverted bounds, and incomplete WGS84 pairs before serialization.
- Keep evidence structural and aggregate; do not record imported values or paths.

## Evidence

- WCS 8 tests and server 143 tests pass, with two environment integrations explicitly ignored; their document tests pass.
- Formatting and WCS/server all-target/all-feature Clippy with warnings denied pass.
- A fresh 15-request candidate capture matches reference status and base media type 15/15. All five coverage summaries match direct-child structure, keyword cardinality, and WGS84-box presence.

## Consequences

Configured coverage descriptions now survive safe read-only catalog import into WCS Capabilities. Whole-document WCS parity remains HOLD because truthful supported-version, profile, format, and service-extension inventories still differ.
