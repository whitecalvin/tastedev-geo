# ADR 0517: WFS 2.0 CITE attempt 12 preserves the failed patched-harness observation

## Status

Accepted as diagnostic evidence. The official WFS 2.0 gate remains failed and the suite must not be
retried in attempt 12.

## Context

ADR 0516 produced a digest-bound ETS 1.43 AIO artifact that accepts whole-second RFC3339 `Z`
instants without changing their temporal meaning. Attempt 12 needed to prove the correction against
the official suite while keeping the native candidate, PostGIS, data directory, durable history,
lock tables and runner inputs isolated from prior attempts and shared services.

## Decision

Create one fresh `tastegeo-wfs20-attempt12` Compose project and PostGIS volume, a 64-file copy of the
official data directory, empty feature history and independent cache/state/log/result roots. Build
one optimized native candidate from the bounded 187-file source snapshot and bind its source,
Cargo.lock and binary identities.

Clone the pinned ETS and TEAM Engine sources into the attempt root. Replace exactly one
`ets-wfs20-1.43.jar` entry in the attempt-local dependency ZIP with the approved AIO artifact and
require byte-for-byte SHA-256 equality. Preserve the original dependency ZIP digest, patched ZIP
digest, patch manifest digest and artifact digest in `wfs20-harness-runtime-binding.json`.

The authenticated preflight ran once and passed forwarding, zero-state lock migration and
lock/history/PostGIS binding. The official suite then ran once. It completed 183 assertions with
136 pass, 22 fail, zero inherited failure and 25 skip. No retry was performed.

The temporal filter group now reports 10 pass, zero fail and 10 contract skips; the four
whole-second period harness failures are absent. Remaining failures are spatial filter 10,
transactional WFS 2, locking WFS 6 and feature versions 4. The current candidate capability makes
the spatial assertions applicable, so they cannot be reclassified as skips.

## Consequences

Attempt 12 proves the harness patch but does not establish WFS 2.0 conformance. Its fixture,
PostGIS volume, candidate, runner inputs, logs, EARL report and structured observation are retained
for diagnosis with `release_eligible=false`. Applicability/component evidence is not promoted.
GitHub workflows, signing and revision 4 remain unexecuted.
