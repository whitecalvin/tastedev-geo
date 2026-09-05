# TasteGeo Implementation Plan

## 2026-08-28 native-first release profile rebaseline

- Active first-release profile: `native-windows-v1`.
- Required platform: Windows x86_64 native release binary and Windows Service qualification.
- Preview platforms: Linux x86_64, macOS Intel, and macOS Apple Silicon until actual-OS evidence
  exists. Documentation and static validation do not promote them.
- Deferred deployment profiles: production OCI, Kubernetes multi-zone `DIST-001`, Kubernetes
  network partition, Kubernetes canary, and Kubernetes automatic rollback. Preserve every existing
  OCI/Kubernetes artifact with its original source binding; `DEFERRED` is neither PASS nor FAIL.
- Continue in dependency order: scope contract -> native path/runtime contract -> Windows package and
  service lifecycle -> Linux/macOS packaging preparation -> functional/security/supply-chain
  regression -> native shadow/canary/rollback and migration/recovery -> final freeze -> separately
  authorized zero-state revision 4 -> final acceptance.
- Native rollout and recovery remain required even though the Kubernetes-specific implementation is
  deferred. Independent native/FFI semantic audit also remains required.
- GitHub push, PR mutation, paid/manual workflow, external signature, and revision 4 remain separately
  authorized actions.
- Native foundation increment: require absolute canonical data roots, add bounded schema-1 JSON
  runtime configuration with environment override, exercise configuration-only startup from an
  unrelated working directory, and provide guarded Windows Service/systemd/launchd assets. Keep
  Windows Service lifecycle HOLD until an administrator-authorized isolated service run exists.
- Native supply-chain increment: after the implementation is committed and the tracked source is
  clean, use the exact-commit archive package writer to create the Windows candidate, inventory,
  CycloneDX SBOM, and source/binary manifest. Keep it release-ineligible until independent signature
  verification and actual Windows Service qualification bind the same package bytes.
- Native verification increment: retain the verified `8306c7ba3bb6` package and local recovery/fuzz
  outputs as non-release rehearsals. Next close only gates that can share this exact candidate identity:
  administrator-run service ACL/lifecycle, independent artifact signature, external FFI audit, and a
  native traffic-controller rollback plus migration/backup/restore observation. Do not start revision 4
  while any of these remain HOLD.
- Final acceptance increment: use the native-only schema from ADR 0505 for the Windows first release;
  never place a PE/package digest into the historical `candidate_image_digest` field. Keep the native
  template HOLD-safe until every ordered evidence digest, independent signature, immutable bundle,
  blocker/high count, and revision 4 result is final.

- 2026-08-25 post-verification closure audit PASS: exact-main manual cardinality
  remains 1, run result is success with nine successful and one intentionally
  skipped job, active Actions and revision-4 workers are zero, twelve artifacts
  remain unexpired, and the isolated 64-file download matches its immutable
  digest manifest with mismatch 0. Feature inventory/matrix generation is
  byte-stable across two runs at 221 features, core unanalyzed 0 and
  unclassified 0.

- 2026-08-25 exact-main manual release and isolated independent verification
  PASS for `dbf5170`. Workflow `32817722280` was dispatched exactly once and
  all nine executable jobs succeeded while scheduled-security skipped. Twelve
  expected, unexpired artifacts (68.38 MiB compressed) were downloaded exactly
  once into a new run-bound root, yielding 64 regular files and no links.
  Repository verifiers passed the network-none build, runtime OCI archive,
  hosted fuzz and 28 CycloneDX documents. Pinned Cosign 3.0.6 directly verified
  six detached subject manifests plus two component reports, binding 37 signed
  subjects. Hosted-build and license-review component reports reproduced
  byte-for-byte; two node signatures and the two-file distributed aggregate
  also reproduced byte-for-byte. The exact-main corresponding-source archive
  reproduced 803 entry names, lengths and content digests with zero mismatch;
  only platform ZIP wrapper bytes differ. The standalone server matches hosted
  build evidence, and all 64 downloaded files have configured-sensitive and
  credentialed-connection matches 0. This closes current hosted artifact and
  signed hosted-component evidence, but production DIST/FFI, rollout/recovery,
  the remaining seven components, final immutable bundle and revision 4 remain
  HOLD.

- 2026-08-25 exact-main manual-release authorization boundary has recurred for
  three consecutive resumed goal turns. Main remains exact `dbf5170` with one
  successful automatic run and zero manual runs; active Actions, revision-4
  processes and running revision-4 tasks are zero. Source-tree, release-policy,
  artifact capacity, pinned Cosign and independent verifier preflights are all
  complete, so another local repetition would not create the required hosted
  evidence. Goal execution is blocked on explicit one-dispatch authority.

- 2026-08-25 independent artifact-verification host preflight PASS. The local
  `cosign` resolves to pinned 3.0.6; all seven required signature, component,
  distributed, fuzz, runtime and network verifier scripts are present. The
  isolated target parent passed a create-new, durable one-byte write and exact
  non-recursive cleanup, with no pre-existing future exact-main/manual download
  root. About 511.8 GiB is free versus an estimated 67.5 MiB download, providing
  ample bounded staging capacity. This prepares but does not create or verify
  the future artifact set. Manual workflow dispatch, artifact download and
  revision 4 remain unexecuted pending separate authority.

- 2026-08-25 exact-main manual-release read-only preflight PASS without
  dispatch. Merge commit `dbf5170` and PR head `4bbb2ea` have the same Git tree
  `e9aec9b`, so the completed branch-head release-policy/self-tests apply to
  identical source bytes while exact source identity will still be rebound by
  a future hosted run. Exact-main has one automatic run and zero manual runs;
  active Actions, revision-4 processes and running revision-4 tasks are zero.
  Eleven required runbook/verifier/policy files are present. The workflow has
  11 upload steps that expand to 12 retained artifacts through the two-node
  matrix, all with 30-day retention. Five recent successful manual runs each
  retained 12 artifacts at about 67.4–67.5 MiB; the repository currently holds
  222 unexpired artifacts at about 1,254.5 MiB. Treat the next run as an
  estimated additional 67.5 MiB and separately authorize it; no artifact was
  deleted or generated by this audit.

- 2026-08-25 PR #7 exact-main merge fast gate PASS. One Ready transition and
  one merge-commit operation produced two-parent exact-main `dbf5170` from
  base `aefdd5f` and head `4bbb2ea`. The only exact-SHA automatic push run
  `32815563618` completed successfully in 8m5s: fmt, all-target/all-feature
  Clippy with warnings denied, workspace all-feature unit/documentation tests,
  internal OGC profile matrix and the 34-reference runbook closure all passed.
  One fast job succeeded and eight release-only jobs skipped. Exact-main manual
  runs, active Actions and revision-4 workers are zero. The next dependency is
  a separately approved exact-main manual release; do not infer that authority
  or revision-4 authority from this merge.

- 2026-08-25 authorization boundary reached for three consecutive goal turns.
  PR #7 remains exact-head `4bbb2ea`, Draft/Open, CLEAN and MERGEABLE with no
  failed or active check and a clean publication worktree. Environment/live
  differential/PostGIS, fast gate, release-policy self-tests, automated
  security and local sanitizer fuzz are already PASS, so repeating them would
  add no missing release evidence. The next dependency is an explicit PR #7
  Ready/merge authorization. Manual exact-main release and revision 4 remain
  later, separately authorized transitions.

- 2026-08-25 PR #7 exact-head local release preflight PASS without dispatch.
  CI-cost, container/source, hosted build-trace, network-build evidence,
  runtime-archive intake, hosted-build component, two-node distributed
  evidence, hosted-fuzz evidence and external-security fail-closed contracts
  all pass their policy/self-tests. The complete automated security matrix is
  90/90 PASS while external PASS remains 0 and pending remains 3, so the
  aggregate correctly stays HOLD. A bounded sanitizer campaign also passed all
  three local parser/decoder targets. This reduces hosted-dispatch risk but
  creates no hosted artifact, signature or production observation. PR Ready,
  merge and later exact-main manual release still require separate authority.

- 2026-08-25 PR #7 read-only merge preflight PASS: the Draft/Open PR remains
  cleanly mergeable from base `aefdd5f` to head `4bbb2ea`, with four commits,
  23 files, no binary-like file, no forbidden runtime/artifact path, one
  successful required fast check, zero failed/active checks and no additional
  workflow execution. This audit grants no merge authority. The next remote
  dependency is an explicit Ready/merge decision; exact-main manual release is
  a later independent decision, and revision 4 remains operator-manual.

- 2026-08-25 post-publication local regression PASS: the environment-inclusive
  Phase 0 gate passed with all ten required variable names present, distinct
  reader/admin identities, readable paths, writable Rust root, reachable
  reference/PostGIS, 13 contracts, 15 fixtures, the isolated PostGIS rehearsal,
  workspace unit tests and documentation tests. The generated compatibility
  inventory is deterministic across two executions at 221 features with core
  unanalyzed 0 and unclassified 0. One fresh live differential execution passed
  all 17 cases and 76 requests with pending 0, including both-side lock wait,
  disconnect cancellation and follow-up recovery. The separate reference-backed
  PostGIS comparison passed exact status/media/matched count for its one feature
  type, and cleanup left zero Candidate processes. These are local observations,
  not signed exact-PR-head release components; hosted/production gates and
  revision 4 remain HOLD.

- 2026-08-25 PR #7 publication fast gate PASS: branch
  `codex/local-shadow-canary-rehearsal` was pushed exactly once at
  `4bbb2ea7cccf827dff59d7277cbcdadb74f8e2ea`, draft PR #7 was created against
  `main`, and its only pull-request workflow run `32810969471` completed
  successfully. The bounded `test` job passed fmt, full target/feature Clippy
  with warnings denied, workspace all-feature unit/documentation tests, the
  internal OGC profile matrix and all 34 release-runbook source references;
  all release-only jobs were skipped. The PR remains Draft/Open and cleanly
  mergeable. No merge, manual release workflow, exact-main signing, container,
  Candidate process or revision-4 endurance run was performed. The next remote
  transition still requires separate explicit merge authority; until then,
  continue only read-only or local release-gate work.

- 2026-08-25 publication fast-gate closure PASS locally: commit `4bbb2ea`
  connects the derived 34-reference runbook policy directly to the existing
  PR `test` job. The failure-first CI-cost policy and mutation self-test reject
  removal or substitution of that step while preserving one 20-minute bounded
  job and keeping OCI, signing, fuzz and distributed jobs manual/scheduled.
  The complete fast command sequence passes locally: fmt, full target/feature
  Clippy, workspace all-feature unit/doc tests, internal OGC matrix and source
  closure. The complete local stack now ends at `4bbb2ea`; the next dependency
  is one explicitly approved push/draft PR and one hosted fast run. Do not
  infer merge, manual release, production observation or revision-4 authority.

- 2026-08-25 release-runbook source-closure increment PASS locally: active
  operator documentation had twelve parent-only executable references plus
  three parent-only helpers, making a standalone GitHub checkout incomplete.
  Commit `4d2c8e5` imports those files with only nine repository-root path
  adaptations and adds ADR 0483 plus a derived 34-reference closure policy in
  the automated container/security graph. Parser, exact mechanical comparison,
  dependency closure, diff/fmt, container policy and automated security 90/90
  pass; three real external security cases remain pending and no operational
  runner was invoked. This commit follows `ecc80da` and `4b1ce96` on one clean
  local branch. The cost-minimizing next step is therefore one separately
  approved push/draft PR and one fast gate for the complete three-commit stack,
  not three independent Actions runs. Merge, exact-main manual release,
  production observations and revision 4 remain separately authorized gates.

- 2026-08-25 missing local rollout rehearsal repaired: policy first failed on
  the absent launcher documented by the runbook/ADR, then local commit
  `ecc80da` added an owned two-process shadow/canary harness. Its actual 4-read
  shadow and 4-read canary stages advance, injected canary process loss rolls
  back, the process-local stable route preserves all four reads, output is
  create-new, and cleanup leaves no Candidate. Keep this categorical evidence
  non-release: it neither shifts external traffic nor observes production hold
  time, load or automatic orchestration. The new branch is local and clean.
  Publication dependency order is now the earlier `4b1ce96` OCI fix followed
  by this dependent commit; each push/PR, merge and exact-main hosted release
  still requires its own explicit external authorization. Production
  shadow/canary and automatic rollback remain after a signed hosted image
  identity exists; revision 4 remains separate and operator-controlled.

- 2026-08-25 local image/state rollback dependency PASS: after confirming no
  concurrent endurance worker, scheduled run, active Action or container, the
  exact local evidence-bound image and a distinct prior immutable image ran an
  isolated previous-current-previous sequence. Three restricted instances
  passed readiness and WMS/WFS/WMTS probes, preserved durable catalog state,
  WMTS cache and read-only data bytes, stopped cleanly and left zero
  containers. Keep this result local and release-ineligible: it is explicitly
  operator-directed, not an observed automatic traffic-controller rollback.
  The next dependency remains publication of commit `4b1ce96` through a
  separately approved draft PR/fast gate, followed only under later approvals
  by merge and one exact-main hosted manual release. Production shadow/canary,
  automatic rollback and signed immutable component assembly remain after the
  hosted image identity exists; revision 4 stays operator-controlled.

- 2026-08-25 next hosted-OCI increment locally ready: reproduced the
  orchestration-CWD vendoring failure, added a failing policy assertion, and
  fixed `test-local-oci-runtime.ps1` to bind Cargo.toml explicitly. Local branch
  commit `4b1ce96` passes an actual pinned offline build, non-root/read-only/
  network-none runtime, health/graceful shutdown, two-instance production
  mounts with stable cache/state/data, a five-check differential component,
  fmt, full Clippy and workspace unit/doc tests. These artifacts are marked
  local/release-ineligible and cannot satisfy hosted attestation or signing.
  Next publish this two-file commit through a separately approved draft PR and
  bounded fast gate, then merge only under a later approval before requesting
  one exact-main manual release. Do not infer push, merge, manual workflow or
  revision-4 authority from the local PASS.

- 2026-08-25 dependency gates 1-2 refreshed on exact-main: all environment,
  identity, path, reference and PostGIS checks pass, with no concurrent
  endurance or Action. The release differential matrix passes 17 cases/76
  requests with no pending case; reference-backed PostGIS status, media and
  matched count are exact, while lock-wait disconnect cancellation and
  follow-up recovery are observed on both sides. A clean isolated source now
  has a non-sensitive 4/2/4-probe environment identity and a bounded 28.69 MiB
  release Candidate. The next dependency is an actual exact-source OCI image
  digest from hosted build. Local Docker is unavailable and the paid manual
  release workflow remains separately approval-gated, so do not synthesize an
  image identity or promote the unsigned local inputs. Phase 0's complete
  regression independently passes its 13-contract, 15-fixture, PostGIS,
  Clippy, workspace unit/doc and aggregate gate.

- 2026-08-25 revision-4 remote transfer integrity gate PASS: added a portable
  bundle generator and independent destination verifier for exact source,
  Candidate and complete qualification evidence. The bundle is create-new,
  path-relative and secret-free; verification fails closed on links, file or
  directory inventory drift, size/digest mutation, source mismatch and the
  existing ImageN/request-cardinality qualification contract. Its synthetic
  mutation self-test and the updated runbook policy pass; a current-evidence
  prepare probe fails closed without output as required. Next, the operator
  must start the reference service and run the documented qualification-host
  sequence; only then can a verified bundle be moved to the other PC. Do not
  start revision 4 or a paid manual GitHub workflow under this local gate.

- 2026-08-25 remote revision-4 qualification command contract PASS: the
  operator runbook now distinguishes the qualification host from the 24-hour
  endurance host. It fixes WMS/WCS at 10,000 iterations each, Mixed at exactly
  1,000 iterations/four workloads = 4,000 requests, and paired zero-error at
  300 seconds with release memory floors. Manifest creation remains on a host
  with local read access to the deployed ImageN JAR and frozen data_dir, plus
  the two preserved failed checkpoints; only the exact Candidate binary and
  complete five-artifact `final-*` directory move to the endurance PC. A policy
  test enforces these commands, `SkipBuild`, zero error budgets, no remote
  rebuild, capture and release-binding preflight. The task-contract test passes.
  This closes documentation ambiguity but does not perform qualification or
  start revision 4.

- 2026-08-25 exact-main manual-release local preflight PASS, dispatch HOLD:
  on clean local `main` at `aefdd5f`, CI-cost mutation policy, binary
  provenance, hosted-build component, hosted distributed, container source,
  hosted runtime artifact and hosted fuzz evidence self-tests all pass. The
  complete automated security matrix separately passes 90/90. These checks
  confirm the previously failed repository-closure defect is repaired and the
  paid workflow graph is locally ready; they do not create hosted artifacts,
  signatures or external PASS evidence. Preserve exact-head manual cardinality
  zero until a specific manual-release approval overrides the prior explicit
  prohibition. Revision 4 remains a separate remote-host manual procedure.

- 2026-08-25 exact-main security/revision-4 transfer preflight: the merged
  repository-local repair passes the complete automated security matrix 90/90
  directly on `aefdd5f`; external `FUZZ-002`, `DIST-001` and `FFI-001` inputs
  remain three pending and the aggregate stays HOLD. A fail-closed 86,400-second
  release-binding probe starts no listener and leaves checkpoint/summary bytes
  unchanged, but classifies the current newest qualification as
  source/manifest identity mismatch. Three retained final qualification sets
  contain no Candidate digest matching the current binary, so they must not be
  copied to another PC as current evidence. The remote Windows host must build
  exact-main and rerun WMS 10,000, WCS 10,000, mixed 4,000 and paired 300-second
  qualification to create a new bound `final-*` manifest before its one-time
  revision 4 start. No manual workflow or endurance run occurred.

- 2026-08-25 PR 6 exact-main merge fast gate PASS, manual release/revision 4
  HOLD: explicit approval transitioned PR 6 Ready once and merged it once with
  a two-parent merge commit. Exact-main `aefdd5f` binds previous main
  `9fdb6b8` and verified repair head `6af413d`. Automatic main-push run
  `32802209734` is the only exact-head run and passed the bounded `test` job;
  all eight release-only jobs skipped. Exact-head manual runs and active
  Actions are zero, and revision 4 remains idle without a future trigger or
  worker. Local `main` was fast-forwarded without touching preserved untracked
  runtime evidence. The operator requested revision 4 on another PC, so the
  manual runbook now defines exact-source/binary/qualification transfer,
  secret-free environment recreation, single-task creation, zero-state
  preflight and evidence return. No endurance run or manual release occurred.

- 2026-08-25 third consecutive authorization/external-state audit, goal
  BLOCKED: PR 6 remains exact open draft `6af413d`, `MERGEABLE/CLEAN`, with no
  active Actions and no Ready/merge authority. The reference endpoint remains
  `CONNECTION_REFUSED` with no matching process, while PostGIS remains
  reachable. Revision 4 is `Ready` without a future trigger and no endurance
  process exists. The same two dependencies have now repeated across three
  consecutive goal turns after all safe preflight, publication, merge-readiness
  and evidence-inventory work completed. Resume only after the operator starts
  the reference service and explicitly authorizes PR 6 Ready/merge; that
  authority still does not include manual release or revision 4.

- 2026-08-25 second Ready/merge authorization audit: PR 6 is still the exact
  open draft at `6af413d`, remains `MERGEABLE/CLEAN`, its sole fast run stays
  successful and active Actions are zero. Environment variables, identities,
  paths and PostGIS remain ready, but the reference endpoint still refuses
  connections. Read-only host diagnosis finds no listener or matching Java
  process, one matching manually started Windows service in `Stopped` state
  and one `Ready` task without a future trigger; no service/task was started.
  Current evidence areas contain zero production-distributed PASS report,
  zero native/FFI PASS report, zero qualified 86,400-second zero-error summary,
  zero completed component PASS report and zero final-bundle PASS. Preserve
  all existing checkpoints. Await explicit PR Ready/merge authority and
  operator reference start; do not run manual release or revision 4.

- 2026-08-25 PR 6 merge-readiness preflight PASS, Ready/merge HOLD: reread the
  six governing documents in order and revalidated all ten required
  environment names, distinct identities, path access, writable Rust project,
  target/source version equality and PostGIS connectivity without disclosing
  values. The reference endpoint currently refuses connections and no owned
  reference process exists, so live differential work remains HOLD. PR 6 is
  open/draft, exact base/head bound, `MERGEABLE/CLEAN`, contains the expected
  two commits and 13 text files, matches the local diff exactly, and has no
  diff-check error, runtime/binary file or detected credential literal. Its
  sole fast run remains successful; active Actions, branch manual runs,
  endurance and candidate processes are zero. Await separate Ready/merge
  approval; do not infer merge, manual release or revision 4 authority.

- 2026-08-25 hosted-security draft publication PASS, merge/release HOLD:
  pushed local head `6af413d` to `codex/hosted-security-self-contained`
  exactly once and created draft PR 6 against `main` exactly once. The feature
  push created zero runs. Automatic pull-request run `32798026233` was the
  only PR run and passed the bounded fast `test` job; all eight release-only
  jobs skipped. The PR remains open/draft, active Actions are zero, and the
  remote head equals the approved local head. Next require separate authority
  to mark Ready/merge; do not run manual release or revision 4 under this gate.

- 2026-08-25 publication authorization boundary after three continuations:
  local branch and head remain exact and tracked-clean with no upstream;
  intended remote branch, matching PR and active Actions remain absent. All
  safe local repair, isolated verification and publication preflight work is
  complete. Further progress requires explicit authority for one push and one
  draft-PR fast gate. Do not infer push, merge, manual-release or revision 4
  authority from automatic goal continuation.

- 2026-08-25 local publication branch ready, remote publication HOLD: created
  `codex/hosted-security-self-contained` locally at verified head `6af413d`
  without an upstream. It contains exactly the expected two repair commits and
  13-file main-relative diff, has zero tracked dirt and preserves untracked
  runtime evidence plus `derby.log`. No remote-tracking branch exists. Await
  explicit approval for one first push and one draft PR fast gate; do not merge,
  dispatch another manual release or start revision 4 under that approval.

- 2026-08-25 next step after hosted-security publication preflight: main still
  points to failed-run source `9fdb6b8`; intended branch
  `codex/hosted-security-self-contained` and a matching PR do not exist, active
  Actions are zero, and the failed exact-main manual cardinality remains one.
  Local head `6af413d` is exactly two repair commits ahead of the already
  published qualification branch. Its main-relative diff is 13 text files
  (12 PowerShell tools and ADR 0482), with no Rust source, binary,
  runtime/target or detected sensitive literal. Clean checkout CI cost policy
  and mutation self-test pass. Await explicit approval to create this new
  branch, push once, create one draft PR and observe only its automatic bounded
  fast gate. Merge, manual release and revision 4 remain separately gated.

- 2026-08-25 next step after exact-main manual run failure and local repair:
  the authorized `9fdb6b8` dispatch executed exactly once as run `32792374316`.
  Test, hosted fuzz, network-isolated runtime, both hosted nodes and distributed
  aggregate succeeded; supply-chain failed after 90-case progress reached the
  published-checkout OGC policy import, so hosted-build and license components
  skipped. Preserve this run and its eight partial artifacts; never rerun or
  splice it. Pinned Cosign 3.0.6 independently verified five manifests and all
  nine retained signed subjects, while runtime/archive/binary, fuzz, node
  signatures and byte-identical distributed replay passed. Two local commits
  (`baa1b13`, `6af413d`) make all security tooling repository-local; a clean
  detached checkout passes focused policies and security 90/90. The next gate
  is a separately approved push/PR for these two commits. Do not dispatch
  another manual release or start revision 4 under that publication approval.

- 2026-08-25 execution boundary after three continuation audits: exact-main
  remains `9fdb6b8`, manual dispatch cardinality and active Actions remain zero,
  no endurance worker is established, and revision 4 is idle with no future
  trigger. All safe local dispatch-readiness work is complete. Further progress
  on the next dependency gate requires explicit authorization for exactly one
  paid, remote exact-main manual release workflow. Do not infer that authority
  from goal continuation and do not start revision 4 under that approval.

- 2026-08-25 exact-main manual-release graph audit PASS: the unchanged
  workflow has 11 upload declarations whose two-node matrix expands to 12
  retained artifacts, all declaration names are unique, and all eight expected
  manual job families are present with the intended build/component/node
  dependency chain. All 35 external Action uses are immutable-SHA pinned;
  pinned Cosign 3.0.6 appears in every signing path. Hosted-fuzz evidence and
  component-signature self-tests also pass. This closes dispatch-readiness
  uncertainty but creates no hosted artifact. Preserve exact-main manual run
  cardinality zero until the separately approved one-time dispatch.

- 2026-08-25 continuation audit after exact-main preflight: reread the six
  governing documents in order and revalidated all ten required environment
  names, distinct reference/candidate identities, source/project/data access,
  source-to-target version binding, reference HTTP and PostGIS connectivity
  without materializing values. The revision 4 task is idle, has no future
  trigger and has no established endurance or candidate process; exact-main
  manual runs and active Actions remain zero. Preserve the failed checkpoint
  and do not resume or duplicate it. The highest dependency-ready gate remains
  one separately approved exact-main manual release dispatch followed by
  isolated artifact download and independent verification. Revision 4 remains
  operator-manual and must not start under that approval.

- 2026-08-25 next step after exact-main manual-release preflight PASS: a clean
  detached worktree at exact-main `9fdb6b8` passed CI cost, binary provenance,
  hosted-build component, hosted distributed, network-isolated build, hosted
  runtime and component-signature verifier policy tests. Pinned Cosign 3.0.6 is
  available, the isolated evidence area is writable and 523 GiB is free. No
  manual workflow or revision 4 run was started. Preserve cardinality zero and
  await separate approval for exactly one exact-main manual release dispatch;
  after success, download artifacts into a new isolated directory and verify
  them independently before advancing production and endurance gates.

- 2026-08-25 next step after PR 5 exact-main merge fast-gate PASS: PR 5 was
  marked Ready once without creating a run, then exact head `400e61b` was
  merged through one two-parent merge commit `9fdb6b8`. The resulting exact-main
  push produced exactly one automatic run whose sole executing `test` job
  passed fmt, all-target/all-feature Clippy, workspace unit/doc tests and the
  internal OGC matrix in 10m01s; eight release-only jobs skipped. Exact-main
  manual run count and active Actions are zero. Preserve this checkpoint. The
  next gate is a separately approved exact-main manual release run for hosted
  OCI/build/fuzz/distributed/component artifacts; do not start revision 4.

- 2026-08-25 next step after PR 5 merge-strategy preflight: the repository
  permits merge, squash and rebase, but merged PR 4 establishes merge-commit
  precedent and preserved all ten reviewed commits. PR 5 contains 37 commits
  whose exact-source evidence and diagnostic chronology should remain intact,
  so use one merge commit rather than squash/rebase when separately approved.
  Automatic branch deletion is disabled. Marking Ready does not match the
  workflow's default opened/synchronize/reopened trigger set; the merge itself
  should create one `main` push fast gate. Reconfirm zero active Actions before
  mutation and do not dispatch release/signing or revision 4.

- 2026-08-25 next step after PR 5 merge preflight: the open draft remains at
  exact remote/local head `400e61b`, targets exact `main` base `78bf98e` and is
  `MERGEABLE/CLEAN`. Its one pull-request run remains successful with one fast
  check PASS and eight release-only skips; review count and active Actions are
  zero. The branch is 37 commits ahead and only the prior main merge commit is
  outside its ancestry, so no synchronization push is required before merge.
  Await explicit approval to mark PR 5 Ready and merge once, then observe only
  the automatic main fast gate. Manual release, exact-main signing and revision
  4 remain outside that approval.

- 2026-08-25 next step after PR 5 bounded fast-gate PASS: exact head
  `400e61b` was pushed once, one draft PR targeting `main` was created and its
  single automatic pull-request run passed in 9m56s. The only executing job
  passed fmt, all-target/all-feature Clippy with warnings denied, workspace
  unit/doc tests and the internal OGC profile matrix; eight release-only jobs
  were skipped and active Actions returned to zero. Preserve the draft without
  further push or rerun. A separate approval is required to mark PR 5 Ready and
  merge it; manual release, exact-main signing and revision 4 remain explicitly
  unexecuted.

- 2026-08-24 next step after PR publication/cost preflight: the current branch
  has 167 tracked files relative to `main`, dominated by 72 official schema
  resources and 42 ADRs; it contains no binary diff, runtime/target path or
  detected credential pattern. The single active workflow is restricted to
  `main` pushes and pull requests targeting `main`; a PR runs only the bounded
  20-minute Rust/OGC fast job, while release, OCI, hosted fuzz and distributed
  jobs require schedule or explicit manual dispatch. The checked-in CI cost
  policy passes and no workflow is active. Await explicit approval for exactly
  one branch push and one draft-PR fast gate. Do not merge, dispatch a manual
  release, sign exact-main or start revision 4 under that approval.

- 2026-08-24 next step after custom-build inventory closure: the embedded
  schema build path now emits one bounded binary blob plus a generated offset
  table instead of emitting unreviewed include-macro text. Locked metadata,
  entry-source digest and lexical behavior inventory now cover all 55
  `custom-build` packages, including the workspace `server` package with no
  process, network or build-entry include surface. Unsafe/FFI inventory,
  self-test, automated security 90/90, fmt, all-target/all-feature Clippy,
  workspace unit and documentation tests pass. Preserve local commit
  `400e61b`; next publish the current branch and run one bounded PR fast gate
  only after explicit approval. Hosted fuzz, production distributed and
  independent FFI
  evidence remain the three external security HOLD cases. Exact-main release,
  signing, rollout/recovery, operator-manual revision 4 and final bundle remain
  separate later gates.

- 2026-08-24 next step after exact local aggregate qualification: clean commit
  `1fd71b5` and its regular release binary pass environment identity 4/2/4,
  all 17 live differential cases, reference-backed PostGIS parity, and one new
  non-resumed ordered seven-suite candidate set. Independent verification
  rehashed all 21 suite artifacts and confirmed the fixed WMS/WFS/WMTS/WCS
  cardinalities with zero direct or inherited failures. The same exact commit
  also passes a network-none locked/offline OCI build and non-root, read-only,
  network-disabled runtime health and graceful shutdown. These local artifacts
  remain `release_eligible=false`. Preserve them without rerun or splicing;
  next publish the current branch and run the bounded PR fast gate only after
  explicit approval, then require a separately approved exact-main hosted
  release/signing run before OGC or OCI component promotion. Production
  distributed/FFI, rollout/recovery, operator-manual revision 4 and immutable
  final bundle gates remain HOLD.

- 2026-08-24 next step after standalone WFS qualification closure: embedded
  schemas, timezone-bearing XML Schema dates, split CQL/FES exception mapping
  and profile-correct paging now pass WFS 1.0 at 290/290, WFS 1.1 at 99/99 and
  WFS 2.0 at 290 applicable passes with 522 official skips. The strengthened
  WFS reference differential passes 13/13 and all Rust quality gates pass.
  Create one clean local commit, rebuild and bind its exact release binary and
  environment, rerun the complete 17-case differential plus PostGIS parity,
  then start one new empty seven-suite candidate-set directory. Do not splice
  any preserved diagnostic or `d55ff80` WMS result. Push, hosted workflows,
  signing and revision 4 remain untouched pending their explicit gates.

- 2026-08-24 next step after embedded-schema repair: preserve the non-resumable
  `d55ff80` candidate-set checkpoint and do not splice its WMS results. Directly
  serving the bounded embedded GML/XLink schema set restores fresh standalone
  WFS 1.0 to 290/290 and WFS 1.1 to 99/99. WFS 2.0 remains HOLD at 278 applicable
  passes, 12 direct failures and 522 official skips: ten comparison requests
  return HTTP 400, invalid `boundedBy` has the wrong exception code, and initial
  count paging omits `next`. Reproduce those requests individually, add
  failure-first contracts, fix them without weakening comparison, then create a
  new exact commit/binary/environment and one fresh seven-suite set. Push,
  hosted workflows, signing and revision 4 remain untouched.

