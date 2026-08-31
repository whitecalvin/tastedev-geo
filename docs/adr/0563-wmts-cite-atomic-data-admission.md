# ADR 0563: Make WMTS CITE data admission atomic and mandatory

## Status

Accepted locally on 2026-09-01. Official 62/62 verification remains pending.

## Context

Attempts 36 through 38 showed that WMTS product behavior and its CITE applicability fixture were
prepared independently. A manually copied or edited dimension document could reach the expensive
optimized build and only fail when the candidate started. The generic `OWS bootstrap failed`
boundary then obscured the catalog-stage cause. Exact-once execution correctly prevented retries,
but amplified each late admission failure into a new attempt.

## Decision

- Extend attempt-local data initialization with an explicit WMTS profile that always invokes the
  validated two-dimension materializer.
- Run the current Rust catalog importer against the completed attempt-local data directory before
  optimized compilation.
- Require the published `sf:PrimitiveGeoFeature` layer and exactly TIME and ELEVATION with bounded
  values and defaults.
- Write `wmts10-data-admission.pass.marker` only after copy, materialization and real catalog import
  all pass.
- Refuse optimized candidate builds without both the data-admission marker and prebuild source
  binding.
- Refuse official WMTS execution without data-admission, optimized-build and authenticated-
  preflight markers.
- Keep all tooling independent of the caller's current working directory and offline/locked.

## Verification

- Correct two-dimension data-dir copy: catalog import, published-layer binding and dimension
  cardinality PASS.
- Preserved Attempt 38 malformed fixture: catalog admission rejection PASS.
- Materializer, initializer integration, build guard and official-runner marker regressions PASS.
- OGC console runner self-test PASS.
- Catalog Clippy with warnings denied PASS.
- Catalog tests: 19 passed, 0 failed, 3 environment-dependent tests ignored; doc tests pass.

No official suite, GitHub workflow, signing, deployment or revision 4 execution was performed.
