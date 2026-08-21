# ADR 0399: Local immutable image/state rollback remains diagnostic

## Context

The repository retained a hosted runtime archive for the previous exact source while the current
dirty worktree had a separately built restricted runtime image. Production acceptance requires an
immutable previous image and matching state rollback, but no production traffic controller or
registry-backed deployment was available.

## Decision

- Add `tools/test-local-oci-image-state-rollback.ps1` and require two distinct Docker image IDs.
- Initialize bounded GeoTIFF catalog, style, durable state, and WMTS cache with the previous image.
- Start the current image against those exact read-only data and writable cache/state mounts, run
  authenticated safe reads, and stop it gracefully.
- Start the previous image again against the same matched mounts and require identical tile, cache,
  state, and source-data digests across the previous/current/previous sequence.
- Apply non-root runtime identity from the images, read-only root, network isolation, dropped
  capabilities, no-new-privileges, init, tmpfs, and CPU/memory/PID limits to every instance.
- Mark the result `automatic_rollback=false` and `release_eligible=false`. A local operator-directed
  sequence cannot replace a production controller decision, registry digest/signature, traffic
  observation, or independently verified hosted artifact binding.

## Evidence

Three fresh restricted containers completed the previous/current/previous sequence. The two image
IDs were distinct, all health and safe-read probes passed, every process stopped cleanly, and the
WMTS tile, cache entries, durable catalog state, and read-only GeoTIFF bytes remained identical.
No owned container remained.

## Consequences

TasteGeo now has executable local evidence that the retained previous runtime can recover its
matched state and cache after the current runtime has mounted them. Production automatic rollback,
registry-backed storage, image signing, and clean exact-source hosted repetition remain HOLD.
