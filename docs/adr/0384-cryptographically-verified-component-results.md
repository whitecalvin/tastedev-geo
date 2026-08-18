# ADR 0384: Component fragments require live cryptographic verification

## Status

Accepted.

## Context

Final acceptance schema 3 requires every component to bind its evidence, detached signature,
structured signature-verification result, verifier binary, verification policy, and trust root.
The final evaluator validates those bytes and cross-bindings but intentionally does not invoke a
universal cryptographic verifier. Manually authoring the fragment or setting `verified: true` would
therefore leave a dangerous assembly gap.

## Decision

Add `verify-sigstore-component.ps1`. It accepts only the nine required core component IDs and a
schema-1 `PASS` evidence report that repeats the expected source revision and candidate image
digest. It snapshots the report, detached Sigstore bundle, verifier executable, verification
policy, and trust root as bounded regular files. The certificate identity and OIDC issuer are read
only from `TASTEGEO_COMPONENT_CERTIFICATE_IDENTITY` and
`TASTEGEO_COMPONENT_OIDC_ISSUER`; their values are never emitted. The verification policy contains
only their SHA-256 identities plus the exact component and verifier IDs, and the tool requires those
bindings to match before invoking the verifier.

The exact verifier executable must successfully run `verify-blob` against the supplied bundle,
explicit trust root, certificate identity, and issuer. Every snapshotted file is rehashed after
verification to detect replacement. Only then does the tool create a new output directory with a
canonical UTF-8/LF `signature-verification-result.json` and `component-fragment.json`. The result
repeats the acceptance-binding, release-policy, and release-evidence digests; the fragment binds
the result digest. Partial output is removed on assembly failure.

## Consequences

- A caller cannot create final component metadata merely by claiming that signature verification
  occurred; the configured verifier must return success over the exact evidence bytes.
- Evidence, bundle, verifier, policy, trust-root, source, image, or final-release binding drift is
  detected before output creation or by final acceptance.
- The self-test covers canonical output, digest binding, and mutation rejection but does not count
  as cryptographic release evidence. Actual component bundles still require a pinned verifier and
  trusted root on independently controlled infrastructure.
