# ADR 0502: Native-first release profile

- Status: accepted
- Date: 2026-08-28

## Context

The original core profile combined observable GeoServer compatibility with a production OCI and
Kubernetes qualification. That made an otherwise usable native Rust server depend on a paid or
externally administered container platform, two real failure domains, Kubernetes network-fault
injection, and Kubernetes-specific canary control. Those controls remain valuable, but they are a
deployment profile rather than a prerequisite for every TasteGeo installation.

The current release evidence already includes exact-source OCI, OGC CITE, differential, hosted
build, signature, and independent verification artifacts. The scope change must preserve existing evidence
and its immutable source binding. It must not relabel local or historical OCI observations as
production evidence.

## Decision

Create the machine-readable `native-windows-v1` profile.

- Windows x86_64 is the required first native platform.
- Linux x86_64, macOS Intel, and macOS Apple Silicon remain preview until actual-OS build and runtime
  evidence exists for each target.
- The first release does not require a container runtime.
- Production OCI, Kubernetes multi-zone `DIST-001`, Kubernetes network partition, Kubernetes canary,
  and Kubernetes automatic rollback are `DEFERRED` to explicit later deployment profiles.
- Native shadow, canary, automatic rollback, migration, backup, restore, and service recovery remain
  required. Deferring Kubernetes does not waive the corresponding platform-independent operating
  behavior.
- The independent native/FFI audit remains required because it concerns the native executable and
  transitive decoder/database boundary, not Docker.
- Revision 4 remains the final authorized 86,400-second gate after source, binary, configuration,
  fixtures, and all preceding native gates are frozen. It is never resumed, spliced, or started by
  this scope change.

## Consequences

The existing schema-1 component policy remains available for validating historical container-profile
evidence. `docs/native-release-profile.json` selects the required and deferred gates for the first
native release without mutating old artifacts. A gate marked `DEFERRED` is neither PASS nor FAIL and
cannot be represented as completed. Windows Service evidence is required before Windows becomes an
officially supported native target. Linux and macOS documentation may be prepared locally, but only
actual OS evidence can promote those platforms from preview.
