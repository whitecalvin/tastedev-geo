# ADR 0596: Operator-defined WMTS gridsets

## Context

TASTEGEO ships four matrix sets: the GeoWebCache defaults `EPSG:900913` and `EPSG:4326`, and the
built-in Korean sets `EPSG:5179` and `EPSG:5186` (ADR 0589). Agencies and portals often publish
their own tile layouts in the same CRSs, with other origins and resolutions. A TASTEGEO server
replacing such a portal's GeoServer has to reproduce those tile numbers exactly. GeoServer handles
this with custom gridsets in GeoWebCache.

## Decision

- **WMTS.** `tastegeo_wmts::MatrixSet` is no longer a fixed enum. It is a shared definition
  (`Arc<GridDefinition>`). The four built-ins are constructors.
  `MatrixSet::custom(&MatrixSetSpec)` builds an operator-defined set, which uses 256-pixel tiles and
  has these fields:
  - identifier;
  - EPSG code;
  - lower-left origin;
  - level-0 tile counts;
  - level-0 resolution;
  - deepest level.

  Every check happens there:
  - The identifier allows `A–Z a–z 0–9 _ . : -`, is at most 64 characters, and must not be a
    built-in name.
  - The CRS must be reachable from WGS 84 by the built-in transforms.
  - The origin must be finite.
  - Each tile count is 1–1024.
  - The resolution must be positive.
  - The deepest level is at most 30, and no matrix may overflow.

  The axis order and metres per unit come from the CRS. `Capabilities::matrix_sets` holds what is
  advertised and accepted. `plan_get_tile_with` and `plan_get_feature_info_with` plan against it.
- **Catalog.** Custom sets are a new catalog collection, `tile_gridsets` (`TileGridSet`). It is
  serde-defaulted and skipped when empty, so older documents load unchanged and the durable REST
  state needs no schema bump. The catalog checks the shape of each set. A gridset change validates
  only the gridset collection, since it touches nothing else.
- **GWC REST.**
  - `GET /gwc/rest/gridsets` lists the built-in and custom sets.
  - `GET /gwc/rest/gridsets/{name}` returns `{"gridSet":{name, epsg, originX, originY, tilesWide,
    tilesHigh, resolution, maxLevel, tileWidth, tileHeight, builtin}}`.
  - `PUT` or `POST` on that path creates (201) or replaces (200) a custom set. The request carries
    the same fields, and the change goes through the normal staged catalog mutation (durable,
    rebuilds WMTS).
  - `DELETE` removes a custom set. Built-in sets cannot be replaced or removed.
- **Serving.** WMTS capabilities, `GetTile` and `GetFeatureInfo`, GWC layer `gridSubsets` and seeding
  all use the built-ins plus the catalog's valid custom sets.
- **Admin console.** The tile cache screen lists every gridset (origin, level-0 tiles, resolution
  range, levels). On TASTEGEO connections, editors add, edit and remove custom sets in a form with
  the same checks as the server. The changes go through the audited GWC proxy, which now also
  allows `PUT` and `DELETE` on `gridsets/<name>`.
- **Cache keys.** A custom set's tile-cache key is its identifier plus a fingerprint of its layout.
  Tiles cached under an older layout are therefore never served; they age out through eviction.

## Consequences

A replacement server can match an existing portal's tile numbering. Custom sets apply to every
layer; per-layer gridset subsets are not modelled. Changing a set's layout does not delete the old
tiles at once. Custom sets live only in the durable REST state, not in an imported GeoServer
data_dir.
