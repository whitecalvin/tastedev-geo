# TasteGeo release readiness

Re-audited on 2026-08-27 for verified exact-main source revision
`ea329f1045ccfdb33e5d70805f09533dcaf28877`.

| Gate | State | Current evidence | Required next evidence |
|---|---|---|---|
| Same-identity reference differential | HOLD | Connectivity PASS; clean aggregate matrix PASS: 17/17 cases, 76/76 requests, pending 0 | Environment-identity-bound signed component evidence |
| Reference-backed PostGIS parity | PARTIAL | Direct connectivity, schema/hits, clean digest-bound feature parity PASS; clean digest-bound DIFF-016 exact parity PASS | Remaining matrix cases and signed component evidence |
| Hosted build and signed artifacts | PASS | Exact-main run `33069783877`; 12 artifacts; eight bundles independently verified with pinned Cosign 3.0.6 | Preserve immutable evidence |
| OCI runtime | PARTIAL | Exact hosted archive structure, provenance, non-root/read-only/network-none precursor PASS | Actual production mount/state/health/termination observations and signed component |
| Hosted fuzz and security | HOLD | 90 automated PASS; signed `FUZZ-002` PASS; `DIST-001` and `FFI-001` pending | Production distributed and independent FFI PASS-only reports, then signed security component |
| Distributed runtime | PARTIAL | Two distinct hosted nodes and signed aggregate independently verified | Production identity/edge/shared-state/failure/partition/automatic-rollback observations |
| Revision 4 endurance | FAIL/HOLD | Preserved 17,880-second checkpoint; memory requirement failed; no summary | Root-cause fix and one new zero-state 86,400-second PASS |
| Nine signed components | HOLD | Exact-main hosted-build and license-review precursor components are signed; common final binding absent | Nine source/image-bound PASS reports with independent signature verification under one binding |
| Shadow/canary/rollback/recovery | HOLD | Rehearsal tooling and exact-main HOLD-safe inputs exist | Same-candidate production observations, automatic rollback, migration/backup/restore PASS |
| Final acceptance | HOLD | Preconditions incomplete | Zero blocker/high and clean immutable final bundle |

## Blocking inputs

The aggregate differential matrix passes from one clean source/digest-bound candidate. The existing
independent differential signature predates current exact-main and cannot be promoted without a
current component package and the common final binding. Exact-main hosted build, OCI archive,
SBOM/provenance, hosted fuzz, and signed two-node precursor evidence pass independent verification.
The remaining inputs require actual production observations or an independent external audit:
official OGC CITE, production OCI, distributed identity/edge/shared-state/failure/partition,
automatic rollout rollback, migration/backup/restore, and native/FFI semantic audit. The generated
HOLD-safe handoff binds their blank typed forms to exact-main without claiming observations.
Revision 4 must remain stopped until those reports, nine signed component fragments, common
acceptance binding, and the final freeze are complete and its zero-state preflight passes.

`FINAL_ACCEPTANCE_REPORT.md` must not be created in the current state.

The canonical feature inventory passes structural coverage for 17 feature groups, 28 workspace
crates, and all 17 compatibility cases. All feature release states remain HOLD, so this source
inventory does not promote any of the ten release gates.

Reference identity intake is structurally fail-closed for bounded source/version/authentication
inputs. Reference connectivity, PostGIS parity, and the 76-request differential matrix pass, but
their current exact-main final component binding remains incomplete.
