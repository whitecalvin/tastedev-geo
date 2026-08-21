# ADR 0393: Use collision-safe weak owner identity for ImageN tile keys

## Status

Accepted on 2026-08-20 for the pinned reference GeoServer qualification environment.

## Context

Two independent revision-4 runs failed in the reference server with the same ImageN
`RasterAccessor` bounds exception. The first failure occurred in WCS after 14,897 seconds and
35,080 pairs. Reducing the ImageN scheduler from seven workers to one then passed bounded
qualification, but the next run failed in WMS after 3,176 seconds and 7,377 pairs. Source rasters,
readers, heap bounds, response contracts, and the TasteGeo candidate remained stable.

ImageN 0.9.2 `CachedTileImpl.hashKey(owner, tileX, tileY)` packs the owner's ordinary 32-bit
`hashCode()` into the upper half of a `Long` and a tile index into the lower half. Distinct transient
`RenderedImage` instances with equal hashes and equal tile coordinates therefore have equal cache
keys. `ConcurrentTileCacheMultiMap` can return the Raster belonging to the other owner, whose
bounds need not fit the active algebra, scale, warp, or mosaic graph. The resulting exception is
independent of which OGC service constructed that graph and is possible with a single scheduler
worker; concurrency only changes its probability.

The multimap also stores tile keys in a sorted set. A replacement key must therefore provide a
total order consistent with equality, not merely a collision-resistant hash. It must avoid strong
owner retention because upstream cache metadata deliberately uses weak references.

## Decision

Replace only ImageN 0.9.2 `CachedTileImpl` in the reference dependency JAR. Preserve its erased
fields, constructor, public methods, package-visible members, tile-size accounting, action state,
and timestamp behavior.

The replacement uses:

- a weak owner key with referential equality;
- a process-local monotonically increasing owner ID that remains stable for the life of an owner;
- a weak-reference queue that removes stale owner-registry entries;
- a tile key containing owner identity, tile X, and tile Y; and
- `Comparable` ordering by stable owner ID and tile coordinates, consistent with key equality.

`tools/build-reference-imagen-cache-patch.ps1` must reproduce the original collision for two
distinct owners with the same hash, pass the replacement regression including concurrent key
creation, compare the erased top-level ABI with `javap`, emit exactly three replacement classes,
and produce the same JAR digest in consecutive builds. JAR entry timestamps are fixed; every
unrelated original entry remains byte-identical.

`tools/deploy-reference-imagen-cache-patch.ps1` audits the archive, preserves the exact original
under a non-JAR rollback name, stages same-volume replacement, verifies the deployed digest, and
supports explicit rollback only while the reference server is stopped. The original global
seven-worker setting and the temporary one-worker setting are both preserved separately.

Before another revision-4 run, restart the reference JVM with the reproducible patched JAR and
the restored seven-worker setting, then require zero errors from:

- 10,000 standalone WMS GetMap responses;
- 10,000 standalone WCS GetCoverage responses, exceeding the original 8,889-request reproduction;
- 4,000 mixed WMS/WFS/WMTS/WCS reference requests; and
- 300 seconds of exact reference/candidate mixed traffic.

Bind those results to the current source commit, deployed JAR digest, qualified worker count, and
both preserved failed checkpoints in a non-secret machine-readable manifest.

## Consequences

The final qualification with seven workers completed WMS 10,000, WCS 10,000, mixed 4,000, and
paired 300 seconds/745 pairs with zero reference or candidate errors. The original scheduler
parallelism is retained, so the diagnostic serialization no longer masks throughput or races.

This is a narrowly pinned reference-runtime patch, not a claim that the upstream ImageN release is
fixed. Upgrading ImageN or GeoServer requires re-auditing the upstream implementation and must not
silently carry the replacement forward. The preserved original JAR permits rollback, but rollback
invalidates the raster qualification. The bounded result authorizes a fresh zero-state 86,400-second
run; it does not itself pass endurance or final acceptance.
