# ADR 0334: Shapefile Z/topology and GeoPackage database import

## Status

Accepted for the read-only core file-store profile.

## Context

The configured data directory imported 22 resources but activated only nine. Non-disclosing staged
diagnostics showed two Shapefile stores failed while building their spatial index and one GeoPackage
store fell back to its metadata directory because GeoServer stored the file URI under the
`database` connection parameter rather than `url`.

## Decision

- Preserve standard Shapefile NullShape records as null geometry and omit them from the RTree index.
- Read PointZ, MultiPointZ, PolyLineZ, and PolygonZ into the existing bounded Z coordinate model when
  every measure is the Shapefile no-data sentinel. Continue rejecting M-bearing shapes and
  Multipatch.
- Separate bounded finite structural validation from OGC topology validation. Shapefile source
  records retain structurally valid self-intersections or ring relationships rather than making a
  complete store unavailable; parser and generated-geometry validation remains topology-strict.
- For GeoPackage stores only, accept the allowlisted `database` parameter when `url` is absent and
  apply the same canonical below-data-directory file confinement and extension allowlist.
- Emit only fixed stage/kind/count diagnostics. Never expose store, resource, file, or connection
  identities.

## Verification

Focused geometry, Shapefile, catalog, and server tests pass with warnings denied. The configured
read-only catalog progresses from 8 imported stores and 22 resources/layers with 5 active stores
and 9 resources/layers to all 8 stores and all 22 resources/layers active, with no store assembly
issues. Raster remains 3/3 and vector progresses from 2/5 to 5/5.

## Consequences

The configured file-backed catalog is fully active without modifying source data. Strict generated
geometry topology validation remains available, while source Shapefile topology is preserved for
read compatibility. M, Multipatch, mutation, and broader Shapefile type semantics remain partial.
Full Capabilities body parity is unchanged because the remaining differences are service metadata
and operation/constraint structure rather than catalog activation.
