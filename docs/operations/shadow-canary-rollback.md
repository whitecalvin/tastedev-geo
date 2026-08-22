# Shadow, canary, and rollback

Only safe idempotent reads enter shadow comparison. Authentication headers, cookies, request
bodies, connection strings, and response payloads must not be written to rollout observations.

1. Capture a bounded reference/candidate observation set with status, media type, semantic
   compatibility category, candidate error category, latency, and security-regression flag.
2. Evaluate the schema-versioned input with `rollout-gate`. Exit `0` advances, `2` rolls back, and
   `3` holds the current stage. Inputs must be stable, non-empty, non-symlink regular files no
   larger than 1 MiB. When `--output` is used, choose a new path: every decision is preserved with
   create-new and file-sync semantics and an existing report is never replaced.
3. Any security regression, unsafe request scope, or candidate error above policy rolls back
   immediately. Insufficient samples always hold.
4. Advance through shadow, service/workspace canary, and full stages only after each minimum hold
   period and sample threshold.
5. Rollback selects the previously verified immutable image and matching durable-state backup,
   then requires readiness and safe-read comparison before restoring traffic.

Traffic shifting and image selection are orchestrator responsibilities. The decision engine does
not mutate an orchestrator, database, source data directory, or durable state.

Run `tools/test-shadow-canary-rollback.ps1` for a non-release wiring rehearsal. It starts owned
stable and canary processes, compares four capabilities safe reads through shadow and canary,
injects canary process loss, requires a rollback decision, switches only a process-local route to
stable, and repeats the reads. The evidence contains categories and counts only and explicitly sets
`release_evidence: false`. It does not substitute for reference comparison, real mirrored traffic,
identity policy, minimum hold periods, an external traffic controller, immutable artifact/state
selection, or production-load rollback evidence.
