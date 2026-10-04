# ADR 0595: WMTS serves Mapbox vector tiles for vector layers

## Context

Most current web maps (MapLibre, OpenLayers, Mapbox GL) draw vector tiles and style them in the
client. GeoServer only offers them through an extension, and each layer has to be configured by
hand. TASTEGEO's WMTS produced PNG and JPEG only.

## Decision

- **Which layers.** Every published vector layer (a feature resource whose store streams with a
  bbox and paging, in a CRS the built-in transforms support) is flagged `LayerSummary::vector`.
  For these layers WMTS `GetTile` also accepts `application/vnd.mapbox-vector-tile` in every matrix
  set. Capabilities list that format, and a REST `ResourceURL`, for vector layers only. Layer groups,
  coverages and `GetFeatureInfo` with this format are rejected with `InvalidParameter` `FORMAT`.
- **Encoding.** `tastegeo_wmts::mvt` encodes MVT 2.1 by hand.
  Each tile holds one layer named after the WMTS layer identifier, with extent 4096 and a 64-unit
  buffer. Lines are clipped with Liang–Barsky and polygons with Sutherland–Hodgman. Exterior rings
  are clockwise in tile space and holes counter-clockwise. Keys and values are deduplicated, and
  integers use `sint`. A feature gets a numeric id when its datastore id ends in digits.
- **Server.** `WmsOwsHandler::vector_tile` queries the layer's features inside the tile, widened by
  the buffer (`tastegeo_wms::query_layer_features`, bounded by the WMS feature and scan limits). It
  reprojects each geometry into the matrix set CRS and tags every non-geometry attribute (boolean,
  integer, finite float, string, date). Vector tiles skip the PNG metatiles and are cached one by
  one under their own format key, coalesced per tile.
- **GWC REST.** The layer document lists the format for vector layers, and seeding accepts it for
  them only.
- **Admin console.** The layer detail screen shows a **Vector tiles** map, drawn with OpenLayers'
  `VectorTile` layer and `MVT` format through `GET /api/tastegeo/vector-tile?layer=&z=&x=&y=`, which
  becomes a WMTS `GetTile` in `EPSG:900913`. The map appears only when the layer's cache settings
  list the format. Clicking a feature shows its attributes.

## Consequences

Clients can style TASTEGEO data themselves without an extension. Tiles carry every attribute and no
per-layer attribute selection or simplification exists yet. A dense layer can reach the per-tile
feature limit at low zoom levels, where the tile is then incomplete. Style parameters do not
change vector tiles.
