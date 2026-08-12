# ADR 0228: Custom-build static source-closure drift boundary

## Status

Accepted as automated preflight; independent semantic audit remains pending.

## Context

The unsafe/FFI inventory pinned package names, versions, build dependencies, and native `links`
declarations. That boundary detected dependency-graph drift but did not prove that the locally used
`custom-build` entry source still matched the reviewed bytes or that its obvious execution surface
had not changed.

## Decision

Maintain `docs/custom-build-source-inventory.json` for every locked Cargo target whose kind contains
`custom-build`. Each entry pins the package name/version, entry-source SHA-256, and three bounded
lexical classifications: process invocation, network primitive, and Rust include macro surface.
Every directly referenced static Rust `include!` file is also pinned by package-relative path and
SHA-256. Starting at each entry, semicolon-form modules are traversed to a fixed point using Rust's
sibling-file rules and confined static nested `#[path]` attributes. Every reached source is pinned by
package-relative path and SHA-256 and scanned for the same denied direct network primitives.
Entry-level `#[path]` overrides, dynamic/escaping/non-static includes or nested paths, missing or
ambiguous modules, and any source-set drift fail closed.

The verifier fails closed on missing, extra, malformed, duplicate, version-drifted, hash-drifted, or
classification-drifted entries. The reviewed policy denies any direct network primitive in an entry
source. Process and include surfaces are not silently accepted: their exact booleans are part of the
versioned manifest and require an explicit review update when they change.

An isolated self-test mutates one declared module hash and requires rejection. The verifier reports
only counts. It does not print source paths or source text.

## Consequences

This provides deterministic integrity and review-drift evidence for all current build entry files,
their direct static Rust includes, and the complete currently reachable static Rust module closure:
23 sources across the three entries that declare modules, with zero direct process or network
primitive surfaces in those module sources. It does not prove the behavior of invoked compilers or
package managers, sandbox build-script subprocess networking, audit vendored native code, or inspect
Linux/OCI final linkage. Those controls remain release HOLD items and this gate must not be cited as
a completed transitive source audit.