- 2026-08-24 next step after fixed candidate applicability cardinality: the runner now rejects
  zero-error WMS/WFS/WMTS/WCS reports whose exact total/pass/official-skip counts differ from the
  qualified combined profile, closing the empty-catalog conditional-PASS gap exposed by `05957dc`.
  Preserve that checkpoint and do not rerun it. Docker CLI is present but the engine and all related
  processes/services are unavailable, so the isolated fixture cannot currently be restored. When the
  engine is available, run the existing read-only Compose zero-state preflight, launch one new isolated
  attempt, regenerate its task/combined environment binding, and only then create a new clean commit,
  candidate and empty candidate-set directory. Shared services, push, hosted workflow, signing and
  revision 4 remain untouched.

- 2026-08-24 next step after exact `05957dc` candidate-set environment failure: preserve the fresh
  non-resumable checkpoint and do not rerun or splice it. The exact candidate passed the 17-case
  live differential matrix, separate PostGIS matched-count parity and the repaired WMS suites, but
  the candidate-set environment's isolated PostGIS was no longer reachable and no relevant isolated
  containers were running. The candidate therefore booted an empty catalog; WFS 1.0 stopped at
  19 pass, 265 direct failures and 6 inherited failures with an empty FeatureTypeList. Add a
  failure-first candidate catalog/cardinality admission gate so an empty or incomplete combined
  fixture cannot produce misleading conditional WMS PASS evidence, validate the isolated Compose
  zero-state, restore a new isolated fixture without touching shared services, then create a new
  exact source/build and one fresh candidate set. Keep push, hosted workflow, signing and revision 4
  unexecuted.

- 2026-08-24 next step after WMS 1.3 advertised-contract repair: preserve the exact `98de16b`
  candidate-set checkpoint at WMS 1.3 pass 212/direct failure 3/inherited failure 7 and do not
  resume or splice it. The current source returns exact 20x20 ColorMap images for advertised
  LegendURL dimensions, retains expanded reference-compatible rendering for the direct 32x24
  fixture, and distinguishes transparent WMS 1.3 BLANK without explicit BGCOLOR from the configured
  opaque explicit-background fixture. Standalone WMS 1.3 passes 222/222 and the full Rust quality
  gate passes. Commit this increment, build a regular release candidate in a new clean detached
  worktree, regenerate environment identity, rerun the 17-case differential matrix, then execute
  one new complete seven-suite candidate set in a new empty directory. Push, hosted workflow,
  signing and operator-manual revision 4 remain unexecuted.

- 2026-08-24 next step after versioned WMS BLANK fix: preserve the `f76fde8` first-suite failure checkpoint and the standalone 88/88 WMS 1.1 diagnostic without splicing. Commit the versioned contract, build a new regular release binary from a clean detached worktree, regenerate environment identity and rerun the 17-case differential matrix. If those bindings pass, execute one new seven-suite candidate set in a new empty directory. Do not resume the old set or reuse its partial results; keep push, GitHub workflow, signing and operator-manual revision 4 unexecuted.

- 2026-08-24 next step after current-source 17/17 live differential PASS: preserve the diagnostic captures as unsigned development evidence, commit the verified source on a new local branch, create a clean detached worktree at that commit and rebuild one regular release binary. Regenerate the non-disclosing reference/PostGIS/runner environment identity for that exact commit and rerun the complete differential matrix plus the affected official CITE suites without splicing prior results. Only an actual hosted OCI digest may be used for component evidence; do not substitute a binary digest. Push, GitHub workflow, exact-main signing and operator-manual revision 4 remain unexecuted without their separate approval.

- 2026-08-24 next release-evidence step after single-candidate OGC PASS: preserve the exact seven-suite PASS directory as local unsigned evidence and do not rerun or splice it. Generate the runner execution statement/attestation inputs from the bound source, candidate, seven execution manifests and reports; verify them independently before constructing a signed OGC component. Keep `release_eligible=false` until the runner identity/signature and signed component are real and independently verified. Then reassess production `DIST-001`, independent `FFI-001`, OCI runtime, rollout, migration/recovery and immutable final-bundle gates. GitHub workflow and operator-manual revision 4 remain out of scope without separate approval.

- 2026-08-24 next OGC step after WFS 1.0 fixture activation fix: retain the WMS 1.1/1.3 plus WFS 1.0 failure checkpoint as non-resumable diagnostic evidence. Commit the verified legacy PostGIS catalog/default-schema/multi-geometry changes, rebuild a regular-file exact-commit candidate, create a new task env bound to the isolated fixture database and a new empty output directory, then execute one fresh seven-suite set. Do not splice the two WMS PASS directories from the failed attempt.

- 2026-08-24 next OGC step: the first actual seven-suite candidate-set invocation exposed and now fixes two orchestration defects without weakening output confinement: direct-child console publication is moved into set staging, and a first-suite failure with zero completed suites is checkpointable. Build a new clean exact commit and regular-file candidate snapshot, validate bindings against a new output path, then execute one new non-resumable complete candidate set. The prior invocation and standalone 126/126 WMS 1.1 diagnostic are not eligible for splicing.

