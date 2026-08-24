# ADR 0444: Reject an existing production handoff target before staging

- Status: accepted
- Date: 2026-08-23

## Context

The production handoff writer already rejected an existing directory inside `Write-HandoffSet`,
and its self-test covered that internal helper. The public execution path, however, writes to a
fresh staging directory and then moves that directory to the requested output path. It did not
check whether the final path already existed before staging. On platforms where moving a directory
to an existing directory nests the source, a repeated operator command could add a staging child to
the preserved handoff; on other platforms it could fail only after doing unnecessary work. Neither
behavior satisfies the create-new publication contract.

## Decision

Centralize public output validation in `Assert-NewOutputTarget`. It resolves the absolute path,
requires an existing parent outside the Rust source tree, and rejects every pre-existing filesystem
entry at the final path before any staging directory is created or any gate is run. The production
path and self-test use the same function. Keep the internal `Write-HandoffSet` overwrite guard as a
second boundary.

## Consequences

Replaying the preparation command against a preserved handoff fails before publication work and
cannot nest staging content under that handoff. The current seven-file handoff remains HOLD-only;
this guard creates no production observation or release evidence and does not close any external
release gate.
