# TasteGeo Release Readiness

## 2026-08-28 native-first release readiness rebaseline

The active first-release decision is now selected by
`rust/docs/native-release-profile.json` (`native-windows-v1`). Windows x86_64 native deployment is
required. Linux x86_64 and both macOS architectures remain preview until actual-OS evidence exists.

Production OCI runtime, Kubernetes multi-zone `DIST-001`, Kubernetes network partition, Kubernetes
canary, and Kubernetes automatic rollback are `DEFERRED` to later deployment profiles. They are not
counted as PASS and are not first-native-release blockers. Existing evidence remains preserved under
its original immutable source/image identity.

The native release remains `HOLD`. Required unresolved gates are Windows native build/service/runtime
qualification, native shadow/canary/automatic rollback, migration/backup/isolated restore,
independent native/FFI audit, current-source SBOM/provenance/source-binary binding, terminal revision 4
and final immutable acceptance. Revision 4 was not started by this rebaseline.

2026-08-25: local commit `a8353c3` closes the console transport prerequisite
for immutable-image OGC CITE without claiming image evidence. Candidate mode
now accepts exactly one owned binary or strict external endpoint; external
input is confined to numeric loopback plain HTTP at root path and rejects
hostname resolution, remote IP, TLS, credentials, path, query and fragment.
Manifests preserve the execution mode and endpoint sanitization. PowerShell
parsing, console/candidate-set policies, internal OGC 10/10 and automated
security 90/90 pass; external OGC plus production security remain HOLD. The
next implementation is an OCI-owned orchestrator that verifies the retained
archive/image, restricted container, loopback publication and cleanup before
calling this transport. The branch is local and unpublished, with no workflow
or revision 4 execution.

2026-08-25: exact-main `dbf5170` now passes one fresh, ordered, single-Candidate
official OGC CITE local qualification. The exact pinned suites report WMS 1.1
88/88, WMS 1.3 222/222, WFS 1.0 290/290, WFS 1.1 99/99, WFS 2.0 290
applicable PASS plus 522 official optional skips, WMTS 45 applicable PASS plus
17 official optional skips, and WCS 1.0 80/80. Independent checks confirm
failure/not-tested/warning totals 0, exact source/binary binding, tracked source
unchanged, no environment or target URL materialization, and no residual link,
staging, Candidate or TEAM Engine process. The isolated PostGIS fixture was
returned to its prior stopped state. The 29-file result is deliberately local,
unsigned and `release_eligible=false`; OGC release readiness remains HOLD on a
same-suite immutable release-image execution, verified detached runner
signature and independently verified signed component. No GitHub workflow or
revision 4 execution occurred.

2026-08-25: exact-main `dbf5170` differential component assembly is locally
PASS and independently reproducible. One detached clean exact-main source and
one host-compatible regular release Candidate are bound to the already
verified hosted image identity and a new 4-reference/2-PostGIS/4-runner
non-materializing identity. All five fixed checks pass: 17 cases/76 requests,
one PostGIS feature type exact for status/media/matched count, four cancellation
requests and zero pending known differences. A separate repository gate
reproduces the component report byte-for-byte; source/binary bindings and
sensitive scans pass, with no staging or Candidate process left behind. This
is unsigned local evidence. Differential release readiness therefore remains
HOLD until the exact PASS report receives and passes an independently retained
pinned-Cosign signature; no workflow or revision 4 execution occurred.

2026-08-25: the post-verification closure audit is PASS. Exact-main manual
cardinality remains one, with nine successful jobs and one schedule-only skip;
active Actions and revision-4 workers are zero. All twelve artifacts are
unexpired and the isolated 64-file download still matches its immutable digest
manifest with zero mismatch. Feature inventory/matrix generation is twice
byte-stable at 221 features with no core unanalyzed or unclassified entries.

2026-08-25: exact-main `dbf5170` manual release run `32817722280` and isolated
independent verification are PASS. One dispatch produced nine successful
executable jobs and twelve expected artifacts. One new isolated download holds
64 regular files and no links. Repository network/runtime/fuzz/SBOM verifiers
pass; pinned Cosign 3.0.6 verifies six detached manifests, 37 subjects and two
component reports. Hosted-build/license reports and distributed aggregate
reproduce byte-for-byte. Corresponding source reproduces all 803 entry names,
lengths and content digests; platform ZIP wrapper bytes are noncanonical but
contents mismatch 0. Standalone server/build evidence binding and downloaded
artifact sensitive scans pass. This closes current exact-main hosted build,
OCI archive, hosted fuzz, two hosted nodes, license review and hosted-build
component evidence. It does not prove production `DIST-001`, independent
`FFI-001`, production rollout/recovery, seven remaining signed components,
revision 4 or the final immutable acceptance bundle, so overall readiness
remains HOLD.

2026-08-25: exact-main manual-release authority is the same blocking dependency
for three consecutive resumed goal turns. Main is still `dbf5170`, with one
automatic PASS and zero manual runs; active Actions and revision-4 workers/tasks
are zero. All safe source, policy, capacity and independent-verifier preflights
are PASS. Readiness remains HOLD and goal execution is blocked until one
explicitly authorized exact-main manual dispatch completes; revision 4 remains
separately prohibited.

2026-08-25: the independent artifact-verification host preflight is PASS.
Pinned Cosign 3.0.6, all seven required repository verification scripts, a
writable create-new isolated artifact parent, exact cleanup, zero conflicting
future download roots and about 511.8 GiB free capacity are confirmed. Expected
download size is approximately 67.5 MiB. This closes local verifier-host
readiness only; no exact-main hosted artifacts exist for this revision and no
signature/component gate is promoted until a separately approved manual run is
downloaded and independently verified.

2026-08-25: exact-main manual-release read-only preflight is PASS, but dispatch
is not authorized. Main `dbf5170` and merged head `4bbb2ea` have identical Git
tree bytes (`e9aec9b`), exact-main manual cardinality is zero, and there are no
active Actions or revision-4 workers/tasks. Eleven required verifier/runbook/
policy files are present. A manual run is expected to retain 12 artifacts for
30 days and, based on five recent runs, add about 67.5 MiB. The repository
currently retains 222 unexpired artifacts totaling about 1,254.5 MiB. This is
capacity and source-closure preparation only; hosted OCI/attestation/signing
and component evidence remain HOLD until a separately approved exact-main run
completes and is independently verified.

2026-08-25: PR #7 exact-main merge fast gate is PASS. One Ready transition and
one merge-commit operation produced two-parent exact-main `dbf5170` from base
`aefdd5f` and head `4bbb2ea`. Its only exact-SHA automatic push run
`32815563618` passed in 8m5s with one successful bounded fast job and eight
skipped release-only jobs. Exact-main manual cardinality, active/queued Actions
and revision-4 workers are zero. This closes merge and main fast-gate readiness
only; hosted OCI/attestation/signing, external component evidence and revision
4 remain HOLD pending separate authorization and execution.

2026-08-25: the same PR #7 Ready/merge authorization boundary has recurred for
three consecutive goal turns. Exact head `4bbb2ea` remains Draft/Open, CLEAN
and MERGEABLE with zero failed/active checks and a clean publication worktree.
All safe pre-merge local gates are already refreshed. Readiness remains HOLD
and goal execution is blocked on explicit Ready/merge authority; manual
exact-main release/signing and revision 4 remain separate later approvals.

2026-08-25: PR #7 exact-head local release preflight is PASS without workflow
dispatch. CI-cost, container/source, hosted build-trace, network-build evidence,
runtime-archive, hosted-build component, two-node distributed, hosted-fuzz and
external-security policies/self-tests all pass. Automated security is 90/90
PASS, external PASS is 0 and pending is 3, so security remains HOLD. A bounded
sanitizer campaign passes all three local parser/decoder targets. These are
contract and local execution observations only; no hosted artifact, signature,
production distributed/FFI evidence, exact-main binding or revision-4 summary
was created.

2026-08-25: PR #7 read-only merge preflight is PASS. It remains Draft/Open and
cleanly mergeable from `aefdd5f` to `4bbb2ea`, with four commits, 23 files,
zero binary-like files, zero forbidden runtime/artifact paths, one successful
bounded fast check and zero active or failed checks. No workflow was added or
rerun. This is merge readiness, not merge authorization; exact-main hosted
release evidence and all dependent external/manual gates remain HOLD.

2026-08-25: fresh environment-inclusive Phase 0 and local differential
regression are PASS. All ten required variable names, role separation, paths,
reference/PostGIS reachability, 13 contracts, 15 fixtures, isolated PostGIS
rehearsal and workspace unit/documentation tests passed. Compatibility output
was byte-stable across two generations at 221 features, core unanalyzed 0 and
unclassified 0. The live matrix passed 17/17 cases and 76 requests with pending
0, including reference/Candidate lock wait, disconnect cancellation and
follow-up recovery. Separate reference-backed PostGIS parity passed exact
status/media/matched count for one feature type (3/3), and cleanup left zero
Candidate processes. This is unsigned local environment evidence and is not a
hosted exact-PR-head component, so the table's signing, production, official
CITE, clean acceptance and revision-4 requirements remain HOLD.

2026-08-25: draft PR #7 publishes exact branch head
`4bbb2ea7cccf827dff59d7277cbcdadb74f8e2ea`, and its only pull-request run
`32810969471` is PASS. The bounded fast job passed fmt, all-target/all-feature
Clippy with warnings denied, workspace all-feature unit/documentation tests,
the internal OGC matrix and all 34 release-runbook source references. Every
release-only job skipped; no Action remains active or queued. The PR stays
Draft/Open and cleanly mergeable, with matching local/remote heads. This closes
publication fast-gate readiness only. Merge, exact-main hosted OCI/signing,
production observations, the external component gates and revision 4 remain
HOLD and require their own authorization/evidence.

2026-08-25: local commit `4bbb2ea` makes runbook source closure a direct PR
fast-gate invariant without enabling a paid release job. CI-cost mutation tests
require the exact network-free step, and the complete local equivalent passes
fmt, all-target/all-feature Clippy with warnings denied, workspace all-feature
unit and documentation tests, internal OGC profile verification and all 34
runbook references. The diff is three text files with no configured sensitive
value. This proves local hosted-readiness only: the branch remains unpublished,
no GitHub runner has executed it, and hosted OCI/attestation/signing,
production observations and revision 4 remain HOLD.

2026-08-25: the standalone release-evidence runbook is now source-closed on
local commit `4d2c8e5`. Twelve active executable references and three helper
files formerly available only in the parent orchestration checkout are carried
in the Rust repository, with nine runners adapted only to the repository root.
The derived policy resolves all 34 current references, helper/dependency and
portable-root checks pass, all changed PowerShell parses, and mechanical import,
diff/fmt, container policy and sensitive-value checks pass. Automated security
is 90/90 PASS, while external PASS is 0 and pending is 3, so security remains
HOLD. Source closure is not execution evidence: performance, recovery,
scheduled-task, hosted, production or 86,400-second runs were not started.
The three-commit branch is local/unpublished and requires one explicit push/PR
approval before the hosted dependency can advance.

2026-08-25: local shadow/canary rollback wiring is executable and PASS on
`ecc80da`, but remains non-release evidence. A missing documented launcher was
reproduced by policy, then restored with two owned isolated Candidate
processes. Four safe reads advanced shadow and canary, injected canary loss
caused rollback, process-local routing selected stable, and four post-rollback
reads remained exact. Windows Cargo hard links are accepted without accepting
symbolic links, a successful rehearsal returns exit 0, existing evidence is
not overwritten and no process remains. This does not prove production
traffic mirroring, hold periods, external orchestration or automatic rollback.
Both `ecc80da` and its parent `4b1ce96` remain local/unpublished; hosted signed
image identity, production rollout observation and revision 4 remain HOLD.

2026-08-25: the local immutable image/state rollback rehearsal is PASS but is
not release evidence. With all related workers, scheduled work, Actions and
containers idle, two distinct immutable local images completed a restricted
previous-current-previous sequence. Readiness and WMS/WFS/WMTS remained
healthy, catalog state, WMTS cache and read-only source bytes were identical
after both transitions, graceful exits succeeded and cleanup left zero
containers. The evidence explicitly records `release_eligible=false` and
`automatic_rollback=false`; therefore production shadow/canary traffic,
automatic rollback, hosted exact-source image identity, registry/attestation
and signatures remain HOLD. No remote publication, workflow or revision 4 run
occurred.

2026-08-25: local branch `4b1ce96` repairs a real OCI preflight defect and is
fully verified but not release evidence. The pre-fix runner failed vendoring
outside the Rust current directory; its regression policy now requires the
explicit Cargo manifest. A clean checkout passes pinned network-none release
build, fixed non-root/read-only/no-network/capability-free runtime, health and
graceful stop. Production mounts pass two restarts, 10 safe reads, 5 authorized
writes and stable data/cache/state, while the local image also binds a passing
five-check differential component. Full fmt/Clippy/workspace unit/doc tests
pass. CI-cost policy/self-test and a clean two-text-file publication diff also
pass; the remote branch and active Actions are absent. Readiness remains HOLD
because the commit is local/unpublished and every artifact declares local
release ineligibility; hosted build, attestation, signature and exact-main
identity still require PR/merge and a separately approved manual workflow.
Revision 4 was not started.

2026-08-25: exact-main live differential and reference-backed PostGIS gates are
freshly PASS as local environment-bound observations. All 17 cases and 76
requests pass with zero pending; authenticated reader/admin decisions,
capability structures and core WMS/WFS/WMTS/WCS behavior are covered. The
configured PostGIS type has exact status, media and matched count (3/3), and
both servers demonstrate lock wait, disconnect cancellation and follow-up
recovery. A secret-free 4-reference/2-PostGIS/4-runner identity and bounded
28.69 MiB release Candidate are preserved against clean exact-main. Readiness
still remains HOLD: Docker is unavailable, no actual exact-source hosted OCI
digest exists, and therefore the differential component cannot yet be bound,
signed or promoted. The complete Phase 0 aggregate regression also passes its
13 contracts, 15 fixtures, PostGIS rehearsal, Clippy and workspace unit/doc
tests. No manual workflow or revision 4 execution occurred.

2026-08-25: separate-PC transfer integrity tooling is PASS. A create-new
generator binds exact source, Candidate and all five qualification artifacts
into an eight-file non-sensitive manifest, and the destination verifier rejects
links, inventory drift, size/digest mutation, wrong source and overwrite. Its
synthetic fail-closed self-test plus the updated runbook contract pass. A probe
against retained current evidence fails closed without creating output. This
does not replace live qualification: the reference service, WMS/WCS/mixed/
paired runs, current manifest and 86,400-second result are still absent, so the
endurance release gate remains HOLD.

2026-08-25: the separate-PC revision 4 procedure is now executable rather than
cardinality-ambiguous. A checked policy fixes qualification-host WMS 10,000,
WCS 10,000, Mixed 1,000 iterations/four workloads, paired 300 seconds, zero
error budgets, memory floors, exact binary/no rebuild, local ImageN/data_dir
capture and complete manifest transfer. The task-contract test passes. This is
preparation evidence only: no current exact qualification manifest or
86,400-second result exists, so endurance readiness remains HOLD.

2026-08-25: exact-main manual-release local preflight is PASS but dispatch is
HOLD. CI cost, binary provenance, hosted-build/distributed, container source,
runtime artifact, hosted fuzz and the 90-case automated security matrix all
pass on clean `aefdd5f`, closing the known repository-closure uncertainty.
No hosted artifact or signature was produced and exact-head manual cardinality
remains zero. The previous named prohibition on manual release/revision 4 is
preserved until a specific later authorization; remote-host revision 4 also
requires new exact binary qualification before its independent manual start.

2026-08-25: exact-main `aefdd5f` passes all 90 automated security cases after
the hosted-security repair; the three required external cases remain pending,
so security remains HOLD rather than promoted. The separate-PC revision 4
binding probe fails closed before process start because retained qualification
identity does not bind current source/binary. Existing checkpoint and summary
bytes remain unchanged, no listener was created, and none of three retained
final qualification sets matches the current Candidate digest. A remote host
must perform full exact-main WMS/WCS/mixed/paired qualification and generate a
new manifest before the 86,400-second task can be eligible. No manual release
or revision 4 execution occurred.

2026-08-25: PR 6 exact-main merge fast gate is PASS. One Ready transition and
one two-parent merge produced exact-main `aefdd5f` from prior main `9fdb6b8`
and repair head `6af413d`. The only exact-head automatic main run,
`32802209734`, passed its bounded test job while eight release-only jobs
skipped. Exact-head manual runs, active Actions and endurance workers remain
zero; revision 4 has no future trigger. The separate-host revision 4 runbook
now fixes exact source/binary/qualification transfer or requalification,
secret-free environment recreation, one-task/no-resume semantics and complete
evidence return. This is preparation only: manual release, signed exact-main
artifacts and the 86,400-second run remain HOLD.

2026-08-25: the same PR-authorization/reference-runtime dependency has now
recurred for three consecutive goal turns, so the goal is BLOCKED rather than
left active at an impasse. PR 6 remains exact open draft `6af413d`,
`MERGEABLE/CLEAN`, with zero active Actions. The reference endpoint remains
connection-refused with no matching process, while PostGIS is reachable;
revision 4 remains idle without a future trigger or worker. No external state
was changed. Unblock by starting the operator-owned reference service and
explicitly authorizing PR 6 Ready/merge. Manual release and revision 4 remain
separate later approvals, and overall release readiness remains HOLD.

2026-08-25: a second read-only authorization and external-evidence audit leaves
readiness HOLD. PR 6 is unchanged as exact open draft `6af413d`,
`MERGEABLE/CLEAN`, with its single successful fast run and no active Actions.
PostGIS and all non-reference environment checks still pass, but the reference
endpoint refuses connections because there is no listener or matching Java
process; the one matching manual-start Windows service is stopped and its
ready task has no future trigger. No host state was changed. Evidence areas
contain no production-distributed or native/FFI PASS report, no qualified
86,400-second zero-error summary, no completed component PASS report and no
final-bundle PASS. Separate Ready/merge authority and an operator reference
start remain required before the dependency chain can progress; no manual
release or revision 4 work occurred.

2026-08-25: PR 6 merge-readiness preflight is PASS while external readiness
remains HOLD. The six governing documents were reread in order; all ten
required environment names, identity separation, path access, Rust write
access, target/source binding and PostGIS connectivity pass without value
disclosure. The reference endpoint currently refuses connections and there is
no owned reference process, so current live differential evidence cannot be
refreshed. PR 6 remains open/draft, exact-head bound and `MERGEABLE/CLEAN` with
the expected two commits and 13 text-only files; local/remote file inventories,
diff check and credential-literal scan pass. Its single fast run remains the
only branch run, active Actions are zero and revision 4 is idle without a
future trigger. Readiness remains HOLD pending separately approved Ready/merge,
reference availability, a fresh exact-main release run and all remaining
production/acceptance evidence.

2026-08-25: hosted-security repair publication fast gate is PASS. Exact head
`6af413d` was pushed once to `codex/hosted-security-self-contained`, and draft
PR 6 targeting `main` was created once. The push produced zero runs; the only
pull-request run, `32798026233`, passed its bounded fast test while all eight
release-only jobs skipped. The PR remains open/draft, remote and PR head
bindings are exact, active Actions and branch manual runs are zero, and
revision 4 remains idle without a future trigger. Readiness remains HOLD
pending separately approved Ready/merge, a fresh exact-main manual release,
complete independent artifacts and the other outstanding release gates.

2026-08-25: after three continuation turns at the same authorization boundary,
the verified local repair branch still has no upstream, remote branch or PR;
active Actions remain zero. All safe local preflight work is complete and no
remote authority was inferred. Readiness remains HOLD pending explicit first
push and draft-PR fast-gate approval.

