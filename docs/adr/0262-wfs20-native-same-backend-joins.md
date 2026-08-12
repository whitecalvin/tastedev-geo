# ADR 0262: WFS 2.0 native same-backend joins

## Status

Accepted for the bounded core profile; live PostGIS and reference differential evidence remains on hold.

## Decision

The datastore boundary exposes a typed `JoinQuery` instead of accepting SQL or service syntax. A
join has two to eight ordered sources, unique aliases, optional per-source projections, qualified
sort keys, one connected predicate graph, bounded paging, and negotiated standard, spatial, and
temporal capabilities. Tuple members retain their source alias and public type name and are
validated against the ordered source schemas before serialization. Disconnected Cartesian products,
unsafe identifiers, incompatible scalar types, cross-CRS spatial operands, unsupported temporal
relations, excessive predicate depth/node count, and cross-backend routed joins fail before query
execution.

The WFS 2.0 core profile accepts one KVP or XML ad-hoc query containing multiple `typeNames`, an
optional equal-length alias list, and a FES join predicate. Repeated self-join types receive stable
internal aliases and ambiguous unqualified property occurrences are assigned in source order.
Explicit-alias joins canonicalize an unqualified type local name, and XML joins may use a different
prefix only when a bounded captured namespace declaration uniquely matches the published catalog
namespace URI and local type name. Namespace declarations are not treated as executable query
attributes, while unknown or spoofed namespace bindings fail before datastore access.
Before policy evaluation, the WFS handler resolves every joined type through this same catalog
boundary and returns canonical public names to the common dispatcher. Authorization therefore
remains conjunctive on catalog identities rather than attacker-selected equivalent prefixes;
ambiguous or spoofed bindings produce a bounded OGC exception before handler or datastore work.
Property-to-property scalar comparisons, Intersects/Disjoint/Within/Contains,
Before/After/TEquals, qualified scalar-to-literal comparisons, and spatial property-to-GML-literal
predicates with an explicit CRS are lowered to the typed datastore contract. Qualified projections
and one requested output CRS are applied independently to each tuple member. Results are emitted as
bounded GML 3.2 `wfs:Tuple` streams, alias-nested GeoJSON member Feature streams, or flattened RFC
4180 CSV streams; hits consume a bounded join stream and return an exact count. GeoJSON uses an
outer `Tuple.N` Feature with null geometry and one projected/reprojected member Feature per source
alias so colliding property and geometry names retain their source identity. Authorization remains
conjunctive across every public type.
Capabilities advertise standard, spatial, or temporal joins only when the active routed store
provides the corresponding native capability.

PostGIS plans every relation, alias, column, projection, predicate, and sort reference from validated
catalog metadata and quotes each identifier. Paging remains bind-parameter based. Scalar operands
receive explicit compatible casts, spatial predicates use allowlisted PostGIS functions, and
temporal predicates use allowlisted operators. The implementation does not concatenate request text
into SQL.

CSV responses use a bounded allowlist for `FORMAT_OPTIONS=CSVSEPARATOR` (comma, space, tab, or
semicolon). Other format options and quote/newline separators fail before execution. The HTTP
boundary emits an attachment filename derived only from bounded safe public type local names and
falls back to a fixed non-disclosing filename. Single, grouped, and join CSV records all use RFC
4180 CRLF termination.

The runtime advertises remote resolve as false. An omitted resolve parameter or `resolve=none` is
accepted in KVP and XML GetFeature requests. Other resolve values and every `resolveDepth` or
`resolveTimeout` request are rejected before datastore access instead of being silently ignored.

## Consequences

- Different physical backends cannot be joined by the core profile.
- Interval temporal relations, active local/remote resolve, broader GeoServer format options, and
  join output-format live parity remain partial.
- Unit, planner, routed-store, tuple-stream, XML/KVP, capability, and authenticated HTTP evidence is
  sufficient for code-only verification, but not for live PostGIS or GeoServer parity acceptance.
- Cancellation and byte/feature/scan ceilings apply through the existing request context and stream
  lifecycle.
