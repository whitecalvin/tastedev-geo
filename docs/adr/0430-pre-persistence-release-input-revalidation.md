# ADR 0430: Pre-persistence release input revalidation

- Status: accepted
- Date: 2026-08-22

## Context

The final-acceptance gate verified its artifact inventory before parsing and cross-checking captured
structured evidence. A concurrent change after that inventory could leave the on-disk tree different
when the PASS result was written. The component-evidence gate repeated its artifact inventory after
evaluation but did not reread the gate input or policy.

## Decision

After all final-acceptance semantic and signature-result checks, reread the exact bounded input and
require byte identity, then verify the complete expected artifact set a second time and require the
captured structured bytes to match the first verification. In the component gate, reread input and
policy and require byte identity before performing the last exact artifact inventory. Apply these
checks before any output is printed or persisted. Fix the required source wiring as `SUPPLY-029`.

## Consequences

PASS output can no longer follow a stale pre-semantic snapshot without another complete bounded
verification. The second final artifact pass costs additional sequential I/O, which is intentional
at the one-time release boundary. Portable path APIs cannot make the final check and file creation
one filesystem transaction, so immutable storage and signed digests remain mandatory external
controls. This change creates no component evidence or final acceptance report by itself.
