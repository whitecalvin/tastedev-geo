# ADR 0402: Cross-platform hosted trace policy line endings

Status: Accepted

## Context

The hosted build workflow ends selected Docker argument lines with a literal shell continuation.
The policy verifier matched that continuation on LF checkouts, but its regular expression treated
the characters intended for an optional carriage return as an optional literal `r`. A Windows
checkout using CRLF therefore failed the automated security matrix even though the exact workflow
policy was unchanged. Running only on Linux concealed this verifier portability defect.

## Decision

- Keep the literal shell continuation mandatory on the two security-sensitive Docker argument lines.
- Allow only an optional carriage return between that continuation and the line boundary.
- Run the complete workflow policy check against explicit LF and CRLF copies during self-test.
- Preserve all existing mutation tests for trace removal and CA evidence removal.

## Consequences

The same checked-in workflow policy is now evaluated consistently on Windows and Linux. Line-ending
normalization cannot relax the required network isolation, read-only source mount, locked/offline
build, build trace, or CA bundle binding. Other newline forms and missing continuations remain
fail-closed.
