# ADR 0461: Single-candidate seven-suite OGC CITE orchestration

## Status

Accepted for local qualification and release-evidence preparation.

## Context

The pinned console runner produced one fail-closed report at a time. Separate successful runs did not
prove that all seven required suites used the same source revision and candidate binary, and a later
operator could accidentally omit, reorder or splice a suite. A failed multi-suite attempt also needed
to preserve its completed diagnostic outputs without being resumable or release eligible.

## Decision

- `run-ogc-cite-candidate-set.ps1` owns the exact ordered WMS 1.1, WMS 1.3, WFS 1.0, WFS 1.1,
  WFS 2.0, WMTS 1.0 and WCS 1.0 suite set.
- The runner requires an exact clean tracked source revision and caller-supplied candidate SHA-256.
  Candidate bytes, source preparation manifest, suite policies and the environment file are checked
  before and throughout execution; the environment bytes or digest are not materialized.
- Each suite executes in a separate child process with a bounded timeout and a fresh output directory.
  Publication requires the pinned suite identity, exact four-file inventory, official suite marker,
  reconciled CTL/EARL counts, at least one applicable pass and zero failure-class counts.
- Any suite or finalization failure publishes a create-new, non-resumable, release-ineligible
  checkpoint. Successful suite outputs are retained, but a partial set can never be promoted or
  resumed as a complete run.
- A complete local set remains `release_eligible=false`. The existing signed execution statement,
  immutable image binding, independent verification and signed OGC component are still required.

## Verification

The failure-first policy test initially failed because the candidate-set runner did not exist. Its
self-test now rejects suite truncation and same-length candidate mutation, accepts only an applicable
zero-error manifest, rejects a failing manifest and preserves a non-resumable partial checkpoint.
The PowerShell parser reports zero errors, the focused policy gate passes, and security case
`SUPPLY-049` passes in the complete 86-case automated matrix.

## Consequences

Once the standard WFS 1.0 `cdf`/`cgf` fixture is deployed, all official suites can be qualified in one
ordered operation without reusing the earlier per-suite checkpoints as aggregate release evidence.
The current OGC and overall release decisions remain HOLD until that run, signing and all dependent
production gates complete.
