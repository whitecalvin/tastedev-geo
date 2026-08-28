# ADR 0509: Build the differential comparator from its owning source root

## Status

Accepted.

## Context

A fresh detached clean worktree could start the packaged candidate but DIFF-001 failed before
comparison. The common runner invoked Cargo without an explicit manifest while resolving the
comparator executable beneath the runner's own source root. When called from another working
directory, Cargo built a different checkout and the expected executable was absent.

## Decision

Resolve both `Cargo.toml` and the Cargo target directory from `DifferentialRunnerRoot`, pass them
explicitly to Cargo, and select the comparator filename by verifier OS. The release clean-source
check remains unchanged; the ignored target directory may contain build output without allowing
tracked or untracked evidence input to drift.

## Consequences

Differential comparison no longer depends on the caller's current directory or a pre-existing build.
A fresh clean worktree builds and executes its own comparator bytes. The candidate server remains the
separately packaged and digest-bound binary; this change does not rebuild or substitute it.
