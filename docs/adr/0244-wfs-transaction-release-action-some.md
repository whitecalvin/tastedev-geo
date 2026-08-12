# ADR 0244: WFS Transaction SOME releases only mutated feature leases

## Context

The reference WFS 2.0 capability advertises `releaseAction=ALL|SOME`, while the Rust profile parsed
and advertised only `ALL`. Releasing the entire token after every successful transaction prevents a
client from retaining locks acquired for later work. Treating `SOME` as `ALL` would be a dangerous
compatibility lie because it exposes features the client expects to remain locked.

## Decision

`TransactionPlan` records `release_action`, defaulting to `ALL`, and accepts only the exact values
`ALL` and `SOME`. Capabilities advertises both values only when the transaction/locking profile is
active. The executor already resolves every Update/Delete target inside the datastore transaction;
that exact deduplicated key set is retained with the mutation permit through commit.

After a successful `SOME` commit, the backend atomically removes only those keys from the supplied
owner-bound token. Any unused feature leases and the token metadata remain active. When the released
set exhausts the token, its metadata is removed. Insert-only transactions release no feature lease.
`ALL` retains its existing whole-token behavior.

The process-local backend validates the complete requested subset before changing mutex-protected
state. The PostGIS backend validates and deletes the complete subset under the same serializable
advisory lock as acquisition and authorization, then deletes token metadata only when no feature row
remains. Missing, non-owned, or partially mismatched subsets make no change. Operational failures use
the existing bounded three-attempt cleanup retry; post-commit exhaustion remains a successful public
TransactionResponse with the non-disclosing deferred-release counter.

## Consequences

WFS clients can safely split work across multiple transactions using one token without prematurely
unlocking unused features. XML parser, capability, backend, executor, and authenticated HTTP tests
cover retained and released leases. Live shared-table PostGIS execution, restart/failure injection,
reference differential, and non-cooperating external writers remain required before WFS-004 is
complete.
