# ADR 0154: Windows cache write ACL failure and recovery

## Context

Quota exhaustion and a synthetic filesystem obstruction did not prove behavior under an operating-
system permission denial. Cache publication must fail closed without leaving a readable partial
entry, expose the failure through bounded metrics, and recover after permissions are restored.

## Decision

On Windows, an isolated temporary cache test denies write permission to the current test principal
using an inheritable ACL. Command output, the principal, and the temporary path are never emitted.
The test requires publication to return the stable non-disclosing unavailable error, successful
writes to remain zero, and write errors to increase once. It then removes the deny rule, resets the
bounded temporary tree ACL, proves the tree is writable, verifies that no tile was partially
published, and requires the same cache instance to publish and checksum-read a replacement tile.
An RAII guard attempts ACL restoration on every exit path.

## Consequences

The native Windows local-filesystem permission-denial and same-process recovery path is verified.
This evidence is platform-specific and does not prove a read-only mount, device-full behavior,
network filesystems, non-cooperating writers, cross-host coordination, or distributed cache safety.