2026-08-25: local publication branch `codex/hosted-security-self-contained` now
points to verified repair head `6af413d`. It has no upstream or remote-tracking
branch, exactly two repair commits, the audited 13-file diff and zero tracked
dirt; runtime evidence remains untracked and preserved. No remote state or
workflow changed. Readiness stays HOLD pending explicit one-push/draft-PR
approval and later merge/manual-release approvals.

2026-08-25: publication preflight for local repair head `6af413d` is PASS. The
new intended branch and matching PR are absent, active Actions are zero and
main remains the source of the single preserved failed manual run. The
main-relative diff is 13 text files (12 PowerShell, one ADR) with no Rust,
binary, runtime/target or detected sensitive literal. Clean-checkout CI cost
policy passes and permits only a bounded PR fast gate; no remote state changed.
Readiness remains HOLD pending explicit branch/PR publication approval, later
merge approval, and a separate fresh exact-main manual release approval.

2026-08-25: the separately authorized exact-main manual run `32792374316`
executed exactly once at `9fdb6b8` and is preserved as FAILURE. Test, hosted
fuzz, network-isolated runtime, two hosted nodes and their aggregate succeeded;
supply-chain exposed an untracked-parent tooling dependency, which skipped the
hosted-build and license components. Eight partial artifacts were downloaded
once into an isolated failure area. Repository verifiers passed runtime,
binary, fuzz, node signatures and byte-identical aggregate replay; pinned
Cosign 3.0.6 verified five signed manifests and 9/9 subject byte bindings.
These partial results do not constitute a release PASS. Local commits
`baa1b13` and `6af413d` make the security tooling self-contained, and a clean
detached checkout passes the affected policies plus all 90 automated security
cases. They are not published or exact-main evidence. Readiness remains HOLD
pending separately approved publication, merge, a fresh exact-main manual run
and complete independent artifact verification. Revision 4 was not started.

2026-08-25: three consecutive continuation audits reached the same external
authorization boundary after completing all safe local preflight work.
Exact-main is unchanged; manual run, active Action and established endurance
worker counts remain zero, and revision 4 is idle without a future trigger.
Readiness remains HOLD. The next dependency gate requires explicit approval
for exactly one paid remote manual release dispatch and does not authorize
revision 4.

2026-08-25: exact-main manual-release graph and artifact-contract audit is
PASS. Eleven unique upload declarations expand to the expected twelve retained
artifacts through the two-node matrix; all eight manual job families and their
dependency chain exist. All 35 external Action uses are immutable-SHA pinned,
Cosign 3.0.6 is pinned, and hosted-fuzz plus component-signature self-tests
pass. This is dispatch-readiness evidence only. Manual cardinality remains
zero, no artifact was generated, and release readiness remains HOLD.

2026-08-25: the continuation audit reread all six governing documents and
revalidated ten required environment names, distinct reader/admin identities,
path access, configured target/source version equality, reference HTTP and
PostGIS reachability without disclosing values. The revision 4 task is idle,
has no future trigger and has no established endurance or candidate process;
its failed checkpoint is retained. Exact-main manual runs and active Actions
remain zero. No external state was mutated. Readiness stays HOLD because the
actual exact-source hosted artifacts, production distributed/FFI observations,
86,400-second summary, rollout/recovery evidence and final immutable bundle are
not all present.

2026-08-25: exact-main `9fdb6b8` manual-release preflight is PASS in a clean
detached worktree. The CI cost, binary provenance, hosted-build component,
hosted distributed, network-isolated build, hosted runtime and component
signature verifier policy/self-tests pass. Pinned Cosign 3.0.6, a writable
isolated evidence area and 523 GiB free disk are available. Manual dispatch
cardinality and active Actions remain zero; revision 4 was not started.
Readiness remains HOLD until one separately approved exact-main release run is
completed and its retained artifacts pass independent verification.

2026-08-25: PR 5 is merged at exact-main `9fdb6b8` through a two-parent merge
of base `78bf98e` and verified head `400e61b`. Ready transition created no run;
the merge created exactly one automatic main fast gate, which passed in 10m01s
with one executing job and eight release-only skips. Exact-main manual run and
active Action counts are zero, and revision 4 was not started. Readiness remains
HOLD pending separately approved hosted release/OCI/fuzz/distributed/component
evidence, independent FFI, signing, rollout/recovery, endurance and final bundle.

2026-08-25: PR 5 merge strategy is preflighted but not executed. A merge commit
matches PR 4 precedent and preserves all 37 exact-source commits; squash/rebase
would rewrite that evidence chronology. Ready transition should not trigger CI,
while the approved merge should create one automatic main fast gate. Active
Actions are zero and branch auto-delete is disabled. Readiness remains HOLD
pending explicit Ready/merge approval.

2026-08-25: PR 5 merge preflight is PASS. The draft is `MERGEABLE/CLEAN`, its
local/remote head remains exact `400e61b`, its main base is exact `78bf98e`,
the one fast check is successful, eight release-only checks are skipped and no
review, duplicate run or active Action exists. No extra branch synchronization
is needed. Readiness remains HOLD pending explicit Ready/merge approval; hosted
release, signing, production components and revision 4 remain unexecuted.

2026-08-25: draft PR 5 now binds exact head `400e61b` to one authorized push
and exactly one automatic pull-request run. The bounded fast job passed fmt,
all-target/all-feature Clippy, workspace unit/doc tests and the internal OGC
profile matrix in 9m56s; all eight release-only jobs were skipped and active
Actions are zero. This is hosted fast-gate evidence only. Readiness remains
HOLD because the PR is not merged and no hosted OCI artifact/attestation,
hosted fuzz, production distributed/FFI observation, exact-main signature,
revision 4 summary or final bundle was produced.

2026-08-24: publication preflight confirms the current branch has 167 tracked
files relative to `main`, including 72 official schema resources and 42 ADRs,
with zero binary diff, forbidden runtime/target path or detected credential
pattern. The one active workflow runs only the bounded 20-minute fast Rust/OGC
job for a pull request; release, OCI, hosted fuzz and distributed jobs are not
automatic PR work. The CI cost-policy gate passes and active Actions are zero.
Readiness remains HOLD because branch push and draft PR creation require
explicit approval; this audit did not create remote state or spend runner time.

2026-08-24: the workspace `server` custom-build target is now explicitly bound
as the 55th locked custom-build package. Its reviewed entry source has no
process, network or executable include surface; the build validates all 66
schema files, writes one bounded binary blob and emits a deterministic offset
table that the server includes statically. The fail-closed unsafe/FFI inventory,
its mutation self-tests, automated security 90/90, fmt, all-target/all-feature
Clippy, workspace unit and documentation tests pass at local commit `400e61b`.
Security readiness remains HOLD because hosted fuzz, production distributed
and independent FFI evidence are still external pending cases. This local
repair does not promote the
unsigned OGC/OCI evidence and did not run a workflow, signing or revision 4.

2026-08-24: exact local source `1fd71b5` now passes the complete pre-hosted
qualification chain. One regular release binary is bound to a fresh 4/2/4
environment identity, the 17-case live differential matrix, exact
reference-backed PostGIS matched-count parity, and a newly created ordered
seven-suite CITE set. The fixed profile results are WMS 88/88 and 222/222, WFS
290/290, 99/99 and 290 applicable with 522 official skips, WMTS 45 applicable
with 17 official skips, and WCS 80/80, with zero direct or inherited failures.
Independent verification rehashed all 21 report/summary/execution-manifest
bindings. The same exact source also passes a local network-none locked/offline
OCI build and restricted non-root/read-only/network-disabled runtime. These
artifacts are deliberately local and `release_eligible=false`; they do not
substitute for a hosted OCI digest, verified runner signature, signed OGC/OCI
components or an immutable bundle. No push, workflow, signing or revision 4 run
occurred. Overall readiness therefore remains HOLD pending separately approved
source publication and exact-main hosted evidence, production DIST/FFI,
rollout/recovery, operator-manual revision 4 and final bundle assembly.

2026-08-24: all three WFS core versions now have fresh standalone zero-error
qualification: 1.0 at 290/290, 1.1 at 99/99 and 2.0 at 290 applicable passes
with 522 official skips. The final WFS 2.0 release diagnostic also passes the
strengthened 13-request reference differential, and the full Rust fmt, Clippy,
unit and documentation gates pass. These results close the earlier 12 WFS 2.0
failures but are not a spliceable aggregate release set. Overall readiness
remains HOLD until an exact clean commit/binary/environment passes all live
differential/PostGIS gates and one new ordered seven-suite set completes. No
push, hosted workflow, signing or revision 4 run was performed.

2026-08-24: direct, bounded publication of 66 embedded GML/XLink schemas repairs
the WFS `DescribeFeatureType` validator boundary. Fresh isolated diagnostics now
pass WFS 1.0 at 290/290 and WFS 1.1 at 99/99, but WFS 2.0 remains HOLD at 278
applicable passes, 12 direct failures and 522 official skips. The remaining
failures are ten HTTP 400 comparison requests, one invalid-`boundedBy` exception
code mismatch and one missing paging `next` link. The preserved `d55ff80` set is
non-resumable and its WMS results cannot be spliced into later evidence. Overall
readiness remains HOLD; no push, hosted workflow, signing or revision 4 run was
performed.

2026-08-24: candidate-set verification now fails closed on exact qualified applicability cardinality,
not merely zero errors and a positive pass count. The regression that previously accepted an empty-
catalog WMS result now fails, while all seven expected combined-profile count contracts and policy
self-tests pass. The preserved `05957dc` failure is not release evidence and was not rerun. Docker
engine availability is the current external prerequisite for restoring the isolated combined fixture;
there is no running Docker service/process. Overall readiness remains HOLD, and shared services,
push, hosted workflow, signing and revision 4 remain untouched.

2026-08-24: exact clean candidate `05957dc` passes all 17 live differential cases, separate PostGIS
matched-count parity 3/3 and backend cancellation/timeout recovery observations. Its new seven-suite
set is nevertheless a preserved non-resumable environment failure: the isolated combined PostGIS was
not running, so the candidate started with an empty catalog and WFS 1.0 stopped at 19 pass, 265 direct
failures and 6 inherited failures. The preceding WMS zero-failure reports are conditional diagnostics
and cannot be spliced or promoted. Release remains HOLD until candidate admission proves the complete
combined catalog, a restored isolated fixture is bound to a new exact candidate, and one fresh complete
set passes. No push, hosted workflow, signing or revision 4 run occurred.

2026-08-24: exact candidate `98de16b` passed 17/17 live differential and WMS 1.1 88/88 before its
fresh non-resumable set stopped in WMS 1.3 at 212 pass, three direct failures and seven inherited
failures. Current source fixes the two advertised 20x20 ColorMap dimension failures without changing
the expanded direct 32x24 reference-compatible path, and makes WMS 1.3 BLANK transparent only when
no explicit BGCOLOR is supplied. A standalone official WMS 1.3 diagnostic passes 222/222 with zero
failures; affected differentials and all workspace quality gates pass. These diagnostics cannot be
spliced into the failed set. A clean exact candidate, environment binding, full differential and one
fresh complete seven-suite run remain required, so overall readiness stays HOLD. No push, hosted
workflow, signing or revision 4 run occurred.

2026-08-24: exact commit `f76fde8` and its clean regular release binary pass all 17 live differential
cases plus separate PostGIS matched-count parity, but its fresh seven-suite candidate set is a
preserved non-resumable failure. WMS 1.1 stopped at 84 pass, one direct failure and three inherited
failures because its vendor BLANK exception did not honor transparent PNG output. The contract is
now versioned: WMS 1.1.1 honors `TRANSPARENT=TRUE`, while WMS 1.3 retains the configured reference's
opaque BLANK image. WMS 1.3 differential stays pixel-identical and a new standalone WMS 1.1
diagnostic passes 88/88 with zero failures. Full workspace quality gates pass. This diagnostic may
not be spliced into the failed set; a new clean exact candidate and complete seven-suite run are
required. Overall readiness remains HOLD and no workflow, push or revision 4 run occurred.

2026-08-24: the current working source closes every observed live reference differential regression
without changing comparison tolerances. All 17 matrix cases pass across WFS/WMS/WMTS/WCS success,
error, authorization and resource-boundary profiles. Both reference and candidate demonstrate
PostGIS lock wait, disconnect cancellation and follow-up recovery. The ColorMap legend now matches
the reference dimensions and reaches SSIM 0.9999962357405578 with mean absolute error
0.07735697018533441. Workspace fmt, all-target/all-feature Clippy with warnings denied, unit tests
and documentation tests pass. The diagnostic binary and captures are local, untracked and unsigned;
an exact committed rebuild, source/binary/environment identity and current official CITE evidence
are still required. Hosted OCI/signing/distributed/rollout/migration, operator-manual endurance and
final acceptance therefore remain HOLD. No workflow, push or revision 4 run occurred.

2026-08-24: one regular release binary built from clean source `8eacea7` passed all seven pinned
official OGC CITE suites against one isolated combined vector/raster catalog. WMS 1.1 passed 88/88,
WMS 1.3 passed 222/222, WFS 1.0 passed 290/290, WFS 1.1 passed 99/99, WFS 2.0 passed all 290
applicable assertions with 522 official optional-profile skips, WMTS 1.0 passed all 45 applicable
assertions with 17 official optional-profile skips, and WCS 1.0 passed 80/80. Every suite has zero
direct and inherited failures. This closes the local same-candidate conformance qualification, but
the candidate-set manifest is deliberately `release_eligible=false`: the run did not create a
contemporaneous runner-environment identity, independently verified runner signature, signed OGC
component, or immutable production bundle. Production distributed/FFI/OCI/rollout/migration gates
and the operator-manual revision 4 endurance evidence also remain HOLD. Therefore overall release
readiness remains HOLD and no final acceptance report may be generated yet.

2026-08-24: the corrected candidate-set preserved a valid non-resumable checkpoint after WMS 1.1
126/126 and WMS 1.3 334/334 PASS, with WFS 1.0 at 14 pass, 130 direct failures and 5 inherited failures.
The failure was fixture activation, not a waiver: legacy `dbtype=postgisng`, implicit `public` schema,
the dedicated fixture database and multiple geometry columns were not all represented by the Rust
catalog/store contract. The importer and PostGIS discovery now cover those exact bounded semantics.
Actual isolated catalog and store integration passes, and a rebuilt diagnostic candidate advertises
all ten fixture types with successful representative DescribeFeatureType and GetFeature. The old set
is not resumable or release eligible; a new exact commit and complete seven-suite run are required, so
OGC and overall release remain HOLD.

2026-08-24: the first actual single-candidate seven-suite invocation is FAIL/HOLD as orchestration
evidence and was not resumed. The console runner correctly rejected a nested set staging path, while
the failure writer mishandled the valid zero-completed prefix and published no checkpoint. A separate
same-candidate WMS 1.1 diagnostic used the required direct runtime child and passed 126/126 with zero
failure or inherited failure, isolating the defect from service behavior. The runner now transfers a
confined direct-child publication into set staging and self-tests zero-prefix failure preservation.
A new clean commit, rebuilt candidate and new output are required before another complete attempt;
official seven-suite, signing and overall release readiness remain HOLD.

2026-08-24: isolated WFS 1.0 fixture live readiness is PASS. One approved indexed cleanup removed the
two attempt 2 volumes, zero-state preflight passed, and one launcher-owned attempt 3 Apply started
only PostgreSQL and GeoServer with exit zero and no cleanup. A separate task environment is bound to
the isolated loopback published endpoint. Anonymous WFS read succeeds, anonymous administrator access
is denied, isolated administrator access succeeds, and all ten exact `cdf`/`cgf` feature types are
present with zero missing. The strengthened gate enforces this authorization boundary using bounded
headers-only requests and again passes 10/10. Credential-free create-new runtime evidence binds the
launcher and gate bytes. This is fixture readiness, not an official WFS 1.0 zero-error report or a
signed aggregate, so CITE-002 and overall release readiness remain HOLD. Shared services, GitHub
workflows and revision 4 were untouched.

2026-08-24: future isolated WFS 1.0 Apply evidence is now launcher-owned. Apply requires an explicit
attempt number and, immediately before Docker mutation, creates and fsyncs a new project/operation/
attempt-bound record. A same-suffix result is independently create-new and records only exit,
bounded failure class, cleanup disposition and timestamps. Overwrite, non-Apply numbering, missing
two-sided project binding and raw output disclosure are rejected. Cleanup accepts the resulting
future schema while continuing to reject unbound records. This is policy evidence only; attempt 3
has not been created or run, so live and aggregate readiness remain HOLD.

2026-08-24: failed-volume cleanup is now bound to an explicit attempt index instead of the first
attempt's fixed filenames. Legacy attempt 1 and the historical attempt 2 schema are separated;
cross-index records are rejected, and every future attempt requires project binding in both attempt
and result records. Cleanup evidence uses the same index-specific create-new suffix. Actual attempt 2
validation reports exactly two unused volumes and HOLD with no deletion. A new explicit approval is
still required, so live and aggregate readiness remain HOLD.

2026-08-24: the isolated WFS 1.0 launcher now preserves a bounded, non-secret failure class without
emitting or persisting raw Compose output. A 64 KiB head/tail classifier returns only port conflict,
engine transport loss, service-not-ready, or generic Compose failure. Failure-first self-tests cover
authorization-like input and a signal beyond the sample midpoint; static policy rejects raw start
output disclosure and missing classifier markers. This improves a future approved attempt but is not
live evidence. The two diagnostic volumes remain preserved and no cleanup, Apply, workflow, revision
4 or live request was executed, so WFS 1.0 and aggregate readiness remain HOLD.

2026-08-24: the second authorized isolated WFS 1.0 attempt did not reach live readiness. The exact
two retained failure volumes were removed by one approved cleanup Apply, and the next zero-state
preflight passed. The corrected launcher Apply was invoked exactly once. Docker Desktop restarted
while the two approved containers were starting, so Compose returned nonzero; bounded cleanup left
zero containers and networks and retained two new diagnostic volumes. Create-new attempt/result and
secret-free diagnostic evidence classify the failure as `docker-engine-restarted-during-apply`.
There was no retry and no live-readiness request. Shared services, GitHub workflows and revision 4
were untouched. WFS 1.0 live 10/10, CITE and aggregate release readiness remain HOLD pending newly
approved cleanup and retry after Docker engine stability is established.

2026-08-24: failed WFS 1.0 volume cleanup is now exact and explicit-Apply only. Two create-new failure
records, zero containers/networks, the exact two Compose logical labels, exactly two project-labeled
unused volumes, and complete set equality are required before one non-forced removal command. The
default actual invocation returns HOLD with volume delta zero. `SUPPLY-053` raises automated security
to 90/90 PASS and covers successful-record,
truncated-set, omitted-Apply, broad/forced deletion, and mutation-scope rejection. No volume was
deleted and no retry occurred; live readiness remains HOLD pending separate approval.

2026-08-24: the first authorized WFS 1.0 isolated Apply was invoked exactly once and failed without
retry. GeoServer reached healthy, while PostgreSQL exited 126 because the Windows-mounted init script
contained sixteen CRLF endings. Cleanup left zero containers and networks and retained two isolated
volumes plus create-new attempt/result records. Preflight now rejects any non-regular, oversized,
missing-shebang, BOM, NUL, or carriage-return init script; the checkout copy is normalized to LF and
the CRLF negative self-test passes. No live 10/10 evidence exists. Fresh volume deletion and another
zero-state Apply require separate approval, so OGC and aggregate readiness remain HOLD.

