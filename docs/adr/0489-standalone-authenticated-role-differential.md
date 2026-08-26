# ADR 0489: Authenticated role differential is standalone and bounded

## Context

The compatibility matrix declared DIFF-015 and its 10-request reader/administrator contract, but the
runner and matrix entrypoint lived only in a former external source tree that was no longer present.
The component writer still resolved those tools from the parent directory, so the independent Rust
repository could not reproduce its claimed live differential evidence.

## Decision

Carry the matrix entrypoint and every declared runner path in the independent repository. Add a CI
source-closure gate. Implement DIFF-015 as an isolated candidate process using the operator-owned
reader and administrator identities, bounded response reads, redirects disabled, a private cache,
and the repository capabilities comparator. Compare exact status and base media type for all 10
requests and structural capabilities semantics for the eight OGC requests. Never persist or print
authorization values, tokens, endpoints, or response bodies. Resolve component writer runners from
the Rust repository and pass the bounded environment file explicitly. Release-evidence mode also
requires a clean Git source and an explicitly bound candidate binary digest.

## Consequences

The live diagnostic and clean digest-bound replay pass all 10 role cases and all eight structural
comparisons. The remaining 16
matrix case entrypoints and separate PostGIS parity entrypoint intentionally fail closed until their
implementations are restored; their source presence is not represented as live or release PASS.
The complete matrix cardinality is 76 requests, reflecting the current 10-case DIFF-015 contract.
