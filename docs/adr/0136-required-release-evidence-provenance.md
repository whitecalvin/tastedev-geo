# ADR 0136: Release evidence requires validated provenance

## Context

Performance and fault measurements without an immutable source, candidate artifact, fixtures,
policy, toolchain, and SBOM identity cannot be reproduced or tied to the release under review.

## Decision

Require a provenance object in release evidence schema 2. It contains a 40- or 64-character
lowercase-hex source revision, bounded toolchain and policy revision IDs, a 64-character lowercase-
hex fixture manifest revision, and `sha256:` candidate image and SBOM digests. Unknown fields,
uppercase/short/malformed hashes, URL-like IDs, and missing provenance are invalid.

Validate provenance before evaluating measurements. The aggregate report exposes only
`provenance_validated: true`; it never repeats revisions or digests. Evidence storage and signature
verification remain outside the evaluator.

## Consequences

Anonymous local smoke output cannot be passed directly to the release gate. A final evidence
assembler must supply identities from verified immutable artifacts. Syntactic validation does not
prove that a digest was signed, that an attestation is trustworthy, or that the measured process
actually ran that image; those require hosted provenance and deployment evidence.

ADR 0370 advances final acceptance to schema 3 and makes hosted-attestation, controlled-environment,
distributed-run identities and at least two independent nodes mandatory. This ADR remains the
historical basis for the original source/artifact/fixture/policy/toolchain/SBOM fields.
