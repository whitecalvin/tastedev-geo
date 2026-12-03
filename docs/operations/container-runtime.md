# Container runtime contract

The runtime image uses a numeric non-root UID/GID, has no home directory, exposes only the service
port, and performs readiness checks. Both Dockerfile base stages are immutable digest references;
`tools/test-container-source-policy.ps1` rejects mutable source drift. Production invocation must additionally provide:

- a read-only root filesystem and read-only `GEOSERVER_DATA_DIR` mount;
- a bounded writable tmpfs and, when enabled, a dedicated writable durable-state mount;
- when tile caching is enabled, a pre-created dedicated writable cache mount outside the data
  directory. `GEOSERVER_RS_TILE_CACHE_MAX_TILE_BYTES` and
  `GEOSERVER_RS_TILE_CACHE_MAX_TOTAL_BYTES` are optional strict decimal byte limits; defaults are
  4 MiB and 1 GiB, maximums are 64 MiB and 1 TiB, and total must be at least the per-tile limit;
- dropped Linux capabilities, `no-new-privileges`, CPU/memory/PID limits, and an init/reaper;
- an optional `GEOSERVER_RS_MAX_SCAN_FEATURES` strict decimal ceiling for vector predicate scans;
- an optional `GEOSERVER_RS_MAX_MAP_FEATURES` ceiling for the features of one layer drawn on a map (100,000).
  It defaults to 1,000,000, must be at least the 10,000 feature output ceiling, and cannot exceed
  100,000,000; invalid or non-Unicode configuration aborts startup without echoing its value;
- secrets through the runtime secret provider, never image layers or command arguments;
- a fixed immutable image digest and a previously verified rollback digest.

Before promotion, build with the locked Rust dependencies and verify non-root identity, read-only
startup, liveness/readiness, anonymous default-deny behavior, bounded temporary storage, SIGTERM
drain, restart recovery, and rollback by digest. Failure of any check blocks release. A static
Dockerfile check is useful preflight evidence but never substitutes for an actual compatible
runtime rehearsal.

The image health command is `/usr/local/bin/geoserver-rs --health-check`. This mode performs only a
bounded loopback request to the configured port and does not require `GEOSERVER_DATA_DIR` or secret
configuration. The runtime Dockerfile stage has no package-manager or other `RUN` step; it copies the
CA bundle and exact server binary from the immutable builder and the static policy enforces this
boundary.

Hosted CI assembles `Dockerfile.runtime` from the previously network-isolated server binary rather
than rebuilding it. The rehearsal requires an immutable runtime image ID, numeric non-root identity,
runtime `--network none`, read-only root and data mount, bounded tmpfs, dropped capabilities,
`no-new-privileges`, healthy Docker/direct probes, and SIGTERM exit zero. These fields are accepted only through
`tools/test-hosted-network-build-evidence.ps1` for the exact source commit.

Download `rehearsed-runtime-image` and `network-isolated-build-evidence` from the same workflow run.

For a manual run on `main`, the `distributed-runtime-node` matrix also loads that exact archive on
two separate hosted workers. Each worker repeats the non-root, read-only, network-none health and
safe-read rehearsal and signs its bounded node evidence. `distributed-runtime-aggregate` verifies
the two node signatures, rejects duplicate runner/environment identities or source/image/archive
drift, and publishes a signed `distributed-runtime-evidence` artifact. This is hosted independent-
node execution evidence; it does not replace production distributed edge, identity-provider,
shared-state, mount, or rollback verification.

Run `tools/test-hosted-runtime-artifact.ps1` with the archive, evidence directory, and expected source
commit. It verifies the archive SHA-256, bounded tar structure, compatibility manifest references,
zero-only post-terminator padding, config content digest/image ID, the OCI
layout/index/manifest descriptor chain, and the final executable regular-file payload selected by
ordered layer/whiteout semantics against the build binary SHA-256, without extraction or Docker.
The same final-filesystem scan requires a bounded non-empty regular CA bundle containing PEM
certificate boundaries after parent/target whiteouts and opaque-directory resets.
Its SHA-256 must equal the digest captured from the pinned builder before runtime image assembly.
Both files must be readable by numeric UID/GID `10001:10001`, and the server must also be executable
by that identity according to the entry owner/group/mode metadata.
Whiteouts clear only inherited state; current-layer additions win regardless of tar entry order.
The saved config must independently retain the exact `linux/amd64` platform, numeric `10001:10001`, the exact entrypoint and bounded
healthcheck, only port 8081, and the closed `PATH`/listen-address environment-name set.
The pinned standard `PATH` and exact listen-address values are both mandatory; their values are
validated without being echoed.
The archive and evidence summary are leased for the full multi-pass verification and their length and
SHA-256 are rechecked before success, so a concurrent replacement is blocked or detected.
Then verify its GitHub attestation against the
source repository. A later isolated Docker load may be used for deployment rehearsal, but it is not
the first integrity boundary. An artifact from another run or commit is not interchangeable evidence.

The local server suite separately locks the empty-data mount startup contract: bootstrap must
produce an empty active catalog without writing directory entries, readiness must succeed, and all
four core service Capabilities responses must remain available. This is a code-level preflight only;
the hosted read-only container run remains mandatory.
