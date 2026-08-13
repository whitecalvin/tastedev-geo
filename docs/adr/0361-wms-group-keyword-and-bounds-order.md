# ADR 0361: WMS group keyword and bounds order

## Status

Accepted.

## Context

Live WMS 1.3 Capabilities inspection shows that every configured synthetic layer group contains an empty `KeywordList`. It also orders direct group metadata as name, title, optional abstract, keyword list, native CRS, geographic bounds, and native bounds. Resource layers already followed the corresponding ordering, but group serialization placed bounds before CRS and omitted the empty container.

## Decision

- Publish one empty `KeywordList` for every active layer group; do not invent keyword values.
- Compute homogeneous native group bounds once, publish its CRS before geographic bounds, then publish the native bounding box.
- Preserve existing aggregation validation and omit native CRS/bounds together when the group cannot prove a homogeneous native CRS.
- Keep metadata URLs, executable synthetic style metadata, and nested named-group members after the bounds sequence.

## Evidence

- WMS tests: 26 passed; formatting and WMS/server all-target, all-feature Clippy with warnings denied passed.
- A fresh configured candidate capture completed all 15 fixtures.
- Reference and candidate now each contain 28 layer `KeywordList` elements.
- All four reference and candidate groups match the direct-child prefix `Name,Title,Abstract,KeywordList,CRS,EX_GeographicBoundingBox,BoundingBox,BoundingBox`; both observed full signature variants also match exactly.
- The broad live comparison remains status and content type 15/15, body 8/15 because unsupported registry, source-absent data links, and other service capability differences remain.

## Consequences

Group metadata structure now matches the configured reference without advertising unsupported keywords or transforms. The homogeneous group bounds are calculated once per serialized group.
