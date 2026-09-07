# ADR 0568: Main-only branch consolidation and release binding

## Status

Accepted on 2026-09-08.

## Context

The repository retained historical local and remote development branches after their useful work
had either been incorporated into the current product source or superseded. Several unmerged tips
contained old release statements or generated `.runtime` content that must not replace the current
main tree. The requested binding base was main revision `3660a13`, while the core functional
candidate remained bound to `bcc16f2`.

## Decision

Record every outstanding branch tip as a parent of consolidation revision `c4a04da` using Git's
history-only `ours` merge strategy. Its tree is byte-identical to revision `3660a13`; obsolete branch
files are therefore not reintroduced. Delete all other local and remote branch refs and use `main`
for subsequent work.

No application build input under `crates/`, the workspace manifests, `assets/`, or `packaging/`
changed between functional revision `bcc16f2` and requested main revision `3660a13`. Reuse the
existing WFS Attempt 31, WMTS Attempt 39 and Revision 4 Attempt 2 results after digest and cardinality
verification. Do not rebuild the application merely for this history and evidence update.

## Consequences

`docs/release-main-binding.json` is the machine-readable bridge between the functional candidate,
the requested main revision, the history-only consolidation revision and the preserved evidence.
It remains `release_evidence=false`; independent signing and production gates are not implied.
