# ADR 0363: WMTS GeoWebCache style order

## Status

Accepted.

## Context

The candidate and reference advertised identical bounded style sets for all 24 shared active WMTS layers, but five layers differed in element order. Source inspection showed that GeoWebCache does not preserve the catalog list order when an automatic `STYLES` parameter filter is present. `StyleParameterFilter.setLayer` stores alternate qualified names in a Java `TreeSet<String>`, `getLegalValues` copies that sorted set, and then appends the default style when absent. `WMTSGetCapabilities.layerStyles` emits that legal-values list directly.

## Decision

- Serialize non-default styles in Java `String.compareTo` order, which is lexicographic over UTF-16 code units, and serialize the default style last.
- Keep the existing maximum of 64 unique style identifiers and the requirement that the declared default belongs to the inventory.
- Apply the order only to capabilities serialization. Tile planning continues to resolve either canonical qualified identifiers or the existing local-name alias and returns the canonical identifier.
- Compare WMTS style cardinality, legend cardinality, default identifier, identifier set, and sequence with a reusable DTD-disabled fixture comparator that never prints identifiers.

## Evidence

- Source-derived order prediction matched 24/24 shared layers before implementation.
- WMTS unit tests: 10 passed, including UTF-16 ordering and default-last serialization.
- Server unit tests: 143 passed and 2 environment integrations remained ignored; WMTS/server all-target, all-feature Clippy with warnings denied passed.
- A fresh candidate capture completed all 15 requests. The reusable WMTS comparator reports 24/24 exact for style count, legend count, default identifier, style set, and style sequence.
- The code-only Phase 0 gate passed on an unchanged retry after the first clean rebuild exceeded the command time limit. No assertion or tolerance was weakened.

## Consequences

The active WMTS style sequence now reproduces the configured GeoServer/GeoWebCache behavior deterministically, including non-ASCII names. Variable reference legend dimensions, four inactive reference layers, additional matrix sets, and REST resource templates remain outside this decision and are not marked complete.
