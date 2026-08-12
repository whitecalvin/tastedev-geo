# ADR 0242: A committed WFS transaction remains successful when lock release is deferred

## Context

ADR 0240 added owner-bound transaction locks and bounded release retries. The former executor still
returned a WFS error when the datastore commit succeeded but every immediate lock release attempt
failed. A client could reasonably retry that error response even though the mutation was already
durable, causing a duplicate write. The datastore transaction and lock backend cannot be rolled back
as one distributed resource after commit.

## Decision

`TransactionSummary` records `lock_release_deferred` independently from inserted, updated, and
deleted counts. Once datastore commit succeeds, inability to confirm `releaseAction=ALL` sets this
internal flag and does not convert the committed transaction into an error. The standard WFS 2.0
TransactionResponse remains unchanged, so clients receive the truthful successful commit result and
are not invited to repeat it.

The lease remains fail-closed: the token continues to cover its features and blocks conflicting Rust
writers. Every lease already has a bounded expiry, and the PostGIS expiry timestamp is durable across
process restarts. Authorization and acquisition paths ignore and clean expired rows, so expiry is the
safety recovery boundary when immediate release is unavailable. The server increments one
low-cardinality `geoserver_wfs_deferred_lock_releases_total` counter through `/metrics` without
logging token, owner, feature IDs, connection data, or backend diagnostics.

## Consequences

An ambiguous post-commit failure no longer risks duplicate client retries. A release outage may keep
features locked until the original bounded expiry, which is safer than exposing them early. Immediate
cross-resource cleanup, a durable release-intent outbox, and live multi-process PostGIS failure
injection remain future evidence; this decision does not claim distributed atomicity. Operators can
detect the condition through the bounded counter while public responses and evidence remain
non-disclosing.

ADR 0243 applies the same post-commit rule to internal mutation-permit cleanup: a committed write
remains successful while a failed cleanup is counted separately and recovers through bounded expiry.
