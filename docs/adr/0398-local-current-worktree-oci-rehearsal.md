# ADR 0398: Local current-worktree OCI rehearsal is diagnostic evidence

The generic current-worktree evidence identity is superseded by the exact source/image schema-2
binding in ADR 0446.

## Context

The hosted restricted-OCI workflow had passed for an earlier exact commit, but the current source
contains new WFS and WMTS compatibility changes. A Docker engine became available locally before
those mixed-worktree changes could be assigned to a release commit. Reusing the old hosted archive
or treating a dirty-worktree image as final release evidence would break source-to-binary binding.

## Decision

- Add `tools/test-local-oci-runtime.ps1` as a reproducible local diagnostic gate using the same
  digest-pinned builder and runtime images as CI.
- Vendor the locked dependency graph before isolation, then compile the complete release workspace
  with no network namespace, a read-only source mount, read-only container root, and bounded tmpfs
  mounts.
- Assemble the runtime-only image without package installation and execute it with the fixed
  non-root identity, no network, read-only root, all Linux capabilities dropped, and
  `no-new-privileges`.
- Require Docker health, the direct in-container health command, graceful SIGTERM exit code zero,
  a saved image archive, and cleanup of every owned container.
- Mark the machine-readable result `release_eligible=false`. Only a clean exact commit built by the
  hosted workflow and independently verified artifacts can satisfy the release component.
- Extend the static container policy gate so pinned sources, restrictions, diagnostic-only status,
  cleanup failure behavior, and PASS-marker ordering cannot silently drift.
- Add a production-mount rehearsal that starts two separate runtime instances with a read-only data
  mount and dedicated writable cache/state mounts under explicit CPU, memory, PID, and init limits.
  Authenticated REST mutations must publish a bounded read-only GeoTIFF, its coverage, raster style,
  and layer while materializing durable state. A WMTS request must write a real PNG cache entry; the
  second instance must recover the catalog and cache, return byte-identical tile content, serve the
  safe-read profile, and leave state, cache, and source-data bytes unchanged.

## Evidence

The current worktree completed the network-isolated locked release build and restricted runtime
rehearsal. Non-root, read-only root, network isolation, capability removal, no-new-privileges,
health, graceful exit, archive hashing, and zero owned-container leftovers all passed. The generated
evidence explicitly remains local diagnostic evidence.

The production-mount rehearsal also passed ten authenticated WMS/WFS/WMTS/readiness and tile safe
reads, five authorized catalog mutations, durable-state recovery in a fresh container, actual WMTS
PNG cache materialization, byte-identical tile and cache reuse after restart, two graceful
terminations, data-mount immutability, and zero owned-container leftovers. Registry-backed storage
and immutable previous-image/state rollback remain separate production gates.

## Consequences

Actual container execution is no longer blocked by the local host. The release gate remains HOLD
until the mixed worktree is assigned to a commit and the same controls produce hosted artifacts and
signatures bound to that exact source.
