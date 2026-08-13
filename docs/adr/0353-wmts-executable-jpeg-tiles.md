# ADR 0353: Executable WMTS JPEG tiles

## Status

Accepted.

## Context

The reference advertises PNG and JPEG for every WMTS layer. The candidate advertised only PNG even though the shared WMS renderer already has a bounded JPEG encoder. Advertising JPEG requires the complete WMTS planning, lowering, cache, and response path to preserve the selected media type.

## Decision

- Accept only `image/png` and `image/jpeg` case-insensitively and normalize them to canonical media types.
- Pass the selected format to the internal WMS request, with transparent output enabled only for PNG.
- Include the canonical format in the cache key and return the matching Content-Type for cache hits.
- Reject a renderer response whose media type does not match the WMTS plan.
- Advertise PNG followed by JPEG for every published layer, matching the observed reference order.

## Evidence

- WMTS 8 tests and the focused server WMTS-through-WMS execution test pass.
- The server test verifies an executable JPEG response by Content-Type and JPEG signature.
- Formatting and WMTS/server all-target/all-feature Clippy with warnings denied pass.
- A fresh 15-request candidate capture preserves status and base Content-Type equality 15/15. All 24 shared layers have the same two-format set as the reference; the candidate has 48 format entries and the reference has 56 because four reference layers are not active in the candidate catalog.

## Consequences

WMTS now truthfully provides both advertised image formats through direct and cached execution. The four inactive reference layers and RESTful ResourceURL templates remain outside the verified profile.
