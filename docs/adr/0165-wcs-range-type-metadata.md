# ADR 0165: WCS DescribeCoverage publishes validated range fields

## Context

`DescribeCoverage` emitted an empty SWE `DataRecord` even though the raster schema already carried
ordered band names, sample types, and optional no-data values. GeoServer publishes one SWE field
per coverage dimension, so clients could not discover the names accepted by `RANGESUBSET` or the
numeric domain returned by `GetCoverage`.

## Decision

Carry one to 256 unique, bounded range fields in each WCS coverage summary. Serialize every field
as a SWE Quantity with an escaped name/description, the pinned GeoServer fallback unit, the exact
numeric interval implied by the supported integer or IEEE floating sample type, and an optional
nil value using the OGC unknown-nil reason. Serialize finite values, NaN, and signed infinity with
stable lexical forms. Publish `image/tiff` as the native format.

Validate range metadata on both Capabilities and direct DescribeCoverage paths. Empty, duplicate,
oversized, or unsafe band metadata fails closed; an invalid internal description maps to a stable
non-disclosing execution error rather than producing malformed XML.

## Consequences

DescribeCoverage now connects advertised range fields to ordered `RANGESUBSET` and GeoTIFF sample
types, including no-data when the store exposes it. Custom configured units, measured sample ranges,
categories, multiple nil values, definitions, and significant figures are not represented by the
current raster schema and remain pending.
