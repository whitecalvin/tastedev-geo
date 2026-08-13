# ADR 0365: scoped GML coordinate differential tolerance

## Status

Accepted.

## Context

The configured reference and candidate returned the same property geometry, element structure, CRS, dimensionality, and coordinate cardinality. One of 38 ordinates differed by the source decoder's six-decimal boundary. Exact string comparison therefore rejected a spatially equivalent response even though project acceptance requires explicit CRS-aware numeric tolerances.

## Decision

- Preserve exact XML comparison for element expanded names, attribute names and values, ordinary text, identifiers, and property values.
- Apply a fixed absolute tolerance of approximately `1e-6` only to numeric text inside GML `pos`, `posList`, `coordinates`, `lowerCorner`, and `upperCorner` elements in the GML 2/3.1 and GML 3.2 namespaces.
- Require the masked XML document, coordinate count, coordinate order, and every non-coordinate value to remain exact. Malformed or non-numeric coordinate tokens do not gain tolerant treatment.
- Emit GeoServer-compatible GML ordinates with at most six fractional decimal places while retaining the comparator tolerance for independent decoder boundary effects.

## Evidence

- Comparator tests prove a `1e-6` GML coordinate delta is accepted while the same delta in an ordinary feature property is rejected.
- The dedicated `GetPropertyValue` live differential passes scalar and geometry status, media type, and semantic body 2/2.
- The established 13-request WFS success differential remains exact after the serializer and comparator changes.
- Workspace formatting and all-feature/all-target Clippy with warnings denied passed. The single-job workspace unit and documentation test run passed after an initial parallel run was excluded for Windows paging-file exhaustion.

## Consequences

Spatial decoder noise within the declared policy no longer creates false incompatibility failures. Structural, namespace, property, cardinality, ordering, CRS, and non-spatial numeric differences remain fail-closed.
