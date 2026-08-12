# ADR 0261: WFS multi-namespace DescribeFeatureType uses versioned imports

## Status

Accepted for the core compatibility profile.

## Context

An XML Schema document can have only one target namespace. GeoServer therefore does not inline feature declarations from different published namespaces into one heterogeneous schema. Its GML schema builders group requested feature types by namespace and emit one `xsd:import` per group. The import URL recursively requests only the types in that namespace.

The version contracts differ:

- WFS 1.0 omits `targetNamespace` for a heterogeneous schema and imports WFS 1.0 descriptions.
- WFS 1.1 uses the first requested namespace as the wrapper target and imports WFS 1.1 descriptions.
- WFS 2.0 uses the first requested namespace as the wrapper target and adds the GML 3.2 output format to WFS 2.0 import URLs.

The previous implementation rejected selected types spanning namespaces, hard-coded WFS 2.0 import URLs for configured default imports, and emitted an unescaped query separator when the public endpoint already contained a query.

## Decision

- Accept at most 64 distinct, non-empty selected type names in request order.
- Reject repeated singular/plural KVP parameters, simultaneous `TYPENAME` and `TYPENAMES`, duplicate names, empty list members, unknown types, XML-unsafe QName/schema names, reserved prefixes, and inconsistent prefix-to-namespace bindings.
- Group selected types by namespace in first-seen order. Inline the existing schema only for zero or one namespace; emit a wrapper schema for two or more namespaces.
- Build each import URL with the negotiated WFS version and only the grouped type names. Add `outputFormat=application/gml+xml; version=3.2` only for WFS 2.0.
- Preserve an existing endpoint query and XML-escape its additional `&` separator.
- Accept bounded XML POST `TypeName` children and normalize them to the same selected-type path used by KVP.
- Continue applying the configured response byte ceiling to the complete wrapper document.

## Consequences

Selected and default heterogeneous descriptions now produce version-correct, bounded, well-formed wrapper schemas without silently dropping types. Same-namespace schemas keep their existing direct declaration form. Live reference differential and broader physical database precision hints remain required before WFS-002 can be marked complete.
