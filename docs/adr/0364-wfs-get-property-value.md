# ADR 0364: bounded WFS GetPropertyValue

## Status

Accepted.

## Context

The WFS 2.0 reference advertises and executes `GetPropertyValue`, while the candidate exposed only `GetFeature` and stored-query metadata for read operations. The existing datastore-neutral feature planner already provides projection, FES/CQL filtering, bounding boxes, sorting, paging, cancellation, scan ceilings, output ceilings, and bounded streaming.

## Decision

- Implement WFS 2.0 `GetPropertyValue` for one ad-hoc query and one direct property reference. Nested path expressions and multiple properties are rejected rather than evaluated partially.
- Accept KVP and bounded DTD/entity-free XML POST. Reuse the shared query planner for filter, bbox, output CRS, sort, start index, count, projection, capability negotiation, cancellation, and scan limits.
- Publish and return only the executable GML 3.2 profile. Stream a `wfs:ValueCollection` with exact `numberMatched` and `numberReturned` after bounded count preflight.
- Encode scalar values with XML escaping, null as `xsi:nil`, binary as base64, and geometry as the existing validated GML 3.2 representation.
- Resolve the single public type before authorization and retain canonical catalog identity through execution.
- Advertise GET and POST bindings, passive `resolve=none`, and `application/gml+xml; version=3.2`. Do not advertise remote resolve or unimplemented output aliases.

## Evidence

- WFS tests: 67 passed, including KVP/XML planning, invalid profiles, exact counts, escaping, nulls, and bounded streaming.
- Server tests: 143 passed and 2 environment integrations ignored; a focused routed GET/XML POST test passed after correcting an initially empty test-name selection.
- WFS/server all-target, all-feature Clippy with warnings denied and workspace formatting passed.
- A fresh configured candidate capture completed all 15 fixtures. Reference and candidate both advertise `GetPropertyValue`; GET/POST binding order and two-parameter order are exact, and every candidate allowed value belongs to the reference inventory.

## Consequences

The candidate now offers the core WFS 2.0 property-value read path without creating a second datastore execution model. Nested value references, stored-query property extraction, additional encodings, remote resolve, and reference-backed result differential remain pending.
