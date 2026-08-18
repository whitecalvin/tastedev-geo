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
  Cloud. Keep the pinned attestation action as the GitHub-private-Sigstore signer, tolerate only its
  API-persistence step failure, then require the runner-created bundles to verify offline against a
  freshly retrieved GitHub trusted root with an exact one-bundle-per-subject binding. Preserve the
  verified detached bundles and trusted root as workflow artifacts.

## Consequences

The runtime archive gate still fails closed for verifier exceptions, missing success markers,
digest mismatches, malformed archives, or concurrent mutation. Hosted fuzz remains reproducible at
the pinned toolchain and tool version; changing either requires an explicit policy and evidence
update.
