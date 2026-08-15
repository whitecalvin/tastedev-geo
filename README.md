# TasteGeo

TasteGeo is a Rust implementation of the OGC spatial-service compatibility profile defined by the parent workspace documents.

The project is developed phase by phase. A feature is not considered complete until its required unit, integration, differential, security, and conformance evidence exists.

## Verification

The workspace minimum supported Rust version is pinned in `rust-toolchain.toml`. Run the normal quality gates with:

```text
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo test --workspace --doc
```

The CI supply-chain job installs pinned `cargo-deny`, `cargo-audit`, and `cargo-cyclonedx` versions, rejects disallowed licenses, advisories, yanked or wildcard dependencies and non-registry sources, and preserves validated CycloneDX JSON SBOMs as build artifacts. On trusted push runs it also creates a GitHub/Sigstore provenance attestation over every generated SBOM; pull requests retain read-only permissions and cannot mint attestations. Equivalent local commands are:

```text
cargo deny check
cargo audit --deny warnings
cargo cyclonedx --format json --all-features
```

After a trusted push, verify a downloaded SBOM against the repository identity with GitHub CLI:

```text
gh attestation verify path/to/workspace.cdx.json --repo OWNER/REPOSITORY
```

The attestation step is pinned to an immutable action commit. A successful hosted push and the
verification command output are still required release evidence; workflow configuration alone is
not treated as a passed provenance gate.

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

## Operations

- [Authentication and security boundary](docs/operations/security.md)
- [Durable state backup and recovery](docs/operations/durable-state.md)
- [Shadow, canary, and rollback](docs/operations/shadow-canary-rollback.md)
- [Performance, endurance, and fault evidence](docs/operations/release-evidence.md)
- [Container runtime contract](docs/operations/container-runtime.md)
