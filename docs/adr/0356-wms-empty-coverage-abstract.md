# ADR 0356: WMS empty coverage abstracts

## Status

Accepted.

## Context

Two configured coverages have no abstract metadata. The reference WMS nevertheless emits an empty Abstract element for both, while its WCS and WMTS serializers omit absent abstracts. Treating absence as a catalog value would incorrectly change every service.

## Decision

- Preserve genuine optional resource abstract metadata in the catalog, including an explicitly empty XML element.
- In WMS Capabilities only, emit an empty Abstract for a coverage whose catalog metadata has no abstract.
- Continue omitting absent feature abstracts and keep WFS, WMTS, and WCS serialization unchanged.

## Evidence

- The focused catalog parser and WMS metadata tests pass.
- Formatting and catalog/WMS/server all-target/all-feature Clippy with warnings denied pass.
- A fresh configured-data-dir candidate capture shows exact abstract-element presence for all shared resources: WMS 28/28, WFS 19/19, WMTS 24/24, and WCS 5/5.

## Consequences

The service-specific legacy WMS shape is reproduced without inventing shared metadata or causing cross-service structural regressions.
