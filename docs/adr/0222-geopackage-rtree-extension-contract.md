# ADR 0222: GeoPackage RTree extension contract

## Status

Accepted.

## Context

The common extension mechanism accepted a `gpkg_rtree_index` row without validating that it
targeted a geometry column or that the declared virtual table and maintenance triggers existed.
GeoPackage 1.4 Requirements 75–77 define those objects. The project also accepts GeoPackage
1.0.x–1.4.x containers, whose normative trigger templates changed in 1.2.1 and 1.4.0.

## Decision

- Treat an RTree declaration as column-specific: require non-null table and column values, exact
  `write-only` scope, and a case-insensitive match to one `gpkg_geometry_columns` row.
- For every geometry column, reject an exact standard `rtree_<table>_<geometry>` object unless one
  matching `gpkg_rtree_index` row registers it. An unrelated custom object name is not inferred to
  be this registered extension.
- Resolve the feature table's single `INTEGER` rowid-alias key and require the exact
  `rtree_<table>_<geometry>` SQLite virtual-table shape with `id`, `minx`, `maxx`, `miny`, and
  `maxy` arguments.
- Compare normalized SQLite schema SQL for every required insert, update, and delete trigger.
  Normalization permits identifier quoting, SQL keyword case, and whitespace differences but not
  changed operations, predicates, targets, or function calls.
- Accept the current seven-trigger suite for any supported container. For containers through
  1.3.1, also accept the corrected legacy `update1`/`update3` suite; only versions through 1.2.0
  may use the original `UPDATE OF <geometry>` update3 template. A 1.4 container may not rely on a
  deprecated suite.
- Keep decoded geometry as the authoritative BBOX result. A registered standard-name RTree becomes
  an exclusion hint only after a bounded full validation of at most 100,000 feature/index rows and
  256 MiB of aggregate geometry payload. Every non-null, non-empty decoded geometry must have the
  same feature ID in the RTree and bounds that conservatively enclose its actual envelope; null or
  empty geometry must have no row, and orphan RTree IDs are forbidden.
- Apply a validated hint only to the request BBOX or a positive BBOX that is a necessary conjunct
  of the filter AST. Never derive a hint through `OR` or `NOT`, and still decode every candidate
  geometry for the authoritative predicate. Missing, incomplete, stale, malformed, orphaned, or
  over-limit index data disables the hint and falls back to the existing bounded decoded-geometry
  scan instead of producing a successful false negative.

## Verification

- A declared 1.4 virtual table and seven-trigger suite is accepted, as is a corrected 1.3.1
  legacy suite and the original 1.2.0 suite.
- The original update3 is rejected beginning with 1.2.1, and the legacy suite is rejected for a
  1.4 container.
- Missing registration; null, non-geometry, or wrong-scope declarations; a missing trigger; a
  same-named no-op trigger; and an ordinary table masquerading as the RTree virtual table are
  rejected.
- An unrelated custom-named SQLite RTree is accepted as an application object but never becomes a
  query hint. If the standard extension is declared for the same geometry column, that custom
  object cannot substitute for the required standard-name virtual table and trigger suite.
- A complete 32-row index permits a last-row BBOX result under a one-candidate scan ceiling. A
  missing row, stale restrictive bounds, and an orphan row each disable the hint; the missing-row
  case reaches the authoritative scan ceiling rather than returning an incomplete success.
- The same last-row BBOX nested under `AND` uses the hint, while an equivalent BBOX under `OR` does
  not and reaches the one-feature authoritative scan ceiling.
- GeoPackage tests pass 54 cases with one deployment fixture ignored; Shapefile semantics and the
  catalog-to-WFS GeoPackage vertical remain green; related Clippy runs pass with warnings denied.

## Consequences

A standard-named RTree can no longer publish a feature schema without registration or with a
drifted structural maintenance contract. Correct bounded indexes reduce the candidate scan without
weakening decoded-geometry semantics; untrusted index contents degrade safely to the bounded scan.
Nonstandard custom indexes remain deliberately outside the standard optimization contract.
Deployment-owned fixtures and live reference differentials remain separate work.
