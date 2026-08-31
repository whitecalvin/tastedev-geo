# ADR 0525: WFS 2.0 CITE attempt 17 absolute-path execution

## Status

Accepted as a preserved passing official observation. Applicability and component evidence remain
unchanged pending their separately authorized update and signing boundary.

## Context

Attempt 16 stopped before TEAM Engine startup because one runner directory was repository-relative.
The next authorized attempt required every runner filesystem input to be fully qualified, confined
to the attempt or runtime root, and rejected fail-closed before any official invocation.

## Decision

- `tools/invoke-wfs20-cite-official.ps1` materializes ten runner paths with
  `System.IO.Path.GetFullPath`, verifies that every path is fully qualified, confines attempt inputs
  to the attempt root and the output to `.runtime`, and rejects missing, linked or relative inputs.
- Its static self-test proves ten absolute paths, attempt-local confinement and relative-path
  rejection without invoking the runner.
- The existing digest-bound WFS 2.0 ETS 1.43 v2 artifact is reused without rebuilding it. Exactly
  one entry in an attempt-local dependency archive is replaced and its digest is bound before the
  official run.
- A create-new marker precedes the only official invocation. Existing marker, log or output paths
  reject a second invocation.

## Execution and result

- The bounded 187-file native source snapshot was created and the optimized candidate was built
  exactly once. Source, Cargo.lock, execution-tool, binary and harness bindings remained unchanged
  after the suite.
- A fresh `tastegeo-wfs20-attempt17` fixture started exactly once. PostGIS readiness,
  authenticated forwarding, zero-state lock migration and lock/history/PostGIS binding passed.
- The official WFS 2.0 suite ran exactly once: 183 total, 158 passed, 0 failed, 0 inherited
  failures, 0 not tested by the execution gate and 25 applicability skips. EARL independently
  reports the same 183/158/0/25 cardinality.
- The 25 skips remain the previously defined applicability set: basic 23, joins 1 and locking 1.
  No skip or acceptance policy was changed by this attempt.
- Configured-value scanning found zero occurrences in the sanitized official evidence.

Structured evidence is stored at
`.runtime/wfs20-cite-attempt-17/candidate/evidence/official-attempt17-observation.json`. The fixture,
container, volume, reports and logs are preserved. No automatic rerun, applicability/component
evidence update, GitHub workflow, signing or revision 4 action occurred.

## Consequences

The WFS 2.0 official zero-error implementation gate is now observed as passing for this bound
candidate and harness. This observation is not by itself final release eligibility: the separate
applicability/component evidence and independent-signing gates remain outstanding.
