# ADR 0448: Reject foreign-host differential candidate binaries before live execution

- Status: accepted
- Date: 2026-08-23

## Context

The differential component writer required a bounded regular candidate file with an exact digest,
but did not verify that the file could execute on the verifier host. A Linux ELF image extracted
from the OCI build therefore passed evidence intake on Windows and failed only after the complete
live matrix had started. The resulting generic matrix failure obscured the input defect and spent
reference and database qualification capacity without creating usable evidence.

## Decision

Inspect only the bounded executable header after the file snapshot and digest checks, but before
setting any live-capture environment. On Windows, require the DOS magic, a bounded in-file PE header
offset, and the complete `PE\0\0` signature. On Linux, require the complete ELF magic. Reject other
verifier operating systems until an explicit executable contract is implemented for them.

Exercise the current PowerShell host executable as the positive self-test and a foreign-format
fixture as the negative self-test. Route this behavior and its ordering through security regression
`SUPPLY-045`.

## Consequences

Wrong-platform candidate bytes now fail before candidate startup, reference requests, PostGIS work,
or output staging. Digest binding and the final unchanged-file check remain necessary and unchanged.
The format check proves host executability shape only; it does not replace exact source/image/binary
identity, the live differential qualification, a component signature, or independent verification.