2026-08-24: isolated WFS 1.0 live readiness is now source-attributed instead of accepting an unbound
ten-type result. A separate bounded task environment, distinct reader/admin identities, the exact
PostgreSQL/GeoServer running set, loopback host plus actual published port and context, and inequality
from the normal reference are required before exact present-10/missing-0 validation. Only two
read-only Compose inspections are permitted. `SUPPLY-052` raises automated security to 89/89 PASS.
No Apply or actual live validation occurred, so CITE and aggregate readiness remain HOLD.

2026-08-24: the WFS 1.0 isolated launcher is now fail-closed and operator-controlled. Its default
invocation reruns preflight, returns HOLD because Apply is absent, and leaves zero Compose resource
delta. Apply mode is statically restricted to local-only images, no build or pull, exactly PostgreSQL
plus GeoServer, bounded health waiting, and one volume-preserving cleanup path. `SUPPLY-051` raises the
automated security matrix to 88/88 PASS. Apply was not authorized or executed, so no container, SQL,
live fixture, suite, GitHub workflow, or endurance evidence was created. OGC and overall readiness
remain HOLD.

2026-08-24: the source-provided WFS 1.0 CITE Compose model now passes a read-only, zero-state
preflight. It resolves exactly three services and six bind sources confined to the pinned CITE root,
including the validated destructive SQL fixture; all three published ports are distinct and free,
and the isolated project has zero existing containers, networks, or volumes. Windows active-listener
detection and source-validator process status are covered by failure-first tests. `SUPPLY-050` raises
the complete automated security matrix to 87/87 PASS. No image build, container deployment, SQL
execution, GitHub workflow, or revision 4 run occurred. Live fixture readiness is still 0/10 and the
OGC and aggregate release gates remain HOLD pending operator-started isolation and signed evidence.

2026-08-23: the authoritative WFS 1.0 standard fixture is present in the pinned GeoServer source and
passes a new fail-closed source gate: 102 bounded files, ten exact `cdf`/`cgf` public/native types and
fourteen SQL table identities. The SQL also contains at least fourteen table drops, so it is explicitly
forbidden on the shared PostGIS/reference deployment. The authenticated live gate is honestly HOLD at
0/10 present. ADR 0462 and the operator runbook require a uniquely named disposable Compose project,
database, GeoServer and data directory. No deployment or aggregate CITE execution occurred.

2026-08-23: the local official-suite checkpoints now have a fail-closed single-candidate execution
path. `SUPPLY-049` fixes the exact ordered seven-suite set to one clean source commit and one pinned
candidate digest, revalidates source/preparation/policy/environment-file immutability after every
suite, requires applicable zero-error official CTL/EARL results and preserves partial failures as
non-resumable, release-ineligible checkpoints. The complete automated security matrix is 86/86 PASS.
The configured reference currently advertises zero of the ten mandatory WFS 1.0 `cdf`/`cgf` fixture
types, so no aggregate run was started. Readiness remains HOLD pending that exact fixture, one complete
immutable run, verified runner/component signatures and the existing production/manual gates.

Official WMTS 1.0 qualification now passes its complete applicable TEAM Engine profile. Preserved
failure-first checkpoints progressed from r1's 16 direct and 11 inherited failures through exception,
legend, store-routing, cross-projection and polar-rendering corrections. The hash-verified isolated
candidate r6 in fresh run r9 accounts for 62 CTL assertions: 45 pass, 17 optional-profile assertions
are officially skipped, and direct and inherited failures are zero. The runner verifies the exact
pinned Suite PASS marker and reconciles CTL-only container nodes only when every extra node passed.
This is an unsigned current-source local checkpoint, not the immutable seven-suite signed aggregate.
WMTS component promotion and overall readiness therefore remain HOLD; no hosted workflow or
revision-4 endurance run was started.

The fresh official WFS 2.0 candidate qualification passes its complete applicable TEAM Engine profile:
1,209 assertions are accounted for, 555 applicable assertions pass, 654 optional-profile assertions
are officially skipped, and direct and inherited failures are zero. CTL and EARL counts agree exactly.
The candidate preserves structurally safe legacy source topology on bounded read-only WFS publication
while mutation paths remain topology-strict. Workspace formatting, all-target/all-feature Clippy with
warnings denied, all-feature unit tests, and documentation tests pass. This is a current-source local
unsigned checkpoint; it does not satisfy the seven-suite immutable binding, verified runner signature,
signed aggregate OGC component, production controls, operator-manual revision 4, or final acceptance.
Overall readiness remains HOLD.

The fresh official WCS 1.0 candidate qualification now passes all 80 TEAM Engine CTL assertions
with zero direct or inherited failures. The exact-pinned WCS package is loaded as a directory so its
official helper-function package participates in the run, and the runner retains only bounded,
sanitized publication artifacts when GeoTIFF bytes make TEAM Engine's transient XML logs malformed.
Workspace formatting, all-target/all-feature Clippy with warnings denied, all-feature unit tests,
and documentation tests also pass. This is a local unsigned checkpoint for one of seven required
external reports; it does not satisfy the signed OGC component, the other six suites, production
controls, operator-manual revision 4, or final acceptance. Overall readiness remains HOLD.

The official TEAM Engine console runner is now qualified against both the reference server and the
current candidate for WMS 1.3.0. It validates exact source identities, safely extracts the pinned
archives, executes one non-interactive suite definition, aggregates Windows CTL logs, and emits a
bounded sanitized EARL RDF/XML report. The reference produced 309 direct passes and 43 direct
failures; the candidate produced 158 direct passes and 158 direct failures. These are valid FAIL
reports, not release evidence. `SUPPLY-048` covers archive traversal rejection and encoded-sensitive
value removal, and automated security is 85/85 with three external cases still pending. All seven
zero-error signed reports remain required, so OGC and final acceptance stay HOLD.

Official OGC CITE runner sources are now prepared from the checked-in policy without moving branches.
The isolated result contains one TEAM Engine and seven ETS repositories with 1,801 tracked files;
the manifest policy digest and every detached HEAD, tree identity, and clean-state check match. The
preparer rejects linked, nested, unsafe, duplicate, or oversized inventory and publishes only a new
atomic `.runtime` child. Windows read-only cleanup and long-path failures are covered without a
global Git configuration change. Apache Maven 3.9.11 is pinned to its official SHA-512 and extracted
through bounded create-new ZIP handling; the verified toolchain and isolated local repository build
TEAM Engine plus all seven ETS projects successfully. Only WMS 1.3.0 has been qualified and it fails;
the other six suites, runner signature, and signed OGC component do not exist, so the OGC release
gate remains HOLD.

Exact-main manual run `32610294655` for source `78bf98e` completed once and its 12 artifacts with 64
logical files were downloaded to a separate local area. Pinned Cosign 3.0.6 independently verified
eight bundles, six manifests, 37 signed subjects, network/runtime/fuzz evidence, hosted-build,
distributed and component reports, and 28 SBOMs. All 638 corresponding-source entry names, lengths,
and content digests reproduce; only cross-platform ZIP container bytes differ. This supersedes run
`32599271128` as the latest same-source hosted evidence, but it is historical for current local source
`5014b21`. It does not promote production distributed, independent FFI, external CITE, revision 4,
or final acceptance gates.

Local commit `5014b21` preserves all seven official OGC suite reports and pins TEAM Engine plus every ETS
version/commit in `docs/ogc-cite-suite-policy.json`. The schema-3 manifest and schema-2 signed
execution statement bind the recomputed policy-byte SHA-256, and each external component artifact
materializes the same digest. Failure-first regressions reject a valid-looking suite-version drift
and a consistently modified manifest/statement HOLD handoff even after its outer digests are
recomputed. Internal OGC 10/10, `SUPPLY-046`, automated security 83, formatting, all-target/all-feature
Clippy, workspace all-feature unit and documentation tests pass. No external suite was executed and
no runner or component was signed, so OGC conformance and overall readiness remain HOLD.

Current local source `b98e652` passed exactly one restricted local OCI execution with schema-2
source, candidate-image, and saved-archive binding. The same identities produced one seven-file
production HOLD handoff whose exact inventory, digests, identities, OGC runner-statement binding,
and six HOLD/no-report records pass the independent verifier. The gate remains explicitly
`release_eligible=false`; this is current-source diagnostic and transfer evidence, not production
OCI, rollout, migration, external CITE, or final acceptance evidence. Local commit `5605958` also
suppresses Docker build stdout/stderr and statically enforces that non-disclosing boundary. Focused
release/OGC/security checks and the full Rust quality gates pass. No push, hosted workflow, or
revision-4 endurance run was started, and overall readiness remains HOLD.

Local commit `bb42406` rejects an OGC CITE schema-1 provenance gap that allowed unchanged passing XML to be
relabeled as another suite. Schema 2 requires a strict source/image-bound runner execution
statement, detached signature bytes, verified status, distinct opaque runner/verifier identities,
and trust-root binding; the component writer materializes all of those bytes. The seven-file HOLD
handoff now includes a matching runner-statement template and rejects statement drift even with a
recomputed handoff digest. Internal OGC 10, focused negative tests, supply-chain handoff, automated
security 80, full Clippy, unit, and documentation tests pass. No real ETS report or signature was
created, and the commit has not been pushed or hosted-tested, so OGC conformance remains HOLD.

An exact-main production handoff now exists in an isolated local evidence area. Five retained
artifact documents agreed on one source and candidate-image binding, and the clean LF verifier
source produced exactly five HOLD inputs plus one `release_evidence=false` manifest. The independent
handoff verifier passed exact inventory, digest, identity, empty-placeholder, and typed HOLD/no-report
checks. This is a transfer baseline, not production evidence. Local commit `ea4e008` and ADR 0444
also close a public command gap by rejecting an existing final output entry before staging; focused
policy, automated security 80, formatting, full Clippy, workspace unit, and documentation tests
pass. The commit has not been pushed or hosted-tested, and no external gate is promoted by this
work.

The 2026-08-23 continuation audit found no active hosted workflow, endurance worker, candidate
process, or eligible 86,400-second summary, so no workflow or revision-4 run was duplicated. The
required environment, configured reference service, PostGIS reachability, and source/data access
passed a secret-safe preflight. Production handoff, native/FFI HOLD-input, and both fail-closed Rust
gate test suites pass. The current decision table now binds security, distributed-runtime, and OCI
hosted evidence to the latest exact-main run below; historical earlier-run entries remain preserved
as audit history. Actual production `DIST-001` and independent `FFI-001` evidence are still absent.

Exact-main manual run `32599271128` was dispatched exactly once for full revision
`78bf98e8f568cccff738ad8efd4960e1f60dd9c4`. Nine release jobs succeeded, the scheduled-only job
was skipped as designed, no job failed, and no manual workflow remains active. Twelve retained
artifacts with 64 logical files pass isolated local verification using pinned Cosign 3.0.6: six
subject manifests and two component reports verify directly, all 37 signed subjects bind to retained
bytes, network-isolated build/runtime/fuzz gates pass, hosted-build six-file and distributed two-file
outputs reproduce byte-for-byte, and the retained license component report reproduces exactly. A
fresh corresponding-source archive has platform-dependent ZIP container bytes but all 638 entry
names, lengths, and content digests match. The exact-source security matrix reports 80 automated and
one hosted-fuzz PASS with only production `DIST-001` and independent `FFI-001` pending, so aggregate
readiness correctly remains HOLD. GitHub also emitted a non-blocking maintenance warning because the
pinned v4 artifact/checkout actions target Node 20 and were forced onto Node 24; action pin upgrades
remain follow-up work. Revision 4 was not started.

PR #4 is merged into exact main commit `78bf98e` after a Ready transition that created no workflow.
Exactly one automatic main-push run, `32596189046`, passes formatting, Linux all-target/all-feature
Clippy with warnings denied, workspace all-feature unit and documentation tests, and the internal
OGC profile matrix in 8m3s. API postflight reports one successful job, eight skipped release-only
jobs, no other job result, and no active workflow. No manual release, signing, or endurance run was
started. Main is ready for a separately authorized exact-main release workflow, while overall
readiness remains HOLD.

PR #4 exact head `090c3d6` has one newly authorized pull-request fast-gate run, `32578838278`.
Its only executing job passes formatting, Linux all-target/all-feature Clippy with warnings denied,
workspace all-feature unit and documentation tests, and the internal OGC profile matrix in 10m28s.
All eight release-only jobs are skipped as intended; local and remote are exact and the PR remains
draft/open. This proves the hosted fast gate only. Hosted OCI artifacts/attestations, signed fuzz,
distributed and component evidence remain absent, so release readiness stays HOLD.

The continuation preflight passes without exposing configured values: all ten required variables are
present, both reader/admin identity pairs are distinct, source/Rust/data-dir access and Rust writes
succeed, and the configured reference HTTP endpoint and PostGIS are reachable. No endurance worker,
candidate server, active Actions run, future scheduled trigger, or owned container is running; the
reference GeoServer remains available. PR #4 is draft/open with one successful fast check at remote
head `0be57d7`. Clean local head `090c3d6` is six commits ahead, so current-source hosted evidence
cannot exist until those commits receive explicit push/fast-gate approval. Readiness remains HOLD.

The fuzz-specific dependency graph is now pinned by the regenerated `fuzz/Cargo.lock`. Local
campaigns require pinned-nightly locked metadata, offline resolution, and an unchanged lock digest;
the hosted workflow rejects either stale metadata or a tracked lock diff. A fresh 30-second run of
all three local targets passes under these controls. Hosted FUZZ-002 summaries and OIDC attestation
are still absent, so this reproducibility improvement does not promote the security gate from HOLD.

Exact local commit `983f766` also passes the two-instance restricted production-mount rehearsal:
10 safe reads, five authorized catalog writes, two authorized state reads, real WMTS cache
materialization, restart-stable tile/cache/state bytes, and unchanged source data. This evidence is
explicitly release-ineligible and does not replace production traffic, registry identity, or a
signed OCI component; release readiness remains HOLD.

Exact local commit `983f766` passes all 80 automated security cases and three bounded 30-second
sanitizer-backed local fuzz targets. The matrix correctly remains HOLD with three external cases:
hosted fuzz attestation, production distributed controls, and independent native/FFI review. Local
fuzz does not substitute for those signed external observations.

Exact local commit `983f766` also passes the pinned, network-isolated, locked/offline full-workspace
OCI build and a non-root, read-only, network-disabled, capability-dropped runtime health and graceful
SIGTERM check. The saved local archive is explicitly `release_eligible=false`; hosted artifact and
attestation identity, registry binding, and a signed OCI component remain absent. OCI release
readiness therefore remains HOLD.

Local commit `983f766` is clean and passes the complete 17-case/76-request differential matrix with
zero pending cases plus one exact reference-backed PostGIS result when executed from its
locked/offline optimized binary. The source remained unchanged across execution. This closes the
current-source functional differential defect but does not provide a hosted image/attestation,
signed component report, or independent signature verification, so the release gate remains HOLD.

The expanded live differential exposed four reference WMTS layer groups missing from TasteGeo.
TasteGeo now publishes validated non-colliding groups through the existing executable WMS group
renderer and binds group/member/style/raster dependencies into cache revision and reload
invalidation. The focused regression failed before the fix and passes afterward. The corrected
optimized working-tree binary passes DIFF-015 10/10 with eight structural decisions, the complete
17-case/76-request matrix with zero pending, and one reference-backed PostGIS result with exact
status/media/matched count. Because this was not yet a clean committed-source signed component,
differential release readiness remains HOLD.

The PostGIS and DIFF-016 observation-binding increment is fixed in local commit `824a530`. The Rust
worktree is clean and four commits ahead of draft PR #4; no new commit has been pushed and no workflow
has been requested.

The differential component now materializes each bounded reference-backed PostGIS result and the
complete two-sided DIFF-016 cancellation observation. It rejects aggregate/result cardinality drift,
non-exact status/media/matched outcomes, missing cancellation controls, and unequal early
status/failure/category before artifact creation. Negative self-tests pass locally. No current-source
live component or signature was produced, so differential readiness remains HOLD.

The `same-identity` component now materializes the complete DIFF-015 identity/request contract,
exact execution-case record, structural-decision count, and matrix execution digest. The live runner
validates its five-request manifest against the matrix before network access, and malformed detail
cardinality is rejected before artifact creation. These are local contract/self-test results; the
expanded live run and signed independently verified component remain absent, so differential
readiness remains HOLD.

The capabilities structural differential, authenticated core-service scope, and same-identity
detail-binding increments are fixed in local commits `33fb550`, `ac67b75`, and `66b4bf7`. The Rust
worktree is clean and exactly three commits ahead of draft PR #4. They have not been pushed and no
new workflow has run.

Authenticated WMS/WFS capabilities now have a dedicated structural differential instead of a
status/media-only decision. It requires the same service and negotiated version, exact published
resource identifiers, every core-required operation, and no candidate-only operation while
explicitly allowing reference-only optional/write operations. Five unit cases and four historical
stored reader/administrator WMS/WFS capture pairs pass. The current live contract requires ten
authorization decisions and eight WMS/WFS/WMTS/WCS structural decisions before its aggregate PASS
marker. Stored captures are development evidence,
not a clean immutable-source signed component. Differential readiness therefore remains HOLD until
the new source is run once by the release writer and independently signature-verified.

The exact PR-head local OCI image now passes a three-instance previous/current/previous rollback
rehearsal against a distinct immutable local image. Runtime restrictions, health, graceful stop,
safe reads, tile bytes, cache inventory, durable state, and read-only source bytes remain stable.
The evidence explicitly states `automatic=false` and `release_evidence=false`; it is an
operator-directed diagnostic, not production traffic-controller automatic rollback or a signed
rollout component. Rollout and overall readiness therefore remain HOLD.

Draft PR #4 now contains local commits `f504e52` and `0be57d7`. One push produced exactly one new
pull-request CI run (`32572714368`), with no push or manual runs. The exact-head bounded test job
passes formatting, Linux workspace all-target/all-feature Clippy, workspace all-feature unit tests,
documentation tests, and the internal OGC matrix; all eight release-only jobs were skipped. The
worktree and remote head are identical and no Actions run remains active. This closes the PR fast
gate only. Hosted OCI/attestation, fuzz, distributed and signed component evidence remain absent, so
overall readiness stays HOLD. No merge, manual release, exact-main signing, or revision 4 run occurred.

Local Docker is now available and current clean commit `0be57d7` passes a pinned Rust 1.88,
vendored, locked, offline, network-none and read-only release build. Its runtime-only image passes
fixed non-root, read-only root, network-none, capability drop, no-new-privileges, read-only data,
health, and graceful SIGTERM checks. A two-instance production-mount rehearsal also preserves WMTS
cache, durable state, and source-data bytes under CPU/memory/PID limits. All owned containers were
removed. Both artifacts explicitly remain `release_eligible=false`; they do not replace the hosted
artifact/attestation, registry final-image binding, production observations, or signed OCI component,
so OCI and overall release readiness remain HOLD. No push or Actions run occurred.

The resumed preflight passes all ten required environment names, distinct reader/admin identities,
configured path access, reference HTTP, PostGIS, and target/source version matching without exposing
their values. Revision 4 is idle with no future trigger or related worker, and no Actions run is
active. A fresh PowerShell process exposed a false differential failure: a successful child `.ps1`
left `$LASTEXITCODE` unset. Child scripts are now evaluated by terminating-error success and exact
PASS markers, with a cold-process self-test. A bounded independent release-binary copy subsequently
passes all 17 live differential cases and 72 requests plus the separate reference-backed PostGIS
parity check. Parser, formatting, full-target/full-feature Clippy, workspace all-feature unit/doc,
and all 80 automated security cases pass; three external security cases remain pending. Inventory
and matrix audits pass. The Rust producer, operations note, and ADR are preserved in local commit
`0be57d7`; the clean branch is two commits ahead of PR #4. The console qualification is not a signed
clean-source component, so differential and overall release readiness remain HOLD.
No push, Actions run, merge, manual release, signing, or revision 4 endurance run was performed.

