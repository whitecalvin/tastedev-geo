# ADR 0004: Validated configuration and catalog snapshots

- Status: accepted
- Date: 2026-08-07

## Context

Requests must never observe a partially reloaded configuration or a catalog with broken references. Failed validation and failed persistence must leave the active state unchanged. Credentials must not be embedded as literal catalog values.

## Decision

- Configuration and catalog readers receive immutable, reference-counted snapshots.
- A replacement is fully deserialized and validated before one atomic pointer swap.
- Each successful activation receives a monotonically increasing generation number. A failed activation does not advance the generation or replace the prior snapshot.
- Persisted configuration is written to a bounded temporary file in the destination directory, flushed and synchronized, then atomically renamed over the destination. This preserves the same-filesystem rename guarantee.
- Catalog validation covers key/name consistency and every workspace, store, resource, style, layer, and layer-group reference before activation.
- Database and remote credentials use environment-backed `SecretReference` values. Literal or malformed references are rejected even when introduced through deserialization.

## Consequences

- Read paths are lock-free and retain a consistent generation for the request lifetime.
- Reload briefly holds both old and new graphs in memory; configuration input size is bounded before parsing.
- Atomic rename protects file contents, while directory durability is explicitly synchronized on Unix. Windows relies on the platform rename implementation and file synchronization.
- Secret resolution remains outside these domain crates; only validated references are retained in snapshots.

## Verification

- `cargo test -p tastegeo-config -p tastegeo-catalog`
- `cargo clippy -p tastegeo-config -p tastegeo-catalog --all-targets --all-features -- -D warnings`

The tests cover invalid initial documents, failed reload preservation, atomic overwrite and round-trip, broken references, deserialized literal secrets, and concurrent readers during repeated catalog reloads.
