# TasteGeo implementation plan

Re-audited on 2026-08-27 against verified exact-main source revision
`ea329f1045ccfdb33e5d70805f09533dcaf28877`.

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
3. Preserve exact-main manual run `33069783877`. Its hosted build, OCI archive, SBOM, provenance,
   hosted fuzz, two-node precursor, hosted-build component, and license-review component passed;
   all 12 artifacts were downloaded once and independently verified with pinned Cosign 3.0.6 and
   repository verifiers. Do not repeat the run unless its immutable identity changes.
4. Complete all seven official OGC CITE reports, create the schema-2 execution statement, and use the
   manual independent signer on exact `main`. Independently verify its bundle and approved trust
   root.
5. Complete production OCI runtime observations using the exact hosted archive, then complete
   production `DIST-001`, rollout, migration/backup/restore, and the independent `FFI-001` audit.
   Use the exact-main HOLD-safe handoff set; never promote placeholder observations.
6. Generate and independently verify all nine signed component reports, then create the common
   acceptance binding and assemble one immutable artifact bundle bound to the same source and
   candidate identities.
7. Freeze the exact source, candidate image, reference fixture, environment policy, and artifact
   inventory. Any identity-changing correction returns to the affected gate and invalidates the
   later freeze.
8. Run the complete revision 4 preflight only after the freeze and all prerequisite component gates
   pass. Preserve the failed checkpoint but do not resume or splice it.
9. Start exactly one new zero-state 86,400-second run. Accept it only with zero errors, exact request
   cardinality, continuous readiness, memory-policy compliance, and unchanged source/binary binding.
10. Run clean final acceptance only when blocker/high counts are zero. Create
    `FINAL_ACCEPTANCE_REPORT.md` only after that gate passes.

## Next executable gate

The exact-main hosted run and its independent artifact verification are complete. Hosted fuzz now
closes `FUZZ-002`; the release security matrix has 90 automated PASS cases, one external PASS case,
and two external HOLD cases. The next executable work is actual production observation and external
audit intake for `DIST-001` and `FFI-001`, together with the production OCI, rollout,
migration/recovery, and official OGC CITE inputs bound by the generated seven-file handoff manifest.
These are external observations rather than locally synthesizable tests. After their PASS-only
reports are independently verified, produce and sign the remaining components, create the common
acceptance binding, freeze, and only then run revision 4 once from zero state.