The Unix symlink-cleanup correction in local-only commit `f504e52` now passes the complete workspace
all-feature unit and documentation suites in a pinned Rust 1.88 Linux network-none, locked, offline
environment. The internal OGC matrix passes 10/10; four external CITE cases remain PENDING, so the
conformance and release gates remain HOLD. The local branch is one commit ahead of PR #4 and no
additional push, Actions run, merge, manual release, exact-main signing, or revision 4 endurance run
was performed without separate authorization.

The approved local commit `797b038` was pushed to draft PR #4. That feature push triggered no
workflow, while the updated pull-request head triggered exactly one additional fast-gate run
(`32566453874`); no manual workflow ran. Formatting and Linux full-target/full-feature Clippy passed,
but workspace unit testing failed in two Unix directory-symlink cleanup calls after both security
assertions had already passed. The cleanup is now platform-specific (`remove_file` on Unix and
`remove_dir` on Windows). Formatting, workspace all-target/all-feature Clippy, workspace all-feature
unit and documentation tests pass locally, and a pinned Rust 1.88 Linux locked/offline release test
passes both affected cases. The correction is preserved in local-only commit `f504e52` and has not
been pushed or rerun. PR #4 and hosted readiness remain HOLD pending separate authorization. No
merge, manual release, exact-main signing, or revision 4 endurance run occurred.

Draft PR #4 contains the 84-file release-evidence hardening commit. Its feature push triggered no
workflow and its pull-request event triggered exactly one bounded fast gate; no manual workflow ran.
That gate failed after formatting because the Unix-only directory-sync implementation lacked the
`std::fs::File` import. The local fix now passes formatting, workspace all-target/all-feature Clippy,
workspace all-feature unit and documentation tests, a pinned Linux locked/offline release build, and
the restricted OCI runtime diagnostic and is preserved in local-only commit `797b038`. The fix has
not been pushed because doing so would trigger a
second hosted fast gate. Therefore PR #4 and current-source hosted readiness remain HOLD pending
explicit authorization; no merge, manual release, exact-main signing, or revision 4 run occurred.

Current dirty source routes final-bundle materialization and directory-tree sync through one failure
result, so sync failure no longer bypasses cleanup. It captures the newly created output directory's
OS identity, requires that identity again before READY, and recursively cleans a failure only while
the same identity still owns the path. A replacement directory is preserved. `SUPPLY-042` and
`SUPPLY-043` pass locally; no final bundle or external evidence was generated.

Current dirty source makes successful gate reports and final bundle assembly directory-durable.
The verified writer flushes the parent directory after persisted-byte and file-identity verification,
rechecks identity after that flush, and also flushes an identity-owned failure cleanup. Final bundle
assembly flushes every bounded link-free directory leaf-first plus the output parent before printing
READY. `SUPPLY-038` through `SUPPLY-041`, including actual platform directory-handle execution,
pass locally; no PASS report or external evidence was
generated.

Current dirty source rejects immutable-evidence files reached through any symlinked or junction
directory ancestor. Shared bounded reads and digests validate the absolute parent chain before and
after access, and verified create-new output validates it before creation. `SUPPLY-036` and
`SUPPLY-037` pass with actual junction regressions; no PASS report or external evidence was
generated.

Current dirty source binds immutable-evidence reads to OS file identity as well as bytes, length,
and type. The open handle must match the current path both before and after each bounded double
read/digest; the verified writer also requires its created identity to remain at the persisted path
and removes a failed output only while that identity still owns the path. Same-byte replacement is
rejected without deleting the replacement. `SUPPLY-033` through `SUPPLY-035` pass locally; no PASS
report or external evidence was generated.

Current dirty source routes all ten Rust release-gate report outputs through one verified
create-new writer. It writes, syncs, closes, rereads under the exact expected length, and compares
the persisted bytes; a post-sync mutation or persistence/readback failure removes only the newly
created partial output, while an existing report is never overwritten or removed. `SUPPLY-031` and
`SUPPLY-032` pass locally; no PASS report or external evidence was generated.

Current dirty source verifies every materialized bundle write before announcing readiness. Each
opaque artifact is synced, closed, and hashed twice through the destination path under its ceiling,
then compared with the source digest. The final canonical JSON is likewise synced, closed, reread,
and required to match its exact bytes. `SUPPLY-030` passes locally and any mismatch still triggers
whole-output cleanup; no immutable release bundle was produced.

Current dirty source revalidates release inputs immediately before a final/component result can be
persisted or printed. The final gate rereads the exact input and re-verifies the complete expected
artifact set after semantic checks; the component gate rereads input and policy before its final
artifact inventory. `SUPPLY-029` prevents the former post-inventory mutation window. No PASS report
or final acceptance artifact was created, and external gates remain HOLD.

Current dirty source routes final-acceptance and component-evidence inputs, policies, captured
structured artifacts, and streamed artifact inventories through shared bounded read/digest helpers.
The digest helper compares two ceiling-bounded passes on the same handle and rechecks final handle
and path type/length, rejecting same-length in-place rewrites. `SUPPLY-027` and `SUPPLY-028` pass
locally; exact inventory and PASS-only create-new/sync output contracts remain intact, and no final
report or component was created.

Current dirty source rejects same-length in-place mutation of immutable evidence by comparing the
first bounded read with a second bounded digest pass through the same handle, followed by handle and
path type/length revalidation. The final assembler now uses that shared intake for its manifest and
structured confined/materialized inputs and revalidates the confined parent chain after reading.
`SUPPLY-025` and `SUPPLY-026` pass locally; no component, signature, or release evidence was created.

Current dirty source bounds each final-bundle streaming copy and its second hash pass at the
per-artifact ceiling. A concurrently growing source is rejected before an over-ceiling chunk is
hashed or written, while create-new/sync/double-digest and failure cleanup remain intact.
`SUPPLY-024` passes locally; missing signed components keep final assembly HOLD.

Current dirty source also routes aggregate release evidence, acceptance binding, and local rollout
through the shared bounded reader. Their former post-precheck `read_to_end` could allocate beyond a
128 MiB or 1 MiB ceiling if the input grew concurrently; ceiling-plus-one intake now prevents that.
`SUPPLY-023` passes locally, while the actual external measurements remain absent and HOLD.

Current dirty source routes migration/recovery, native/FFI, OCI runtime, production distributed,
and production rollout inputs through one bounded non-symlink regular-file reader. It caps reads at
the caller ceiling plus one byte and rechecks handle/path type and length. `SUPPLY-020` through
`SUPPLY-022` pass locally; no production observation or signature was created, so these gates stay
HOLD.

Current dirty source bounds the local shadow/canary `rollout-gate` input to a stable non-empty
non-symlink regular file of at most 1 MiB and preserves advance, rollback, and hold diagnostics only
with create-new/write-all/sync semantics. `SUPPLY-018` and `SUPPLY-019` pass locally; this is not a
production rollout observation, so rollout readiness remains HOLD.

Current dirty source bounds the acceptance source/image/measurement/distributed-node binding input
to a stable non-empty non-symlink regular file of at most 1 MiB and preserves validated output only
with create-new/write-all/sync semantics. `SUPPLY-016` and `SUPPLY-017` pass locally; this does not
create missing measurement or signature evidence, so aggregate readiness remains HOLD.

Current dirty source also makes the aggregate performance/endurance/fault gate accept only a stable
non-empty non-symlink regular input of at most 128 MiB and persist a create-new synced report only
for PASS. HOLD/FAIL and overwrite create no report; `SUPPLY-014` and `SUPPLY-015` fix these
boundaries. No 86,400-second evidence was created, so performance/endurance readiness remains HOLD.

Current dirty source adds a deterministic HOLD-only operator handoff for OGC CITE, distributed,
OCI, rollout, and migration/recovery inputs. `SUPPLY-013` verifies common source/image binding,
typed-gate HOLD/no-report behavior, empty OGC placeholders, create-new external output, and byte
determinism. An independent verifier also enforces strict duplicate-free JSON, the exact six-file
inventory, every manifest digest and verification-time immutability; operators preserve that
baseline and record observations only in a separate copy. This raises the current automated security contract to 80 cases; it creates no actual
production observation, PASS report, signature, workflow run, or revision 4 endurance evidence, so
the aggregate release remains HOLD.

The handoff verifier's negative suite rejects raw input mutation, duplicate manifest keys, an
unexpected seventh file, and source-identity drift even when input and manifest digests are both
recomputed. These are local supply-chain policy results only and do not change any external gate.

2026-08-22 PR #3은 일반 merge commit `e2b12baf63a3`으로 `main`에 병합됐다. merge-triggered fast gate와 승인된 exact-main `workflow_dispatch` run `32545776531` 정확히 1회가 SUCCESS였고, manual run의 9개 release job 및 retained artifact 12개 디렉터리·64개 파일을 독립 검증했다. Cosign 3.0.6 직접 검증 8건, signed subject 37개 byte binding, network-isolated build, restricted OCI archive, signed three-target fuzz, two hosted nodes와 byte-identical aggregate, hosted-build 6-file exact 재현 및 license-review 570-entry source-content 재현이 exact source/image binding을 통과했다. revision 4는 시작하지 않았다.

동일 날짜의 current-state 재감사에서 필수 환경·역할 변수, 경로, target version, 기준 서비스와 PostGIS는 비노출 PASS이고 endurance task는 idle, 관련 process와 active Actions는 0이다. Windows CRLF checkout에서 hosted trace policy verifier가 shell continuation 뒤 carriage return을 오인하던 결함을 실패 재현 후 수정했으며 LF/CRLF self-test와 automated security 49/49가 PASS했다. 실제 production `DIST-001`, independent `FFI-001`, eligible 86,400초 summary는 여전히 각각 0이므로 aggregate release 판정은 HOLD다.

현재 source에는 actual production-distributed 및 independent native/FFI PASS report를 같은 source/image로 strict 검증해 security matrix에 연결하고, complete 80 automated+3 external 결과만 fixed five-check security component로 materialize하는 PASS-only producer가 있다. synthetic policy/self-test는 외부 관측을 대신하지 않으며 실제 `DIST-001`·`FFI-001` 보고서와 서명은 아직 0이므로 판정은 계속 HOLD다.

Native/FFI external intake는 schema 2에서 current `Cargo.lock`, unsafe/FFI inventory와 native-source inventory 실제 bytes를 각각 재해시한다. clean-source preparer는 auditor handoff용 HOLD input만 생성하며 관측이나 서명을 채우지 않는다. 실제 독립 감사 report와 verified signature가 없으므로 `FFI-001`은 HOLD다.

Migration/backup/restore/rollback에는 이제 exact-source typed production gate, HOLD-safe template과 원본 input을 재평가하는 fixed five-check PASS-only producer가 있다. 로컬 rehearsal은 release-ineligible로 유지되며 실제 동일-cardinality 관측, read-only source/isolated target, RTO/RPO와 signed component가 없으므로 해당 component도 HOLD다.

Migration fixed checks는 각 operation observation digest·error·integrity·duration, source read-only/isolated-target와 minimum cardinality/maximum RTO/RPO를 signed artifact bytes에 materialize하고 typed input과 재비교한다. 이는 검증기 공백을 닫지만 실제 production migration/recovery를 대체하지 않는다.

OCI runtime에는 hosted archive/tree 재검증과 production data/cache/state 3-state 관측을 결합하는 fixed six-check PASS-only producer가 있다. 실제 production-equivalent mount input과 signed/independently verified component가 없어 OCI component는 HOLD다.

Production rollout에는 exact source와 candidate/previous image, deployment/traffic policy 및 rollback 전후 state를 결합하는 typed three-state gate와 fixed four-check PASS-only producer가 있다. synthetic 회귀는 통과했지만 실제 shadow/canary traffic, automatic immutable rollback, preserved-state 관측과 signed/independently verified component가 없어 rollout component는 HOLD다.

Rollout fixed checks는 이제 stage observation digest와 모든 mismatch/error/security counters, rollback trigger/restored image/recovery/readiness/state/post-read, 양쪽 state digest와 policy thresholds를 signed artifact bytes에 materialize하고 typed input과 재비교한다. 이 verifier 강화는 실제 production rollout 관측을 대체하지 않는다.

Distributed runtime에는 production schema-2 gate의 실제 PASS를 원본에서 재평가하고 exact source/image 및 control identity에 결합해 fixed five-check component로 만드는 clean-source producer가 있다. synthetic 회귀는 통과했지만 실제 production edge/identity/shared-state/failure/partition/automatic rollback 관측과 signed/independently verified component가 없어 `DIST-001`은 HOLD다.

Distributed fixed checks는 이제 aggregate counters뿐 아니라 node/failure-domain inventory, per-node safe-read/identity/edge 결과, revocation, shared state, failure/partition recovery와 complete automatic rollback control을 signed artifact bytes에 materialize하고 typed input과 재비교한다. 이는 verifier 공백을 닫지만 실제 production 관측을 대체하지 않는다.

## 판정

현재 판정은 **HOLD**다. 핵심 프로파일 구현과 다수 자동 회귀는 존재하지만 아래
blocker/high 게이트에 실제 실행 증거가 없으므로 릴리스 완료를 선언하지 않는다.

최신 비노출 preflight에서 필수 환경·역할 변수, 경로 권한, target baseline, configured
reference와 PostGIS는 PASS했고 revision 4 관련 process는 0이다. 승인된 exact-main manual run은
완료됐고 같은 revision의 manual cardinality는 정확히 1이다. 이 run을 반복하지 않으며 이후
coverage/fuzz·distributed·signed component 전체 hosted 검증은 release 시 명시 승인된 수동 gate로만 실행한다.
현재 worktree 자체는 pinned locked network-isolated build와 실제 restricted OCI runtime의 non-root,
read-only root, network none, cap-drop, no-new-privileges, health, SIGTERM 및 archive hashing을 PASS했다.
이 증거는 명시적으로 release-ineligible인 로컬 진단이며 clean hosted artifact를 대신하지 않는다.
두 fresh production형 container에서 read-only data와 writable cache/state, CPU/memory/PID/init 제한,
authenticated safe reads, durable mutation/recovery, state byte stability와 graceful cleanup도 PASS했다.

사용자 결정에 따라 revision 4 예약 작업은 Codex의 자동 실행 범위에서 제외하고
`docs/operations/revision4-manual-endurance.md`의 운영자 수동 절차로 이관했다. 자동화는 예약 작업을
시작·resume·재실행하거나 메모리/오류 계약을 변경하지 않는다. 이 책임 분리는 gate waiver가 아니며,
strict `86,400`초 completed summary가 제출될 때까지 endurance 판정은 `MANUAL/HOLD`다.

현재 보안 매트릭스는 exact-main LF 환경에서 자동 49건과 hosted fuzz `FUZZ-002` 1건을 PASS로 판정하고,
production distributed control `DIST-001`과 독립 native/unsafe-FFI semantic audit `FFI-001`
두 건을 external pending으로 유지한다. 따라서 hosted precursor는 새 exact source에 대해 PASS지만
전체 security, distributed, provenance/signing과 final acceptance는 계속 HOLD다.

DIFF-009의 유일한 승인 대기 known difference는 live 기준 서버의 KVP/XML
`GetFeatureWithLock` StoredQuery 거부 경계를 확인하고 후보를 동일하게 교정해 waiver 없이 해소했다.
실행 가능한 WMTS REST tile binding과 reference-backed 이미지 2건을 `DIFF-017`로 추가했으며,
current worktree의 automated live differential은 17/17 runner·72 requests, pending 0으로 PASS했다.
최신 기준 fixture는 자체 status/media/body 15/15 exact이고 후보 broad baseline은 status/media 15/15,
body 8/15다. 나머지 Capabilities 차이는 구현 기능과 reference-only 기능으로 계속 분해하며 숨기지 않는다.
현재 Rust source가 과거 hosted/qualification/endurance binding 이후 변경됐으므로 새 commit의 hosted 및
qualification evidence를 재생성해야 한다.

current worktree의 Phase 0 통합 gate는 inventory 221개, fixture 15개, 계약 13개와 전체 Rust
fmt/Clippy/unit/doc를 포함해 PASS했다. 보안 자동 항목은 46/46 PASS했으며 hosted fuzz,
production distributed control, 외부 unsafe/FFI semantic audit 3건은 실제 외부 증거가 없어 HOLD다.

사용자 명시 승인과 전체 preflight PASS 뒤 revision 4 zero-state 예약 작업을 정확히 한 번 시작했으나
17,880초·39,481 pair에서 host free memory가 3,848MiB로 내려가 4,096MiB runtime floor를 위반했다.
reference/candidate 오류는 0이고 candidate start 1, readiness와 source/binary/qualification binding은
유지됐지만 `completed=false`이며 final summary가 없어 endurance와 전체 release 판정은 HOLD다.
candidate RSS peak는 약 42MiB이고 growth 0이므로 후보 누수가 아닌 외부 호스트 메모리 압력으로
분류한다. 실패 checkpoint와 분류는 별도 보존했고 resume·자동 재실행·임계값 완화는 하지 않는다.

86,400초 runner는 이제 qualification manifest/source HEAD/candidate binary/ImageN patch/5개 artifact
digest를 evidence cleanup 전과 매 checkpoint에 검증하고 path-free `source_binding`을 summary에 남긴다.
unbound 또는 drift된 resume은 거부하며 synthetic 3종 mutation과 실제 manifest 통합 preflight가 PASS했다.
따라서 다음 completed summary는 source/binary 연속성을 직접 증명하지만, 실제 86,400초 실행 전이므로
endurance 판정 자체는 계속 HOLD다.

후속 preflight에서 예약 action의 16GiB start/4GiB runtime 계약, idle/no-future-trigger 상태,
현재 memory headroom, 필수 환경·reference·PostGIS, qualification source/candidate/patch 및 5개 artifact
byte binding, 실행 JVM의 실제 배포 JAR digest가 모두 PASS했다. 재실행 기반은 준비됐지만 사용자가
자동 재실행을 금지했으므로 새 zero-state 86,400초 task는 아직 호출하지 않았고 endurance는 HOLD다.

revision 4 예약 실행은 완료되지 않았다. final summary가 없고 마지막 checkpoint는 65,400초,
143,105 pair, 양쪽 오류 0과 정상 cardinality/readiness를 기록했지만 host free memory가 4,015MiB로
내려가 4,096MiB 실행 하한을 81MiB 위반했다. 후보 RSS peak는 약 39MiB이고 growth는 0이므로
서비스 오류나 후보 누수가 아닌 host headroom 고갈로 분류한다. 실패 checkpoint와 분류는 별도
디렉터리에 보존했으며 자동 재실행하지 않았다. 하네스는 시작 16,384MiB와 실행 중 4,096MiB를
분리해 fail-closed하도록 보강했고 회귀는 PASS했다. Windows 작업 계정 자격 증명 없이는 예약 action을
갱신할 수 없으므로 사용자가 전용 updater의 대화형 `-Apply` 경로로 action을 수정하고 16GiB 이상 free
memory를 확보하기 전까지 endurance는 HOLD다. updater는 plaintext password parameter와 task-start
동작이 없고, pure contract 회귀 및 실제 read-only audit `UPDATE_REQUIRED`가 PASS했다.

fixed component policy의 9개 중 current-source 서명·독립 검증 report는 hosted-build와
license-review 2개다. 나머지 7개는 실제 OGC/차등/보안/migration/OCI/rollout/distributed PASS 관측이
필요하다. 기존 두 report의 structured signature result와 fragment도 최종 acceptance-binding,
release-policy 및 completed release-evidence digest에 결합돼야 하므로 revision 4 완료 전에 임시
digest로 조립하지 않는다.

