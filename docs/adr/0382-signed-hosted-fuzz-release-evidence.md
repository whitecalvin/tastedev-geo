# ADR 0382: Signed hosted fuzz evidence is required for release resolution

## Status

Accepted.

## Context

The hosted fuzz job retained three bounded campaign summaries, and the local verifier rejected
crash artifacts, missing targets, nonzero exits, and empty coverage. The security matrix could not
resolve `FUZZ-002`, however, because those summaries were not cryptographically bound to the exact
source revision. A successful workflow status and an unsigned, expiring artifact are insufficient
inputs for an immutable final acceptance bundle.

## Decision

Manual main-branch fuzz jobs sign the three successful summaries with the same pinned Cosign and
GitHub Actions OIDC identity used by the other hosted component evidence. Signing occurs only after
the campaign result gate passes. The retained artifact contains the three summaries, the bounded
subject manifest, and its Sigstore bundle.

The verifier requires exactly the three declared targets, exact bytes and SHA-256 binding, an exact
40-character source revision, the main-branch workflow identity, and a parseable bounded bundle.
The security matrix accepts the evidence, attestation, and expected source only as an all-or-none
release input and resolves only `FUZZ-002`; production distributed controls and the independent
native/FFI semantic audit remain pending.

## Consequences

- Hosted fuzz evidence can be incorporated into the immutable component bundle without trusting
  an artifact name or workflow conclusion alone.
- A missing signature, cross-commit splice, changed summary, incomplete target set, or malformed
  bundle fails closed.
- The local verifier checks subject binding. Cryptographic certificate and transparency-log trust
  are established by the pinned signing job and must be independently reverified during final
  bundle assembly.
