# ADR 0033: Container runtime and shutdown boundary

## Status

Implemented and unit verified. OCI build and read-only runtime rehearsal are pending because the current environment has no Docker-compatible CLI or daemon.

## Decision

- The server defaults to the safer loopback address and accepts an explicit socket address through `GEOSERVER_RS_LISTEN_ADDRESS`; malformed values fail startup without echoing their content.
- The OCI profile explicitly binds `0.0.0.0:8081`, runs as numeric UID/GID 10001, contains no data directory or secrets, and retains only certificate roots and the health-probe client in addition to the server binary.
- Unix SIGTERM and interactive SIGINT converge on the same Axum graceful-drain path and stop the data-directory watcher. Other platforms retain Ctrl-C handling.
- The documented runtime profile uses a read-only root filesystem, read-only data-dir bind mount, all capabilities dropped, no-new-privileges, and a small no-exec temporary filesystem.
- Image rollback is distinct from database migration or transaction rollback. External state requires separate backup and restoration evidence.

## Consequences

Container orchestration no longer depends on a loopback-only hard-coded bind and normal container termination can drain HTTP connections. Unit, workspace, and Phase 0 gates cover configuration parsing and the existing graceful server path. They do not prove the Dockerfile builds, the image actually runs under the documented restrictions, or backup/restore and image rollback succeed. Those items remain operational acceptance blockers until rehearsed in a container-capable environment.
