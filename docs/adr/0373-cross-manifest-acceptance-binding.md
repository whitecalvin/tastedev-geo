# ADR 0373: Final acceptance cross-binds source, image, and node manifests

## Context

Release evidence schema 3 requires digest identities for hosted build attestation, controlled
measurement environment, and distributed execution. Digest syntax alone does not prevent an
assembler from combining a hosted artifact for one source or candidate image with measurements
from another, nor does it establish that the declared independent nodes are distinct.

## Decision

Add a bounded acceptance binding contract. Hosted, measurement, and distributed manifests must all
repeat the exact release-provenance source revision and candidate image digest. Their evidence
digests must exactly equal the corresponding schema 3 provenance values. The distributed manifest
must contain exactly the declared 2 through 256 nodes; node IDs use the existing non-URL evidence-ID
grammar and both IDs and `sha256:` environment digests must be unique.

Return only schema version, validation state, and node count. Do not echo revisions, digests, node
IDs, paths, endpoints, or credentials. Signature verification and proof that node-specific
environment manifests represent genuinely independent infrastructure remain external requirements.

## Consequences

An acceptance assembler cannot accidentally cross-splice otherwise well-formed manifests from
different commits or candidate images. Missing nodes, duplicate identities, duplicate environment
evidence, and digest drift fail before final gate aggregation. Actual hosted and distributed
manifests are still absent, so this contract does not turn the release HOLD into PASS.
