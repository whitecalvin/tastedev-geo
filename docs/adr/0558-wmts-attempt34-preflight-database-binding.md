# ADR 0558: WMTS Attempt 34 preflight database binding failure

## Status

Accepted on 2026-08-31 as a preserved orchestration/preflight-input failure. No official WMTS
suite was executed.

## Context

Docker Desktop passed six consecutive stability probes and Attempt 34 was confirmed zero-state.
A new bounded 187-file Rust snapshot, validated 65-file WMTS fixture and eight pinned OGC/TEAM
Engine repositories were fixed. The locked offline optimized candidate was built exactly once with
`CARGO_BUILD_JOBS=1`, and its source/binary/harness binding passed.

The PostGIS fixture was started exactly once. Runtime port binding, host TCP and final-generation
database readiness passed, leaving one isolated container, volume and network. The separately
bounded authenticated preflight was then invoked exactly once. It failed at PowerShell parameter
binding before starting the candidate because the fixture metadata did not publish the non-secret
database name required by the preflight caller.

## Decision

- Classify the failure as `orchestration-preflight-input`, not a TasteGeo protocol or storage
  product defect.
- Preserve the Attempt 34 source, candidate, fixture, container, volume, network and non-secret
  diagnostics.
- Record build count 1, fixture-start count 1, authenticated-preflight count 1 and official-suite
  count 0. Do not reuse or automatically retry Attempt 34.
- Add the fixed `cite_wfs20` database identity to generated runtime metadata and enforce it in the
  PostGIS initializer static regression test.
- Keep the latest completed official WMTS result at Attempt 9: 62 total / 58 pass / 0 fail / 4
  applicability skips.
- Require a new zero-state attempt and separate exactly-once approval for another official run.

## Evidence

- `.runtime/wfs20-cite-attempt-34/candidate/evidence/source-binding.prebuild.json`
- `.runtime/wfs20-cite-attempt-34/candidate/evidence/source-binary-harness-binding.json`
- `.runtime/wfs20-cite-attempt-34/candidate/evidence/official-attempt34-preflight-failure.json`
- `.runtime/wfs20-cite-attempt-34/candidate/evidence/wmts10-authenticated-preflight.stderr.log`
- `.runtime/wfs20-cite-attempt-34/fixture/runtime-metadata.json`
- `.runtime/ogc-cite-runner-sources-wmts-a34/ogc-cite-runner-source-manifest.json`

GitHub workflows, signing, deployment and revision 4 were not executed.
