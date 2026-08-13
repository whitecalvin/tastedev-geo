# ADR 0340: Common OWS service-provider metadata

## Status

Accepted.

## Context

The fresh reference WFS, WMTS and WCS Capabilities documents all publish the global data-directory contact through `ServiceProvider`, but their OWS bindings expose different optional descendants. WFS already imported the contact while WMTS and WCS omitted the section. Namespace declaration attributes also caused false XML differences even though comparison already uses expanded element and attribute names.

## Decision

- Keep one protocol-neutral bounded `ServiceProvider` value in `ogc-common` and preserve the existing `wfs::ServiceProvider` public path through a re-export.
- Import `wcs.xml`; in the absence of a separate WMTS service file, use the WMS service metadata for the GeoWebCache-backed WMTS profile.
- Serialize the observed service-specific provider shapes: WFS 15 descendants, WMTS 10 descendants including `ProviderSite`, and WCS 13 descendants including `ProviderSite` and `OnlineResource`.
- Preserve the existing non-empty default abstract when imported service metadata has an empty abstract.
- Ignore namespace declaration attributes only in XML canonical comparison. Expanded element/attribute names and all ordinary attributes remain significant.

## Evidence

- Catalog, compatibility, OGC-common, WMTS and WCS unit/doc tests pass, including XML escaping and unused-namespace regressions.
- Related all-target/all-feature Clippy passes with warnings denied and workspace formatting passes.
- A fresh reference capture validates and matches the checked-in baseline at status, media type and semantic body 15/15.
- A rebuilt candidate matches status and media type 15/15. Reference and candidate provider descendant names, order and cardinality are identical for WFS 15, WMTS 10 and WCS 13.

## Consequences

Cross-service provider metadata is no longer a Capabilities structural gap. The seven broad Capabilities documents remain semantically different because of other service-identification, operations, feature/filter, matrix-set, coverage and CRS-advertisement gaps, so the aggregate differential gate remains HOLD.
