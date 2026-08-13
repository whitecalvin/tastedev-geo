# ADR 0354: Bounded WMS metadata links

## Status

Accepted.

## Context

The configured data directory contains resource metadata links, and the reference publishes ten WMS MetadataURL elements across five resources and their named group. The candidate did not import or publish these links. DataURL has no source entries and must not be synthesized.

## Decision

- Import complete `metadataLink` entries only when their media type is `text/html`, metadata type is `other`, and `content` is a valid bounded HTTPS URL.
- Reject credentials, fragments, missing hosts, oversized locations, and more than 64 accepted links per resource before catalog snapshot publication.
- Ignore incomplete and unsupported link kinds, including source `undef` entries, matching the observed reference publication.
- Normalize the WMS metadata type to `Other`, XML-escape the location, and aggregate validated member links on layer groups.
- Never record link locations in generated evidence or diagnostics.

## Evidence

- Catalog 16 tests pass with one external-data-dir integration ignored; WMS 26 tests pass.
- Focused regressions cover entity decoding, unsupported entries, credential-bearing URL rejection, WMS serialization, and XML escaping.
- Formatting and catalog/WMS/server all-target/all-feature Clippy with warnings denied pass.
- A fresh candidate capture preserves status and base Content-Type equality 15/15. Reference and candidate both contain ten MetadataURL elements across six layers, and all 28 shared named layers have exact type, format, and URL sets in a value-suppressed comparison.

## Consequences

Existing safe HTML metadata links are visible to WMS clients without inventing data. DataURL and unsupported metadata link kinds remain unadvertised.
