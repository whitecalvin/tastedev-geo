# ADR 0442: Publish executable layer groups through WMTS

## Status

Accepted.

## Context

The expanded authenticated capabilities differential failed on reader WMTS while status, media
type, WMS, WFS, and WCS matched. Offline inspection of the preserved capture showed that the
reference advertised 29 WMTS resources and TasteGeo advertised 25. The four missing identifiers
were valid catalog layer groups already executable by the WMS layer-group renderer.

Advertising only ordinary layers made the WMTS catalog structurally incomplete. Adding identifiers
without tile planning and cache dependency tracking would instead advertise behavior that could
fail or serve stale content.

## Decision

WMTS capabilities include every non-colliding validated catalog layer group in addition to ordinary
layers. A group summary uses its published identifier, title and abstract, the bounded default style,
and queryability derived from executable members. Geographic or Web Mercator bounds are published
only when every member supplies the corresponding bounds; partial bounds never clip other members.

GetTile and GetFeatureInfo continue to lower through the shared WMS renderer, which already resolves
named and single layer groups. Cache revisions now include the complete group contract and every
ordered member's layer/resource/store/style contract and raster-source digest. Reload invalidation
also treats a member contract change as a group change. A layer name collision retains the ordinary
layer and omits the ambiguous group.

The regression first required a member style change to invalidate both the member and its group and
required a group revision to exist. It then verifies that the group summary is serialized as a WMTS
resource. The focused test failed before the implementation and passes afterward.

## Consequences

The authenticated DIFF-015 run now passes all ten authorization cases and eight capabilities
comparisons. A subsequent complete local matrix passes all 17 cases and 76 requests, and the separate
reference-backed PostGIS result passes. These executions used the fixed optimized binary from the
working tree and are development evidence; a clean committed source, hosted artifact binding,
component signature, and independent verification remain required for release evidence.