current source `0aa2a28`의 manual run `32267620720`에서 hosted-build component report를 네 fixed
check로 byte-for-byte 재생성하고 pinned Cosign 3.0.6으로 report 자체를 직접 검증했다. 같은 run의
fuzz 3-target, node-a/node-b와 aggregate signature를 직접 검증했으며 distributed evidence와 binding
fragment를 두 node 원본에서 exact bytes로 재조립했다. 이로써 current-source hosted-build 및
hosted fuzz/two-node 하위 증거는 독립 재현됐다. production distributed control, 나머지 component
7개, registry/final-image와 immutable final bundle은 계속 HOLD다.

DIFF-016 최종 live PASS를 기계 판독형 matrix에도 반영해 runner의 4-request count marker와
`automated-live` 계약으로 고정했다. 당시 남았던 DIFF-009도 이후 두 live case로 exact 경계를
확인해 `automated-live`로 해소했으며 `-ValidateOnly` pending은 0이다. 현재 source 전체 live
재실행과 capabilities 구조 판정은 별도 release evidence로 계속 요구한다.

2026-08-20 sequence 249의 WCS 실패 뒤 단일 tile worker로 완화해 시작한 revision 4도 3,176초·
7,377 pair에서 reference WMS가 HTTP 200/XML을 반환하며 실패했고 sequence 53 checkpoint와 로그를
별도 보존했다. 두 stack의 공통 ImageN `RasterAccessor` bounds 예외는 ImageN 0.9.2 tile key가
`RenderedImage.hashCode()`의 32비트와 tile 좌표만 사용해 서로 다른 owner가 같은 key를 공유하는
결함으로 확정됐다. weak referential identity, 안정적인 owner ID와 정렬 가능한 tile key replacement는
원본 충돌 재현, 동시 회귀, ABI·archive 및 연속 두 reproducible build gate를 PASS했다. 원본 JAR과
직렬화 설정을 rollback용으로 보존하고 재현 JAR을 배포한 뒤 원래 7-worker 설정을 복구했다. 최종
병렬 상태에서 WMS 10,000회, WCS 10,000회, 혼합 4,000요청과 paired 300초·745 pair가 오류 0으로
통과했고 `final-20260820T032449Z` manifest가 current source, 후보 binary, 배포 digest와 두 실패 checkpoint를
결합한다. 예약 task는 아직 `Ready`이며 fresh-start preflight 뒤 정확히 한 번만 시작한다. completed
86,400초 summary 전에는 endurance 게이트를 PASS로 표시하지 않는다.

같은 manifest를 고정한 뒤 task action, 중복 process 0, 10GiB 이상 fresh-start memory, 기준 HTTP와
PostGIS 및 candidate binary identity를 재검증하고 예약 작업을 정확히 한 번 시작했다. 첫 원자
checkpoint는 revision 4, 60초·136 pair, candidate start 1, 양쪽 오류 0, readiness와 memory requirement
유지이며 task는 `Running`이다. final summary 전에는 reference/data_dir/PostGIS/binary/build를 동결하고
내구 및 전체 release 판정을 계속 HOLD로 유지한다.

2026-08-20 current Rust source `0aa2a28`의 push/manual Actions가 성공했다. manual 9개 job은
test, supply-chain, 3-target fuzz, network-isolated/restricted OCI, two-node aggregate,
hosted-build와 license-review component를 모두 PASS했다. 내려받은 license component는 exact
source, 네 fixed check, report byte reproduction 및 pinned Cosign direct signature를 독립 재검증했다.
따라서 hosted-build와 license-review component 하위 gate는 PASS다. DIFF-016도 최종 reference 확장과
WFS 1.1 actual lock-wait 차등에서 두 번 연속 PASS했다. 나머지 signed component 7개, 86,400초
endurance, production rollback과 immutable final bundle은 HOLD다.

DIFF-016은 decorated JDBC store의 공식 unwrap, 모든 execute 경로를 추적하는 DataSource 프록시와
probe-header 전용 Jetty transport watcher를 결합해 해소했다. 임시 datastore 설정과 진단 기록을 제거한
최종 JAR을 새 JVM에 로드한 뒤 reference/candidate 모두 lock wait, raw socket RST cancellation과
follow-up recovery를 두 번 연속 PASS했다. 차등 전체 게이트의 다른 잔여 항목과 24시간 게이트는 별도다.

2026-08-19 재개 감사에서 current source `40f4e7d`의 push/manual Actions 성공을 확인하고,
manual artifact를 새 격리 디렉터리에 내려받아 pinned Cosign 3.0.6으로 hosted-build report와
fuzz·두 node·aggregate manifest를 직접 검증했다. hosted-build fixed-policy report와 two-node
aggregate의 byte 재생성도 PASS했다. configured reference와 PostGIS는 다시 접근 가능하지만
DIFF-016은 reference만 disconnect 뒤 backend query를 유지해 HOLD다. revision 4 예약 작업은 올바른
zero-state 계약으로 Ready이나 free memory가 10GiB fresh-start 기준보다 낮아 실행하지 않았다.

current source에는 exact hosted build/runtime/SBOM을 fixed `hosted-build` component의 네 check로
재검증하고 PASS report만 서명하는 manual job이 추가됐다. writer/policy self-test와 이전 artifact
입력 수직 진단은 PASS했지만 이 source의 실제 hosted artifact는 아직 없으므로 component 증거로
승격하지 않는다.

최신 외부 감사에서 configured reference와 PostGIS는 접근 가능하고 동일 identity 환경 이름 4개도
모두 존재한다. 영속 전송 정책을 사용한 reference-backed PostGIS 차등은 HTTP/status/media/matched
exact로 PASS했지만 reference reader/admin Authorization이 동일해 역할 차등은 fail-closed HOLD다.
endurance task는 실행 중이 아니며 10GiB fresh-start memory 미달이라 재시작하지 않았다. GitHub
Actions billing은 실제 runner 할당과 성공으로 해소됐다. current exact commit `993f5cc`의 push와
manual run이 모두 성공했고 test, supply-chain, pinned 3-target fuzz, 실제 restricted OCI,
두 distinct node와 signed aggregate를 PASS했다. artifact 10개는 exact source/runtime, SBOM 28개,
Sigstore bundle 6개와 aggregate 재조립까지 독립 재검증됐다.

구현 commit `369b0da`는 final acceptance를 schema 4로 올려 common component-policy 원본과
9개 standardized signed component report를 immutable package에 materialize한다. assembler와 final
gate는 정책 실제 digest·exact check set 및 report의 component/source/image/decision/check binding을
조립 전후 재검증하며 schema 1–3을 거부한다. deterministic package 67개, workspace 전체 품질과 자동
보안 44건은 PASS했지만 실제 외부 package 입력이 없어 final gate는 HOLD다.

구현 commit `ab059b9`는 임의 또는 축소된 PASS JSON이 component signature 단계에 들어가는 공백을
닫았다. compiled/checked-in exact 9-component policy, required-check별 distinct actual-byte digest,
bounded exact tree inventory와 two-pass mutation 검증을 강제하고 PASS만 report로 저장한다. Sigstore
verifier도 fixed revision, exact check set과 checked-in policy byte digest를 독립 재검증한다. workspace 전체 품질, signature self-test와
자동 보안 43건은 PASS했지만 actual external component observation/signature가 없어 component/final gate는
HOLD다.

revision 4 task action은 86,400초, 양쪽 error budget 0, `SkipBuild`, no-resume,
`MinimumFreeMemoryMiB 4096`, `IgnoreNew`, restart 0 계약으로 교정됐다. 최신 실행은 2,040초·3,557
pair에서 양쪽 오류 0과 readiness를 유지했지만 free memory가 3,591MiB로 내려가 fail-closed했고
`completed=false` 증거로 격리됐다. 현재 task는 `Ready`/last result 1이고 candidate listener는 없으며,
약 10GiB fresh-start headroom이 다시 확보되기 전에는 24시간 실행을 재시작하지 않는다.

직전 hosted checkpoint에서는 GitHub runner allocation이 가능했다. exact commit `b9f2c41`의 push run
`32116806676`과 manual run `32118259558`이 모두 PASS했고, test/supply-chain, pinned-nightly
3-target fuzz, locked/offline build, 실제 non-root/read-only/network-none OCI health/SIGTERM과 saved
runtime archive 검증을 완료했다. manual run은 SBOM 28개 및 server/runtime 2개의 path·length·SHA-256와
exact source commit을 두 deterministic manifest에 결합하고 GitHub Actions OIDC 기반 Sigstore
bundle로 서명·즉시 검증해 artifact로 보존했다. 서로 다른 runner/environment identity를 가진 hosted
node 2개의 signed raw/binding evidence를 aggregate attestation에 결합했으며 Linux 산출물을 Windows에서
canonical UTF-8/LF로 byte-for-byte 재조립했다. private repository hosted/fuzz/OCI/signing과 hosted
two-node 하위 증거는 확보됐지만 production registry/mount/rollback, production edge/IDP/shared-state
분산 제어와 외부 semantic audit는 계속 HOLD다.

후속 increment `b822aa9`는 hosted fuzz summary를 exact source와 signed attestation에 결합해
security matrix의 `FUZZ-002`를 실제 artifact로 해소할 수 있게 했다. 최초 push run `32122330864`는
step 0 billing/spending-limit로 거부됐지만 사용자 한도 설정 뒤 같은 run 재실행이 test,
supply-chain과 실제 restricted OCI를 모두 PASS해 계정 차단 해소를 확인했다. current HEAD
`369b0da`의 push/manual에서 실제 Cosign v3 bundle media type과 legacy-only fuzz verifier 계약
불일치를 발견해 canonical exact 형식 및 legacy 거부 회귀로 수정했다. 수정 commit `993f5cc`의
push run `32186487188`과 manual run `32188026707`이 모두 PASS했고 signed fuzz를 포함한 10개
artifact를 독립 검증했으므로 current hosted 하위 증거로 승격한다.

구현 commit `1ff9d3a`에는 production distributed 전용 fail-closed gate가 추가됐다. exact
deployment/identity/edge/image digest와 최소 2 node·2 failure domain, node별 safe-read·identity·edge
관측, shared cache/lock/audit, node failure·partition recovery와 automatic immutable rollback을 모두
요구하며 PASS report bytes가 그 exact digest들을 직접 반복해 후속 signature의 cross-deployment splice를
차단한다. verifier와 전체 회귀는 PASS했지만 실제 production observation과 서명된 component result가
없으므로 이 계약 자체를 분산 운영 PASS 증거로 사용하지 않는다.

구현 commit `3d86a32`는 actual Sigstore `verify-blob` 성공 없이는 component metadata를 생성하지 않는
조립 도구를 추가했다. PASS report의 source/image, detached bundle, verifier, policy, explicit trust root를
bounded snapshot·재해시하고 certificate identity/issuer는 비노출 digest로 policy에 결합한다. 이후에만
acceptance-binding/release-policy/release-evidence와 결합된 structured result와 component fragment를
생성한다. self-test는 PASS지만 actual external component signature 검증을 대신하지 않는다.

local HEAD `2d78b21`의 초기 assembler는 이후 `369b0da`의 schema-4 정책/report 결합으로 supersede됐다. 정확한 9개 PASS fragment와 모든 logical artifact를 bounded source manifest에서
파생하는 `assemble-final-acceptance-bundle`을 추가했다. symlink/path alias, 누락·extra·stale digest,
source mutation과 cross-bound signature result를 거부하고 새 디렉터리에 deterministic artifact tree와
schema-4 final input만 만든다. 이 출력은 독립 final
gate 실행 준비 상태일 뿐 PASS가 아니며 actual external 9-component package가 없어 release gate는 HOLD다.

동일 인증 차등 실행기는 기준 Basic/Bearer authorization과 후보 reader/admin token을 네 명시적
환경변수 이름으로만 받으며 capture에서 제거·redact한다. 후보 admin이 REST만 통과하고 OGC read를
잃는 결함을 실제 HTTP로 재현해 admin principal을 additive `administrator+reader`로 교정했고 두 역할
probe가 통과했다. 전용 reference reader를 관리자와 분리해 WMS/WFS read 허용·REST admin 거부를
확인했고 후보의 authenticated REST 403 media type을 기준과 맞춘 뒤 실제 6-case DIFF-015가 PASS했다.

현재 configured PostGIS와 기준 서버 연결은 재감사에서 PASS했지만 86,400초 paired workload는 실행 중이
아니다. reference-backed result parity, persistent deployment relation, hosted/OCI와
분산 증거가 없어 environment-inclusive 최종 인수는 아직 HOLD다. `-SkipEnvironment`의 녹색 결과는
코드·fixture·contract 회귀만 의미한다.

실제 data_dir에 대한 read-only 분석과 별도 임시 복사본의 migration/rollback, deterministic
catalog import, composite server bootstrap 4건은 PASS했다. 운영 backup/restore 및 deployment
archive 증거는 이 격리 rehearsal과 별도이며 아직 HOLD다.

Owned candidate process restart integrity 1건과 isolated durable primary/backup restore,
primary-corruption recovery, double-corruption fail-closed 3건은 PASS했다. 실제 data_dir bootstrap
선행 순서에 맞춘 runner ceiling은 모두 bounded 120초다. 이 로컬 증거는 cross-host/database
backup 또는 승인된 RTO/RPO를 대신하지 않으므로 운영 복구 최종 게이트는 HOLD다.

로컬 host에는 Docker/Podman runtime이 없지만 hosted runner의 실제 non-root/read-only/network-none
실행, healthcheck, SIGTERM exit 0, exact saved archive verifier와 signed manifest/bundle artifact는
확보됐다. production data/cache/state mount, registry digest 배포와 rollback 증거 전에는 이 하위 실행
결과를 OCI 운영 게이트 전체 PASS로 확대하지 않는다.

상태는 `PASS`, `HOLD`, `FAIL`만 사용한다. `PASS`는 저장소의 재현 명령 또는 외부 실행
결과가 요구 범위 전체를 증명할 때만 부여한다. 설계, 문서 또는 판정 도구만 존재하는
경우는 `HOLD`다.

## 게이트 현황

