# ADR 0425: Share bounded production gate intake

- Status: accepted
- Date: 2026-08-22

## Context

Five production evidence gates checked a path with following metadata and then reopened it with an
unbounded whole-file read. Their nominal 1 MiB precheck rejected initially oversized files, but a
symlink or a file that grew after the check could cross the evidence boundary differently from the
hardened aggregate and acceptance gates.

## Decision

Use one `compat-tests` intake function for migration/recovery, native/FFI, OCI runtime, production
distributed, and production rollout inputs. It accepts only a non-empty, non-symlink regular file
within the caller's ceiling, reads no more than the ceiling plus one byte from one open handle, and
rechecks handle length plus final path type and length. Error text uses a fixed caller label and
never includes the supplied path. Static regression coverage requires all five binaries to use the
shared function and forbids their previous metadata/read sequence. Register the input, symlink, and
wiring contracts as `SUPPLY-020` through `SUPPLY-022`.

The link regression must exercise a real filesystem link. On Windows hosts that deny unprivileged
file-symlink creation, it creates a temporary junction instead and asserts that it is link metadata
before evaluating rejection; inability to create the first link is never treated as a passing skip.

## Consequences

The five typed production gates now reject the same path and growth attacks before JSON parsing.
Their PASS-only create-new synced output behavior and exit codes are unchanged. These code-only
controls do not create production observations, signatures, workflow runs, or endurance evidence.
