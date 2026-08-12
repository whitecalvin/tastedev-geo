# ADR 0233: Build-helper Rust source-closure integrity

## Status

Accepted as automated preflight; invoked-tool semantics and runtime tracing remain pending.

## Context

The unsafe/FFI gate fixed the 12 direct build-dependency package versions, while network-isolated CI
prevented build subprocesses from reaching the network. The Rust implementations of helper crates
such as compiler, CMake, package-config, and toolchain discovery adapters were not an explicit
review-drift artifact, so a package-version update could change their process or network lexical
surface without a focused manifest change.

## Decision

`docs/build-helper-source-inventory.json` covers every package in the locked direct build-dependency
set. It records the count, total bytes, and ordinal package-relative tree SHA-256 of all Rust source
files, plus exact counts of files matching the common process and network lexical patterns used for
custom-build entries.

The verifier requires exactly 12 matching package identities and a closed `.rs` source class. Each
tree is limited to 1,000 files, 16 MiB per file, and 64 MiB total; reparse points, unsafe or duplicate
relative paths, and count/size/hash/classification drift fail closed. The current closure contains 82
Rust files and 1,226,430 bytes, with 14 process-surface files and one network-pattern file. A network
match is inventoried rather than interpreted as proof of an outbound call; the hosted build still
enforces Docker `--network none` and offline Cargo resolution before any release claim.

The unsafe/FFI isolated self-test mutates one helper tree hash and requires rejection. Normal and
mutation paths report only aggregate counts and never registry paths, per-file hashes, or source
content.

## Consequences

The exact Rust bytes implementing the direct build-helper layer and their coarse execution surfaces
now require an explicit review update. This remains lexical and integrity evidence. It does not
identify every executable selected through environment variables, prove the arguments or native
input files passed to a tool, interpret helper source behavior, or trace generated output. Those
semantic and hosted execution claims remain release HOLD items.
