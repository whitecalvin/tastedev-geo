# TasteGeo release readiness

Re-audited on 2026-08-27 for source baseline
`5ef7b0e44984c0d211a72ad979be8b11d1b926fd`.

| Gate | State | Current evidence | Required next evidence |
|---|---|---|---|
| Same-identity reference differential | HOLD | Complete connectivity preflight PASS; clean source-bound DIFF-015 10/10 and structural 8/8 PASS | All remaining cases in the 76-request matrix PASS |
| Reference-backed PostGIS parity | PARTIAL | Direct connectivity, schema/hits, clean digest-bound feature parity PASS; DIFF-016 candidate cancellation/recovery PASS | Reference disconnect cancellation and exact DIFF-016 parity PASS |
| Hosted build and signed artifacts | PARTIAL | Fast gate PASS; earlier release artifacts are not current-source proof | Exact-main manual hosted run and isolated download verification |
| OCI runtime | HOLD | Policy and verifier exist | Actual non-root, read-only, network-isolated runtime PASS |
| Hosted fuzz and security | HOLD | Automated matrix exists; `FUZZ-002`, `DIST-001`, `FFI-001` pending | Signed hosted fuzz plus production distributed and independent FFI reports |
| Distributed runtime | HOLD | Hosted precursor contracts exist | At least two independent nodes with signed aggregate evidence |
| Revision 4 endurance | FAIL/HOLD | Preserved 17,880-second checkpoint; memory requirement failed; no summary | Root-cause fix and one new zero-state 86,400-second PASS |
| Nine signed components | HOLD | Component policy exists | Nine source/image-bound PASS reports with independent signature verification |
| Shadow/canary/rollback/recovery | HOLD | Rehearsal tooling exists | Same-candidate production observation and automatic rollback evidence |
| Final acceptance | HOLD | Preconditions incomplete | Zero blocker/high and clean immutable final bundle |

## Blocking inputs

The immediate implementation blocker is restoration of the remaining 15 live differential case
executors and correction of the reference DIFF-016 instrumentation. The DIFF-016 executor is now
standalone and bounded: the candidate cancellation/recovery observation passes, while the current
reference keeps its relation waiter after an abortive socket close and therefore fails closed.
Environment readiness is checked by
`tools/test-release-environment-preflight.ps1`; both connectivity probes now PASS. A missing or
invalid setting remains reported by name only. `docs/release.env.example` is the value-free canonical name
template and is not environment evidence. The independent OGC signer must remain undispatched until a completed, secret-free execution
statement and approved trust root exist. Revision 4 must remain stopped until its memory requirement
is corrected and the complete zero-state preflight passes.

`FINAL_ACCEPTANCE_REPORT.md` must not be created in the current state.

The canonical feature inventory passes structural coverage for 17 feature groups, 28 workspace
crates, and all 17 compatibility cases. All feature release states remain HOLD, so this source
inventory does not promote any of the ten release gates.

Reference identity intake is structurally fail-closed for bounded source/version/authentication
inputs. The reference connectivity observation passes, but PostGIS and full differential external
observations have not been promoted.
