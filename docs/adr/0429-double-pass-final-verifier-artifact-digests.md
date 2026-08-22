# ADR 0429: Double-pass final verifier artifact digests

- Status: accepted
- Date: 2026-08-22

## Context

The final-acceptance and component-evidence gates retained local single-pass readers and streaming
hashers. Length checks and repeated tree inventories detected many concurrent changes, but a
same-length in-place rewrite could evade an individual read or hash lease and left two definitions
of immutable-evidence intake at the release boundary.

## Decision

Provide a shared streaming digest operation that hashes the same open handle twice under the caller
ceiling, requires equal lengths and digests, and finally rechecks handle and path type and length.
Use the existing double-pass bounded reader for final/component input, policy, and structured
artifacts that must be parsed; use the streaming digest for large opaque artifacts. Retain exact
artifact-tree inventory checks and create-new/synced PASS-only reports. Register deterministic
same-length digest mutation rejection as `SUPPLY-027` and verifier source wiring as `SUPPLY-028`.

## Consequences

Final verification performs additional sequential I/O but does not allocate whole opaque artifacts
in memory. Ordinary concurrent same-length mutation is rejected at both parsing and digest layers.
This hardening does not turn local or synthetic inputs into signed component evidence and does not
authorize creation of `FINAL_ACCEPTANCE_REPORT.md` while external gates remain HOLD.
