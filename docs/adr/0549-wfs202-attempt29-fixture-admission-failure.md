# ADR 0549: WFS 2.0.2 Attempt 29 fixture admission failure

## Status

Accepted on 2026-08-31 as a preserved fixture-precondition failure. No official WFS result was
produced.

## Context

Attempt 29 was authorized for one optimized candidate build with `CARGO_BUILD_JOBS=1`, one fresh
zero-state fixture start, and one official WFS 2.0 execution only after authenticated preflight.
The attempt began without an Attempt 29 directory, process, container or volume. The bounded
187-file source snapshot, pristine WFS data copy, full-applicability profile and digest-bound ETS
1.43 v3 harness were fixed successfully.

The locked offline optimized build was invoked exactly once with one Cargo build job and passed.
The source snapshot remained unchanged and the candidate binary was bound to the source and
harness digests.

The fixture launcher was then invoked exactly once. Its fail-closed runtime-directory validation
rejected the attempt before allocating ports, generating credentials, or creating Docker resources
because the required attempt-local `official-wfs20/history` directory was absent. The manually
prepared runtime contained `feature-history.json` at the runtime root but did not contain the
separate directory required by the launcher contract.

## Decision

- Preserve the Attempt 29 source snapshot, optimized candidate, harness and evidence.
- Do not rerun the fixture launcher under the existing exactly-once authorization.
- Record candidate build count 1 and fixture-start invocation count 1.
- Record Docker container, Docker volume, authenticated preflight and official suite counts as 0.
- Classify the outcome as orchestration preparation failure, not a TasteGeo product defect.
- Require a new attempt authorization after the runtime preparation path creates and validates all
  six required runtime directories before fixture invocation.

## Evidence

- `.runtime/wfs20-cite-attempt-29/candidate/evidence/source-binding.prebuild.json`
- `.runtime/wfs20-cite-attempt-29/candidate/evidence/source-binary-binding.json`
- `.runtime/wfs20-cite-attempt-29/candidate/evidence/official-attempt29-admission-failure.json`
- `.runtime/wfs20-cite-attempt-29/harness-injection-state.json`

No automatic retry, GitHub workflow, signing, deployment or revision 4 execution occurred.
