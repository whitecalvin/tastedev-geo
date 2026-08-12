# ADR 0105: Local Argon2id and Basic authentication

## Status

Accepted as a bounded local core profile; protected transport and operational rehearsal pending.

## Context

The server had constant-time static bearer authentication but the Phase 6 contract also requires a
local user/role store with strong password hashing and an explicit Basic authentication scope.

## Decision

- Store only Argon2id PHC hashes with random salts; generated hashes use version 19, 19,456 KiB
  memory, two iterations, one lane, and 32-byte output.
- Imported hashes must meet or exceed those parameters and remain wrapped as secrets during
  bootstrap.
- Bound users, subject/password/role sizes, and roles per user; use the closed production roles
  `reader` and `administrator` at server bootstrap.
- Return the same authentication error for missing users, wrong passwords, malformed hashes, and
  malformed/duplicate Basic headers.
- Zeroize resolved hashes, decoded Basic material, and supplied password copies.
- Make Basic mutually exclusive with anonymous and bearer profiles and require protected transport.

## Evidence

Security tests prove Argon2id storage without plaintext, successful verification and role return,
weak-hash rejection, duplicate/invalid identity rejection, and non-disclosing missing/wrong-user
errors. Server tests prove Basic parsing, correct authentication, malformed/wrong/missing rejection,
duplicate-header rejection, and closed unique role parsing. Both crates pass all-target clippy with
warnings denied.

## Consequences

Operators can use a concrete local password profile without storing plaintext credentials.
Password rotation currently uses secret replacement plus graceful restart. TLS termination,
rate-limit/lockout policy, multi-user durable administration, OIDC, mTLS, and live rotation remain
separate high-gate evidence.
