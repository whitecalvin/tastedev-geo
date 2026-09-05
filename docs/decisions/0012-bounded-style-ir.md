# ADR 0012: Bounded SLD/SE parsing and style IR

## Status

Accepted for the Phase 3 core profile.

## Decision

SLD/SE XML is parsed with a streaming reader under explicit document, depth, element, and text limits. DTD declarations and entity references are rejected before style evaluation. Namespace prefixes are not semantically significant, while unsupported elements produce a byte-positioned diagnostic instead of being silently ignored.

The first stable IR retains named rules, scale denominators, and Point/Line/Polygon/Text/Raster symbolizer kinds. Symbolizer parameters, filters, and vendor options are added only with typed validation and renderer contract tests.

## Consequences

- External entity expansion and unbounded document growth are outside the parser trust boundary.
- The initial IR is intentionally partial and must not be advertised as full SLD/SE compatibility.
- Renderers consume the IR and do not parse XML directly.
