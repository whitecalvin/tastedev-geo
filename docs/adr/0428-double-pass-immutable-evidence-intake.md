# ADR 0428: Double-pass immutable evidence intake

- Status: accepted
- Date: 2026-08-22

## Context

The shared release-gate reader rejected empty, oversized, linked, non-regular, and length-changing
inputs. A writer could still replace bytes in place without changing the file length between the
reader's first read and final metadata check. The final bundle assembler also retained a separate
structured-input reader with the weaker contract.

## Decision

After the first ceiling-plus-one read, seek the same open handle to the beginning and perform a
second ceiling-bounded SHA-256 pass. Require the second length and digest to match the first bytes,
then recheck the handle and path type and length. Route the final assembler manifest and all
structured confined or materialized inputs through this shared reader. Revalidate every confined
path segment after reading, and revalidate the copied source chain after the assembler's existing
two streaming digest passes. Register deterministic same-length mutation rejection as `SUPPLY-025`
and assembler source wiring as `SUPPLY-026`.

## Consequences

The release gates reject ordinary concurrent same-length rewrites instead of accepting a mixed or
post-check document, while retaining bounded memory and non-disclosing errors. An adversary able to
synchronize repeated byte changes across both passes remains outside a portable path-based API's
atomic snapshot guarantee; production handoff therefore still requires immutable storage and
signed content digests. These local regressions create no external observation or release evidence.
