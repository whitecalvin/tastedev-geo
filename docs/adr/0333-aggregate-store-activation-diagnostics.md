# ADR 0333: Aggregate store activation diagnostics

## Status

Accepted for non-disclosing deployment diagnosis.

## Context

Catalog diagnostics reported source and active totals plus aggregate issue codes. A shared issue
such as `file-store-resources-unavailable` did not reveal whether the vector or raster adapter was
responsible, while printing the store identity would disclose deployment metadata.

## Decision

- Count source and active stores by the fixed `vector` and `raster` classifications.
- Join each store assembly issue to the imported catalog in memory and aggregate it under a fixed
  `<kind>:<issue-code>` key.
- Never serialize store names, endpoint values, resource names, paths, or connection references.
- Keep existing aggregate counts and issue codes for backward-compatible operational inspection.

## Verification

A focused unit test proves vector and raster stores contribute only aggregate counts. Formatting,
Clippy, server tests, and a live catalog diagnostic remain the verification boundary.

## Consequences

Operators can select the failing adapter without disclosing catalog identity. This diagnostic does
not repair unavailable files, unsupported formats, database connectivity, or capability parity.
