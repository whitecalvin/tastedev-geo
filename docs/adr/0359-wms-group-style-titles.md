# ADR 0359: WMS group style titles

## Status

Accepted.

## Context

Synthetic layer-group styles have no SLD title. Live reference inspection shows a deterministic title formed from the complete public group name followed by ` style`, including a workspace prefix when present.

## Decision

- Serialize a synthetic group style title as `{public-group-name} style`.
- Preserve the complete qualified public name rather than stripping its workspace prefix.
- Continue XML escaping the result and keep the synthetic style identifier unchanged.

## Evidence

- The focused SINGLE-group Capabilities test, formatting, and WMS all-target/all-feature Clippy with warnings denied pass.
- The first local-name implementation matched 49 of 50 style instances and was rejected. After preserving the qualified name, a fresh configured-data-dir capture matches all 50 reference style titles.

## Consequences

All catalog-backed and synthetic WMS style title instances now match the reference without introducing source metadata that does not exist.
