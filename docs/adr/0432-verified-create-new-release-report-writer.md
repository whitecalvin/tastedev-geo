# ADR 0432: Verified create-new release report writer

- Status: accepted
- Date: 2026-08-22

## Context

Ten Rust release gates independently opened report paths with create-new, wrote bytes, and synced
the file. They did not reread the persisted bytes, and write, sync, or subsequent verification
failure could leave a partial output that blocked a clean retry or was mistaken for evidence.

## Decision

Use one shared writer for acceptance binding, aggregate release evidence, local rollout,
component/final acceptance, migration/recovery, native/FFI, OCI runtime, production distributed,
and production rollout reports. Require a non-empty body, create without overwrite, write and sync,
close the handle, then reread with the double-pass bounded reader using the exact expected byte
length and require byte identity. If any operation after successful creation fails, remove only that
new path. Never remove or change a destination whose create-new open failed. Register post-sync
mutation/cleanup as `SUPPLY-031` and complete gate wiring as `SUPPLY-032`.

## Consequences

A successful gate call now proves its report bytes were persisted as requested, while failure does
not leave a newly created partial report. Existing evidence remains immutable. This adds a small
readback cost only on report creation and does not synthesize any PASS decision, signature,
production observation, or final acceptance report.
