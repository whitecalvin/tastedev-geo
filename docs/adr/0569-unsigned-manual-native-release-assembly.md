# ADR 0569: Unsigned manual native release assembly

## Status

Accepted for manual, non-release evidence.

## Context

GitHub Actions is disabled and signing is intentionally deferred. The project still needs a
repeatable, source-bound way to assemble Windows and Linux native packages with supply-chain
metadata and to verify copied archives in a new directory. The retained Linux Revision 4 binary is
expensive to reproduce and remains valid because no application build input changed after its
recorded source revision. The Windows executable dynamically imports `libunwind.dll`, so an EXE-only
package is not independently runnable.

## Decision

- Build the Windows x86_64 executable from an isolated archive of the exact clean HEAD using locked
  dependencies and all features. Inspect the resulting PE import table; when it imports LLVM
  `libunwind.dll`, package the copy adjacent to the compiler used by the build and bind its digest in
  `runtime-dependencies.json`. Record an empty dependency set when the import is absent.
- Reuse the verified Linux x86_64 Revision 4 executable only after its recorded provenance digest,
  ELF marker and source revision pass, and Git proves that Cargo/application inputs did not change.
- Emit a CycloneDX 1.6 SBOM and dependency inventory for each platform, plus license notices,
  package manifests, source archive, unsigned provenance, and `SHA256SUMS.txt`.
- Mark every package and the combined assembly `signed=false` and `release_eligible=false`.
- Verify the combined assembly by extracting its Windows ZIP and Linux TAR into a previously absent
  directory and rerunning the platform verifiers on the extracted bytes.
- Permit reuse of a platform package from an earlier tooling-only commit only when Git proves that
  `Cargo.toml`, `Cargo.lock`, `crates/`, `assets/` and `packaging/` are unchanged; record that
  application-input equivalence explicitly in combined provenance.
- Do not rebuild unchanged Linux source, invoke GitHub Actions, sign, deploy, or rerun Revision 4.

## Consequences

The output is suitable for manual transfer and independent byte verification, but it is not final
release evidence. Independent signatures, external FFI review and production qualification remain
separate gates. A future Windows toolchain change remains explicit because the PE import table and
runtime dependency set are evaluated during package creation.
