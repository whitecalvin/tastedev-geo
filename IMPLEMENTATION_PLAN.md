# TasteGeo implementation plan

Re-audited on 2026-08-27 against verified source revision
`9ea7fc4d8db9172182ec52e6e6bcb5f5da76d10e`.

## Execution rules

- Preserve completed, source-bound evidence and do not repeat it.
- Treat missing or indirect evidence as HOLD, never as completion.
- Never resume or splice a failed endurance checkpoint into release evidence.
- Do not dispatch a manual GitHub workflow or start revision 4 while another equivalent run is
  active.
- Keep credentials, authorization values, endpoints, hosts, and connection strings out of logs,
  documents, fixtures, and artifacts.
- Trusted Access For Cyber is outside the project scope.
- Keep `docs/feature-inventory.json` exhaustive over workspace crates and linked to every current
  differential compatibility case. Source presence is not release completion; promote a feature's
  release state only with source-bound external evidence.

## Dependency-ordered work

1. Preserve the validated operator-owned environment file and re-run the fail-closed connectivity
   preflight without materializing its values. All 12 profile inputs, required paths, reference
   connectivity, and direct PostGIS connectivity currently pass.
2. Run the four bounded reference capability probes with the same reader identity, then execute the
   reference-backed PostGIS schema, hits, feature, cancellation, and timeout observations. The
   identity producer must consume only a bounded regular environment file or process/user/machine
   settings, reject duplicate names, and validate the target version, reference base URL, and reader
   authorization before making the first request.
3. Complete all seven official OGC CITE reports, create the schema-2 execution statement, and use the
   manual independent signer on exact `main`. Independently verify its bundle and approved trust
   root.
4. Dispatch the exact-main hosted release workflow only with explicit approval. Verify the hosted
   build, OCI archive, SBOM, provenance, and signatures after downloading them into a new isolated
   directory.
5. Complete non-root, read-only, network-isolated OCI runtime evidence and the remaining hosted fuzz
   campaign.
6. Complete production `DIST-001` on at least two independent nodes and the independent `FFI-001`
   audit.
7. Fix the revision 4 memory preflight/runtime budget, preserve the failed checkpoint, and start one
   new zero-state 86,400-second run only after all qualification preconditions pass.
8. Generate and independently verify all nine signed component reports, then assemble one immutable
   artifact bundle bound to the same source and candidate identities.
9. Rehearse shadow, canary, automatic rollback, migration, backup, restore, and recovery against the
   same immutable candidate.
10. Run clean final acceptance only when blocker/high counts are zero. Create
    `FINAL_ACCEPTANCE_REPORT.md` only after that gate passes.

## Next executable gate

The next live gates are the shared authorization/resource boundary cases DIFF-007, DIFF-008, and
DIFF-010. WCS/WMTS diagnostics pass 11/11 and await clean source/digest-bound replay. Clean
source/digest-bound DIFF-001, DIFF-004, DIFF-005, DIFF-006, DIFF-009, DIFF-011, DIFF-012,
DIFF-013, DIFF-015, bounded
PostGIS feature parity, and
DIFF-016 pass live. The shared runner foundation now supplies bounded
environment intake, isolated candidate startup, HTTP capture, comparator execution, and clean/digest
admission for subsequent cases. The other reconstructed case entrypoints remain fail-closed until
their comparison implementations are restored. Run
`tools/test-release-environment-preflight.ps1 -Profile differential -CheckConnectivity` before any
live differential command. The preflight accepts process, user, machine, or one unambiguous bounded
environment file; emits names rather than values for missing or invalid inputs; performs bounded
GeoServer and PostGIS probes; and never places the PostGIS connection string in a child-process
argument. Connectivity mode succeeds only when both probes report PASS; FAIL and TOOL_MISSING are
hard failures with exit code 4. Implement and verify each remaining case without inventing PASS
markers, then execute the complete 76-request matrix from one clean source-bound candidate without
repeating the preserved DIFF-015, PostGIS feature, or DIFF-016 observations unnecessarily.
