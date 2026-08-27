# TasteGeo implementation status

Status date: 2026-08-27
Verified exact-main source revision: `ea329f1045ccfdb33e5d70805f09533dcaf28877`
Product: TasteGeo
License: GPL-2.0-or-later
Copyright: Copyright (c) 2026 GXSOFT Co., Ltd.

## Verified current state

- Exact-main manual release run `33069783877` completed once with all nine executable jobs passing;
  the schedule-only job was skipped by design. The retained run produced 12 artifacts covering the
  network-isolated build, runtime OCI archive and signature, CycloneDX SBOM and signature, hosted
  fuzz, two signed distributed precursor nodes and aggregate, hosted-build component, and
  license-review component.
- All 12 artifacts were downloaded once into a new isolated local area. Pinned Cosign 3.0.6 with a
  freshly materialized approved trust root independently verified all eight detached bundles.
  Repository verifiers passed for the hosted build, runtime archive, hosted fuzz, both distributed
  nodes and aggregate, hosted-build component, license component, and exact corresponding-source
  archive. The downloaded original set contained 64 regular files and no links; the sensitive-data
  scan found zero configured-value or credentialed-URI matches.
- The earlier exact-main run `33065346541` remains preserved and was not rerun. Its hosted-build
  component failed only during immediate SBOM signature verification; the unchanged downloaded
  manifest and bundle verified locally. ADR 0501 added a bounded three-attempt, fixed-delay retry
  around only the immutable Sigstore verification operation. PR #13 merged as
  `ea329f1045ccfdb33e5d70805f09533dcaf28877`; its PR and automatic main fast gates passed, and the
  subsequent exact-main manual run confirmed the corrected path.
- The release-mode security matrix now records 90 automated PASS cases and external `FUZZ-002` PASS.
  Production distributed controls `DIST-001` and an independent semantic native/FFI audit
  `FFI-001` remain HOLD; the hosted two-node precursor cannot replace either by policy.
- A seven-file, HOLD-safe production observation handoff was created outside the Rust source tree
  for this exact source and candidate image. Its manifest and all typed inputs pass strict identity,
  inventory, digest, duplicate-key, and HOLD-gate verification. No placeholder counter or
  observation has been promoted to PASS.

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
- The operator-owned release environment now contains all 12 required names and passes value-shape
  and required-path validation without disclosing values. The bounded reference GeoServer probe
  passes. Connectivity mode now requires both reference and direct PostGIS results to be PASS and
  exits 4 for FAIL or TOOL_MISSING; its decision self-test and live fail-closed assertion pass.
- PostgreSQL client discovery is available and the complete environment connectivity preflight now
  passes for both the reference GeoServer and PostGIS without disclosing either endpoint.
- The missing differential matrix entrypoint and all 17 declared runner paths are source-closed in
  the independent repository and guarded by a bounded CI self-test. DIFF-015 is fully implemented:
  one isolated candidate passed all 10 reader/administrator cases and all eight OGC capabilities
  structural comparisons against the reference. The result was replayed from clean source revision
  `310b036f30ce69a0d17549849c4b08aa58a9b35a` with an explicitly verified candidate binary digest.
  It remains component-level HOLD until the other matrix cases and final component signature pass.
- The PostGIS reference parity runner now owns an isolated authenticated candidate, bounded
  response reads, strict clean-source/digest admission, and WFS 2.0/1.0 matched-count parsing. Its
  live diagnostic compares the published fixture with exact HTTP status, base media type, and
  matched cardinality; all three dimensions pass without persisting bodies or connection material.
  The result was replayed from clean source revision
  `6de2ba74299268cba62d4283b33879482a1afc7d` with the candidate digest verified.
- DIFF-016 now has a standalone, fail-closed backend cancellation runner. It takes an ephemeral
  access-exclusive fixture lock, observes the real WFS relation waiter, aborts the client socket,
  requires waiter removal before releasing the holder, then requires a successful follow-up on both
  servers. The holder is identified by a bounded application name and forcibly terminated through a
  separate observer connection so every probe rolls back without fixture mutation. Source-closure
  and decision self-tests pass. Initial diagnostics omitted the extension's explicit probe opt-in
  header and correctly failed; source diagnosis restored that contract. The corrected live diagnostic
  observes lock wait, disconnect cancellation, and follow-up recovery on both reference and candidate
  with exact early-result classification. The result was replayed from clean source revision
  `9ea7fc4d8db9172182ec52e6e6bcb5f5da76d10e` with an explicitly verified candidate binary digest;
  all six observations and all three early-result fields match across four requests.
- DIFF-001 now has a standalone 13-request WFS success runner using a shared secret-safe runner
  foundation. It covers versioned DescribeFeatureType, GeoJSON, default/projected/filtered GML,
  WFS 1.0/1.1 GML, and versioned hits. The live diagnostic passes exact status, base media type, and
  semantic body comparison for all 13 requests. Comparator diagnostics found that the only schema
  difference was the deployment context before the identical `/schemas/...` import path; the XML
  comparator now normalizes that base only and retains a regression rejecting changed schema files.
  The 13-request result was replayed from clean source revision
  `6967fd51e9d88f186e06803a9f39b510614681e4` with candidate binary digest admission enabled; all
  39 status/media/body dimensions pass.
- DIFF-005 now has a standalone six-request WFS error-boundary runner covering unknown types,
  zero count, negative start index, unsupported output format, and malformed Unicode CQL. Its live
  diagnostic passes exact status, base media type, and OGC exception semantics for all six requests.
  Clean source revision `b81d7926a0ecb9a00f02e0969e1dde02072a63af` with candidate binary digest
  admission repeats all 18 detailed dimensions successfully.
