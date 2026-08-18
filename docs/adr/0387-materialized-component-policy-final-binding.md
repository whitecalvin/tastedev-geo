# ADR 0387: Final acceptance materializes component policy and signed reports

## Status

Accepted.

## Context

ADR 0386 made each component report bind the exact checked-in component policy before signing. The
schema-3 final bundle retained the signed report bytes and their signature result, but did not retain
the common component policy bytes. An independent final auditor could therefore verify the report
digest and signature metadata yet could not reconstruct the policy digest or prove that the signed
report contained the fixed component/check set.

The immutable final package must be self-contained. A prior verifier's local checkout is not an
acceptable substitute for the policy bytes used to authorize all nine component reports.

## Decision

Advance only the final acceptance input to schema 4. Release policy/evidence remains schema 3, and
the assembly manifest remains schema 1.

Schema 4 adds `component_evidence_policy_digest` to the final bundle and requires one common
`component-evidence-policy` artifact. The assembler and independent final gate both:

- hash and parse the bounded policy artifact with deny-unknown-fields;
- validate its revision, exact nine components, and every fixed required-check set against the
  compiled contract;
- hash and parse every `component:<id>:evidence` artifact as the standardized schema-1 component
  report;
- require each report policy digest to equal the materialized policy bytes;
- require exact report/component ID, decision, source revision, candidate image, check cardinality,
  check identities, and distinct check evidence digests; and
- repeat these checks after deterministic assembly before emitting the final input.

The deterministic package now contains 67 artifacts. Previous final acceptance schemas 1–3 are
rejected rather than upgraded or supplied with an inferred policy.

## Consequences

The immutable package is sufficient to reproduce the component-policy decision boundary without
access to the checkout that ran signature verification. A signed arbitrary, stale, or policy-spliced
report cannot pass final assembly merely because its byte digest matches a component fragment.

This validates policy and signed-report structure, not the truth of the external observations.
Actual signatures, hosted/OCI/distributed executions, same-identity differential evidence, and the
uninterrupted endurance result remain mandatory release inputs.
