# ADR 0591: Cached WMTS tiles are rendered as 4 × 4 metatiles

## Context

TASTEGEO rendered every cached WMTS tile as its own 256 × 256 WMS `GetMap` request. This caused
two problems:

- Seeding paid the fixed cost of a rendering pass for every single tile.
- Labels and point symbols that crossed a tile edge were cut, because each tile was drawn without
  its neighbours.

GeoWebCache avoids both by rendering metatiles, with a default `metaWidthHeight` of 4 × 4.

## Decision

When a tile cache is configured, a cache miss renders the metatile that contains the requested tile:

- **Block.** The block is the 4 × 4 group of tiles aligned to multiples of 4. It is clipped to the
  matrix size and to the layer limits (`GetTilePlan::metatile`), so tiles outside the layer are
  never rendered. Low levels and small layers therefore get smaller blocks.
- **Rendering.** The block is rendered once as a lossless PNG through WMS 1.3
  (`GetTilePlan::metatile_query`). For JPEG tiles, `TRANSPARENT` is `false`, so the background is
  opaque.
- **Cutting.** The server decodes the PNG, cuts it into 256 × 256 tiles, encodes each one in the
  requested format, and stores every tile of the block in the cache. PNG tiles are RGBA. JPEG tiles
  use quality 90 on white, matching the WMS defaults.
- **Coalescing.** The request flight is keyed by the block, not the tile. Concurrent requests and
  seed threads that hit the same block wait for one rendering and then read their tile from the
  cache.
- **Fallback.** A one-tile block, or a block that the renderer refuses (for example because of its
  size limits), is rendered as a single tile, as before.

The GWC REST layer document now reports `metaWidthHeight` [4, 4]. Uncached deployments, and
`GetFeatureInfo` requests, still render one tile at a time.

## Consequences

Seeding renders roughly one sixteenth of the passes it did before. Labels stay whole across the
inner edges of each block, but can still be cut at block edges, because no gutter is rendered.
`png` became a runtime dependency of the server.
