# ADR 0343: Owned PostGIS relation rehearsal

## Status

Accepted.

## Context

The configured PostGIS endpoint became reachable and five rollback/temporary-object integration cases passed, but two discovery and routed-store cases required a persistent compatible spatial relation. Depending on an operator-owned relation made the gate environmental and encouraged unsafe assumptions about existing data.

## Decision

- The environment-inclusive rehearsal creates one uniquely named, strictly validated schema and one Point/4326 table owned solely by the current runner.
- Creation is one explicit transaction. The runner removes the whole owned schema in `finally`, restores the prior process `POSTGIS_URL`, and treats cleanup failure as a gate failure.
- When the configured connection omits `sslmode`, the isolated test process adds explicit cleartext policy. Production adapters remain fail-closed and the source environment file is not modified.
- Output contains only fixed case IDs, counts and lifecycle booleans; it never emits the connection string, database identity, credentials, relation name or query results.
- Environment-inclusive Phase 0 requires all five isolated and both relation cases. `-SkipEnvironment` continues to exclude external database mutation.

## Evidence

- The fixture identifier regression rejects empty, uppercase, punctuation, leading-digit and overlong values.
- Fixture binary formatting and all-feature Clippy with warnings denied pass.
- PG-FUNC-001, PG-WFS-001, PG-INSERT-001, PG-FAULT-001, PG-LOCK-001, PG-READ-001 and PG-ROUTE-001 all pass against the configured endpoint.
- The runner records fixture creation and deletion, relation pass 2, relation hold 0, and `POSTGIS_REHEARSAL_GATE=PASS`.

## Consequences

PostGIS reachability, discovery, bounded streaming, WFS format traversal, generated insert rollback, deadlock/cancellation, lock lifecycle and multi-route assembly now have reproducible live evidence without changing existing operator data. TLS/private-CA/rotation, persistent shared lock tables, restart recovery, load/endurance and reference-result differentials remain separate release gates.
