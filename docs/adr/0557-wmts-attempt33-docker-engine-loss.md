# ADR 0557: WMTS Attempt 33 Docker engine loss during fixture start

## Status

Accepted on 2026-08-31 as a preserved fixture/execution-environment failure. No official WMTS
result was produced.

## Context

Attempt 33 was authorized after the 29 verified dangling custom Docker networks had been removed.
The attempt admitted a new bounded 187-file snapshot of the current verified Rust build inputs, a
65-file validated WMTS data directory and eight pinned OGC/TEAM Engine source repositories. The
locked offline optimized candidate was built exactly once with `CARGO_BUILD_JOBS=1`.

Source, dependency lock, candidate binary and runner-source bindings passed. The zero-state fixture
start was then invoked exactly once. During that invocation the Docker Desktop Linux engine named
pipe disappeared. The initializer failed before a PostGIS container reached readiness and before
the authenticated candidate preflight or TEAM Engine could start.

After the operator restarted Docker, read-only inspection found no Attempt 33 container, volume or
network. The candidate, bounded source snapshot, runner-source manifest, fixture inputs and
non-secret logs remain preserved under the Attempt 33 runtime directory.

## Decision

- Classify the failure as `fixture-or-execution-environment`, not a TasteGeo product defect.
- Record build count 1, fixture-start count 1, authenticated-preflight count 0 and official-suite
  count 0.
- Do not reuse or automatically retry Attempt 33.
- Keep the latest completed official WMTS result at Attempt 9: 62 total / 58 pass / 0 fail / 4 skip.
- Require a new zero-state attempt and separate exactly-once approval for another official run.
- Do not update applicability or component evidence from this failed admission.

## Evidence

- `.runtime/wfs20-cite-attempt-33/candidate/evidence/source-binding.prebuild.json`
- `.runtime/wfs20-cite-attempt-33/candidate/evidence/source-binary-harness-binding.json`
- `.runtime/wfs20-cite-attempt-33/candidate/evidence/official-attempt33-fixture-failure.json`
- `.runtime/wfs20-cite-attempt-33/fixture/start-wrapper.stderr.log`
- `.runtime/wfs20-cite-attempt-33/fixture/compose-up.stderr.log`
- `.runtime/ogc-cite-runner-sources-wmts-a33/ogc-cite-runner-source-manifest.json`

GitHub workflows, signing, deployment and revision 4 were not executed.
