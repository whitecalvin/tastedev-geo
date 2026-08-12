# ADR 0208: GeoPackage container version boundary

## Status

Accepted as partial core-profile compatibility.

## Context

GeoPackage requirement 2 requires both the `GPKG` application identifier and a
five-digit `user_version`. The adapter checked only `application_id`, so an unversioned
SQLite file or a future container with potentially incompatible semantics could reach
schema discovery.

## Decision

- Validate `application_id` and `user_version` together before querying core tables.
- Support five-digit versions from 10000 through 10499, representing GeoPackage
  1.0.x through 1.4.x for the current core profile.
- Reject zero, malformed/out-of-range, future 1.5+, and major-version 2 containers with
  the stable activation-time invalid-schema classification.
- Mark synthetic GeoPackage fixtures as version 1.4.0 (`10400`) rather than relying on
  SQLite's default zero header field.

## Consequences

Unknown container semantics no longer fail late or masquerade as current GeoPackage.
Tests exercise lower, intermediate, current, patch-boundary, missing, and future
versions plus cross-store and catalog-to-WFS paths. Future GeoPackage versions require
an explicit compatibility review and range update; deployment-owned containers remain
release evidence.
