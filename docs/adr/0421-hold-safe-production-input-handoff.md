# ADR 0421: Prepare one HOLD-safe production input handoff

- Status: accepted
- Date: 2026-08-22

## Context

Five production release gates require the same immutable source and candidate image identity, but
their checked-in templates had to be copied and edited independently. That manual boundary could
leave inconsistent identities, overwrite an earlier observation set, or accidentally present an
unobserved template as release evidence.

## Decision

Provide one clean-source preparer that binds the exact source and image identities into the OGC
CITE, distributed-runtime, OCI-runtime, rollout, and migration/recovery templates. Write the five
inputs plus a deterministic digest manifest only into a new directory outside the Rust tree. Before
publishing, require every typed production template to return HOLD without a report and every OGC
report placeholder to remain empty. Mark the manifest and every input record as non-release HOLD
state. Reject dirty or mismatched source, linked or malformed templates, existing output, and
in-tree output. Register the deterministic/overwrite/HOLD behavior as supply-chain case
`SUPPLY-013`. Before atomic publication, invoke a separate verifier that reparses strict
duplicate-free UTF-8 JSON, checks the exact six-file inventory and every recorded digest, repeats
identity and HOLD/no-report validation, and detects mutation during verification.
Negative regressions independently cover raw input mutation, duplicate manifest keys, an extra file,
and identity drift accompanied by recomputed input and manifest digests.

ADR 0445 extends the current handoff to seven files by adding the source/image-bound OGC runner
statement template and requiring exact statement-to-manifest report equality. The original
six-file contract remains historical.

## Consequences

Operators receive one internally consistent checklist without synthesizing observations, PASS
reports, signatures, workflow runs, or endurance evidence. Each external system must still replace
the HOLD observations in a separate working copy with actual measurements and pass its independent
gate; the generated handoff remains an immutable transfer baseline. The aggregate release therefore
remains HOLD until those external artifacts exist and are independently verified.