- 2026-08-24 WFS 1.0 isolated fixture actual live readiness PASS: 승인된 attempt 2 cleanup `-Apply`는 exact unused volume 2개를 1회 삭제하고 indexed create-new evidence를 남겼다. 이어 zero-state preflight가 service 3/bind 6/conflict 0/resource 0으로 PASS한 뒤 launcher `-AttemptNumber 3 -Apply`를 정확히 1회 실행했다. launcher-owned project-bound attempt/result는 exit 0, cleanup false를 기록했고 실제 running set은 postgres+geoserver 2개다. 별도 task env는 isolated loopback published binding과 anonymous reader/isolated admin을 사용하며 normal reference와 다르다. 첫 live gate 10 present/0 missing PASS 후, 문자열 distinct만 보던 공백을 failure-first로 고쳐 anonymous admin 401/403와 admin 2xx를 bounded headers-only/no-redirect/no-proxy HTTP로 강제했다. 강화 gate 재실행도 service 2, fixture 10/10, admin boundary PASS이고 두 create-new runtime evidence는 authorization value를 기록하지 않는다. shared GeoServer/PostGIS/data_dir, Actions와 revision 4는 변경·실행하지 않았다. ADR 0469와 0465를 갱신했다. 다음은 이 frozen isolated fixture와 한 immutable candidate에 대한 official suite evidence이며 전체 OGC/release는 HOLD다.
- 2026-08-24 WFS 1.0 launcher-owned immutable attempt evidence 증분: attempt 2에서 외부 wrapper가 project-unbound record를 만들었던 공백을 failure-first로 고정했다. Apply는 이제 1..999 explicit attempt number를 요구하고 non-Apply attempt number를 거부한다. local image와 runtime target을 검증한 뒤 Docker mutation 직전에 project/operation/attempt/start time을 create-new+fsync하고, 성공·failure class·cleanup 여부·exit와 종료 시간을 같은 suffix result에 create-new+fsync한다. overwrite self-test와 policy는 FileMode CreateNew, exact attempt/result paths 및 양쪽 project binding을 요구한다. cleanup self-test는 launcher schema의 project-bound future attempt 3을 수락하고 unbound variant를 거부한다. 실제 Apply와 resource mutation은 수행하지 않았다. `SUPPLY-051/053`, ADR 0464/0467과 운영문서를 갱신했다.
- 2026-08-24 WFS 1.0 failed-volume attempt-index 증분: 기존 cleanup이 attempt 1의 unsuffixed record와 cleanup output에 고정돼 attempt 2 volume을 별도 증거로 정리할 수 없던 공백을 failure-first로 재현했다. `-AttemptNumber`는 attempt 1 legacy record와 정확히 suffix된 later record를 분리하고, record 내부 attempt/operation/schema/chronology/nonzero result를 요청 index에 결합한다. historical attempt 2의 project-less schema는 오직 index 2에서만 허용하고 future attempt는 attempt/result 양쪽 project binding을 요구한다. cleanup attempt/result도 같은 suffix와 attempt를 create-new 기록한다. self-test는 cross-index와 unbound future record를 거부한다. actual attempt 2 ValidateOnly는 volume 2/in-use 0/index 2/HOLD이며 삭제는 수행하지 않았다. `SUPPLY-053`, ADR 0467과 운영문서를 갱신했다.
- 2026-08-24 WFS 1.0 launcher bounded failure-class 증분: attempt 2에서 Compose raw output을 의도적으로 폐기한 결과 Docker Desktop restart 원인을 외부 engine log로 복원해야 했던 진단 공백을 failure-first policy로 고정했다. launcher는 raw output을 계속 출력·기록하지 않고 최대 64 KiB의 head/tail만 메모리 분류해 `PORT_BIND_CONFLICT`, `ENGINE_TRANSPORT_LOSS`, `SERVICE_NOT_READY`, `COMPOSE_START_FAILURE` 중 하나만 emit한다. synthetic authorization-bearing input과 70,000-byte tail signal self-test는 비밀 text가 반환되지 않고 engine loss가 결정적으로 분류됨을 증명한다. AST policy는 raw `$startOutput` 출력과 classifier/marker 누락을 거부하며 `SUPPLY-051` 경로로 검증된다. 이 보강에서 cleanup, launcher Apply, live request, shared 서비스, GitHub workflow와 revision 4는 실행하지 않았다. ADR 0464/0468과 운영문서를 갱신했다.
- 2026-08-24 second authorized WFS 1.0 isolated Apply infrastructure FAIL, no retry: verified failed-volume cleanup `-Apply` was invoked exactly once and removed the exact two unused isolated volumes; the following zero-state preflight passed with container/network/volume 0. The corrected launcher `-Apply` was then invoked exactly once with create-new attempt/result evidence. Both approved containers were created and started, but Docker Desktop changed through stopping, stopped and starting states during the bounded wait, so Compose lost the engine and returned nonzero. The launcher removed containers/network, preserved the newly created two diagnostic volumes and was not retried. Engine-window evidence and a secret-free diagnostic record classify this as `docker-engine-restarted-during-apply`; actual live readiness remains unexecuted/HOLD. A future cleanup and launcher attempt require new explicit approval after Docker Desktop is stable. Shared GeoServer, PostGIS, data_dir, GitHub workflow and revision 4 were not changed or executed. ADR 0468 records the boundary.
- 2026-08-24 exact failed-volume cleanup 준비 증분: first isolated Apply의 보존 volume을 hand-written name, `down -v`, prune 또는 force로 삭제할 수 있던 경계를 missing-tool failure-first로 고정했다. 새 cleanup은 create-new attempt/result가 exact project·attempt 1·nonzero exit·chronology를 증명하고 container/network 0, Compose logical volume exact 2, project-labeled actual volume exact 2, label set equality와 in-use 0을 모두 통과해야 한다. default는 count 2/HOLD이며 actual validate-only volume delta 0이다. explicit `-Apply`에서만 cleanup attempt/result를 create-new 기록하고 verified complete set에 단 하나의 non-forced `docker volume rm`을 호출한다. AST는 read-only ps/network ls/compose config/volume ls·inspect와 exact removal만 허용한다. `SUPPLY-053` 포함 automated security 90/90과 ADR 0467을 추가했다. 현재 삭제나 재실행은 하지 않았고 다음 단계는 별도 승인이다.
- 2026-08-24 first authorized WFS 1.0 isolated Apply FAIL, no retry: zero-state와 local image 준비 뒤 launcher `-Apply`를 create-new attempt record와 함께 정확히 1회 호출했다. pinned PostgreSQL image pull은 PASS했고, default remote ZIP Docker build의 extraction failure를 current source WAR local binding으로 교정해 GeoServer image build가 PASS했다. actual start에서 GeoServer는 healthy였으나 PostgreSQL이 exit 126으로 종료돼 exact two-service running-set gate가 실패했다. Docker event와 mount byte audit에서 `01-init-user.sh`의 16개 CRLF를 원인으로 확정했다. cleanup은 container/network를 0으로 만들고 isolated volume 2개를 보존했으며 자동 재실행하지 않았다. preflight에 bounded regular/shebang/BOM-free/NUL-free/LF-only shell contract와 CRLF 음성 self-test를 추가하고 checkout script를 LF로 정규화했다. 다음 단계는 별도 승인 아래 보존 volume 정확히 2개 삭제, 새 zero-state preflight와 Apply 정확히 1회다. shared 서비스, GitHub Actions와 revision 4는 변경·실행하지 않았다. ADR 0466에 기록했다.
- 2026-08-24 WFS 1.0 isolated live readiness 증분: isolated project가 healthy여도 normal `.env`, shared reference endpoint, conflated identity 또는 stale service에서 10-type 결과를 가져올 수 있던 attribution 공백을 failure-first로 고정했다. 새 gate는 normal `.env`와 다른 bounded regular task env, distinct reader/admin, exact running postgres+geoserver, loopback host와 actual published GeoServer port 및 `/geoserver` context, normal reference와 endpoint 차이를 결합한 뒤 기존 bounded/DTD-disabled live validator의 present 10/missing 0/PASS만 수락한다. child invocation 동안 세 reference 변수만 일시적으로 task values로 설정하고 항상 복원하며 값·URL·포트는 출력하지 않는다. AST policy는 Compose `ps`와 `port` 두 read-only command만 허용한다. `SUPPLY-052` 포함 automated security 89/89이 PASS했다. 실제 Apply/live run은 수행하지 않았다. 다음은 별도 승인 아래 Apply 1회와 이 gate actual PASS다. ADR 0465와 운영문서를 갱신했다.
- 2026-08-24 WFS 1.0 CITE explicit-Apply start 증분: zero-state preflight 이후 operator가 수동 Compose mutation command를 조립하던 공백을 missing-launcher failure-first로 고정했다. 새 launcher는 default invocation에서 preflight 후 exit 3/HOLD하고 resource delta 0을 증명하며, 별도 `-Apply`에서만 locally present image, `--no-build --pull never`, exact postgres+geoserver scope와 bounded health wait를 사용한다. TEAM Engine은 live fixture readiness 전에는 시작하지 않는다. start 또는 post-start scope 검증 실패는 containers/network만 한 bounded path로 정리하고 diagnostic volume은 보존한다. AST policy는 build/pull/push, broad removal, volume deletion, service scope drift와 다중 mutation path를 거부한다. `SUPPLY-051` 포함 automated security 88/88이 PASS했다. 실제 Apply, container/SQL mutation, GitHub Actions와 revision 4는 실행하지 않았다. 다음 작업은 별도 승인 뒤 launcher Apply 정확히 1회, live 10/10 검증이다. ADR 0464와 운영문서를 갱신했다.
- 2026-08-24 WFS 1.0 CITE Compose zero-state 증분: 격리 fixture deployment 전에 source-provided Compose model을 read-only로 해석하는 failure-first preflight를 완성했다. reserved/non-isolated project name, 누락 service, Windows loopback port conflict, source validator exit ambiguity를 재현하고 수정했다. 실제 ValidateOnly 결과는 exact service 3개, pinned-root bind 6개, distinct published port 3개, conflict 0, 기존 project container/network/volume 각각 0, disk headroom PASS다. 설정 원문·경로·포트·환경값은 출력하지 않으며 build/create/up/start/down/volume removal과 destructive SQL은 수행하지 않는다. `SUPPLY-050`을 포함한 automated security 87/87과 policy self-test가 PASS했다. 다음 단계는 운영자 승인 아래 이 disposable project를 시작하여 authenticated live fixture 10/10을 만든 뒤 single-candidate seven-suite runner를 정확히 한 번 실행하는 것이다. 현재 shared reference/PostGIS, GitHub Actions와 revision 4는 변경·실행하지 않았다. ADR 0463과 운영문서를 갱신했다.
- 2026-08-23 isolated WFS 1.0 CITE fixture 준비 증분: 기준 소스의 official `build/cite/wfs10` fixture를 발견하고, 이를 현재 shared reference/PostGIS에 적용하지 않는 fail-closed validator와 운영 runbook을 추가했다. source gate는 bounded regular inventory 102개, exact cdf/cgf public/native type 10개, required XML/datastore parameter shape, SQL table identity 14개와 DROP TABLE destructive boundary를 검증한다. authenticated live Capabilities gate는 값·URL·authorization을 materialize하지 않고 0/10 present·10 missing으로 정확히 HOLD다. self-test는 완전 fixture PASS와 schema truncation 거부를 확인하고 parser error 0이다. 다음 작업은 운영자가 unique Compose project의 dedicated PostGIS/GeoServer/data_dir를 시작해 live 10/10 PASS를 만드는 것이며, 그 전에는 single-candidate seven-suite runner를 실행하지 않는다. shared reference, shared PostGIS, GitHub Actions와 revision 4는 변경·실행하지 않았다. ADR 0462와 운영 문서에 절차를 기록했다.
- 2026-08-23 single-candidate seven-suite CITE orchestration 증분: 개별 official suite PASS를 서로 다른 source/binary에서 조립할 수 있던 상위 실행 공백을 failure-first 정책 테스트로 고정했다. 새 runner는 clean tracked source와 caller-pinned candidate SHA-256에 WMS 1.1/1.3, WFS 1.0/1.1/2.0, WMTS 1.0, WCS 1.0의 exact order/cardinality를 결합하고, candidate·source preparation·policy·환경 파일 불변성을 매 suite 재검증한다. 환경 파일 값과 digest는 materialize하지 않는다. 각 결과는 official suite PASS, 적용 PASS 양수, direct/inherited/not-tested/warning/best-practice 0 및 reconciled CTL/EARL을 요구하며 실패 시 완료된 diagnostic을 non-resumable/release-ineligible checkpoint로 보존한다. focused self-test, PowerShell parser와 `SUPPLY-049`를 포함한 automated security 86/86이 PASS했다. 기준 WFS 1.0 Capabilities에는 필수 cdf/cgf 타입 10개가 모두 없으므로 실제 7-suite 실행은 시작하지 않았다. 다음 외부 선행조건은 exact standard fixture 배포이며, 이후 이 runner로 한 immutable candidate run을 실행하고 verified runner signature·signed aggregate component로 진행한다. GitHub Actions와 revision 4는 실행하지 않는다.
- 2026-08-23 official WMTS 1.0 failure-first 증분: 첫 current-source run r1의 16 direct failures를 common exception, LegendURL, GetTile image 세 군으로 분류했다. absolute same-origin LegendURL과 WMTS locator spelling을 반영한 r2에서 pass가 16→18, direct failure가 16→15로 개선되고 LegendURL failure가 제거됐다. 이어 WMTS/raw common exception을 OWS 1.1 envelope로 수정하고 focused tests와 Clippy를 통과했다. 다음은 이 수정의 새 official run으로 exception failure 제거를 확인한 뒤, 남는 high-zoom GetTile 응답을 bounded capture로 분류하고 advertised TileMatrixSetLimits 또는 renderer 결함을 계약대로 수정하는 것이다. zero-error 전에는 WMTS와 전체 OGC gate를 PASS로 표시하지 않는다.
- 2026-08-23 official WFS 2.0 zero-error 증분: real data_dir의 `poly_landmarks`에서 structurally safe legacy topology를 read-only WFS가 mutation-grade validation으로 거부하던 문제를 외부 GET/POST 회귀로 고정하고, bounded structural validation과 source-preserving publication으로 수정했다. join property QName namespace와 GetFeatureWithLock passive resolve 계약을 fail closed로 보강했다. official CTL/EARL의 optional-profile skip은 exact accounting을 유지한 채 root/suite PASS 및 zero-error 조건과 분리했다. 전체 Rust fmt/Clippy/unit/doc와 fresh isolated release candidate의 ETS WFS 2.0 r15이 total 1,209, applicable pass 555, official skip 654, failure/inherited 0으로 PASS했다. 다음은 남은 suite의 current-source zero-error checkpoint를 확보하고, 동일 immutable candidate 및 verified runner에 7개 report를 결합해 signed OGC component를 독립 검증하는 것이다. production `DIST-001`, independent `FFI-001`, OCI/rollout/migration과 최종 인수는 계속 HOLD이며 revision 4는 operator-manual로 유지한다.
- 2026-08-23 official WMS 1.3 zero-error 증분: local raster GetFeatureInfo를 datastore capability 기반 1x1 bounded window sampling으로 구현하고 vector/raster mixed local query의 ordered shared encoder 경로를 추가했다. structurally safe legacy geometry는 read-only 렌더링에서 허용하되 valid source topology와 모든 coordinate/work ceiling은 보존한다. LegendGraphic은 exact requested dimensions, heterogeneous raster/vector group composition과 common marks를 지원한다. real data_dir의 tiger-ny world GetMap/GetFeatureInfo, local raster sample 및 five 20x20 legend integration, focused regression, fmt, workspace all-target/all-feature Clippy warnings denied, all-feature unit/doc가 PASS했다. isolated release candidate의 pinned official TEAM Engine WMS 1.3 r15은 338/338 PASS, leaf/inherited failure 0으로 `CITE-001-WMS13`의 현재 local-source 진단 게이트를 통과했다. 다음 순서는 같은 pinned runner로 남은 WMS 1.1.1, WFS 1.0/1.1/2.0, WMTS 1.0, WCS 1.0 suite를 각각 zero-error로 확보하고 7-report signed immutable OGC component를 구성하는 것이다. exact-main workflow는 반복하지 않고 revision 4는 operator-manual 상태로 유지한다.
- 2026-08-23 official OGC CITE console 증분: exact prepared TEAM Engine/ETS archives를 shell 없이 `com.occamlab.te.Test`로 실행하고 Windows CTL log tree를 bounded `report_logs.xml`로 집계한 뒤 official `ViewLog` EARL RDF/XML을 생성하는 단일 authoritative runner를 완성했다. 실패 우선 회귀는 악성 ZIP traversal과 XML/HTML/URI 인코딩 민감값 제거가 중앙 보안 계약에 없음을 재현했고, create-new bounded extractor·다중 표현 sanitizer·`SUPPLY-048`로 해결했다. 구 AIO source 진입점 3개는 제거하고 `.runtime` 진단 checkpoint는 보존했다. WMS 1.3 runner qualification은 reference direct 309 pass/43 fail/14 inherited, candidate 158 pass/158 fail/22 inherited로 report pipeline을 입증하지만 conformance는 FAIL이다. parser 0, focused CITE 5종, security automated 85/85, fmt, full clippy, workspace all-feature unit/doc, internal OGC 10/10, inventory 221 byte-stable 및 differential contract validation이 PASS했다. 다음 구현 순서는 candidate WMS 1.3의 LegendURL/GetMap/GetFeatureInfo 고빈도 실패를 exact EARL response로 분류해 최소 수정하고, 그 뒤 나머지 6 suite를 같은 runner로 실행하는 것이다. 7개 zero-error signed report 전까지 OGC와 전체 release는 HOLD이며 workflow·revision 4는 실행하지 않는다.
- 2026-08-23 official OGC CITE runner-source/toolchain 증분: checked-in exact pin policy에서 TEAM Engine 1개와 ETS 7개를 exact commit fetch·detached checkout하고 policy digest·HEAD·tree·clean·1,801 tracked files를 manifest로 고정했다. linked/submodule/unsafe/duplicate entry와 기존 output을 거부한다. failure-first preparer 부재, cleanup error masking, Windows 장경로 실패 및 pinned toolchain 부재를 재현해 owned cleanup, local longpaths와 공식 SHA-512 고정 Apache Maven 3.9.11 bootstrap으로 해결했다. ZIP path/link/duplicate/size 방어와 Java/Maven minimum을 `SUPPLY-047`에 연결했고 격리 local repository에서 8개 source `install -DskipTests`와 security automated 84/84가 PASS했다. run `32610294655` hosted evidence는 current source와 source-bound가 다르다. 다음은 actual target execution·7 raw report·runner/component signing이며 production `DIST-001`, independent `FFI-001`, production OCI/rollout/migration, revision 4와 final acceptance는 계속 HOLD다.
- 2026-08-23 OGC CITE exact pin-policy 증분: 7-suite cardinality 계약 위에 checked-in `ogc-cite-suite-policy.json`을 추가하고 TEAM Engine과 WMS 1.1.1/1.3.0, WFS 1.0.0/1.1.0/2.0.0, WMTS 1.0.0, WCS 1.0.0 ETS의 exact version/commit을 한 곳에 고정했다. failure-first 정책 테스트는 verifier에 policy digest binding이 없어 FAIL했고, 구현 후 schema-3 manifest·schema-2 execution statement·4개 external component artifact와 7-file HOLD handoff가 실제 policy bytes의 SHA-256 및 모든 pin을 반복 검증한다. 두 handoff 문서와 outer digest를 함께 조작한 consistent drift도 독립 verifier가 거부한다. focused CITE/component/handoff, internal OGC 10, `SUPPLY-046`, automated security 83, fmt, all-target/all-feature Clippy warnings denied, workspace all-feature unit/doc가 PASS했다. 변경은 local commit `5014b21`이며 push·Actions·revision 4를 실행하지 않았다. 실제 7개 CITE report, verified runner signature와 signed OGC component가 없으므로 release gate는 HOLD다.
- 현재 source-bound local OCI/handoff 증분: clean local source `b98e652`에서 restricted local OCI gate를 정확히 1회 실행해 source revision, candidate image와 runtime archive digest가 schema 2 evidence에 결합됨을 확인했다. 같은 source/image로 7-file production HOLD handoff를 정확히 1회 생성하고 독립 integrity verifier로 exact inventory/digest/identity/OGC runner statement 및 6개 HOLD/no-report를 확인했다. Docker build의 stdout/stderr는 bounded gate marker와 evidence 외에는 operator log로 유출되지 않도록 local commit `5605958`에서 억제한다. 이 증거는 `release_eligible=false`인 local diagnostic이므로 production DIST/OCI/rollout/migration, independent FFI, external OGC CITE와 final acceptance를 승격하지 않는다. branch는 upstream보다 4 commits ahead이며 push·workflow·revision 4를 실행하지 않는다.
- 2026-08-23 OGC CITE runner provenance 증분: 공식 TEAM Engine/ETS 실행 경로를 조사하면서 external manifest schema 1이 raw PASS XML의 suite ID/version을 실제 bytes에 결합하지 않아 동일 report를 다른 suite로 재라벨링해도 수락하는 결함을 재현했다. schema 2는 exact source/image/TEAM Engine/runner environment와 네 report record를 반복하는 strict runner execution statement, detached signature bytes/hash, `verified` 상태, distinct opaque runner/verifier identity 및 trust-root digest를 요구하고 schema 1을 거부한다. component writer는 statement·attestation·signature bytes를 snapshot해 네 external service artifact에 전부 materialize하고 assembly 전후 불변성을 검사한다. production handoff는 source/image-bound runner statement template을 추가한 7-file 계약으로 승격하고 recomputed manifest digest를 동반한 suite drift도 거부한다. PowerShell parser, relabel 음성 회귀, OGC internal 10, handoff/SUPPLY-013, automated security 80, fmt, full Clippy, workspace all-feature unit/doc가 PASS했다. ADR 0445와 변경을 local commit `bb42406`으로 고정했고 push·Actions는 실행하지 않았다. 실제 네 ETS report와 runner/component signature는 없으므로 OGC release gate는 HOLD다.
- 2026-08-23 exact-main production handoff 증분: 보존된 manual run artifact 5개가 동일 source/image binding을 갖는지 확인하고, clean LF exact-main worktree에서 OGC CITE·production distributed·OCI runtime·rollout·migration/recovery 입력 5개와 manifest 1개를 격리 `.runtime` 영역에 create-new로 생성했다. 독립 verifier가 exact 6-file inventory, manifest digest, common identity, typed HOLD/no-report와 empty OGC placeholders를 재검증해 `HOLD`로 통과했다. 이 과정에서 내부 writer만 overwrite를 거부하고 공개 staging 경로는 기존 최종 target을 선검사하지 않던 결함을 찾아, `Assert-NewOutputTarget`으로 어떤 기존 entry도 staging 전 거부하고 `SUPPLY-013` 상위 정책 테스트가 새 marker를 요구하도록 수정했다. parser, preparer/self-test, 기존 handoff integrity, automated security 80, fmt, all-target/all-feature Clippy `-D warnings`, workspace all-feature unit/doc가 PASS했다. ADR 0444와 변경을 local commit `ea4e008`로 고정했으며 push·PR·Actions는 실행하지 않았다. 실제 외부 관측은 아직 없으므로 five inputs, `DIST-001`, `FFI-001` 및 전체 release는 HOLD다.
- 2026-08-23 continuation audit: 필수 문서를 지정 순서로 재독하고 `.env` 필수 10개, identity 분리, source/Rust/data_dir 접근, reference HTTP 및 PostGIS reachability를 비밀값·URL·host·연결 문자열 비노출로 PASS했다. 예약 endurance task는 1개지만 running/future trigger 0, 관련 endurance/candidate process 0, eligible 86,400초 summary 0이며 active GitHub workflow도 0이므로 어떤 장시간 작업이나 hosted workflow도 중복 실행하지 않았다. exact-main artifact의 독립 검증 결과를 release readiness와 교차 감사해 현재 판정 표의 보안·분산·OCI source/run binding을 최신 main/run으로 정정했다. production handoff와 native/FFI audit input self-test, 분산 5개 및 FFI 6개 Rust 계약 테스트가 PASS했다. 실제 `DIST-001` production observation과 독립 `FFI-001` audit은 외부 입력이 없으므로 계속 HOLD이며 revision 4는 시작하지 않는다.
- 2026-08-23 exact-main manual release evidence: 사용자 승인에 따라 main `78bf98e8f568cccff738ad8efd4960e1f60dd9c4`의 `workflow_dispatch`를 정확히 1회 실행했다. run `32599271128`은 test, supply-chain, network-isolated build/restricted OCI, three-target fuzz, two hosted nodes/aggregate, hosted-build 및 license-review component의 성공 9개와 의도된 scheduled-security skip 1개로 종료됐고 active workflow는 0이다. retained artifact 12개·논리 파일 64개를 격리 로컬 영역에 내려받아 pinned Cosign 3.0.6 direct verification 8건, signed subject 37개, network/runtime/fuzz gate, hosted-build 6파일 및 distributed 2파일 byte reproduction, license retained-policy report byte reproduction과 corresponding-source 638-entry 내용 재현을 모두 PASS했다. exact-source security matrix는 automated 80, hosted fuzz 1 PASS, 실제 `DIST-001`·`FFI-001` 2 pending으로 정직하게 HOLD다. Actions의 pinned v4 checkout/download/upload가 Node 20 대상이라 runner가 Node 24로 강제 실행했다는 비차단 유지보수 경고는 후속 action pin 갱신으로 추적한다. 다음 단계는 추가 hosted run 없이 production `DIST-001`, independent `FFI-001` 및 나머지 external component 입력을 순차 확보하는 것이며 revision 4는 사용자 지시대로 실행하지 않는다.
- 2026-08-23 PR #4 main merge: PR을 Ready로 전환했으며 이 전환은 workflow를 생성하지 않았다. 기존 관례와 같은 merge commit으로 main `78bf98e`에 병합했고 baseline 이후 exact merge의 push `ci` run `32596189046` 하나만 자동 생성됐다. 8m3s에 fmt, Linux workspace all-target/all-feature Clippy `-D warnings`, workspace all-feature unit/doc와 internal OGC profile matrix가 모두 PASS했다. API postflight는 success job 1, skipped release-only job 8, other 0, active workflow 0과 main/merge exact를 확인했다. feature branch는 보존했다. 이는 main fast gate이며 OCI artifact/attestation·signed fuzz/distributed/component evidence를 만들지 않아 release readiness는 HOLD다. manual release·exact-main signing·revision 4는 실행하지 않는다.
- 2026-08-22 PR #4 exact-head fast gate: 명시 승인된 local commits `33fb550`, `ac67b75`, `66b4bf7`, `824a530`, `983f766`, `090c3d6`을 정확히 한 번 push했다. baseline 이후 exact head `090c3d6`의 pull-request `ci` run `32578838278` 하나만 생성됐고 10m28s에 fmt, Linux workspace all-target/all-feature Clippy `-D warnings`, workspace all-feature unit, doc와 internal OGC profile matrix가 모두 PASS했다. release-only 8개 job은 skipped됐고 active/failed check 0, local/remote exact, worktree clean, PR #4 draft/open이다. 이 fast gate는 hosted OCI artifact/attestation·fuzz·distributed/component evidence가 아니므로 release readiness는 HOLD다. 승인 범위대로 merge·manual release·exact-main signing·revision 4는 실행하지 않는다.
- 2026-08-22 continuation preflight: 지정 문서 6개를 순서대로 재독하고 `.env` 필수 10개, reader/admin identity 분리, source/Rust/data_dir 접근과 Rust 쓰기, configured reference HTTP 200 및 PostGIS reachability를 값·URL·host·credential·연결 문자열 비노출로 PASS했다. matching scheduled task는 1개지만 running 0·future trigger 0, endurance worker 0, candidate server 0, active Actions 0, owned container 0이고 reference GeoServer만 1개 실행 중이다. PR #4는 draft/open·mergeable이고 remote head `0be57d7`의 fast check 1개 PASS, failure/active 0이다. local head `090c3d6`은 clean하며 remote보다 6 commits ahead다. 다음 hosted gate에는 이 6개를 한 번의 push로 반영할 새 승인이 필요하므로 승인 전까지 push·Actions·merge·manual release·signing·revision 4를 실행하지 않는다.
- current-source fuzz dependency reproducibility: clean commit `983f766`의 첫 로컬 fuzz 실행이 세 target 모두 PASS했지만 별도 `fuzz/Cargo.lock`을 변경해 stale lock 공백을 드러냈으므로 그 실행을 최종 증거로 재사용하지 않는다. regenerated lock을 권위 있는 graph로 고정하고 로컬은 pinned-nightly `--locked` metadata, offline 실행과 pre/post SHA-256 불변성을, hosted workflow는 동일 locked preflight와 `git diff --exit-code -- fuzz/Cargo.lock`을 강제한다. 보강 후 세 target을 각각 30초 새로 실행해 모두 PASS하고 lock 불변을 확인했다. 변경은 local commit `090c3d6`으로 고정되어 PR #4 원격보다 총 6 commits ahead다. hosted FUZZ-002 campaign/attestation이 없으므로 external security gate는 HOLD이며 push·Actions·merge·manual release·signing·revision 4는 실행하지 않는다. ADR 0443을 추가했다.
- exact local commit `983f766` production-mount 재검증: 동일 restricted image의 두 fresh instance에서 safe read 10, authorized catalog write 5, authorized state read 2, WMS/WFS/WMTS와 실제 tile/cache materialization, restart 뒤 tile/cache/state byte 안정성, read-only source 불변 및 CPU/memory/PID 제한이 모두 PASS했고 owned container는 0이다. evidence는 `release_eligible=false`라 production observation·registry identity·signed OCI component를 대신하지 않으며 release gate는 HOLD다.
- exact local commit `983f766` 보안 재검증: automated security 80/80이 PASS했고 external은 FUZZ-002·DIST-001·FFI-001 3건이 실제 증거 부재로 PENDING/HOLD다. Windows sanitizer 환경의 geometry parser, GeoTIFF open, service parser 3개 fuzz target을 각각 30초 실행해 모두 PASS했다. 이는 hosted campaign summary/attestation과 production distributed·independent native/FFI 증거를 대신하지 않는다.
- exact local commit `983f766`의 pinned network-isolated OCI 재검증이 PASS했다. full workspace를 read-only source·network none·locked/offline으로 빌드하고 runtime-only image를 fixed non-root, read-only root/data, network disabled, all capabilities dropped, no-new-privileges로 실행해 health command, graceful SIGTERM exit 0과 archive 생성을 확인했으며 owned container는 0으로 정리됐다. evidence 계약은 `release_eligible=false`이므로 hosted image/attestation·registry binding을 대신하지 않고 OCI release gate는 HOLD다.
- WMTS layer-group parity 변경은 local commit `983f766`으로 고정됐다. exact clean commit의 locked/offline optimized binary로 전체 differential 17/17·76 requests·pending 0과 별도 reference-backed PostGIS result 1/1 status/media/matched exact를 재검증했고 실행 전후 Rust source가 clean·unchanged였다. PR #4 원격보다 총 5 commits ahead이며 새 push/Actions는 없다. 이 console evidence는 clean-source 기능 검증이지만 hosted image/attestation 및 signed differential component가 아니므로 release gate는 HOLD다.
- 현재 WMTS layer-group parity 증분: 새 76-request live qualification의 첫 실행은 DIFF-015 reader WMTS에서 중단됐고 성공 증거에서 제외했다. 보존 capture의 offline 구조 판정으로 status/media와 WMS/WFS/WCS는 exact지만 reference WMTS 29개 중 후보가 4개 layer group을 누락해 25개만 광고한 원인을 확정했다. 계약을 완화하지 않고 validated non-colliding group을 WMTS capability·shared WMS GetTile/GetFeatureInfo 경로에 게시하고, group+ordered member layer/resource/store/style+raster bytes를 cache revision에 결합해 member 변경 시 group invalidation도 수행한다. 실패 재현 focused test는 수정 전 FAIL, 수정 후 PASS했고 isolated DIFF-015는 10 cases/8 structures PASS, 이어진 전체 17 cases/76 requests·pending 0 및 별도 PostGIS result 1/1 exact가 PASS했다. 이 실행은 아직 dirty working-tree optimized binary 기반 개발 증거이므로 clean commit 기반 재검증·hosted binding·서명 전까지 release gate는 HOLD다. ADR 0442를 추가했다.
- PostGIS/취소 관측 바인딩 Rust 변경은 local commit `824a530`으로 고정됐다. Rust worktree는 clean이고 PR #4 원격보다 `33fb550`, `ac67b75`, `66b4bf7`, `824a530` 네 commits ahead이며 어떤 새 commit도 push하지 않았다.
- 현재 PostGIS/취소 관측 증거 증분: differential component가 PostGIS aggregate exact count와 DIFF-016 계약만 보존하고 실제 개별 결과·양쪽 cancellation 관측을 누락하던 공백을 고정했다. PostGIS runner는 민감정보 없는 순번/status/base-media/matched exact record를 내고 writer는 cardinality·순번·타입·범위·양쪽 동등성을 output 생성 전에 검증해 전부 materialize한다. DIFF-016은 양쪽 lock wait·disconnect cancellation·follow-up recovery뿐 아니라 early status/failure/category exact parity도 요구하고 해당 관측을 artifact에 보존한다. inexact PostGIS와 cancellation drift 음성 self-test, PowerShell parser, auth/matrix validate-only, fmt, workspace all-target/all-feature Clippy `-D warnings`, workspace all-feature unit/doc, inventory 221·core unanalyzed/unclassified 0·두 번 생성 byte 안정성, sensitive-value scan과 `git diff --check`가 PASS했다. ADR 0441을 추가했으며 새 live/signature는 실행하지 않아 release gate는 HOLD다. push·Actions·merge·manual release·signing·revision 4는 실행하지 않는다.
- same-identity detail-binding Rust 변경은 local commit `66b4bf7`으로 고정됐다. 현재 Rust worktree는 clean이고 PR #4 원격보다 `33fb550`, `ac67b75`, `66b4bf7` 세 commits ahead이며 어떤 commit도 push하지 않았다.
- 현재 same-identity signed-detail binding 증분: differential component의 `same-identity` artifact가 source/image/environment 등 digest만 담고 DIFF-015 identity/request 계약과 실제 execution case를 직접 보존하지 않던 공백을 재현했다. matrix에 ordered reader/admin과 WMS/WFS/WMTS/WCS/REST 5-request service/operation/version/structural detail을 고정하고, live runner는 네트워크 접근 전에 manifest와 exact 대조하며 `-ValidateOnly`를 제공한다. component는 complete case contract, execution case, structural count와 matrix execution digest를 materialize하고 malformed structural cardinality를 output 생성 전 거부한다. auth validate-only, matrix/component/signature self-test, PowerShell parser, fmt, workspace all-target/all-feature Clippy `-D warnings`, workspace all-feature unit/doc, inventory 221·core unanalyzed/unclassified 0이 PASS했다. ADR 0440을 추가했지만 새 live/signature는 실행하지 않아 release gate는 HOLD다. push·Actions·merge·manual release·signing·revision 4는 실행하지 않는다.
- 현재 authenticated core-service 범위 증분: DIFF-015가 service scope에는 WMTS/WCS를 명시하면서 실행 manifest는 WMS/WFS/REST 6건뿐이던 불일치를 고정했다. reader/admin 각각 WMS/WFS/WMTS/WCS GetCapabilities와 REST boundary를 실행해 authorization decision 10건, Capabilities 구조 판정 8건을 요구하며 matrix 총 요청은 76건이다. component self-test는 matrix에서 case/request/cardinality를 계산해 중복 숫자 drift를 제거했다. static manifest/service validation, matrix validate-only, component/signature self-test, PowerShell parser, fmt, workspace all-target/all-feature Clippy `-D warnings`, workspace all-feature unit/doc, inventory 221·core unanalyzed/unclassified 0이 PASS했다. Rust 변경은 local commits `33fb550`, `ac67b75`로 고정됐고 worktree clean·PR #4 원격보다 2 commits ahead다. 기존 6-case/72-request live 증거는 historical이며 새 10-case/76-request clean-source qualification 전까지 HOLD다. push·Actions·merge·manual release·signing·revision 4는 실행하지 않는다.
- Capabilities 구조 차등 Rust 변경은 local commit `33fb550`으로 고정됐고 worktree는 clean이며 PR #4 원격 head보다 1 commit 앞선다. 이 commit은 push하지 않았고 새 workflow도 실행하지 않았다.
- 현재 Capabilities 구조 차등 증분: authenticated role runner가 WMS/WFS GetCapabilities의 status와 base media type만 비교하고 본문을 판정하지 않던 공백을 재현했다. `compat-tests --kind capabilities`는 WMS/WFS/WMTS/WCS root를 bounded parse해 동일 service·negotiated version, exact resource identifier set, core required operation과 candidate-only operation 부재를 강제하고 reference-only optional/write operation만 명시적으로 허용한다. missing core, over-advertisement, resource/version/service drift 3개 실패 회귀와 보존된 최신 reader/admin WMS/WFS 캡처 4쌍이 PASS했고 live runner는 정확히 4개 구조 판정 뒤에만 기존 aggregate PASS를 낸다. fmt, workspace all-target/all-feature Clippy `-D warnings`, workspace all-feature unit/doc, PowerShell parser, inventory 221·core unanalyzed/unclassified 0이 PASS했다. 보존 캡처는 개발 증거이므로 새 clean immutable source live run·Cosign component 전까지 차등 release gate는 HOLD다. 새 Actions·merge·manual release·signing·revision 4는 실행하지 않는다.
- 현재 current-source local image/state rollback 증분: exact PR head의 current local OCI image와 기존의 서로 다른 immutable local image를 사용해 previous→current→previous 3-instance 전환을 실행했다. 각 instance는 non-root/read-only/network-none/cap-drop/no-new-privileges/CPU-memory-PID 제한과 health/SIGTERM을 유지했고 WMS/WFS/WMTS safe reads, initial authorized catalog mutation, tile bytes, cache inventory, durable state와 read-only source data가 세 단계에서 동일해 `LOCAL_OCI_IMAGE_STATE_ROLLBACK_GATE=PASS`다. 이 rehearsal은 명시적으로 operator-directed `automatic=false`, `release_evidence=false`이므로 production traffic controller의 automatic rollback, signed rollout component 또는 최종 gate를 대신하지 않는다. inventory/compatibility status는 변경하지 않고 rollout/release readiness는 HOLD다. merge·manual release·signing·revision 4는 실행하지 않는다.
- 현재 PR #4 세 번째 Linux fast-gate 증분: 사용자 승인에 따라 local commits `f504e52`, `0be57d7`을 한 번의 push로 draft PR #4 branch에 반영했다. baseline 이후 새 workflow는 exact head의 pull-request `ci` run `32572714368` 정확히 1개, push/manual run 0개이며 active run 0이다. bounded test job은 fmt, Linux workspace all-target/all-feature Clippy `-D warnings`, workspace all-feature unit, documentation test와 internal OGC profile matrix를 모두 PASS했고 release-only 8개 job은 skipped됐다. local/remote divergence 0, worktree clean, PR은 draft/open이다. 이는 fast gate 증거이며 hosted OCI artifact/attestation·fuzz·distributed/component evidence를 만들지 않았으므로 release readiness는 HOLD다. 병합·manual release·exact-main signing·revision 4는 실행하지 않는다.
- 현재 local OCI current-source 증분: active Actions·revision 4/endurance·candidate process·TasteGeo container가 모두 0이고 PR #4는 draft/open, Rust worktree clean·remote보다 2 commits ahead임을 재확인했다. 새로 가용한 Docker daemon에서 pinned builder/runtime, vendored dependencies, locked/offline/network-none·read-only build로 local commit `0be57d7`의 runtime-only image를 만들었다. fixed non-root identity, read-only root, network none, all capabilities drop, no-new-privileges, read-only data, health 및 graceful SIGTERM exit 0이 PASS했다. 같은 image의 2-instance production-mount rehearsal에서 WMS/WFS/WMTS safe reads, authorized catalog writes, cache materialization, restart 후 tile/cache/state byte 안정성, read-only source 불변과 CPU/memory/PID 제한이 PASS했고 owned container는 0으로 정리됐다. 두 evidence 모두 `release_eligible=false`이므로 hosted artifact/attestation, registry final-image linkage, production OCI component와 전체 gate는 HOLD다. inventory/compatibility status는 변경하지 않는다. push·Actions·merge·manual release·signing·revision 4는 실행하지 않는다.
- 현재 차등 qualification harness 증분: 재개 preflight에서 필수 환경 10개, 분리된 reader/admin identity, source/Rust/data_dir 접근, 기준 HTTP, PostGIS 및 target-source version 일치가 값 비노출로 PASS했다. revision 4 task는 Ready·future trigger 없음·실제 관련 process 0이고 active Actions 0이다. 새 PowerShell process에서 성공한 known-differences `.ps1` 뒤 `$LASTEXITCODE`가 비어 matrix가 live 요청 전 false failure하던 결함을 재현해 child-script terminating-error+exact marker 판정과 cold-process self-test로 수정했다. 고정된 bounded release binary로 live differential 17/17·72 requests와 별도 reference-backed PostGIS parity가 PASS했고 parser 113/113, fmt, all-target/all-feature Clippy `-D warnings`, workspace all-feature unit/doc 및 automated security 80/80이 PASS했다. inventory 221·core unanalyzed/unclassified 0 및 matrix 17 automated/0 pending은 byte/status 변경 없이 재검증했다. Rust producer·운영 문서·ADR은 local commit `0be57d7`로 보존해 worktree가 clean이며 PR 원격보다 2 commits 앞선다. security external 3건과 clean immutable signed differential component는 없으므로 security·차등 release gate와 전체 readiness는 HOLD다. push·Actions·merge·manual release·signing·revision 4는 실행하지 않는다.
- 현재 PR #4 후속 로컬 검증 증분: 승인된 commit `797b038` push와 pull-request fast gate 정확히 1회(run `32566453874`) 이후 발생한 Unix symlink cleanup 실패는 local-only commit `f504e52`에서 수정됐다. 고정 Rust 1.88 Linux의 network-none·locked·offline 환경에서 workspace all-feature unit 및 documentation test 전체가 PASS했고, 내부 OGC matrix도 10/10 PASS했다. 외부 OGC 4건은 실제 CITE evidence 부재로 PENDING이며 전체 conformance gate는 HOLD다. `f504e52`는 별도 승인 전까지 push하지 않고 추가 Actions도 실행하지 않는다. 병합, manual release, exact-main signing 및 revision 4 내구시험은 실행하지 않는다.
- 현재 PR #4 두 번째 Linux fast-gate 증분: 승인된 local commit `797b038`을 draft PR #4 branch에 push했으며 feature push run 0, 새 exact-source pull-request fast gate 정확히 1회(run `32566453874`), manual run 0을 확인했다. fmt와 Linux full-target/full-feature Clippy `-D warnings`는 PASS했으나 workspace unit 단계에서 Unix directory symlink를 `remove_dir`로 정리한 테스트 cleanup 두 건이 `NotADirectory`로 실패해 hosted gate는 FAIL이다. assertion과 제품 경로의 실패가 아니며 Unix는 `remove_file`, Windows는 `remove_dir`를 사용하도록 교정했다. Windows fmt/Clippy/workspace all-feature unit/doc와 pinned Rust 1.88 Linux locked/offline release focused test 2/2가 PASS했고 local-only commit `f504e52`로 보존했다. 추가 push·rerun은 새 승인 전까지 하지 않으며 PR은 draft/HOLD다. 병합, manual release, exact-main signing 및 revision 4는 실행하지 않는다.
- 현재 PR #4 Linux fast-gate 보정 증분: `codex/release-evidence-hardening`의 84-file commit `1cf9bc0`을 push하고 draft PR #4를 만들었으며 feature push run 0, pull-request run 정확히 1회, manual run 0을 확인했다. 유일한 fast gate는 Unix `sync_directory_handle`의 `std::fs::File` import 누락으로 Clippy compile 단계에서 실패했다. import를 `cfg(unix)`로 제한해 로컬 수정하고 fmt, workspace all-target/all-feature Clippy `-D warnings`, workspace all-feature unit/doc, pinned Linux locked/offline release build와 restricted OCI runtime을 통과시킨 뒤 local-only commit `797b038`로 보존했다. 추가 push는 두 번째 fast gate를 자동 생성하므로 승인 전까지 PR은 draft/HOLD로 유지한다. 병합, manual release, exact-main signing 및 revision 4는 실행하지 않는다.
- 현재 final bundle identity-safe cleanup 증분: assembler가 materialize 성공 arm에서 directory-tree sync를 `?`로 실행해 sync 실패가 cleanup 분기를 우회하고, 다른 실패는 output path를 identity 확인 없이 재귀 삭제해 교체 디렉터리를 지울 수 있던 source-wiring 실패를 재현했다. 생성 직후 output directory identity를 캡처하고 materialize·tree sync·pre-READY identity 확인을 하나의 result로 결합하며, 실패 cleanup은 현재 path가 created identity일 때만 재귀 삭제하고 parent를 sync한다. 실제 output replacement는 보존한다. `SUPPLY-042`/`SUPPLY-043`과 ADR 0436으로 고정하지만 실제 외부 evidence나 bundle을 만들지 않는다.
- 현재 release evidence directory durability 증분: 열 개 gate report와 final bundle이 file `sync_all`만 수행해 crash 뒤 새 directory entry 존속을 증명하지 못하던 성공·cleanup·READY 세 source-wiring 실패를 재현했다. 공통 writer는 persisted identity 검증 뒤 parent directory를 실제 OS handle로 sync하고 identity를 다시 확인하며, identity-owned cleanup 삭제 뒤에도 parent를 sync한다. final assembler는 모든 artifact/file sync 이후 link-free bounded directory tree를 leaf-first로 sync하고 output parent까지 sync한 뒤에만 READY를 출력한다. Windows의 첫 read-only backup-semantics handle은 실제 hosted self-test에서 OS error 5를 재현해 성공 증거에서 제외하고 write-access handle로 수정했으며 실제 platform flush를 `SUPPLY-041`로 검증한다. `SUPPLY-038`~`SUPPLY-041`과 ADR 0435로 고정하지만 실제 외부 evidence나 PASS report는 만들지 않는다.
- 현재 immutable evidence ancestor-chain 증분: 공통 reader/digest/writer가 leaf symlink와 file identity drift는 거부하지만 상위 디렉터리가 symlink/junction이면 대상 경로를 그대로 추적하던 두 실패를 실제 junction으로 재현했다. 모든 bounded read/digest는 절대 경로의 상위 요소가 link가 아닌 directory인지 읽기 전·후 확인하고 verified writer는 create-new 전에 같은 검증을 수행한다. `SUPPLY-036`/`SUPPLY-037`과 ADR 0434로 고정하지만 실제 외부 evidence나 PASS report는 만들지 않는다.
- 현재 immutable evidence file-identity 증분: 공통 reader/digest가 같은 open handle의 bytes·length를 두 번 확인해도 경로가 동일 길이·동일 바이트의 다른 regular file로 교체되면 path identity drift를 놓치고, verified writer cleanup이 공격자가 교체한 경로를 삭제할 수 있던 세 실패를 재현했다. OS file identity를 open handle과 pre/post path에 결합하고 writer는 생성 identity와 persisted path를 비교하며 실패 cleanup도 현재 path가 그 identity일 때만 수행한다. `SUPPLY-033`~`SUPPLY-035`와 ADR 0433으로 고정하지만 실제 외부 evidence나 PASS report는 만들지 않는다.
- 현재 verified PASS-report writer 증분: 열 개 release gate가 create-new/write/sync를 각각 구현해 persisted bytes를 재확인하지 않고 write/sync/readback 실패 시 partial output을 남기던 공백을 same-length post-sync 변조와 source-wiring 실패로 재현했다. 공통 writer는 non-empty body를 create-new로 기록·sync·close한 뒤 exact body length ceiling의 double-pass reader로 byte identity를 확인하고, 생성 이후 실패하면 자신이 만든 경로만 제거하며 기존 output은 보존한다. acceptance, aggregate release, local rollout, component/final acceptance, migration/recovery, native/FFI, OCI, production distributed/rollout gate를 모두 연결하고 `SUPPLY-031`/`SUPPLY-032`, ADR 0432로 고정한다.
- 현재 final bundle materialized write-fidelity 증분: assembler가 source의 bounded double digest와 destination sync만 수행하고 실제 destination opaque bytes 및 final JSON을 재독하지 않아 손상·동시 변조를 READY 이전에 탐지하지 못하던 source-wiring 실패를 재현했다. 각 destination artifact는 write handle을 sync/close한 뒤 공통 two-pass bounded digest로 source digest와 비교하고, `final-bundle.json`도 sync/close 뒤 공통 bounded reader로 exact canonical bytes를 재확인한다. mismatch는 기존 전체 output cleanup으로 이어지며 `SUPPLY-030`과 ADR 0431로 고정한다.
- 현재 final PASS pre-persistence revalidation 증분: final gate가 artifact inventory를 마지막으로 확인한 뒤 captured semantic verification 동안 input/tree가 변해도 PASS output을 쓸 수 있고 component gate는 input/policy를 재확인하지 않던 공백을 source-wiring 실패로 재현했다. final gate는 semantic 검증 뒤 original input bytes와 전체 expected artifact set/captured bytes를 다시 검증하고, component gate는 input/policy를 재독해 exact bytes를 비교한 뒤 마지막 artifact inventory를 확인한다. `SUPPLY-029`와 ADR 0430으로 고정하며 실제 PASS report는 만들지 않는다.
- 현재 final/component verifier immutable digest 증분: 최종 인수 gate와 component gate가 입력 및 artifact를 별도 single-pass reader/hash로 처리해 동일 길이 rewrite를 탐지하지 못하던 실패를 재현했다. 공통 streaming digest helper는 같은 open handle에서 두 bounded pass의 digest·length를 비교하고 handle/path type·length를 재검증한다. final gate의 input·captured structured artifact·streamed artifact와 component gate의 input·policy·artifact inventory를 공통 read/digest 경로에 연결하며 기존 exact inventory·PASS-only create-new/sync 계약을 유지한다. `SUPPLY-027`/`SUPPLY-028`과 ADR 0429로 고정하지만 실제 final report를 만들지 않는다.
- 현재 immutable evidence same-length mutation 증분: 공통 bounded reader가 한 handle의 initial/final type·length만 비교해 동일 길이 in-place 변조를 탐지하지 못하고 final assembler의 structured intake가 별도 약한 reader를 사용하던 실패를 재현했다. 공통 reader는 첫 bounded read와 같은 handle의 두 번째 bounded digest pass를 비교하고 path/handle type·length를 다시 확인하며, assembler의 manifest와 materialized/confined structured input을 이 경로에 연결하고 confined parent chain도 read 후 재검증한다. `SUPPLY-025`/`SUPPLY-026`과 ADR 0428로 고정하지만 실제 component나 release evidence를 생성하지 않는다.
- 현재 final bundle copy ceiling 증분: assembler가 source artifact 초기 크기를 검사한 뒤 EOF까지 staging에 무제한 stream copy하여 동시 growth 시 128 MiB ceiling을 넘겨 읽고 쓴 뒤에야 mismatch로 거부하던 실패를 재현했다. copy와 second hash pass 모두 checked byte counter로 ceiling 초과 chunk를 hash/write 전에 거부하고 기존 create-new/sync/double-digest/전체 output cleanup을 유지한다. `SUPPLY-024`와 ADR 0427로 고정하지만 실제 signed component를 합성하지 않는다.
- 현재 complete release gate intake 증분: aggregate release-evidence, acceptance-binding 및 local rollout gate가 초기 bounded metadata 검사 후 직접 `read_to_end`하여 동시 growth 시 128 MiB/1 MiB ceiling을 넘겨 할당한 뒤에야 거부하던 실패를 재현했다. 기존 wrapper·ceiling·schema·persistence·exit 계약을 유지한 채 세 gate도 공통 ceiling+1 one-handle reader에 연결하고 source wiring으로 구 구현 복귀를 금지한다. `SUPPLY-023`과 ADR 0426으로 고정하지만 외부 measurement나 signature를 대신하지 않는다.
- 현재 production gate intake 증분: migration/recovery, native/FFI, OCI runtime, production distributed 및 production rollout gate가 선행 metadata 검사 뒤 path를 다시 무제한 추적 읽던 symlink·growth TOCTOU 공백을 실패 재현했다. 다섯 gate 모두 caller ceiling 아래 non-empty non-symlink regular file을 한 open handle에서 ceiling+1 byte로 제한해 읽고 handle/path type·length 불변성을 재검사하는 공통 intake를 사용한다. `SUPPLY-020`~`SUPPLY-022`와 ADR 0425로 고정하지만 실제 production 관측이나 서명을 대신하지 않는다.
- 현재 local rollout gate 증분: shadow/canary 판정 CLI가 입력을 무제한 추적 읽기하고 기존 advance/rollback/hold 진단을 overwrite하던 실패를 재현했다. stable non-empty non-symlink regular input·1 MiB 이하를 open-handle length 불변으로 읽고 모든 판정 output은 create-new/write-all/sync하며 기존 결과를 거부한다. `SUPPLY-018`/`SUPPLY-019`로 고정하지만 production rollout 관측을 대신하지 않는다.
- 현재 acceptance-binding gate 증분: final source/image/measurement/distributed-node binding gate가 input을 무제한 추적 읽기하고 validated report를 overwrite하던 실패를 재현했다. stable non-empty non-symlink regular input·1 MiB 이하를 open-handle length 불변으로 읽고 validated output은 create-new/write-all/sync하며 기존 결과를 거부한다. `SUPPLY-016`/`SUPPLY-017`로 고정하지만 암호 검증이나 외부 관측을 대신하지 않는다.
- 현재 aggregate release-evidence gate 증분: 성능·내구·fault 최종 gate가 `--output` 지정 시 HOLD/FAIL도 기록하고 기존 파일을 덮어쓰며 raw input을 무제한 `fs::read`하던 release-chain 결함을 실패 재현했다. 입력은 stable non-empty non-symlink regular file·128 MiB 이하로 제한하고 PASS만 create-new/write-all/sync로 보존하며 HOLD/FAIL은 출력 파일을 만들지 않는다. `SUPPLY-014`/`SUPPLY-015`로 고정하되 실제 86,400초 증거를 합성하지 않는다.
- 현재 production handoff negative-verifier 증분: independent verifier의 positive path와 단일 digest mismatch만으로는 strict transfer 계약의 전체 범위를 증명하지 못하므로 duplicate manifest key, unexpected seventh file 및 input+manifest digest를 함께 다시 계산한 source identity drift를 별도 실패 회귀로 추가한다. 네 변조 유형 모두 `SUPPLY-013`에서 fail-closed하며 release evidence를 만들지 않는다.
- 현재 production release-input handoff 증분: 다섯 외부 gate template을 개별 복사하면서 source/image identity 불일치나 미관측 입력의 증거 오인이 생길 수 있던 공백과 manifest digest가 독립 소비되지 않던 결함을 실패 재현했다. exact clean source에서 OGC·distributed·OCI·rollout·migration 입력과 deterministic manifest 1개를 새 외부 디렉터리에 만들고, 별도 verifier가 strict duplicate-free JSON, exact 6-file/hash/identity, 네 typed gate의 exit 3/HOLD·report 미생성, OGC report bytes/hash 0 및 검증 중 불변성을 publication 전에 재확인한다. overwrite/in-tree/dirty-source와 한 바이트 변조를 거부하며 `SUPPLY-013`으로 회귀한다. 생성본은 보존하고 실제 관측은 별도 복사본에 기록한다. 이 도구는 PASS·서명·Actions·revision 4를 만들거나 실행하지 않는다.
- 현재 authenticated environment preflight 증분: 공용 checker가 핵심 6개만 검사하고 role differential 필수 변수 4개를 누락해 `.env`에 존재하는 값을 process-scope 검사에서 누락으로 오판할 수 있던 결함을 실패 재현했다. checker는 동일 bounded loader로 총 10개 이름과 두 reader/admin identity 쌍의 distinct boolean을 값 비노출로 검사하며 Phase 0 skip-external 경로도 정적 disclosure policy를 회귀한다.
- 현재 hosted-build PASS-report 연결 증분: production workflow는 writer→generic gate→signature 순서를 이미 강제하지만 writer self-test가 nested artifact를 실제 component gate에 통과시키지 않는 간접 검증 공백을 실패 재현했다. self-test가 four-check PASS report를 실제 생성·검증하고 동일 report를 independent signature-input verifier에 전달한다. workflow는 재실행하지 않으며 current-source hosted evidence는 HOLD다.
- 현재 hosted-build control-detail 증분: fixed component가 build evidence 및 SBOM manifest를 digest/count만 서명하고 network build controls와 28 subject path/bytes/hash record를 직접 materialize하지 않던 공백을 실패 재현했다. producer는 strict accepted documents 전체를 clean-build/sbom-provenance artifact에 넣고 publish 전 exact 비교한다. 기존 exact-main run은 재실행하지 않으며 새 source의 hosted signature는 HOLD다.
- 현재 security control-detail 증분: fixed component가 automated case IDs, fuzz tree digest와 DIST/FFI report digest만 서명하고 complete 52-case matrix, fuzz file inventory 및 strict external report records를 직접 materialize하지 않던 공백을 실패 재현했다. producer는 accepted matrix/supply subset, 두 hosted tree의 portable file records와 distributed/native-FFI reports 전체를 fixed artifacts에 넣고 publish 전 exact 비교한다. 실제 DIST/FFI/fuzz 결합 signature는 HOLD다.
- 현재 differential control-detail 증분: fixed component가 matrix/policy digest, case IDs 및 aggregate count만 서명하고 complete case contract, per-case request observation, DIFF-016 cancellation contract와 known-difference records를 직접 materialize하지 않던 공백을 실패 재현했다. producer는 accepted documents와 execution의 nested records를 core/cancellation/policy artifact에 넣고 publish 전 exact 비교한다. 실제 새 clean-source live qualification/signature는 HOLD다.
- 현재 OGC conformance control-detail 증분: fixed component가 내부 case ID와 외부 report hash/size/suite 일부만 서명하고 내부 service/version/operation/runner/crate/test 및 외부 service/version/path 전체 manifest record를 직접 materialize하지 않던 공백을 실패 재현했다. producer는 accepted matrix의 mapped internal records와 manifest의 external records를 다섯 service artifact에 넣고 immutable snapshots와 exact 비교한다. 실제 CITE reports/signature는 HOLD다.
- 현재 OCI runtime control-detail 증분: fixed component가 typed input digest와 runtime/mount/read-write/shutdown aggregate만 서명하고 immutable/non-root/read-only/network hardening, mount integrity/restart, health/termination control 및 적용 policy를 직접 materialize하지 않던 공백을 실패 재현했다. producer는 gate가 PASS한 동일 input의 모든 policy/evidence field를 여섯 check artifact에 의미별로 넣고 publish 전 exact 비교한다. 실제 production OCI observation과 서명은 HOLD다.
- 현재 migration/recovery control-detail 증분: fixed component가 typed input digest와 aggregate item/duration/RPO만 서명하고 operation observation digest·errors·integrity·duration, source read-only/isolated target와 실제 cardinality/RTO/RPO policy를 materialize하지 않던 공백을 실패 재현했다. producer는 complete four-operation controls를 다섯 check artifact에 직접 넣고 typed input과 exact 비교한다. 실제 production migration/recovery와 서명은 HOLD다.
- 현재 rollout control-detail 증분: fixed component가 typed input digest와 sample/recovery aggregates만 서명하고 stage observation digest·mismatch/error/security counters, rollback trigger/restored image/readiness/state/post-read와 양쪽 state digest를 materialize하지 않던 공백을 실패 재현했다. producer는 gate가 PASS한 동일 input의 complete shadow/canary/rollback/state controls와 policy threshold를 네 check artifact에 직접 넣고 publish 전 exact 비교한다. 실제 production rollout과 서명은 HOLD다.
- 현재 distributed control-detail 증분: fixed component가 typed input digest와 aggregate counters만 서명하고 실제 node/failure-domain, identity/edge, shared-state, failure/partition, rollback 관측은 materialize하지 않던 공백을 실패 재현했다. producer는 gate가 PASS한 동일 snapshot의 세부 정책·관측을 다섯 check artifact에 직접 넣고 publish 전 typed input과 exact 비교한다. synthetic omission/detail-binding 회귀는 PASS하지만 실제 `DIST-001`은 HOLD다.
- 현재 FFI-001 source-binding 증분: schema 1의 모호한 단일 inventory digest를 schema 2의 Cargo.lock·unsafe/FFI inventory·native-source inventory 세 actual byte binding으로 강화했다. release intake는 외부 PASS report의 세 digest를 현재 clean source에서 독립 재계산하며 schema 1과 drift를 거부한다. clean-source preparation tool은 감사 전 HOLD-safe 입력만 만들고 관측·서명·검증을 채우지 않는다. 실제 독립 감사는 계속 HOLD다.
- 현재 distributed-runtime component 증분: 기존 schema-2 production distributed gate의 실제 PASS를 clean exact source에서 재평가해 fixed `node-independence/identity-edge/shared-state/failure-partition/automatic-rollback` 5-check component로 조립하는 producer를 추가했다. input/report/source 불변성과 source/image/deployment/identity/edge/previous-image/cardinality를 재검증한다. synthetic policy/independent-verifier 회귀만 PASS하며 실제 `DIST-001` 관측과 서명은 HOLD다.
- 현재 production rollout component 증분: legacy local rollout 판정을 release evidence에서 분리하고 exact source, candidate/previous image, deployment, traffic policy와 rollback 전후 state digest에 결합한 typed production gate를 추가했다. shadow/canary regression은 FAIL, 미관측은 HOLD이며 automatic immutable rollback·readiness·state integrity·post-read를 모두 충족한 PASS만 보존한다. clean producer는 원본 input을 재평가하고 fixed 4-check component로 조립한다. 실제 production traffic 관측과 서명은 HOLD다.
- 현재 OCI runtime component 증분: exact hosted archive/evidence와 release-ineligible local production-mount rehearsal 사이 공백을 typed production contract로 분리했다. source/final image/archive/environment/data/cache/state에 결합된 3-state control은 최소 2 instances, safe read/write, immutable/non-root/read-only/network isolation, mount integrity/restart stability, health/graceful termination을 요구하며 violation은 FAIL, 미관측은 HOLD다. clean producer는 hosted archive/tree와 production input/report를 재검증해 fixed 6-check PASS-only component를 만든다. 실제 production input과 signature는 HOLD다.
- 현재 migration/recovery component 증분: local rehearsal의 `release_evidence=false` marker를 승격하지 않고 exact source/image와 data-dir inventory·migration plan·backup policy·recovery environment에 결합된 typed production intake를 추가했다. regression은 FAIL, 미관측은 HOLD, PASS만 보존한다. clean-source producer는 detached report를 신뢰하지 않고 원본 input을 재평가·snapshot/recheck하여 fixed `data-dir-migration/backup/restore/rollback/rto-rpo` 5-check PASS-only component로 조립한다. 실제 production input과 서명은 HOLD다.
- 현재 security component 증분: security matrix가 actual `DIST-001` production-distributed PASS report와 independent `FFI-001` native/FFI PASS report를 exact source/image에 결합해 all-or-none으로 소비하도록 보완했다. strict verifier는 bounded non-link/duplicate-free JSON, exact schema·decision·digest·cardinality·scope·counter·independent verified-auditor 불변식을 재검증한다. complete 80 automated+3 external matrix만 fixed 5-check PASS-only security component로 조립하며 synthetic verifier/assembler/policy/overwrite 회귀만 PASS했으므로 실제 DIST/FFI 입력·component 서명 전에는 HOLD다.
- 현재 OGC release-gate 증분: 내부 10개 conformance 계약은 계속 PASS하며, 외부 TEAM Engine TestNG/CTL/EARL XML 4개를 exact source commit·candidate image·runner environment·suite identity·byte length·SHA-256에 결합하는 fail-closed intake를 추가했다. DTD/외부 entity를 금지한 bounded parser는 positive pass와 zero skipped/not-tested/warning/failure만 허용하고, 실제 WMS/WFS/WMTS/WCS CITE report와 signed component evidence가 생길 때까지 gate는 HOLD다.
- 현재 OGC component 증분: strict manifest와 raw report를 재검증한 complete 10-internal/4-external matrix만 exact source/image에 결합된 `ows-common`, `wms`, `wfs`, `wmts`, `wcs` 다섯 distinct check로 materialize하고 fixed generic policy gate가 PASS-only report를 생성한다. synthetic cardinality/policy/overwrite self-test는 PASS지만 실제 CITE 4개와 component signature가 없으므로 release 상태는 HOLD다.
- 현재 OGC signature-input 증분: assembler self-test의 실제 5-check report를 독립 component signature verifier의 동일 identity/fixed-policy 검사 경로에 직접 넣어 PASS를 확인하고 check 1개 제거는 거부한다. 이는 형식·정책 연결 회귀일 뿐 서명이나 외부 관측을 합성하지 않으며, 실제 CITE report·Cosign bundle·독립 암호 검증 전에는 계속 HOLD다.
- 현재 differential component 증분: known-difference의 승인·대기·해소 상태를 strict machine policy로 고정하고, 새 clean immutable source와 digest-verified prebuilt candidate binary에서 전체 17-case/72-request live matrix와 별도 reference-backed PostGIS parity를 정확히 한 번 실행해 fixed 5-check PASS-only report로 조립하는 producer를 추가했다. nested capture의 unbound debug rebuild를 금지하며 synthetic assembler/signature-input/binary-mismatch self-test만 실행했으므로 새 exact-source live report와 서명 전에는 차등 component가 HOLD다.

