# ADR 0358: WMS direct CRS contract

## Status

Accepted.

## Context

The candidate published each resource native CRS but omitted the reference's direct CRS:84 entry, and layer groups omitted their already validated homogeneous native CRS. This was distinct from the reference's much broader inherited CRS registry, which the runtime cannot execute.

## Decision

- Publish the native CRS followed by CRS:84 on each catalog resource layer.
- Publish a group native CRS only when the existing atomic native-bounds aggregation proves every member uses the same CRS.
- Keep the root inherited CRS list limited to the four transformations implemented by the runtime.
- Do not copy reference registry identifiers that cannot be transformed and rendered.

## Evidence

- WMS 26 tests, formatting, document tests, and WMS/server all-target/all-feature Clippy with warnings denied pass.
- A fresh configured-data-dir capture has 28 shared named layers, and all 28 direct CRS sequences exactly match the reference.

## Consequences

Layer-specific CRS metadata is structurally compatible while the service remains truthful about its bounded transformation registry. Whole-document inherited CRS parity remains intentionally partial.
