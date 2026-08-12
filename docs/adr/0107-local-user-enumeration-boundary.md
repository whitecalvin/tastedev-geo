# ADR 0107: Local user-enumeration boundary

## Status

Accepted for the local credential store.

## Decision

Every store instance creates a randomly salted strong Argon2id dummy hash. Authentication of a
syntactically valid unknown subject verifies the supplied password against that hash before
returning the same error used for a known subject's wrong password. A successful dummy comparison
still fails because no principal exists.

`LocalUserStore` implements an explicit redacted `Debug` representation containing only the user
count. Stored and dummy PHC values, subjects, roles, and plaintext credential material are excluded.

## Consequences

Unknown and known-failure paths perform the same expensive password-verification class and preserve
non-disclosing errors. Exact constant-time behavior is not claimed: scheduler, cache, lockout, and
hash-specific effects still exist, so production identity providers and edge rate limiting remain
required for the distributed security gate.
