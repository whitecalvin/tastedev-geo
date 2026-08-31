# ADR 0555: Core functional profile completion

## Status

Accepted on 2026-08-31 for the `core-required-functional` profile. Release acceptance remains
separate and incomplete.

## Context

The active goal prioritizes product correctness and removal of actual blocker/high defects over
signing, deployment and release evidence. WFS 2.0.2 Attempt 31 passed its full-applicability suite,
and the subsequent WMTS DIFF-014 media mismatch was reproduced, regression-tested and corrected.

The final functional audit exercised the configured data directory, PostGIS, an existing
GeoPackage, real Shapefile fixtures, legacy geometry and admitted WMTS rendering. The complete
local differential contract and automated security matrix were then evaluated without weakening
cardinality or applicability.

## Decision

- Mark the core-required functional profile complete.
- Keep the broader community/extension vocabulary and full GeoServer REST vocabulary outside this
  first core profile; REST remains an explicitly documented core subset.
- Record zero known blocker/high product defects and zero unresolved functional observations.
- Do not interpret this decision as release acceptance or production readiness.

## Evidence

- WFS 2.0.2: 183 total / 183 pass / 0 fail / 0 skip with source/binary/harness binding.
- Differential compatibility: 17/17 cases, 76/76 requests, pending 0.
- Automated security: 91/91 pass; hosted fuzz, distributed validation and independent FFI audit
  remain deferred release gates.
- Workspace formatting, all-target/all-feature Clippy with warnings denied, all-feature tests and
  documentation tests pass.
- Existing data-dir import/analysis/migration/rollback, six PostGIS integrations, existing
  GeoPackage read-only validation, real Shapefile, legacy WFS geometry and admitted WMTS rendering
  pass.
- `docs/core-functional-verification.json` is the machine-readable summary.

The initial aggregate differential invocation stopped at DIFF-001 due to a transient orchestration
failure. A standalone DIFF-001 execution immediately proved all 13 requests exact; without
repeating it, DIFF-002 through DIFF-017 then passed in order, yielding the fixed aggregate 17 cases
and 76 requests. This is classified as an execution-environment transient, not a product defect.

GitHub workflows, signing, hosted release workflows, deployment, production validation and
revision 4 were not executed.
