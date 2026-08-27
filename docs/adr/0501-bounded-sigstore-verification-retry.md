# ADR 0501: Bound immediate Sigstore verification retries

## Context

Exact-main manual run `33065346541` produced a valid SBOM subject manifest and Sigstore bundle, but
the downstream hosted-build component runner rejected its first immediate `cosign verify-blob`
attempt. The unchanged downloaded bytes verified successfully with pinned Cosign 3.0.6 and the full
component writer then reproduced all four checks. This identifies a transient verification-service or
trust-material availability window rather than an artifact, certificate identity, or subject binding
failure.

## Decision

The hosted-build component writer retries only the cryptographic `verify-blob` operation, at most
three times with a fixed five-second delay. It snapshots the manifest and bundle before verification
and rechecks them afterward, so retries cannot admit changed input. The verifier executable, bundle,
certificate identity, issuer, subject bytes, and component policy remain unchanged across attempts.

The writer still fails closed after the third nonzero result. It does not regenerate signatures,
change identities, weaken policy, dispatch another workflow, or promote locally reproduced evidence.
Its self-test proves both recovery on the third attempt and rejection after three persistent failures.

## Consequences

- Short-lived Sigstore availability or propagation delays no longer discard an otherwise valid
  exact-main evidence set.
- Persistent cryptographic or policy failures remain release-blocking.
- A failed historical workflow remains failed and is never relabeled; a source change requires a new
  exact-main release run after the normal review and merge gates.
