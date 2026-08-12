# ADR 0194: store error OGC classification

## Status

Accepted as partial core-profile compatibility.

## Context

WFS treated every schema lookup failure as an unknown feature type, including backend
outages. WMS treated every non-limit store error as invalid layer input. Both behaviors
could misreport an internal or cancellation failure as a client resource-name error.

## Decision

- WFS maps only `TypeNotFound` during schema lookup to `UnknownType`. Resource ceilings
  remain `ResourceLimit`; backend, cancellation, schema, and other execution failures
  remain non-locating `OperationProcessingFailed` query failures.
- WMS classifies feature/scan/raster ceilings as `ResourceLimit`, invalid feature or
  raster chunks as `InvalidFeatureData`, unknown types and unsupported/invalid queries
  as `InvalidLayerInput`, and backend/schema/cancellation/transaction failures as a new
  non-disclosing `StoreFailure`.
- `StoreFailure` serializes as `NoApplicableCode` with the fixed public message
  `WMS data service failed`. It never includes the store variant, backend message,
  identifier, or feature data.
- Preserve WMS protocol-specific HTTP 200 exception semantics and WFS HTTP 400 OWS
  exception semantics.

## Consequences

Unknown resource names remain client errors, while service outages and cancellations no
longer masquerade as `TYPENAMES` or `LayerNotDefined` failures. Unit tests cover every
classification family, and HTTP regressions inject backend errors at WFS schema and WMS
query boundaries. Reference-server outage/cancellation differential remains pending.
