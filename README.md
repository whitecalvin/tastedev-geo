# TasteGeo

TasteGeo is a Rust implementation of the OGC spatial-service compatibility profile defined by the parent workspace documents.

The active first-release deployment profile is a container-free Windows x86_64 native binary.
Linux x86_64 and macOS Intel/Apple Silicon remain preview until actual-OS evidence is available;
Docker/OCI and Kubernetes production qualification are deferred deployment profiles. Existing
container evidence remains preserved under its original immutable identity.

The project is developed phase by phase. A feature is not considered complete until its required unit, integration, differential, security, and conformance evidence exists.

## Verification

The workspace minimum supported Rust version is pinned in `rust-toolchain.toml`. Run the normal quality gates with:

```text
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo test --workspace --doc
```

Pull requests targeting `main` and pushes to `main` run only the bounded fast workspace gate above.
Obsolete runs for the same pull request are cancelled. The read-only weekly security workflow runs
pinned `cargo-deny`, `cargo-audit`, and hosted fuzz checks without OIDC permission. An explicitly
authorized `workflow_dispatch` on the exact `main` revision additionally generates the CycloneDX
SBOM and runs the network-isolated OCI build, OIDC signatures, signed components, and hosted
distributed-node evidence. Pull requests and ordinary pushes cannot mint release evidence.
Equivalent local supply-chain commands are:

```text
cargo deny check
cargo audit --deny warnings
cargo cyclonedx --format json --all-features
```

Release signing actions and Cosign are pinned to immutable revisions. A successful, explicitly
dispatched exact-main run plus independent verification of every downloaded subject and signature is
required release evidence; workflow configuration or a fast automatic run is not a passed provenance
gate. `tools/test-ci-cost-policy.ps1 -SelfTest` verifies that expensive jobs remain weekly or
release-only.

Workspace crates are private and non-publishable. Dependency license policy is enforced for all registry dependencies.

## License

TasteGeo is licensed under `GPL-2.0-or-later`.

Copyright (c) 2026 GXSOFT Co., Ltd.

See [LICENSE.md](LICENSE.md) for the complete license and [NOTICE.md](NOTICE.md) for product and upstream attribution.

The executable is default-deny. An operator may explicitly enable read-only public WMS/WFS/WMTS/WCS with `GEOSERVER_RS_ALLOW_ANONYMOUS_READ=true`; this mode cannot be combined with bearer settings and never enables write or administration operations.

Local Basic authentication accepts only an operator-provisioned Argon2id PHC hash, never a
plaintext startup password. Configure all three of `GEOSERVER_RS_BASIC_USER`,
`GEOSERVER_RS_BASIC_PASSWORD_HASH`, and `GEOSERVER_RS_BASIC_ROLES` (`reader`, `administrator`, or
both), or none of them. This profile is mutually exclusive with anonymous and bearer profiles and
must be deployed behind authenticated TLS. See the security runbook for limits and rotation scope.

## Durable REST state

REST persistence is opt-in through `GEOSERVER_RS_STATE_PATH`. The value must name an absolute file whose existing parent directory is outside the read-only GeoServer data directory. The process never reports the configured path or document contents in errors.

On startup, a present state document is size-bounded and fully validated before its catalog is used to rediscover stores and construct the complete OWS handler graph. Each replacement preserves the previous validated primary as a sibling last-known-good backup. A damaged or missing primary is repaired only after that backup validates and its complete handler graph builds successfully; otherwise startup fails closed. Missing primary and backup falls back to the read-only data-directory import. `GEOSERVER_RS_WATCH_DATA_DIR=true` cannot be combined with durable state because the two inputs have different ownership semantics.

WFS feature-version history is independently made restart-durable with
`GEOSERVER_RS_FEATURE_HISTORY_PATH`. It must be an absolute file in an existing directory outside
the source data directory. Writes use a bounded same-directory temporary file, file synchronization,
atomic replacement, and directory synchronization where supported. Invalid or oversized history
fails startup or the committing request closed without logging the configured path or content.

WFS 2.0.2 corrigendum behavior is an opt-in qualification profile enabled with
`GEOSERVER_RS_WFS_202=true`. The normal runtime remains WFS 2.0.0. When enabled, an unversioned
GetCapabilities request negotiates 2.0.2 while explicit 2.0.0 and client-ordered AcceptVersions
selection remain supported. See [ADR 0527](docs/adr/0527-wfs202-corrigendum-execution-profile.md)
and the [machine-readable execution profile](docs/wfs202-execution-profile.json).

## Operations

- [Native deployment profile](docs/operations/native-deployment.md)
- The Windows package writer produces a source-bound executable, dependency inventory, and
  CycloneDX SBOM without promoting an unsigned or unqualified candidate.
- [Authentication and security boundary](docs/operations/security.md)
- [Durable state backup and recovery](docs/operations/durable-state.md)
- [Shadow, canary, and rollback](docs/operations/shadow-canary-rollback.md)
- [Performance, endurance, and fault evidence](docs/operations/release-evidence.md)
- [Container runtime contract](docs/operations/container-runtime.md)
