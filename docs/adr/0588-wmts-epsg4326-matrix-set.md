# ADR 0588: WMTS serves the GeoWebCache EPSG:4326 matrix set

## Context

ADR 0118 left the reference's second default matrix set, `EPSG:4326`, unsupported. GeoServer
clients and the TASTEGEO admin console list both gridsets for every cached layer and can seed
either one, so a TASTEGEO server that only offered `EPSG:900913` rejected geographic seeds and
`GetTile` requests that work against GeoServer.

## Decision

Model the matrix sets as `tastegeo_wmts::MatrixSet` with two members that follow the GeoWebCache
defaults:

- `EPSG:900913`: web mercator, one tile at level 0, levels 0 through 30 (unchanged).
- `EPSG:4326`: extent -180, -90, 180, 90 degrees, 2 × 1 tiles at level 0 (0.703125 degrees per
  pixel), levels 0 through 21. The scale denominator uses 111319.49079327358 metres per degree, and
  the `TopLeftCorner` is written latitude first (`90.0 -180.0`) because the advertised CRS is the
  EPSG URN.

`GetTile` and `GetFeatureInfo` accept either set. The matrix prefix must match the selected set, and
layer limits come from the layer's geographic bounds for `EPSG:4326`. Tiles are lowered to WMS 1.3
`GetMap` with `CRS=EPSG:4326` and a latitude-first `BBOX`, so they go through the shared rendering
pipeline and the existing tile cache. The cache key carries the canonical matrix set identifier.

Capabilities advertise both sets and a `TileMatrixSetLink` for each set on every layer. If a layer's
geographic bounds fall outside the world extent, that layer's limits are dropped and the
capabilities document is still produced.

The GWC REST layer document lists both `gridSubsets`, `/gwc/rest/gridsets` returns both sets, and
seed requests accept `gridSetId` `EPSG:4326`. For those requests, bounds are given in degrees and
zoom stops at 21. A request without `gridSetId` still seeds `EPSG:900913`.

## Consequences

Geographic seeds and tiles match the reference grid layout. Other named gridsets, such as custom
GeoServer gridsets and `GoogleCRS84Quad`, are still rejected with `InvalidParameter`.
