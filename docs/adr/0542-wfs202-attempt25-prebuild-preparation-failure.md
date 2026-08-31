# ADR 0542: WFS 2.0.2 attempt 25 pre-build preparation failure

## Status

Accepted on 2026-08-31.

## Context

Attempt 25 was authorized for exactly one optimized candidate build, one fresh zero-state fixture
and one official WFS 2.0 execution after authenticated admission. The zero-state boundary was clean:
no attempt directory, process, container or volume existed.

The attempt-local directory and bounded 187-file native source snapshot were created. Preparation
then stopped while copying the pristine WFS data directory because the orchestration command used a
wildcard with PowerShell `Copy-Item -LiteralPath`. Literal paths do not expand wildcards. This was a
local orchestration defect; no source-data availability failure occurred.

## Decision

- Preserve the partially prepared Attempt 25 directory and do not repair or retry it automatically.
- Record candidate build count 0, fixture startup count 0, authenticated preflight count 0 and
  official suite count 0.
- Do not infer any conformance result from Attempt 24 or from local regression tests.
- Require a new explicit authorization for a fresh attempt after the copy operation is corrected
  and regression-tested.

## Evidence

- `.runtime/wfs20-cite-attempt-25/candidate/source` contains the bounded 187-file snapshot.
- No `optimized-build-invoked.marker`, candidate binary, harness injection state, Compose marker or
  official invocation marker exists.
- No Attempt 25 Docker container or volume exists.

GitHub workflows, signing and revision 4 were not executed.
