# ADR 0586: Suite-scoped authenticated data-directory binding

## Status

Accepted.

## Context

The final exact-candidate OGC run used one attempt-local environment file for both the focused
WFS 2.0 profile and the combined WMTS profile. The file was bound to `official-wfs20/data_dir`,
while WMTS explicitly supplied `official-combined/data_dir`. The console runner applied an explicit
data-directory override only when authenticated forwarding was disabled. As a result, the
authenticated WMTS runner failed its fail-closed attempt-local binding check before TEAM Engine
started. Five preceding suites completed successfully; WMTS and WCS did not produce official
results.

## Decision

An explicit, validated `CandidateDataDirectory` is the authoritative suite-scoped runtime input for
both anonymous and authenticated candidate execution. The directory must remain a regular
attempt-local directory, and the resolved value used by the candidate process must equal that
explicit input. Authentication forwarding does not disable the override.

Completed suite evidence may be reused only as an exact ordered prefix after the failure checkpoint,
candidate binary, source revision, suite identities, fixed cardinalities and published artifact
digests are revalidated. The orchestrator therefore accepts an explicit completed-suite count rather
than assuming a four-suite prefix.

## Consequences

- Attempt 53 remains immutable and non-resumable.
- Its first five PASS suites can be admitted as a five-suite prefix for the same candidate binary.
- A later separately authorized zero-state continuation needs to execute only WMTS 1.0 and WCS 1.0.
- The candidate binary is unchanged and must not be rebuilt for this orchestration-only correction.
- Failure does not authorize an automatic retry or a successor execution.
