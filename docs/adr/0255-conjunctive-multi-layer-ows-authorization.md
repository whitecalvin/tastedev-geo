# ADR 0255: OWS multi-layer authorization is conjunctive

## Context

The HTTP authorization boundary previously reduced `LAYERS`, `TYPENAMES`, `TYPENAME`, RESOURCEID
and FEATUREID selections to one secured resource. That was sufficient while the WFS planner rejected
multi-query requests, but enabling GeoServer-compatible KVP grouping would have authorized only the
first layer before executing later groups. The same first-layer behavior was unsafe for any other
multi-layer OWS request.

## Decision

The server expands a bounded maximum of 256 distinct named resources before dispatch. A 257th
distinct resource rejects the entire request even when the principal has a wildcard grant; the
list is never truncated. WMS comma
lists, WFS simple or parenthesized type groups, and every qualified RESOURCEID/FEATUREID type are
covered. The fixed GetFeatureById stored query remains eligible only for its recognized identifiers;
arbitrary stored-query parameters do not become authorization scopes.

Authorization is conjunctive: the authenticated principal must have the requested action on every
expanded resource. The first denial terminates the request before the service handler and datastore.
A request without a layer selection retains the existing service/workspace resource check. Protocol
planners still own syntax and semantic validation; authorization extraction does not make a malformed
or unsupported multi-query executable.

## Consequences

Unit regressions prove that a principal granted only the first of two parenthesized WFS type groups is
denied, both grants allow the boundary, and mixed RESOURCEID types are all extracted. This closes the
authorization prerequisite for multi-query planning. A separate limit regression fixes fail-closed
behavior above 256 distinct resources without claiming that planner or streaming execution is
complete. Live policy/differential evidence remains pending.
