# ADR 0364: bounded WFS GetPropertyValue

## Status

Accepted.

## Context

The WFS 2.0 reference advertises and executes `GetPropertyValue`, while the candidate exposed only `GetFeature` and stored-query metadata for read operations. The existing datastore-neutral feature planner already provides projection, FES/CQL filtering, bounding boxes, sorting, paging, cancellation, scan ceilings, output ceilings, and bounded streaming.

## Decision

- Implement WFS 2.0 `GetPropertyValue` for one ad-hoc query, one direct property reference, or the standard synthetic `@gml:id` selector. Nested path expressions and multiple properties are rejected rather than evaluated partially.
- Accept KVP and bounded DTD/entity-free XML POST. Reuse the shared query planner for filter, bbox, output CRS, sort, start index, count, projection, capability negotiation, cancellation, and scan limits.
- Publish only the executable GML 3.2 profile. Accept its advertised media type and the reference-compatible `text/xml` request alias, return GeoServer-compatible `text/xml`, and stream a `wfs:ValueCollection` after bounded count preflight; the reference result envelope does not publish collection count or timestamp attributes.
- Wrap every scalar, null, binary, and geometry value in the requested property QName. Encode scalar values with XML escaping, null as `xsi:nil`, binary as base64, and geometry as the existing validated GML 3.2 representation.
- Encode `@gml:id` as a `gml:identifier` member from the validated public feature ID without projecting a fabricated datastore column.
- Accept the WFS KVP `NAMESPACES=xmlns(prefix,uri)` grammar under explicit count, size, prefix, duplication, and URI limits. Use it only for namespace-to-catalog canonicalization; continue to ignore client KVP `XMLNS`, which is reserved for trusted XML-envelope metadata.
- Resolve the single public type before authorization and retain canonical catalog identity through execution.
- Advertise GET and POST bindings, passive `resolve=none`, and `application/gml+xml; version=3.2`. The advertised request value and GeoServer's default response media type are intentionally distinct. Do not advertise remote resolve or unimplemented output aliases.

## Evidence

- WFS tests: 67 passed, including KVP/XML planning, invalid profiles, exact counts, escaping, nulls, and bounded streaming.
- Server tests: 143 passed and 2 environment integrations ignored; a focused routed GET/XML POST test passed after correcting an initially empty test-name selection.
- WFS/server all-target, all-feature Clippy with warnings denied and workspace formatting passed.
- A fresh configured candidate capture completed all 15 fixtures. Reference and candidate both advertise `GetPropertyValue`; GET/POST binding order and two-parameter order are exact, and every candidate allowed value belongs to the reference inventory.
- A dedicated configured-reference result differential passes 7/7: scalar, geometry, `@gml:id`, alternate KVP namespace, qualified direct property, and `text/xml` alias success plus stored-query rejection, all exact for status, base media type, and semantic XML body. The broader 13-request WFS success differential also remains exact.

## Consequences

The candidate now offers the core WFS 2.0 property-value read path without creating a second datastore execution model. Nested value references, additional encodings, and remote resolve remain pending. Stored-query property extraction is explicitly unsupported because the configured reference rejects it.
