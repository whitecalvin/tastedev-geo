# ADR 0564: Accept Attempt 39 as the zero-skip WMTS 1.0 conformance result

## Status

Accepted on 2026-09-01 for the source-bound native candidate.

## Context

The last completed WMTS result had four applicability skips. Attempts 36 through 38 exposed late
fixture-supply and orchestration defects. ADR 0563 made data materialization, production catalog
import, optimized-build admission and official-runner admission one fail-closed chain.

## Decision

Accept Attempt 39 as the current official WMTS 1.0 result because it satisfies all fixed gates:

- 62 total / 62 passed / 0 failed / 0 inherited failure / 0 not tested / 0 skipped;
- EARL 60 total / 60 passed / 0 failed / 0 skipped;
- one optimized build, one isolated fixture start, one authenticated preflight and one official
  TEAM Engine invocation;
- source, dependency lock, admitted data, native binary, local harness, pinned runner source and all
  five runner archives remained digest-bound and unchanged;
- no automatic retry and zero secret-pattern hits in persisted evidence.

## Consequences

The previous 58-pass/4-skip result is superseded for the current source-bound candidate. This ADR
does not authorize or claim component signing, deployment, GitHub workflow execution, production
rollout or revision 4 endurance completion.
