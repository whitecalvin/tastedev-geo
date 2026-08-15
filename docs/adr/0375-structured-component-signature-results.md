# ADR 0375: Bind structured component signature results

## Context

Final acceptance schema 2 recomputed every declared artifact digest, but the component decision and
signature-verification artifact remained semantically independent. Arbitrary bytes with the declared
digest could occupy the verification-result slot while the bundle separately claimed `pass`. The
detached signature bytes themselves were also not part of the required artifact set.

## Decision

Require final acceptance input schema 3. Each component adds a distinct detached-signature SHA-256
identity, and the CLI requires the corresponding regular-file artifact. Component evidence,
signature, and signature-result digests are unique across the complete component set.

Parse every signature-result artifact as deny-unknown-fields schema 1 JSON capped at 1 MiB. It must
set `verified` to true and exactly repeat the component ID and decision, source revision, candidate
image digest, evidence digest, detached-signature digest, verifier ID, verifier-binary digest,
verification-policy digest, and trust-root digest. Hashing and parsing use bytes captured from the
same open file handle. A missing, malformed, false, stale, cross-spliced, or mismatched result is
invalid before aggregate acceptance. Previous final acceptance schemas are rejected.

The schema also binds the complete embedded release policy to a `release-policy` artifact digest.
The CLI hashes and parses the bounded policy bytes from the same open file handle and requires exact
structural equality with the policy used to evaluate the measurements. A caller cannot retain an
approved policy revision label while weakening SLO thresholds or required fault scenarios inside the
final bundle.

## Consequences

A caller cannot obtain final PASS by hashing unrelated verification-result bytes or by attaching a
valid result for another component, signature, build, policy, verifier, or trust root. The gate still
does not implement a universal cryptographic verifier: the declared verifier must create the signed
result under the bound policy and trust root on independently controlled infrastructure. Actual
signed artifacts remain required, so the current release decision stays HOLD.
