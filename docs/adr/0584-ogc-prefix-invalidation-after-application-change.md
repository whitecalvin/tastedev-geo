# ADR 0584: Invalidate an OGC PASS prefix after an application change

## Status

Accepted on 2026-09-20.

## Context

Attempt 50's four-suite prefix is bound to candidate source
`b7ee4f716657e377f19c4648353cde2d631a0173`, source tree
`a5deca28e61c880a0aecf81e60979b8d3362a5f7` and candidate SHA-256
`53d40dfd7745f71e4e92313e6437a2a6ee09036d64b1a82c65a2f52c4d2396e8`. Attempt 52
reused that exact prefix and exposed one WFS 2.0 lock-expiry defect. The remediation changed
`crates/tastegeo-server/src/lib.rs`; the old and corrected Git blobs are different while the
`Cargo.lock` Git blob remains identical.

The immutable-prefix contract admits reuse only for the same application source and binary. Treating
the old prefix as proof for a newly built binary would splice two candidates into one aggregate even
if the changed branch appears unrelated to some suites.

## Decision

- Attempt 50's four PASS suites remain valid historical evidence only for their original candidate.
- They cannot be imported into an aggregate for the remediated application source.
- A new source-bound candidate must be built before any official suite is considered.
- After that build and live preflight pass, exact-candidate OGC qualification requires all seven
  official suites once. No suite is run merely to discover defects before those admissions pass.
- Attempt 52 remains immutable and non-resumable. Its WFS 2.0 failure is not relabelled as PASS.
- Dependency equality does not override an application-source or candidate-binary mismatch.

## Consequences

The next separately approved action is one guarded optimized candidate build with zero official suite
invocations. Official execution needs a later explicit approval after its source/binary binding is
verified. This preserves exact-candidate evidence integrity at the cost of not reusing the earlier
four-suite prefix for the corrected binary.
