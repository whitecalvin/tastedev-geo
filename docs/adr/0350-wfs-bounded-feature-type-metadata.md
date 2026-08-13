# ADR 0350: Bounded WFS feature type metadata

## Status

Accepted.

## Context

WFS published the active feature schemas and namespaces but omitted resource descriptions and geographic extents already retained by the read-only catalog importer. The configured reference exposes those fields for every active feature type.

## Decision

- Add optional abstract, at most 64 keywords, and an optional complete WGS84 bounds tuple to each published feature type.
- Populate metadata only from the validated catalog snapshot, while preserving existing name/title fallbacks.
- Parse all four geographic coordinates atomically and reject empty, unsafe, oversized, non-finite, inverted, or partial metadata before serialization.
- Emit WFS Abstract and OWS Keywords before CRS, and WGS84BoundingBox after CRS in the versioned feature-type inventory.

## Evidence

- WFS 65 tests and server 143 tests pass, with two environment integrations explicitly ignored; document tests pass.
- Formatting and WFS/server all-target/all-feature Clippy with warnings denied pass.
- A fresh candidate capture matches all 19 reference feature type identifiers; abstract presence, keyword cardinality, and WGS84-box presence are exact for all 19.

## Consequences

WFS capabilities now preserves bounded feature metadata across safe data-directory import. Whole-document parity remains HOLD because operation, stored-query, and filter capability inventories intentionally advertise only implemented behavior.
