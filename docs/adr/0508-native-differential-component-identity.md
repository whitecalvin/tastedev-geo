# ADR 0508: Bind native differential evidence to one binary identity

## Status

Accepted.

## Context

The differential runner already executed a caller-supplied, digest-checked host binary, but the
generic component input and signature verifier still required an OCI image digest at the top level.
Using an unrelated or placeholder image digest would misidentify the Windows native candidate and
would not satisfy the native final-acceptance contract.

## Decision

Extend component evidence schema 1 compatibly so an input and report contain exactly one of
`candidate_image_digest` or `candidate_binary_digest`. Existing OCI JSON retains its previous shape.
The differential writer exposes an explicit native-binary mode, omits image identity from every
native artifact, and binds the same verified binary digest through all five checks, the component
input and the report. Signing-input validation and independent Cosign verification apply the same
exclusive identity rule. A separate manual-only, exact-main native signer workflow uses the binary
identity and a distinct approval phrase and signer identity.

## Consequences

Native differential evidence can be generated and independently verified without inventing an OCI
identity. Ambiguous inputs containing both identities and inputs containing neither fail closed.
The legacy image profile remains consumable by the existing final OCI bundle and signer workflow.
The new workflow is code readiness only until separately approved, dispatched exactly once, and its
artifact independently verified; local self-tests do not constitute a signature or release PASS.
