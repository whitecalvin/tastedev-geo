# ADR 0032: Supply-chain gates and private license boundary

## Status

Accepted for dependency and SBOM verification. Project license selection and signed release provenance remain pending release decisions.

## Decision

- The workspace minimum Rust version is 1.88.0. This is the first supported toolchain that permits the patched `time` dependency selected after the RustSec stack-exhaustion advisory.
- `quick-xml` is upgraded to 0.41 and `time` to 0.3.47 or later lockfile-compatible patch releases. Vulnerable earlier versions are not accepted.
- CI runs formatting, all-target/all-feature linting, unit and documentation tests, then pinned `cargo-deny` 0.20.2, `cargo-audit` 0.22.2, and `cargo-cyclonedx` 0.5.9 gates.
- `cargo-deny` rejects known advisories, yanked packages, wildcard dependencies, unknown registries, and Git dependencies. The explicit license allowlist covers only dependency licenses observed and reviewed for this private build.
- CycloneDX JSON documents are structurally checked and retained as CI artifacts. Third-party CI actions are pinned to immutable commit SHAs with their major release documented in comments.
- Every workspace crate is `publish = false`. Private crates are excluded from dependency-license evaluation because the project itself has no user-approved license yet; this does not exempt external dependencies.

## Consequences

Security remediation raises the MSRV from 1.85 to 1.88 and requires the quick-xml 0.41 attribute decoding API. A clean supply-chain gate proves the locked dependency graph has no warnings accepted by `cargo audit` and no denied `cargo-deny` findings, but it does not grant a license to the project or prove release artifact provenance. Selecting the project license, signing release artifacts, and verifying signatures remain release-gate work and must not be marked complete from this ADR alone.
