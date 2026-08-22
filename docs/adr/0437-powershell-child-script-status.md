# ADR 0437: PowerShell child-script status is not `$LASTEXITCODE`

## Context

The differential matrix invokes the known-differences verifier and component assembler as
PowerShell scripts. In a fresh PowerShell process, a successful `.ps1` invocation does not
necessarily initialize `$LASTEXITCODE`. The matrix therefore treated `$null -ne 0` as a failure and
stopped before the first live request even though the verifier emitted its PASS marker.

## Decision

PowerShell-to-PowerShell calls in the differential matrix and its component producer are evaluated
from terminating-error success plus their exact PASS marker. `$LASTEXITCODE` remains reserved for
native commands. The matrix exposes a cold-process self-test that removes the global variable and
requires validate-only policy and assembler checks to pass.

The live runner contract, request cardinality, known-difference policy, comparison tolerances, and
release-evidence requirements are unchanged.

## Consequences

- A new shell cannot create a false HOLD before live qualification.
- A thrown verifier error or missing PASS marker still fails closed.
- Console validation remains non-release evidence; the clean-source component writer, signature,
  and independent verification are still required.
