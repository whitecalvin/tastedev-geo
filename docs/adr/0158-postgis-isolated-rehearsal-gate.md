# ADR 0158: PostGIS isolated and relation-backed rehearsal gate

## Context

Workspace tests intentionally ignore live PostGIS cases. A reachability check alone did not prove
Unicode function behavior, temporary WFS serialization, generated/default insert semantics,
deadlock classification, mid-statement cancellation, or lock lease behavior. Conversely, treating
a reachable database with no compatible published spatial relation as a full failure would conflate
isolated database contracts with deployment fixture availability.

## Decision

Run five required cases against the configured database while retaining all mutable objects within
connection-local temporary tables, rollback-only transactions, transaction-scoped advisory locks,
or cancellable statements. Suppress captured Cargo output so connection data and backend details
cannot enter logs. Emit only fixed case IDs and aggregate counts.

Run compatible-relation discovery/read and server public-route assembly as a separate two-case
group. The normal rehearsal reports HOLD when these fixtures are unavailable. Release mode exits
non-zero unless all seven cases pass. Neither mode invents a relation or modifies a persistent
table.

## Consequences

The current environment proves five isolated PostGIS contracts and explicitly holds two relation-
backed contracts. This is stronger than connectivity but does not prove production relation
discovery, TLS/private CA, pool/restart behavior, reference differential, or production writes.
