# ADR 0150: Cache revision state survives restart without plaintext identifiers

## Context

The active revision map protected one process lifetime. After restart, the cache could not know
which layer revision had previously been active, so a changed source left unreachable entries for
quota eviction instead of reclaiming them during the first activation.

## Decision

Persist a versioned bounded manifest in the cache root. It contains only sorted 32-byte SHA-256
layer identifiers paired with 32-byte SHA-256 revision identifiers, plus a fixed magic, count, and
whole-manifest checksum. It accepts at most 100,000 entries and never stores layer names, revision
text, paths, endpoints, keys, or payloads.

Open rejects linked, non-regular, truncated, oversized, duplicate, checksum-invalid, or read-raced
manifests. Activation compares the previous digest map with the new complete digest map, removes
changed or removed layer directories, writes and syncs a temporary manifest, atomically persists
it, syncs the root, and only then updates process memory. Manifest bytes are internal metadata and
are excluded from tile quota occupancy.

## Consequences

The first activation after restart can reclaim stale entries while retaining byte-compatible
entries for unchanged revisions. Corrupt state fails cache open rather than silently discarding
revision history. The manifest is local coordination state, not a distributed generation lease;
two processes sharing one root still require an inter-process lock and conflict policy.