| 심각도 | 게이트 | 상태 | 현재 증거 | PASS에 필요한 증거 |
|---|---|---|---|---|
| blocker | 프로젝트 라이선스 | PASS | TasteGeo `GPL-2.0-or-later`, GXSOFT 저작권 고지, 정본 GPL v2 전문, upstream attribution, workspace 28/28 SPDX metadata와 OCI 고지 계약에 더해 exact-main `dbf5170` hosted source/image에 결합된 license-review component가 `cargo deny`, dependency 357개, corresponding-source 803항목을 distinct 4/4 PASS로 검증했다. run `32817722280`의 hosted Cosign 서명, 독립 direct verification, fixed-policy byte reproduction과 source entry content reproduction도 PASS했다 | 라이선스 선택 및 license-review component는 완료; 전체 immutable bundle 결합은 provenance/signing 게이트에서 추적 |
| blocker | clean 최종 인수 | HOLD | workspace/Phase 0 반복 회귀 통과 | 깨끗한 환경의 build, migration, OGC/REST, 보안, 캐시, 복구와 rollback 전체 실행 |
| high | OGC 적합성 | HOLD | exact-main `dbf51709da22f53daacf6f23a21ee9722944f023`의 single regular Candidate로 pinned official 7-suite를 한 번 실행해 WMS 1.1 88/88, WMS 1.3 222/222, WFS 1.0 290/290, WFS 1.1 99/99, WFS 2.0 applicable 290 PASS/522 official optional skip, WMTS applicable 45 PASS/17 official optional skip, WCS 1.0 80/80과 failure/not-tested/warning 0을 확인했다. exact source/binary/policy/source-preparation binding, raw report inventory, URL·환경 비물질화와 cleanup도 PASS했다. 결과는 29-file local unsigned `release_eligible=false` evidence다 | 동일 suite를 immutable release image에서 실행하고 exact runner statement를 승인된 trust root로 서명·독립 검증해 schema-3 evidence를 만든 뒤 fixed 5-check OGC component를 Cosign 서명·독립 검증해 보존 |
| high | 차등 호환성 | HOLD | exact-main `dbf51709da22f53daacf6f23a21ee9722944f023`의 detached clean source와 regular Windows Candidate를 verified hosted image identity에 결합한 새 로컬 component가 fixed 5/5 PASS다. 4-reference/2-PostGIS/4-runner 비물질화 identity, 17 cases/76 requests, reader/admin 10 decisions·8 structural comparisons, DIFF-016 양쪽 lock-wait·disconnect cancellation·follow-up recovery 4 requests, DIFF-017 image parity, PostGIS status/media/matched 3/3 exact와 pending known difference 0을 보존한다. 별도 repository gate가 report를 byte-exact 재생성했고 source/binary binding, sensitive scan, cleanup도 PASS했다. 다만 report는 unsigned local evidence다 | exact PASS report를 pinned Cosign 3.0.6 정책으로 서명하고 독립 retained verification하여 signed component artifact로 보존 |
| high | 보안 | HOLD | exact-main `dbf51709da22f53daacf6f23a21ee9722944f023`에서 automated 90 case와 signed hosted fuzz `FUZZ-002`가 PASS했다. dependency/container/source/binary/build-trace, exact component-policy, direct workspace unsafe 0, locked native/build-helper drift를 검증했다. manual run `32817722280`의 network-none/offline build, restricted OCI, 28 SBOM/server/runtime 및 fuzz/two-node Sigstore evidence를 pinned Cosign 3.0.6과 저장소 verifier로 독립 검증했다 | production-equivalent `DIST-001`, independent native/unsafe-FFI semantic audit `FFI-001`, OCI final-image linkage audit 및 치명·높음 0 종합 보고서 |
| high | 분산 운영 | HOLD | exact-main manual run `32817722280`에서 서로 다른 runner/environment digest의 2개 node, 공통 source/image/archive/run binding, 두 node signature, signed aggregate와 원본 node evidence 기반 2-file byte-for-byte 재조립을 검증했다. 전용 gate는 production edge/IDP/shared state/failure/partition/automatic rollback 관측을 PASS/HOLD/FAIL로 판정한다 | 실제 production edge/IDP/shared state/cache와 서비스 discovery·traffic, 노드 장애·partition 격리/복구, cross-node automatic rollback 관측 및 signed immutable component evidence |
| high | 성능 SLO | HOLD | schema 2 paired cache 판정, bounded watched raster 변경→retryable atomic reload→active cache revision 전환·stale late-publish suppression과 digest-only restart manifest 검증, live isolated WMTS A/B/B/A one-entry quota rehearsal이 HTTP 4건, internal lookup 7건, hit 1·miss 6·write 3·eviction 2·error 0, one retained entry와 byte integrity를 통과; WCS chunk-at-a-time assembly와 hard-limited anonymous-file TIFF/64KiB HTTP streaming 회귀 통과; live 기준/후보 core 4-workload workload당 50건·서버당 200건·동시성 8 paired smoke가 오류 0으로 통과했다 | 실제 24시간 동일 cgroup/job·DB snapshot·cache quota/policy/storage의 격리 혼합 측정, concurrency/warmup/randomization, paired startup/reload·production catalog·cache/DB 관측, 승인 전체 성능 SLO와 release-evidence PASS 보고서 |
| high | 내구·장애 주입 | HOLD | shared-root OS advisory lock은 stale revision conflict와 quota를 직렬화하고 5초 production ceiling을 갖는다; 실제 child holder에서 50ms timeout fail-closed 및 강제 종료 후 bounded open·publish·lookup 복구가 통과했다; revision 4는 status/media/transport 합계와 latest safe response fingerprint를 검증하고 기본 zero-error budget 초과를 첫 pair에서 fail-fast한다; sequence 249 WCS와 sequence 53 WMS 실패는 ImageN 0.9.2의 32-bit owner-hash tile-key 충돌로 확정했고 두 checkpoint를 보존했다; weak-identity/Comparable key patch의 ABI·archive·reproducible-build gate와 원래 7-worker 상태의 WMS 10,000·WCS 10,000·혼합 4,000·paired 300초 745 pair가 오류 0으로 통과했다; 예약 task는 fresh-start preflight 전 `Ready`다 | uninterrupted 24시간 혼합 부하의 최종 summary, 명시 required DB/network/disk 및 device-full/read-only mount·타 플랫폼 permission·광범위·동시·분산 cache 장애, graceful/OCI/orchestrator restart와 승인 회복 SLO·provenance 증거 |
| high | migration/backup/restore | HOLD | configured data_dir read-only 분석·임시 migration/import/rollback과 active raster style·Web Mercator PNG·WMS/WFS/WMTS/WCS Capabilities 수직 실행 4건, 별도 임시 root의 durable primary/backup 복원, primary 손상 LKG 복구, 양쪽 손상 fail-closed 프로세스 리허설 통과 | 배포 storage의 보존·checksum 백업, 별도 host/volume 복구, DB backup 및 immutable image/state rollback 실연과 승인 RTO/RPO |
| high | OCI 운영 | HOLD | exact-main `dbf51709da22f53daacf6f23a21ee9722944f023`의 hosted build와 saved OCI archive가 pinned locked network-isolated build, non-root/read-only/network-none, health, SIGTERM, archive identity와 standalone server/build binding을 통과했다. 로컬 production-mount와 previous→current→previous 리허설도 cache/state/source-data byte stability를 증명했지만 operator-directed이고 production automatic rollback은 아니다 | registry volume/final linkage·CA trust policy와 image digest signing, production traffic controller의 immutable previous-image+matched-state 자동 rollback 실연 |
| high | provenance/signing | HOLD | exact-main manual run `32817722280`의 6개 subject manifest와 hosted-build/license-review report 2개를 Cosign 3.0.6으로 직접 verify-blob하고 signed subject 37개를 retained bytes에 결합했다. hosted-build/license component reports, distributed 2 files와 license source 803-entry contents를 독립 재현했다. 12 artifacts/64 files의 link-free tree manifest와 sensitive scan도 PASS했다. local component verifier와 immutable bundle assembler는 exact logical set·stable bytes·cross-binding을 강제한다 | 측정 대상 registry image digest와 final OCI digest 서명, 나머지 7개 component PASS report/signature/verification result, 외부 semantic audit 및 최종 immutable acceptance bundle의 독립 final gate PASS |
| high | shadow/canary rollback | HOLD | fail-closed evaluator와 runbook에 더해 owned stable/canary의 OGC safe-read 4종 shadow·canary advance, candidate process fault→rollback 판정, process-local stable route 전환과 post-rollback 무결성 비출시 리허설 통과 | Java reference/실제 mirrored traffic·동일 identity policy·hold duration, 외부 traffic controller/orchestrator의 staged canary와 immutable image/state 자동 rollback 실연 |
| medium | 확장 저장소/프로토콜 | HOLD | actual GeoServer release GeoPackage의 content-addressed read-only deployment fixture gate가 원본 무변경으로 PASS했다; PostGIS isolated live contract 5개, configured deployment GeoPackage 전 activation stage와 원본 SHA-256 불변, GPKG application ID와 GeoPackage 1.0.x–1.4.x user-version header를 갖춘 standards-shaped GeoPackage catalog→WFS BBOX/CQL/sort/count/GeoJSON read-only vertical, 필수 core metadata의 main ordinary-table 객체와 base column/type/nullability/default/PK/UNIQUE/FK 및 -1/0/4326 SRS, lowercase feature type/exact last_change 경계, contents↔geometry 양방향 feature metadata 완전성과 contents/geometry/reference가 일치하는 EPSG SRS, package-local geometry header `srs_id`와 별도 positive EPSG authority code의 검증된 별칭 매핑, 최대 256 feature type·1,024 attribute와 행당 12 MiB aggregate pre-copy budget, core attribute type allowlist와 BOOLEAN/narrow-integer/FLOAT exact finite f32 value-set representability·informational TEXT/BLOB length 비절단 및 bounded scalar/finite float/exact UTC-millisecond DATETIME/non-null row integrity, 미구현 reader-affecting extension 및 codec 없는 custom declared type의 activation 거부, main rowid table·rowid-alias INTEGER feature identifier·uppercase exact geometry SQL type를 사용한 public ID/ResourceId/default order/equal-sort tie-break, stale/missing RTree를 권위로 삼지 않는 bounded decoded-geometry BBOX, header SRS/base geometry type/Z/finite ordered actual XY envelope/empty-bit row integrity, standard/ISO-Z WKB payload의 root/nested 차원 선언 일치와 root/nested EWKB·embedded SRID 거부 및 unsupported M metadata activation 거부, strict-decimal bounded executable override에서 WFS/WMS HTTP query context와 feature frame 이전 비노출 OGC resource error 수직 회귀까지 연결된 shared fail-closed GeoPackage/Shapefile predicate scan budget, file/raster 프로파일 부분 검증, versioned source plugin API의 capability/lifecycle/cancellation/resource/panic 경계 검증 | compatible production spatial relation read/routes 2개, future GeoPackage version review, deployment workload의 fixed catalog/scalar/row ceiling 승인, leap-second/extension temporal profiles, 실제 extension attribute reader codec, verified EPSG alias 이외 custom/undefined SRS transformation, extension-specific remaining non-feature contents, full semantic CRS equivalence, deployment RTree workload tuning, live reference natural-order differential, M-bearing data·extension geometry와 broader CRS/filter/raster/REST 범위, workload별 승인 scan 값, dynamic external-process/WASM plugin isolation과 production plugin 증거 |
| medium | GeoPackage contents 행 무결성 | PASS | 최대 1,024행에서 main table/view 존재, 전체 exact DATETIME, nullable SRS reference, lowercase core type와 bounded implementer-defined type을 실제 SQLite 변조 회귀로 검증 | implementer-defined custom contents 계약은 상위 확장 저장소 게이트에서 계속 HOLD |
| medium | GeoPackage extension mechanism | PASS | 선택적 `gpkg_extensions`의 ordinary table 정의, NULL-safe UNIQUE, 최대 1,024행, table/view·column 참조, name/definition/scope를 실제 유효·변조 컨테이너로 검증; 미구현 `read-write` 확장이 package/core/published contents에 적용되면 publication 전에 거부하고 `write-only` 또는 읽지 않는 application object만 격리 허용하며 custom declared type을 affinity로 추론하지 않음; SQLite connection은 OS read-only와 함께 query-only, untrusted-schema, foreign-key policy를 fail-closed 적용하고 full integrity/FK check를 5초·약 5천만 VM instruction ceiling으로 activation 전에 검증 | 실제 custom type reader codec, deployment integrity ceiling 승인과 extension별 미구현 table/trigger/encoding/semantic 계약은 후속 확장 프로파일에서 계속 HOLD |
| medium | GeoPackage CRS WKT extension | PASS | 선택적 `gpkg_crs_wkt` 선언과 exact target/scope, 호환 가능한 non-null TEXT 컬럼, 최대 10,000 SRS행, modern 우선·legacy fallback, undefined 특수행, 64 KiB/64-depth complete element syntax와 digit/underscore nested keyword, strict bare terminals와 date/date-time origin, WKT2 ID/legacy AUTHORITY, common unit과 conditional-factor TIMEUNIT/TEMPORALQUANTITY, WKT2:2019 14-type CS/ORDER, 40-direction AXIS/MERIDIAN/BEARING, ELLIPSOID/SPHEROID, PRIMEM/PRIMEMERIDIAN, METHOD/PROJECTION, PARAMETER, direct-parent constrained CONVERSION/DERIVINGCONVERSION/PARAMETERFILE, ordered BASEGEOGCRS/BASEGEODCRS/BASEGEODETICCRS/BASEPROJCRS/BASEVERTCRS/BASEENGCRS/BASEPARAMCRS/BASETIMECRS와 accepted allowlist 모든 derived CRS complete root, geodetic datum/ensemble, vertical/engineering/parametric/temporal datum, dynamic-frame/geoid model 및 USAGE/SCOPE/AREA/BBOX/VERTICALEXTENT/TIMEEXTENT/REMARK production, package-local SRS ID와 positive EPSG authority code 별칭, root identifier/family, built-in axis·datum·ellipsoid·prime-meridian alias, conversion method와 complete parameter profile을 유효·변조 metadata와 geometry read로 검증 | direct CRS root placement/cardinality, detailed engineering/spherical direction-unit 및 method/parameter semantics, coordinate metadata epoch와 나머지 keyword별 WKT1/WKT2 production·ordering·arity, identifier-free 정의의 외부 의미 검증, verified EPSG alias 이외 custom/undefined SRS 변환과 live reference 차등은 상위 확장 저장소 게이트에서 계속 HOLD |
| medium | GeoPackage RTree extension | PASS | 표준 이름 RTree 객체의 필수 등록, `gpkg_rtree_index` geometry-column target·`write-only` scope, exact SQLite virtual-table shape와 1.0–1.4 버전별 insert/update/delete trigger suite를 실제 유효·변조 metadata로 검증; 최대 100,000 feature/index 행·256 MiB geometry의 bounded full validation에서 decoded envelope 보수 포함·null/empty 누락·orphan 부재가 확인된 경우에만 request BBOX 또는 positive conjunctive filter BBOX exclusion hint로 사용하고 OR/NOT은 제외하며 모든 candidate를 decoded geometry로 재판정하고 불완전·stale·over-limit index는 bounded authoritative scan으로 복귀; unrelated custom-name SQLite RTree는 application object로 허용하지만 hint로 추론하지 않고 표준 extension 선언 시 필수 standard-name 객체를 대체하지 못함 | deployment fixture와 live reference 차등은 상위 확장 저장소 게이트에서 계속 HOLD |
| medium | GeoPackage schema extension | PASS | 1.2.1+ exact 두 선언과 두 ordinary table, 1.0 legacy inclusive-column 호환, 최대 10,000행, data-column 참조, BLOB-only bounded MIME와 finite range/enum/glob 의미를 실제 유효·변조 metadata로 검증 | write-path constraint 적용, deployment fixture와 live reference 차등은 상위 확장 저장소 게이트에서 계속 HOLD |
| medium | GeoPackage metadata extension | PASS | metadata/reference 두 ordinary table, 1.2.1+ exact 선언, 최대 10,000행·payload 8 MiB, 다섯 scope의 table/column/row target, UTC timestamp와 distinct parent 및 bounded 전체 hierarchy cycle 거부를 실제 유효·변조 metadata로 검증; JSON/`+json`은 128-depth·100,000-token non-materializing parse, XML/`+xml`은 UTF-8 one-document·128-depth·100,000-node·256-attribute parse와 DTD/undefined-entity 거부를 수행하고 나머지 MIME은 bounded opaque TEXT로 보존 | media-specific schema 의미, non-UTF-8 structured encoding, deployment fixture와 live reference 차등은 상위 확장 저장소 게이트에서 계속 HOLD |
| medium | GeoPackage tile metadata | PASS | paired exact matrix metadata, SRS/bounds/zoom/resolution, 5-column tile table/view와 view의 unique non-null runtime INTEGER key, 최대 100,000행 unique in-range 좌표·16 MiB BLOB, PNG/JPEG/registered WebP의 64 MiB bounded full decode와 default factor-two 또는 exact `gpkg_zoom_other` interval을 실제 payload/metadata로 검증 | deployment fixture와 live reference 차등은 상위 확장 저장소 게이트에서 계속 HOLD |
| medium | GeoPackage attributes | PASS | bounded table/view 구조와 key를 검증하고 geometry/CRS 없는 read-only feature type으로 게시한다; 합산 256-type ceiling 아래 scalar projection/filter/sort/paging/ResourceId streaming 및 catalog→WFS GeoJSON `geometry:null` 수직을 원본 무변경으로 검증; production reloadable catalog의 REST list/detail은 attributes를 geometry feature와 함께 노출하되 빈 SRS와 exact native/store/namespace identity를 유지하고 read-only principal의 mutation을 거부 | deployment fixture와 live reference 차등은 상위 확장 저장소 게이트에서 계속 HOLD |
| low | community/extension 전체 | HOLD | 221개 인벤토리에서 후속 프로파일로 추적 | 별도 프로파일과 우선순위 승인 |

보안 행의 외부 WMS/WFS transport 통합 요구는 현재 로컬 증거에서 충족됐다. typed WFS
`GetFeature`와 WMS `GetMap` 런타임이 공통 outbound client를 사용하며, 허용되지 않은
cross-host redirect를 두 번째 transport 시도 전에 거부하고 accepted response로 집계하지
않는 `SSRF-002` 수직 회귀가 이를 고정한다. 보안 게이트 자체는 live egress, hosted fuzz,
분산 제어, 독립 provenance/semantic audit와 OCI final-image 증거가 없어 계속 `HOLD`다.

## 현재 PASS 증거

- `.env` 필수 변수와 지정 경로는 비밀값 없이 검증됐고 실패가 Phase 0에 전파된다. configured reference와 PostGIS는 reachable이고 게시된 PostGIS feature type 1개의 reference-backed parity 및 distinct reader/admin DIFF-015 6-case historical run이 PASS했다. 현재 10-case 계약은 새 clean-source live 실행 전까지 HOLD다.
- 기능 인벤토리 221개와 compatibility/known-difference 문서가 생성된다.
- Rust workspace `fmt`, all-target/all-feature `clippy -D warnings`, unit 및 doc test가 통과한다.
- Phase 0 code/fixture/contract 회귀는 현재 `tools/test-phase0.ps1 -SkipEnvironment`로 통과한다. 환경 포함 mode는 configured reference/PostGIS 연결 상태와 필수 환경을 fail-closed로 판정한다.
- selected WFS 1.0/1.1/2.0 success suite 13개와 WCS GeoTIFF suite 6개가 기준 차등을 통과한다.
- 익명 OGC 읽기 4개와 REST 관리 거부 1개의 status/media-type 인가 경계가 기준 차등을 통과한다.
- dependency license/advisory/source 정책과 CycloneDX 구조 검증이 CI에 구성됐다.

위 항목은 해당 하위 게이트만 증명하며 표의 HOLD 항목을 포괄하지 않는다.

## 재현 진입점

```text
tools/test-phase0.ps1
tools/test-wms-images.ps1
tools/test-wms-colormap-legend.ps1
tools/test-wms-rgb-legend.ps1
tools/test-wfs-success.ps1
tools/test-wfs-boundary.ps1
tools/test-cross-service-boundary.ps1
tools/test-resource-boundaries.ps1
tools/test-authorization-anonymous.ps1
tools/test-slow-client-recovery.ps1
tools/test-data-dir-rehearsal.ps1
tools/test-reload-performance-smoke.ps1
tools/test-process-restart-recovery.ps1
tools/test-tile-cache-corruption-recovery.ps1
tools/test-tile-cache-eviction.ps1
tools/test-durable-state-recovery.ps1
tools/test-shadow-canary-rollback.ps1
tools/test-reload-under-load.ps1
tools/test-endurance.ps1
tools/test-wmts-matrix-boundary.ps1
tools/test-wcs-coverages.ps1
tools/test-wcs-output-formats.ps1
tools/test-geopackage-deployment-fixture.ps1
tools/test-security-matrix.ps1
tools/test-postgis-rehearsal.ps1
tools/test-ogc-conformance-matrix.ps1
tools/test-differential-matrix.ps1
cargo run -p compat-tests --bin release-evidence-gate -- --input <evidence.json>
cargo run -p compat-tests --bin rollout-gate -- --input <evidence.json>
cargo run -p compat-tests --bin assemble-final-acceptance-bundle -- --manifest <assembly.json> --source-root <staging> --output <new-bundle>
cargo run -p compat-tests --bin final-acceptance-gate -- --input <new-bundle/final-bundle.json> --artifact-root <new-bundle/artifacts> --output <final-report.json>
```

최신 로컬 공급망 preflight는 hosted evidence JSON을 1 MiB·strict UTF-8·depth 32로
제한하고 모든 object의 duplicate key를 거부한다. OCI archive의 manifest/config/layout/index도
strict UTF-8·bounded depth·recursive duplicate-key 검사를 semantic conversion 전에 통과해야
하며 schema/exit/health timing 등 보안 관련 scalar는 exact JSON type을 요구한다. 이 증거와
최신 actual hosted artifact·attestation은 hosted 하위 게이트를 닫지만 production registry 및
production-equivalent distributed deployment 증거를 대체하지 않는다.
Runtime archive와 exact evidence summary는 전체 multi-pass 검사 동안 read lease를 유지하고
성공 직전 length/SHA-256을 다시 검증해 동시 교체를 차단하거나 탐지한다.
Hosted evidence schema 3은 pinned builder에서 runtime assembly 전에 추출한 bounded CA bundle
SHA-256을 포함하며 final ordered layer의 CA payload digest가 이 값과 정확히 일치해야 한다.

과거 live 차등 재실행은 configured data_dir startup에 필요한 bounded readiness 기본값을
45초에서 이미 허용된 120초로 보정한 뒤 automated runner 13/13·58 requests가 PASS했다.
당시 pending이던 DIFF-009/015/016은 각각 exact operation boundary, distinct authenticated
identity, reference cancellation instrumentation으로 해소됐다. 현재 matrix는 16개 runner·70개
request 계약이며 source 변경 뒤 전체 live 재실행은 아직 release evidence로 다시 고정해야 한다.

최신 보안 재실행에서 automated case 42/42는 PASS했다. 표의 과거 자동 case 수보다 이
체크포인트가 우선하며, pending 3건과 production-equivalent distributed control 및 외부 semantic
audit가 없어 보안 게이트 자체는
계속 HOLD다. 기존 장기 run은 reference WMS 단발 오류 1건 때문에 실패 증거로 격리했고,
zero-state retry도 같은 초기 단발 오류로 격리했다. WMS 단독 100/100과 네 서비스 600초
qualification 1,180 pair·오류 0 뒤 세 번째 run도 1,440초에 reference WMS 오류 1건으로
격리했다. 첫 revision 3 run은 monitoring shell 수명 결합 때문에 540초·1,012 zero-error pair에서
incomplete로 격리했고, detached lifecycle rehearsal 10초·21 pair·오류 0을 통과했다. 같은 launcher의
새 zero-state run 최신 확인은 120초·196 request pair, candidate start 1, 양쪽 오류 0과 readiness
유지다. 이는 final summary가 아니다.

진행 중인 장기 관측과 기준 서버에 추가 부하를 겹치지 않도록 live differential은 일시
중지했다. 그 사이 sanitized fixture가 드러낸 GeoServer WFS `abstrct` 설정 alias를 bounded
import에 연결하고 상충하는 canonical/legacy 이중 값은 거부했다. fresh live Capabilities
검증은 24시간 run 종료 뒤 실행하므로 이 수정만으로 차등 또는 release gate를 PASS 처리하지
않는다.

최종 release evidence 입력은 schema 3으로 올렸고 hosted build attestation, controlled
measurement environment, distributed run manifest의 SHA-256 identity와 2개 이상 independent
node가 없으면 metrics 판정 전에 거부한다. latest hosted two-node artifact와 signed aggregate는 이
하위 계약을 충족했지만 controlled production measurement, production-equivalent distributed control과
complete component bundle이 없으므로 OCI 운영·분산 운영 및 clean final acceptance는 계속 HOLD다.

