# ADR 0141: Release evidence pairs database performance

## Context

HTTP latency alone cannot distinguish application regressions from database behavior. It also does
not prove connection pressure or filter pushdown efficiency, and storing SQL would risk exposing
schema, request, or bind data.

## Decision

Require equal, non-empty, bounded positive database query-duration vectors for reference and
candidate. Enforce absolute candidate and paired relative p95/p99 limits. Require positive peak
connection counts and enforce an absolute candidate and relative regression ceiling. Require
positive eligible filter counts with pushed counts no greater than eligible; enforce a minimum
candidate pushdown ratio and maximum basis-point loss from the reference. Serialize counts and
microseconds only—never SQL, binds, relation identifiers, endpoints, or connection details.

## Consequences

Collectors need the same database snapshot, server connection limits, isolation, cache state, and
request/filter manifest. Aggregate application metrics cannot be substituted for backend query
observations. Current local connectivity and functional PostGIS tests do not satisfy this paired
performance contract, so the release gate remains HOLD pending controlled runs and approved SLOs.
