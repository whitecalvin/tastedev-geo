# TasteGeo implementation status

Status date: 2026-08-25
Source revision: `c3d88ef78a0765e41436061f584eb4ec90f5fa1e`
Product: TasteGeo
License: GPL-2.0-or-later
Copyright: Copyright (c) 2026 GXSOFT Co., Ltd.

## Verified current state

- The automatic `main` fast gate passed for the exact source revision, including format, all-feature
  clippy with warnings denied, workspace tests, doc tests, the internal OGC matrix, independent signer
  policy, and release runbook source closure.
- The manual-only OGC CITE independent signer is present on `main`, pinned to Cosign 3.0.6, restricted
  to the `main` environment, and has never been dispatched.
- The release component policy declares nine components.
- The known-differences policy has zero pending entries and two resolved entries.
- No GitHub workflow, endurance process, OGC CITE process, or matching container was active during the
  audit.
- PR #9's bounded fast gate passed for the readiness rebaseline. The PR remains open and Draft; no
  merge, manual release, signer, or revision-4 workflow was triggered.
- A secret-safe release environment preflight now covers the differential, independent OGC verifier,
  and component verifier profiles. Its policy self-test passes locally and is wired into the bounded
  fast job. PostGIS credentials are conveyed only through the child `psql` environment, never a
  command-line argument or parent-process mutation. The probe is forcibly terminated after 15 seconds.
- The canonical core feature inventory contains 17 feature groups, owns all 28 workspace crates
  exactly once, and links all 17 differential compatibility cases. Every release state remains HOLD;
  the inventory proves source coverage, not external conformance or release completion.
- `docs/release.env.example` now provides the exact 12-name release input set with every value blank.
  Its CI policy rejects populated, malformed, missing, or duplicate assignments; it is preparation
  material only and does not satisfy the currently missing environment inputs.
- The differential environment identity producer now uses the same process/user/machine lookup
  scopes as the release preflight and reads only a bounded regular environment file. Duplicate
  assignments fail by variable name before any reference request; its no-disclosure self-test and
  direct fast-job policy gate pass locally.
- Both the preflight and identity producer reject reference base URLs containing embedded user
  information, queries, or fragments. The producer also validates bounded target-version and reader
  authorization formats before opening its HTTP client; invalid inputs are reported by name only.

## HOLD state

- The required project control files `AGENTS.md`, `PROJECT_GOALS.md`,
  `MASTER_IMPLEMENTATION_PROMPT.md`, and `CODEX_PROMPTS.md` are absent from the current source,
  repository history, and inspected workspace. They were not reconstructed from assumptions.
- No `.env` file was present in the inspected project/workspace locations. The environment preflight
  confirmed that `GEOSERVER_DATA_DIR` was available and accessible, but the following required names
  were missing:
  `TARGET_VERSION`, `REFERENCE_URL`, `REFERENCE_READER_AUTHORIZATION`,
  `REFERENCE_ADMIN_AUTHORIZATION`, `POSTGIS_URL`, `TASTEGEO_DIFF_READER_TOKEN`,
  `TASTEGEO_DIFF_ADMIN_TOKEN`, `TASTEGEO_OGC_CITE_CERTIFICATE_IDENTITY`,
  `TASTEGEO_OGC_CITE_OIDC_ISSUER`, `TASTEGEO_COMPONENT_CERTIFICATE_IDENTITY`, and
  `TASTEGEO_COMPONENT_OIDC_ISSUER`.
- Reference GeoServer and PostGIS connectivity were not run because their required settings were
  absent. This is missing evidence, not a failed or passed connection test.
- External OGC CITE evidence remains `not_verified`; the checked-in manifest is a template and not
  release evidence.
- Security cases `FUZZ-002`, `DIST-001`, and `FFI-001` remain pending.
- The revision 4 scheduled task is not running and has no next run. Its preserved checkpoint records
  17,880 of 86,400 seconds, zero reference errors, zero candidate errors, preserved readiness and
  source binding, but a failed host-memory requirement. It is incomplete, has no summary, and has
  `release_evidence=false`.
- No current-source immutable final artifact bundle or final acceptance report is proven.
- This tooling-only increment does not change an advertised OGC capability or compatibility case.

## Completion statement

The project is not complete. No blocker/high item is waived, and no missing external observation is
represented as PASS.
