# ADR 0551: WFS 2.0.2 Attempt 30 final-readiness race

## Status

Accepted on 2026-08-31 as a preserved fixture-readiness failure. No official WFS result was
produced.

## Context

Attempt 30 used the fail-closed runtime initializer from ADR 0550. The bounded source, pristine
data, full-applicability profile and ETS v3 harness were prepared successfully. The optimized
candidate was built exactly once with `CARGO_BUILD_JOBS=1`; source/binary binding passed.

The fresh PostGIS fixture launcher passed published-port, host-TCP and `pg_isready` checks. The one
authenticated preflight then failed because PostgreSQL reported that the database system was
shutting down. Preserved container logs show that the launcher had admitted the temporary server
used by the official image entrypoint during initialization. The entrypoint subsequently performed
its expected controlled shutdown and final server startup. The container is healthy after that
restart, but the authorized preflight invocation had already failed.

## Decision

- Preserve Attempt 30 and do not rerun its preflight or start its official suite.
- Record build, fixture and authenticated-preflight invocation counts as 1; official suite count
  remains 0.
- Classify the outcome as a fixture final-readiness race, not a TasteGeo product defect.
- Require the launcher to observe the entrypoint initialization-complete marker and multiple
  consecutive successful final-database probes before reporting fixture readiness.
- Bind the stronger readiness fields into isolated runtime metadata and require the official runner
  to reject metadata that lacks them.

## Evidence

- `.runtime/wfs20-cite-attempt-30/candidate/evidence/source-binary-binding.json`
- `.runtime/wfs20-cite-attempt-30/candidate/evidence/authenticated-preflight.stderr.log`
- `.runtime/wfs20-cite-attempt-30/candidate/evidence/official-attempt30-preflight-failure.json`
- `.runtime/wfs20-cite-attempt-30/fixture/runtime-metadata.json`

No automatic retry, GitHub workflow, signing, deployment or revision 4 execution occurred.

## Remediation verification

The launcher now rejects ordinary temporary-server readiness, waits for the entrypoint's exact
initialization-complete marker, and requires three consecutive successful `pg_isready` plus
`SELECT 1` probes against `cite_wfs20`. Runtime metadata schema 3 records the marker, final
readiness and probe count. The official runner accepts schema 3 only when all final-readiness fields
pass and rejects a two-probe self-test fixture.

The host-port contract test, complete runner self-test, runtime initializer regression and diff
check pass. These tests did not create Attempt 31 or execute a fixture, preflight or official suite.
