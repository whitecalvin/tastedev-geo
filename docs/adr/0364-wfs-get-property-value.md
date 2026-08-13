# ADR 0364: bounded WFS GetPropertyValue

## Status

Accepted.

## Context

The WFS 2.0 reference advertises and executes `GetPropertyValue`, while the candidate exposed only `GetFeature` and stored-query metadata for read operations. The existing datastore-neutral feature planner already provides projection, FES/CQL filtering, bounding boxes, sorting, paging, cancellation, scan ceilings, output ceilings, and bounded streaming.

## Decision

- Implement WFS 2.0 `GetPropertyValue` for one ad-hoc query, one direct property reference, or the standard synthetic `@gml:id` selector. Nested path expressions and multiple properties are rejected rather than evaluated partially.
- Accept KVP and bounded DTD/entity-free XML POST. Reuse the shared query planner for filter, bbox, output CRS, sort, start index, count, projection, capability negotiation, cancellation, and scan limits.
- Publish only the executable GML 3.2 profile. Match the reference by treating any single bounded `outputFormat` value as a passive hint, including JSON/CSV/GML aliases and unknown tokens; always return GeoServer-compatible `text/xml` and stream a GML `wfs:ValueCollection` after bounded count preflight. Duplicate values remain invalid, and the reference result envelope does not publish collection count or timestamp attributes.
- Wrap every scalar, null, binary, and geometry value in the requested property QName. Encode scalar values with XML escaping, null as `xsi:nil`, binary as base64, and geometry as the existing validated GML 3.2 representation.
- Encode `@gml:id` as a `gml:identifier` member from the validated public feature ID without projecting a fabricated datastore column.
- Accept the WFS KVP `NAMESPACES=xmlns(prefix,uri)` grammar under explicit count, size, prefix, duplication, and URI limits. Use it only for namespace-to-catalog canonicalization; continue to ignore client KVP `XMLNS`, which is reserved for trusted XML-envelope metadata.
- Resolve the single public type before authorization and retain canonical catalog identity through execution.
- Validate the selected direct property against the bound published schema before datastore access. Match the configured reference for unknown direct attributes and unsupported nested paths with a bounded `OperationProcessingFailed` exception located at `GetPropertyValue`; preserve only the requested value reference in the escaped public message and cap it at 1,024 bytes.
- Match the reference's flat-property behavior by accepting single bounded `resolve`, `resolveDepth`, and `resolveTimeout` KVP hints without dereferencing associations. This is a passive compatibility alias, including values outside the advertised profile; it never enables local or remote network traversal. Duplicate hints remain invalid. XML POST accepts the passive `resolve` attribute while retaining the adapter's stricter attribute grammar.
- Advertise GET and POST bindings, passive `resolve=none,local`, and `application/gml+xml; version=3.2`. Both resolve values have exact KVP/XML execution evidence without association traversal. The advertised output value and GeoServer's default response media type are intentionally distinct. Do not advertise remote resolve or unimplemented output encoders.

## Evidence

- WFS tests: 68 passed, including KVP/XML planning, passive property-value resolve hints, duplicate rejection, exact counts, escaping, nulls, and bounded streaming.
- Server tests: 143 passed and 2 environment integrations ignored; a focused routed GET/XML POST test passed after correcting an initially empty test-name selection.
- WFS/server all-target, all-feature Clippy with warnings denied and workspace formatting passed.
- A fresh configured candidate capture completed all 15 fixtures. Reference and candidate both advertise `GetPropertyValue`; GET/POST binding order and two-parameter order are exact, and every candidate allowed value belongs to the reference inventory.
- A dedicated configured-reference result differential passes 17/17: scalar, geometry, `@gml:id`, alternate KVP namespace, qualified direct property, `text/xml`, six passive resolve-hint combinations, stored-query rejection, and four unknown/nested-attribute errors, all exact for status, base media type, and semantic XML body. The broader 13-request WFS success differential also remains exact.
- A separate configured-reference format differential passes 6/6 for `application/json`, `json`, `csv`, `text/csv`, `gml3`, and an unknown media token; all produce the same `text/xml` GML body as the default. This is evidence of passive hint compatibility, not evidence of additional encoders.
- The manifest-driven XML POST differential passes 4/4 for qualified direct selection, combined passive format/resolve/depth/timeout hints, nested-path rejection, and unknown-property rejection. Request bodies remain in the manifest and are represented only by a non-secret marker in captured metadata.
- A fresh configured candidate Capabilities capture matches the reference `GetPropertyValue` parameter signature exactly: `resolve` values `none,local` followed by the single GML 3.2 output value. Other WFS operation differences are not hidden by this operation-scoped evidence.

## Consequences

The candidate now offers the core WFS 2.0 property-value read path without creating a second datastore execution model. Nested value references are an explicit reference-compatible unsupported contract for flat published schemas; application-schema traversal remains pending. Output-format and resolve hints are intentionally passive and do not constitute additional encoders or association traversal support. Stored-query property extraction is explicitly unsupported because the configured reference rejects it.
