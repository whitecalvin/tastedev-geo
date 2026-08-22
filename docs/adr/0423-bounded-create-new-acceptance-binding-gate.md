# ADR 0423: Bound and preserve acceptance binding reports

- Status: accepted
- Date: 2026-08-22

## Context

The source/image/measurement/distributed-node binding gate followed input paths without a dedicated
size or regular-file ceiling and wrote a successful report with overwrite semantics. A replaced or
oversized binding input could reach deserialization, and a later invocation could erase an earlier
validated report.

## Decision

Accept only a stable, non-empty, non-symlink regular input of at most 1 MiB. Read it from one open
handle and require its length to remain unchanged. Persist a successfully validated report only with
create-new, complete-write, and file-sync semantics; reject an existing destination. Register these
contracts as `SUPPLY-016` and `SUPPLY-017`.

## Consequences

Every preserved acceptance-binding report now comes from one bounded validation attempt and cannot
silently replace prior evidence. The gate still proves binding structure only; it does not replace
cryptographic component verification or create missing production measurements.
