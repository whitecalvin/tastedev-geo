# ADR 0470: Candidate-set output topology and zero-prefix failure preservation

## Status

Accepted after the first actual single-candidate attempt failed before publishing a checkpoint.

## Context

The candidate-set orchestrator passed a nested staging directory to the console runner. The console
runner correctly accepts only a new direct child of the Rust runtime directory, so the first suite
child exited before qualification. The subsequent failure checkpoint also used `Compare-Object` with
an empty completed-suite prefix. PowerShell materialized that empty sequence as null, causing a second
error and preventing the intended non-resumable checkpoint from being published.

An isolated diagnostic invocation of the same WMS 1.1 suite and candidate used an accepted direct
runtime child and passed all 126 applicable assertions with zero failures. This distinguishes the
orchestration defect from a service implementation failure.

## Decision

- Keep the console runner's direct-child confinement unchanged.
- Run each candidate-set child in a unique, safe direct runtime child and move a published child
  directory into the candidate-set staging tree before validation or failure publication.
- Validate a completed-suite prefix with an explicit ordinal loop so a zero-length prefix remains a
  valid first-suite failure state.
- Exercise zero-completed failure publication in the candidate-set self-test and require the direct
  child transfer contract in its policy gate.
- Preserve the failed invocation as non-release evidence. Do not splice its diagnostic output into a
  later complete run.

## Verification

The failure was reproduced by the actual candidate-set invocation. The focused policy test now passes,
the PowerShell parser reports zero errors, and the separate WMS 1.1 diagnostic reports 126 passed,
zero failed and zero inherited failures. A new complete candidate-set run requires a new clean commit,
rebuilt regular-file candidate snapshot and new output directory.