detached worker는 10초 lifecycle rehearsal을 통과했지만 managed sandbox가 장기 descendant를
300초·504 zero-error pair에서 외부 정리했다. 따라서 이 checkpoint도 incomplete이고, sandbox
내 최종 run은 종료하지 않는 yielded execution cell에 attached 상태로 유지해야 한다. schema 3
acceptance binding은 hosted/measurement/distributed manifest의 source·image·digest와 2개 이상
unique node를 기계적으로 교차 검증한다. actual hosted signed two-node manifest는 확보됐지만 production
measurement와 전체 component evidence가 없으므로 release HOLD는 유지된다.

final schema 1 bundle evaluator는 core required component 9개를 내장하고 schema 3
performance/endurance/fault evidence를 다시 계산한다. component/release FAIL은 불완전 증거보다
우선하고 누락·HOLD는 PASS로 승격되지 않는다. attached cell의 최신 endurance checkpoint는
540초·900 pair, candidate start 1, 양쪽 오류 0과 readiness 유지지만 final summary가 아니며,
실제 signed component evidence가 없으므로 전체 판정은 계속 HOLD다.

각 component는 이제 signature-result digest뿐 아니라 bounded verifier ID와 verifier binary,
verification policy, trust root의 SHA-256 identity도 제공해야 한다. URL-form ID와 malformed digest는
최종 bundle 평가 전에 거부한다. 이는 provenance 구조 검증이며 실제 서명 검증 결과를 대신하지 않는다.

cell 296은 780.5초에 reference error-kind가 다음 성공 반복으로 남는 계측 상태 누수 때문에 종료됐다.
마지막 원자 checkpoint 660초·1,108 pair는 양쪽 오류 0이지만 incomplete라 인수 증거가 아니다.
반복별 상태 초기화 뒤 단일 transport 오류→정상 복구 회귀와 정상 10초·26 pair smoke가 통과했고,
수정본의 새 86,400초 zero-state run을 attached cell 343에서 시작했고 첫 원자 checkpoint는
60초·105 pair, workload 합계 일치, 양쪽 total/classified 오류 0, failure streak 0,
candidate start 1과 readiness 유지를 기록했다. final summary와 전체 cardinality 불변식이
확인될 때까지 내구 게이트는 HOLD다.

cell 343은 780초·1,370 pair에서 WMS reference media 오류 1건과 candidate 오류 0을 기록해
즉시 인수 범위에서 제외하고 격리했다. revision 4는 latest status/base-media/body SHA-256만
비민감 fingerprint로 남기고 기본 양쪽 error budget 0을 첫 오류에서 fail-fast한다. 정상·단일 오류
복구·3연속 outage·default first-error 계측과 실제 reference 10초·22 pair smoke가 PASS했다.
새 86,400초 zero-state run은 attached cell 414에서 시작했고 첫 원자 checkpoint는 61초·88 pair,
workload 합계 일치, 양쪽 total/classified 오류 0, failure streak 0, candidate start 1과 readiness
유지다. final summary 전에는 HOLD다.

cell 414는 세션 경계에서 더 이상 유지되지 않았고 마지막 원자 checkpoint는 revision 4,
182초·264 pair, four workload 각 66 pair, candidate start 1, 양쪽 오류 0과 readiness 유지였지만
`completed=false`다. 중단 증거로 격리하고 잔여 소유 프로세스 0과 임시 cache 정리를 확인했다.
86,400초 completed summary가 새로 생성될 때까지 내구 게이트는 계속 HOLD다.

이전 final acceptance schema 2는 모든 declared SBOM/provenance/node/component/signature/verifier/policy/
trust-root digest를 immutable root 아래 실제 bounded regular-file byte와 다시 결합한다. 경로와 digest는
결과에 출력하지 않으며 signature trust와 infrastructure independence는 별도 실제 증거가 필요하다.

final acceptance schema 3은 schema 2를 거부하고 각 component의 detached signature bytes까지 필수
artifact로 포함한다. 최대 1 MiB structured signature-result를 같은 open handle에서 hash·parse하며
`verified=true`, decision/ID, source/image, evidence/signature, verifier binary/policy/trust-root가 exact일
때만 수용한다. 이 gate의 local 회귀와 전체 workspace 품질 검증은 PASS지만 실제 독립 verifier가 만든
signed component artifact가 없으므로 provenance/signing과 clean final acceptance는 계속 HOLD다.

schema 3은 embedded release policy도 별도 artifact digest와 exact 구조로 결합한다. 따라서 동일한
policy revision 이름 아래 SLO threshold나 required fault scenario를 완화할 수 없다. local 전체 품질
게이트는 PASS지만 승인된 실제 policy bytes와 signature-result 집합이 없으므로 release 판정은 HOLD다.

raw performance/endurance/fault `ReleaseEvidence`도 최대 128 MiB의 별도 artifact digest와 evaluator
입력의 exact 구조로 결합한다. provenance manifest를 재사용한 latency·resource·fault sample 교체는
거부된다. revision 4의 uninterrupted 24시간 completed artifact가 없으므로 내구 게이트는 계속 HOLD다.

hosted/measurement/distributed/node 공통 binding도 별도 artifact digest와 exact 구조로 고정된다.
각 component signature-result는 common binding, release policy, raw evidence digest를 모두 반복하므로
서로 다른 build/node/policy/run의 결과를 splice할 수 없다. actual signed binding은 없어 계속 HOLD다.

final bundle 입력은 stable non-symlink regular file과 192 MiB ceiling을 강제하고, report output은 기존
파일을 거부한 새 경로에만 create-new·complete-write·durability-sync한다. 이 local 안전성 게이트는
PASS지만 actual bundle 및 component evidence 부재로 clean final acceptance는 HOLD다.

artifact root는 canonical path로 고정되며 모든 artifact/output segment는 portable ASCII allowlist,
255-byte ceiling, Windows device-name·alternate-stream 거부를 통과해야 한다. 경로 검증 회귀와 전체
workspace gate는 PASS지만 actual external evidence archive가 없어 release 판정은 HOLD다.

모든 logical binding의 portable lowercase/separator-normalized path identity도 전역 unique해야 한다.
case-sensitive host에서 만든 alias가 Windows에서 동일 파일로 collapse되는 증거 패키지는 거부된다.
local 회귀와 전체 workspace gate는 PASS지만 actual archive 부재로 release 판정은 HOLD다.

canonical artifact root를 4,096 entry·32-depth로 bounded inventory하고 declared regular-file path 집합과
exact 비교한다. symlink, special entry, invalid alias와 unbound extra file은 모두 invalid다. local gate는
PASS지만 actual external archive가 없어 release 판정은 HOLD다.

final inventory는 모든 파일을 두 번째 streaming SHA-256 pass로 재검증해 첫 검사 뒤의 byte mutation도
path→digest exact map 차이로 거부한다. local 회귀와 전체 workspace gate는 PASS지만 actual immutable
external archive가 없어 release 판정은 HOLD다.

민감한 URL, 경로, 연결 문자열, 토큰과 자격증명은 readiness 및 인수 산출물에 기록하지
않는다. 최종 `FINAL_ACCEPTANCE_REPORT.md`는 blocker/high가 모두 해소된 clean 인수 실행
후에만 생성한다.
Final acceptance now also requires the artifact-root directory identities to exactly equal the
declared file parent prefixes. Empty/unreferenced directories and portable file/directory aliases
are rejected. This local archive hardening does not supply the missing immutable external evidence,
so final acceptance remains HOLD.

The final acceptance CLI persists an optional report only for an aggregate PASS. HOLD and FAIL
remain diagnostic stdout plus nonzero exit statuses and cannot leave a report file that could be
mistaken for completed acceptance. Missing external evidence still keeps the release on HOLD.

Rust release commit `97c336c7ebfa` is published on the feature branch and draft PR #1 targets
`main`. The push CI passed its test, network-isolated build, and supply-chain jobs. A branch manual
dispatch reached the signature steps but was correctly rejected by the policy that permits manual
Sigstore signing only on `main`; this is not counted as signed release evidence. The PR CI passed
test, network-isolated build, and supply-chain. An explicitly authorized merge and exactly one
`main` manual dispatch are still required. The
86,400-second endurance gate remains manual/HOLD and is not started automatically.

PR #1 is now merged on exact `main` revision `be29512fe7d0`. Both automatic and single manual
workflows passed. Independent local verification of the downloaded artifact set passed for the
restricted OCI archive, network-isolated build, three hosted fuzz targets, six Cosign subject
manifests, two signed component reports, exact source/image binding, two distributed node
signatures, and byte-identical local aggregate reconstruction. These results close the hosted
build/OCI precursor, hosted fuzz, signed license/hosted-build, and hosted two-node precursor gaps.
Release readiness remains HOLD for production distributed controls and automatic rollback,
external native/unsafe-FFI audit, seven remaining signed components, the manual 86,400-second
qualification, and the complete immutable final bundle.

The 2026-08-22 resume preflight found no active GitHub Actions run and no running revision 4
candidate. The scheduled task remains idle with no future automatic trigger, while all required
environment names, path access, the configured reference service, and PostGIS pass non-secret
availability checks. Existing exact-main hosted evidence is therefore retained without duplication,
and revision 4 remains operator-manual. Production distributed/automatic rollback observations and
the independent native/unsafe-FFI semantic audit are still absent, so the seven dependent component
reports, immutable final bundle, and final acceptance remain HOLD.

The source now includes a dedicated fail-closed `native-ffi-audit-gate`. It binds an approved
external review to the exact source, image, lockfile and unsafe/FFI inventory; pins the approved
auditor identity and trust root; requires a verified signature/verifier identity and four fixed
semantic scopes; rejects builder self-review, failed signature verification and unresolved
high/critical findings; and persists only PASS. Its checked-in operator template deterministically returns HOLD, so it cannot close
`FFI-001` without a real independently signed audit. Focused tests, the full workspace quality gate,
security automated 47/47, and regenerated inventory pass. This source change also means the prior
exact-main hosted artifacts do not bind the new worktree; a new immutable revision and hosted
evidence are required. `FFI-001`, `DIST-001`, manual endurance, dependent components, and final
acceptance remain HOLD.

Draft PR #2 carries final branch revision `fe3944c3f9c0`. Its pull-request workflow passed test,
network-isolated/restricted OCI build, supply-chain, and the 47-case automated security matrix. The
automatically duplicated push-event workflow was cancelled after the pull-request run was retained,
and no Actions run remains active. This is validated branch evidence, not signed `main` release
evidence. Ready/merge and the subsequent single `main` manual signing run require explicit approval.

The initially cancelled duplicate push run left failed check conclusions on the PR. Its failed jobs
were rerun exactly once and all passed, restoring PR #2 to `CLEAN` and mergeable with zero active
Actions runs. The PR remains draft and no merge or manual signing dispatch has occurred.

### PR #2 exact-main hosted evidence result (2026-08-22)

PR #2 was explicitly moved to Ready and merged normally as exact `main` revision `71cf297f631f`.
The automatic push workflow passed, and a pre-dispatch cardinality check proved that no manual run
already existed for the merge revision. The manual signing workflow was then dispatched exactly once;
all nine jobs passed. Twelve artifact directories with 64 files were downloaded to a fresh isolated
root and independently verified: network-isolated build evidence, the 18-entry/five-layer restricted
OCI archive, three fuzz targets, six Cosign subject manifests with 35 exact byte bindings, two
fixed-policy signed component reports, and byte-identical two-node aggregate reconstruction.

The security matrix result is 47 automated PASS, one external PASS (`FUZZ-002`), and two pending
external cases (`DIST-001`, `FFI-001`), yielding HOLD. Production distributed/automatic rollback,
the independent native/unsafe-FFI audit, manual endurance, remaining signed components, immutable
bundle assembly, and final acceptance remain unproven. Heavy hosted coverage/fuzz/distributed/signing
jobs are release-only manual gates; this exact-main workflow must not be repeated.

### DIST-001 schema-2 intake result (2026-08-22)

The production distributed gate previously conflated an unperformed fault/rollback observation with
an observed regression. Schema 2 now represents unobserved identity and shared-state controls,
uninjected node/partition failures, and untriggered rollback without inventing successful results.
These states yield HOLD and cannot persist a report. Once exercised, bypasses, failed recovery,
violated readiness/state, manual rollback, wrong restored image, and ceiling breaches remain FAIL.

The checked-in operator template contains only safe placeholder bindings and zero observations; it
deterministically exits 3/HOLD and creates no report. The new `DIST-004` automated regression passes,
bringing the current-worktree automated security count to 48. Since the source changed after the
exact-main hosted run, current-worktree external PASS is 0 and pending is 3 (`FUZZ-002`, `DIST-001`,
`FFI-001`). Do not rerun paid hosted release jobs until actual DIST/FFI inputs and the intended release
source are ready. Overall release readiness remains HOLD.

The schema-2 implementation is fixed in clean local commit `d248f8679940` on
`codex/dist001-hold-template`. It has not been pushed and has triggered no additional GitHub Actions
usage. The prior exact-main artifact set remains valid historical evidence only for its own source.

### Cost-bounded hosted CI result (2026-08-22)

The hosted workflow now limits automatic pull-request and `main`-push execution to the bounded fast
Rust/OGC test job and cancels only obsolete work for the same pull request. Read-only dependency
audit and unsigned fuzz remain weekly controls without OIDC permission. SBOM generation,
network-isolated OCI, OIDC signatures, signed components, signed fuzz and hosted distributed-node
evidence remain explicit exact-main release dispatch jobs.
The scheduling policy is enforced by a mutation-tested `SUPPLY-012` case and ADR 0401; pinned
actionlint syntax validation and existing container-source, binary-provenance, hosted-build,
distributed and fuzz policy tests all pass.

The current worktree passes fmt, all-target/all-feature Clippy, workspace all-feature unit/doc tests
and 49 automated security cases. No source was pushed and no Actions run was triggered for this
change. The prior observed automatic run used about 38 rounded Linux runner minutes while its fast
test job used about 10; that comparison is an estimate for the new policy until a normal future PR
confirms it. Cost isolation is not release evidence and does not close `FUZZ-002`, `DIST-001`,
`FFI-001`, manual revision 4, remaining signed components, immutable bundle, or final acceptance.
Overall readiness remains HOLD.

### Current-source live differential result (2026-08-22)

The required environment names, path permissions, target/source version identity, configured
reference service and PostGIS were revalidated without disclosing configured values. The scheduled
revision 4 task is idle with no future run, related processes are zero, and active GitHub Actions
runs are zero.

Exact local revision `4e9aee6535ec` passed reference-backed PostGIS parity for the configured
feature type, six distinct reader/administrator authorization cases, and four backend cancellation
requests with actual lock-wait, disconnect cancellation and follow-up recovery on both reference and
candidate. The complete current-source matrix passed 17 automated live runners and 72 requests with
zero pending cases.

This closes only the current-source live differential dependency. No paid hosted workflow was
started, and the local-only revision has no exact-source hosted artifact or attestation. Production
`DIST-001`, independently signed `FFI-001`, operator-manual revision 4, the remaining signed
components, immutable final bundle and final acceptance remain HOLD.

### Current-source local restricted OCI result (2026-08-22)

Exact local revision `4e9aee6535ec` completed a fresh locked/offline release build in a pinned,
network-isolated builder with read-only source. The runtime-only image passed actual non-root,
read-only-root, network-none, capability-drop, no-new-privileges, bounded temporary storage, health
and graceful termination checks. The verifier explicitly classified the result as
`LOCAL_OCI_RELEASE_EVIDENCE=false`.

This strengthens local readiness without changing the release decision. An authorized exact-main
hosted build, retained OCI artifact and attestation must independently reproduce the result before
the hosted OCI/provenance gates can pass. No GitHub Actions run was started for this diagnostic.

### Exact-main release-dispatch preflight (2026-08-22)

The clean local candidate is five commits and 56 files ahead of local `main`, behind by zero. The
candidate branch is not present remotely and no Actions or manual release run is bound to this exact
source. Therefore historical hosted evidence cannot be reused and a valid paid release run cannot be
started until the candidate is promoted through an authorized PR and exact-main merge.

No production-distributed PASS report or independently signed native/FFI audit PASS report is
available. Three historical endurance-shaped summaries parse as completed zero-error smoke evidence,
but none reaches the required 86,400-second duration, so the release-eligible endurance count is zero.

Under ADR 0401 a feature-branch push does not start Actions, while the PR fast gate and final manual
release run consume hosted minutes. Preserve the local candidate and require explicit authorization
before the remote push/PR/release sequence. Overall readiness remains HOLD.

### PR 3 bounded fast-gate result (2026-08-22)

The two net-new commits were rebased onto current remote `main` without changing the previously
verified source tree. Exact candidate revision `794cdc1cce0a` was pushed and ready PR 3 was opened
against `main`. The feature push triggered zero workflows.

Exactly one pull-request workflow is bound to the source. Its bounded `test` job passed fmt,
all-target/all-feature Clippy, workspace unit/doc tests and the internal OGC profile gate. Eight
release-only jobs were skipped, including supply-chain, network-isolated OCI, fuzz, component and
distributed evidence jobs. No workflow remains active.

PR 3 is open, non-draft and clean. It has not been merged and no manual release workflow was
dispatched. Consequently this is a hosted fast-gate PASS, not hosted OCI/attestation or final release
evidence. Overall readiness remains HOLD.

### PR 3 exact-main merge fast-gate result (2026-08-22)

With explicit authorization, PR 3 was merged with a normal merge commit as exact-main revision
`e2b12baf63a3`. The source branch was preserved. The merge created exactly one automatic `push`
workflow for the revision.

Only the bounded `test` job executed and succeeded; all eight release-only jobs were skipped. No
workflow remains active and exact-main manual-dispatch cardinality is zero. The manual release
workflow was not invoked.

This proves the exact-main fast gate only. Hosted OCI archive/attestation, signed fuzz/component and
two-node release artifacts still require the separately authorized single manual release workflow.
Overall readiness remains HOLD.

The cost-policy increment is preserved in clean local commit `4e9aee6535ec` on
`codex/dist001-hold-template`. It has not been pushed and has triggered no workflow.

A post-commit read-only evidence scan found no production-distributed PASS report, independent
native/FFI audit PASS report, or revision 4 final summary. Those external/manual gates therefore
remain unproven; no run was synthesized, resumed, or automatically restarted.

### PR 3 exact-main manual release result (2026-08-22)

The separately approved manual release run `32545776531` executed exactly once for exact-main
`e2b12baf63a3`; all nine release jobs succeeded and no workflow remains active. The 12 retained
artifacts containing 64 files were downloaded once to an isolated verification root.

Independent verification passed for six Cosign subject manifests, two signed component reports,
37 byte-bound signed subjects, the network-isolated build, restricted OCI archive, three fuzz
targets, two hosted nodes, and the aggregate. Hosted-build's six files and distributed evidence's
two files reproduced byte-for-byte. The license-review source ZIP used platform-dependent archive
bytes, but all 570 entry names, lengths, and content digests reproduced exactly; its three JSON
artifacts reproduced byte-for-byte.

The exact-main LF security matrix reports 49 automated PASS cases, one external PASS (`FUZZ-002`),
and two external pending cases (`DIST-001`, `FFI-001`). Production distributed/automatic rollback,
the independent native/unsafe-FFI semantic audit, seven remaining signed components, operator-manual
revision 4, and the immutable final bundle remain absent. Overall release readiness therefore remains
HOLD. The manual workflow was not repeated and revision 4 was not started.

### OCI runtime signed-detail readiness (2026-08-22)

The six fixed OCI component artifacts now materialize every accepted typed runtime policy and
observation, including immutable/non-root/read-only/network hardening, mount integrity and restart,
health and termination controls, and their cardinality/duration limits. The producer compares the
complete projection to the gate input before publication; omission and exact-binding self-tests pass.