## 운영 원칙

- 환경 값과 비밀정보는 저장소, 로그, fixture 및 보고서에 기록하지 않는다.
- 기준 동작은 Java 소스, 공식 규격, 기준 서버 응답 및 기존 테스트로 확인한다.
- 기능은 분석 → 계약 → 구현 → 검증 → 검토 → 기록 순서로 진행한다.
- 종료 조건을 증명하지 못한 항목은 완료로 표시하지 않는다.

## 현재 연속 실행 체크포인트

- 2026-08-22 security component checkpoint: 지정 문서·환경·중복 실행을 비노출 재감사한 뒤 external report intake의 구조적 영구-HOLD를 해소했다. 새 verifier와 matrix routing은 DIST/FFI 두 PASS report를 같은 source/image에 묶고 부분·cross-bound·회귀·불완전 scope를 거부한다. 새 writer는 complete 52-case execution과 signed hosted fuzz tree 및 두 report의 불변 bytes를 `attack-matrix/hosted-fuzz/vulnerability-scan/native-ffi-audit/distributed-controls`에 결합한다. actual external evidence는 생성하지 않았고 exact-main Actions와 revision 4를 시작하지 않았다.
- 2026-08-22 differential component checkpoint: 필수 문서·환경·중복 실행을 재감사해 task idle, endurance/Actions 관련 실행 0을 확인한 뒤 live 요청을 반복하지 않고 component producer 공백을 보강했다. strict known-difference policy는 pending·expired approval을 거부하고 resolved DIFF-009/016을 live case에 결합한다. 새 writer는 clean source/image/reference/fixture/runner identity 아래에서만 전체 matrix와 PostGIS runner를 1회 실행하도록 하며 self-test의 5-check report가 generic policy와 독립 signature verifier를 통과하고 missing-check/overwrite를 거부했다. 실제 새 source 실행과 signature는 HOLD다.
- 2026-08-22 OGC component 재개 체크포인트: 지정 문서 6개와 최신 evidence를 재감사하고 필수 환경·역할 변수, 경로, target/source version, configured reference/PostGIS를 비노출 PASS로 확인했다. revision 4 task는 `Ready`/future trigger false/관련 process 0, active Actions 0이다. 이미 완료된 exact-main workflow와 live differential을 반복하지 않았다. strict CITE intake와 complete-matrix 5-check component assembler가 PASS하고 그 report를 독립 signature verifier의 fixed identity/check-set 경로에 직접 연결했으며 missing-check rejection도 PASS했다. 실제 CITE 4개·Cosign bundle·독립 암호 검증은 HOLD다. 다음 자동 순서는 실제 관측을 합성하지 않고 남은 component producer/verification 공백을 감사하는 것이다.
- 2026-08-22 verifier portability 증분: 환경·서비스·중복 실행 preflight와 release evidence를 재감사해 external `DIST-001`, `FFI-001`, operator-manual revision 4가 실제 입력 부재로 HOLD임을 재확인했다. 그동안 안전하게 진행 가능한 highest-priority 결함으로 Windows CRLF에서 hosted build-trace policy가 literal continuation 뒤 CR을 잘못 해석하던 실패를 테스트로 재현하고 LF/CRLF 공통 fail-closed matcher로 수정했다. automated security 49/49 PASS 후 inventory와 ADR 0402를 갱신한다. 다음 순서는 full Rust 품질 gate와 문서 결정론 검증을 마친 뒤, 외부 DIST/FFI 입력이 없으면 production observation 준비 도구의 다음 실제 공백을 계속 감사하는 것이다. Actions와 revision 4는 시작하지 않는다.
- 2026-08-22 exact-main manual release 완료: PR #3 merge revision `e2b12baf63a3`의 승인된 manual run `32545776531`을 정확히 1회 실행해 9개 release job과 12개 artifact를 확보했다. 독립 Cosign 검증, signed subject 37개 byte binding, hosted-build 6-file exact 재현, distributed 2-file exact 재현, license source ZIP 570-entry content 재현 및 security automated 49+hosted fuzz 1 PASS를 확인했다. 다음 자동 순서는 workflow 재실행이나 revision 4 시작이 아니라 실제 production distributed observation `DIST-001`, 독립 unsafe/FFI semantic audit `FFI-001`, 나머지 7개 component 및 immutable final bundle 입력을 순차 확보하는 것이다. revision 4는 운영자 수동 `MANUAL/HOLD`로 유지한다.
- 2026-08-22 exact-source hosted 재결합 시작: 승인된 Rust 릴리스 변경과 `assets/`를 clean commit `97c336c7ebfa`로 push했다. 로컬 Phase 0/PostGIS/Rust/live differential/container/security/inventory pre-commit gate는 PASS다. 현재 push Actions의 test·supply-chain·network-isolated build 결론을 확인한 뒤 동일 branch를 workflow_dispatch로 정확히 한 번 실행해 hosted fuzz, signed hosted/license component와 two-node aggregate artifact를 생성하고 독립 검증한다. revision 4는 수동 HOLD이며 실행하지 않는다.
- 2026-08-21 local immutable rollback 증분: distinct previous hosted/current local image ID와 matched data/cache/state를 사용한 previous→current→previous restricted OCI 리허설이 tile/cache/state/source-data byte stability, health와 graceful cleanup을 PASS했다. 이 결과는 operator-directed local diagnostic라 `automatic_rollback=false`, `release_eligible=false`다. 잔여 순서는 release 변경의 clean commit/push, exact-source hosted artifact 독립 검증, registry digest/signature와 production traffic controller 자동 rollback 실연이다.
- 2026-08-21 production mount/restart/tile-cache 증분: restricted OCI 두 인스턴스가 read-only data와 writable cache/state, CPU/memory/PID/init 제한에서 safe read 10건, authorized catalog mutation 5건, durable recovery를 PASS했다. 실제 GeoTIFF-backed WMTS PNG를 cache mount에 materialize하고 fresh restart 뒤 tile/cache/state/source-data byte stability 및 graceful cleanup을 증명했다. local dirty-worktree evidence는 release-ineligible이다. OCI 잔여 순서는 clean exact-source hosted 반복, registry volume/image digest와 immutable previous-image+matched state rollback이다.
- 2026-08-21 local OCI blocker 해소: Docker engine 재가용성을 확인하고 current worktree 전체를 pinned/locked/network-isolated release build한 뒤 restricted runtime-only image의 non-root, read-only root, network none, cap-drop, no-new-privileges, health, graceful SIGTERM과 archive hashing을 실제 실행으로 PASS했다. 도구는 cleanup 실패를 PASS 뒤 숨기지 않으며 static policy가 동일 계약을 고정한다. dirty source 결과는 `release_eligible=false`로 유지한다. 다음 순서는 release 변경의 commit 범위를 확정해 clean exact source를 push하고 hosted OCI/artifact/attestation을 새로 생성하는 것이다.
- 2026-08-21 재개 preflight와 source publication 경계: 필수 환경·역할 변수, 경로 권한, target version, configured reference/PostGIS는 비노출 검사상 PASS다. revision 4 task는 idle/수동 `MANUAL/HOLD`, 관련 process 0이고 GitHub Actions active run도 0이다. 과거 hosted artifact는 현재 변경 전 source binding이므로 재사용하지 않는다. 다음 의존 단계는 mixed Rust worktree에서 release 구현 파일만 확정 commit/push한 뒤 그 exact source의 hosted build·restricted OCI·fuzz·two-node artifact를 새로 생성하고 독립 검증하는 것이다. 별도 brand `assets/`는 사용자 확인 없이 stage하지 않는다.
- 2026-08-21 WMTS RESTful vertical slice: 실행 가능한 REST GetTile/GetFeatureInfo 경로와 truthful `ResourceURL`을 공통 KVP/보안/캐시/렌더 경계에 연결했다. reference-backed REST GetTile 2건을 `DIFF-017`로 추가해 전체 automated live matrix가 17/17 runner·72 requests·pending 0으로 PASS했다. 기준 진단 확장이 REST FeatureInfo body를 가로채는 동안 해당 live body parity는 HOLD로 남기고 단위·HTTP lowering 증거만 인정한다. 다음 자동 작업은 남은 Capabilities 계약 7건을 구현 기능과 reference-only 범위로 분해하고, 새 source commit에 hosted/OCI/component evidence를 재결합하는 것이다. revision 4는 수동 `MANUAL/HOLD`이며 자동 시작하지 않는다.
- 2026-08-21 DIFF-009 해소 및 current-worktree 재검증: 기준 GeoServer의 WFS 2.0 `GetFeatureWithLock` fixed StoredQuery를 동일 bounded identity로 KVP/XML 실행한 결과 두 요청 모두 HTTP 400 `InvalidParameterValue`/`STOREDQUERY_ID`였고 lock은 생성되지 않았다. 후보도 datastore·lease 전에 같은 의미로 거부하도록 교정했고 16개 automated live runner·70 requests 전체가 current worktree에서 PASS, pending 0이다. 승인 대기 known difference는 0건이며 일반 GetFeature fixed StoredQuery와 Query 기반 잠금은 유지한다. 이 Rust 변경으로 이전 `0aa2a28` hosted/qualification/endurance source binding은 현재 source의 release evidence가 아니므로, 새 commit의 hosted·qualification 증거를 다시 생성해야 한다. 장시간 작업은 자동 시작하지 않는다.
- 2026-08-21 revision 4 실행 책임 분리: 사용자 결정에 따라 Codex의 자동 시작·승인 대기 작업에서 86,400초 예약 실행을 제거하고 `docs/operations/revision4-manual-endurance.md`의 운영자 수동 절차로 이관한다. 기존 실패 증거와 16GiB start/4GiB runtime fail-closed 계약은 유지하며 endurance gate는 completed summary가 제출될 때까지 `MANUAL/HOLD`다. 다음 자동 작업은 live endurance 부하를 시작하지 않고 독립적인 component evidence, production rollout/distributed 및 복구 입력의 미해결 항목을 계속 감사·구현하는 것이다.
- 2026-08-21 revision 4 최신 zero-state 실행 실패 보존: 사용자 승인으로 정확히 한 번 시작한 실행은 17,880초·sequence 298·39,481 pair까지 reference/candidate 오류 0, candidate start 1, readiness와 source/qualification binding을 유지했지만 host free memory가 시작 18,371MiB에서 3,848MiB로 내려가 4,096MiB runtime floor를 위반해 fail-closed 종료됐다. candidate RSS peak는 약 42MiB, growth 0이므로 후보 누수가 아니라 외부 호스트 메모리 압력이다. `completed=false`, summary 부재, task `Ready`/last result 1, runner/candidate process 0을 확인했고 checkpoint와 비민감 분류를 별도 failure evidence로 byte-exact 보존했다. 이어 붙이기·자동 재실행·임계값 완화는 하지 않는다. 다음 zero-state 실행은 운영자가 수동 runbook에 따라 호스트의 장시간 메모리 소비원을 정리하고 16GiB start headroom뿐 아니라 24시간 동안 4GiB runtime floor를 유지할 조건을 확보한 뒤 직접 수행한다.
- 2026-08-21 revision 4 실행 중: 전체 preflight PASS와 사용자 명시 승인 뒤 예약 작업을 정확히 한 번 시작했다. 첫 checkpoint는 sequence 1, 60초·131 pair, candidate start 1, 4-workload/aggregate/sample cardinality 정상, 양쪽 오류 0, readiness·16GiB start/4GiB runtime memory·source/binary/qualification binding 유지다. final summary 전까지 source/binary/reference/data_dir/PostGIS/build를 동결하고 다른 live runner를 실행하지 않는다. 다음 작업은 checkpoint의 sequence·elapsed·pair cardinality·zero-error·readiness·memory·source binding만 읽기 전용으로 관찰하며, 실패 시 자동 재실행 없이 checkpoint/log를 별도 보존하는 것이다.
- 2026-08-21 source/binary 연속성 구현 완료: 다음 86,400초 runner는 newest qualification manifest를 자동 고정하고 source HEAD·candidate·patch·5개 qualification artifact digest를 시작 전 및 매 checkpoint 검증한다. summary의 path-free `source_binding`과 resume exact-match 계약, synthetic 3종 mutation 및 실제 manifest를 사용하는 evidence-불변 preflight가 PASS했다. 다음 실행의 첫 checkpoint에서 이 binding 필드와 기존 zero-state·zero-error·cardinality·readiness·memory 조건을 함께 확인한다.
- 2026-08-21 새 zero-state 실행 직전 HOLD: 예약 action의 16GiB start/4GiB runtime memory 계약, idle/no-future-trigger/no-listener 상태, 현재 16GiB 이상 free memory, 필수 환경·경로·reference·PostGIS, qualification source/candidate/patch/deployed-JAR/artifact byte binding이 모두 재검증됐다. 이전 실패 증거는 보존됐고 자동 실행은 없다. 사용자 지시에 따라 명시적 시작 승인 전에는 task를 호출하지 않는다. 승인되면 직전 동일 preflight를 한 번 더 수행하고 task를 정확히 한 번 시작한 뒤 첫 원자 checkpoint의 revision 4·zero-state·zero-error·cardinality·readiness·memory를 확인한다.
- 2026-08-21 revision 4는 65,400초·143,105 pair·양쪽 오류 0 상태에서 host free memory가 4,096MiB runtime floor보다 81MiB 낮아져 실패했다. final summary는 없고 checkpoint/분류는 별도 실패 디렉터리에 보존했으며 이어 붙이거나 자동 재실행하지 않는다. 후보 readiness와 낮은 RSS/무성장은 정상이므로 서비스 수정 대신 시작 headroom과 실행 중 floor를 분리했다. 새 하네스 계약은 `MinimumStartFreeMemoryMiB 16384`와 `MinimumFreeMemoryMiB 4096`을 checkpoint에 함께 결합하며 preflight가 기존 증거를 변경하거나 listener를 만들지 않는 회귀를 PASS했다. 비밀번호 인수 없이 기존 principal의 대화형 credential만 받는 `update-endurance-scheduled-task.ps1`과 idempotence·duplicate/resume/wrong-floor 거부 회귀도 PASS했다. 다음 순서는 updater를 `-Apply`로 한 번 실행해 action을 갱신하고, 실제 free memory 16GiB 이상·중복 process 0·기존 qualification/source/binary binding을 다시 확인한 뒤 사용자 명시 실행으로만 새 zero-state 작업을 한 번 시작하는 것이다.
- 2026-08-20 실행 중 안전한 component 감사: fixed policy의 9개 중 current-source signed report는 hosted-build/license-review 2개뿐이며 나머지 7개는 실제 외부 관측이 선행돼야 한다. 두 기존 report의 structured verification output도 최종 acceptance-binding/release-policy/release-evidence digest를 필수로 결합하므로 24시간·production 관측 전에 placeholder digest로 생성하지 않는다. revision 4 중에는 Rust source/workflow와 live 시스템을 동결하고 저장 evidence inventory 및 checkpoint만 읽는다. 완료 뒤 같은 source/binary/image binding으로 release-evidence를 생성한 다음 실제 PASS component report를 의존성 순서대로 서명·검증·조립한다.
- 2026-08-20 revision 4 실행 중: 병렬 qualification manifest와 action/binary/environment preflight가 모두 PASS한 뒤 86,400초 예약 작업을 정확히 한 번 시작했다. 첫 checkpoint는 revision 4, 60초·136 pair, candidate start 1, 양쪽 오류 0, readiness/memory requirement 유지이며 task는 `Running`이다. final summary 전에는 reference/data_dir/PostGIS/candidate/build를 변경하거나 live 부하를 겹치지 않고 checkpoint의 revision·sequence·cardinality·zero-error·readiness·memory 불변식만 읽는다. 오류 1건 또는 조건 위반 시 즉시 실패 증거로 격리하고 이어 붙이지 않으며 원인을 해결한 뒤에만 새 zero-state를 고려한다.
- 2026-08-20 reference raster cache 근본 수정 완료 및 재시작 대기: 단일-worker 완화 뒤 revision 4가 3,176초·7,377 pair의 WMS media 오류로 다시 실패해 sequence 53 checkpoint/log를 별도 보존했다. WCS와 WMS stack의 공통점에서 ImageN 0.9.2 tile key가 32-bit owner hash와 tile 좌표만 사용해 transient RenderedImage 충돌 시 다른 Raster를 반환하는 결함을 확인했다. weak identity/stable owner ID/Comparable tile key replacement, 원본 실패 재현, 동시 회귀, ABI·archive·두 번 연속 reproducible JAR gate를 구현하고 reversible backup과 함께 배포했다. 원래 7-worker 설정을 복구한 최종 상태에서 WMS 10,000·WCS 10,000·혼합 4,000·paired 300초 745 pair가 오류 0으로 PASS했고 `final-20260820T032449Z` manifest에 current source·후보 binary·배포 digest·두 실패 checkpoint를 결합했다. 다음 순서는 task/owned process/action/free-memory/reference/PostGIS/binary identity를 재확인하고 revision 4 zero-state 86,400초를 정확히 한 번 시작한 뒤 reference/data_dir/build를 동결하는 것이다.
- 2026-08-20 current-source hosted 재검증: run `32267620720`의 hosted-build component를 새 격리 디렉터리에 내려받아 네 fixed check report byte 재생성과 pinned Cosign report 직접 검증을 PASS했다. 같은 source의 fuzz 3-target, node-a/node-b와 aggregate 서명을 직접 검증하고 distributed evidence/binding을 node 원본에서 exact bytes로 재조립했다. 이 작업은 저장 artifact만 읽었으며 workflow를 재실행하거나 revision 4 runtime에 요청하지 않았다. 다음 component 조립은 86,400초 및 production observation 입력이 생성된 뒤 current source/image binding으로 수행한다.
- 2026-08-20 이전 실행 중 안전 작업 기록: 당시 revision 4에는 추가 live 요청·build·restart를 하지 않고 읽기 전용 checkpoint 관찰과 문서 정합화만 수행했다. DIFF-016을 runner의 4-request count marker와 함께 기계 판독형 matrix의 `automated-live` case로 연결했으며 matrix의 유일한 pending은 owner 승인 대상 DIFF-009다. 해당 revision 4는 이후 reference raster 오류로 실패했으므로 더 이상 실행 중이 아니다.
- 2026-08-20 revision 4 WCS 직렬화 시도 기록: sequence 249 WCS 실패 뒤 단일 worker에서 WCS 10,000·혼합 4,000·paired 300초 740 pair가 오류 0이라 새 작업을 시작했지만, 그 작업도 WMS에서 동일 bounds 계열 오류로 실패했다. 직렬화는 완화일 뿐이며 위 collision-safe patch와 원래 7-worker qualification으로 대체됐다.
- 2026-08-20 current-source hosted gate: Rust `0aa2a28`의 push/manual Actions가 모두 성공했고 manual 9개 job에서 test, supply-chain, fuzz, network-isolated/restricted OCI, two-node aggregate, hosted-build 및 license-review component를 PASS했다. license artifact를 별도 디렉터리에 다운로드해 exact source, 4-check fixed policy, report byte reproduction과 Cosign direct signature를 독립 검증했다. 다음 hosted 작업은 이 source/image에 결합할 나머지 7개 signed component와 immutable final bundle이며, 완료 증거 전까지 전체 acceptance는 HOLD다.
- 2026-08-20 DIFF-016 종료 및 다음 단계: decorated JDBC store를 `Wrapper.unwrap`하고 모든 `execute*`를 추적하는 DataSource 프록시와 probe-header 전용 Jetty transport watcher를 결합했다. WFS 1.1 bounded feature-read에서 reference/candidate의 실제 lock wait·disconnect cancellation·follow-up recovery가 최종 JAR/원복 datastore 설정으로 두 번 연속 PASS했다. 다음 순서는 owned process 0, task `Ready`, configured reference/PostGIS, 10GiB 이상 free memory와 revision 4의 86,400초·zero-error·SkipBuild·no-resume action을 재검사한 뒤 예약 작업을 정확히 한 번 시작하는 것이다.
- 2026-08-19 signed component 진전: current hosted source/image에 결합된 license-review component를 GPL/NOTICE, dependency license 357개, exact corresponding-source 528항목의 네 distinct artifact로 생성해 local fixed-policy gate 4/4 PASS를 확보했다. strict hosted build binding과 duplicate/splice/overwrite 거부를 포함하고 workflow-dispatch에 pinned cargo-deny/Cosign 생성·서명·보존 job을 연결했다. 새 exact-source hosted run과 독립 로컬 Cosign verification 전에는 signed component PASS로 계산하지 않는다.
- 2026-08-19 DIFF-016 해소 구현: 기준 GeoServer 3.0.0/GeoTools 35.0용 검증 전용 cancellation 확장을 구현하고 4개 lifecycle 단위시험, JAR 구조 및 install/audit/rollback/upgrade deployment fixture를 PASS했다. 첫 live 재시작은 webapp wrapper classloader에서 Jetty 구현이 숨겨져 WFS가 query 전에 실패하는 것을 재현했고, Servlet API로 얻은 container classloader를 사용하도록 최소 교정했다. 해시 검증 upgrade로 실제 JAR을 새 build와 exact 일치시켰으며 새 JVM 로드를 위한 통상 방식 재시작이 필요하다. 재시작 직후 live lock-wait probe에서 reference/candidate의 lock 관측·disconnect cancellation·follow-up recovery 3항목을 모두 확인하고, PASS일 때만 DIFF-016을 닫는다. 실패 시 extension load와 Jetty close event부터 진단하며 timeout이나 waiver로 계약을 완화하지 않는다.
- 2026-08-19 재개 감사에서 필수 환경변수 6개와 authenticated identity 변수 4개, source/Rust/data_dir 접근 및 Rust 쓰기, configured reference HTTP와 PostGIS 연결을 비밀·URL·host·경로·연결 문자열 비노출로 재확인했다. Rust `40f4e7d`는 clean/upstream exact이고 push/manual Actions가 모두 성공했다. manual artifact를 새 격리 디렉터리에 내려받아 pinned Cosign 3.0.6으로 hosted-build report와 fuzz/node-a/node-b/aggregate 네 manifest를 직접 검증했고, fixed hosted-build policy report와 two-node aggregate를 byte-for-byte 재생성해 PASS했다. DIFF-016 재실행은 candidate cancellation/follow-up PASS, reference disconnect cancellation false를 동일 재현했으므로 HOLD를 유지한다. 예약 작업은 올바른 86,400초 zero-state 계약으로 `Ready`, 관련 process 0이지만 free memory가 10GiB fresh-start 기준보다 낮아 시작하지 않는다.
- 외부 release gate 재감사에서 필수 환경·경로, configured reference와 PostGIS는 비노출 검사상 접근 가능하고 same-identity 변수 4개도 모두 존재한다. 영속 전송 정책으로 PostGIS reference differential은 PASS했지만 reference reader/admin Authorization이 동일해 role differential은 HOLD다. endurance task는 `Ready`/last result 1·process 0이고 free memory는 10GiB fresh-start 기준 미만이므로 86,400초 측정을 중복 또는 저메모리 상태에서 시작하지 않는다. GitHub Actions billing은 실제 runner 성공으로 해소됐고 current exact-commit push/manual 및 10개 hosted artifact의 독립 검증까지 PASS했다.
- signed hosted-build component 증분은 exact build/runtime/SBOM bytes와 workflow job success를 네 fixed check artifact로 만들고 `component-evidence-gate` PASS report를 pinned Cosign으로 서명하는 manual job을 추가했다. strict JSON/subject/signature/path/source 검증, create-new output, 정책 self-test, 이전 실제 artifact input-shape 수직 진단과 전체 Rust 품질·보안 자동 45건은 PASS했다. 새 exact-commit hosted artifact가 생성되기 전에는 final hosted-build component를 HOLD로 유지한다.
- materialized component policy 증분은 final acceptance를 schema 4로 올리고 공통 `component-evidence-policy` 원본을 필수 artifact/digest로 추가했다. assembler와 independent final gate가 이 실제 bytes의 exact 9-component/check 정책을 검증하고 9개 signed component report의 policy digest, ID, decision, source/image, check cardinality/identity/distinct digest를 조립 전후 다시 파싱한다. previous final schema 1–3은 거부하며 deterministic package는 67 artifacts다. focused assembly/final 회귀, workspace fmt·all-target/all-feature Clippy·all-feature unit/doc test와 security automated 44건이 PASS했고 구현 commit `369b0da`로 고정했다. 실제 외부 report/signature/observations가 없어 final gate는 HOLD다.
- fixed component evidence 증분은 `component-evidence-gate`가 9개 core component별 정확한 필수 check 집합을 compiled contract와 `release-component-policy.json` 양쪽에서 고정하고, 각 check를 distinct 실제 artifact byte digest에 연결한다. bounded exact file/directory inventory를 평가 전후 두 번 검증해 missing/extra/symlink/alias/reused digest/mutation을 거부하며 PASS만 create-new/sync report로 남긴다. Sigstore verifier도 동일 fixed revision·exact check set과 checked-in policy byte digest를 독립 검증한다. focused 회귀, workspace fmt·all-target/all-feature Clippy·all-feature unit/doc test, signature self-test와 보안 자동 43건이 PASS했고 구현 commit `ab059b9`로 고정했다. actual external component evidence/signature 9개는 계속 HOLD다.
- immutable final bundle assembly는 이제 ADR 0387의 schema-4/67-artifact common component-policy 및 signed-report 재검증으로 확장됐다. 출력은 여전히 `READY_FOR_FINAL_VERIFICATION`이며 독립 `final-acceptance-gate` 실행 전에는 PASS가 아니다. actual 9-component external package는 계속 HOLD다.
- 최신 외부 재감사에서 필수 환경변수와 same-identity 변수 4개, source/Rust/data_dir 접근과 Rust 쓰기, source POM 313/313 목표 버전, configured reference HTTP 및 PostGIS 연결은 비밀·URL·host·경로·연결 문자열 비노출로 확인됐다. reference identity 두 값은 distinct하지 않아 역할 차등만 HOLD다. endurance task는 `Ready`/last result 1·관련 process 0이며 free memory 재측정값도 10GiB fresh-start headroom보다 낮아 86,400초 실행을 시작하지 않는다. current `993f5cc`의 push/manual, restricted OCI, signed fuzz, two-node aggregate와 독립 artifact 검증은 PASS했다.
- signed component assembly 증분은 `verify-sigstore-component.ps1`가 9개 required component의 schema-1 PASS report만 받아 실제 pinned verifier의 `verify-blob` 성공 뒤 structured signature-result와 final component fragment를 생성한다. evidence/bundle/verifier/policy/trust-root를 bounded snapshot·재해시하고, policy는 certificate identity/issuer의 비노출 SHA-256과 component/verifier ID를 강제하며 acceptance-binding/release-policy/release-evidence digest까지 result에 결합한다. canonical UTF-8/LF output과 mutation/policy-drift self-test, 보안 자동 41건이 PASS했고 local HEAD `3d86a32`로 고정했다. actual cryptographic component bundle은 외부 verifier/trust root와 PASS evidence가 준비될 때까지 HOLD다.
- production distributed control 증분은 final `distributed-runtime` component의 외부 관측을 전용 `production-distributed-gate`로 판정한다. exact source/image/deployment/identity/edge/rollback digest, 최소 2 node·2 failure domain, node별 safe-read·authorized/unauthorized·edge-limit, shared cache·lock·audit, identity revocation, node failure·network partition recovery와 automatic immutable rollback을 필수화했다. 실제 regression은 FAIL, undersampling은 HOLD, PASS만 create-new/sync report로 남는다. report 자체가 source, candidate/previous image, deployment, identity와 edge policy digest를 반복해 이후 signature가 배포 간 splice될 수 없게 했고, focused 및 전체 workspace fmt·Clippy·unit/doc test와 보안 자동 40건이 PASS한 구현 commit `1ff9d3a`로 고정했다. 실제 production observation과 서명 결과가 없으므로 DIST-001과 distributed release component는 HOLD다.
- hosted fuzz release-evidence 증분은 세 campaign summary를 exact source commit과 main-branch workflow identity에 결합해 Sigstore 서명하고, summary bytes·SHA-256·target cardinality·bundle shape를 독립 검증하도록 구성했다. 보안 매트릭스는 evidence/attestation/expected source 세 입력이 모두 있을 때만 `FUZZ-002`를 해소한다. 로컬 self-test, 전체 workspace fmt·all-target/all-feature Clippy·unit/doc test와 자동 보안 39건은 PASS했다. commit `b822aa9` push 뒤 run `32122330864`는 모든 필수 job이 step 0에서 GitHub 결제 실패 또는 spending-limit 사유로 거부되어 hosted 증거로 사용하지 않는다. 재현 명령 문서만 바로잡은 local HEAD `642732f`는 중복 실패 run을 피하려고 아직 push하지 않았으며, 결제 상태 해소 후 이 exact HEAD의 push/manual workflow를 각각 한 번 실행한다.
- exact commit `b9f2c41`의 push run `32116806676`과 manual run `32118259558`이 모두 PASS했다. manual run은 test, supply-chain, geometry/GeoTIFF/service-parser fuzz, locked/offline build, 실제 non-root/read-only/network-none OCI 실행, 두 독립 hosted node와 aggregate까지 7개 job·10개 artifact를 생성했다. node별 bounded evidence는 각각 서명·검증됐고 aggregate는 distinct environment/runner identity와 공통 source/image/archive를 강제한다. 첫 Windows 재생성에서 호스트별 JSON newline 차이를 검출해 UTF-8 no-BOM/LF로 고정했으며, 최종 hosted Linux artifact와 Windows 재생성 bytes 및 aggregate 서명 대상 결합이 exact다. hosted two-node runtime evidence 하위 게이트는 PASS지만 production edge/IDP/shared-state/registry/mount/rollback과 external semantic audit는 계속 HOLD다.
- authenticated identity 증분에서 reference capture에 bounded complete Basic/Bearer authorization variable 계약을 추가하고 candidate capture에 distinct reader/administrator 모드를 연결했다. 실제 후보 HTTP probe가 administrator REST 200이면서 OGC 403인 결함을 재현해 environment admin principal을 additive `administrator+reader`로 교정했고, reader OGC 2건/REST 403 및 administrator OGC·REST 3건이 모두 의도한 경계를 통과했다. live DIFF-015 runner는 네 credential 변수 이름이 없음을 fail-closed 보고하며 실제 값이 구성될 때까지 HOLD다.
- 2026-08-18 재개 감사에서 필수 환경변수 6개, source/Rust/data_dir 접근과 Rust 쓰기, configured reference HTTP 200 및 PostGIS reachability를 비밀·URL·host·경로·연결 문자열 비노출로 재확인했다. Windows endurance task는 `Ready`/last result 1이고 관련 candidate listener가 없어 실행 중인 86,400초 측정은 없다. action은 86,400초, 양쪽 error budget 0, `SkipBuild`, no-resume, `MinimumFreeMemoryMiB 4096`, `IgnoreNew`, restart 0을 유지하지만 현재 host free memory는 10GiB fresh-start headroom보다 낮아 재시작하지 않는다.
- exact commit `f611c01`의 hosted push run `32107560045`와 manual run `32108771258`이 모두 PASS했다. test, supply-chain, locked/offline build, non-root/read-only/network-none OCI health·SIGTERM, saved runtime archive 검증과 geometry/GeoTIFF/service-parser 3-target fuzz를 실제 runner에서 통과했다. manual run의 보존 artifact 7개 중 fuzz evidence는 로컬 verifier로 3-target PASS를 재확인했다.
- 사용자 소유 private repository의 GitHub artifact-attestation persistence 제한은 저장소 공개 전환 없이 해소했다. commit-pinned Cosign installer와 exact Cosign release가 manual main OIDC identity로 SBOM 28개 및 server/runtime 2개를 deterministic digest manifest에 결합해 서명·즉시 검증한다. exact source commit에 결합된 두 Sigstore bundle이 artifact로 보존됐으며 runtime Cargo hard link는 서명 전후 byte length/SHA-256 재검증으로 동시 변경을 fail-closed한다. hosted fuzz·actual OCI·private signed component evidence 하위 게이트는 충족됐지만 registry digest, production mount/rollback, 분산 node와 외부 semantic audit는 계속 HOLD다.
- configured PostGIS와 게시된 feature type 1개의 reference-backed hits parity는 영속 전송 설정으로 PASS했다. 기준 GeoServer 전용 reader를 기존 관리자와 분리해 최소권한을 확인했고, 후보 REST 403 media type을 기준 계약으로 교정한 뒤 reader/admin 6-case DIFF-015가 PASS했다. credential 값은 기록하지 않으며 다음 차등 우선순위는 DIFF-016 backend cancellation/timeout observability다.
- current commit `41dcc6a`의 push/manual Actions가 모두 성공했고 manual 8개 job과 내려받은 hosted-build component report의 direct Sigstore verification·fixed-policy byte 재생성이 PASS했다. hosted-build component 하위 gate는 current-source PASS이며 남은 component와 production gate를 대신하지 않는다.
- DIFF-016 외부 lock-wait 관측에서 candidate의 pre-stream PostGIS query disconnect 취소 공백을 재현·수정했다. 후보는 실제 backend query 제거와 follow-up 회복을 통과했지만 기준 GeoServer는 잠금 해제 전까지 query를 유지하므로 parity는 HOLD다. 다음 해소 조건은 기준 서버에도 동등한 cancellation instrumentation/동작을 제공하거나 이 안전성 향상 차이를 owner가 명시 승인하는 것이다.
- 이전 revision 4 실행은 2,151초·3,148 pair에서 기준 오류 0, 후보 WCS transport 오류 1로 zero-error 예산을 초과해 실패 증거로 격리했다. redirected candidate stdout/stderr 미소비로 장시간 pipe backpressure가 생기는 하네스 결함을 bounded async null drain으로 교정하고 정상·transient 복구·outage fail-closed 계측을 통과했다. 동일 86,400초·오류 예산 0/0·`SkipBuild`·checkpoint resume 금지·중복 인스턴스 `IgnoreNew`·자동 재시작 0 계약으로 새 zero-state 작업을 시작했으며 첫 checkpoint는 revision 4, 60초·82 pair, candidate start 1, 양쪽 오류 0과 readiness 유지다. 실행 중에는 server/data/build를 변경하지 않고 checkpoint만 읽으며 final summary 전까지 endurance gate는 HOLD로 유지한다.
- 사용자 승인으로 독립 Rust 저장소를 비공개 hosted repository에 생성·push했다. clean checkout fixture와 network-isolated rustc trace wrapper를 교정해 새 hosted CI를 실행 중이며, hosted build/test/supply-chain의 실제 결론과 attestation을 확인하기 전에는 hosted component를 PASS로 표시하지 않는다.
- hosted clean checkout의 WMS/WFS/Shapefile fixture를 저장소 내부로 고정했고 workspace test와 network-isolated build/OCI rehearsal 실행 자체를 확인했다. 다음 exact-commit run은 GitHub 계정 billing/Actions spending limit 때문에 runner 시작 전에 거부됐고 artifact quota도 재계산 대기다. 사용자가 billing/Actions 한도를 활성화하고 quota가 갱신되면 push verification을 다시 실행한 뒤 workflow dispatch로 SBOM, binary, runtime image, build evidence와 attestation을 생성한다.
- drain 수정본의 새 endurance는 1,949초에 기준 WCS HTTP 500 한 건으로 fail-fast했다. WCS 단독 800회와 GC 후 600초 혼합 1,172 pair는 오류 0이지만 host free memory가 약 0.8GiB이고 GeoServer max heap이 약 8GiB라 최종 24시간 조건으로 부적합하다. 대형 앱을 종료하거나 GeoServer를 약 3GiB heap 상한으로 재시작해 충분한 여유 메모리를 확보한 뒤에만 fresh zero-state 86,400초를 시작한다.
- endurance runner는 시작 전/매 checkpoint free-memory 계약과 exact process/listener cleanup을 fail-closed 검증한다. release-intent action은 `-MinimumFreeMemoryMiB 4096`을 사용해야 한다. 기존 Windows task 수정은 저장된 사용자 자격증명 때문에 자동화할 수 없었으므로 Task Scheduler에서 action 인자를 추가하고 자격증명을 확인한 뒤에만 실행한다.
- 제품명을 TasteGeo로 확정하고 Rust workspace 전체에 `GPL-2.0-or-later`를 적용했다. `Copyright (c) 2026 GXSOFT Co., Ltd.` 고지, 정본 GPL v2 전문, upstream attribution, crate SPDX metadata와 OCI 포함 계약을 검증했으므로 사용자 라이선스 선택 게이트는 종료한다. 실제 배포물의 source 제공·고지·서명 증거는 나머지 release artifact 게이트에서 계속 검증한다.
- 최신 외부 preflight에서 configured PostGIS는 reachable이고 격리 rehearsal 7건과 fixture 정리가 PASS했지만 configured reference GeoServer는 URL/host 비노출 분류상 timeout이다. 기준 서버가 복구되면 revision 4 zero-state 86,400초 E2E와 reference-backed PostGIS parity를 재개하고, 그 전에는 외부 증거를 완료로 승격하지 않는다.
- 실제 data_dir read-only 분석, 임시 복사본 migration/rollback, deterministic catalog import, composite server bootstrap 4건은 최신 외부 rehearsal에서 PASS했다. 원본 data_dir을 변경하지 않는 이 증거는 유지하되 실제 운영 backup/restore와 deployment archive는 별도 게이트로 남긴다.
- owned candidate process restart integrity 1건과 isolated durable-state restore/corruption 3건은 최신 재실행에서 PASS했다. actual data_dir bootstrap 선행 순서에 맞춰 recovery runner의 startup/request/failure 관측 ceiling을 bounded 120초로 통일했으며 cross-host·database backup 및 승인 RTO/RPO는 별도 HOLD다.
- WFS 2.0 global QueryExpressions를 실제 실행 가능한 ad-hoc Query와 fixed stored query 두 값으로 게시하고 fresh reference와 constraint 구조·순서를 일치시켰다. managed stored queries와 backend capability가 없는 write operations는 계속 비광고한다. 다음 broad 차이는 WFS service abstract의 configured source derivation 또는 WMTS/WMS의 실행 가능한 metadata 교집합을 분석한다.
- WCS Capabilities interpolation extension의 output namespace를 live reference expanded name과 일치시켰다. request parser namespace는 별도 계약으로 유지하고, 전체 EPSG registry와 실행 불가능 포맷/profile은 광고하지 않는다. 다음 broad Capabilities 작업도 값·URL 비노출 구조 비교에서 실행 가능한 교집합만 선택한다.
- configured data_dir에서 candidate startup이 45초를 넘는 현재 자원 조건을 재현해 capture 기본 readiness ceiling을 기존 허용 범위 안의 120초로 고정했다. WFS direct 13/13과 full live differential 13 runner·58 request가 PASS했으며, 다음 차등 작업은 owner approval·authenticated identity·reference internal observability가 준비될 때 DIFF-009/015/016을 닫는 것이다.
- 기준 서버와 경로 환경은 사용 가능하고 configured PostGIS의 격리 rehearsal 5건과 owned-relation 2건은 PASS했다. 자동 보안 매트릭스 38건과 hosted verifier/policy self-test도 PASS했으며 actual hosted artifact, 외부 identity/observability, reference-backed PostGIS result parity와 분산 node 증거는 계속 HOLD다.
- reference WMS 단발 오류가 누적된 기존 86,400초 run과 즉시 retry는 실패 증거로 격리했다. WMS 단독 100/100과 600초 mixed-service qualification 1,180 pair·오류 0 뒤 최종 86,400초 run을 zero-state로 재시작했고 첫 checkpoint는 60초·117 pair·candidate start 1·오류 0이다. final summary 전까지 reference를 사용하는 다른 live runner는 실행하지 않고 code-only/fixture-only 작업만 병행한다.

