# TasteGeo implementation plan

Re-audited on 2026-09-08 against verified base source revision
`bcc16f250544236ac8d7a84e46e843674f7e8fad`.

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
7. Revision 4 Linux preview Attempt 2 completed 86,400 seconds with zero errors and preserved
   readiness/memory/source/binary/qualification binding. Preserve it without retry or resume; only
   independent attestation or a separately approved release-profile execution remains.
8. Generate and independently verify all nine signed component reports, then assemble one immutable
   artifact bundle bound to the same source and candidate identities.
9. Rehearse shadow, canary, automatic rollback, migration, backup, restore, and recovery against the
   same immutable candidate.
10. Run clean final acceptance only when blocker/high counts are zero. Create
    `FINAL_ACCEPTANCE_REPORT.md` only after that gate passes.

## Next executable gate

The core functional profile, WFS 183/183, WMTS 62/62, the 17-case/76-request differential matrix and
Revision 4 Linux preview 86,400-second endurance observation pass for the bound source candidate.
Do not repeat these unchanged gates. The next executable work is evidence assembly that does not
require an external signer, followed by the explicitly deferred independent signing and production
runtime/distributed/rollout/FFI gates when their external inputs and approvals are available.
