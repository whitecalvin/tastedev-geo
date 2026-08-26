# TasteGeo release readiness

Re-audited on 2026-08-27 for verified source revision
`9ea7fc4d8db9172182ec52e6e6bcb5f5da76d10e`.

| Gate | State | Current evidence | Required next evidence |
|---|---|---|---|
| Same-identity reference differential | HOLD | Connectivity PASS; clean DIFF-001 13/13, DIFF-005 6/6, DIFF-015 10/10 and structural 8/8 PASS; DIFF-009 diagnostic 2/2 PASS | All remaining matrix cases PASS |
| Reference-backed PostGIS parity | PARTIAL | Direct connectivity, schema/hits, clean digest-bound feature parity PASS; clean digest-bound DIFF-016 exact parity PASS | Remaining matrix cases and signed component evidence |
| Hosted build and signed artifacts | PARTIAL | Fast gate PASS; earlier release artifacts are not current-source proof | Exact-main manual hosted run and isolated download verification |
| OCI runtime | HOLD | Policy and verifier exist | Actual non-root, read-only, network-isolated runtime PASS |
| Hosted fuzz and security | HOLD | Automated matrix exists; `FUZZ-002`, `DIST-001`, `FFI-001` pending | Signed hosted fuzz plus production distributed and independent FFI reports |
| Distributed runtime | HOLD | Hosted precursor contracts exist | At least two independent nodes with signed aggregate evidence |
| Revision 4 endurance | FAIL/HOLD | Preserved 17,880-second checkpoint; memory requirement failed; no summary | Root-cause fix and one new zero-state 86,400-second PASS |
| Nine signed components | HOLD | Component policy exists | Nine source/image-bound PASS reports with independent signature verification |
| Shadow/canary/rollback/recovery | HOLD | Rehearsal tooling exists | Same-candidate production observation and automatic rollback evidence |
| Final acceptance | HOLD | Preconditions incomplete | Zero blocker/high and clean immutable final bundle |

## Blocking inputs

The immediate implementation blocker is restoration of the remaining 12 live differential case
executors. DIFF-001 and DIFF-005 clean parity pass; DIFF-009 diagnostic parity passes 2/2 and awaits
clean digest-bound replay. The DIFF-016 executor is standalone and
bounded; its corrected diagnostic passes for
both reference and candidate after restoring the deployed extension's explicit probe-header contract.
Its clean source/digest-bound four-request replay also passes. Environment readiness is checked by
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
