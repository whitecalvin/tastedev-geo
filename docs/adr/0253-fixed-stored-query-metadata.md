# ADR 0253: WFS 2.0 lists and describes only the fixed standard stored query

## Context

WFS 2.0 Basic includes `ListStoredQueries` and `DescribeStoredQueries`. The current GeoServer source
always installs the standard deprecated-URN `GetFeatureById` definition, lists every published
feature type as a possible return type, and describes its private `ID` string query expression.

The Rust core profile executes that fixed query but does not support mutable stored-query catalog
state or arbitrary query languages.

## Decision

Advertise and serve both read operations for WFS 2.0 over KVP and bounded XML POST.
`ListStoredQueries` returns exactly one fixed
query and derives `ReturnFeatureType` elements only from the validated public WFS catalog.
`DescribeStoredQueries` accepts an omitted ID or either recognized standard identifier and returns
the canonical fixed description with one `xsd:string` `ID` parameter and a private WFS query
expression. Unknown or repeated IDs, legacy versions and response-limit violations fail closed.

The common read XML parser recognizes self-closing list requests and description requests containing
only bounded `StoredQueryId` text. Unknown executable children, entity/reference hazards, excessive
depth or input size, and multiple IDs are rejected before dispatch.

Do not advertise or dispatch create/drop stored-query management. `ManageStoredQueries` remains
`FALSE`.

## Consequences

Unit tests verify one-query cardinality, catalog-derived return types, the parameter/private contract
and negative version/ID cases. An authenticated HTTP vertical proves both advertised operations are
reachable behind the normal read authorization boundary, including a description XML POST. SOAP,
mutable/custom definitions and live reference differential evidence remain pending.
