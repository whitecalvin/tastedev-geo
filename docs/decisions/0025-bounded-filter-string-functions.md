# ADR 0025: Bounded filter string functions

## Status

Accepted as a partial read-only core profile.

## Decision

- The initial FES function allowlist contains the one-argument GeoServer functions `strToLowerCase`, `strToUpperCase` and `strLength` when used as the left operand of a scalar comparison.
- Function name, argument count, property reference, property type and comparison literal type are validated before datastore execution. Unknown functions and nested or extra arguments fail closed; environment, reflection and dynamic function lookup are never exposed.
- The filter and datastore contracts preserve a typed function enum rather than an arbitrary function name. String case functions return strings and `strLength` returns an integer.
- PostGIS uses fixed `lower`, `upper` and `char_length` SQL fragments; GeoPackage uses fixed `lower`, `upper` and `length` fragments. Only the comparison value is a bind parameter. Shapefile and non-pushdown paths use the common evaluator.
- WFS 2.0 and legacy capabilities advertise only these three functions with one string argument and the corresponding result type.

## Consequences

Dynamic SQL function injection and unbounded function evaluation are excluded while common GeoServer string filters can execute through XML POST. CQL function syntax, nested/multiple-argument functions, the broader GeoTools registry, locale/collation equivalence for non-ASCII case mapping and live reference differential evidence remain unsupported or unverified and keep WFS filter compatibility partial.
