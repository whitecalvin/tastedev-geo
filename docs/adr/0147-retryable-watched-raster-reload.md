# ADR 0147: Watched raster reloads retry and isolate cached output

## Context

The data-directory watcher accepted a changed filesystem analysis as its new baseline even when
the atomic reload failed. A transient parse, store, or filesystem failure therefore preserved the
old application snapshot but suppressed retry until a second external change occurred.

## Decision

Advance the watcher baseline only after the reload trigger succeeds. On failure, retain the prior
baseline and begin another bounded settle interval while the changed state remains observable.
Polling and settling remain configurable and non-zero, so retry frequency is bounded.

Exercise the complete bounded raster path: modify a GeoTIFF inside a watched data directory, invoke
the real serialized `DataDirReloadTrigger`, publish a new immutable handler generation, and require
the same WMTS request to return output different from the previously cached tile. Also require a
first reload failure to succeed on the next retry without another filesystem mutation.

## Consequences

Transient reload failures no longer permanently hide one observed change, and watched raster
content receives the source-content cache revision after successful publication. Persistent
failures retry once per poll-plus-settle cycle and remain visible through existing reload failure
behavior. This does not cover sources outside the watched data directory, files above the default
64 MiB analysis limit, immutable source snapshots after publication, eager deletion of unreachable
cache revisions, or multi-process and distributed notification.
