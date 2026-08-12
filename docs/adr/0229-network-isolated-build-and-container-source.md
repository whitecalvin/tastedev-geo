# ADR 0229: Network-isolated build and immutable container sources

## Status

Accepted as a hosted release-evidence mechanism; the first hosted artifact is pending.

## Context

Locked and offline Cargo resolution prevents Cargo from fetching undeclared dependencies, but it
does not remove network interfaces from subprocesses launched by transitive build scripts. The OCI
Dockerfile also used mutable builder and runtime tags.

## Decision

The hosted CI vendors the locked graph before executing any build script, pulls a digest-pinned Rust
1.88.0 builder, and then builds the entire all-feature release workspace in a disposable Docker
container with `--network none`, a read-only source bind, bounded temporary filesystems, and Cargo
`--locked --offline`. Raw build output is deleted. The retained bounded JSON contains only the source
commit, immutable image digest, policy booleans, exit status, routed build-tool summary,
generated-output tree summary, and final server binary SHA-256.
The host then reads only the binary's ELF `DT_NEEDED` names, rejects anything outside the reviewed
bounded system-library allowlist, and adds the unique names to the summary.

`tools/test-hosted-network-build-evidence.ps1` requires exactly one summary and validates its exact
schema, source commit, immutable image, isolation flags, successful exit, binary digest, routed
build-tool allowlist and generated-output digest, and ELF dependency allowlist. Its self-test proves
that unexpected shared libraries, tools, and generated-output mutations are rejected. ADR 0234
defines the privacy-preserving wrapper and output-tree boundary. A separate static policy pins both OCI
Dockerfile base stages by digest and rejects mutable Dockerfile frontend or `latest` references.
The summary is limited to 1 MiB, decoded as strict UTF-8 JSON at depth 32, and recursively rejects
duplicate object keys before PowerShell object conversion. A repeated security-critical key cannot
therefore exploit last-key-wins parsing even when the file otherwise matches the exact schema.
Schema and process exit fields must also retain integer JSON types; numeric-looking strings are not
coerced into valid release evidence.

The same job assembles a runtime-only image from the already hashed binary, a CA bundle extracted
from the pinned builder, and the pinned Debian base. Its Docker build has `--network none` and no
runtime-stage `RUN`. A disposable container must start with `--network none`, a read-only root,
read-only empty data directory, bounded tmpfs, all capabilities dropped, and
`no-new-privileges`; Docker health and an explicit in-container health probe must pass, and SIGTERM
must produce exit code zero. The image ID and successful runtime booleans, including runtime network
isolation, are part of the exact-commit summary. Static policy verifies the exact runtime command,
mount, identity, health, and shutdown boundaries so workflow drift fails before hosted execution.
The extracted CA bundle must be non-empty and no larger than 16 MiB. Its SHA-256 is computed before
runtime assembly, rechecked while writing schema 3 evidence, and later compared with the final file
selected by ordered OCI layer semantics. This binds the runtime trust bytes to the immutable builder
copy without claiming that every included root is approved by deployment policy.
After the successful rehearsal, the job saves the exact tagged image as a non-empty Docker archive,
binds its SHA-256 to the bounded summary, retains the archive for 30 days, and attests that exact
archive on trusted push events. Pull requests can preserve artifacts but cannot mint attestations.
On trusted push events, the exact built server path is retained separately and attested with the
immutable `actions/attest` revision. Pull requests cannot mint attestations. A static workflow
policy verifies the scoped permissions, trusted-event guard, artifact path, subject path, and action
revision.

## Consequences

A successful hosted job is reproducible evidence that direct build-script subprocess networking was
unavailable for that source commit and Linux build. It also binds explicitly routed common build
tools and generated `OUT_DIR` files, but is not a kernel-complete process trace and does not audit
the semantic behavior of native tools, prove the runtime image contract, attest a final OCI image, or replace final OCI
linkage inspection. The workflow defines a runtime contract rehearsal, but local static checks do
not prove that it ran. Until the hosted binary, runtime summary, and attestation are retained and independently
verified, the release security, provenance, and OCI gates remain HOLD.
