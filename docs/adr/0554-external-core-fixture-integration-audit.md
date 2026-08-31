# ADR 0554: External core fixture integration audit

## Status

Accepted on 2026-08-31 as a local functional integration observation.

## Context

After the WFS 2.0.2 full-applicability result and WMTS exception-media correction, the feature
inventory retained one external vector-store observation gap. The configured environment exposes a
readable GeoServer data directory and PostGIS binding. Although `GEOPACKAGE_FIXTURE` was not
explicitly configured, the data directory contains exactly one readable GeoPackage.

The general GeoServer data directory does not contain the CITE-only `sf:AggregateGeoFeature`
publication. A WMTS integration test that requires that publication therefore stopped at fixture
admission. The preserved Attempt 31 isolated data directory does contain the publication and is
bound to its isolated PostGIS fixture.

## Decision

- Treat the missing publication in the general data directory as a fixture-selection mismatch, not
  a TasteGeo product defect.
- Use the preserved Attempt 31 data directory only for the integration test whose admission
  contract explicitly requires its CITE publication.
- Admit the single GeoPackage from the configured data directory as a read-only deployment fixture
  only after exact cardinality and regular-file checks; never print its path.
- Keep the known blocker/high product-defect count at zero based on current evidence.

## Verification

- Existing data-directory catalog import: pass.
- Read-only data-directory analysis: pass.
- Isolated migration and rollback of an existing data directory: pass.
- PostGIS discovery, streaming, Unicode parity, generated-id rollback, transactional rollback,
  deadlock classification and statement cancellation: 6/6 pass.
- Server assembly for a named PostGIS relation and composite existing-data-dir capabilities: pass.
- Structurally safe legacy WFS geometry against the configured data directory: pass.
- WMTS generic legend and tile decoding against the admitted Attempt 31 fixture: pass.
- Existing GeoPackage container validation and bounded read-only feature query: pass.

No GitHub workflow, signing, deployment, production exercise or revision 4 was executed.
