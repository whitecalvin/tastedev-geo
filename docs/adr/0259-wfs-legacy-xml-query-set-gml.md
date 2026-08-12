# ADR 0259: Legacy WFS XML query sets use versioned aggregate GML envelopes

## Context

WFS 1.0 and 1.1 XML GetFeature requests permit multiple Query elements. The existing bounded XML
parser could represent them, but the query-set planner and executor were restricted to WFS 2.0.
The single-query encoder already fixed the observable version differences: GML2 uses a boundedBy
placeholder and one featureMember per feature, while GML 3.1 uses numberOfFeatures and one enclosing
featureMembers element.

## Decision

Carry XML Query type names as repeated internal TYPENAMES values, bounded to 32, so legacy XML can
be distinguished from WFS 2.0 parenthesized KVP groups without delimiter framing. Per-query plans
inherit the negotiated request version and use MAXFEATURES for WFS 1.x or COUNT for WFS 2.0.
Request-wide offset and limit continue across ordered query collections.

WFS 1.0 aggregate GML declares every validated feature namespace, emits the standard unknown
boundedBy placeholder, wraps each row in gml:featureMember and uses fid. WFS 1.1 declares the same
namespaces, emits the returned count as numberOfFeatures, opens one gml:featureMembers container and
uses gml:id. WFS 2.0 behavior is unchanged. Repeated type values are fully expanded at the HTTP
authorization boundary, and every named resource must be granted before dispatch.

## Consequences

Parser tests cover two self-closing Query elements in all three WFS versions. Streaming tests fix
global paging, multi-namespace declarations, GML2/GML3.1 member and identifier forms, and returned
counts. An authenticated WFS 1.1 HTTP POST returns only the globally paged second type, while a
partial grant regression rejects repeated legacy resources. ADR 0260 adds query-local output
reprojection. Joins plus live reference/PostGIS differential evidence remain pending.