## Phase 0 — 기준선과 호환성 시험 기반

1. **P0-01 작업 환경과 기준 버전 검증**
   - 의존성: 없음
   - 산출물: 작업공간 인벤토리, 개발 흐름, 기준선 ADR
   - 종료 조건: 필수 환경과 접근성이 검증되고 `TARGET_VERSION`이 소스 선언 버전과 일치한다.
2. **P0-02 라이선스와 재사용 경계**
   - 의존성: P0-01
   - 산출물: `LICENSES/`, `THIRD_PARTY_NOTICES.md`, 코드 재사용 정책
   - 종료 조건: 소스·테스트·스키마·샘플별 재사용 의무와 미확정 위험이 분류된다.
3. **P0-03 기능 인벤토리**
   - 의존성: P0-01
   - 산출물: 기능 인벤토리 CSV와 호환성 매트릭스
   - 종료 조건: 핵심/확장 모듈, OGC, REST, 저장소, 포맷, 보안 및 확장점이 추적 가능하다.
4. **P0-04 OGC/REST 계약**
   - 의존성: P0-03
   - 산출물: 서비스별 계약 문서와 기계 판독형 manifest
   - 종료 조건: 버전, 입력, 출력, 오류, 인증 및 제한이 기능 ID와 연결된다.
5. **P0-05 기준 서버 캡처 하네스**
   - 의존성: P0-04
   - 종료 조건: 비식별화된 재현 가능 fixture가 로컬 명령으로 캡처된다.
6. **P0-06 차등 비교 엔진**
   - 의존성: P0-05
   - 종료 조건: XML, JSON/GeoJSON, 피처, 이미지, 오류 및 헤더 비교가 자동 실행된다.

## Phase 1~8

- Phase 1: Rust workspace와 공통 코어
- Phase 2: 공간정보와 데이터 저장소
- Phase 3: SLD/SE, 렌더링과 WMS
- Phase 4: WFS와 트랜잭션
- Phase 5: WMTS, 캐시, 래스터와 WCS
- Phase 6: 보안, REST, 마이그레이션과 확장
- Phase 7: 표준 적합성, 보안, 성능과 운영 안정화
- Phase 8: 섀도, 카나리와 최종 인수

각 단계의 상세 범위와 종료 조건은 `MASTER_IMPLEMENTATION_PROMPT.md`를 정본으로 사용한다. 앞 단계의 종료 조건과 증거가 충족되기 전에는 뒤 단계 완료를 선언하지 않는다.

## 현재 실행 체크포인트

