# ADR 0366: WFS property identifiers and KVP namespace bindings

## Status

Accepted.

## Context

GeoServer's WFS 2.0 core tests and the configured reference expose two executable property-value contracts not covered by the initial direct-column implementation: `@gml:id` returns public feature identifiers, and `NAMESPACES=xmlns(prefix,uri)` lets a KVP request bind an alternate type prefix. The candidate rejected both before datastore execution.

## Decision

- Treat exactly `@gml:id` as a synthetic selector. Do not project it into a datastore query; validate and canonicalize each returned feature first, then stream its public ID in `gml:identifier`.
- Continue rejecting every other attribute selector, nested path, or multiple value reference until a typed nested-value model exists.
- Parse the standard KVP `NAMESPACES` grammar with a 64 KiB request value ceiling, at most 64 unique prefixes, a 2,048-byte namespace ceiling, XML-compatible prefixes, and rejection of malformed, duplicate, reserved, whitespace-bearing, or ambiguous bindings.
- Resolve the bound URI and local type name against the published catalog before authorization and bind execution to that canonical public type.
- Canonicalize a direct property `QName` through the same published feature namespace, then project only its local schema name and serialize with the canonical public prefix. Reject undeclared, foreign, malformed, or spoofed property prefixes before datastore access; the flat core schema does not claim application-schema nested/GML property models.
- Do not treat KVP `XMLNS` as namespace authority. It remains trusted metadata generated only by the bounded XML request adapter.
- Reject `STOREDQUERY_ID` and `ID` for `GetPropertyValue` before shared feature planning. The reference rejects stored-query property extraction, while the generic candidate planner previously accepted it accidentally.

## Evidence

- WFS planner and streaming tests cover KVP/XML `@gml:id`, absence of fabricated projection, public ID output, KVP/XML direct property `QName` canonicalization, valid alternate namespace binding, and fail-closed malformed/duplicate/reserved/foreign/spoofed bindings.
- WFS tests pass 68/68 and all-target/all-feature Clippy passes with warnings denied.
- The configured-reference property-value differential passes status, media type, and semantic XML body 6/6, including `@gml:id`, alternate KVP namespace, qualified direct property, and exact stored-query rejection.
- The existing configured-reference WFS success differential remains exact 13/13.
- Workspace formatting, all-target/all-feature Clippy, and the single-job workspace unit/documentation test gate pass.

## Consequences

Feature identity, alternate KVP prefixes, and direct property `QName` values now match the reference without weakening authorization or inventing datastore properties. Complex XPath-like value references remain partial compatibility; stored-query extraction remains an explicit, reference-compatible rejection.
