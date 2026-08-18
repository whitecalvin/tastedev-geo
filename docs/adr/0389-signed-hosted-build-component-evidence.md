# ADR 0389: Signed hosted-build component evidence

## Status

Accepted on 2026-08-19; actual exact-commit hosted artifact pending.

## Context

The manual workflow already preserves a network-isolated build report, a rehearsed runtime archive,
CycloneDX documents, and detached Sigstore manifests. Those artifacts prove important hosted-build
properties, but the final fixed nine-component policy cannot consume them until the four exact
`hosted-build` checks are represented by distinct bounded artifacts, evaluated by
`component-evidence-gate`, and signed as one component report.

Hand-authored PASS JSON would not prove that the source revision, runtime archive, SBOM subjects,
workflow policy, or upstream job outcomes were the observed inputs.

## Decision

- Add a workflow-dispatch-only `hosted-build-component` job after test, supply-chain, and
  network-isolated-build succeed.
- Download the exact build report, runtime archive, 28 CycloneDX documents, and SBOM signature.
- Re-run the bounded network/runtime verifiers, validate strict duplicate-key-free JSON, bind every
  SBOM subject to its downloaded bytes, and independently verify the SBOM Sigstore bundle.
- Emit four distinct check reports: `clean-build`, `workspace-tests`, `sbom-provenance`, and
  `reproducibility`.
- Run the fixed `component-evidence-gate` against an exact artifact inventory, then directly sign
  its PASS report bytes with pinned Cosign 3.0.6. The preserved bundle must verify with that report
  as the `verify-blob` subject; a signature over an intermediate subject manifest is insufficient.
- Keep the producer create-new, bounded, path-confined, and fail-closed on source, workflow, job,
  image, digest, subject, or signature drift.

## Consequences

The next successful manual exact-commit run can produce the first actual signed final-policy
component without fabricating external observations. The local self-test and a prior-artifact input
shape diagnostic do not promote the component by themselves. The remaining eight components,
production controls, endurance run, and final immutable bundle remain HOLD until their own evidence
is complete and signed.