- Phase 0: 캡처·계약·차등 회귀 게이트 통과
- Phase 1: 공통 HTTP/OWS, snapshot 설정·카탈로그, 기본 거부 보안·관측성 구현 증거 확보
- Phase 2: geometry/CRS/filter/datastore와 PostGIS/GeoPackage/Shapefile core profile 종료 게이트 통과
- Phase 3–6: 핵심 WMS/WFS/WMTS/WCS, REST catalog/settings와 durable state 수직 경로 구현 증거 확보; 명시된 확장·production activation 항목은 부분 지원 유지
- Phase 7–8: 공급망·보안 회귀, shadow/canary 판정과 performance/endurance/fault evidence 판정 경계 구현
- 현재: O(1) latency·cardinality 계측의 정상/기준 장애 fail-fast 회귀를 통과했다. 외부 기준 서버 중단으로 39,134초 paired run을 무효화·중지했으며 기준 서비스 복구 확인 후에만 uninterrupted 24시간 soak를 zero-state로 재시작한다. 그동안 로컬 보안·공급망·운영 장애 증거를 계속 확장한다
- 현재 code-only WFS 증분: GetFeatureWithLock의 bounded KVP/XML GML-token 수직 경로, fixed GetFeatureById stored query, passive `resolve=none`과 HTTP method와 무관한 cross-origin OWS mutation 차단을 검증했다. XML fixed query는 bounded identity-only pre-authorization envelope과 canonical layer grant를 사용한다. non-GML token encoding, join/custom stored-query/active resolve, durable release intent 및 live reference/PostGIS 증거는 계속 부분 지원으로 유지한다
- 현재 code-only GetFeatureWithLock KVP query-set: source-derived GeoServer querySet 정렬 계약으로 1..32개 one-type parenthesized group의 projection/filter/sort/SRS를 정렬하고 root paging을 한 번만 적용한다. 모든 type과 type-less fixed stored-query ID를 canonical grant에 연결한 뒤 XML과 동일한 atomic ALL/SOME lease·재검증·duplicate/scan ceiling·단일 GML token 경로를 재사용한다. KVP/XML은 passive `resolve=none`만 광고·수용하고 active traversal은 fail-closed한다. non-GML, join/custom stored-query/active resolve, durable release intent와 live reference/PostGIS 증거는 부분 지원으로 유지한다
- 현재 code-only WFS 선택 증분: WFS 2.0 RESOURCEID KVP의 bounded same-type 목록, type inference, public-ID normalization과 TYPENAME/RESOURCEID authorization-layer binding을 GetFeature 및 GetFeatureWithLock 공통 경로에 연결했다. legacy FEATUREID, multi-type KVP grouping과 live reference 차등은 계속 부분 지원으로 유지한다
- 현재 code-only legacy 선택 증분: WFS 1.0/1.1 FEATUREID KVP를 동일 bounded same-type/type-inference/filter/authorization 계약에 연결했다. multi-type KVP grouping과 live reference 차등은 계속 부분 지원으로 유지한다
- 현재 code-only stored-query 증분: WFS 2.0 표준 GetFeatureById의 current/deprecated 식별자와 단일 bounded ID를 ResourceId 계획 및 authorization layer에 연결하고 GML 3.2 bare-feature/404 NotFound 계약을 구현했다. custom/list/describe stored query, multi-query grouping과 live reference 차등은 계속 부분 지원으로 유지한다
- 현재 code-only stored-query metadata 증분: WFS 2.0 Capabilities와 HTTP에 고정 GetFeatureById 하나의 ListStoredQueries/DescribeStoredQueries KVP 및 strict bounded XML POST를 연결하고 ManageStoredQueries는 FALSE로 유지했다. SOAP, mutable/custom stored query와 live reference 차등은 계속 부분 지원으로 유지한다
- 현재 code-only stored-query execution 증분: WFS 2.0 표준 GetFeatureById XML POST의 single StoredQuery/case-insensitive ID Parameter를 공통 fixed-query planner, authorization, ResourceId 및 bare-GML/NotFound 경로에 연결했다. arbitrary/custom stored query, multi-query grouping과 live reference 차등은 계속 부분 지원으로 유지한다
- 현재 code-only multi-layer security 선행 증분: WMS/WFS layer 목록, parenthesized type group 및 qualified feature-ID의 모든 distinct resource를 최대 256개까지 추출하고 각 리소스 권한의 conjunction을 handler/datastore 전에 강제한다. 257번째 distinct resource는 wildcard grant가 있어도 전체 거부하며 절단하지 않는다. WFS multi-query planner와 aggregate streaming은 아직 구현 전이므로 부분 지원으로 유지한다
- 현재 code-only WFS nested query 증분: WFS 2.0의 최대 32개 one-type parenthesized KVP group과 WFS 1.0/1.1/2.0 XML POST ad-hoc Query, GeoServer식 projection/CQL/XML-filter/sort/SRSNAME 정렬, request-wide paging, ordered GeoJSON·versioned multi-namespace GML streaming과 aggregate hits를 인증 HTTP까지 연결했다. XML query-local 값은 repeated internal parameter로 보존해 `)(` 리터럴의 경계 혼동을 제거했고, CRS:84·EPSG 4326/3857/5179/5186 query-local 출력 재투영과 multi-query CSV first-collection bounded streaming을 검증했다. join, deployment-wide CRS 및 live reference/PostGIS 차등은 부분 지원으로 유지한다
- 현재 code-only WFS schema 증분: WFS 1.0/1.1/2.0 DescribeFeatureType의 selected/default 이종 네임스페이스를 요청 순서별 bounded `xsd:import` wrapper로 직렬화하고, 버전별 targetNamespace·outputFormat URL 계약과 XML POST 반복 TypeName을 공통 선택 경로에 연결했다. live reference 차등과 PostGIS/GeoPackage 물리 정밀도 힌트는 부분 지원으로 유지한다
- 현재 code-only WFS join 증분: WFS 2.0의 2~8개 same-backend type에 대해 KVP/XML `typeNames`, 명시/암시 alias와 no-alias self-join, local type name 및 bounded XML namespace URI로 검증한 alternate prefix canonicalization, 연결된 property-to-property scalar/spatial/temporal 및 scalar/GML spatial literal FES predicate, qualified projection/sort/paging, output CRS 재투영, capability-negotiated datastore join, parameterized PostGIS 계획과 bounded GML 3.2 `wfs:Tuple`/hits, alias-nested GeoJSON Feature tuple 및 flattened CSV를 인증 HTTP까지 연결했다. alternate prefix도 인가 전에 canonical 공개 타입명으로 변환해 모든 source grant를 conjunctive하게 평가하고 spoofed namespace는 handler 실행 전에 거부한다. CSV는 allowlisted comma/space/tab/semicolon `CSVSEPARATOR`와 bounded safe type-name attachment filename을 지원한다. GetFeature resolve는 광고와 일치하게 omitted/`none`만 허용하고 실제 resolve/depth/timeout은 사전 거부한다. interval temporal/broader format option과 live PostGIS/reference 차등은 부분 지원으로 유지한다
- 현재 code-only WFS FES 2.0 scalar temporal 증분: Date/DateTime 속성에 대해 bounded GML TimeInstant를 사용하는 Before/After/TEquals와 strict open TimePeriod의 During을 공통 typed comparison AST로 낮추며, instant Before period는 begin, instant After period는 end에 비교한다. period boundary는 같은 date/dateTime kind, 유효한 ISO/RFC 3339 값과 strict begin<end를 요구하고 indeterminate/mixed/reversed/unsupported operand shape는 fail-closed한다. PostGIS는 두 period 값을 별도 bind parameter로 내리고 file store는 공통 evaluator를 사용한다. 외부 WFS adapter도 discovered Date schema로 동일 AST를 검증한 뒤 두 strict comparison을 FES 2.0으로 serialize하고 URL encoding한다. WFS 2.0 Capabilities는 TimeInstant/TimePeriod와 During/Before/After/TEquals 및 minimum/additional temporal conformance만 광고한다. 인증 HTTP XML POST→WFS planner→실제 공통 predicate evaluator→bounded GeoJSON 스트림에서 inside row만 반환하고 outside/boundary row를 제외하는 수직 결과를 검증했다. period-valued feature property, 나머지 ISO 19108 관계, literal-first operand와 live reference/PostGIS 차등은 부분 지원으로 유지한다
- 현재 code-only WFS 표준 FILTER KVP 증분: 단일 GetFeature의 URL-decoded `FILTER`와 WFS 2.0 querySet의 repeated/parenthesized `FILTER`를 기존 bounded FES XML parser와 query별 정렬 경로에 연결한다. parenthesized XML은 각 parsed root가 끝난 byte 위치와 protocol closing parenthesis에서만 분리해 element text/attribute의 `)(`를 query 경계로 오인하지 않으며 truncated group은 fail-closed한다. 공개 `FILTER`, XML POST adapter 전용 `FILTER_XML`, `CQL_FILTER`는 상호배타이며 identifier/stored-query 선택과도 결합하지 않는다. 인증 HTTP GET의 FES During 요청이 XML POST와 동일하게 inside row만 반환하는 수직 결과를 검증했다. live reference 차등은 HOLD다
- 현재 code-only WFS identity FILTER 증분: Filter Encoding 1.0/1.1의 `FeatureId fid`와 `GmlObjectId gml:id`를 FES 2.0 `ResourceId rid`와 동일한 bounded identity AST로 내리고 복수 ID는 `Or`로 결합한다. legacy ID는 정확한 단일 attribute, 안전한 식별자와 empty body를 강제하며 WFS 1.0/1.1 planner와 인증 WFS 1.1 HTTP GET에서 exact row selection을 검증했다. FES 2.0 ResourceId는 표준 optional selector를 검증한 뒤 non-versioned 의미대로 rid를 선택한다. namespace-aware tree가 foreign/undeclared/mixed-version element와 wrong GML version을 거부하고 WFS POST는 inherited namespace를 Filter root에 보존한다. non-namespace attribute URI strictness와 live reference 차등은 부분 지원으로 유지한다
- 현재 code-only WFS 1.x Filter Capabilities 증분: 1.1은 source/OGC 04-095 구조에 맞춰 실행 가능한 geometry 4개, spatial 7개, logical·9 comparison·simple arithmetic·3 allowlisted functions와 FID/EID를 광고한다. 1.0은 bundled FE 1.0 schema의 underscored grammar로 실행 가능한 Disjoint/DWithin/Beyond/Intersect/Within/Contains/BBOX, logical/simple comparisons/Between/Like/NullCheck/simple arithmetic와 함수 3개만 광고하며 schema에 없는 Id section과 미구현 topology를 제외한다. 요청 predicate `Intersects`와 capability marker `Intersect`의 1.0 표준 철자 차이를 회귀로 고정했다. 두 버전 모두 인증 HTTP Capabilities까지 검증했고 live differential은 부분 지원으로 유지한다
- 현재 code-only Filter XML namespace 경계: namespace-aware bounded tree가 Filter/FES/GML element URI, FES 2.0과 OGC 1.x vocabulary 및 GML version 조합을 검증하고 WFS POST extraction은 inherited namespace declaration을 self-contained Filter에 주입한다. 모든 non-namespace attribute URI를 해석해 일반 속성은 unbound, GML `id`는 owning GML element와 동일 URI만 허용하고 local-name collision도 사전 거부한다. `x:rid`/`x:id`/`x:srsName`/`x:uom`, `fid`+foreign `x:fid`, foreign element namespace를 거부하면서 valid temporal GML id와 exact-row selection은 유지한다. broader schema/live differential은 부분 지원이다
- 현재 code-only SLD Filter namespace 경계: SLD/SE Rule에서 raw byte slice로 추출하던 Filter에 상위 문서의 bounded namespace declaration을 보존해 공통 strict parser로 전달한다. valid inherited OGC filter와 foreign namespace 거부를 style 회귀로 고정했으며 broader SLD/SE live differential은 부분 지원이다
- 현재 code-only WFS QName 경계: single, 최대 32개 multi-query와 2~8개 join의 XML type QName을 bounded namespace URI+local name으로 canonical public catalog identity에 결합한 뒤 공통 dispatcher가 전체 grant를 conjunctive하게 평가한다. canonical prefix 자체를 다른 URI에 묶는 spoof와 KVP `XMLNS` 위조는 handler/datastore 전에 거부하고, trusted XML/KVP encoding은 request parameter와 분리한다. live reference namespace differential은 부분 지원으로 유지한다
- 현재 code-only GetFeatureWithLock QName 경계: mutation envelope은 인가 전에 bounded root/namespace/direct Query type identity만 추출하고 filter나 feature 값은 해석하지 않는다. XML QName은 namespace URI+local name으로 canonical public layer에 결합해 write grant를 평가하고 동일 identity를 authorized planner와 lock acquisition에 재사용한다. spoofed XML binding과 forged KVP `XMLNS`는 lease 전에 거부한다. LockFeature/Transaction의 operation-specific resource extraction과 live reference/distributed lock 증거는 부분 지원으로 유지한다
- 현재 code-only cascaded WMS layer REST 증분: workspace 전체와 external-WMS-store 범위의 configured/available list, get, explicit configured POST, native name/CRS/enabled PUT 및 item DELETE를 default-deny 인가, 결정적 정렬, bounded strict JSON/safe XML, XML escape와 비밀정보 비노출 계약으로 연결했다. discovery가 store별 최대 256개 safe unique remote native name을 durable catalog에 보존하고 available은 이를 configured resource native name과 차감해 source-compatible XML/JSON shape로 반환한다. POST는 기존 namespace/ExternalWms store와 명시 native name/CRS를 요구해 resource+publishing layer를 한 snapshot에 만들고 source처럼 enabled로 고정하며 scope-correct Location을 반환한다. PUT은 path/workspace/store identity를 고정하고 represented native metadata와 enabled 상태를 validated snapshot에서 변경한다. disabled native name은 bounded durable store state에 보존하고 GET에 반영하며 runtime assembly에서 제외하되 configured에는 남고 available로 되돌아가지 않는다. bounds `calculate`는 아직 501로 fail-closed한다. DELETE는 published layer가 있으면 recurse 없이는 403, `recurse=true`면 store를 보존한 채 layer+resource와 stale disabled marker를 한 validated snapshot에서 제거한다. automatic metadata/bounds, periodic discovery refresh, HTML과 live reference 차등은 부분 지원으로 유지한다
- 현재 local GeoPackage deployment fixture 증분: 명시 `GEOPACKAGE_FIXTURE`, configured GeoServer source release-data, repository-owned source 순으로 기존 컨테이너를 선택하되 경로는 출력하지 않고 SHA-256 identity만 남긴다. read-only header/integrity/core/SRS/contents/extensions/attributes/tiles/CRS WKT/RTree/schema/metadata/reference와 bounded feature streaming의 ignored integration contract를 standalone 및 Phase 0에서 필수 실행한다. 임의 고객 컨테이너, live differential과 hosted/container evidence는 별도 HOLD로 유지한다
- 현재 live reference 증분: configured reference가 도달 가능한 동안 15개 core baseline을 새 evidence root에 재캡처하고 환경값 누출·응답 구조·본문 digest를 검증한 뒤 checked-in baseline과 status/media type/semantic body 15/15 exact를 필수화한다. successful PowerShell helper는 stale native exit code를 0으로 명시 전파하고 비교기는 diagnostic HOLD와 `-RequireExact` fail-closed 모드를 분리한다. 같은 live reference에 대한 candidate broad baseline은 status/media type 15/15, body 7/15이며 catalog-rich WMS/WFS/WMTS/WCS Capabilities 8건은 부분 지원이다. 별도 핵심 의미 차등 13개 runner·67 requests는 전부 PASS했고 known-difference owner approval, authenticated role-policy parity, backend cancellation/timeout observability 3건은 HOLD다
- 현재 data_dir file-store 활성화 증분: source/active store를 vector/raster로, assembly issue를 `<kind>:<fixed-code>`로만 집계하는 비식별 staged diagnostics를 추가했다. Shapefile NullShape를 nullable feature로 보존하면서 spatial index에서 제외하고, no-data M sentinel인 PointZ/MultiPointZ/PolyLineZ/PolygonZ를 bounded Z geometry로 읽되 실제 M/Multipatch는 계속 거부한다. source Shapefile은 finite/depth/count/ring 구조를 검증하면서 기존 topology를 보존하고 생성·parser geometry의 strict topology 검증은 유지한다. GeoPackage는 `url` 부재 시 GeoServer `database` connection parameter의 file URI를 동일 data_dir canonical confinement로 수용한다. configured catalog는 8 store·22 resource/layer 중 active 5·9에서 8·22로 증가했고 store assembly issue 0이다. broad Capabilities body 7/15는 변하지 않아 service metadata/operation/constraint serializer 차이로 계속 부분 지원이다
- 현재 code-only LockFeature QName 경계: query-bearing XML의 모든 direct Query QName을 동일한 bounded namespace URI+local name canonical identity로 write authorization과 authorized planner에 연결했다. alternate prefix는 canonical layer grant로 lock을 획득하며 spoofed binding과 forged KVP `XMLNS`는 lease 전에 거부한다. token-only refresh의 resource-specific pre-authorization은 owner-bound token 경계에서 후속 구현했으며 live reference/distributed lock 증거는 부분 지원으로 유지한다
- 현재 code-only owner-bound lock token 경계: OWS resource resolution을 인증 후 비동기 경계로 확장하고 process-local/PostGIS backend의 non-refreshing token feature lookup을 통해 token-only LockFeature refresh와 ReleaseLock의 모든 canonical layer write grant를 conjunctive하게 평가한다. missing/expired/foreign/backend-failed token은 원인을 공개하지 않고 `LOCKID`로 fail-closed한다. live shared-table multi-process/restart 및 reference differential은 부분 지원으로 유지한다
- 현재 code-only Transaction token release 경계: lockId가 있으면 semantic parsing 전에 owner와 operation-layer membership을 검증한다. `releaseAction=SOME`은 mutation layer만 인가하고 미사용 lease를 유지하며, omitted/`ALL`은 commit이 token 전체를 해제하므로 mutation+token 전체 canonical layer 합집합 grant를 256-resource ceiling 아래 conjunctive하게 요구한다. live multi-relation PostGIS/cross-process policy reload 증거는 부분 지원으로 유지한다
- 현재 code-only Transaction QName 경계: Update/Delete `typeName`과 Insert direct feature element QName만 bounded envelope에서 값·geometry·filter 해석 전에 추출해 모든 canonical public layer write grant를 conjunctive하게 평가한다. XML tree가 Insert의 raw QName을 보존해 authorized parser도 같은 namespace-aware identity를 재사용하며 spoofed binding과 forged KVP `XMLNS`는 datastore 전에 거부한다. live multi-relation PostGIS/reference, external writer coordination과 distributed recovery는 부분 지원으로 유지한다
- 현재 code-only 외부 transport 보안 경계: discovery와 runtime이 동일한 outbound DNS·pinning·redirect 정책을 사용하며 typed WFS `GetFeature`와 WMS `GetMap`의 cross-host redirect를 두 번째 transport 시도 전에 fail-closed한다. live egress/reference 차등, production CA·proxy·gateway 정책과 hosted evidence는 부분 지원으로 유지한다
- 현재 code-only GeoPackage attributes publication: lowercase attributes table/view를 geometry·CRS 없는 read-only feature type으로 발견하고 feature+attributes 합산 256-type ceiling 아래 scalar projection/filter/sort/paging/ResourceId streaming에 연결했다. catalog resource는 WFS Capabilities/DescribeFeatureType/GetFeature와 production reloadable REST list/detail에 게시하되 빈 SRS를 유지하고 별도 WMS Layer가 없으면 지도 레이어로 과장하지 않으며 read-only principal의 REST mutation을 거부한다. deployment fixture와 live reference 차등은 부분 지원으로 유지한다
- 현재 code-only GeoPackage RTree hint 증분: 표준 등록 RTree를 최대 100,000 feature/index 행과 256 MiB geometry payload의 bounded full validation으로 검증하고 decoded envelope를 보수적으로 포함하며 null/empty 행과 orphan ID가 없는 경우에만 request BBOX 또는 positive conjunctive filter BBOX candidate hint로 사용한다. OR/NOT에서 힌트를 추출하지 않고 모든 candidate를 decoded geometry로 재판정하며 incomplete/stale/malformed/over-limit index는 성공적인 false negative 없이 기존 bounded scan으로 복귀한다. unrelated custom-name RTree는 application object로 허용하되 hint로 추론하지 않고 표준 선언의 필수 객체를 대체하지 못한다. deployment fixture와 live reference 차등은 부분 지원으로 유지한다
- 현재 code-only GeoPackage metadata payload 증분: `json`/`+json` MIME은 128-depth·100,000-token pre-scan과 non-materializing parser로, `xml`/`+xml` MIME은 UTF-8 one-document·128-depth·100,000-node·256-attribute parser와 DTD/undefined-entity 차단으로 activation 전에 검증한다. 그 밖의 MIME은 임의 스키마를 강제하지 않고 기존 8 MiB bounded opaque TEXT로 유지한다. media-specific schema, non-UTF-8 structured encoding, deployment fixture와 live reference 차등은 부분 지원으로 유지한다
- 현재 code-only GeoPackage attribute scalar/extension 경계: Requirement 5의 4-byte IEEE FLOAT 값 집합을 SQLite REAL에서 bit-exact binary32 왕복으로 검증한다. 유한·범위 내라도 binary32로 정확히 표현되지 않는 값은 무음 반올림 없이 row publication 전에 거부하고 normal/subnormal/signed-zero/최대 경계를 허용한다. `TEXT(n)`/`BLOB(n)`의 `n`은 표준의 informational 의미대로 독립 scalar·row 예산 안에서 초과 값을 자르거나 거부하지 않는다. 구현되지 않은 `read-write` 확장이 package/core/published contents에 적용되면 활성화를 거부하고, custom declared type은 유효한 extension row가 있어도 명시적 reader codec 없이는 affinity로 추론하지 않는다. 실제 extension type codec, deployment fixture와 live reference 차등은 후속 프로파일로 유지한다
- 현재 code-only GeoPackage SQLite 연결/무결성 경계: OS read-only handle에 더해 연결 생성 즉시 `query_only=ON`, `trusted_schema=OFF`, `foreign_keys=ON`을 적용하고 하나라도 실패하면 비노출 backend 오류로 중단한다. metadata discovery 전에 full `integrity_check(1)`과 `foreign_key_check`를 실행하되 1,000 VM instruction마다 progress handler를 호출해 50,000회 또는 5초 ceiling에서 중단하고 handler를 해제한다. 실제 fixture의 PRAGMA/write 거부, 정상 integrity, zero-budget 중단과 orphan FK 거부를 검증한다. deployment ceiling 승인, deployment fixture와 live reference 차등은 부분 지원으로 유지한다
- 현재 code-only GeoPackage SRS authority 별칭 경계: package-local `srs_id`는 contents·geometry metadata·각 geometry header 사이에서 exact하게 유지하고, 공개 CRS는 별도 SRS row의 positive EPSG `organization_coordsys_id`로 해석한다. 로컬 ID 100000/EPSG authority 4326 fixture가 `EPSG:4326` schema와 실제 geometry read를 통과하며 non-EPSG·undefined·invalid authority는 계속 fail-closed한다. custom WKT transformation, 완전한 의미 동등성, deployment fixture와 live reference 차등은 부분 지원으로 유지한다
- 현재 code-only GeoPackage WKT authority 일관성 경계: published EPSG feature SRS는 validated modern definition을 우선하고 없으면 legacy definition을 선택해 기존 64 KiB/64-depth 구조 검사를 적용한다. root CRS의 direct `ID`/legacy `AUTHORITY`만 최대 16개 읽고 명시된 경우 EPSG authority code와의 일치를 요구하며 nested datum ID는 root identity로 오인하지 않는다. identifier 생략은 표준상 허용하고 전체 WKT grammar·datum/parameter 의미 동등성, custom/undefined transformation, deployment fixture와 live reference 차등은 부분 지원으로 유지한다
- 현재 code-only GeoPackage built-in CRS root-family 경계: EPSG registry 분류에 따라 4326은 geographic WKT root만, 3857/5179/5186은 projected WKT root만 publication할 수 있다. ID가 일치해도 반대 family면 거부하고 그 밖의 EPSG code는 근거 없이 분류하지 않는다. 전체 WKT grammar·axis/unit/datum/parameter 의미 동등성, custom/undefined transformation, deployment fixture와 live reference 차등은 부분 지원으로 유지한다
- 현재 code-only GeoPackage built-in CRS geodetic-model 경계: modern WKT는 4326 `CS[ellipsoidal,2]`, projected `CS[Cartesian,2]`, EPSG별 axis/order/unit을 검증하고 root/base-geographic→datum/ensemble→ellipsoid 직접 경로를 요구한다. 4326/3857은 WGS 84 EPSG:6326/7030과 6378137/298.257223563, 5179/5186은 KGD2002/GRS 1980 EPSG:6737/7019와 6378137/298.257222101을 bounded relative tolerance로 검증한다. optional component ID가 있으면 EPSG 일치가 필요하고 explicit ellipsoid unit은 metre여야 하며 nested spoof·missing/duplicate/wrong model은 publication 전에 거부한다. 전체 WKT grammar·prime-meridian·conversion method/parameter 의미 동등성, custom/undefined transformation, deployment fixture와 live reference 차등은 부분 지원으로 유지한다
- 현재 code-only GeoPackage built-in CRS prime-meridian 경계: root geographic 또는 projected base-geographic의 direct `PRIMEM`을 선택적으로 해석해 명시된 경우 Greenwich longitude 0, optional EPSG:8901 식별자와 modern degree `ANGLEUNIT`을 요구한다. 현대 WKT의 암시적 Greenwich 생략은 허용하되 duplicate/non-finite/nonzero/conflicting authority/wrong unit은 publication 전에 거부한다. 전체 WKT grammar·conversion method/parameter 의미 동등성, custom/undefined transformation, deployment fixture와 live reference 차등은 부분 지원으로 유지한다
- 현재 code-only GeoPackage built-in projected method 경계: modern projected WKT는 direct `CONVERSION→METHOD`, legacy WKT1은 direct `PROJECTION`을 정확히 하나 요구한다. 3857은 Popular Visualisation Pseudo Mercator EPSG:1024와 legacy `Mercator_1SP`, 5179/5186은 Transverse Mercator EPSG:9807만 허용하고 optional method ID 충돌·missing/duplicate/nested spoof를 publication 전에 거부한다. conversion parameter 값·단위·식별자, 전체 WKT grammar, custom/undefined transformation, deployment fixture와 live reference 차등은 부분 지원으로 유지한다
- 현재 code-only GeoPackage built-in projected parameter 경계: direct modern `CONVERSION` 또는 legacy `PROJCS`에서 최대 8개 parameter를 수집해 3857의 natural-origin/false-offset 또는 legacy central-meridian/scale/offset 집합과 5179/5186의 latitude/longitude/scale/offset 집합을 정확히 한 번씩 요구한다. EPSG 8801/8802/8805/8806/8807 optional ID, finite tolerant value와 modern degree/unity/metre typed unit을 검증하며 missing/unknown/duplicate/wrong/non-finite를 거부한다. 전체 WKT grammar, custom/undefined transformation, deployment fixture와 live reference 차등은 부분 지원으로 유지한다
- 현재 code-only GeoPackage bounded WKT syntax 경계: 64 KiB·64-depth 아래 전체 문서를 하나의 element tree로 소비하며 ASCII keyword, matching bracket, non-empty quoted/nested/bare argument와 exact comma separation을 요구한다. empty/repeated/trailing argument, missing comma, empty child, mixed delimiter, semicolon, trailing statement와 whitespace-joined bare token은 모든 CRS code에서 activation 전에 거부한다. keyword별 전체 WKT1/WKT2 production·ordering·arity, custom/undefined transformation, deployment fixture와 live reference 차등은 부분 지원으로 유지한다
- 현재 code-only GeoPackage WKT bare-terminal 경계: unquoted terminal은 ASCII alphanumeric/underscore identifier 또는 전체 문자열이 finite `f64`인 signed decimal/exponent number만 허용한다. punctuation·number/text 혼합·NaN/Inf/Infinity·overflow numeric과 hyphenated identifier는 activation 전에 거부한다. keyword별 terminal domain·production·ordering·arity, custom/undefined transformation, deployment fixture와 live reference 차등은 부분 지원으로 유지한다
- 현재 code-only GeoPackage WKT identifier-production 경계: 전체 parsed document에서 최대 256개 `ID`/legacy `AUTHORITY`를 검사한다. AUTHORITY는 정확히 두 non-empty quoted text, ID는 quoted authority와 numeric-or-quoted code 뒤에 optional scalar version→CITATION→URI 순서만 허용하며 unknown/duplicate/reordered/empty/over-arity suffix를 거부한다. 다른 keyword별 terminal domain·production·ordering·arity, custom/undefined transformation, deployment fixture와 live reference 차등은 부분 지원으로 유지한다
- 현재 code-only GeoPackage WKT unit-production 경계: 전체 문서에서 최대 256개 UNIT/ANGLEUNIT/LENGTHUNIT/SCALEUNIT/PARAMETRICUNIT/TIMEUNIT/TEMPORALQUANTITY를 검사해 non-empty quoted name과 최대 16개 strict identifier suffix를 요구한다. conversion factor는 unsigned finite positive이며 spatial/scale/parametric에서 mandatory, WKT2:2019 temporal unit에서 conditional이다. typed unit은 ID만, legacy UNIT은 AUTHORITY도 허용하며 extra/unrelated/malformed/zero/negative/signed/quoted factor와 over-limit suffix를 거부한다. axis와 parameter suffix에도 두 temporal alias를 동일하게 적용한다. 다른 keyword production·ordering·arity, custom/undefined transformation, deployment fixture와 live reference 차등은 부분 지원으로 유지한다
- 현재 code-only GeoPackage WKT CS/ORDER production 경계: 전체 문서에서 각각 최대 256개 CS와 ORDER를 검사한다. CS는 WKT2:2019의 14개 표준 bare type, unsigned dimension 1–3과 최대 16개 strict ID만 허용하고 ORDER는 exactly one positive unsigned integer만 허용한다. quoted/unknown type, signed/fractional/out-of-range dimension, non-ID suffix와 zero/signed/fractional/quoted/over-arity order는 거부한다. AXIS direction/domain과 다른 keyword production, custom/undefined transformation, deployment fixture와 live reference 차등은 부분 지원으로 유지한다
- 현재 code-only GeoPackage WKT AXIS production 경계: 전체 문서에서 최대 256개 AXIS를 검사한다. WKT2는 non-empty quoted name과 40개 표준 bare direction을 요구하고 north/south의 optional finite MERIDIAN+angle unit, clockwise/counterClockwise의 mandatory finite BEARING, optional ORDER→common unit→최대 16개 strict ID 순서를 적용한다. WKT1 root는 별도 OGC 01-009 name+7-direction production만 사용하며 GEOGCS/PROJCS의 north-or-south+east-or-west, GEOCCS의 other+east-or-west+north-or-south, VERT_CS의 up/down 조합을 강제한다. cross-version suffix·direction, unknown/quoted direction과 resource ceiling 초과를 publication 전에 거부한다. axis-name 의미·derived/engineering handedness, custom/undefined transformation과 live reference 차등은 부분 지원으로 유지한다
- 현재 code-only GeoPackage WKT ellipsoid production 경계: 전체 문서에서 ELLIPSOID/SPHEROID 합계 최대 256개를 검사해 non-empty quoted name, unsigned finite positive semi-major axis와 unsigned finite non-negative inverse flattening을 요구한다. optional LENGTHUNIT 뒤 최대 16개 strict ID만 허용하고 legacy SPHEROID는 단일 trailing AUTHORITY를 대안으로 허용하되 두 식별자 형식의 혼합·재정렬을 거부한다. configured deployment GeoPackage는 core metadata의 explicit INTEGER NOT NULL PRIMARY KEY를 동일 rowid-alias 의미로 수용한 뒤 전 activation stage와 원본 SHA-256 불변을 통과했다. 나머지 non-axis/non-ellipsoid keyword production, custom/undefined transformation과 live reference 차등은 부분 지원으로 유지한다
- 현재 code-only GeoPackage WKT PRIMEM production 경계: 전체 문서에서 PRIMEM/PRIMEMERIDIAN 합계 최대 256개를 검사해 non-empty quoted name과 finite signed longitude를 요구한다. optional ANGLEUNIT 뒤 최대 16개 strict ID만 허용하고 legacy 단일 trailing AUTHORITY를 대안으로 허용하되 identifier 형식 혼합·재정렬을 거부한다. 두 alias를 built-in EPSG direct semantic path에서 동일하게 선택하고 same/mixed duplicate를 거부한다. 나머지 non-axis/non-ellipsoid/non-prime-meridian keyword production, custom/undefined transformation과 live reference 차등은 부분 지원으로 유지한다
- 현재 code-only GeoPackage WKT METHOD/PROJECTION production 경계: 전체 문서에서 METHOD와 legacy PROJECTION 합계 최대 256개를 검사해 non-empty quoted name을 요구한다. METHOD는 최대 16개 strict ID, PROJECTION은 최대 한 개 strict AUTHORITY만 허용하고 cross-version·scalar·unrelated suffix를 거부한다. 나머지 non-axis/non-ellipsoid/non-prime-meridian/non-method keyword production, custom/undefined transformation과 live reference 차등은 부분 지원으로 유지한다
- 현재 code-only GeoPackage WKT PARAMETER production 경계: 전체 문서에서 최대 256개 PARAMETER를 검사해 non-empty quoted name과 finite signed value를 요구한다. optional typed angle/length/scale/time/parametric unit 뒤 최대 16개 strict ID만 허용하고 generic UNIT, AUTHORITY, reordered·unrelated suffix를 거부한다. 나머지 non-axis/non-ellipsoid/non-prime-meridian/non-method/non-parameter keyword production, custom/undefined transformation과 live reference 차등은 부분 지원으로 유지한다
- 현재 code-only GeoPackage WKT geodetic datum/ensemble production 경계: DATUM/GEODETICDATUM/TRF, ENSEMBLE, MEMBER, ENSEMBLEACCURACY, ANCHOR, legacy TOWGS84를 종류별 최대 256개 검사한다. datum은 named ellipsoid→optional anchor→strict ID 순서를 사용하고 legacy DATUM만 finite 3/7-value TOWGS84와 단일 alternative AUTHORITY를 허용한다. ensemble은 named member 2–256개→optional geodetic ellipsoid→mandatory non-negative finite accuracy→최대 16 ID를 요구하며 vertical ensemble은 ellipsoid를 생략한다. nested keyword parser의 digit/underscore 불일치도 수정했다. non-geodetic datum family, dynamic frame과 나머지 keyword production은 부분 지원으로 유지한다
- 현재 code-only GeoPackage WKT non-geodetic datum production 경계: vertical VDATUM/VRF/VERTICALDATUM, engineering EDATUM/ENGINEERINGDATUM, parametric PDATUM/PARAMETRICDATUM과 temporal TDATUM/TIMEDATUM 계열을 각각 최대 256개 검사한다. 앞의 세 계열은 quoted name→optional quoted ANCHOR→최대 16 strict ID를, temporal은 quoted name→optional quoted CALENDAR→optional validated date/date-time 또는 quoted TIMEORIGIN→strict ID 순서를 요구한다. dynamic frame과 나머지 keyword production은 부분 지원으로 유지한다
- 현재 code-only GeoPackage WKT dynamic-frame production 경계: DYNAMIC, FRAMEEPOCH, MODEL/VELOCITYGRID와 GEOIDMODEL 그룹을 각각 최대 256개 검사한다. DYNAMIC은 exactly one unsigned integer/period/fraction lexical FRAMEEPOCH 뒤 optional one named deformation model과 최대 16 strict ID를 허용하고, vertical GEOIDMODEL은 named model과 최대 one strict ID를 요구한다. signed/exponent/quoted/multi-period epoch와 reordered/duplicate/cross-keyword suffix를 거부한다. root-level dynamic/static composition, coordinate metadata epoch와 나머지 keyword production은 부분 지원으로 유지한다
- 현재 code-only GeoPackage WKT usage/extent production 경계: USAGE/SCOPE/AREA/BBOX/VERTICALEXTENT/TIMEEXTENT/REMARK를 각각 최대 256개 검사한다. WKT2:2019 USAGE는 quoted scope 뒤 area→bbox→vertical→temporal 중 distinct one-to-four extent를 표준 순서로 요구한다. BBOX latitude/longitude 범위와 strictly increasing latitude를 검증하되 antimeridian longitude wrap은 허용하고, vertical finite min≤max와 optional LENGTHUNIT, temporal same-kind quoted 또는 year-month/date/date-time의 normalized start<end를 강제한다. WKT2:2015 direct element도 동일 production 검증을 받는다. root-level placement/cardinality와 나머지 keyword production은 부분 지원으로 유지한다
- 현재 code-only GeoPackage WKT conversion-container production 경계: CONVERSION과 DERIVINGCONVERSION은 quoted name→exactly one method→최대 256개 ordered parameter/file→최대 16 strict ID 순서를 강제한다. map conversion은 METHOD 또는 compatible PROJECTION을, deriving conversion은 METHOD만 허용하며 PARAMETERFILE은 deriving에만 배치하고 두 quoted value와 최대 16 ID를 요구한다. 세 production group의 document-wide 256 ceiling, reordered/duplicate/legacy-authority/unrelated suffix 거부와 각각 projected CRS→conversion, derived projected CRS→deriving conversion→parameter file direct placement를 검증했다. 나머지 root child placement/cardinality와 operation/CRS production은 부분 지원으로 유지한다
- 현재 code-only GeoPackage WKT base geodetic/geographic CRS production 경계: BASEGEOGCRS/BASEGEODCRS와 기존 compatibility BASEGEODETICCRS alias를 합계 256개로 제한하고 quoted name→optional DYNAMIC→one datum/reference-frame 또는 static ensemble→datum-only optional prime meridian→optional ANGLEUNIT→최대 16 strict ID 순서를 강제한다. dynamic+ensemble, missing/duplicate/reordered/legacy-authority/unrelated child를 fail-closed한다. parent-specific optional-unit 규칙, complete projected/derived root child order와 나머지 base CRS family는 부분 지원으로 유지한다
- 현재 code-only GeoPackage WKT base projected CRS production 경계: BASEPROJCRS를 최대 256개로 제한하고 quoted name→one validated base geodetic/geographic CRS→one map CONVERSION→최대 16 strict ID 순서를 강제한다. BASEPROJCRS는 direct DERIVEDPROJCRS child만, 내부 CONVERSION은 direct BASEPROJCRS child도 허용하며 missing/reordered/wrong conversion/unrelated/legacy-authority suffix를 거부한다. complete DERIVEDPROJCRS root order와 base vertical/engineering/parametric/temporal family는 부분 지원으로 유지한다
- 현재 code-only GeoPackage WKT base non-geodetic CRS production 경계: BASEVERTCRS/BASEENGCRS/BASEPARAMCRS/BASETIMECRS를 family별 최대 256개로 제한하고 quoted name, matching datum/static ensemble, 최대 16 strict ID 순서를 강제한다. vertical만 optional DYNAMIC을 허용하되 dynamic ensemble을 거부하며 각 base parent와 모든 supported WKT2 derived root의 DERIVINGCONVERSION direct placement를 검증한다. complete derived-root child order/cardinality와 parent-specific semantics는 부분 지원으로 유지한다
- 현재 code-only GeoPackage WKT derived projected CRS root 경계: DERIVEDPROJCRS를 최대 256개로 제한하고 quoted name→validated BASEPROJCRS→DERIVINGCONVERSION→허용 CS/AXIS group→ordered usage 또는 legacy extent tail→최대 16 strict ID→optional final REMARK 순서를 강제한다. affine/Cartesian/cylindrical/ordinal/polar/spherical의 표준 dimension, exact axis count, complete-or-absent ORDER, ordinal no-unit 및 spatial all-axis-or-one-common-unit 선택을 fail-closed한다. 다른 derived root, direction/type별 상세 unit compatibility와 operation semantics는 부분 지원으로 유지한다
- 현재 code-only GeoPackage WKT derived vertical CRS root 경계: direct BASEVERTCRS 또는 DERIVINGCONVERSION으로 표시된 VERTCRS/VERTICALCRS를 최대 256개로 제한하고 quoted name→validated base→deriving conversion→CS[vertical,1]→exactly one up/down AXIS→exactly one per-axis-or-common LENGTHUNIT→shared root tail 순서를 강제한다. ORDER는 생략 또는 1만 허용한다. direct vertical root와 derived geodetic/geographic/engineering/parametric/temporal root 및 상세 operation semantics는 부분 지원으로 유지한다
- 현재 code-only GeoPackage WKT remaining derived CRS root 경계: family-specific base 또는 DERIVINGCONVERSION marker가 있는 engineering/parametric/temporal/geodetic/geographic root를 family별 최대 256개로 제한하고 ordered base→deriving conversion→family-compatible CS/AXIS/unit→shared tail을 강제한다. engineering 7개 CS family, parametric 1D, temporal 3개 subtype의 unit 차이, geodetic Cartesian/spherical 3D와 read-compatible ellipsoidal, geographic ellipsoidal 2D/3D의 north/east/up 및 angle/length composition을 fail-closed한다. accepted allowlist의 모든 derived root가 complete structural production을 가지며 direct CRS root와 상세 method/parameter 의미는 부분 지원으로 유지한다
- 현재 code-only GeoPackage WKT direct non-geodetic root 경계: derived marker가 없는 VERTCRS/VERTICALCRS, ENGCRS/ENGINEERINGCRS, PARAMETRICCRS, TIMECRS를 family별 최대 256개로 제한하고 name→matching datum/reference frame→family CS/AXIS/unit→shared tail을 강제한다. vertical만 ordered DYNAMIC과 optional GEOIDMODEL을 허용하며 engineering 7개 CS profile, parametric 1D unit, temporal dateTime/count/measure unit 차이를 재사용한다. direct geodetic/geographic/projected, compound/bound/operation root와 상세 method/parameter 의미는 부분 지원으로 유지한다
- 현재 code-only GeoPackage WKT direct geodetic/geographic/projected root 경계: derived marker가 없는 geodetic/geographic family와 direct projected family를 각각 최대 256개로 제한한다. geodetic/geographic는 name→optional dynamic→datum/static ensemble→optional prime meridian→family CS/AXIS/unit→shared tail, projected는 name→validated base geodetic/geographic→map conversion→Cartesian 2D/two axes/length unit→shared tail을 강제한다. accepted WKT2 CRS family의 direct/derived root production은 모두 complete이며 compound/bound/operation root, WKT1 complete-root와 상세 method/parameter 동등성은 부분 지원으로 유지한다
- 현재 code-only GeoPackage WKT CRS axis-direction 의미 경계: geographic 및 read-compatible geodetic ellipsoidal CS는 north→east→optional up, geodetic Cartesian 3D는 geocentricX→geocentricY→geocentricZ를 강제한다. direct projected Cartesian 2D는 north/south 축과 east/west 축을 하나씩 요구하거나, polar case에서 동일 north 또는 south 방향의 두 축이 서로 다른 finite MERIDIAN을 각각 갖도록 한다. 유효 spherical geodetic의 radial/rotational axis는 표준의 개방형 방향 의미를 보존한다. derived projected와 engineering family의 CS-type별 handedness/axis-name semantic 및 WKT1 axis 조합은 부분 지원으로 유지한다
- 현재 code-only GeoPackage WKT compound CRS root 경계: COMPOUNDCRS를 document당 256개, root당 16 component로 제한하고 quoted name→2개 이상 complete non-compound/non-bound single WKT2 CRS→shared tail을 강제한다. keyword case와 구조 밖 공백을 정규화한 duplicate, incomplete/nested component, metadata 뒤 component와 ceiling 초과를 fail-closed한다. ISO 19111의 spatial 조합을 horizontal 2D+vertical, horizontal 2D+near-vertical engineering 1D 또는 near-vertical engineering 1D+vertical로 제한하고 redundant horizontal/vertical axis 조합을 거부하며, single spatial+temporal과 horizontal spatial+parametric 및 independent multi-temporal/parametric 구성을 허용한다. component identity의 외부 registry 기반 독립성 판정은 부분 지원으로 유지한다
- 현재 code-only GeoPackage WKT bound CRS/abridged transformation 경계: BOUNDCRS를 유일한 name-first 예외 root로 처리하고 exact SOURCECRS→TARGETCRS→ABRIDGEDTRANSFORMATION→shared tail을 강제한다. wrapper는 exactly one complete single/compound WKT2 CRS, abridged operation은 name→optional VERSION→METHOD→최대 256 unitless PARAMETER/PARAMETERFILE→shared tail이며 각 element group은 document당 256개로 제한한다. Annex F에서 EPSG method ID가 식별된 1031/1032/1033/1034/9615/9613/1075/9616/9601은 parameter/file 종류, 정규화 이름, 선택적 EPSG parameter ID와 complete unordered set을 일치시키고 scale ratio는 positive finite로 제한한다. standalone coordinate-operation WKT와 식별되지 않은/custom method의 registry formula equivalence는 부분 지원으로 유지한다
- 현재 code-only GeoPackage WKT1 complete-root 경계: VERT_DATUM/LOCAL_DATUM과 VERT_CS/LOCAL_CS의 typed datum/unit/axis/authority 순서를 검증하고, GEOGCS/GEOCCS는 datum→prime meridian→unit→optional exact axis group, PROJCS는 complete GEOGCS→projection→최대 256 parameters→unit→optional two axes, COMPD_CS는 exactly two complete non-compound WKT1 CRS를 강제한다. 여섯 root family를 각각 document당 256개로 제한하고 optional root authority를 마지막 하나로 제한한다. accepted WKT1/WKT2 CRS root의 complete structural production은 모두 구현했으며 WKT1은 원 규격의 permissive head/tail 호환성을 유지하고 WKT2 component 조합은 ISO 19111 profile로 검증한다. 남은 WKT1/derived-projected/engineering axis 상세 의미, registry 기반 component 독립성 및 method-specific operation equivalence는 부분 지원으로 유지한다
- 현재 configured data-dir file-store 경계: GeoServer의 GeoPackage `database=file:` 연결 parameter를 canonical data-dir confinement와 extension allowlist 아래에서 읽고, Shapefile NullShape 및 no-data-M Z shape를 bounded structural validation으로 수용한다. configured raster 3/3, vector 5/5, 전체 store 8/8과 resource/layer 22/22가 active이며 store assembly issue는 0이다. M·Multipatch·mutation과 임의 고객 fixture는 부분 지원이고, Capabilities body parity 8건은 serializer/operation metadata 차이로 계속 HOLD다. 기본 debug-symbol workspace test는 현재 Windows 메모리 제약으로 OOM이며 동일 assertion의 debug-symbol-disabled 단일 작업 workspace test가 대체 환경 증거로 통과했다
- 현재 data-dir layer-group 경계: bounded ID 기반 import로 NAMED/SINGLE을 catalog에 보존하고 NAMED만 WMS 요청 확장 및 nested Capabilities layer로 게시한다. configured group 4개 중 core catalog member가 모두 해석되는 3개가 active이고 1개는 미지원 coverage member로 fail-closed한다. live reference의 유일한 NAMED group은 5-member hierarchy이며 이 구조를 candidate serializer에 연결했지만 최신 candidate binary 재캡처 전이므로 body parity 향상은 아직 완료 증거가 아니다. 다른 mode, bounds/metadata와 unresolved coverage group은 부분 지원이다
- 최신 live WMS layer hierarchy는 reference/candidate 모두 Layer 29, named 28, container 2, root/group child 23/5로 일치한다. 다음 WMS 차등 작업은 layer별 native/declared CRS advertisement, geographic/projected bounds와 style title/legend/metadata URL을 bounded data_dir metadata에서 가져와 기준 구조에 연결하는 것이다. body exact는 여전히 HOLD다
- service-neutral duplicate common KVP 오류는 OWS 1.0.0 envelope, lower-case locator와 bounded conflicting-value diagnostic까지 live exact가 됐다. core baseline body exact는 8/15이며 남은 7건은 WMS 4개 negotiation/capabilities alias와 WFS/WMTS/WCS Capabilities다
- configured data_dir의 활성 resource metadata 22/22를 bounded catalog snapshot에 연결했고 WMS 1.3 geographic extent 29/29, 전체 BoundingBox 57/57 및 CRS:84 29/29 구조를 live reference와 일치시켰다. 다음 수직 작업은 reference에만 남은 coverage 2개와 layer group 3개의 core-profile 처리 여부를 store capability로 판정하고, style title/legend 및 truthful CRS advertisement 차이를 줄이는 것이다. body exact 8/15와 release gate는 계속 HOLD다
- configured data_dir의 read-only 분석→격리 마이그레이션/rollback→deterministic import→composite runtime bootstrap 4단계 리허설은 모두 PASS했고 deployment GeoPackage fixture도 PASS다. 현재 외부 우선순위는 재가동 시 기준 서버의 남은 7 body 차등, reachable spatial relation이 제공될 때 PostGIS 5 isolated+2 relation rehearsal, OCI engine/hosted exact-commit artifact, 24시간 endurance와 분산 node evidence 순서다
- single-host shadow/canary/자동 rollback은 WMS/WFS/WMTS/WCS safe read 4개로 재검증 PASS했다. 실제 분산 검증은 서로 독립된 node/process ownership, shared state 및 failure-domain 증거가 준비될 때 동일 rollout gate 입력으로 확장한다
- OCI static contract는 embedded server readiness probe를 정식 허용해 PASS로 복구했다. Docker/Podman engine이 없는 현재 환경에서는 runtime rehearsal을 실행하지 않으며, engine 준비 시 locked release build→numeric non-root→read-only filesystem→health/graceful-shutdown 순서로 검증한다
- WMS/data-dir 다음 체크포인트: NAMED/SINGLE group publication 및 synthetic group style, literal data-subdirectory GeoTIFF와 bounded ImageMosaic activation으로 configured WMS Layer/Style/Name/Title/bounds cardinality를 보존 reference와 일치시켰다. 다음 serializer 증분은 inherited CRS advertisement와 layer abstract/style metadata detail을 줄이고, reference가 실제 도달하면 동일 manifest를 새 live capture로 다시 고정한다
- 외부 실행 순서 유지: configured reference 및 PostGIS가 다시 reachable할 때 live baseline identity/observability와 permanent relation rehearsal을 우선 실행한다. 이후 OCI engine, hosted exact-commit artifact, 24시간 endurance와 분산 node gate 순으로 진행하며 증거 전에는 완료로 표시하지 않는다
- owned GeoServer reference baseline 15/15 exact를 재확보했으므로 다음 기능 순서는 WMS negotiation/capabilities alias 4건, WFS/WMTS/WCS Capabilities 각 1건의 semantic body 차이를 comparator report로 축소하는 것이다. 동일 owned reference 재기동 명령은 환경값 비노출/원본 불변/검증 후 listener 종료 조건을 유지한다
- fresh configured reference baseline은 다시 15/15 exact다. 공통 bounded OWS provider를 WFS/WMTS/WCS에 연결하고 서비스별 observed descendant 구조 15/10/13을 candidate와 reference에서 정확히 일치시켰다. 빈 imported abstract는 기존 안전한 기본 설명으로 대체하고 XML comparator는 expanded-name 비교에 의미가 없는 namespace declaration attribute만 제외한다. 전체 body exact는 8/15로 유지되므로 다음 작업은 WFS operations/filter/feature inventory 또는 WMTS matrix-set/contents의 가장 큰 실행 가능 gap을 축소하는 것이다
- WFS 2.0 GetFeature Capabilities에 planner가 이미 실행하는 GML 3.2 media alias와 passive `resolve=none`을 추가했다. reference/candidate GetFeature parameter 이름은 resultType/outputFormat/resolve 세 개로 일치하고 candidate subtree는 21에서 25 descendants로 증가했다. 미구현 local/active resolve와 거부되는 format alias는 광고하지 않는다. 다음 작업은 CountDefault를 runtime limit에 연결하거나 FeatureType/Filter capability의 실행 가능 구조 차이를 축소하는 것이다
- WFS 2.0 GetFeature `CountDefault`를 handler의 실제 max_features와 동일 값으로 한 번만 광고하고 기존 public serializer는 no-count delegation으로 호환 유지한다. 다음 WFS serializer 작업은 root updateSequence의 catalog generation 계약 또는 executable FeatureType/Filter 구조 차이이며, 외부 PostGIS가 도달하면 transaction/locking 광고를 실제 backend capability로 재검증한다
- configured PostGIS가 도달해 isolated 5건과 tool-owned temporary spatial relation 기반 discovery/routing 2건, 총 7건이 모두 PASS했다. fixture는 strict identifier, transactional create, finally drop, process environment restore와 fixed non-secret output을 사용하며 environment-inclusive Phase 0에 필수 연결한다. 기존 operator schema/table은 변경하지 않는다. 다음 외부 gate는 실제 backend를 통한 reference/candidate result differential과 OCI runtime/hosted·24시간·분산 증거다
- environment-inclusive gate는 reference/PostGIS 29.6초, workspace fmt+Clippy 88.1초, workspace unit/doc 248.6초, fixture/contract/env/GeoPackage 51.5초의 분리 증거로 전부 PASS했다. monolithic runner의 10분 orchestration timeout은 기능 실패가 아니지만 성공 증거에서 제외했다. 다음 안전 작업은 reference가 접근 가능한 동안 남은 Capabilities 7건을 계속 축소하고, 병렬로 PostGIS fixture를 동일 입력의 WFS reference/candidate differential에 연결하는 것이다
- WCS 2.0 GetCapabilities/DescribeCoverage/GetCoverage가 이미 실행하는 namespace-validated XML POST를 Capabilities에 연결했다. 세 operation 모두 reference/candidate에서 independent DCP 2개, GET 1, POST 1로 정확히 일치한다. cold data_dir assembly가 89초여서 첫 45초 candidate readiness는 timeout 후 성공 증거에서 제외했고, bounded 120초 설정의 재캡처는 58.7초에 통과했다. 다음 WCS 작업은 truthful format/extension과 active coverage inventory 구조 차이를 분석한다
- bounded wcs.xml repeated keywords를 service metadata snapshot에 추가하고 최대 64개 safe `keywords/string`만 import해 OWS Keywords로 게시했다. live reference/candidate는 container 1, Keyword 4로 정확히 일치한다. 다음 작업은 실제 구현된 per-axis interpolation과 gridded CRS extension profile 광고를 검증하고, coverage summary의 subtype/metadata 구조 차이를 줄이는 것이다
- bounded resource title/abstract/keywords/geographic bounds를 active WCS coverage summary에 연결하고 complete WGS84 pair만 게시한다. fresh live reference/candidate coverage summary 5/5의 직접 자식 구조, keyword cardinality와 WGS84 box presence가 exact다. 다음 WCS 작업은 런타임이 실제 지원하는 version/profile/format/service-extension만 골라 남은 whole-document semantic 차이를 축소한다
- implemented XML POST binding에 대응하는 global `PostEncoding=XML` allowed-value constraint를 operation 뒤에 게시해 live OperationsMetadata 직접 구조를 exact로 만들었다. 다음 작업은 실제 변환 레지스트리에 한정한 CRS service metadata를 설계하고 1.1.x 및 미지원 포맷/profile은 계속 제외한다
- built-in transform이 실제 지원하는 EPSG 네 코드만 WCS CRS extension metadata로 광고했다. candidate 4/4는 reference inventory subset이고 Extension 직접 구조가 exact지만 reference의 7,952-entry 외부 registry는 복제하지 않는다. 다음 작업은 WCS에서 과장 없이 축소 가능한 profile/format 차이를 판정하고 실행 가능한 차이가 없으면 WMTS/WFS Capabilities로 이동한다
- WCS reference-only profile/format은 현재 실행 계약 밖이라 광고하지 않고 WMTS로 이동했다. bounded service keywords와 resource title/abstract/geographic bounds를 WMTS에 연결해 공유 active layer 24/24의 descriptive/bounds presence를 exact로 만들었다. 다음 WMTS 작업은 실제 캐시·렌더러가 제공하는 PNG 및 FeatureInfo 형식 범위에서 Format/InfoFormat 차이를 줄이고 ResourceURL은 RESTful template 실행 전까지 제외한다
- WMTS Format/InfoFormat은 구현·reference 교집합을 이미 광고하므로 과장하지 않고 WFS로 이동했다. bounded resource abstract/keywords/geographic bounds를 feature inventory에 연결해 live feature type 19/19의 식별자와 metadata presence/cardinality를 exact로 만들었다. 다음 WFS 작업은 runtime-enabled operation cardinality와 filter capability의 실제 planner 교집합을 비교해 안전한 alias만 추가한다
- WFS filter inventory를 live 비교한 결과 candidate가 빠뜨린 PropertyIsNil, Crosses/Overlaps/Touches, 다수 temporal relation과 geometry operands는 현재 parser/lowering 미구현이므로 광고하지 않는다. metadata 증분 전체에 대해 workspace fmt/Clippy/unit/doc gate를 다시 통과했다. 다음 안전 수직 작업은 WMS 남은 service/layer style metadata alias 또는 reference-backed PostGIS 결과 differential이며 장시간·OCI/hosted·분산 gate는 별도 증거 전까지 HOLD다
- configured layer-group title/abstractTxt를 bounded catalog import와 WMS serializer에 연결해 live named layer abstract presence를 22/28에서 26/28로 높였다. source metadata가 없는 2개 abstract와 DataURL/MetadataURL/LegendURL은 발명하지 않는다. 다음 WMS 작업은 실제 style/legend endpoint와 연결 가능한 LegendURL contract 또는 reference-backed PostGIS differential이다
- catalog-backed WMS style 46개 모두 existing GetLegendGraphic planner가 실행할 수 있는 20x20 PNG LegendURL을 게시한다. reference의 추가 4개 synthetic group style link는 group legend composition 미구현이라 제외한다. 다음 작업은 source URL metadata가 있는 resource만 DataURL/MetadataURL로 연결할 수 있는지 분석하거나 reference-backed PostGIS 결과 differential로 이동한다
- WMTS PNG/JPEG format을 planner→WMS renderer→cache key/hit→response 검증 전체 경로에 연결했고 공유 live layer 24/24의 format set을 reference와 일치시켰다. reference-only inactive 4 layer와 미구현 ResourceURL은 광고하지 않는다. 다음 작업은 source metadata 기반 WMS DataURL/MetadataURL의 실행 가능한 bounded 교집합을 분석하고, 없으면 owned PostGIS fixture를 reference/candidate 결과 차등에 연결한다
- configured resource의 bounded HTTPS HTML metadataLink 5개와 named-group 집계를 WMS MetadataURL 10건으로 게시해 reference와 전체 count, metadata layer 6/6, 공유 layer별 집합 28/28을 일치시켰다. source에 DataURL이 없으므로 발명하지 않는다. 다음 작업은 synthetic group LegendURL 실행 경로를 실제 group renderer와 연결할 수 있는지 판정하고, 불가하면 reference-backed PostGIS 결과 differential로 이동한다
- configured PostGIS differential preflight는 feature type 0개로 HOLD이며 OCI engine도 부재다. WMS는 bounded source SLD title을 연결해 catalog-backed style 46/46 title을 exact로 만들고 synthetic group 4개는 name fallback으로 유지한다. 다음 안전 작업은 WMS layer abstract 잔여 2건과 inherited CRS 구조가 source에서 파생 가능한지 판정하고, 외부 gate는 configured PostGIS fixture 또는 isolated owned reference injection이 준비될 때 재실행한다
- WMS absent coverage abstract의 legacy empty-element 계약을 서비스별로 분리해 WMS/WFS/WMTS/WCS 공유 resource abstract presence를 모두 exact로 만들었다. 다음 serializer 작업은 WMS inherited/native CRS set의 runtime transform 교집합만 확대할 수 있는지 분석하고, unsupported registry code는 계속 광고하지 않는다
- WMS synthetic group style 4개의 LegendURL을 실제 member SLD 합성 renderer에 연결해 전체 50/50 광고 구조와 HTTP PNG 실행을 검증했다. 다음 작업은 WMS inherited/native CRS set을 현재 transform registry 4개 코드 범위에서 더 정확히 직렬화할 수 있는지 분석하고, 실행 불가능한 reference registry 항목은 복제하지 않는다
- WMS resource의 native CRS+CRS:84와 homogeneous group native CRS direct sequence를 28/28 exact로 맞췄다. root inherited registry는 실행 가능한 4326/3857/5179/5186만 유지한다. 다음 작업은 WMS remaining structural difference를 재계수하고, 실행 가능한 격차가 없으면 WFS/WMTS/WCS operation metadata로 이동한다
- WMS synthetic group title을 qualified public name 기반 규칙으로 교정해 전체 style title 50/50을 exact로 만들었다. 다음 작업은 WMS remaining structural difference를 재계수하고 실행 가능성이 없는 inherited registry만 남으면 WFS/WMTS/WCS operation metadata로 이동한다
- WMS catalog style의 bounded direct UserStyle Abstract를 내부 XML whitespace 보존 정책으로 import하고 synthetic group abstract를 observed 규칙으로 게시해 41/41 abstract와 공유 style 50/50 presence/text exact를 확보했다. 다음 작업은 WMS remaining structural difference를 새 캡처에서 재계수해 source-derived group KeywordList처럼 실행 가능한 최소 격차만 구현하고, unsupported inherited CRS registry는 계속 HOLD로 유지한다
- WMS group의 observed empty KeywordList와 native CRS→geographic bounds→native bounds 순서를 구현해 layer KeywordList 28/28 및 group direct signature 4/4 exact를 확보했다. WMS의 남은 element 차이는 unsupported inherited CRS registry와 source-absent DataURL 및 연결 Format/OnlineResource뿐이므로 과장하지 않고 WFS/WMTS/WCS의 runtime-executable Capabilities 격차로 이동한다
- WMTS active 24 layer의 bounded catalog default/alternate style negotiation을 tile planner와 WMS renderer에 연결하고 style별 executable 20x20 PNG LegendURL을 게시했다. GeoWebCache 자동 `STYLES` filter의 Java UTF-16 TreeSet 대체-style 정렬과 default-last 규칙까지 source-derived로 재현해 shared style/legend count, default, set, sequence를 모두 24/24 exact로 확보했다. reference-variable legend dimension은 실행 가능한 고정 20x20 계약과 달라 부분 차이로 유지하며, 다음 작업은 WMTS matrix-set/InfoFormat 또는 WFS operation 중 runtime 교집합을 분석한다
- WFS 2.0 GetPropertyValue를 direct/qualified valueReference와 synthetic `@gml:id`, KVP/XML POST, shared filter/bbox/sort/paging/projection, bounded preflight와 GeoServer-compatible `ValueCollection` streaming으로 수직 구현했다. 표준 KVP `NAMESPACES=xmlns(prefix,uri)`는 bounded canonical type/property binding에만 사용하고 forged KVP `XMLNS`는 계속 신뢰하지 않는다. advertised GML 3.2와 reference-compatible `text/xml` 요청 alias를 실행하되 Capabilities에는 reference처럼 GML 3.2 하나만 게시한다. fresh reference/candidate result 성공 6건 및 stored-query rejection 1건의 status/media/body 7/7이 exact이며 기존 WFS success 13/13도 유지한다. nested reference는 부분 지원이고 stored-query extraction은 reference와 동일하게 명시적 비지원이다. 다음 외부 실행 순서는 동일 authenticated reader/admin identity 제공 시 DIFF-015, reference server-side cancellation observability 제공 시 DIFF-016, configured PostGIS feature fixture와 연결 복구 시 result differential, OCI engine 준비 시 runtime rehearsal이다
- WFS 2.0 GetPropertyValue의 flat-property `resolve` 협상을 configured reference로 확장했다. reference가 `local`, `all`, 비표준 token, 양수/음수 depth·timeout을 모두 passive hint로 처리함을 고정하고 candidate도 KVP 단일값·전체 요청 ceiling 아래 association dereference 없이 무시한다. 중복 파라미터는 계속 fail-closed하고 XML adapter의 stricter grammar와 Capabilities의 `none` 단일 광고는 유지한다. 전용 차등은 scalar/geometry/identifier/namespace/QName/text-XML/stored-query/passive-resolve 13/13 exact다. 다음 안전한 로컬 작업은 nested valueReference의 source/reference 오류 경계 분석이며 실제 association traversal은 typed schema와 SSRF 정책 없이는 활성화하지 않는다
- WFS 2.0 GetPropertyValue nested/unknown attribute 경계를 configured reference와 고정했다. 현재 flat `sf:roads`에서 nested child, `text()`, geometry child와 unknown direct property는 모두 `OperationProcessingFailed`/`GetPropertyValue`/HTTP 500이며 candidate도 catalog schema 바인딩 뒤 같은 bounded public 오류를 반환한다. valueReference는 1,024-byte/control ceiling을 유지하고 datastore에는 도달하지 않는다. 전용 차등은 17/17 exact다. application-schema association traversal은 typed schema와 SSRF/순환/깊이 정책이 없는 현재 프로파일에서 구현했다고 표시하지 않으며, 다음 로컬 작업은 추가 GetPropertyValue encoding의 기준 오류/alias 계약 분석이다
- WFS 2.0 GetPropertyValue outputFormat 경계를 configured reference와 고정했다. `application/json`, `json`, `csv`, `text/csv`, `gml3`, unknown token이 모두 기본 요청과 동일한 `text/xml` GML을 반환하므로 candidate도 single bounded 값을 passive hint로 처리하며 duplicate는 거부한다. 추가 encoder를 구현·광고한 것으로 표시하지 않고 Capabilities의 GML 3.2 단일 값은 유지한다. 별도 format 차등은 6/6 exact다. 다음 안전한 WFS 작업은 GetPropertyValue XML POST의 unknown/nested/format 오류·alias parity 또는 WFS operation metadata 잔여 구조 분석이다
- Phase 0 capture harness를 bounded read-only XML POST로 확장했다. 64 KiB, XML media allowlist, read-only OGC root allowlist를 적용하고 DTD/entity/비XML/GET body/write root를 transport 전에 차단하며 fixture metadata에는 `${BODY_IN_MANIFEST}`만 기록한다. WFS GetPropertyValue XML POST direct/passive-hints/nested/unknown 4건이 reference와 exact다. 다음 작업은 WFS operation metadata 잔여 구조 또는 WMTS/WCS runtime 교집합을 분석한다
- WFS Capabilities operation signature를 fresh candidate에서 재계수해 GetPropertyValue의 실행 가능한 유일한 metadata 차이인 `resolve=local`을 추가했다. KVP/XML passive 실행 증거에 한정하며 GetFeature active resolve나 association traversal로 확대하지 않는다. reference/candidate GetPropertyValue parameter 이름·순서·값이 exact다. 다음 작업은 WMTS/WCS operation metadata 중 실제 runtime 교집합을 분석한다
- WMTS GetFeatureInfo를 configured `topp:states`로 수직 재검증해 기본 population SLD의 predefined XML entity·TextSymbolizer placement/font 구문, cross-CRS native-store BBOX, 원본-CRS click prefilter 및 six-format alias를 구현했다. reference/candidate JSON/GML/GML3.1.1/text-XML 네 요청의 status/media/body가 4/4 exact이며 workspace fmt/Clippy/unit/doc가 최종 소스에서 PASS다. 다음 작업은 현재 unreachable PostGIS가 복구되면 reference-backed result differential을 재개하고, 로컬에서는 WMTS queryable에서 제외된 unsupported native CRS transform과 WCS executable format 격차 중 core-profile 우선순위를 계속 축소한다.
- WCS output-format 체크포인트: configured reference의 advertised format을 실제 RGB/scalar coverage로 실행해 GML/text 4건 성공과 PNG/JPEG 4건 내부 writer 실패를 분리했다. 후보는 GML RectifiedGridCoverage와 text grid dump를 기존 bounded coverage pipeline에 연결하고 i/j comma scaling을 수용한다. GeoTools ScaleToSize inverse warp의 overview-aligned virtual grid와 안정된 ceil index를 `NearestWarp`로 분리해 status/media·필수 grid 구조·RGB/scalar fixed-size sample을 모두 exact로 닫았다. 기존 GeoTIFF 6건도 decoded sample/spatial differential을 유지한다. 다음 작업은 더 강한 외부 release evidence gate로 이동한다.
- 외부 evidence 체크포인트: 실제 GeoServer GeoPackage deployment fixture, 네 service 60초 endurance 90 pair, 동일 workload performance 200 requests/server/concurrency 8, local two-process shadow/canary/fault/rollback은 모두 PASS다. fresh 24시간 uninterrupted endurance를 candidate start 1로 실행 중이며 첫 60초 checkpoint는 96 pair·양쪽 오류 0이다. configured PostGIS는 현재 connection failure이고 직전 별도 URI 시도는 사용자 지시로 폐기했다. hosted workflow는 network-isolated build·OCI rehearsal·attestation·3 fuzz target을 갖추지만 repository remote와 local OCI engine이 없어 actual artifact는 HOLD다. 다음 작업은 24시간 checkpoint를 계속 감시하면서 hosted/독립-node 증거를 실행할 외부 대상이 생기기 전까지 남은 로컬 high-risk 결함과 release evidence 조립 경계를 강화하는 것이다.
- WFS global service metadata는 GeoServer의 historical `abstrct`와 canonical `abstract`를 같은 bounded 정책으로 import하고 상충하는 이중 값은 fail-closed한다. sanitized reference fixture로 누락 원인과 기대 계약을 고정했으며, 실행 중인 24시간 reference 관측을 오염시키지 않기 위해 fresh live WFS Capabilities 차등은 종료 후 수행한다. 다음 로컬 작업은 hosted/OCI/distributed evidence assembler의 입력 provenance와 HOLD 판정 경계를 보강한다.
- release evidence schema 3에서 hosted build attestation·controlled measurement environment·distributed run manifest digest와 independent node 2–256개를 필수화해 local smoke의 최종 PASS 승격을 구조적으로 차단했다. 다음 단계는 실제 hosted artifact/attestation과 두 독립 node manifest를 동일 source revision·candidate image digest에 교차 결합하는 외부 assembler 실행이며, 대상이 없으면 HOLD를 유지한다. 로컬에서는 schema 3 CLI의 이전 schema/누락-field 거부 fixture와 final acceptance 문서 생성 전제조건을 계속 보강한다.
- 세 번째 reference WMS 단발 오류 때문에 기존 24시간 run을 격리하고 workload revision 3의 status/media/transport 비민감 분류와 합계 불변식을 추가했다. local 정상/강제 outage 회귀 뒤 새 zero-state 86,400초 run을 시작했으며 초기 360초·678 pair는 오류 0이다. 실행 중에는 기준 서버 부하를 겹치지 않고 checkpoint의 분류·cardinality·readiness만 감시하며, 오류 발생 시 즉시 전체 run을 실패 증거로 격리한다.
- monitoring shell 수명에 결합된 incomplete revision 3 run을 격리하고 출력 handle을 공유하지 않는 detached worker/launcher를 도입했다. 10초 lifecycle rehearsal 21 pair·오류 0과 worker self-exit 뒤 같은 경로의 새 86,400초 run이 시작됐고 초기 120초·196 pair는 오류 0이다. schema 3 CLI는 이전/누락/중복 marker도 metrics 전에 거부한다. 다음 로컬 작업은 실행 중 checkpoint만 비간섭 감시하면서 final acceptance bundle의 cross-manifest source/image binding을 코드로 강제하는 것이다.
- managed sandbox가 detached descendant를 300초에 정리하므로 해당 zero-error run은 incomplete로 격리했다. 장기 명령은 yielded execution cell에 attached 상태로 유지한다. final acceptance binding API/CLI는 hosted·measurement·distributed manifest의 source/image/digest와 독립 node cardinality/uniqueness를 fail-closed 검증한다. 다음 작업은 attached 86,400초 run을 시작해 cell을 유지하면서 외부 component-gate report의 exact required set과 signature-result digest를 조립하는 최종 bundle gate다.
- attached cell 296의 revision 3 run은 최신 540초·900 pair·양쪽 오류 0으로 진행 중이다. final bundle gate는 core required 9개 component 집합을 내장하고 schema 3 metrics/fault evidence를 직접 재평가하며 누락/HOLD/FAIL을 fail-closed 집계한다. 다음 로컬 작업은 component verifier 결과의 signature verification digest가 어떤 verifier/toolchain/policy로 생성됐는지 bounded provenance를 추가하고, 실제 external artifact가 없는 항목은 계속 HOLD로 둔다.
- final component gate에 verifier ID와 verifier binary/policy/trust-root digest를 결합하고 전체 Rust 품질 게이트를 통과했다. cell 296은 780.5초에 error-kind 상태 누수로 하네스 불변식이 실패해 incomplete로 격리했다. 단일 transport 오류→정상 복구 회귀와 zero-error smoke를 통과한 수정본으로 attached cell 343의 86,400초 zero-state run을 시작했고 첫 60초·105 pair checkpoint는 모든 합계·오류 분류·readiness 불변식을 통과했다. 실행 중에는 checkpoint만 비간섭 감시하고, 종료 뒤 WFS abstract fresh 차등과 schema 3/final bundle 조립을 재개한다. 실제 hosted/OCI·독립 분산 node·signed component evidence가 없으면 계속 HOLD다.
- final schema 2 CLI가 모든 logical digest를 실제 confined regular-file byte SHA-256에 결합하도록 보강하고 전체 Rust 품질 게이트를 통과했다. cell 343은 780초에 WMS reference media 오류 1건으로 무효화·격리했다. revision 4는 safe response fingerprint를 남기고 기본 zero-error budget 초과 즉시 종료하며 정상/복구/outage/first-error 계측을 통과했다. 실제 reference 10초·22 pair smoke 뒤 attached cell 414의 새 86,400초 run을 시작했고 첫 61초·88 pair checkpoint는 오류·분류·cardinality·readiness 불변식을 통과했다. 오류가 하나라도 발생하면 즉시 격리하고 fingerprint로 reference 운영 결함을 분류하며, 오류 0 final summary 전에는 내구 gate를 PASS하지 않는다.
- attached cell 414는 세션 경계에서 종료되어 마지막 revision 4 원자 checkpoint 182초·264 pair·양쪽 오류 0을 incomplete evidence로 격리했다. 완료 또는 실패로 오인하지 않고 잔여 소유 프로세스가 0임을 확인했으며 validated temporary cache만 정리했다. 다음 실행은 같은 86,400초·four-workload·candidate start 1·기본 error budget 0 계약으로 재시작하고, attached 실행 수명을 유지하면서 checkpoint만 비간섭 감시한다. completed final summary와 전체 cardinality/readiness/zero-error 불변식 전에는 HOLD다.
- 재시작 preflight와 후속 HTTP probe 3회에서 기준 서버가 비도달했고 configured PostGIS TCP 및 data_dir PostGIS store inventory도 사용할 수 없었다. 외부 값은 evidence에 기록하지 않는다. 기준 서버가 복구되면 먼저 bounded readiness를 확인하고 revision 4 zero-state 86,400초 run을 재개하며, PostGIS deployment relation이 준비되면 reference hits/result differential을 별도 실행한다. 그 전에는 기존 isolated rehearsal을 외부 parity로 승격하지 않는다.
- final acceptance를 schema 3으로 올려 detached signature bytes를 필수 artifact로 포함하고, signature-result JSON을 같은 open handle에서 hash·parse해 component decision/ID, source/image, evidence/signature, verifier binary/policy/trust-root와 exact 결합한다. previous schema 1/2와 false/stale/cross-spliced result는 fail-closed한다. 전체 workspace fmt/Clippy/unit/doc가 통과했다. 다음 외부 단계는 각 required component의 실제 signature/result를 독립 verifier에서 생성해 이 schema로 조립하는 것이며, 로컬에서는 임의 PASS manifest를 실제 cryptographic trust 증거로 승격하지 않는다.
- schema 3의 embedded release policy도 실제 `release-policy` artifact digest와 exact structural equality로 결합했다. 승인 revision 문자열을 유지하면서 성능/복구 SLO 또는 required fault set을 완화하는 입력을 거부한다. 다음 외부 조립은 승인된 정책 artifact와 모든 component signature/result를 동일 source/image bundle에 제공해야 하며 하나라도 없으면 HOLD다.
- schema 3의 raw `ReleaseEvidence`도 별도 artifact digest와 exact 구조로 결합했다. 최대 128 MiB의 동일-handle hash/capture로 실제 측정 배열과 evaluator 입력을 하나로 고정해 provenance만 재사용한 sample substitution을 거부한다. 기준 서버 복구 뒤 revision 4의 completed 24시간 summary를 이 artifact schema로 변환·결합해야 하며 incomplete checkpoint는 사용할 수 없다.
- hosted/measurement/distributed/node 구조 전체도 `acceptance-binding` artifact digest와 exact 구조로 결합하고 각 component signature-result가 common binding/policy/raw-evidence digest를 반복하게 했다. 다음 외부 assembler는 모든 component verifier가 정확히 같은 세 common artifact identity를 보고해야 하며 cross-spliced 결과는 invalid다.
- final bundle input은 최대 192 MiB stable non-symlink regular file로 제한하고 output은 새 경로에만 create-new+durability-sync한다. 외부 assembler는 매 인수 시도마다 새 output 이름을 사용해야 하며 기존 보고서나 immutable evidence를 덮어쓸 수 없다.
- artifact root를 canonical path로 고정하고 relative/output segment를 portable ASCII allowlist와 Windows device-name 거부로 제한했다. 외부 증거 패키지는 host별 path normalization에 의존하지 않는 255-byte 이하 `A-Z/a-z/0-9/-_.` 이름만 사용해야 한다.
- 모든 logical artifact binding은 lowercase ASCII/normalized separator 기준 distinct portable path identity를 가져야 한다. shared byte digest를 여러 gate가 재사용해도 파일은 logical ID별 별도 경로에 배치해 cross-host alias를 제거한다.
- canonical artifact root의 bounded recursive inventory가 declared regular-file path set과 exact해야 한다. 외부 archive는 unbound extra file, symlink, special entry, invalid/aliased name을 포함하지 않는 최소 evidence set으로 조립한다.
- final inventory는 모든 artifact를 두 번째 streaming SHA-256 pass로 다시 읽고 exact path→digest map을 비교한다. 외부 archive는 verification 중 mutation되지 않는 immutable storage에서 제공해야 한다.
### Final acceptance exact-directory inventory hardening (2026-08-15)

