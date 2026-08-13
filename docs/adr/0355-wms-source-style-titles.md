# ADR 0355: Source-derived WMS style titles

## Status

Accepted.

## Context

All candidate WMS style titles previously repeated their public style names, while the reference uses each catalog SLD UserStyle title for catalog-backed styles. The configured source provides titles for those styles but not for synthetic layer-group styles.

## Decision

- Parse at most one non-empty direct UserStyle Title while importing each bounded SLD document.
- Reject DTDs, entities, malformed or over-depth XML, multiple titles, oversized titles, and control characters before catalog publication.
- Preserve the title as optional catalog metadata and validate it on every catalog snapshot.
- Publish the escaped source title in WMS Capabilities and fall back to the public style name when no title exists.
- Do not synthesize titles for layer-group styles that have no source SLD.

## Evidence

- Catalog 16 tests pass with one external-data-dir integration ignored; WMS 26 tests pass.
- Focused import and Capabilities tests verify entity reconstruction, escaping, and fallback behavior.
- Formatting and catalog/WMS/server all-target/all-feature Clippy with warnings denied pass.
- A fresh configured-data-dir candidate starts and captures all 15 requests. All 50 style instances are shared with the reference, and 46 catalog-backed style titles are exact. The remaining four are synthetic group styles without source SLD metadata.

## Consequences

Catalog-backed WMS styles expose their real descriptive titles without weakening XML parsing. Synthetic group title metadata remains partial rather than invented.