No production-equivalent OCI typed PASS input or new component signature was created. This closes an
evidence-contract defect only; OCI release evidence and overall readiness remain HOLD. GitHub Actions
and revision 4 were not started.

### OGC conformance signed-detail readiness (2026-08-22)

The five service artifacts now materialize every mapped internal matrix case record and complete
external CITE manifest record, including service/version/operation/test and report path/suite
identity. The producer compares all nested records to the immutable accepted matrix and manifest
before publication; omission and exact-binding self-tests pass.

No actual external CITE report or OGC component signature was created. This closes the component
contract defect only; OGC release evidence and overall readiness remain HOLD. GitHub Actions and
revision 4 were not started.

### Differential signed-detail readiness (2026-08-22)

The five differential artifacts now materialize complete sorted matrix contracts and per-case
request observations, the exact DIFF-016 cancellation contract and observation, and complete
known-difference policy records. The producer compares all nested projections to the immutable
accepted documents and execution before publication; omission and exact-binding self-tests pass.

No new live qualification or differential component signature was run. This closes the component
contract defect only; differential release evidence and overall readiness remain HOLD. GitHub Actions
and revision 4 were not started.

### Security signed-detail readiness (2026-08-22)

The five security artifacts now materialize the complete attack matrix and supply-chain subset, both
hosted fuzz file inventories, and complete strict-validated distributed and native/FFI reports. The
producer compares all nested projections to immutable accepted inputs before publication; omission
and exact-binding self-tests pass.

No combined production security component or signature was created. This closes the component
contract defect only; security release evidence and overall readiness remain HOLD. GitHub Actions and
revision 4 were not started.

### Hosted-build signed-detail readiness (2026-08-22)

The hosted-build component now materializes the complete accepted network build document and full
28-subject SBOM manifest and compares both to the immutable strict inputs before publication. The
writer self-test now also creates the actual four-check component PASS report and sends it through
the independent signature-input verifier. The production workflow retains its separate gate and
signer steps. The license-review component already retains dependency records and corresponding-source bytes.

The previous exact-main workflow was not repeated and does not bind this dirty worktree. This closes
the local component-contract defect only; current-source hosted evidence and overall readiness remain
HOLD. Revision 4 was not started.

### Authenticated environment preflight readiness (2026-08-22)

The shared non-disclosing checker now requires all six core settings plus the four authenticated
reader/administrator settings and reports only variable-name presence and two distinct-identity
booleans. The static disclosure policy runs in Phase 0 even when external connectivity is skipped.
The current environment passes all ten names, both identity separations, paths, reference HTTP, and
PostGIS checks. This improves preflight evidence but does not replace any live or signed release gate.

### Current-source environment-bound differential component (2026-08-23)

Exact local revision `5679ebb0a274` binds differential evidence to an observed, non-disclosing
environment manifest instead of accepting caller-supplied opaque environment digests. The manifest
contains four authenticated reference service probes, two configured PostGIS fixture probes and four
runner/toolchain observations. It persists only aggregate digests and counts; both secret and endpoint
materialization flags are false.

One successful Windows-host zero-state execution produced all five required differential artifacts.
Independent inspection confirms report decision `pass`, exact artifact digest and source/image/binary
bindings, 17 core cases and 76 requests, one exact PostGIS feature type, four cancellation requests,
and zero pending known differences. Both environment-bearing artifacts contain the exact accepted
manifest. Exact configured-sensitive-value matches and endpoint literal patterns are zero, and no
candidate process or staging directory remains. Earlier attempts with a Linux ELF candidate created no
component output and are not counted as successful evidence.

The exact source also passes a pinned network-isolated/read-only-source OCI build and restricted local
runtime, but that result is explicitly release-ineligible. The differential component is likewise
local and unsigned. Official external CITE, production `DIST-001`, independently signed `FFI-001`,
production OCI/rollout/migration observations, operator-manual revision 4, the remaining signed
components and immutable final bundle remain required. Overall release readiness remains HOLD; no
GitHub workflow or revision 4 endurance run was started.

### Host-compatible current-source differential rebinding (2026-08-23)

Local revision `73482fec755a` closes the differential candidate host-format intake defect. Windows
now requires DOS and complete PE signatures with a bounded in-file header offset; Linux requires ELF
magic. The check runs after exact regular-file/digest intake and before any live environment setup.
The positive current-host and negative foreign-format self-tests pass, and `SUPPLY-045` preserves the
contract and ordering. The complete automated security matrix is 82/82 PASS with three external
inputs pending, so its aggregate remains HOLD.

Because the source changed, prior local evidence was not reused as current evidence. One new clean
current-source OCI run passes network-isolated/read-only-source build, non-root, read-only-root,
network-none, capability-drop, no-new-privileges, health and graceful termination with zero owned
containers after cleanup. It is explicitly release-ineligible.

One new environment observation binds four reference probes, two PostGIS fixture probes and four
runner/toolchain probes without materializing secrets or endpoints. The exact-source Windows-host
component writer then passes. Independent inspection confirms seven files, all five fixed checks,
17 cases and 76 requests, one exact PostGIS feature type, four cancellation requests, zero pending
known differences, exact artifact/source/image/binary/input/environment bindings, zero configured
sensitive matches, zero endpoint literals and zero remaining candidate processes or staging paths.

The component remains local and unsigned. Official CITE, production `DIST-001`, independently
signed `FFI-001`, production OCI/rollout/migration/rollback observations, operator-manual revision 4,
remaining signed components and the immutable final bundle are still required. Overall readiness is
HOLD; no GitHub workflow or revision 4 endurance run was started.

### Exact-main release evidence and official WMS 1.3 progress (2026-08-23)

- The separately authorized exact-main manual run `32618267144` executed exactly once for `78bf98e8f568cccff738ad8efd4960e1f60dd9c4`; all ten jobs and twelve retained artifacts succeeded. Independent isolated verification passed pinned official Cosign 3.0.6, all repository network/runtime/fuzz/distributed/aggregate verifiers, six signed manifests with 37 subjects, two signed component reports, two byte-identical component replays, and 28 CycloneDX documents. Do not dispatch this exact-main workflow again.
- This closes hosted artifact/signature verification for that exact source only. It does not satisfy production `DIST-001`, independent `FFI-001`, operator-manual revision 4, production rollout/recovery observations, every dependent signed component, or the final immutable bundle.
- The latest official WMS 1.3 candidate report has 338 total assertions: 280 passed, 42 failed, and 16 inherited failures. The prior candidate was 239 passed and 83 failed. Preserve the latest report as diagnostic evidence only; `CITE-001-WMS13` remains HOLD until the official suite has zero leaf failures.
- Real data_dir Shapefile, PostGIS styled-vector, and raster GetMap integration now passes after bounded topology-preserving simplification fallback and the core CITE CRS/style/KVP corrections. The subsequent EPSG:4326 capabilities-axis and transparent BLANK fixes pass focused tests but still require a fresh official run and the full workspace gate.
- Revision 4 remains operator-manual and was not started, resumed, or duplicated.
- The complete fmt, workspace all-target/all-feature Clippy with warnings denied, workspace all-feature unit, and documentation test gates now pass. A fresh official CITE run is still required.
- A fresh official WMS 1.3 run improved to 285 passed, 38 failed, and 15 inherited failures out of 338. The advertised EPSG:4326 extent, inherited/each CRS, and transparent BLANK failures are closed. The remaining 38 leaf failures keep `CITE-001-WMS13` and overall readiness on HOLD.

### Official WMS 1.3 zero-error checkpoint (2026-08-23)

- The WMS fixes now include bounded capability-negotiated local raster sampling, ordered mixed local vector/raster feature information, structurally safe legacy-geometry rendering, exact legend dimensions, heterogeneous group legend composition, and the common mark set. Real data_dir tiger-ny map/feature-info, raster feature-info and five exact 20x20 legend scenarios pass.
- Runs r12 and r13 are retained as preflight-only diagnostics because the execution environment rejected the candidate binary form before the suite started. Isolated regular-binary run r14 reached 319/338. The subsequent isolated r15 report is the current authoritative local-source WMS 1.3 diagnostic: 338 total, 338 passed, zero leaf failures and zero inherited failures.
- Focused regressions, real data_dir integration, formatting, workspace all-target/all-feature Clippy with warnings denied, workspace all-feature unit tests and documentation tests pass for the r15 source.
- `CITE-001-WMS13` is locally verified for this candidate, but overall OGC release readiness remains HOLD. WMS 1.1.1, WFS 1.0.0/1.1.0/2.0.0, WMTS 1.0.0 and WCS 1.0.0 still require zero-error official reports bound to the same immutable candidate, followed by verified runner and signed component evidence. Revision 4 remains operator-manual and was not started.

### Official WMS 1.1 zero-error and WFS 1.0 fixture HOLD (2026-08-23)

- Isolated official WMS 1.1.1 r4 passes 128/128 with zero leaf or inherited failures. Together with WMS 1.3 r15 at 338/338, both WMS protocol versions now have local-source zero-error diagnostic reports.
- Official WFS 1.0 release-profile r4 passes 14/149 aggregate assertions. Its leaf results are GetCapabilities 8/8 and DescribeFeatureType legacy error handling 3/3; the latter proves the WFS 1.0 OGC service-exception envelope and unsupported/unknown-type semantics added after r3.
- `CITE-002-WFS10` remains HOLD with 130 leaf and 5 inherited failures. The remaining DescribeFeatureType 5 and GetFeature/filter 125 leaf assertions require the absent standard `cdf`/`cgf` CITE deployment fixture. Unit coverage proves the legacy unknown-outputFormat GML fallback independently, but it cannot replace the official fixture-backed result/schema/filter assertions.
- Overall OGC readiness remains HOLD until a fresh exact fixture deployment produces WFS 1.0 zero-error evidence and WFS 1.1, WFS 2.0, WMTS 1.0 and WCS 1.0 also pass on one immutable candidate. No new hosted workflow or revision 4 endurance run was started.

### Official WFS 1.1 zero-error checkpoint (2026-08-23)

- Fresh isolated official runs advanced from 81/96 to 84/97, 91/99 and 93/99 while preserving every failed report. The fixes distinguish mandatory KVP parameters from XML schema defaults, prevent schema self-import, use authoritative GML schema locations, implement the WFS 1.1 media type and singular namespace grammar, accept bounded passive `featureVersion=ALL`, and canonicalize request-bound filter property QNames before datastore execution.
- The final two failures were caused by the legacy suite's case-sensitive lookup of the case-insensitive HTTP `Content-Type` field name. HTTP/1 title-case emission now preserves that legacy interoperability and is covered by a raw-socket/graceful-shutdown regression.
- The fresh r5 report is 99/99 PASS with zero leaf and zero inherited failures. It is a local-source diagnostic (`release_eligible=false`), not a signed immutable release component.
- Overall readiness remains HOLD for WFS 1.0 fixture-backed zero-error, WFS 2.0, WMTS, same-candidate signed OGC evidence, production external gates, operator-manual revision 4, and the final immutable bundle. No GitHub workflow or revision 4 run was started.
### Exact-main immutable OCI seven-suite evidence (2026-08-25)

- Exact-main hosted runtime qualification now has one fresh zero-state `r3` PASS against the retained
  immutable archive: all seven official CITE suite contracts meet their fixed cardinalities with zero
  direct failure, inherited failure, not-tested result or warning. The container was non-root,
  read-only, capability-free, no-new-privileges, bounded-tmpfs, read-only-data and loopback-only, and
  its OCI manifest descriptor was rechecked after every suite.
- The output binds Candidate source `dbf5170`, runner source `1fa2eb3`, hosted image config, runtime
  manifest descriptor and archive digest without materializing endpoint or credential values. The
  independent audit found 29 regular files, zero links, zero staging remnants, zero configured-secret
  hits and zero credentialed URIs; owned containers, active Actions and revision-4 workers returned to
  zero.
- This closes the local immutable-image execution prerequisite, not the release gate. The report set
  is deliberately unsigned and `release_eligible=false`. OGC runner signature/component assembly,
  production distributed and rollout observations, independent native/FFI audit, manual 86,400-second
  endurance, remaining signed components and final immutable bundle keep overall readiness `HOLD`.
### OGC runner signing request prepared (2026-08-25)

- The immutable seven-suite output is now converted into one deterministic signing request containing
  exact runner statement bytes and all seven rehashed raw reports. Supply-chain case `SUPPLY-055`
  verifies create-new, path containment, no fabricated verification state and no release promotion;
  the full automated security matrix is 92/92 with three real external cases pending.
- This is a handoff artifact, not a signature. OGC release readiness remains HOLD until an approved
  independent runner signs those exact bytes, a distinct verifier validates the detached signature
  under the fixed trust root, schema-3 intake passes and the resulting five-check component report is
  itself signed and independently verified.

### Direct runner-signature verification boundary (2026-08-25)

- Release-mode OGC intake now cryptographically verifies the exact statement instead of accepting a
  `verified` label. It pins Cosign 3.0.6, its executable digest, the trusted-root digest and hashed
  certificate identity/issuer policy, and rechecks all input snapshots after `verify-blob`.
- The external intake, combined conformance matrix and component assembler require the same explicit
  verifier, policy and trusted-root inputs. Automated security coverage is 93/93 and internal OGC is
  10/10; external OGC remains HOLD because no approved independent runner signature exists yet.
- The signing request remains non-release evidence. No GitHub workflow, source push or revision-4
  endurance execution was performed for this checkpoint.

### Create-new schema-3 OGC finalization readiness (2026-08-25)

- The post-signature path is now deterministic and fail closed. It accepts only the exact preserved
  awaiting-signature request, direct Cosign verification, seven rehashed reports and approved policy
  inputs; it runs strict schema-3 intake before atomically publishing a new directory. Unsigned input
  produces no output.
- Runbook closure is 37/37, internal OGC is 10/10 and automated security is 94/94. The checked-in
  inventory remains 221 features with no unanalyzed or unclassified core entry.
- This is readiness code, not external evidence. The independent runner signature, signed five-check
  OGC component, production DIST-001 and FFI-001 observations, remaining components, manual revision
  4 and immutable final acceptance bundle keep the release `HOLD`. No workflow or endurance run was
  started. The returned signature-bundle count is zero, and the missing signature-only environment
  names are `TASTEGEO_OGC_CITE_CERTIFICATE_IDENTITY` and `TASTEGEO_OGC_CITE_OIDC_ISSUER`.

### Redacted OGC verification-policy preparation (2026-08-25)

- The operator can now generate the strict policy without manually handling identity hashes. The
  preparer pins Cosign 3.0.6 and approved trust-root bytes and writes only verifier, trust-root,
  certificate-identity and issuer SHA-256 bindings into a create-new directory.
- Redaction/overwrite self-tests, runbook closure 38/38 and automated security 95/95 pass. No actual
  policy was generated because the two signature-only environment names and approved trust-root input
  are absent. This code readiness does not change the OGC or aggregate `HOLD` decision.

### External-input impasse audit (2026-08-25)

- Three consecutive read-only audits find the same state: no returned runner signature bundle, no
  runner verification result, no production DIST-001 or independent FFI-001 PASS report, no qualified
  completed 86,400-second summary and no final-bundle READY artifact. No related job, process,
  container or Action is currently running.
- All safe local transitions for these inputs are already implemented and regression-tested. Creating
  synthetic evidence or repeating unchanged tests cannot promote readiness. Release status remains
  `HOLD`; work resumes when approved signer/trust inputs, production observations, explicit hosted
  authority or the operator-manual endurance result becomes available.

### Native Windows exact-source readiness (2026-08-28)

- The first release profile is `native-windows-v1`; OCI and Kubernetes production deployment controls
  are preserved as `DEFERRED`, not FAIL and not PASS. Windows remains `verification-required`, while
  Linux x86_64 and both macOS targets remain preview pending actual-host evidence.
- Exact local source `db2649eb6419` has a verified nine-file Windows package with 385 dependency
  records, complete Rust quality PASS, automated security 90 PASS/three external pending, unsafe/FFI
  inventory PASS, dependency policy PASS and exact package PE import allowlist PASS for 21 imports.
- Current-source direct runtime, local shadow/canary/rollback and migration/backup/restore/application
  rollback all pass, but are correctly release-ineligible. Actual Windows Service lifecycle/ACL,
  traffic-controller automatic rollback, approved storage policy and independently observed RTO/RPO
  remain required.
- OGC qualification is HOLD at an environment prerequisite. The same preserved data directory and
  current runner produce WMS 1.1 `59/59` for both the historical and current binaries, while the fixed
  release profile requires `88/88`. The missing applicability comes from the disposable authoritative
  `cdf`/`cgf` PostGIS fixture, not a current-source code regression. The destructive fixture SQL was
  not applied to shared PostGIS and no isolated Docker fixture was started.
- The exact native package passes the full differential matrix at 17 cases and 76 requests. Its
  reference-backed PostGIS result has exact status/media/cardinality parity, and both sides pass
  disconnect cancellation plus follow-up recovery. Release promotion remains HOLD only because the
  legacy signed component schema is OCI-image-bound; no synthetic image identity was used for the
  native binary.
- Final readiness is therefore HOLD pending isolated CITE fixture deployment and same-binary seven
  suite evidence, current-source native differential evidence, independent FFI and artifact-signature
  verification, administrator/operations evidence, final freeze and the last exactly-once revision-4
  endurance result. No GitHub or revision-4 action was performed.

### WFS 1.0 isolated-fixture preflight readiness (2026-08-28)

- The previously missing standard-fixture validator is source-closed and security-matrix-required.
  Its self-test, source-only validation and Compose policy pass; the current authoritative source is
  exactly 102 regular files, ten applicable feature types and fourteen SQL tables.
- Isolated attempt 4 passes zero-state read-only preflight with no pre-existing owned runtime object
  and no port conflict. This proves launch readiness only. No isolated services were started and no
  shared GeoServer, PostGIS, data directory, GitHub workflow or revision-4 execution was changed.
- Automated security remains 90 PASS with three external items pending. OGC and final release remain
  HOLD until a separately authorized launch reaches live readiness 10/10 and the exact native binary
  completes the seven fixed-cardinality suites with zero error.

### Native differential component identity readiness (2026-08-28)

- The common component gate, differential writer, signing-input validator and Sigstore result
  verifier now bind a native candidate to `candidate_binary_digest` without an OCI placeholder and
  reject both/none identity combinations. Legacy image-bound evidence remains compatible.
- The dedicated native independent-signer workflow is manual-only, exact-main constrained, pinned to
  Cosign 3.0.6 and statically validated. It has not been run. Native differential release readiness
  remains HOLD until an exact clean-source component is generated, separately approved for one
  signing run, downloaded and independently verified.
- The first live native component attempt exposed and failed on a comparator CWD dependency before
  evidence publication. Comparator build paths are now source-root-pinned; the failed attempt is not
  release evidence and a new clean-source attempt must establish the actual five-check PASS.

### Exact native differential unsigned component (2026-08-28)

- Source `d2e352c103ef` is bound to a verified nine-file Windows package and 385 dependency records.
  Its fresh clean-worktree differential execution passes 17/17 cases and 76/76 requests, including
  reference-backed PostGIS and cancellation/recovery observations.
- All five component checks and the exact seven-file signing input pass. The component identity is
  binary-only and contains no candidate image field. This closes the local native component
  generation gate without using an OCI placeholder.
- Release readiness remains HOLD because the component is not independently signed or downloaded and
  verified. The dedicated manual workflow was not dispatched. Automated security remains 90 PASS
  with three external items pending; OGC isolated execution, native operations/FFI/artifact signing,
  final freeze and revision 4 also remain outstanding.
