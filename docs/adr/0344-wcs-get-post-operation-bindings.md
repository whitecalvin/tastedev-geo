# ADR 0344: WCS GET and POST operation bindings

## Status

Accepted.

## Context

The WCS 2.0 adapter parses namespace-validated XML POST for GetCapabilities, DescribeCoverage and GetCoverage, but its Capabilities document advertised only KVP GET. The fresh reference publishes one independent GET DCP and one independent POST DCP for each operation.

## Decision

Serialize both implemented bindings for every advertised WCS operation. Use two DCP elements, each containing one HTTP method, matching the observed OWS structure. Continue to omit an operation unless its runtime execution gate is enabled.

## Evidence

- WCS unit tests 8 and doc tests pass, including exact GET/POST DCP cardinality assertions.
- Formatting and WCS all-target/all-feature Clippy with warnings denied pass.
- A rebuilt candidate capture preserves status and media type 15/15. Reference and candidate both have three WCS operations, and all three have exactly two DCP elements, one GET and one POST.

## Consequences

WCS binding advertisement now matches executable HTTP behavior. Full WCS Capabilities parity remains HOLD because service metadata, coverage inventory and CRS/format extension structures differ.
