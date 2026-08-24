# ADR 0473: Single-candidate seven-suite OGC CITE pass

## Status

Accepted as local unsigned qualification evidence on 2026-08-24.

## Context

Earlier official-suite checkpoints used different candidate builds or data directories and therefore
could not prove cross-service compatibility for one immutable binary. The first ordered candidate-set
runs exposed four bounded interoperability defects: legacy WFS CITE styles and EPSG:32615 rendering,
degenerate WMS point bounds, missing OWS service-provider metadata, and WFS 2.0 GML intrinsic property
binding. WMTS additionally treated schema-valid nullable geometries as corrupt render input. The WFS
CITE data directory contained no raster coverage, while the already-qualified WCS fixture contained no
WFS CITE vector catalog, so neither environment alone could execute all seven suites.

## Decision

- Keep every failed candidate-set directory as non-resumable diagnostic evidence and never splice its
  successful reports into a later run.
- Publish a minimal schema-complete `ServiceProvider` when operator contact metadata is absent. Do not
  invent personal contact fields.
- Bind GML 3.2 intrinsic properties only when the imported public schema actually materializes them.
  Preserve the optional-`gml:name` shortcut only for schemas that do not materialize that property.
- Skip a null geometry during rendering only when its declared geometry attribute is nullable. Missing,
  mistyped, or non-nullable geometry remains a fail-closed feature-data error.
- Build a new isolated combined fixture by copying the frozen WFS CITE data directory and adding only
  the qualified coverage stores, raster payloads, workspace metadata, and non-conflicting styles from
  the WCS fixture. The two source data directories remain unchanged.
- Execute the exact ordered seven-suite runner against one regular release binary bound to clean source
  commit `8eacea7e3ba0f16f1bafc719fd8b839a4aec08ae`.

## Evidence and consequences

The combined catalog boots with four workspaces, two vector stores, five raster stores, nineteen
resources and zero catalog/store issues. The single-candidate run passes all seven pinned suites:

- WMS 1.1: 88/88; WMS 1.3: 222/222.
- WFS 1.0: 290/290; WFS 1.1: 99/99.
- WFS 2.0: 290 applicable passes, 522 official optional-profile skips, zero failures.
- WMTS 1.0: 45 applicable passes, 17 official optional-profile skips, zero failures.
- WCS 1.0: 80/80.

Every suite has zero direct and inherited failures. The candidate-set manifest binds seven reports to
the same source commit, candidate binary digest, source-preparation manifest, execution policy and suite
policy, while never materializing the environment file. Rust formatting, warnings-as-errors Clippy,
workspace tests, documentation tests, and the isolated PostGIS/data-directory integration passed for
the implementation increments.

This is local unsigned evidence and the manifest therefore remains `release_eligible=false`. A verified
runner attestation, signed OGC component, immutable artifact bundle, production distributed/OCI/rollout/
migration evidence, independent native/FFI audit and final acceptance remain separate release gates.
The operator-manual revision 4 endurance run was not started.
