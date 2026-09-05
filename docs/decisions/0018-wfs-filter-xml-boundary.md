# ADR 0018: WFS XML Filter boundary

## Status

Accepted for the read-only core profile.

## Decision

- WFS XML POST captures exactly one `Filter` subtree with the bounded streaming request parser and validates it immediately through the shared Filter Encoding parser.
- The validated XML is transported only inside the typed request context and parsed into the same `Expression` AST used by CQL. WFS no longer translates selected XML comparisons into generated CQL text.
- CQL and XML filters are mutually exclusive. Both use the same node, depth, literal and input limits, schema-aware lowering, capability negotiation and backend parameter binding.
- Logical, comparison, null/range/like, arithmetic, BBOX and supported topology predicates inherit the shared parser semantics. Unsupported operations such as distance predicates remain explicit request errors.
- DTD, entity declarations, processing instructions, excessive nesting, duplicate Filter elements and incomplete subtrees fail before datastore execution.

## Consequences

XML POST and KVP/CQL requests now converge at the semantic AST rather than maintaining two filter implementations. Namespace prefix choices do not alter behavior because the shared parser matches supported local element names. ResourceId, distance operators and the complete FES function catalog remain compatibility gaps and cannot be silently ignored.
