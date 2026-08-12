# ADR 0157: Core discovered inventory classification

## Context

The generated inventory had evidence for aggregate OGC/REST features but left every discovered
Java module and REST controller as `unanalyzed/unclassified`. This left 79 apparent core scope
items unclassified even though the rows were discovery boundaries, not independent completion
claims.

## Decision

Classify discovered module and controller rows explicitly as `analyzed/partial` and map them to the
responsible Rust crate or aggregate `REST-001` contract. Move the Java community, extension,
theme, and web aggregator rows to the extension/future profiles established by project scope.
Discovery rows remain partial even when an aggregate endpoint is verified; they never infer
implementation from crate existence.

The Phase 0 gate now rejects an empty core inventory, any core `unanalyzed` or `unclassified` row,
and any status or compatibility value outside the closed vocabulary. Future and extension rows may
remain unclassified and continue to expose deferred scope.

## Consequences

The core inventory contains no unknown classifications while preserving partial support and every
known gap. This closes a scope-accounting defect only; it does not convert unsupported controller-
specific behavior or Java module internals into implemented features.
