# ADR 0186: sequential catalog REST mutation gate

## Status

Accepted as partial core-profile compatibility.

## Context

The pinned `SequentialExecutionController` is a marker: implementing REST controllers
must not execute in parallel. GeoServer-RS already serialized catalog mutations while
a catalog rebuilder was installed, but bypassed the gate in configurations without a
rebuilder. That made controller semantics depend on assembly details and allowed two
mutation closures to overlap.

## Decision

- Acquire the shared async catalog-mutation gate before checking for an optional
  rebuilder.
- Hold the gate through direct mutation or the complete stage, rebuild, durable commit,
  and immutable snapshot publication path.
- Keep reads and unrelated OGC requests concurrent.
- Verify on a multi-thread runtime that two direct mutation calls overlap in scheduling
  but never exceed one active mutation closure.

## Consequences

Every implemented catalog REST write now has the same process-local sequential
execution contract regardless of runtime assembly. Security controller mutation,
cross-process/distributed serialization, and reference concurrency differential
evidence remain pending, so `REST-DISC-022` stays partial.

