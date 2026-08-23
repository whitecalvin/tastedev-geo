# ADR 0464: Explicit-apply WFS 1.0 CITE isolated start

## Status

Accepted for operator-controlled WFS 1.0 qualification preparation.

## Context

ADR 0463 proves that the disposable Compose project is zero-state, but the runbook still required an
operator to assemble a mutating command manually. An accidental invocation could start extra services,
build or pull an unpinned image, disclose Compose output, or remove diagnostic volumes after failure.

## Decision

- The launcher always reruns the zero-state preflight. Without an explicit `-Apply` switch it emits a
  bounded HOLD and exits without changing Compose resources.
- Apply requires an explicit attempt number. Immediately before Compose mutation, the launcher writes
  and fsyncs a create-new project/operation/attempt-bound record. Its same-suffix result is also
  create-new and records only bounded status, failure class, cleanup disposition and timestamps.
- Apply mode starts only `postgres` and `geoserver`; TEAM Engine is excluded until live fixture
  readiness passes. It uses only locally present images and specifies `--no-build --pull never`.
- Compose and image output is captured in memory and never emitted. Only non-sensitive cardinalities,
  local-only image policy, volume-retention policy, and PASS/HOLD are reported.
- Failed Compose output is sampled only through a bounded 64 KiB head/tail classifier. The launcher
  emits one fixed failure enum for port conflict, engine transport loss, service readiness, or an
  otherwise unclassified Compose start failure; raw output is neither emitted nor persisted.
- The start is bounded by Compose health waiting. A failed start or a post-start service-set mismatch
  invokes one cleanup path that removes containers and the isolated network without deleting volumes.
- The policy test parses the launcher AST and rejects image build/pull/push, broad resource removal,
  volume deletion, TEAM Engine inclusion, missing no-build/no-pull policy, or multiple mutation paths.
- `SUPPLY-051` executes this policy in the automated security matrix.

## Verification

The failure-first policy initially rejected the missing launcher. The implemented self-test rejects an
omitted Apply switch, a three-service fixture start, and failure cleanup that deletes volumes. Static
policy inspection passes. A real invocation without Apply reruns preflight, exits with HOLD, and leaves
the isolated project resource count unchanged.

The failure classifier self-test covers all four enums, authorization-like synthetic text and a signal
at the end of oversized output. Static policy rejects direct raw start-output disclosure.
Attempt-evidence self-tests reject a missing Apply attempt number, a number on non-Apply invocation and
overwrite of an existing record. Static policy requires exact attempt/result paths, CreateNew mode and
project binding in both records.

## Consequences

The next state-changing step has one reviewable operator entry point and cannot be triggered by its
default invocation. This contract is not deployment evidence: no container, SQL fixture, live CITE
type, official suite report, signature, or release component was created.
