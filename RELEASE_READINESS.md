# TasteGeo release readiness

Re-audited on 2026-09-08 for functional source revision
`bcc16f250544236ac8d7a84e46e843674f7e8fad` and main consolidation binding base
`c4a04da72347fed4a23107f5f5b2396888cdac27`. The consolidation tree is byte-identical to requested
main revision `3660a139f07672b653c36688deca9742b1c330b0`; application build inputs did not change.

| Gate | State | Current evidence | Required next evidence |
|---|---|---|---|
| Same-identity reference differential | HOLD | Connectivity PASS; clean aggregate matrix PASS: 17/17 cases, 76/76 requests, pending 0 | Environment-identity-bound signed component evidence |
| Reference-backed PostGIS parity | PARTIAL | Direct connectivity, schema/hits, clean digest-bound feature parity PASS; clean digest-bound DIFF-016 exact parity PASS | Remaining matrix cases and signed component evidence |
| Manual hosted build and signed artifacts | PARTIAL | Unsigned assembly PASS; public 0.1.0 archive checksums, Windows Authenticode, Windows/Linux readiness and restart/recovery, Linux graceful SIGTERM, and administrator-run Windows LocalService/NSSM lifecycle with bounded service stop PASS | Independent observation of the Windows application exit code, final-stage signatures and production qualification |
| OCI runtime | HOLD | Policy and verifier exist | Actual non-root, read-only, network-isolated runtime PASS |
| Hosted fuzz and security | HOLD | `FUZZ-002` manual Ubuntu campaign PASS: 3/3 targets, zero crashes, source/lock/bundle binding verified; `DIST-001` and `FFI-001` pending | Independent fuzz signature plus production distributed and independent FFI reports |
| Distributed runtime | HOLD | Hosted precursor contracts exist | At least two independent nodes with signed aggregate evidence |
| Revision 4 endurance | PASS (Linux preview) | Attempt 2: 86,400/86,400 seconds, 306,396 pairs, zero errors, readiness/memory preserved, source/binary/qualification binding PASS | Independent attestation is still required before using this preview result as release evidence |
| Nine signed components | HOLD | Component policy exists | Nine source/image-bound PASS reports with independent signature verification |
| Shadow/canary/rollback/recovery | HOLD | Rehearsal tooling exists | Same-candidate production observation and automatic rollback evidence |
| Final acceptance | HOLD | Preconditions incomplete | Zero blocker/high and clean immutable final bundle |

## Blocking inputs

The aggregate differential matrix passes from one clean source/digest-bound candidate. The immediate
differential gate is assembly and independent verification of environment-identity-bound signed
component evidence.
The unsigned `FUZZ-002` execution portion passes on the isolated Ubuntu host for the functional
release revision. Its downloaded immutable bundle passes local member-digest and repository verifier
checks, but remains `release_evidence=false` until the final independent signing stage. GitHub Actions
was not used.
The DIFF-016 executor is standalone and
bounded; its corrected diagnostic passes for
both reference and candidate after restoring the deployed extension's explicit probe-header contract.
Its clean source/digest-bound four-request replay also passes. Environment readiness is checked by
`tools/test-release-environment-preflight.ps1`; both connectivity probes now PASS. A missing or
invalid setting remains reported by name only. `docs/release.env.example` is the value-free canonical name
template and is not environment evidence. The independent OGC signer must remain undispatched until a completed, secret-free execution
statement and approved trust root exist. Revision 4 Attempt 2 is complete and must not be restarted,
resumed or duplicated. Its Linux preview result remains `release_evidence=false` and therefore does
not close independent attestation or production release gates.

`FINAL_ACCEPTANCE_REPORT.md` must not be created in the current state.

The canonical feature inventory passes structural coverage for 17 feature groups, 28 workspace
crates, and all 17 compatibility cases. All feature release states remain HOLD, so this source
inventory does not promote any of the ten release gates.

Reference identity intake is structurally fail-closed for bounded source/version/authentication
inputs. The reference connectivity observation passes, but PostGIS and full differential external
observations have not been promoted.
