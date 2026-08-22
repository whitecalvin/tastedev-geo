# ADR 0433: Immutable evidence file identity

- Status: accepted
- Date: 2026-08-22

## Context

The shared bounded evidence reader and digest helper compared two passes over one open handle and
rechecked the path type and length. A path could still be replaced with a different regular file
having the same length and bytes. The verified writer could therefore validate a replacement rather
than the file it created, and unconditional failure cleanup could remove a replacement installed by
another actor.

## Decision

Capture the operating-system file identity from a clone of each open handle. Require the current
path identity to equal that handle before and after every bounded read or digest. For verified
create-new output, retain the created identity, require the persisted path to have that identity
after byte verification, and remove a failed output only when the current path still has the created
identity. Preserve a different replacement path on failure. Register bounded read replacement,
digest replacement, and identity-safe writer cleanup as `SUPPLY-033` through `SUPPLY-035`.

## Consequences

Same-byte and same-length path substitution now fails closed across every release gate using the
shared intake. Cleanup no longer removes a path that demonstrably refers to another file. The
identity checks add short-lived read handles and do not synthesize a PASS decision, signature,
production observation, or final acceptance evidence.
