# ADR 0419: Materialize hosted build details

- Status: accepted
- Date: 2026-08-22

## Context

The initial hosted-build component retained the network build evidence digest and the SBOM manifest
digest, bundle digest, and subject count. It did not retain the accepted network build controls or the
28 subject path, size, and digest records. Independent inspection therefore depended on detached JSON
inputs even though their bytes had been validated and signed.

## Decision

Materialize the complete strict-validated network build evidence document in the clean-build artifact
and the complete strict-validated SBOM manifest in the sbom-provenance artifact. Before publication,
compare both nested documents exactly to the snapshots that passed runtime archive, subject byte, and
Cosign verification. Make the writer self-test execute the actual generic component gate against the
four generated artifacts and send that PASS report through the independent signature-input verifier;
the production workflow retains its separate explicit gate step.

## Consequences

The signed component commits to the actual hosted controls and all SBOM subject identities rather
than only aggregate digests. Runtime archive bytes and the signature bundle remain separately
digest-bound artifacts. Synthetic tests do not replace an authorized exact-main hosted run or
independent verification.