- Derive the only permitted directory identities from declared artifact-file parent prefixes.
- Reject empty or unreferenced directories and portable file/directory prefix aliases.
- Keep final acceptance on HOLD until the complete immutable external artifact archive and every external release gate are independently verified.

### Final acceptance PASS-only report materialization (2026-08-15)

- Persist the optional gate report only after the aggregate decision is PASS.
- Preserve HOLD/FAIL diagnostics on standard output and exit status without leaving a report artifact.
- Do not generate `FINAL_ACCEPTANCE_REPORT.md` until every external gate and component bundle is independently verified.

### Hosted main promotion checkpoint (2026-08-22)

- Preserve exact Rust source commit `97c336c7ebfa` on the pushed feature branch and draft PR #1.
- The pull-request CI passed test, network-isolated build, and supply-chain; request authorization before taking the draft PR ready and merging it into `main`.
- Keep Sigstore's manual-dispatch-on-`main` restriction intact; after an authorized merge, dispatch the workflow on `main` exactly once and independently verify downloaded immutable artifacts and source/binary bindings.
- Keep the 86,400-second endurance qualification manual/HOLD; do not start it automatically or treat earlier incomplete checkpoints as release evidence.

### Exact-main hosted evidence result (2026-08-22)

- PR #1 was merged with merge commit `be29512fe7d0`; automatic push CI and exactly one manual `main` dispatch both passed.
- Independently downloaded and verified all retained artifacts: restricted OCI archive, network-isolated build, three fuzz targets, six signed manifests, two signed component reports, and two-node distributed aggregate byte identity.
- Treat hosted build, hosted OCI precursor, signed fuzz, signed license review, and hosted two-node precursor as verified for this exact source/image.
- Continue with production distributed controls and automatic rollback, external native/unsafe-FFI audit, the remaining signed component reports, and final immutable bundle assembly. Keep the 86,400-second qualification manual/HOLD.

