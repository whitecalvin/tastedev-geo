# ADR 0349: Bounded WMTS service and layer metadata

## Status

Accepted.

## Context

WMTS published active catalog layers but omitted safe descriptive metadata already retained from the read-only data directory. The configured reference exposes service keywords and per-layer abstracts and WGS84 bounds.

## Decision

- Add at most 64 validated service keywords to WMTS ServiceIdentification.
- Populate layer title, optional abstract, and optional complete geographic bounds from validated resource metadata.
- Parse all four geographic coordinates atomically and reject non-finite or inverted bounds before serialization.
- Preserve the runtime layer inventory and do not synthesize the four reference-only layers that are not active in the candidate catalog.
- Keep legend, RESTful ResourceURL, additional tile formats, and matrix-set inventories separate until their execution paths exist.

## Evidence

- WMTS 8 tests, server 143 tests with two environment integrations ignored, and document tests pass.
- Formatting and WMTS/server all-target/all-feature Clippy with warnings denied pass.
- A fresh capture matches one service keyword container and three keywords. All 24 shared layer identifiers match reference abstract and WGS84-box presence.

## Consequences

WMTS now carries truthful bounded catalog descriptions. The reference has 28 layers while the candidate has 24 active layers, so whole-document parity and reference-only layer publication remain HOLD.
