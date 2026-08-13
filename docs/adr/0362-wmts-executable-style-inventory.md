# ADR 0362: WMTS executable style inventory

## Status

Accepted.

## Context

The WMTS tile planner previously accepted and advertised only one default style per active layer, although the catalog and shared WMS renderer can execute configured alternate SLD styles. The live reference advertises 46 styles and 46 legend links across the 24 active layers shared with the candidate.

## Decision

- Preserve the catalog's bounded layer style order, append the default style only when it is absent, and require a unique list of at most 64 identifiers containing the declared default.
- Preserve qualified workspace style identifiers instead of stripping every prefix.
- Accept an advertised alternate style in GetTile/GetFeatureInfo planning and pass its canonical identifier to the existing bounded WMS renderer and cache-key path.
- Publish one relative WMS 1.1.1 GetLegendGraphic link per advertised style. Use the executable PNG 20 by 20 contract; omit the style parameter only for the default style.
- Do not synthesize inactive reference layers, variable legend dimensions, RESTful templates, or unimplemented styles.

## Evidence

- WMTS tests: 8 passed, including alternate-style planning and escaped legend-link serialization.
- Formatting and WMTS/server all-target, all-feature Clippy with warnings denied passed.
- A fresh configured candidate capture completed all 15 fixtures.
- Across 24 shared active layers, reference and candidate each advertise 46 styles and 46 legends; default identifiers match 24/24 and style identifier sets match 24/24.
- Exact style sequence matches 19/24. The remaining five order differences and reference-variable legend dimensions are retained as known partial differences rather than changing executable behavior.

## Consequences

Every advertised candidate WMTS style is executable through the existing bounded renderer, and the active style/legend inventory matches the reference semantically. Whole-document WMTS parity remains on hold for ordering, dimensions, inactive layers, matrix-set breadth, and RESTful resources.
