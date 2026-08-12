# ADR 0146: Raster source content participates in cache revisions

## Context

Tile revisions included the catalog graph but not the bytes of a file-backed raster source. A
catalog reload after an in-place GeoTIFF replacement could therefore reuse a tile generated from
the previous content when the endpoint and catalog objects were unchanged.

## Decision

During bootstrap and reload, include a streaming SHA-256 of each canonical raster file source in
the corresponding layer cache revision. Bound the source at 512 MiB and read it in fixed 64 KiB
heap buffers. Reject symlinks, non-regular files, empty or oversized sources, read failures, and
changes to length or modification time during the read. Revision failure aborts publication of the
new application snapshot, preserving the previous snapshot.

The digest is an internal cache-key input only. It is never logged, returned, or written to
fixtures. Vector stores and non-file raster endpoints retain their catalog-only revision contract.

## Consequences

After a successful rebuild, equal catalog metadata with different bounded raster content produces
a different cache key, so tiles from the previous content cannot be served by the new snapshot.
Old entries are not eagerly removed when the catalog graph itself is unchanged; aggregate quota
eviction eventually reclaims them. External mutation after revision calculation is not an
immutable data snapshot, and automatic backend change notification, large-source fingerprinting,
multi-process coordination, and distributed invalidation remain pending.
