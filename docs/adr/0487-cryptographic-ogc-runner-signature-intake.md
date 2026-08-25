# ADR 0487: Cryptographic OGC runner-signature intake

## Status

Accepted.

## Decision

Schema-3 OGC CITE evidence is not accepted merely because its manifest says that a runner
signature was verified. Release-mode intake directly executes the policy-bound Cosign 3.0.6
binary against the exact schema-2 execution statement and Sigstore bundle. It supplies an explicit
trusted root and certificate identity/issuer policy, then rechecks every input snapshot.

The verification policy binds hashes of the verifier binary, trust root, certificate identity, and
OIDC issuer. The manifest's verifier and trust-root digests must match those same local inputs.
The combined conformance gate and component assembler must propagate all three verification paths;
omitting any one fails closed. Self-tests validate policy structure only and never produce
release-eligible cryptographic evidence.

## Consequences

An operator-provided `signature_verification` string or detached opaque bytes cannot satisfy the
release gate. Actual independent signer bytes, an approved trust root, identity policy, and the
pinned verifier are still required before external OGC evidence can become a PASS component.
