# ADR 0411: Native and FFI audit source-inventory binding

- Status: accepted
- Date: 2026-08-22

## Context

Schema 1 carried one generic `inventory_digest`. The audit gate could compare that value between
policy and evidence, but the release intake did not prove which checked-in inventory bytes it
represented. Native-source and unsafe/FFI inventory drift could therefore be hidden behind a
self-consistent external report.

## Decision

Schema 2 replaces the generic digest with separate unsafe/FFI and native-source inventory digests.
The release intake independently hashes the current `Cargo.lock`, `docs/unsafe-ffi-inventory.json`,
and `docs/native-source-inventory.json` and requires exact equality with the external PASS report.
Schema 1 is rejected.

Add a clean-source preparation tool that creates a create-new, HOLD-safe auditor input bound to
those exact bytes and the selected source, candidate image, auditor, trust root, and builder opaque
identities. It leaves all independent observations, statement, signature, and verification fields
unfulfilled.

## Consequences

An auditor cannot substitute a different dependency lock or inventory while retaining a valid
release report. The preparation tool and its self-test do not perform or impersonate the audit;
`FFI-001` remains HOLD until the external statement is complete, signed, verified, and accepted by
the strict release intake.
