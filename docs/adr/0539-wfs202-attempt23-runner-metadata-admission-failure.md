# ADR 0539: WFS 2.0.2 attempt 23 runner metadata admission failure

## Status

Accepted on 2026-08-30.

## Context

Attempt 23 built one source-bound optimized candidate and started one fresh attempt-local fixture.
The remediated Docker publication boundary passed runtime binding, host TCP and PostgreSQL
readiness. Authenticated forwarding, WFS 2.0.2 readiness, lock migration and durable
lock/history/PostGIS binding also passed.

The official runner was then invoked exactly once. It stopped before starting TEAM Engine because
the new launcher emits runtime metadata schema version 2 while the existing runner admitted only
schema version 1. No official output directory was created and no ETS tests executed.

## Decision

- Preserve attempt 23 as a failed runner-admission attempt and do not retry it.
- Record one official runner invocation and zero TEAM Engine/ETS executions; do not claim an
  official WFS cardinality.
- Preserve the candidate, runner harness, container, volume, data directory and redacted logs.
- Update the runner to admit metadata versions 1 and 2. Version 2 is accepted only when the
  requested host is exactly loopback and runtime publication, host TCP and database readiness are
  all true.
- Cover version 2 admission through the runner self-test and the host-port publication contract
  test before any later attempt.

## Evidence

- `.runtime/wfs20-cite-attempt-23/candidate/evidence/source-binary-binding.json`
- `.runtime/wfs20-cite-attempt-23/fixture/runtime-metadata.json`
- `.runtime/wfs20-cite-attempt-23/harness-injection-state.json`
- `.runtime/wfs20-cite-attempt-23/candidate/evidence/wfs20-official-invocation.stderr.log`
- `.runtime/wfs20-cite-attempt-23/candidate/evidence/official-attempt23-runner-admission-failure.json`

Attempt 23 was not rerun. GitHub workflows, signing and revision 4 were not executed.
