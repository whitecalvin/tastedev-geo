# ADR 0254: standard GetFeatureById XML POST shares the fixed-query planner

## Context

The WFS 2.0 reference contract accepts `GetFeature` XML containing one `StoredQuery` whose `id` is
the standard `GetFeatureById` identifier and one `Parameter name="id"`. The parameter name is
case-insensitive in the reference regression. The Rust read XML parser previously accepted only one
ad-hoc `Query`, while the KVP fixed-query path was already bounded and validated.

## Decision

Extend the common bounded read XML parser with exactly one `StoredQuery` selection for GetFeature.
Require one `id` attribute and one non-empty `Parameter` named `ID` case-insensitively. Convert them
to `STOREDQUERY_ID` and `ID` in the shared request context, then reuse the KVP planner, authorization
binding, ResourceId lowering, output limits, bare GML serializer and NotFound behavior.

An ad-hoc `Query` and `StoredQuery` are mutually exclusive. Missing, repeated or unknown parameters,
multiple stored queries, unknown children, entity/reference hazards, excessive depth/text/body, and
nonstandard stored-query identifiers fail closed before datastore execution.

## Consequences

Unit tests cover the source-compatible lowercase parameter and malformed/missing/duplicate cases.
An authenticated HTTP XML POST returns the exact requested bare GML feature. Arbitrary/custom stored
queries, multi-query XML grouping and live reference differential evidence remain pending.
