# ADR 0351: Bounded WMS layer group metadata

## Status

Accepted.

## Context

Every configured layer-group document contains a title and abstract, but the catalog importer retained only name, mode, members, and styles. WMS therefore substituted the technical group name and omitted the abstract.

## Decision

- Retain optional direct `title` and `abstractTxt` values in the layer-group catalog model.
- Bound each value to 8192 bytes, reject empty/control-character metadata, and reconstruct only validated XML character references inside these direct fields.
- Preserve fallback to the technical group name for REST-created or legacy groups without metadata.
- Serialize the imported title and optional abstract before group bounds and styles.

## Evidence

- Catalog 16 tests with one environment integration ignored, WMS 26 tests, server 143 tests with two environment integrations ignored, and document tests pass.
- Formatting and catalog/WMS/server all-target/all-feature Clippy with warnings denied pass.
- A fresh live capture matches all 28 named layer identifiers. Abstract presence improves from 22/28 to 26/28 while keyword cardinality remains exact 28/28; the two remaining reference abstracts have no source catalog abstract and are not synthesized.

## Consequences

Configured layer-group descriptions now survive safe read-only import. Internationalized metadata, group metadata URLs, and generated fallback abstracts remain unsupported rather than inferred.
