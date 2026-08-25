# ADR 0486: Prepare exact OGC CITE runner statement bytes without claiming a signature

## Status

Accepted as a local pre-signing interface. It creates no release evidence.

## Decision

`prepare-ogc-cite-runner-signing-request.ps1` accepts only a complete schema-2 external-loopback
Candidate set with seven exact-cardinality PASS results. It rehashes every execution manifest and raw
EARL report, binds the retained image config, OCI runtime descriptor, archive, suite policy, Candidate
source and distinct runner source, and creates deterministic schema-2 execution-statement bytes.

The output status is `awaiting_signature`, `signature_required=true`, and
`release_eligible=false`. It contains no detached signature and cannot be consumed as schema-3 OGC
evidence. An authorized independent runner must sign the exact statement bytes, and a distinct
verifier must validate that signature under the approved trust root before the existing schema-3
intake and component assembler may run.

## Consequences

The project can hand off one unambiguous byte sequence instead of asking an external signer to
reconstruct report metadata. Local preparation does not satisfy the external signature gate and does
not authorize a GitHub workflow, component signing, or revision-4 endurance execution.
