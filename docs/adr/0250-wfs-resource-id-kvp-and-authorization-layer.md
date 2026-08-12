# ADR 0250: WFS RESOURCEID KVP infers one type and binds authorization to it

## Context

The HTTP selection preflight recognized WFS 2.0 RESOURCEID, but the shared GetFeature planner still
required TYPENAMES and ignored the identifier parameter. The security resource builder also omitted
singular TYPENAME and RESOURCEID, reducing otherwise layer-specific policy evaluation to a service
resource. GeoServer derives a query type from qualified feature identifiers when an explicit type
is absent and turns the identifiers into one ID filter.

## Decision

WFS 2.0 KVP accepts one RESOURCEID scalar containing at most 256 comma-separated identifiers. Every
identifier is bounded to 1,024 bytes, uses the existing lock-safe character set, contains a non-empty
type and local identifier separated at the final dot, and resolves to the same local type. A missing
TYPENAMES/TYPENAME is inferred from that type. An explicit type must match, including qualified versus
unqualified local-name equivalence. Supplying both type parameter spellings fails closed.

RESOURCEID is exclusive with CQL_FILTER, FILTER_XML and BBOX. One identifier lowers to ResourceId;
multiple identifiers lower to a bounded OR expression. Public type prefixes are normalized only
after catalog resolution, preserving the datastore's raw ID contract. RESOURCEID is rejected for
pre-2.0 requests.

The HTTP authorization resource initially derived the layer from TYPENAMES, singular TYPENAME, or
the first RESOURCEID type in that order. ADR 0255 supersedes the first-resource restriction: every
distinct type selected by type groups or qualified identifiers must now be authorized. Semantic
parsing still validates identifier consistency after the authorization boundary.

## Consequences

Unit tests cover inferred and explicit types, multiple IDs, normalization, legacy use, mixed types,
unsafe identifiers, competing filters and duplicate type parameters. An authenticated HTTP test
uses RESOURCEID to acquire and release a GetFeatureWithLock token, then proves ordinary GetFeature
returns only the independently requested identifier. A separate security test fixes RESOURCEID and
singular TYPENAME authorization-layer binding. Multi-type KVP query grouping, FEATUREID legacy
selection and live reference differential evidence remain pending. ADR 0251 implements the
FEATUREID portion while multi-type grouping and live evidence stay pending.
