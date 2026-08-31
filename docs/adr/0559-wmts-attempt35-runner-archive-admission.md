# ADR 0559: WMTS Attempt 35 runner archive admission failure

## Status

Accepted on 2026-08-31 as a preserved runner-harness admission failure. TEAM Engine did not execute
the official WMTS suite.

## Context

The corrected database metadata contract and Docker stability probes passed. Attempt 35 fixed a new
bounded 187-file Rust snapshot, 65-file WMTS fixture, eight pinned OGC/TEAM Engine source
repositories and four local execution-harness files. The locked offline optimized candidate was
built exactly once with `CARGO_BUILD_JOBS=1`, and source/binary/harness binding passed.

The isolated fixture started exactly once. Runtime publication, host TCP and final-generation
database readiness passed. Authenticated preflight ran exactly once and passed authorization
forwarding, the attempt-local lock migration, history immutability, PostGIS hits and WMTS sample
dimension readiness.

The official console runner was then invoked exactly once. It failed its archive admission before
starting TEAM Engine because the newly pinned source checkouts did not contain the five built WMTS
and TEAM Engine ZIP artifacts. No execution manifest or official result was produced.

## Decision

- Record build count 1, fixture-start count 1, authenticated-preflight count 1, official-runner
  count 1 and TEAM Engine suite count 0.
- Preserve the Attempt 35 source, candidate, fixture, container, volume, network and non-secret
  diagnostics. Do not reuse or automatically retry Attempt 35.
- Pin the five previously verified official runner artifacts by source commit and SHA-256. A new
  fail-closed materializer copies them only between identical pinned source identities and writes a
  typed artifact manifest.
- Require archive materialization and five-file digest verification before a future official-runner
  invocation marker may be created.
- Keep the latest completed official WMTS result at Attempt 9: 62 total / 58 pass / 0 fail / 4
  applicability skips.

## Evidence

- `.runtime/wfs20-cite-attempt-35/candidate/evidence/source-binary-harness-binding.json`
- `.runtime/wfs20-cite-attempt-35/candidate/evidence/wmts10-authenticated-preflight.stdout.log`
- `.runtime/wfs20-cite-attempt-35/candidate/evidence/wmts10-official-wrapper.stderr.log`
- `.runtime/wfs20-cite-attempt-35/candidate/evidence/official-attempt35-runner-archive-failure.json`
- `docs/ogc-cite-wmts10-runner-artifact-policy.json`
- `tools/materialize-wmts10-cite-runner-archives.ps1`

GitHub workflows, signing, deployment and revision 4 were not executed.
