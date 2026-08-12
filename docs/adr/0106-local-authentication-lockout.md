# ADR 0106: Bounded local authentication lockout

## Status

Accepted for the local Basic profile. Distributed rate limiting remains pending.

## Decision

The local Basic adapter records consecutive authentication failures by bounded subject identifier.
Five failures lock that subject for five minutes. A successful authentication or expired lock
clears the entry. The map holds at most 10,000 subjects, removes expired locks during failure
processing, and fails closed if a new entry cannot be recorded.

All malformed credentials, wrong passwords, unknown subjects, active locks, poisoned lock state,
and capacity exhaustion retain the same non-disclosing authentication error. Credential bodies are
still zeroized and neither subject nor password is logged by this boundary.

## Consequences

The policy bounds online guessing and memory consumption without adding asynchronous state to the
authentication trait. It is process-local, resets on restart, and can be abused to lock a known
subject. Production deployments still require TLS, trusted-proxy client identity, and a shared
edge or identity-provider rate limiter before the distributed security gate can pass.
