# ADR 0230: Self-contained container readiness probe

## Status

Accepted and locally verified; OCI runtime rehearsal remains pending.

## Context

The runtime image installed `curl` during image construction only to implement Docker health checks.
That mutable package-manager step required runtime-stage network access and enlarged the production
image. Reusing the normal server entry point for a probe was not possible because startup requires a
data directory and initializes every backend.

## Decision

The server binary accepts exactly one operational argument, `--health-check`. In that mode it does
not read the data directory, catalog, credentials, or backends. It derives the configured listener
port, always replaces the address with the matching IPv4/IPv6 loopback address, and performs a
two-second bounded HTTP/1.x request to `/health/ready`. Only a complete `200 OK` status line succeeds;
connect, timeout, I/O, incomplete, and non-200 results return the same non-disclosing error.

The runtime image uses that binary mode as its Docker `HEALTHCHECK`. It copies the CA bundle and
server from the immutable builder stage, uses numeric UID/GID 10001, explicitly resets the Debian
base command with `CMD []` so no inherited `bash` argument reaches the server entrypoint, and has no `RUN` instruction.
The static container policy pins these invariants.

Hosted CI uses `Dockerfile.runtime` to copy the network-isolated binary and pinned-builder CA bundle
into the pinned Debian base without recompilation. It rehearses read-only startup, Docker and direct
health checks, and graceful SIGTERM in a disposable container and records only bounded result flags
and the image ID. A successful job also saves the rehearsed image archive, records its SHA-256 in
the same exact-commit evidence, and attests the archive on trusted pushes.

The server test suite also bootstraps the same empty-data-directory profile without a cache, lock
backend, durable state, or credentials. It requires zero source and active catalog counts, no import
or store issues, a ready router, and non-empty successful WMS, WFS, WMTS, and WCS Capabilities
responses. The directory entry count must remain unchanged, so startup cannot silently create state
inside the source mount.

## Consequences

The runtime stage no longer performs package installation or requires network access during image
assembly. Unit tests cover exact argument parsing, loopback rewriting, success, non-200, truncated
responses, and empty-data-directory runtime assembly without source mutation. This does not prove
that the OCI image builds, starts read-only, drains SIGTERM, or passes the health check in a
compatible container runtime; those remain hosted/deployment HOLD items.
