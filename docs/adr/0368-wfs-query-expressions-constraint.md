# ADR 0368: WFS advertises only executable query expressions

## Context

The WFS 2.0 Capabilities document advertises ad-hoc `Query` and the fixed standard
`GetFeatureById` stored query through executable operations, but omitted the global OWS
`QueryExpressions` constraint. The configured GeoServer publishes that constraint with exactly
`wfs:Query` and `wfs:StoredQuery` allowed values.

Other broad WFS differences are not equivalent: the reference advertises additional managed
stored-query and write operations, hundreds of functions, and geometry/filter operators that are
not all executable in the candidate profile.

## Decision

For WFS 2.0 only, append one global `QueryExpressions` constraint with the two observed allowed
values. Keep managed stored-query operations disabled and retain the existing capability-driven
Transaction and locking advertisement. Pin the exact subtree in a unit test and compare its
constraint cardinality and ordered values in a fresh HTTP capture.

## Consequences

Clients can discover the two query-expression classes already supported by the runtime. The change
does not advertise custom stored-query management, unsupported functions, or unavailable write
backends, so the full WFS Capabilities body remains explicit partial support.
