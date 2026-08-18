# ADR 0379: Hosted verifier process state and fuzz toolchain

## Status

Accepted — 2026-08-18

## Context

The hosted network-isolated build produced valid bounded build evidence and the evidence verifier
reported `PASS`, but the runtime archive verifier subsequently rejected it. The wrapper inspected
`LASTEXITCODE`, which PowerShell does not reset when a successful PowerShell script returns without
calling `exit`; a nonzero native tool probe from earlier work therefore leaked across the verifier
boundary.

The hosted fuzz job installed a pinned nightly toolchain but compiled pinned `cargo-fuzz` with the
workspace stable Cargo. A transitive locked package required a newer compiler than that stable
toolchain, so the campaign stopped before creating evidence.

After removing the stale exit-code dependency, the hosted verifier reached the image execution
identity check. Docker omitted an implicit empty working directory from the saved image config,
while the verifier required the field to be present. The runtime behavior was root-directory based
but its identity was not explicit in the image source.

## Decision

- Treat a terminating error or the exact bounded `PASS` marker as the PowerShell evidence-verifier
  result. Do not consult ambient `LASTEXITCODE` after invoking a PowerShell verifier.
- Seed a nonzero native exit code in the runtime artifact self-test before a valid verification so
  stale process state cannot regress unnoticed.
- Install `cargo-fuzz` with the same pinned nightly toolchain used to build and execute fuzz targets.
- Verify the exact pinned nightly and `cargo-fuzz` installation command in the hosted fuzz policy
  self-test.
- Set `WORKDIR /` in both runtime image construction paths and require `/` in the source policy and
  saved-image verifier.
- Accept Docker's equivalent absent, null, or empty-array serialization of `CMD []`, while rejecting
  every non-empty inherited command. Keep all other execution identity fields mandatory and report
  their contract failures separately.
- User-owned private repositories cannot persist GitHub artifact attestations without Enterprise
  Cloud. The action also leaves no local bundle when that API call fails, so it cannot be used as a
  detached-signature fallback. Manual main-branch runs instead install Cosign through a
  commit-pinned installer at an exact Cosign release. A deterministic manifest binds each subject's
  workspace-relative path, byte length and SHA-256 digest to the source commit, repository and exact
  workflow ref. Sign that manifest with GitHub Actions OIDC, verify it immediately against the exact
  workflow certificate identity and issuer, re-hash every subject after signing, and preserve both
  manifest and Sigstore bundle. Regular Cargo hard links are accepted because they do not redirect
  path resolution; symbolic links remain rejected and the post-sign re-hash closes concurrent
  mutation through another hard-link name.

## Consequences

The runtime archive gate still fails closed for verifier exceptions, missing success markers,
digest mismatches, malformed archives, or concurrent mutation. Hosted fuzz remains reproducible at
the pinned toolchain and tool version; changing either requires an explicit policy and evidence
update. Private-repository signatures remain independently verifiable without changing repository
visibility or relying on GitHub's private attestation persistence API.
