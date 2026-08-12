# ADR 0218: Differential runner error redaction

## Status

Accepted.

## Context

The slow-client differential runner used synchronous HTTP APIs whose exception text can include the
configured reference authority. The differential matrix captured normal runner output but did not
catch a terminating child-script error, allowing PowerShell to render the nested network exception.
This exposed deployment topology while adding no useful compatibility evidence.

## Decision

- Reference and candidate slow-client calls translate every nested HTTP, URI, stream, and timeout
  exception into separate fixed messages that contain no endpoint, query, response, or credential.
- The differential matrix catches every terminating runner error and emits only the machine-readable
  case identifier in its failure message. Captured child output is not replayed on failure.
- A failed automated-live case remains a failure. External unavailability is represented by the
  existing environment/approval evidence boundary or by structural `-ValidateOnly` mode; it is not
  silently converted to PASS.

## Verification

- A subprocess rehearsal against the configured but unavailable reference endpoint exits nonzero,
  contains the fixed reference failure category, contains neither the configured endpoint nor its
  authority, and leaves no owned candidate process.
- Both changed scripts pass PowerShell parser validation.
- Structural differential validation reports the existing pending cases and `HOLD` without running
  live cases.

## Consequences

Operators retain the failing differential case identity but must use protected local diagnostics for
network detail. Release automation remains fail-closed when an automated-live runner cannot execute.
