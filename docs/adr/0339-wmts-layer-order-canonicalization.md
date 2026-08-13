# ADR 0339: WMTS Contents layer-order canonicalization

## Status

Accepted.

## Context

Two consecutive captures from the same owned GeoServer build and data directory contained the same 28 WMTS layer identifiers, two matrix sets, 56 formats and 56 links, but two `Contents/Layer` siblings exchanged positions. Strict preorder XML comparison therefore reported a false semantic regression.

## Decision

The XML differential canonicalizer sorts only direct WMTS 1.0 `Contents/Layer` subtrees. Other direct children keep their original order. Layer content, attributes and descendants remain part of the canonical value, so changed or missing layer semantics still fail comparison.

## Evidence

- A focused regression proves that reordering two equivalent WMTS layers compares equal while changing an identifier does not.
- All-target/all-feature Clippy for the compatibility crate passes with warnings denied.
- A fresh owned-reference capture validates 15 fixtures and matches the checked-in baseline at status, base media type and semantic body 15/15.
- The fresh reference versus Rust candidate remains status/media-type 15/15 and semantic body 8/15; the seven remaining Capabilities differences are not hidden by this normalization.

## Consequences

The live-reference identity/fixture gate is reproducible again. WMS/WFS/WMTS/WCS serializer parity remains HOLD until the seven semantic body differences are resolved.
