# ADR 0488: Create-new signed OGC evidence finalization

## Status

Accepted.

## Decision

Operators must not hand-author schema-3 OGC CITE evidence after the independent runner signs the
prepared statement. `finalize-ogc-cite-signed-evidence.ps1` accepts only the preserved
`awaiting_signature`, non-release-eligible request, its exact seven report files, the detached
Sigstore bundle, pinned verifier, approved verification policy and trusted root.

The finalizer rehashes every input, directly executes the independent runner-signature verifier,
copies only bounded regular files into a new staging directory, writes the schema-3 manifest from
the verified statement, and runs strict release intake over the staged result. It rechecks every
source snapshot immediately before a single directory rename. Existing output is never overwritten;
failure removes only the process-owned staging directory. An unsigned-request self-test proves that
no output is created before cryptographic verification.

## Consequences

The finalizer removes an error-prone manual promotion boundary but does not create or simulate a
signature. Until the approved independent signature and trust inputs exist, the original request
remains HOLD and no schema-3 release evidence can be produced.
