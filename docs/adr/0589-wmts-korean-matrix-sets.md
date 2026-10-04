# ADR 0589: Built-in Korean WMTS matrix sets

## Context

Korean public and enterprise maps are usually projected in EPSG:5179 (Korea 2000 unified, UTM-K)
or EPSG:5186 (Korea 2000 central belt). Before this change, TASTEGEO served only the two GeoWebCache
default sets (ADR 0588), so a layer could not be tiled in those CRSs. GeoServer users get there by
defining a custom gridset by hand. `tastegeo-crs` already transforms and orders the axes of both
CRSs.

## Decision

The WMTS matrix sets are now described by data (`GridDefinition`): an origin, the level-0 tile
counts, the level-0 tile span, the deepest level, metres per unit, axis order and an optional
well-known scale set. Matrix sizes are the level-0 counts multiplied by 2^level, so every level
is exact. Two Korean sets join the defaults:

| Identifier | Origin (east, north) | Level 0 | Level-0 pixel | Levels |
|---|---|---|---|---|
| `EPSG:5179` | 90112, 1192896 | 4 × 3 | 2048 m | 0–14 |
| `EPSG:5186` | -30000, -60000 | 2 × 3 | 2048 m | 0–14 |

- **Extents.** Both cover the peninsula and the outlying islands, including Jeju, Ulleung-do and
  Dokdo. The EPSG:5179 origin is the lower-left corner commonly used for UTM-K tiles.
- **Layer limits.** These come from the layer's geographic bounds. The bounds are sampled along
  their edges and projected. If the bounds are unknown or the projection fails, the whole matrix is
  allowed. A layer whose projected bounds miss the matrix answers `TileOutOfRange`.
- **Rendering.** Tiles are rendered through WMS 1.3 in the set's CRS, with a northing-first `BBOX`
  as EPSG defines. The `TopLeftCorner` in the capabilities document follows the same axis order.
- **GWC REST and seeding.** Both accept the new identifiers. Seed bounds are given in the set's
  metres (east, north). `tastegeo-wmts` now depends on `tastegeo-crs` and `tastegeo-geometry`.

## Consequences

WMTS clients can read the Korean layouts from the capabilities document, which describes them in
full. The layouts are TASTEGEO's own. A GeoServer gridset with the same name but a different origin
or resolutions numbers its tiles differently, so cached tiles cannot be swapped between the two
servers. User-defined gridsets are still out of scope.
