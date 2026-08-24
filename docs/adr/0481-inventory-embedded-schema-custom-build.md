# ADR 0481: Inventory the embedded-schema custom-build boundary

## Status

Accepted. External semantic FFI and hosted evidence remain required.

## Context

Embedding the authoritative GML and XLink schema set introduced a workspace
`server` custom-build target. The unsafe/FFI gate correctly rejected the new
target because the locked package inventory still contained 54 entries while
Cargo metadata contained 55. The first generator also emitted
`include_bytes!` source text, which made lexical build-entry review ambiguous
even though that text was intended for generated output.

## Decision

- Treat `server` as the 55th exact-version custom-build package and bind the
  SHA-256 of its build entry in the checked-in source inventory.
- Keep the build entry free of process execution, network primitives and Rust
  include macros.
- Validate the schema tree as exactly 66 regular, non-symlinked XSD files with
  per-file and aggregate byte ceilings and no DTD or entity declarations.
- Concatenate validated bytes into one `OUT_DIR` blob and generate only a
  deterministic path-to-offset lookup table.
- Put the single static `include_bytes!` operation in the audited server source,
  outside the custom-build entry.
- Continue to treat Git/source binding, hosted network-none builds and external
  native/FFI review as separate required evidence.

## Verification

- The original inventory count mismatch fails before the change.
- The updated unsafe/FFI inventory resolves 55 custom-build packages and 55
  exact entry-source records with zero custom-build network surface.
- Inventory mutation self-tests reject build entry/module/native/helper drift.
- The schema route regression serves the embedded documents and rejects unsafe
  or unknown paths.
- Automated security passes 90 cases; the three external cases remain pending.
- Formatting, all-target/all-feature Clippy with warnings denied, workspace unit
  tests and documentation tests pass.

## Consequences

The embedded schema publication no longer adds an untracked build-script
boundary or generated macro-text ambiguity. This is local source-integrity
evidence, not a hosted artifact attestation, independent semantic FFI audit or
release signature. Those gates remain HOLD.
