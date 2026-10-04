# ADR 0592: Per-layer tile expiry and disk quota

## Context

The TASTEGEO tile cache had only global limits: a maximum tile size and a total size. Every layer
lived under the same LRU eviction, and its tiles stayed valid until the layer changed or was
truncated by hand. GeoWebCache lets operators do two more things per layer:

- expire tiles (`expireCache`), so data that changes outside the catalog shows up again;
- cap the space one layer may take (disk quota `layerQuotas`), so a large layer cannot push the
  others out of the cache.

The `GeoServerLayer` document already carried `expireCache`, but it was always `0`.

## Decision

`tastegeo_tile_cache::FileTileCache` keeps a `LayerPolicy` for each layer:

- `expire_seconds`;
- `max_bytes`.

Zero means no limit for both. The policies live in `.layer-policies.v1` in the cache root, one
`expire<TAB>max_bytes<TAB>layer` line per layer. The file is written through a temporary file and
renamed, and it is not counted as tile occupancy. Layer names are validated cache text, so they
contain no control characters.

**Expiry.** A cache read treats a tile whose file is older than the layer expiry as missing and
removes it. The next request renders and caches the tile again. This also applies when a metatile
rewrites its block.

**Quota.** After each tile is written, and when a quota is set, the layer directory is trimmed
oldest-first until it fits. The tile that was just written is kept. Other layers are untouched.

**GWC REST.**

- `GET /gwc/rest/layers/{layer}` reports `expireCache` and `tastegeo.quotaBytes`.
- `PUT` or `POST` on the same path accepts `{"GeoServerLayer":{"expireCache":seconds,"tastegeo":{"quotaBytes":n}}}`.
  Omitted fields keep their values. Expiry runs from 0 to ten years. A changed layer document must
  not name another layer. The change needs write access to the `gwc` collection and is audited.

**Admin console.** The tile cache screen shows the expiry and the size limit when a layer is
expanded. On a TASTEGEO connection, the presence of `tastegeo.quotaBytes` shows the server can
store them, and the screen then lets editors change both in hours and MB. The `PUT` goes through the
audited proxy `PUT /api/tastegeo/gwc/layers/{layer}.json`. GeoServer connections show the expiry
read-only.

## Consequences

Operators can keep fast-changing layers fresh and stop one layer from filling the cache. Expiry is
lazy: an expired tile takes disk space until it is requested or evicted. A quota is enforced per
write, so concurrent writes can overshoot it for a moment.
