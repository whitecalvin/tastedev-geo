# ADR 0035: Bounded WMTS/WCS capabilities and REST authentication boundary

## Status

Implemented and live status-differential verified. Tile, coverage execution, and REST catalog CRUD remain incomplete.

## Decision

- WMTS 1.0 and WCS 2.0.1 use dedicated bounded catalog models and XML serializers. Text size, XML control characters, duplicate identifiers, coverage bounds, and catalog cardinality are validated before serialization.
- Only `GetCapabilities` is advertised. WMTS GetTile/GetFeatureInfo and WCS DescribeCoverage/GetCoverage are rejected as unsupported until their execution paths and differential evidence exist.
- Active catalog layers feed WMTS summaries. Active routed raster schemas feed WCS coverage IDs, CRS URIs, and native bounds; unavailable catalog stores are not advertised.
- `/gwc/service/wmts`, `/wcs`, and the common `/ows` dispatcher share the same request limits, authentication, authorization, audit, and exception boundary as WMS/WFS.
- Explicit anonymous read grants now cover WMS, WFS, WMTS, and WCS, while the default remains deny.
- `/rest/workspaces.json` establishes authentication and authorization semantics without pretending CRUD exists: anonymous is 401, authenticated without a REST grant is 403, and an authorized request is 501 until a snapshot-backed REST handler is installed.

## Consequences

All 14 captured baseline requests now match the reference HTTP status in a live run against the configured data directory. This is status-only evidence. WMTS/WCS document content is a deliberately smaller truthful capability profile, and REST response representation/CRUD is not implemented. Full XML/body semantic differential, tile and coverage operations, cache behavior, and REST catalog mutation remain release work.
