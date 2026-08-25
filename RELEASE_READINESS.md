# TasteGeo release readiness

Re-audited on 2026-08-25 for
`c3d88ef78a0765e41436061f584eb4ec90f5fa1e`.

| Gate | State | Current evidence | Required next evidence |
|---|---|---|---|
| Same-identity reference differential | HOLD | All 12 input names/path checks and bounded reference connectivity PASS; aggregate preflight held by PostGIS SQL probe availability | Complete connectivity preflight PASS, four authenticated bounded reference probes, and full differential PASS |
| Reference-backed PostGIS parity | HOLD | Secret-safe SQL probe implemented; no supported probe executable is available, so TOOL_MISSING fails closed | Direct PostGIS connectivity PASS plus schema, hits, feature parity, cancellation, timeout, and recovery observations |
| Hosted build and signed artifacts | PARTIAL | Fast gate PASS; earlier release artifacts are not current-source proof | Exact-main manual hosted run and isolated download verification |
| OCI runtime | HOLD | Policy and verifier exist | Actual non-root, read-only, network-isolated runtime PASS |
| Hosted fuzz and security | HOLD | Automated matrix exists; `FUZZ-002`, `DIST-001`, `FFI-001` pending | Signed hosted fuzz plus production distributed and independent FFI reports |
| Distributed runtime | HOLD | Hosted precursor contracts exist | At least two independent nodes with signed aggregate evidence |
| Revision 4 endurance | FAIL/HOLD | Preserved 17,880-second checkpoint; memory requirement failed; no summary | Root-cause fix and one new zero-state 86,400-second PASS |
| Nine signed components | HOLD | Component policy exists | Nine source/image-bound PASS reports with independent signature verification |
| Shadow/canary/rollback/recovery | HOLD | Rehearsal tooling exists | Same-candidate production observation and automatic rollback evidence |
| Final acceptance | HOLD | Preconditions incomplete | Zero blocker/high and clean immutable final bundle |

## Blocking inputs

The immediate live blocker is a supported direct PostGIS SQL probe executable. Environment readiness
is checked by `tools/test-release-environment-preflight.ps1`; a missing or invalid setting is reported
by name only. Connectivity mode fails unless both reference and PostGIS probes return PASS, including
when the database tool is missing. `docs/release.env.example` is the value-free canonical name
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
