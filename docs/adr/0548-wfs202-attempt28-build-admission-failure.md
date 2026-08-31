# ADR 0548: WFS 2.0.2 Attempt 28 build admission failure

## Status

Accepted on 2026-08-31 as a preserved execution-environment failure. No official WFS result was
produced.

## Context

Attempt 28 was authorized for one optimized candidate build, one zero-state fixture start after a
successful build, and one official WFS 2.0 execution after authenticated readiness. The attempt
began without an Attempt 28 directory, process, container or volume. A bounded 187-file source
snapshot was fixed, the pristine 64-file WFS data directory was copied, the full-applicability
profile was applied and the digest-bound ETS 1.43 v3 artifact was injected exactly once.

The locked offline optimized build was invoked exactly once. Rust compilation terminated before a
candidate binary was produced because Windows could not map compiler inputs after exhausting
available virtual memory (`os error 1455`). This is an execution-host admission failure, not an
observed TasteGeo product defect.

## Decision

- Preserve the Attempt 28 directory, source snapshot, injected harness and build logs.
- Do not retry the build under the existing authorization.
- Record build count 1 and fixture, authenticated preflight and official suite counts 0.
- Keep the WFS 2.0 official conformance result unresolved; Attempt 27 remains the latest completed
  official observation.
- Require a new exactly-once authorization only after the Windows page-file/commit limit is raised
  or sufficient memory pressure is removed.
- Continue product-defect work that does not require a new WFS official execution.

## Evidence

- `.runtime/wfs20-cite-attempt-28/candidate/evidence/official-attempt28-admission-failure.json`
- `.runtime/wfs20-cite-attempt-28/candidate/evidence/source-binding.prebuild.json`
- `.runtime/wfs20-cite-attempt-28/candidate/evidence/cargo-build.stderr.log`
- `.runtime/wfs20-cite-attempt-28/harness-injection-state.json`

The bounded source digest is unchanged after the failed build. No candidate binary, Docker
container, volume, fixture, authenticated preflight or official output exists. GitHub workflows,
signing and revision 4 were not executed.
