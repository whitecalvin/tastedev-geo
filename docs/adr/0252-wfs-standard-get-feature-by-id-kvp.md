# ADR 0252: WFS 2.0 exposes only the standard GetFeatureById KVP stored query

## Context

The current GeoServer source installs `GetFeatureById` as the default WFS 2.0 stored query. It
accepts an `ID` string and expands it to one FES `ResourceId`. The source recognizes the current OGC
URL and the deprecated OGC URN, and marks the resulting response for special GML encoding.

Arbitrary stored-query definitions and management operations do not yet have equivalent catalog
support in this implementation.

## Decision

The KVP planner accepts only the two source-recognized standard identifiers, only with WFS 2.0, and
requires exactly one bounded, qualified and safe `ID`. It infers the public type from the identifier
and lowers the selection to the existing `ResourceId` AST. Repeated parameters, arbitrary stored
queries, missing or malformed IDs, legacy versions, and competing type, identifier, filter, BBOX,
projection, sort or reprojection parameters fail closed before datastore execution.

The HTTP authorization layer independently derives a layer only when `STOREDQUERY_ID` names this
standard query. The semantic planner remains responsible for complete validation. This prevents an
unvalidated `ID` belonging to an arbitrary stored query from broadening an authorization grant.

For GML 3.2, the plan carries a fixed-query marker. Bounded preflight requires exactly one result,
the streaming serializer emits that feature as the document root with its public and GML namespace
declarations, and no result becomes the source-compatible `NotFound` exception before response body
commit. GeoJSON retains the ordinary FeatureCollection representation.

## Consequences

Unit tests cover both standard identifiers and strict rejection cases. Authorization tests prove the
standard ID binds its inferred layer while an arbitrary stored-query name does not. An authenticated
HTTP vertical proves the standard query returns exactly the requested GeoJSON row, emits a bare GML
feature without a WFS collection wrapper, and maps a missing GML result to HTTP 404 `NotFound`.

This is fixed-query execution support, not stored-query management support. ADR 0253 adds fixed
query list/describe metadata and ADR 0254 adds the standard XML POST encoding, while mutable/custom
stored queries and live reference differential evidence remain pending, so WFS GetFeature remains
partial.