- DIFF-009 now has a standalone two-request WFS stored-query lock runner. It reads one bounded
  fixture identifier with the reference reader identity, creates a uniquely named probe-owned lock
  schema, and compares administrator KVP GET and XML POST rejection semantics. The live diagnostic
  passes the required 400 `ExceptionReport` / `InvalidParameterValue` / `STOREDQUERY_ID` contract,
  absence of a lock identifier, exact base media type, and semantic exception comparison for both
  requests. The temporary schema is validated before creation and deletion and is removed after the
  candidate stops; no shared fixture row is changed. Clean source revision
  `f43bedc2a7731666a3a3a315a5f9b04f575da889` repeats the 2/2 result with candidate binary digest
  admission enabled.
- DIFF-013 now has a standalone four-scenario WFS slow-reader recovery runner. Both reference and
  candidate return HTTP 200, `application/json`, and a first body byte in all four scenarios before
  the runner pauses and disposes each unfinished HTTP/1.1 transfer. Both unchanged HTTP clients then
  accept a successful GetCapabilities follow-up. The live diagnostic passes all 24 stream dimensions
  and both recovery observations without claiming backend cancellation timing. Clean source revision
  `3db8f4d6b5bc6ce6801ad6f0c37c298344411edb` repeats the 4/4 result with candidate binary digest
  admission enabled.
- DIFF-004, DIFF-006, DIFF-011, and DIFF-012 now use standalone live WMS image runners. They compare
  one exact BLANK exception image, two raster GetMap images, one ColorMap legend, and one RGB legend
  against the current authenticated reference. All five requests pass expected status, PNG media
  type, exact media parity, decoding, and their fixed pixel/MAE/SSIM policies. The shared helper
  bounds and deletes temporary bodies, and fixed failure propagation prevents PowerShell output from
  being mistaken for an exit code. Clean source revision
  `9ef659747aca7db7e9b9d32b7e316d41d88abf74` repeats all 5/5 requests with candidate binary digest
  admission enabled.
- DIFF-002, DIFF-003, DIFF-014, and DIFF-017 now use standalone live coverage/tile runners. Six WCS
  GeoTIFF variants pass status, media, structural metadata, and `1e-9` numeric comparison. Two WMTS
  KVP tiles and two REST tiles pass the fixed PNG image policy. The matrix-level 25 request passes
  exact HTTP 400, preserved `text/xml` media semantics, and OGC exception comparison. The prior
  reference WCS HTTP 500 did not recur in any of the six current requests. Clean source revision
  `b7a260e320fb95f2d7bfe32078d68d27d75081e5` repeats all 11/11 requests with candidate binary digest
  admission enabled.
- DIFF-007, DIFF-008, and DIFF-010 now use standalone bounded live runners. Cross-service errors
  pass 9/9 exact status, media, and OGC exception semantics; anonymous WMS/WFS/WMTS/WCS reads plus
  the denied REST request pass 5/5 exact authorization decisions; resource boundaries pass 7/7,
  including GeoServer-compatible ignored negative WFS paging values compared as normal XML.
  Clean source revision `435e07ff5e7f71ba6ee00dbb6caa47095eba055b` repeats all 21/21 requests with candidate binary
  digest admission enabled and no Authorization header on anonymous observations.
- The differential-component independent signer is merged as a manual-only, protected GitHub
  workflow. Its signing-input validator requires the exact fixed seven-file package, approved report
  digest, source revision, candidate image digest, current release-component policy, five unique
  PASS checks, and exact artifact digest bindings. The protected workflow produced a signature for
  the earlier exact source, and its bundle passed independent cryptographic verification. Because
  the common final acceptance binding does not yet exist and exact-main has advanced, that result is
  preserved evidence but is not a current final component fragment.

## HOLD state

- The required project control files `AGENTS.md`, `PROJECT_GOALS.md`,
  `MASTER_IMPLEMENTATION_PROMPT.md`, and `CODEX_PROMPTS.md` are absent from the current source,
  repository history, and inspected workspace. They were not reconstructed from assumptions.
- The operator-owned environment file is outside the repository. Its 12 required assignments are
  present and structurally valid; their values are neither tracked nor recorded here.
- Every declared compatibility case has a standalone live runner and has passed its clean
  source/digest-bound replay. Clean source revision
  `e8b8d5853c92d852b21dee497f4dbb1c2dbd51f8` also passes one aggregate orchestration with 17/17
  cases, 76/76 requests, and zero pending cases. Signed, environment-identity-bound differential
  component evidence remains HOLD and is not implied by the unsigned local aggregate result.
- The independently signed differential package predates current exact-main. It must be regenerated
  only if the final differential component requires current exact-main source/image identity; it
  cannot be rebound by editing its manifest or structured result.
- External OGC CITE evidence remains `not_verified`; the checked-in manifest is a template and not
  release evidence.
- Security cases `DIST-001` and `FFI-001` remain pending. `FUZZ-002` is resolved by the signed
  exact-main hosted campaign and independent verification.
- Official OGC CITE, production OCI runtime, production rollout/automatic rollback,
  migration/backup/restore, production distributed controls, and independent FFI audit reports are
  not yet complete for the exact-main candidate. Consequently the common acceptance binding and all
  nine final signed component fragments cannot yet be created.
- The revision 4 scheduled task is not running and has no next run. Its preserved checkpoint records
  17,880 of 86,400 seconds, zero reference errors, zero candidate errors, preserved readiness and
  source binding, but a failed host-memory requirement. It is incomplete, has no summary, and has
  `release_evidence=false`.
- No current-source common acceptance binding, immutable final artifact bundle, or final acceptance
  report is proven. Revision 4 has not been restarted.
- This tooling-only increment does not change an advertised OGC capability or compatibility case.

## Completion statement

The project is not complete. No blocker/high item is waived, and no missing external observation is
represented as PASS.