### Resume audit result (2026-08-22)

- No endurance candidate or active GitHub Actions run exists; the revision 4 scheduled task is idle with no future automatic trigger.
- Required environment names, path access, the configured reference service, and PostGIS are available without exposing configuration values.
- Do not repeat the completed exact-main hosted run and do not automatically start revision 4.
- Continue when external `DIST-001` production distributed/automatic rollback observations and the independent `FFI-001` semantic audit are supplied. Keep all dependent component, bundle, and final gates on HOLD until then.

### Native/FFI external audit intake (2026-08-22)

- Use the new fail-closed `native-ffi-audit-gate` and HOLD-safe operator template for `FFI-001`; do not substitute the automated inventory or locally synthesized evidence for an independent audit.
- Require exact source/image/lock/inventory bindings, policy-pinned auditor identity and trust root, a distinct builder identity, verified signature plus verifier identity, a signed audit statement, and complete observations for all four fixed semantic scopes.
- After an actual external PASS, independently verify the retained statement/signature and use the PASS report as the fixed `security-assurance/native-ffi-audit` check.
- Because this implementation changes source, publish a new immutable revision and regenerate hosted build/OCI/fuzz/component evidence before further final-bundle assembly. Keep revision 4 operator-manual.
- Branch revision `fe3944c3f9c0` and draft PR #2 now have successful test, network-isolated/restricted OCI, and supply-chain PR checks. Await explicit Ready/merge authorization; only an exact `main` revision may run the single manual signing workflow and become new release evidence.
- The cancelled duplicate push check was repaired by rerunning only its failed jobs once; both event histories are now green, the draft PR is clean/mergeable, and no workflow remains active.

### Exact-main FFI-gate hosted evidence result (2026-08-22)

- PR #2 was explicitly approved, moved from draft to Ready, and merged with the normal merge commit `71cf297f631f` on `main`.
- The merge-triggered push workflow passed test, supply-chain, and network-isolated/restricted OCI checks. The exact `main` revision had no prior manual run, so the signing workflow was dispatched exactly once; all nine jobs passed.
- Twelve retained artifact directories containing 64 files were downloaded into a new isolated local evidence root. Independent verification passed for the bounded network build, the 18-entry/five-layer OCI archive, three hosted fuzz targets, 35 byte-bound subjects in six Cosign manifests, two fixed-policy component reports and direct signatures, and byte-identical reconstruction of the two-node aggregate.
- The security matrix now records 47 automated PASS cases, one external PASS (`FUZZ-002`), and two external pending cases (`DIST-001`, `FFI-001`), so the aggregate decision remains HOLD.
- Keep ordinary push/PR CI limited to the already configured automatic gates. Run coverage/fuzz, distributed nodes, and signed component evidence only through an explicitly approved `workflow_dispatch` release gate; do not repeat this exact-main run.
- Continue with actual production distributed/automatic-rollback observations and an independently signed native/unsafe-FFI semantic audit. Keep revision 4 operator-manual and do not create final acceptance artifacts until every dependent component is PASS.

### DIST-001 honest HOLD intake (2026-08-22)

- Production distributed schema 1 could not represent an unperformed identity-revocation, shared-state, failure/partition, or rollback observation without falsely claiming success or being classified as an observed regression. Reproduce this boundary before accepting operator input.
- Schema 2 adds explicit `not_observed`, `not_injected`, and `not_triggered` states with strict zero-result invariants. An unperformed check is HOLD and cannot persist a report; a performed bypass, failed recovery, violated state, manual rollback, wrong image, or recovery-ceiling breach remains FAIL.
- Provide `rust/docs/production-distributed-input.template.json` as the only starting shape. It contains safe placeholders and zero observations, exits 3/HOLD, and creates no output report.
- Keep actual `DIST-001` external-pending until production observations replace every placeholder and the gate emits a PASS report that is signed and independently verified.
- Because this changes Rust source, the preceding exact-main hosted artifacts remain historical evidence for `71cf297f631f` but do not bind the new worktree. Accumulate external DIST/FFI inputs before paying for another hosted release run.
- Preserve the clean local checkpoint `d248f8679940` on `codex/dist001-hold-template`; do not push it or trigger Actions until the next release-source publication is explicitly approved.

### Cost-bounded hosted CI checkpoint (2026-08-22)

- Preserve the complete exact-main release workflow and its OIDC/source/image evidence contracts, but stop running expensive supply-chain and network-isolated OCI jobs on every feature push and pull request.
- Automatic events are limited to pull requests targeting `main` and pushes to `main`; both run only the bounded fast Rust/OGC job. New commits cancel obsolete work only within the same pull request.
- Run read-only dependency audits and unsigned fuzz checks on the weekly schedule without OIDC permission. Generate SBOMs and run network-isolated OCI, release signatures, component reports, signed fuzz and hosted nodes only through an explicitly authorized exact-main `workflow_dispatch`.
- Enforce event/job isolation with `SUPPLY-012` and ADR 0401. Keep the current branch local and do not trigger Actions merely to validate this scheduling change; publish it with the next intended release-source batch.
- Continue to require actual `DIST-001`, independently signed `FFI-001`, manual revision 4 completion, remaining signed components and the immutable final bundle. CI cost isolation changes execution cardinality only and does not close any external release gate.
- Preserve the clean local CI checkpoint `4e9aee6535ec` on `codex/dist001-hold-template`; do not push or dispatch it solely to measure savings.

### Current-source live differential rebinding (2026-08-22)

- Revalidated the required environment names, path access, target/source version identity, configured reference service and PostGIS without disclosing configured values. The revision 4 task is idle with no future run, no related process exists, and no GitHub Actions run is active.
- On exact local revision `4e9aee6535ec`, reference-backed PostGIS parity passed one configured feature type, the distinct reader/administrator role matrix passed six cases, and both reference and candidate observed backend lock wait, disconnect cancellation and follow-up recovery across four requests.
- The aggregate differential matrix then passed all 17 automated live runners and 72 requests with zero pending cases. Do not repeat this current-source live qualification unless source, reference configuration or fixture identity changes.
- The next dependency remains exact-source hosted build/OCI/attestation. Keep the branch local and avoid paid workflow execution until an intended release-source publication is authorized; continue local verifier, documentation and external-input readiness work meanwhile.
- Production `DIST-001`, independently signed `FFI-001`, operator-manual revision 4, remaining signed components and the immutable final bundle remain HOLD.

### Current-source local restricted OCI result (2026-08-22)

- With no endurance or hosted workflow active, exact local revision `4e9aee6535ec` completed a fresh locked/offline workspace release build in a pinned builder with network disabled and the source mounted read-only.
- The resulting runtime-only image passed non-root identity, read-only root filesystem, network-none, dropped capabilities, no-new-privileges, bounded temporary storage, health and graceful SIGTERM checks. The verifier reported `LOCAL_OCI_RUNTIME_GATE=PASS` and deliberately `LOCAL_OCI_RELEASE_EVIDENCE=false`.
- Retain this as local implementation/readiness evidence only. Gate 3 still requires an authorized exact-main hosted build and attestation; gate 4 still requires independently retained hosted OCI evidence. Do not spend Actions minutes merely to duplicate this diagnostic.

### Exact-main release-dispatch preflight (2026-08-22)

- The clean local candidate is five commits and 56 files ahead of local `main`, with no divergence behind it. Its branch does not yet exist remotely, and no GitHub Actions or manual release run is bound to the exact source.
- Three historical endurance-shaped summaries parse as completed zero-error smoke evidence, but none satisfies the required 86,400-second duration; release-eligible endurance summary count remains zero.
- Production distributed PASS input and independently signed native/FFI audit PASS input remain absent. Do not synthesize either input and do not treat local OCI or historical exact-main evidence as binding this new source.
- The next state-changing step is an authorized branch push followed by a PR, exact-main merge and exactly one manual release workflow. The feature-branch push itself is cost-free under ADR 0401, while the PR fast gate and final manual release consume hosted minutes.
- Await explicit authorization before creating the remote branch or incurring hosted usage. Continue to preserve the clean local revision and zero active workflow/endurance state.

### PR 3 bounded fast-gate result (2026-08-22)

- Fetched current remote `main` and found history-only divergence caused by the previously merged FFI PR. Rebased the two net-new DIST intake and CI-cost commits onto current `main`; stable patch identity and the entire previously verified source tree were preserved byte-for-byte.
- Published exact candidate revision `794cdc1cce0a` and created ready PR 3 targeting `main`. Feature-branch push produced zero workflow runs, as required by ADR 0401.
- Exactly one pull-request workflow ran for the exact source. Only the bounded `test` job executed and passed; scheduled security, supply-chain, coverage/fuzz, license component, two distributed jobs and network-isolated build remained skipped.
- PR 3 is open, non-draft, clean and bound to the exact source. Stop here: do not merge and do not dispatch the manual release workflow without separate authorization.
- After merge authorization, first observe the automatic main fast gate. Only then, with a second explicit approval, run the exact-main manual release workflow exactly once and independently verify retained artifacts.

### PR 3 exact-main merge fast-gate result (2026-08-22)

- With explicit authorization, merged PR 3 using a normal merge commit. Exact-main revision is `e2b12baf63a3`; the source branch was not deleted.
- The merge created exactly one `push` workflow for the exact revision. Only the bounded `test` job executed and passed; eight release-only jobs were skipped. Active workflows returned to zero.
- Exact-main manual-dispatch cardinality remains zero. Do not start the manual release workflow without separate authorization.
- The next authorized release action, when approved, is exactly one manual workflow on `main`, followed by independent download and verification of OCI, attestation, fuzz, signed component and two-node artifacts. Historical evidence must not be substituted for this source.

### PR 3 exact-main manual release result (2026-08-22)

- The separately approved exact-main manual release run `32545776531` executed exactly once for `e2b12baf63a3`; all nine release jobs succeeded and manual cardinality is one. Do not dispatch it again.
- Independently verify and retain the twelve artifacts: six manifest signatures, two component-report signatures, 37 subject byte bindings, hosted-build six-file reproduction, distributed two-file reproduction, and all 570 corresponding-source ZIP entry contents passed.
- The exact-main security matrix now has 49 automated PASS cases, hosted `FUZZ-002` PASS, and only external `DIST-001` plus `FFI-001` pending. Keep the aggregate decision HOLD.
- Continue with actual production distributed/automatic-rollback observations and the independent native/unsafe-FFI semantic audit. Then materialize the dependent seven component reports and immutable bundle only after their real inputs pass.
- Keep revision 4 operator-manual. Do not start, resume, or duplicate the 86,400-second endurance run from this workflow-verification track.

### Current-source environment-bound differential evidence (2026-08-23)

- Preserve exact local revision `5679ebb0a274` as the current differential-evidence checkpoint. The required ten environment names, path access, configured reference readiness and PostGIS connectivity pass the non-disclosing preflight; no endurance process, candidate process, active GitHub Actions run or automatically eligible revision 4 trigger exists.
- Bind live evidence to a machine-readable environment identity produced from four authenticated reference service probes, two configured PostGIS fixture probes and four runner/toolchain observations. Persist only aggregate SHA-256 identities and counts; secret values and endpoint values must remain non-materialized.
- Retain the one successful Windows-host execution of the differential component writer: all five required checks pass, the core matrix contains 17 execution cases and 76 requests, PostGIS exact parity covers one configured feature type, cancellation covers four requests, and known-difference pending count is zero. The earlier Linux ELF candidate attempts produced no component output and are not successful evidence.
- Treat the generated component as local unsigned readiness evidence only. A future authorized exact-main release must independently retain and verify the same environment-bound inputs and a pinned signature before the differential release component can pass.
- Keep official OGC CITE evidence, production `DIST-001`, independently signed `FFI-001`, production OCI/rollout/migration observations, operator-manual revision 4, the immutable final bundle and final acceptance on HOLD. Do not start revision 4 or any GitHub workflow from this track.

### Host-compatible current-source differential rebinding (2026-08-23)

- Preserve local revision `73482fec755a` as the next source checkpoint. Reproduce the missing host-executable contract first: the differential writer self-test must fail before implementation because the host-format assertion does not exist.
- Require a complete PE header on Windows and ELF magic on Linux after regular-file/digest intake but before any live-capture environment is set. Reject unsupported hosts and foreign-format candidates before reference, PostGIS, candidate startup or output staging. Keep this ordering under `SUPPLY-045` and ADR 0448.
- Re-run fmt, all-target/all-feature Clippy with warnings denied, workspace unit/doc, differential self-tests and the complete security matrix. The automated result is 82/82 PASS with the three real external inputs still pending and aggregate HOLD.
- Because source changed, do not reuse the `5679ebb` local OCI or differential component as current evidence. Build `73482fe` once in a new clean source worktree and retain only release-ineligible local OCI evidence. Re-observe environment identity and execute one new Windows-host live component writer with an exact current-source candidate.
- The current-source local OCI and unsigned differential component now pass. Retain the independently checked 5/5 fixed checks, 17 cases/76 requests, one exact PostGIS feature type, four cancellation requests, zero pending known differences and 4/2/4 environment probe binding. Require an authorized exact-main signature and independent retained verification before promoting this component to release evidence.
- Continue with official external CITE, production `DIST-001`, independent signed `FFI-001`, production OCI/rollout/migration/rollback observations, operator-manual revision 4 and immutable final assembly. Do not push, dispatch Actions or start revision 4 without the applicable authorization.

### Official WMS CITE continuation (2026-08-23)

- Preserve exact-main manual run `32618267144` as the single verified run for source `78bf98e`; never redispatch it. Keep its independently verified Cosign/component/OCI/fuzz/distributed artifacts as exact-source evidence only.
- Continue WMS 1.3 from the 280/42 official TEAM Engine checkpoint. Re-run only after a coherent local fix batch and always use a new isolated candidate binary and report directory.
- First verify the pending EPSG:4326 advertised-axis and transparent BLANK corrections. Then address the remaining failure groups in dependency order: unsupported raster/group GetMap and GetFeatureInfo routes, LegendURL format/size metadata, multi-layer FeatureInfo response semantics, and any residual direct/inherited CRS cases.
- Require focused tests, real data_dir integration, fmt, all-target/all-feature Clippy with warnings denied, workspace unit/doc tests, and an official zero-leaf-failure report before promoting `CITE-001-WMS13`.
- Do not start revision 4 endurance from this track. Do not push, merge, or dispatch another GitHub workflow without separate authorization.
- Continue from the newer 285/38 checkpoint. Prioritize capability-filtering or complete execution for the seven failing raster/group layers, then their eight queryable FeatureInfo routes, five LegendURL size and three LegendURL format cases, multi-layer FeatureInfo, the outside-CRS blank response, and the final direct-CRS case.
- That sequence is now complete in isolated run r15: all 338 official WMS 1.3 assertions pass with zero leaf or inherited failures. Preserve r12/r13 as preflight-only diagnostics, r14 as the final failing checkpoint, and r15 as the current local-source zero-error report.
- Continue with the other six pinned official suites. Do not assemble or sign the OGC conformance component until all seven raw reports are zero-error and bound to one immutable candidate identity.

### Official WMS 1.1 and WFS 1.0 continuation (2026-08-23)

- Preserve isolated WMS 1.1.1 run r4 as a zero-error checkpoint: all 128 official assertions pass with zero inherited failures. The legacy WMTVER/request alias, DTD/service name, exception media/envelope, flattened named-group capability view and metadata URL profile are now regression-covered.
- Preserve WFS 1.0 r3 as the pre-fix diagnostic and release-profile r4 as the current checkpoint. The current report has 14/149 aggregate passes: all 8 GetCapabilities leaf assertions and the 3 DescribeFeatureType legacy error assertions pass; 130 leaf failures and 5 inherited failures remain.
- Keep WFS 1.0 on HOLD. The remaining 5 DescribeFeatureType schema assertions and all 125 GetFeature/comparison/spatial-filter assertions address the standard `cdf`/`cgf` CITE fixture, which is not published by the configured data_dir. Do not fabricate protocol responses or reinterpret deployment layers as that fixture.
- The next external prerequisite is a read-only, exact standard WFS 1.0 CITE fixture deployment containing `cdf:Other`, `cdf:Fifteen`, `cdf:Seven`, `cdf:Nulls`, `cgf:Points`, `cgf:Lines`, `cgf:Polygons`, `cgf:MPoints`, `cgf:MLines` and `cgf:MPolygons`. After deployment, create a fresh candidate/report directory and require zero leaf and inherited failures.
- Continue locally with the independent WFS 1.1/2.0, WMTS 1.0 and WCS 1.0 suites where their fixtures are available. Do not dispatch GitHub Actions or start revision 4 from this workstream.

### Official WMTS 1.0 completion (2026-08-23)

- Preserve r1-r5 as failure-first diagnostics and r6-r8 as zero-leaf-failure runner-verdict diagnostics. Do not overwrite or relabel their evidence.
- Preserve hash-verified isolated candidate r6 and fresh official run r9 as the current local WMTS checkpoint: 62 CTL assertions, 45 passes, 17 official optional-profile skips and zero direct or inherited failures, with the exact pinned Suite marker and CTL/EARL container accounting gate PASS.
- Keep the strict general CRS domain contract. The map-only Web Mercator polar clamp and bounded no-BBOX fallback apply only to visualization where the requested world envelope has no single valid local projected BBOX; feature and scan ceilings remain mandatory.
- Continue with the WFS 1.0 standard fixture prerequisite and the immutable seven-suite candidate/signature/component assembly. Do not promote this unsigned single-suite report, dispatch GitHub Actions, or start operator-manual revision 4 from this workstream.

### Exact-main local differential component closure (2026-08-25)

- Preserve the create-new `dbf5170` local differential directory and its detached regular Candidate. Do not splice it into the immutable hosted download or overwrite either evidence root.
- Retain the exact 4/2/4 non-materializing environment identity and five-check PASS report: 17 cases, 76 requests, one exact PostGIS feature type, four cancellation requests and zero pending known differences.
- Keep the independently regenerated byte-exact report and zero sensitive-value, credentialed-URI, staging and owned-process observations as local verification evidence.
- Do not promote the differential component to release PASS until its exact report is signed and independently verified with the pinned Cosign policy. Continue with the real OGC, security, migration, OCI, rollout and distributed production inputs; do not synthesize or waive them.
- Do not dispatch another GitHub workflow or start revision 4 from this track.

### Exact-main official OGC CITE local closure (2026-08-25)

- Preserve the create-new 29-file `dbf5170` candidate-set output and every historical failure checkpoint. Never resume or splice a partial suite directory.
- Retain the one ordered single-Candidate PASS: WMS 1.1 88/88, WMS 1.3 222/222, WFS 1.0 290/290, WFS 1.1 99/99, WFS 2.0 applicable 290 PASS/522 official optional skips, WMTS applicable 45 PASS/17 official optional skips and WCS 1.0 80/80.
- Keep the independent zero failure/not-tested/warning, exact source/binary, policy/source preparation, non-materialization, tracked-source and cleanup checks with the local evidence. The isolated fixture PostGIS must remain stopped outside an explicit qualification.
- Do not label the local candidate set as release evidence. Next repeat the exact suite set against the immutable release image, obtain an independently verified runner signature over that exact statement, assemble schema-3 OGC evidence, then create and independently verify the signed five-check OGC component under the pinned policy.
- Continue other production-input work without dispatching another workflow or starting revision 4.

### Immutable-image OGC CITE transport prerequisite (2026-08-25)

- Preserve local clean commit `a8353c3` on `codex/ogc-cite-oci-target`. It adds only a strict numeric-loopback external Candidate transport and does not attest an image.
- Require exactly one owned binary or external Candidate endpoint. Reject hostname resolution, non-loopback IP, HTTPS, credentials, non-root paths, query and fragment before readiness or TEAM Engine execution.
- Preserve `candidate_execution_mode` and existing target/environment sanitization in success and diagnostic manifests. Keep console/candidate-set policies, internal OGC 10/10 and automated security 90/90 as regression gates.
- Next implement an OCI-owned wrapper that verifies the retained archive digest and image ID, launches one restricted non-root/read-only/capability-free container, proves loopback port and health, passes its exact identity into the ordered candidate-set runner, and always cleans up without exposing environment values.
- Do not treat the transport commit as CITE release evidence, push it, dispatch Actions, or start revision 4 without the applicable later authority.
### Exact-main immutable OCI OGC qualification result (2026-08-25)

- Preserve the pre-container identity failure and the `r2` default-deny WMS checkpoint as immutable,
  non-resumable diagnostics. Do not overwrite, resume or splice either into the successful run.
- Preserve local runner commits `c8b42a2` and `1fa2eb3` plus the create-new `r3` 29-file output. The
  retained archive config digest and its hashed OCI manifest descriptor are separate mandatory
  identities; never replace either check with a mutable image tag.
- Treat the seven-suite exact-cardinality PASS as immutable-image local qualification only. Next bind
  the exact raw report set and runner source to an independently verified signature, assemble the
  schema-3 OGC evidence, and produce the signed OGC component under the fixed component policy.
- Continue the remaining real production observations and independent audit inputs in dependency
  order. Do not dispatch another release workflow and do not start revision 4 from this workstream.
### OGC runner signature handoff checkpoint (2026-08-25)

- Preserve the create-new ten-file signing request and exact `execution-statement.json` bytes. Never
  edit, regenerate or replace those bytes after an external signature is issued.
- Next obtain one detached signature from the approved independent runner identity, verify it through
  a distinct verifier and trust root, then assemble schema-3 OGC evidence and run the existing strict
  CITE intake. Only after that passes may the five-check OGC component be created and signed.
- Keep `awaiting_signature` and `release_eligible=false` until the cryptographic evidence exists. Do
  not dispatch a new workflow, push the local branch or start revision 4 without separate authority.

### Cryptographic OGC runner-signature intake checkpoint (2026-08-25)

- Preserve the new direct verification boundary: release-mode CITE intake must execute the exact
  policy-bound Cosign 3.0.6 verifier over the statement and bundle. Never replace this with a
  manifest label or operator-authored verification-result JSON.
- Populate a new operator-owned policy from the HOLD-safe template with hashes of the approved
  verifier, trust root, certificate identity text and issuer text. Supply raw identity/issuer only in
  the verifier process environment and never in evidence or logs.
- Once the independent signature arrives, build one create-new schema-3 evidence root, run direct
  intake and the combined OGC matrix, then assemble and independently sign the five-check OGC
  component. Until all of those pass, retain HOLD and do not dispatch another workflow or start
  revision 4.

### Signed OGC evidence finalizer checkpoint (2026-08-25)

- Preserve the unsigned-rejection and create-new boundary. The finalizer must remain the only
  supported transition from the preserved signing request to schema-3 evidence; manual manifest
  authoring or a verification-label-only transition is forbidden.
- When the real independent Sigstore bundle and approved trust inputs arrive, run the finalizer once
  against a new output path, then run the combined OGC matrix and five-check component writer. Sign
  and independently verify that component before promoting OGC readiness.
- The finalizer does not remove the external dependency: keep the request awaiting signature and all
  related release gates HOLD. Continue independent production DIST-001, FFI-001 and rollout/recovery
  observation preparation locally without pushing, dispatching Actions or starting revision 4 unless
  separately authorized.

### Redacted runner verification-policy preparer checkpoint (2026-08-25)

- Use the policy preparer once only after the approved trust-root file and the two signature identity
  environment variables are present. Never copy their raw text into JSON, logs or operator notes.
- Preserve create-new output and bind that exact policy file, verifier and trust root to both direct
  runner verification and schema-3 finalization. A changed identity, issuer, verifier or trust root
  requires a new policy directory and a new independent verification; never edit an existing policy.
- The producer is locally ready but has not produced a real policy. Continue HOLD until the approved
  external inputs arrive; do not infer workflow, push or revision-4 authority.

### External-input resume boundary (2026-08-25)

- Resume only after at least one real dependency changes: provide the two signature identity
  environment names, approved trust-root bytes and returned signature bundle; provide production
  DIST-001 or independent FFI-001 observations; explicitly authorize publication/hosted execution;
  or return a qualified operator-manual revision-4 summary.
- On signature availability, create one new verification-policy directory, run the schema-3 finalizer
  once, execute the combined OGC gate, assemble the five-check component, and independently sign and
  verify it. Never reuse a partial output or synthesize a signer/trust identity.
- Preserve the current clean local commits and all runtime checkpoints. Do not rerun unchanged local
  tests, dispatch Actions, push, or start revision 4 while the external state remains unchanged.

### Native exact-source continuation checkpoint (2026-08-28)

- Keep `db2649eb6419` as the current local native package source until another reviewed source change
  is required. The package verifier, complete Rust quality gate, automated security matrix, unsafe/FFI
  inventory, dependency policy and exact package PE import allowlist now pass for this checkpoint.
- Preserve the current-source Windows direct-runtime, local shadow/canary/rollback and isolated
  migration/backup/restore/rollback rehearsals as diagnostic evidence only. Promote none of them until
  the administrator-authorized Windows Service lifecycle and ACL checks, an actual native traffic
  controller rollback, and approved storage/RTO/RPO observations exist.
- Recreate the seven-suite OGC candidate only against the isolated authoritative `cdf`/`cgf` PostGIS
  fixture. The preserved data directory alone currently yields WMS 1.1 `59/59`; the fixed profile is
  `88/88`. Do not relax cardinality and do not load the destructive source SQL into the shared
  PostGIS database. Starting the existing isolated Compose fixture or provisioning another disposable
  PostgreSQL instance requires a separately authorized state-changing step.
- Current-source differential execution is complete at the raw qualification layer: 17 cases and 76
  requests, the reference-backed PostGIS feature result, and reference/candidate disconnect,
  cancellation and recovery observations pass for the exact package. Do not pass an invented OCI
  image digest to the legacy component writer. Add or approve a native-specific signed component
  binding before promoting this gate from qualification PASS to release PASS.
- After the isolated fixture is live-ready, run all seven suites once for the same immutable native
  binary, then complete the native differential component binding, independent FFI audit and native
  artifact signing. Revision 4 remains the final exactly-once step after every preceding native gate
  is frozen and PASS.

### WFS 1.0 CITE fixture source-closure checkpoint (2026-08-28)

- Preserve the restored standard-fixture validator as a mandatory dependency of both Compose
  preflight policy and the aggregate security tool inventory. Its source-only contract remains fixed
  at 102 regular files, ten release-applicable feature types and fourteen destructive SQL tables.
- Attempt 4 currently passes the read-only zero-state preflight with no owned container, network or
  volume and no port conflict. Do not treat preflight PASS as execution evidence and do not invoke
  the state-changing launcher without separate approval.
- After an authorized isolated launch reaches actual live readiness 10/10, run the same immutable
  native binary through all seven fixed-cardinality suites. Preserve failures as new attempts; never
  splice results or weaken the 88/88 contract.

### Native differential component identity checkpoint (2026-08-28)

- Preserve schema-1 compatibility while requiring exactly one candidate identity: OCI components
  retain `candidate_image_digest`, while the Windows native profile uses only
  `candidate_binary_digest`. Never populate both and never substitute an old image digest.
- Generate a fresh binary-bound component only from an exact clean source and exact packaged binary.
  Validate all five artifacts locally, then stage it for the dedicated manual native signer.
- Workflow dispatch and external signing remain separately authorized steps. After one approved run,
  independently verify the returned report and bundle with the binary identity before promoting the
  differential gate.

### Exact native differential component checkpoint (2026-08-28)

- Preserve exact source `d2e352c103ef` and its verified nine-file/385-dependency native package as
  the current differential candidate. The clean-worktree environment identity, five-check component
  and seven-file signing input are one inseparable unsigned evidence set.
- The raw qualification is PASS at 17 cases and 76 requests, including exact PostGIS result parity
  and disconnect cancellation/follow-up recovery. Do not rerun or replace it merely to obtain a new
  digest.
- The next transition requires explicit publication/signing authority: commit the exact seven files
  to the fixed evidence path, dispatch the native manual signer exactly once, then independently
  verify the returned bundle. Until that transition, retain differential release status as HOLD.
