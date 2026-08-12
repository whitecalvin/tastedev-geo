# ADR 0111: Security attack-matrix gate

## Status

Accepted as evidence aggregation. The release security gate remains HOLD.

## Decision

`docs/security-attack-matrix.json` is the machine-readable inventory for required security attack
categories. Automated entries identify one exact Cargo test or the dependency policy runner.
Hosted and external entries are explicit pending evidence and cannot be represented as automated
success.

`tools/test-security-matrix.ps1` validates schema, unique IDs, all required categories, runner
types, and exact execution cardinality. A Cargo test is successful only when exactly one named test
runs and passes. The normal command reports automated results and HOLD for pending evidence. The
release-evidence switch exits unsuccessfully unless no pending entries remain. CI executes the
automated matrix after installing pinned supply-chain tools.

## Consequences

Renamed or missing tests, absent categories, unsupported runners, failed dependency policy, and
attempts to claim release evidence while pending all fail closed. Current automated coverage
includes unsafe/FFI boundary drift detection but does not replace the scheduled coverage-guided
fuzz campaign, distributed runtime controls, or transitive native source and final-binary FFI
review, so the high security gate cannot yet pass.
