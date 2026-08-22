# ADR 0406: Security external evidence intake and component assembly

- Status: accepted
- Date: 2026-08-22

## Context

The attack matrix could independently validate hosted fuzz evidence for `FUZZ-002`, but it had no
release input for the PASS-only reports produced by the production distributed gate (`DIST-001`) or
the independent native/FFI audit gate (`FFI-001`). Consequently the aggregate matrix could never
reach PASS even after operators supplied those reports. There was also no producer for the fixed
five-check `security` component required by the release-component policy.

## Decision

Add a fail-closed verifier for the two external reports. It accepts only bounded regular non-link
files containing strict UTF-8, duplicate-free JSON with exact property sets. Both reports must be
PASS, repeat the requested source revision and candidate image, and retain their gate-specific
cardinality, digest, independence, signature-verification, scope, and aggregate-counter invariants.
The security matrix resolves `DIST-001` and `FFI-001` only when both reports are supplied together;
partial inputs remain HOLD or fail in release mode.

Add a PASS-only security component writer. On an exact clean source revision it snapshots the attack
matrix, both external reports, and the hosted fuzz evidence and attestation trees; runs the complete
49-automated-plus-3-external matrix; checks exact case cardinality; rechecks every snapshot and the
source; and emits exactly `attack-matrix`, `hosted-fuzz`, `vulnerability-scan`, `native-ffi-audit`,
and `distributed-controls`. The component binds the source, image, runner environment, matrix
execution, signed fuzz tree, and external report bytes. Output uses a new staging/output directory
and is materialized only after the generic component gate returns PASS.

## Consequences

Actual production observations and an independent audit are still external responsibilities; the
self-tests synthesize only interface fixtures and cannot close either case. A report is not final
release evidence until the resulting component report is signed and independently verified under
the common acceptance binding. Existing hosted workflows and the operator-owned revision 4
endurance run are not triggered by these tools.
