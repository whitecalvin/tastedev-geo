# ADR 0370: Hosted and distributed provenance is mandatory for release evidence

## Context

Release evidence schema 2 bound measurements to source, candidate image, fixtures, policy,
toolchain, and SBOM identities. A structurally valid document could still be assembled entirely
from one local node without identifying a hosted build attestation, the controlled measurement
environment, or an independent-node run. That is insufficient for the final hosted, OCI, and
distributed acceptance gates.

## Decision

Advance the release evidence input and report to schema 3. Provenance additionally requires
`sha256:` identities for the hosted build attestation, measurement-environment manifest, and
distributed-run manifest, plus an independent node count from 2 through 256. Unknown or missing
fields, malformed digests, and a single-node claim are invalid before metrics are evaluated.
The CLI deserializer validates the numeric schema marker directly and rejects previous, missing,
or duplicate markers before release metrics are evaluated.

The external assembler must verify signatures, bind all manifests to the same source and candidate
image, and establish that node identities and resource controls are genuine. This evaluator only
validates the bounded non-secret identities and does not claim cryptographic trust by itself.

## Consequences

Local smoke, the in-progress single-host endurance run, and synthetic hosted-verifier self-tests
cannot produce a release PASS document. Final assembly needs retained hosted/OCI attestation and
independent distributed execution evidence. Existing schema 2 inputs fail closed and must be
regenerated rather than silently defaulting the new fields.
