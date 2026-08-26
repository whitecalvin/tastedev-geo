# ADR 0492: WFS success differential is live, semantic, and source-bound

## Status

Accepted on 2026-08-27; standalone runner implemented and diagnostic parity verified.

## Context

DIFF-001 named a 13-request runner, but the independent repository contained only a generic
implementation-required wrapper. The original request corpus survived in the operator backup tree.
That runner depended on pre-captured reference fixtures and helper scripts outside the repository,
so it could not prove current reference parity or clean candidate binding.

## Decision

- Restore the original 13-request contract directly: three versioned DescribeFeatureType requests,
  GeoJSON, four WFS 2.0 GML variants, WFS 1.1 and 1.0 GML, and three versioned hits requests.
- Execute every request against the current authenticated reference and one isolated authenticated
  candidate. Require HTTP 200, exact base media type, and XML/GeoJSON semantic equality.
- Introduce a shared runner helper for bounded environment intake, candidate lifecycle, response
  limits, redirect denial, comparator execution, and clean source/candidate digest admission.
- Parse a raw Content-Type fallback when the server returns a value accepted on the wire but rejected
  by the typed .NET parser. Compare only the lower-case base media type, preserving the established
  contract that ignores optional parameters.
- Normalize `xsd:import@schemaLocation` only through the first `/schemas/` path segment. This removes
  deployment authority and context path while retaining the exact schema version, directory, file,
  query, namespace, attribute presence, and XML shape. A changed schema file remains unequal.

## Verification

Source closure first rejected the generic wrapper. The WFS decision self-test covers exact
cardinality and a body mismatch. A new comparator regression failed before implementation, then
passed after the narrow XSD import normalization. Live diagnostic execution produced 13 results;
all status, media, and semantic body dimensions passed. No response body, endpoint, or credential was
persisted outside the runner-owned temporary directory.

## Consequences

DIFF-001 is independently executable and its comparison foundation can be reused by the remaining
WFS, WMS, WCS, WMTS, and common-boundary cases. It remains non-promoted until a clean
source/digest-bound replay passes. Aggregate differential evidence remains HOLD until all 17 matrix
cases pass with exact cardinality.
