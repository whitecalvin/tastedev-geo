# ADR 0483: Release runbook tools are source-closed in the Rust repository

## Context

The independent Rust repository publishes `docs/operations/release-evidence.md`, but twelve of
that runbook's executable `tools/` references existed only in the parent orchestration checkout.
Three required endurance helpers were parent-only as well. A standalone clone therefore could not
execute the documented performance, recovery, cache, or revision-4 procedures even though their
implementation existed elsewhere. Copying the files unchanged would retain a sibling `rust/`
directory assumption that is false for the independent repository.

## Decision

Carry every executable referenced by the current release-evidence runbook in this repository.
Import the twelve runners and their three parent-only helpers byte-for-byte except for changing the
nine runners' Rust root from the orchestration sibling to the repository root. Keep the default
environment file at the repository root and retain every existing fail-closed, create-new,
qualification-binding, cleanup, and no-secret-output contract.

Add `tools/test-release-runbook-source-closure.ps1`. It derives the executable inventory from the
runbook, requires every reference and helper to be a local regular file, and rejects reintroduction
of the sibling-Rust assumption. The existing container/source policy invokes this gate so the
standalone closure remains part of the automated security policy graph. The pull-request fast job
also invokes it directly after the internal OGC matrix; the CI cost policy and its mutation
self-test require that exact bounded step without enabling any release-only job.

## Consequences

A standalone Rust checkout now contains all 34 executable references in the active release-evidence
runbook. The mechanical import does not create performance, fault, endurance, hosted, production,
or release evidence and does not start a service, scheduled task, workflow, or revision-4 run.
Historical ADRs may still name orchestration-only diagnostic utilities; this decision covers the
current executable operator runbook rather than rewriting historical evidence provenance.
