# ADR 0232: Vendored native source-tree integrity

## Status

Accepted as automated preflight; semantic review and actual compiler-input evidence remain pending.

## Context

The linked-package inventory fixed seven Cargo packages and the hosted build fixed dependency and
ELF boundaries. Neither control explicitly enumerated the vendored C/C++/header/assembly and native
build-support bytes present inside those packages. Cargo checksums protect package acquisition, but
the release review also needs a stable, bounded native-source closure whose drift is visible without
printing registry paths or source content.

## Decision

`docs/native-source-inventory.json` covers every package in the exact `links` inventory. For each
package it records file count, total bytes, and a SHA-256 tree digest for two closed classes:

- native C, C++, header, assembly, include, and inline-source extensions;
- CMake, make, Perl, Python, GN, Bazel, module-definition, and exact build-file names.

The verifier rejects unknown, missing, or duplicate linked packages; extension/name policy drift;
reparse points; unsafe or duplicate relative paths; files over 64 MiB; more than 10,000 files; and
more than 512 MiB per class and package. It sorts package-relative names ordinally and hashes one
UTF-8 record per file containing the relative name, byte length, and file SHA-256. Only aggregate
counts and byte totals are reported; paths, file hashes, and content are not emitted.

The current graph contains 2,053 native-source files and 132 build-support files across seven linked
packages. Empty classes use the SHA-256 of an empty record stream. The isolated unsafe/FFI self-test
changes one declared tree digest and requires fail-closed rejection, and `FFI-002` runs both the
normal verifier and this mutation test.

## Consequences

The exact vendored native and build-support byte trees now have deterministic review-drift evidence
in addition to Cargo package checksums. This does not prove that every file is safe, that an invoked
compiler or package manager consumes only the expected subset, that generated `OUT_DIR` files are
equivalent, or that the final OCI binary links only intended native code. Independent semantic
review, invoked-tool/input evidence, hosted final linkage, and release vulnerability findings remain
HOLD items.
