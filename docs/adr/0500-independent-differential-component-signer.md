# ADR 0500: Independently sign fixed differential component packages

## Status

Accepted. No signing workflow has been dispatched and no release evidence is created by this ADR.

## Context

The differential component writer can produce a five-check PASS report from one clean, live,
source-bound execution, but the existing manual release workflow signs only its hosted-build and
license-review reports. Reusing that workflow would rerun expensive unrelated jobs, while signing an
unvalidated report path would allow a caller to omit or substitute the component's five artifacts.

## Decision

Use `.github/workflows/differential-component-independent-signer.yml` as a manual-only signer with a
dedicated protected environment and `contents: read` plus `id-token: write` permissions. The operator
must approve an exact evidence commit, report SHA-256, source revision, candidate image digest, and
the fixed `SIGN-DIFFERENTIAL-COMPONENT` phrase. Concurrency is bound to the approved report digest and
never cancels an in-progress signing run.

The evidence commit must contain exactly one package at
`external-evidence/differential-compatibility`: the component input, PASS report, and five fixed check
artifacts. `tools/test-differential-component-signing-input.ps1` rejects links, extra or missing
files, duplicate JSON properties, placeholders, source or candidate drift, policy drift, non-PASS
decisions, check-set changes, duplicate digests, and artifact digest mismatches. The trusted policy
checkout and digest-pinned evidence checkout are separate. Only after validation are the exact bytes
staged, signed with Cosign 3.0.6, immediately verified, and uploaded with a digest-only verification
policy compatible with the repository component verifier.

Pin the component policy and committed differential package to LF through `.gitattributes`. This
prevents Windows checkout conversion from producing a policy digest that differs from the Linux
signer without changing the JSON contract.

## Consequences

The signer does not contact GeoServer or PostGIS, rerun the differential matrix, create missing
evidence, or start endurance revision 4. A local PASS report remains HOLD until its complete package
is committed, the workflow is separately approved and run exactly once, and the downloaded bundle
is independently verified. Final structured component verification still waits for the common
acceptance binding, release policy, and release evidence identities.
