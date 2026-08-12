# ADR 0166: WCS XML POST is normalized through the shared request contract

## Context

The `/wcs` route accepted POST bodies but treated an empty query as a missing KVP request. WCS XML
GetCapabilities, DescribeCoverage, and GetCoverage therefore never reached the same authorization,
limits, planning, and execution paths as GET requests.

## Decision

Parse a bounded WCS 2.0 XML core profile with the existing safe XML stack and normalize it into the
shared `RequestContext`. Support GetCapabilities with AcceptVersions, a single DescribeCoverage
CoverageId, and GetCoverage with one CoverageId, ordered spatial DimensionTrim/DimensionSlice
elements, open trim bounds, GeoTIFF format, scaling, range-subsetting, and CRS extension elements.
Normalize `ScaleByFactor`, the pinned `ScaleToSize` i/j axis form, ordered range components and
inclusive range intervals, `subsettingCrs`, and `outputCrs` into the same KVP execution contract.
Normalize `ScaleAxesByFactor` into per-axis factors and `ScaleToExtent` into inclusive output spans;
both require exactly the pinned i/j grid axes. Accept only the advertised uniform nearest-neighbor
and linear interpolation methods. The normal WCS handler remains the sole executor.

Require an XML media type, enforce the HTTP body ceiling plus depth eight, 1,024 elements, and
4,096 bytes per text value, and reject DTD/entity declarations, processing instructions, CDATA,
general references, multiple roots, non-whitespace stray text, unknown elements/attributes,
invalid cardinality, mixed trim/slice children, incomplete or mixed scaling choices, unsafe range
items, and duplicate extension fields. Resolve every element namespace URI, permit only the WCS,
OWS, scaling, range-subsetting, CRS, and interpolation namespaces assigned by the schemas, and allow only a
properly namespace-bound `xsi:schemaLocation` metadata attribute. Map parser errors to stable WCS
exceptions.

## Consequences

Core XML POST requests now share authentication, authorization, cancellation, output limits,
spatial planning, GeoTIFF streaming, observation, and exception behavior with KVP. XML range
subsetting, scaling, and CRS requests now reach the same bounded execution paths as KVP. Range
intervals expand inclusively in native band order; overlapping and duplicate selections preserve
their requested output positions while the backend reads unique native bands. Reverse, missing,
unknown, and more-than-256-output ranges fail closed. Differing-method or temporal-axis
interpolation, per-dimension CRS, multiple CoverageIds, SOAP, and WCS 1.x XML bindings remain
unsupported and fail closed.
