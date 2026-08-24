# ADR 0452: Preserve bounded geometry structure across render simplification

## Status

Accepted.

## Context

The official WMS 1.3 candidate reached a real PostGIS `topp:states` request whose input geometry was valid, but deterministic Ramer-Douglas-Peucker simplification produced invalid polygon topology. A later real `tiger:poly_landmarks` request contained a structurally safe polygon whose source topology was already invalid. Treating either case as a fatal service exception prevented the complete map response even though bounded read-only rendering could safely proceed.

## Decision

- Keep invalid tolerance, coordinate limits, work limits, non-finite coordinates, malformed rings and unsafe geometry structure fail-closed.
- Distinguish strict topology validation from bounded structural validation. Data mutation and strict datastore contracts retain topology validation; the read-only WMS render path may accept structurally safe source geometry.
- Validate every simplified result before rasterization. If a strictly valid source would become topologically invalid, retain the original geometry. If the source topology was already invalid, accept only a structurally valid simplified result or the structurally valid original.
- Preserve deterministic command ordering and all existing render/raster resource limits.

## Consequences

The renderer does not trade a valid topology for a smaller coordinate set, but it can display bounded legacy data without implying that the source geometry is topologically valid. Real data_dir Shapefile, PostGIS styled-vector, tiger-ny group and raster GetMap integration pass. Synthetic valid-with-hole and invalid-bowtie regressions cover both contracts. Large or malformed inputs still fail at the existing coordinate and work ceilings.
