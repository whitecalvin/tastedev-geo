# TasteGeo implementation plan

Re-audited on 2026-09-19 against functional source revision
`bcc16f250544236ac8d7a84e46e843674f7e8fad` and current release revision
`0fed47ab71a924cd43fa3e6509f0f9bcfd810401` (`v0.1.3`).

## Execution rules

- Preserve completed, source-bound evidence and do not repeat it.
- Treat missing or indirect evidence as HOLD, never as completion.
- Never resume or splice a failed endurance checkpoint into release evidence.
- GitHub Actions is prohibited for the remaining work. Use independently hosted manual runners and
  preserve their source-bound evidence instead.
- Do not start another revision 4 execution; Linux preview Attempt 2 is complete and immutable.
- Keep credentials, authorization values, endpoints, hosts, and connection strings out of logs,
  documents, fixtures, and artifacts.
- Trusted Access For Cyber is outside the project scope.
- Keep `docs/feature-inventory.json` exhaustive over workspace crates and linked to every current
  differential compatibility case. Source presence is not release completion; promote a feature's
  release state only with source-bound external evidence.

## Dependency-ordered work

1. Preserve the completed core functional qualification: WFS 183/183, WMTS 62/62, the 17-case and
   76-request differential matrix including reference-backed PostGIS parity, the manual Ubuntu
   three-target fuzz campaign, and the 86,400-second Revision 4 Linux preview Attempt 2. Do not
   rebuild or rerun these unchanged gates.
2. Preserve the local `v0.1.3` release checkpoint and signed Windows/Linux artifacts. Their aggregate
   SHA-256 manifest passes 12/12, Windows Authenticode and timestamps pass 3/3, and Linux SSH
   detached signatures pass 3/3. Do not republish or rebuild them solely to refresh documentation.
3. Re-authenticate GitHub only when remote verification is resumed, then compare the existing source,
   distribution and website state with the local `published-and-promoted` checkpoint. Remote state
   was intentionally not reverified during the 2026-09-19 local-only continuation.
4. Generate and independently verify the remaining nine signed component attestations, including
   the differential, fuzz and Revision 4 evidence, then assemble one immutable acceptance bundle
   bound to the exact source and package identities.
5. Complete the independent `FFI-001` audit and same-candidate production shadow, canary, automatic
   rollback, migration, backup, restore and recovery observations. Independently observe the Windows
   application exit code and qualify installation/removal for the published package formats.
6. Keep production OCI/Kubernetes and multi-node `DIST-001` deferred under the active native-first
   profile unless that profile is explicitly expanded.
7. Run clean final acceptance only when blocker/high counts are zero. Create
   `FINAL_ACCEPTANCE_REPORT.md` only after that gate passes.

## Next executable gate

The next executable gate is exact-`v0.1.3` OGC qualification. The exact differential matrix and the
unchanged signed package's local Windows Service, rollout and migration/recovery gates pass. A
fail-closed binding assessment proves that the preserved seven-suite, WFS 183/183 and WMTS 62/62
results use three binaries different from the signed v0.1.3 binary and a different dependency lock;
none can be relabelled as exact-candidate evidence. After separate exactly-once authorization, admit
one isolated fixture only when Docker, source, package, data, runner and authenticated preflight
bindings pass, then execute the seven pinned suites once against the one signed binary. A new exact
Revision 4 run remains prohibited until a separate one-run approval is recorded. After the OGC
candidate-bound result passes, continue exact security/fuzz and unsigned evidence assembly without
rerunning unchanged gates. Independent component attestation and the external FFI audit remain
separate human/authority gates; remote GitHub state remains deferred.

The exact-v0.1.3 seven-suite runner is now statically ready: it separates release-source and
qualification-tooling revisions, enforces the authenticated full-applicability WFS/WMTS profile,
requires one attempt-local runtime root, and binds every child result to the exact candidate and
runner archive digests. Reuse the already verified pinned runner-source preparation; do not rebuild
unchanged TEAM Engine or ETS archives. The operator has now authorized exactly one zero-state fixture
and one ordered seven-suite execution. Use the prebuilt-release admission mode so the signed binary is
copied byte-for-byte into the attempt root without recompilation; never create an optimized-build
marker for it. Docker Engine readiness now passes outside the managed sandbox. Preserve every
resource and stop without retry if any preparation, preflight or official suite fails.

Attempt 40 consumed that authorization and stopped before fixture startup because the WMTS profile
correctly added one bounded dimension manifest while the data initializer incorrectly required an
unchanged file count. Preserve Attempt 40 permanently. The corrected contract now requires the one
named manifest and byte-identical preservation of every copied source file. The next executable OGC
action is a new zero-state Attempt 41 and requires a new exactly-once authorization; do not resume or
reuse Attempt 40.

Attempt 41 consumed that authorization and stopped at the production catalog-import admission before
PostGIS, authenticated preflight or official suite execution. Preserve Attempts 40 and 41. The
combined source omitted the CITE `sf` PostGIS publication profile; this is now source-closed and
validated by the real catalog importer. The next official action is a separately authorized
zero-state Attempt 42. Do not resume or reuse either failed attempt.

Attempt 42 consumed its authorization after the combined catalog fix passed. It stopped before Docker
Compose because the PostGIS launcher resolved `.env` from the repository parent instead of the active
repository-root contract. Preserve Attempts 40 through 42. The path resolver and regression are now
corrected; the next official action is a separately authorized zero-state Attempt 43.

Attempt 43 reached the pinned official WMS 1.1 suite. The suite passed every advertised test at
63/63 with zero failures and zero skips, while the runtime exposed only 7 of the 19 fixed-profile
layers. Deeper diagnosis confirmed that the data directory already contained `cdf/cgf`, but the
combined attempt database omitted their fourteen WFS 1.0 relations. The fixture now pins and
materializes those relations into the same attempt-local database and verifies their exact inventory
before candidate admission. Rust compilation inputs did not change, so reuse the digest-verified
exact-v0.1.3 binary rather than rebuilding it. A separately authorized new zero-state seven-suite
execution is still required; do not lower the 88-test contract or resume Attempt 43.

The first exact-`v0.1.3` differential matrix stopped at `DIFF-001`; none of the remaining 16 cases
ran. Preserve that attempt and its first diagnostic, which exposed the stale pre-rename comparator
path before requests began. The separately approved corrected DIFF-001 diagnostic now passes all
13/13 status, media-type and semantic-body comparisons with zero residual candidate processes.
The runner repair was committed into clean qualification revision `9688757`. The subsequently
approved full-matrix Attempt 2 passed DIFF-001 through DIFF-008 (44 contracted requests) and stopped
at DIFF-009; later cases were not run and the matrix was not retried. Preserve both attempts and the
passing DIFF-001 diagnostic. The next admissible live action is one separately approved isolated
DIFF-009 diagnostic; fix its root cause before considering another full-matrix attempt. The first
approved DIFF-009 diagnostic stopped before requests because the managed sandbox denied PostGIS TCP,
while the identical read-only probe passed outside the sandbox. Preserve that inconclusive attempt.
The newly approved outside-sandbox DIFF-009 execution passes both KVP GET and XML POST comparisons
with zero residual candidate processes and schemas. Preserve DIFF-001 through DIFF-009 without
rerunning them. The separately approved DIFF-010 through DIFF-017 resume passes all eight cases and
30 requests. Git object equality across the three clean checkpoints permits a fail-closed aggregate
of 17/17 cases and 76/76 requests without repeating completed work. Preserve the local PASS and move
next to independent differential component attestation; do not rerun the matrix.
