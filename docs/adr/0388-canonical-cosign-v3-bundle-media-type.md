# ADR 0388: Canonical Cosign v3 bundle media type

## Status

Accepted on 2026-08-19.

## Context

The hosted workflow pins Cosign 3.0.6 and successfully signs and verifies the fuzz evidence in the
runner. Independent verification of the downloaded artifact found that the local fuzz evidence
validator still accepted only the older parameterized Sigstore bundle media-type spelling. Cosign
3.0.6 emits the canonical `application/vnd.dev.sigstore.bundle.v0.3+json` form, so valid current
artifacts were rejected before their source and subject bindings could be consumed by the security
matrix.

Accepting an open-ended media-type pattern would hide future bundle schema changes. Treating the
hosted job result alone as sufficient would also leave the independent artifact path untested.

## Decision

- Require the exact canonical Cosign 3.0.6 bundle media type in the hosted fuzz verifier.
- Keep `verificationMaterial` and `messageSignature` mandatory.
- Add a negative self-test that rejects the legacy parameterized spelling.
- Verify the downloaded fuzz artifact against its exact source revision with the corrected parser.
- Independently run checksum-verified Cosign 3.0.6 `verify-blob` over the SBOM, runtime, fuzz, both
  node, and aggregate manifests before promoting the hosted evidence checkpoint.

## Consequences

Current Cosign 3.0.6 artifacts are accepted without weakening the bundle contract. A future bundle
media-type or schema revision fails closed and requires an explicit policy update, regression test,
and new exact-commit hosted evidence. This ADR does not promote the production distributed,
native/FFI audit, endurance, or final acceptance gates.
