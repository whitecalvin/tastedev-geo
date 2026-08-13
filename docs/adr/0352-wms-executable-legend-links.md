# ADR 0352: Executable WMS legend links

## Status

Accepted.

## Context

WMS already advertises and executes bounded PNG/JPEG GetLegendGraphic requests, while catalog-backed styles in Capabilities lacked LegendURL links. The reference has one PNG legend link per style.

## Decision

- Add a 20 by 20 PNG LegendURL to every catalog-backed default or alternate layer style.
- Build the URL from the configured WMS online resource using form encoding for the public layer and style identifiers.
- Include only parameters accepted by the existing legend planner and escape the completed URL for XML.
- Do not add a link for synthetic layer-group styles because the current legend planner resolves catalog layers, not group identifiers.

## Evidence

- WMS 26 tests, server 143 tests with two environment integrations ignored, and document tests pass.
- Formatting and WMS/server all-target/all-feature Clippy with warnings denied pass.
- A fresh candidate capture contains 46 LegendURL elements; all 46 have the executable 20x20 PNG structure. The reference has 50, with the four synthetic group styles intentionally excluded.

## Consequences

Every advertised catalog-backed WMS style now provides an executable legend link. Group-style legend composition remains unsupported and is not advertised.
