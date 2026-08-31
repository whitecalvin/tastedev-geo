# ADR 0550: Fail-closed WFS 2.0 attempt runtime initialization

## Status

Accepted on 2026-08-31.

## Context

Attempt 29 demonstrated that manually duplicating the fixture launcher's runtime-directory
contract is unsafe. The candidate build passed, but the one authorized fixture invocation stopped
before Docker startup because `official-wfs20/history` was missing and the history document had
been placed at the runtime root.

## Decision

- Use `initialize-wfs20-cite-attempt-runtime.ps1` as the single zero-state attempt initializer.
- Reject an attempt path that already exists; initialization is not repairable or repeatable.
- Create candidate, fixture and official runtime boundaries together.
- Create all six runtime directories: `data_dir`, `cache`, `history`, `logs`, `results` and `state`.
- Create only `history/feature-history.json`, initialized to schema version 1 with no chains.
- Write `runtime-preparation-state.json` and bind it to the attempt number before any fixture call.
- Make the PostGIS launcher reject missing preparation state, missing directories, misplaced or
  missing history, non-empty history, and preparation state that claims a fixture already started.

## Verification

- `tools/test-wfs20-cite-attempt-runtime-initializer.ps1`
- `tools/test-wfs20-cite-host-port-publication.ps1`
- `tools/test-wfs20-cite-data-dir-initializer.ps1`

All three tests pass without creating an attempt, Docker resource or official execution. Attempt
30 remains uncreated and requires a separate exactly-once authorization.
