# ADR 0556: WMTS Attempt 32 Docker network admission failure

## Status

Accepted on 2026-08-31 as a preserved fixture/execution-environment failure. No official WMTS
result was produced.

## Context

Attempt 32 was authorized to build one current-source optimized candidate, start one new zero-state
fixture and run the official WMTS 1.0 suite once only after authenticated readiness. The goal was
62 total / 62 pass / 0 fail / 0 skip.

The bounded 187-file build source matched the current verified build inputs. Eight pinned
OGC/TEAM Engine repositories were prepared, and the locked offline optimized candidate was built
exactly once with `CARGO_BUILD_JOBS=1`. Source, dependency-lock, binary and runner-source bindings
passed.

The fixture start was then invoked exactly once. Docker created the named volume but failed before
container creation because all predefined network address pools had already been subnetted. No
candidate, authenticated forwarder or TEAM Engine process was started.

## Decision

- Classify the failure as `fixture-or-execution-environment`, not a TasteGeo product defect.
- Preserve the Attempt 32 source snapshot, binary, volume, fixture inputs and sanitized logs.
- Record build count 1, fixture-start count 1, authenticated-preflight count 0 and official-suite
  count 0.
- Do not reuse or automatically retry Attempt 32.
- Require Docker network-pool cleanup or reconfiguration and a new exactly-once authorization for
  a fresh Attempt 33.
- Keep the latest official WMTS result at Attempt 9: 62 total / 58 pass / 0 fail / 4 skip.

## Evidence

- `.runtime/wfs20-cite-attempt-32/candidate/evidence/source-binding.prebuild.json`
- `.runtime/wfs20-cite-attempt-32/candidate/evidence/source-binary-binding.json`
- `.runtime/wfs20-cite-attempt-32/candidate/evidence/official-attempt32-admission-failure.json`
- `.runtime/wfs20-cite-attempt-32/fixture/compose-up.stderr.log`
- `.runtime/wfs20-cite-attempt-32/fixture/runtime-metadata.json`
- `.runtime/ogc-cite-runner-sources-wmts-a32/ogc-cite-runner-source-manifest.json`

GitHub workflows, signing, deployment and revision 4 were not executed.
