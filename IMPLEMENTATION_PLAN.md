# TasteGeo implementation plan

Re-audited on 2026-09-08 against functional source revision
`bcc16f250544236ac8d7a84e46e843674f7e8fad` and the main-only consolidation binding base
`c4a04da72347fed4a23107f5f5b2396888cdac27`.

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

1. Preserve the validated operator-owned environment file and run the fail-closed connectivity
   preflight without materializing its values. All required differential names and paths are
   present and direct PostGIS connectivity passes, but the current local reference GeoServer has no
   listener and therefore the reference connectivity gate is HOLD.
2. Run the four bounded reference capability probes with the same reader identity, then execute the
   reference-backed PostGIS schema, hits, feature, cancellation, and timeout observations. The
   identity producer must consume only a bounded regular environment file or process/user/machine
   settings, reject duplicate names, and validate the target version, reference base URL, and reader
   authorization before making the first request.
3. Complete all seven official OGC CITE reports, create the schema-2 execution statement, and use the
   manual independent signer on exact `main`. Independently verify its bundle and approved trust
   root.
4. Replace the prohibited GitHub hosted-release path with a manually hosted, source-bound build and
   artifact transfer. Verify package, SBOM and provenance locally; defer signatures to the final
   signing stage.
5. The manual Ubuntu `FUZZ-002` campaign passes for all three targets with zero crash artifacts and
   verified source/lock/bundle binding. Preserve the result without rerunning it. Production OCI is
   deferred by the native-first profile.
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

The core functional profile, WFS 183/183, WMTS 62/62, the 17-case/76-request differential matrix,
manual Ubuntu hosted fuzz and Revision 4 Linux preview 86,400-second endurance observation pass for
the bound source candidate. Do not repeat these unchanged gates. Manual Windows/Linux package and
unsigned supply-chain evidence assembly passed with independently re-extracted Windows/Linux packages,
CycloneDX SBOMs, license notices, unsigned provenance and SHA-256 binding. Preserve it without
rebuilding unchanged inputs. Public 0.1.0 Windows/Linux package runtime diagnostics now also pass
readiness, restart and state recovery. Linux graceful SIGTERM passes; the same public Windows binary
now also passes an administrator-run LocalService/NSSM lifecycle rehearsal with initial readiness,
forced-process recovery, restored readiness, bounded service stop and complete cleanup. The Windows
application exit code remains independently unobserved. Reference differential evidence remains HOLD until the local GeoServer
listener is restored. Independent signing, production qualification, distributed runtime and
external FFI audit stay deferred to their final approved stages.
