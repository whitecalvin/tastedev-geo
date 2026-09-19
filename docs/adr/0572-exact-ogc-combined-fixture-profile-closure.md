# ADR 0572: Close the exact OGC combined fixture profile

## Status

Accepted locally after exact-v0.1.3 OGC Attempt 41 stopped at catalog admission.

## Context

Attempt 41 started exactly once from a zero-state boundary and used the clean qualification Git
object `68ff6c82bacdd606cff5f2cbe709ada70d2e57f8`. Runtime initialization and the two-dimension WMTS
materialization passed. The production catalog importer then rejected the fixture before PostGIS,
authenticated preflight or any official suite started.

The selected 227-file combined source contains the WCS coverage and baseline GeoServer material but
does not publish the CITE `sf` PostGIS datastore or `sf:PrimitiveGeoFeature`. Consequently the WMTS
dimension manifest referenced a layer that did not exist in the imported catalog.

## Decision

- Keep Attempt 41 immutable and non-resumable.
- Store a secret-free nine-file `sf` PostGIS publication profile under the tracked test fixtures.
- Materialize that profile only into a fresh attempt-local copy and reject a pre-existing `sf`
  datastore destination.
- Bind the source and copied profile by a deterministic aggregate SHA-256 record before catalog
  admission.
- Require the exact seven-suite orchestrator to supply this profile explicitly.
- Preserve the existing fixed suite cardinalities and do not weaken applicability.

## Verification

- PowerShell parser and exact orchestrator/profile contracts: PASS.
- Profile inventory: 9 files, no linked or unbounded files, sensitive-pattern matches 0.
- A separate diagnostic copy of the 227-file combined source plus the generated WMTS dimensions and
  tracked `sf` profile passes the real Rust catalog importer, published-layer check and exact
  two-dimension check.
- Attempt 41 official suite invocation count remains zero and no automatic retry occurred.

The next official execution boundary is a separately authorized zero-state Attempt 42.
