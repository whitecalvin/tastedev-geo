# ADR 0156: Versioned plugin source API and lifecycle isolation

## Context

The plugin crate exposed only a component-name constant. It did not satisfy the required version,
capability, lifecycle, cancellation, resource-limit, or failure-isolation contract and therefore
could not be treated as an implemented extension boundary.

## Decision

Define a source-level Rust plugin trait and host wrapper with an exact major/minor compatibility
rule, bounded identifiers and capability set, validated request/response/concurrency/deadline
ceilings, and explicit registered/starting/running/stopping/stopped/failed lifecycle states. State
inspection and active-call permit acquisition share the lifecycle mutex so stop cannot cross a new
call. Stop fails closed until active calls drain.

Callbacks receive a caller-cancellable token whose deadline is the earliest of caller, request,
and descriptor limits. Callback panics are caught at the plugin boundary; lifecycle callbacks move
the plugin to failed, and a call panic also permanently fails that plugin instance. Errors are
stable and contain no plugin payload or configuration.

This is deliberately a compile-time source API. It does not expose a Rust dynamic-library ABI.

A bounded process-local registry erases concrete plugin types only behind the validated host
wrapper. It rejects duplicate IDs and capacity overflow, dispatches descriptor/lifecycle/call
operations without holding the global map lock across callbacks, and uses a per-entry operation
counter plus registration gate so unregister cannot cross a lookup, lifecycle transition, or call.
Only registered, stopped, or failed plugins with no active operation may be removed.

## Consequences

Version negotiation, capability denial, lifecycle order, concurrent-call ceiling, active stop,
explicit cancellation, input/output/deadline limits, panic isolation, bounded heterogeneous
registration, duplicate/capacity denial, dispatch, and active-unregister exclusion have unit evidence. A
synchronous callback must cooperatively poll cancellation and cannot be forcibly preempted safely.
Dynamic loading, external-process or WASM isolation, durable registration, production plugin
implementations, and cross-version integration remain partial support.
