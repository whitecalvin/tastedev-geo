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

The next executable gate is one final exact-`v0.1.3` OGC seven-suite confirmation, not another
debugging attempt. Attempts 40 through 48 remain immutable diagnostics and are never resumed or
spliced. Before the final execution, every static and live capability check must pass against the
same clean source-bound candidate that will receive the official requests. A failure stops the gate;
it does not authorize another numbered execution.

The final preflight now validates the complete WMS 1.1/1.3 catalog, WFS 1.0/1.1/2.0.2 feature and
operation inventories, WFS write/lock/stored-query enablement, WMTS dimensions/limits/operations,
WCS 1.0 coverages/operations, authenticated forwarding, anonymous denial, PostGIS hits and durable
lock/history binding. Its current-source diagnostic passes all seven capability observations with
official-suite invocation count zero.

That diagnostic exposed and closed one application defect before any official execution: separate
catalog stores backed by the same PostGIS secret reference and native schema were assembled as
different `Arc` objects, so the combined router correctly withheld atomic `Transaction` capability.
Assembly now creates one shared backend only for an identical secret-reference/schema group; all
other cross-store combinations remain fail-closed. Because Rust compilation inputs changed, the
Attempt 48 candidate is invalid and must not be reused. After these changes are committed into one
clean local qualification revision, use the non-numbered single-use builder to create one new
source-bound optimized candidate, rerun the final
preflight against that exact binary, and request separate authorization for one ordered official
seven-suite confirmation. GitHub, signing, deployment and Revision 4 remain prohibited.

The clean source-bound candidate and its final live preflight now pass with one build, one live
preflight, seven capability observations and zero official-suite invocations. Preserve that binary
and its runtime binding. The next executable OGC action is the separately authorized final ordered
seven-suite confirmation; do not rebuild or repeat this preflight while its bound inputs remain
unchanged.
After that local OGC gate, continue exact security/fuzz binding and unsigned evidence assembly
without repeating unchanged functional qualification.

The authorized final confirmation was started exactly once as zero-state Attempt 49. WMS 1.1 and
WMS 1.3 passed 92/92 and 231/231 respectively. WFS 1.0 stopped the ordered set at 273/290, with 14
direct failures and three inherited failures; the remaining four suites were not invoked and no
automatic retry occurred. Offline diagnosis found two application defects: GML 3-only Curve/Surface
schema property types leaked into the WFS 1.0 GML 2 schema, and optional non-nillable legacy
properties were serialized with `xsi:nil` instead of being omitted. Both fixes and their WFS 2.0
non-regression coverage now pass the local Debug, Clippy and Release gates. Attempt 49 remains
immutable and non-resumable. A future official confirmation requires a new clean source revision,
new source-bound candidate and separate exactly-once authorization; it is not part of this work unit.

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
