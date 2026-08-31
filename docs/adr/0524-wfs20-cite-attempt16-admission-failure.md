# ADR 0524: WFS 2.0 CITE attempt 16 runner-admission failure

## Status

Accepted as a preserved admission failure. No official WFS 2.0 assertion executed, and the
attempt must not be retried.

## Context

ADR 0523 authorized a separate attempt only after the 14 attempt-15 failures were remediated. The
approval allowed exactly one v2 ETS artifact build, one optimized native candidate build, one
fresh fixture startup, one authenticated preflight and one official runner invocation. Any failure
required preservation without automatic retry.

## Execution

- The digest-bound ETS 1.43 v2 artifact was built once. Both `VerifyTimeUtils` and
  `VerifyWFSMessage` ran cleanly, including the five policy-required regressions.
- A 187-file native source snapshot was created and the optimized candidate was built once with
  the locked offline dependency graph. Source, Cargo.lock, harness artifact and binary identities
  were bound before fixture startup.
- A fresh `tastegeo-wfs20-attempt16` PostGIS container and volume were created once with a separate
  data directory, empty durable history and independent cache, state, log and result roots.
- Authenticated forwarding, lock migration and lock/history/PostGIS binding preflight passed.
- A separate runner-source copy replaced exactly one WFS dependency entry with the v2 artifact and
  recorded the resulting archive digest.

## Result

The official runner process was invoked once but failed at its own argument-admission boundary.
`CandidateDataDirectory` was passed as a repository-relative path, while the fail-closed runner
requires a fully qualified path. It exited before creating a staging/output directory, starting
the candidate or TEAM Engine, or executing an official assertion.

Cardinality is therefore:

- v2 ETS artifact builds: 1;
- optimized native candidate builds: 1;
- fixture Compose startups: 1;
- authenticated preflights: 1;
- official runner processes: 1; and
- official WFS 2.0 suite executions: 0.

The candidate binary and patched dependency archive remained unchanged. Structured evidence is
stored at
`.runtime/wfs20-cite-attempt-16/candidate/evidence/official-attempt16-admission-failure.json`.
The container, volume, fixture, invocation marker and logs are preserved.

## Consequences

Attempt 16 is `release_eligible=false` and cannot establish the 14-failure closure. It will not be
rerun or repurposed. The invocation wrapper must materialize every runner path as an absolute path
before a separately approved new zero-state attempt. No applicability/component evidence, GitHub
workflow, signing or revision 4 action is permitted from this result.
