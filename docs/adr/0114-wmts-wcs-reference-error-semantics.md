# ADR 0114: WMTS and WCS errors preserve observed GeoServer boundaries

## Context

Live boundary replay found three compatibility defects. WMTS collapsed a missing parameter into an
invalid value, used a different invalid-operation code, and returned `application/xml` rather than
the observed `text/xml`. WCS 2.0 missing and unknown coverage identifiers returned HTTP 400 with
different codes and locators while the reference returned HTTP 404.

## Decision

The WMTS planner distinguishes an absent single-valued parameter from a duplicate or invalid one.
The HTTP adapter maps missing `LAYER` to `MissingParameterValue`, invalid operation names to the
observed `InvalidParameterValue`/`request` boundary, and WMTS exceptions to `text/xml; charset=utf-8`.

For the WCS 2.0 core profile, an absent coverage identifier uses
`emptyCoverageIdList`/`coverageId`; absent and unknown coverage errors use HTTP 404. Other WCS and
WFS client errors retain HTTP 400, and WMS exception semantics retain HTTP 200.

## Consequences

Nine data-independent WMS/WMTS/WCS boundary requests now match status, base Content-Type, exception
code, locator, and message category. These mappings are protocol-boundary compatibility behavior;
internal errors and resource-limit failures are not reclassified as not-found.
