# ADR 0187: evidence-backed REST controller classification

## Status

Accepted for inventory accuracy.

## Context

The feature inventory deliberately left automatically discovered Java REST controller
rows at `analyzed/partial`. Subsequent implementation added controller-specific routes,
bounded JSON/XML contracts, graph validation, security, and atomic publication, but
several discovery rows were never advanced. This understated verified coverage while
unimplemented upload, external-store, and security-management controllers correctly
remained only analyzed.

## Decision

Advance only concrete controllers with direct vertical evidence:

- About version/manifest and module status;
- workspace, namespace, datastore, feature type, layer, layer group, and style;
- coverage store and coverage.

The evidence requires controller-specific success, invalid input, authorization,
reference-graph or confinement behavior, and atomic runtime publication tests. Keep
abstract controllers, file-upload controllers, structured coverage, external WMS/WMTS
catalog controllers, and security-management controllers unchanged until equivalent
evidence exists.

## Consequences

Inventory status now reflects the existing tested implementation without interpreting
discovery as completion. Every advanced controller remains `partial` because broader
metadata/format behavior and authenticated reference differential evidence are still
pending.

