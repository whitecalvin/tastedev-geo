# ADR 0581: Suite-scoped OGC catalog boundary

## Status

Accepted on 2026-09-20 after the preserved Attempt 50 failure.

## Context

Attempt 50 built source revision `b7ee4f716657e377f19c4648353cde2d631a0173` exactly once.
The source-bound optimized candidate passed the complete live preflight. WMS 1.1, WMS 1.3,
WFS 1.0 and WFS 1.1 then passed at 92/92, 231/231, 290/290 and 99/99 respectively.
The ordered candidate set stopped at WFS 2.0 without retrying; WMTS and WCS were not invoked.

The WFS 2.0 result contained 926 tests instead of the fixed 183-test WFS 2.0.2 profile. Offline
comparison proved that Attempt 31 and Attempt 50 injected the same digest-bound ETS JAR. The
difference was the catalog input: the exact-seven orchestrator had overwritten the focused WFS 2.0
catalog with the combined WMS/WFS/WMTS/WCS catalog. That expanded the advertised feature-type
inventory and multiplied the ETS test graph. The 568 pass, 36 fail, two indeterminate and 320 skip
outcomes therefore do not represent 38 independent product regressions.

## Decision

- Keep Attempt 50 immutable and non-resumable. Do not relabel it as a conformance result.
- Create distinct attempt-local `official-wfs20` and `official-combined` runtimes.
- Pin the focused upstream WFS 2.0 fixture at 64 files and tree SHA-256
  `7256164d3b574e08beb54076e327fd6ae997996621a4668952ad0979f44338e0`.
- Route only `ets-wfs20` to the focused data/history/cache/state tree. Route the other six suites to
  the combined tree.
- Reject missing, linked, identical or non-attempt-local runtime inputs before an official runner
  starts.
- Run separate authenticated preflights for the focused WFS 2.0 profile and the combined seven-suite
  capability profile.
- Do not rebuild the application merely for this qualification-only correction. A future authorized
  run may reuse the unchanged candidate after verifying its source and binary binding.

## Verification

PowerShell parsing and the focused initializer, runtime initializer, WMTS data/dimension admission,
candidate-set policy and exact-v0.1.3 orchestration tests pass. No application build, official suite,
GitHub workflow, signing, deployment or Revision 4 run was performed while applying this decision.

Attempt 51 subsequently exercised the new boundary and stopped before every official suite. Fixture,
PostGIS and database readiness passed, but the focused WFS preflight still applied the combined WMS
cardinality assertion. The WMS assertion is now restricted to `final7`; the focused WFS profile keeps
its authentication, PostGIS, transaction, stored-query, lock and history checks. A dedicated static
regression test proves this scope. Attempt 51 remains preserved and was not retried.
