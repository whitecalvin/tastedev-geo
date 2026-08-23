# ADR 0404: OGC conformance component assembly

External report provenance materialization is strengthened by the runner statement and signature
binding in ADR 0445 and the seven-suite cardinality in ADR 0449.

## Status

Accepted. Actual external CITE evidence and a signed component remain pending.

## Context

The release component policy requires five distinct `ogc-conformance` checks: `ows-common`, `wms`,
`wfs`, `wmts`, and `wcs`. Passing the internal matrix alone is insufficient, while manually writing
five PASS artifacts could detach a result from its source revision, candidate image, raw CITE report,
or pinned suite environment.

## Decision

`tools/write-ogc-conformance-component-evidence.ps1` first requires the complete release-mode matrix:
ten exact internal tests and seven externally validated suite reports mapped to four CITE cases. It requires an exact clean source
identity, takes stable snapshots of the matrix and CITE manifest, and rechecks every raw report's byte
length and SHA-256 after validation.

Only then does it create five distinct canonical check artifacts. Each service check binds the exact
source/image, internal case set, complete raw external report array, suite identities/versions/commits,
suite-policy byte digest, TEAM Engine version and commit, runner-environment digest, matrix digest,
and external manifest digest. The OWS
check binds the internal common case and matrix. The fixed generic component gate evaluates the exact
five-check inventory and materializes a PASS-only report using create-new output semantics. The
assembler self-test passes that exact report to the independent component signature verifier's
identity and fixed-check policy path. It also proves that removing any one OGC check is rejected;
no cryptographic signature or release PASS is synthesized by this test.

## Consequences

Synthetic self-tests prove fixed cardinality, distinct evidence digests, policy evaluation,
independent-verifier input compatibility, missing-check rejection, and overwrite rejection but are
not release evidence. Without all seven real external suite reports the writer cannot create a component
report. A later trusted signing and cryptographic independent verification step remains mandatory
before final bundle assembly.
