# ADR 0260: WFS SRSNAME applies bounded query-local output reprojection

## Context

The XML parser previously accepted Query srsName but discarded it, and the KVP planner ignored
SRSNAME. GeoServer applies this value as the query output CRS after filtering and paging. Silently
returning source coordinates under such a request is a semantic and safety defect.

## Decision

GetFeaturePlan carries an optional output CRS. Single KVP, aligned WFS 2.0 query-set KVP, and WFS
1.0/1.1/2.0 XML Query attributes parse only the bounded built-in CRS identifiers. XML query-local
values use the existing repeated internal representation, preserving missing values by position.

Before datastore execution, schema discovery verifies that a source CRS exists and that the built-in
transform engine supports the source/target pair. The CRS crate transforms every coordinate in all
geometry variants while preserving geometry structure and Z, enforcing the existing one-million
coordinate ceiling. Filtering, sorting and paging remain in source space; emitted feature geometry
and the projected output schema are changed after retrieval. Unsupported or missing CRS pairs fail
before response commitment. Hits validates the pair without doing unnecessary coordinate work.

## Consequences

CRS tests cover nested geometry structure, supported-pair negotiation and the coordinate ceiling.
WFS tests cover single and aligned query planning, XML query-local preservation, mixed query-local
GML output, Web Mercator coordinate evidence, and unsupported-pair rejection. Authenticated HTTP
verifies that a globally paged second query reports the requested GeoJSON CRS. The built-in profile
remains limited to CRS:84 and EPSG 4326/3857/5179/5186 transform pairs; deployment-wide CRS support,
joins and live reference/PostGIS differential evidence remain pending.
